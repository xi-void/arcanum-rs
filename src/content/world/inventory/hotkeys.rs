use super::*;
use crate::content::inventory::Change;

// skill_ui.c presents these four active skills in this order.
pub const ACTIVE_SKILLS: [usize; 4] = [6, 5, 15, 12];

impl HotkeyAbility {
    pub(super) fn valid(self) -> bool {
        match self {
            Self::Spell(id) => id < 80,
            Self::Skill(id) => ACTIVE_SKILLS.contains(&id),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Hotkey {
    Ability(HotkeyAbility),
    Item { id: String, quantity: usize },
}

impl InteractiveWorld {
    pub fn selected_scroll_hotkey(&self) -> Option<usize> {
        let abilities::Method::Scroll(id, _) = self.ability.selected? else {
            return None;
        };
        self.cache.inventory.state.changes.get(&id)?.hotkey()
    }

    fn hotkey_item(&self, index: usize) -> Option<&Change> {
        self.cache
            .inventory
            .state
            .changes
            .values()
            .find(|c| c.hotkey() == Some(index))
    }

    pub fn hotkeys(&self) -> [Option<Hotkey>; HOTKEY_COUNT] {
        let state = &self.cache.inventory.state;
        let mut slots = state.hotkeys.map(|entry| entry.map(Hotkey::Ability));
        for change in state.changes.values() {
            if let Some(i) = change.hotkey() {
                slots[i] = Some(Hotkey::Item {
                    id: change.item.id.key(),
                    quantity: 1 + state
                        .changes
                        .values()
                        .filter(|c| c.backpack_copy(change.item.prototype))
                        .count(),
                });
            }
        }
        slots
    }

    pub fn swap_hotkeys(&mut self, from: usize, to: usize) -> Result<(), String> {
        if from >= HOTKEY_COUNT || to >= HOTKEY_COUNT {
            return Err("Invalid hotkey slot".into());
        }
        if let Some(e) = self.incapacity() {
            return Err(e.into());
        }
        let inv = &mut self.cache.inventory;
        for c in inv.state.changes.values_mut() {
            match c.hotkey() {
                Some(i) if i == from => c.slot = Some(HOTKEY_START + to),
                Some(i) if i == to => c.slot = Some(HOTKEY_START + from),
                _ => (),
            }
        }
        inv.state.hotkeys.swap(from, to);
        inv.revision += 1;
        Ok(())
    }
}

impl InventoryReader {
    pub fn assign_hotkey(
        &mut self,
        world: &mut InteractiveWorld,
        index: usize,
        ability: Option<HotkeyAbility>,
        item: Option<&str>,
    ) -> Result<(), String> {
        if index >= HOTKEY_COUNT || (ability.is_some() && item.is_some()) {
            return Err("Invalid hotkey assignment".into());
        }
        if let Some(reason) = world.incapacity() {
            return Err(reason.into());
        }
        if let Some(ability) = ability {
            if !ability.valid() {
                return Err("Unknown hotkey ability".into());
            }
            match ability {
                HotkeyAbility::Spell(id) if world.college_levels()[id / 5] as usize <= id % 5 => {
                    return Err("Spell has not been learned".into());
                }
                HotkeyAbility::Skill(id)
                    if id != 5 && world.character_statistics().skills[id].level <= 0 =>
                {
                    return Err("Skill has not been learned".into());
                }
                _ => (),
            }
        }
        let state = &world.cache.inventory.state;
        let incoming = item.map(parse_id).transpose()?;
        if let Some(id) = incoming {
            let c = state
                .changes
                .get(&id)
                .filter(|c| c.place == Place::Owned(Owner::Player))
                .ok_or("Select a player inventory item")?;
            if let Some(from) = c.hotkey() {
                return world.swap_hotkeys(from, index);
            }
            check_move(&c.item, state)?;
            if matches!(c.item.category, 6 | 8) {
                return Err("Ammunition and money cannot occupy hotkeys".into());
            }
            if state.changes.values().any(|other| {
                other.item.prototype == c.item.prototype
                    && other.hotkey().is_some_and(|s| s != index)
            }) {
                return Err("A matching item already occupies a hotkey".into());
            }
        }
        let displaced = if let Some(old) = world.hotkey_item(index) {
            let mut grid = world
                .records(&mut self.vfs)
                .layout(state, &Owner::Player, None)?
                .grid;
            if let Some(id) = incoming {
                grid.items.remove(&id);
            }
            let cell = grid
                .fit(
                    old.item.id,
                    old.item.footprint.cells,
                    Owner::Player.rows(),
                    None,
                )
                .ok_or("No backpack space for the displaced item")?;
            Some((old.item.id, cell))
        } else {
            None
        };
        let inv = &mut world.cache.inventory;
        if let Some((id, cell)) = displaced {
            inv.state.changes.get_mut(&id).unwrap().slot = Some(cell);
        }
        if let Some(id) = incoming {
            inv.state.changes.get_mut(&id).unwrap().slot = Some(HOTKEY_START + index);
        }
        inv.state.hotkeys[index] = ability;
        inv.revision += 1;
        Ok(())
    }

    pub fn activate_hotkey(
        &mut self,
        w: &mut InteractiveWorld,
        index: usize,
        self_target: bool,
    ) -> Result<(), String> {
        if let Some(reason) = w.incapacity() {
            if let Some(change) = w.hotkey_item(index)
                && change.item.category == 9
            {
                return self.use_backpack_item(w, &change.item.id.key(), self_target);
            }
            return Err(reason.into());
        }
        if w.ability.casting.is_some() || w.cache.inventory.magick.animation_callback_pending() {
            return Err("An action is still in progress".into());
        }
        let ability = *w
            .cache
            .inventory
            .state
            .hotkeys
            .get(index)
            .ok_or("Invalid hotkey slot")?;
        if ability.is_none() && w.hotkey_item(index).is_none() {
            return Ok(());
        }
        w.cancel_ability();
        if let Some(a) = ability {
            match a {
                HotkeyAbility::Spell(id) => w.select_spell(id),
                HotkeyAbility::Skill(id) => self.activate_skill(w, id)?,
            }
        } else if let Some(c) = w.hotkey_item(index) {
            let item = &c.item;
            let key = item.id.key();
            if matches!(item.category, 5 | 7) && (item.flags & 0x80 == 0 || item.use_is_throw()) {
                let slot = EquipmentSlot::ALL
                    .into_iter()
                    .find(|s| {
                        s.accepts(
                            item.category,
                            item.inventory_art,
                            item.stats.equipment_flags.unwrap_or_default(),
                        )
                    })
                    .ok_or("No compatible equipment slot")?;
                self.change_equipment(w, slot, Some(&key), None)?;
            } else {
                self.use_backpack_item(w, &key, self_target)?;
            }
        }
        Ok(())
    }

    pub fn activate_skill(&mut self, w: &mut InteractiveWorld, id: usize) -> Result<(), String> {
        if w.ability.casting.is_some() || w.cache.inventory.magick.animation_callback_pending() {
            return Err("An action is still in progress".into());
        }
        if !ACTIVE_SKILLS.contains(&id) || id != 5 && w.character_statistics().skills[id].level <= 0
        {
            return Err("Skill has not been learned".into());
        }
        if let Some(reason) = w.incapacity() {
            return Err(reason.into());
        }
        if id == ACTIVE_SKILLS[0] {
            let flags = &mut w.cache.inventory.character.critter_flags;
            if *flags & 1 == 0 {
                *flags |= 3;
            } else {
                *flags &= !3;
            }
            w.ability.message = if w.cache.player_concealed() {
                "Prowling"
            } else {
                "Prowling ended"
            }
            .into();
            w.cache.inventory.revision += 1;
            return Ok(());
        }
        w.cancel_player_route();
        w.ability.selected = Some(abilities::Method::Skill(id));
        w.ability_feedback(format!(
            "{} — select a target",
            w.progression_rules().skills[id]
        ));
        Ok(())
    }

    pub(super) fn resolve_skill(
        &mut self,
        w: &mut InteractiveWorld,
        skill: usize,
        aim: abilities::Aim,
    ) -> Result<(String, Value), String> {
        if let Some(reason) = w.incapacity() {
            return Err(reason.into());
        }
        match (skill, aim) {
            (5, abilities::Aim::Object(key)) => {
                let id = w.cache.npc(key).ok_or("Select a character")?.0.id;
                w.check_theft_target(id, true)?;
                if w.corpse_tile(id).is_none() {
                    self.open_pick_pocket(w, id)?;
                    return Ok((
                        "Pick Pocket".into(),
                        json!({"skill":skill,"target":id.key()}),
                    ));
                }
                w.close_theft_inventory();
                self.open_corpse(w, id)?;
                Ok(("Loot".into(), json!({"skill":skill,"corpse":id.key()})))
            }
            (15, aim) => self.disarm_trap(w, aim),
            (12, abilities::Aim::Item(id)) => Ok((
                "Repair attempted".into(),
                w.cache.inventory.repair_item(id)?,
            )),
            _ => Err("Invalid skill target".into()),
        }
    }

    pub fn hotkey_item_art(
        &mut self,
        world: &InteractiveWorld,
        id: &str,
    ) -> Option<(String, Arc<LoadedFrame>)> {
        let item = &world
            .cache
            .inventory
            .state
            .changes
            .get(&parse_id(id).ok()?)?
            .item;
        let name = self.item_name(item).to_owned();
        let inventory = crate::content::inventory::inventory_frame(
            &mut self.vfs,
            &mut self.frames,
            item.inventory_art,
        )
        .ok();
        let frame = match inventory {
            Some(frame) if frame.decoded.frame.width <= 32 && frame.decoded.frame.height <= 32 => {
                frame
            }
            _ => self
                .sheet_art(
                    world.progression_rules().interface.get(&item_icon(item)?)?,
                    0,
                )
                .ok()?,
        };
        Some((name, frame))
    }
}

impl Session {
    pub(super) fn repair_item(&mut self, id: OriginalId) -> Result<Value, String> {
        // CE anim.c sub_42A2A0 charges for invoking the skill, including a failed roll.
        const AP_COST: i32 = 4;
        let stats = self.statistics();
        let rank = stats.skills[12];
        let change = self
            .state
            .changes
            .get_mut(&id)
            .filter(|c| {
                matches!(c.place, Place::Owned(Owner::Player) | Place::Equipped(_))
                    && item_visible(&c.item)
            })
            .ok_or("Select a carried item")?;
        let item = &mut change.item;
        let [base, adj, damage] = item.stats.hp;
        let maximum = i64::from(base.saturating_add(adj).max(0));
        let broken = item.broken();
        if maximum == 0 || damage <= 0 && !(broken && rank.training == 3) {
            return Err("Nothing to repair".into());
        }
        self.combat.check(None, AP_COST, stats.current_fatigue)?;
        let effectiveness = self
            .difficulty
            .adjust(4 * rank.level + if stats.attributes[4] >= 20 { 10 } else { 0 })
            .clamp(0, 95);
        let roll = self.skill_random.below(100) as i32 + 1;
        let crit_roll = self.skill_random.below(100) as i64 + 1;
        let miss = self.rules.pick_modifiers()[2];
        let fated = self.character.resolve_fate(Fate::Repair);
        let critical_miss = !fated
            && roll > effectiveness
            && crit_roll <= ((100 - i64::from(effectiveness)) / 2 + miss).max(2);
        let percent = match rank.training {
            0 => 10,
            1 => 5,
            2 => 1,
            _ if broken => {
                item.set_broken_art(false);
                5
            }
            _ => i64::from(critical_miss),
        };
        let repair = if fated {
            maximum
        } else {
            (maximum * i64::from(effectiveness) / 100).max(i64::from(effectiveness > 0))
        };
        let hp = [
            base,
            adj.saturating_sub((maximum * percent / 100) as i32),
            damage.saturating_sub(repair as i32).max(0),
        ];
        item.stats.hp = hp;
        let spent = self.pay_combat_ap(None, AP_COST);
        self.revision += 1;
        Ok(
            json!({"skill":12,"item":id.key(),"effectiveness":effectiveness,"roll":roll,"hp":hp,"ap_spent":spent}),
        )
    }
}

// intgame_item_icon_get supplies compact interface ART for oversized inventory sprites.
pub(super) fn item_icon(item: &Item) -> Option<i32> {
    let complexity = item.stats.complexity.unwrap_or_default();
    let variant = match complexity.signum() {
        1 => 1,
        -1 => 2,
        _ => 0,
    };
    let subtype = item
        .stats
        .use_art
        .filter(|n| n >> 28 == 6)
        .map_or(0, |n| (n >> 6) & 15);
    let coverage = item.inventory_art.map_or(0, |n| (n >> 14) & 7);
    if item.flags & 0x40 != 0 && item.identified() {
        return Some(match (item.category, subtype, coverage) {
            (5, 8, _) => 792,
            (5, 2..=5 | 7 | 13, _) => 791,
            (7, 1 | 8, 0) => 794,
            (7, 5, 0) => 797,
            (7, _, 5) => 796,
            (7, _, 6) => 795,
            (7, _, _) => 793,
            _ => 440,
        });
    }
    Some(match item.category {
        5 => {
            (match subtype {
                6 | 10 => 392,
                8 => 395,
                _ => 391,
            }) + variant
        }
        6 => 398 + i32::try_from(item.stats.ammo_type.filter(|n| *n < 4)?).ok()?,
        8 => 417,
        7 => {
            (match coverage {
                0 if matches!(subtype, 0 | 1 | 8) => 402,
                0 if subtype == 5 => 408,
                5 => 411,
                6 => 414,
                _ => 405,
            }) + variant
        }
        9 => match (complexity.signum(), item.stats.discipline) {
            (1, _) => 418,
            (-1, 0) => 420,
            (-1, 1) => 421,
            (-1, 7) => 419,
            _ => 423,
        },
        10 => 425,
        11 => 426,
        12 => 427,
        13 => *[428, 429, 431, 430, 428, 462, 428].get(item.stats.written_type as usize)?,
        14 => 432 + variant,
        _ => return None,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};

    fn grant(
        reader: &mut InventoryReader,
        w: &mut InteractiveWorld,
        prototype: u32,
        quantity: u32,
    ) -> Vec<String> {
        let value = w
            .player_command(
                &mut reader.vfs,
                PlayerCommand::AddItem(SerializedPrototypeId(prototype), quantity),
            )
            .unwrap();
        serde_json::from_value(value["items"].clone()).unwrap()
    }

    #[test]
    #[ignore = "requires installed original game data"]
    fn installed_classic_hotkey_mage_loadout() {
        let scene = |save: Option<&InteractiveWorld>| {
            crate::content::world::npc::tests::scene_at("5011", Some((80, 102)), save)
        };
        let (mut w, mut r) = scene(None);
        let names = [
            (0, "Harm"),
            (1, "Stun"),
            (2, "Disintegrate"),
            (3, "Unlocking Cantrip"),
            (4, "Teleportation"),
            (8, "Fireflash"),
        ];
        let ids = names.map(|(slot, name)| {
            (
                slot,
                w.progression_rules()
                    .spells
                    .iter()
                    .position(|s| s.name.eq_ignore_ascii_case(name))
                    .unwrap(),
            )
        });
        assert!(
            r.assign_hotkey(&mut w, 2, Some(HotkeyAbility::Spell(ids[2].1)), None)
                .is_err()
        );
        // Check a single learned college before granting the capped mage build.
        w.player_command(&mut r.vfs, PlayerCommand::LearnSpell("Harm".into()))
            .unwrap();
        let before = w.character_statistics();
        let sector = w.cache.inventory.character.sector_aptitude;
        w.cache.inventory.character.sector_aptitude = -100;
        let temporary = crate::content::character::Adjustments::parse("wp +1").unwrap();
        w.cache
            .inventory
            .rules
            .temporary
            .push((Arc::new(temporary), 1));
        let after = w.character_statistics();
        assert!(after.aptitude < 0 && after.aptitude < before.aptitude);
        assert_eq!(after.attributes[6], before.attributes[6] + 1);
        // Technical aptitude and temporary WP affect other checks, but CE
        // still displays the definition's requirement and the preflight cost.
        let harm = w.learned_spell_info(ids[0].1).unwrap();
        assert_eq!((harm.minimum_wp, harm.fatigue), (6, 5));
        w.cache.inventory.rules.temporary.pop();
        w.cache.inventory.character.sector_aptitude = sector;
        w.player_command(&mut r.vfs, PlayerCommand::LearnAllSpells)
            .unwrap();
        for (slot, id) in ids {
            r.assign_hotkey(&mut w, slot, Some(HotkeyAbility::Spell(id)), None)
                .unwrap();
            r.activate_hotkey(&mut w, slot, false).unwrap();
            assert_eq!(w.selected_spell(), Some(id));
        }
        w.cancel_ability();
        let mut items = Vec::new();
        for (slot, proto, qty) in [(5, 10155, 2), (6, 10156, 1), (7, 10158, 1), (9, 15146, 1)] {
            let keys = grant(&mut r, &mut w, proto, qty);
            let (name, art) = r
                .hotkey_item_art(&w, &keys[0])
                .expect("installed compact item icon");
            assert_ne!(name, "Item");
            if proto == 15146 {
                assert!(
                    art.source
                        .virtual_path
                        .eq_ignore_ascii_case(&w.progression_rules().interface[&432])
                );
            } else {
                assert!(
                    art.source.virtual_path.starts_with("art/interface/")
                        || art.decoded.frame.width <= 32 && art.decoded.frame.height <= 32
                );
            }
            r.assign_hotkey(&mut w, slot, None, Some(&keys[0])).unwrap();
            assert_eq!(
                w.inspect_item_owner(&mut r.vfs, &keys[0]).unwrap()["slot"],
                HOTKEY_START + slot
            );
            assert!(
                r.contents(&w, None)
                    .unwrap()
                    .entries
                    .iter()
                    .all(|i| i.id != keys[0])
            );
            items.push(keys);
        }
        let bank = w.hotkeys();
        w.swap_hotkeys(0, 5).unwrap();
        w.swap_hotkeys(0, 5).unwrap();
        assert_eq!(bank, w.hotkeys());
        assert!(
            r.assign_hotkey(&mut w, 1, None, Some(&items[0][1]))
                .is_err()
        );
        let (mut w, mut r) = scene(Some(&w));
        assert_eq!(bank, w.hotkeys());
        for (slot, keys) in (5..8).zip(&items) {
            for (i, key) in keys.iter().enumerate() {
                assert_eq!(
                    w.hotkeys()[slot],
                    Some(Hotkey::Item {
                        id: key.clone(),
                        quantity: keys.len() - i
                    })
                );
                w.cache.inventory.character.fatigue_damage = 5;
                r.activate_hotkey(&mut w, slot, true).unwrap();
                assert_eq!(
                    w.cache.inventory.state.changes[&parse_id(key).unwrap()].place,
                    Place::Consumed
                );
            }
            assert!(w.hotkeys()[slot].is_none());
        }
        r.activate_hotkey(&mut w, 9, false).unwrap();
        assert!(matches!(
            w.ability.selected,
            Some(abilities::Method::ScriptItem(_))
        ));
        w.cancel_ability();
        r.assign_hotkey(&mut w, 9, None, None).unwrap();
        assert!(
            r.contents(&w, None)
                .unwrap()
                .entries
                .iter()
                .any(|i| i.id == items[3][0])
        );
    }

    #[test]
    #[ignore = "requires installed original game data"]
    fn installed_hotkey_skill_equipment_and_transfers() {
        let scene = |save: Option<&InteractiveWorld>| {
            crate::content::world::npc::tests::scene_at("5011", Some((80, 102)), save)
        };
        let (mut w, mut r) = scene(None);
        for id in ACTIVE_SKILLS {
            w.player_command(&mut r.vfs, PlayerCommand::SetSkill(id.to_string(), 1))
                .unwrap();
            r.assign_hotkey(&mut w, 0, Some(HotkeyAbility::Skill(id)), None)
                .unwrap();
            r.activate_hotkey(&mut w, 0, false).unwrap();
            if id == 6 {
                assert!(w.cache.player_concealed());
            } else {
                assert!(matches!(w.ability.selected,Some(abilities::Method::Skill(n)) if n == id));
            }
        }
        let key = grant(&mut r, &mut w, 6053, 1).remove(0);
        let id = parse_id(&key).unwrap();
        w.cache
            .inventory
            .state
            .changes
            .get_mut(&id)
            .unwrap()
            .item
            .stats
            .hp[2] = 2;
        w.ability.request = Some((abilities::Aim::Item(id), abilities::Method::Skill(12)));
        r.resolve_targeted_action(&mut w, Duration::ZERO);
        assert!(
            w.cache.inventory.state.changes[&id].item.stats.hp[2] < 2,
            "{:?}",
            w.ability.last
        );
        assert_eq!(w.ability.last.as_ref().unwrap()["ap_spent"], 0);
        assert_eq!(w.combat_ap(), None);
        let hp = w.cache.inventory.state.changes[&id].item.stats.hp;
        r.assign_hotkey(&mut w, 1, None, Some(&key)).unwrap();
        r.activate_hotkey(&mut w, 1, false).unwrap();
        assert!(w.hotkeys()[1].is_none());
        assert_eq!(
            w.cache.inventory.state.changes[&id].place,
            Place::Equipped(EquipmentSlot::Weapon)
        );
        r.change_equipment(&mut w, EquipmentSlot::Weapon, None, None)
            .unwrap();
        r.assign_hotkey(&mut w, 1, None, Some(&key)).unwrap();
        r.drop_item(&mut w, &key).unwrap();
        assert!(w.hotkeys()[1].is_none());
        let (mut w, mut r) = scene(Some(&w));
        assert_eq!(w.cache.inventory.state.changes[&id].item.stats.hp, hp);
        assert!(matches!(
            w.cache.inventory.state.changes[&id].place,
            Place::Ground(..)
        ));
        w.pickup_item(&mut r.vfs, &key, None).unwrap();
        assert_eq!(
            w.cache.inventory.state.changes[&id].place,
            Place::Owned(Owner::Player)
        );
        assert!(w.hotkeys()[1].is_none());
    }

    #[test]
    #[ignore = "requires installed original game data"]
    fn installed_hotkey_scroll_uses_original_spell_without_learning_or_fatigue() {
        let (mut w, mut r) =
            crate::content::world::npc::tests::scene_at("5011", Some((80, 102)), None);
        let ids = grant(&mut r, &mut w, 11089, 2); // Vitality of Air
        let scroll = parse_id(&ids[0]).unwrap();
        let spell = w.cache.inventory.state.changes[&scroll].item.stats.spells[0].unwrap() as usize;
        assert_eq!(w.college_levels()[spell / 5], 0);
        r.assign_hotkey(&mut w, 0, None, Some(&ids[0])).unwrap();
        r.activate_hotkey(&mut w, 0, true).unwrap();
        let before = w.cache.inventory.character.fatigue_damage;
        w.cache.inventory.character.base[20] = 1;
        w.set_fate(Fate::MaximumSpell, true).unwrap();
        assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
        assert!(w.ability.casting.is_some(), "{:?}", w.ability.last);
        assert!(Fate::MaximumSpell.active(w.fate_flags()));
        assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(30)));
        assert_eq!(w.fate_flags(), 0);
        assert_eq!(w.ability.last.as_ref().unwrap()["aptitude"], 100);
        assert_eq!(w.ability.last.as_ref().unwrap()["fatigue_cost"], 0);
        assert_eq!(before, w.cache.inventory.character.fatigue_damage);
        assert_eq!(
            w.cache.inventory.state.changes[&scroll].place,
            Place::Consumed
        );
        assert_eq!(
            w.hotkeys()[0],
            Some(Hotkey::Item {
                id: ids[1].clone(),
                quantity: 1
            })
        );
    }

    #[test]
    #[ignore = "requires installed UAP scrolls, SpellList and ring"]
    fn installed_scroll_identification_maintenance_and_aptitude_survive_reload() {
        let scene =
            |save: Option<&InteractiveWorld>| npc::tests::scene_at("5011", Some((80, 102)), save);
        let (mut w, mut r) = scene(None);
        let divine = grant(&mut r, &mut w, 11088, 2);
        let ring = grant(&mut r, &mut w, 8184, 1);
        let sense = grant(&mut r, &mut w, 11087, 3);
        let place = |w: &InteractiveWorld, key: &str| {
            w.cache.inventory.state.changes[&parse_id(key).unwrap()]
                .place
                .clone()
        };
        let carried = Place::Owned(Owner::Player);
        let fatigue = w.cache.inventory.character.fatigue_damage;
        w.cache.inventory.character.base[4] = 4;
        assert!(r.use_backpack_item(&mut w, &divine[0], false).is_err());
        assert_eq!(place(&w, &divine[0]), carried);
        w.cache.inventory.character.base[4] = 8;
        r.use_backpack_item(&mut w, &divine[0], false).unwrap();
        assert!(w.select_spell_item(&ring[0]));
        assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
        assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(30)));
        assert!(
            w.ability_message().contains("Ring of Protection"),
            "{}",
            w.ability_message()
        );
        assert_eq!(place(&w, &divine[0]), Place::Consumed);
        assert_eq!(place(&w, &divine[1]), carried);
        r.use_backpack_item(&mut w, &sense[0], false).unwrap();
        assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
        assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(30)));
        assert_eq!(w.player_flags().0 & 0x300, 0x300);
        assert_eq!(w.cache.inventory.character.fatigue_damage, fatigue);
        let (mut w, mut r) = scene(Some(&w));
        assert_eq!(
            r.hotkey_item_art(&w, &ring[0]).unwrap().0,
            "Ring of Protection"
        );
        assert_eq!(place(&w, &divine[1]), carried);
        assert_eq!(place(&w, &sense[0]), Place::Consumed);
        assert_eq!(place(&w, &sense[1]), carried);
        assert!(w.maintained_spells().next().is_some());
        assert_eq!(w.maintained_player_spell(0), None);
        let due = w.cache.inventory.spell_deadline().unwrap();
        assert!(r.tick_magick(&mut w, due, Duration::from_secs(40)));
        assert_eq!(w.player_flags().0 & 0x300, 0x300);
        assert_eq!(w.cache.inventory.character.fatigue_damage, fatigue + 5);
        r.dismiss_spell(&mut w, 0, Duration::from_secs(41));
        assert_eq!(w.player_flags().0 & 0x300, 0);
        r.use_backpack_item(&mut w, &sense[2], false).unwrap();
        assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(42)));
        assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(72)));
        assert_eq!(w.maintained_spells().collect::<Vec<_>>(), [8]);
        w.cache.inventory.character.fatigue_damage = w.character_statistics().max_fatigue as i32;
        assert!(r.tick_magick(&mut w, due, Duration::from_secs(73)));
        assert_eq!(w.player_flags().0 & 0x300, 0);
        assert!(w.maintained_spells().next().is_none());
        w.cache.inventory.character.fatigue_damage = fatigue;
        w.cache.inventory.character.base[23] = 20;
        assert_eq!(w.character_statistics().aptitude, -100);
        r.use_backpack_item(&mut w, &sense[1], false).unwrap();
        assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
        assert_eq!(w.ability.last.as_ref().unwrap()["reason"], "item-power");
        assert_eq!(place(&w, &sense[1]), Place::Consumed);
        assert_eq!(w.player_flags().0 & 0x300, 0);
        assert_eq!(w.cache.inventory.character.fatigue_damage, fatigue);
    }

    #[test]
    #[ignore = "requires installed Sense Hidden scroll and spell rules"]
    fn installed_scroll_upkeep_expires_at_two_minutes_across_reload() {
        let scene =
            |save: Option<&InteractiveWorld>| npc::tests::scene_at("5011", Some((80, 102)), save);
        let (mut w, mut r) = scene(None);
        w.cache.inventory.character.fatigue[1] = 100;
        let scroll = grant(&mut r, &mut w, 11087, 2);
        let damage = w.cache.inventory.character.fatigue_damage;
        r.use_backpack_item(&mut w, &scroll[0], false).unwrap();
        assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
        assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(1)));
        let start = w.game_second;
        assert_eq!(w.cache.inventory.spell_deadline().unwrap(), start + 80);
        r.tick_magick(&mut w, start + 8 * 60, Duration::from_secs(60));
        assert_eq!(w.cache.inventory.character.fatigue_damage, damage + 30);
        let (mut w, mut r) = scene(Some(&w));
        r.tick_magick(&mut w, start + 8 * 120 - 1, Duration::from_secs(119));
        assert_eq!(w.cache.inventory.character.fatigue_damage, damage + 55);
        assert_eq!(w.player_flags().0 & 0x300, 0x300);
        r.tick_magick(&mut w, start + 8 * 120, Duration::from_secs(120));
        assert_eq!(w.cache.inventory.character.fatigue_damage, damage + 60);
        assert_eq!(w.player_flags().0 & 0x300, 0);
        r.tick_magick(&mut w, start + 8 * 130, Duration::from_secs(130));
        assert_eq!(w.cache.inventory.character.fatigue_damage, damage + 60);

        r.use_backpack_item(&mut w, &scroll[1], false).unwrap();
        assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(131)));
        assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(132)));
        let due = w.cache.inventory.spell_deadline().unwrap();
        w.cache.inventory.character.fatigue_damage =
            w.character_statistics().max_fatigue as i32 - 5;
        r.tick_magick(&mut w, due, Duration::from_secs(142));
        assert_eq!(w.character_statistics().current_fatigue, 0);
        assert!(w.maintained_spells().next().is_none());
    }

    #[test]
    #[ignore = "requires installed Squall scroll, ground targeting and ice scenery"]
    fn installed_scroll_squall_waits_for_a_ground_target_from_inventory_and_hotbar() {
        for hotbar in [false, true] {
            let (mut w, mut r) = npc::tests::scene_at("5011", Some((80, 102)), None);
            let keys = grant(&mut r, &mut w, 11106, 2);
            let id = parse_id(&keys[0]).unwrap();
            let carried = Place::Owned(Owner::Player);
            r.assign_hotkey(&mut w, 0, None, Some(&keys[0])).unwrap();
            let activate = |r: &mut InventoryReader, w: &mut InteractiveWorld| {
                if hotbar {
                    r.activate_hotkey(w, 0, false).unwrap();
                } else {
                    r.use_backpack_item(w, &keys[0], false).unwrap();
                }
            };
            activate(&mut r, &mut w);
            assert_eq!(w.selected_spell(), Some(27));
            assert!(w.aims_at_ground(27));
            assert!(!r.resolve_targeted_action(&mut w, Duration::ZERO));
            assert!(w.cancel_ability());
            assert_eq!(w.cache.inventory.state.changes[&id].place, carried);
            assert!(w.maintained_spells().next().is_none());
            activate(&mut r, &mut w);
            let method = w.ability.selected.unwrap();
            w.ability.request = Some((abilities::Aim::Tile((500, 500)), method));
            assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
            assert_eq!(w.ability.last.as_ref().unwrap()["outcome"], "rejected");
            assert_eq!(w.cache.inventory.state.changes[&id].place, carried);

            let origin = w.player_map_position().unwrap().0;
            let center = (origin.0 + 1, origin.1);
            let mut camera = w.region.camera(w.reference).unwrap();
            camera.follow(crate::isometric::project_world_tile(center, w.reference).unwrap());
            w.set_player_destination(
                (400, 300),
                (800, 600),
                &camera,
                false,
                Duration::ZERO,
                Some(&mut r),
            );
            assert!(matches!(w.ability.request, Some((abilities::Aim::Tile(t),_)) if t==center));
            assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
            assert_eq!(w.cache.inventory.state.changes[&id].place, carried);
            assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(30)));
            assert_eq!(
                w.ability.last.as_ref().unwrap()["outcome"],
                "success",
                "{}",
                w.ability_message()
            );
            let state = w.cache.inventory.magick.report();
            let storm = &state["active"][0];
            assert_eq!(storm["center"][1], serde_json::json!(center));
            assert!(
                storm["summons"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|s| s["tile"] == serde_json::json!(center))
            );
            assert_eq!(w.cache.inventory.state.changes[&id].place, Place::Consumed);
            assert_eq!(
                w.cache.inventory.state.changes[&parse_id(&keys[1]).unwrap()].place,
                carried
            );
        }
    }

    #[test]
    #[ignore = "requires installed UAP AntiTeleport and movement scrolls"]
    fn installed_scroll_blocked_travel_consumes_only_the_cast_scroll() {
        let (mut w, mut r) = npc::tests::scene_at("5069", None, None);
        for prototype in [11083, 11161] {
            let scrolls = grant(&mut r, &mut w, prototype, 2);
            r.use_backpack_item(&mut w, &scrolls[0], false).unwrap();
            assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
            // Teleportation checks the origin at invocation. Exiting runs
            // its area-portal component at impact after the caster effect.
            assert_eq!(
                r.resolve_targeted_action(&mut w, Duration::from_secs(30)),
                prototype == 11161
            );
            assert_eq!(w.ability.last.as_ref().unwrap()["outcome"], "failed");
            assert!(w.ability_message().contains("restricted"));
            assert!(!w.selecting_spell_destination());
            assert!(w.take_transition().is_none());
            let changes = &w.cache.inventory.state.changes;
            assert_eq!(
                changes[&parse_id(&scrolls[0]).unwrap()].place,
                Place::Consumed
            );
            assert_eq!(
                changes[&parse_id(&scrolls[1]).unwrap()].place,
                Place::Owned(Owner::Player)
            );
        }
        w.cache.inventory.character.base[6] = 18;
        w.cache.inventory.character.colleges[0] = 5;
        let fatigue = w.cache.inventory.character.fatigue_damage;
        w.select_spell(4);
        assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
        assert_eq!(w.ability.last.as_ref().unwrap()["outcome"], "failed");
        assert!(w.ability.casting.is_none());
        assert_eq!(w.cache.inventory.character.fatigue_damage, fatigue);
    }

    #[test]
    #[ignore = "requires installed UAP movement scrolls and area data"]
    fn installed_scroll_exiting_and_teleportation_use_authored_destinations() {
        let (mut w, mut r) = npc::tests::scene_at("5011", Some((80, 102)), None);
        let mut atlas = crate::content::map_atlas::Atlas::load(&mut r.vfs).unwrap();
        let exit = grant(&mut r, &mut w, 11161, 1);
        r.use_backpack_item(&mut w, &exit[0], false).unwrap();
        assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
        assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(30)));
        let (dest, _, arrival_eye) = w
            .take_transition_with_effect()
            .expect("Bates Mansion exits to its area");
        assert_eq!(
            (dest.map, dest.tile),
            (Some(atlas.start_map), atlas.areas[&21].tile)
        );
        let (mut w, mut r) =
            npc::tests::scene_at(&atlas.start_map.to_string(), Some(dest.tile), Some(&w));
        assert_eq!(arrival_eye, Some(2182));
        r.present_spell_arrival(&mut w, arrival_eye.unwrap(), Duration::from_secs(31));
        assert_eq!(w.cache.effects[&(None, 2182)].tile, dest.tile);
        let scroll = grant(&mut r, &mut w, 11083, 2);
        let fatigue = w.cache.inventory.character.fatigue_damage;
        for (n, key) in scroll.iter().enumerate() {
            r.use_backpack_item(&mut w, key, false).unwrap();
            assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
            let fx = &w.ability.last.as_ref().unwrap()["casting_effect"];
            assert!(w.cache.effects.contains_key(&(None, 40)), "{fx}");
            assert!(fx["duration_ms"].as_u64().unwrap() > 0);
            assert!(!w.selecting_spell_destination());
            assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(30)));
            assert!(w.selecting_spell_destination());
            assert!(w.cache.effects.contains_key(&(None, 42)));
            assert_eq!(
                w.cache.inventory.state.changes[&parse_id(key).unwrap()].place,
                Place::Consumed
            );
            assert!(w.take_transition().is_none());
            if n == 0 {
                assert!(w.cancel_ability());
                assert!(!w.selecting_spell_destination());
                assert!(w.take_transition().is_none());
            } else {
                let area = *atlas.discovered.first().unwrap();
                atlas.select(area, &r.vfs).unwrap();
                let site = atlas.destination.as_ref().unwrap();
                assert_ne!(site.tile, dest.tile);
                let selected = crate::content::jumps::Destination {
                    map: Some(site.map),
                    tile: site.tile,
                };
                w.select_spell_destination(selected);
                assert_eq!(w.cache.inventory.character.fatigue_damage, fatigue);
                assert!(!w.selecting_spell_destination());
                assert_eq!(w.take_transition().unwrap().0, selected);
                assert!(w.take_transition().is_none());
                let (arrived, _) =
                    npc::tests::scene_at(&site.map.to_string(), Some(site.tile), Some(&w));
                assert_eq!(arrived.player_map_position().unwrap().0, site.tile);
            }
        }
        // Vanilla captures 0016–0017 show the learned spell charging again
        // at the accepted marker. A cancelled picker only pays the Begin cost.
        w.cache.inventory.character.base[6] = 18;
        w.cache.inventory.character.base[2] = 20;
        w.cache.inventory.character.colleges[0] = 5;
        let area = atlas.destination.as_ref().unwrap();
        let selected = crate::content::jumps::Destination {
            map: Some(area.map),
            tile: area.tile,
        };
        for cancel in [true, false] {
            w.cache.inventory.character.fatigue_damage = 0;
            w.select_spell(4);
            assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
            assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(30)));
            assert!(w.selecting_spell_destination(), "{}", w.ability_message());
            assert_eq!(w.cache.inventory.character.fatigue_damage, 25);
            if cancel {
                w.cancel_ability();
                assert!(w.take_transition().is_none());
                assert_eq!(w.cache.inventory.character.fatigue_damage, 25);
            } else {
                w.select_spell_destination(selected);
                w.select_spell_destination(selected);
                assert_eq!(w.take_transition().unwrap().0, selected);
                assert_eq!(w.cache.inventory.character.fatigue_damage, 50);
            }
        }
    }

    #[test]
    #[ignore = "requires installed UAP Harm scroll and Shrouded Hills guard"]
    fn installed_scroll_harm_rejects_self_and_damages_the_selected_actor() {
        let (mut w, mut r) = npc::tests::campaign_at((90219, 84158), None);
        w.enable_combat_text(true);
        let guard = npc::tests::actors(&w, crate::content::script::Event::Dialogue, 1934)[0];
        let target = w.actor_order(guard).unwrap();
        let (_, tile) = w.cache.npc(target).unwrap();
        w.cache
            .player
            .as_mut()
            .unwrap()
            .relocate((tile.0 + 1, tile.1));
        let scroll = grant(&mut r, &mut w, 11134, 1);
        let id = parse_id(&scroll[0]).unwrap();
        r.use_backpack_item(&mut w, &scroll[0], false).unwrap();
        assert!(w.ability.request.is_none());
        let method = w.ability.selected.unwrap();
        w.ability.request = Some((abilities::Aim::Player, method));
        assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
        assert_eq!(w.ability.last.as_ref().unwrap()["outcome"], "rejected");
        assert_eq!(
            w.cache.inventory.state.changes[&id].place,
            Place::Owned(Owner::Player)
        );
        let fatigue = w.cache.inventory.character.fatigue_damage;
        w.ability.request = Some((abilities::Aim::Object(target), method));
        assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
        assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(30)));
        let result = w.ability.last.as_ref().unwrap();
        assert_eq!(result["outcome"], "success", "{result}");
        let hit = &result["targets"][0];
        let delta =
            hit["health_damage"].as_i64().unwrap() - hit["health_damage_before"].as_i64().unwrap();
        assert!(delta > 0);
        w.combat_labels(Duration::from_secs(30), 14);
        let labels = w.combat_labels(Duration::from_millis(30150), 14);
        assert!(labels.iter().any(|label| label.caption
            == combat::CombatCaption::Damage {
                health: delta as i32,
                fatigue: 0
            }));
        assert_eq!(w.cache.inventory.character.fatigue_damage, fatigue);
        assert_eq!(w.cache.inventory.state.changes[&id].place, Place::Consumed);
    }

    #[test]
    #[ignore = "requires installed Shrouded Hills guards, armor, and body ART"]
    fn installed_pickpocket_worn_armor_changes_defense_and_body_on_reload() {
        let (mut w, mut r) = npc::tests::campaign_at((90219, 84158), None);
        let id = npc::tests::actors(&w, crate::content::script::Event::Dialogue, 1934)[0];
        let key = w.actor_order(id).unwrap();
        let (_, at) = w.cache.npc(key).unwrap();
        let pc = (at.0 + 1, at.1);
        w.cache.player.as_mut().unwrap().relocate(pc);
        r.resolve_skill(&mut w, 5, abilities::Aim::Object(key))
            .unwrap();
        w.player_command(&mut r.vfs, PlayerCommand::AddFatePoints(1))
            .unwrap();
        w.set_fate(Fate::PickPocket, true).unwrap();
        let npc = id.key();
        let doll = r.contents(&w, Some(&npc)).unwrap();
        let armor = &doll
            .equipment
            .iter()
            .find(|i| i.equipment == Some(EquipmentSlot::Armor))
            .expect("guard's armor")
            .id;
        let defense = w.npc_sheet(id).unwrap().1.defense;
        let result = r.transfer(&mut w, armor, &npc, "player", None).unwrap();
        assert_eq!(result["critical"], true);
        assert!(w.npc_sheet(id).unwrap().1.defense < defense);
        let body = |w: &InteractiveWorld| {
            w.cache
                .ordered
                .iter()
                .find(|row| Some(row.key) == w.actor_order(id))
                .unwrap()
                .frame
                .source
                .virtual_path
                .clone()
        };
        assert!(body(&w).contains("uw"), "{}", body(&w));
        let (restored, mut reader) = npc::tests::campaign_at(pc, Some(&w));
        assert_eq!(body(&restored), body(&w));
        assert_eq!(
            restored.npc_sheet(id).unwrap().1.defense,
            w.npc_sheet(id).unwrap().1.defense
        );
        assert_eq!(
            restored.inspect_item_owner(&mut reader.vfs, armor).unwrap()["current"]["kind"],
            "player"
        );
    }

    #[test]
    #[ignore = "requires installed Crash Site NPCs and Classic equipment ART"]
    fn installed_pickpocket_equipment_and_purse_survive_restart() {
        use crate::developer::PlayerCommand;
        let tile = (92960, 82595);
        let (mut w, mut r) = npc::tests::campaign_at(tile, None);
        let id = npc::tests::actors(&w, crate::content::script::Event::Dialogue, 1324)[0];
        let key = w.actor_order(id).unwrap();
        let (_, at) = w.cache.npc(key).unwrap();
        let adjacent = (at.0 + 1, at.1);
        w.cache.player.as_mut().unwrap().relocate(adjacent);
        w.player_command(&mut r.vfs, PlayerCommand::AddFatePoints(3))
            .unwrap();
        let balance = w.character_statistics().base[20];
        let npc = id.key();
        r.activate_skill(&mut w, 5).unwrap();
        r.resolve_skill(&mut w, 5, abilities::Aim::Object(key))
            .unwrap();
        let carried = r.contents(&w, Some(&npc)).unwrap();
        assert!(carried.portrait.is_some());
        assert!(!carried.paperdoll_available && carried.equipment.is_empty());
        let staff = w
            .cache
            .inventory
            .equipment_change(Some(id), EquipmentSlot::Weapon)
            .unwrap()
            .item
            .id
            .key();
        assert!(!carried.entries.iter().any(|i| i.id == staff));
        assert!(r.transfer(&mut w, &staff, &npc, "player", None).is_err());
        assert!(r.take_all(&mut w, &npc).is_err());
        let starting_gold = w.npc_gold(&mut r.vfs, &npc).unwrap();
        let gold = grant(&mut r, &mut w, 9076, 151).remove(0);
        let before = w.inventory_counters()[0];
        w.cache.inventory.character.basic_skills[5] = 5 | (1 << 6);
        w.cache.inventory.skill_random = serde_json::from_str("593").unwrap();
        let planted = r.transfer(&mut w, &gold, "player", &npc, None).unwrap();
        assert_eq!(
            (planted["success"].as_bool(), planted["critical"].as_bool()),
            (Some(true), Some(false))
        );
        assert_eq!(w.npc_gold(&mut r.vfs, &npc).unwrap(), starting_gold + 100);
        assert_eq!(w.inventory_counters()[0], before - 100);
        assert!(!r.contents(&w, Some(&npc)).unwrap().paperdoll_available);
        w.set_fate(Fate::PickPocket, true).unwrap();
        let doll = r.contents(&w, Some(&npc)).unwrap();
        let weapon = doll
            .equipment
            .iter()
            .find(|i| i.equipment == Some(EquipmentSlot::Weapon))
            .unwrap();
        assert_eq!(weapon.id, staff);
        assert!(weapon.icon.is_ok());
        let staff_id = parse_id(&staff).unwrap();
        w.cache
            .inventory
            .state
            .changes
            .get_mut(&staff_id)
            .unwrap()
            .item
            .flags |= ITEM_NO_DROP;
        assert!(r.transfer(&mut w, &staff, &npc, "player", None).is_err());
        assert!(Fate::PickPocket.active(w.fate_flags()));
        w.cache
            .inventory
            .state
            .changes
            .get_mut(&staff_id)
            .unwrap()
            .item
            .flags &= !ITEM_NO_DROP;
        assert!(
            r.transfer(&mut w, &staff, &npc, "player", Some(usize::MAX))
                .is_err()
        );
        assert!(Fate::PickPocket.active(w.fate_flags()));
        assert_eq!(
            r.transfer(&mut w, &staff, &npc, "player", None).unwrap()["critical"],
            true
        );
        assert!(
            w.cache
                .inventory
                .equipment_change(Some(id), EquipmentSlot::Weapon)
                .is_none()
        );
        assert!(r.contents(&w, Some(&npc)).unwrap().paperdoll_available);
        let purse = doll
            .entries
            .iter()
            .find(|i| i.category == 8 && i.quantity == Some(starting_gold + 100))
            .unwrap()
            .id
            .clone();
        w.set_fate(Fate::PickPocket, true).unwrap();
        assert_eq!(
            r.transfer_quantity(&mut w, &purse, (&npc, "player"), None, 27)
                .unwrap()["critical"],
            true
        );
        let (mut w, mut r) = npc::tests::campaign_at(adjacent, Some(&w));
        assert!(!w.pick_pocket_open());
        assert_eq!(w.character_statistics().base[20], balance - 2);
        assert_eq!(w.fate_flags(), 0);
        assert_eq!(w.inventory_counters()[0], before - 73);
        assert_eq!(w.npc_gold(&mut r.vfs, &npc).unwrap(), starting_gold + 73);
        assert_eq!(
            w.inspect_item_owner(&mut r.vfs, &staff).unwrap()["current"]["kind"],
            "player"
        );
        let key = w.actor_order(id).unwrap();
        r.resolve_skill(&mut w, 5, abilities::Aim::Object(key))
            .unwrap();
        assert!(!r.contents(&w, Some(&npc)).unwrap().paperdoll_available);
        let planted_item = grant(&mut r, &mut w, 15199, 1).remove(0);
        w.cache.inventory.character.basic_skills[5] = 3 << 6;
        w.cache.inventory.skill_random = serde_json::from_str("1630").unwrap();
        let failed = r
            .transfer(&mut w, &planted_item, "player", &npc, None)
            .unwrap();
        assert_eq!(
            (
                failed["success"].as_bool(),
                failed["critical"].as_bool(),
                failed["detected"].as_bool()
            ),
            (Some(false), Some(true), Some(false))
        );
        w.cache.inventory.character.basic_skills[5] = 5 | (1 << 6);
        w.cache.inventory.skill_random = serde_json::from_str("8703").unwrap();
        assert_eq!(
            r.transfer(&mut w, &planted_item, "player", &npc, None)
                .unwrap()["critical"],
            true
        );
        assert!(r.contents(&w, Some(&npc)).unwrap().paperdoll_available);
        w.cache.inventory.character.basic_skills[5] = 1 << 6;
        w.cache.inventory.skill_random = serde_json::from_str("700").unwrap();
        let failed = r
            .transfer(&mut w, &planted_item, &npc, "player", None)
            .unwrap();
        assert_eq!(
            (
                failed["success"].as_bool(),
                failed["critical"].as_bool(),
                failed["detected"].as_bool()
            ),
            (Some(false), Some(false), Some(false))
        );
        w.cache.inventory.skill_random = serde_json::from_str("1630").unwrap();
        let failed = r
            .transfer(&mut w, &planted_item, &npc, "player", None)
            .unwrap();
        assert_eq!(
            (failed["success"].as_bool(), failed["detected"].as_bool()),
            (Some(false), Some(true))
        );
        assert!(!w.pick_pocket_open());
        assert_eq!(w.cache.inventory.combat.provoked, [id]);
        let (w, mut r) = npc::tests::campaign_at(adjacent, Some(&w));
        assert_eq!(
            w.cache.inventory.state.changes[&parse_id(&planted_item).unwrap()].place,
            Place::Owned(w.actor_owner(id))
        );
        assert_eq!(w.npc_gold(&mut r.vfs, &npc).unwrap(), starting_gold + 73);
    }

    #[test]
    #[ignore = "requires installed bandages and the Shrouded Hills bridge"]
    fn installed_fate_healing_and_pickpocket_commit_through_item_actions() {
        let tile = (90106, 84189);
        let (mut w, mut r) = npc::tests::campaign_at(tile, None);
        let key = grant(&mut r, &mut w, 15199, 1).remove(0);
        let item = parse_id(&key).unwrap();
        let charges = w.cache.inventory.state.changes[&item]
            .item
            .stats
            .uses_remaining;
        w.cache.inventory.character.base[20] = 3;
        w.cache.inventory.character.health_damage = 5;
        w.cache.inventory.character.critter_flags |= 0x80;
        w.cache.inventory.character.scars = 2;
        w.set_fate(Fate::Heal, true).unwrap();
        r.use_backpack_item(&mut w, &key, true).unwrap();
        assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
        assert_eq!(w.ability.last.as_ref().unwrap()["critical"], true);
        assert_eq!(w.cache.inventory.character.health_damage, 4);
        assert_eq!(w.cache.inventory.character.critter_flags & 0x80, 0);
        assert_eq!(w.cache.inventory.character.scars, 1);
        assert_eq!(w.fate_flags(), 0);
        let (mut w, mut r) = npc::tests::campaign_at(tile, Some(&w));
        assert_eq!(
            w.cache.inventory.state.changes[&item]
                .item
                .stats
                .uses_remaining,
            charges - 1
        );

        let animal = w
            .cache
            .ordered
            .iter()
            .find_map(|r| {
                let (n, _) = w.cache.npc(r.key)?;
                (w.npc_sheet(n.id).ok()?.0.critter_flags & 8 != 0).then_some(r.key)
            })
            .expect("bridge animal");
        assert_eq!(
            r.resolve_skill(&mut w, 5, abilities::Aim::Object(animal))
                .unwrap_err(),
            "You cannot pickpocket this creature"
        );
        let id = npc::tests::actors(&w, crate::content::script::Event::Dialogue, 1041)[0];
        let actor = w.actor_order(id).unwrap();
        let (_, from) = w.cache.npc(actor).unwrap();
        w.relocate_actor(id, Some(actor), from, (tile.0 + 1, tile.1));
        w.cache.activate(&w.cache.active.clone());
        let actor = w.actor_order(id).unwrap();
        w.cache.inventory.character.basic_skills[5] = 1;
        r.activate_skill(&mut w, 5).unwrap();
        r.resolve_skill(&mut w, 5, abilities::Aim::Object(actor))
            .unwrap();
        // This PC is within dialogue range, one step short of item transfer range.
        let target_tile = (tile.0 + 1, tile.1);
        let farther = (0..8)
            .find_map(|dir| {
                let pc = collision::step(tile, dir, |t| {
                    SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, t)
                })?;
                (pc.0
                    .abs_diff(target_tile.0)
                    .max(pc.1.abs_diff(target_tile.1))
                    == 2)
                    .then_some(pc)
            })
            .expect("walkable bridge approach");
        w.cache.player.as_mut().unwrap().relocate(farther);
        for (from, to) in [
            ("player".to_string(), id.key()),
            (id.key(), "player".to_string()),
        ] {
            w.set_fate(Fate::PickPocket, true).unwrap();
            assert!(r.transfer(&mut w, &key, &to, &from, None).is_err());
            assert!(Fate::PickPocket.active(w.fate_flags()));
            let mut result = r.transfer(&mut w, &key, &from, &to, None).unwrap();
            if from == "player" {
                assert_eq!(result["approaching"], true);
                assert!(Fate::PickPocket.active(w.fate_flags()));
                w.cancel_player_route();
                assert!(!r.resolve_targeted_action(&mut w, Duration::ZERO));
                assert_eq!(
                    r.transfer(&mut w, &key, &from, &to, None).unwrap()["approaching"],
                    true
                );
                for sec in 0..10 {
                    w.advance_player(Duration::from_secs(sec), None);
                    if r.resolve_targeted_action(&mut w, Duration::from_secs(sec)) {
                        break;
                    }
                }
                result = w.ability.last.clone().expect("adjacent transfer completed");
            }
            assert_eq!(result["critical"], true);
            assert_eq!(w.fate_flags(), 0);
        }
    }

    #[test]
    #[ignore = "requires installed original game data"]
    fn installed_hotkey_targeted_tools_and_devices() {
        let tile = (111952, 96855);
        let (mut w, mut r) = crate::content::world::npc::tests::campaign_at(tile, None);
        let grave = parse_id("2:1730a11e9059f149be4740731afd952a").unwrap();
        let key = w.cache.ordered.iter().find(|row| matches!(w.cache.target(row.key).map(|t| &t.action),Some(interaction::Action::Container(id)) if *id == grave)).unwrap().key;
        let shovel = grant(&mut r, &mut w, 15146, 1).remove(0);
        r.assign_hotkey(&mut w, 9, None, Some(&shovel)).unwrap();
        r.activate_hotkey(&mut w, 9, false).unwrap();
        w.ability.request = Some((abilities::Aim::Object(key), w.ability.selected.unwrap()));
        r.resolve_targeted_action(&mut w, Duration::ZERO);
        assert_eq!(
            w.cache
                .scripts
                .replacements
                .get(&grave.key())
                .and_then(|m| m.get(&crate::content::script::Event::Use)),
            Some(&2943),
            "{:?}",
            w.ability.last
        );
        let (w, mut r) = crate::content::world::npc::tests::campaign_at(tile, Some(&w));
        assert_eq!(w.cache.inventory.container_art[&grave].0 >> 19 & 511, 9);
        assert_eq!(
            w.records(&mut r.vfs)
                .container(grave)
                .unwrap()
                .on_use
                .unwrap()
                .unwrap()
                .0
                .script,
            2943
        );
        let (mut w, mut r) =
            crate::content::world::npc::tests::scene_at("5011", Some((80, 102)), None);
        for proto in [15104, 15152, 15229, 15154] {
            let item = grant(&mut r, &mut w, proto, 1).remove(0);
            r.assign_hotkey(&mut w, 0, None, Some(&item)).unwrap();
            r.activate_hotkey(&mut w, 0, false).unwrap();
            let method = w.ability.selected.unwrap();
            if proto == 15104 {
                assert!(matches!(method, abilities::Method::PickLocks(_)));
                w.cancel_ability();
                continue;
            }
            assert!(matches!(method, abilities::Method::Explosive(_)));
            // The same pending request that native targeting hands to the resolver.
            w.ability.request = Some((abilities::Aim::Tile((80, 102)), method));
            r.resolve_targeted_action(&mut w, Duration::ZERO);
            assert!(w.hotkeys()[0].is_none(), "{:?}", w.ability.last);
            assert_eq!(
                w.cache.inventory.state.changes[&parse_id(&item).unwrap()].place,
                Place::Consumed
            );
        }
    }
}
