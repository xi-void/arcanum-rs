//! Resolve the selected item or spell against the live target before committing its cost and effects.
use super::*;
use crate::content::character::PoisonTimer;
use abilities::{LockId, Method};
const DARK_SIGHT_BACKGROUND: i32 = 78;

/// Presentation data for the current item action. Zero complexity is neutral.
pub struct TargetedItem {
    pub complexity: i32,
    pub throw_art: Option<u32>,
    pub use_target: bool,
}

enum Incapacity {
    Fatigue,
    Other(&'static str),
}

impl Incapacity {
    fn reason(self) -> &'static str {
        match self {
            Self::Fatigue => "Unconscious from fatigue",
            Self::Other(reason) => reason,
        }
    }
}
pub(super) fn light_penalty(flags: u32, flags2: u32, background: i32, color: [u8; 3]) -> i32 {
    let penalty = 30 * (255 - i32::from(crate::shadow::grayscale(color))) / 255;
    let penalty = match flags & 0x780000 {
        n if n >= 0x400000 => penalty / 4,
        n if n >= 0x200000 => penalty / 3,
        n if n >= 0x100000 => penalty / 2,
        n if n >= 0x80000 => 2 * penalty / 3,
        _ => penalty,
    };
    if flags2 & 0x800 != 0 || background == DARK_SIGHT_BACKGROUND {
        30 - penalty
    } else {
        penalty
    }
}

impl Session {
    pub(super) fn available_mana(&self, item: &Item) -> i32 {
        item.stats
            .mana_store
            .saturating_sub(self.recharges.get(&item.id.key()).map_or(0, |e| e.spent))
            .max(0)
    }

    pub(super) fn item_report(&self, item: &Item, place: &Place, slot: Option<usize>) -> Value {
        let mut report = item.report(place, slot);
        if item.category == 5 {
            report["player_msr"] = json!(item.weapon_min_strength(
                self.aptitude(),
                self.equipped(EquipmentSlot::Shield).is_some()
            ));
        }
        if item.stats.mana_store > 0 {
            report["current_mana"] = json!(self.available_mana(item));
            report["mana_recharge_due"] =
                json!(self.recharges.get(&item.id.key()).map(|event| event.due));
        }
        report
    }

    fn pick_tool(&self, id: OriginalId) -> Result<&Item, String> {
        let change = self
            .state
            .changes
            .get(&id)
            .filter(|c| c.place == Place::Owned(Owner::Player))
            .ok_or("Lockpicks must be in your backpack")?;
        let item = &change.item;
        if item.category != 14
            || item.stats.equipment_flags.unwrap_or_default() & 2 == 0
            || item.flags & 0x180 != 0x180
        {
            return Err("This item cannot be used as lockpicks".into());
        }
        if !item_visible(item) || item.effective.appearance.use_script.unwrap_or_default() != 0 {
            return Err("Lockpick tool unavailable or requires a Use script".into());
        }
        Ok(item)
    }
}

impl InteractiveWorld {
    pub fn targeted_item(&self) -> Option<TargetedItem> {
        let method = self.ability.selected?;
        let id = match method {
            Method::Consumable(id)
            | Method::HealingKit(id)
            | Method::ScriptItem(id)
            | Method::PickLocks(id)
            | Method::Explosive(id) => id,
            _ => return None,
        };
        let item = &self.cache.inventory.state.changes.get(&id)?.item;
        Some(TargetedItem {
            complexity: item.stats.complexity.unwrap_or_default(),
            throw_art: item.inventory_art.filter(|_| item.use_is_throw()),
            // Only a live, accepted object pick can offer Use. Devices aim
            // at an impact location even when an actor supplied that location.
            use_target: !matches!(method, Method::Explosive(_))
                && self.ability_pointer_valid()
                && self.cache.hover.is_some(),
        })
    }

    pub fn select_tool(&mut self, id: &str) -> Result<(), String> {
        let id = parse_id(id)?;
        self.cancel_player_route();
        let method = Method::PickLocks(id);
        if let Err(reason) = self.cache.inventory.pick_tool(id) {
            self.ability.reject(method, &reason);
            return Err(reason);
        }
        self.ability.select(method);
        Ok(())
    }

    pub fn fatigue(&self) -> (i64, i64) {
        let stats = self.character_statistics();
        (stats.current_fatigue, stats.max_fatigue)
    }

    pub(in crate::content::world) fn unconscious(&self) -> bool {
        self.incapacity().is_some()
    }

    pub(in crate::content::world) fn incapacity(&self) -> Option<&'static str> {
        self.player_incapacity().map(Incapacity::reason)
    }

    /// True restricts the Use transaction to a self-applied fatigue restorative.
    pub(super) fn fatigue_restorer_only(&self, self_use: bool) -> Result<bool, String> {
        match self.player_incapacity() {
            None => Ok(false),
            Some(Incapacity::Fatigue) if self_use && !self.cache.inventory.combat.active() => {
                Ok(true)
            }
            Some(reason) => Err(reason.reason().into()),
        }
    }

    fn player_incapacity(&self) -> Option<Incapacity> {
        if self.script_state().ending_requested {
            return Some(Incapacity::Other("The campaign has ended"));
        }
        let stats = self.character_statistics();
        let (spell, critter) = self.player_flags();
        if stats.current_health <= 0 {
            Some(Incapacity::Other("You have died"))
        } else if spell & 0x10000 != 0 || critter & 0x60 != 0 {
            Some(Incapacity::Other("You are incapacitated"))
        } else if critter & 4 == 0 && stats.current_fatigue <= 0 {
            Some(Incapacity::Fatigue)
        } else {
            None
        }
    }

    pub fn ability_character(&self) -> Value {
        let pc = &self.cache.inventory.character;
        let stats = self.character_statistics();
        json!({"fate_points":pc.base[20],"fate_flags":pc.fate_flags,"pick_locks_points":stats.pick_locks.points,"pick_locks_training":stats.pick_locks.training,"pick_locks":stats.pick_locks,
            "magick":self.cache.inventory.magick.report(), "colleges":pc.colleges,"mastery":pc.mastery,"aptitude":stats.aptitude,"fatigue":stats.current_fatigue,
            "fatigue_damage":pc.fatigue_damage,"max_fatigue":stats.max_fatigue,"recovery_due":pc.recover_at,"poison":pc.base[24],"poison_timer":pc.poison_timer})
    }

    pub fn next_ability_second(&self) -> Option<u64> {
        self.cache
            .door_states
            .locks
            .values()
            .filter_map(|lock| lock.relock_at.first().copied())
            .chain(self.cache.scripts.next_call())
            .chain((!self.cache.scripts.spell_requests.is_empty()).then_some(self.game_second))
            .chain(self.fuse_deadline())
            .chain(
                self.cache
                    .door_states
                    .structures
                    .values()
                    .filter_map(|s| s.respawn),
            )
            .chain(self.cache.inventory.decay.values().copied())
            .chain(self.cache.inventory.encounter.due)
            .chain(self.cache.inventory.spell_deadline())
            .chain(self.cache.inventory.magick.next_recovery())
            .chain(self.cache.inventory.character.recover_at)
            .chain(
                self.cache
                    .inventory
                    .character
                    .poison_timer
                    .map(PoisonTimer::due),
            )
            .chain(
                self.cache
                    .inventory
                    .recharges
                    .values()
                    .map(|event| event.due),
            )
            .min()
    }

    pub fn update_ability_time(&mut self, now: u64) -> bool {
        self.game_second = now;

        let states = &mut self.cache.door_states;
        let old = states.structures.len();
        states
            .structures
            .retain(|_, v| v.respawn.is_none_or(|at| at > now));
        let respawn = states.structures.len() != old;
        let closed = states.expire_locks(now) || respawn;
        let inventory = &mut self.cache.inventory;
        let decayed = inventory.decay_debris(now);
        inventory.game_second = now;
        let mut changed = inventory.magick.recover(now);
        changed |= inventory.tick_actor_poison(now);
        let pc = &mut inventory.character;
        if pc.base[24] > 0 && pc.poison_timer.is_none() && inventory.statistics().current_health > 0
        {
            let pc = &mut inventory.character;
            PoisonTimer::synchronize(&mut pc.poison_timer, pc.base[24], now);
        }
        let pc = &mut inventory.character;
        if pc.poison_timer.is_some_and(|timer| timer.due() <= now) {
            let stats = inventory.statistics();
            let pc = &mut inventory.character;
            if stats.current_health > 0 {
                pc.base[24] = pc.base[24].clamp(0, 1000);
                let damage = pc.poison_timer.as_mut().unwrap().advance(
                    &mut pc.base[24],
                    stats.poison_recovery,
                    now,
                );
                if !inventory.combat.god_mode {
                    pc.health_damage = pc.health_damage.saturating_add(damage);
                }
            }
            if pc.base[24] == 0 || i64::from(pc.health_damage) >= stats.max_health {
                pc.poison_timer = None;
            }
            changed = true;
        }
        if inventory.character.fatigue_damage > 0 {
            inventory
                .character
                .recover_at
                .get_or_insert(now.saturating_add(80));
        }
        if let Some(due) = inventory.character.recover_at.filter(|due| *due <= now) {
            let ticks = (now - due) / 80 + 1;
            let heal = ticks
                .saturating_mul(inventory.statistics().heal_rate as u64)
                .min(i32::MAX as u64) as i32;
            let pc = &mut inventory.character;
            pc.fatigue_damage = pc.fatigue_damage.saturating_sub(heal).max(0);
            pc.recover_at =
                (pc.fatigue_damage > 0).then(|| due.saturating_add(ticks.saturating_mul(80)));
            changed = true;
        }
        inventory.recharges.retain(|_, event| {
            if event.due <= now {
                let ticks = (now - event.due) / 480 + 1;
                event.spent = event
                    .spent
                    .saturating_sub(ticks.saturating_mul(8).min(i32::MAX as u64) as i32);
                event.due = event.due.saturating_add(ticks.saturating_mul(480));
                changed = true;
            }
            event.spent > 0
        });
        inventory.revision += u64::from(changed || closed);
        if respawn || decayed {
            self.cache.activate(&self.cache.active.clone());
        }
        closed || changed || decayed
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Recharge {
    pub spent: i32,
    pub due: u64,
}

impl InventoryReader {
    pub fn inventory_art(
        &mut self,
        art: u32,
    ) -> Result<Arc<LoadedFrame>, Box<dyn std::error::Error>> {
        crate::content::inventory::inventory_frame(&mut self.vfs, &mut self.frames, Some(art))
    }

    pub fn resolve_targeted_action(&mut self, world: &mut InteractiveWorld, now: Duration) -> bool {
        if self.finish_theft_approach(world) {
            return true;
        }
        let (key, method, impact) = if let Some((key, method, due)) = world.ability.casting {
            if now < due {
                return false;
            }
            world.ability.casting = None;
            let key = if let Some(id) = world.ability.casting_actor.take() {
                let Some(aim) = Self::subject_aim(world, &super::casting::Subject::Mobile(id))
                else {
                    world
                        .ability
                        .reject(method, "Target has left the active map");
                    return true;
                };
                aim
            } else {
                key
            };
            (key, method, true)
        } else if let Some((key, method)) = world.ability.request.take() {
            (key, method, false)
        } else {
            return false;
        };
        let result = match (method, key) {
            (Method::HealingKit(id), aim) => {
                world.ability.selected = None;
                self.use_healing_kit(world, id, aim)
            }
            (Method::Skill(skill), aim) => {
                world.ability.selected = None;
                self.resolve_skill(world, skill, aim)
            }
            (Method::ScriptItem(id), aim) => {
                world.ability.selected = None;
                self.use_script_item(world, id, aim)
            }
            (Method::Explosive(id), aim) => {
                world.ability.selected = None;
                self.use_explosive(world, id, aim, now)
            }
            (Method::Consumable(id), aim) => {
                world.ability.selected = None;
                self.consume(world, id, aim, now)
            }
            (Method::Spell(id) | Method::Scroll(_, id), aim) => {
                self.run_program(world, id, aim, now, impact, method)
            }
            (Method::PickLocks(_), abilities::Aim::Object(key)) => {
                self.resolve_action(world, key, method)
            }
            _ => Err("Select a portal or container".into()),
        };
        self.sync_fatigue_poses(world, now);
        match result {
            Ok((message, result)) => {
                world.ability.message = message;
                world.ability.last = Some(result);
            }
            Err(e) => world.ability.reject(method, &e),
        }
        true
    }
    fn resolve_action(
        &mut self,
        world: &mut InteractiveWorld,
        key: WorldOrder,
        method: Method,
    ) -> Result<(String, Value), String> {
        let id = world
            .lock_id(key)
            .ok_or("Lock target is no longer available")?;
        let player = world
            .cache
            .player
            .as_ref()
            .ok_or("Player is unavailable")?
            .tile();
        let target = world.cache.target(key).ok_or("Target is unavailable")?;
        let tile = target.tile;
        let (original, difficulty, near, notify) = match &target.action {
            interaction::Action::Door(d) => {
                (d.flags, d.difficulty, d.within_reach(player), d.notify)
            }
            interaction::Action::Container(id) => {
                let c = world.records(&mut self.vfs).container(*id)?;
                if c.flags & (UNAVAILABLE | CLICK_THROUGH | 0x1000) != 0
                    || (method.is_skill() && c.prototype == 3023 + 20)
                {
                    return Err("Unavailable lock target".into());
                }
                let cell =
                    |t| SectorCache::player_cell(&world.cache.entries, &world.cache.door_states, t);
                (
                    c.subtype_flags,
                    c.difficulty,
                    collision::can_reach_container(player, tile, cell),
                    c.notify,
                )
            }
            _ => return Err("Select a portal or container".into()),
        };
        let flags = world.cache.door_states.flags(id, original);
        let stats = world.character_statistics();
        if let Some(reason) = world.incapacity() {
            return Err(reason.into());
        }
        let target = LockTarget {
            id,
            key,
            difficulty,
            flags,
            near,
        };
        let mut result = json!({"method":method,"target":id.label(),"difficulty":difficulty,"flags_before":flags,"fatigue_cost":0,"notify_npc":notify});
        let Method::PickLocks(tool) = method else {
            return Err("Expected lockpicks".into());
        };
        world
            .cache
            .inventory
            .combat
            .check(None, 4, stats.current_fatigue)?;
        let (message, success) = pick_lock(world, &target, &stats, tool, &mut result)?;
        if notify != 0
            && interaction::locked(flags, world.cache.hour)
            && let Some(s) = world.cache.structure(key).cloned()
        {
            self.notify_structure_guards(
                world,
                &s,
                crate::content::script::Actor::Player,
                combat::GuardNotice::PickLocks { success },
            );
        }
        result["ap_spent"] = json!(world.cache.inventory.pay_combat_ap(None, 4));
        result["flags_after"] = json!(world.cache.door_states.flags(id, original));
        world.cache.inventory.revision += u64::from(result["outcome"] != "casting");
        Ok((message.into(), result))
    }
}

struct LockTarget {
    key: WorldOrder,
    id: LockId,

    difficulty: i32,
    flags: u32,
    near: bool,
}

fn pick_lock(
    world: &mut InteractiveWorld,
    target: &LockTarget,
    stats: &CharacterStatistics,
    tool: OriginalId,
    result: &mut Value,
) -> Result<(&'static str, bool), String> {
    let LockTarget {
        id,
        key,
        difficulty,
        flags,
        near,
        ..
    } = *target;
    let locked = interaction::locked(flags, world.cache.hour);
    let pc = &world.cache.inventory.character;
    let now = world.game_second;
    if !near {
        return Err("Cannot reach the lock".into());
    }
    let inventory = &world.cache.inventory;
    let item = inventory.pick_tool(tool)?;
    let training = stats.pick_locks.training;
    let [_, hit, miss] = inventory.rules.pick_modifiers();
    let level = stats.pick_locks.level;
    let effectiveness = i64::from(stats.pick_locks.effectiveness);
    let mut penalty = if training == 3 && difficulty > 0 {
        difficulty / 2
    } else {
        difficulty
    } as i64
        - i64::from(item.stats.usage_bonus);
    let mut light = 0;
    if training < 2 && pc.critter_flags & 4 == 0 {
        let index = world
            .cache
            .ordered
            .binary_search_by_key(&key, |raster| raster.key)
            .map_err(|_| "Lock light sample is unavailable")?;
        let color = match world.cache.shades.get(index).map(PreparedShade::modulation) {
            Some(Modulation::Uniform(rgb)) => rgb,
            Some(Modulation::Unlit) => [255; 3],
            _ => return Err("Lock light sample is unavailable".into()),
        };
        light = i64::from(light_penalty(
            pc.critter_flags,
            pc.critter_flags2,
            pc.background,
            color,
        ));
    }
    penalty += light;
    if pc.critter_flags & 0x80 != 0 {
        penalty += 30;
    }
    penalty += if pc.critter_flags & 0x200 != 0 {
        50
    } else if pc.critter_flags & 0x100 != 0 {
        20
    } else {
        0
    };
    let [hp, adj, damage] = item.stats.hp;
    let maximum = i64::from(hp) + i64::from(adj);
    let condition = if maximum > 0 {
        50 * i64::from(damage).max(0) / maximum
    } else {
        0
    };
    result["skill"] = json!({"level":level,"training":training,"effectiveness":effectiveness,"tool":tool.key(),"tool_prototype":item.prototype,
                    "tool_source":super::super::super::diagnostics::source(&item.prototype_source),"tool_bonus":item.stats.usage_bonus,"difficulty_modifier":penalty,"light_penalty":light});
    let rng = &mut world.cache.inventory.skill_random;
    let roll = 1 + rng.below(100) as i64;
    let critical_roll = 1 + rng.below(100) as i64;
    let fated = world
        .cache
        .inventory
        .character
        .resolve_fate(Fate::PickLocks);
    let success = fated || roll + penalty <= effectiveness;
    let critical = fated
        || critical_roll
            <= if success {
                effectiveness / 2 + hit
            } else {
                ((100 - effectiveness) / 2 + condition + miss).max(2)
            };
    result["skill"]["roll"] = json!(roll);
    result["skill"]["critical_roll"] = json!(critical_roll);
    result["critical"] = json!(critical);
    if locked && result["notify_npc"] != 0 {
        result["guard_notice"] = json!({"loudness":"silent","failed":!success});
    }
    let message = if success {
        let change = world.cache.door_states.locks.entry(id).or_default();
        change.locked = Some(!locked);
        if locked {
            change.relock_at.insert(now.saturating_add(3600));
        }
        result["outcome"] = json!("success");
        if locked {
            "Picked the lock"
        } else {
            "Locked the target"
        }
    } else if critical && locked {
        let change = world.cache.door_states.locks.entry(id).or_default();
        change.jammed = Some(true);
        if flags & 2 == 0 {
            change.relock_at.insert(now.saturating_add(86400));
        }
        result["outcome"] = json!("jammed");
        "Critical failure — lock jammed"
    } else {
        result["outcome"] = json!("failed");
        "Lockpicking failed"
    };
    Ok((message, success))
}

impl Session {
    pub(super) fn charge_spell(
        &mut self,
        college: u32,
        base_cost: i32,
        fatigue: i64,
        now: u64,
        commit: bool,
    ) -> Result<(i32, i32), String> {
        if self.combat.god_mode {
            return Ok((0, 0));
        }
        let pc = &self.character;
        let cost = |mut n: i32| {
            if pc.race() == 1 {
                n = n.saturating_mul(2);
            }
            if n > 0 && (pc.critter_flags | self.rules.temporary_critter) & 0x80000000 != 0 {
                n = (n / 2).max(1);
            }
            n
        };
        let check = cost(base_cost);
        let charge = cost(if pc.mastery == Some(college) {
            let half = base_cost / 2;
            half + (half & 1)
        } else {
            base_cost
        });
        let (remaining, mana) =
            self.charge_spell_stores(None, check, charge, fatigue, now, commit)?;
        let pc = &mut self.character;
        if commit && remaining > 0 {
            pc.fatigue_damage = pc.fatigue_damage.saturating_add(remaining);
            pc.recover_at.get_or_insert(now.saturating_add(80));
        }
        Ok((remaining, mana))
    }

    pub(super) fn charge_spell_stores(
        &mut self,
        actor: Option<OriginalId>,
        check: i32,
        charge: i32,
        fatigue: i64,
        now: u64,
        commit: bool,
    ) -> Result<(i32, i32), String> {
        let stores: Vec<_> = EquipmentSlot::ALL
            .into_iter()
            .filter_map(|slot| {
                let item = &self.equipment_change(actor, slot)?.item;
                let key = item.id.key();
                let available = self.available_mana(item);
                (available > 0).then_some((key, available))
            })
            .collect();
        let available = stores.iter().map(|(_, v)| i64::from(*v)).sum::<i64>();
        if fatigue - (i64::from(check) - available).max(0) <= -15 {
            return Err("Not enough energy".into());
        }
        let mut remaining = charge;
        for (key, available) in stores {
            if remaining == 0 {
                break;
            }
            let used = remaining.min(available);
            if commit {
                self.recharges
                    .entry(key)
                    .or_insert(Recharge {
                        spent: 0,
                        due: now.saturating_add(480),
                    })
                    .spent += used;
            }
            remaining -= used;
        }
        let mana = charge - remaining;
        self.revision += u64::from(commit && mana > 0);
        Ok((remaining, mana))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fatigue_preflight_is_atomic_and_mastery_changes_the_actual_charge() {
        let mut inventory = Session::default();
        inventory.character.base[27] = 1;
        inventory.character.mastery = Some(0);
        assert!(inventory.charge_spell(0, 10, 5, 1, true).is_err());
        assert_eq!(inventory.character.fatigue_damage, 0);
        assert_eq!(inventory.character.recover_at, None);
        assert_eq!(inventory.charge_spell(0, 10, 6, 1, false).unwrap(), (12, 0));
        assert_eq!(inventory.character.fatigue_damage, 0);
        assert_eq!(inventory.character.recover_at, None);
        assert_eq!(inventory.charge_spell(0, 10, 6, 1, true).unwrap(), (12, 0));
        assert_eq!(inventory.character.recover_at, Some(81));
        inventory.character.critter_flags |= 0x80000000;
        assert_eq!(inventory.charge_spell(0, 10, 6, 20, true).unwrap(), (6, 0));
        assert_eq!(inventory.character.fatigue_damage, 18);
        assert_eq!(inventory.character.recover_at, Some(81));
    }
}
