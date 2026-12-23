//! Connect session inventory to original map records and world presentation.
use super::super::character::{Character, CharacterStatistics, Encumbrance, EquipmentSlot, Rules};
use super::super::inventory::{
    COLUMNS, Footprint, Grid, Item, Owner, Place, PlacementError, State, Tile,
};
use super::super::player::Appearance;
use super::super::read_bounded;
use crate::content::fate::Fate;
use crate::content::script;
use crate::sector::objects::ItemStats;

pub(super) mod casting;
pub(super) mod combat;
mod fate_skills;
pub use casting::follower::PartyPortrait;
pub(super) use fate_skills::Theft;
mod crafting;
pub use crafting::{SchematicComponent, SchematicSource};
mod creation;
mod debris;
pub(super) use debris::junk_pile;
mod developer;
mod equipment;
pub use equipment::WeaponResource;
mod examine;
pub use examine::{ItemExamination, NpcExamination};
mod hotkeys;
mod keyring;
use crate::content::inventory::HOTKEY_START;
pub use crate::content::inventory::{HOTKEY_COUNT, HotkeyAbility};
pub use creation::{CreationBuild, CreationCatalog};
pub use hotkeys::{ACTIVE_SKILLS, Hotkey};
pub(super) mod rest;
mod save;
mod stock;
pub(super) mod trade;
pub(super) mod traps;
pub(super) mod use_action;
use super::*;
use crate::prototype::MAX_PROTOTYPE_BYTES;
use crate::sector::objects::{self, FieldValue, OriginalId};
use mobile::population::{Effective, Index, Prototypes};
pub use save::Objects;
use serde_json::{Value, json};

const ITEM_NO_DISPLAY: u32 = 0x10;
const ITEM_NO_DROP: u32 = 0x20;
const ITEM_NO_DECAY: u32 = 0x20000;
const OCOF_INVEN_SPAWN_ONCE: u32 = 0x200;
// Destroyed, off, hidden or extinct.
const UNAVAILABLE: u32 = 0x0080_0303;
const CLICK_THROUGH: u32 = 0x800;

#[derive(Default)]
pub(super) struct Session {
    origin_indices: BTreeMap<String, Arc<std::sync::OnceLock<Index>>>,
    pub(super) combat: combat::Combat,
    difficulty: crate::content::Difficulty,
    wielded: BTreeMap<OriginalId, crate::content::script::WieldEffect>,
    purchases: Vec<crate::content::character::progression::Investment>,
    follower_purchases: Option<(
        OriginalId,
        Vec<crate::content::character::progression::Investment>,
    )>,
    game_second: u64,
    skill_random: crate::random::Random,
    loot_random: crate::random::Random,
    pub(super) magick: casting::State,
    encounter: casting::encounters::Schedule,
    recharges: BTreeMap<String, use_action::Recharge>,
    state: State,
    pub(super) container_art: BTreeMap<OriginalId, mobile::PropArt>,
    pub(super) scenery_art: BTreeMap<String, SceneryArtChanges>,
    pub(super) revision: u64,
    pub(super) character: Character,
    level_up_notice: crate::content::PrimaryButtonNotice,
    pub(super) pending_level_sounds: usize,
    pending_poison: i32,
    rules: Rules,
    accounts: trade::Accounts,
    restocks: stock::Events,
    ground: BTreeMap<OriginalId, GroundArt>,
    piles: BTreeMap<OriginalId, debris::Pile>,
    looting_all: bool,
    decay: BTreeMap<OriginalId, u64>,
    unlocked: BTreeMap<String, BTreeSet<OriginalId>>,
}

type SceneryArtChanges = BTreeMap<(u64, usize), mobile::PropArt>;

#[derive(Clone)]
struct GroundArt {
    asset: Arc<LoadedFrame>,
    flat: bool,
}

impl GroundArt {
    fn raster(&self, tile: Tile, reference: Tile, order: usize) -> Option<Raster> {
        let anchor = project_world_tile(tile, reference)?;
        let key = super::super::scenery::order(tile, (0, 0), self.flat, usize::MAX - 1 - order * 2);
        let mut raster = Raster::new((true, key), &self.asset, anchor);
        raster.object_light = ObjectLight::Point;
        within_overhang(raster.bounds, anchor).then_some(raster)
    }
}

// CE item.c sub_463340. A zero on either side takes precedence over the master code.
pub(super) fn key_matches(lock: i32, key: i32) -> bool {
    lock != 0 && key != 0 && (lock == key || lock == 1 || key == 1)
}

impl InteractiveWorld {
    pub fn level_up_notice(&self) -> bool {
        self.cache.inventory.level_up_notice.pending
    }

    /// Keep the returned handle while the editor is visible. Closing or replacing
    /// the HUD releases it, including when a follower's sheet is dismissed.
    #[must_use]
    pub fn open_character_sheet(&mut self, local_player: bool) -> Arc<()> {
        self.cache.inventory.level_up_notice.open(local_player)
    }

    // Resolve original key objects against current ownership once per route,
    // outside both the forward search and the reverse reachability probe.
    pub(super) fn npc_keys(&self, actor: OriginalId, following: bool) -> Vec<i32> {
        let mut keys = Vec::new();
        let state = &self.cache.inventory.state;
        let mut collect =
            |id| {
                let map = self.actor_origin(id);
                let index = if map == self.map {
                    self.mobile_index.get()
                } else {
                    self.cache
                        .inventory
                        .origin_indices
                        .get(map)
                        .and_then(|i| i.get())
                };
                if let Some(index) = index {
                    keys.extend(index.personal_keys(id).iter().filter_map(|(item, key)| {
                        (!state.changes.contains_key(item)).then_some(*key)
                    }));
                }
                let owner = self.actor_owner(id);
                keys.extend(
                    state
                        .changes
                        .values()
                        .filter(|c| matches!(&c.place, Place::Owned(o) if *o == owner))
                        .flat_map(|c| &c.item.stats.key_ids)
                        .copied(),
                );
            };
        collect(actor);
        if following {
            for id in self
                .cache
                .scripts
                .followers
                .keys()
                .filter_map(|s| parse_id(s).ok())
                .filter(|id| *id != actor)
            {
                collect(id);
            }
            keys.extend(
                state
                    .changes
                    .values()
                    .filter(|c| c.place == Place::Owned(Owner::Player))
                    .flat_map(|c| &c.item.stats.key_ids)
                    .copied(),
            );
        }
        keys
    }
}

impl Session {
    pub(super) fn restore_awards(&mut self, state: &script::State) {
        let rules = &self.rules.progression;
        self.rules.awards = state
            .blessings
            .iter()
            .filter_map(|a| rules.blessing_effects.get(&a.id))
            .chain(
                state
                    .actor_effects
                    .get("player")
                    .into_iter()
                    .flatten()
                    .filter_map(|(id, _)| rules.spell_effects.get(id)),
            )
            .chain(
                state
                    .curses
                    .iter()
                    .filter_map(|a| rules.curse_effects.get(&a.id)),
            )
            .cloned()
            .collect();
        self.magick.script_effects = state
            .actor_effects
            .iter()
            .filter_map(|(key, effects)| {
                Some((
                    parse_id(key).ok()?,
                    effects.iter().map(|(id, _)| *id).collect(),
                ))
            })
            .collect();
    }

    pub(super) fn update_awards(&mut self, next: &script::State, old: &script::State) -> bool {
        if next.blessings == old.blessings
            && next.curses == old.curses
            && next.actor_effects == old.actor_effects
        {
            return false;
        }
        let before = self.statistics();
        self.restore_awards(next);
        self.refresh_worn();
        let after = self.statistics();
        self.preserve_effect_vitals(None, &before, &after);
        self.revision += 1;
        true
    }

    fn gain_experience(&mut self, amount: i32) {
        let previous = self.character.base[17];
        self.character.gain_experience(amount, &self.rules);
        let gained = self.character.base[17] - previous;
        if gained > 0 {
            self.pending_level_sounds += gained as usize;
            self.level_up_notice.notify();
        }
    }

    pub(super) fn apply_quest_rewards(
        &mut self,
        ledger: &crate::content::quest::Ledger,
        previous: &crate::content::quest::Ledger,
    ) -> Result<(), String> {
        let amounts = ledger
            .new_completions(previous)
            .map(|id| self.rules.progression.quest_reward(id))
            .collect::<Result<Vec<_>, _>>()?;
        for (amount, alignment) in amounts {
            self.gain_experience(amount);
            self.character.base[19] =
                crate::content::character::progression::Alignment::Add(alignment)
                    .apply(self.character.base[19]);
            self.revision += 1;
        }
        Ok(())
    }

    pub(super) fn matching_key(&self, lock_id: i32) -> Option<OriginalId> {
        if lock_id == 0 {
            return None;
        }
        self.state.changes.values().find_map(|change| {
            (change.place == Place::Owned(Owner::Player)
                && change
                    .item
                    .stats
                    .key_ids
                    .iter()
                    .any(|&id| key_matches(lock_id, id)))
            .then_some(change.item.id)
        })
    }

    pub(super) fn hides_original(&self, map: &str, id: OriginalId) -> bool {
        self.state
            .changes
            .get(&id)
            .is_some_and(|change| change.item.origin_map == map)
    }

    pub(super) fn current(&self, map: &str, id: OriginalId) -> Option<&Place> {
        let change = self.state.changes.get(&id)?;
        (change.item.origin_map == map).then_some(&change.place)
    }
}

impl SectorCache {
    pub(super) fn can_reach_item(
        at: Tile,
        tile: Tile,
        cell: impl Fn(Tile) -> Option<collision::Cell>,
    ) -> bool {
        cell(tile).is_some()
            && (at == tile
                || [1u8, 3, 5, 7].into_iter().any(|dir| {
                    let (dx, dy) = collision::DIRECTIONS[usize::from(dir)];
                    at.0.checked_add_signed(dx) == Some(tile.0)
                        && at.1.checked_add_signed(dy) == Some(tile.1)
                        && cell(at).is_some_and(|c| !c.blocks_edge(dir))
                        && cell(tile).is_some_and(|c| !c.blocks_edge((dir + 4) % 8))
                }))
    }

    pub(super) fn project_inventory(&mut self) {
        self.dropped_targets.clear();
        if !self.inventory.container_art.is_empty() {
            for draw in &mut self.ordered {
                let sector = tile_sector_id((draw.key.1.2, draw.key.1.1));
                if let Some(interaction::Action::Container(id)) = self
                    .entries
                    .get(&sector)
                    .and_then(|s| s.0.interactions.get(&draw.key))
                    .map(|t| &t.action)
                    && let Some((_, art)) = self.inventory.container_art.get(id)
                {
                    draw.frame = art.clone();
                    draw.bounds = draw.frame_bounds(art);
                }
            }
        }
        if self.inventory.state.changes.is_empty() {
            return;
        }
        let Some((map, reference)) = &self.inventory_context else {
            return;
        };
        let inventory = &self.inventory;
        // Older saves recorded the transfers but left the emptied original
        // pile in place. Reconcile only piles whose authored items all moved.
        for (id, members) in self
            .active
            .iter()
            .flat_map(|s| &self.entries[s].0.authored_piles)
        {
            let object = destruction::ObjectId::Container(*id);
            if !members.is_empty()
                && !self.door_states.container_removed(*id)
                && members
                    .iter()
                    .all(|id| inventory.state.changes.contains_key(id))
            {
                let owner = Place::Owned(Owner::Container(map.clone(), *id));
                if !inventory.state.changes.values().any(|c| c.place == owner) {
                    self.door_states
                        .structures
                        .entry(object)
                        .or_default()
                        .busted = true;
                }
            }
        }
        self.ordered.retain(|draw| {
            let (_, (_, y, x, _, _, record, _)) = draw.key;
            let Some(index) = record.checked_sub(mobile_draw_slot(0)) else {
                return true;
            };
            self.entries
                .get(&tile_sector_id((x, y)))
                .and_then(|(sector, _)| sector.mobiles.get(index))
                .is_none_or(|object| !inventory.hides_original(map, object.id))
        });
        for (&id, pile) in &inventory.piles {
            if &pile.map == map && self.active.contains(&tile_sector_id(pile.container.tile)) {
                let seq = u64::from_le_bytes(id.payload[..8].try_into().unwrap()) as usize;
                if let Some(mut raster) = pile.art.raster(pile.container.tile, *reference, seq) {
                    raster.key.1.5 -= 1;
                    self.dropped_targets.insert(
                        raster.key,
                        interaction::Target {
                            tile: pile.container.tile,
                            action: interaction::Action::Container(id),
                        },
                    );
                    self.ordered.push(raster);
                }
            }
        }
        for (id, art) in &inventory.ground {
            let change = &inventory.state.changes[id];
            if let Place::Ground(at, tile) = &change.place
                && at == map
                && self.active.contains(&tile_sector_id(*tile))
                && let Some(raster) = art.raster(*tile, *reference, change.order)
            {
                self.dropped_targets.insert(
                    raster.key,
                    interaction::Target {
                        tile: *tile,
                        action: interaction::Action::Pickup(*id),
                    },
                );
                self.ordered.push(raster);
            }
        }
    }
}

struct Records<'a> {
    actors: Option<&'a Session>,
    scripts: Option<&'a crate::content::script::State>,
    vfs: &'a mut Vfs,
    map: &'a str,
    index: Option<&'a Index>,
    piles: Option<&'a BTreeMap<OriginalId, debris::Pile>>,
    spent_sources: Option<&'a BTreeSet<OriginalId>>,
    foreign: Option<&'a BTreeMap<String, Arc<std::sync::OnceLock<Index>>>>,
    frames: FrameCache,
    prototypes: Prototypes,
}

impl Records<'_> {
    fn index(&self) -> Result<&Index, String> {
        self.index
            .ok_or_else(|| "Original map object index is pending".into())
    }

    fn read(&mut self, id: OriginalId) -> Result<(super::super::Source, Vec<u8>), String> {
        let path = self
            .index()?
            .path(id)
            .ok_or_else(|| {
                format!(
                    "Original object {} is missing or ambiguous in this map",
                    id.key()
                )
            })?
            .to_owned();
        read_bounded(self.vfs, &path, MAX_PROTOTYPE_BYTES).map_err(|e| e.to_string())
    }

    fn item(&mut self, id: OriginalId, state: &State) -> Result<Item, String> {
        if let Some(change) = state.changes.get(&id) {
            return Ok(change.item.clone());
        }
        if self.index.is_none_or(|index| index.path(id).is_none())
            && let Some((map, index)) = self.foreign.into_iter().flatten().find_map(|(map, i)| {
                let index = i.get()?;
                index.owner(id).map(|_| (map, index))
            })
        {
            return save::records(self.vfs, map, Some(index)).item(id, state);
        }
        let (source, bytes) = self.read(id)?;
        let object = objects::decode_instance(&bytes).map_err(|e| e.to_string())?;
        if object.id != id || !(5..=14).contains(&object.category) {
            return Err("Original record is not the requested item".into());
        }
        let index = self.index()?;
        if index.conflicting_owner(id) {
            return Err("Conflicting original ownership".into());
        }
        let parent = index.owner(id).map(|owner| (owner, index.category(owner)));
        let key_order = if matches!(object.category, 11 | 12) {
            parent.and_then(|(owner, _)| index.inventory_position(owner, id))
        } else {
            None
        };
        let proto = self
            .prototypes
            .get(self.vfs, &object)
            .map_err(|e| e.to_string())?;
        let effective = Effective::new(&object, Some(&proto));
        let original = match parent {
            Some((owner, category)) => Place::Owned(match category {
                Some(2) => Owner::Container(self.map.to_owned(), owner),
                Some(_) => Owner::OriginalObject(self.map.to_owned(), owner),
                None => return Err("Unresolved original inventory owner".into()),
            }),
            None if effective
                .flags
                .value()
                .is_some_and(|flags| flags & 0x1000 == 0) =>
            {
                let tile = object
                    .tile()
                    .filter(|&tile| tile != (0, 0))
                    .ok_or("Unresolved original ground placement")?;
                Place::Ground(self.map.to_owned(), tile)
            }
            None => return Err("Unresolved original inventory owner".into()),
        };
        let field = |slot| object.field(slot).and_then(FieldValue::scalar);
        let inventory_art = field(70).or(proto.defaults.inventory_art);
        let mut item = Item {
            opens_document: false,
            carry: None,
            insert_stat: None,
            id,
            stats: ItemStats::resolve(&object, proto.defaults.item.as_deref()),
            generated: false,
            category: object.category,
            description: field(22).or(proto.defaults.description),
            prototype: object.prototype.0,
            instance_source: source,
            prototype_source: proto.source.clone(),
            origin_map: self.map.to_owned(),
            original,
            authored_slot: field(71).map(|n| n as i32),
            key_order,
            inventory_art,
            footprint: Footprint::load(self.vfs, &mut self.frames, inventory_art),
            effective,
            flags: field(64)
                .or(proto.defaults.subtype_flags)
                .ok_or("Unresolved item flags")?,
            scripted: object.field(31).map_or(
                proto.defaults.inventory_scripts,
                objects::has_inventory_scripts,
            ),
        };
        if state
            .identified_originals
            .get(self.map)
            .is_some_and(|ids| ids.contains(&id))
        {
            item.identify();
        }
        item.resolve_scripts(self.vfs);
        Ok(item)
    }

    fn container(&mut self, id: OriginalId) -> Result<Container, String> {
        if let Some(pile) = self
            .piles
            .and_then(|p| p.get(&id))
            .filter(|p| p.map == self.map)
        {
            return Ok(pile.container.clone());
        }
        let (source, bytes) = self.read(id)?;
        let object = objects::decode_instance(&bytes).map_err(|e| e.to_string())?;
        if object.id != id || object.category != 2 {
            return Err("Owner is not the requested original container".into());
        }
        let index = self.index()?;
        if index.conflicting_owner(id) || index.owner(id).is_some() {
            return Err("Original container placement is unresolved".into());
        }
        let members = index.members(id);
        let tile = object
            .tile()
            .filter(|&tile| tile != (0, 0))
            .ok_or("Unresolved container tile")?;
        let mut container = self.container_fields(object, source, tile, members)?;
        if self.spent_sources.is_some_and(|ids| ids.contains(&id)) {
            container.subtype_flags &= !OCOF_INVEN_SPAWN_ONCE;
            container.inventory_source = Some(0);
        }
        Ok(container)
    }

    fn container_fields(
        &mut self,
        object: objects::Instance,
        source: super::super::Source,
        tile: Tile,
        members: BTreeSet<OriginalId>,
    ) -> Result<Container, String> {
        let id = object.id;
        let proto = self
            .prototypes
            .get(self.vfs, &object)
            .map_err(|e| e.to_string())?;
        let effective = Effective::new(&object, Some(&proto));
        let flags = effective
            .flags
            .value()
            .ok_or("Unresolved container visibility flags")?;
        let subtype = |slot, default| object.field(slot).and_then(FieldValue::scalar).or(default);
        let scripts = object.field(31);
        let transfer = scripts.map_or(proto.defaults.transfer_script, |field| {
            objects::script_attachment(field, 32)
        });
        Ok(Container {
            tile,
            flags,
            sound_effect: effective
                .appearance
                .sound_effect
                .filter(|&id| id > 0 && id <= i32::MAX - 2),
            unlock: interaction::handler(
                self.vfs,
                &id.key(),
                super::super::script::Event::Unlock,
                effective.appearance.unlock_script.unwrap_or_default(),
                effective.appearance.unlock_local.unwrap_or_default(),
            ),
            on_use: interaction::handler(
                self.vfs,
                &id.key(),
                super::super::script::Event::Use,
                self.scripts
                    .and_then(|s| {
                        s.replacements
                            .get(&id.key())?
                            .get(&crate::content::script::Event::Use)
                    })
                    .copied()
                    .or(effective.appearance.use_script)
                    .unwrap_or_default(),
                effective.appearance.use_local.unwrap_or_default(),
            ),
            transfer: (transfer.0 > 0).then_some(transfer),
            key_id: effective
                .appearance
                .lock_key_id
                .ok_or("Missing container key field")?,
            notify: effective.appearance.lock_notify.unwrap_or_default(),
            difficulty: effective
                .appearance
                .lock_difficulty
                .ok_or("Missing container difficulty")?,
            prototype: object.prototype.0,
            subtype_flags: subtype(64, proto.defaults.subtype_flags)
                .ok_or("Unresolved container flags")?,
            inventory_source: subtype(69, proto.defaults.inventory_source),
            scripted: scripts.map_or(
                proto.defaults.container_inventory_scripts,
                objects::has_container_inventory_scripts,
            ),
            provenance: json!({
                "prototype":object.prototype.0,
                "instance_source":super::super::diagnostics::source(&source),
                "prototype_source":super::super::diagnostics::source(&proto.source),
            }),
            members,
        })
    }

    fn layout(
        &mut self,
        state: &State,
        owner: &Owner,
        container: Option<&Container>,
    ) -> Result<Layout, String> {
        if let Owner::OriginalObject(map, _) = owner
            && map != self.map
        {
            let index = self
                .foreign
                .and_then(|indices| indices.get(map))
                .and_then(|i| i.get())
                .ok_or("Follower origin index unavailable")?;
            return save::records(self.vfs, map, Some(index)).layout(state, owner, container);
        }
        let mut layout = Layout::default();
        let members = match owner {
            Owner::OriginalObject(_, id) if id.kind == u16::MAX => None,
            Owner::OriginalObject(map, id)
                if map == self.map && self.index()?.category(*id) == Some(16) =>
            {
                Some(self.index()?.members(*id))
            }
            Owner::OriginalObject(..) => return Err("Invalid NPC inventory owner".into()),
            _ => container.map(|c| c.members.clone()),
        };
        if let Some(members) = members {
            let mut originals = members
                .iter()
                .map(|&id| self.item(id, state))
                .collect::<Result<Vec<_>, _>>()?;
            // CE loot arrangement packs larger icons first, then scans rows.
            originals.sort_by_key(|item| {
                let [w, h] = item.footprint.cells;
                std::cmp::Reverse((h, w))
            });
            for item in originals {
                if item.original != Place::Owned(owner.clone()) {
                    return Err(format!(
                        "Inconsistent original container member {}",
                        item.id.key()
                    ));
                }
                if !item
                    .authored_slot
                    .is_some_and(|slot| matches!(slot, 1000..=1008 | 2000..=2009))
                {
                    let cells = item.footprint.cells;
                    let slot = layout
                        .grid
                        .fit(item.id, cells, owner.rows(), None)
                        .ok_or("Original container contents exceed spatial capacity")?;
                    layout.grid.items.insert(item.id, (slot, cells));
                }
                if !state.changes.contains_key(&item.id) {
                    layout.items.insert(item.id, item);
                }
            }
        }
        layout
            .grid
            .items
            .retain(|id, _| !state.changes.contains_key(id));
        for (&id, change) in &state.changes {
            if matches!(&change.place, Place::Owned(current) if current == owner) {
                let slot = change.slot.expect("owned items have a grid slot");
                if change.hotkey().is_none() {
                    layout
                        .grid
                        .items
                        .insert(id, (slot, change.item.footprint.cells));
                }
                layout.items.insert(id, change.item.clone());
            }
        }
        Ok(layout)
    }

    fn ground_art(
        &mut self,
        item: &Item,
        tile: Tile,
        reference: Tile,
    ) -> Result<GroundArt, String> {
        // CE object_drop clears the inventory flag and resets both offsets.
        let mut effective = item.effective;
        effective.appearance.offset_x = Some(0);
        effective.appearance.offset_y = Some(0);
        let frame = mobile::load_prop(
            self.vfs,
            &mut self.frames,
            &mut BTreeMap::new(),
            &effective,
            (item.category, tile),
            reference,
        )
        .map_err(|e| format!("Ground ART unavailable: {e}"))?;
        let art = GroundArt {
            asset: frame.asset,
            flat: frame.flat,
        };
        art.raster(tile, reference, 0)
            .ok_or("Ground ART exceeds sector overhang or projection bounds")?;
        Ok(art)
    }
}

#[derive(Clone)]
struct Container {
    tile: Tile,
    flags: u32,
    notify: i32,
    difficulty: i32,
    prototype: u32,
    subtype_flags: u32,
    key_id: i32,
    unlock: interaction::Handler,
    on_use: interaction::Handler,
    transfer: Option<(i32, script::Local)>,
    inventory_source: Option<u32>,
    scripted: bool,
    sound_effect: Option<i32>,
    provenance: Value,
    members: BTreeSet<OriginalId>,
}

impl Container {
    fn check_access(
        &self,
        world: &InteractiveWorld,
        id: OriginalId,
        hour: u8,
    ) -> Result<(), String> {
        self.check_open(world, id, hour)?;
        if let Some(trap) = self.trap() {
            if trap.state(&world.cache.scripts).armed() && world.open_scripted_container != Some(id)
            {
                return Err("The container's Use trap is armed".into());
            }
        } else if world.open_scripted_container != Some(id) {
            // Existing direct transfers may pass a pure Use check. A Use with
            // effects must first open the container through the gameplay operation.
            interaction::check_handler(
                &self.on_use,
                hour,
                &world.cache.scripts,
                self.tile,
                world.cache.player.as_ref().map(Player::tile),
            )
            .map_err(|_| "Open the container first")?;
        }
        if self.scripted {
            return Err("Container requires unsupported inventory scripts".into());
        }
        Ok(())
    }

    fn trap(&self) -> Option<traps::Trap> {
        traps::Trap::from_handler(&self.on_use, self.tile, self.flags, 0)
    }

    fn check_open(&self, world: &InteractiveWorld, id: OriginalId, hour: u8) -> Result<(), String> {
        if world.cache.door_states.container_removed(id) {
            return Err("Container has been destroyed".into());
        }
        let player = world
            .cache
            .player
            .as_ref()
            .filter(|p| !p.moving())
            .ok_or("Player must be stationary")?;
        let cell =
            |tile| SectorCache::player_cell(&world.cache.entries, &world.cache.door_states, tile);
        if !collision::can_reach_container(player.tile(), self.tile, cell) {
            return Err("Container is outside loaded interaction reach".into());
        }
        if self.flags & (UNAVAILABLE | CLICK_THROUGH | 0x1000) != 0 {
            return Err("Container is hidden, inactive or otherwise unavailable".into());
        }
        if self.subtype_flags & 0x80 == 0 {
            interaction::check_handler(
                &self.unlock,
                hour,
                &world.cache.scripts,
                self.tile,
                Some(player.tile()),
            )?;
            interaction::check_lock(
                "Container",
                world
                    .cache
                    .door_states
                    .flags(abilities::LockId::Container(id), self.subtype_flags),
                hour,
                world.container_unlocked(id)
                    || world.cache.inventory.matching_key(self.key_id).is_some(),
            )?;
        }
        Ok(())
    }

    fn report(&self) -> Value {
        json!({"tile":self.tile,"flags":self.subtype_flags,"inventory_source":self.inventory_source,
            "key_id":self.key_id,"scripted":self.scripted || self.unlock.is_some() || self.on_use.is_some() || self.transfer.is_some(),"provenance":self.provenance})
    }
}

#[derive(Default)]
struct Layout {
    items: BTreeMap<OriginalId, Item>,
    grid: Grid,
}

pub(super) fn parse_id(key: &str) -> Result<OriginalId, String> {
    OriginalId::parse_key(key)
        .or_else(|| OriginalId::parse_with_kind(key, u16::MAX))
        .ok_or_else(|| "Expected an original GUID or a session item ID".into())
}

/// The same identified defenses and weapon ranges used in the two ratings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CombatRatings {
    pub attack: i32,
    pub to_hit: i32,
    /// Physical, poison, electrical, fire, fatigue (CE damage order).
    pub damage: [[i32; 2]; 5],
    pub defense: i32,
    pub ac: i32,
    /// Physical, fire, electrical, poison, magick (CE resistance order).
    pub resistance: [i32; 5],
}

/// Read-only presentation data projected from the same owner layout as inventory RPC.
pub struct InventoryContents {
    pub columns: usize,
    pub rows: usize,
    pub entries: Vec<InventoryEntry>,
    pub equipment: Vec<InventoryEntry>,
    pub paperdoll_available: bool,
    pub ratings: Option<CombatRatings>,
    pub portrait: Option<Arc<LoadedFrame>>,
    pub container_sound: Option<i32>,
    collects_keys: bool,
    grid: Grid,
}

// CE intgame_examine_portrait selects a creature icon before considering race.
fn npc_portrait_icon(flags: u32, race: i32) -> i32 {
    [(4, 384), (0x8000, 383), (8, 385), (0x20000000, 434)]
        .into_iter()
        .find_map(|(flag, art)| (flags & flag != 0).then_some(art))
        .or_else(|| {
            [375, 378, 376, 377, 379, 380, 381, 382, 376, 382, 381]
                .get(usize::try_from(race).ok()?)
                .copied()
        })
        .unwrap_or(432)
}

impl InventoryContents {
    pub fn fits(&self, item: &InventoryEntry, slot: usize, same_owner: bool) -> bool {
        if !same_owner && item.category == 11 && self.collects_keys {
            return slot < self.columns * self.rows;
        }
        if item.quantity.is_some()
            && self.entries.iter().any(|other| {
                other.id != item.id
                    && other.prototype == item.prototype
                    && other.category == item.category
                    && other.ammo_type == item.ammo_type
                    && other.movable
                    && other.quantity.is_some()
                    && (!same_owner
                        || parse_id(&other.id).is_ok_and(|id| self.grid.contains_cell(id, slot)))
            })
        {
            return true;
        }
        parse_id(&item.id)
            .ok()
            .or_else(|| OriginalId::parse_with_kind(&item.id, u16::MAX - 1))
            .is_some_and(|id| {
                self.grid
                    .fit(id, item.cells, self.rows, Some(slot))
                    .is_some()
            })
    }
}

pub struct InventoryEntry {
    pub has_examine_script: bool,
    pub name: String,
    pub examination: ItemExamination,
    pub service_offer: Option<String>,
    pub id: String,
    pub equipment: Option<EquipmentSlot>,
    pub quantity: Option<u32>,
    pub detail: String,
    pub msr_warning: Option<String>,
    pub price: Option<u32>,
    pub category: u32,
    pub ammo_type: Option<u32>,
    pub prototype: u32,
    pub slot: usize,
    pub cells: [usize; 2],
    pub movable: bool,
    pub pickup_sound: i32,
    pub removable: bool,
    pub icon: Result<Arc<LoadedFrame>, String>,
}

pub struct InventoryReader {
    vanish_rules: Option<crate::mes::Mes>,
    resolving_damage_spell: bool,
    surrender_scripts: BTreeMap<i32, bool>,
    ground_examination: Option<(String, OriginalId, u64, ItemExamination)>,
    written: Option<Arc<crate::content::written::Document>>,
    summon_defaults: BTreeMap<u32, (u32, Arc<objects::PrototypeDefaults>)>,
    encounter_rules: Option<Result<casting::encounters::Ruleset, String>>,
    portraits: BTreeMap<(i32, bool), Result<Arc<LoadedFrame>, String>>,
    schematic_reports:
        BTreeMap<i32, Result<Arc<crate::content::schematics::SchematicReport>, String>>,
    pub(super) vfs: Vfs,
    pub(super) frames: FrameCache,
    pub(super) descriptions: Vec<super::super::LoadedMes>,
    pub(super) older_game_descriptions: Vec<crate::mes::Mes>,
    item_effects: [Option<super::super::LoadedMes>; 2],
    ammo_names: Option<super::super::LoadedMes>,
    msr_label: String,
    spell_fx: BTreeMap<i32, Result<Option<spell_fx::Definition>, String>>,
    pub quest_catalog: super::super::quest::Catalog,
}

impl InventoryReader {
    pub(in crate::content::world) fn use_container(
        &mut self,
        world: &mut InteractiveWorld,
        id: OriginalId,
    ) -> Result<(), String> {
        world.close_container_access();
        let container = world.records(&mut self.vfs).container(id)?;
        container.check_open(world, id, world.cache.hour)?;
        if let Some(trap) = container.trap() {
            if !self.use_trap(world, &trap)? {
                return Ok(());
            }
            if trap.state(&world.cache.scripts).armed() {
                // A repeatable custom trap may explicitly return and run the default Use.
                world.open_scripted_container = Some(id);
            }
        } else if let Some(handler) = &container.on_use {
            let (attachment, program) = handler.as_deref().map_err(Clone::clone)?;
            let key = world.cache.ordered.iter().find_map(|r| {
                matches!(world.cache.target(r.key)?.action, interaction::Action::Container(c) if c == id).then_some(r.key)
            }).ok_or("Container is outside the active scene")?;
            if !self.execute_object_script(world, key, attachment, program)? {
                return Ok(());
            }
            world.open_scripted_container = Some(id);
        }
        if container.subtype_flags & OCOF_INVEN_SPAWN_ONCE != 0
            && let Some(source) = container.inventory_source.filter(|&s| s != 0)
        {
            container.check_access(world, id, world.cache.hour)?;
            let table =
                load_mes(&mut self.vfs, "rules/invensource.mes").map_err(|e| e.to_string())?;
            let mut random = world.cache.inventory.loot_random;
            world.exchange(|w| {
                w.generate_inventory(
                    &mut self.vfs,
                    &table,
                    Owner::Container(w.map.clone(), id),
                    source,
                    &mut random,
                )
            })?;
            world.cache.inventory.loot_random = random;
            world.cache.inventory.revision += 1;
        }
        world.container_request = Some(id);
        Ok(())
    }
    pub fn resources(&mut self) -> &mut Vfs {
        &mut self.vfs
    }
    pub fn new(mut vfs: Vfs) -> Self {
        let older_game_descriptions = vfs
            .older_archive_files("mes/gamedesc.mes", crate::mes::MAX_INPUT_BYTES)
            .into_iter()
            .filter_map(|b| crate::mes::Mes::parse(&b).ok())
            .collect();
        let descriptions = ["mes/gamedesc.mes", "mes/description.mes"]
            .into_iter()
            .filter_map(|path| super::super::load_mes(&mut vfs, path).ok())
            .collect();
        let msr_label = super::super::load_mes(&mut vfs, "mes/inven_ui.mes")
            .ok()
            .and_then(|table| table.mes.get(8).map(str::to_owned))
            .unwrap_or_else(|| "MSR".into());
        let quest_catalog = super::super::quest::Catalog::load(&mut vfs);
        let item_effects = ["mes/item_effect.mes", "mes/gameitemeffect.mes"]
            .map(|path| super::super::load_mes(&mut vfs, path).ok());
        let ammo_names = super::super::load_mes(&mut vfs, "mes/item.mes").ok();
        let vanish_rules = match super::super::load_mes(&mut vfs, "rules/rs_vanish.mes") {
            Ok(table) => Some(table.mes),
            Err(crate::content::Error::Resource {
                error: crate::vfs::Error::NotFound(_),
                ..
            }) => Some(
                crate::mes::Mes::parse(include_bytes!("../../../rules/rs_vanish.mes"))
                    .expect("invalid embedded death rules"),
            ),
            Err(error) => {
                eprintln!("Disabling removal after death animation: {error}");
                None
            }
        };
        Self {
            vanish_rules,
            written: None,
            resolving_damage_spell: false,
            surrender_scripts: BTreeMap::new(),
            ground_examination: None,
            item_effects,
            ammo_names,
            vfs,
            frames: FrameCache::default(),
            descriptions,
            older_game_descriptions,
            msr_label,
            summon_defaults: BTreeMap::new(),
            encounter_rules: None,
            quest_catalog,
            portraits: BTreeMap::new(),
            schematic_reports: BTreeMap::new(),
            spell_fx: BTreeMap::new(),
        }
    }

    pub fn transfer(
        &mut self,
        world: &mut InteractiveWorld,
        item: &str,
        from: &str,
        to: &str,
        slot: Option<usize>,
    ) -> Result<Value, String> {
        world.transfer_item(&mut self.vfs, item, from, to, slot, None)
    }

    pub fn drop_item(&mut self, world: &mut InteractiveWorld, item: &str) -> Result<Value, String> {
        world.drop_item(&mut self.vfs, item)
    }

    pub fn pickup(&mut self, world: &mut InteractiveWorld, item: &str) -> Result<Value, String> {
        world.pickup_item(&mut self.vfs, item, None)
    }

    pub fn take_all(&mut self, world: &mut InteractiveWorld, target: &str) -> Result<(), String> {
        world.take_all(&mut self.vfs, target)
    }

    pub fn arrange(
        &mut self,
        world: &mut InteractiveWorld,
        target: Option<&str>,
        vertical: bool,
    ) -> Result<(), String> {
        world.arrange_inventory(&mut self.vfs, target, vertical)
    }

    pub fn contents(
        &mut self,
        world: &InteractiveWorld,
        target: Option<&str>,
    ) -> Result<InventoryContents, String> {
        let trading = world
            .trade
            .as_ref()
            .filter(|t| target == Some(t.npc.as_str()));
        let target = target.map(parse_id).transpose()?;
        let owner = if let Some(t) = trading {
            t.stock.clone()
        } else {
            match target {
                Some(id) if world.stealing_from(id) => {
                    world.check_theft_target(id, false)?;
                    world.actor_owner(id)
                }
                Some(id)
                    if world.corpse_tile(id).is_some() || world.follower_orders(id).is_some() =>
                {
                    world.check_actor_inventory(id)?;
                    world.actor_owner(id)
                }
                Some(id) => Owner::Container(world.map.clone(), id),
                None => Owner::Player,
            }
        };
        let mut records = world.records(&mut self.vfs);
        let container = if let Owner::Container(_, id) = &owner {
            Some(records.container(*id)?)
        } else {
            None
        };
        if trading.is_none()
            && let (Some(container), Some(id)) = (&container, target)
        {
            container.check_access(world, id, world.cache.hour)?;
        }
        // Computing the footprint of an original item needs the same ART as
        // drawing it. Return the reader's cache even if layout fails.
        records.frames = std::mem::take(&mut self.frames);
        let layout = records.layout(&world.cache.inventory.state, &owner, container.as_ref());
        self.frames = records.frames;
        let mut layout = layout?;
        let wearer = target.filter(|id| {
            trading.is_none()
                && (world.stealing_from(*id)
                    || world.follower_orders(*id).is_some() && world.corpse_tile(*id).is_none())
        });
        let paperdoll_available =
            wearer.is_some_and(|id| !world.stealing_from(id) || world.theft_equipment_access(id));
        if let Some(id) = wearer.filter(|id| world.stealing_from(*id))
            && let Some(coins) = world.purse_item(&mut self.vfs, id)?
        {
            let cells = coins.footprint.cells;
            let cell = layout
                .grid
                .fit(coins.id, cells, owner.rows(), None)
                .ok_or("No room to display the NPC purse")?;
            layout.grid.items.insert(coins.id, (cell, cells));
            layout.items.insert(coins.id, coins);
        }
        let mut entries = Vec::new();
        let mut equipment = Vec::new();
        let grid_items = layout
            .grid
            .items
            .iter()
            .map(|(&id, &(slot, cells))| (&layout.items[&id], slot, cells, None));
        let state = &world.cache.inventory.state;
        let equipped_items = state.changes.values().filter_map(|change| {
            let slot = match change.place {
                Place::Equipped(slot) if owner == Owner::Player => slot,
                Place::WornBy(_, id, slot) if Some(id) == wearer && paperdoll_available => slot,
                _ => return None,
            };
            Some((&change.item, 0, change.item.footprint.cells, Some(slot)))
        });
        let (stats, combat_totals, portrait) = if let Some(id) = wearer {
            let key = world.actor_order(id).ok_or("Character has left the map")?;
            let actor = self.target(world, abilities::Aim::Object(key))?;
            let ratings = world.cache.inventory.inventory_ratings(Some(id), &actor);
            let stats = actor.stats.ok_or("Missing character statistics")?;
            let portrait = if world.follower_orders(id).is_some() && stats.portrait > 0 {
                self.portrait(stats.portrait)?
            } else {
                let art = npc_portrait_icon(actor.critter, stats.race);
                let path = world
                    .progression_rules()
                    .interface
                    .get(&art)
                    .ok_or("Missing NPC portrait ART")?;
                self.sheet_art(path, 0)?
            };
            (stats, ratings, Some(portrait))
        } else if owner == Owner::Player && world.cache.player.is_some() {
            let actor = self.target(world, abilities::Aim::Player)?;
            let ratings = world.cache.inventory.inventory_ratings(None, &actor);
            let stats = actor.stats.ok_or("Missing player statistics")?;
            (stats, ratings, None)
        } else {
            (world.character_statistics(), None, None)
        };
        let shield = world
            .cache
            .inventory
            .equipment_change(wearer, EquipmentSlot::Shield)
            .is_some();
        let examiner = wearer.map(|_| world.character_statistics());
        let player_stats = examiner.as_ref().unwrap_or(&stats);
        for (item, slot, cells, equipped) in grid_items.chain(equipped_items) {
            if !item_visible(item) {
                continue;
            }
            // CE uses the wearer's aptitude for equipped gear and the viewer's for pack items.
            let examination = self.examine_item(
                world,
                item,
                if equipped.is_some() {
                    &stats
                } else {
                    player_stats
                },
            );
            let icon = super::super::inventory::inventory_frame(
                &mut self.vfs,
                &mut self.frames,
                equipped
                    .and(item.stats.paper_doll_art)
                    .filter(|n| n >> 28 == 6)
                    .or(item.inventory_art),
            )
            .map_err(|error| error.to_string());
            let quote = world.trading().then(|| {
                world
                    .quote_with_stats(item, trading.is_some(), player_stats)
                    .map(|(p, _)| p)
            });
            let mut detail = examination.detail();
            let msr_warning = item
                .weapon_min_strength(stats.aptitude, shield)
                .filter(|&required| stats.attributes[0] < required)
                .map(|required| format!("{}: {required}", self.msr_label));
            if let Some(warning) = &msr_warning {
                detail.push_str("  ");
                detail.push_str(warning);
            }
            if let Some(quote) = &quote {
                match quote {
                    Ok(price) => detail.push_str(&format!("  {} gold each", price)),
                    Err(e) => {
                        detail.push_str("  ");
                        detail.push_str(e);
                    }
                }
            }
            let id = item.id.key();
            let entry = InventoryEntry {
                has_examine_script: examine::item_examine_handler(&world.cache.scripts, &id, item)
                    .is_some(),
                name: examination.name.clone(),
                service_offer: world.item_service.as_ref().map(|s| s.offer(item)),
                examination,
                pickup_sound: item.handling_sound(true, world.cache.inventory.aptitude()),
                id,
                equipment: equipped,
                quantity: item.stats.quantity,
                detail,
                msr_warning,
                price: quote.and_then(Result::ok),
                category: item.category,
                ammo_type: item.stats.ammo_type,
                prototype: item.prototype,
                slot,
                cells,
                movable: check_move(item, state).is_ok(),
                removable: item.flags & ITEM_NO_DROP == 0,
                icon,
            };
            if equipped.is_some() {
                equipment.push(entry);
            } else {
                entries.push(entry);
            }
        }
        self.frames.finish_sector();
        Ok(InventoryContents {
            collects_keys: !matches!(owner, Owner::Container(..))
                && layout.items.values().any(|i| i.category == 12),
            columns: COLUMNS,
            container_sound: container
                .as_ref()
                .and_then(|container| container.sound_effect),
            rows: owner.rows(),
            entries,
            equipment,
            portrait,
            paperdoll_available,
            ratings: combat_totals,
            grid: layout.grid,
        })
    }
}

impl InteractiveWorld {
    pub fn take_poison_notice(&mut self) -> Option<Feedback> {
        let amount = std::mem::take(&mut self.cache.inventory.pending_poison);
        if amount == 0 {
            return None;
        }
        self.queue_sound(SoundEvent::Effect(3006));
        Some(Feedback::poison(
            self.interface_message(62),
            &self
                .interface_message(13)
                .replacen("%d", &amount.to_string(), 1),
        ))
    }

    pub fn inventory_revision(&self) -> u64 {
        self.cache.inventory.revision
    }

    pub fn take_inventory_feedback(&mut self) -> Option<Feedback> {
        self.cache.scripts.item_feedback.take()
    }

    fn records<'a>(&'a self, vfs: &'a mut Vfs) -> Records<'a> {
        Records {
            actors: Some(&self.cache.inventory),
            scripts: Some(&self.cache.scripts),
            vfs,
            map: &self.map,
            index: self.mobile_index.get(),
            piles: Some(&self.cache.inventory.piles),
            spent_sources: self.cache.inventory.state.spent_sources.get(&self.map),
            foreign: Some(&self.cache.inventory.origin_indices),
            frames: FrameCache::default(),
            prototypes: Prototypes::default(),
        }
    }

    fn inventory_owner(&self, key: &str) -> Result<Owner, String> {
        if key == "player" {
            return Ok(Owner::Player);
        }
        let id = parse_id(key)?;
        Ok(
            if self.cache.inventory.displaced_actor(id).is_some()
                || self.mobile_index.get().and_then(|index| index.category(id)) == Some(16)
                || self.cache.inventory.magick.owns_spawn(&self.map, id)
            {
                self.actor_owner(id)
            } else {
                Owner::Container(self.map.clone(), id)
            },
        )
    }

    pub fn inspect_inventory(&self, vfs: &mut Vfs, key: &str) -> Result<Value, String> {
        let owner = self.inventory_owner(key)?;
        let state = &self.cache.inventory.state;
        let mut records = self.records(vfs);
        let container = match &owner {
            Owner::Player => None,
            Owner::Container(_, id) => Some(records.container(*id)?),
            Owner::OriginalObject(..) => None,
        };
        let layout = records.layout(state, &owner, container.as_ref())?;
        let npc_gold = matches!(owner, Owner::OriginalObject(..))
            .then(|| self.npc_gold(vfs, key))
            .transpose()?;
        let place = Place::Owned(owner.clone());
        let mut items: Vec<_> = layout.items.values().collect();
        items.sort_by_key(|item| {
            (
                layout
                    .grid
                    .items
                    .get(&item.id)
                    .map(|entry| entry.0)
                    .unwrap_or(usize::MAX),
                item.id,
            )
        });
        let equipment = match &owner {
            Owner::Player => Some(None),
            Owner::OriginalObject(_, id) => Some(Some(*id)),
            Owner::Container(..) => None,
        }
        .map(|actor| {
            EquipmentSlot::ALL.map(|slot| {
                self.cache
                    .inventory
                    .equipment_change(actor, slot)
                    .map(|change| {
                        self.cache
                            .inventory
                            .item_report(&change.item, &change.place, None)
                    })
            })
        });
        Ok(
            json!({"owner":place.report(),"gold":npc_gold,"columns":COLUMNS,"rows":owner.rows(),
            "container":container.as_ref().map(|container| {
                let mut report = container.report();
                if let Owner::Container(_, id) = owner {
                    let lock_id = abilities::LockId::Container(id);
                    report["difficulty"]=json!(container.difficulty);
                    report["effective_flags"]=json!(self.cache.door_states.flags(lock_id,container.subtype_flags));
                    report["lock_change"]=json!(self.cache.door_states.locks.get(&lock_id));
                    report["access_error"] = json!(container.check_access(self, id, self.cache.hour).err());
                    report["trap"] = json!(container.trap().map(|t| t.report(&self.cache.scripts)));
                    report["matching_key"] = json!(self.cache.inventory.matching_key(container.key_id).map(OriginalId::key));
                    report["developer_unlock"] = json!(self.container_unlocked(id));
                }
                report
            }),
            "abilities":(owner == Owner::Player).then(||self.ability_character()),
            "character":(owner == Owner::Player).then(|| self.character_statistics()),
            "counters":(owner == Owner::Player).then(|| self.inventory_counters()),
            "equipment":equipment,
            "hotkeys":(owner == Owner::Player).then(|| self.hotkeys()),
            "items":items.into_iter().map(|item| {
                let slot = self.cache.inventory.state.changes.get(&item.id).and_then(|c| c.slot)
                    .or_else(|| layout.grid.items.get(&item.id).map(|entry| entry.0));
                self.cache.inventory.item_report(item, &place, slot)
            }).collect::<Vec<_>>() }),
        )
    }

    pub fn inspect_item_owner(&self, vfs: &mut Vfs, key: &str) -> Result<Value, String> {
        let id = parse_id(key)?;
        let state = &self.cache.inventory.state;
        let mut records = self.records(vfs);
        let item = records.item(id, state)?;
        let place = state.place(&item);
        let slot = if let Some(change) = state.changes.get(&id) {
            change.slot
        } else if let Place::Owned(owner @ Owner::Container(_, container)) = place {
            // NPC-owned items retain provenance but aren't loot containers.
            records
                .container(*container)
                .ok()
                .map(|c| records.layout(state, owner, Some(&c)))
                .transpose()?
                .and_then(|layout| layout.grid.items.get(&id).map(|entry| entry.0))
        } else {
            None
        };
        let mut report = self.cache.inventory.item_report(&item, place, slot);
        if let Some(service) = &self.item_service
            && matches!(place, Place::Owned(Owner::Player) | Place::Equipped(_))
            && item_visible(&item)
        {
            report["service_offer"] = json!(service.offer(&item));
            report["service_price"] = json!(service.price(&item).ok());
        }
        if let Some(ground) = self.cache.inventory.ground.get(&id) {
            report["ground_art_source"] = super::super::diagnostics::source(&ground.asset.source);
        }
        Ok(report)
    }

    fn check_inventory_reach(&self, tile: Tile) -> Result<(), String> {
        let player = self
            .cache
            .player
            .as_ref()
            .filter(|p| !p.moving())
            .ok_or("Player must be stationary")?;
        let at = player.tile();
        let cell =
            |tile| SectorCache::player_cell(&self.cache.entries, &self.cache.door_states, tile);
        let reachable = SectorCache::can_reach_item(at, tile, cell);
        reachable
            .then_some(())
            .ok_or_else(|| "Item or container is outside loaded interaction reach".into())
    }

    pub fn pickup_item(
        &mut self,
        vfs: &mut Vfs,
        key: &str,
        slot: Option<usize>,
    ) -> Result<Value, String> {
        self.move_item(vfs, key, Move::Pickup(slot), 0, None)
    }

    pub fn drop_item(&mut self, vfs: &mut Vfs, key: &str) -> Result<Value, String> {
        self.move_item(vfs, key, Move::Drop, 0, None)
    }

    pub fn transfer_item(
        &mut self,
        vfs: &mut Vfs,
        key: &str,
        from: &str,
        to: &str,
        slot: Option<usize>,
        hour: Option<u8>,
    ) -> Result<Value, String> {
        if self.merchant_owns(from) || self.merchant_owns(to) {
            return self.trade_item(vfs, key, from, to, slot, None);
        }
        if self.theft_participants(from, to) {
            return self.pick_pocket(vfs, key, from, to, slot, None);
        }
        let from = self.inventory_owner(from)?;
        let to = self.inventory_owner(to)?;
        self.move_item(
            vfs,
            key,
            Move::Transfer(from, to, slot, Access::Player),
            hour.unwrap_or(self.cache.hour),
            None,
        )
    }

    pub fn transfer_quantity(
        &mut self,
        vfs: &mut Vfs,
        key: &str,
        from: &str,
        to: &str,
        slot: Option<usize>,
        quantity: u32,
    ) -> Result<Value, String> {
        if self.merchant_owns(from) || self.merchant_owns(to) {
            return self.trade_item(vfs, key, from, to, slot, Some(quantity));
        }
        if self.theft_participants(from, to) {
            return self.pick_pocket(vfs, key, from, to, slot, Some(quantity));
        }
        let from = self.inventory_owner(from)?;
        let movement = if to == "ground" {
            if from != Owner::Player {
                return Err("Only player-owned items can be dropped".into());
            }
            Move::Drop
        } else {
            Move::Transfer(from, self.inventory_owner(to)?, slot, Access::Player)
        };
        self.move_item(vfs, key, movement, self.cache.hour, Some(quantity))
    }

    fn move_item(
        &mut self,
        vfs: &mut Vfs,
        key: &str,
        action: Move,
        hour: u8,
        quantity: Option<u32>,
    ) -> Result<Value, String> {
        let item = self.movable_item(vfs, key)?;
        self.place_item(vfs, item, action, hour, quantity)
            .map_err(Into::into)
    }

    fn movable_item(&self, vfs: &mut Vfs, key: &str) -> Result<Item, String> {
        if self.unconscious() {
            return Err("Player is incapacitated".into());
        }
        self.records(vfs)
            .item(parse_id(key)?, &self.cache.inventory.state)
    }

    fn deliver_dialogue_gift(
        &mut self,
        vfs: &mut Vfs,
        key: &str,
        from: Owner,
    ) -> Result<(), String> {
        let item = self.movable_item(vfs, key)?;
        let transfer = Move::Transfer(from, Owner::Player, None, Access::Script);
        let hour = self.cache.hour;
        match self.place_item(vfs, item.clone(), transfer, hour, None) {
            Ok(_) => Ok(()), // Includes collection into a keyring or a matching stack.
            Err(PlacementError::CannotInsert(_)) => {
                self.place_item(vfs, item, Move::DropGift, hour, None)?;
                Ok(())
            }
            Err(reason) => Err(reason.into()),
        }
    }

    // SAT_CREATE_ITEM creates at the recipient's feet before attempting item_transfer.
    fn create_script_item(
        &mut self,
        vfs: &mut Vfs,
        prototype: crate::prototype::SerializedPrototypeId,
        recipient: &str,
    ) -> Result<(), String> {
        let owner = self.inventory_owner(recipient)?;
        let tile = match &owner {
            Owner::Player => self.cache.player.as_ref().map(Player::tile),
            Owner::OriginalObject(_, id) => self
                .actor_order(*id)
                .and_then(|k| self.cache.npc(k))
                .map(|(_, tile)| tile),
            Owner::Container(_, id) => Some(self.records(vfs).container(*id)?.tile),
        }
        .ok_or("Missing item creation location")?;
        let state = &mut self.cache.inventory.state;
        let id = state.generated_id();
        let mut item =
            Session::load_item_prototype(vfs, &mut FrameCache::default(), id, prototype)?;
        item.original = Place::Ground(self.map.clone(), tile);
        state.next_generated = state.next_item_counter()?;
        match self.place_item(
            vfs,
            item.clone(),
            Move::Create(owner),
            self.cache.hour,
            None,
        ) {
            Ok(_) => Ok(()),
            Err(PlacementError::CannotInsert(_)) => {
                let art = self.records(vfs).ground_art(&item, tile, self.reference)?;
                let place = item.original.clone();
                self.cache.inventory.state.put(item, place, None);
                self.cache.inventory.ground.insert(id, art);
                self.cache.inventory.revision += 1;
                self.cache.activate(&self.cache.active.clone());
                Ok(())
            }
            Err(reason) => Err(reason.into()),
        }
    }

    fn place_item(
        &mut self,
        vfs: &mut Vfs,
        mut item: Item,
        action: Move,
        hour: u8,
        quantity: Option<u32>,
    ) -> Result<Value, PlacementError> {
        let id = item.id;
        let mut records = self.records(vfs);
        let state = &self.cache.inventory.state;
        let incoming = matches!(action, Move::Grant(_) | Move::Create(_));
        let creating = matches!(action, Move::Create(_));
        let drop_gift = matches!(action, Move::DropGift);
        let current = state.place(&item).clone();
        let scripted_transfer = matches!(
            action,
            Move::Transfer(_, _, _, Access::Script) | Move::Create(_) | Move::DropGift
        );
        let flags = check_move_access(&item, state, scripted_transfer)?;
        let mut remainder = None;
        if let Some(quantity) = quantity {
            let total = item.stats.quantity.ok_or("Item is not a divisible stack")?;
            if quantity == 0 || quantity > total {
                return Err("Quantity must be between 1 and the current stack size".into());
            }
            if quantity < total {
                let mut rest = item.clone();
                rest.stats.quantity = Some(total - quantity);
                item.id = state.generated_id();
                item.generated = true;
                item.stats.quantity = Some(quantity);
                remainder = Some(rest);
            }
        }
        let pickup = matches!(action, Move::Pickup(_));
        let authorized = matches!(
            action,
            Move::DropGift
                | Move::Create(_)
                | Move::Transfer(
                    _,
                    _,
                    _,
                    Access::Trade | Access::Purchase | Access::Theft | Access::Script
                )
        );
        let (destination, requested) = match action {
            Move::Grant(slot) => (Place::Owned(Owner::Player), slot),
            Move::Create(owner) => (Place::Owned(owner), None),
            Move::Pickup(slot) => {
                let Place::Ground(map, tile) = &current else {
                    return Err("Item is not on the ground".into());
                };
                if map != &self.map || flags & CLICK_THROUGH != 0 {
                    return Err("Item is not selectable on this map".into());
                }
                self.check_inventory_reach(*tile)?;
                (Place::Owned(Owner::Player), slot)
            }
            Move::Drop | Move::DropGift => {
                if !drop_gift && current != Place::Owned(Owner::Player) {
                    return Err("Only player-owned items can be dropped".into());
                }
                let player = self
                    .cache
                    .player
                    .as_ref()
                    .filter(|p| !p.moving())
                    .ok_or("Player must be stationary")?;
                let tile = player.tile();
                if !collision::can_stand(SectorCache::player_cell(
                    &self.cache.entries,
                    &self.cache.door_states,
                    tile,
                )) {
                    return Err("No traversable ground at the player tile".into());
                }
                (Place::Ground(self.map.clone(), tile), None)
            }
            Move::Transfer(from, to, slot, access) => {
                if matches!(access, Access::Purchase) {
                    item.identify();
                }
                if !authorized {
                    for owner in [&from, &to] {
                        if let Owner::OriginalObject(_, npc) = owner {
                            self.check_actor_inventory(*npc)?;
                        }
                    }
                }
                let worn = matches!((&current,&from), (Place::WornBy(_, id, _),Owner::OriginalObject(_,actor)) if id == actor && (matches!(access,Access::Theft | Access::Script) || self.follower_orders(*id).is_some()));
                if worn {
                    check_removal(&item)?;
                }
                if !worn && current != Place::Owned(from) {
                    return Err("Item does not belong to the specified source".into());
                }
                (Place::Owned(to), slot)
            }
        };
        if remainder.is_some() && current == destination {
            return Err("Split a stack by moving units to another owner or dropping them".into());
        }
        if current != destination && matches!(current, Place::Owned(_)) {
            check_removal(&item)?;
        }
        let collapse = if let Place::Owned(Owner::Container(_, source)) = &current {
            let container = records.container(*source)?;
            if !authorized {
                container.check_access(self, *source, hour)?;
            }
            if !self.cache.inventory.looting_all && remainder.is_none() && current != destination {
                container.plan_collapse(&mut records, self, *source, Some(id))?
            } else {
                None
            }
        } else {
            None
        };
        let mut ground = None;
        let mut callbacks = ItemCallbacks::default();
        let mut layout = match &destination {
            Place::Owned(owner) => {
                let container = if let Owner::Container(_, target) = owner {
                    if self.cache.door_states.container_removed(*target) {
                        return Err("Container has been destroyed".into());
                    }
                    let container = records.container(*target)?;
                    if !authorized {
                        container.check_access(self, *target, hour)?;
                    }
                    let parent = match &current {
                        Place::Owned(Owner::Player) | Place::Equipped(_) => {
                            Some(script::Actor::Player)
                        }
                        Place::Owned(Owner::Container(..)) => Some(script::Actor::Container),
                        Place::Owned(Owner::OriginalObject(_, id)) | Place::WornBy(_, id, _) => {
                            Some(script::Actor::Npc(
                                *id,
                                self.actor_order(*id)
                                    .and_then(|k| self.cache.npc(k)?.0.script_name()),
                            ))
                        }
                        _ => None,
                    };
                    if let (Some((number, initial)), Some(triggerer)) = (container.transfer, parent)
                    {
                        let a = script::Attachment {
                            owner: target.key(),
                            event: script::Event::Transfer,
                            script: number,
                            initial,
                        };
                        let input = script::Invocation {
                            triggerer,
                            ..interaction::invocation(
                                &a,
                                hour,
                                container.tile,
                                self.cache.player.as_ref().map(Player::tile),
                            )
                        };
                        let program = script::Script::load(records.vfs, number)?;
                        let mut staged = self.cache.scripts.clone();
                        staged.print_lines = Some(Vec::new());
                        let result = program
                            .execute_in(records.vfs, &input, &mut staged)
                            .map_err(|e| format!("{}: {e}", program.source))?;
                        let feedback = interaction::printed_feedback(
                            records.vfs,
                            &mut staged,
                            &program,
                            self.cache.inventory.character.gender() == 0,
                        )?;
                        if result.outcome != (script::Outcome::Return { run_default: true }) {
                            return Err(feedback
                                .map(|message| message.to_string())
                                .unwrap_or_else(|| "The container will not accept this item".into())
                                .into());
                        }
                        callbacks.scripts = Some(staged);
                    }
                    Some(container)
                } else {
                    None
                };
                Some(records.layout(state, owner, container.as_ref())?)
            }
            Place::Ground(_, tile) => {
                if !drop_gift {
                    ground = Some(records.ground_art(&item, *tile, self.reference)?);
                }
                None
            }
            _ => return Err("Invalid transfer destination".into()),
        };
        let collecting = matches!((&destination, &layout), (Place::Owned(owner), Some(layout)) if layout.collects_key(owner, &item));
        if destination == Place::Owned(Owner::Player) && (incoming || current != destination) {
            if item.category == 8
                && self.inventory_counters()[0] + u64::from(item.stats.quantity.unwrap_or(0))
                    > i32::MAX as u64
            {
                return Err(PlacementError::CannotInsert(
                    "Player currency limit exceeded",
                ));
            }
            let inventory = &self.cache.inventory;
            if inventory.character.background == 72
                && item.stats.complexity.is_some_and(|value| value < 0)
            {
                return Err(PlacementError::CannotInsert(
                    "Technophobia prevents picking up technological items",
                ));
            }
            if !collecting
                && inventory
                    .weight()
                    .saturating_add(item.weight(inventory.aptitude()))
                    > i64::from(inventory.statistics().carry_capacity)
            {
                return Err(PlacementError::CannotInsert(
                    "Item exceeds the character's carry capacity",
                ));
            }
        }
        if current != destination {
            item.insert_stat = None;
        }
        let mut wear = None;
        if let Place::Owned(Owner::OriginalObject(_, actor)) = &destination
            && current != destination
            && (creating || self.cache.scripts.following(&actor.key()))
        {
            let Some(super::abilities::Aim::Object(key)) =
                InventoryReader::subject_aim(self, &casting::Subject::Mobile(*actor))
            else {
                return Err("Inventory recipient unavailable".into());
            };
            let (r, tile) = self
                .cache
                .npc(key)
                .ok_or("Inventory recipient unavailable")?;
            let (character, stats) = self.cache.inventory.npc_vitals(
                *actor,
                &r.prototype
                    .as_ref()
                    .ok_or("Inventory recipient prototype unavailable")?
                    .defaults,
                &r.instance(),
            );
            if let Some(carry) = &item.carry {
                item.insert_stat = Some(stats.script_values()[carry.stat].unwrap_or(0) as u8);
            }
            if creating
                && character.background == 72
                && item.stats.complexity.is_some_and(|v| v < 0)
            {
                return Err(PlacementError::CannotInsert(
                    "Technophobia prevents picking up technological items",
                ));
            }
            let owner = self.actor_owner(*actor);
            let layout = layout.as_ref().expect("owned destination");
            let weight: i64 = layout
                .items
                .values()
                .chain(state.changes.values().filter_map(|c| {
                    matches!(c.place, Place::WornBy(_,id,_) if id==*actor).then_some(&c.item)
                }))
                .filter(|i| i.id != item.id)
                .map(|i| i.weight(stats.aptitude))
                .sum();
            if !collecting
                && weight.saturating_add(item.weight(stats.aptitude))
                    > i64::from(stats.carry_capacity)
            {
                return Err(PlacementError::CannotInsert(
                    "Item exceeds the recipient's carrying capacity",
                ));
            }
            // CE item_wield_best_all runs on insertion. Keep the complete exchange
            // staged until both the incoming equipment and the old item's grid cell fit.
            if self.cache.scripts.following(&actor.key())
                && let Some(slot) = EquipmentSlot::ALL.into_iter().find(|&slot| {
                    self.cache
                        .inventory
                        .check_wearer(&item, slot, &character, Some(*actor))
                        .is_ok()
                })
            {
                let equipped = state.changes.values().find(|c| matches!(c.place, Place::WornBy(_, id, worn) if id == *actor && worn == slot));
                let mut wearer = casting::Target::new(
                    casting::Subject::Mobile(*actor),
                    tile,
                    Some(key),
                    casting::Kind::Actor,
                );
                wearer.actor(&character, &stats);
                let mut counts = [0; 5];
                for ammo in layout.items.values().filter(|i| i.category == 6) {
                    if let Some(kind) = ammo.stats.ammo_type.filter(|n| *n < 4) {
                        counts[kind as usize + 1] += u64::from(ammo.stats.quantity.unwrap_or(0));
                    }
                }
                let score = |candidate: &Item| {
                    if slot == EquipmentSlot::Weapon {
                        self.cache
                            .inventory
                            .weapon_score(&wearer, candidate, counts)
                    } else {
                        Some(i64::from(candidate.worth()))
                    }
                };
                let rank = score(&item);
                let replacement = equipped
                    .filter(|old| score(&old.item) < rank && check_removal(&old.item).is_ok())
                    .and_then(|old| {
                        layout
                            .grid
                            .fit(old.item.id, old.item.footprint.cells, owner.rows(), None)
                            .map(|cell| (old.item.clone(), owner.clone(), cell))
                    });
                if rank.is_some() && (equipped.is_none() || replacement.is_some()) {
                    wear = Some((
                        Place::WornBy(self.actor_origin(*actor).to_owned(), *actor, slot),
                        replacement,
                    ));
                }
            }
        }
        let remainder_ground = match (&remainder, &current) {
            (Some(rest), Place::Ground(_, tile))
                if !self.cache.inventory.ground.contains_key(&id) =>
            {
                Some(records.ground_art(rest, *tile, self.reference)?)
            }
            _ => None,
        };
        let source_slot = if let Some(change) = state.changes.get(&id) {
            change.slot
        } else if remainder.is_some() {
            match &current {
                Place::Owned(owner @ Owner::Container(_, source)) => {
                    let container = records.container(*source)?;
                    records
                        .layout(state, owner, Some(&container))?
                        .grid
                        .items
                        .get(&id)
                        .map(|entry| entry.0)
                }
                Place::Owned(owner @ Owner::OriginalObject(..)) => records
                    .layout(state, owner, None)?
                    .grid
                    .items
                    .get(&id)
                    .map(|v| v.0),
                _ => None,
            }
        } else {
            None
        };
        let merge = layout.as_ref().and_then(|layout| {
            // CE merges on insertion into another owner. An explicit move inside
            // a grid only merges when it is aimed at a different matching stack.
            layout
                .items
                .values()
                .filter(|candidate| {
                    candidate.id != id
                        && item.same_stack(candidate)
                        && item_visible(candidate)
                        && !candidate.scripted
                        && layout.grid.items.contains_key(&candidate.id)
                        && (incoming
                            || current != destination
                            || requested
                                .is_some_and(|slot| layout.grid.contains_cell(candidate.id, slot)))
                })
                .min_by_key(|candidate| {
                    (
                        layout.grid.items.get(&candidate.id).map(|pair| pair.0),
                        candidate.id,
                    )
                })
                .cloned()
        });
        let pile_art = if let Place::Owned(Owner::Container(_, id)) = &destination
            && let Some(pile) = self.cache.inventory.piles.get(id)
        {
            Some(records.ground_art(&item, pile.container.tile, self.reference)?)
        } else {
            None
        };
        use crate::content::script::Event::{InsertItem, RemoveItem};
        if !incoming && current != destination {
            self.stage_inventory_event(vfs, &mut callbacks, &mut item, &current, RemoveItem)?;
        }
        if let Some((_, Some((old, owner, _)))) = &mut wear {
            let place = Place::Owned(owner.clone());
            self.stage_inventory_event(vfs, &mut callbacks, old, &place, RemoveItem)?;
            self.stage_inventory_event(vfs, &mut callbacks, old, &place, InsertItem)?;
        }
        let acquiring_ring = item.category == 12
            && matches!(
                destination,
                Place::Owned(Owner::Player | Owner::OriginalObject(..))
            );
        if (incoming || current != destination) && !acquiring_ring {
            self.stage_inventory_event(vfs, &mut callbacks, &mut item, &destination, InsertItem)?;
        }
        let removed_clothing = if let Place::WornBy(_, actor, EquipmentSlot::Armor) = &current {
            self.prepare_clothing(vfs, *actor, None)?
        } else {
            None
        };
        let surviving = wear.as_ref().and(callbacks.survivor(&item));
        let added_clothing = if let Some((Place::WornBy(_, actor, EquipmentSlot::Armor), old)) =
            &wear
            && (old.is_some() || surviving.is_some())
        {
            self.prepare_clothing(vfs, *actor, surviving)?
        } else {
            None
        };
        let world_changed = matches!(current, Place::Ground(..))
            || drop_gift
            || ground.is_some()
            || removed_clothing.is_some()
            || added_clothing.is_some();
        let wield = surviving
            .map(|i| self.cache.inventory.prepare_wield(vfs, i))
            .transpose()?
            .flatten();
        // CE sub_466E50 collects loose items on an occupied tile into a junk
        // pile. Prepare its resources before publishing the removal callback.
        let spill = if drop_gift && let Place::Ground(_, tile) = destination {
            Some(debris::Spill::dialogue_gift(
                vfs,
                self,
                tile,
                item.clone(),
                &mut callbacks,
            )?)
        } else {
            None
        };
        let event_base = &self.cache.scripts;
        let pc = self.cache.player.as_ref().map(Player::tile);
        let key_context = matches!(item.category, 11 | 12).then(|| {
            (
                self.item_event_containers(&item, &destination),
                self.inventory_owner_female(&destination),
            )
        });
        let session = &mut self.cache.inventory;
        let moved_id = item.id;
        let sound = item.handling_sound(pickup, session.aptitude());
        let mut result = if let Some((worn, old)) = wear {
            // Both insertions have run. Losing the incoming item must not
            // discard the return (or destruction) of the previous occupant.
            let unequipped = old.and_then(|(old, owner, cell)| {
                callbacks.return_equipment(session, old, owner, cell)
            });
            let equipped = callbacks.equip(session, item, worn, wield);
            let to = session.state.changes[&moved_id].place.report();
            let mut result = json!({"id":moved_id.key(),"from":current.report(),"to":to,"slot":null,
                "auto_equipped":equipped.is_some(),"unequipped":unequipped});
            callbacks.report_consumed(&mut result);
            result
        } else if callbacks.destroyed.contains(&moved_id) {
            // SAT_DESTROY from InsertItem belongs to this transfer. Publish
            // consumption atomically with the other staged script writes.
            session.state.put(item, Place::Consumed, None);
            json!({"id":moved_id.key(),"from":current.report(),"to":Place::Consumed.report(),"slot":null})
        } else if let Some(spill) = spill {
            spill.commit(session, self.game_second);
            let change = &session.state.changes[&id];
            json!({"id":id.key(),"from":current.report(),"to":change.place.report(),"slot":change.slot})
        } else if let Some(mut target) = merge {
            let quantity = item.stats.quantity.expect("matching stack");
            let total = target
                .stats
                .quantity
                .expect("matching stack")
                .checked_add(quantity)
                .filter(|&n| n <= i32::MAX as u32)
                .ok_or("Merged stack exceeds the original quantity range")?;
            target.stats.quantity = Some(total);
            let target_id = target.id;
            let slot = layout
                .as_ref()
                .and_then(|layout| layout.grid.items.get(&target_id))
                .map(|entry| entry.0);
            session.state.put(target, destination.clone(), slot);
            session.state.put(item, Place::Merged(target_id), None);
            json!({"id":moved_id.key(),"source_id":id.key(),"merged_into":target_id.key(),
                "quantity":quantity,"total":total,"from":current.report(),"to":destination.report(),"slot":slot})
        } else if (incoming || current != destination)
            && let (Place::Owned(owner), Some(layout)) = (&destination, layout.as_mut())
            && matches!(item.category, 11 | 12)
        {
            let (containers, owner_female) = key_context.as_ref().expect("key or key ring");
            let context = InventoryEvents {
                world: None,
                base: event_base,
                hour: self.cache.hour,
                owner_female: *owner_female,
                pc,
                containers,
                rules: &session.rules.progression,
            };
            layout.insert_with(
                &mut session.state,
                vfs,
                owner,
                item,
                requested,
                |vfs, item| {
                    if item.category == 12 {
                        context.stage(vfs, &mut callbacks, item, &destination, InsertItem)
                    } else {
                        context.stage(
                            vfs,
                            &mut callbacks,
                            item,
                            &destination,
                            crate::content::script::Event::Destroy,
                        )?;
                        context.stage(vfs, &mut callbacks, item, &destination, RemoveItem)
                    }
                },
            )?
        } else {
            session.state.relocate(
                item,
                destination,
                layout.as_ref().map(|l| (&l.grid, requested)),
            )?
        };
        if !matches!(
            session.state.changes[&moved_id].place,
            Place::WornBy(..) | Place::Equipped(_)
        ) {
            session.wielded.remove(&moved_id);
        }
        if let Some(rest) = remainder {
            result["from"] = current.report();
            result["source_id"] = json!(id.key());
            result["remaining_quantity"] = json!(rest.stats.quantity);
            session.state.put(rest, current, source_slot);
            session.state.next_generated += 1;
        } else if !drop_gift {
            session.decay.remove(&id);
            session.ground.remove(&id);
        }
        if let Some(art) = ground.or(pile_art) {
            session.ground.insert(moved_id, art);
        }
        if let Some(art) = remainder_ground {
            session.ground.insert(id, art);
        }
        session.revision += 1;
        for clothing in removed_clothing.into_iter().chain(added_clothing) {
            clothing.commit(session);
        }
        let changed_art = callbacks.commit(&mut self.cache);
        self.cache.update_character_movement();
        self.capture_npc_wield(moved_id);
        self.present_wield(vfs, moved_id);
        if let Some(collapse) = collapse {
            collapse.commit(self);
        } else if world_changed || changed_art {
            self.cache.activate(&self.cache.active.clone());
        }
        self.queue_sound(super::SoundEvent::Inventory(sound));
        Ok(result)
    }

    fn stage_inventory_event(
        &self,
        vfs: &mut Vfs,
        staged: &mut ItemCallbacks,
        item: &mut Item,
        place: &Place,
        event: crate::content::script::Event,
    ) -> Result<(), String> {
        if !item.scripted && event != script::Event::Destroy {
            return Ok(());
        }
        InventoryEvents {
            world: Some(self),
            base: &self.cache.scripts,
            hour: self.cache.hour,
            owner_female: self.inventory_owner_female(place),
            pc: self.cache.player.as_ref().map(Player::tile),
            containers: &self.item_event_containers(item, place),
            rules: self.progression_rules(),
        }
        .stage(vfs, staged, item, place, event)
    }

    fn inventory_owner_female(&self, place: &Place) -> bool {
        match place {
            Place::Equipped(_) | Place::Owned(Owner::Player) => {
                self.cache.inventory.character.gender() == 0
            }
            Place::WornBy(_, id, _) | Place::Owned(Owner::OriginalObject(_, id)) => self
                .actor_order(*id)
                .and_then(|key| self.cache.npc(key))
                .is_some_and(|(r, _)| {
                    r.prototype.as_ref().is_some_and(|proto| {
                        self.cache
                            .inventory
                            .npc_vitals(*id, &proto.defaults, &r.instance())
                            .0
                            .gender()
                            == 0
                    })
                }),
            _ => false,
        }
    }

    fn item_event_containers(&self, item: &Item, place: &Place) -> Vec<ScriptContainer> {
        self.item_event_tile(item, place)
            .map(|at| self.script_containers(at).take(100).collect())
            .unwrap_or_default()
    }

    fn item_event_tile(&self, item: &Item, place: &Place) -> Option<Tile> {
        // object_list_vicinity reads the attachee's location. Inserting an
        // authored inventory item does not move it to the recipient's tile.
        match self
            .cache
            .inventory
            .state
            .changes
            .get(&item.id)
            .map(|c| &c.place)
        {
            Some(Place::Ground(_, tile)) => Some(*tile),
            _ => self
                .mobile_index
                .get()
                .and_then(|index| index.tile(item.id)),
        }
        .or_else(|| match place {
            Place::Equipped(_) | Place::Owned(Owner::Player) => {
                self.cache.player.as_ref().map(Player::tile)
            }
            Place::Owned(Owner::OriginalObject(_, id)) | Place::WornBy(_, id, _) => self
                .actor_order(*id)
                .and_then(|k| self.cache.npc(k))
                .map(|(_, at)| at),
            Place::Owned(Owner::Container(_, id)) => {
                self.mobile_index.get().and_then(|index| index.tile(*id))
            }
            Place::Ground(_, at) => Some(*at),
            _ => None,
        })
    }

    fn script_containers(&self, at: Tile) -> impl Iterator<Item = ScriptContainer> + '_ {
        self.cache.ordered.iter().filter_map(move |row| {
            let s = self.cache.structure(row.key)?;
            let super::destruction::ObjectId::Container(id) = s.id else {
                return None;
            };
            if !self.in_script_vicinity(at, s.tile) || s.state(&self.cache.door_states).busted {
                return None;
            }
            let art = self
                .cache
                .inventory
                .container_art
                .get(&id)
                .map(|a| a.0)
                .or_else(|| self.cache.original_mobile(row.key, id)?.current_art.value());
            Some((id, s.fields.name.unwrap_or_default(), art))
        })
    }
}

type ScriptContainer = (OriginalId, u32, Option<u32>);

#[derive(Default)]
struct ItemCallbacks {
    destroyed: BTreeSet<OriginalId>,
    toggled_scenery: Vec<(u64, usize)>,
    scripts: Option<script::State>,
    art: BTreeMap<OriginalId, mobile::PropArt>,
    xp: Vec<i32>,
}

impl ItemCallbacks {
    fn commit(self, cache: &mut SectorCache) -> bool {
        let changed_art = !self.art.is_empty() || !self.toggled_scenery.is_empty();
        for id in self.toggled_scenery {
            cache.door_states.toggle_scenery(id);
        }
        cache.inventory.container_art.extend(self.art);
        for xp in self.xp {
            cache.inventory.gain_experience(xp);
        }
        if let Some(scripts) = self.scripts {
            cache.replace_scripts(scripts);
        }
        changed_art
    }
}

struct InventoryEvents<'a> {
    world: Option<&'a InteractiveWorld>,
    base: &'a crate::content::script::State,
    hour: u8,
    owner_female: bool,
    pc: Option<Tile>,
    containers: &'a [ScriptContainer],
    rules: &'a crate::content::character::progression::ProgressionRules,
}

impl InventoryEvents<'_> {
    fn stage(
        &self,
        vfs: &mut Vfs,
        callbacks: &mut ItemCallbacks,
        item: &mut Item,
        place: &Place,
        event: crate::content::script::Event,
    ) -> Result<(), String> {
        use crate::content::script::{Actor, Attachment, Event, Invocation, Outcome, Script};
        let (script, initial) = match event {
            Event::InsertItem => item.stats.carry_scripts[0],
            Event::RemoveItem => item.stats.carry_scripts[1],
            Event::Destroy => item
                .effective
                .appearance
                .structure
                .scripts
                .unwrap_or_default()[2],
            _ => return Err("Invalid inventory attachment".into()),
        };
        if script == 0 || !item.scripted && event != Event::Destroy {
            return Ok(());
        }
        let triggerer = match place {
            _ if event == Event::Destroy => Actor::Item(item.stats.name),
            Place::Equipped(_) | Place::Owned(Owner::Player) => Actor::Player,
            Place::WornBy(_, id, _) | Place::Owned(Owner::OriginalObject(_, id)) => Actor::Npc(
                *id,
                self.world
                    .and_then(|w| w.cache.npc(w.actor_order(*id)?)?.0.script_name()),
            ),
            Place::Owned(Owner::Container(..)) => Actor::Container,
            _ => return Ok(()),
        };
        let owner = item.id.key();
        if callbacks
            .scripts
            .as_ref()
            .unwrap_or(self.base)
            .detached
            .get(&owner)
            .is_some_and(|s| s.contains(&event))
        {
            return Ok(());
        }
        let staged = callbacks.scripts.get_or_insert_with(|| self.base.clone());
        let script = staged
            .replacements
            .get(&owner)
            .and_then(|events| events.get(&event))
            .copied()
            .unwrap_or(script);
        let program = Script::load(vfs, script)?;
        let previous_scenery = if program.code().loops_over_scenery() {
            let world = self.world.ok_or("Missing item scenery context")?;
            let tile = world
                .item_event_tile(item, place)
                .ok_or("Missing item location")?;
            Some(staged.scenery.replace(world.script_scenery_vicinity(tile)?))
        } else {
            None
        };
        let attachment = Attachment {
            owner,
            event,
            script,
            initial,
        };
        let invocation = Invocation {
            attachment: &attachment,
            triggerer,
            position: 0,
            hour: self.hour,
            follows_player: None,
            npc_flags: None,
            locations: [
                (triggerer == Actor::Player).then_some(self.pc).flatten(),
                None,
            ],
            met: None,
        };
        staged.item_hidden = Some(item.flags & ITEM_NO_DISPLAY != 0);
        staged.item_event = Some(script::ItemEvent {
            container_names: self.containers.iter().map(|c| c.1).collect(),
            ..Default::default()
        });
        staged.item_off = item.effective.flags.value().map(|flags| flags & 2 != 0);
        staged.item_written_start = (item.category == 13).then_some(item.stats.written_start);
        // SAT_GET_STAT on the triggering PC uses effective stats, including
        // the speech Intelligence override, even outside a conversation.
        let player_stats = self
            .world
            .filter(|_| triggerer == Actor::Player)
            .map(|w| w.character_statistics().script_values());
        // A transfer can run inside another script. Resolve this callback's
        // print against its own DLG and publish it only if placement commits.
        let outer_lines = staged.print_lines.replace(Vec::new());
        let execution = program
            .execute_with_stats(vfs, &invocation, staged, player_stats.as_ref())
            .map_err(|e| format!("{}: {e}", program.source))?;
        if let Some(message) = interaction::printed_feedback(
            vfs,
            staged,
            &program,
            event != Event::Destroy && self.owner_female,
        )? {
            staged.item_feedback = Some(message);
        }
        staged.print_lines = outer_lines;
        if event == Event::Destroy && execution.outcome != (Outcome::Return { run_default: true }) {
            return Err(format!("{} prevented key consolidation", program.source));
        }
        let effects = staged
            .item_event
            .take()
            .expect("installed inventory callback context");
        if let Some(previous) = previous_scenery {
            let scenery = std::mem::replace(&mut staged.scenery, previous).unwrap();
            callbacks.toggled_scenery.extend(scenery.toggled);
        }
        for level in effects.quest_experience {
            callbacks.xp.push(self.rules.reward(level)?);
        }
        if effects.destroy {
            callbacks.destroyed.insert(item.id);
        }
        let mut frames = FrameCache::default();
        for (index, number) in effects.art_numbers {
            let (id, _, art) = self.containers[index];
            let current = callbacks
                .art
                .get(&id)
                .map(|a| a.0)
                .or(art)
                .ok_or("Missing container ART")?;
            if let Some(art) = mobile::changed_prop_art(vfs, &mut frames, 2, current, number)
                .map_err(|e| e.to_string())?
            {
                callbacks.art.insert(id, art);
            }
        }
        if staged.item_hidden.take() == Some(true) {
            item.flags |= ITEM_NO_DISPLAY;
        } else {
            item.flags &= !ITEM_NO_DISPLAY;
        }
        if let Some(off) = staged.item_off.take() {
            item.set_off(off);
        }
        if let Some(start) = staged.item_written_start.take() {
            item.stats.written_start = start;
        }
        staged.last_item_event = Some(json!({"attachment":attachment,"triggerer":triggerer,
            "source":crate::content::diagnostics::source(&program.source),"execution":execution}));
        Ok(())
    }
}

impl InteractiveWorld {
    fn take_all(&mut self, vfs: &mut Vfs, target: &str) -> Result<(), String> {
        if self.stealing_from(parse_id(target)?) {
            return Err("Select one item to pick pocket".into());
        }
        if self.trading() {
            return Err("Take all is unavailable while trading".into());
        }
        let id = parse_id(target)?;
        let source = self.inventory_owner(target)?;
        let mut records = self.records(vfs);
        let container = if matches!(source, Owner::OriginalObject(..)) {
            self.check_actor_inventory(id)?;
            None
        } else {
            let c = records.container(id)?;
            c.check_access(self, id, self.cache.hour)?;
            Some(c)
        };
        let loot = records.layout(&self.cache.inventory.state, &source, container.as_ref())?;
        let mut slots: Vec<_> = loot.grid.items.into_iter().collect();
        slots.sort_unstable_by_key(|(_, (slot, _))| *slot);
        let mut remaining = 0;
        let mut reason = None;
        let revision = self.inventory_revision();
        self.cache.inventory.looting_all = true;
        for (id, _) in slots {
            if !item_visible(&loot.items[&id]) {
                continue;
            }
            if let Err(error) = self.move_item(
                vfs,
                &id.key(),
                Move::Transfer(source.clone(), Owner::Player, None, Access::Player),
                self.cache.hour,
                None,
            ) {
                reason.get_or_insert(error);
                remaining += 1;
            }
        }
        self.cache.inventory.looting_all = false;
        if (self.inventory_revision() != revision || loot.items.is_empty())
            && let Some(container) = container
            && let Some(collapse) =
                container.plan_collapse(&mut self.records(vfs), self, id, None)?
        {
            collapse.commit(self);
        }
        reason.map_or(Ok(()), |reason| {
            Err(format!("{remaining} item(s) left: {reason}"))
        })
    }

    fn arrange_inventory(
        &mut self,
        vfs: &mut Vfs,
        target: Option<&str>,
        vertical: bool,
    ) -> Result<(), String> {
        let mut records = self.records(vfs);
        let state = &self.cache.inventory.state;
        let mut planned = Vec::new();
        for owner in ["player"]
            .into_iter()
            .chain(target.filter(|_| !self.trading() && self.theft.is_none()))
        {
            let owner = self.inventory_owner(owner)?;
            let container = match &owner {
                Owner::Container(_, id) => {
                    let container = records.container(*id)?;
                    container.check_access(self, *id, self.cache.hour)?;
                    Some(container)
                }
                _ => None,
            };
            let mut layout = records.layout(state, &owner, container.as_ref())?;
            let mut moving = Vec::new();
            layout.grid.items.retain(|id, entry| {
                let (slot, cells) = *entry;
                let item = &layout.items[id];
                if check_move(item, state).is_err() {
                    return true;
                }
                moving.push((std::cmp::Reverse((cells[1], cells[0])), slot, *id));
                false
            });
            moving.sort_unstable();
            let mut changes = Vec::new();
            for (_, previous, id) in moving {
                let item = layout.items.remove(&id).expect("layout item");
                let cells = item.footprint.cells;
                let slot = layout
                    .grid
                    .fit_ordered(id, cells, owner.rows(), None, vertical)
                    .ok_or("Inventory cannot be arranged within its capacity")?;
                layout.grid.items.insert(id, (slot, cells));
                if previous != slot {
                    changes.push((item, slot));
                }
            }
            planned.push((Place::Owned(owner), layout.grid, changes));
        }
        let session = &mut self.cache.inventory;
        for (place, grid, changes) in planned {
            for (item, slot) in changes {
                session
                    .state
                    .relocate(item, place.clone(), Some((&grid, Some(slot))))
                    .expect("arrangement slots validated before commit");
                session.revision += 1;
            }
        }
        Ok(())
    }

    pub(super) fn container_unlocked(&self, id: OriginalId) -> bool {
        self.cache
            .inventory
            .unlocked
            .get(&self.map)
            .is_some_and(|ids| ids.contains(&id))
    }

    pub(super) fn unlock_container(
        &mut self,
        vfs: &mut Vfs,
        id: OriginalId,
    ) -> Result<bool, String> {
        let container = self.records(vfs).container(id)?;
        if container.scripted
            || container.unlock.is_some()
            || container.on_use.is_some()
            || self
                .cache
                .door_states
                .flags(abilities::LockId::Container(id), container.subtype_flags)
                & 6
                != 0
        {
            return Err("Container has a scripted, jammed or magical restriction".into());
        }
        if container.flags & (UNAVAILABLE | CLICK_THROUGH | 0x1000) != 0 {
            return Err("Container is unavailable".into());
        }
        if self
            .cache
            .door_states
            .flags(abilities::LockId::Container(id), container.subtype_flags)
            & 1
            == 0
            || container.subtype_flags & (8 | 0x80) != 0
        {
            return Ok(false);
        }
        let session = &mut self.cache.inventory;
        let changed = session
            .unlocked
            .entry(self.map.clone())
            .or_default()
            .insert(id);
        session.revision += u64::from(changed);
        Ok(changed)
    }

    pub fn inherit_object_state(&mut self, previous: &mut Self) {
        self.arrive_with_followers(previous);
        self.cache.inventory = std::mem::take(&mut previous.cache.inventory);
        self.cache.inventory.combat.new_map();
        self.install_script_state(std::mem::take(&mut previous.cache.scripts));
        if let (Some(player), Some(old)) = (&mut self.cache.player, &previous.cache.player) {
            player.appearance = Arc::clone(&old.appearance);
        }
        self.cache.update_character_sector();
        self.cache.update_character_movement();
        if !self.cache.active.is_empty() {
            self.cache.activate(&self.cache.active.clone());
        }
    }
}

fn item_visible(item: &Item) -> bool {
    item.flags & ITEM_NO_DISPLAY == 0
        && item
            .effective
            .flags
            .value()
            .is_none_or(|flags| flags & UNAVAILABLE == 0)
}

fn check_removal(item: &Item) -> Result<(), String> {
    (item.flags & ITEM_NO_DROP == 0)
        .then_some(())
        .ok_or_else(|| "Original item cannot be removed from its owner".into())
}

fn check_item(item: &Item, state: &State) -> Result<u32, String> {
    if item.scripted {
        return Err("Item requires an inventory script transaction".into());
    }
    check_move(item, state)
}

fn check_move(item: &Item, state: &State) -> Result<u32, String> {
    check_move_access(item, state, false)
}

fn check_move_access(item: &Item, state: &State, scripted_transfer: bool) -> Result<u32, String> {
    let flags = item
        .effective
        .flags
        .value()
        .ok_or("Unresolved item visibility flags")?;
    // Named script transfers can address an OFF item, including one still
    // in the original wearer's slot. Its InsertItem can make it visible.
    let unavailable = if scripted_transfer {
        UNAVAILABLE & !2
    } else {
        UNAVAILABLE
    };
    if flags & unavailable != 0
        || (!scripted_transfer && item.flags & ITEM_NO_DISPLAY != 0)
        || item.scripted && item.stats.other_inventory_events
        || !state.changes.contains_key(&item.id)
            && item.authored_slot.is_some_and(|slot| {
                (2000..=2009).contains(&slot) || !scripted_transfer && (1000..=1008).contains(&slot)
            })
    {
        return Err(
            "Item is unavailable or requires an unsupported scripted or equipment transaction"
                .into(),
        );
    }
    Ok(flags)
}

enum Move {
    DropGift,
    Create(Owner),
    Grant(Option<usize>),
    Pickup(Option<usize>),
    Drop,
    Transfer(Owner, Owner, Option<usize>, Access),
}

enum Access {
    Theft,
    Player,
    Trade,
    Purchase,
    Script,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed NPC and scroll prototypes"]
    fn installed_script_created_item_checks_nonparty_weight() {
        let (mut w, mut r) = npc::tests::scene_at("5065", Some((325, 367)), None);
        let npc = npc::tests::actors(&w, script::Event::Dialogue, 1653)[0];
        assert!(!w.cache.scripts.following(&npc.key()));
        let owner = w.actor_owner(npc);
        let proto = crate::prototype::SerializedPrototypeId(11159);
        let state = &mut w.cache.inventory.state;
        let load = state.generated_id();
        let mut item =
            Session::load_item_prototype(&mut r.vfs, &mut r.frames, load, proto).unwrap();
        item.stats.weight = Some(i32::MAX);
        state.next_generated = state.next_item_counter().unwrap();
        state.put(item, Place::Owned(owner), Some(0));
        let created = state.generated_id();
        w.create_script_item(&mut r.vfs, proto, &npc.key()).unwrap();
        let tile = w.cache.npc(w.actor_order(npc).unwrap()).unwrap().1;
        assert_eq!(
            w.cache.inventory.state.changes[&created].place,
            Place::Ground(w.map.clone(), tile)
        );
    }

    #[test]
    #[ignore = "requires installed progression and player data"]
    fn installed_level_feedback_survives_restart_without_replaying() {
        use crate::developer::PlayerCommand;
        let scene =
            |save: Option<&InteractiveWorld>| npc::tests::scene_at("5011", Some((80, 102)), save);
        let sounds = |w: &mut InteractiveWorld| {
            w.take_sounds()
                .map(|s| match s {
                    SoundEvent::LevelsGained(n) => n,
                    _ => 0,
                })
                .sum::<usize>()
        };
        let (mut w, mut r) = scene(None);
        w.player_command(r.resources(), PlayerCommand::AddPoints(1))
            .unwrap();
        w.player_command(r.resources(), PlayerCommand::AddXp(2099))
            .unwrap();
        assert!(!w.level_up_notice());
        assert_eq!(sounds(&mut w), 0);

        // A later rejection in the same gameplay transaction rolls back its feedback too.
        let rejected: Result<(), String> = w.exchange(|w| {
            w.player_command(r.resources(), PlayerCommand::AddXp(1))?;
            Err("rejected".into())
        });
        assert!(rejected.is_err());
        assert!(!w.level_up_notice());
        assert_eq!(sounds(&mut w), 0);

        w.player_command(r.resources(), PlayerCommand::AddXp(1))
            .unwrap();
        assert!(w.level_up_notice());
        let (mut restored, mut reader) = scene(Some(&w));
        assert_eq!(sounds(&mut w), 1);
        assert_eq!(sounds(&mut w), 0);
        assert!(restored.level_up_notice());
        assert_eq!(sounds(&mut restored), 0);
        let follower = restored.open_character_sheet(false);
        assert!(restored.level_up_notice());
        drop(follower);
        let editor = restored.open_character_sheet(true);
        assert!(!restored.level_up_notice());
        restored
            .player_command(reader.resources(), PlayerCommand::AddXp(5600))
            .unwrap();
        assert_eq!(restored.character_statistics().base[17], 4);
        assert_eq!(sounds(&mut restored), 2);
        drop(editor);
        assert!(!restored.level_up_notice());
        assert!(restored.character_statistics().base[21] > 0);
        let (mut reopened, _) = scene(Some(&restored));
        assert!(!reopened.level_up_notice());
        assert_eq!(sounds(&mut reopened), 0);
        let mut legacy = serde_json::to_value(w.save_objects()).unwrap();
        legacy.as_object_mut().unwrap().remove("level_up_notice");
        let migrated: Objects = serde_json::from_value(legacy).unwrap();
        assert_eq!(
            serde_json::to_value(migrated).unwrap()["level_up_notice"],
            false
        );
    }

    #[test]
    fn original_key_codes() {
        for (lock, key, allowed) in [
            (0, 0, false),
            (0, 1, false),
            (1, 0, false),
            (1, 62, true),
            (62, 1, true),
            (3, 3, true),
            (3, 14, false),
        ] {
            assert_eq!(key_matches(lock, key), allowed);
        }
    }

    #[test]
    #[ignore = "requires installed Tarant personal inventory and shop key"]
    fn installed_transferred_merchant_key_follows_its_owner_after_load() {
        let tile = (62025, 65627);
        let (mut w, mut r) = npc::tests::campaign_at(tile, None);
        let id = parse_id("2:1d902fc1ce710c4cbb0482040169b2f3").unwrap();
        let key = w
            .mobile_index
            .get()
            .unwrap()
            .personal_keys(id)
            .iter()
            .find(|(_, code)| *code == 27)
            .unwrap()
            .0;
        w.move_item(
            &mut r.vfs,
            &key.key(),
            Move::Transfer(w.actor_owner(id), Owner::Player, None, Access::Script),
            12,
            None,
        )
        .unwrap();
        let (loaded, _) = npc::tests::campaign_at(tile, Some(&w));
        assert_eq!(loaded.cache.inventory.matching_key(27), Some(key));
        assert!(!loaded.npc_keys(id, false).contains(&27));
        assert!(loaded.npc_keys(id, true).contains(&27));
    }

    #[test]
    #[ignore = "requires the installed original game"]
    fn original_inventory_transactions_survive_eviction_and_map_changes() {
        let game = std::env::var_os("ARCANUM_GAME_DIR").expect("set ARCANUM_GAME_DIR");
        let open = || Vfs::from_game(&game, crate::vfs::Policy::Ce).unwrap();
        let mut data = open();
        let catalog = crate::content::maps::Catalog::load(&mut data).unwrap();
        let size = (936, 500);
        let make_world = |map: &str, tile| {
            let mut vfs = open();
            let map = catalog.find(map).unwrap();
            let region = map.files(&mut vfs).unwrap().bounds();
            let camera = region.camera(tile).unwrap();
            let mut stream = WorldStream::new(vfs, map.directory.clone(), region, tile)
                .unwrap()
                .with_player()
                .unwrap();
            stream.prepare(&camera, size).unwrap();
            let world = stream.into_interactive(|| {}, false).unwrap();
            (world, camera)
        };
        let tile = (80, 102);
        let (mut world, camera) = make_world("5011", tile);
        world.start_player().unwrap();
        let chest = "2:98fd05e54e0ed4118f1d00e02920220c";
        let contents = world.inspect_inventory(&mut data, chest).unwrap();
        let rng = world.cache.inventory.loot_random;
        InventoryReader::new(open())
            .use_container(&mut world, parse_id(chest).unwrap())
            .unwrap();
        assert_eq!(world.take_container_request().as_deref(), Some(chest));
        assert_eq!(world.inspect_inventory(&mut data, chest).unwrap(), contents);
        assert_eq!(world.cache.inventory.loot_random, rng);
        assert_eq!(
            (contents["columns"].as_u64(), contents["rows"].as_u64()),
            (Some(10), Some(96))
        );
        let item = contents["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["footprint"][0].as_u64().unwrap() > 1 && item["slot"].is_number())
            .expect("original chest has a multi-cell item");
        let id = item["id"].as_str().unwrap();
        assert!(item["footprint_source"]["path"].is_string());
        let fail = world.transfer_item(&mut data, id, chest, "player", Some(9), None);
        assert!(fail.unwrap_err().contains("does not fit"));
        assert_eq!(world.inspect_item_owner(&mut data, id).unwrap(), *item);
        assert!(world.pickup_item(&mut data, id, None).is_err());
        world
            .transfer_item(&mut data, id, chest, "player", Some(2), None)
            .unwrap();
        assert!(
            world
                .transfer_item(&mut data, id, chest, "player", None, None)
                .is_err()
        );
        assert_eq!(
            world.inspect_inventory(&mut data, "player").unwrap()["rows"],
            12
        );
        let carried = world.inspect_item_owner(&mut data, id).unwrap();
        assert_eq!(carried["current"]["kind"], "player");

        // Persist base character data and the modified original item independently of caches.
        world.cache.inventory.character.base[0] = 13;
        let saved = serde_json::to_vec(&world.save_objects()).unwrap();
        let saved = serde_json::from_slice(&saved).unwrap();
        let map = catalog.find("5011").unwrap();
        let region = map.files(&mut data).unwrap().bounds();
        let mut stream = WorldStream::new(open(), map.directory.clone(), region, tile)
            .unwrap()
            .with_saved_player(DoorStates::default(), &saved, &catalog)
            .unwrap();
        stream.prepare(&camera, size).unwrap();
        let mut restored = stream.into_interactive(|| {}, false).unwrap();
        restored.start_player().unwrap();
        assert_eq!(restored.cache.inventory.character.base[0], 13);
        assert_eq!(restored.inspect_item_owner(&mut data, id).unwrap(), carried);

        // A faded wall lies between the camera and this authored room tile.
        let (mut room, _) = make_world("5011", (84, 104));
        room.inherit_object_state(&mut world);
        room.drop_item(&mut data, id).unwrap();
        let (&key, _) = room.cache.dropped_targets.first_key_value().unwrap();
        let raster = room
            .cache
            .ordered
            .iter()
            .find(|raster| raster.key == key)
            .unwrap();
        let sprite = raster.frame_draw(&raster.frame);
        let (x, y) = crate::compositor::sprite_origin(sprite.frame, sprite.anchor);
        let width = sprite.frame.width as usize;
        assert!(
            sprite
                .frame
                .pixels
                .iter()
                .enumerate()
                .any(|(offset, pixel)| {
                    let point = (x + (offset % width) as i64, y + (offset / width) as i64);
                    pixel[3] > 0
                        && room.cache.pick(point, room.reference, Duration::ZERO) == Some(key)
                })
        );
        room.pickup_item(&mut data, id, Some(2)).unwrap();
        world.inherit_object_state(&mut room);

        let (mut away, _) = make_world("5078", (2087, 2018));
        away.inherit_object_state(&mut world);
        assert_eq!(away.inspect_item_owner(&mut data, id).unwrap(), carried);
        world.inherit_object_state(&mut away);
        world.drop_item(&mut data, id).unwrap();
        let on_ground = world.inspect_item_owner(&mut data, id).unwrap();
        assert_eq!(on_ground["current"]["tile"], json!(tile));
        let rendered_count = |world: &InteractiveWorld| {
            let id = parse_id(id).unwrap();
            world
                .cache
                .ordered
                .iter()
                .filter(|r| {
                    matches!(
                        world.cache.dropped_targets.get(&r.key).map(|target| &target.action),
                        Some(interaction::Action::Pickup(picked)) if *picked == id
                    )
                })
                .count()
        };
        assert_eq!(rendered_count(&world), 1);
        let dropped = *world.cache.dropped_targets.keys().next().unwrap();
        assert!(matches!(
            world.cache.target(dropped).map(|target| &target.action),
            Some(interaction::Action::Pickup(picked)) if *picked == parse_id(id).unwrap()
        ));
        world.cache.activate(&[]);
        let ground_sector = tile_sector_id(tile);
        while world.cache.entries.contains_key(&ground_sector) {
            assert!(world.cache.evict(1, &[], false));
        }
        assert_eq!(world.inspect_item_owner(&mut data, id).unwrap(), on_ground);
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            world.receive();
            if world.prepare(&camera, size, (0, 0)).unwrap().ready {
                break;
            }
            assert!(Instant::now() < deadline, "sector reload timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(world.cache.entries.contains_key(&ground_sector));
        assert_eq!(rendered_count(&world), 1);

        away.inherit_object_state(&mut world);
        assert_eq!(away.inspect_item_owner(&mut data, id).unwrap(), on_ground);
        assert_eq!(rendered_count(&away), 0);
        assert!(away.pickup_item(&mut data, id, None).is_err());
        world.inherit_object_state(&mut away);
        assert_eq!(rendered_count(&world), 1);
        world.pickup_item(&mut data, id, Some(2)).unwrap();
        assert_eq!(rendered_count(&world), 0);
        world
            .transfer_item(
                &mut data,
                id,
                "player",
                chest,
                item["slot"].as_u64().map(|s| s as usize),
                None,
            )
            .unwrap();
        assert_eq!(world.inspect_inventory(&mut data, chest).unwrap(), contents);
    }
}
