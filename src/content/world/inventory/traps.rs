//! CE trap.c reads the Use SCR's file flags and the placed attachment's four counters.
use super::*;
use crate::content::script::{self, Attachment, Event, Script, TrapState};
use crate::content::vitals::Channel;
use abilities::{Aim, Method};
use casting::Kind;

#[derive(Clone)]
pub(in crate::content::world) struct Trap {
    handler: Arc<(Attachment, Script)>,
    pub(in crate::content::world) tile: Tile,
    object_flags: u32,
    flags: u32,
    difficulty: i32,
}

impl Trap {
    pub(in crate::content::world) fn from_handler(
        handler: &interaction::Handler,
        tile: Tile,
        object_flags: u32,
        difficulty: i32,
    ) -> Option<Self> {
        let pair = handler.as_ref()?.as_ref().ok()?;
        Some(Self {
            flags: pair.1.code().trap_flags()?,
            handler: pair.clone(),
            tile,
            object_flags,
            difficulty,
        })
    }

    pub(in crate::content::world) fn state(&self, scripts: &script::State) -> TrapState {
        scripts.traps.get(&self.handler.0.owner).copied().unwrap_or(
            if self.object_flags & 0x03000000 != 0 {
                TrapState::Discovered
            } else {
                TrapState::Armed
            },
        )
    }

    fn counters(&self, state: &script::State) -> [u8; 4] {
        std::array::from_fn(|i| {
            state
                .read(&self.handler.0, script::Slot::Counter(i as i32))
                .unwrap() as u8
        })
    }

    fn radius(&self) -> u32 {
        if self.flags & 0x80 != 0 {
            4
        } else if self.flags & 0x40 != 0 {
            2
        } else {
            u32::from(self.flags & 0x20 != 0)
        }
    }

    pub(in crate::content::world) fn report(&self, state: &script::State) -> Value {
        json!({"state":self.state(state),"script":self.handler.0.script,"flags":self.flags,"counters":self.counters(state),
            "source":crate::content::diagnostics::source(&self.handler.1.source),"tile":self.tile,"difficulty":self.difficulty})
    }

    fn mark(&self, w: &mut InteractiveWorld, state: TrapState) {
        w.cache.sync_spell_fx = true;
        w.cache
            .scripts
            .traps
            .insert(self.handler.0.owner.clone(), state);
        w.cache.inventory.revision += 1;
    }
}

pub(super) fn skill_roll(
    rng: &mut crate::random::Random,
    effectiveness: i32,
    penalty: i32,
    training: u32,
    modifiers: [i64; 3],
    reserved_roll: Option<u8>,
) -> (bool, bool) {
    let succeeds = |roll: u8| i64::from(penalty) + i64::from(roll) <= i64::from(effectiveness);
    let success = succeeds(reserved_roll.unwrap_or_else(|| 1 + rng.below(100) as u8));
    let chance = if success {
        i64::from(effectiveness / 2) + modifiers[1]
    } else {
        (i64::from((100 - effectiveness) / 2) + modifiers[2]).max(2)
    };
    let critical = (rng.below(100) as i64) < chance;
    (
        success || (!critical && training >= 3 && succeeds(1 + rng.below(100) as u8)),
        critical,
    )
}

impl SectorCache {
    fn trap_skill(
        &mut self,
        trap: &Trap,
        skill: usize,
        observer: Option<&casting::Target>,
    ) -> (bool, bool) {
        let player_stats;
        let stats = if let Some(stats) = observer.and_then(|t| t.stats.as_ref()) {
            stats
        } else {
            player_stats = self.inventory.statistics();
            &player_stats
        };
        let rank = stats.skills[skill];
        let pc = &self.inventory.character;
        let flags = observer.map_or(
            pc.critter_flags | self.inventory.rules.temporary_critter,
            |t| t.critter,
        );
        let disarm = skill == 15;
        let mut penalty = if disarm { trap.difficulty } else { 0 };
        if rank.training == 0 && flags & 4 == 0 {
            penalty += self
                .ambient
                .and_then(|(ambient, reference)| {
                    let anchor = project_world_tile(trap.tile, reference)?;
                    let base = if self.outdoor(trap.tile) {
                        ambient.outdoor
                    } else {
                        ambient.indoor
                    };
                    let color = lighting::point(self.light_emitters(), anchor, base);
                    Some(use_action::light_penalty(
                        flags,
                        observer.map_or(pc.critter_flags2, |t| t.critter2),
                        if observer.is_none() { pc.background } else { 0 },
                        color,
                    ))
                })
                .unwrap_or(0);
        }
        if flags & 0x80 != 0 {
            penalty += 30;
        }
        if disarm {
            penalty += if flags & 0x200 != 0 {
                50
            } else if flags & 0x100 != 0 {
                20
            } else {
                0
            };
        } else if observer.is_none()
            && self
                .inventory
                .equipped(EquipmentSlot::Shield)
                .is_some_and(|c| c.item.stats.name == 2866)
            && self.inventory.state.changes.values().any(|c| {
                c.place == Place::Owned(Owner::Player)
                    && c.item.category == 6
                    && c.item.stats.ammo_type == Some(2)
                    && c.item.stats.quantity.unwrap_or(0) > 0
            })
        {
            penalty += stats.aptitude.min(0);
        }
        let base = 4 * rank.level
            + if disarm && rank.level > 0 { 20 } else { 0 }
            + if stats.attributes[4] >= 20 { 10 } else { 0 };
        let effectiveness = if observer.is_none() {
            self.inventory.difficulty.adjust(base)
        } else {
            base
        }
        .clamp(0, 95);
        let modifiers = if observer.is_none() {
            self.inventory.rules.pick_modifiers()
        } else {
            [0; 3]
        };
        let (success, critical) = skill_roll(
            &mut self.inventory.skill_random,
            effectiveness,
            penalty,
            rank.training,
            modifiers,
            None,
        );
        if disarm && observer.is_none() && self.inventory.character.resolve_fate(Fate::DisarmTraps)
        {
            return (true, true);
        }
        (
            success && (disarm || trap.flags & 2 == 0 || rank.training >= 2),
            critical,
        )
    }

    pub(in crate::content::world) fn spot_player_trap(&mut self, trap: &Trap) -> bool {
        self.spot_trap(trap, None)
    }

    pub(super) fn spot_trap(&mut self, trap: &Trap, observer: Option<&casting::Target>) -> bool {
        let party = observer.is_none_or(|t| t.party);
        let state = trap.state(&self.scripts);
        let known = if party {
            state == TrapState::Discovered
        } else {
            trap.object_flags & 0x01000000 == 0
        };
        if !state.armed() || known {
            return false;
        }
        let detected =
            self.player_spell_flags() & 0x100 != 0 || self.trap_skill(trap, 7, observer).0;
        if detected && party {
            self.sync_spell_fx = true;
            self.scripts
                .traps
                .insert(trap.handler.0.owner.clone(), TrapState::Discovered);
            self.inventory.revision += 1;
        }
        detected
    }
}

impl InventoryReader {
    // CE trap_known_set unhides a floor raster. A trap attached to an
    // object instead uses the looping spotted slot until use or disarm.
    pub(super) fn spotted_trap_effects(
        &mut self,
        w: &mut InteractiveWorld,
    ) -> Vec<(Option<WorldOrder>, i32)> {
        if !w
            .cache
            .scripts
            .traps
            .values()
            .any(|s| *s == TrapState::Discovered)
        {
            return Vec::new();
        }
        let visible: Vec<_> = w
            .cache
            .active
            .iter()
            .flat_map(|sector| w.cache.entries[sector].0.interactions.keys())
            .filter_map(|&key| {
                if !w.discovered_object_trap(key) {
                    return None;
                }
                let trap = self.object_trap(w, key).ok()??;
                let script = trap.handler.0.script;
                matches!(script, 30005 | 30006).then_some((key, (script - 30000) * 10 + 2))
            })
            .collect();
        visible
            .into_iter()
            .map(|(key, entry)| {
                let id = (Some(key), spell_fx::trap_key(entry));
                if !w.cache.effects.contains_key(&id) {
                    self.trap_effect(w, entry, Aim::Object(key));
                }
                id
            })
            .collect()
    }

    fn trap_effect(&mut self, w: &mut InteractiveWorld, entry: i32, aim: Aim) {
        let key = match aim {
            Aim::Object(key) => Some(key),
            Aim::Player => None,
            _ => return,
        };
        let result =
            spell_fx::Definition::from_table(&mut self.vfs, "rules/trapeyecandy.mes", entry)
                .and_then(|effect| {
                    if let Some(def) = effect {
                        w.play_spell_effect(
                            &mut self.vfs,
                            &mut self.frames,
                            &def,
                            key,
                            w.cache.effect_time,
                            if entry % 10 == 2 {
                                spell_fx::Cue::Silent
                            } else {
                                spell_fx::Cue::Forward
                            },
                        )?;
                    }
                    Ok(())
                });
        if let Err(error) = result {
            w.notice = Some(format!("TrapEyeCandy {entry}: {error}"));
        }
    }

    pub(in crate::content::world) fn step_on_trap(
        &mut self,
        w: &mut InteractiveWorld,
        trap: &Trap,
        actor: script::Actor,
    ) -> Result<(), String> {
        match actor {
            script::Actor::Player if !w.cache.collision_disabled && w.player_flags().0 & 6 == 0 => {
                w.cancel_player_route();
                self.use_trap(w, trap)?;
            }
            script::Actor::Npc(id, _) => {
                let Some(key) = w.actor_order(id) else {
                    return Ok(());
                };
                let aim = Aim::Object(key);
                let observer = self.target(w, aim)?;
                if observer.spell & 6 == 0 && !w.cache.spot_trap(trap, Some(&observer)) {
                    self.invoke_trap(w, trap, Some(aim))?;
                }
            }
            _ => {}
        }
        w.cache.activate(&w.cache.active.clone());
        Ok(())
    }
    pub(in crate::content::world) fn object_trap(
        &mut self,
        w: &InteractiveWorld,
        key: WorldOrder,
    ) -> Result<Option<Trap>, String> {
        let Some(target) = w.cache.target(key) else {
            return Ok(None);
        };
        let flags = w.cache.structure(key).map_or(0, |s| s.flags);
        Ok(match &target.action {
            interaction::Action::Container(id) => w.records(&mut self.vfs).container(*id)?.trap(),
            interaction::Action::Door(d) => Trap::from_handler(&d.on_use, target.tile, flags, 0),
            interaction::Action::SceneryUse(pair) => {
                Trap::from_handler(&Some(Ok(pair.clone())), target.tile, flags, 0)
            }
            _ => None,
        })
    }

    pub(in crate::content::world) fn invoke_trap(
        &mut self,
        w: &mut InteractiveWorld,
        trap: &Trap,
        triggerer: Option<Aim>,
    ) -> Result<bool, String> {
        if !trap.state(&w.cache.scripts).armed() {
            return Ok(true);
        }
        let (a, script) = &*trap.handler;
        let run_default = if (30000..=30007).contains(&a.script) {
            let [min, max, link, spell] = trap.counters(&w.cache.scripts);
            let channel = match a.script {
                30001 | 30003 => Some(Channel::Normal),
                30002
                    if w.cache
                        .active
                        .iter()
                        .flat_map(|s| &w.cache.entries[s].0.floor_traps.sources)
                        .any(|(t, id)| *id == link && w.in_script_vicinity(trap.tile, *t)) =>
                {
                    Some(Channel::Normal)
                }
                30004 => Some(Channel::Fire),
                30005 => Some(Channel::Electrical),
                30006 => Some(Channel::Poison),
                _ => None,
            };
            let radius = trap.radius();
            let near = |tile: Tile| {
                tile.0
                    .abs_diff(trap.tile.0)
                    .max(tile.1.abs_diff(trap.tile.1))
                    <= radius
            };
            let victims: Vec<_> = if radius == 0 {
                triggerer.into_iter().collect()
            } else {
                w.cache
                    .player
                    .as_ref()
                    .filter(|p| near(p.tile()))
                    .map(|_| Aim::Player)
                    .into_iter()
                    .chain(
                        w.cache
                            .active_actors
                            .keys()
                            .filter(|k| near((k.1.2, k.1.1)))
                            .map(|k| Aim::Object(*k)),
                    )
                    .collect()
            };
            if radius == 0 && victims.is_empty() || a.script == 30007 {
                return Ok(false);
            }
            let mut targets = Vec::new();
            for aim in victims {
                if let Aim::Object(key) = aim
                    && let Some((actor, _)) = w.cache.npc(key)
                {
                    self.prepare_gear(w, actor.id)?;
                }
                let target = self.target(w, aim)?;
                if target.kind == Kind::Actor {
                    targets.push((aim, target));
                }
            }
            // A spell may destroy the attachment and invoke its trap again.
            if trap.flags & 4 != 0 {
                trap.mark(w, TrapState::Triggered);
            }
            // CE trap_script_execute: one trigger overlay, then the authored
            // victim slot for each target, independent of damage resistance.
            let eye = (a.script - 30000) * 10;
            if matches!(a.script, 30005 | 30006)
                && let Some(aim) = triggerer
            {
                self.trap_effect(w, eye, aim);
            }
            for (aim, mut target) in targets {
                if let Some(ch) = channel {
                    w.cache.inventory.trap_damage(&mut target, ch, min, max);
                }
                if matches!(a.script, 30005 | 30006) {
                    self.trap_effect(w, eye + 1, aim);
                }
                if spell != 0 || a.script == 30000 {
                    // A resisted or ineligible spell still consumes the original trap.
                    if let Err(reason) = self.run_program(
                        w,
                        spell.into(),
                        aim,
                        w.cache.effect_time,
                        true,
                        Method::Trap(trap.tile),
                    ) {
                        w.notice = Some(format!("Trap spell {spell}: {reason}"));
                    }
                }
            }
            false
        } else {
            let actor = match triggerer {
                Some(Aim::Player) => script::Actor::Player,
                Some(Aim::Object(k)) => w.cache.npc(k).map_or(script::Actor::None, |(r, _)| {
                    script::Actor::Npc(r.id, r.prototype.as_ref().map(|p| p.defaults.object_name))
                }),
                _ => script::Actor::None,
            };
            let mut staged = w.cache.scripts.clone();
            let from = triggerer.and_then(|aim| self.target(w, aim).ok().map(|t| t.tile));
            let result = script
                .execute_in(
                    &mut self.vfs,
                    &script::Invocation {
                        attachment: a,
                        triggerer: actor,
                        position: 0,
                        hour: w.cache.hour,
                        locations: [from, Some(trap.tile)],
                        follows_player: None,
                        npc_flags: None,
                        met: None,
                    },
                    &mut staged,
                )
                .map_err(|e| format!("{}: {e}", script.source))?;
            let script::Outcome::Return { run_default } = result.outcome else {
                return Err("Unexpected trap script outcome".into());
            };
            let effects = w.cache.inventory.commit_object_script(
                &mut self.vfs,
                &mut self.frames,
                &mut staged,
                &w.cache.scripts,
            )?;
            w.cache.replace_scripts(staged);
            effects.apply(w);
            if trap.flags & 4 != 0 {
                trap.mark(w, TrapState::Triggered);
            }
            run_default
        };
        w.cache.inventory.revision += 1;
        Ok(run_default)
    }

    pub(in crate::content::world) fn use_trap(
        &mut self,
        w: &mut InteractiveWorld,
        trap: &Trap,
    ) -> Result<bool, String> {
        if w.cache.spot_player_trap(trap) {
            w.ability.message = "You have spotted a trap!".into();
            return Ok(false);
        }
        let run_default = self.invoke_trap(w, trap, Some(Aim::Player))?;
        if !run_default {
            w.ability.message = "You triggered a trap!".into();
        }
        Ok(run_default)
    }

    pub(super) fn discovered_trap(
        &mut self,
        w: &InteractiveWorld,
        aim: Aim,
    ) -> Result<Trap, String> {
        let trap = match aim {
            Aim::Object(k) => self.object_trap(w, k)?.or_else(|| {
                let sector = tile_sector_id((k.1.2, k.1.1));
                w.cache
                    .entries
                    .get(&sector)?
                    .0
                    .floor_traps
                    .placed
                    .iter()
                    .find(|(_, _, raster)| raster.as_ref().is_some_and(|r| r.key == k))
                    .map(|(_, t, _)| t.clone())
            }),
            Aim::Tile(tile) if w.cache.active.contains(&tile_sector_id(tile)) => {
                w.cache.floor_trap(tile).cloned()
            }
            _ => None,
        }
        .ok_or("Select a discovered trap")?;
        if trap.state(&w.cache.scripts) != TrapState::Discovered {
            return Err("Select a discovered trap".into());
        }
        Ok(trap)
    }

    pub(super) fn disarm_trap(
        &mut self,
        w: &mut InteractiveWorld,
        aim: Aim,
    ) -> Result<(String, Value), String> {
        let trap = self.discovered_trap(w, aim)?;
        let stats = w.character_statistics();
        w.cache
            .inventory
            .combat
            .check(None, 4, stats.current_fatigue)?;
        let (success, critical) = w.cache.trap_skill(&trap, 15, None);
        if success {
            if critical
                && stats.skills[15].training >= 2
                && (30000..=30006).contains(&trap.handler.0.script)
            {
                let salvage = if trap.object_flags & 0x01000000 != 0 {
                    Some(if trap.counters(&w.cache.scripts)[3] != 0 {
                        15101
                    } else {
                        6047
                    })
                } else {
                    match trap.handler.0.script {
                        30001 => Some(6047),
                        30002 => Some(7038),
                        30003 => Some(7039),
                        30004 => Some(7041),
                        30005 => Some(7040),
                        30006 => Some(10065),
                        _ => None,
                    }
                };
                if let Some(id) =
                    salvage.and_then(|id| crate::prototype::BasicPrototypeId(id).serialized())
                    && let Err(reason) = w.grant_items(&mut self.vfs, id, 1)
                {
                    w.notice = Some(reason);
                }
            }
            trap.mark(w, TrapState::Disarmed);
        } else if critical {
            self.invoke_trap(w, &trap, Some(Aim::Player))?;
        }
        let spent = w.cache.inventory.pay_combat_ap(None, 4);
        w.cache.activate(&w.cache.active.clone());
        Ok((
            if success {
                "Trap disarmed"
            } else if critical {
                "Disarm failed and triggered the trap"
            } else {
                "Disarm failed"
            }
            .into(),
            json!({"skill":15,"success":success,"critical":critical,"trap":trap.report(&w.cache.scripts),"ap_spent":spent}),
        ))
    }
}

impl Session {
    fn trap_damage(&mut self, target: &mut casting::Target, channel: Channel, min: u8, max: u8) {
        if target.hp >= target.maximum
            || target.spell & 0x10000 != 0
            || target.object_flags & 0x00400001 != 0
            || target.critter2 & 0x200 != 0
            || channel == Channel::Poison && target.critter & 0x20000004 != 0
        {
            return;
        }
        let raw = i32::from(min.min(max))
            + self.skill_random.below(u64::from(min.abs_diff(max)) + 1) as i32;
        let change = self.damage_vital(
            target,
            channel,
            channel.after_resistance(raw, &target.resistance),
        );
        self.note_death(target, change, None);
    }
}

#[derive(Default)]
pub(in crate::content::world) struct FloorTraps {
    placed: Vec<(usize, Trap, Option<Raster>)>,
    sources: Vec<(Tile, u8)>,
}

impl FloorTraps {
    pub(in crate::content::world) fn prepare(
        loader: &mut SectorLoader,
        sector: Coordinates,
        room: &RoomOverview,
    ) -> (Self, Vec<scan::Issue>) {
        let mut traps = Self::default();
        let mut issues = Vec::new();
        let mut link = |tile, id, local: script::Local| {
            if id == 30007 {
                traps.sources.push((tile, local.counter_bytes()[2]));
            }
        };
        for s in &room.room.scenery {
            link(s.tile, s.use_script, s.use_local);
        }
        for p in &room.room.portals {
            link(p.placement.tile, p.use_script, p.use_local);
        }
        for wall in &room.room.walls {
            link(
                wall.placement.tile,
                wall.record.fields.use_script.unwrap_or_default(),
                wall.record.fields.use_local.unwrap_or_default(),
            );
        }
        for record in &room.traps {
            let result = (|| -> Result<(), Box<dyn std::error::Error>> {
                let (_, bytes) = crate::content::sector::read_static_prototype(
                    &mut loader.vfs,
                    record.prototype,
                )?;
                let (defaults, art, difficulty) =
                    objects::trap_prototype(&bytes, record.prototype)?;
                let fields = record.fields;
                let flags = fields.flags.or(defaults.flags).unwrap_or_default();
                if flags & 0x00800003 != 0 {
                    return Ok(());
                }
                let (x, y) = record.stored_tile.ok_or("Missing trap location")?;
                let tile = sector
                    .world_tile((x & 63) as u8, (y & 63) as u8)
                    .ok_or("Invalid trap location")?;
                let id = fields.use_script.or(defaults.use_script).unwrap_or(0);
                let local = fields.use_local.or(defaults.use_local).unwrap_or_default();
                if id == 30007 {
                    traps.sources.push((tile, local.counter_bytes()[2]));
                    return Ok(());
                }
                if id <= 0 {
                    return Ok(());
                }
                let owner = format!("{}/{}:{}", loader.map, sector.id().unwrap(), record.index);
                let handler = interaction::handler(&mut loader.vfs, &owner, Event::Use, id, local);
                if let Some(Err(e)) = &handler {
                    return Err(e.clone().into());
                }
                let Some(trap) = Trap::from_handler(
                    &handler,
                    tile,
                    flags,
                    record.difficulty.unwrap_or(difficulty),
                ) else {
                    return Err(format!("Trap record has unflagged Use script {id}").into());
                };
                traps.placed.push((record.index, trap, None));
                let raw = record.art_id.or(art).ok_or("Missing trap ART")?;
                let frame = mobile::prop_asset(
                    &mut loader.vfs,
                    &mut loader.frames,
                    &mut BTreeMap::new(),
                    17,
                    raw,
                )?;
                let offset = (
                    fields.offset_x.or(defaults.offset_x).unwrap_or(0),
                    fields.offset_y.or(defaults.offset_y).unwrap_or(0),
                );
                let center =
                    project_world_tile(tile, loader.reference).ok_or("Invalid trap projection")?;
                let anchor = (
                    center
                        .0
                        .checked_add(offset.0)
                        .ok_or("Trap offset overflow")?,
                    center
                        .1
                        .checked_add(offset.1)
                        .ok_or("Trap offset overflow")?,
                );
                let key = (
                    true,
                    crate::content::scenery::order(tile, offset, flags & 4 != 0, record.index),
                );
                let raster = Raster::new(key, &frame, anchor);
                if !within_overhang(raster.bounds, center) {
                    return Err("Trap art exceeds the sector overhang".into());
                }
                traps.placed.last_mut().unwrap().2 = Some(raster);
                Ok(())
            })();
            if let Err(e) = result {
                issues.push(scan::Issue::trap(
                    record.index,
                    record.prototype.0,
                    &e.to_string(),
                ));
            }
        }
        (traps, issues)
    }

    pub(in crate::content::world) fn visible<'a>(
        &'a self,
        state: &'a script::State,
    ) -> impl Iterator<Item = Raster> + 'a {
        self.placed.iter().filter_map(|(_, t, r)| {
            (t.state(state) == TrapState::Discovered)
                .then(|| r.clone())
                .flatten()
        })
    }
    pub(in crate::content::world) fn diagnostic(
        &self,
        record: usize,
        state: &script::State,
    ) -> Option<Value> {
        self.placed
            .iter()
            .find(|(i, _, _)| *i == record)
            .map(|(_, t, _)| t.report(state))
    }

    pub(in crate::content::world) fn visible_record(
        &self,
        record: usize,
        state: &script::State,
    ) -> Option<&Raster> {
        let (_, trap, raster) = self.placed.iter().find(|(i, _, _)| *i == record)?;
        (trap.state(state) == TrapState::Discovered)
            .then_some(raster.as_ref())
            .flatten()
    }
}

impl SectorCache {
    pub(in crate::content::world) fn floor_trap(&self, tile: Tile) -> Option<&Trap> {
        self.entries
            .get(&tile_sector_id(tile))?
            .0
            .floor_traps
            .placed
            .iter()
            .find_map(|(_, t, _)| (t.tile == tile && t.state(&self.scripts).armed()).then_some(t))
    }
}

impl InteractiveWorld {
    pub fn hovered_trap_discovered(&self) -> bool {
        self.cache
            .hover
            .is_some_and(|key| self.discovered_object_trap(key))
    }

    fn discovered_object_trap(&self, key: WorldOrder) -> bool {
        let Some(target) = self.cache.target(key) else {
            return false;
        };
        let owner = match &target.action {
            interaction::Action::Container(id) => id.key(),
            interaction::Action::Door(d) => match &d.on_use {
                Some(Ok(h)) if h.1.code().trap_flags().is_some() => h.0.owner.clone(),
                _ => return false,
            },
            interaction::Action::SceneryUse(h) if h.1.code().trap_flags().is_some() => {
                h.0.owner.clone()
            }
            _ => return false,
        };
        self.cache.scripts.traps.get(&owner).map_or_else(
            || {
                self.cache
                    .structure(key)
                    .is_some_and(|s| s.flags & 0x03000000 != 0)
            },
            |state| *state == TrapState::Discovered,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trap_identification_uses_the_scr_header() {
        for flags in [0u32, 4, 8, 0x100, 1, 2, 5, 0x82] {
            let mut header = [0; 64];
            header[48..52].copy_from_slice(&flags.to_le_bytes());
            let code = script::Code::decode(&header).unwrap();
            assert_eq!(code.trap_flags(), (flags & 3 != 0).then_some(flags));
        }
    }

    #[test]
    #[ignore = "requires the installed campaign maps and trap scripts"]
    fn installed_entangle_placements() {
        use crate::content::sector::{read_base_sector, read_static_prototype};
        use objects::AppearanceFields;
        let game = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut vfs = Vfs::from_game(game, crate::vfs::Policy::Ce).unwrap();
        let mut prototypes = Prototypes::default();
        let mut defaults = BTreeMap::new();
        let mut hits = BTreeSet::new();
        let mut hazards = BTreeMap::new();
        let mut sectors = 0;
        let mut containers = 0;
        let mut crash_chest = None;
        let mut cave_sectors = 0;
        for map in crate::content::maps::Catalog::load(&mut vfs).unwrap().maps {
            let mut check = |tile: Tile,
                             record: std::fmt::Arguments<'_>,
                             fields: AppearanceFields,
                             parent: AppearanceFields| {
                let id = fields.use_script.or(parent.use_script).unwrap_or_default();
                if map.id == 5000 && tile == (92999, 82591) {
                    eprintln!("Crash Site chest {record} Use SCR {id}");
                    crash_chest = Some(id);
                }
                if !(30000..=30006).contains(&id) {
                    return;
                }
                let counters = fields
                    .use_local
                    .or(parent.use_local)
                    .unwrap_or_default()
                    .counter_bytes();
                let crash = map.id == 5078
                    || (map.id == 5000
                        && tile.0.abs_diff(92958) <= 150
                        && tile.1.abs_diff(82592) <= 150);
                if matches!(map.id, 5002..=5004 | 5032) && matches!(id, 30005 | 30006) {
                    *hazards.entry((map.id, id, counters)).or_insert(0) += 1;
                }
                if crash || counters[3] == 51 {
                    eprintln!(
                        "{} {} {tile:?} {record} SCR {id} {counters:?}",
                        map.id, map.name
                    );
                }
                if counters[3] == 51 {
                    hits.insert((map.id, tile));
                }
            };
            let prefix = format!("maps/{}/", map.directory);
            // Some catalog entries have no sectors. Still check their mobiles.
            let has_sectors = vfs
                .paths_with_prefix(&prefix)
                .into_iter()
                .any(|path| path.ends_with(".sec"));
            let ids = if has_sectors {
                map.files(&mut vfs).unwrap().sectors
            } else {
                BTreeSet::new()
            };
            if map.id == 5078 {
                cave_sectors += ids.len();
            }
            for id in ids {
                let sector = Coordinates::from_id(id).unwrap();
                let (_, bytes) = read_base_sector(&mut vfs, &map.directory, sector).unwrap();
                let list =
                    objects::decode(&bytes).unwrap_or_else(|e| panic!("{} {id}: {e}", map.name));
                sectors += 1;
                let floors = list
                    .traps
                    .iter()
                    .map(|t| (t.index, t.prototype, t.stored_tile, t.fields));
                let scenery = list
                    .incomplete_scenery
                    .iter()
                    .map(|t| (t.index, t.prototype, t.stored_tile, t.fields));
                let placed = list
                    .portals
                    .iter()
                    .chain(&list.scenery)
                    .chain(&list.walls)
                    .map(|t| (t.index, t.prototype, Some(t.stored_tile), t.fields));
                for (index, proto, tile, fields) in floors.chain(scenery).chain(placed) {
                    let parent = defaults.entry(proto).or_insert_with(|| {
                        let (_, bytes) = read_static_prototype(&mut vfs, proto).unwrap();
                        let category = crate::prototype::decode_header(&bytes).unwrap().object_type;
                        objects::prototype_defaults(&bytes, proto, category)
                            .unwrap()
                            .appearance
                    });
                    if let Some((x, y)) = tile {
                        let tile = sector.world_tile((x & 63) as u8, (y & 63) as u8).unwrap();
                        check(
                            tile,
                            format_args!("{id}:{index} proto {}", proto.0),
                            fields,
                            *parent,
                        );
                    }
                }
            }
            for path in mobile::population::paths(&vfs, &map.directory) {
                let (_, bytes) = read_bounded(&mut vfs, &path, MAX_PROTOTYPE_BYTES).unwrap();
                let obj =
                    objects::decode_instance(&bytes).unwrap_or_else(|e| panic!("{path}: {e}"));
                if obj.category == 2 {
                    containers += 1;
                    let p = prototypes.get(&mut vfs, &obj).unwrap();
                    check(
                        obj.tile().unwrap(),
                        format_args!("{}", obj.id.key()),
                        obj.appearance(),
                        p.defaults.appearance,
                    );
                }
            }
        }
        eprintln!(
            "{sectors} sectors ({cave_sectors} Crash Site Cave), {containers} containers, {} Entangle sites",
            hits.len()
        );
        assert!(cave_sectors > 0);
        assert!(crash_chest.is_some());
        assert_eq!(
            hazards,
            BTreeMap::from([
                ((5002, 30006, [10, 50, 0, 0]), 2),
                ((5003, 30006, [10, 50, 0, 0]), 2),
                ((5004, 30006, [10, 50, 0, 0]), 3),
                ((5032, 30005, [5, 50, 0, 0]), 9),
                ((5032, 30005, [15, 25, 0, 0]), 2),
                ((5032, 30005, [20, 30, 0, 0]), 3),
                ((5032, 30006, [15, 30, 0, 0]), 1),
            ])
        );
        assert_eq!(
            hits,
            BTreeSet::from([
                (5003, (104, 108)),
                (5003, (105, 110)),
                (5003, (106, 112)),
                (5014, (67, 67))
            ])
        );
    }

    #[test]
    #[ignore = "uses the installed magical trap SCR and Harm spell"]
    fn installed_magical_trap_uses_the_attachment_spell() {
        let (mut w, mut reader) = npc::tests::scene_at("5002", Some((101, 78)), None);
        let tile = w.cache.player.as_ref().unwrap().tile();
        let spell = w
            .progression_rules()
            .spells
            .iter()
            .position(|s| s.name == "Harm")
            .unwrap();
        let h = interaction::handler(
            &mut reader.vfs,
            "fixture",
            Event::Use,
            30000,
            script::Local::new(0, (spell as u32) << 24),
        );
        let trap = Trap::from_handler(&h, tile, 0, 0).unwrap();
        let before = w.cache.inventory.character.fatigue_damage;
        reader
            .invoke_trap(&mut w, &trap, Some(Aim::Player))
            .unwrap();
        assert!(
            w.cache.inventory.character.health_damage > 0,
            "{:?}",
            w.notice
        );
        assert_eq!(w.cache.inventory.character.fatigue_damage, before);
    }

    #[test]
    fn m165_immunity_checks_current_constitution_on_writes() {
        let mut session = Session::default();
        session.character.base[2] = 19;
        let mut target = casting::Target::new(casting::Subject::Player, (0, 0), None, Kind::Actor);
        target.actor(&session.character, &session.statistics());
        assert_eq!(target.resistance[3], 75);
        session.trap_damage(&mut target, Channel::Poison, 100, 100);
        assert_eq!(target.poison, 25);
        session.change_vitals(&mut target, Channel::Poison, 2000);
        assert_eq!(session.statistics().poison_level, 1000);
        session.rules.temporary.push((
            crate::content::character::Adjustments::parse("cn +1")
                .unwrap()
                .into(),
            1,
        ));
        target.actor(&session.character, &session.statistics());
        assert_eq!(session.statistics().attributes[2], 20);
        assert_eq!(target.poison, 1000);
        session.trap_damage(&mut target, Channel::Poison, 100, 100);
        assert_eq!(target.poison, 0);
        assert!(session.character.poison_timer.is_none());
        session.rules.temporary.clear();
        session.character.base[2] = 20;
        target.actor(&session.character, &session.statistics());
        session.trap_damage(&mut target, Channel::Poison, 100, 100);
        assert_eq!(session.statistics().poison_level, 0);
        target.maximum = 100;
        for (resistance, expected) in [(0, 30), (33, 21), (95, 2)] {
            target.resistance[2] = resistance;
            let before = target.hp;
            session.trap_damage(&mut target, Channel::Electrical, 30, 30);
            assert_eq!(target.hp - before, expected);
            assert_eq!(target.poison, 0);
        }
    }

    #[test]
    fn m165_poison_trap_can_kill_without_direct_damage() {
        let mut inv = Session::default();
        let mut pc = casting::Target::new(casting::Subject::Player, (0, 0), None, Kind::Actor);
        pc.actor(&inv.character, &inv.statistics());
        pc.resistance = [0; 5];
        inv.change_vitals(&mut pc, Channel::Normal, 28);
        inv.trap_damage(&mut pc, Channel::Poison, 99, 99);
        assert_eq!(inv.combat.player_death_anim, None);
        inv.trap_damage(&mut pc, Channel::Poison, 1, 1);
        assert_eq!((pc.poison, pc.maximum, pc.hp), (100, 28, 28));
        assert_eq!(inv.character.health_damage, 28);
        assert_eq!(inv.combat.player_death_anim, Some(7));
        assert!(inv.character.poison_timer.is_none());
    }

    #[test]
    fn trap_damage_uses_the_authored_channel_and_actor_vitals() {
        let mut session = Session::default();
        let mut target = casting::Target::new(casting::Subject::Player, (0, 0), None, Kind::Actor);
        target.maximum = 50;
        target.resistance = [50; 5];
        session.trap_damage(&mut target, Channel::Fire, 20, 20);
        assert_eq!(session.character.health_damage, 10);
        session.trap_damage(&mut target, Channel::Poison, 8, 8);
        assert_eq!(session.character.base[24], 4);
        assert!(session.character.poison_timer.is_some());
        target.critter |= 0x20000000;
        session.trap_damage(&mut target, Channel::Poison, 20, 20);
        assert_eq!(session.character.base[24], 4);
        assert_eq!(session.character.health_damage, 10);
    }

    #[test]
    fn trap_training_rerolls_only_noncritical_failures() {
        let rng: crate::random::Random = serde_json::from_value(json!(1)).unwrap();
        let mut rolls = rng;
        let first = rolls.below(100) + 1;
        let critical = rolls.below(100) + 1;
        let second = rolls.below(100) + 1;
        assert!(second < first);
        let effect = second as i32;
        for (training, miss_adj, expected) in [
            (2, -100, (false, false)),
            (3, -100, (true, false)),
            (3, 100, (false, true)),
        ] {
            assert!(critical > 2);
            let mut stream = rng;
            assert_eq!(
                skill_roll(&mut stream, effect, 0, training, [0, 0, miss_adj], None),
                expected
            );
        }
    }

    fn chest_use(w: &mut InteractiveWorld, reader: &mut InventoryReader, key: WorldOrder) {
        w.approach_interaction(key, false);
        for tick in 0..50 {
            w.advance_player(Duration::from_millis(tick * 400), None);
            if reader.read_scenery(w) {
                return;
            }
        }
        panic!("Chest use did not arrive: {}", w.debug_navigation());
    }

    #[test]
    #[ignore = "requires installed Schuyler and Vendigroth traps"]
    fn installed_m165_floor_disarm() {
        for (map, tile) in [("5002", (99, 94)), ("5032", (2035, 1927))] {
            let (mut w, camera, mut r) =
                npc::tests::prepared_scene(map, Some((tile.0 + 1, tile.1)), None);
            w.start_placed_player().unwrap();
            w.prepare(&camera, (1280, 720), (0, 0)).unwrap();
            let trap = w.cache.floor_trap(tile).unwrap().clone();
            let aim = Aim::Tile(tile);
            assert!(r.disarm_trap(&mut w, aim).is_err());
            w.cache.inventory.character.spell_flags |= 0x100;
            assert!(w.cache.spot_player_trap(&trap));
            assert_eq!(trap.state(w.script_state()), TrapState::Discovered);
            let before = w.character_statistics();
            for (success, critical) in [(false, false), (true, false), (false, true)] {
                w.cache.inventory.character.tech_skills[3] = 5;
                let seed = (1..=512)
                    .find_map(|s| {
                        let seed = serde_json::from_value(json!(s)).unwrap();
                        w.cache.inventory.skill_random = seed;
                        (w.cache.trap_skill(&trap, 15, None) == (success, critical)).then_some(seed)
                    })
                    .unwrap();
                w.cache.inventory.skill_random = seed;
                let (_, result) = r.disarm_trap(&mut w, aim).unwrap();
                assert_eq!(result["success"], success);
                assert_eq!(result["critical"], critical);
                let now = w.character_statistics();
                if critical {
                    assert_eq!(trap.state(w.script_state()), TrapState::Triggered);
                    assert_eq!(now.poison_level > before.poison_level, map == "5002");
                    assert_eq!(now.current_health < before.current_health, map == "5032");
                } else {
                    assert_eq!(now.poison_level, before.poison_level);
                    assert_eq!(now.current_health, before.current_health);
                    if success {
                        assert_eq!(trap.state(w.script_state()), TrapState::Disarmed);
                        assert!(r.disarm_trap(&mut w, aim).is_err());
                        // Replay the same discovered attachment with a failed roll.
                        trap.mark(&mut w, TrapState::Discovered);
                    } else {
                        assert_eq!(trap.state(w.script_state()), TrapState::Discovered);
                    }
                }
            }
        }
    }

    #[test]
    #[ignore = "requires installed Schuyler chest, trap script and lockpick prototype"]
    fn installed_fate_lock_and_trap_resolve_independently() {
        let tile = (115, 87);
        let (mut w, camera, mut r) = npc::tests::prepared_scene("5003", Some(tile), None);
        w.start_placed_player().unwrap();
        w.prepare(&camera, (1280, 720), (0, 0)).unwrap();
        let id = parse_id("2:2af5249476bf154a94c4f82c47ab57fb").unwrap();
        let lock = abilities::LockId::Container(id);
        let key = w
            .cache
            .ordered
            .iter()
            .find(|r| w.lock_id(r.key) == Some(lock))
            .unwrap()
            .key;
        w.cache.inventory.character.base[20] = 2;
        w.set_fate(Fate::PickLocks, true).unwrap();
        w.set_fate(Fate::DisarmTraps, true).unwrap();
        assert!(r.disarm_trap(&mut w, Aim::Player).is_err());
        let tool = w
            .grant_items(
                &mut r.vfs,
                crate::prototype::SerializedPrototypeId(15104),
                1,
            )
            .unwrap();
        w.select_tool(tool["items"][0].as_str().unwrap()).unwrap();
        let aim = Aim::Object(key);
        assert!(r.accepts_aim(&w, w.ability.selected.unwrap(), aim));
        assert!(r.accepts_aim(&w, Method::Spell(1), aim));
        assert!(r.accepts_aim(&w, Method::Spell(34), aim));
        assert!(!r.accepts_aim(&w, Method::Spell(55), aim));
        w.ability.request = Some((Aim::Object(key), w.ability.selected.unwrap()));
        r.resolve_targeted_action(&mut w, Duration::ZERO);
        let attempt = w.ability.last.as_ref().unwrap();
        assert_eq!(attempt["critical"], true, "{attempt}");
        assert_eq!(attempt["outcome"], "success");
        assert!(Fate::DisarmTraps.active(w.fate_flags()));
        let trap = r.object_trap(&w, key).unwrap().unwrap();
        trap.mark(&mut w, TrapState::Discovered);
        assert!(r.accepts_aim(&w, Method::Skill(15), aim));
        let (_, outcome) = r.disarm_trap(&mut w, Aim::Object(key)).unwrap();
        assert_eq!(outcome["critical"], true);
        assert_eq!(outcome["success"], true);
        assert_eq!(trap.state(&w.cache.scripts), TrapState::Disarmed);
        assert!(!r.accepts_aim(&w, Method::Skill(15), aim));
        assert_eq!(w.fate_flags(), 0);
    }

    #[test]
    #[ignore = "requires installed Schuyler dungeon maps and trap scripts"]
    fn installed_schuyler_chest_traps() {
        for (map, tile, chest, disarm) in [
            (
                "5002",
                (100, 78),
                "2:86e4fc3367d7e84597df74899c4f07b2",
                false,
            ),
            (
                "5003",
                (114, 87),
                "2:2af5249476bf154a94c4f82c47ab57fb",
                true,
            ),
        ] {
            let at = (tile.0 + 1, tile.1);
            let (mut w, camera, mut reader) = npc::tests::prepared_scene(map, Some(at), None);
            w.start_placed_player().unwrap();
            w.prepare(&camera, (1280, 720), (0, 0)).unwrap();
            let id = parse_id(chest).unwrap();
            let key = w
                .cache
                .ordered
                .iter()
                .find(|r| w.lock_id(r.key) == Some(abilities::LockId::Container(id)))
                .unwrap()
                .key;
            let info = |w: &InteractiveWorld, r: &mut InventoryReader| {
                w.inspect_inventory(&mut r.vfs, chest).unwrap()["container"]["trap"].clone()
            };
            let trap = info(&w, &mut reader);
            assert_eq!(
                (trap["script"].as_i64(), trap["flags"].as_i64()),
                (Some(30006), Some(5))
            );
            assert_eq!(trap["counters"], json!([10, 50, 0, 0]));
            assert_eq!(trap["state"], "armed");
            let initial = w.cache.inventory.character.base[24];
            // A jam prevents use even on an authored NEVER_LOCKED chest.
            let lock = abilities::LockId::Container(id);
            w.cache.door_states.locks.entry(lock).or_default().jammed = Some(true);
            chest_use(&mut w, &mut reader, key);
            assert!(w.take_container_request().is_none());
            assert_eq!(info(&w, &mut reader)["state"], "armed");
            let change = w.cache.door_states.locks.entry(lock).or_default();
            change.jammed = Some(false);
            change.locked = Some(false);
            if disarm {
                w.cache.inventory.character.spell_flags |= 0x100;
            }
            chest_use(&mut w, &mut reader, key);
            assert!(w.take_container_request().is_none());
            if disarm {
                assert_eq!(info(&w, &mut reader)["state"], "discovered");
                assert_eq!(w.cache.inventory.character.base[24], initial);
                (w, reader) = npc::tests::scene_at(map, Some(at), Some(&w));
                reader.tick_magick(&mut w, 0, Duration::ZERO);
                let spotted = (Some(key), spell_fx::trap_key(62));
                assert!(w.cache.effects[&spotted].looping);
                w.cache.inventory.character.tech_skills[3] = 5;
                w.cache.inventory.skill_random = serde_json::from_value(json!(116)).unwrap();
                reader
                    .assign_hotkey(&mut w, 0, Some(HotkeyAbility::Skill(15)), None)
                    .unwrap();
                reader.activate_hotkey(&mut w, 0, false).unwrap();
                w.ability.request = Some((Aim::Object(key), w.ability.selected.unwrap()));
                assert!(reader.resolve_targeted_action(&mut w, Duration::ZERO));
                reader.tick_magick(&mut w, 0, Duration::ZERO);
                assert!(!w.cache.effects.contains_key(&spotted));
                assert_eq!(
                    info(&w, &mut reader)["state"],
                    "disarmed",
                    "{}",
                    w.ability.message
                );
                assert_eq!(w.cache.inventory.character.base[24], initial);
            } else {
                assert_eq!(info(&w, &mut reader)["state"], "triggered");
                assert!(w.cache.inventory.character.base[24] > initial);
                assert!(w.cache.inventory.character.poison_timer.is_some());
            }
            let poison = w.cache.inventory.character.base[24];
            (w, reader) = npc::tests::scene_at(map, Some(at), Some(&w));
            w.cache.activate(&[]);
            w.cache.activate(&[tile_sector_id(tile)]);
            chest_use(&mut w, &mut reader, key);
            assert_eq!(w.take_container_request().as_deref(), Some(chest));
            assert_eq!(w.cache.inventory.character.base[24], poison);
        }
    }

    #[test]
    #[ignore = "requires installed Vendigroth floor traps"]
    fn installed_floor_trap_stops_approach_and_damages_on_entry() {
        let at = (2056, 1990);
        let (mut w, camera, mut reader) = npc::tests::prepared_scene("5032", Some(at), None);
        w.start_placed_player().unwrap();
        w.prepare(&camera, (1280, 720), (0, 0)).unwrap();
        let sector = &w.cache.entries[&2080374816].0;
        let (_, trap, raster) = sector
            .floor_traps
            .placed
            .iter()
            .find(|(i, _, _)| *i == 91)
            .unwrap_or_else(|| panic!("Missing floor trap: {:?}", sector.report.structured_issues));
        let tile = trap.tile;
        let key = raster.as_ref().expect("Discovered trap artwork").key;
        assert_eq!(trap.handler.0.script, 30001);
        assert!(!w.cache.ordered.iter().any(|r| r.key == key));
        w.cache.inventory.character.basic_skills[7] = 5 | (2 << 6);
        w.cache.inventory.skill_random = serde_json::from_value(json!(116)).unwrap();
        w.walk_to_tile(tile, false).unwrap();
        for i in 0..50 {
            w.advance_player(Duration::from_millis(i * 500), None);
            reader.tick_tile_scripts(&mut w);
        }
        assert_eq!(
            w.cache.floor_trap(tile).unwrap().state(&w.cache.scripts),
            TrapState::Discovered
        );
        assert_ne!(w.cache.player.as_ref().unwrap().tile(), tile);
        assert!(w.cache.ordered.iter().any(|r| r.key == key));
        let hp = w.cache.inventory.character.health_damage;
        w.walk_to_tile(tile, false).unwrap();
        for i in 50..100 {
            w.advance_player(Duration::from_millis(i * 500), None);
            reader.tick_tile_scripts(&mut w);
        }
        assert_eq!(w.cache.player.as_ref().unwrap().tile(), tile);
        assert!(w.cache.inventory.character.health_damage > hp);
        assert!(w.cache.floor_trap(tile).is_none());
    }
}
