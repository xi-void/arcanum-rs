//! Prepared interactive objects and bounded session-local door state.

use super::super::script::{
    Actor, Attachment, Event, Invocation, Outcome, PortalUnlock, Script, ScriptLock, State,
};
use super::*;
use crate::compositor::scaled_sprite_rect;
use crate::content::portal::Kind;
use crate::sector::objects::OriginalId;

type Tile = (u32, u32);
type Id = (u64, usize);
pub(super) type Handler = Option<Result<Arc<(Attachment, Script)>, String>>;

pub(super) struct NpcDoorAccess {
    pub actor: Actor,
    pub following: bool,
    pub keys: Vec<i32>,
    pub can_jump: bool,
}

impl NpcDoorAccess {
    fn authorized(&self, cache: &SectorCache, door: &Door, from: Tile) -> bool {
        self.keys
            .iter()
            .any(|&code| inventory::key_matches(door.key_id, code))
            || door.flags & 0x10 == 0 && (!self.following || cache.indoor_egress(door, from))
            || cache.door_states.developer_unlocked.contains(&door.id)
    }
}

pub(super) enum NpcDoorStep {
    Move(u8, Tile),
    Opened(Option<i32>),
}

/// CE checks an ordinary path's destination separately from its traversal edges.
/// Keep all physical occupants for placement, interactions and combat.
pub(super) struct MovementCells<'a> {
    cache: &'a SectorCache,
    through_party: bool,
    player: Option<Tile>,
    can_jump: bool,
}

impl MovementCells<'_> {
    pub(super) fn cell(&self, tile: Tile, destination: Option<Tile>) -> Option<collision::Cell> {
        let transit = self.through_party && Some(tile) != destination;
        let (sector, _) = self.cache.entries.get(&tile_sector_id(tile))?;
        let cell = self
            .cache
            .door_states
            .cell(sector, tile, sector.collision.as_ref()?.cell(tile), |id| {
                transit && self.cache.passage_companion(id)
            })
            .for_window_traversal(self.can_jump);
        Some(if Some(tile) == self.player && !transit {
            cell.occupied()
        } else {
            cell
        })
    }
}

pub(super) fn handler(
    vfs: &mut Vfs,
    owner: &str,
    event: Event,
    id: i32,
    initial: super::super::script::Local,
) -> Handler {
    (id > 0).then(|| {
        let script = Script::load(vfs, id)?;
        Ok(Arc::new((
            Attachment {
                owner: owner.to_owned(),
                event,
                script: id,
                initial,
            },
            script,
        )))
    })
}

pub(super) fn check_handler(
    handler: &Handler,
    hour: u8,
    scripts: &State,
    at: Tile,
    from: Option<Tile>,
) -> Result<(), String> {
    check_handler_as(handler, hour, scripts, at, from, Actor::Player, None)
}

fn check_handler_as(
    handler: &Handler,
    hour: u8,
    scripts: &State,
    at: Tile,
    from: Option<Tile>,
    actor: Actor,
    unlock: Option<&mut PortalUnlock>,
) -> Result<(), String> {
    let Some(handler) = handler else {
        return Ok(());
    };
    let (attachment, script) = handler.as_deref().map_err(Clone::clone)?;
    if scripts
        .detached
        .get(&attachment.owner)
        .is_some_and(|events| events.contains(&attachment.event))
    {
        return Ok(());
    }
    let input = portal_invocation(attachment, hour, at, from, actor, scripts);
    let result = match unlock {
        Some(effect) => script.inspect_unlock(&input, scripts, effect),
        None => script.inspect(&input, scripts),
    }
    .map_err(|fault| {
        format!(
            "{:?} {} from {}: {fault}",
            attachment.event, script.source.virtual_path, script.source
        )
    })?;
    if result.outcome != (Outcome::Return { run_default: true }) {
        return Err(format!(
            "{:?} {} disallows opening at statement {}",
            attachment.event, script.source.virtual_path, result.statement
        ));
    }
    Ok(())
}

pub(super) fn invocation(
    attachment: &Attachment,
    hour: u8,
    tile: Tile,
    from: Option<Tile>,
) -> Invocation<'_> {
    Invocation {
        attachment,
        triggerer: Actor::Player,
        position: 0,
        hour,
        follows_player: None,
        npc_flags: None,
        locations: [from, Some(tile)],
        met: None,
    }
}

fn portal_invocation<'a>(
    attachment: &'a Attachment,
    hour: u8,
    tile: Tile,
    from: Option<Tile>,
    actor: Actor,
    scripts: &State,
) -> Invocation<'a> {
    Invocation {
        triggerer: actor,
        follows_player: match actor {
            Actor::Npc(id, _) => Some(scripts.following(&id.key())),
            _ => None,
        },
        ..invocation(attachment, hour, tile, from)
    }
}

impl InventoryReader {
    pub fn examined_object(&mut self, world: &mut InteractiveWorld) -> Option<Examination> {
        if world.force_attack && world.combat_ready() || world.ability.selected.is_some() {
            return None;
        }
        let key = world.cache.hover?;
        if let Some((script, initial)) = world
            .cache
            .structure(key)?
            .fields
            .examine
            .filter(|(id, _)| *id > 0)
        {
            if world.examined.is_none_or(|(last, _)| last != key) {
                let structure = world.cache.structure(key)?;
                let owner = format!("{}/{}", world.map, structure.id.label());
                let run = Script::load(&mut self.vfs, script).and_then(|program| {
                    let attachment = Attachment {
                        owner,
                        event: Event::Examine,
                        script,
                        initial,
                    };
                    self.execute_object_script(world, key, &attachment, &program)
                });
                let allowed = run.unwrap_or_else(|reason| {
                    world.ability_feedback(reason);
                    false
                });
                world.examined = Some((key, allowed));
            }
            if matches!(world.examined, Some((_, false))) {
                return None;
            }
        }
        let structure = world.cache.structure(key)?;
        let id = structure.fields.description?;
        // Some module patches omit placed sign descriptions. Recover missing
        // scenery rows from installed archives without overriding present text.
        let scenery = structure.category == 3;
        let name = self.description_text(id, scenery)?.trim();
        if name.is_empty() {
            return None;
        }
        let name = name.to_owned();
        let hp = structure
            .maximum()
            .saturating_sub(structure.state(&world.cache.door_states).damage)
            .max(0);
        let (portrait, lock, show_hp, townmark) = if scenery {
            let sector = &world.cache.entries.get(&tile_sector_id(structure.tile))?.0;
            (
                437,
                String::new(),
                structure.flags & 0x0040_0000 == 0,
                structure
                    .marks_townmap()
                    .then_some((sector.townmap, structure.tile)),
            )
        } else if let Action::Door(door) = &world.cache.target(key)?.action {
            let states = &world.cache.door_states;
            let flags = states.flags(abilities::LockId::Door(door.id), door.flags);
            let label = if flags & 2 != 0 {
                2
            } else if flags & 4 != 0 {
                3
            } else {
                usize::from(
                    states.developer_unlocked.contains(&door.id)
                        || !locked(flags, world.cache.hour),
                )
            };
            (
                if door.kind == Kind::Window { 786 } else { 436 },
                world.progression_rules().lock_labels[label].clone(),
                true,
                None,
            )
        } else {
            return None;
        };
        let icon = world
            .progression_rules()
            .interface
            .get(&portrait)
            .and_then(|path| self.frames.load(&mut self.vfs, path, 0, 0, false).ok());
        Some(Examination {
            name,
            lock,
            hp: if show_hp {
                format!("{hp}/{}", structure.maximum())
            } else {
                String::new()
            },
            icon,
            townmark,
        })
    }

    pub fn read_scenery(&mut self, world: &mut InteractiveWorld) -> bool {
        let Some(key) = world.scenery_use.take() else {
            return false;
        };
        let result = (|| -> Result<(), String> {
            let target = world.cache.target(key).ok_or("Scenery unavailable")?;
            if let Action::Container(id) = target.action {
                return self.use_container(world, id);
            }
            if let Action::Door(d) = &target.action {
                let from = world.cache.player.as_ref().ok_or("Missing player")?.tile();
                if !d.within_reach(from)
                    || world
                        .cache
                        .door_opening_delay(key, world.cache.effect_time)
                        .is_some()
                {
                    return Err("Cannot use the portal here".into());
                }
                let unlock = if !world.cache.door_states.is_open(d) {
                    d.may_open(
                        &world.cache.door_states,
                        world.cache.hour,
                        world.cache.key_or_egress(d, from)
                            || world.cache.door_states.developer_unlocked.contains(&d.id),
                        &world.cache.scripts,
                        from,
                        Actor::Player,
                    )?
                } else {
                    PortalUnlock::default()
                };
                let handler = d.on_use.clone().transpose()?;
                let allowed = if let Some(trap) = self.object_trap(world, key)? {
                    self.use_trap(world, &trap)?
                } else if let Some(h) = handler {
                    self.execute_object_script(world, key, &h.0, &h.1)?
                } else {
                    true
                };
                if !allowed {
                    world.cancel_route_goal();
                    return Ok(());
                }
                let sector = &world.cache.entries[&tile_sector_id((key.1.2, key.1.1))].0;
                let Action::Door(d) = &sector.interactions[&key].action else {
                    unreachable!()
                };
                let open = world
                    .cache
                    .door_states
                    .toggle_pose(d, world.cache.effect_time)?;
                unlock.commit(&mut world.cache.scripts);
                let sound = d
                    .sound_effect
                    .filter(|s| *s > 0)
                    .and_then(|s| s.checked_add(i32::from(!open)));
                if let Some(sound) = sound {
                    world.queue_sound(SoundEvent::Effect(sound));
                }
                world.continue_after_door(key, world.cache.effect_time);
                return Ok(());
            }
            let Action::SceneryUse(handler) = &target.action else {
                return Err("Scenery has no Use script".into());
            };
            let from = world.cache.player.as_ref().ok_or("Missing reader")?.tile();
            if from.0.abs_diff(target.tile.0) + from.1.abs_diff(target.tile.1) > 1 {
                return Err("Cannot reach the scenery".into());
            }
            let handler = Arc::clone(handler);
            if let Some(trap) = self.object_trap(world, key)? {
                self.use_trap(world, &trap)?;
                return Ok(());
            }
            self.execute_object_script(world, key, &handler.0, &handler.1)?;
            Ok(())
        })();
        if let Err(reason) = result {
            world.cancel_route_goal();
            world.written_error(reason);
        }
        true
    }

    pub(super) fn execute_object_script(
        &mut self,
        world: &mut InteractiveWorld,
        key: WorldOrder,
        attachment: &Attachment,
        program: &Script,
    ) -> Result<bool, String> {
        let from = world.cache.player.as_ref().map(Player::tile);
        let tile = (key.1.2, key.1.1);
        if world
            .cache
            .scripts
            .detached
            .get(&attachment.owner)
            .is_some_and(|events| events.contains(&attachment.event))
        {
            return Ok(true);
        }
        let mut staged = world.cache.scripts.clone();
        let lock = (attachment.event == Event::Use)
            .then(|| world.cache.structure(key))
            .flatten()
            .and_then(|s| match s.id {
                destruction::ObjectId::Container(id) => {
                    Some((abilities::LockId::Container(id), s.subtype))
                }
                destruction::ObjectId::Record(record) if s.category == 1 => {
                    Some((abilities::LockId::Door(record), s.subtype))
                }
                _ => None,
            });
        world.prepare_actor_vicinity(program, || attachment.owner.clone(), tile, &mut staged);
        if let Some((id, _)) = lock {
            let mut context = crate::content::script::LockableUse {
                container: matches!(id, abilities::LockId::Container(_)),
                talking: world.conversation().map(|d| d.target.clone()),
                ..Default::default()
            };
            if let Some(Action::Door(d)) = world.cache.target(key).map(|t| &t.action) {
                context.open = world.cache.door_states.is_open(d);
                context.portal = Some(d.script_object(&world.map));
            }
            if let Some((_, actors)) = &staged.actor_vicinity {
                for actor in actors {
                    if let Actor::Npc(id, _) = actor {
                        if world.corpse_tile(*id).is_some() {
                            context.dead.insert(id.key());
                        }
                        if let Some(at) = world
                            .actor_order(*id)
                            .and_then(|k| world.cache.npc(k))
                            .map(|(_, t)| t)
                        {
                            context.tiles.insert(id.key(), at);
                        }
                    }
                }
            }
            staged.lockable_use = Some(context);
        }
        world.prepare_script_vicinity(program, tile, &mut staged)?;
        staged.scenery_object = world
            .cache
            .structure(key)
            .and_then(|s| s.script_object(&world.map))
            .map(|s| s.invocation());
        staged.written = None;
        staged.print_lines = Some(Vec::new());
        let result = program
            .execute_in(
                &mut self.vfs,
                &invocation(attachment, world.cache.hour, tile, from),
                &mut staged,
            )
            .map_err(|e| format!("{}: {e}", program.source))?;
        let Outcome::Return { run_default } = result.outcome else {
            return Err(format!("Unexpected {:?} outcome", attachment.event));
        };
        let feedback = self.script_feedback(&mut staged, program, world)?;
        if let Some(request) = staged.written {
            self.written_document(request)?;
        }
        let context = staged.lockable_use.take().unwrap_or_default();
        let mut container_art = None;
        if let Some((abilities::LockId::Container(id), _)) = lock
            && !context.art_numbers.is_empty()
        {
            let mut current = world
                .cache
                .inventory
                .container_art
                .get(&id)
                .map(|a| a.0)
                .or_else(|| world.cache.original_mobile(key, id)?.current_art.value())
                .ok_or("Missing container ART")?;
            for number in context.art_numbers {
                if let Some(art) =
                    mobile::changed_prop_art(&mut self.vfs, &mut self.frames, 2, current, number)
                        .map_err(|e| e.to_string())?
                {
                    current = art.0;
                    container_art = Some((id, art));
                }
            }
        }
        let mut effects = world.cache.inventory.commit_object_script(
            &mut self.vfs,
            &mut self.frames,
            &mut staged,
            &world.cache.scripts,
        )?;
        if let Some(id) = context.attacker {
            world.cache.inventory.combat.provoke(id);
        }
        if let Some(portal) = context.portal {
            world
                .cache
                .door_states
                .script_pose(&portal, Some(context.open));
        }
        if let Some((id, art)) = container_art {
            world.cache.inventory.container_art.insert(id, art);
            effects.redraw = true;
        }
        if let (Some((id, flags)), Some(command)) = (lock, context.lock) {
            world
                .cache
                .door_states
                .script_lock(id, flags, command, staged.game_second);
        }
        world.cache.replace_scripts(staged);
        effects.apply(world);
        if attachment.event == Event::Use || feedback.is_some() {
            world.set_feedback(feedback.unwrap_or_default().for_event(attachment.event));
        }
        Ok(run_default)
    }

    pub(super) fn script_feedback(
        &mut self,
        staged: &mut State,
        program: &Script,
        world: &InteractiveWorld,
    ) -> Result<Option<Feedback>, String> {
        printed_feedback(
            &mut self.vfs,
            staged,
            program,
            world.cache.inventory.character.gender() == 0,
        )
    }
}

pub(super) fn printed_feedback(
    vfs: &mut Vfs,
    staged: &mut State,
    program: &Script,
    female: bool,
) -> Result<Option<Feedback>, String> {
    if let Some((line, category)) = staged.print_lines.take().and_then(|v| v.last().copied()) {
        let path = program
            .source
            .virtual_path
            .replace("scr/", "dlg/")
            .replace(".scr", ".dlg");
        // CE script_print_line returns when the script has no companion DLG.
        if vfs
            .resolve(&path)
            .map_err(|e| e.to_string())?
            .winner()
            .is_none()
        {
            return Ok(None);
        }
        let table = crate::content::dialogue::Dialogue::load(vfs, &path)?;
        Ok(table
            .printed_line(line, female)
            .map(|text| Feedback::printed(category, text)))
    } else {
        Ok(None)
    }
}

#[derive(Default)]
pub(super) struct ObjectScriptEffects {
    pub(super) redraw: bool,
    destroyed_mobile: Option<OriginalId>,
    pub(super) destination: Option<Destination>,
    pub(super) portals: Vec<crate::content::script::PortalTarget>,
    toggled_scenery: Vec<Id>,
    scenery: Vec<(crate::content::script::SceneryObject, u32, Arc<LoadedFrame>)>,
}

impl ObjectScriptEffects {
    pub(super) fn take_portals(staged: &mut State) -> Self {
        let mut portals = staged.portals.take().unwrap_or_default();
        portals.retain(|p| p.toggled || p.off || p.lock.is_some());
        Self {
            redraw: !portals.is_empty(),
            portals,
            ..Default::default()
        }
    }

    fn apply_inventory(&mut self, inventory: &mut inventory::Session) {
        if let Some(id) = self.destroyed_mobile.take() {
            inventory.remove_mobile(id);
        }
        for (object, art, frame) in self.scenery.drain(..) {
            let changes = inventory.scenery_art.entry(object.map).or_default();
            if art == object.authored_art {
                changes.remove(&object.record);
            } else {
                changes.insert(object.record, (art, frame));
            }
        }
    }

    pub(super) fn apply(mut self, world: &mut InteractiveWorld) {
        self.apply_inventory(&mut world.cache.inventory);
        for id in self.toggled_scenery {
            world.cache.door_states.toggle_scenery(id);
        }
        for portal in self.portals {
            let doors = &mut world.cache.door_states;
            if let Some(command) = portal.lock {
                doors.script_lock(
                    abilities::LockId::Door(portal.object.record),
                    portal.flags,
                    command,
                    world.cache.scripts.game_second,
                );
            }
            if portal.toggled {
                doors.script_pose(&portal.object, Some(!portal.open));
            }
            if portal.off {
                doors.switched_off.insert(portal.object.record);
                doors.pending.remove(&portal.object.record);
            }
        }
        if self.redraw {
            world.examined = None;
            world.cache.activate(&world.cache.active.clone());
        }
        if let Some(destination) = self.destination {
            world.queue_transition(destination, None);
        }
    }
}

impl inventory::Session {
    pub(super) fn prepare_object_effects(
        &self,
        vfs: &mut Vfs,
        frames: &mut FrameCache,
        staged: &mut State,
        previous: &State,
    ) -> Result<ObjectScriptEffects, String> {
        staged.actor_vicinity = None;
        let mut effects = ObjectScriptEffects::take_portals(staged);
        if let Some(journey) = staged.journey.filter(|_| previous.journey.is_none()) {
            journey.destination.resolve_map(vfs)?;
            effects.destination = Some(journey.destination);
        }
        let scenery = staged.scenery.take().unwrap_or_default();
        effects.redraw |= !scenery.toggled.is_empty();
        effects.toggled_scenery = scenery.toggled;
        if !scenery.actions.is_empty() {
            return Err("Unsupported scenery effect for this attachment".into());
        }
        for invocation in staged.scenery_object.take().into_iter().chain(
            scenery
                .objects
                .into_iter()
                .filter(|o| !o.art_numbers.is_empty()),
        ) {
            let object = invocation.object;
            let mut current = self
                .scenery_art
                .get(&object.map)
                .and_then(|changes| changes.get(&object.record))
                .map_or(object.authored_art, |a| a.0);
            let mut final_frame = None;
            for number in invocation.art_numbers {
                if let Some((art, frame)) =
                    mobile::changed_prop_art(vfs, frames, 3, current, number)
                        .map_err(|e| e.to_string())?
                {
                    current = art;
                    final_frame = Some(frame);
                }
            }
            if let Some(frame) = final_frame {
                effects.scenery.push((object, current, frame));
                effects.redraw = true;
            }
            if invocation.destination.is_some() {
                effects.destination = invocation.destination;
            }
        }
        if let Some(id) = staged.destroyed_mobile.take() {
            let key = id.key();
            effects.destroyed_mobile = Some(id);
            staged.followers.remove(&key);
            staged.walk_targets.remove(&key);
            staged.running_to_tile.remove(&key);
            effects.redraw = true;
        }
        Ok(effects)
    }

    pub(super) fn commit_object_script(
        &mut self,
        vfs: &mut Vfs,
        frames: &mut FrameCache,
        staged: &mut State,
        previous: &State,
    ) -> Result<ObjectScriptEffects, String> {
        let mut effects = self.prepare_object_effects(vfs, frames, staged, previous)?;
        self.apply_quest_rewards(&staged.quests, &previous.quests)?;
        effects.apply_inventory(self);
        Ok(effects)
    }
}

pub struct Examination {
    pub name: String,
    pub lock: String,
    pub hp: String,
    pub icon: Option<Arc<LoadedFrame>>,
    pub townmark: Option<(u32, Tile)>,
}

pub(super) fn bed_access(
    handler: &Handler,
    hour: u8,
    scripts: &State,
    at: Tile,
    from: Tile,
    vfs: &mut Vfs,
    female: bool,
) -> Result<State, String> {
    let denied = "You cannot sleep here. Find an inn and pay for a bed.";
    let (a, s) = handler
        .as_ref()
        .ok_or(denied)?
        .as_deref()
        .map_err(Clone::clone)?;
    let mut staged = scripts.clone();
    staged.print_lines = Some(vec![]);
    let result = s
        .execute(&invocation(a, hour, at, Some(from)), &mut staged)
        .map_err(|e| format!("{}: {e}", s.source))?;
    let printed = staged.print_lines.take().unwrap();
    if result.outcome == (Outcome::Return { run_default: false }) {
        return Ok(staged);
    }
    let path = s
        .source
        .virtual_path
        .replace("scr/", "dlg/")
        .replace(".scr", ".dlg");
    let message = printed.last().and_then(|&(id, _)| {
        crate::content::dialogue::Dialogue::load(vfs, &path)
            .ok()?
            .printed_line(id, female)
            .map(str::to_owned)
    });
    Err(message.unwrap_or_else(|| denied.into()))
}

pub(super) enum Action {
    SceneryUse(Arc<(Attachment, Script)>),
    Bed { handler: Handler, occupied: bool },
    Travel(Destination),
    Door(Box<Door>),
    Container(crate::sector::objects::OriginalId),
    Pickup(crate::sector::objects::OriginalId),
    Summon(crate::sector::objects::OriginalId),
    Npc(crate::sector::objects::OriginalId),
    Unsupported(String),
}

impl Action {
    pub(super) fn portal_placement(&self) -> Option<((i32, i32), u8)> {
        match self {
            Self::Door(door) => Some((door.offset, door.rotation)),
            _ => None,
        }
    }

    pub(super) fn destination(&self) -> Option<Destination> {
        match self {
            Self::Travel(dst) => Some(*dst),
            Self::Door(door) => door.destination,
            _ => None,
        }
    }
}

pub(super) struct Target {
    pub tile: Tile,
    pub action: Action,
}

pub(super) struct Door {
    pub id: Id,
    pub kind: Kind,
    tile: Tile,
    pub originally_open: bool,
    pub direction: u8,
    pub(super) flags: u32,
    sound_effect: Option<i32>,
    unlock_script: i32,
    unlock: Handler,
    pub(super) notify: i32,
    pub(super) difficulty: i32,
    pub(super) key_id: i32,
    rotation: u8,
    offset: (i32, i32),
    use_script: i32,
    pub(super) on_use: Handler,
    destination: Option<Destination>,
    frames: Vec<(Arc<LoadedFrame>, (i32, i32), usize)>,
    period: Duration,
}

#[derive(Clone, Copy)]
struct Change {
    open: bool,
    started: Option<Duration>,
}

// AG_ANIMATE_DOOR_OPEN waits one interval before AG_PEND_CLOSING_DOOR.
// The pending goal polls at that interval, then queues AG_ANIMATE_DOOR_CLOSED.
const CLOSE_INTERVAL: Duration = Duration::from_millis(1500);

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct PendingClose {
    delay: Duration,
    clear: bool,
    #[serde(skip)]
    since: Option<Duration>,
}

impl PendingClose {
    fn after_open(kind: Kind, flags: u32, period: Duration, tick: Duration) -> Option<Self> {
        (kind == Kind::Door && flags & (0x100 | 0x80) == 0).then_some(Self {
            // CE advances the final frame for one ART period before the
            // next portal_open reports that the opening goal is complete.
            delay: 3 * period + CLOSE_INTERVAL,
            clear: false,
            since: Some(tick),
        })
    }

    fn remaining(self, now: Duration) -> Duration {
        self.delay
            .saturating_sub(now.saturating_sub(self.since.unwrap_or(now)))
    }

    fn poll(&mut self, now: Duration, blocked: bool) -> bool {
        self.since.get_or_insert(now);
        if !self.remaining(now).is_zero() {
            return false;
        }
        if self.clear && !blocked {
            return true;
        }
        self.clear = !blocked;
        self.delay = CLOSE_INTERVAL;
        self.since = Some(now);
        false
    }
}

#[derive(Clone, Default)]
pub(super) struct Vacancy {
    pub mobiles: u32,
    pub scenery: u32,
    pub edges: Vec<u8>,
}

/// Keyed by original sector and record index; never evicted with raster data.
#[derive(Clone, Default)]
pub struct DoorStates {
    pub(super) switched_off: BTreeSet<Id>,
    pub(super) structures: BTreeMap<destruction::ObjectId, destruction::Damage>,
    poses: BTreeMap<Id, Change>,
    pending: BTreeMap<Id, PendingClose>,
    last_tick: Duration,
    developer_unlocked: BTreeSet<Id>,
    // Includes overlapped followers on arrival and script-enabled original mobiles.
    actor_occupancy: BTreeMap<Tile, Vec<OriginalId>>,
    pub(super) vacated: BTreeMap<Tile, Vacancy>,
    pub(super) spell_holds: BTreeSet<abilities::LockId>,
    pub(super) locks: BTreeMap<abilities::LockId, abilities::LockChange>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct SavedDoors {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    switched_off: BTreeSet<Id>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    structures: Vec<(destruction::ObjectId, destruction::Damage)>,
    changed: Vec<(Id, bool)>,
    #[serde(default)]
    pending: Option<Vec<(Id, PendingClose)>>,
    unlocked: Vec<Id>,
    #[serde(default)]
    locks: Vec<(abilities::LockId, abilities::LockChange)>,
}

impl SavedDoors {
    pub fn validate(&self, vfs: &mut Vfs, map: &str) -> Result<(), Box<dyn std::error::Error>> {
        let mut sectors: BTreeMap<u64, BTreeSet<usize>> = BTreeMap::new();
        let mut containers = None;
        for (id, _) in &self.locks {
            if let abilities::LockId::Container(id) = id {
                let index =
                    containers.get_or_insert_with(|| mobile::population::Index::load(vfs, map));
                if index.category(*id) != Some(2) {
                    return Err("Saved lock container is unavailable".into());
                }
            }
        }
        let mut records = BTreeMap::new();
        // SCR toggle-state can target placed scenery as well as a portal.
        let switched = self
            .switched_off
            .iter()
            .copied()
            .map(destruction::ObjectId::Record);
        for id in self.structures.iter().map(|(id, _)| *id).chain(switched) {
            match id {
                destruction::ObjectId::Container(id) => {
                    let index =
                        containers.get_or_insert_with(|| mobile::population::Index::load(vfs, map));
                    if index.category(id) != Some(2) {
                        return Err("Saved destructible container is unavailable".into());
                    }
                }
                destruction::ObjectId::Record((sector, record)) => {
                    if let std::collections::btree_map::Entry::Vacant(entry) = records.entry(sector)
                    {
                        let coordinates =
                            Coordinates::from_id(sector).ok_or("Invalid saved structure sector")?;
                        let (_, bytes) =
                            super::super::sector::read_base_sector(vfs, map, coordinates)?;
                        let objects = crate::sector::objects::decode(&bytes)?;
                        entry.insert(objects.placed_structure_indices().collect::<BTreeSet<_>>());
                    }
                    if !records[&sector].contains(&record) {
                        return Err(format!(
                            "Saved structure {map}/{sector}:{record} is unavailable"
                        )
                        .into());
                    }
                }
            }
        }
        let portals = self.locks.iter().filter_map(|(id, _)| match id {
            abilities::LockId::Door(id) => Some(id),
            _ => None,
        });
        for &(sector, record) in self
            .changed
            .iter()
            .map(|(id, _)| id)
            .chain(&self.unlocked)
            .chain(portals)
        {
            if let std::collections::btree_map::Entry::Vacant(entry) = sectors.entry(sector) {
                let coordinates =
                    Coordinates::from_id(sector).ok_or("Invalid saved door sector")?;
                let (_, bytes) = super::super::sector::read_base_sector(vfs, map, coordinates)?;
                let objects = crate::sector::objects::decode(&bytes)?;
                entry.insert(objects.portals.into_iter().map(|door| door.index).collect());
            }
            if !sectors[&sector].contains(&record) {
                return Err(format!("Saved door {map}/{sector}:{record} is unavailable").into());
            }
        }
        Ok(())
    }
}

impl DoorStates {
    pub(super) fn toggle_scenery(&mut self, id: Id) {
        if !self.switched_off.remove(&id) {
            self.switched_off.insert(id);
        }
    }

    pub(super) fn script_pose(
        &mut self,
        portal: &crate::content::script::TimerPortal,
        set: Option<bool>,
    ) -> bool {
        let open = self
            .poses
            .get(&portal.record)
            .map_or(portal.originally_open, |change| change.open);
        if let Some(next) = set.filter(|&next| next != open) {
            self.poses.insert(
                portal.record,
                Change {
                    open: next,
                    started: None,
                },
            );
            self.pending.remove(&portal.record);
            // CE portal_toggle moves the leaf directly. Only an ordinary door
            // animation goal schedules AG_PEND_CLOSING_DOOR.
        }
        open
    }

    pub fn for_save(&self) -> SavedDoors {
        SavedDoors {
            switched_off: self.switched_off.clone(),
            pending: Some(
                self.pending
                    .iter()
                    .map(|(&id, &goal)| {
                        (
                            id,
                            PendingClose {
                                delay: goal.remaining(self.last_tick),
                                since: None,
                                ..goal
                            },
                        )
                    })
                    .collect(),
            ),
            structures: self.structures.iter().map(|(k, v)| (*k, *v)).collect(),
            changed: self
                .poses
                .iter()
                .map(|(&id, state)| (id, state.open))
                .collect(),
            locks: self
                .locks
                .iter()
                .map(|(id, lock)| (*id, lock.clone()))
                .collect(),
            unlocked: self.developer_unlocked.iter().copied().collect(),
        }
    }

    pub fn from_save(saved: &SavedDoors) -> Result<Self, String> {
        let changed: BTreeMap<_, _> = saved
            .changed
            .iter()
            .map(|&(id, open)| {
                (
                    id,
                    Change {
                        open,
                        started: None,
                    },
                )
            })
            .collect();
        let unlocked: BTreeSet<_> = saved.unlocked.iter().copied().collect();
        let mut pending = BTreeMap::new();
        for &(id, goal) in saved.pending.iter().flatten() {
            if !changed.get(&id).is_some_and(|p| p.open)
                || goal.delay > CLOSE_INTERVAL + Duration::from_secs(3)
                || pending.insert(id, goal).is_some()
            {
                return Err("Invalid saved portal closing goal".into());
            }
        }
        // Old saves only have the changed pose. Recheck eligibility against the
        // winning portal record when its sector becomes active.
        for (&id, change) in &changed {
            if change.open && saved.pending.is_none() {
                pending.entry(id).or_insert(PendingClose {
                    delay: CLOSE_INTERVAL,
                    clear: false,
                    since: None,
                });
            }
        }
        if changed.len() != saved.changed.len() || unlocked.len() != saved.unlocked.len() {
            return Err("Duplicate door identities in save".into());
        }
        let locks: BTreeMap<_, _> = saved.locks.iter().cloned().collect();
        if locks.len() != saved.locks.len() {
            return Err("Duplicate saved lock".into());
        }
        let structures: BTreeMap<_, _> = saved.structures.iter().copied().collect();
        if structures.len() != saved.structures.len() || structures.values().any(|v| v.damage < 0) {
            return Err("Invalid saved object damage".into());
        }
        Ok(Self {
            switched_off: saved.switched_off.clone(),
            structures,
            actor_occupancy: BTreeMap::new(),
            vacated: BTreeMap::new(),
            spell_holds: BTreeSet::new(),
            poses: changed,
            pending,
            last_tick: Duration::ZERO,
            developer_unlocked: unlocked,
            locks,
        })
    }
}

impl DoorStates {
    pub(super) fn container_removed(&self, id: crate::sector::objects::OriginalId) -> bool {
        self.structures
            .get(&destruction::ObjectId::Container(id))
            .is_some_and(|s| s.busted)
    }

    pub(super) fn flags(&self, id: abilities::LockId, original: u32) -> u32 {
        self.locks
            .get(&id)
            .map_or(original, |change| change.flags(original))
            | if self.spell_holds.contains(&id) { 4 } else { 0 }
    }

    fn script_lock(&mut self, id: abilities::LockId, flags: u32, command: ScriptLock, now: u64) {
        let locked = command == ScriptLock::Lock;
        let was_locked = self.flags(id, flags) & 1 != 0;
        if was_locked != locked {
            let change = self.locks.entry(id).or_default();
            change.locked = Some(locked);
            if command == ScriptLock::UnlockTemporarily {
                change.relock_at.insert(now.saturating_add(3600));
            }
        }
    }

    pub(super) fn expire_locks(&mut self, now: u64) -> bool {
        let mut closed = false;
        for (id, change) in &mut self.locks {
            if change.expire(now) {
                if let abilities::LockId::Door(id) = id {
                    self.pending.remove(id);
                    self.poses.insert(
                        *id,
                        Change {
                            open: false,
                            started: None,
                        },
                    );
                }
                closed = true;
            }
        }
        closed
    }

    pub(super) fn is_open(&self, door: &Door) -> bool {
        self.poses
            .get(&door.id)
            .map_or(door.originally_open, |change| change.open)
    }

    pub(super) fn diagnostic(&self, door: &Door, cache: &SectorCache) -> serde_json::Value {
        let open = self.is_open(door);
        let id = abilities::LockId::Door(door.id);
        let flags = self.flags(id, door.flags);
        serde_json::json!({"difficulty":door.difficulty, "effective_flags":flags,"lock_change":self.locks.get(&id), "kind":door.kind.name(),"open":open,"flags":door.flags,"movable":door.frames.len()>1,"notify_npc":door.notify,
            "locked":!self.developer_unlocked.contains(&door.id)&&locked(flags,cache.hour),
            "developer_unlock":self.developer_unlocked.contains(&door.id),"unlock_script":door.unlock_script,
            "key_id":door.key_id,"matching_key":cache.inventory.matching_key(door.key_id).map(|id| id.key()),
            "unlock_check":door.inspect_unlock(cache.hour, &cache.scripts, cache.player.as_ref().map(Player::tile), Actor::Player).err(),
            "destination":door.destination,"use_script":door.use_script,"use_source":door.on_use.as_ref().and_then(|h|h.as_ref().ok()).map(|h|super::super::diagnostics::source(&h.1.source)), "use_issue":door.on_use.as_ref().and_then(|h|h.as_ref().err())})
    }

    pub(super) fn unlock(&mut self, door: &Door) -> Result<bool, String> {
        if door.unlock_script > 0
            || self.flags(abilities::LockId::Door(door.id), door.flags) & 6 != 0
        {
            return Err("Door has a scripted, jammed or magical restriction".into());
        }
        Ok(self.developer_unlocked.insert(door.id))
    }
}

impl DoorStates {
    pub(super) fn clear_actor_occupancy(&mut self) {
        self.actor_occupancy.clear();
    }

    pub(super) fn occupy_actor_tile(&mut self, tile: Tile, id: OriginalId) {
        self.actor_occupancy.entry(tile).or_default().push(id);
    }

    pub(super) fn leave_actor_tile(&mut self, tile: Tile, id: OriginalId) {
        let occupants = self
            .actor_occupancy
            .get_mut(&tile)
            .expect("projected actor occupancy");
        let index = occupants
            .iter()
            .position(|&actor| actor == id)
            .expect("moving occupant");
        occupants.swap_remove(index);
        if occupants.is_empty() {
            self.actor_occupancy.remove(&tile);
        }
    }

    pub(super) fn cell(
        &self,
        sector: &CachedSector,
        tile: Tile,
        base: collision::Cell,
        can_pass: impl Fn(OriginalId) -> bool,
    ) -> collision::Cell {
        let mut cell = base;
        if let Some(v) = self.vacated.get(&tile) {
            cell = cell.vacate(v.mobiles).remove_scenery(v.scenery);
            for &dir in &v.edges {
                cell = cell.portal_state(dir, false, true);
            }
        }
        if self
            .actor_occupancy
            .get(&tile)
            .is_some_and(|ids| ids.iter().any(|&id| !can_pass(id)))
        {
            cell = cell.occupied();
        }
        for key in sector.doors_at.get(&tile).into_iter().flatten() {
            let Action::Door(door) = &sector.interactions[key].action else {
                continue;
            };
            if self.switched_off.contains(&door.id) {
                cell = cell.portal_state(door.direction, door.originally_open, true);
                continue;
            }
            if self
                .structures
                .get(&destruction::ObjectId::Record(door.id))
                .is_some_and(|v| v.busted)
            {
                continue;
            } else if let Some(change) = self.poses.get(&door.id) {
                cell = cell.portal_state(door.direction, door.originally_open, change.open);
            }
        }
        cell
    }

    fn change(
        &mut self,
        door: &Door,
        tick: Duration,
        hour: u8,
        access: bool,
        from: Tile,
        context: (&mut State, &mut super::inventory::Session, Actor),
    ) -> Result<bool, String> {
        let (scripts, inventory, actor) = context;
        if self
            .poses
            .get(&door.id)
            .is_some_and(|change| door.delay(*change, tick).is_some())
        {
            return Err("door is moving".into());
        }
        let unlock = if !self.is_open(door) {
            door.may_open(
                self,
                hour,
                self.developer_unlocked.contains(&door.id) || access,
                scripts,
                from,
                actor,
            )?
        } else {
            PortalUnlock::default()
        };
        if door.frames.len() <= 1 {
            return Err(format!("{} cannot be moved", door.kind.name()));
        }
        if let Some(staged) = door.staged_use(hour, from, actor, scripts)? {
            inventory.apply_quest_rewards(&staged.quests, &scripts.quests)?;
            inventory.update_awards(&staged, scripts);
            *scripts = staged;
        }
        let open = self.toggle_pose(door, tick)?;
        unlock.commit(scripts);
        Ok(open)
    }

    fn toggle_pose(&mut self, door: &Door, tick: Duration) -> Result<bool, String> {
        if door.frames.len() == 1 {
            return Err(format!("{} cannot be moved", door.kind.name()));
        }
        let open = !self.is_open(door);
        self.poses.insert(
            door.id,
            Change {
                open,
                started: (door.kind == Kind::Door).then_some(tick),
            },
        );
        if open
            && let Some(goal) = PendingClose::after_open(door.kind, door.flags, door.period, tick)
        {
            self.pending.insert(door.id, goal);
        } else {
            self.pending.remove(&door.id);
        }
        Ok(open)
    }
}

impl Door {
    pub(super) fn script_target(
        &self,
        world: &InteractiveWorld,
        key: WorldOrder,
    ) -> crate::content::script::PortalTarget {
        crate::content::script::PortalTarget {
            object: self.script_object(&world.map),
            name: world.cache.structure(key).and_then(|s| s.fields.name),
            flags: self.flags,
            lock: None,
            open: world.cache.door_states.is_open(self),
            toggled: false,
            off: false,
        }
    }

    fn script_object(&self, map: &str) -> crate::content::script::TimerPortal {
        crate::content::script::TimerPortal {
            map: map.to_owned(),
            record: self.id,
            tile: self.tile,
            originally_open: self.originally_open,
            fixed: self.frames.len() <= 1,
        }
    }

    pub(super) fn has_destination(&self) -> bool {
        self.destination.is_some()
    }
    fn staged_use(
        &self,
        hour: u8,
        from: Tile,
        actor: Actor,
        scripts: &State,
    ) -> Result<Option<State>, String> {
        if let Some(handler) = &self.on_use {
            let (attachment, script) = handler.as_deref().map_err(Clone::clone)?;
            if scripts
                .detached
                .get(&attachment.owner)
                .is_some_and(|events| events.contains(&attachment.event))
            {
                return Ok(None);
            }
            if script.code().trap_flags().is_some() {
                if scripts
                    .traps
                    .get(&attachment.owner)
                    .is_none_or(|s| s.armed())
                {
                    return Err("The portal's Use trap is armed".into());
                }
            } else {
                let mut staged = scripts.clone();
                let result = script
                    .execute(
                        &portal_invocation(attachment, hour, self.tile, Some(from), actor, scripts),
                        &mut staged,
                    )
                    .map_err(|error| {
                        format!(
                            "Use {} from {}: {error}",
                            script.source.virtual_path, script.source
                        )
                    })?;
                if result.outcome != (Outcome::Return { run_default: true }) {
                    return Err(format!(
                        "Use {} disallows the default action at statement {}",
                        script.source.virtual_path, result.statement
                    ));
                }
                return Ok(Some(staged));
            }
        }
        Ok(None)
    }
}

pub(super) fn check_lock(
    object: &str,
    flags: u32,
    hour: u8,
    authorized: bool,
) -> Result<(), String> {
    if flags & 2 != 0 {
        return Err(format!("{object} is jammed"));
    }
    if flags & 4 != 0 {
        return Err(format!("{object} is magically held"));
    }
    if !authorized && locked(flags, hour) {
        return Err(format!("{object} is locked"));
    }
    Ok(())
}

pub(super) fn locked(flags: u32, hour: u8) -> bool {
    // CE object_locked_get. ALWAYS_LOCKED gates the indoor egress exception
    // in ai_attempt_open_portal, rather than replacing OPF_LOCKED.
    if flags & (8 | 0x80) != 0 {
        return false;
    } // NEVER_LOCKED
    let day = (7..=21).contains(&hour);
    flags & 1 != 0 && (flags & 0x20 == 0 || day) && (flags & 0x40 == 0 || !day)
}

impl Door {
    pub(super) fn object_flags(&self, states: &DoorStates, original: u32) -> u32 {
        let Some(change) = states.poses.get(&self.id) else {
            return original;
        };
        // CE portal_open/close preserves OF_SEE_THROUGH on windows.
        let mask = if self.kind == Kind::Window {
            0x420
        } else {
            0x430
        };
        if change.open {
            original | mask
        } else {
            original & !mask
        }
    }

    pub(super) fn direct_transition(&self) -> bool {
        self.destination.is_some() && self.unlock_script == 0 && self.flags & 7 == 0
    }

    pub(super) fn within_reach(&self, player: Tile) -> bool {
        if self.direct_transition() {
            self.tile.0.abs_diff(player.0) + self.tile.1.abs_diff(player.1) <= 1
        } else {
            self.tile == player || neighbor(self.tile, self.direction) == Some(player)
        }
    }

    fn inspect_unlock(
        &self,
        hour: u8,
        scripts: &State,
        from: Option<Tile>,
        actor: Actor,
    ) -> Result<PortalUnlock, String> {
        let mut unlock = PortalUnlock::default();
        check_handler_as(
            &self.unlock,
            hour,
            scripts,
            self.tile,
            from,
            actor,
            Some(&mut unlock),
        )?;
        Ok(unlock)
    }

    fn may_open(
        &self,
        states: &DoorStates,
        hour: u8,
        unlocked: bool,
        scripts: &State,
        from: Tile,
        actor: Actor,
    ) -> Result<PortalUnlock, String> {
        let unlock = self.inspect_unlock(hour, scripts, Some(from), actor)?;
        check_lock(
            self.kind.name(),
            states.flags(abilities::LockId::Door(self.id), self.flags),
            hour,
            unlocked,
        )?;
        if let Some(Err(issue)) = &self.on_use {
            return Err(issue.clone());
        }
        Ok(unlock)
    }

    fn index(&self, change: Change, tick: Duration) -> usize {
        let Some(started) = change.started else {
            return if change.open {
                self.frames.len() - 1
            } else {
                0
            };
        };
        let step =
            (tick.saturating_sub(started).as_millis() / self.period.as_millis()).min(2) as usize;
        if change.open { step + 1 } else { 2 - step }
    }

    fn delay(&self, change: Change, tick: Duration) -> Option<Duration> {
        let n = tick.saturating_sub(change.started?).as_millis();
        let p = self.period.as_millis();
        (n < 2 * p).then(|| Duration::from_millis((p - n % p) as u64))
    }

    fn pose(&self, states: &DoorStates, tick: Duration) -> usize {
        states.poses.get(&self.id).map_or(
            usize::from(self.originally_open) * (self.frames.len() - 1),
            |change| self.index(*change, tick),
        )
    }

    pub(super) fn art_frame(&self, states: &DoorStates, tick: Duration) -> usize {
        self.frames[self.pose(states, tick)].2
    }

    pub(super) fn draw<'a>(
        &'a self,
        states: &DoorStates,
        tick: Duration,
    ) -> (&'a Arc<LoadedFrame>, SpriteDraw<'a>) {
        let (asset, anchor, _) = &self.frames[self.pose(states, tick)];
        (
            asset,
            SpriteDraw {
                frame: &asset.decoded.frame,
                anchor: *anchor,
            },
        )
    }
}

pub(super) fn prepare(
    vfs: &mut Vfs,
    frames: &mut FrameCache,
    room: &super::super::scenery::Room,
    map: &str,
    sector: u64,
    reference: Tile,
) -> BTreeMap<WorldOrder, Target> {
    let mut targets = BTreeMap::new();
    for portal in &room.portals {
        let tile = portal.placement.tile;
        let owner = format!("{map}/{sector}:{}", portal.record.index);
        let use_handler = handler(vfs, &owner, Event::Use, portal.use_script, portal.use_local);
        let destination = use_handler
            .as_ref()
            .and_then(|handler| handler.as_ref().ok())
            .and_then(|handler| super::super::jumps::decode_use(handler.1.code()).ok());
        let direct_transition = destination.is_some()
            && portal.unlock_script == 0
            && portal.appearance.portal_flags & 7 == 0;
        let action = {
            let build = || -> Result<_, Box<dyn std::error::Error>> {
                let art = portal.art;
                let first = usize::from(art.first_opening_frame());
                let mut sequence = Vec::with_capacity(4);
                let indices: &[usize] = if direct_transition
                    || art.damaged
                    || portal.artwork.decoded.frame_count == 1
                {
                    &[usize::from(art.frame)]
                } else if art.kind == Kind::Window {
                    &[0, 1]
                } else {
                    &[0, first, first + 1, first + 2]
                };
                for &index in indices {
                    let asset = frames.load(
                        vfs,
                        &portal.artwork.source.virtual_path,
                        index,
                        art.palette,
                        art.mirror_x,
                    )?;
                    let frame = &asset.decoded.frame;
                    if frame.width > 512 || frame.height > 512 {
                        return Err("animated door exceeds the supported dimensions".into());
                    }
                    let anchor = portal
                        .placement
                        .draw_with_pivot(frame, reference, art.pivot(frame))
                        .ok_or("door pivot overflow")?
                        .anchor;
                    sequence.push((asset, anchor, index));
                }
                let fps = sequence[0].0.decoded.frames_per_second;
                let period = Duration::from_millis((1000 / fps.max(1)).clamp(16, 800) as u64);
                Ok(Door {
                    id: (sector, portal.record.index),
                    kind: art.kind,
                    tile,
                    direction: art.rotation | 1,
                    originally_open: portal.state == crate::content::portal::PortalState::Open,
                    flags: portal.appearance.portal_flags,
                    sound_effect: portal.sound_effect,
                    unlock_script: portal.unlock_script,
                    notify: portal.notify,
                    difficulty: portal.difficulty,
                    key_id: portal.key_id,
                    rotation: art.rotation,
                    offset: portal.placement.pixel_offset,
                    unlock: handler(
                        vfs,
                        &owner,
                        Event::Unlock,
                        portal.unlock_script,
                        portal.unlock_local,
                    ),
                    use_script: portal.use_script,
                    on_use: if destination.is_none() {
                        use_handler
                    } else {
                        None
                    },
                    destination,
                    frames: sequence,
                    period,
                })
            };
            match build() {
                Ok(door) => Action::Door(Box::new(door)),
                Err(error) => Action::Unsupported(error.to_string()),
            }
        };
        targets.insert((true, portal.order()), Target { tile, action });
    }
    for object in &room.scenery {
        let action = if object.art.family == 22 {
            let owner = format!("{map}/{sector}:{}", object.record.index);
            Action::Bed {
                handler: handler(vfs, &owner, Event::Use, object.use_script, object.use_local),
                occupied: object.bed_occupied,
            }
        } else if object.use_script > 0 {
            let owner = format!("{map}/{sector}:{}", object.record.index);
            let handler = handler(vfs, &owner, Event::Use, object.use_script, object.use_local)
                .expect("positive Use script");
            match handler {
                Ok(pair)
                    if pair.1.code().opens_document() || pair.1.code().trap_flags().is_some() =>
                {
                    Action::SceneryUse(pair)
                }
                Ok(pair) => match crate::content::jumps::decode_use(pair.1.code()) {
                    Ok(destination) => Action::Travel(destination),
                    Err(_) => Action::SceneryUse(pair),
                },
                Err(error) => Action::Unsupported(error),
            }
        } else {
            continue;
        };
        targets.insert(
            (true, object.order()),
            Target {
                tile: object.tile,
                action,
            },
        );
    }
    targets
}

impl SectorCache {
    pub(super) fn player_can_jump_window(&self) -> bool {
        let art = self
            .player_form()
            .map(|form| form.art)
            .or_else(|| self.player.as_ref().map(|player| player.appearance.art));
        art.is_some_and(|art| collision::can_jump_window(art, self.player_spell_flags()))
    }

    fn passage_companion(&self, id: OriginalId) -> bool {
        self.scripts
            .followers
            .get(&id.key())
            .is_some_and(|f| !f.dead)
            || self
                .inventory
                .magick
                .controlled_orders()
                .any(|(controlled, _)| controlled == id)
    }

    pub(super) fn movement_cells(
        &self,
        mover: Option<OriginalId>,
        can_jump: bool,
    ) -> MovementCells<'_> {
        let combat = &self.inventory.combat;
        let through_party = match mover {
            Some(id) => !combat.contains_actor(id) && self.passage_companion(id),
            None => !combat.armed && !combat.active(),
        };
        MovementCells {
            cache: self,
            through_party,
            player: mover.and_then(|_| self.player.as_ref().map(|p| p.tile())),
            can_jump,
        }
    }

    /// The planning edge may open a single portal. Movement still uses
    /// the real collision grid and never executes that edge while it is closed.
    fn planned_edge(
        &self,
        tile: Tile,
        direction: u8,
        cell: impl Fn(Tile) -> Option<collision::Cell>,
    ) -> Option<(Tile, Option<(WorldOrder, &Door)>)> {
        if let Some(next) = collision::step(tile, direction, &cell) {
            return Some((next, None));
        }
        if direction & 1 == 0 {
            return None;
        }
        let next = neighbor(tile, direction)?;
        for (door_tile, edge) in [(tile, direction), (next, (direction + 4) % 8)] {
            let (sector, _) = self.entries.get(&tile_sector_id(door_tile))?;
            for &key in sector.doors_at.get(&door_tile).into_iter().flatten() {
                let Action::Door(door) = &sector.interactions[&key].action else {
                    continue;
                };
                if door.direction == edge
                    && !self.door_states.switched_off.contains(&door.id)
                    && door.frames.len() > 1
                    && !self.door_states.is_open(door)
                    && collision::step(tile, direction, |at| {
                        let current = cell(at)?;
                        Some(if at == door_tile {
                            current.portal_state(door.direction, false, true)
                        } else {
                            current
                        })
                    })
                    .is_some()
                {
                    return Some((next, Some((key, door))));
                }
            }
        }
        None
    }

    /// ai_attempt_open_portal grants an independent NPC passage through ordinary
    /// locked doors. Jammed, magically held and always-locked portals retain their checks.
    pub(super) fn npc_door_step(
        &mut self,
        from: Tile,
        goal: Tile,
        now: Duration,
        user: &NpcDoorAccess,
    ) -> Option<NpcDoorStep> {
        let Actor::Npc(id, _) = user.actor else {
            return None;
        };
        let movement = self.movement_cells(Some(id), user.can_jump);
        let cell = |tile| movement.cell(tile, Some(goal));
        cell(goal)?;
        let route = super::super::player::path::find_with(from, goal, |tile, dir| {
            let next = neighbor(tile, dir)?;
            if next == goal && collision::can_reach_container(tile, next, cell) {
                return Some((next, 0));
            }
            let (next, door) = self.planned_edge(tile, dir, cell)?;
            if let Some((_, door)) = door {
                if door.destination.is_some() {
                    return None;
                }
                let access = user.authorized(self, door, tile);
                door.may_open(
                    &self.door_states,
                    self.hour,
                    access,
                    &self.scripts,
                    tile,
                    user.actor,
                )
                .ok()?;
                door.staged_use(self.hour, tile, user.actor, &self.scripts)
                    .ok()?;
            }
            Some((next, if door.is_some() { 20 } else { 0 }))
        })?;
        let dir = *route.front()?;
        let (next, door) = self.planned_edge(from, dir, cell)?;
        if let Some((key, door)) = door {
            let access = user.authorized(self, door, from);
            let (sector, _) = self.entries.get(&tile_sector_id((key.1.2, key.1.1)))?;
            let Action::Door(door) = &sector.interactions[&key].action else {
                return None;
            };
            let revision = self.inventory.revision;
            self.door_states
                .change(
                    door,
                    now,
                    self.hour,
                    access,
                    from,
                    (&mut self.scripts, &mut self.inventory, user.actor),
                )
                .ok()?;
            let sound = door.sound_effect.filter(|s| *s > 0);
            if self.inventory.revision != revision {
                self.update_character_movement();
            }
            return Some(NpcDoorStep::Opened(sound));
        }
        Some(NpcDoorStep::Move(dir, next))
    }

    fn key_or_egress(&self, door: &Door, from: Tile) -> bool {
        self.inventory.matching_key(door.key_id).is_some() || self.indoor_egress(door, from)
    }

    fn indoor_egress(&self, door: &Door, from: Tile) -> bool {
        // CE ai_is_indoor_to_outdoor_transition tests the leaf's floor and its rotation neighbor.
        // The two interaction tiles are the leaf itself (location_rot returns 5
        // for coincident tiles) and the neighbor facing back across its edge.
        if door.flags & 0x10 != 0 || from != door.tile || matches!(door.rotation, 0..=2) {
            return false;
        }
        self.outdoor_at(door.tile) == Some(false)
            && neighbor(door.tile, door.rotation).and_then(|tile| self.outdoor_at(tile))
                == Some(true)
    }

    pub(super) fn plan_route(
        &mut self,
        goal: Tile,
        run: bool,
    ) -> Result<(usize, Option<WorldOrder>), String> {
        let origin = self
            .player
            .as_ref()
            .ok_or("no active player")?
            .route_origin();
        let mut route = self.player_path(origin, goal, false)?;
        let count = route.len();
        let mut pending = None;
        if !self.collision_disabled {
            let movement = self.movement_cells(None, self.player_can_jump_window());
            let mut tile = origin;
            for (index, &direction) in route.iter().enumerate() {
                let (next, door) = self
                    .planned_edge(tile, direction, |at| movement.cell(at, None))
                    .expect("planned edge");
                if let Some((key, _)) = door {
                    pending = Some(key);
                    route.truncate(index);
                    break;
                }
                tile = next;
            }
        }
        self.player
            .as_mut()
            .expect("active player")
            .follow_route(route, run);
        Ok((count, pending))
    }

    /// Also used for atlas previews. No movement, door uses or pending
    /// interactions are committed until plan_route installs a leg.
    pub(super) fn player_path(
        &self,
        origin: Tile,
        goal: Tile,
        exact: bool,
    ) -> Result<std::collections::VecDeque<u8>, String> {
        if prevents_movement(self.player_spell_flags()) {
            return Err("Movement prevented by Entangle".into());
        }
        if self.collision_disabled {
            if !Self::available_tile(&self.entries, goal) {
                return Err("destination sector is unavailable".into());
            }
            return super::super::player::path::find_with(origin, goal, |tile, direction| {
                Self::unrestricted_step(&self.entries, tile, direction).map(|next| (next, 0))
            })
            .ok_or_else(|| "destination is beyond the loaded route".into());
        }
        let movement = self.movement_cells(None, self.player_can_jump_window());
        let cell = |tile| movement.cell(tile, None);
        let approach_party = !collision::can_stand(movement.cell(goal, Some(goal)))
            && collision::can_stand(cell(goal));
        if exact && !collision::can_stand(movement.cell(goal, Some(goal))) {
            return Err("cannot stand at the waypoint".into());
        }
        let find = |allow_locked: bool| {
            super::super::player::path::find_with(origin, goal, |tile, direction| {
                let (next, door) = self.planned_edge(tile, direction, cell)?;
                if next == goal
                    && approach_party
                    && tile != origin
                    && !collision::can_stand(movement.cell(tile, Some(tile)))
                {
                    return None;
                }
                if !allow_locked && let Some((_, door)) = door {
                    door.may_open(
                        &self.door_states,
                        self.hour,
                        self.door_states.developer_unlocked.contains(&door.id)
                            || self.key_or_egress(door, tile),
                        &self.scripts,
                        tile,
                        Actor::Player,
                    )
                    .ok()?;
                }
                let known_trap = self.floor_trap(next).is_some_and(|t| {
                    t.state(&self.scripts) == crate::content::script::TrapState::Discovered
                });
                Some((
                    next,
                    20 * u64::from(door.is_some()) + 80 * u64::from(known_trap),
                ))
            })
        };
        if let Some(mut route) = find(false) {
            if approach_party {
                route.pop_back();
            }
            return Ok(route);
        }
        let mut tile = origin;
        for direction in find(true).into_iter().flatten() {
            let (next, door) = self
                .planned_edge(tile, direction, cell)
                .expect("planned edge");
            if let Some((_, door)) = door {
                door.may_open(
                    &self.door_states,
                    self.hour,
                    self.door_states.developer_unlocked.contains(&door.id)
                        || self.key_or_egress(door, tile),
                    &self.scripts,
                    tile,
                    Actor::Player,
                )?;
            }
            tile = next;
        }
        Err("cannot reach the destination".into())
    }

    pub(super) fn door_opening_delay(&self, key: WorldOrder, tick: Duration) -> Option<Duration> {
        let Action::Door(door) = &self.target(key)?.action else {
            return None;
        };
        let change = self.door_states.poses.get(&door.id)?;
        (change.started? + 2 * door.period).checked_sub(tick)
    }
    pub(super) fn target(&self, key: WorldOrder) -> Option<&Target> {
        if !key.0 {
            return None;
        }
        if self.structure(key).is_some_and(|s| {
            s.switched_off(&self.door_states)
                || self
                    .door_states
                    .structures
                    .get(&s.id)
                    .is_some_and(|v| v.busted)
        }) {
            return None;
        }
        if let Some(target) = self.dropped_targets.get(&key) {
            return Some(target);
        }
        let tile = (key.1.2, key.1.1);
        let target = self
            .entries
            .get(&tile_sector_id(tile))?
            .0
            .interactions
            .get(&key)?;
        // An immutable sector still contains the authored target after the actor leaves.
        if matches!(target.action, Action::Npc(id) if self.inventory.displaced_actor(id).is_some()
            || self.inventory.magick.decayed(&id.key()))
        {
            return None;
        }
        Some(target)
    }

    pub(super) fn player_cell(
        entries: &BTreeMap<u64, (CachedSector, Option<u64>)>,
        states: &DoorStates,
        tile: Tile,
    ) -> Option<collision::Cell> {
        let (sector, _) = entries.get(&tile_sector_id(tile))?;
        Some(
            states.cell(sector, tile, sector.collision.as_ref()?.cell(tile), |_| {
                false
            }),
        )
    }

    pub(super) fn interaction_frame<'a>(
        &'a self,
        raster: &Raster,
        elapsed: Duration,
    ) -> Option<(&'a Arc<LoadedFrame>, SpriteDraw<'a>)> {
        if !raster.key.0 {
            return None;
        }
        if let Some(Action::Npc(id) | Action::Summon(id)) =
            self.target(raster.key).map(|t| &t.action)
            && let Some((frame, offset)) = self.inventory.combat.sprite(Some(*id), elapsed)
        {
            let mut draw = raster.frame_draw(frame);
            draw.anchor.0 += offset.0;
            draw.anchor.1 += offset.1;
            return Some((frame, draw));
        }
        if let Some((_, frame)) = self
            .speaking_pose
            .as_ref()
            .filter(|(key, _)| *key == raster.key)
        {
            return Some((frame, raster.frame_draw(frame)));
        }
        raster.key.1.6?;
        match &self.target(raster.key)?.action {
            Action::Door(door) => Some(door.draw(&self.door_states, elapsed)),
            _ => None,
        }
    }

    pub(super) fn interactable(&self, key: WorldOrder) -> bool {
        self.target(key).is_some()
    }

    #[cfg(test)]
    pub(super) fn pick(
        &self,
        point: (i64, i64),
        reference: Tile,
        elapsed: Duration,
    ) -> Option<WorldOrder> {
        self.pick_raster(point, reference, elapsed, false)
            .filter(|&key| self.interactable(key))
    }

    pub(super) fn pick_raster(
        &self,
        point: (i64, i64),
        reference: Tile,
        elapsed: Duration,
        inspect: bool,
    ) -> Option<WorldOrder> {
        self.raster_hits(point, reference, elapsed, inspect).next()
    }

    pub(super) fn roof_hit(&self, point: (i64, i64), reference: Tile) -> bool {
        let roof = point
            .1
            .checked_add(120)
            .and_then(|y| crate::isometric::world_tile_at_pixel((point.0, y), reference))
            .and_then(|tile| self.raster_index(roof_key(roof::cell_center(tile))))
            .map(|index| &self.ordered[index]);
        roof.is_some_and(|r| self.raster_revealed(r) && hits(r.frame_draw(&r.frame), point))
    }

    pub(super) fn raster_hits(
        &self,
        point: (i64, i64),
        reference: Tile,
        elapsed: Duration,
        inspect: bool,
    ) -> impl Iterator<Item = WorldOrder> + '_ {
        let covered = self.roof_hit(point, reference);
        // Terrain cannot own an interaction. Most scenery can also be
        // rejected before querying roofs, door states or combat poses.
        let first = self.ordered.partition_point(|r| !r.key.0);
        self.ordered[first..]
            .iter()
            .rev()
            .take_while(move |_| !covered)
            .filter(move |raster| {
                let b = raster.bounds;
                ((point.0 >= b.min.0 && point.0 < b.max.0 &&
                  point.1 >= b.min.1 && point.1 < b.max.1)
                    || raster.key.1.6.is_some()
                    || self.active_actors.contains_key(&raster.key)
                    || self.speaking_pose.as_ref().is_some_and(|(key,_)| *key == raster.key))
                    // CE sub_43D9F0 skips walls with OWAF_TRANS_LEFT or
                    // OWAF_TRANS_RIGHT during object hit testing.
                    && (inspect || self.pointer_enabled(raster))
                    && !matches!(raster.object_light, ObjectLight::Roof)
                    && self.raster_revealed(raster)
            })
            .filter_map(move |raster| {
                let sprite = self.interaction_frame(raster, elapsed).map_or_else(
                    || raster.frame_draw(raster.asset_at(elapsed, self.fidget)),
                    |(_, sprite)| sprite,
                );
                hits_scaled(sprite, point, raster.scale).then_some(raster.key)
            })
    }

    pub(super) fn pointer_enabled(&self, raster: &Raster) -> bool {
        !raster.hidden && !raster.click_through && !self.faded_walls.contains_key(&raster.key)
    }

    pub(super) fn approach(&mut self, key: WorldOrder, run: bool) -> Option<usize> {
        let target = self.target(key)?;
        let from = self.player.as_ref()?.route_origin();
        if matches!(target.action, Action::Npc(_))
            && npc::in_range(from, target.tile)
            && self.npc_can_receive_talk(key)
        {
            return Some(0);
        }
        self.approach_adjacent(key, run)
    }

    pub(super) fn approach_adjacent(&mut self, key: WorldOrder, run: bool) -> Option<usize> {
        let target = self.target(key)?;
        let tile = target.tile;
        let directions: &[u8] = match &target.action {
            Action::Door(door) if !door.direct_transition() => {
                std::slice::from_ref(&door.direction)
            }
            Action::Container(_) | Action::Npc(_) | Action::Summon(_) => &[0, 1, 2, 3, 4, 5, 6, 7],
            _ => &[1, 3, 5, 7],
        };
        let entries = &self.entries;
        let states = &self.door_states;
        let can_jump = self.player_can_jump_window();
        let cell = |tile| {
            Self::player_cell(entries, states, tile).map(|c| c.for_window_traversal(can_jump))
        };
        let reachable = |from| match &target.action {
            Action::Container(_) | Action::Npc(_) | Action::Summon(_) => {
                collision::can_reach_container(from, tile, cell)
            }
            Action::Pickup(_) => Self::can_reach_item(from, tile, cell),
            _ => true,
        };
        let origin = self.player.as_ref()?.route_origin();
        let mut goals = std::iter::once(tile).chain(
            directions
                .iter()
                .filter_map(|&direction| neighbor(tile, direction)),
        );
        // AG_USE_OBJECT and AG_USE_CONTAINER try reach before AG_MOVE_NEAR_OBJ.
        // Keep door side, corner and item checks, without planning a step.
        if prevents_movement(self.player_spell_flags()) {
            return (goals.any(|from| from == origin) && reachable(origin)).then_some(0);
        }
        let movement = self.movement_cells(None, can_jump);
        let choice = goals
            .filter(|&from| reachable(from))
            .filter_map(|goal| {
                super::super::player::path::find(origin, goal, |at| movement.cell(at, Some(goal)))
            })
            .min_by_key(|route| route.len());
        let count = choice.as_ref().map(|route| route.len());
        self.player
            .as_mut()?
            .follow_route(choice.unwrap_or_default(), run);
        count
    }

    pub(super) fn use_target(
        &mut self,
        key: WorldOrder,
        tick: Duration,
        sound: &mut Option<i32>,
    ) -> Option<Result<Option<Destination>, String>> {
        self.target(key)?;
        let (sector, _) = self.entries.get(&tile_sector_id((key.1.2, key.1.1)))?;
        let target = sector.interactions.get(&key)?;
        let player = self.player.as_ref()?;
        if player.moving() {
            return None;
        }
        let tile = player.tile();
        let facing = player.facing();
        let near = match &target.action {
            Action::Door(door) => door.within_reach(tile),
            _ => tile.0.abs_diff(target.tile.0) + tile.1.abs_diff(target.tile.1) <= 1,
        };
        if !near {
            return Some(Err("cannot reach the object".into()));
        }
        match &target.action {
            Action::Door(door) => {
                let access = self.key_or_egress(door, tile);
                if let Some(destination) = door.destination {
                    return Some(
                        door.may_open(
                            &self.door_states,
                            self.hour,
                            access || self.door_states.developer_unlocked.contains(&door.id),
                            &self.scripts,
                            tile,
                            Actor::Player,
                        )
                        .map(|unlock| {
                            unlock.commit(&mut self.scripts);
                            Some(destination)
                        }),
                    );
                }
                let revision = self.inventory.revision;
                let result = self.door_states.change(
                    door,
                    tick,
                    self.hour,
                    access,
                    tile,
                    (&mut self.scripts, &mut self.inventory, Actor::Player),
                );
                let offset = match &result {
                    Ok(true) => Some(0),
                    Ok(false) => Some(1),
                    Err(_)
                        if door
                            .may_open(
                                &self.door_states,
                                self.hour,
                                access || self.door_states.developer_unlocked.contains(&door.id),
                                &self.scripts,
                                tile,
                                Actor::Player,
                            )
                            .is_err() =>
                    {
                        Some(2)
                    }
                    Err(_) => None,
                };
                *sound = door
                    .sound_effect
                    .filter(|&id| id > 0)
                    .zip(offset)
                    .and_then(|(id, offset)| id.checked_add(offset));
                if self.inventory.revision != revision {
                    self.update_character_movement();
                }
                Some(result.map(|_| None))
            }
            Action::Travel(dst) => {
                eprintln!(
                    "Using original transition at {:?}, facing {facing}",
                    target.tile
                );
                Some(Ok(Some(*dst)))
            }
            Action::Unsupported(reason) => Some(Err(reason.clone())),
            Action::SceneryUse(_)
            | Action::Bed { .. }
            | Action::Container(_)
            | Action::Pickup(_)
            | Action::Summon(_)
            | Action::Npc(_) => None,
        }
    }

    pub(super) fn door_delay(&self, viewport: &Viewport, tick: Duration) -> Option<Duration> {
        if self.door_states.poses.is_empty() {
            return None;
        }
        self.active
            .iter()
            .flat_map(|id| {
                let sector = &self.entries[id].0;
                sector
                    .doors_at
                    .values()
                    .flatten()
                    .map(|key| &sector.interactions[key])
            })
            .filter_map(|target| {
                let Action::Door(door) = &target.action else {
                    return None;
                };
                let change = *self.door_states.poses.get(&door.id)?;
                let (_, sprite) = door.draw(&self.door_states, tick);
                viewport
                    .intersects(RasterBounds::new(sprite))
                    .then_some(())?;
                door.delay(change, tick)
            })
            .chain(
                self.door_states
                    .pending
                    .iter()
                    .filter(|(id, _)| self.simulation_sectors().contains(&id.0))
                    .map(|(_, goal)| {
                        if goal.since.is_none() {
                            Duration::ZERO
                        } else {
                            goal.remaining(tick)
                        }
                    }),
            )
            .min()
    }
}

impl InteractiveWorld {
    pub(super) fn advance_doors(&mut self, now: Duration) -> bool {
        let cache = &mut self.cache;
        cache.door_states.last_tick = now;
        let mut due = Vec::new();
        for (&id, goal) in &mut cache.door_states.pending {
            if cache
                .simulation
                .as_ref()
                .unwrap_or(&cache.active)
                .contains(&id.0)
            {
                goal.since.get_or_insert(now);
                if goal.remaining(now).is_zero() {
                    due.push(id);
                }
            }
        }
        let mut changed = false;
        for id in due {
            let cache = &mut self.cache;
            let sector = &cache.entries[&id.0].0;
            let door = sector.doors_at.values().flatten().find_map(|key| {
                match &sector.interactions[key].action {
                    Action::Door(d) if d.id == id => Some(d),
                    _ => None,
                }
            });
            let Some(door) = door.filter(|d| {
                d.frames.len() > 1
                    && PendingClose::after_open(d.kind, d.flags, d.period, now).is_some()
                    && cache.door_states.is_open(d)
                    && !cache
                        .door_states
                        .structures
                        .get(&destruction::ObjectId::Record(id))
                        .is_some_and(|s| s.busted)
            }) else {
                cache.door_states.pending.remove(&id);
                continue;
            };
            let blocked = cache.inventory.combat.timed()
                || cache.player.as_ref().is_some_and(|p| p.tile() == door.tile)
                    && cache.inventory.statistics().current_health > 0
                || cache.living_npc_at(&self.map, door.tile);
            if cache
                .door_states
                .pending
                .get_mut(&id)
                .unwrap()
                .poll(now, blocked)
            {
                // Animation goal, with no second Use/Unlock script dispatch.
                let sound = door
                    .sound_effect
                    .filter(|s| *s > 0)
                    .and_then(|s| s.checked_add(1));
                cache
                    .door_states
                    .toggle_pose(door, now)
                    .expect("movable open portal");
                changed = true;
                if let Some(sound) = sound {
                    self.queue_sound(SoundEvent::Effect(sound));
                }
            }
        }
        changed
    }
}

pub(super) fn hits(sprite: SpriteDraw<'_>, point: (i64, i64)) -> bool {
    hits_scaled(sprite, point, 100)
}

pub(super) fn hits_scaled(sprite: SpriteDraw<'_>, point: (i64, i64), scale: u32) -> bool {
    let ((left, top), (width, height)) = scaled_sprite_rect(sprite, scale);
    let (x, y) = (point.0 - left, point.1 - top);
    if !(0..width).contains(&x) || !(0..height).contains(&y) {
        return false;
    }
    let source = |offset| (offset * 100 / i64::from(scale)) as usize;
    sprite.frame.pixels[source(y) * sprite.frame.width as usize + source(x)][3] != 0
}

pub(super) fn neighbor((x, y): Tile, direction: u8) -> Option<Tile> {
    let (dx, dy) = collision::DIRECTIONS[usize::from(direction)];
    Some((x.checked_add_signed(dx)?, y.checked_add_signed(dy)?))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::content::save;

    // Adjust only pack occupancy, using a light single-cell item already present.
    fn fill_pack(w: &mut InteractiveWorld, r: &mut InventoryReader) {
        use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};
        let inv = w.inspect_inventory(r.resources(), "player").unwrap();
        let entries = inv["items"].as_array().unwrap();
        let capacity = inv["columns"].as_u64().unwrap() * inv["rows"].as_u64().unwrap();
        let cells: u64 = entries
            .iter()
            .filter(|i| i["slot"].as_u64().is_some_and(|s| s < capacity))
            .map(|i| i["footprint"][0].as_u64().unwrap() * i["footprint"][1].as_u64().unwrap())
            .sum();
        let proto = entries
            .iter()
            .filter(|i| i["footprint"] == serde_json::json!([1, 1]) && i["category"] == "generic")
            .min_by_key(|i| i["item_statistics"]["weight"].as_i64().unwrap_or_default())
            .expect("one-cell pack filler")["prototype"]
            .as_u64()
            .unwrap() as u32;
        if cells < capacity {
            w.player_command(
                r.resources(),
                PlayerCommand::AddItem(SerializedPrototypeId(proto), (capacity - cells) as u32),
            )
            .unwrap();
        }
    }

    fn walk(w: &mut InteractiveWorld, reader: &mut InventoryReader, tile: Tile, tick: &mut u64) {
        w.walk_to_tile(tile, false)
            .unwrap_or_else(|e| panic!("Walk from {:?} to {tile:?}: {e}", w.player_map_position()));
        for _ in 0..180 {
            *tick += 1;
            w.advance_player(Duration::from_millis(*tick * 500), None);
            reader.tick_tile_scripts(w);
            if w.player_map_position().unwrap().0 == tile && !w.player_moving() {
                return;
            }
        }
        panic!("Could not walk to {tile:?}: {}", w.debug_navigation());
    }

    pub(in crate::content::world) fn save_at(
        w: &InteractiveWorld,
        state: &mut save::State,
        store: &save::Store,
        name: &str,
    ) {
        snapshot(w, state);
        store
            .quicksave(
                save::Metadata {
                    name: name.into(),
                    location: w.map.clone(),
                    hours: state.clock.0,
                    saved_at_ms: 0,
                },
                state,
                &[],
            )
            .unwrap();
    }

    fn snapshot(w: &InteractiveWorld, state: &mut save::State) {
        state.map = w.map.clone();
        state.tile = w.player_map_position().unwrap().0;
        state.scripts = w.script_state().clone();
        state.objects = w.save_objects();
        state
            .doors
            .insert(w.map.clone(), w.door_states().for_save());
        state.facing = w.player_facing().unwrap();
    }

    fn use_scenery(w: &mut InteractiveWorld, reader: &mut InventoryReader, key: WorldOrder) {
        w.approach_interaction(key, false);
        for step in 0..40 {
            w.advance_player(Duration::from_millis(step * 500), None);
            if reader.read_scenery(w) || w.transition.is_some() {
                return;
            }
        }
        panic!("Object use did not complete: {}", w.debug_navigation());
    }

    fn check_pickable_frame(w: &InteractiveWorld, key: WorldOrder, expected: &str) {
        assert_eq!(pickable_frame(w, key), expected);
    }

    pub(in crate::content::world) fn pickable_frame(w: &InteractiveWorld, key: WorldOrder) -> &str {
        let index = w.cache.raster_index(key).unwrap();
        let raster = &w.cache.ordered[index];
        let camera = w.region.camera(w.reference).unwrap();
        let draw = w
            .cache
            .visible_raster(
                index,
                Viewport::new(camera.position(), (1280, 720)),
                Duration::ZERO,
            )
            .unwrap();
        let sprite = raster.frame_draw(draw.asset);
        let ((left, top), (width, height)) = scaled_sprite_rect(sprite, raster.scale);
        let pickable = (0..height).any(|y| {
            (0..width).any(|x| {
                let point = (left + x, top + y);
                hits(sprite, point) && w.cache.pick(point, w.reference, Duration::ZERO) == Some(key)
            })
        });
        assert!(pickable, "{} has no pickable pixels", draw.asset.source);
        &draw.asset.source.virtual_path
    }

    fn placed_scene(map: i32, tile: Tile) -> (InteractiveWorld, InventoryReader) {
        let (mut world, camera, reader) =
            npc::tests::prepared_scene(&map.to_string(), Some(tile), None);
        world.start_placed_player().unwrap();
        world.prepare(&camera, (1280, 720), (0, 0)).unwrap();
        (world, reader)
    }

    mod addresses;
    mod arbalah;
    mod aria;
    mod bank;
    mod bates;
    mod combat_feedback;
    mod companion_passage;
    mod crash_site;
    mod crash_site_loot;
    mod doors;
    mod entangle;
    mod falcons_ache;
    mod fatigue;
    mod gifts;
    mod gladys;
    mod map_walk;
    mod nasrudin;
    mod pillar;
    pub(in crate::content::world) mod pit;
    mod praetor;
    mod qintarra;
    mod riddlers;
    mod ship;
    mod shrouded_hills;
    mod spectral;
    mod strongbox;
    mod stun;
    mod targeting;
    mod temple;
    mod tickets;
    mod trainers;
    mod tsen_ang;
    pub(in crate::content::world) mod tulla;
    mod tulla_runes;
    mod void;
    mod wheel;

    #[test]
    #[ignore = "requires installed Tarant magick merchants, personal keys and shop portals"]
    fn installed_tarant_merchant_shifts() {
        let center = (62028, 65624);
        let (mut w, mut reader) = placed_scene(5000, center);
        let light = inventory::parse_id("2:1d902fc1ce710c4cbb0482040169b2f3").unwrap();
        let dark = inventory::parse_id("2:e00d4c1e373ad4118f1d00e02920220c").unwrap();
        for id in [light, dark] {
            assert!(w.npc_keys(id, false).contains(&27));
        }
        let tile = |w: &InteractiveWorld, id| w.cache.npc(w.actor_order(id).unwrap()).unwrap().1;
        let mut tick = 0;
        for (hour, light_goal, dark_goal) in [
            (12, (62031, 65631), (62019, 65615)),
            (22, (62029, 65621), (62020, 65624)),
            (7, (62031, 65631), (62019, 65615)),
        ] {
            if hour == 7 {
                // Daybreak occurs while the saved shop's sectors are inactive.
                let active = w.cache.active.clone();
                w.cache.activate(&[]);
                w.set_game_hour(hour);
                w.cache.activate(&active);
            } else {
                w.set_game_hour(hour);
            }
            assert_eq!(w.cache.hour, hour);
            for (at, locked) in [((62038, 65633), hour == 22), ((62020, 65630), hour != 22)] {
                let key = w.cache.entries[&tile_sector_id(at)].0.doors_at[&at][0];
                let Action::Door(d) = &w.cache.target(key).unwrap().action else {
                    panic!()
                };
                assert_eq!(
                    d.may_open(
                        &w.cache.door_states,
                        hour,
                        false,
                        &w.cache.scripts,
                        at,
                        Actor::Player
                    )
                    .is_err(),
                    locked
                );
            }
            let mut crossings = BTreeMap::<_, BTreeSet<_>>::new();
            for _ in 0..400 {
                let before = [light, dark].map(|id| tile(&w, id));
                tick += 1;
                let now = Duration::from_millis(tick * 250);
                w.advance_effects(now);
                reader.tick_combat(&mut w, now);
                for (id, from) in [light, dark].into_iter().zip(before) {
                    let to = tile(&w, id);
                    if from == to {
                        continue;
                    }
                    for at in [from, to] {
                        let sector = &w.cache.entries[&tile_sector_id(at)].0;
                        for k in sector.doors_at.get(&at).into_iter().flatten() {
                            if let Action::Door(d) = &sector.interactions[k].action
                                && d.key_id == 27
                                && neighbor(at, d.direction)
                                    == Some(if from == at { to } else { from })
                            {
                                assert!(w.cache.door_states.is_open(d));
                                assert!(locked(
                                    w.cache
                                        .door_states
                                        .flags(abilities::LockId::Door(d.id), d.flags),
                                    hour
                                ));
                                crossings.entry(id).or_default().insert(at);
                            }
                        }
                    }
                }
                if [(light, light_goal), (dark, dark_goal)]
                    .iter()
                    .all(|&(id, (x, y))| {
                        let at = tile(&w, id);
                        at.0.abs_diff(x).max(at.1.abs_diff(y)) <= 1
                    })
                {
                    break;
                }
            }
            for (id, goal) in [(light, light_goal), (dark, dark_goal)] {
                let at = tile(&w, id);
                assert!(
                    at.0.abs_diff(goal.0).max(at.1.abs_diff(goal.1)) <= 1,
                    "{hour}: {} at {at:?}, expected {goal:?}; poses {:?}",
                    id.key(),
                    w.cache.door_states.poses.keys().collect::<Vec<_>>()
                );
            }
            if hour == 22 {
                assert!(crossings[&light].contains(&(62027, 65630)));
                assert!(crossings[&dark].contains(&(62026, 65625)));
                let (loaded, next_reader) = npc::tests::campaign_at(center, Some(&w));
                assert_eq!(tile(&loaded, light), tile(&w, light));
                assert_eq!(tile(&loaded, dark), tile(&w, dark));
                w = loaded;
                reader = next_reader;
            }
        }
        assert!(
            w.cache
                .door_states
                .poses
                .keys()
                .any(|d| matches!(d.1, 244 | 257 | 315))
        );
    }

    #[test]
    #[ignore = "requires installed Tarant and Caladon surface grates, sewer ladders and SCR timers"]
    fn installed_sewer_grates_open_travel_return_and_close_off_map() {
        const CLOSED: &str = "art/scenery/manhole-closed.art";
        const OPEN: &str = "art/scenery/manhole-open.art";
        for (script, surface, sewer, arrival) in [
            (1314, (62135, 65666), 5015, (172, 178)),
            (2854, (102630, 116954), 5008, (233, 238)),
        ] {
            let (mut town, mut reader) = placed_scene(5000, surface);
            let key = town
                .cache
                .ordered
                .iter()
                .find_map(|r| match &town.cache.target(r.key)?.action {
                    Action::SceneryUse(h) if h.0.script == script => Some(r.key),
                    _ => None,
                })
                .expect("placed grate Use script");
            let tile = town.cache.target(key).unwrap().tile;
            let collision = |w: &InteractiveWorld| {
                let c = w.debug_collision(tile).unwrap();
                (c.standable, c.terrain_blocked, c.edges)
            };
            let authored_collision = collision(&town);
            assert_eq!(town.cache.structure(key).unwrap().category, 3);
            assert!(town.lock_id(key).is_none());
            check_pickable_frame(&town, key, CLOSED);
            reader.tick_script_calls(&mut town, 100);
            use_scenery(&mut town, &mut reader, key);
            assert!(town.take_transition().is_none(), "first use traveled");
            assert_eq!(town.ability_message(), "");
            check_pickable_frame(&town, key, OPEN);
            assert_eq!(collision(&town), authored_collision);
            assert_eq!(town.cache.scripts.next_call(), Some(1300));

            let saved_tile = town.player_map_position().unwrap().0;
            let (mut restored, mut reader) = npc::tests::campaign_at(saved_tile, Some(&town));
            drop(town);
            check_pickable_frame(&restored, key, OPEN);
            assert_eq!(collision(&restored), authored_collision);
            use_scenery(&mut restored, &mut reader, key);
            let (down, _) = restored.take_transition().expect("second use descends");
            assert_eq!(
                down,
                Destination {
                    map: Some(sewer),
                    tile: arrival
                }
            );
            let (mut underground, mut reader) = placed_scene(down.map.unwrap(), down.tile);
            underground.inherit_object_state(&mut restored);
            drop(restored);
            assert_eq!(underground.player_map_position().unwrap().0, arrival);
            assert!(!reader.tick_script_calls(&mut underground, 1299));
            assert!(reader.tick_script_calls(&mut underground, 1300));
            assert!(!reader.tick_script_calls(&mut underground, 1300));
            let exit = underground
                .cache
                .ordered
                .iter()
                .find_map(|r| {
                    let dst = underground.cache.target(r.key)?.action.destination()?;
                    (dst.map == Some(5000) && dst.tile == surface).then_some(r.key)
                })
                .expect("placed return ladder");
            use_scenery(&mut underground, &mut reader, exit);
            let (up, _) = underground
                .take_transition()
                .expect("ladder returns to surface");
            let (mut returned, mut reader) = placed_scene(up.map.unwrap(), up.tile);
            returned.inherit_object_state(&mut underground);
            assert_eq!(returned.player_map_position().unwrap().0, surface);
            check_pickable_frame(&returned, key, CLOSED);
            assert_eq!(collision(&returned), authored_collision);
            use_scenery(&mut returned, &mut reader, key);
            assert!(
                returned.take_transition().is_none(),
                "timer must reset the original Use counter"
            );
            check_pickable_frame(&returned, key, OPEN);
        }
    }

    #[test]
    #[ignore = "requires installed welded Tarant cover and heavy Caladon trapdoor"]
    fn installed_sealed_sewer_entrances_keep_their_authored_restrictions() {
        for (tile, script, feedback) in [
            ((62002, 65715), 2280, "welded shut"),
            ((102638, 116872), 1531, "too heavy"),
        ] {
            let (mut town, mut reader) = placed_scene(5000, tile);
            let sector = &town.cache.entries[&tile_sector_id(tile)].0;
            let (&key, structure) = sector
                .structures
                .iter()
                .find(|(_, s)| {
                    s.tile == tile
                        && (s.fields.examine.is_some_and(|(id, _)| id == script)
                            || s.scenery_script.is_some_and(|(_, id, _)| id == script))
                })
                .expect("placed restricted entrance");
            let examine = structure.fields.examine.is_some_and(|(id, _)| id == script);
            let frame = town.cache.ordered[town.cache.raster_index(key).unwrap()]
                .frame
                .clone();
            assert!(town.lock_id(key).is_none());
            if examine {
                town.cache.hover = Some(key);
                reader.examined_object(&mut town);
            } else {
                use_scenery(&mut town, &mut reader, key);
            }
            assert!(
                town.ability_message().contains(feedback),
                "{}",
                town.ability_message()
            );
            assert!(town.take_transition().is_none());
            assert!(town.cache.scripts.next_call().is_none());
            assert!(Arc::ptr_eq(
                &frame,
                &town.cache.ordered[town.cache.raster_index(key).unwrap()].frame
            ));
        }
    }

    #[test]
    fn leaving_a_shared_actor_tile_preserves_the_other_occupant() {
        let mut doors = DoorStates::default();
        let tile = (10, 10);
        let a = inventory::parse_id("2:1d902fc1ce710c4cbb0482040169b2f3").unwrap();
        let b = inventory::parse_id("2:021c021825d2a1478af9ac7853c33327").unwrap();
        doors.occupy_actor_tile(tile, a);
        doors.occupy_actor_tile(tile, b);
        doors.leave_actor_tile(tile, a);
        assert_eq!(doors.actor_occupancy[&tile], [b]);
        doors.leave_actor_tile(tile, b);
        assert!(!doors.actor_occupancy.contains_key(&tile));
    }

    #[test]
    fn scaled_sprite_bounds_and_hit_use_the_same_hotspot_and_texels() {
        let mut frame = crate::art::SpriteFrame {
            width: 4,
            height: 4,
            hotspot: (2, -2),
            offset: (0, 0),
            pixels: vec![[0; 4]; 16],
        };
        frame.pixels[2] = [255; 4];
        let sprite = SpriteDraw {
            frame: &frame,
            anchor: (0, 0),
        };
        let bounds = RasterBounds::scaled(sprite, 50);
        assert_eq!((bounds.min, bounds.max), ((-1, 1), (1, 3)));
        assert!(hits_scaled(sprite, (0, 1), 50));
        assert!(!hits_scaled(sprite, (-1, 1), 50)); // Transparent texel inside the quad.
        assert!(!hits_scaled(sprite, (1, 1), 50)); // Clipped right edge.
    }

    #[test]
    #[ignore = "requires installed Shrouded Hills sectors, portal ART and prototypes"]
    fn installed_jongle_window_lock_traversal_and_restored_pose() {
        let tile = (90272, 84178);
        let outside = (tile.0, tile.1 + 1);
        let (mut world, mut reader) = npc::tests::campaign_at(outside, None);
        let key = world.cache.entries[&tile_sector_id(tile)].0.doors_at[&tile][0];
        assert_eq!((key.1.5, key.1.6), (240, Some(241)));
        let edge = |w: &InteractiveWorld| w.debug_collision(tile).unwrap().edges[1];
        let frame = |w: &InteractiveWorld| {
            let Action::Door(d) = &w.cache.target(key).unwrap().action else {
                panic!("missing window")
            };
            assert_eq!(d.kind, Kind::Window);
            assert_eq!(d.frames[0].0.source.virtual_path, "art/portal/vilf3au1.art");
            d.art_frame(w.door_states(), Duration::ZERO)
        };
        // This headless fixture uses fixed lighting. Set the simulation hour
        // directly, as the authored window is locked only at night.
        world.cache.hour = 23;
        world.cache.hover = Some(key);
        let exam = reader.examined_object(&mut world).unwrap();
        assert_eq!(exam.name, "Window");
        assert_eq!(exam.lock, "Locked");
        assert_eq!(
            exam.icon.unwrap().source.virtual_path,
            "art/interface/iconwindow.art"
        );
        assert!(edge(&world));
        assert_eq!(
            world
                .cache
                .use_target(key, Duration::ZERO, &mut None)
                .unwrap()
                .unwrap_err(),
            "window is locked"
        );
        assert_eq!(frame(&world), 0);
        world.cache.hour = 12;
        assert_eq!(reader.examined_object(&mut world).unwrap().lock, "Unlocked");
        world
            .cache
            .use_target(key, Duration::ZERO, &mut None)
            .unwrap()
            .unwrap();
        assert_eq!(frame(&world), 1);
        assert!(!edge(&world));
        world.walk_to_tile(tile, false).unwrap();
        for ms in [0, 250, 500, 1000, 2000] {
            world.advance_player(Duration::from_millis(ms), None);
        }
        assert_eq!(world.player_map_position().unwrap().0, tile);
        let (mut loaded, _) = npc::tests::campaign_at(tile, Some(&world));
        assert_eq!(frame(&loaded), 1);
        assert!(!edge(&loaded));
        loaded
            .cache
            .use_target(key, Duration::ZERO, &mut None)
            .unwrap()
            .unwrap();
        assert_eq!(frame(&loaded), 0);
        assert!(edge(&loaded));

        let bars = (90254, 84169);
        let cache = &mut loaded.cache;
        let sector = &cache.entries[&tile_sector_id(bars)].0;
        let barred_key = sector.doors_at[&bars][0];
        let Action::Door(barred) = &sector.interactions[&barred_key].action else {
            panic!("missing barred window")
        };
        assert_eq!(sector.structures[&barred_key].proto, 2038);
        assert_eq!(
            barred.frames[0].0.source.virtual_path,
            "art/portal/br2f3au1.art"
        );
        assert_eq!(barred.frames[0].0.decoded.frame_count, 1);
        let result = cache.door_states.change(
            barred,
            Duration::ZERO,
            12,
            true,
            bars,
            (&mut cache.scripts, &mut cache.inventory, Actor::Player),
        );
        assert!(result.is_err());
        assert!(!cache.door_states.is_open(barred));
        assert!(loaded.debug_collision(bars).unwrap().edges[2]);
    }

    #[test]
    #[ignore = "requires installed Shrouded Hills and Tarant scenery, descriptions and town maps"]
    fn installed_merchant_sign_art_names_placement_and_town_notes() {
        for (center, tile, rec, name, path, offset) in [
            (
                (90272, 84179),
                (90279, 84180),
                268,
                "Jongle's Enchantments",
                "art/scenery/magic_sign03.art",
                (-6, 14),
            ),
            (
                (62125, 65608),
                (62125, 65607),
                123,
                "The Wellington Gentlemen's Club",
                "art/scenery/bar_sign02.art",
                (-15, 8),
            ),
            (
                (62136, 65665),
                (62154, 65659),
                423,
                "Castleton's General Store",
                "art/scenery/general_sign.art",
                (9, -15),
            ),
        ] {
            let (mut world, mut reader) = npc::tests::campaign_at(center, None);
            let key = (
                true,
                super::super::super::scenery::order(tile, offset, false, rec),
            );
            let raster = &world.cache.ordered[world.cache.raster_index(key).expect(name)];
            assert_eq!(raster.frame.source.virtual_path, path);
            assert!(!raster.hidden && !raster.click_through);
            let (x, y) = project_world_tile(tile, world.reference).unwrap();
            assert_eq!(raster.anchor, (x + offset.0, y + offset.1));
            assert!(!world.cache.interactable(key)); // Authored examination only.
            // Pick an exposed texel through the same depth and alpha tests
            // used for ordinary world hover, including the surrounding shop.
            let sprite = raster.frame_draw(&raster.frame);
            let bounds = RasterBounds::new(sprite);
            let exposed = (bounds.min.1..bounds.max.1).step_by(2).any(|y| {
                (bounds.min.0..bounds.max.0).step_by(2).any(|x| {
                    hits(sprite, (x, y))
                        && world
                            .cache
                            .pick_raster((x, y), world.reference, Duration::ZERO, false)
                            == Some(key)
                })
            });
            assert!(exposed, "{name} has no exposed selectable ART");
            world.cache.hover = Some(key);
            let exam = reader.examined_object(&mut world).unwrap();
            assert_eq!(exam.name, name);
            assert!(exam.lock.is_empty() && exam.hp.is_empty());
            let (id, object_tile) = exam.townmark.unwrap();
            let mut atlas = crate::content::map_atlas::Atlas::load(&mut reader.vfs).unwrap();
            let town = atlas.local(&mut reader.vfs, id).unwrap().unwrap();
            let radius = crate::content::map_atlas::TownNote::hit_radius(&mut reader.vfs).unwrap();
            assert_eq!(radius, (9, 9));
            assert!(!atlas.mark_scenery(&town, 0, id, object_tile, name, radius));
            assert!(atlas.mark_scenery(
                &town,
                world.player_map_position().unwrap().1,
                id,
                object_tile,
                name,
                radius
            ));
            assert!(!atlas.mark_scenery(&town, id, id, object_tile, name, radius));
            assert_eq!(atlas.town_notes[&id][0].pixel, town.pixel(tile).unwrap());
        }
    }

    #[test]
    #[ignore = "requires installed original data"]
    fn original_bates_door_collision_and_map_transitions() {
        let game = std::env::var_os("ARCANUM_GAME_DIR").expect("set ARCANUM_GAME_DIR");
        let mut vfs = Vfs::from_game(&game, crate::vfs::Policy::Ce).unwrap();
        let catalog = super::super::super::maps::Catalog::load(&mut vfs).unwrap();
        let bates = catalog.find("5011").unwrap();
        let files = bates.files(&mut vfs).unwrap();
        let center = files.center(None).unwrap();
        let mut camera = files.region.camera(center).unwrap();
        camera.follow((0, 0));
        let mut world = WorldStream::new(vfs, bates.directory.clone(), files.region, center)
            .unwrap()
            .with_starting_lighting()
            .unwrap()
            .with_player()
            .unwrap();
        world.prepare(&camera, (1280, 720)).unwrap();
        let bates = &world.cache.entries[&67108865].0;
        let (tile, door) = bates
            .interactions
            .values()
            .find_map(|target| {
                let Action::Door(door) = &target.action else {
                    return None;
                };
                (door.id.1 == 244).then_some((target.tile, door))
            })
            .expect("Bates authored billiard room door");
        let edge_cell = |states: &DoorStates| {
            SectorCache::player_cell(&world.cache.entries, states, tile).unwrap()
        };
        let mut states = DoorStates::default();
        let travel = |states: &DoorStates| {
            let from = neighbor(tile, door.direction).unwrap();
            collision::step(from, (door.direction + 4) % 8, |tile| {
                SectorCache::player_cell(&world.cache.entries, states, tile)
            })
        };
        let closed = edge_cell(&states);
        assert_eq!(travel(&states), None);
        assert!(
            states
                .change(
                    door,
                    Duration::ZERO,
                    15,
                    false,
                    tile,
                    (
                        &mut State::default(),
                        &mut Default::default(),
                        Actor::Player
                    )
                )
                .unwrap()
        );
        assert!(door.draw(&states, Duration::ZERO).0.decoded.frame_count > 1);
        assert!(!Arc::ptr_eq(
            door.draw(&states, Duration::ZERO).0,
            &door.frames[0].0
        ));
        let open = edge_cell(&states);
        assert_ne!(closed, open);
        assert_eq!(travel(&states), Some(tile));
        assert!(
            !states
                .change(
                    door,
                    Duration::from_secs(2),
                    15,
                    false,
                    tile,
                    (
                        &mut State::default(),
                        &mut Default::default(),
                        Actor::Player
                    )
                )
                .unwrap()
        );
        assert_eq!(closed, edge_cell(&states));
        assert_eq!(travel(&states), None);

        // Unlock changes permission, while the original door stays solid until opened.
        let mut ordinary = Door {
            kind: Kind::Door,
            sound_effect: None,
            id: door.id,
            tile: door.tile,
            originally_open: false,
            direction: door.direction,
            flags: 1,
            unlock_script: 0,
            unlock: None,
            use_script: 0,
            difficulty: 0,
            notify: 0,
            key_id: 0,
            rotation: door.rotation,
            offset: door.offset,
            on_use: None,
            destination: None,
            frames: door.frames.clone(),
            period: door.period,
        };
        let mut states = DoorStates::default();
        assert_eq!(
            states.change(
                &ordinary,
                Duration::ZERO,
                15,
                false,
                tile,
                (
                    &mut State::default(),
                    &mut Default::default(),
                    Actor::Player
                )
            ),
            Err("door is locked".into())
        );
        assert!(states.unlock(&ordinary).unwrap());
        assert_eq!(travel(&states), None);
        assert!(
            states
                .change(
                    &ordinary,
                    Duration::ZERO,
                    15,
                    false,
                    tile,
                    (
                        &mut State::default(),
                        &mut Default::default(),
                        Actor::Player
                    )
                )
                .unwrap()
        );
        assert_eq!(travel(&states), Some(tile));
        ordinary.unlock_script = 1151;
        assert!(DoorStates::default().unlock(&ordinary).is_err());

        let dst = world.cache.jumps[&(109, 92)];
        assert_eq!(
            dst,
            Destination {
                map: Some(5000),
                tile: (61976, 65664)
            }
        );
        assert!(bates.interactions.values().any(|target| matches!(
            target.action.destination(),
            Some(Destination {
                map: Some(5012),
                tile: (99, 91)
            })
        )));
        let mut vfs = Vfs::from_game(&game, crate::vfs::Policy::Ce).unwrap();
        let exterior = catalog.find("5000").unwrap();
        let files = exterior.files(&mut vfs).unwrap();
        let center = files.center(Some(dst.tile)).unwrap();
        let region = files.bounds();
        let mut camera = region.camera(center).unwrap();
        camera.follow((0, 0));
        let mut outside = WorldStream::new(vfs, exterior.directory.clone(), region, center)
            .unwrap()
            .with_starting_lighting()
            .unwrap()
            .with_player()
            .unwrap();
        outside.prepare(&camera, (1280, 720)).unwrap();
        outside.validate_arrival(dst.tile).unwrap();
        assert!(outside.stats().light_samples > 0);
        assert!(
            outside.cache.entries[&tile_sector_id(dst.tile)]
                .0
                .interactions
                .values()
                .any(|target| matches!(
                    target.action.destination(),
                    Some(Destination {
                        map: Some(5011),
                        tile: (104, 92)
                    })
                ))
        );
    }

    #[test]
    fn script_lock_commands_distinguish_temporary_and_permanent_unlocks() {
        let id = abilities::LockId::Door((12, 34));
        let mut states = DoorStates::default();
        let flags = 0x11;
        states.script_lock(id, flags, 0.into(), 100);
        assert_eq!(states.flags(id, flags), 0x10);
        states.expire_locks(3699);
        assert_eq!(states.flags(id, flags), 0x10);
        states.expire_locks(3700);
        assert_eq!(states.flags(id, flags), flags);
        states.script_lock(id, flags, 2.into(), 4000);
        assert_eq!(states.flags(id, flags), 0x10);
        assert!(states.locks[&id].relock_at.is_empty());
        states.expire_locks(8000);
        assert_eq!(states.flags(id, flags), 0x10);
        states.script_lock(id, flags, 1.into(), 8100);
        assert_eq!(states.flags(id, flags), flags);
    }

    #[test]
    fn lock_flags_have_original_time_gate() {
        assert!(locked(1, 12));
        assert!(locked(0x11, 12));
        assert!(!locked(0x10, 12));
        assert!(locked(0x21, 12));
        assert!(!locked(0x21, 22));
        assert!(locked(0x41, 22));
        assert!(!locked(8 | 1, 22));
    }
}
