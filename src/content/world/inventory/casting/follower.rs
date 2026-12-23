//! Select an NPC's learned, direct-action spells from the installed AI lists.
use super::*;
use crate::content::character::progression::Investment;

mod action;
#[cfg(test)]
mod tests;
pub(in crate::content::world::inventory) use action::Cast;

const MIND_CONTROLLED: u32 = 0x08000000;

// Keep a fifth of the fatigue pool for incoming blows, upkeep and treatment.
// Only voluntary offence uses this reserve. Healing keeps its own preflight.
fn offensive_reserve(current: i64, maximum: i64, cost: i32) -> bool {
    current.saturating_sub(i64::from(cost)).saturating_mul(5) >= maximum
}

impl Session {
    fn direct_spell_score(&self, p: &Program, caster: &Target, target: &Target) -> Option<i64> {
        // Estimate with the target's effective resistance. Only Begin rolls a save.
        let resistance = if p.no_resist || p.technological {
            0
        } else {
            target.magick_resistance(p, false)
        };
        let mut damage = None;
        for component in &p.components {
            if let Operation::Vital {
                heal: false,
                channel,
                min,
                max,
                flags,
            } = &component.operation
                && !matches!(channel, Channel::Fatigue | Channel::Poison)
            {
                let amount = if has(flags, "scaled") {
                    scaled_vital(*min, *max, caster.aptitude)
                } else {
                    min.midpoint(*max)
                };
                let amount = target.vital_damage(
                    *channel,
                    amount,
                    resistance,
                    flags,
                    Some(&caster.subject),
                    self.difficulty,
                );
                damage = Some(damage.unwrap_or(0i32).saturating_add(amount));
            }
        }
        let hp = target.maximum.saturating_sub(target.hp);
        damage.map(|d| i64::from(d.min(hp)) * 100 / 4)
    }
}

// Earlier M170 checkpoints only saved a boolean. Absence of an override
// always follows the installed NPC record, including after a mod change.
pub(super) fn load_scheme<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<i32>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Manual(bool),
        Scheme(i32),
    }
    match Saved::deserialize(d)? {
        Saved::Manual(manual) => Ok(manual.then_some(0)),
        Saved::Scheme(id @ 0..=199) => Ok(Some(id)),
        Saved::Scheme(_) => Err(serde::de::Error::custom(
            "Invalid follower advancement scheme",
        )),
    }
}

impl InteractiveWorld {
    pub fn authored_follower_scheme(&self, key: &str) -> Option<i32> {
        let id = parse_id(key).ok()?;
        let (resident, _) = self.cache.npc(self.actor_order(id)?)?;
        if resident.id != id {
            return None;
        }
        let d = &resident.prototype.as_ref()?.defaults;
        Some(
            resident
                .instance()
                .field(91)
                .and_then(FieldValue::scalar)
                .map_or(d.level_scheme, |n| n as i32),
        )
    }

    pub fn advancement_scheme(&self, follower: Option<&str>) -> i32 {
        let inv = &self.cache.inventory;
        match follower {
            None => inv.character.level_scheme,
            Some(key) => inv
                .magick
                .actors
                .get(key)
                .and_then(|d| d.level_scheme)
                .or_else(|| self.authored_follower_scheme(key))
                .unwrap_or(0),
        }
    }

    fn managed_follower(
        &self,
        key: &str,
    ) -> Option<(OriginalId, Character, CharacterStatistics, i32)> {
        let id = parse_id(key).ok()?;
        let member = self.cache.scripts.followers.get(key)?;
        let inv = &self.cache.inventory;
        if member.forced || member.scripted || member.waiting || member.dead || inv.magick.down(id)
        {
            return None;
        }
        let (resident, _) = self.cache.npc(self.actor_order(id)?)?;
        if resident.id != id {
            return None;
        }
        let d = &resident.prototype.as_ref()?.defaults;
        let obj = resident.instance();
        let scheme = self.authored_follower_scheme(key)?;
        let flags = obj
            .field(128)
            .and_then(FieldValue::scalar)
            .or(d.npc_flags)
            .unwrap_or_default();
        if !self.progression_rules().has_scheme(scheme) || flags & (0x400 | 0x8000) != 0 {
            return None;
        }
        let (pc, stats) = inv.npc_vitals(id, d, &obj);
        (stats.current_health > 0
            && pc.spell_flags & (MIND_CONTROLLED | 0x4000) == 0
            && pc.critter_flags & 0x2000_800c == 0)
            .then_some((id, pc, stats, scheme))
    }

    /// None denotes an inspection-only member. Authored scheme IDs never change.
    pub fn follower_manual(&self, key: &str) -> Option<bool> {
        self.managed_follower(key)?;
        Some(self.advancement_scheme(Some(key)) == 0)
    }

    pub fn begin_follower_advancement(&mut self, key: &str) {
        self.cache.inventory.follower_purchases = parse_id(key).ok().map(|id| (id, Vec::new()));
    }

    /// Like CE auto_level_scheme_set this changes the selection only.
    pub fn select_advancement_scheme(
        &mut self,
        follower: Option<&str>,
        scheme: i32,
    ) -> Result<(), String> {
        if !self.progression_rules().scheme_names.contains_key(&scheme) {
            return Err("Unknown advancement scheme".into());
        }
        if let Some(key) = follower {
            let (_, _, _, authored) = self
                .managed_follower(key)
                .ok_or("Cannot manage this follower")?;
            if self.advancement_scheme(follower) == scheme {
                return Ok(());
            }
            self.cache
                .inventory
                .magick
                .actors
                .entry(key.to_owned())
                .or_default()
                .level_scheme = (scheme != authored).then_some(scheme);
            self.begin_follower_advancement(key);
        } else {
            self.cache.inventory.character.level_scheme = scheme;
        }
        self.cache.inventory.revision += 1;
        Ok(())
    }

    pub fn follower_refundable(&self, key: &str, purchase: Investment) -> bool {
        self.cache
            .inventory
            .follower_purchases
            .as_ref()
            .is_some_and(|(id, history)| id.key() == key && history.contains(&purchase))
    }

    pub fn invest_follower(
        &mut self,
        key: &str,
        purchase: Investment,
        undo: bool,
    ) -> Result<(), String> {
        let (id, mut pc, stats, _) = self
            .managed_follower(key)
            .ok_or("Cannot manage this follower")?;
        let inv = &mut self.cache.inventory;
        let actor = inv
            .magick
            .actors
            .get_mut(key)
            .filter(|d| d.level_scheme == Some(0))
            .ok_or("Follower is advancing automatically")?;
        let (_, history) = inv
            .follower_purchases
            .as_mut()
            .filter(|(who, _)| *who == id)
            .ok_or("Follower sheet changed")?;
        pc.invest_in_session(purchase, &inv.rules.progression, &stats, undo, history)?;
        actor.advancement = Some(pc.follower_profile());
        inv.revision += 1;
        Ok(())
    }
}

impl State {
    pub(in crate::content::world) fn controlled_orders(
        &self,
    ) -> impl Iterator<Item = (OriginalId, &FollowerOrders)> {
        self.active
            .iter()
            .filter(|a| !a.ending && a.caster.is_none())
            .flat_map(|a| {
                a.summons
                    .iter()
                    .filter(|s| s.spell_flags & MIND_CONTROLLED != 0)
                    .map(|s| (s.id, &s.orders))
                    .chain(a.bindings.iter().filter_map(|b| match b.target {
                        Subject::Mobile(id) if b.spell & MIND_CONTROLLED != 0 => {
                            Some((id, &b.orders))
                        }
                        _ => None,
                    }))
            })
    }

    fn controlled_orders_mut(&mut self, id: OriginalId) -> Option<&mut FollowerOrders> {
        for a in self
            .active
            .iter_mut()
            .filter(|a| !a.ending && a.caster.is_none())
        {
            if let Some(s) = a
                .summons
                .iter_mut()
                .find(|s| s.id == id && s.spell_flags & MIND_CONTROLLED != 0)
            {
                return Some(&mut s.orders);
            }
            if let Some(b) = a
                .bindings
                .iter_mut()
                .find(|b| b.target == Subject::Mobile(id) && b.spell & MIND_CONTROLLED != 0)
            {
                return Some(&mut b.orders);
            }
        }
        None
    }
}

impl InteractiveWorld {
    pub(in crate::content::world::inventory) fn follower_orders(
        &self,
        id: OriginalId,
    ) -> Option<&FollowerOrders> {
        self.cache
            .scripts
            .followers
            .get(&id.key())
            .filter(|f| !f.waiting && !f.dead)
            .map(|f| &f.orders)
            .or_else(|| {
                self.cache
                    .inventory
                    .magick
                    .controlled_orders()
                    .find(|(actor, _)| *actor == id)
                    .map(|(_, o)| o)
            })
    }

    pub(in crate::content::world::inventory) fn follower_orders_mut(
        &mut self,
        id: OriginalId,
    ) -> Option<&mut FollowerOrders> {
        self.cache
            .scripts
            .followers
            .get_mut(&id.key())
            .filter(|f| !f.waiting && !f.dead)
            .map(|f| &mut f.orders)
            .or_else(|| self.cache.inventory.magick.controlled_orders_mut(id))
    }
}

impl InventoryReader {
    pub(in crate::content::world::inventory) fn follower_cast(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        enemy: Option<OriginalId>,
        now: Duration,
    ) -> bool {
        self.npc_cast(w, id, enemy.map(Subject::Mobile), true, now)
    }

    pub(in crate::content::world::inventory) fn npc_cast(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        enemy: Option<Subject>,
        party: bool,
        now: Duration,
    ) -> bool {
        if w.cache.inventory.combat.actor_busy_for_spell(id, now) {
            return false;
        }
        let inv = &mut w.cache.inventory;
        if let Some(actor) = inv.magick.actors.get_mut(&id.key())
            && actor.cast_again > w.game_second
        {
            // A real-time cast (or an older save) can enter initiative
            // with up to eight game seconds of recovery still outstanding.
            if party && inv.combat.timed() {
                actor.cast_again = actor.cast_again.min(w.game_second.saturating_add(1));
            }
            return false;
        }
        let Some(Aim::Object(key)) = Self::subject_aim(w, &Subject::Mobile(id)) else {
            return false;
        };
        let Some((resident, _)) = w.cache.npc(key) else {
            return false;
        };
        let Some(d) = resident.prototype.as_ref().map(|p| &p.defaults) else {
            return false;
        };
        let packet = resident
            .instance()
            .field(130)
            .and_then(FieldValue::scalar)
            .unwrap_or(d.ai_packet);
        let npc_flags = resident
            .instance()
            .field(128)
            .and_then(FieldValue::scalar)
            .or(d.npc_flags)
            .unwrap_or(0);
        let Some(params) = w.progression_rules().ai_packets.get(&packet).copied() else {
            return false;
        };
        let Ok(caster) = self.target(w, Aim::Object(key)) else {
            return false;
        };
        let Some(stats) = caster.stats.as_ref() else {
            return false;
        };
        if stats.current_health <= 0
            || stats.current_fatigue <= 0
            || caster.critter & 0x70 != 0
            || w.cache
                .inventory
                .combat
                .check(Some(id), 4, stats.current_fatigue)
                .is_err()
        {
            return false;
        }
        if !party {
            // CE sub_4ABC70 / sub_4ABE20, unled combatants. The danger
            // source can be the PC, a companion or another hostile actor.
            let chance = if params[15] > 1 { 50 } else { 25 };
            if w.cache.inventory.skill_random.below(100) >= chance {
                return false;
            }
        }
        let can_cast = stats.attributes[4] >= 5
            && caster.spell & 0x11800 == 0
            && (party || stats.current_fatigue * 5 >= stats.max_fatigue);
        let choices: Vec<_> = w
            .progression_rules()
            .spells
            .iter()
            .enumerate()
            .take(if can_cast {
                stats.colleges.len() * 5
            } else {
                0
            })
            .filter_map(|(i, spell)| {
                let p = spell.program.as_ref().ok()?;
                // Keep unled NPCs on the bounded direct-action path.
                if p.maintain.is_some() && (!party || p.components.iter().any(|c| {
                    matches!(c.operation, Operation::Effect { id, .. } if !w.progression_rules().spell_effects.contains_key(&id))
                })) {
                    return None;
                }
                (stats
                    .colleges
                    .get(i / 5)
                    .is_some_and(|rank| *rank as usize > i % 5)
                    && spell
                        .willpower
                        .as_ref()
                        .is_ok_and(|wp| stats.attributes[6] >= *wp)
                    && (npc_flags & 0x40000 == 0 || stats.colleges[i / 5] as usize == i % 5 + 1)
                    && stats.current_fatigue > i64::from(caster.follower_spell_cost(i, p.cost).0)
                    && action::supported(p))
                .then(|| (i, p.clone()))
            })
            .collect();
        // CE mt_ai_populate prefers learned actions above half fatigue.
        // With no learned offensive action, even a fresh attacker can
        // select a charged item.
        if !party
            && (stats.current_fatigue * 2 <= stats.max_fatigue
                || !choices
                    .iter()
                    .any(|(_, p)| p.ai.contains_key("ai_offensive")))
            && let Some(aim) = enemy.as_ref().and_then(|s| Self::subject_aim(w, s))
            && let Ok(target) = self.target(w, aim)
            && self.offensive_consumable(w, &caster, target, now)
        {
            return true;
        }
        if choices.is_empty() {
            return false;
        }
        let combat = w.cache.inventory.combat.active();
        let allow =
            !combat || party && (w.cache.inventory.skill_random.below(100) as i32) < params[14];
        let mut patients = Vec::new();
        if party {
            patients.extend([Subject::Mobile(id), Subject::Player]);
            patients.extend(
                w.cache
                    .scripts
                    .followers
                    .iter()
                    .filter(|(_, f)| !f.waiting)
                    .filter_map(|(k, _)| parse_id(k).ok())
                    .filter(|other| *other != id)
                    .map(Subject::Mobile),
            );
        }
        patients.extend(enemy.iter().cloned());
        for subject in patients {
            let Some(aim) = Self::subject_aim(w, &subject) else {
                continue;
            };
            let Ok(target) = self.target(w, aim) else {
                continue;
            };
            let Some(patient) = &target.stats else {
                continue;
            };
            if patient.max_health <= 0 {
                continue;
            }
            let hp = 100 * patient.current_health / patient.max_health;
            let hostile = Some(&subject) == enemy.as_ref();
            if !hostile && !allow && hp > 30 {
                continue;
            }
            if !targeting::sees(w, caster.tile, target.tile, false) {
                continue;
            }
            let priorities = [
                (
                    "ai_resurrect",
                    !hostile && target.hp >= target.maximum && target.critter & 0x1000000 == 0,
                ),
                ("ai_healingheavy", !hostile && hp < 40),
                ("ai_healingmedium", !hostile && hp < 55),
                ("ai_curepoison", !hostile && target.poison > 0),
                (
                    "ai_healinglight",
                    !hostile && hp < if combat { 70 } else { 90 },
                ),
                ("ai_offensive", hostile),
            ];
            for (category, applicable) in priorities {
                if !applicable {
                    continue;
                }
                let spell = choices
                    .iter()
                    .filter(|(i, p)| {
                        if !p.ai.contains_key(category) || !action::valid_target(p, &caster, &target)
                            || hostile && !action::accepts_offense(w, id, &target, *i, p, stats.attributes[4]) {
                            return false;
                        }
                        if hostile && party && !offensive_reserve(stats.current_fatigue, stats.max_fatigue,
                            caster.follower_spell_cost(*i, p.cost).1) {
                            return false;
                        }
                        // CE permits White Necromancy on a patient at or below 30%
                        // even when the ordinary failure estimate is too high.
                        if *i / 5 == 12 && hp <= 30 || action::ai_accepts_spell(p, &caster, &target, &mut w.cache.inventory.skill_random) {
                            return true;
                        }
                        w.cache.inventory.combat.log_spell_rejection(json!({"event":"spell_rejected","reason":"failure_chance",
                            "caster":id.key(),"target":subject,"spell":i,"patient_hp":patient.current_health,
                            "max_hp":patient.max_health,"resistance":target.magick_resistance(p,false)}));
                        false
                    })
                    // Resolve equal priorities in favour of an opening
                    // debuff. No-stack excludes it from subsequent decisions.
                    .max_by_key(|(_, p)| (p.ai[category], p.maintain.is_some()));
                let Some((spell, program)) = spell else {
                    continue;
                };
                if hostile
                    && party
                    && let Some(score) = w
                        .cache
                        .inventory
                        .direct_spell_score(program, &caster, &target)
                    && score <= self.immediate_weapon_score(w, &caster, &target)
                {
                    return false;
                }
                let mut key = key;
                if let Some(dir) = npc::facing(caster.tile, target.tile)
                    && w.cache.inventory.magick.facing(id) != Some(dir)
                {
                    match self.place_actor_facing(w, id, key, caster.tile, caster.tile, dir) {
                        Ok(Some(facing_key)) => key = facing_key,
                        Ok(None) => return false,
                        Err(reason) => {
                            w.cache.inventory.combat.log_spell_rejection(json!({"event":"animation_unavailable","actor":id.key(),"reason":reason}));
                            return false;
                        }
                    }
                }
                self.start_follower_cast(
                    w,
                    key,
                    Cast::new(id, subject.clone(), *spell, category),
                    now,
                );
                return true;
            }
        }
        false
    }
}

impl InventoryReader {
    pub(in crate::content::world::inventory) fn advance_followers(
        &mut self,
        w: &mut InteractiveWorld,
    ) {
        let level = w.cache.inventory.character.base[17];
        let mut pending = Vec::new();
        for (key, member) in &mut w.cache.scripts.followers {
            let old = std::mem::replace(&mut member.leader_level, level);
            if old > 0
                && level > old
                && let Ok(id) = parse_id(key)
            {
                pending.push((id, old, member.waiting));
            }
        }
        for spawn in w
            .cache
            .inventory
            .magick
            .active
            .iter_mut()
            .flat_map(|r| &mut r.summons)
            .filter(|s| s.npc_flags & 0x8000 != 0)
        {
            let old = std::mem::replace(&mut spawn.leader_level, level);
            if old > 0 && level > old {
                pending.push((spawn.id, old, false));
            }
        }
        for (id, old, waiting) in pending {
            let inv = &w.cache.inventory;
            let visible = Self::subject_aim(w, &Subject::Mobile(id)).and_then(|aim| match aim {
                Aim::Object(key) => w.cache.npc(key),
                _ => None,
            });
            if waiting
                && visible.is_none_or(|(_, tile)| {
                    w.cache.player.as_ref().is_none_or(|p| {
                        p.tile().0.abs_diff(tile.0).max(p.tile().1.abs_diff(tile.1)) > 30
                    })
                })
            {
                continue;
            }
            let (mut pc, scheme) =
                if let Some(r) = visible.map(|(r, _)| r).or_else(|| inv.displaced_actor(id)) {
                    let Some(d) = r.prototype.as_ref().map(|p| &p.defaults) else {
                        continue;
                    };
                    (
                        npc_character(d, Some(&r.instance())),
                        r.instance()
                            .field(91)
                            .and_then(FieldValue::scalar)
                            .map_or(d.level_scheme, |n| n as i32),
                    )
                } else if let Some(spawn) = inv.magick.spawn(id)
                    && let Ok((_, d)) = spawn_defaults(&mut self.vfs, spawn.prototype)
                {
                    (npc_character(&d, None), d.level_scheme)
                } else {
                    continue;
                };
            inv.apply_actor_changes(id, &mut pc);
            let scheme = inv
                .magick
                .actors
                .get(&id.key())
                .and_then(|d| d.level_scheme)
                .unwrap_or(scheme);
            if let Some(profile) = pc.advance_as_follower(scheme, old, level, &inv.rules) {
                w.cache
                    .inventory
                    .magick
                    .actors
                    .entry(id.key())
                    .or_default()
                    .advancement = Some(profile);
                w.cache.inventory.revision += 1;
            }
        }
    }
}

/// Public HUD data uses the same actor statistics as spell targeting and combat.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct PartyPortrait {
    pub monstrous: bool,
    pub id: String,
    pub portrait: i32,
    pub interface_icon: Option<i32>,
    pub percent: [u32; 2],
    pub poison_level: i32,
    pub health: [i64; 2],
    pub fatigue: [i64; 2],
    pub colleges: [u32; 16],
    pub level: i32,
    pub tile: (u32, u32),
}

impl InventoryReader {
    pub fn party_portraits(&mut self, w: &InteractiveWorld) -> Vec<PartyPortrait> {
        let active = w
            .cache
            .scripts
            .followers
            .keys()
            .filter(|k| w.cache.scripts.following(k))
            .filter_map(|k| parse_id(k).ok());
        let summons = w
            .cache
            .inventory
            .magick
            .following_summons(&w.map, &w.cache.inventory.state);
        active
            .chain(
                w.cache
                    .inventory
                    .magick
                    .controlled_orders()
                    .map(|(id, _)| id),
            )
            .chain(summons.into_iter().map(|(id, _)| id))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|&id| !w.cache.inventory.magick.down(id))
            .filter_map(|id| {
                let aim = Self::subject_aim(w, &Subject::Mobile(id))?;
                let Aim::Object(k) = aim else {
                    return None;
                };
                let target = self.target(w, aim).ok()?;
                let portrait = if let Some((r, _)) = w.cache.npc(k) {
                    r.instance()
                        .field(77)
                        .and_then(FieldValue::scalar)
                        .map(|n| n as i32)
                        .or_else(|| Some(r.prototype.as_ref()?.defaults.portrait))?
                } else {
                    target.stats.as_ref()?.portrait
                };
                let stats = target.stats?;
                let pct = |v: i64, max: i64| (100 * v.max(0) / max.max(1)).clamp(0, 100) as u32;
                Some(PartyPortrait {
                    monstrous: target.critter & 0x2000_800c != 0,
                    id: id.key(),
                    portrait,
                    interface_icon: (portrait == 0)
                        .then(|| npc_portrait_icon(target.critter, stats.race)),
                    percent: [
                        pct(stats.current_health, stats.max_health),
                        pct(stats.current_fatigue, stats.max_fatigue),
                    ],
                    health: [stats.current_health, stats.max_health],
                    poison_level: stats.poison_level,
                    fatigue: [stats.current_fatigue, stats.max_fatigue],
                    colleges: stats.colleges,
                    level: stats.level,
                    tile: target.tile,
                })
            })
            .collect()
    }

    pub fn party_portrait_frame(
        &mut self,
        w: &InteractiveWorld,
        member: &PartyPortrait,
    ) -> Result<Arc<LoadedFrame>, String> {
        if let Some(id) = member.interface_icon {
            let path = w
                .progression_rules()
                .interface
                .get(&id)
                .ok_or_else(|| format!("Missing follower interface icon {id}"))?;
            self.frames
                .load(&mut self.vfs, path, 0, 0, false)
                .map_err(|e| e.to_string())
        } else {
            self.portrait(member.portrait)
        }
    }

    pub fn issue_follower_order(
        &mut self,
        w: &mut InteractiveWorld,
        key: &str,
        command: usize,
    ) -> Result<(), String> {
        use crate::content::script::party::Order;
        let id = parse_id(key)?;
        if w.follower_orders(id).is_none() || w.cache.inventory.magick.down(id) {
            return Err("This follower cannot accept the order".into());
        }
        if w.incapacity().is_some() {
            return Err("The player is incapacitated".into());
        }
        match command {
            0 | 1 => {
                w.follower_aim = Some((id, command == 1));
            }
            2 | 3 => {
                w.follower_orders_mut(id).unwrap().set_spacing(command == 3);
            }
            4 => {
                let member = w.follower_orders_mut(id).unwrap();
                member.clear_target();
                member.back_off = true;
            }
            5 => {
                if w.cache
                    .inventory
                    .magick
                    .controlled_orders()
                    .any(|(actor, _)| actor == id)
                {
                    return Err("Mind-controlled followers cannot wait".into());
                }
                w.cache.scripts.order(key, Order::Wait, false)?;
            }
            6 => {
                w.close_theft_inventory();
                w.check_actor_inventory(id)?;
                self.prepare_gear(w, id)?;
                w.container_request = Some(id);
            }
            _ => return Err("Unavailable follower command".into()),
        }
        Ok(())
    }
}
impl InteractiveWorld {
    pub fn target_selected_spell(&mut self, id: &str) -> Result<(), String> {
        if self.selected_spell().is_none() {
            return Err("Select a spell first".into());
        }
        self.target_active_actor(id)
    }

    pub fn target_selected_item(&mut self, id: &str) -> Result<(), String> {
        if !matches!(
            self.ability.selected,
            Some(crate::content::world::abilities::Method::ScriptItem(_))
        ) {
            return Err("Select a targeted item first".into());
        }
        self.target_active_actor(id)
    }

    fn target_active_actor(&mut self, id: &str) -> Result<(), String> {
        let key = self.active_npc(id)?;
        let raster =
            &self.cache.ordered[self.cache.raster_index(key).ok_or("Actor is inactive")?];
        if !self.cache.pointer_enabled(raster) || !self.cache.raster_revealed(raster) {
            return Err("Actor is unavailable for targeting".into());
        }
        if self.ability.casting.is_some() || self.ability.request.is_some() {
            return Err("An action is already pending".into());
        }
        if let Some(reason) = self.incapacity() {
            return Err(reason.into());
        }
        self.select_actor_target(key, false);
        Ok(())
    }

    pub fn select_party_actor(&mut self, id: &str, run: bool) {
        let Ok(id) = parse_id(id) else {
            return;
        };
        let Some(Aim::Object(key)) = InventoryReader::subject_aim(self, &Subject::Mobile(id))
        else {
            return;
        };
        self.select_actor_target(key, run);
    }

    fn select_actor_target(&mut self, key: WorldOrder, run: bool) {
        if self.ability.casting.is_some() {
            return;
        }
        if let Some(method) = self.cancel_route_keep_spell() {
            if let Some(reason) = self.incapacity() {
                self.ability.reject(method, reason);
            } else if matches!(
                method,
                crate::content::world::abilities::Method::PickLocks(_)
            ) {
                self.ability.reject(method, "Select a portal or container");
            } else {
                self.ability.request = Some((Aim::Object(key), method));
            }
        } else if self.incapacity().is_none() && !self.cache.inventory.combat.active() {
            self.approach_interaction(key, run);
        }
    }

    pub(in crate::content::world) fn complete_follower_order(
        &mut self,
        id: OriginalId,
        attack: bool,
        picked: Option<OriginalId>,
        tile: Option<Tile>,
    ) -> Result<(), String> {
        if self.follower_orders(id).is_none() || self.cache.inventory.magick.down(id) {
            return Err("Follower unavailable".into());
        }
        if attack {
            let foe = picked
                .filter(|actor| {
                    *actor != id
                        && self.follower_orders(*actor).is_none()
                        && self
                            .cache
                            .inventory
                            .magick
                            .flags(&Subject::Mobile(*actor))
                            .0
                            & 0x08000000
                            == 0
                        && !self.cache.inventory.magick.down(*actor)
                })
                .ok_or("Select a living opponent")?;
            let member = self.follower_orders_mut(id).unwrap();
            member.clear_target();
            member.attack = Some(foe);
        } else {
            let tile = tile.ok_or("Destination outside the world")?;
            if !collision::can_stand(SectorCache::player_cell(
                &self.cache.entries,
                &self.cache.door_states,
                tile,
            )) {
                return Err("Destination is blocked".into());
            }
            let member = self.follower_orders_mut(id).unwrap();
            member.clear_target();
            member.destination = Some(tile);
        }
        Ok(())
    }
}

impl InventoryReader {
    pub fn follower_statistics(
        &mut self,
        w: &InteractiveWorld,
        key: &str,
    ) -> Option<CharacterStatistics> {
        let id = parse_id(key).ok()?;
        let aim = Self::subject_aim(w, &Subject::Mobile(id))?;
        let Aim::Object(k) = aim else {
            return None;
        };
        let mut stats = self.target(w, aim).ok()?.stats?;
        if let Some((r, _)) = w.cache.npc(k) {
            stats.name = self.npc_name(r, true);
        }
        Some(stats)
    }
}
