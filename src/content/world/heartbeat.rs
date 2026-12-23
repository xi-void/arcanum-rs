//! First and recurring NPC callbacks are scheduled on active original mobiles.
//! The script, its local state and any requested object action commit together.
use super::*;
use crate::content::script::{
    Actor, ActorAction, Attachment, Event, HeartbeatContext, Invocation, Local, Outcome, Script,
    State, TimerMobile,
};
use crate::sector::objects::OriginalId;
use serde_json::{Value, json};

// CE ai_timeevent_process gates the heartbeat and the ensuing AI decision
// together (sub_4AD420). An awakened NPC must be able to walk its standpoint.
pub(super) const AI_RANGE: u32 = 30;

fn nearby(a: Tile, b: Tile) -> bool {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)) <= AI_RANGE
}

impl State {
    pub(super) fn heartbeat_attachment(
        &self,
        owner: String,
        event: Event,
        (authored, initial): (i32, Local),
    ) -> Option<Attachment> {
        let script = self
            .replacements
            .get(&owner)
            .and_then(|events| events.get(&event))
            .copied()
            .unwrap_or(authored);
        if script <= 0
            || self
                .detached
                .get(&owner)
                .is_some_and(|s| s.contains(&event))
        {
            return None;
        }
        Some(Attachment {
            owner,
            event,
            script,
            initial,
        })
    }
}

#[cfg(test)]
mod replay;

#[test]
fn only_a_deferred_heartbeat_wakes_on_entering_ai_range() {
    let mut pending = Pending {
        key: (
            true,
            crate::content::scenery::order((100, 100), (0, 0), false, 1),
        ),
        scripts: [(8, Local::default()); 2],
        wander: None,
        first: false,
        waiting_for_range: true,
        due: Duration::from_secs(5),
    };
    let now = Duration::from_secs(1);
    assert_eq!(pending.wait(now, (130, 69)), Duration::from_secs(4));
    assert!(pending.wait(now, (130, 70)).is_zero());
    pending.waiting_for_range = false;
    assert_eq!(pending.wait(now, (130, 70)), Duration::from_secs(4));
    assert!(pending.wait(pending.due, (131, 70)).is_zero());
}

#[test]
fn walking_retains_the_scheduled_callback_until_the_actor_leaves() {
    let id = OriginalId {
        kind: 2,
        payload: [7; 16],
    };
    let order = |tile| (true, crate::content::scenery::order(tile, (0, 0), false, 9));
    let next = order((64, 4));
    let mut scheduler = Scheduler::default();
    scheduler.activated.insert(id);
    let due = Duration::from_secs(5);
    scheduler.pending.insert(
        id,
        Pending {
            key: order((63, 4)),
            scripts: [(8, Local::default()); 2],
            wander: None,
            first: false,
            waiting_for_range: false,
            due,
        },
    );
    scheduler.actor_moved(id, Some(next));
    let pending = &scheduler.pending[&id];
    assert_eq!(
        (pending.key, pending.due, pending.first),
        (next, due, false)
    );
    assert!(scheduler.activated.contains(&id));
    scheduler.actor_moved(id, None);
    assert!(scheduler.pending.is_empty() && scheduler.activated.is_empty());
}

impl mobile::population::Resident {
    pub(super) fn script_name(&self) -> Option<u32> {
        let obj = self.instance();
        let proto = self.prototype.as_deref()?;
        let eff = mobile::population::Effective::new(&obj, Some(proto));
        (eff.appearance.spell_flags.unwrap_or(0) & 0x08000000 == 0).then(|| {
            obj.field(21)
                .and_then(crate::sector::objects::FieldValue::scalar)
                .unwrap_or(proto.defaults.object_name)
        })
    }
}

impl InteractiveWorld {
    pub(super) fn prepare_actor_vicinity(
        &self,
        program: &Script,
        owner: impl FnOnce() -> String,
        tile: Tile,
        staged: &mut State,
    ) {
        if program.code().loops_over_actors() {
            let actors = self.script_actor_vicinity(|at| self.in_script_vicinity(tile, at));
            staged.actor_vicinity = Some((owner(), actors));
        }
    }

    pub(super) fn prepare_script_vicinity(
        &self,
        program: &Script,
        at: Tile,
        staged: &mut State,
    ) -> Result<(), String> {
        if program.code().loops_over_scenery() {
            staged.scenery = Some(self.script_scenery_vicinity(at)?);
        }
        self.prepare_script_portals(program, at, staged);
        Ok(())
    }

    pub(super) fn prepare_script_portals(&self, program: &Script, at: Tile, staged: &mut State) {
        if program.code().loops_over_portals() {
            staged.portals = Some(
                self.cache
                    .ordered
                    .iter()
                    .filter(|row| self.in_script_vicinity(at, (row.key.1.2, row.key.1.1)))
                    .filter_map(|row| {
                        let target = self.cache.target(row.key)?;
                        let interaction::Action::Door(d) = &target.action else {
                            return None;
                        };
                        Some(d.script_target(self, row.key))
                    })
                    .take(100)
                    .collect(),
            );
        }
    }

    pub(super) fn script_scenery_vicinity(
        &self,
        tile: Tile,
    ) -> Result<crate::content::script::SceneryContext, String> {
        let mut vicinity = crate::content::script::SceneryContext::default();
        for s in self
            .cache
            .ordered
            .iter()
            .filter(|row| self.in_script_vicinity(tile, (row.key.1.2, row.key.1.1)))
            .filter_map(|row| self.cache.structure(row.key))
            .filter(|s| s.category == 3)
            .take(100)
        {
            let object = s.script_object(&self.map).ok_or("Missing scenery record")?;
            vicinity.names.push(s.fields.name.unwrap_or(0));
            vicinity.tiles.push(s.tile);
            vicinity.objects.push(object.invocation());
        }
        Ok(vicinity)
    }

    pub(super) fn player_script_context(&self) -> crate::content::script::PlayerContext {
        let tile = self.cache.player.as_ref().map(Player::tile);
        let vicinity =
            self.script_actor_vicinity(|at| tile.is_some_and(|pc| self.in_script_vicinity(pc, at)));
        let mut dead = BTreeSet::new();
        if self.character_statistics().current_health <= 0 {
            dead.insert("player".into());
        }
        for actor in &vicinity {
            if let Actor::Npc(id, _) = actor
                && (self.cache.inventory.magick.down(*id) || self.corpse_tile(*id).is_some())
            {
                dead.insert(id.key());
            }
        }
        crate::content::script::PlayerContext {
            tile,
            vicinity,
            dead,
        }
    }

    pub(super) fn script_actor_vicinity(&self, inside: impl Fn(Tile) -> bool) -> Vec<Actor> {
        self.cache
            .active_actors
            .keys()
            .filter_map(|&key| {
                let (r, tile) = self.cache.npc(key)?;
                (self.cache.simulates(tile) && inside(tile)).then(|| {
                    let flags = self.cache.inventory.magick.actor_spell_flags(r.id);
                    let name = (flags & 0x08000000 == 0).then(|| r.script_name()).flatten();
                    Actor::Npc(r.id, name)
                })
            })
            .chain(
                self.cache
                    .player
                    .as_ref()
                    .filter(|pc| inside(pc.tile()))
                    .map(|_| Actor::Player),
            )
            .take(100)
            .collect()
    }
}
struct Pending {
    key: WorldOrder,
    scripts: [(i32, Local); 2],
    wander: Option<Tile>,
    first: bool,
    waiting_for_range: bool,
    due: Duration,
}

impl Pending {
    fn wait(&self, now: Duration, pc: Tile) -> Duration {
        // A hidden placement skipped outside the AI radius should get its
        // first eligible check on approach, before the distant timer expires.
        if self.waiting_for_range && nearby(pc, (self.key.1.2, self.key.1.1)) {
            Duration::ZERO
        } else {
            self.due.saturating_sub(now)
        }
    }
}

struct Encounter {
    radius: u32,
    due: Duration,
}

#[derive(Default)]
pub(super) struct Scheduler {
    generation: Option<u64>,
    last_player: Option<Tile>,
    recorded_second: Option<u64>,
    random: crate::random::Random,
    activated: BTreeSet<OriginalId>,
    pending: BTreeMap<OriginalId, Pending>,
    programs: BTreeMap<i32, Result<Arc<Script>, String>>,
    encounters: BTreeMap<i32, Encounter>,
    history: std::collections::VecDeque<Value>,
}
impl Scheduler {
    fn program(&mut self, vfs: &mut Vfs, script: i32) -> Result<Arc<Script>, String> {
        self.programs
            .entry(script)
            .or_insert_with(|| {
                let mut program = Script::load(vfs, script)?;
                if let Some(radius) = program.heartbeat_range(vfs, script) {
                    self.encounters.insert(
                        script,
                        Encounter {
                            radius,
                            due: Duration::ZERO,
                        },
                    );
                }
                Ok(Arc::new(program))
            })
            .clone()
    }

    // A member just outside the trigger can see a shared activation flag
    // only after an in-range member runs. Order each configured group by
    // distance within its own slots, leaving other callbacks in place.
    fn order_encounters(
        &mut self,
        vfs: &mut Vfs,
        cache: &SectorCache,
        pc: Tile,
        due: &mut [OriginalId],
    ) {
        let mut groups = BTreeMap::<i32, Vec<usize>>::new();
        for (index, &id) in due.iter().enumerate() {
            let pending = &self.pending[&id];
            if !pending.first && self.encounters.is_empty() {
                continue;
            }
            let Some(attachment) =
                cache
                    .scripts
                    .heartbeat_attachment(id.key(), Event::Heartbeat, pending.scripts[1])
            else {
                continue;
            };
            let script = attachment.script;
            // Discover range rules before the first callback, including on
            // a reload inside the encounter. Dispatch reports load errors.
            if !self.programs.contains_key(&script) {
                let _ = self.program(vfs, script);
            }
            if self.encounters.contains_key(&script) {
                groups.entry(script).or_default().push(index);
            }
        }
        for slots in groups.into_values().filter(|slots| slots.len() > 1) {
            let mut members: Vec<_> = slots.iter().map(|&i| due[i]).collect();
            members.sort_by_key(|id| {
                let key = self.pending[id].key;
                pc.0.abs_diff(key.1.2).max(pc.1.abs_diff(key.1.1))
            });
            for (slot, id) in slots.into_iter().zip(members) {
                due[slot] = id;
            }
        }
    }

    pub(super) fn wander_goal(&self, id: OriginalId) -> Option<Tile> {
        self.pending.get(&id)?.wander
    }

    pub(super) fn actor_moved(&mut self, id: OriginalId, key: Option<WorldOrder>) {
        if let Some(key) = key {
            if let Some(pending) = self.pending.get_mut(&id) {
                pending.key = key;
            }
        } else {
            self.pending.remove(&id);
            self.activated.remove(&id);
        }
    }

    fn record(&mut self, record: Value) {
        if !self.history.contains(&record) {
            if self.history.len() >= 64 {
                self.history.pop_front();
            }
            self.history.push_back(record);
        }
    }
}
impl InteractiveWorld {
    pub fn heartbeat_report(&self) -> Value {
        json!({"scheduled":self.heartbeats.pending.len(),"recent":self.heartbeats.history})
    }
    pub fn heartbeat_wait(&self, now: Duration) -> Option<Duration> {
        let pc = self.cache.player.as_ref()?.tile();
        if self.cache.inventory.combat.timed() {
            return None;
        }
        let last = self.heartbeats.last_player;
        if self.heartbeats.generation != Some(self.cache.step)
            || (last != Some(pc)
                && self
                    .cache
                    .scripts
                    .standpoints
                    .values()
                    .filter_map(|pair| pair[0])
                    .any(|goal| nearby(pc, goal) != last.is_some_and(|at| nearby(at, goal))))
        {
            return Some(Duration::ZERO);
        }
        self.heartbeats
            .pending
            .values()
            .map(|p| p.wait(now, pc))
            .min()
    }
    fn record_active_sectors(&mut self) {
        let second = self.cache.scripts.game_second;
        let history = &mut self.cache.scripts.recent_ai_sectors;
        history.retain(|_, sectors| {
            sectors.retain(|_, last| second.checked_sub(*last).is_some_and(|age| age < 3));
            !sectors.is_empty()
        });
        history.entry(self.map.clone()).or_default().extend(
            self.cache
                .simulation
                .as_ref()
                .unwrap_or(&self.cache.active)
                .iter()
                .map(|&id| (id, second)),
        );
        self.heartbeats.recorded_second = Some(second);
    }

    fn register_heartbeats(&mut self, now: Duration) -> BTreeSet<u64> {
        if self.heartbeats.generation == Some(self.cache.step) {
            return BTreeSet::new();
        }
        let history = self.cache.scripts.recent_ai_sectors.get(&self.map);
        let settle: BTreeSet<_> = self
            .cache
            .simulation_sectors()
            .iter()
            .copied()
            .filter(|id| {
                history
                    .and_then(|m| m.get(id))
                    .and_then(|last| self.cache.scripts.game_second.checked_sub(*last))
                    .is_none_or(|age| age >= 3)
            })
            .collect();
        self.heartbeats.generation = Some(self.cache.step);
        let mut present = BTreeSet::new();
        // Keep initially-off actors eligible for their activating callback. Once
        // an actor moves, its live placement owns the callback on the new tile.
        let stationary = self
            .cache
            .simulation_sectors()
            .iter()
            .flat_map(|sector| &self.cache.entries[sector].0.interactions)
            .filter(|(_, target)| {
                matches!(target.action, interaction::Action::Npc(id)
                if self.cache.inventory.displaced_actor(id).is_none())
            });
        for (&key, target) in stationary.chain(&self.cache.dropped_targets) {
            if !self.cache.simulates(target.tile) {
                continue;
            }
            let interaction::Action::Npc(id) = target.action else {
                continue;
            };
            if self.cache.inventory.magick.down(id)
                || self.cache.inventory.magick.decayed(&id.key())
            {
                continue;
            }
            let Some((resident, _)) = self.cache.npc(key) else {
                continue;
            };
            let obj = resident.instance();
            let scripts = mobile::population::Effective::new(&obj, resident.prototype.as_deref())
                .appearance
                .heartbeat
                .unwrap_or_default();
            let removed = self.cache.scripts.detached.get(&id.key());
            present.insert(id);
            let first = self.heartbeats.activated.insert(id);
            if !(first && settle.contains(&tile_sector_id(target.tile)))
                && resident.single_generator().is_none()
                && self.wander_center(resident, target.tile).is_none()
                && ![Event::FirstHeartbeat, Event::Heartbeat]
                    .into_iter()
                    .zip(scripts)
                    .any(|(event, (s, _))| {
                        s > 0
                            && (event == Event::Heartbeat || first)
                            && removed.is_none_or(|d| !d.contains(&event))
                    })
            {
                continue;
            }
            self.heartbeats
                .pending
                .entry(id)
                .and_modify(|p| p.key = key)
                .or_insert(Pending {
                    key,
                    scripts,
                    wander: None,
                    first,
                    waiting_for_range: false,
                    due: now,
                });
        }
        self.heartbeats.activated.retain(|id| present.contains(id));
        self.heartbeats.pending.retain(|id, _| present.contains(id));
        self.record_active_sectors();
        settle
    }
}

impl InventoryReader {
    fn dispatch_sector_entry(&mut self, w: &mut InteractiveWorld) -> bool {
        let Some((tile, _)) = w.player_map_position() else {
            return false;
        };
        let sector = tile_sector_id(tile);
        if w.cache
            .scripts
            .last_sector
            .as_ref()
            .is_some_and(|(map, s)| map == &w.map && *s == sector)
        {
            return false;
        }
        if w.cache
            .scripts
            .last_sector
            .as_ref()
            .is_none_or(|(map, _)| map != &w.map)
            || w.cache.entries[&sector].0.sound_schemes != [0; 2]
        {
            w.cache.scripts.sound_scheme = None;
        }
        w.cache.scripts.last_sector = Some((w.map.clone(), sector));
        let mut events = Vec::new();
        if let Some((script, initial)) = w.cache.entries[&sector].0.sector_script {
            events.push((
                Attachment {
                    owner: format!("sector/{}/{sector}", w.map),
                    event: Event::Sector,
                    script,
                    initial,
                },
                None,
            ));
        }
        for key in w
            .cache
            .scripts
            .followers
            .keys()
            .filter(|id| w.cache.scripts.following(id))
        {
            let Ok(order) = w.active_npc(key) else {
                continue;
            };
            let Some((r, at)) = w.cache.npc(order) else {
                continue;
            };
            let object = r.instance();
            let props = mobile::population::Effective::new(&object, r.prototype.as_deref());
            if let Some((script, initial)) = props
                .appearance
                .party_events
                .map(|p| p[2])
                .filter(|(s, _)| *s > 0)
            {
                events.push((
                    Attachment {
                        owner: key.clone(),
                        event: Event::NewSector,
                        script,
                        initial,
                    },
                    Some(at),
                ));
            }
        }
        for (a, at) in events {
            if w.cache
                .scripts
                .detached
                .get(&a.owner)
                .is_some_and(|set| set.contains(&a.event))
            {
                continue;
            }
            let result = (|| {
                let program = Script::load(&mut self.vfs, a.script)?;
                let mut staged = w.cache.scripts.clone();
                let input = Invocation {
                    attachment: &a,
                    triggerer: Actor::Player,
                    position: 0,
                    hour: w.cache.hour,
                    locations: [Some(tile), at],
                    npc_flags: None,
                    met: None,
                    follows_player: at.map(|_| true),
                };
                let result = program
                    .execute_in(&mut self.vfs, &input, &mut staged)
                    .map_err(|e| format!("{}: {e}", program.source))?;
                w.cache.replace_scripts(staged);
                Ok::<_, String>(result)
            })();
            w.heartbeats
                .record(json!({"attachment":a,"sector":sector,"result":result}));
        }
        true
    }

    pub fn tick_tile_scripts(&mut self, w: &mut InteractiveWorld) -> bool {
        let entries = std::mem::take(&mut w.cache.tile_entries);
        let mut changed = self.dispatch_sector_entry(w);
        for TileEntry {
            tile,
            actor: triggerer,
            teleport_pending,
        } in entries
        {
            if let Some(trap) = w.cache.floor_trap(tile).cloned() {
                if let Err(reason) = self.step_on_trap(w, &trap, triggerer) {
                    w.notice = Some(reason);
                }
                changed = true;
            }
            let Some((script, initial)) = w.cache.tile_script(tile) else {
                continue;
            };
            let owner = format!("tile/{}/{}/{}", w.map, tile.0, tile.1);
            if w.cache
                .scripts
                .detached
                .get(&owner)
                .is_some_and(|events| events.contains(&Event::Tile))
            {
                continue;
            }
            let a = Attachment {
                owner,
                event: Event::Tile,
                script,
                initial,
            };
            let result = (|| {
                let program = Script::load(&mut self.vfs, script)?;
                let mut staged = w.cache.scripts.clone();
                staged.teleport_pending = teleport_pending;
                if let Actor::Npc(id, name) = triggerer {
                    if w.cache.inventory.magick.decayed(&id.key()) {
                        return Ok(json!({"status":"triggerer_removed"}));
                    }
                    if let Some((r, _)) = w.actor_order(id).and_then(|k| w.cache.npc(k)) {
                        let props = mobile::population::Effective::new(
                            &r.instance(),
                            r.prototype.as_deref(),
                        );
                        staged.event_mobile =
                            Some(TimerMobile::from_actor(id, name, &props.appearance));
                    }
                }
                let player_stats = matches!(triggerer, Actor::Player)
                    .then(|| w.character_statistics().script_values());
                if program
                    .code()
                    .statements
                    .iter()
                    .any(|r| r.condition.opcode == 21 && r.condition.focus(0) == 0)
                {
                    staged.tile_worn = Some(w.tile_worn_names(&mut self.vfs, triggerer)?);
                }
                if program
                    .code()
                    .statements
                    .iter()
                    .any(|r| r.condition.opcode == 21 && r.condition.focus(0) == 21)
                {
                    staged.player_worn = Some(w.tile_worn_names(&mut self.vfs, Actor::Player)?);
                }
                w.prepare_script_vicinity(&program, tile, &mut staged)?;
                // A tile has no initial attachee. SAT_SET_OBJECT can bind it to the entrant.
                match triggerer {
                    Actor::Player => {
                        w.prepare_actor_vicinity(&program, || "player".into(), tile, &mut staged)
                    }
                    Actor::Npc(id, _) => {
                        w.prepare_actor_vicinity(&program, || id.key(), tile, &mut staged)
                    }
                    _ => {}
                }
                let input = Invocation {
                    attachment: &a,
                    position: 0,
                    triggerer,
                    hour: w.cache.hour,
                    locations: [Some(tile), None],
                    follows_player: None,
                    met: None,
                    npc_flags: None,
                };
                let result = program
                    .execute_with_stats(&mut self.vfs, &input, &mut staged, player_stats.as_ref())
                    .map_err(|e| format!("{}: {e}", program.source))?;
                staged.tile_worn = None;
                staged.teleport_pending = false;
                staged.player_worn = None;
                staged.event_mobile = None;
                let teleport = staged
                    .npc_teleport
                    .take()
                    .map(|destination| {
                        let Actor::Npc(id, _) = triggerer else {
                            return Err("Missing stepping NPC for tile teleport".to_owned());
                        };
                        w.cache.inventory.prepare_actor_teleport(
                            &mut self.vfs,
                            &mut self.frames,
                            &w.map,
                            Some(&w.mobile_index),
                            &id.key(),
                            destination,
                        )
                    })
                    .transpose()?;
                let mut effects = w.cache.inventory.commit_object_script(
                    &mut self.vfs,
                    &mut self.frames,
                    &mut staged,
                    &w.cache.scripts,
                )?;
                if let Some(relocate) = teleport {
                    // A standalone NPC crossing can remove the actor from the active
                    // sectors. Start its committed effect while its source raster exists.
                    if let Actor::Npc(id, _) = triggerer
                        && let Some(key) = w.actor_order(id)
                    {
                        use crate::content::script::SpellRequest;
                        let new = w.cache.scripts.spell_requests.len()..;
                        for request in staged.spell_requests.extract_if(new, |request| {
                            matches!(request, SpellRequest::ScriptEye { target: Some(target), .. } if *target == id)
                        }) {
                            if let SpellRequest::ScriptEye { eye, .. } = request {
                                self.script_eye(w, eye, Some(key), w.cache.effect_time);
                            }
                        }
                    }
                    relocate(&mut w.cache.inventory);
                    effects.redraw = true;
                }
                w.cache.replace_scripts(staged);
                effects.apply(w);
                self.present_script_eyes(w);
                Ok::<_, String>(
                    json!({"execution":result,"source":super::super::diagnostics::source(&program.source)}),
                )
            })();
            changed |= result.is_ok();
            w.heartbeats.record(json!({"event":"tile","tile":tile,"actor":triggerer,"script":script,"result":result}));
        }
        changed
    }

    pub fn present_script_speech(&mut self, w: &mut InteractiveWorld) -> bool {
        if w.dialogue.is_some() || w.script_fade_pending() {
            return false;
        }
        let Some(speech) = w.cache.scripts.speeches.first().cloned() else {
            return false;
        };
        w.cache.scripts.speeches.remove(0);
        let result = (|| {
            if speech.dialogue {
                let key = w.active_npc(&speech.owner)?;
                self.open_dialogue_event(
                    w,
                    key,
                    Some(speech.statement),
                    speech.script.map(|id| (id, speech.line)),
                )?;
                if w.conversation().is_some() {
                    w.cancel_player_route();
                }
                Ok(None)
            } else {
                let script = speech.script.ok_or("Missing floating dialogue source")?;
                let path = super::super::script::path(&self.vfs, script)?
                    .replace("scr/", "dlg/")
                    .replace(".scr", ".dlg");
                if self
                    .vfs
                    .resolve(&path)
                    .map_err(|e| e.to_string())?
                    .winner()
                    .is_none()
                {
                    // script_float_line returns when the module has no matching DLG.
                    return Ok(None);
                }
                let dlg = super::super::dialogue::Dialogue::load(&mut self.vfs, &path)?;
                let stats = w.character_statistics();
                if let Ok(key) = w.active_npc(&speech.owner)
                    && let Some((actor, _)) = w.cache.npc(key)
                {
                    let name =
                        self.npc_name(actor, w.cache.scripts.met_npcs.contains(&speech.owner));
                    let (text, voice) = dlg
                        .floating_line(&self.vfs, script, speech.line, &stats, &name)
                        .ok_or("Missing floating dialogue line")?;
                    w.present_farewell(speech.owner.clone(), speech.line, text.clone(), voice);
                    Ok(Some(text))
                } else {
                    let line = dlg
                        .printed_line(speech.line, stats.gender == 0)
                        .ok_or("Missing floating dialogue line")?;
                    w.ability.message = line.into();
                    Ok::<_, String>(Some(line.to_owned()))
                }
            }
        })();
        w.heartbeats
            .record(json!({"event":"speech","speech":speech,"result":result}));
        true
    }
    // CE can miss the opportunity for a one-shot departure if
    // travel skips the owner's ordinary AI pulse. On entering the new
    // standpoint's vicinity, finish only that departure. Never schedule
    // the old sector, run its AI, or use camera/zoom as the trigger.
    fn finish_departures(&mut self, w: &mut InteractiveWorld, pc: Tile, now: Duration) -> bool {
        let last = w.heartbeats.last_player.replace(pc);
        if last == Some(pc) {
            return false;
        }
        let candidates: Vec<_> = w
            .cache
            .scripts
            .standpoints
            .iter()
            .filter_map(|(owner, pair)| {
                let goal = pair[0]?;
                let state = &w.cache.scripts;
                (nearby(pc, goal)
                    && !last.is_some_and(|at| nearby(at, goal))
                    && !state.followers.contains_key(owner)
                    && !state.walk_targets.contains_key(owner)
                    && !state
                        .detached
                        .get(owner)
                        .is_some_and(|s| s.contains(&Event::Heartbeat)))
                .then_some(())?;
                Some((inventory::parse_id(owner).ok()?, goal))
            })
            .collect();
        let mut changed = false;
        for (id, goal) in candidates {
            match self.finish_departure(w, pc, id, goal, now) {
                Ok(None) => continue,
                Ok(Some(script)) => {
                    changed = true;
                    w.heartbeats.record(
                        json!({"actor":id.key(),"event":"departure","script":script,"goal":goal}),
                    );
                }
                Err(reason) => w
                    .heartbeats
                    .record(json!({"actor":id.key(),"event":"departure","error":reason})),
            }
        }
        changed
    }

    fn finish_departure(
        &mut self,
        w: &mut InteractiveWorld,
        pc: Tile,
        id: OriginalId,
        goal: Tile,
        now: Duration,
    ) -> Result<Option<i32>, String> {
        let Some((tile, attachment)) = w.departure_source(&mut self.vfs, id)? else {
            return Ok(None);
        };
        if nearby(pc, tile) {
            return Ok(None);
        }
        let script = attachment.script;
        let program = w.heartbeats.program(&mut self.vfs, script)?;
        if !program
            .code()
            .departure_to(&w.cache.scripts, &attachment, goal)
        {
            return Ok(None);
        }
        let mut staged = w.cache.scripts.clone();
        staged.heartbeat = Some(HeartbeatContext {
            player_tile: Some(pc),
            ..Default::default()
        });
        let input = Invocation {
            attachment: &attachment,
            triggerer: Actor::Npc(id, None),
            position: 0,
            hour: w.cache.hour,
            follows_player: Some(false),
            npc_flags: None,
            locations: [Some(tile), Some(tile)],
            met: Some(staged.met_npcs.contains(&attachment.owner)),
        };
        let (_, moved) = self.dispatch_heartbeat(w, &program, input, staged, now, Some(goal))?;
        Ok(moved.then_some(script))
    }

    pub fn tick_heartbeats(
        &mut self,
        w: &mut InteractiveWorld,
        now: Duration,
        viewport: (u32, u32),
    ) -> bool {
        if w.heartbeats.generation == Some(w.cache.step)
            && w.heartbeats.recorded_second != Some(w.cache.scripts.game_second)
        {
            w.record_active_sectors();
        }
        if w.heartbeat_wait(now) != Some(Duration::ZERO) {
            return false;
        }
        let pc = w.cache.player.as_ref().unwrap().tile();
        let mut changed = self.finish_departures(w, pc, now);
        let settle = w.register_heartbeats(now);
        let mut due: Vec<_> = w
            .heartbeats
            .pending
            .iter()
            .filter(|(_, p)| p.wait(now, pc).is_zero())
            .map(|(&id, _)| id)
            .collect();
        w.heartbeats
            .order_encounters(&mut self.vfs, &w.cache, pc, &mut due);
        for id in due {
            let p = w.heartbeats.pending.get_mut(&id).unwrap();
            let mut key = p.key;
            let scripts = p.scripts;
            let first = std::mem::take(&mut p.first);
            if first && settle.contains(&tile_sector_id((key.1.2, key.1.1))) {
                match self.settle_npc_schedule(w, key) {
                    Ok(Some(next)) => {
                        key = next;
                        changed = true;
                    }
                    Ok(None) => {}
                    Err(error) => w
                        .heartbeats
                        .record(json!({"event":"schedule","actor":id.key(),"error":error})),
                }
            }
            let Some((r, tile)) = w.cache.npc(key) else {
                w.heartbeats.pending.remove(&id);
                continue;
            };
            let dist = pc.0.abs_diff(tile.0).max(pc.1.abs_diff(tile.1));
            let generator = r.single_generator();
            let jitter = if first {
                w.heartbeats.random.below(5001)
            } else {
                0
            };
            let delay = Duration::from_millis(250 + 4750 * u64::from(dist.min(30)) / 30 + jitter);
            let dead = r.prototype.as_ref().is_some_and(|p| {
                w.cache
                    .inventory
                    .npc_vitals(id, &p.defaults, &r.instance())
                    .1
                    .current_health
                    <= 0
            });
            if dead {
                w.heartbeats.pending.remove(&id);
                continue;
            }
            let pending = w.heartbeats.pending.get_mut(&id).unwrap();
            pending.due = now + delay;
            pending.waiting_for_range = false;
            let hidden = dist > AI_RANGE
                && r.initially_off
                && w.cache.scripts.actor_off(&id.key(), r.initially_off);
            let mut run_ai = dist <= AI_RANGE;
            for (index, event) in [Event::FirstHeartbeat, Event::Heartbeat]
                .into_iter()
                .enumerate()
            {
                if !first
                    && (index == 0
                        || dist > AI_RANGE && !hidden && w.heartbeats.encounters.is_empty())
                {
                    continue;
                }
                let Some(attachment) =
                    w.cache
                        .scripts
                        .heartbeat_attachment(id.key(), event, scripts[index])
                else {
                    continue;
                };
                let script = attachment.script;
                let program = w.heartbeats.program(&mut self.vfs, script);
                if index == 1 {
                    // Resolve the group together before turn-based combat can
                    // pause other members' timers. Only the script can reveal
                    // adjacent actors beyond the normal AI radius.
                    let mut radius = AI_RANGE;
                    if let Some(group) = w.heartbeats.encounters.get_mut(&script) {
                        if group.due <= now {
                            group.due = now + delay;
                        }
                        w.heartbeats.pending.get_mut(&id).unwrap().due = group.due;
                        radius = radius.max(group.radius);
                    }
                    if dist > radius
                        && !(first && program.as_ref().is_ok_and(|p| p.code().placement_choice()))
                    {
                        if hidden && !w.heartbeats.encounters.contains_key(&script) {
                            w.heartbeats.pending.get_mut(&id).unwrap().waiting_for_range = true;
                        }
                        continue;
                    }
                }
                let result = program
                    .as_ref()
                    .map_err(Clone::clone)
                    .and_then(|p| self.run_heartbeat(w, key, p, &attachment, now, viewport));
                let outcome = match &result {
                    Ok((run_default, acted)) => {
                        json!({"status":"completed","run_default":run_default,"actor_changed":acted})
                    }
                    Err(reason) => json!({"status":"rejected","reason":reason}),
                };
                let record = json!({"actor":id.key(),"event":event,"script":script,
                    "source":program.as_ref().ok().map(|p|super::super::diagnostics::source(&p.source)),"result":outcome});
                w.heartbeats.record(record);
                match result {
                    Ok((run_default, acted)) => {
                        changed |= acted;
                        if !run_default {
                            run_ai = false;
                            break;
                        }
                    }
                    Err(_) => {
                        run_ai = false;
                        break;
                    }
                }
            }
            if let Some((data, interval)) = generator.filter(|_| run_ai) {
                match self.tick_generator(
                    w,
                    key,
                    data,
                    interval,
                    Viewport::new(w.view_center, viewport),
                ) {
                    Ok(created) => changed |= created,
                    Err(reason) => w
                        .heartbeats
                        .record(json!({"event":"generator","actor":id.key(),"error":reason})),
                }
            }
            // CE ai_standpoints_process calls AG_WANDER after an eligible
            // heartbeat. sub_425930 samples around the shift's tether,
            // accepting only a path of at most four steps. The regular NPC
            // movement pass owns each stride, animation and placement.
            let center = w
                .cache
                .npc(key)
                .and_then(|(resident, at)| w.wander_center(resident, at));
            if let Some((x, y)) = center
                && !first
                && run_ai
                && generator.is_none()
                && !w.cache.scripts.followers.contains_key(&id.key())
                && !w.cache.scripts.walk_targets.contains_key(&id.key())
                && !w.cache.inventory.combat.active()
                && !w.cache.inventory.magick.down(id)
                && w.cache.interactable(key)
                && w.cache.inventory.combat.pose(Some(id), now).is_none()
                && (!matches!(w.cache.hour, 6 | 21) || w.heartbeats.random.below(1000) == 0)
            {
                let rng = &mut w.heartbeats.random;
                let goal = (
                    x.saturating_add_signed(rng.below(9) as i32 - 4),
                    y.saturating_add_signed(rng.below(9) as i32 - 4),
                );
                let cells = w.cache.movement_cells(Some(id), false);
                let route =
                    crate::content::player::path::find(tile, goal, |t| cells.cell(t, Some(goal)));
                if let Some(p) = w.heartbeats.pending.get_mut(&id) {
                    p.wander = route
                        .filter(|path| (1..=4).contains(&path.len()))
                        .map(|_| goal);
                    changed |= p.wander.is_some();
                }
            }
            if center.is_none()
                && generator.is_none()
                && (scripts[1].0 <= 0
                    || w.cache.inventory.magick.down(id)
                    || w.cache
                        .scripts
                        .detached
                        .get(&id.key())
                        .is_some_and(|s| s.contains(&Event::Heartbeat)))
            {
                w.heartbeats.pending.remove(&id);
            }
        }
        changed
    }

    // CE sub_4B7010 dispatches Heartbeat before the NPC's next AI decision,
    // at turn entry and when its previous animation goal completes.
    pub(super) fn turn_heartbeat(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        now: Duration,
    ) -> bool {
        let Some(key) = w.actor_order(id) else {
            return true;
        };
        let Some((r, _)) = w.cache.npc(key) else {
            return true;
        };
        let original = mobile::population::Effective::new(&r.instance(), r.prototype.as_deref())
            .appearance
            .heartbeat
            .unwrap_or_default()[1];
        let event = Event::Heartbeat;
        let Some(attachment) = w
            .cache
            .scripts
            .heartbeat_attachment(id.key(), event, original)
        else {
            return true;
        };
        let script = attachment.script;
        let program = w.heartbeats.program(&mut self.vfs, script);
        let result =
            program.and_then(|p| self.run_heartbeat(w, key, &p, &attachment, now, w.viewport));
        w.heartbeats
            .record(json!({"actor":id.key(),"event":event,"script":script,"result":result}));
        !matches!(result, Ok((false, _)))
    }

    fn run_heartbeat(
        &mut self,
        w: &mut InteractiveWorld,
        key: WorldOrder,
        program: &Script,
        attachment: &Attachment,
        now: Duration,
        viewport: (u32, u32),
    ) -> Result<(bool, bool), String> {
        let (r, tile) = w.cache.npc(key).ok_or("NPC callback owner unavailable")?;
        let id = r.id;
        let vicinity = if program.code().loops_over_actors() {
            w.script_actor_vicinity(|at| in_vicinity(viewport, tile, at))
        } else {
            Vec::new()
        };
        let mut staged = w.cache.scripts.clone();
        w.prepare_script_vicinity(program, tile, &mut staged)?;
        let needs_party = program.code().statements.iter().any(|r| {
            matches!(r.action.opcode, 16 | 21 | 22 | 40 | 66 | 67 | 107 | 108)
                || matches!(r.otherwise.opcode, 16 | 21 | 22 | 40 | 66 | 67 | 107 | 108)
                || matches!(r.condition.opcode, 17 | 21 | 23)
        });
        if needs_party {
            staged.interaction = Some(w.script_inventory(&mut self.vfs, &id.key(), None)?);
        }
        let props = mobile::population::Effective::new(&r.instance(), r.prototype.as_deref());
        let name = r.script_name();
        staged.event_mobile = Some(TimerMobile::from_actor(id, name, &props.appearance));
        staged.heartbeat = Some(HeartbeatContext {
            object_flags: props.flags.value().unwrap_or_default(),
            // CE scroll_distance_get returns zero for unrestricted scrolling.
            scroll_distance: 0,
            player_in_dialogue: w.dialogue.is_some(),
            player_tile: w.cache.player.as_ref().map(Player::tile),
            attachee_in_combat: Some(w.cache.inventory.combat.contains_actor(id)),
            player_in_combat: Some(w.combat_ready()),
            vicinity,
            initially_off: r.initially_off,
            ..Default::default()
        });
        let npc_flags = r
            .instance()
            .field(128)
            .and_then(crate::sector::objects::FieldValue::scalar)
            .or_else(|| r.prototype.as_ref()?.defaults.npc_flags);
        let input = Invocation {
            attachment,
            triggerer: Actor::Npc(id, name),
            position: 0,
            hour: w.cache.hour,
            follows_player: None,
            npc_flags,
            locations: [Some(tile), Some(tile)],
            met: Some(w.cache.scripts.met_npcs.contains(&id.key())),
        };
        self.dispatch_heartbeat(w, program, input, staged, now, None)
    }

    fn dispatch_heartbeat(
        &mut self,
        w: &mut InteractiveWorld,
        program: &Script,
        input: Invocation<'_>,
        mut staged: State,
        now: Duration,
        departure: Option<Tile>,
    ) -> Result<(bool, bool), String> {
        let Actor::Npc(id, _) = input.triggerer else {
            return Err("Missing NPC callback owner".into());
        };
        let execution = program
            .execute_in(&mut self.vfs, &input, &mut staged)
            .map_err(|e| e.to_string())?;
        let Outcome::Return { run_default } = execution.outcome else {
            return Err("Unexpected NPC callback outcome".into());
        };
        staged.event_mobile = None;
        let heartbeat = staged.heartbeat.take().unwrap();
        if let Some(goal) = departure {
            // Discard the whole invocation if the actual guard failed or
            // the result isn't a one-shot move to this map and standpoint.
            let Some(dst) = staged.npc_teleport else {
                return Ok((false, false));
            };
            if dst.tile != goal
                || !staged
                    .detached
                    .get(&input.attachment.owner)
                    .is_some_and(|s| s.contains(&Event::Heartbeat))
                || dst.resolve_map(&mut self.vfs)? != w.map
            {
                return Ok((false, false));
            }
        }
        let teleport = staged
            .npc_teleport
            .take()
            .map(|dst| {
                w.cache.inventory.prepare_actor_teleport(
                    &mut self.vfs,
                    &mut self.frames,
                    &w.map,
                    Some(&w.mobile_index),
                    &id.key(),
                    dst,
                )
            })
            .transpose()?;
        let spawn = self.prepare_script_spawns(w, &heartbeat.create_near)?;
        let destroyed = staged.destroyed_mobile == Some(id);
        let effects = w.cache.inventory.prepare_object_effects(
            &mut self.vfs,
            &mut self.frames,
            &mut staged,
            &w.cache.scripts,
        )?;
        let action = heartbeat.action;
        let party_changed = staged.followers != w.cache.scripts.followers;
        let off = staged.switched_off != w.cache.scripts.switched_off;
        let journal_changed = staged.logbook_notice != w.cache.scripts.logbook_notice;
        if action.is_some() || heartbeat.kill_target.is_some() || heartbeat.attack_player {
            w.actor_exchange(|w| {
                let current = self.commit_actor_script(w, id, staged)?;
                // CE applies the OFF toggle before subsequent actions in the
                // same invocation. Gear, combat and dialogue look up active actors.
                if off {
                    w.cache.activate(&w.cache.active.clone());
                }
                if matches!(action, Some(ActorAction::Kill)) {
                    self.script_kill(w, current, now)?;
                }
                if matches!(action, Some(ActorAction::KnockDown)) {
                    self.script_knock_down(w, current, now);
                }
                if let Some(victim) = heartbeat.kill_target {
                    self.script_kill(w, victim, now)?;
                }
                if heartbeat.attack_player {
                    self.engage(w, current, false, Some(current))?;
                }
                if let Some(ActorAction::CallDialogue(line)) = action
                    && w.conversation().is_none()
                    && !w.cache.scripts.speeches.iter().any(|s| s.dialogue)
                {
                    let key = w.actor_order(current).ok_or("Dialogue actor unavailable")?;
                    self.open_npc_dialogue(w, key, Some(line))?;
                    if w.conversation().is_some() {
                        w.cancel_player_route();
                    }
                }
                Ok(())
            })?;
        } else {
            self.commit_actor_script(w, id, staged)?;
            if off {
                w.cache.activate(&w.cache.active.clone());
            }
        }
        let redraw = effects.redraw || teleport.is_some() || !w.cache.scripts.spell_eyes.is_empty();
        if let Some(relocate) = teleport {
            relocate(&mut w.cache.inventory);
            w.cache.activate(&w.cache.active.clone());
        }
        spawn(w);
        effects.apply(w);
        if destroyed {
            w.heartbeats.actor_moved(id, None);
        }
        // Resolve spell visuals against the committed, newly visible actors.
        self.present_script_eyes(w);
        Ok((
            run_default && !destroyed,
            redraw
                || off
                || !heartbeat.create_near.is_empty()
                || party_changed
                || journal_changed
                || action.is_some()
                || heartbeat.attack_player
                || heartbeat.kill_target.is_some(),
        ))
    }
}

pub(super) fn in_vicinity(viewport: (u32, u32), center: (u32, u32), tile: (u32, u32)) -> bool {
    let extent = u64::from(viewport.0.div_ceil(2)) + 2 * u64::from(viewport.1.div_ceil(2));
    u64::from(tile.0.abs_diff(center.0).max(tile.1.abs_diff(center.1))) <= (extent + 40) / 80
}
