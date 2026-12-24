//! Backpack Use dispatches written items, explosives, recovery items and scripted tools.
//! Validate the whole action before publishing script writes, effects, AP and ownership.
use super::*;
use crate::content::script::{self, Interaction, ItemUse, Transfer};
use crate::content::written::{Document, Request};

pub(super) struct ConsumableTarget<'a> {
    item: &'a Item,
    target: Target,
    programs: Vec<(usize, Arc<Program>)>,
}

impl InteractiveWorld {
    pub(super) fn consume_scroll(&mut self, id: OriginalId) {
        let inv = &mut self.cache.inventory;
        inv.state
            .put(inv.state.changes[&id].item.clone(), Place::Consumed, None);
        inv.revision += 1;
        self.ability.selected = None;
    }

    pub fn can_quick_use_scroll(&self, key: &str) -> bool {
        parse_id(key)
            .ok()
            .and_then(|id| self.cache.inventory.state.changes.get(&id))
            .is_some_and(|c| {
                c.place == Place::Owned(Owner::Player)
                    && c.item.category == 10
                    && c.item.flags & 0x180 == 0x180
            })
    }

    fn scripted_tool(&self, id: OriginalId) -> Option<&Item> {
        let c = self.cache.inventory.state.changes.get(&id)?;
        let item = &c.item;
        (c.place == Place::Owned(Owner::Player)
            && item.category == 14
            && item_visible(item)
            && item.flags & 0x80 != 0
            // Preserve targeted tools. Direct use leaves throws and trap devices
            // to their own handlers, as in CE's item_use_on_obj.
            && (item.flags & 0x100 != 0
                || (!item.use_is_throw() && item.stats.equipment_flags.unwrap_or_default() & 4 == 0))
            && item.effective.appearance.use_script.is_some_and(|s| s > 0))
        .then_some(item)
    }

    pub fn can_quick_use_script_item(&self, key: &str) -> bool {
        parse_id(key)
            .ok()
            .and_then(|id| self.scripted_tool(id))
            .is_some_and(|item| {
                // CE item_location_get reserves equippable generic items for the shield slot.
                item.flags & 0x100 == 0 && item.stats.equipment_flags.unwrap_or_default() & 1 == 0
            })
    }

    pub(super) fn scroll_spell(&self, id: OriginalId) -> Result<usize, String> {
        let item = &self
            .cache
            .inventory
            .state
            .changes
            .get(&id)
            .filter(|c| c.place == Place::Owned(Owner::Player))
            .ok_or("Scroll is no longer carried")?
            .item;
        if item.category != 10 || !item_visible(item) || item.flags & 0x80 == 0 {
            return Err("Scroll is unavailable".into());
        }
        if self.character_statistics().attributes[4] < 5 {
            return Err("Insufficient intelligence to read scroll".into());
        }
        let spell = item.stats.spells[0]
            .filter(|&n| n != 10000)
            .ok_or("Scroll has no castable spell")? as usize;
        self.cache.inventory.program(spell)?;
        Ok(spell)
    }
    pub fn is_readable(&self, id: &str) -> bool {
        parse_id(id)
            .ok()
            .and_then(|id| self.cache.inventory.state.changes.get(&id))
            .is_some_and(|c| c.item.category == 13 || c.item.opens_document)
    }
    pub fn close_written(&mut self) {
        self.cache.scripts.written = None;
    }
    pub fn written_error(&mut self, reason: String) {
        self.close_written();
        self.ability_feedback(reason);
    }
    pub fn is_food(&self, id: &str) -> bool {
        parse_id(id)
            .ok()
            .and_then(|id| self.cache.inventory.state.changes.get(&id))
            .is_some_and(|c| c.item.category == 9)
    }

    fn food(&self, id: OriginalId) -> Result<&Item, String> {
        let change = self
            .cache
            .inventory
            .state
            .changes
            .get(&id)
            .filter(|c| c.place == Place::Owned(Owner::Player))
            .ok_or("Item must be in your backpack")?;
        let item = &change.item;
        if item.category != 9
            || item.flags & 0x80 == 0
            || !item_visible(item)
            || item.use_is_throw()
        {
            return Err("This item cannot be used for recovery".into());
        }
        self.cache
            .inventory
            .combat
            .check(None, 4, self.character_statistics().current_fatigue)?;
        Ok(item)
    }
}

impl InventoryReader {
    pub(super) fn scroll_name(&self, w: &InteractiveWorld, id: OriginalId, spell: usize) -> String {
        w.progression_rules().spells.get(spell).map_or_else(
            || {
                self.item_name(&w.cache.inventory.state.changes[&id].item)
                    .to_owned()
            },
            |study| study.name.clone(),
        )
    }

    pub fn written_document(&mut self, request: Request) -> Result<Arc<Document>, String> {
        if let Some(doc) = &self.written
            && doc.request == request
        {
            return Ok(Arc::clone(doc));
        }
        let doc = Arc::new(Document::load(&mut self.vfs, request)?);
        self.written = Some(Arc::clone(&doc));
        Ok(doc)
    }

    fn read_written_item(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
    ) -> Result<(), String> {
        if let Some(reason) = w.incapacity() {
            return Err(reason.into());
        }
        let change = &w.cache.inventory.state.changes[&id];
        if change.place != Place::Owned(Owner::Player) {
            return Err("Written item must be in your backpack".into());
        }
        let item = &change.item;
        if !item_visible(item) {
            return Err("Written item unavailable".into());
        }
        if w.ability.casting.is_some() || w.cache.inventory.magick.animation_callback_pending() {
            return Err("An action is still in progress".into());
        }
        w.cache
            .inventory
            .combat
            .check(None, 4, w.character_statistics().current_fatigue)?;
        let mut staged = w.cache.scripts.clone();
        staged.written = None;
        staged.item_written_start = (item.category == 13).then_some(item.stats.written_start);
        let mut run_default = true;
        let owner = id.key();
        let event = script::Event::Use;
        let attached = staged
            .replacements
            .get(&owner)
            .and_then(|events| events.get(&event))
            .copied()
            .or(item.effective.appearance.use_script);
        if let Some(number) = attached.filter(|s| *s > 0)
            && !staged
                .detached
                .get(&owner)
                .is_some_and(|events| events.contains(&event))
        {
            let tile = w.cache.player.as_ref().ok_or("Missing reader")?.tile();
            let program = script::Script::load(&mut self.vfs, number)?;
            if program.code().loops_over_scenery() {
                let (names, tiles) = w
                    .cache
                    .ordered
                    .iter()
                    .filter_map(|row| {
                        let s = w.cache.structure(row.key)?;
                        (s.category == 3 && w.in_script_vicinity(tile, s.tile))
                            .then_some((s.fields.name.unwrap_or(0), s.tile))
                    })
                    .unzip();
                staged.scenery = Some(script::SceneryContext {
                    names,
                    tiles,
                    ..Default::default()
                });
            }
            let attachment = script::Attachment {
                owner: id.key(),
                event: script::Event::Use,
                script: number,
                initial: item.effective.appearance.use_local.unwrap_or_default(),
            };
            // Written Use can reassign the attachee to the reader before
            // looping over nearby actors. Both origins are at the PC's tile.
            let player = w.player_script_context();
            staged.heartbeat = Some(script::HeartbeatContext {
                vicinity: player.vicinity.clone(),
                player_tile: player.tile,
                ..Default::default()
            });
            staged.player_context = Some(player);
            let input = script::Invocation {
                attachment: &attachment,
                position: 0,
                triggerer: script::Actor::Player,
                locations: [Some(tile), Some(tile)],
                hour: w.cache.hour,
                npc_flags: None,
                met: None,
                follows_player: None,
            };
            let execution = program
                .execute_in(&mut self.vfs, &input, &mut staged)
                .map_err(|e| format!("{}: {e}", program.source))?;
            staged.player_context = None;
            let context = staged.heartbeat.take().unwrap();
            if staged.scenery.take().is_some_and(|s| !s.actions.is_empty()) {
                return Err("Unsupported scenery action during written item Use".into());
            }
            if context.action.is_some() || context.attack_player || context.kill_target.is_some() {
                return Err("Unsupported actor action during written item Use".into());
            }
            staged.last_item_event = Some(
                json!({"attachment":attachment,"source":program.source.to_string(),"execution":execution}),
            );
            let script::Outcome::Return { run_default: allow } = execution.outcome else {
                return Err("Unexpected written item Use outcome".into());
            };
            run_default = allow;
        }
        let kind = item.stats.written_type;
        let start = staged
            .item_written_start
            .take()
            .unwrap_or(item.stats.written_start);
        let mut message = String::new();
        let mut consume = None;
        if run_default && item.category == 13 && kind == 5 {
            let known = w
                .cache
                .inventory
                .character
                .found_schematics
                .contains(&start);
            let key = if known { 88 } else { 89 };
            let table = crate::content::load_mes(&mut self.vfs, "mes/tech.mes")
                .map_err(|e| e.to_string())?;
            message = table
                .mes
                .get(key)
                .ok_or_else(|| format!("Missing schematic message {key}"))?
                .into();
            if !known {
                self.found_discipline(start)?;
                consume = Some(item.clone());
            }
        } else if run_default && item.category == 13 && staged.written.is_none() {
            staged.written = Some(Request::item(kind, start, item.prototype)?);
        }
        if let Some(request) = staged.written {
            self.written_document(request)?;
        }
        let changed_start = item.stats.written_start != start;
        let inv = &mut w.cache.inventory;
        inv.apply_quest_rewards(&staged.quests, &w.cache.scripts.quests)?;
        if let Some(mut item) = consume {
            item.stats.written_start = start;
            inv.character.found_schematics.push(start);
            inv.state.put(item, Place::Consumed, None);
        } else if changed_start {
            inv.state
                .changes
                .get_mut(&id)
                .expect("validated backpack item")
                .item
                .stats
                .written_start = start;
        }
        inv.pay_combat_ap(None, 4);
        inv.revision += 1;
        w.cache.replace_scripts(staged);
        w.cancel_player_route();
        w.cancel_ability();
        w.ability_feedback(message);
        Ok(())
    }
    pub fn use_backpack_item(
        &mut self,
        w: &mut InteractiveWorld,
        key: &str,
        self_target: bool,
    ) -> Result<(), String> {
        let id = parse_id(key)?;
        let fatigue_only = w.fatigue_restorer_only(w.is_food(key))?;
        if w.ability.casting.is_some() || w.cache.inventory.magick.animation_callback_pending() {
            return Err("An action is still in progress".into());
        }
        if fatigue_only {
            // CE rejects all unconscious item use. The out-of-combat exception is
            // self-only; consume validates the authored effect before committing it.
            self.sync_fatigue_poses(w, w.cache.effect_time);
            let (message, report) = self.consume(w, id, Aim::Player, w.cache.effect_time)?;
            w.ability_feedback(message);
            w.ability.last = Some(report);
            return Ok(());
        }
        if w.cache
            .inventory
            .state
            .changes
            .get(&id)
            .is_some_and(|c| c.item.category == 10)
        {
            let spell = w.scroll_spell(id)?;
            let method = Method::Scroll(id, spell);
            w.cancel_ability();
            w.cancel_player_route();
            w.select_magic(method, spell, self.scroll_name(w, id, spell));
            if self_target && w.selected_spell().is_some() && !w.selecting_spell_item() {
                w.ability.request = Some((Aim::Player, method));
            }
            return Ok(());
        }
        if w.is_readable(key) {
            return self.read_written_item(w, id);
        }
        if self.select_explosive(w, id)? {
            return Ok(());
        }
        if w.cache
            .inventory
            .state
            .changes
            .get(&id)
            .is_some_and(|c| c.place == Place::Owned(Owner::Player) && c.item.healing_kit())
        {
            w.cancel_ability();
            w.cancel_player_route();
            let method = Method::HealingKit(id);
            w.ability.selected = Some(method);
            w.ability.message = "Heal — select a character".into();
            if self_target {
                w.ability.request = Some((Aim::Player, method));
            }
            return Ok(());
        }
        if !w.is_food(key) {
            if let Some(item) = w.scripted_tool(id) {
                // CE item_use_on_obj runs SAP_USE immediately unless the item
                // needs an extra target. The player is still the triggerer.
                if item.flags & 0x100 == 0 {
                    let (message, report) = self.run_script_item(w, id, None)?;
                    w.cancel_ability();
                    w.cancel_player_route();
                    w.ability_feedback(message);
                    w.ability.last = Some(report);
                    return Ok(());
                }
                w.cancel_ability();
                w.cancel_player_route();
                w.ability.selected = Some(Method::ScriptItem(id));
                w.ability.message = "Select an object to use the item on".into();
                return Ok(());
            }
            return if w.cache.inventory.state.changes.get(&id).is_some_and(|c| {
                c.item.category == 14 && c.item.stats.equipment_flags.unwrap_or_default() & 2 != 0
            }) {
                w.select_tool(key)
            } else {
                Err("Item has no supported backpack Use action".into())
            };
        }
        let method = Method::Consumable(id);
        let result: Result<(), String> = (|| {
            if w.ability.casting.is_some() || w.cache.inventory.magick.animation_callback_pending()
            {
                return Err("An action is still in progress".into());
            }
            let targeted = w.food(id)?.flags & 0x100 != 0 && !self_target;
            w.cancel_player_route();
            if targeted {
                w.ability.selected = Some(method);
                w.ability.message = "Select the recipient".into();
            } else {
                let (message, report) = self.consume(w, id, Aim::Player, w.cache.effect_time)?;
                w.ability_feedback(message);
                w.ability.last = Some(report);
            }
            Ok(())
        })();
        if let Err(reason) = &result {
            w.ability.reject(method, reason);
        }
        result
    }

    pub(super) fn script_item_target(
        w: &InteractiveWorld,
        id: OriginalId,
        aim: Aim,
    ) -> Result<WorldOrder, String> {
        let item = w
            .scripted_tool(id)
            .filter(|item| item.flags & 0x100 != 0)
            .ok_or("Tool is no longer carried")?;
        if let Some(reason) = w.incapacity() {
            return Err(reason.into());
        }
        let Aim::Object(key) = aim else {
            return Err("Select an object".into());
        };
        let target = w.cache.target(key).ok_or("Target unavailable")?;
        let tile = target.tile;
        let at = w.cache.player.as_ref().ok_or("Player unavailable")?.tile();
        if item.flags & 0x100000 != 0
            && !collision::can_reach_container(at, tile, |p| {
                SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, p)
            })
        {
            return Err("Cannot reach the target".into());
        }
        Ok(key)
    }

    pub(in crate::content::world::inventory) fn use_script_item(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        aim: Aim,
    ) -> Result<(String, Value), String> {
        let key = Self::script_item_target(w, id, aim)?;
        self.run_script_item(w, id, Some(key))
    }

    fn run_script_item(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        key: Option<WorldOrder>,
    ) -> Result<(String, Value), String> {
        let item = &w.cache.inventory.state.changes[&id].item;
        let at = w.cache.player.as_ref().ok_or("Player unavailable")?.tile();
        let container = if let Some(key) = key
            && let Some(interaction::Action::Container(id)) = w.cache.target(key).map(|t| &t.action)
        {
            let id = *id;
            let r = w
                .cache
                .original_mobile(key, id)
                .ok_or("Original container unavailable")?;
            Some((id, r.script_name(), r.current_art.value()))
        } else {
            None
        };
        let extra = container.map(|(id, name, _)| (id.key(), name)).or_else(|| {
            key.and_then(|k| w.cache.npc(k))
                .map(|(r, _)| (r.id.key(), r.script_name()))
        });
        let number = item
            .effective
            .appearance
            .use_script
            .filter(|&s| s > 0)
            .ok_or("Missing item Use attachment")?;
        let attachment = script::Attachment {
            owner: id.key(),
            event: script::Event::Use,
            script: number,
            initial: item.effective.appearance.use_local.unwrap_or_default(),
        };
        let program = script::Script::load(&mut self.vfs, number)?;
        w.cache
            .inventory
            .combat
            .check(None, 4, w.character_statistics().current_fatigue)?;
        let mut staged = w.cache.scripts.clone();
        let mut plan = ItemUse {
            extra,
            ..Default::default()
        };
        let mut vicinity = vec![script::Actor::Player];
        for &key in w.cache.active_actors.keys() {
            if let Some((r, pos)) = w.cache.npc(key)
                && w.in_script_vicinity(at, pos)
            {
                if w.corpse_tile(r.id).is_some() {
                    plan.dead.insert(r.id.key());
                }
                vicinity.push(script::Actor::Npc(r.id, r.script_name()));
            }
        }
        staged.interaction = Some(Interaction {
            item_use: Some(plan),
            ..Default::default()
        });
        staged.heartbeat = Some(script::HeartbeatContext {
            vicinity,
            player_tile: Some(at),
            ..Default::default()
        });
        let input = script::Invocation {
            attachment: &attachment,
            triggerer: script::Actor::Player,
            position: 0,
            hour: w.cache.hour,
            follows_player: None,
            npc_flags: None,
            locations: [Some(at), Some(at)],
            met: None,
        };
        let execution = program
            .execute_in(&mut self.vfs, &input, &mut staged)
            .map_err(|e| format!("{}: {e}", program.source))?;
        let context = staged.heartbeat.take().unwrap();
        let facts = staged.interaction.take().unwrap();
        let plan = facts.item_use.unwrap();
        if !matches!(execution.outcome, script::Outcome::Return { .. })
            || facts
                .operations
                .iter()
                .any(|op| !matches!(op, Transfer::Sound(_)))
            || context.action.is_some()
            || context.attack_player
            || context.kill_target.is_some()
            || plan.poison_heal != 0
        {
            return Err("Unsupported scripted tool effect".into());
        }
        // Resolve prototypes, art and placement before spending AP or the item.
        let spawn = self.prepare_script_spawns(w, &context.create_near)?;
        let art = if let Some(num) = plan.extra_art_number {
            let (id, _, Some(previous)) = container.ok_or("Unsupported tool ART target")? else {
                return Err("Missing container ART".into());
            };
            let current = w
                .cache
                .inventory
                .container_art
                .get(&id)
                .map_or(previous, |a| a.0);
            mobile::changed_prop_art(&mut self.vfs, &mut self.frames, 2, current, num)
                .map_err(|e| e.to_string())?
                .map(|(art, frame)| (id, art, frame))
        } else {
            None
        };
        if let Some((id, art, frame)) = art {
            w.cache.inventory.container_art.insert(id, (art, frame));
        }
        if plan.destroy {
            let state = &mut w.cache.inventory.state;
            state.put(state.changes[&id].item.clone(), Place::Consumed, None);
        }
        let report = json!({"method":Method::ScriptItem(id),"target":plan.extra,"source":program.source.to_string(),"execution":execution,"ap_spent":w.cache.inventory.pay_combat_ap(None,4)});
        staged.last_item_event = Some(report.clone());
        w.cache.replace_scripts(staged);
        spawn(w);
        for op in facts.operations {
            if let Transfer::Sound(sound) = op {
                w.queue_sound(SoundEvent::Effect(sound));
            }
        }
        for eye in plan.visuals {
            self.script_eye(w, eye, key, w.cache.effect_time);
        }
        for actor in plan.attackers {
            w.cache.inventory.combat.provoke(actor);
        }
        w.cache.inventory.revision += 1;
        w.cache.activate(&w.cache.active.clone());
        Ok(("Item used".into(), report))
    }

    pub(super) fn consumable_target<'a>(
        &mut self,
        w: &'a InteractiveWorld,
        id: OriginalId,
        aim: Aim,
    ) -> Result<ConsumableTarget<'a>, String> {
        let item = w.food(id)?;
        let fatigue_only = w.fatigue_restorer_only(matches!(aim, Aim::Player))?;
        let target = self.target(w, aim)?;
        if target.kind != Kind::Actor || target.hp >= target.maximum {
            return Err("Select a living recipient".into());
        }
        let from = w.cache.player.as_ref().ok_or("Player unavailable")?.tile();
        if item.flags & 0x100000 != 0
            && from
                .0
                .abs_diff(target.tile.0)
                .max(from.1.abs_diff(target.tile.1))
                > 1
        {
            return Err("Cannot reach the recipient".into());
        }
        let mut programs = Vec::new();
        if item.effective.appearance.use_script.unwrap_or_default() == 0 {
            for spell in item
                .stats
                .spells
                .into_iter()
                .map_while(|n| n.filter(|&n| n != 10000))
            {
                let spell = spell as usize;
                let inv = &w.cache.inventory;
                let p = inv.program(spell)?;
                if fatigue_only && !p.only_restores_fatigue() {
                    return Err("Only fatigue restorers can be used while unconscious".into());
                }
                let poison = p.components.iter().any(|c| {
                    matches!(
                        c.operation,
                        Operation::Vital {
                            heal: false,
                            channel: Channel::Poison,
                            ..
                        }
                    )
                });
                if !p.item_used
                    || p.aggressive && !poison
                    || p.maintain.is_some()
                    || p.triggers.is_some()
                    || !target.matches(&p.targets)?
                    || from
                        .0
                        .abs_diff(target.tile.0)
                        .max(from.1.abs_diff(target.tile.1))
                        > p.range
                {
                    return Err("This item cannot affect that recipient".into());
                }
                if p.no_stack
                    && inv.magick.active.iter().any(|r| {
                        r.spell == spell && r.bindings.iter().any(|b| b.target == target.subject)
                    })
                {
                    return Err("Item effect is already active".into());
                }
                for c in &p.components {
                    let supported = match &c.operation {
                        Operation::Vital { heal: true, .. }
                        | Operation::Vital {
                            channel: Channel::Poison,
                            ..
                        } => c.phase == Phase::Begin,
                        Operation::Eye { .. } => true,
                        Operation::Effect { id, .. } => {
                            p.duration.is_some()
                                && inv.rules.progression.spell_effects.contains_key(id)
                        }
                        Operation::Flag {
                            field: Field::Critter | Field::Spell,
                            ..
                        } => p.duration.is_some(),
                        _ => false,
                    };
                    if !supported
                        || !matches!(c.phase, Phase::Begin | Phase::End)
                        || !target.accepts_component(c, &Subject::Player)?
                        || !c.apply.is_empty()
                    {
                        return Err(format!("Unsupported consumable component in spell {spell}"));
                    }
                }
                programs.push((spell, p));
            }
            if programs.is_empty() {
                return Err("Item has no recovery effect".into());
            }
        }
        Ok(ConsumableTarget {
            item,
            target,
            programs,
        })
    }

    pub(in crate::content::world::inventory) fn consume(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        aim: Aim,
        now: Duration,
    ) -> Result<(String, Value), String> {
        let ConsumableTarget {
            item,
            mut target,
            programs,
        } = self.consumable_target(w, id, aim)?;
        let item = item.clone();
        let method = Method::Consumable(id);
        let mut report = json!({"method":method,"prototype":item.prototype,"item":id.key(),"target":target.subject,
            "prototype_source":item.prototype_source.to_string(),"before":[target.hp,target.fatigue,target.poison]});
        if let Some(script) = item.effective.appearance.use_script.filter(|&n| n > 0) {
            self.use_food_script(w, &item, script, &mut target, now, &mut report)?;
        } else {
            report["programs"] = json!(programs.iter().map(|(id, _)| id).collect::<Vec<_>>());
            report["source"] = json!(
                w.progression_rules()
                    .spell_source
                    .as_ref()
                    .map(ToString::to_string)
            );
            let aptitude = w.character_statistics().aptitude;
            for (spell, p) in programs {
                let mut b = Binding::new(target.subject.clone());
                b.maximum = target.maximum;
                for c in p.components.iter().filter(|c| c.phase == Phase::Begin) {
                    match &c.operation {
                        Operation::Vital { .. } => {
                            apply_vital(&mut w.cache.inventory, &mut target, c, aptitude, 0)
                        }
                        Operation::Eye {
                            index,
                            add: true,
                            play,
                        } => {
                            let (v, fx) = self.start_attachment(
                                w,
                                target.key,
                                spell as i32 * 10 + index,
                                play,
                                now,
                                b.visuals.last(),
                            );
                            b.visuals.extend(v);
                            report["effect"] = fx;
                        }
                        Operation::Effect {
                            id,
                            add: true,
                            count,
                            scaled,
                        } => b.effects.push((
                            *id,
                            count
                                .saturating_add(scaled.saturating_mul(aptitude) / 100)
                                .max(0),
                        )),
                        Operation::Flag {
                            field: Field::Critter,
                            mask,
                            on: true,
                        } => b.critter |= mask,
                        Operation::Flag {
                            field: Field::Spell,
                            mask,
                            on: true,
                        } => b.spell |= mask,
                        _ => (),
                    }
                }
                if let Some(period) = p.duration {
                    w.cache.inventory.magick.active.push(Active {
                        scroll: None,
                        trap_origin: None,
                        caster: None,
                        spell,
                        bindings: vec![b],
                        summons: vec![],
                        due: Some(w.game_second.saturating_add(period)),
                        ticks: None,
                        aptitude,
                        callback: None,
                        callback_left: None,
                        ending: false,
                        center: Some((w.map.clone(), target.tile)),
                    });
                }
            }
        }
        let inv = &mut w.cache.inventory;
        inv.state.put(item, Place::Consumed, None);
        report["ap_cost"] = json!(inv.pay_combat_ap(None, 4));

        if target.subject == Subject::Player {
            target.fatigue = inv.character.fatigue_damage;
        }
        report["after"] = json!([target.hp, target.fatigue, target.poison]);
        report["outcome"] = json!("consumed");
        inv.revision += 1;
        if inv.combat.active() {
            inv.combat.log(report.clone());
        }
        w.refresh_spell_state();
        self.sync_fatigue_poses(w, now);
        Ok(("Item used".into(), report))
    }

    fn use_food_script(
        &mut self,
        w: &mut InteractiveWorld,
        item: &Item,
        script: i32,
        t: &mut Target,
        now: Duration,
        report: &mut Value,
    ) -> Result<(), String> {
        let handler = script::Script::load(&mut self.vfs, script)?;
        let stats = t.stats.as_ref().ok_or("Missing recipient vitals")?;
        let caster = w.character_statistics();
        let mut target_stats = stats.script_values();
        target_stats[24] = Some(t.poison);
        let mut state = w.cache.scripts.clone();
        state.interaction = Some(Interaction {
            item_use: Some(ItemUse {
                target_stats,
                power_ratio: item.stats.power_ratio(stats.aptitude),
                ..ItemUse::default()
            }),
            vitals: [
                [stats.current_health, stats.max_health],
                [stats.current_fatigue, stats.max_fatigue],
            ]
            .map(|p| p.map(|n| n.clamp(i32::MIN.into(), i32::MAX.into()) as i32)),
            stats: caster.script_values(),
            aptitude: caster.aptitude,
            ..Interaction::default()
        });
        let attachment = script::Attachment {
            owner: item.id.key(),
            event: script::Event::Use,
            script,
            initial: item.effective.appearance.use_local.unwrap_or_default(),
        };
        let input = script::Invocation {
            attachment: &attachment,
            triggerer: script::Actor::Player,
            position: 0,
            hour: w.cache.hour,
            follows_player: None,
            npc_flags: None,
            locations: [w.cache.player.as_ref().map(Player::tile), None],
            met: None,
        };
        let result = handler
            .execute(&input, &mut state)
            .map_err(|e| format!("{}: {e}", handler.source))?;
        let facts = state.interaction.take().unwrap();
        let plan = facts.item_use.unwrap();
        if w.unconscious()
            && (plan.poison_heal != 0
                || !state.only_item_use_changed(&w.cache.scripts, &attachment)
                // A failed aptitude check can spend the dose before SAT_HEAL_FATIGUE.
                // The selected script branch must have checked only the recipient's
                // fatigue, and the script must actually implement fatigue restoration.
                || facts.operations.is_empty()
                    && !(plan.vitals_checked == [false, true] && handler.code().heals_recipient_fatigue())
                || !facts
                    .operations
                    .iter()
                    .all(|op| matches!(op, Transfer::Heal { fatigue: true, .. })))
        {
            return Err("Only fatigue restorers can be used while unconscious".into());
        }
        if !plan.destroy || !matches!(result.outcome, script::Outcome::Return { .. }) {
            return Err(format!(
                "Item use declined at {} statement {}",
                handler.source.virtual_path, result.statement
            ));
        }
        if facts
            .operations
            .iter()
            .any(|o| !matches!(o, Transfer::Heal { .. }))
        {
            return Err("Unsupported item Use operation".into());
        }
        for op in facts.operations {
            if let Transfer::Heal { fatigue, amount } = op {
                w.cache.inventory.change_vitals(
                    t,
                    if fatigue {
                        Channel::Fatigue
                    } else {
                        Channel::Normal
                    },
                    -amount,
                );
            }
        }
        if plan.poison_heal > 0 {
            w.cache
                .inventory
                .change_vitals(t, Channel::Poison, -plan.poison_heal);
        }
        w.cache.replace_scripts(state);
        report["script"] = json!({"path":handler.source.virtual_path,"source":handler.source.to_string(),"statement":result.statement,"power_percent":plan.power_ratio});
        for eye in plan.visuals {
            report["effect"] = self.script_eye(w, eye, t.key, now);
        }
        Ok(())
    }
    pub(in crate::content::world) fn script_eye(
        &mut self,
        w: &mut InteractiveWorld,
        eye: i32,
        key: Option<WorldOrder>,
        now: Duration,
    ) -> Value {
        w.play_script_eye(&mut self.vfs, &mut self.frames, eye, key, now)
    }
}

impl InteractiveWorld {
    pub(in crate::content::world::inventory) fn play_script_eye(
        &mut self,
        vfs: &mut Vfs,
        frames: &mut FrameCache,
        eye: i32,
        key: Option<WorldOrder>,
        now: Duration,
    ) -> Value {
        let visual = spell_fx::Definition::from_table(vfs, "rules/scripteyecandy.mes", eye)
            .and_then(|def| match def {
                Some(def) => self
                    .play_spell_effect(vfs, frames, &def, key, now, Cue::Forward)
                    .map(|(_, fx)| fx),
                None => Ok(Value::Null),
            });
        visual.unwrap_or_else(|e| json!({"error":e.to_string()}))
    }
}
