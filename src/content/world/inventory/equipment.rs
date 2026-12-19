use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WeaponResource {
    Gold,
    Arrows,
    Bullets,
    Charges,
    Fuel,
    Mana,
}

impl ItemCallbacks {
    pub(super) fn survivor<'a>(&self, item: &'a Item) -> Option<&'a Item> {
        (!self.destroyed.contains(&item.id)).then_some(item)
    }

    // Finish each leg independently, after all fallible work. Consumed
    // objects retain their identity but neither a grid cell nor a wield effect.
    fn place_equipment(
        &self,
        inventory: &mut Session,
        item: Item,
        place: Place,
        cell: Option<usize>,
    ) -> Option<OriginalId> {
        let id = item.id;
        inventory.wielded.remove(&id);
        if self.destroyed.contains(&id) {
            inventory.state.put(item, Place::Consumed, None);
            None
        } else {
            inventory.state.put(item, place, cell);
            Some(id)
        }
    }

    pub(super) fn return_equipment(
        &self,
        inventory: &mut Session,
        item: Item,
        owner: Owner,
        cell: usize,
    ) -> Option<(String, usize)> {
        self.place_equipment(inventory, item, Place::Owned(owner), Some(cell))
            .map(|id| (id.key(), cell))
    }

    pub(super) fn equip(
        &self,
        inventory: &mut Session,
        item: Item,
        worn: Place,
        wield: Option<script::WieldEffect>,
    ) -> Option<OriginalId> {
        let id = self.place_equipment(inventory, item, worn, None)?;
        if let Some(program) = wield {
            inventory.wielded.insert(id, program);
        }
        Some(id)
    }

    pub(super) fn report_consumed(&self, result: &mut Value) {
        if !self.destroyed.is_empty() {
            result["consumed"] =
                json!(self.destroyed.iter().map(|id| id.key()).collect::<Vec<_>>());
        }
    }
}

impl Session {
    pub(super) fn original_character(
        vfs: &mut Vfs,
        prototype: u32,
    ) -> Result<Character, Box<dyn std::error::Error>> {
        let mut character = Character::default();
        // CE supplies a generic PC when this prototype is absent.
        let pc = crate::prototype::SerializedPrototypeId(prototype);
        if !vfs
            .paths_with_prefix(&format!("proto/{prototype:06} - "))
            .is_empty()
            || prototype != 16086
        {
            let (source, bytes) = super::super::super::sector::read_static_prototype(vfs, pc)?;
            let defaults = objects::prototype_defaults(&bytes, pc, 15)
                .map_err(|error| format!("{source}: {error}"))?;
            if let Some(stats) = defaults.character {
                for (base, value) in character.base.iter_mut().zip(*stats) {
                    if let Some(value) = value {
                        *base = value;
                    }
                }
            }
            character.spell_flags = defaults.appearance.spell_flags.unwrap_or_default();
            character.tech_skills = defaults.tech_skills;
            character.colleges = defaults.colleges;
            character.mastery = defaults.mastery;
            character.fatigue_damage = defaults.fatigue_damage;
            character.critter_flags = defaults.appearance.critter_flags.unwrap_or_default();
            character.critter_flags2 = defaults.appearance.critter_flags2.unwrap_or_default();
            character.critical_body = defaults.critical_body;
            character.name = defaults.player_name;
            character.background_text = defaults.background_text;
            character.portrait = defaults.portrait;
            character.basic_skills = defaults.basic_skills;
            character.degrees = defaults.degrees;
            character.health_damage = defaults.npc_damage[0];
            character.background = defaults.background.unwrap_or_default();
            character.sound_effect = defaults.appearance.sound_effect;
            character.caught_thief_script = defaults
                .appearance
                .theft_events
                .map(|events| events[1])
                .filter(|(script, _)| *script > 0);
            character.original_palette = defaults.original_art.map_or(0, |art| (art >> 4) & 3);
            character.base_ac = defaults.armor_class.unwrap_or_default();
            character.hp = defaults.hp;
            character.fatigue = defaults.fatigue;
            character.base_resistance = defaults
                .resistance
                .unwrap_or_default()
                .map(Option::unwrap_or_default);
        }
        Ok(character)
    }

    pub(super) fn equipped(
        &self,
        slot: EquipmentSlot,
    ) -> Option<&super::super::super::inventory::Change> {
        self.equipment_change(None, slot)
    }

    pub(super) fn equipment_change(
        &self,
        actor: Option<OriginalId>,
        slot: EquipmentSlot,
    ) -> Option<&crate::content::inventory::Change> {
        self.state.changes.values().find(|c| match c.place {
            Place::Equipped(s) => actor.is_none() && s == slot,
            Place::WornBy(_, id, s) => actor == Some(id) && s == slot,
            _ => false,
        })
    }

    pub(super) fn prepare_wield(
        &self,
        vfs: &mut Vfs,
        item: &Item,
    ) -> Result<Option<crate::content::script::WieldEffect>, String> {
        if item.stats.wield_scripts.iter().all(|(id, _)| *id == 0) {
            return Ok(None);
        }
        crate::content::script::WieldEffect::load(vfs, item.stats.wield_scripts).map(Some)
    }

    pub(super) fn apply_wielded(
        wielded: &BTreeMap<OriginalId, crate::content::script::WieldEffect>,
        state: &State,
        wearer: Option<OriginalId>,
        character: &Character,
        rules: &mut Rules,
    ) {
        use crate::content::script::{AppliedWield, WieldCondition};
        if wielded.is_empty() {
            return;
        }
        let mut slots = [None; EquipmentSlot::ALL.len()];
        for (id, program) in wielded {
            let Some(change) = state.changes.get(id) else {
                continue;
            };
            let slot = match change.place {
                Place::Equipped(slot) if wearer.is_none() => slot,
                Place::WornBy(_, who, slot) if wearer == Some(who) => slot,
                _ => continue,
            };
            slots[slot as usize] = Some((program, &change.item.stats));
        }
        let rewield = [character.base[22], character.base[23]];
        let base_len = rules.worn.len();
        for (slot, entry) in slots.iter().enumerate() {
            let Some((program, _)) = entry else { continue };
            if program.applied.get().is_some_and(|s| s.rewield == rewield) {
                continue;
            }
            // CE item_rewield removes and reapplies one slot at a time, in
            // inventory-location order. Other items keep their applied copies.
            rules.worn.truncate(base_len);
            for (other, entry) in slots.iter().enumerate() {
                if other != slot
                    && let Some((script, item)) = entry
                {
                    script.extend_worn(item, rules);
                }
            }
            let branch = program.condition.as_ref().map(|test| match *test {
                WieldCondition::AttributeAtMost(attribute, maximum) => {
                    character
                        .statistics(rules, None, 0, [0; 5], false)
                        .attributes[attribute]
                        <= maximum
                }
                WieldCondition::RaceEquals(race) => character.race() == race,
                WieldCondition::GlobalFlag { value, .. } => value,
            });
            program.applied.set(Some(AppliedWield {
                aptitude: character.aptitude(rules),
                branch,
                rewield,
            }));
        }
        rules.worn.truncate(base_len);
        for (program, item) in slots.into_iter().flatten() {
            program.extend_worn(item, rules);
        }
    }

    pub(super) fn refresh_worn(&mut self) {
        self.rules.worn = self
            .state
            .changes
            .values()
            .filter(|c| matches!(c.place, Place::Equipped(_)))
            .flat_map(|c| {
                c.item
                    .stats
                    .spells
                    .iter()
                    .map(|s| s.unwrap_or(10000))
                    .take_while(|&s| s != 10000)
            })
            .filter_map(|s| self.rules.progression.worn_spells.get(&(s & 255)))
            .flatten()
            .cloned()
            .collect();
        Self::apply_wielded(
            &self.wielded,
            &self.state,
            None,
            &self.character,
            &mut self.rules,
        );
        if self
            .state
            .changes
            .values()
            .any(|change| change.item.carry.is_some())
        {
            let needs_stat = self.state.changes.values().any(|c| {
                c.item.carry.is_some()
                    && c.item.insert_stat.is_none()
                    && matches!(c.place, Place::Owned(Owner::Player) | Place::Equipped(_))
            });
            let values = needs_stat.then(|| self.statistics().script_values());
            for change in self.state.changes.values_mut() {
                let Some(effect) = &change.item.carry else {
                    continue;
                };
                if matches!(
                    change.place,
                    Place::Owned(Owner::Player) | Place::Equipped(_)
                ) {
                    let stat = *change.item.insert_stat.get_or_insert_with(|| {
                        values.as_ref().and_then(|s| s[effect.stat]).unwrap_or(0) as u8
                    });
                    self.rules.worn.extend(std::iter::repeat_n(
                        effect.adjustment.clone(),
                        usize::from(stat / effect.divisor),
                    ));
                } else if !matches!(
                    change.place,
                    Place::Owned(Owner::OriginalObject(..)) | Place::WornBy(..)
                ) {
                    change.item.insert_stat = None;
                }
            }
        }
    }

    pub(super) fn aptitude(&self) -> i32 {
        self.character.aptitude(&self.rules)
    }

    pub(super) fn weight(&self) -> i64 {
        self.state
            .changes
            .values()
            .filter(|entry| {
                matches!(
                    entry.place,
                    Place::Owned(Owner::Player) | Place::Equipped(_)
                )
            })
            .fold(0i64, |sum, entry| {
                sum.saturating_add(entry.item.weight(self.aptitude()))
            })
    }

    pub(in crate::content::world) fn statistics(&self) -> CharacterStatistics {
        self.equipment_statistics(&self.character, &self.rules, None, self.weight())
    }

    pub(super) fn equipment_statistics(
        &self,
        character: &Character,
        rules: &Rules,
        wearer: Option<OriginalId>,
        weight: i64,
    ) -> CharacterStatistics {
        let mut armor = 0;
        let mut resistance = [0; 5];
        let mut incomplete = false;
        let mut hidden_armor = 0;
        let mut hidden_resistance = [0; 5];
        let aptitude = character.aptitude(rules);
        for change in self
            .state
            .changes
            .values()
            .filter(|change| match change.place {
                Place::Equipped(_) => wearer.is_none(),
                Place::WornBy(_, id, _) => {
                    wearer == Some(id) && character.spell_flags & 0x2003c == 0
                }
                _ => false,
            })
        {
            let item = &change.item;
            let stats = &item.stats;
            incomplete |= stats
                .spells
                .iter()
                .map(|s| s.unwrap_or(10000))
                .take_while(|&s| s != 10000)
                .any(|s| !self.rules.progression.worn_spells.contains_key(&(s & 255)))
                || item.flags & 0x1e08 != 0;
            if item.category != 7 {
                continue;
            }
            let magic_armor = stats.adjust_magic(stats.magic_armor_class, aptitude);
            armor += i64::from(stats.armor_class.unwrap_or_default()) + magic_armor;
            let unidentified = !item.identified();
            if unidentified {
                hidden_armor += magic_armor;
            }
            let magic = stats.magic_resistance.unwrap_or_default();
            for (index, (total, base)) in resistance
                .iter_mut()
                .zip(stats.resistance.unwrap_or_default())
                .enumerate()
            {
                let magic = stats.adjust_magic(magic[index], aptitude);
                *total += i64::from(base.unwrap_or_default()) + magic;
                if unidentified {
                    hidden_resistance[index] += magic;
                }
            }
        }
        let mut stats = character.statistics(rules, Some(weight), armor, resistance, incomplete);
        let appraised;
        let identified = if hidden_armor == 0 && hidden_resistance == [0; 5] {
            &stats
        } else {
            appraised = character.statistics(
                rules,
                stats.weight,
                armor - hidden_armor,
                std::array::from_fn(|i| resistance[i] - hidden_resistance[i]),
                incomplete,
            );
            &appraised
        };
        // CE item_total_defence uses only appraised armor and resistance.
        let defense = 2
            * ((24 * identified.armor_class
                + identified
                    .resistance
                    .into_iter()
                    .zip([25, 15, 10, 16, 15])
                    .map(|(value, weight)| value * weight)
                    .sum::<i32>())
                / 111);
        let (ac, resistances) = (identified.armor_class, identified.resistance);
        stats.appraised_ac = ac;
        stats.appraised_resistance = resistances;
        stats.defense = defense;
        stats
    }

    pub(super) fn check_equipment(&self, item: &Item, slot: EquipmentSlot) -> Result<(), String> {
        self.check_wearer(item, slot, &self.character, None)
    }

    pub(super) fn check_wearer(
        &self,
        item: &Item,
        slot: EquipmentSlot,
        character: &Character,
        actor: Option<OriginalId>,
    ) -> Result<(), String> {
        if item.broken() {
            return Err("Item is broken".into());
        }
        let equipped = |s| self.equipment_change(actor, s);
        check_move(item, &self.state)?;
        check_removal(item)?;
        let stats = &item.stats;
        let flags = stats.equipment_flags.unwrap_or_default();
        if !slot.accepts(item.category, item.inventory_art, flags) {
            return Err(format!(
                "Item is incompatible with the {} slot",
                slot.name()
            ));
        }
        if character.background == 69 && stats.complexity.is_some_and(|value| value > 0) {
            return Err("Magick allergy prevents equipping magickal items".into());
        }
        let art = item
            .effective
            .current_art
            .value()
            .ok_or("Unresolved equipment ART")?;
        if art >> 28 == 6 && art & 0x400 != 0 {
            return Err("Broken items cannot be equipped".into());
        }
        if slot == EquipmentSlot::Armor {
            if character.armor_size().is_none_or(|size| flags & size == 0) {
                return Err("Body armor does not fit this character's race".into());
            }
            let gender = character.gender();
            if (flags & 8 != 0 && gender != 1) || (flags & 8 == 0 && flags & 16 != 0 && gender != 0)
            {
                return Err("Body armor does not fit this character's gender".into());
            }
        }
        let two_handed = |flags: u32| flags & 0xc == 0xc;
        if matches!(slot, EquipmentSlot::Weapon | EquipmentSlot::Shield)
            && (character.critter_flags & 0x200 != 0
                || slot == EquipmentSlot::Weapon
                    && two_handed(flags)
                    && character.critter_flags & 0x100 != 0)
        {
            return Err("Crippled arms prevent equipping this item".into());
        }
        if (slot == EquipmentSlot::Weapon
            && two_handed(flags)
            && equipped(EquipmentSlot::Shield).is_some())
            || (slot == EquipmentSlot::Shield
                && equipped(EquipmentSlot::Weapon)
                    .and_then(|change| change.item.stats.equipment_flags)
                    .is_some_and(two_handed))
        {
            return Err("A fixed two-handed weapon requires both hands".into());
        }
        Ok(())
    }

    pub(super) fn load_rules(
        &mut self,
        vfs: &mut Vfs,
        backgrounds: &crate::content::LoadedMes,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let effects = load_mes(vfs, "rules/effect.mes")?;
        let block = self
            .character
            .background
            .checked_mul(10)
            .ok_or("Invalid background index")?;
        let background_value = |offset| {
            backgrounds
                .mes
                .get(block.checked_add(offset)?)?
                .trim()
                .parse::<i32>()
                .ok()
        };
        let effect = |id| {
            effects.mes.get(id).and_then(|value| {
                super::super::super::character::Adjustments::parse(value)
                    .map_err(|error| eprintln!("Character effect {id}: {error}"))
                    .ok()
            })
        };
        let mut terrain_flags: [Vec<(bool, bool)>; 4] = Default::default();
        if matches!(self.character.background, 65 | 67) {
            for (id, value) in load_mes(vfs, "art/tile/tilename.mes")?.mes.entries() {
                if (0..400).contains(&id) {
                    let flags = value
                        .split_once('/')
                        .and_then(|(_, tail)| tail.split_ascii_whitespace().next())
                        .unwrap_or("");
                    terrain_flags[id as usize / 100]
                        .push((flags.contains('n'), flags.contains('s')));
                }
            }
        }
        self.rules = Rules {
            tempo: 0,
            temporary_critter: 0,
            temporary: Vec::new(),
            progression: crate::content::character::progression::ProgressionRules::load(vfs)?,
            terrain_flags,
            worn: Vec::new(),
            awards: Vec::new(),
            race: self.character.race_effect().and_then(effect),
            gender: (self.character.gender() == 0)
                .then(|| effect(330))
                .flatten(),
            background: (block != 0)
                .then(|| background_value(1).and_then(effect))
                .flatten(),
            encumbrance: effect(158),
        };
        Ok(())
    }

    pub(super) fn body_art(&self, armor: Option<&Item>) -> Result<u32, String> {
        let fragment = armor
            .map(|item| item.stats.use_art.ok_or("Unresolved armor use ART"))
            .transpose()?;
        self.character.body_art(fragment).map_err(str::to_owned)
    }

    pub(super) fn create_starting_item(
        &mut self,
        vfs: &mut Vfs,
        frames: &mut FrameCache,
        prototype: u32,
        category: u32,
    ) -> Result<Item, String> {
        let item =
            Self::prototype_item(vfs, frames, self.state.generated_id(), prototype, category)?;
        self.state.next_generated += 1;
        Ok(item)
    }

    pub(super) fn prototype_item(
        vfs: &mut Vfs,
        frames: &mut FrameCache,
        id: OriginalId,
        prototype: u32,
        category: u32,
    ) -> Result<Item, String> {
        let item = Self::load_item_prototype(
            vfs,
            frames,
            id,
            crate::prototype::SerializedPrototypeId(prototype),
        )?;
        if item.category != category {
            return Err(format!(
                "Prototype {prototype} has category {}, expected {category}",
                item.category
            ));
        }
        Ok(item)
    }

    pub(super) fn load_item_prototype(
        vfs: &mut Vfs,
        frames: &mut FrameCache,
        id: OriginalId,
        prototype: crate::prototype::SerializedPrototypeId,
    ) -> Result<Item, String> {
        let (source, bytes) = super::super::super::sector::read_static_prototype(vfs, prototype)
            .map_err(|error| error.to_string())?;
        let category = crate::prototype::decode_header(&bytes)
            .map_err(|e| format!("{source}: {e}"))?
            .object_type;
        if !(5..=14).contains(&category) {
            return Err(format!(
                "{source}: expected a portable item prototype, found category {category}"
            ));
        }
        let defaults = objects::prototype_defaults(&bytes, prototype, category)
            .map_err(|error| format!("{source}: {error}"))?;
        let object = objects::Instance {
            id,
            prototype,
            category,
            bitmap: [0; 5],
            fields: Vec::new(),
        };
        let proto = mobile::population::Prototype { source, defaults };
        let inventory_art = proto.defaults.inventory_art;
        let mut item = Item {
            opens_document: false,
            carry: None,
            insert_stat: None,
            id,
            category,
            description: proto.defaults.description,
            prototype: prototype.0,
            instance_source: proto.source.clone(),
            prototype_source: proto.source.clone(),
            origin_map: String::new(),
            original: Place::Owned(Owner::Player),
            authored_slot: None,
            key_order: None,
            inventory_art,
            footprint: Footprint::load(vfs, frames, inventory_art),
            effective: Effective::new(&object, Some(&proto)),
            flags: proto
                .defaults
                .subtype_flags
                .ok_or("Unresolved starting item flags")?,
            scripted: proto.defaults.inventory_scripts,
            stats: proto.defaults.item.map(|stats| *stats).unwrap_or_default(),
            generated: true,
        };
        item.resolve_scripts(vfs);
        Ok(item)
    }
}

impl SectorCache {
    pub(in crate::content::world) fn terrain_flags_at(&self, tile: Tile) -> Option<(bool, bool)> {
        let encoded = self
            .entries
            .get(&tile_sector_id(tile))?
            .0
            .sound_surfaces
            .as_ref()?[((tile.1 & 63) * 64 + (tile.0 & 63)) as usize];
        self.inventory.rules.terrain_flags[usize::from(encoded / 64)]
            .get(usize::from(encoded % 64))
            .copied()
    }

    pub(in crate::content::world) fn player_body_anchor(
        &self,
        tile: Tile,
        anchor: (i32, i32),
    ) -> (i32, i32) {
        let wading = self.player_spell_flags() & 0x00200000 == 0
            && self
                .terrain_flags_at(tile)
                .is_some_and(|(_, sinkable)| sinkable);
        (anchor.0, anchor.1 + if wading { 15 } else { 0 })
    }
    pub(in crate::content::world) fn update_character_sector(&mut self) {
        let Some(player) = &self.player else { return };
        let aptitude = self
            .entries
            .get(&tile_sector_id(player.tile()))
            .map_or(0, |(sector, _)| sector.aptitude);
        let environment = (62..=68)
            .contains(&self.inventory.character.background)
            .then(|| {
                let tile = player.tile();
                let (natural, sinkable) = self.terrain_flags_at(tile)?;
                let outdoors = self.outdoor_at(tile)?;
                let dark = if self.inventory.character.background == 68 {
                    let (ambient, reference) = self.ambient?;
                    let point = project_world_tile(tile, reference)?;
                    let rgb = lighting::point(
                        self.light_emitters(),
                        point,
                        if outdoors {
                            ambient.outdoor
                        } else {
                            ambient.indoor
                        },
                    );
                    crate::shadow::grayscale(rgb) < 128
                } else {
                    false
                };
                Some(crate::content::character::Environment {
                    daylight: (6..18).contains(&self.hour),
                    outdoors,
                    natural,
                    sinkable,
                    dark,
                })
            })
            .flatten();
        if self.inventory.character.sector_aptitude != aptitude
            || self.inventory.character.environment != environment
        {
            self.inventory.character.environment = environment;
            self.inventory.character.sector_aptitude = aptitude;
            self.inventory.revision += 1;
            self.update_character_movement();
        }
    }

    // Stat queries have no script context. Supply the live input before
    // applying new slots, leaving existing AppliedWield snapshots intact.
    pub(super) fn bind_wield_flags(&mut self) {
        for program in self.inventory.wielded.values_mut() {
            if let Some(script::WieldCondition::GlobalFlag { index, value }) =
                &mut program.condition
            {
                *value = self.scripts.global_flag(*index);
            }
        }
    }

    pub(in crate::content::world) fn update_character_movement(&mut self) {
        self.bind_wield_flags();
        self.inventory.refresh_worn();
        if let Some(player) = &mut self.player {
            let statistics = self.inventory.statistics();
            player.speed = statistics.speed.unwrap_or(statistics.attributes[1]);
            player.can_run = statistics
                .encumbrance
                .is_none_or(|tier| (tier as u8) < Encumbrance::Significant as u8);
        }
    }

    pub(in crate::content::world) fn initialize_character(
        &mut self,
        vfs: &mut Vfs,
        frames: &mut FrameCache,
        start: Tile,
        build: Option<&CreationBuild>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let inventory = &mut self.inventory;
        inventory.character = match build {
            Some(build) => build.character.clone(),
            None => Session::original_character(vfs, 16086)?,
        };
        let backgrounds = load_mes(vfs, "rules/backgrnd.mes")?;
        inventory.character.validate_progression()?;
        inventory.load_rules(vfs, &backgrounds)?;
        let block = inventory.character.background * 10;
        let background_value = |offset| {
            backgrounds
                .mes
                .get(block + offset)?
                .trim()
                .parse::<i32>()
                .ok()
        };
        let gold = background_value(3)
            .and_then(|value| u32::try_from(value).ok())
            .ok_or("Missing or invalid background gold in rules/backgrnd.mes")?;
        if gold > 0 {
            let mut item = inventory.create_starting_item(vfs, frames, 9076, 8)?;
            item.stats.quantity = Some(gold);
            inventory.state.relocate(
                item,
                Place::Owned(Owner::Player),
                Some((&Grid::default(), None)),
            )?;
        }
        let mut gifts = backgrounds
            .mes
            .get(block + 4)
            .unwrap_or_default()
            .split_whitespace()
            .map(|s| s.parse::<u32>())
            .collect::<Result<Vec<_>, _>>()?;
        if inventory.character.tech_skills[2] & 63 != 0 {
            gifts.push(15178);
        }
        if inventory.character.basic_skills[10] & 63 != 0 {
            gifts.push(15179);
        }
        let mut layout = Layout::default();
        for change in inventory.state.changes.values() {
            if let Some(slot) = change.slot {
                layout
                    .grid
                    .items
                    .insert(change.item.id, (slot, change.item.footprint.cells));
            }
        }
        for base in gifts {
            let id = base.checked_add(20).ok_or("Starting prototype overflow")?;
            let (_, bytes) = crate::content::sector::read_static_prototype(
                vfs,
                crate::prototype::SerializedPrototypeId(id),
            )?;
            let kind = crate::prototype::decode_header(&bytes)?.object_type;
            let mut item = inventory.create_starting_item(vfs, frames, id, kind)?;
            item.identify();
            layout.insert(&mut inventory.state, vfs, &Owner::Player, item, None)?;
        }
        // An authored background can supply body armor instead of the default outfit.
        // Keep an incompatible gift in the pack, just as the merchant screen does.
        if let Some(gift) = inventory
            .state
            .changes
            .values()
            .find(|c| {
                EquipmentSlot::Armor.accepts(
                    c.item.category,
                    c.item.inventory_art,
                    c.item.stats.equipment_flags.unwrap_or(0),
                )
            })
            .map(|c| c.item.clone())
        {
            let fits = !gift.scripted
                && inventory
                    .check_equipment(&gift, EquipmentSlot::Armor)
                    .is_ok();
            let art = inventory.body_art(fits.then_some(&gift))?;
            let appearance = Appearance::load(vfs, frames, art)?;
            if fits {
                if let Some(effect) = inventory.prepare_wield(vfs, &gift)? {
                    inventory.wielded.insert(gift.id, effect);
                }
                inventory
                    .state
                    .put(gift, Place::Equipped(EquipmentSlot::Armor), None);
            }
            self.player = Some(Player::new(Arc::new(appearance), start));
            self.update_character_movement();
            return Ok(());
        }
        let size = inventory
            .character
            .armor_size()
            .ok_or("Unsupported starting armor size")?;
        // item_generate_inventory uses the stock description IDs. Serialized IDs include the +20 offset.
        let (description, jacket) = match (inventory.character.gender(), size) {
            (0, 1) => (8134, 8118),
            (0, 2) => (8133, 8110),
            (0, 4) => (8135, 8126),
            (1, 1) => (8065, 8118),
            (1, 2) => (8049, 8110),
            (1, 4) => (8069, 8126),
            _ => return Err("Unsupported starting character gender or armor size".into()),
        };
        let prepare =
            |inventory: &mut Session, vfs: &mut Vfs, frames: &mut FrameCache, description: u32| {
                let item = inventory.create_starting_item(vfs, frames, description + 20, 7)?;
                check_item(&item, &inventory.state)?;
                inventory.check_equipment(&item, EquipmentSlot::Armor)?;
                let art = inventory.body_art(Some(&item))?;
                let appearance =
                    Appearance::load(vfs, frames, art).map_err(|error| error.to_string())?;
                let wield = inventory.prepare_wield(vfs, &item)?;
                Ok::<_, String>((item, appearance, wield))
            };
        let (item, appearance, wield) =
            prepare(inventory, vfs, frames, description).or_else(|first| {
                prepare(inventory, vfs, frames, jacket).map_err(|second| {
                    format!("Starting outfit unavailable ({first}); fallback jacket: {second}")
                })
            })?;
        if let Some(effect) = wield {
            inventory.wielded.insert(item.id, effect);
        }
        inventory
            .state
            .put(item, Place::Equipped(EquipmentSlot::Armor), None);
        self.player = Some(Player::new(Arc::new(appearance), start));
        self.update_character_movement();
        Ok(())
    }
}

impl InteractiveWorld {
    pub(in crate::content::world) fn tile_worn_names(
        &self,
        vfs: &mut Vfs,
        triggerer: crate::content::script::Actor,
    ) -> Result<BTreeSet<u32>, String> {
        use crate::content::script::Actor;
        match triggerer {
            Actor::Player => Ok(self
                .cache
                .inventory
                .state
                .changes
                .values()
                .filter(|c| matches!(c.place, Place::Equipped(_)))
                .map(|c| c.item.stats.name)
                .collect()),
            Actor::Npc(id, _) => Ok(self
                .script_inventory(vfs, &id.key(), None)?
                .worn
                .into_iter()
                .filter_map(|(side, name)| (side == 1).then_some(name))
                .collect()),
            _ => Ok(BTreeSet::new()),
        }
    }

    pub(super) fn present_wield(&mut self, vfs: &mut Vfs, id: OriginalId) {
        let inventory = &self.cache.inventory;
        if let Some(eye) = inventory.wielded.get(&id).and_then(|p| p.identified_visual)
            && let Some(change) = inventory.state.changes.get(&id)
            && change.item.identified()
        {
            let key = match change.place {
                Place::Equipped(_) => None,
                Place::WornBy(_, actor, _) => {
                    let Some(key) = self.actor_order(actor) else {
                        return;
                    };
                    Some(key)
                }
                _ => return,
            };
            self.play_script_eye(
                vfs,
                &mut FrameCache::default(),
                eye,
                key,
                self.cache.effect_time,
            );
        }
    }

    pub(super) fn capture_npc_wield(&self, item: OriginalId) -> Option<CharacterStatistics> {
        let inventory = &self.cache.inventory;
        if inventory
            .wielded
            .get(&item)
            .is_some_and(|p| p.applied.get().is_none())
            && let Place::WornBy(_, actor, _) = inventory.state.changes[&item].place
            && let Some(crate::content::world::abilities::Aim::Object(key)) =
                InventoryReader::subject_aim(self, &casting::Subject::Mobile(actor))
            && let Some((resident, _)) = self.cache.npc(key)
            && let Some(proto) = &resident.prototype
        {
            return Some(
                inventory
                    .npc_vitals(actor, &proto.defaults, &resident.instance())
                    .1,
            );
        }
        None
    }

    pub fn player_appearance(&self) -> Option<u32> {
        self.cache
            .player
            .as_ref()
            .map(|player| player.appearance.art)
    }

    pub fn character_statistics(&self) -> CharacterStatistics {
        self.cache.inventory.statistics()
    }

    pub fn inventory_counters(&self) -> [u64; 5] {
        let mut counts = [0; 5];
        for change in self
            .cache
            .inventory
            .state
            .changes
            .values()
            .filter(|change| change.place == Place::Owned(Owner::Player))
        {
            let item = &change.item;
            let counter = match (item.category, item.stats.ammo_type) {
                (8, _) => Some(0),
                (6, Some(kind @ 0..=3)) => Some(kind as usize + 1),
                _ => None,
            };
            if let Some(index) = counter {
                counts[index] += u64::from(item.stats.quantity.unwrap_or_default());
            }
        }
        counts
    }

    /// CE intgame_counters_refresh reads the weapon's ammo type first, then its
    /// current personal mana store. Item-spell charges belong to the item-use panel.
    pub fn weapon_counter(&self) -> (WeaponResource, u64) {
        let inventory = &self.cache.inventory;
        if let Some(wielded) = inventory.equipped(EquipmentSlot::Weapon) {
            let item = &wielded.item;
            if item.category == 5
                && let Some(kind @ 0..=3) = item.stats.ammo_type
            {
                let resources = [
                    WeaponResource::Arrows,
                    WeaponResource::Bullets,
                    WeaponResource::Charges,
                    WeaponResource::Fuel,
                ];
                return (
                    resources[kind as usize],
                    self.inventory_counters()[1 + kind as usize],
                );
            }
            let mana = inventory.available_mana(item);
            if mana > 0 {
                return (WeaponResource::Mana, mana as u64);
            }
        }
        (WeaponResource::Gold, self.inventory_counters()[0])
    }

    pub fn change_equipment(
        &mut self,
        vfs: &mut Vfs,
        slot: EquipmentSlot,
        incoming: Option<&str>,
        requested: Option<usize>,
    ) -> Result<Value, String> {
        if self.unconscious() {
            return Err("Player is incapacitated".into());
        }
        let player = self.cache.player.as_ref().ok_or("Player is unavailable")?;
        let inventory = &self.cache.inventory;
        if incoming.is_some() && self.cache.player_spell_flags() & 0x2003c != 0 {
            return Err("Cannot equip an item while transformed".into());
        }
        let worn = inventory.equipped(slot).map(|change| change.item.clone());
        let mut incoming = incoming
            .map(|key| {
                let id = parse_id(key)?;
                let item = &inventory
                    .state
                    .changes
                    .get(&id)
                    .filter(|change| change.place == Place::Owned(Owner::Player))
                    .ok_or("Equipment must come from the player inventory")?
                    .item;
                inventory.check_equipment(item, slot)?;
                Ok::<_, String>(item.clone())
            })
            .transpose()?;
        if let Some(item) = &incoming
            && (slot == EquipmentSlot::Weapon
                || slot == EquipmentSlot::Shield && item.category == 7)
        {
            // Check the attack ART just as CE sub_464D20 does, without changing the
            // current animation or activating a combat stance.
            let weapon_code = |item: &Item| {
                let fragment = item.stats.use_art.ok_or("Missing weapon ART fragment")?;
                Ok::<_, String>(((fragment >> 6) & 15) as usize)
            };
            let weapon = if slot == EquipmentSlot::Weapon {
                weapon_code(item)?
            } else {
                inventory
                    .equipped(EquipmentSlot::Weapon)
                    .map(|change| weapon_code(&change.item))
                    .transpose()?
                    .unwrap_or(1)
            };
            let shield = slot == EquipmentSlot::Shield
                || inventory
                    .equipped(EquipmentSlot::Shield)
                    .is_some_and(|change| change.item.category == 7);
            let weapon = if weapon == 7 && shield { 3 } else { weapon };
            let code = *b"ABCDEFGHIJKXYNZ"
                .get(weapon)
                .ok_or("Unsupported weapon ART subtype")?;
            let pose = mobile::Pose::decode(player.appearance.art, None)?;
            let stem = pose
                .path
                .strip_suffix("xaa.art")
                .ok_or("Invalid player standing ART")?;
            let path = format!(
                "{stem}{}{}u.art",
                if shield { 's' } else { 'x' },
                char::from(code.to_ascii_lowercase())
            );
            if vfs
                .resolve(&path)
                .map_err(|error| error.to_string())?
                .winner()
                .is_none()
            {
                return Err(format!(
                    "This body has no compatible weapon or shield ART ({path})"
                ));
            }
        }
        if worn.is_none() && incoming.is_none() {
            return Err("Equipment slot is empty".into());
        }
        let backpack = Place::Owned(Owner::Player);
        let mut displaced = if let Some(item) = worn {
            // CE item_wield_set and sub_464C80 require a cell before
            // InsertItem can request destruction of the returning item.
            check_removal(&item)?;
            let mut records = self.records(vfs);
            let layout = records.layout(&inventory.state, &Owner::Player, None)?;
            let ignore = incoming.as_ref().map_or(item.id, |item| item.id);
            let cell = layout
                .grid
                .fit(
                    ignore,
                    item.footprint.cells,
                    Owner::Player.rows(),
                    requested,
                )
                .ok_or("No room for the displaced equipment in the player inventory")?;
            Some((item, cell))
        } else {
            None
        };
        use crate::content::script::Event::{InsertItem, RemoveItem};
        let mut callbacks = ItemCallbacks::default();
        if let Some(item) = &mut incoming {
            self.stage_inventory_event(vfs, &mut callbacks, item, &backpack, RemoveItem)?;
        }
        if let Some((old, _)) = &mut displaced {
            self.stage_inventory_event(vfs, &mut callbacks, old, &backpack, RemoveItem)?;
            self.stage_inventory_event(vfs, &mut callbacks, old, &backpack, InsertItem)?;
        }
        if let Some(item) = &mut incoming {
            self.stage_inventory_event(vfs, &mut callbacks, item, &backpack, InsertItem)?;
        }
        let surviving = incoming.as_ref().and_then(|item| callbacks.survivor(item));
        let appearance = if slot == EquipmentSlot::Armor {
            let art = inventory.body_art(surviving)?;
            if art != player.appearance.art {
                Some(Arc::new(
                    Appearance::load(vfs, &mut FrameCache::default(), art).map_err(|error| {
                        format!("Player cannot use body ART {art:#010x}: {error}")
                    })?,
                ))
            } else {
                None
            }
        } else {
            None
        };
        let program = surviving
            .map(|i| inventory.prepare_wield(vfs, i))
            .transpose()?
            .flatten();
        let sound = incoming
            .as_ref()
            .or(displaced.as_ref().map(|(item, _)| item))
            .map(|item| item.handling_sound(false, inventory.aptitude()));
        let before = (program.is_some()
            || displaced
                .as_ref()
                .is_some_and(|(item, _)| inventory.wielded.contains_key(&item.id)))
        .then(|| inventory.statistics());
        let inventory = &mut self.cache.inventory;
        let unequipped = displaced.and_then(|(old, cell)| {
            callbacks.return_equipment(inventory, old, Owner::Player, cell)
        });
        let equipped = incoming
            .and_then(|item| callbacks.equip(inventory, item, Place::Equipped(slot), program));
        let mut result =
            json!({"slot":slot,"equipped":equipped.map(|id| id.key()),"unequipped":unequipped});
        callbacks.report_consumed(&mut result);
        if let Some(appearance) = appearance {
            self.cache
                .player
                .as_mut()
                .expect("validated player")
                .appearance = appearance;
        }
        inventory.revision += 1;
        if callbacks.commit(&mut self.cache) {
            self.cache.activate(&self.cache.active.clone());
        }
        self.cache.update_character_movement();
        if let Some(before) = before {
            let inv = &mut self.cache.inventory;
            inv.preserve_effect_vitals(None, &before, &inv.statistics());
        }
        if let Some(id) = equipped {
            self.present_wield(vfs, id);
        }
        if let Some(id) = sound {
            self.queue_sound(super::super::SoundEvent::Inventory(id));
        }
        result["statistics"] = json!(self.character_statistics());
        Ok(result)
    }
}

impl InventoryReader {
    pub fn change_equipment(
        &mut self,
        world: &mut InteractiveWorld,
        slot: EquipmentSlot,
        incoming: Option<&str>,
        requested: Option<usize>,
    ) -> Result<Value, String> {
        world.change_equipment(&mut self.vfs, slot, incoming, requested)
    }

    pub fn transfer_quantity(
        &mut self,
        world: &mut InteractiveWorld,
        item: &str,
        owners: (&str, &str),
        slot: Option<usize>,
        quantity: u32,
    ) -> Result<Value, String> {
        world.transfer_quantity(&mut self.vfs, item, owners.0, owners.1, slot, quantity)
    }
}

impl InteractiveWorld {
    pub fn progression_report(&self) -> Value {
        use crate::content::character::progression::{DEGREE_INT, SPELL_LEVEL, recipe_id};
        let rules = self.progression_rules();
        let stats = self.character_statistics();
        let spells = rules.spells.iter().enumerate().map(|(id, spell)| {
            let college = id / 5;
            let rank = id % 5;
            json!({
                "id": id, "name": spell.name, "college": college, "rank": rank + 1,
                "learned": stats.colleges[college] as usize > rank,
                "required_level": SPELL_LEVEL[rank], "required_intelligence": 5,
                "required_willpower": spell.willpower.as_ref().ok(), "issue": spell.willpower.as_ref().err(),
                "remaining_dependencies": spell.program.as_ref().ok().map(|p| p.remaining_dependencies()),
                "point_cost": 1, "execution": spell.program.as_ref().map(|p|p.as_ref()).ok(), "program_error":spell.program.as_ref().err()
            })
        }).collect::<Vec<_>>();
        let mut degrees = Vec::new();
        for (index, discipline) in rules.disciplines.iter().enumerate() {
            for rank in 1..=7 {
                let id = recipe_id(index, rank).unwrap();
                let recipe = rules.recipes.get(&id.0);
                degrees.push(json!({
                    "discipline": discipline, "rank": rank, "degree": rules.degree_titles[rank as usize],
                    "name": recipe.and_then(|r| r.as_ref().ok()).map(|r| &r.title),
                    "issue": recipe.and_then(|r| r.as_ref().err()), "recipe_id": id.0,
                    "learned": stats.degrees[index] >= rank, "point_cost": 1,
                    "required_intelligence": DEGREE_INT[rank as usize]
                }));
            }
        }
        let wield_effects = self
            .cache
            .inventory
            .wielded
            .iter()
            .filter_map(|(id, program)| {
                let change = self.cache.inventory.state.changes.get(id)?;
                Some((id, program, &change.item.stats))
            })
            .flat_map(|(id, program, item)| {
                program
                    .active_modifiers(item)
                    .map(move |(modifier, count)| {
                        json!({"item": id.key(), "effect": modifier.id, "count": count,
                        "scripts": program.sources.each_ref().map(ToString::to_string)})
                    })
            })
            .collect::<Vec<_>>();
        json!({
            "statistics": stats, "skills": rules.skills, "colleges": rules.colleges,
            "reputations": self.reputation_entries().map(|(id, minute, description)| json!({ "id": id, "minute": minute, "description": description })).collect::<Vec<_>>(),
            "found_schematics": self.cache.inventory.character.found_schematics,
            "spells": spells, "degrees": degrees, "wield_effects": wield_effects, "sources": rules.sources
        })
    }

    pub fn progression_rules(&self) -> &crate::content::character::progression::ProgressionRules {
        &self.cache.inventory.rules.progression
    }

    pub fn invest(
        &mut self,
        purchase: crate::content::character::progression::Investment,
        undo: bool,
    ) -> Result<(), String> {
        let stats = self.character_statistics();
        let session = &mut self.cache.inventory;
        let history = if undo {
            Some(
                session
                    .purchases
                    .iter()
                    .rposition(|p| *p == purchase)
                    .ok_or("Only purchases made during this visit can be refunded")?,
            )
        } else {
            None
        };
        session
            .character
            .invest(purchase, &session.rules.progression, &stats, undo)?;
        if let Some(index) = history {
            session.purchases.remove(index);
        } else {
            session.purchases.push(purchase);
        }
        session.revision += 1;
        self.cache.update_character_movement();
        Ok(())
    }
    pub fn refundable(&self, purchase: crate::content::character::progression::Investment) -> bool {
        self.cache.inventory.purchases.contains(&purchase)
    }
    pub fn begin_advancement(&mut self) {
        self.cache.inventory.purchases.clear();
    }
}

#[cfg(test)]
mod destruction;
#[cfg(test)]
mod wearables;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires installed Classic weapons and ammunition"]
    fn installed_weapon_counter_tracks_stores_transfers_and_restart() {
        use crate::prototype::SerializedPrototypeId;
        use WeaponResource::*;
        let scene = |save: Option<&InteractiveWorld>| {
            super::super::super::npc::tests::scene_at("5011", Some((80, 102)), save)
        };
        let (mut w, mut r) = scene(None);
        let grant = |w: &mut InteractiveWorld, r: &mut InventoryReader, proto, qty| {
            w.grant_items(&mut r.vfs, SerializedPrototypeId(proto), qty)
                .unwrap()["items"][0]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let gold = w.inventory_counters()[0];
        assert_eq!(w.weapon_counter(), (Gold, gold));
        for (weapon, ammo, kind) in [
            (6117, 7058, Arrows),
            (6128, 7059, Bullets),
            (6174, 7060, Charges),
            (6061, 7061, Fuel),
        ] {
            let id = grant(&mut w, &mut r, weapon, 1);
            r.change_equipment(&mut w, EquipmentSlot::Weapon, Some(&id), None)
                .unwrap();
            let (active, initial) = w.weapon_counter();
            assert_eq!(active, kind);
            let stack = grant(&mut w, &mut r, ammo, 11);
            assert_eq!(w.weapon_counter(), (kind, initial + 11));
            r.transfer_quantity(&mut w, &stack, ("player", "ground"), None, 4)
                .unwrap();
            assert_eq!(w.weapon_counter(), (kind, initial + 7));
            r.drop_item(&mut w, &stack).unwrap();
            assert_eq!(w.weapon_counter(), (kind, 0));
            r.pickup(&mut w, &stack).unwrap();
            assert_eq!(w.weapon_counter(), (kind, initial + 7));
            r.change_equipment(&mut w, EquipmentSlot::Weapon, None, None)
                .unwrap();
            assert_eq!(w.weapon_counter(), (Gold, gold));
            r.drop_item(&mut w, &id).unwrap();
        }
        // Shocking Staff has an item-spell store of -1, with no personal mana.
        // Charmed Dagger has a magickal adjustment but no store of either kind.
        for (proto, expected, spell_store) in [
            (6130, (Gold, gold), -1),
            (6142, (Gold, gold), 0),
            (6183, (Mana, 80), 0),
            (6074, (Mana, 10), 0),
        ] {
            let id = grant(&mut w, &mut r, proto, 1);
            r.change_equipment(&mut w, EquipmentSlot::Weapon, Some(&id), None)
                .unwrap();
            assert_eq!(
                w.cache
                    .inventory
                    .equipped(EquipmentSlot::Weapon)
                    .unwrap()
                    .item
                    .stats
                    .spell_mana_store,
                spell_store
            );
            assert_eq!(w.weapon_counter(), expected);
        }
        let revision = w.inventory_revision();
        let pay = |w: &mut InteractiveWorld, cost| {
            w.cache
                .inventory
                .charge_spell_stores(None, cost, cost, 20, 1, true)
                .unwrap()
        };
        assert_eq!(pay(&mut w, 3), (0, 3));
        assert!(w.inventory_revision() > revision);
        assert_eq!(w.weapon_counter(), (Mana, 7));
        let (mut restored, mut r) = scene(Some(&w));
        assert_eq!(restored.weapon_counter(), (Mana, 7));
        let dagger = restored
            .cache
            .inventory
            .equipped(EquipmentSlot::Weapon)
            .unwrap()
            .item
            .id
            .key();
        r.change_equipment(&mut restored, EquipmentSlot::Weapon, None, None)
            .unwrap();
        r.drop_item(&mut restored, &dagger).unwrap();
        assert_eq!(restored.weapon_counter(), (Gold, gold));
        r.pickup(&mut restored, &dagger).unwrap();
        r.change_equipment(&mut restored, EquipmentSlot::Weapon, Some(&dagger), None)
            .unwrap();
        assert_eq!(restored.weapon_counter(), (Mana, 7));
        assert_eq!(pay(&mut restored, 7), (0, 7));
        assert_eq!(restored.weapon_counter(), (Gold, gold));
        restored.update_ability_time(481);
        assert_eq!(restored.weapon_counter(), (Mana, 8));
    }

    #[test]
    #[ignore = "requires installed Dread Armour variants and reversible wield scripts"]
    fn installed_dread_armour_fit_and_reaction_survive_reload() {
        use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};
        for (race, fits, rejects) in [(0, 8068, 8084), (1, 8084, 8068)] {
            let scene = |save: Option<&InteractiveWorld>| {
                super::super::super::npc::tests::scene_at("5011", Some((80, 102)), save)
            };
            let (mut w, mut reader) = scene(None);
            w.cache.inventory.character.base[27] = race;
            let mut grant = |proto| {
                w.player_command(
                    &mut reader.vfs,
                    PlayerCommand::AddItem(SerializedPrototypeId(proto), 1),
                )
                .unwrap()["items"][0]
                    .as_str()
                    .unwrap()
                    .to_owned()
            };
            let armor = grant(fits);
            let wrong = grant(rejects);
            let before = w.character_statistics().reaction_adjustment;
            assert!(
                reader
                    .change_equipment(&mut w, EquipmentSlot::Armor, Some(&wrong), None)
                    .unwrap_err()
                    .contains("fit")
            );
            reader
                .change_equipment(&mut w, EquipmentSlot::Armor, Some(&armor), None)
                .unwrap();
            assert_eq!(w.character_statistics().reaction_adjustment, before - 10);
            let (mut restored, mut reader) = scene(Some(&w));
            assert_eq!(
                restored
                    .cache
                    .inventory
                    .equipped(EquipmentSlot::Armor)
                    .unwrap()
                    .item
                    .id
                    .key(),
                armor
            );
            assert_eq!(
                restored.character_statistics().reaction_adjustment,
                before - 10
            );
            reader
                .change_equipment(&mut restored, EquipmentSlot::Armor, None, None)
                .unwrap();
            assert_eq!(restored.character_statistics().reaction_adjustment, before);
        }
    }

    #[test]
    #[ignore = "requires installed sword, bow, firearm and throwing weapon"]
    fn installed_weapon_msr_is_visible_and_wielding_is_permitted() {
        use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};
        let (mut w, mut reader) =
            super::super::super::npc::tests::scene_at("5011", Some((80, 102)), None);
        w.player_command(&mut reader.vfs, PlayerCommand::SetStat("ST".into(), 1))
            .unwrap();
        for (proto, unshielded, shielded) in
            [(6054, 14, 18), (6118, 12, 12), (6053, 5, 7), (6184, 6, 8)]
        {
            let grant = w
                .player_command(
                    &mut reader.vfs,
                    PlayerCommand::AddItem(SerializedPrototypeId(proto), 1),
                )
                .unwrap();
            let id = grant["items"][0].as_str().unwrap();
            let report = w.inspect_item_owner(&mut reader.vfs, id).unwrap();
            let required = report["player_msr"].as_i64().unwrap();
            assert_eq!(required, unshielded);
            let item = &w.cache.inventory.state.changes[&parse_id(id).unwrap()].item;
            assert_eq!(item.weapon_min_strength(0, true), Some(shielded));
            if proto == 6054 {
                let mut enchanted = item.clone();
                enchanted.stats.complexity = Some(60);
                enchanted.stats.magic_strength = -4;
                assert_eq!(enchanted.weapon_min_strength(-60, false), Some(14));
                assert_eq!(enchanted.weapon_min_strength(0, false), Some(12));
                assert_eq!(enchanted.weapon_min_strength(60, true), Some(14));
            }
            let warning = format!("MSR: {required}");
            let carried = reader.contents(&w, None).unwrap();
            assert!(
                carried
                    .entries
                    .iter()
                    .find(|i| i.id == id)
                    .unwrap()
                    .detail
                    .contains(&warning)
            );
            reader
                .change_equipment(&mut w, EquipmentSlot::Weapon, Some(id), None)
                .unwrap();
            let worn = reader.contents(&w, None).unwrap();
            assert_eq!(
                worn.equipment
                    .iter()
                    .find(|i| i.id == id)
                    .unwrap()
                    .msr_warning
                    .as_ref(),
                Some(&warning)
            );
        }
        w.player_command(&mut reader.vfs, PlayerCommand::SetStat("ST".into(), 6))
            .unwrap();
        let contents = reader.contents(&w, None).unwrap();
        assert!(
            contents
                .equipment
                .iter()
                .find(|i| i.prototype == 6184)
                .unwrap()
                .msr_warning
                .is_none()
        );
    }

    #[test]
    #[ignore = "requires installed original data"]
    fn original_loadout_replacement_and_encumbrance_are_atomic() {
        let game = std::env::var_os("ARCANUM_GAME_DIR").expect("set ARCANUM_GAME_DIR");
        let open = || Vfs::from_game(&game, crate::vfs::Policy::Ce).unwrap();
        let mut vfs = open();
        let catalog = crate::content::maps::Catalog::load(&mut vfs).unwrap();
        let map = catalog.find("5011").unwrap();
        let tile = (80, 102);
        let region = map.files(&mut vfs).unwrap().bounds();
        let mut stream = WorldStream::new(open(), map.directory.clone(), region, tile)
            .unwrap()
            .with_player()
            .unwrap();
        let size = (936, 500);
        stream.prepare(&region.camera(tile).unwrap(), size).unwrap();
        let mut world = stream.into_interactive(|| {}, false).unwrap();
        world.start_player().unwrap();
        let armor = EquipmentSlot::Armor;
        let initial = world.inspect_inventory(&mut vfs, "player").unwrap();
        assert_eq!(initial["counters"], json!([400, 0, 0, 0, 0]));
        let worn = &initial["equipment"][6];
        assert_eq!(worn["prototype"], 8069);
        let suit = worn["id"].as_str().unwrap();
        let clad = world.player_appearance();
        let stats = world.character_statistics();
        assert_eq!(stats.attributes, [8; 8]);
        assert_eq!(stats.weight, Some(40));
        assert_eq!(stats.speed, Some(8));

        // Change body art during an active step. The world position, passage
        // through the current tile, and facing stay on the existing route.
        let player = world.cache.player.as_mut().unwrap();
        player.follow_route([1].into(), false);
        player.update(Duration::ZERO, false, |_, _| Some((81, 102)));
        let tick = Duration::from_millis(70);
        let position = player.sample(tick).anchor;
        let facing = player.facing();
        world
            .change_equipment(&mut vfs, armor, None, Some(30))
            .unwrap();
        let player = world.cache.player.as_ref().unwrap();
        assert_eq!(player.sample(tick).anchor, position);
        assert_eq!(player.facing(), facing);
        assert!(player.moving());
        assert!(
            player
                .sample(tick)
                .asset
                .source
                .virtual_path
                .ends_with("hmmuwxab.art")
        );
        assert!(
            world
                .change_equipment(&mut vfs, EquipmentSlot::Helmet, Some(suit), None)
                .is_err()
        );
        world
            .change_equipment(&mut vfs, armor, Some(suit), None)
            .unwrap();
        assert_eq!(world.player_appearance(), clad);

        // Use the original medium chainmail prototype for modifiers and use
        // real starter gold as the source of occupied grid cells.
        let add_mail = |world: &mut InteractiveWorld, vfs: &mut Vfs, cell| {
            let inventory = &mut world.cache.inventory;
            let item = inventory
                .create_starting_item(vfs, &mut FrameCache::default(), 8112, 7)
                .unwrap();
            let id = item.id.key();
            inventory
                .state
                .put(item, Place::Owned(Owner::Player), Some(cell));
            id
        };
        let mail = add_mail(&mut world, &mut vfs, 11);
        add_mail(&mut world, &mut vfs, 61);
        world.cache.update_character_movement();
        assert_eq!(world.character_statistics().speed, Some(6));
        assert_eq!(world.cache.player.as_ref().unwrap().speed, 6);

        // An explicit displaced location occupied by gold must roll back both
        // equipment placements and the current appearance.
        let before = world.inspect_inventory(&mut vfs, "player").unwrap();
        assert!(
            world
                .change_equipment(&mut vfs, armor, Some(&mail), Some(0))
                .is_err()
        );
        assert_eq!(world.inspect_inventory(&mut vfs, "player").unwrap(), before);
        assert_eq!(world.player_appearance(), clad);

        world
            .change_equipment(&mut vfs, armor, Some(&mail), None)
            .unwrap();
        let stats = world.character_statistics();
        assert_eq!(stats.armor_class, 10);
        assert_eq!(stats.resistance[0], 23);
        assert_eq!(stats.speed, Some(6));
        assert_ne!(world.player_appearance(), clad);

        for (prototype, kind, counter) in [(7060, 2, 3), (7061, 3, 4)] {
            let item = world
                .cache
                .inventory
                .create_starting_item(&mut vfs, &mut FrameCache::default(), prototype, 6)
                .unwrap();
            let total = item.stats.quantity.expect("original ammunition default");
            assert_eq!(item.stats.ammo_type, Some(kind));
            assert!(total > 1);
            let grid = world
                .records(&mut vfs)
                .layout(&world.cache.inventory.state, &Owner::Player, None)
                .unwrap()
                .grid;
            world
                .cache
                .inventory
                .state
                .relocate(item, Place::Owned(Owner::Player), Some((&grid, None)))
                .unwrap();
            assert_eq!(world.inventory_counters()[counter], u64::from(total));
        }
    }
}
