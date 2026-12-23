//! A follower's throw-spell goal owns the caster until its EyeCandy finishes.
use super::*;

#[derive(Clone, Serialize, Deserialize)]
pub(in crate::content::world::inventory) struct Cast {
    pub(in crate::content::world::inventory) caster: OriginalId,
    target: Subject,
    spell: usize,
    category: String,
    marker: Duration,
    duration: Duration,
    age: Duration,
    committed: bool,
    #[serde(default)]
    party: bool,
    ap_spent: i32,
    #[serde(skip)]
    last: Option<Duration>,
}

impl Cast {
    pub(super) fn new(caster: OriginalId, target: Subject, spell: usize, category: &str) -> Self {
        Self {
            caster,
            target,
            spell,
            category: category.into(),
            marker: Duration::ZERO,
            duration: Duration::ZERO,
            age: Duration::ZERO,
            committed: false,
            party: false,
            ap_spent: 0,
            last: None,
        }
    }

    fn advance_clock(&mut self, now: Duration) {
        if let Some(last) = self.last.replace(now) {
            self.age = self
                .age
                .saturating_add(now.saturating_sub(last))
                .min(self.duration);
        }
    }

    pub(in crate::content::world::inventory) fn snapshot_clock(&mut self, now: Duration) {
        self.advance_clock(now);
        self.last = None;
    }

    pub(in crate::content::world::inventory) fn interruption(&self, reason: &str) -> Value {
        json!({"event":"spell_interrupted","caster":self.caster.key(),"target":self.target,
            "spell":self.spell,"committed":self.committed,"reason":reason})
    }

    pub(in crate::content::world::inventory) fn validate(
        &self,
        inv: &Session,
    ) -> Result<(), String> {
        let p = inv.program(self.spell)?;
        if !supported(&p)
            || !p.ai.contains_key(&self.category)
            || !matches!(self.target, Subject::Player | Subject::Mobile(_))
            || self.marker > self.duration
            || self.age > self.duration
            || self.committed && self.age < self.marker
            || !matches!(self.ap_spent, 0 | 4)
        {
            return Err("Invalid saved follower cast".into());
        }
        Ok(())
    }
}

pub(super) fn supported(p: &Program) -> bool {
    if p.maintain.is_some() {
        // Only single-target, reversible modifier programs. End removes
        // the run's bindings and the authored EyeCandy attachments.
        let paired = |effect, adding| {
            p.components.iter().any(|c| {
            matches!(c.operation, Operation::Effect { id, add, .. } if id == effect && add != adding)
        })
        };
        let phase = |adding| if adding { Phase::Begin } else { Phase::End };
        let modifier = p
            .components
            .iter()
            .any(|c| matches!(c.operation, Operation::Effect { add: true, .. }));
        return modifier
            && p.aggressive
            && p.no_stack
            && p.ai.contains_key("ai_offensive")
            && p.missile.is_none()
            && p.radius == 0
            && p.duration.is_none()
            && p.maintain_targets.is_empty()
            && p.cancels == 0
            && p.components.iter().all(|c| {
                if !c.apply.is_empty() || c.spell_flags != 0 {
                    return false;
                }
                match &c.operation {
                    Operation::Effect { id, add, .. } => {
                        c.phase == phase(*add) && paired(*id, *add)
                    }
                    Operation::Eye { add, play, .. } => {
                        c.phase == phase(*add)
                            && !has(play, "callback")
                            && !has(play, "end_callback")
                    }
                    _ => false,
                }
            });
    }
    p.missile.is_none()
        && !p.ai.is_empty()
        && p.components.iter().all(|c| {
            (matches!(c.phase, Phase::Begin | Phase::Callback)
                || c.phase == Phase::End && c.stuns() && p.duration.is_none())
                && c.apply.is_empty()
                && matches!(
                    c.operation,
                    Operation::Vital { .. } | Operation::Eye { add: true, .. }
                )
        })
}

pub(super) fn accepts_offense(
    w: &InteractiveWorld,
    caster: OriginalId,
    target: &Target,
    spell: usize,
    p: &Program,
    intelligence: i32,
) -> bool {
    let inv = &w.cache.inventory;
    if target.hp >= target.maximum
        || target.protected_from_damage(false)
        || target.incompatible(inv, spell, p)
        || target.reflects(p, &Subject::Mobile(caster))
    {
        return false;
    }
    if w.follower_orders(caster).is_some()
        && (!inv.combat.active()
            || target.party
            || target.spell & 0x0800_4000 != 0
            || !target.mobile().is_some_and(|id| {
                inv.combat.opposing_player(id) && w.follower_orders(id).is_none()
            }))
    {
        return false;
    }
    p.maintain.is_none()
        || inv
            .magick
            .active
            .iter()
            .filter(|run| {
                run.caster == Some(caster)
                    && !run.ending
                    && inv
                        .program(run.spell)
                        .is_ok_and(|program| program.maintain.is_some())
            })
            .count()
            < (intelligence.max(0) / 4) as usize
}

impl Target {
    // spell_cast_cost is the AI preflight. Begin rounds mastery and applies
    // fatigue limiting before drawing on the caster's worn mana stores.
    pub(in crate::content::world::inventory::casting) fn follower_spell_cost(
        &self,
        spell: usize,
        base: i32,
    ) -> (i32, i32) {
        use crate::content::magick::{Costs, racial_cost};
        let race = self.stats.as_ref().map_or(0, |s| s.race);
        let mastered = self.mastery == Some((spell / 5) as u32);
        let check = Costs {
            cast: base,
            maintain: None,
        }
        .for_caster(race, mastered)
        .cast;
        let half = base / 2;
        let cost = racial_cost(if mastered { half + (half & 1) } else { base }, race);
        let charge = if cost > 0 && self.critter & 0x80000000 != 0 {
            (cost / 2).max(1)
        } else {
            cost
        };
        (check, charge)
    }
}

pub(super) fn valid_target(p: &Program, caster: &Target, target: &Target) -> bool {
    target.object_flags & 3 == 0
        && p.disallowed_caster & caster.spell == 0
        && p.disallowed_critter & target.critter == 0
        && (p.disallowed_target | 0x800) & target.spell == 0
        && p.range
            >= caster
                .tile
                .0
                .abs_diff(target.tile.0)
                .max(caster.tile.1.abs_diff(target.tile.1))
        && target
            .matches_from(&p.targets, &caster.subject)
            .unwrap_or(false)
        && p.components.iter().all(|c| {
            target
                .matches_from(&c.targets, &caster.subject)
                .unwrap_or(false)
        })
}

/// CE sub_4AE720 consults magictech_cast_spell_fail_chance before queuing the
/// action. Actual saving throws (including Fate) only happen at Begin.
pub(super) fn ai_accepts_spell(
    p: &Program,
    caster: &Target,
    target: &Target,
    rng: &mut crate::random::Random,
) -> bool {
    if caster.subject == target.subject || p.technological || p.no_resist {
        return true;
    }
    let resistance = target.magick_resistance(p, false);
    if resistance >= 38 {
        return false;
    }
    let Some((stat, modifier)) = p.save else {
        return true;
    };
    if stat == 6 && target.attributes[6] >= 20 {
        return false;
    }
    let damaging = p
        .components
        .iter()
        .any(|c| matches!(c.operation, Operation::Vital { heal: false, .. }));
    let bonus = if damaging { 0 } else { resistance / 10 };
    let difficulty = target.attributes[stat]
        .saturating_add(modifier)
        .saturating_sub(bonus);
    difficulty <= 0 || 1 + rng.below(20) as i32 > difficulty
}

impl InventoryReader {
    // mt_ai.c sub_4CC930 enumerates charged item spells independently
    // of OIF_VALID_AI_ACTION. Restrict this path to single-use, direct
    // offensive food. The item must still be in the caster's inventory.
    pub(super) fn offensive_consumable(
        &mut self,
        w: &mut InteractiveWorld,
        caster: &Target,
        mut target: Target,
        now: Duration,
    ) -> bool {
        let Some(id) = caster.mobile().filter(|id| id.kind == 2) else {
            return false;
        };
        if !targeting::sees(w, caster.tile, target.tile, false) {
            return false;
        }
        let owner = w.actor_owner(id);
        let Ok(layout) = w
            .records(&mut self.vfs)
            .layout(&w.cache.inventory.state, &owner, None)
        else {
            return false;
        };
        for item in layout.items.into_values() {
            if item.category != 9
                || item.stats.spell_mana_store == 0
                || item.effective.appearance.use_script.unwrap_or_default() != 0
                || item.stats.complexity.unwrap_or_default() > 0
                    && caster.aptitude <= 0
                    && item.stats.effective_power(caster.aptitude) <= 0
            {
                continue;
            }
            let Some(spell) = item.stats.spells[0]
                .filter(|&n| n != 10000)
                .map(|n| n as usize)
            else {
                continue;
            };
            let Ok(p) = w.cache.inventory.program(spell) else {
                continue;
            };
            if !p.item_used
                || !p.aggressive
                || !p.ai.contains_key("ai_offensive")
                || p.duration.is_some()
                || !supported(&p)
                || !p.components.iter().any(|c| {
                    matches!(
                        c.operation,
                        Operation::Vital {
                            heal: false,
                            channel: Channel::Poison,
                            ..
                        }
                    )
                })
                || p.components.iter().any(|c| c.phase != Phase::Begin)
                || !valid_target(&p, caster, &target)
                || !ai_accepts_spell(&p, caster, &target, &mut w.cache.inventory.skill_random)
            {
                continue;
            }
            let cast = Cast::new(id, target.subject.clone(), spell, "ai_offensive");
            let before = target.poison;
            let key = item.id.key();
            let inv = &mut w.cache.inventory;
            let ap = inv.pay_combat_ap(Some(id), 4);
            inv.state.put(item, Place::Consumed, None);
            inv.revision += 1;
            self.apply_follower_begin(w, &cast, &mut target, (&p, caster.aptitude, 0), now);
            w.cache.inventory.combat.log(
                json!({"event":"consumed","caster":id.key(),"item":key,"target":target.subject,
                "spell":spell,"ap_spent":ap,"poison_before":before,"poison_after":target.poison}),
            );
            w.refresh_spell_state();
            return true;
        }
        false
    }

    pub(super) fn start_follower_cast(
        &mut self,
        w: &mut InteractiveWorld,
        key: WorldOrder,
        mut cast: Cast,
        now: Duration,
    ) {
        let entry = cast.spell as i32 * 10;
        let (marker, fx) = self.spell_eye(w, entry, Some(key), now, Cue::Forward);
        cast.party = w.follower_orders(cast.caster).is_some();
        cast.marker = marker;
        cast.duration = w
            .cache
            .effects
            .get(&(Some(key), entry))
            .map_or(Duration::ZERO, spell_fx::Playback::duration);
        cast.last = Some(now);
        cast.ap_spent = w.cache.inventory.pay_combat_ap(Some(cast.caster), 4);
        w.cache.inventory.combat.log(json!({"event":"spell_started","caster":cast.caster.key(),"target":cast.target,
            "spell":cast.spell,"game_second":w.game_second,"action_ms":marker.as_millis(),"duration_ms":cast.duration.as_millis(),"ap_spent":cast.ap_spent,"effect_error":fx.get("error")}));
        w.cache.inventory.combat.casts.push(cast);
        if marker.is_zero() {
            self.advance_follower_casts(w, now);
        }
    }

    pub(in crate::content::world::inventory) fn advance_follower_casts(
        &mut self,
        w: &mut InteractiveWorld,
        now: Duration,
    ) -> bool {
        if w.cache.inventory.combat.casts.is_empty() {
            return false;
        }
        let casts = std::mem::take(&mut w.cache.inventory.combat.casts);
        let mut changed = false;
        for mut cast in casts {
            let restore = cast.last.is_none();
            cast.advance_clock(now);
            let result = self.advance_cast(w, &mut cast, now, restore);
            match result {
                Ok(committed) if cast.age < cast.duration => {
                    changed |= committed;
                    w.cache.inventory.combat.casts.push(cast);
                }
                Ok(_) => {
                    changed = true;
                }
                Err(reason) => {
                    if let Some(key) = w.actor_order(cast.caster) {
                        w.cache.stop_effect(Some(key), cast.spell as i32 * 10);
                    }
                    let mut event = cast.interruption(&reason);
                    event["game_second"] = json!(w.game_second);
                    w.cache.inventory.combat.log(event);
                    changed = true;
                }
            }
        }
        changed
    }

    fn advance_cast(
        &mut self,
        w: &mut InteractiveWorld,
        cast: &mut Cast,
        now: Duration,
        restore: bool,
    ) -> Result<bool, String> {
        let key = w
            .actor_order(cast.caster)
            .ok_or("Caster left the active map")?;
        let mut caster = self.target(w, Aim::Object(key))?;
        if caster.unable() || caster.spell & 0x1800 != 0 || caster.object_flags & 3 != 0 {
            return Err("Caster is incapacitated or unavailable".into());
        }
        if restore && cast.age < cast.duration {
            let entry = cast.spell as i32 * 10;
            self.spell_eye(w, entry, Some(key), now, Cue::Silent);
            if let Some(fx) = w.cache.effects.get_mut(&(Some(key), entry)) {
                fx.configure(false, 0, cast.age);
            }
        }
        if cast.committed || cast.age < cast.marker {
            return Ok(false);
        }
        if cast.party && w.follower_orders(cast.caster).is_none() {
            return Err("Caster left the party".into());
        }

        let aim = Self::subject_aim(w, &cast.target).ok_or("Patient left the active map")?;
        let mut target = self.target(w, aim)?;
        let p = w.cache.inventory.program(cast.spell)?;
        if !valid_target(&p, &caster, &target)
            || cast.category == "ai_offensive"
                && !accepts_offense(
                    w,
                    cast.caster,
                    &target,
                    cast.spell,
                    &p,
                    caster.attributes[4],
                )
            || !targeting::sees(w, caster.tile, target.tile, false)
        {
            return Err("Target no longer qualifies or is out of sight or range".into());
        }
        let stats = caster
            .stats
            .as_ref()
            .ok_or("Caster statistics unavailable")?;
        if stats.attributes[4] < 5
            || stats
                .colleges
                .get(cast.spell / 5)
                .is_none_or(|rank| *rank as usize <= cast.spell % 5)
            || w.progression_rules()
                .spells
                .get(cast.spell)
                .is_none_or(|s| {
                    !s.willpower
                        .as_ref()
                        .is_ok_and(|wp| stats.attributes[6] >= *wp)
                })
        {
            return Err("Caster lost concentration".into());
        }
        let (check, charge) = caster.follower_spell_cost(cast.spell, p.cost);
        if stats.current_fatigue <= i64::from(check) {
            return Err("Insufficient fatigue".into());
        }
        let fatigue = stats.current_fatigue;
        let before = target.hp;
        let inv = &mut w.cache.inventory;
        let (fatigue_cost, mana) = if p.skip_begin_cost {
            (0, 0)
        } else {
            inv.charge_spell_stores(
                Some(cast.caster),
                check,
                charge,
                fatigue,
                w.game_second,
                true,
            )?
        };
        // Eight game seconds per wall second, but only one per completed round.
        let recovery = if cast.party && inv.combat.timed() {
            1
        } else {
            8
        };
        inv.magick
            .actors
            .entry(cast.caster.key())
            .or_default()
            .cast_again = w.game_second.saturating_add(recovery);
        inv.change_vitals(&mut caster, Channel::Fatigue, fatigue_cost);
        let self_cast = caster.subject == target.subject;
        if self_cast {
            target.fatigue = caster.fatigue;
        }
        let (passes, resistance) = saving_throw(cast.spell, &p, &target, self_cast, false, inv);
        if passes {
            self.apply_follower_begin(w, cast, &mut target, (&p, caster.aptitude, resistance), now);
        }
        cast.committed = true;
        w.cache.inventory.revision += 1;
        w.cache.inventory.combat.log(json!({"event":"spell","caster":cast.caster.key(),"target":cast.target,
            "spell":cast.spell,"category":cast.category,"self_cast":self_cast,"resisted":!passes,"game_second":w.game_second,
            "health_damage_before":before,"health_damage_after":target.hp,"max_hp":target.maximum,
            "fatigue_before":fatigue,"fatigue_cost":fatigue_cost,"item_mana_cost":mana,"ap_spent":cast.ap_spent,"ap_cost":if w.cache.inventory.combat.active(){4}else{0}}));
        Ok(true)
    }

    fn apply_follower_begin(
        &mut self,
        w: &mut InteractiveWorld,
        cast: &Cast,
        target: &mut Target,
        (p, aptitude, resistance): (&Program, i32, i32),
        now: Duration,
    ) {
        let mut binding = Binding::new(target.subject.clone());
        binding.resistance = resistance;
        binding.maximum = target.maximum;
        let mut callback = None;
        for c in p
            .components
            .iter()
            .filter(|c| c.phase == Phase::Begin || c.phase == Phase::End && c.stuns())
        {
            match &c.operation {
                Operation::Effect {
                    id,
                    count,
                    scaled,
                    add: true,
                } => {
                    binding.add_effect(*id, *count, *scaled, aptitude);
                }
                Operation::Vital { .. } => {
                    let applied = self.apply_actor_vital(
                        w,
                        target,
                        c,
                        aptitude,
                        resistance,
                        Some(&Subject::Mobile(cast.caster)),
                    );
                    if applied
                        && c.stuns()
                        && target.can_stun()
                        && let Ok((art, clip)) = self.prepare_stun(w, target)
                    {
                        w.begin_stun(target, &mut binding, art, clip);
                    }
                }
                Operation::Eye { index, play, .. } => {
                    let (effect, fx) = self.start_attachment(
                        w,
                        target.key,
                        cast.spell as i32 * 10 + index,
                        play,
                        now,
                        binding.visuals.last(),
                    );
                    if has(play, "callback") {
                        callback = Some((
                            effect
                                .as_ref()
                                .and_then(|v| v.until)
                                .unwrap_or(w.game_second),
                            Duration::from_millis(fx["duration_ms"].as_u64().unwrap_or(0)),
                        ));
                    }
                    if let Some(effect) = effect {
                        binding.visuals.push(effect);
                    }
                }
                _ => unreachable!("validated direct-action spell"),
            }
        }
        if callback.is_some() || binding.stun.is_some() || p.maintain.is_some() {
            w.cache.inventory.magick.active.push(Active {
                scroll: None,
                trap_origin: None,
                caster: Some(cast.caster),
                spell: cast.spell,
                bindings: vec![binding],
                summons: vec![],
                due: p
                    .maintain
                    .map(|(_, period)| w.game_second.saturating_add(period)),
                ticks: p.triggers,
                aptitude,
                callback: callback.map(|v| v.0),
                callback_left: callback.map(|v| v.1),
                ending: false,
                center: Some((w.map.clone(), target.tile)),
            });
            w.refresh_spell_state();
        }
    }
}
