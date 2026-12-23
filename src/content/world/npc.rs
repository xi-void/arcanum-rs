//! World-side NPC selection, reach, facing and dialogue lifecycle.

use super::*;

#[cfg(test)]
pub(super) mod tests;
use crate::{
    content::{
        dialogue::{Context, Conversation, EntryContext},
        script::{Actor, Attachment, Event, Invocation, Local, Outcome, Script, State},
    },
    sector::objects::FieldValue,
};
use serde_json::json;

#[derive(Clone, Copy)]
pub struct HoveredVitals {
    pub percent: [u32; 2],
    pub poisoned: bool,
    pub allied: bool,
    pub values: [i64; 4],
}

type Tile = (u32, u32);
pub(super) const SPOKEN_WITH_DEAD: u32 = 0x0200_0000;

#[derive(serde::Serialize)]
pub(super) struct Farewell {
    target: String,
    line: i32,
    text: String,
    pub(super) until: Duration,
}

impl SectorCache {
    pub(super) fn npc_can_receive_talk(&self, key: WorldOrder) -> bool {
        let Some((r, _)) = self.npc(key) else {
            return false;
        };
        let Some(proto) = &r.prototype else {
            return false;
        };
        let (actor, vitals) = self
            .inventory
            .npc_vitals(r.id, &proto.defaults, &r.instance());
        vitals.current_health > 0 || actor.spell_flags & SPOKEN_WITH_DEAD != 0
    }
}

pub(super) fn in_range(a: Tile, b: Tile) -> bool {
    // CE AG_TALK uses location_dist < ai_max_dialog_distance(local PC).
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)) < 5
}

pub(super) fn facing(a: Tile, b: Tile) -> Option<u8> {
    if a == b {
        return None;
    }
    let dx = i64::from(b.0) - i64::from(a.0);
    let dy = i64::from(b.1) - i64::from(a.1);
    // CE location_rot switches to a cardinal facing past a 2:1 ratio.
    let direction = (
        if dx.abs() * 2 < dy.abs() {
            0
        } else {
            dx.signum() as i32
        },
        if dy.abs() * 2 < dx.abs() {
            0
        } else {
            dy.signum() as i32
        },
    );
    collision::DIRECTIONS
        .iter()
        .position(|&dir| dir == direction)
        .map(|dir| dir as u8)
}

impl SectorCache {
    /// Publish a completed script transaction together with its player award effects.
    pub(super) fn replace_scripts(&mut self, next: State) -> State {
        let changed = self.inventory.update_awards(&next, &self.scripts);
        let previous = std::mem::replace(&mut self.scripts, next);
        if changed {
            self.update_character_movement();
        }
        previous
    }

    pub(super) fn mobile_rasters(&self) -> impl Iterator<Item = &Raster> {
        self.active_actors
            .keys()
            .map(|&key| &self.ordered[self.raster_index(key).expect("active actor raster")])
    }

    pub(super) fn npc(&self, key: WorldOrder) -> Option<(&mobile::population::Resident, Tile)> {
        let target = self.target(key)?;
        let interaction::Action::Npc(id) = target.action else {
            return None;
        };
        if let Some(resident) = self.inventory.displaced_actor(id) {
            return Some((resident, target.tile));
        }
        Some((self.original_mobile(key, id)?, target.tile))
    }

    pub(super) fn original_mobile(
        &self,
        key: WorldOrder,
        id: crate::sector::objects::OriginalId,
    ) -> Option<&mobile::population::Resident> {
        let sector = &self.entries.get(&tile_sector_id((key.1.2, key.1.1)))?.0;
        let index = key.1.5.checked_sub(mobile_draw_slot(0))?;
        sector
            .mobiles
            .get(index)
            .filter(|r| r.id == id && !r.conflict)
    }
}

impl InteractiveWorld {
    pub(super) fn player_armor(&self) -> Option<u32> {
        self.cache
            .player_form()
            .map(|form| form.art)
            .or_else(|| self.player_appearance())
            .map(mobile::armor_type)
    }

    pub(super) fn actor_order(&self, id: crate::sector::objects::OriginalId) -> Option<WorldOrder> {
        if let Some(key) = self.cache.inventory.magick.placed_key(id) {
            return (self.cache.active_actors.get(&key) == Some(&id)).then_some(key);
        }
        let (x, y) = self.mobile_index.get()?.tile(id)?;
        for upright in [false, true] {
            let start = (true, (upright, y, x, i64::MIN, 0, 0, None));
            for (&key, &actor) in self.cache.active_actors.range(start..) {
                if (key.1.0, key.1.1, key.1.2) != (upright, y, x) {
                    break;
                }
                if actor == id {
                    return Some(key);
                }
            }
        }
        None
    }

    pub(super) fn active_npc(&self, id: &str) -> Result<WorldOrder, String> {
        let actor = inventory::parse_id(id).map_err(|_| "Invalid actor ID")?;
        self.actor_order(actor)
            .filter(|key| self.cache.npc(*key).is_some())
            .ok_or_else(|| "Actor is outside the active scene".into())
    }

    pub fn attack_actor(&mut self, id: &str) -> Result<(), String> {
        self.order_actor_attack(id, false)
    }

    pub fn order_actor_attack(&mut self, id: &str, forced: bool) -> Result<(), String> {
        let key = self.active_npc(id)?;
        if self.conversation().is_some() || self.unconscious() {
            return Err("Player is unavailable for combat".into());
        }
        self.request_attack(key, forced)
            .then_some(())
            .ok_or_else(|| "Attack unavailable".into())
    }
    pub fn hovered_npc(&self) -> Option<String> {
        match self.cache.target(self.cache.hover?)?.action {
            interaction::Action::Npc(id) | interaction::Action::Summon(id) => Some(id.key()),
            _ => None,
        }
    }

    pub fn npc_reaction(&self, id: &str) -> Option<i32> {
        let (resident, _) = self.cache.npc(self.active_npc(id).ok()?)?;
        self.resident_reaction(resident)
    }

    pub(super) fn resident_reaction(&self, resident: &mobile::population::Resident) -> Option<i32> {
        let object = resident.instance();
        let defaults = &resident.prototype.as_ref()?.defaults;
        let (actor, stats) = self
            .cache
            .inventory
            .npc_vitals(resident.id, defaults, &object);
        NpcReaction::new(
            &object,
            defaults,
            actor.critter_flags,
            actor.spell_flags,
            &stats,
        )
        .score(self, &self.character_statistics(), &resident.id.key())
    }

    pub fn conversation(&self) -> Option<&Conversation> {
        self.dialogue
            .as_ref()
            .filter(|_| !self.in_dialogue_inventory())
    }

    pub fn item_service(&self) -> Option<crate::content::dialogue::ItemService> {
        Some(self.item_service.as_ref()?.kind())
    }

    pub fn in_dialogue_inventory(&self) -> bool {
        self.trading() || self.item_service.is_some()
    }

    pub fn service_portrait(&self) -> Option<&Arc<LoadedFrame>> {
        self.item_service.as_ref()?.portrait.as_ref()
    }

    pub fn dialogue_diagnostic(&self) -> serde_json::Value {
        use crate::content::dialogue::ItemService;
        let provider = |kind| {
            self.item_service
                .as_ref()
                .filter(|s| s.kind() == kind)
                .map(|s| &s.npc)
        };
        json!({"active":self.conversation().map(Conversation::diagnostic),"trade":self.trade_diagnostic(),
            "identification":provider(ItemService::Identify), "repair":provider(ItemService::Repair), "last_result":self.dialogue_status,
            "farewell":self.farewell})
    }

    pub fn script_state(&self) -> &State {
        &self.cache.scripts
    }

    /// Area tests in dialogue see both script markers and destinations
    /// discovered by travel, including those from older saves.
    pub fn learn_areas(&mut self, areas: &std::collections::BTreeSet<i32>) {
        self.cache.scripts.marked_areas.extend(areas);
    }

    pub fn take_ending(&mut self) -> bool {
        !self.script_fade_pending()
            && self.cache.scripts.ending_requested
            && !std::mem::replace(&mut self.cache.scripts.ending_presented, true)
    }

    pub fn script_fade_pending(&self) -> bool {
        !self.cache.scripts.fades.is_empty()
    }

    pub fn take_script_fade(&mut self) -> Option<crate::content::script::Fade> {
        self.cache.scripts.fades.pop_front()
    }

    pub fn set_fade_restore(&mut self, second: Option<u64>) {
        self.cache.scripts.restore_fade_at = second;
    }

    pub fn logbook_notice(&self) -> bool {
        self.cache.scripts.logbook_notice.pending
    }

    #[must_use]
    pub fn open_logbook(&mut self) -> Arc<()> {
        self.cache.scripts.logbook_notice.open(true)
    }

    pub fn reputation_entries(&self) -> impl Iterator<Item = (i32, Option<u64>, Option<&str>)> {
        let rules = &self.progression_rules().reputations;
        self.cache
            .scripts
            .reputations
            .iter()
            .map(|award| (award.id, award.minute, rules.description(award.id)))
    }

    pub fn set_quest_time(&mut self, hours: u64, minute: u64) {
        self.cache.scripts.game_minute = hours.saturating_mul(60).saturating_add(minute);
    }

    pub fn take_award_notices(&mut self) -> Vec<(crate::content::script::awards::AwardKind, i32)> {
        std::mem::take(&mut self.cache.scripts.award_notices)
    }

    pub fn restore_script_state(&mut self, state: State) {
        if let Some(journey) = state.journey {
            self.queue_transition(journey.destination, None);
        }
        let reproject = state.switched_off != self.cache.scripts.switched_off
            || state.traps != self.cache.scripts.traps;
        self.install_script_state(state);
        if reproject && !self.cache.active.is_empty() {
            self.cache.activate(&self.cache.active.clone());
        }
    }

    pub(super) fn install_script_state(&mut self, mut state: State) {
        let magick = &self.cache.inventory.magick;
        state.walk_targets.retain(|id, _| !magick.decayed(id));
        state
            .running_to_tile
            .retain(|id| state.walk_targets.contains_key(id));
        state.followers.retain(|id, _| !magick.decayed(id));
        state.start_hour = self.cache.scripts.start_hour;
        state.sector_map = self.cache.scripts.sector_map.take();
        state.initialize_random();
        self.cache.inventory.restore_awards(&state);
        self.cache.inventory.revision += 1;
        self.cache.scripts = state;
        self.cache.update_character_movement();
    }

    pub fn dialogue_anchor(&self) -> Option<(i32, i32)> {
        let owner = self
            .conversation()
            .map(|s| &s.target)
            .or_else(|| self.farewell.as_ref().map(|s| &s.target))?;
        let key = self.active_npc(owner).ok()?;
        let index = self
            .cache
            .ordered
            .binary_search_by_key(&key, |raster| raster.key)
            .ok()?;
        let raster = &self.cache.ordered[index];
        let bounds = self
            .cache
            .interaction_frame(raster, self.cache.effect_time)
            .map_or_else(
                || raster.frame_bounds(&raster.frame),
                |(_, draw)| RasterBounds::scaled(draw, raster.scale),
            );
        Some((
            i32::try_from((bounds.min.0 + bounds.max.0) / 2).ok()?,
            i32::try_from(bounds.min.1).ok()?,
        ))
    }

    pub fn farewell(&self) -> Option<(&str, i32, &str)> {
        self.farewell
            .as_ref()
            .map(|f| (f.target.as_str(), f.line, f.text.as_str()))
    }

    // One voice channel, including silent turns. A synchronous attachment
    // switch replaces the intermediate stop before the audio batch is drained.
    fn dialogue_voice(&mut self, voice: Option<String>) {
        self.sounds
            .retain(|sound| !matches!(sound, SoundEvent::Dialogue(_)));
        self.sounds.push_back(SoundEvent::Dialogue(voice));
    }

    pub fn escape_dialogue(&mut self, debug: bool) {
        let Some(session) = self.conversation() else {
            return;
        };
        if self.script_fade_pending() || session.after_fade.is_some() {
            return;
        }
        let blocked = session.response_feedback.is_some()
            || !session.turn.responses.iter().any(|r| r.available);
        if debug || blocked {
            self.close_dialogue("cancelled");
        }
    }

    pub fn dialogue_payment_pending(&self) -> bool {
        self.dialogue.as_ref().is_some_and(|session| session.paid)
    }

    pub fn close_dialogue(&mut self, reason: &str) {
        if reason == "cancelled" && self.dialogue_payment_pending() {
            self.dialogue.as_mut().unwrap().response_feedback =
                Some("Payment made. Choose a response to finish the conversation.".into());
            return;
        }
        self.item_service = None;
        self.trade = None;
        if let Some(session) = self.dialogue.take() {
            self.dialogue_voice(None);
            if reason == "cancelled" {
                session.cancel(&mut self.cache.scripts);
            }
            if matches!(reason, "completed" | "cancelled") {
                self.cache.scripts.met_npcs.insert(session.target.clone());
            }
            self.dialogue_status =
                Some(json!({"status":reason,"conversation":session.diagnostic()}));
        }
        // Keep the actors in their last facing while this world cache is active.
    }
}

impl super::inventory::InventoryReader {
    /// CE ai_check_kos consults the NPC's Will KOS attachment for the actual
    /// target before applying faction and reaction hostility.
    fn permits_kos(
        &mut self,
        state: &mut State,
        handler: Option<(i32, Local)>,
        input: &Invocation,
    ) -> Result<bool, String> {
        let Some((number, initial)) = handler.filter(|(n, _)| *n > 0) else {
            return Ok(true);
        };
        let attachment = Attachment {
            owner: input.attachment.owner.clone(),
            event: Event::WillKos,
            script: number,
            initial,
        };
        if state
            .detached
            .get(&attachment.owner)
            .is_some_and(|events| events.contains(&Event::WillKos))
        {
            return Ok(true);
        }
        let program = Script::load(&mut self.vfs, number)?;
        let invocation = Invocation {
            attachment: &attachment,
            position: 0,
            ..*input
        };
        let result = program
            .execute_in(&mut self.vfs, &invocation, state)
            .map_err(|e| format!("{}: {e}", program.source))?;
        Ok(result.outcome == (Outcome::Return { run_default: true }))
    }

    pub(in crate::content::world) fn npc_name(
        &self,
        resident: &mobile::population::Resident,
        known: bool,
    ) -> String {
        let object = resident.instance();
        let description = object
            .field(22)
            .and_then(FieldValue::scalar)
            .or_else(|| resident.prototype.as_ref()?.defaults.description);
        let unknown = object.field(86).and_then(FieldValue::scalar).or_else(|| {
            resident
                .prototype
                .as_ref()?
                .defaults
                .npc_unknown_description
        });
        self.actor_description(description, unknown, known)
    }

    pub(super) fn actor_description(
        &self,
        description: Option<u32>,
        unknown: Option<u32>,
        known: bool,
    ) -> String {
        [
            if known {
                description
            } else {
                unknown.filter(|&id| id != 0)
            },
            description,
        ]
        .into_iter()
        .flatten()
        .find_map(|id| self.description_text(id, known))
        .unwrap_or("NPC")
        .to_owned()
    }

    pub fn start_npc_interaction(
        &mut self,
        world: &mut InteractiveWorld,
    ) -> Option<Result<(), String>> {
        let key = world.npc_request.take()?;
        if let Some(interaction::Action::Npc(id) | interaction::Action::Summon(id)) =
            world.cache.target(key).map(|t| &t.action)
            && world.corpse_tile(*id).is_some()
            && !world.cache.npc_can_receive_talk(key)
        {
            return Some(self.open_corpse(world, *id));
        }
        let result = self.open_npc_dialogue(world, key, None);
        if let Err(error) = &result
            && world.dialogue_status.is_none()
        {
            world.dialogue_status = Some(
                json!({"status":"rejected","target":world.cache.npc(key).map(|(npc, _)| npc.id.key()),"error":error}),
            );
        }
        Some(result)
    }

    pub(super) fn open_npc_dialogue(
        &mut self,
        world: &mut InteractiveWorld,
        key: WorldOrder,
        script_start: Option<usize>,
    ) -> Result<(), String> {
        self.open_dialogue_event(world, key, script_start, None)
    }

    pub fn talk_to_actor(&mut self, world: &mut InteractiveWorld, id: &str) -> Result<(), String> {
        let key = world.active_npc(id)?;
        if world.unconscious() {
            return Err("Player is incapacitated".into());
        }
        self.open_npc_dialogue(world, key, None)
    }
    pub(super) fn open_dialogue_event(
        &mut self,
        world: &mut InteractiveWorld,
        key: WorldOrder,
        script_start: Option<usize>,
        external: Option<(i32, i32)>,
    ) -> Result<(), String> {
        if world.dialogue.is_some() {
            return Err("Dialogue already active".into());
        }
        let (resident, tile) = world.cache.npc(key).ok_or("NPC is unavailable")?;
        let player = world.cache.player.as_ref().ok_or("Player is unavailable")?;
        if script_start.is_none() && (player.moving() || !in_range(player.tile(), tile)) {
            return Err("NPC is out of dialogue range".into());
        }
        let object = resident.instance();
        let prototype = resident
            .prototype
            .as_ref()
            .ok_or("NPC prototype unavailable")?;
        let defaults = &prototype.defaults;
        let will_kos = object.will_kos(Some(defaults));
        let effective = mobile::population::Effective::new(&object, Some(prototype));
        let scalar = |index| object.field(index).and_then(FieldValue::scalar);
        let npc_flags = scalar(128).or(defaults.npc_flags);
        let leader = object
            .field(129)
            .map_or(defaults.npc_leader, FieldValue::reference);
        let mut follows_player = leader.is_none().then_some(false);
        let script = external
            .map(|(id, _)| id)
            .or_else(|| {
                world
                    .cache
                    .scripts
                    .replacements
                    .get(&resident.id.key())?
                    .get(&Event::Dialogue)
                    .copied()
            })
            .or(effective.appearance.dialog_script)
            .filter(|&n| n > 0)
            .ok_or("NPC has no dialogue attachment")?;
        let art = effective
            .current_art
            .value()
            .ok_or("NPC standing ART unavailable")?;
        let original_facing = ((art >> 11) & 7) as u8;
        let player_facing = facing(player.tile(), tile).unwrap_or_else(|| player.facing());
        let attribute = |index| {
            object.field(66).map_or_else(
                || defaults.character.as_ref().and_then(|stats| stats[index]),
                |field| {
                    field
                        .array_entry(index)
                        .map(|bytes| i32::from_le_bytes(bytes.try_into().unwrap()))
                },
            )
        };
        let (actor, vitals) = world
            .cache
            .inventory
            .npc_vitals(resident.id, defaults, &object);
        let critter = actor.critter_flags;
        let spell = actor.spell_flags;
        let spirit = spell & SPOKEN_WITH_DEAD != 0;
        let dead = vitals.current_health <= 0;
        let npc_facing = if dead {
            original_facing
        } else {
            facing(tile, player.tile()).unwrap_or(original_facing)
        };
        let controlled = spell & 0x08000000 != 0;
        if controlled {
            follows_player = Some(true)
        }
        let npc_flags = npc_flags.map(|f| {
            if controlled || spell & 0x00800000 != 0 {
                f | 0x800
            } else {
                f
            }
        });
        let (hp, fatigue) = (Some(vitals.max_health), Some(vitals.max_fatigue));
        let (damage, fatigue_damage) = (actor.health_damage, actor.fatigue_damage);
        let social = NpcReaction::new(&object, defaults, critter, spell, &vitals);
        if critter & 0x3070 != 0
            || spell & 0x10000 != 0
            || npc_flags.is_some_and(|flags| flags & 0x80001 != 0)
            || !spirit && (damage >= 32_000 || hp.is_some_and(|max| i64::from(damage) >= max))
            || !dead
                && critter & 4 == 0
                && fatigue.is_some_and(|max| i64::from(fatigue_damage) >= max)
        {
            return Err(format!(
                "NPC cannot speak in its current state (critter flags {critter:#x}, NPC flags {npc_flags:?}, HP {hp:?}/{damage}, fatigue {fatigue:?}/{fatigue_damage})"
            ));
        }
        let stats = world.character_statistics();
        let target = resident.id.key();
        let reaction = social.score(world, &stats, &target);
        let met = world.cache.scripts.met_npcs.contains(&target);
        let mut context = Context {
            target,
            speaker: self.npc_name(resident, met),
            tile,
            facing: npc_facing,
            npc_gender: attribute(26),
            npc_intelligence: Some(vitals.attributes[4]),
            npc_race: attribute(27),
            social_class: scalar(144).map(|n| n as i32).or(defaults.social_class),
            player_armor: world.player_armor(),
            met,
            stats,
            gold: world.inventory_counters()[0],
            reaction,
            override_script: effective
                .appearance
                .dialog_override_script
                .unwrap_or_default(),
            entry: EntryContext {
                attachment: Attachment {
                    // These NPCs have persistent original GUIDs independent of the loaded sector.
                    owner: resident.id.key(),
                    event: Event::Dialogue,
                    script,
                    initial: Local::new(
                        effective.appearance.dialog_local_flags.unwrap_or_default(),
                        effective
                            .appearance
                            .dialog_local_counters
                            .unwrap_or_default(),
                    ),
                },
                follows_player,
                npc_flags,
                locations: [player.tile(), tile],
                met,
                hour: world.cache.hour,
            },
        };
        let script = Script::load(&mut self.vfs, script)?;
        if dead && external.is_none() && !script.death_speech() {
            return Err("The dead actor has no death speech.".into());
        }
        let surrendered = critter & mobile::SURRENDERED != 0;
        if surrendered
            && (!script.surrender_speech()
                || world.cache.scripts.resolving_surrender(&context.target))
        {
            return Err("The surrendered opponent has nothing more to say.".into());
        }
        let mut staged = world.cache.scripts.clone();
        staged.written = None;
        staged.interaction =
            Some(world.dialogue_inventory(&mut self.vfs, &context.target, reaction)?);
        world.prepare_script_portals(&script, tile, &mut staged);
        let invocation = context.entry.invocation(script_start.unwrap_or(0));
        let execution = if let Some((_, line)) = external {
            crate::content::script::Execution {
                statement: invocation.position,
                outcome: Outcome::Dialogue { line },
            }
        } else {
            script.execute_in(&mut self.vfs, &invocation, &mut staged).map_err(|fault| {
                let error = format!("{} from {}: {fault}", script.source.virtual_path, script.source);
                world.dialogue_status = Some(json!({
                    "status":"rejected","target":context.target,"attachment":invocation.attachment,
                    "triggerer":Actor::Player,"script":script.source.virtual_path,
                    "script_mount":script.source.to_string(),"error":error,"script_fault":fault
                }));
                error
            })?
        };
        let Outcome::Dialogue { line } = execution.outcome else {
            world.commit_script_inventory(&mut self.vfs, &context.target, &mut staged)?;
            self.publish_dialogue_effects(world, staged);
            world.dialogue_status = Some(json!({
                "status":"script_returned","target":context.target,"attachment":invocation.attachment,
                "triggerer":Actor::Player,"script":script.source.virtual_path,
                "script_mount":script.source.to_string(),"execution":execution
            }));
            return Ok(());
        };
        // CE ai_can_speak rejects combat focus. An attack from a DLG
        // response can still be queued for the next combat tick here.
        if !dead
            && !controlled
            && !surrendered
            && spell & 0x00800000 == 0
            && world.cache.inventory.combat.opposing_player(resident.id)
        {
            return if script_start.is_some() {
                Ok(())
            } else {
                Err("NPC is hostile toward the player".into())
            };
        }
        // CE dialog_begin updates reaction after the entry SCR has requested dialogue.
        let force_reaction = crate::content::fate::Fate::GoodReaction.active(world.fate_flags())
            && staged
                .interaction
                .as_ref()
                .and_then(|i| i.reaction)
                .is_some_and(|r| r < 100);
        if force_reaction && let Some(facts) = &mut staged.interaction {
            facts
                .operations
                .push(crate::content::script::Transfer::Reaction(
                    100i32.saturating_sub(facts.reaction.unwrap()),
                ));
            facts.reaction = Some(100);
            context.reaction = Some(100);
        }
        // Entry scripts can change the very reputation or personal reaction
        // that determines whether this NPC will offer their normal dialogue.
        let hostile = !controlled
            && !surrendered
            && spell & 0x00800000 == 0
            && !staged.following(&context.target)
            && self.permits_kos(&mut staged, will_kos, &invocation)?
            && social.hostile(
                world,
                &staged,
                &context.stats,
                staged.interaction.as_ref().and_then(|i| i.reaction),
            );
        let conversation = (!hostile)
            .then(|| {
                Conversation::open(
                    &mut self.vfs,
                    &context,
                    script,
                    execution.statement,
                    line,
                    &mut staged,
                )
            })
            .transpose()?;
        let index = world
            .cache
            .ordered
            .binary_search_by_key(&key, |raster| raster.key)
            .map_err(|_| "NPC raster unavailable")?;
        let frame = &world.cache.ordered[index].frame;
        let asset = if original_facing == npc_facing {
            Arc::clone(frame)
        } else {
            mobile::Pose::new(art, frame.source.virtual_path.clone())
                .in_direction(npc_facing)
                .load_facing_frame(&mut self.vfs, &mut self.frames)
                .map_err(|e| format!("Cannot face NPC: {e}"))?
        };
        world.commit_script_inventory(&mut self.vfs, &context.target, &mut staged)?;
        if force_reaction {
            world
                .cache
                .inventory
                .character
                .resolve_fate(crate::content::fate::Fate::GoodReaction);
            world.cache.inventory.revision += 1;
        }
        self.publish_dialogue_effects(world, staged);
        let Some(conversation) = conversation else {
            return Err("NPC is hostile toward the player".into());
        };
        world
            .cache
            .player
            .as_mut()
            .unwrap()
            .set_facing(player_facing);
        world.cache.speaking_pose = Some((key, asset));
        world.dialogue = Some(conversation);
        world.dialogue_status = None;
        world.present_turn();
        Ok(())
    }

    pub fn choose_dialogue_response(&mut self, world: &mut InteractiveWorld, index: usize) -> bool {
        if world.script_fade_pending()
            || world
                .dialogue
                .as_ref()
                .is_some_and(|s| s.after_fade.is_some())
        {
            return false;
        }
        self.advance_dialogue(world, index, None)
    }

    pub fn begin_script_fade(
        &mut self,
        world: &mut InteractiveWorld,
        elapsed: Duration,
    ) -> Option<crate::content::script::Fade> {
        let fade = world.take_script_fade()?;
        // A Dying attachment can request a target effect immediately before its movie.
        self.apply_script_spell_requests(world, elapsed);
        Some(fade)
    }

    /// Publish the suspended response once the final blocking presentation returns.
    pub fn finish_script_fade(&mut self, world: &mut InteractiveWorld) -> Result<bool, String> {
        if world.script_fade_pending() {
            return Ok(false);
        }
        let Some(reply) = world.dialogue.as_mut().and_then(|s| s.after_fade.take()) else {
            return Ok(false);
        };
        let mut session = world.dialogue.take().unwrap();
        let npc = session.target.clone();
        let balance = world.inventory_counters()[0];
        let pending_speech = world.cache.scripts.speeches.len();
        let mut scripts = State::default();
        let result = session.commit_reply(*reply, &mut scripts, |s| {
            world.commit_script_inventory(&mut self.vfs, &npc, s)
        });
        match result {
            Ok(open) => {
                self.publish_dialogue(world, session, scripts, balance, pending_speech, open);
                Ok(true)
            }
            Err(error) => {
                let message = format!("Cannot resume dialogue: {}", error.reason());
                session.response_feedback = Some(message.clone());
                world.dialogue = Some(session);
                Err(message)
            }
        }
    }

    pub fn finish_trade(&mut self, world: &mut InteractiveWorld) -> bool {
        if let Some(service) = world.item_service.take() {
            return self.advance_dialogue(world, service.response, Some(service.destination));
        }
        let Some(trade) = world.trade.take() else {
            return false;
        };
        let reaction = trade
            .reaction
            .saturating_add(world.reaction_delta(&trade.npc));
        if let Some(dialogue) = &mut world.dialogue {
            dialogue.set_reaction(reaction);
        }
        self.advance_dialogue(world, trade.response, Some(trade.destination))
    }

    fn advance_dialogue(
        &mut self,
        world: &mut InteractiveWorld,
        index: usize,
        after_barter: Option<i32>,
    ) -> bool {
        use crate::content::dialogue::{ResponseRejection, Selection};
        let Some(mut session) = world.dialogue.take() else {
            return false;
        };
        let stats = world.character_statistics();
        let mut staged = world.cache.scripts.clone();
        // A transfer (including provocation) can install the staged state
        // during commit. Record the old queue before that can happen.
        let pending_speech = staged.speeches.len();
        let npc = session.target.clone();
        let balance = world.inventory_counters()[0];
        let mut sheet = None;
        let result = world
            .dialogue_inventory(&mut self.vfs, &npc, session.reaction())
            .map_err(ResponseRejection::Effect)
            .and_then(|facts| {
                staged.interaction = Some(facts);
                let selection = if let Some(next) = after_barter {
                    Selection::AfterBarter(next)
                } else if session
                    .turn
                    .responses
                    .get(index)
                    .is_some_and(|r| r.opens_sheet() || r.opens_schematics())
                {
                    session.select(index, &stats, &mut staged)?;
                    if !staged.following(&npc) {
                        return Err(ResponseRejection::Condition);
                    }
                    let crafting = session.turn.responses[index].opens_schematics();
                    if crafting {
                        let id = crate::sector::objects::OriginalId::parse_key(&npc)
                            .ok_or(ResponseRejection::Selection)?;
                        self.prepare_gear(world, id)
                            .map_err(ResponseRejection::Effect)?;
                    }
                    sheet = Some((
                        crafting,
                        session.order_acknowledgement(&mut self.vfs, &stats),
                    ));
                    world
                        .commit_script_inventory(&mut self.vfs, &npc, &mut staged)
                        .map_err(ResponseRejection::Effect)?;
                    return Ok(false);
                } else if let Some(kind) = session
                    .turn
                    .responses
                    .get(index)
                    .and_then(|r| r.item_service())
                {
                    let destination = session.select(index, &stats, &mut staged)?;
                    let service = self
                        .prepare_item_service(world, &session, index, destination, kind)
                        .map_err(ResponseRejection::Effect)?;
                    world
                        .commit_script_inventory(&mut self.vfs, &npc, &mut staged)
                        .map_err(ResponseRejection::Effect)?;
                    world.item_service = Some(service);
                    return Ok(true);
                } else if session
                    .turn
                    .responses
                    .get(index)
                    .is_some_and(|r| r.world_map)
                {
                    session.select(index, &stats, &mut staged)?;
                    world
                        .commit_script_inventory(&mut self.vfs, &npc, &mut staged)
                        .map_err(ResponseRejection::Effect)?;
                    world.world_map_request = true;
                    return Ok(false);
                } else if session.turn.responses.get(index).is_some_and(|r| r.barter) {
                    if staged.following(&npc) {
                        let id = crate::sector::objects::OriginalId::parse_key(&npc)
                            .ok_or(ResponseRejection::Selection)?;
                        session.select(index, &stats, &mut staged)?;
                        world
                            .check_actor_inventory(id)
                            .map_err(ResponseRejection::Effect)?;
                        self.prepare_gear(world, id)
                            .map_err(ResponseRejection::Effect)?;
                        world
                            .commit_script_inventory(&mut self.vfs, &npc, &mut staged)
                            .map_err(ResponseRejection::Effect)?;
                        world.container_request = Some(id);
                        return Ok(false);
                    }
                    let destination = session.select(index, &stats, &mut staged)?;
                    let reaction = staged
                        .interaction
                        .as_ref()
                        .and_then(|facts| facts.reaction)
                        .ok_or_else(|| {
                            ResponseRejection::Effect("Merchant reaction unavailable".into())
                        })?;
                    world
                        .exchange(|world| {
                            world.commit_script_inventory(&mut self.vfs, &npc, &mut staged)?;
                            world.open_trade(
                                &mut self.vfs,
                                &npc,
                                session.speaker.clone(),
                                reaction,
                                (index, destination),
                            )
                        })
                        .map_err(ResponseRejection::Effect)?;
                    return Ok(true);
                } else {
                    Selection::Response(index)
                };
                let hour = world.cache.hour;
                world.prepare_script_portals(&session.script, session.tile, &mut staged);
                session.choose(
                    &mut self.vfs,
                    selection,
                    &stats,
                    &mut staged,
                    |vfs, scripts| world.commit_script_inventory(vfs, &npc, scripts),
                    hour,
                )
            });
        match result {
            Ok(open) => {
                self.publish_dialogue(world, session, staged, balance, pending_speech, open);
                // Both CE and SU pop dialog mode before handing off to the panel.
                if let Some((crafting, ack)) = sheet {
                    if let Some((text, voice)) = ack {
                        world.present_farewell(npc.clone(), 12020, text, voice);
                    }
                    if crafting {
                        world.schematic_request = Some(npc);
                    } else {
                        world.follower_sheet_request = Some(npc);
                    }
                }
                true
            }
            Err(error) => {
                world.dialogue_status = Some(session.record_rejection(index, error));
                world.dialogue = Some(session);
                false
            }
        }
    }

    fn publish_dialogue_effects(&mut self, world: &mut InteractiveWorld, mut scripts: State) {
        let effects = interaction::ObjectScriptEffects::take_portals(&mut scripts);
        world.cache.replace_scripts(scripts);
        effects.apply(world);
        self.present_script_eyes(world);
    }

    fn publish_dialogue(
        &mut self,
        world: &mut InteractiveWorld,
        mut session: Conversation,
        scripts: State,
        balance: u64,
        pending_speech: usize,
        open: bool,
    ) {
        // CE starts a nested SAT_DIALOG during the response. When the speaker
        // hands off to its replacement attachment, keep the conversation modal
        // across the switch. Never drain older speech or a multi-actor sequence.
        let immediate = !open
            && scripts.written.is_none()
            && scripts.journey.is_none()
            && world.transition.is_none();
        let resume = immediate
            && pending_speech == 0
            && matches!(scripts.speeches.as_slice(), [next]
                if next.dialogue && next.owner == session.target
                    && next.script.is_some()
                    && next.script == scripts.replacements.get(&next.owner)
                        .and_then(|events| events.get(&Event::Dialogue)).copied());
        self.publish_dialogue_effects(world, scripts);
        session.paid |= world.inventory_counters()[0] < balance;
        if let Some(journey) = world.cache.scripts.journey {
            world.queue_transition(journey.destination, None);
        }
        let farewell = if immediate
            && let Some([speech]) = world.cache.scripts.speeches.get(pending_speech..)
            && !speech.dialogue
            && speech.owner == session.target
            && speech.script == Some(session.script_id())
            && let Some((text, voice)) =
                session.farewell(&self.vfs, speech.line, &world.character_statistics())
        {
            let speech = world.cache.scripts.speeches.remove(pending_speech);
            Some((speech.owner, speech.line, text, voice))
        } else {
            None
        };
        world.dialogue = Some(session);
        world.dialogue_status = None;
        if open {
            world.present_turn();
        } else {
            world.close_dialogue("completed");
            if let Some((owner, line, text, voice)) = farewell {
                world.present_farewell(owner, line, text, voice);
            } else if resume {
                self.present_script_speech(world);
            }
        }
    }
}

impl InteractiveWorld {
    pub fn take_schematic_request(&mut self) -> Option<String> {
        self.schematic_request
            .take()
            .filter(|key| self.cache.scripts.following(key))
    }

    pub fn take_follower_sheet_request(&mut self) -> Option<String> {
        self.follower_sheet_request
            .take()
            .filter(|key| self.cache.scripts.following(key))
    }

    pub fn take_world_map_request(&mut self) -> bool {
        std::mem::take(&mut self.world_map_request)
    }

    fn present_turn(&mut self) {
        self.farewell = None;
        let Some(session) = self.conversation().filter(|s| s.after_fade.is_none()) else {
            self.dialogue_voice(None);
            return;
        };
        let turn = &session.turn;
        let voice = turn.voice.clone();
        if turn.floating {
            let (owner, line, text) = (session.target.clone(), turn.line, turn.text.clone());
            self.close_dialogue("completed");
            self.present_farewell(owner, line, text, voice);
        } else {
            self.dialogue_voice(voice);
        }
    }

    pub(super) fn present_farewell(
        &mut self,
        target: String,
        line: i32,
        text: String,
        voice: Option<String>,
    ) {
        // CE tb_expire_in(TB_EXPIRE_DEFAULT). Expiry only removes the caption.
        self.farewell = Some(Farewell {
            target,
            line,
            text,
            until: self.cache.effect_time + Duration::from_secs(6),
        });
        self.dialogue_voice(voice);
    }
}

pub(super) struct NpcReaction {
    id: crate::sector::objects::OriginalId,
    base: Option<i32>,
    flags: Option<u32>,
    race: i32,
    critter: u32,
    spell: u32,
    adjustment: i64,
    packet: u32,
    audience: crate::content::reputation::Audience,
}

impl NpcReaction {
    pub fn new(
        obj: &crate::sector::objects::Instance<'_>,
        defaults: &crate::sector::objects::PrototypeDefaults,
        critter: u32,
        spell: u32,
        stats: &super::super::character::CharacterStatistics,
    ) -> Self {
        Self {
            id: obj.id,
            base: obj
                .field(143)
                .and_then(FieldValue::scalar)
                .map(|v| v as i32)
                .or(defaults.reaction_base),
            flags: obj
                .field(128)
                .and_then(FieldValue::scalar)
                .or(defaults.npc_flags),
            race: stats.race,
            critter,
            spell,
            adjustment: stats.reaction_adjustment,
            packet: obj
                .field(130)
                .and_then(FieldValue::scalar)
                .unwrap_or(defaults.ai_packet),
            audience: crate::content::reputation::Audience::npc(obj, defaults),
        }
    }

    pub fn same_faction(&self, world: &InteractiveWorld) -> bool {
        world.progression_rules().reputations.same_faction(
            &world.cache.scripts.reputations,
            self.audience(&world.cache.scripts),
        )
    }

    fn audience(&self, state: &State) -> crate::content::reputation::Audience {
        self.audience
            .with_faction(state.factions.get(&self.id.key()))
    }

    pub fn hostile(
        &self,
        world: &InteractiveWorld,
        state: &State,
        pc: &super::super::character::CharacterStatistics,
        reaction: Option<i32>,
    ) -> bool {
        let rules = world.progression_rules();
        (self.flags.is_some_and(|flags| flags & 0x900 == 0x100)
            && !rules
                .reputations
                .same_faction(&state.reputations, self.audience(state)))
            || rules.ai_packets.get(&self.packet).is_some_and(|ai| {
                reaction
                    .zip(self.personal_modifier(pc))
                    .is_some_and(|(score, personal)| {
                        // CE ai_check_kos floors only the racial/beauty modifier at -49.
                        score.saturating_add((-49i32).saturating_sub(personal).max(0)) <= ai[10]
                    })
            })
    }

    fn personal_modifier(
        &self,
        player: &super::super::character::CharacterStatistics,
    ) -> Option<i32> {
        const RACIAL: [[i32; 8]; 11] = [
            [0, 0, 5, 5, 0, 10, -5, -5],
            [-5, 10, -10, -5, 0, 5, -10, -15],
            [-10, -20, 0, 0, -10, 10, -15, -10],
            [0, 0, 0, 0, 0, 5, -5, -5],
            [0, 0, 0, 0, 5, 5, -10, 5],
            [0, 0, 20, 15, 0, 10, -10, -10],
            [0, -20, -15, -10, -10, 0, 10, 0],
            [0, -20, -15, -5, 20, 10, 0, 5],
            [-30, -30, 5, -20, -30, -5, -30, -30],
            [-10, -30, -20, -15, -20, -20, 0, -10],
            [-20, -30, -40, -30, -20, -20, 10, 0],
        ];
        if self.flags? & 0x20000 != 0 || self.critter & 0x2000_800c != 0 {
            return Some(0);
        }
        let race = RACIAL.get(usize::try_from(self.race).ok()?)?;
        Some(
            race.get(usize::try_from(player.race).ok()?)?
                .saturating_add(player.reaction_modifier),
        )
    }

    pub fn score(
        &self,
        world: &InteractiveWorld,
        player: &super::super::character::CharacterStatistics,
        npc: &str,
    ) -> Option<i32> {
        let value = self
            .base?
            .saturating_add(world.reaction_delta(npc))
            .saturating_add(self.personal_modifier(player)?)
            .saturating_add(world.progression_rules().reputations.total(
                &world.cache.scripts.reputations,
                self.audience(&world.cache.scripts),
            ));
        // CE reaction_get applies reaction effects on the NPC. The PC's
        // equipment contributes through their effective Beauty/reaction modifier.
        let adjusted = i64::from(value)
            .saturating_add(self.adjustment)
            .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        Some(if self.spell & 0x08000000 != 0 {
            // CE magictech_component_obj_flag exempts summons from the
            // control penalty; reaction_get floors either controlled score.
            let penalty = if self.spell & 0x4000 == 0 { 50 } else { 0 };
            adjusted.saturating_sub(penalty).max(50)
        } else if self.spell & 0x00800000 != 0 && self.critter & 8 == 0 {
            adjusted.saturating_add(30)
        } else {
            adjusted
        })
    }
}
