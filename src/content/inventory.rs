//! Session ownership and placement for original items.
use super::{
    Source,
    art::FrameCache,
    character::EquipmentSlot,
    diagnostics, load_mes,
    mobile::{item_art_entry, population::Effective},
};
use crate::{
    sector::objects::{ItemStats, OriginalId},
    vfs::Vfs,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Tile = (u32, u32);
pub(super) const COLUMNS: usize = 10;
pub(super) const PLAYER_ROWS: usize = 12;
pub(super) const HOTKEY_START: usize = 2000;
pub const HOTKEY_COUNT: usize = 10;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HotkeyAbility {
    Spell(usize),
    Skill(usize),
}
pub(super) const CONTAINER_ROWS: usize = 96;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(super) enum Owner {
    Player,
    Container(String, OriginalId),
    OriginalObject(String, OriginalId),
}

impl Owner {
    pub fn key(&self) -> String {
        match self {
            Self::Player => "player".into(),
            Self::Container(_, id) | Self::OriginalObject(_, id) => id.key(),
        }
    }

    pub fn rows(&self) -> usize {
        match self {
            Self::Player => PLAYER_ROWS,
            Self::Container(..) => CONTAINER_ROWS,
            Self::OriginalObject(..) => PLAYER_ROWS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Place {
    Ground(String, Tile),
    Owned(Owner),
    Equipped(EquipmentSlot),
    WornBy(String, OriginalId, EquipmentSlot),
    Merged(OriginalId),
    Keyring(OriginalId),
    Spent,
    Consumed,
    Retired,
}

impl Place {
    pub fn report(&self) -> Value {
        match self {
            Self::Owned(Owner::Player) => json!({"kind":"player"}),
            Self::Owned(Owner::Container(map, id)) => {
                json!({"kind":"container","map":map,"id":id.key()})
            }
            Self::Owned(Owner::OriginalObject(map, id)) => {
                json!({"kind":"original_object","map":map,"id":id.key()})
            }
            Self::WornBy(map, id, slot) => {
                json!({"kind":"equipped","map":map,"owner":id.key(),"slot":slot})
            }
            Self::Equipped(slot) => json!({"kind":"equipped","slot":slot}),
            Self::Retired => json!({"kind":"restocked"}),
            Self::Spent => json!({"kind":"spent"}),
            Self::Consumed => json!({"kind":"consumed"}),
            Self::Merged(id) => json!({"kind":"merged","into":id.key()}),
            Self::Keyring(id) => json!({"kind":"keyring","id":id.key()}),
            Self::Ground(map, tile) => json!({"kind":"world","map":map,"tile":tile}),
        }
    }
}

#[derive(Clone)]
pub(super) struct Footprint {
    pub cells: [usize; 2],
    pub source: Option<Source>,
    pub fallback_reason: Option<String>,
}

impl Footprint {
    pub fn load(vfs: &mut Vfs, cache: &mut FrameCache, art: Option<u32>) -> Self {
        let frame = inventory_frame(vfs, cache, art);
        match frame {
            Ok(frame) => Self {
                cells: [
                    frame.decoded.frame.width.div_ceil(32) as usize,
                    frame.decoded.frame.height.div_ceil(32) as usize,
                ],
                source: Some(frame.source.clone()),
                fallback_reason: None,
            },
            // CE item_inv_icon_size uses a single cell when ART lookup fails.
            Err(error) => Self {
                cells: [1, 1],
                source: None,
                fallback_reason: Some(error.to_string()),
            },
        }
    }
}

pub(super) fn inventory_frame(
    vfs: &mut Vfs,
    cache: &mut FrameCache,
    art: Option<u32>,
) -> Result<std::sync::Arc<super::art::LoadedFrame>, Box<dyn std::error::Error>> {
    let id = art
        .filter(|id| id >> 28 == 6)
        .ok_or("Missing or unsupported item inventory ART ID")?;
    let table = match (id >> 12) & 3 {
        0 => "art/item/item_ground.mes",
        1 => "art/item/item_inven.mes",
        2 => "art/item/item_paper.mes",
        _ => "art/item/item_schematic.mes",
    };
    let names = load_mes(vfs, table)?;
    let name = names
        .mes
        .get(item_art_entry(id))
        .ok_or("Missing item ART table entry")?;
    let name = crate::resource_path::normalize(name.trim())?;
    if name.contains('/') || !name.ends_with(".art") {
        return Err("Invalid item ART name".into());
    }
    cache.load(
        vfs,
        &format!("art/item/{name}"),
        0,
        ((id >> 4) & 3) as u8,
        false,
    )
}

#[derive(Clone)]
pub(super) struct Item {
    pub id: OriginalId,
    pub category: u32,
    pub description: Option<u32>,
    pub prototype: u32,
    pub instance_source: Source,
    pub prototype_source: Source,
    pub origin_map: String,
    pub original: Place,
    pub authored_slot: Option<i32>,
    /// Arrival order among this critter's keys and rings, independent of grid sorting.
    pub key_order: Option<u64>,
    pub inventory_art: Option<u32>,
    pub footprint: Footprint,
    pub effective: Effective,
    pub flags: u32,
    pub scripted: bool,
    pub opens_document: bool,
    pub carry: Option<crate::content::script::CarryEffect>,
    pub insert_stat: Option<u8>,
    pub stats: ItemStats,
    pub generated: bool,
}

impl Item {
    pub fn use_is_throw(&self) -> bool {
        self.flags & 0x10000 != 0
    }

    pub fn set_off(&mut self, off: bool) {
        if let Some(flags) = self.effective.flags.value()
            && (flags & 2 != 0) != off
        {
            self.effective.flags =
                super::mobile::population::Property::Instance((flags & !2) | (u32::from(off) << 1));
        }
    }

    pub fn identified(&self) -> bool {
        self.stats.complexity.unwrap_or_default() <= 0 || self.flags & 1 != 0
    }

    pub fn identify(&mut self) {
        self.flags |= 1;
    }

    pub fn broken(&self) -> bool {
        self.inventory_art
            .is_some_and(|v| v >> 28 == 6 && v & 0x400 != 0)
    }
    pub fn set_broken(&mut self) {
        self.set_broken_art(true);
        self.stats.hp[2] = 0;
    }
    pub fn set_broken_art(&mut self, broken: bool) {
        let update = |id| (id & !0x400) | (u32::from(broken) << 10);
        self.inventory_art = self
            .inventory_art
            .map(|id| if id >> 28 == 6 { update(id) } else { id });
        if let Some(id) = self.effective.current_art.value().filter(|v| v >> 28 == 6) {
            self.effective.current_art = super::mobile::population::Property::Instance(update(id));
        }
    }

    pub fn maximum_hp(&self) -> i32 {
        self.stats.hp[0].saturating_add(self.stats.hp[1]).max(0)
    }

    pub fn repair_points(&self, effectiveness: i32) -> i32 {
        let points = i64::from(self.maximum_hp()) * i64::from(effectiveness) / 100;
        (points as i32).max(i32::from(effectiveness > 0))
    }

    // CE SKILL_REPAIR uses the original maximum for both the restored
    // points and the permanent wear. Only a master clears broken art.
    pub fn apply_repair(&mut self, points: i32, training: u32, critical_miss: bool) {
        let percent = match training {
            0 => 10,
            1 => 5,
            2 => 1,
            _ if self.broken() => {
                self.set_broken_art(false);
                5
            }
            _ => i64::from(critical_miss),
        };
        let wear = i64::from(self.maximum_hp()) * percent / 100;
        self.stats.hp[1] = self.stats.hp[1].saturating_sub(wear as i32);
        self.stats.hp[2] = self.stats.hp[2].saturating_sub(points).max(0);
    }

    pub fn worth(&self) -> i32 {
        if !self.identified() {
            300
        } else {
            self.stats.worth.max(2)
        }
    }

    pub fn resolve_scripts(&mut self, vfs: &mut crate::vfs::Vfs) {
        if self.category == 14
            && let Some(id) = self.effective.appearance.use_script.filter(|&s| s > 0)
        {
            self.opens_document = crate::content::script::Script::load(vfs, id)
                .is_ok_and(|s| s.code().opens_document());
        }
        if !self.stats.other_inventory_events
            && self.stats.carry_scripts.iter().all(|(id, _)| *id != 0)
        {
            match crate::content::script::CarryEffect::load(vfs, self.stats.carry_scripts) {
                Ok(effect) => {
                    self.carry = Some(effect);
                    self.scripted = false;
                }
                Err(error) => eprintln!("Item {}: {error}", self.prototype),
            }
        }
    }
    /// CE sfx_item_sound maps object materials to pickup and drop sound IDs.
    pub fn handling_sound(&self, pickup: bool, aptitude: i32) -> i32 {
        let offset = if self.stats.unknown_description == Some(9056) {
            8
        } else {
            match self.effective.appearance.material {
                Some(0 | 1) => 3,
                Some(2 | 3) => 4,
                Some(5) if self.weight(aptitude) > 2000 => 2,
                Some(5 | 11) => 1,
                Some(6) => 5,
                Some(7) => 6,
                Some(9) => 7,
                _ => 0,
            }
        };
        (if pickup { 5950 } else { 5960 }) + offset
    }

    pub fn weight(&self, aptitude: i32) -> i64 {
        if self.category == 8 {
            return 0;
        }
        let quantity = if self.category == 6 {
            self.stats.quantity.unwrap_or_default() / 4
        } else {
            1
        };
        // Bound malformed negative weights and keep even extreme wire values representable.
        (i64::from(self.stats.weight.unwrap_or_default())
            + self.stats.adjust_magic(self.stats.magic_weight, aptitude))
        .clamp(0, i64::from(i32::MAX))
            * i64::from(quantity)
    }

    /// CE item_weapon_min_strength. A shield occupies the off hand, including a held item.
    pub fn weapon_min_strength(&self, aptitude: i32, shield: bool) -> Option<i32> {
        if self.category != 5 {
            return None;
        }
        let flags = self.stats.equipment_flags.unwrap_or_default();
        let hands = match (flags & 0x0c, shield) {
            (4, true) => 4,
            (0, false) => -2,
            _ => 0,
        };
        Some(
            self.stats
                .weapon_min_strength
                .unwrap_or_default()
                .saturating_add(
                    self.stats
                        .adjust_magic(Some(self.stats.magic_strength), aptitude)
                        as i32,
                )
                .saturating_add(hands),
        )
    }

    pub fn same_stack(&self, other: &Self) -> bool {
        self.identified() == other.identified() && self.same_stack_type(other)
    }

    // Historical merges remain valid if the surviving stack is subsequently identified.
    pub fn same_stack_type(&self, other: &Self) -> bool {
        matches!(self.category, 6 | 8)
            && self.category == other.category
            && self.prototype == other.prototype
            && self.stats.ammo_type == other.stats.ammo_type
            && self.stats.quantity.is_some()
            && other.stats.quantity.is_some()
    }

    pub fn report(&self, place: &Place, slot: Option<usize>) -> Value {
        json!({
            "id":self.id.key(),"category":crate::sector::objects::category_name(self.category),
            "prototype":self.prototype,"origin_map":self.origin_map,"generated":self.generated,
            "quantity":self.stats.quantity, "ammo_type":self.stats.ammo_type,
            "item_statistics":self.stats, "identified":self.identified(),
            "instance_source":diagnostics::source(&self.instance_source),
            "prototype_source":diagnostics::source(&self.prototype_source),
            "durability":{"maximum":self.stats.hp[0].saturating_add(self.stats.hp[1]),"damage":self.stats.hp[2],"broken":self.broken()},
            "original":self.original.report(),"current":place.report(),
            "authored_slot":self.authored_slot,"slot":slot,
            "footprint":self.footprint.cells,"inventory_art":self.inventory_art,
            "footprint_source":self.footprint.source.as_ref().map(diagnostics::source),
            "footprint_fallback":self.footprint.fallback_reason,
        })
    }
}

/// Only a recipient's insertion restrictions allow a scripted gift to fall
/// back to the world. Resource, ownership and callback failures stay errors.
#[derive(Debug)]
pub(super) enum PlacementError {
    CannotInsert(&'static str),
    Rejected(String),
}

impl From<String> for PlacementError {
    fn from(reason: String) -> Self {
        Self::Rejected(reason)
    }
}

impl From<&str> for PlacementError {
    fn from(reason: &str) -> Self {
        Self::Rejected(reason.to_owned())
    }
}

impl From<PlacementError> for String {
    fn from(error: PlacementError) -> Self {
        match error {
            PlacementError::CannotInsert(reason) => reason.to_owned(),
            PlacementError::Rejected(reason) => reason,
        }
    }
}

impl std::fmt::Display for PlacementError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::CannotInsert(reason) => reason,
            Self::Rejected(reason) => reason,
        })
    }
}

impl std::error::Error for PlacementError {}

#[derive(Clone, Default)]
pub(super) struct Grid {
    pub items: BTreeMap<OriginalId, (usize, [usize; 2])>,
}

impl Grid {
    pub fn contains_cell(&self, id: OriginalId, slot: usize) -> bool {
        self.items
            .get(&id)
            .is_some_and(|&(start, [width, height])| {
                (start / COLUMNS..start / COLUMNS + height).contains(&(slot / COLUMNS))
                    && (start % COLUMNS..start % COLUMNS + width).contains(&(slot % COLUMNS))
            })
    }

    pub fn fit(
        &self,
        id: OriginalId,
        [w, h]: [usize; 2],
        rows: usize,
        requested: Option<usize>,
    ) -> Option<usize> {
        self.fit_ordered(id, [w, h], rows, requested, false)
    }

    pub fn fit_ordered(
        &self,
        id: OriginalId,
        [w, h]: [usize; 2],
        rows: usize,
        requested: Option<usize>,
        vertical: bool,
    ) -> Option<usize> {
        if w == 0 || h == 0 || w > COLUMNS || h > rows {
            return None;
        }
        let free = |slot: usize| {
            let (x, y) = (slot % COLUMNS, slot / COLUMNS);
            x + w <= COLUMNS
                && y <= rows - h
                && self.items.iter().all(|(other, &(occupied, [ow, oh]))| {
                    let (ox, oy) = (occupied % COLUMNS, occupied / COLUMNS);
                    *other == id || x + w <= ox || ox + ow <= x || y + h <= oy || oy + oh <= y
                })
        };
        match requested {
            Some(slot) => free(slot).then_some(slot),
            None => (0..rows * COLUMNS)
                .map(|index| {
                    if vertical {
                        index % rows * COLUMNS + index / rows
                    } else {
                        index
                    }
                })
                .find(|&slot| free(slot)),
        }
    }
}

#[derive(Clone)]
pub(super) struct Change {
    pub item: Item,
    pub place: Place,
    pub slot: Option<usize>,
    pub order: usize,
}

impl Change {
    pub fn hotkey(&self) -> Option<usize> {
        (self.place == Place::Owned(Owner::Player))
            .then_some(self.slot)
            .flatten()?
            .checked_sub(HOTKEY_START)
            .filter(|&n| n < HOTKEY_COUNT)
    }

    pub fn backpack_copy(&self, prototype: u32) -> bool {
        self.item.prototype == prototype
            && self.place == Place::Owned(Owner::Player)
            && self.slot.is_some_and(|s| s < COLUMNS * PLAYER_ROWS)
            && self.item.flags & 0x10 == 0
    }
}

#[derive(Clone, Default)]
pub(super) struct State {
    pub hotkeys: [Option<HotkeyAbility>; HOTKEY_COUNT],
    pub changes: BTreeMap<OriginalId, Change>,
    // Original items can be appraised in place before their first inventory transaction.
    pub identified_originals: BTreeMap<String, BTreeSet<OriginalId>>,
    pub spent_sources: BTreeMap<String, BTreeSet<OriginalId>>,
    pub next_generated: u64,
}

impl State {
    pub fn place<'a>(&'a self, item: &'a Item) -> &'a Place {
        self.changes
            .get(&item.id)
            .map_or(&item.original, |change| &change.place)
    }

    pub fn relocate(
        &mut self,
        item: Item,
        destination: Place,
        grid: Option<(&Grid, Option<usize>)>,
    ) -> Result<Value, PlacementError> {
        let slot = match (&destination, grid) {
            (Place::Owned(owner), Some((grid, requested))) => Some(
                grid.fit(item.id, item.footprint.cells, owner.rows(), requested)
                    .ok_or(PlacementError::CannotInsert(
                        "Item does not fit in the requested destination",
                    ))?,
            ),
            (Place::Ground(..), None) => None,
            _ => return Err("Invalid inventory destination".into()),
        };
        let result = json!({
            "id":item.id.key(),"from":self.place(&item).report(),"to":destination.report(),
            "slot":slot,"footprint":item.footprint.cells,"quantity":item.stats.quantity,
        });
        self.put(item, destination, slot);
        Ok(result)
    }

    pub fn next_item_counter(&self) -> Result<u64, &'static str> {
        self.next_generated
            .checked_add(1)
            .filter(|&n| n <= usize::MAX as u64 / 2 - 2)
            .ok_or("Generated object identities exhausted")
    }

    pub fn generated_id(&self) -> OriginalId {
        let mut payload = [0; 16];
        payload[..8].copy_from_slice(&self.next_generated.to_le_bytes());
        OriginalId {
            kind: u16::MAX,
            payload,
        }
    }

    pub fn put(&mut self, mut item: Item, destination: Place, slot: Option<usize>) {
        if let Some(ids) = self.identified_originals.get_mut(&item.origin_map)
            && ids.remove(&item.id)
        {
            if ids.is_empty() {
                self.identified_originals.remove(&item.origin_map);
            }
            item.identify();
        }
        if destination == Place::Consumed
            && let Some(index) = self.changes.get(&item.id).and_then(Change::hotkey)
            && let Some(next) = self
                .changes
                .values_mut()
                .filter(|c| c.backpack_copy(item.prototype))
                .min_by_key(|c| (c.slot, c.order))
        {
            next.slot = Some(HOTKEY_START + index);
        }
        let order = self
            .changes
            .get(&item.id)
            .map_or(self.changes.len(), |change| change.order);
        self.changes.insert(
            item.id,
            Change {
                item,
                place: destination,
                slot,
                order,
            },
        );
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    fn id(n: u8) -> OriginalId {
        OriginalId {
            kind: 2,
            payload: [n; 16],
        }
    }

    #[test]
    fn rectangular_placement_checks_edges_overlap_and_capacity() {
        let mut grid = Grid::default();
        let rows = PLAYER_ROWS;
        assert_eq!(grid.fit(id(1), [2, 2], rows, Some(9)), None);
        assert_eq!(grid.fit(id(1), [2, 2], rows, Some(110)), None);
        assert_eq!(grid.fit(id(1), [2, 2], rows, Some(108)), Some(108));
        grid.items.insert(id(1), (0, [2, 2]));
        assert_eq!(grid.fit_ordered(id(2), [2, 2], rows, None, true), Some(20));
        assert_eq!(grid.fit(id(2), [1, 1], rows, Some(11)), None);
        assert_eq!(grid.fit(id(2), [2, 2], rows, None), Some(2));
        assert_eq!(grid.fit(id(1), [2, 2], rows, Some(1)), Some(1));
        grid.items.insert(id(1), (0, [COLUMNS, rows]));
        assert_eq!(grid.fit(id(2), [1, 1], rows, None), None);
        assert_eq!(grid.fit(id(2), [1, 1], CONTAINER_ROWS, None), Some(120));
    }

    pub(in crate::content) fn fixture_item(id: OriginalId, prototype: u32, category: u32) -> Item {
        let source = Source {
            virtual_path: "fixture".into(),
            mount_id: crate::vfs::MountId::GENERATED,
            mount_path: Default::default(),
            loose_path: None,
            storage: crate::vfs::Storage::Loose,
            mod_id: None,
        };
        Item {
            id,
            category,
            description: None,
            prototype,
            instance_source: source.clone(),
            prototype_source: source,
            origin_map: String::new(),
            original: Place::Owned(Owner::Player),
            authored_slot: None,
            key_order: None,
            inventory_art: None,
            footprint: Footprint {
                cells: [1, 1],
                source: None,
                fallback_reason: None,
            },
            effective: Effective::new(
                &crate::sector::objects::Instance::from_prototype(id, prototype, category),
                None,
            ),
            flags: 0,
            scripted: false,
            opens_document: false,
            carry: None,
            insert_stat: None,
            stats: ItemStats::default(),
            generated: false,
        }
    }

    #[test]
    fn identification_changes_only_the_appraised_stack() {
        let mut item = fixture_item(id(1), 123, 6);
        item.stats.quantity = Some(2);
        item.stats.worth = 525;
        for complexity in [0, -20] {
            item.stats.complexity = Some(complexity);
            assert!(item.identified());
            assert_eq!(item.worth(), 525);
        }
        item.stats.complexity = Some(20);
        let mut state = State::default();
        state
            .identified_originals
            .entry(item.origin_map.clone())
            .or_default()
            .insert(item.id);
        assert_eq!(item.worth(), 300);
        state.put(item.clone(), Place::Owned(Owner::Player), Some(0));
        assert!(state.identified_originals.is_empty());
        let known = &state.changes[&item.id].item;
        assert_eq!(known.worth(), 525);
        assert!(!known.same_stack(&item));
        assert!(known.same_stack_type(&item));
        item.identify();
        assert!(known.same_stack(&item));
    }

    #[test]
    fn hotkey_replenishes_only_from_carried_copies_and_preserves_instance_state() {
        let mut item = fixture_item(id(1), 123, 9);
        let mut state = State::default();
        let owner = Place::Owned(Owner::Player);
        state.put(item.clone(), owner.clone(), Some(HOTKEY_START + 9));
        item.id = id(2);
        state.put(
            item.clone(),
            Place::Owned(Owner::Container("test".into(), id(6))),
            Some(0),
        );
        item.id = id(3);
        item.stats.hp[2] = 7;
        state.put(item.clone(), owner.clone(), Some(25));
        item.id = id(4);
        item.prototype = 124;
        state.put(item, owner.clone(), Some(4));
        state.put(state.changes[&id(1)].item.clone(), Place::Consumed, None);
        let replacement = &state.changes[&id(3)];
        assert_eq!(
            (replacement.hotkey(), replacement.item.stats.hp[2]),
            (Some(9), 7)
        );
        state.put(replacement.item.clone(), Place::Consumed, None);
        assert!(state.changes.values().all(|c| c.hotkey().is_none()));
        assert_eq!(state.changes[&id(4)].slot, Some(4));
        assert_eq!(state.changes[&id(2)].slot, Some(0));
    }
}
