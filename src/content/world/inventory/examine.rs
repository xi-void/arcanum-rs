//! Project the examined NPC into the Classic message window (CE intgame_examine_critter).
use super::*;

pub struct NpcExamination {
    pub name: String,
    pub detail: String,
    pub dead: bool,
    pub level: String,
    pub icon: Option<Arc<LoadedFrame>>,
    pub combat_hint: Option<String>,
    pub vitals: Option<HoveredVitals>,
}

impl InventoryReader {
    pub fn examined_npc(&mut self, world: &mut InteractiveWorld) -> Option<NpcExamination> {
        let speaker = world.conversation();
        let in_dialogue = speaker.is_some();
        let key = match speaker {
            Some(session) => world.active_npc(&session.target).ok()?,
            None => world.cache.hover?,
        };
        let action = &world.cache.target(key)?.action;
        let id = match *action {
            interaction::Action::Npc(id) => {
                if !self.allow_npc_examine(world, key, id) && !in_dialogue {
                    return None;
                }
                id
            }
            interaction::Action::Summon(id) => id,
            _ => return None,
        };
        let target = self.target(world, abilities::Aim::Object(key)).ok()?;
        if target.kind != casting::Kind::Actor {
            return None;
        }
        let stats = target.stats.as_ref()?;
        let id_key = id.key();
        let known = in_dialogue || world.cache.scripts.met_npcs.contains(&id_key);
        let (name, object, defaults) = if let Some((r, _)) = world.cache.npc(key) {
            (
                self.npc_name(r, known),
                r.instance(),
                &r.prototype.as_ref()?.defaults,
            )
        } else {
            let proto = world.cache.inventory.magick.spawn_prototype(id)?;
            let (category, defaults) = self.summon_defaults.get(&proto)?;
            (
                self.actor_description(
                    defaults.description,
                    defaults.npc_unknown_description,
                    known,
                ),
                objects::Instance::from_prototype(
                    id,
                    crate::prototype::BasicPrototypeId(proto).serialized()?.0,
                    *category,
                ),
                defaults.as_ref(),
            )
        };
        let rules = world.progression_rules();
        let messages = rules.examine_messages.as_ref()?;
        let dead = stats.current_health <= 0;
        let detect_alignment = world.player_flags().0 & 0x80 != 0;
        let detail = if dead {
            messages.get(16)?.to_owned()
        } else if world.cache.player_concealed() {
            // The graded sight/hearing query is not yet available.
            messages.get(37)?.to_owned()
        } else if detect_alignment {
            format!("{}: {}", messages.get(36)?, stats.alignment / 10)
        } else {
            let social =
                npc::NpcReaction::new(&object, defaults, target.critter, target.spell, stats);
            social
                .score(world, &world.character_statistics(), &id_key)
                .map_or_else(String::new, |score| {
                    format!(
                        "{}: {score} ({})",
                        messages.get(1).unwrap_or("?"),
                        rules.reaction_name(score)
                    )
                })
        };
        let level = if dead {
            String::new()
        } else {
            format!("{}: {}", messages.get(0)?, stats.level)
        };
        let combat_hint = self.combat_target_hint(world, key, &target);
        let vitals = Self::target_vitals(&target);
        let icon = if combat_hint.is_some() {
            None
        } else if !detect_alignment
            && (target.party || target.spell & 0x08004000 != 0)
            && stats.portrait > 0
        {
            self.portrait(stats.portrait).ok()
        } else {
            let art = if detect_alignment {
                let band = (stats.alignment.clamp(-1000, 1000) + 1000) / 333;
                [634, 390, 389, 388, 387, 386][band.min(5) as usize]
            } else {
                npc_portrait_icon(target.critter, stats.race)
            };
            rules
                .interface
                .get(&art)
                .and_then(|path| self.sheet_art(path, 0).ok())
        };
        Some(NpcExamination {
            name,
            detail,
            dead,
            level,
            icon,
            combat_hint,
            vitals,
        })
    }
}
