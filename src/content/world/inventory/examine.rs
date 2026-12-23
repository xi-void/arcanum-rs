//! Project item and actor examination into the Classic message window.
use super::*;

#[derive(Clone, Default)]
pub struct ItemExamination {
    pub name: String,
    pub magickal: bool,
    pub hexed: bool,
    pub speed: String,
    pub properties: String,
    pub power: String,
    pub uses: String,
    pub weight: String,
    pub condition: String,
    pub icon: Option<Arc<LoadedFrame>>,
}

impl ItemExamination {
    pub fn detail(&self) -> String {
        [
            &self.speed,
            &self.properties,
            &self.power,
            &self.uses,
            &self.weight,
            &self.condition,
        ]
        .into_iter()
        .map(String::as_str)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ")
    }
}

impl InventoryReader {
    pub fn examine_backpack_item(
        &mut self,
        world: &mut InteractiveWorld,
        key: &str,
    ) -> Result<(bool, Option<Feedback>), String> {
        let id = parse_id(key)?;
        if !world
            .cache
            .inventory
            .state
            .changes
            .get(&id)
            .is_some_and(|c| c.place == Place::Owned(Owner::Player))
        {
            return Err("Item must be in your backpack".into());
        }
        self.examine_selected_item(world, key)
    }

    /// CE's inventory and world hover both dispatch SAP_EXAMINE for the selected item.
    /// Building the inventory grid itself must never run these scripts.
    pub fn examine_selected_item(
        &mut self,
        world: &mut InteractiveWorld,
        key: &str,
    ) -> Result<(bool, Option<Feedback>), String> {
        let id = parse_id(key)?;
        let item = world
            .records(&mut self.vfs)
            .item(id, &world.cache.inventory.state)?;
        let state = &world.cache.scripts;
        let Some((number, initial)) = item_examine_handler(state, key, &item) else {
            return Ok((true, None));
        };
        let program = script::Script::load(&mut self.vfs, number)?;
        let attachment = script::Attachment {
            owner: id.key(),
            event: script::Event::Examine,
            script: number,
            initial,
        };
        let pc = world.player_map_position().ok_or("Missing examiner")?.0;
        let tile = match world.cache.inventory.state.place(&item) {
            Place::Ground(_, at) => *at,
            _ => pc,
        };
        let invocation = interaction::invocation(&attachment, world.cache.hour, tile, Some(pc));
        let mut staged = state.clone();
        staged.print_lines = Some(Vec::new());
        // Examine handlers can condition their description on what the PC carries.
        staged.examiner_items = Some(
            world
                .cache
                .inventory
                .state
                .changes
                .values()
                .filter(|c| matches!(c.place, Place::Owned(Owner::Player) | Place::Equipped(_)))
                .map(|c| c.item.stats.name)
                .collect(),
        );
        let execution = program
            .execute_in(&mut self.vfs, &invocation, &mut staged)
            .map_err(|e| format!("{}: {e}", program.source))?;
        let script::Outcome::Return { run_default } = execution.outcome else {
            return Err("Unexpected item Examine outcome".into());
        };
        let feedback = self.script_feedback(&mut staged, &program, world)?;
        staged.examiner_items = None;
        let effects = world.cache.inventory.commit_object_script(
            &mut self.vfs,
            &mut self.frames,
            &mut staged,
            state,
        )?;
        staged.last_item_event = Some(
            json!({"attachment":attachment,"source":program.source.to_string(),"execution":execution}),
        );
        world.cache.replace_scripts(staged);
        effects.apply(world);
        Ok((run_default, feedback))
    }

    pub fn hovered_item_script(
        &mut self,
        world: &mut InteractiveWorld,
        key: Option<&str>,
    ) -> (bool, Option<Arc<Feedback>>) {
        let Some(key) = key else {
            world.examined_item = None;
            return (true, None);
        };
        if world
            .examined_item
            .as_ref()
            .is_none_or(|(last, ..)| last != key)
        {
            let (allowed, message) = self
                .examine_selected_item(world, key)
                .unwrap_or_else(|reason| (false, Some(reason.into())));
            world.examined_item = Some((key.into(), allowed, message.map(Arc::new)));
        }
        let (_, allowed, message) = world.examined_item.as_ref().unwrap();
        (*allowed, message.clone())
    }

    pub fn hovered_ground_item(&self, world: &InteractiveWorld) -> Option<String> {
        Self::ground_examiner_target(world).map(OriginalId::key)
    }

    fn ground_examiner_target(world: &InteractiveWorld) -> Option<OriginalId> {
        if world.ability.selected.is_some() || world.force_attack && world.combat_ready() {
            return None;
        }
        let interaction::Action::Pickup(id) = world.cache.target(world.cache.hover?)?.action else {
            return None;
        };
        Some(id)
    }

    pub(super) fn item_name(&self, item: &Item) -> &str {
        let text = if item.category == 11 {
            item.stats
                .key_ids
                .first()
                .and_then(|id| self.quest_catalog.key_name(*id))
        } else {
            let id = if item.identified() {
                item.description
            } else {
                item.stats.unknown_description
            };
            id.and_then(|id| self.description_text(id, true))
        };
        text.filter(|n| !n.is_empty())
            .or_else(|| objects::category_name(item.category))
            .unwrap_or("Item")
    }

    pub(in crate::content::world) fn description_text(
        &self,
        id: u32,
        allow_older: bool,
    ) -> Option<&str> {
        let path = if id < 30000 {
            "mes/description.mes"
        } else {
            "mes/gamedesc.mes"
        };
        let text = self
            .descriptions
            .iter()
            .find(|t| t.source.virtual_path == path)
            .and_then(|t| t.mes.get(id as i32));
        if text.is_none() && allow_older && id >= 30000 {
            return self
                .older_game_descriptions
                .iter()
                .find_map(|m| m.get(id as i32));
        }
        text
    }

    pub(super) fn examine_item(
        &mut self,
        world: &InteractiveWorld,
        item: &Item,
        wearer: &CharacterStatistics,
    ) -> ItemExamination {
        let s = &item.stats;
        let rules = world.progression_rules();
        let label = |id| {
            rules
                .examine_messages
                .as_ref()
                .and_then(|m| m.get(id))
                .unwrap_or("")
        };
        let complexity = s.complexity.unwrap_or_default();
        let identified = item.identified();
        let flags = s.equipment_flags.unwrap_or_default();
        let effect = s
            .effect_description
            .filter(|_| identified)
            .and_then(|id| {
                self.item_effects[usize::from(id >= 30000)]
                    .as_ref()?
                    .mes
                    .get(id)
            })
            .unwrap_or("");
        let properties = match item.category {
            6 | 8 => format!("{}: {}", label(6), s.quantity.unwrap_or_default()),
            11 => String::new(),
            12 => format!("{}: {}", label(7), s.key_ids.len()),
            14 if flags & 0x0a != 0 => format!(
                "{}: {:+}%",
                label(if flags & 2 != 0 { 71 } else { 72 }),
                s.usage_bonus
            ),
            5 | 7 if effect.is_empty() => equipment_properties(item, label),
            _ => effect.to_owned(),
        };
        let power = if identified && matches!(item.category, 5 | 7 | 10) {
            match complexity.signum() {
                1 => format!("{}: {}%", label(2), s.power_ratio(wearer.aptitude)),
                -1 => format!(
                    "{}: {:+}%",
                    label(3),
                    -i64::from(complexity) * i64::from(wearer.aptitude.max(0)) / 100
                ),
                _ => String::new(),
            }
        } else {
            String::new()
        };
        let uses = if complexity > 0 && s.spell_mana_store != 0 {
            let count = if !identified {
                "??".into()
            } else if s.spell_mana_store > 0 {
                "+".into()
            } else {
                s.spell_mana_store.to_string()
            };
            format!("{}: {count}", label(19))
        } else if item.category == 14 && flags & 8 != 0 {
            format!("{}: {}", label(19), s.usage_bonus)
        } else if item.category == 5
            && s.consumption > 0
            && let Some(ammo) = s
                .ammo_type
                .and_then(|a| self.ammo_names.as_ref()?.mes.get(a as i32))
        {
            format!("{ammo}: {}", s.consumption)
        } else {
            String::new()
        };
        let condition = if !item.broken()
            && (matches!(item.category, 5 | 7) || item.category == 14 && flags & 0x20 != 0)
        {
            let max = s.hp[0].saturating_add(s.hp[1]);
            format!("{}/{}", max.saturating_sub(s.hp[2]).max(0), max)
        } else {
            String::new()
        };
        ItemExamination {
            name: self.item_name(item).to_owned(),
            magickal: complexity > 0,
            hexed: identified && item.flags & 0x40 != 0,
            speed: if item.category == 5 {
                format!(
                    "{}: {}",
                    label(8),
                    s.wield_speed(
                        wearer.aptitude,
                        wearer.skills[s.weapon_skill()].training > 0
                    )
                )
            } else {
                String::new()
            },
            properties,
            power,
            uses,
            condition,
            weight: format!(
                "{}: {} {}",
                label(4),
                item.weight(wearer.aptitude),
                label(5)
            ),
            icon: hotkeys::item_icon(item)
                .and_then(|n| self.sheet_art(rules.interface.get(&n)?, 0).ok()),
        }
    }

    pub fn examined_ground_item(&mut self, world: &InteractiveWorld) -> Option<ItemExamination> {
        let id = Self::ground_examiner_target(world)?;
        let rev = world.inventory_revision();
        if let Some((map, last, revision, view)) = &self.ground_examination
            && map == &world.map
            && *last == id
            && *revision == rev
        {
            return Some(view.clone());
        }
        let item = world
            .records(&mut self.vfs)
            .item(id, &world.cache.inventory.state)
            .ok()?;
        let view = self.examine_item(world, &item, &world.character_statistics());
        self.ground_examination = Some((world.map.clone(), id, rev, view.clone()));
        Some(view)
    }
}

pub(super) fn item_examine_handler(
    state: &script::State,
    key: &str,
    item: &Item,
) -> Option<(i32, script::Local)> {
    let event = script::Event::Examine;
    if state
        .detached
        .get(key)
        .is_some_and(|events| events.contains(&event))
    {
        return None;
    }
    let (authored, initial) = item
        .effective
        .appearance
        .structure
        .examine
        .unwrap_or_default();
    let number = state
        .replacements
        .get(key)
        .and_then(|events| events.get(&event))
        .copied()
        .unwrap_or(authored);
    (number > 0).then_some((number, initial))
}

// CE format_weapon_stats / format_armor_stats show stored bonuses before aptitude scaling.
fn equipment_properties<'a>(item: &Item, label: impl Fn(i32) -> &'a str) -> String {
    use std::fmt::Write;
    let s = &item.stats;
    let magic = item.identified() && s.complexity.unwrap_or_default() > 0;
    let mut fields = Vec::new();
    let mut append = |key, min, max, adj, signed| {
        let adj = if magic { adj } else { 0 };
        if (min, max, adj) == (0, 0, 0) {
            return;
        }
        let mut field = format!("{}:", label(key));
        if max != 0 {
            let _ = write!(field, "{min}-{max}");
        } else if min != 0 {
            if signed {
                let _ = write!(field, "{min:+}");
            } else {
                let _ = write!(field, "{min}");
            }
        }
        if adj != 0 {
            let _ = write!(field, "({adj:+})");
        }
        fields.push(field);
    };
    if item.category == 5 {
        for (key, channel) in [
            (43, 0),
            (44, 4),
            (45, 0),
            (46, 0),
            (47, 1),
            (48, 3),
            (49, 2),
        ] {
            match key {
                45 => append(
                    key,
                    s.weapon_hit_bonus.unwrap_or_default(),
                    0,
                    s.magic_hit,
                    true,
                ),
                46 => append(
                    key,
                    if s.range == 1 { 0 } else { s.range },
                    0,
                    s.magic_range,
                    false,
                ),
                _ => append(
                    key,
                    s.damage[0][channel],
                    s.damage[1][channel],
                    s.damage[2][channel],
                    false,
                ),
            }
        }
    } else {
        append(
            50,
            s.armor_class.unwrap_or_default(),
            0,
            s.magic_armor_class.unwrap_or_default(),
            false,
        );
        for (key, channel) in [(51, 0), (52, 3), (53, 1), (54, 2), (55, 4)] {
            append(
                key,
                s.resistance.unwrap_or_default()[channel].unwrap_or_default(),
                0,
                s.magic_resistance.unwrap_or_default()[channel].unwrap_or_default(),
                true,
            );
        }
        append(56, s.silent_move[0], 0, s.silent_move[1], true);
        if item.inventory_art.is_some_and(|a| (a >> 14) & 7 == 3) {
            append(43, s.unarmed_bonus, 0, 0, true);
        }
    }
    fields.join("  ")
}

pub struct NpcExamination {
    pub name: String,
    pub detail: String,
    pub dead: bool,
    pub level: String,
    pub icon: Option<Arc<LoadedFrame>>,
    pub combat_hint: Option<TargetInfo>,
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
        let known = world.cache.scripts.met_npcs.contains(&id_key);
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
        let combat_hint = if in_dialogue {
            None
        } else {
            self.combat_target_hint(world, key, &target)
        };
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
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};

    fn grant(reader: &mut InventoryReader, world: &mut InteractiveWorld, proto: u32) -> String {
        world
            .player_command(
                &mut reader.vfs,
                PlayerCommand::AddItem(SerializedPrototypeId(proto), 1),
            )
            .unwrap()["items"][0]
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn entry(reader: &mut InventoryReader, world: &InteractiveWorld, key: &str) -> InventoryEntry {
        let contents = reader.contents(world, None).unwrap();
        contents
            .entries
            .into_iter()
            .chain(contents.equipment)
            .find(|i| i.id == key)
            .unwrap()
    }

    #[test]
    fn hexed_classification_reveals_the_curse_on_identification() {
        let id = OriginalId {
            kind: 2,
            payload: [1; 16],
        };
        let mut ring = crate::content::inventory::tests::fixture_item(id, 1, 7);
        ring.inventory_art = Some(5 << 14);
        ring.stats.complexity = Some(25);
        ring.flags = 0x40;
        assert_eq!(hotkeys::item_icon(&ring), Some(412));
        ring.identify();
        assert_eq!(hotkeys::item_icon(&ring), Some(796));
        ring.flags = 0;
        ring.stats.complexity = Some(-25);
        assert_eq!(hotkeys::item_icon(&ring), Some(413));
    }

    #[test]
    #[ignore = "requires installed Wise Woman dialogue, items, spell and Classic resources"]
    fn installed_item_identification_service_and_divine_magick() {
        let at = (90156, 84179);
        let (mut w, mut r) = npc::tests::campaign_at(at, None);
        // Qualify for the fifth Divination spell before measuring equipment effects.
        w.cache.inventory.character.base[6] = 18;
        w.cache.inventory.character.colleges[1] = 5;
        let npc = "2:837d39d717782a41bba337a11146b014";
        let sword = grant(&mut r, &mut w, 6162);
        let ring = grant(&mut r, &mut w, 8184);
        let mundane = grant(&mut r, &mut w, 8152);
        let before = entry(&mut r, &w, &sword).examination;
        assert_eq!(before.name, "Unidentified Sword");
        assert_eq!(before.properties, "D:4-16  FT:3-11");
        assert_eq!(before.condition, "120/120");
        assert_eq!(before.weight, "Weight: 120 stone");
        assert!(before.magickal && !before.hexed);
        assert!(before.power.is_empty() && before.icon.is_some());
        assert_eq!(r.hotkey_item_art(&w, &sword).unwrap().0, before.name);
        let bare = w.character_statistics();
        r.change_equipment(&mut w, EquipmentSlot::Ring1, Some(&ring), None)
            .unwrap();
        let worn = w.character_statistics();
        assert!(worn.armor_class > bare.armor_class && worn.resistance[0] > bare.resistance[0]);
        let gold = w.inventory_counters()[0];
        w.adjust_player_gold(&mut r.vfs, 99 - gold as i64).unwrap();
        r.talk_to_actor(&mut w, npc).unwrap();
        let choice = w
            .conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .position(|r| {
                r.item_service() == Some(crate::content::dialogue::ItemService::Identify)
                    && r.available
            })
            .unwrap();
        assert!(
            r.choose_dialogue_response(&mut w, choice),
            "{:?}",
            w.dialogue_diagnostic()
        );
        let purse = w.npc_gold(&mut r.vfs, npc).unwrap();
        assert!(
            entry(&mut r, &w, &sword)
                .service_offer
                .unwrap()
                .contains("100")
        );
        assert!(r.identify_item(&mut w, &sword).is_err());
        assert_eq!(w.inventory_counters()[0], 99);
        assert_eq!(entry(&mut r, &w, &sword).name, before.name);
        w.adjust_player_gold(&mut r.vfs, 1).unwrap();
        assert!(r.identify_item(&mut w, &mundane).is_err());
        r.identify_item(&mut w, &sword).unwrap();
        let after = entry(&mut r, &w, &sword).examination;
        assert_eq!(after.name, "Charmed Great Sword");
        assert!(
            after.properties.contains("(+4)") && after.properties.contains("Mana:8"),
            "{}",
            after.properties
        );
        assert!(!after.power.is_empty());
        assert_eq!(
            (&after.weight, &after.speed, &after.condition),
            (&before.weight, &before.speed, &before.condition)
        );
        w.adjust_player_gold(&mut r.vfs, 100).unwrap();
        assert!(r.identify_item(&mut w, &sword).is_err());
        assert_eq!(w.npc_gold(&mut r.vfs, npc).unwrap(), purse + 100);
        assert_eq!(w.inventory_counters()[0], 100);
        assert!(r.finish_trade(&mut w));
        assert!(r.identify_item(&mut w, &ring).is_err());

        // Divine Magick sets the same instance flag through SpellList's ObjFlag component.
        w.select_spell(9);
        assert!(w.select_spell_item(&ring));
        assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
        if w.ability.casting.is_some() {
            assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(30)));
        }
        assert_eq!(
            w.ability.last.as_ref().unwrap()["outcome"],
            "success",
            "{:?}",
            w.ability.last
        );
        assert_eq!(entry(&mut r, &w, &ring).name, "Ring of Protection");
        let revealed = w.character_statistics();
        assert_eq!(
            (revealed.armor_class, revealed.resistance),
            (worn.armor_class, worn.resistance)
        );
        assert!(revealed.defense > worn.defense);
        assert_eq!(w.inventory_counters()[0], 100);
        let (mut w, mut r) = npc::tests::campaign_at(at, Some(&w));
        assert_eq!(entry(&mut r, &w, &ring).name, "Ring of Protection");
        assert_eq!(r.hotkey_item_art(&w, &sword).unwrap().0, after.name);
        assert_eq!(w.npc_gold(&mut r.vfs, npc).unwrap(), purse + 100);
        r.change_equipment(&mut w, EquipmentSlot::Ring1, None, None)
            .unwrap();
        assert_eq!(entry(&mut r, &w, &ring).name, "Ring of Protection");
    }
}
