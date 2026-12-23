//! CE skill invocation, item_weapon_damage, combat_calc_dmg and critter kill rewards.
use super::critical::{Effects, Location};
use super::*;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Weapon {
    // Snapshot when the attack commits, including for missiles still in flight.
    #[serde(default)]
    pub(super) fate: Option<CriticalOutcome>,
    pub(super) range: u32,
    pub(super) cost: i32,
    pub(super) art: u8,
    pub(super) ammo: Option<(u32, u32)>,
    pub(super) missile: Option<u32>,
    pub(super) id: Actor,
    pub(super) skill: usize,
    hit: i32,
    strength: i32,
    pub(super) bounds: [[i32; 2]; 5],
    critical: [i32; 2],
    #[serde(default)]
    chart: [u32; 2],
    #[serde(default)]
    pub(super) severity: [i32; 2],
    #[serde(default)]
    damages_armor: bool,
    #[serde(default)]
    uber: bool,
    pub(super) ignore_resistance: bool,
    #[serde(default)]
    pub(super) aptitude_failure: i32,
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(super) enum CriticalOutcome {
    Hit,
    Miss,
}

fn attack_cost(speed: i32) -> i32 {
    match speed {
        25.. => 1,
        21..=24 => 2,
        _ => (8 - speed / 3).max(1),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TargetInfo {
    pub percent: i64,
    pub strength: bool,
    pub range: bool,
    pub perception: bool,
    pub light: bool,
    pub injury: bool,
    pub blocked: bool,
    pub aptitude: bool,
}

impl TargetInfo {
    // CE intgame.c sub_554830 shows effectiveness, not the odds of
    // winning the attack roll. Opposition is separate from malfunction.
    fn display(mut self, chance: i64, opposition: i32) -> Self {
        self.aptitude = opposition > 20;
        self.percent = if self.range || self.blocked || chance <= 0 {
            0
        } else {
            chance - chance * i64::from(opposition) / 100
        };
        self
    }
}

// Original skill_invocation_difficulty truncates half AC before multiplying.
fn hit_chance(
    effectiveness: i32,
    weapon: &Weapon,
    a: &crate::content::character::CharacterStatistics,
    d: &crate::content::character::CharacterStatistics,
    distance: u32,
    awareness: i32,
) -> (i64, TargetInfo) {
    let base = i64::from(effectiveness);
    let strength = (i64::from(weapon.strength) - i64::from(a.attributes[0])).max(0);
    let perception = if weapon.skill != 2 && a.skills[weapon.skill].training < 3 {
        (i64::from(distance) - i64::from(a.attributes[5] / 2)).max(0)
    } else {
        0
    };
    let chance =
        base + i64::from(weapon.hit) - base * i64::from(d.armor_class / 2) / 100 - 5 * strength
            + i64::from(awareness)
            - 5 * perception;
    (
        chance,
        TargetInfo {
            strength: strength > 0,
            perception: perception > 0,
            ..Default::default()
        },
    )
}

impl Weapon {
    // Keep all three percentages through the final division for expected HP per AP × 100.
    fn immediate_score(&self, damage: i32, chance: i64, dodge_chance: i32) -> i64 {
        let reliability = i64::from(100 - self.aptitude_failure);
        let hit = chance.clamp(0, 100) * reliability * i64::from(100 - dodge_chance);
        i64::from(damage) * hit / (10_000 * i64::from(self.cost.max(1)))
    }

    pub(super) fn charts(&self) -> [u32; 2] {
        if self.id.is_none() {
            [1, 5]
        } else {
            self.chart
        }
    }

    pub(super) fn roll_channels(
        &self,
        source_spell: u32,
        target: &Target,
        rng: &mut crate::random::Random,
    ) -> [i32; 5] {
        let form = [(8, 0, 5), (16, 3, 15), (32, 4, 15), (0x80000000, 0, 2)]
            .into_iter()
            .find(|(flag, _, _)| self.id.is_none() && source_spell & flag != 0);
        std::array::from_fn(|i| {
            let [min, max] = self.bounds[i];
            let mut amount =
                min.saturating_add(rng.below(max.saturating_sub(min).max(0) as u64 + 1) as i32);
            if i == 4 && target.critter2 & 8 != 0 {
                amount = amount.saturating_mul(4);
            }
            if i == 4 && target.critter & 0x80000000 != 0 {
                amount /= 4;
            }
            amount.saturating_add(form.filter(|(_, j, _)| *j == i).map_or(0, |(_, _, n)| n))
        })
    }

    pub(super) fn valid(&self) -> bool {
        matches!(self.skill, 0 | 2 | 3 | 13)
            && self.cost > 0
            && self.bounds.iter().all(|p| p[0] >= 0 && p[1] >= 0)
    }
}
pub(super) struct AttackRoll {
    pub hit: bool,
    pub critical: bool,
    pub critical_impact: bool,
    pub(super) location: Location,
    dodge: bool,
    chance: i64,
    roll: i64,
    crit_roll: i64,
}

impl Session {
    pub(super) fn worn(&self, actor: Actor, slot: EquipmentSlot) -> Option<&Item> {
        self.equipment_change(actor, slot).map(|c| &c.item)
    }
    fn wielded_weapon(&self, actor: Actor, t: &Target) -> Option<&Item> {
        self.worn(actor, EquipmentSlot::Weapon)
            .filter(|_| t.spell & 0x2003c == 0)
    }

    pub(super) fn weapon(&self, actor: Actor, t: &Target) -> Weapon {
        self.weapon_stats(actor, t, self.wielded_weapon(actor, t))
    }

    pub(super) fn weapon_stats(&self, actor: Actor, t: &Target, weapon: Option<&Item>) -> Weapon {
        let s = t.stats.as_ref().expect("actor statistics");
        let empty = ItemStats::default();
        let item = weapon.map_or(&empty, |i| &i.stats);
        let flags = item.equipment_flags.unwrap_or(0);
        let magic = |v| item.adjust_magic(Some(v), s.aptitude) as i32;
        let skill = item.weapon_skill();
        let speed = item.wield_speed(s.aptitude, weapon.is_some() && s.skills[skill].training > 0);
        let cost = attack_cost(speed);
        let gloves = self
            .worn(actor, EquipmentSlot::Gauntlet)
            .map_or(0, |i| i.stats.unarmed_bonus);
        let bounds = std::array::from_fn(|i| {
            let [min, max] = if weapon.is_some() {
                [item.damage[0][i], item.damage[1][i]]
            } else if t.critter & 0x2000800c != 0 {
                [t.natural[i * 2], t.natural[i * 2 + 1]]
            } else if matches!(i, 0 | 4) {
                [(gloves - 25).max(1), gloves.saturating_add(5)]
            } else {
                [0, 0]
            };
            let cap = max
                .saturating_mul(if weapon.is_some() { 3 } else { 2 })
                .max(0);
            let bound = |v: i32| {
                let v = if skill == 2 && matches!(i, 0 | 4) {
                    v.saturating_add(s.damage_bonus).max(i32::from(v > 0))
                } else {
                    v
                };
                v.saturating_add(magic(item.damage[2][i])).clamp(0, cap)
            };
            [bound(min), bound(max)]
        });
        let shield = t.spell & 0x2003c == 0 && self.worn(actor, EquipmentSlot::Shield).is_some();
        let strength = weapon
            .and_then(|w| w.weapon_min_strength(s.aptitude, shield))
            .unwrap_or(1);
        Weapon {
            fate: None,
            id: weapon.map(|i| i.id),
            skill,
            art: item.use_art.map_or(1, |n| ((n >> 6) & 15) as u8),
            range: item.range.saturating_add(magic(item.magic_range)).max(1) as u32,
            hit: item
                .weapon_hit_bonus
                .unwrap_or(0)
                .saturating_add(magic(item.magic_hit)),
            strength,
            cost,
            bounds,
            ammo: item
                .ammo_type
                .filter(|&n| n < 4 && item.consumption > 0)
                .map(|n| (n, item.consumption as u32)),
            missile: item.missile,
            critical: {
                let [hit, miss] = item.magic_critical.map(magic);
                let [base, adj, damage] = item.hp;
                let max = i64::from(base) + i64::from(adj);
                let wear = if max > 0 {
                    100 * i64::from(damage.max(0)) / (7 * max)
                } else {
                    0
                };
                [hit, miss.saturating_add(wear as i32)]
            },
            chart: item.critical_chart,
            severity: item.critical_effect.map(magic),
            damages_armor: flags & 0x100 != 0,
            uber: weapon.is_some_and(|item| item.flags & 0x40000 != 0),
            aptitude_failure: if skill == 3 {
                0
            } else {
                (-i64::from(item.complexity.unwrap_or(0).min(0)) * i64::from(s.aptitude.max(0))
                    / 100)
                    .min(100) as i32
            },
            ignore_resistance: flags & 0x80 != 0,
        }
    }

    /// CE item_wield_best compares the last damage channel for each eligible weapon.
    pub(in crate::content::world::inventory) fn weapon_score(
        &self,
        wielder: &Target,
        item: &Item,
        counts: [u64; 5],
    ) -> Option<i64> {
        let actor = match wielder.subject {
            Subject::Mobile(id) => Some(id),
            _ => None,
        };
        let weapon = self.weapon_stats(actor, wielder, Some(item));
        if weapon
            .ammo
            .is_some_and(|(kind, need)| u64::from(need) > counts[kind as usize + 1])
        {
            return None;
        }
        let skill = wielder.stats.as_ref()?.skills[weapon.skill];
        let effectiveness = if weapon.skill != 2 && skill.level == 0 {
            -1
        } else {
            self.weapon_effectiveness(wielder, Some(wielder), &weapon)
        };
        let [min, max] = weapon.bounds[4];
        Some((i64::from(min) + i64::from(max)) / 2 * i64::from(effectiveness) / 100)
    }

    pub(in crate::content::world::inventory) fn inventory_ratings(
        &self,
        id: Actor,
        actor: &Target,
    ) -> Option<CombatRatings> {
        let stats = actor.stats.as_ref()?;
        let weapon = self.weapon(id, actor);
        let damage = weapon
            .bounds
            .iter()
            .zip([12, 12, 18, 15, 12])
            .map(|(&[min, max], weight)| ((i64::from(min) + i64::from(max)) / 2) * weight)
            .sum::<i64>();
        let to_hit = self.weapon_effectiveness(actor, None, &weapon);
        Some(CombatRatings {
            attack: ((15 * i64::from(to_hit) + damage) / 90) as i32,
            to_hit,
            damage: weapon.bounds,
            defense: stats.defense,
            ac: stats.appraised_ac,
            resistance: stats.appraised_resistance,
        })
    }

    fn weapon_effectiveness(&self, a: &Target, t: Option<&Target>, w: &Weapon) -> i32 {
        let s = a.stats.as_ref().unwrap();
        let skill = s.skills[w.skill];
        let mut effectiveness = 25
            + skill.level * if w.skill == 3 { 7 } else { 5 }
            + if s.attributes[4] >= 20 { 10 } else { 0 };
        if w.skill == 13 && t.is_some_and(|target| target.spell & 0x00400000 != 0) {
            effectiveness -= 20
        }
        if a.subject == Subject::Player {
            effectiveness = self.difficulty.adjust(effectiveness);
        }
        effectiveness
    }

    fn attack_rating(
        &self,
        a: &Target,
        t: &Target,
        w: &Weapon,
        light_color: Option<[u8; 3]>,
    ) -> (i32, i64, TargetInfo) {
        let s = a.stats.as_ref().unwrap();
        let d = t.stats.as_ref().unwrap();
        let effectiveness = self.weapon_effectiveness(a, Some(t), w);
        let awareness = if t.critter & 0x40 != 0 || d.current_fatigue <= 0 {
            50
        } else if t.critter & 0x20 != 0 || t.mobile().is_some_and(|id| self.combat.prone(id)) {
            30
        } else if t.critter & 0x1000 != 0 {
            50
        } else {
            0
        };
        let (chance, mut info) =
            hit_chance(effectiveness, w, s, d, distance(a.tile, t.tile), awareness);
        let light = light_color
            .filter(|_| a.critter & 4 == 0 && !(w.skill == 2 && s.skills[2].training >= 2))
            .map_or(0, |color| {
                use_action::light_penalty(
                    a.critter,
                    a.critter2,
                    if a.subject == Subject::Player {
                        self.character.background
                    } else {
                        0
                    },
                    color,
                )
            });
        let arms = if a.critter & 0x200 != 0 {
            50
        } else if a.critter & 0x100 != 0 {
            20
        } else {
            0
        };
        let injury = arms + 30 * i32::from(a.critter & 0x80 != 0);
        info.injury = injury > 0;
        info.light = light > 0;
        (effectiveness, chance - i64::from(light + injury), info)
    }

    // An incapacitated target skips the roll. An able target rolls even at 0%.
    // Critical dodges use effectiveness before the injury penalties.
    fn dodge_rating(&self, target: &Target) -> Option<(i32, i32)> {
        if target.unable() {
            return None;
        }
        let stats = target.stats.as_ref().unwrap();
        let base = 5 * stats.skills[1].level + if stats.attributes[4] >= 20 { 10 } else { 0 };
        let effectiveness = (if target.subject == Subject::Player {
            self.difficulty.adjust(base)
        } else {
            base
        })
        .clamp(0, 95);
        let chance = (effectiveness
            - 30 * i32::from(target.critter & 0x400 != 0)
            - 30 * i32::from(target.critter & 0x80 != 0))
        .max(0);
        Some((effectiveness, chance))
    }

    pub(super) fn commit_attack_fate(
        &mut self,
        weapon: &mut Weapon,
        source: &Subject,
        target: &Subject,
    ) {
        weapon.fate = if *source == Subject::Player {
            self.character
                .resolve_fate(Fate::CriticalHit)
                .then_some(CriticalOutcome::Hit)
        } else if *target == Subject::Player {
            self.character
                .resolve_fate(Fate::CriticalMiss)
                .then_some(CriticalOutcome::Miss)
        } else {
            None
        };
    }

    #[cfg(test)]
    pub(super) fn strike(
        &mut self,
        a: &mut Target,
        t: &mut Target,
        w: &Weapon,
        ammunition: u32,
        light_color: Option<[u8; 3]>,
    ) -> (Value, Effects, bool) {
        let roll = self.roll_strike(a, t, w, light_color);
        self.finish_strike(a, t, w, ammunition, roll, true)
    }

    pub(super) fn roll_strike(
        &mut self,
        a: &Target,
        t: &Target,
        w: &Weapon,
        light_color: Option<[u8; 3]>,
    ) -> AttackRoll {
        let d = t.stats.as_ref().unwrap();
        let skill = a.stats.as_ref().unwrap().skills[w.skill];
        let (effectiveness, chance, _) = self.attack_rating(a, t, w, light_color);
        let malfunction =
            w.aptitude_failure > 0 && self.skill_random.below(100) < w.aptitude_failure as u64;
        let roll = 1 + self.skill_random.below(100) as i64;
        let crit_roll = 1 + self.skill_random.below(100) as i64;
        let mut hit = !malfunction && roll <= chance;
        let modifiers = if a.subject == Subject::Player {
            self.rules.pick_modifiers()
        } else {
            [0; 3]
        };
        let mut critical = malfunction
            || if hit {
                crit_roll <= i64::from(effectiveness / 20) + i64::from(w.critical[0]) + modifiers[1]
            } else {
                !(w.skill == 2 && skill.training == 3)
                    && crit_roll
                        <= (i64::from((100 - effectiveness) / 7)
                            + i64::from(w.critical[1])
                            + modifiers[2])
                            .max(2)
            };
        let dodge = if hit
            && let Some((dodge_effectiveness, dodge_chance)) = self.dodge_rating(t)
            && self.skill_random.below(100) < dodge_chance as u64
        {
            hit = false;
            let trained = [0, 10, 50, 100][d.skills[1].training as usize];
            critical = self.skill_random.below(100) < (dodge_effectiveness / 20) as u64
                && self.skill_random.below(100) < trained;
            true
        } else {
            false
        };
        if let Some(fate) = w.fate {
            hit = fate == CriticalOutcome::Hit;
            critical = true;
        }
        let location = Location::roll(&mut self.skill_random);
        // combat_process_crit_miss retargets the hit to the attacker.
        // Half of these self-hits also use the critical-hit chart and attachment.
        let critical_impact = critical && (hit || self.skill_random.below(100) < 50);
        AttackRoll {
            hit,
            critical,
            critical_impact,
            location,
            dodge,
            chance,
            roll,
            crit_roll,
        }
    }

    pub(super) fn finish_strike(
        &mut self,
        a: &mut Target,
        t: &mut Target,
        w: &Weapon,
        ammunition: u32,
        result: AttackRoll,
        allow_damage: bool,
    ) -> (Value, Effects, bool) {
        let AttackRoll {
            hit,
            critical,
            critical_impact,
            location,
            dodge,
            chance,
            roll,
            crit_roll,
        } = result;
        let before = t.health();
        let source_before = a.health();
        let mut values = [0; 5];
        let player_attack = a.subject == Subject::Player;
        let fumble = !hit && critical;
        let mut messages = Vec::new();
        let mut effects = Effects::default();
        let victim_before = if fumble { source_before } else { before };
        if (hit || fumble) && allow_damage && victim_before.alive() {
            let source_spell = a.spell;
            let victim = if fumble { &*a } else { &*t };
            let protected = victim.protected_from_damage(w.uber)
                || victim.subject == Subject::Player && self.combat.god_mode;
            if critical_impact && !protected {
                effects = self.critical_effects(a, victim, w, location, fumble);
            }
            let receiver = if fumble { &mut *a } else { &mut *t };
            let bonus = effects.bonus();
            if critical {
                messages.push(if fumble { 2 } else { 12 });
            }
            if bonus != 0 {
                messages.push(match bonus {
                    200 => 15,
                    100 => 14,
                    _ => 13,
                });
            }
            self.apply_injuries(receiver, &effects, &mut messages);

            let rolls = w.roll_channels(source_spell, receiver, &mut self.skill_random);
            for (i, channel) in [
                Channel::Normal,
                Channel::Poison,
                Channel::Electrical,
                Channel::Fire,
                Channel::Fatigue,
            ]
            .into_iter()
            .enumerate()
            {
                let mut amount = rolls[i];
                if i == 1 && (receiver.critter & 0x20000004 != 0 || receiver.spell & 0x10000 != 0) {
                    amount = 0
                }
                if !w.ignore_resistance {
                    amount = channel.after_resistance(amount, &receiver.resistance)
                }
                if protected
                    || receiver.spell & 0x10000 != 0
                    || i == 4 && receiver.critter & 0x04000000 != 0
                {
                    amount = 0
                }
                let before_poison = receiver.poison;
                if matches!(channel, Channel::Poison | Channel::Fatigue) && amount > 0 {
                    self.write_vital(receiver, channel, amount);
                }
                values[i] = if channel == Channel::Poison {
                    (receiver.poison - before_poison).max(0)
                } else {
                    amount
                };
            }
            let damage = values[0]
                .saturating_add(values[2])
                .saturating_add(values[3]);
            let damage = if player_attack {
                self.difficulty.adjust(damage)
            } else {
                damage
            };
            let damage = (i64::from(damage) * (100 + bonus) / 100).min(i64::from(i32::MAX)) as i32;
            if !protected && (values[3] > 0 || w.damages_armor) {
                effects.flags |= critical::DAMAGE_ARMOR;
            }
            self.write_vital(receiver, Channel::Normal, damage);
            if !fumble
                && source_before.alive()
                && w.skill == 2
                && t.spell & 16 != 0
                && a.spell & 16 == 0
            {
                let mut burn = Channel::Fire.after_resistance(5, &a.resistance);
                if t.subject == Subject::Player {
                    burn = self.difficulty.adjust(burn);
                }
                self.write_vital(a, Channel::Fire, burn);
            }
        }
        let actor = |target: &Target| match target.subject {
            Subject::Mobile(id) => Some(id),
            _ => None,
        };
        let attacker = actor(a);
        let defender = actor(t);
        let heavy_hit_anim = match location {
            Location::Head => 17,
            Location::Leg => 19,
            _ => 18,
        };
        let target = self.finish_health_change(t, before, heavy_hit_anim);
        let source =
            self.finish_health_change(a, source_before, if fumble { heavy_hit_anim } else { 18 });
        let burn = !fumble && source.damage() > 0;
        self.note_death(t, target, attacker);
        self.note_death(a, source, if burn { defender } else { attacker });
        let allied = |actor: Actor| {
            actor.is_none() || self.combat.party.iter().any(|p| p.actor == actor && p.ally)
        };
        let credit = allied(attacker);
        let credit_burn = burn && allied(defender);
        let mut xp = if credit {
            self.combat_reward(t, target, attacker.is_none())
        } else {
            0
        };
        if credit_burn {
            xp = xp.saturating_add(self.combat_reward(a, source, defender.is_none()));
        }
        let outcome = match (hit, critical, dodge) {
            (true, true, _) => "Critical hit",
            (true, _, _) => "Hit",
            (_, true, _) => "Critical failure",
            (_, _, true) => "Dodged",
            _ => "Miss",
        };
        (
            json!({"event":"attack","attacker":a.subject,"target":t.subject,"weapon":w.id.map(OriginalId::key),"skill":w.skill,"chance":chance.clamp(0,100),"roll":roll,"critical_roll":crit_roll,"outcome":outcome,"dodged":dodge,"location":location,"critical_flags":effects.flags,"messages":messages,"damage":values,"health_damage":target.damage(),"attacker_health_damage":source.damage(),"xp":xp,"target_hp":t.maximum.saturating_sub(t.hp).max(0),"ammo":ammunition,"cost":w.cost,"missile_art":w.missile}),
            effects,
            target.died() || source.died(),
        )
    }
    pub(in crate::content::world::inventory) fn combat_reward(
        &mut self,
        t: &Target,
        change: HealthTransition,
        player_damage: bool,
    ) -> i32 {
        let Subject::Mobile(id) = t.subject else {
            return 0;
        };
        if !change.before.alive()
            || change.damage() <= 0 && !change.died()
            || change.after.maximum <= 0
            || id.kind == u16::MAX
            || t.spell & 0x10000 != 0
        {
            return 0;
        }
        let pool = self
            .combat
            .pools
            .entry(id.key())
            .or_insert(t.worth.map(|n| n.max(0)));
        // CE combat_dmg pays for actual damage against the final maximum.
        // critter_notify_killed awards the kill separately, even at zero damage.
        let ratio = i64::from(change.damage()) * 100 / i64::from(change.after.maximum);
        let mut xp = (i64::from(pool[0]) * ratio / 100).min(i64::from(pool[1])) as i32;
        pool[1] -= xp;
        if !player_damage {
            xp = 0;
        }
        if change.died() {
            self.combat.leader_kills.push(id);
            if t.has_dying_script {
                self.combat
                    .pending_kill_rewards
                    .insert(id.key(), (pool[0] / 5, t.alignment));
            } else {
                xp = xp.saturating_add(pool[0] / 5);
                *pool = [0; 2];
                self.adjust_alignment(t.alignment, true);
            }
        }
        self.gain_experience(xp);
        xp
    }

    pub(in crate::content::world::inventory) fn adjust_alignment(
        &mut self,
        alignment: i32,
        kill: bool,
    ) {
        let killer = self.character.base[19];
        let signed = if alignment >= 0 || self.statistics().alignment > alignment {
            -alignment
        } else {
            alignment
        };
        let adj = signed / 20 / if kill { 1 } else { 2 };
        // CE sub_45DC90 only applies negative adjustments.
        if adj < 0 {
            let limit = if alignment >= 0 {
                -100 + alignment
            } else {
                alignment - 100
            };
            self.character.base[19] = if limit < 0 {
                (killer + adj).max(limit.min(killer))
            } else {
                (killer + adj).min(limit.max(killer))
            }
            .clamp(-1000, 1000);
        }
    }
}

impl InventoryReader {
    pub(super) fn attack_feedback(
        &self,
        w: &mut InteractiveWorld,
        a: &Target,
        t: &Target,
        weapon: &Weapon,
        mut event: Value,
        now: Duration,
    ) {
        let actor = match a.subject {
            Subject::Mobile(id) => Some(id),
            _ => None,
        };
        let victim = match t.subject {
            Subject::Mobile(id) => Some(id),
            _ => None,
        };
        let inv = &mut w.cache.inventory;
        if event["dodged"] == true {
            inv.combat.caption(t, CombatCaption::Message(11));
        }
        let fumble = event["outcome"] == "Critical failure";
        let receiver = if fumble { a } else { t };
        for id in event["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_i64)
        {
            inv.combat
                .caption(receiver, CombatCaption::Message(id as i32));
        }
        if (fumble || event["outcome"] == "Critical hit" || event["outcome"] == "Hit")
            && receiver.kind == Kind::Actor
        {
            let hp = if fumble {
                "attacker_health_damage"
            } else {
                "health_damage"
            };
            inv.combat.caption(
                receiver,
                CombatCaption::Damage {
                    health: event[hp].as_i64().unwrap_or(0) as i32,
                    fatigue: event["damage"][4].as_i64().unwrap_or(0) as i32,
                },
            );
            if let Some(poison) = event["damage"][1].as_i64().filter(|n| *n > 0) {
                inv.combat
                    .caption(receiver, CombatCaption::Poison(poison as i32));
            }
        }
        if !fumble && let Some(n) = event["attacker_health_damage"].as_i64().filter(|n| *n > 0) {
            inv.combat.caption(
                a,
                CombatCaption::Damage {
                    health: n as i32,
                    fatigue: 0,
                },
            );
        }
        let item = weapon
            .id
            .and_then(|id| inv.state.changes.get(&id))
            .map(|c| &c.item);
        let base = item
            .and_then(|i| i.effective.appearance.sound_effect)
            .filter(|n| *n > 0);
        let variant = event["roll"].as_i64().unwrap_or(0) as i32 & 1;
        let critical = event["outcome"] == "Critical hit";
        let (sound, fallback) = if critical || event["outcome"] == "Hit" {
            let mat = |m: Option<u32>| match m {
                Some(0 | 1) => 3,
                Some(2 | 3) => 4,
                Some(5) => 2,
                Some(6 | 11) => 1,
                _ => 0,
            };
            let mut source = mat(item.and_then(|i| i.effective.appearance.material));
            if source == 2
                && item
                    .is_some_and(|i| i.weight(a.stats.as_ref().map_or(0, |s| s.aptitude)) <= 2000)
            {
                source = 1;
            }
            let target = mat((t.kind == Kind::Actor)
                .then(|| inv.worn(victim, EquipmentSlot::Armor))
                .flatten()
                .and_then(|i| i.effective.appearance.material)
                .or(t.material));
            let fallback = 7000 + source * 20 + target * 3 + variant;
            (
                base.map_or(fallback, |n| n + if critical { 6 } else { 4 + variant }),
                fallback,
            )
        } else {
            (base.map_or(4010, |n| n + 3), 4010)
        };
        let due = if weapon.missile.is_some() && weapon.range > 1 {
            now
        } else {
            inv.combat.poses.get(&actor).map_or(now, |p| p.marker())
        };
        inv.combat.sounds.push((due, sound, fallback));
        if critical && let Some(voice) = t.sound.filter(|n| *n > 0) {
            inv.combat.sounds.push((due, voice, voice))
        }
        event["impact_sound"] = json!(sound);
        event["sound_delay_ms"] = json!(due.saturating_sub(now).as_millis());
        inv.record_attack(event);
    }
    /// CE intgame_message_window_display_critter shows percentages for independent actors.
    pub(in crate::content::world::inventory) fn target_vitals(t: &Target) -> Option<HoveredVitals> {
        let s = t.stats.as_ref()?;
        if s.current_health <= 0 {
            return None;
        }
        let percent = |v: i64, max: i64| (v.max(0) * 100 / max.max(1)).clamp(0, 100) as u32;
        Some(HoveredVitals {
            percent: [
                percent(s.current_health, s.max_health),
                percent(s.current_fatigue, s.max_fatigue),
            ],
            poisoned: t.poison > 0,
            allied: t.party || t.spell & 0x08004000 != 0,
            values: [
                s.current_health,
                s.max_health,
                s.current_fatigue,
                s.max_fatigue,
            ],
        })
    }
    pub fn forced_structure_hint(&mut self, w: &InteractiveWorld) -> Option<String> {
        let key = w.cache.hover?;
        let structure = w.cache.structure(key)?;
        if !w.force_attack || !w.combat_ready() {
            return None;
        }
        let target = self.target(w, Aim::Object(key)).ok()?;
        Some(if structure.attackable(&w.cache) {
            format!(
                "HP {}/{}",
                target.maximum.saturating_sub(target.hp),
                target.maximum
            )
        } else {
            "Invulnerable".into()
        })
    }

    pub(in crate::content::world::inventory) fn combat_target_hint(
        &mut self,
        w: &InteractiveWorld,
        key: WorldOrder,
        target: &Target,
    ) -> Option<TargetInfo> {
        let inv = &w.cache.inventory;
        if !inv.combat.armed {
            return None;
        }
        let defender = target.stats.as_ref()?;
        if defender.current_health <= 0 || !w.can_attack(key) {
            return None;
        }
        let player = self.target(w, Aim::Player).ok()?;
        let attacker = player.stats.as_ref()?;
        let item = inv.wielded_weapon(None, &player);
        let weapon = inv.weapon_stats(None, &player, item);
        let (_, chance, mut info) =
            inv.attack_rating(&player, target, &weapon, w.cache.combat_light(target.tile));
        info.range = distance(player.tile, target.tile) > weapon.range;
        info.blocked = !info.range && !reachable(w, player.tile, target.tile, weapon.range);
        let opposition = item.filter(|_| weapon.skill != 3).map_or(0, |item| {
            item.stats.opposition(attacker.aptitude, defender.aptitude)
        });
        Some(info.display(chance, opposition))
    }
}

impl InventoryReader {
    /// Only compare a usable weapon already in reach. No hypothetical paths,
    /// attack rolls or ammo consumption. Scores are expected HP per AP × 100.
    pub(in crate::content::world::inventory) fn immediate_weapon_score(
        &mut self,
        w: &InteractiveWorld,
        caster: &Target,
        target: &Target,
    ) -> i64 {
        let inv = &w.cache.inventory;
        let actor = caster.mobile();
        let weapon = inv.weapon(actor, caster);
        if weapon.id.is_none()
            || !attack_reachable(w, caster.tile, target, weapon.range)
            || inv
                .combat
                .check(
                    actor,
                    weapon.cost,
                    caster.stats.as_ref().unwrap().current_fatigue,
                )
                .is_err()
            || weapon.ammo.is_some() && self.ammo_plan(w, actor, &weapon).is_err()
        {
            return 0;
        }
        let (_, chance, _) =
            inv.attack_rating(caster, target, &weapon, w.cache.combat_light(target.tile));
        let damage = [
            (0, Channel::Normal),
            (2, Channel::Electrical),
            (3, Channel::Fire),
        ]
        .into_iter()
        .map(|(i, channel)| {
            let [min, max] = weapon.bounds[i];
            let mean = min.midpoint(max);
            if weapon.ignore_resistance {
                mean
            } else {
                channel.after_resistance(mean, &target.resistance)
            }
        })
        .fold(0i32, i32::saturating_add);
        let hp = target.maximum.saturating_sub(target.hp);
        let dodge_chance = inv.dodge_rating(target).map_or(0, |(_, chance)| chance);
        weapon.immediate_score(damage.min(hp), chance, dodge_chance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poison_weapon(inv: &mut Session, pc: &Target) -> Weapon {
        let item =
            crate::content::inventory::tests::fixture_item(inv.state.generated_id(), 6053, 5);
        let mut weapon = inv.weapon_stats(None, pc, Some(&item));
        weapon.hit = 1000;
        weapon.critical[0] = -100;
        weapon.bounds = [[1; 2], [1; 2], [0; 2], [0; 2], [0; 2]];
        inv.skill_random = serde_json::from_str("1").unwrap();
        weapon
    }

    fn poison_strike(inv: &mut Session, damage: i32) -> (Target, Target, Weapon) {
        let id = OriginalId {
            kind: 2,
            payload: [1; 16],
        };
        let mut pc = Target::new(Subject::Player, (0, 0), None, Kind::Actor);
        pc.actor(&inv.character, &inv.statistics());
        let mut npc = Character::default();
        npc.base[24] = 99;
        npc.health_damage = damage;
        let mut foe = Target::new(Subject::Mobile(id), (1, 0), None, Kind::Actor);
        let stats = inv.npc_statistics(id, &npc, Rules::default());
        assert!(stats.attributes[2] < 20);
        foe.actor(&npc, &stats);
        foe.resistance = [0; 5];
        foe.worth = [100, 100];
        foe.alignment = 40;
        assert_eq!((foe.poison, foe.maximum, foe.hp), (99, 30, damage));
        let weapon = poison_weapon(inv, &pc);
        (pc, foe, weapon)
    }

    #[test]
    fn m165_poison_strike_kills_once_across_maximum_change() {
        let mut inv = Session::default();
        let (mut pc, mut foe, mut weapon) = poison_strike(&mut inv, 28);
        let id = foe.mobile().unwrap();
        let event = inv.strike(&mut pc, &mut foe, &weapon, 0, None).0;
        assert_eq!(event["outcome"], "Hit");
        assert_eq!(event["damage"], json!([1, 1, 0, 0, 0]));
        assert_eq!(event["health_damage"], 1);
        assert_eq!((foe.poison, foe.maximum, foe.hp), (100, 28, 29));
        let actor = &serde_json::to_value(&inv.magick).unwrap()["actors"][id.key()];
        assert!(inv.magick.down(id));
        assert_eq!(actor["death_anim"], 7, "{actor} {event}");
        assert_eq!(actor["decay_at"], 86400);
        assert!(actor["poison_timer"].is_null());
        assert!(inv.combat.falls.contains(&id));
        assert_eq!(inv.combat.deaths, [(id, None)]);
        assert_eq!(inv.combat.leader_kills, [id]);
        assert_eq!(event["xp"], 23);
        assert_eq!(inv.character.base[18..20], [23, -2]);
        assert_eq!(inv.combat.pools[&id.key()], [0, 0]);

        // A later heavy impact cannot restart the fall or replace its animation.
        inv.combat.falls.clear();
        inv.game_second += 60;
        weapon.bounds[0] = [50; 2];
        let repeat = inv.strike(&mut pc, &mut foe, &weapon, 0, None).0;
        assert_eq!(repeat["outcome"], "Hit");
        assert_eq!(repeat["xp"], 0);
        assert_eq!(repeat["health_damage"], 0);
        assert_eq!(inv.character.base[18..20], [23, -2]);
        assert_eq!(inv.combat.deaths, [(id, None)]);
        assert_eq!(inv.combat.leader_kills, [id]);
        assert!(inv.combat.falls.is_empty());
        assert_eq!(
            actor,
            &serde_json::to_value(&inv.magick).unwrap()["actors"][id.key()]
        );
    }

    #[test]
    fn m165_poison_strike_defers_only_the_kill_reward() {
        let mut inv = Session::default();
        let (mut pc, mut foe, weapon) = poison_strike(&mut inv, 28);
        let id = foe.mobile().unwrap();
        foe.has_dying_script = true;
        let event = inv.strike(&mut pc, &mut foe, &weapon, 0, None).0;
        assert_eq!((foe.maximum, foe.hp), (28, 29));
        assert_eq!(event["xp"], 3);
        assert_eq!(inv.character.base[18..20], [3, 0]);
        assert_eq!(inv.combat.pools[&id.key()], [100, 97]);
        assert_eq!(inv.combat.deaths, [(id, None)]);
        assert_eq!(inv.combat.leader_kills, [id]);
        assert_eq!(inv.combat.pending_kill_rewards[&id.key()], (20, 40));
    }

    #[test]
    fn m165_poison_strike_separates_damage_and_kill_credit() {
        for (injury, direct, xp, lethal) in [(26, 1, 3, false), (28, 0, 20, true)] {
            let mut inv = Session::default();
            let (mut pc, mut foe, mut weapon) = poison_strike(&mut inv, injury);
            let id = foe.mobile().unwrap();
            weapon.bounds[0] = [direct; 2];
            let event = inv.strike(&mut pc, &mut foe, &weapon, 0, None).0;
            assert_eq!(event["health_damage"], direct);
            assert_eq!(
                (foe.poison, foe.maximum, foe.hp),
                (100, 28, injury + direct)
            );
            assert_eq!(event["xp"], xp);
            assert_eq!(inv.character.base[18], xp);
            assert_eq!(inv.character.base[19], if lethal { -2 } else { 0 });
            assert_eq!(inv.magick.down(id), lethal);
            assert_eq!(inv.combat.falls.contains(&id), lethal);
            assert_eq!(inv.combat.deaths.len(), usize::from(lethal));
            assert_eq!(inv.combat.leader_kills.len(), usize::from(lethal));
        }
    }

    #[test]
    fn m165_poison_critical_self_hit_credits_no_player_kill() {
        let mut inv = Session::default();
        let (mut pc, mut foe, mut weapon) = poison_strike(&mut inv, 28);
        let id = foe.mobile().unwrap();
        weapon.fate = Some(CriticalOutcome::Miss);
        weapon.severity = [-100; 2];
        let event = inv.strike(&mut foe, &mut pc, &weapon, 0, None).0;
        assert_eq!(event["outcome"], "Critical failure");
        assert_eq!(event["attacker_health_damage"], 1);
        assert_eq!(event["health_damage"], 0);
        assert_eq!((foe.poison, foe.maximum, foe.hp), (100, 28, 29));
        assert_eq!(inv.combat.deaths, [(id, Some(id))]);
        assert!(inv.combat.falls.contains(&id));
        assert!(inv.combat.leader_kills.is_empty() && inv.combat.pools.is_empty());
        assert_eq!(inv.character.base[18..20], [0, 0]);
    }

    #[test]
    #[ignore = "requires installed UAP and isolated getblessingfromarbalah checkpoint"]
    fn installed_m165_poison_strike_runs_dying_once() {
        let save = crate::content::save::Store::user()
            .unwrap()
            .load("000000000000000018f15fc1ffda321a0008519000000001")
            .unwrap();
        let (mut w, mut r) = interaction::tests::tulla::restore(&save);
        let id = npc::tests::actors(&w, script::Event::Dying, 2788)[0];
        let mut foe = r.fighter(&w, Some(id)).unwrap();
        let mut pc = r.fighter(&w, None).unwrap();
        assert!(foe.has_dying_script && !w.script_state().global_flag(2643));
        let inv = &mut w.cache.inventory;
        let weapon = poison_weapon(inv, &pc);
        inv.change_vitals(&mut foe, Channel::Poison, 99);
        let maximum = foe.maximum;
        let injury = maximum - 2 - foe.hp;
        inv.change_vitals(&mut foe, Channel::Normal, injury);
        foe.resistance = [0; 5];
        let xp = inv.character.base[18];
        let event = r
            .resolve_strike(&mut w, &mut pc, &mut foe, &weapon, 0)
            .unwrap();
        assert_eq!(event["outcome"], "Hit", "{event}");
        assert_eq!(
            (foe.poison, foe.maximum, foe.hp),
            (100, maximum - 2, maximum - 1),
            "{event}"
        );
        assert!(w.script_state().global_flag(2643), "{}", w.combat_report());
        r.run_dying_scripts(&mut w);
        let inv = &w.cache.inventory;
        assert_eq!(
            inv.combat
                .history
                .iter()
                .filter(|e| e["event"] == "dying_script")
                .count(),
            1
        );
        let expected = 160 * (100 / foe.maximum) / 100 + 32;
        assert_eq!(event["xp"], expected);
        assert_eq!(inv.character.base[18] - xp, expected);
        assert_eq!(inv.combat.pools[&id.key()], [0, 0]);
        assert!(inv.combat.pending_kill_rewards.is_empty());
        assert!(inv.combat.deaths.is_empty() && inv.combat.leader_kills.is_empty());
        assert!(inv.combat.falls.contains(&id));
    }

    #[test]
    fn m171_weapon_score_accounts_for_aptitude_malfunction() {
        let inv = Session::default();
        let mut caster = Target::new(Subject::Player, (0, 0), None, Kind::Actor);
        let mut stats = inv.statistics();
        stats.skills[2].training = 0;
        let mut item =
            crate::content::inventory::tests::fixture_item(inv.state.generated_id(), 6068, 5);
        item.stats.weapon_speed = Some(12); // Four AP.
        item.stats.complexity = Some(-100);
        for (aptitude, expected) in [(0, 282), (33, 189), (100, 0)] {
            stats.aptitude = aptitude;
            caster.actor(&inv.character, &stats);
            let weapon = inv.weapon_stats(None, &caster, Some(&item));
            assert_eq!(weapon.immediate_score(13, 87, 0), expected);
            assert_eq!(weapon.immediate_score(4, 150, 0), i64::from(100 - aptitude));
        }
    }

    #[test]
    fn m171_weapon_score_accounts_for_dodge_and_incapacitation() {
        let inv = Session::default();
        let mut target = Target::new(Subject::Player, (1, 0), None, Kind::Actor);
        let mut stats = inv.statistics();
        stats.skills[1].level = 10;
        stats.attributes[4] = 10;
        stats.current_fatigue = 20;
        target.actor(&inv.character, &stats);
        let mut weapon = inv.weapon(None, &target);
        weapon.cost = 4;
        // A 50% dodge chance reverses the choice between these four-AP attacks.
        let spell = 8 * 100 / 4;
        let score = |t: &Target| {
            let dodge = inv.dodge_rating(t).map_or(0, |(_, chance)| chance);
            weapon.immediate_score(10, 100, dodge)
        };
        assert_eq!(score(&target), 125);
        assert!(score(&target) < spell);
        for (injury, expected) in [(0x400, 200), (0x80, 200), (0x480, 250)] {
            target.critter = injury;
            assert_eq!(score(&target), expected);
        }
        target.critter = 0x20;
        assert_eq!(inv.dodge_rating(&target), None);
        assert_eq!(score(&target), 250);
        assert!(score(&target) > spell);
        target.critter = 0;
        target.stats.as_mut().unwrap().skills[1].level = 20;
        assert_eq!(inv.dodge_rating(&target), Some((95, 95)));
        weapon.aptitude_failure = 33;
        assert_eq!(weapon.immediate_score(13, 87, 50), 94);
    }

    #[test]
    fn m165_bullseye_effectiveness_and_opposition() {
        let clear = TargetInfo::default();
        for (rating, expected) in [(-7, 0), (0, 0), (37, 37), (127, 127), (315, 315)] {
            assert_eq!(clear.display(rating, 0).percent, expected);
        }
        for blocked in [false, true] {
            let hint = TargetInfo {
                blocked,
                range: !blocked,
                ..clear
            };
            assert_eq!(hint.display(127, 0).percent, 0);
        }
        for sign in [-1, 1] {
            let item = ItemStats {
                complexity: Some(sign * 50),
                ..Default::default()
            };
            let hint =
                |opposed: i32| clear.display(127, item.opposition(50 * sign, -opposed * sign));
            assert_eq!(hint(-100), clear.display(127, 0));
            assert_eq!(hint(40).percent, 102);
            assert!(!hint(40).aptitude);
            assert_eq!(hint(42).percent, 101);
            assert!(hint(42).aptitude);
        }
    }

    #[test]
    #[ignore = "requires the isolated M165 Schuyler Esquire checkpoint"]
    fn installed_m165_target_lighting() {
        let s = crate::content::save::Store::user()
            .unwrap()
            .load("000000000000000018f299976febe91000002e9a00000006")
            .unwrap();
        let (mut w, mut r) = interaction::tests::tulla::restore(&s);
        w.set_game_hour(crate::content::travel::Clock::from_save(s.clock).hour(Duration::ZERO));
        w.toggle_combat();
        let player = r.fighter(&w, None).unwrap();
        let inv = &w.cache.inventory;
        let weapon = inv.weapon(None, &player);
        let stats = player.stats.as_ref().unwrap();
        assert_eq!(weapon.skill, 13);
        assert_eq!(stats.skills[weapon.skill].training, 2);
        assert_eq!(stats.aptitude, -66);
        assert_eq!(weapon.aptitude_failure, 0);
        assert_eq!(player.critter & (4 | 0x780000), 0);
        assert_eq!(player.critter2 & 0x800, 0);
        assert!(
            EquipmentSlot::ALL
                .into_iter()
                .filter_map(|slot| inv.worn(None, slot))
                .all(|item| item.flags & 0x1e00 == 0)
        );
        for (tile, color, percent) in [
            ((99, 92), [216, 195, 153], 119),
            ((100, 86), [74, 80, 98], 105),
        ] {
            let key = *w
                .cache
                .active_actors
                .keys()
                .find(|&&k| w.cache.npc(k).is_some_and(|(_, at)| at == tile))
                .unwrap();
            let mut target = r.target(&w, Aim::Object(key)).unwrap();
            // Same firearm, unobstructed zombies, different light masks.
            assert_eq!(w.cache.combat_light(tile), Some(color));
            let hint = r.combat_target_hint(&w, key, &target).unwrap();
            assert_eq!(
                hint,
                TargetInfo {
                    light: true,
                    percent,
                    ..Default::default()
                }
            );
            // Opposing aptitude reduces only the preview. Neither the
            // weapon's malfunction chance nor the attack roll has changed.
            target.stats.as_mut().unwrap().aptitude = 100;
            let opposed = r.combat_target_hint(&w, key, &target).unwrap();
            assert!(opposed.aptitude);
            assert_eq!(opposed.percent, percent - percent * 34 / 100);
            assert_eq!(
                inv.attack_rating(&player, &target, &weapon, Some(color)).1,
                percent
            );
        }
    }

    #[test]
    fn m165_weapon_training_dark_sight_and_emission() {
        let inv = Session::default();
        let mut a = Target::new(Subject::Player, (0, 0), None, Kind::Actor);
        a.actor(&inv.character, &inv.statistics());
        let mut defender = Target::new(Subject::Player, (1, 0), None, Kind::Actor);
        defender.actor(&inv.character, &inv.statistics());
        let mut weapon = inv.weapon(None, &a);
        let penalty = |a: &Target, w: &Weapon, lum| {
            let (_, base, _) = inv.attack_rating(a, &defender, w, None);
            let (_, actual, hint) = inv.attack_rating(a, &defender, w, Some([lum; 3]));
            assert_eq!(hint.light, actual < base);
            base - actual
        };
        for training in 0..=3 {
            a.stats.as_mut().unwrap().skills[2].training = training;
            assert_eq!(penalty(&a, &weapon, 0), if training >= 2 { 0 } else { 30 });
        }
        for skill in [0, 3, 13] {
            weapon.skill = skill;
            a.stats.as_mut().unwrap().skills[skill].training = 3;
            assert_eq!(penalty(&a, &weapon, 0), 30);
            assert_eq!(penalty(&a, &weapon, 255), 0);
        }
        for (flags, amount) in [
            (0x80000, 20),
            (0x100000, 15),
            (0x200000, 10),
            (0x400000, 7),
            (4, 0),
        ] {
            a.critter = flags;
            assert_eq!(penalty(&a, &weapon, 0), amount);
        }
        a.critter = 0;
        a.critter2 = 0x800;
        assert_eq!(penalty(&a, &weapon, 0), 0);
        assert_eq!(penalty(&a, &weapon, 255), 30);
        a.critter = 0x400000;
        assert_eq!(penalty(&a, &weapon, 0), 23);
        assert_eq!(use_action::light_penalty(0, 0, 78, [0; 3]), 0);
    }

    #[test]
    #[ignore = "requires installed Black Root mobiles and authored equipment"]
    fn installed_m165_grunwalde_strike() {
        let (mut w, mut r) = npc::tests::campaign_at((70218, 92141), None);
        let id = parse_id("2:33c964d72b61a448a4de09e8545561e1").unwrap();
        r.prepare_gear(&mut w, id).unwrap();
        check_poison_strike(w, r, id, [10, 35]);
    }

    #[test]
    #[ignore = "requires installed Widower prototype and combat rules"]
    fn installed_m165_widower_strike() {
        let tile = (80, 102);
        let (mut w, mut r) = npc::tests::scene_at("5011", Some(tile), None);
        let id = w.cache.inventory.state.generated_id();
        r.prepare_script_spawns(&w, &[(28372, tile)]).unwrap()(&mut w);
        check_poison_strike(w, r, id, [50, 75]);
    }

    fn check_poison_strike(
        mut w: InteractiveWorld,
        mut r: InventoryReader,
        id: OriginalId,
        range: [i32; 2],
    ) {
        let mut foe = r.fighter(&w, Some(id)).unwrap();
        let mut pc = r.fighter(&w, None).unwrap();
        let inv = &mut w.cache.inventory;
        let mut weapon = inv.weapon(Some(id), &foe);
        assert_eq!(weapon.bounds[1], range);
        weapon.hit = 1000;
        weapon.critical[0] = -100;
        inv.skill_random = serde_json::from_str("1").unwrap();
        let result = inv.strike(&mut foe, &mut pc, &weapon, 0, None).0;
        assert_eq!(result["outcome"], "Hit");
        assert!(pc.hp > 0 && pc.poison > 0);
        assert_eq!(result["damage"][1], pc.poison);
        assert_eq!(w.character_statistics().poison_level, pc.poison);
        assert!(w.take_poison_notice().is_some());
        let now = w.game_second;
        w.update_ability_time(now + 15);
        assert_eq!(w.cache.inventory.character.health_damage, pc.hp + 1);
    }

    #[test]
    #[ignore = "requires installed castle actors and their directional death ART"]
    fn installed_m154_death_sound_with_fallback_art() {
        let (mut w, mut r) = npc::tests::scene_at("5072", Some((551, 95)), None);
        let mut pc = r.fighter(&w, None).unwrap();
        let mut weapon = w.cache.inventory.weapon(None, &pc);
        weapon.bounds[0] = [200; 2];
        weapon.ignore_resistance = true;
        // All three use the fall-down clip. Only SAT_KILL requests the fall-down animation.
        for (actor, location, sound) in [
            ("2:f6864ffbfac9ae43a94e0658d721f047", None, 341),
            (
                "2:94a0ab9d4924a64cb11e440ffe410c48",
                Some(Location::Head),
                342,
            ),
            (
                "2:6d873a074fe42847b8e55e06c657fd17",
                Some(Location::Leg),
                342,
            ),
        ] {
            let id = parse_id(actor).unwrap();
            if let Some(location) = location {
                let mut target = r.fighter(&w, Some(id)).unwrap();
                let inv = &mut w.cache.inventory;
                let mut roll = inv.roll_strike(&pc, &target, &weapon, None);
                roll.hit = true;
                roll.critical = false;
                roll.critical_impact = false;
                roll.location = location;
                inv.finish_strike(&mut pc, &mut target, &weapon, 0, roll, true);
                r.run_dying_scripts(&mut w);
                r.downed_pose(&mut w, Some(id), Duration::ZERO, true);
            } else {
                r.script_kill(&mut w, id, Duration::ZERO).unwrap();
            }
            let pose = w
                .cache
                .inventory
                .combat
                .pose(Some(id), Duration::ZERO)
                .unwrap();
            assert_eq!(pose.source.virtual_path, "art/monster/pha/phauwxah.art");
            let f = &pose.decoded;
            assert_eq!(
                (f.frame_count, f.frames_per_second, f.action_frame),
                (14, 12, 13)
            );
            let played: Vec<_> = w
                .take_sounds()
                .filter_map(|s| match s {
                    SoundEvent::Effect(id) => Some(id),
                    _ => None,
                })
                .collect();
            assert_eq!(played, [sound], "{actor}");
        }
    }

    #[test]
    #[ignore = "requires installed weapon, critter and effect data"]
    fn installed_critical_leg_scar_and_worn_weapon_survive_restart() {
        use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};
        let scene =
            |save: Option<&InteractiveWorld>| npc::tests::scene_at("5011", Some((80, 102)), save);
        let (mut world, mut reader) = scene(None);
        let granted = world
            .player_command(
                &mut reader.vfs,
                PlayerCommand::AddItem(SerializedPrototypeId(6054), 1),
            )
            .unwrap();
        let key = granted["items"][0].as_str().unwrap();
        reader
            .change_equipment(&mut world, EquipmentSlot::Weapon, Some(key), None)
            .unwrap();
        let mut pc = reader.target(&world, Aim::Player).unwrap();
        let original = world.character_statistics();
        let mut foe = Target::new(
            Subject::Mobile(OriginalId {
                kind: 2,
                payload: [1; 16],
            }),
            pc.tile,
            None,
            Kind::Actor,
        );
        foe.stats = pc.stats.clone();
        foe.maximum = 100;
        pc.stats.as_mut().unwrap().attributes[2] = 1;
        let mut weapon = world.cache.inventory.weapon(None, &pc);
        weapon.fate = Some(CriticalOutcome::Hit);
        weapon.hit = -1000;
        weapon.severity[0] = 100;
        weapon.bounds = [[0; 2]; 5];
        world.cache.inventory.skill_random = serde_json::from_str("9").unwrap();
        let event = reader
            .resolve_strike(&mut world, &mut foe, &mut pc, &weapon, 0)
            .unwrap();
        assert_eq!(event["location"], "leg");
        assert_eq!(event["messages"], json!([12, 3, 6, 8]));
        let (mut world, mut reader) = scene(Some(&world));
        assert_ne!(world.cache.inventory.character.critter_flags & 0x400, 0);
        assert_eq!(world.cache.inventory.character.scars, 1);
        let current = world.character_statistics();
        assert_eq!(current.attributes[3], original.attributes[3] - 1);
        assert_eq!(current.attribute_changes[3], -1);
        assert_eq!(current.speed, original.speed.map(|s| (s - 5).max(1)));
        let held = world
            .cache
            .inventory
            .worn(None, EquipmentSlot::Weapon)
            .unwrap();
        assert_eq!(held.id.key(), key);
        assert_eq!(held.stats.hp[2], 10);
        let id = held.id;
        // A severe self-hit can drop this same weapon. Reload must preserve the
        // ground placement and the additional ten points of critical wear.
        pc = reader.target(&world, Aim::Player).unwrap();
        weapon.fate = Some(CriticalOutcome::Miss);
        weapon.severity[1] = -100;
        world.cache.inventory.skill_random = serde_json::from_str("1").unwrap();
        let event = reader
            .resolve_strike(&mut world, &mut pc, &mut foe, &weapon, 0)
            .unwrap();
        assert!(
            event["messages"].as_array().unwrap().contains(&json!(19)),
            "{event}"
        );
        let (restored, _) = scene(Some(&world));
        assert!(
            restored
                .cache
                .inventory
                .worn(None, EquipmentSlot::Weapon)
                .is_none()
        );
        let dropped = &restored.cache.inventory.state.changes[&id];
        assert!(matches!(dropped.place, Place::Ground(_, _)));
        assert_eq!(dropped.item.stats.hp[2], 20);
    }

    #[test]
    #[ignore = "requires isolated M169 training checkpoints"]
    fn installed_reload_m169_combat_ranks() {
        use crate::content::{save, world::interaction::tests::tulla};
        let store = save::Store::user().unwrap();
        let slots = store.slots().unwrap();
        let mut costs = Vec::new();
        for (tier, (label, points, gold)) in [
            ("Journey", 2, 39756),
            ("Skill 8", 2, 39556),
            ("Specialist", 5, 38556),
            ("Roseborough", 5, 38556),
        ]
        .into_iter()
        .enumerate()
        {
            let name = format!("M169 - {label}");
            let slot = slots
                .iter()
                .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name))
                .unwrap();
            let (w, mut r) = tulla::restore(&store.load(&slot.id).unwrap());
            let pc = r.fighter(&w, None).unwrap();
            let stats = pc.stats.as_ref().unwrap();
            for rank in &stats.skills[1..3] {
                assert_eq!(
                    (rank.training, rank.points, rank.level),
                    (tier as u32, points, 4 * points as i32)
                );
                assert_eq!(
                    w.progression_rules().training[rank.training as usize],
                    ["", "Apprentice", "Expert", "Master"][tier]
                );
            }
            assert_eq!(w.inventory_counters()[0], gold);
            let inv = &w.cache.inventory;
            let weapon = inv.weapon(None, &pc);
            assert_eq!(weapon.skill, 2);
            let item = inv.wielded_weapon(None, &pc).unwrap();
            assert_eq!(
                weapon.cost,
                attack_cost(item.stats.wield_speed(stats.aptitude, tier > 0))
            );
            costs.push(weapon.cost);
            let mut defender = Target::new(
                Subject::Player,
                (pc.tile.0 + 1, pc.tile.1),
                None,
                Kind::Actor,
            );
            defender.actor(&inv.character, stats);
            let (_, _, hint) = inv.attack_rating(&pc, &defender, &weapon, Some([0; 3]));
            assert_eq!(hint.light, tier < 2);
        }
        assert!(
            costs[0] > costs[1] && costs[1..].windows(2).all(|p| p[0] == p[1]),
            "{costs:?}"
        );
    }

    #[test]
    fn m169_training_changes_weapon_cost_and_distinct_fumble_rolls() {
        let mut inv = Session::default();
        let mut pc = Target::new(Subject::Player, (10, 10), None, Kind::Actor);
        let id = OriginalId {
            kind: 2,
            payload: [1; 16],
        };
        let mut foe = Target::new(Subject::Mobile(id), (11, 10), None, Kind::Actor);
        pc.maximum = 200;
        foe.maximum = 200;
        pc.stats = Some(inv.statistics());
        foe.stats = pc.stats.clone();
        foe.stats.as_mut().unwrap().skills[1].level = 20;
        let mut weapon = inv.weapon(None, &pc);
        assert_eq!(weapon.skill, 2);
        for tier in 0..=3 {
            pc.stats.as_mut().unwrap().skills[2].training = tier;
            assert_eq!(inv.weapon(None, &pc).cost, 5);
            assert_eq!(
                attack_cost(ItemStats::default().wield_speed(0, tier != 0)),
                if tier == 0 { 5 } else { 3 }
            );
            weapon.hit = -1000;
            weapon.critical[1] = 100;
            let miss = inv.roll_strike(&pc, &foe, &weapon, None);
            assert!(!miss.hit);
            assert_eq!(miss.critical, tier != 3);
            // Same successful attack and critical dodge, with the final
            // attacker-fumble roll fixed at 5, 20 and 93 respectively.
            weapon.hit = 1000;
            foe.stats.as_mut().unwrap().skills[1].training = tier;
            for (seed, min) in [("771", 1), ("29", 2), ("20", 3)] {
                inv.skill_random = serde_json::from_str(seed).unwrap();
                let result = inv.roll_strike(&pc, &foe, &weapon, None);
                assert!(result.dodge && !result.hit);
                assert_eq!(result.critical, tier >= min);
            }
        }
        foe.hp = foe.maximum;
        assert!(!inv.roll_strike(&pc, &foe, &weapon, None).dodge);
    }

    #[test]
    fn fate_overrides_the_final_attack_and_preserves_the_other_direction() {
        let mut inv = Session::default();
        let mut pc = Target::new(Subject::Player, (10, 10), None, Kind::Actor);
        let id = OriginalId {
            kind: 2,
            payload: [1; 16],
        };
        let mut foe = Target::new(Subject::Mobile(id), (11, 10), None, Kind::Actor);
        pc.stats = Some(inv.statistics());
        foe.stats = pc.stats.clone();
        let mut weapon = inv.weapon(None, &pc);
        pc.maximum = 200;
        foe.maximum = 200;
        inv.character.base[20] = 2;
        inv.character.set_fate(Fate::CriticalHit, true).unwrap();
        inv.character.set_fate(Fate::CriticalMiss, true).unwrap();
        weapon.hit = -1000;
        inv.commit_attack_fate(&mut weapon, &pc.subject, &foe.subject);
        assert_eq!(
            inv.strike(&mut pc, &mut foe, &weapon, 0, None).0["outcome"],
            "Critical hit"
        );
        assert!(Fate::CriticalMiss.active(inv.character.fate_flags));
        weapon.hit = 1000;
        weapon.id = Some(id);
        weapon.chart = [3, 8];
        weapon.ammo = Some((0, 1));
        weapon.severity[1] = 100;
        // The guaranteed hit becomes a severe electrical-weapon fumble through Fate.
        inv.skill_random = serde_json::from_str("1").unwrap();
        inv.commit_attack_fate(&mut weapon, &foe.subject, &pc.subject);
        let (event, effects, _) = inv.strike(&mut foe, &mut pc, &weapon, 0, None);
        assert_eq!(event["outcome"], "Critical failure");
        assert_eq!(event["health_damage"], 0);
        let expected = critical::EXPLODE_WEAPON | critical::DESTROY_WEAPON | critical::DESTROY_AMMO;
        assert_eq!(effects.flags & expected, expected);
        assert_eq!(inv.character.fate_flags, 0);
    }

    #[test]
    fn fatal_melee_and_ranged_criticals_select_the_player_death_animation() {
        for skill in [2, 0] {
            let mut inv = Session::default();
            let mut foe = Target::new(
                Subject::Mobile(OriginalId {
                    kind: 2,
                    payload: [1; 16],
                }),
                (1, 0),
                None,
                Kind::Actor,
            );
            let mut pc = Target::new(Subject::Player, (0, 0), None, Kind::Actor);
            pc.actor(&inv.character, &inv.statistics());
            foe.stats = pc.stats.clone();
            foe.maximum = 100;
            let mut weapon = inv.weapon(None, &foe);
            weapon.skill = skill;
            weapon.bounds[0] = [200; 2];
            weapon.fate = Some(CriticalOutcome::Hit);
            let outcome = inv.strike(&mut foe, &mut pc, &weapon, 0, None).0;
            assert_eq!(outcome["outcome"], "Critical hit");
            assert!(inv.statistics().current_health <= 0);
            assert_eq!(
                inv.combat.player_death_anim,
                Some(match outcome["location"].as_str() {
                    Some("head") => 17,
                    Some("leg") => 19,
                    _ => 18,
                })
            );
        }
    }

    #[test]
    fn body_of_fire_unarmed_hit_applies_resisted_fire_to_actor_health() {
        let mut inv = Session::default();
        let mut attacker = Target::new(Subject::Player, (10, 10), None, Kind::Actor);
        let id = OriginalId {
            kind: 2,
            payload: [1; 16],
        };
        let mut defender = Target::new(Subject::Mobile(id), (11, 10), None, Kind::Actor);
        attacker.stats = Some(inv.statistics());
        defender.stats = attacker.stats.clone();
        defender.maximum = 200;
        defender.resistance[1] = 50;
        attacker.spell = 16;
        let mut fists = inv.weapon(None, &attacker);
        fists.hit = 1000;
        fists.critical[0] = -100;
        fists.bounds = [[0; 2]; 5];
        let result = inv.strike(&mut attacker, &mut defender, &fists, 0, None).0;
        assert_eq!(result["outcome"], "Hit");
        assert_eq!(result["damage"], json!([0, 0, 0, 8, 0]));
        assert_eq!(result["health_damage"], 8);
        assert_eq!(defender.hp, 8);
        assert_eq!(defender.fatigue, 0);
    }

    #[test]
    fn stock_attack_cost_at_speed_breakpoints() {
        for (speed, expected) in [
            (0, 8),
            (3, 7),
            (10, 5),
            (15, 3),
            (18, 2),
            (20, 2),
            (21, 2),
            (24, 2),
            (25, 1),
            (30, 1),
        ] {
            assert_eq!(attack_cost(speed), expected, "speed {speed}");
        }
    }

    #[test]
    fn stock_hit_chance_applies_strength_half_ac_and_master_range_exemption() {
        let inv = Session::default();
        let mut attacker = inv.statistics();
        attacker.attributes[0] = 8;
        attacker.attributes[5] = 9;
        let mut defender = attacker.clone();
        defender.armor_class = 31;
        let mut bow = Weapon {
            fate: None,
            skill: 0,
            strength: 10,
            hit: 3,
            id: None,
            cost: 4,
            range: 12,
            art: 0,
            ammo: Some((0, 1)),
            missile: None,
            bounds: [[0; 2]; 5],
            critical: [0; 2],
            chart: [0; 2],
            severity: [0; 2],
            damages_armor: false,
            uber: false,
            ignore_resistance: false,
            aptitude_failure: 0,
        };
        // CE skill_invocation_difficulty with effectiveness 75, AC penalty 11,
        // two missing ST (10), and three tiles past PE / 2 (15).
        let (chance, penalties) = hit_chance(75, &bow, &attacker, &defender, 7, 0);
        assert_eq!(chance, 42);
        assert!(penalties.perception);
        attacker.skills[0].training = 3;
        let (chance, penalties) = hit_chance(75, &bow, &attacker, &defender, 7, 0);
        assert_eq!(chance, 57);
        assert!(!penalties.perception);
        bow.skill = 2;
        assert_eq!(hit_chance(75, &bow, &attacker, &defender, 1, 50).0, 107);
    }
}
