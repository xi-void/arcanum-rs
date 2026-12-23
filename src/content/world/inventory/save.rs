//! Persistent object transactions. Immutable item data is resolved from VFS on load.
use super::*;
use crate::content::maps::Catalog;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct Objects {
    #[serde(default)]
    level_up_notice: bool,
    #[serde(default)]
    hotkeys: [Option<HotkeyAbility>; HOTKEY_COUNT],
    #[serde(default)]
    container_art: Vec<(OriginalId, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scenery_art: Vec<(String, (u64, usize), u32)>,
    #[serde(default)]
    combat: combat::Combat,
    #[serde(default)]
    encounter: casting::encounters::Schedule,
    #[serde(default)]
    accounts: trade::Accounts,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    identified_originals: BTreeMap<String, BTreeSet<OriginalId>>,
    #[serde(default)]
    restocks: stock::Events,
    #[serde(default)]
    spent_sources: Option<BTreeMap<String, BTreeSet<OriginalId>>>,
    #[serde(default)]
    loot_random: crate::random::Random,
    #[serde(default)]
    skill_random: crate::random::Random,
    #[serde(default)]
    recharges: BTreeMap<String, use_action::Recharge>,
    #[serde(default)]
    magick: casting::State,
    character: Character,
    #[serde(default)]
    piles: Vec<(OriginalId, String, Tile)>,
    #[serde(default)]
    decay: Vec<(OriginalId, u64)>,
    next_generated: u64,
    items: Vec<SavedItem>,
    unlocked: BTreeMap<String, Vec<OriginalId>>,
}

impl Objects {
    pub(in crate::content) fn player_header(&self) -> (&str, i32, i32) {
        (
            &self.character.name,
            self.character.portrait,
            self.character.base[17],
        )
    }
}

#[derive(Serialize, Deserialize)]
struct SavedItem {
    id: OriginalId,
    prototype: u32,
    category: u32,
    origin_map: String,
    instance: String,
    #[serde(default)]
    identified: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    no_display: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    off: Option<bool>,
    #[serde(default)]
    structural_damage: Option<i32>,
    #[serde(default)]
    durability_adjustment: Option<i32>,
    #[serde(default)]
    broken: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    insert_stat: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wield: Option<crate::content::script::AppliedWield>,
    quantity: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    written_start: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    uses_remaining: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key_codes: Option<Vec<i32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key_order: Option<u64>,
    place: Place,
    slot: Option<usize>,
    order: usize,
}

impl InteractiveWorld {
    pub fn starting_possessions(&self) -> Objects {
        let mut objects = self.save_objects();
        let carried_rings: BTreeSet<_> = objects
            .items
            .iter()
            .filter(|i| i.category == 12 && i.place == Place::Owned(Owner::Player))
            .map(|i| i.id)
            .collect();
        objects.items.retain(|item| {
            matches!(item.place, Place::Owned(Owner::Player) | Place::Equipped(_))
                || matches!(item.place, Place::Keyring(ring) if carried_rings.contains(&ring))
        });
        // Discarded merchant records can leave gaps in the transaction sequence.
        objects.items.sort_by_key(|item| item.order);
        for (order, item) in objects.items.iter_mut().enumerate() {
            item.order = order;
        }
        objects.accounts.clear();
        objects.identified_originals.clear();
        objects.restocks.clear();
        objects.spent_sources = Some(BTreeMap::new());
        objects.container_art.clear();
        objects.scenery_art.clear();
        objects
    }

    pub fn save_objects(&self) -> Objects {
        let session = &self.cache.inventory;
        Objects {
            level_up_notice: session.level_up_notice.pending,
            hotkeys: session.state.hotkeys,
            scenery_art: session
                .scenery_art
                .iter()
                .flat_map(|(map, changes)| {
                    changes
                        .iter()
                        .map(|(id, (art, _))| (map.clone(), *id, *art))
                })
                .collect(),
            container_art: session
                .container_art
                .iter()
                .map(|(id, (art, _))| (*id, *art))
                .collect(),
            combat: session.combat.snapshot(self.cache.effect_time),
            encounter: session.encounter.clone(),
            accounts: session.accounts.clone(),
            identified_originals: session.state.identified_originals.clone(),
            restocks: session.restocks.clone(),
            spent_sources: Some(session.state.spent_sources.clone()),
            loot_random: session.loot_random,
            magick: session.magick.clone(),
            character: session.character.clone(),
            skill_random: session.skill_random,
            recharges: session.recharges.clone(),
            piles: session
                .piles
                .iter()
                .map(|(&id, p)| (id, p.map.clone(), p.container.tile))
                .collect(),
            decay: session.decay.iter().map(|(&id, &due)| (id, due)).collect(),
            next_generated: session.state.next_generated,
            items: session
                .state
                .changes
                .values()
                .map(|change| {
                    let item = &change.item;
                    SavedItem {
                        id: item.id,
                        prototype: item.prototype,
                        category: item.category,
                        origin_map: item.origin_map.clone(),
                        instance: item.instance_source.virtual_path.clone(),
                        identified: item.flags & 1 != 0,
                        no_display: Some(item.flags & ITEM_NO_DISPLAY != 0),
                        off: item
                            .scripted
                            .then(|| item.effective.flags.value().map(|f| f & 2 != 0))
                            .flatten(),
                        insert_stat: item.insert_stat,
                        wield: session.wielded.get(&item.id).and_then(|p| p.applied.get()),
                        broken: item.broken(),
                        structural_damage: Some(item.stats.hp[2]),
                        durability_adjustment: Some(item.stats.hp[1]),
                        quantity: item.stats.quantity,
                        written_start: (item.category == 13).then_some(item.stats.written_start),
                        uses_remaining: item.healing_kit().then_some(item.stats.uses_remaining),
                        key_codes: (item.category == 12).then(|| item.stats.key_ids.clone()),
                        key_order: item.key_order,
                        place: change.place.clone(),
                        slot: change.slot,
                        order: change.order,
                    }
                })
                .collect(),
            unlocked: session
                .unlocked
                .iter()
                .map(|(map, ids)| (map.clone(), ids.iter().copied().collect()))
                .collect(),
        }
    }
}

impl WorldStream {
    pub fn with_saved_player(
        mut self,
        doors: DoorStates,
        objects: &Objects,
        catalog: &Catalog,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let (inventory, appearance) = objects.restore(&mut self.loader.vfs, catalog)?;
        self = self.prepare_player(None, Some((inventory, appearance)), None)?;
        self.cache.door_states = doors;
        Ok(self)
    }
}

impl Objects {
    fn restore(
        &self,
        vfs: &mut Vfs,
        catalog: &Catalog,
    ) -> Result<(Session, Arc<Appearance>), Box<dyn std::error::Error>> {
        let mut session = Session::default();
        session.state.next_generated = self.next_generated;
        session.character = self.character.clone();
        session.level_up_notice.pending = self.level_up_notice;
        if let Some(haggle) = session.character.legacy_haggle.take() {
            session.character.basic_skills[9] = haggle;
        }
        session.character.validate_progression()?;
        session.character.sector_aptitude = 0;
        let backgrounds = load_mes(vfs, "rules/backgrnd.mes")?;
        session.load_rules(vfs, &backgrounds)?;
        self.combat.validate()?;
        let mut casters = BTreeSet::new();
        for cast in &self.combat.casts {
            cast.validate(&session)?;
            if !casters.insert(cast.caster) {
                return Err("Duplicate saved follower cast".into());
            }
        }
        session.combat = self.combat.clone();
        session.combat.restoring_fatigue = true;
        session.combat.invalidate_fatigue();
        session.magick = self.magick.clone();

        let mut orders = BTreeSet::new();
        let mut equipment = BTreeMap::new();
        let mut owners = BTreeSet::new();
        let mut occupied = self.hotkeys.map(|entry| entry.is_some());
        for ability in self.hotkeys.iter().flatten() {
            if !ability.valid() {
                return Err("Invalid saved hotkey ability".into());
            }
        }
        session.state.hotkeys = self.hotkeys;
        let mut indices = BTreeMap::new();
        let mut regions = BTreeMap::new();
        let mut frames = FrameCache::default();
        for (map, id, art) in &self.scenery_art {
            exact_map(catalog, map)?;
            let frame = mobile::prop_asset(vfs, &mut frames, &mut BTreeMap::new(), 3, *art)?;
            if Coordinates::from_id(id.0).is_none()
                || session
                    .scenery_art
                    .entry(map.clone())
                    .or_default()
                    .insert(*id, (*art, frame))
                    .is_some()
            {
                return Err("Invalid or duplicate saved scenery ART change".into());
            }
        }
        for &(id, art) in &self.container_art {
            let frame = mobile::prop_asset(vfs, &mut frames, &mut BTreeMap::new(), 2, art)?;
            if session.container_art.insert(id, (art, frame)).is_some() {
                return Err("Duplicate container ART change".into());
            }
        }
        for (id, map, tile) in &self.piles {
            if id.kind != u16::MAX
                || id.payload[8..] != [0; 8]
                || u64::from_le_bytes(id.payload[..8].try_into()?) >= self.next_generated
                || session.piles.contains_key(id)
                || exact_map(catalog, map)?
                    .files(vfs)?
                    .bounds()
                    .camera(*tile)
                    .is_none()
            {
                return Err("Invalid saved junk pile".into());
            }
            session
                .piles
                .insert(*id, debris::Pile::load(vfs, map, *id, *tile)?);
        }
        for saved in &self.items {
            if !(5..=14).contains(&saved.category)
                || saved.order >= self.items.len()
                || !orders.insert(saved.order)
                || session.piles.contains_key(&saved.id)
                || session.state.changes.contains_key(&saved.id)
            {
                return Err("Invalid or duplicate item identity or transaction order".into());
            }
            let generated = saved.id.kind == u16::MAX;
            if generated
                && (saved.id.payload[8..] != [0; 8]
                    || u64::from_le_bytes(saved.id.payload[..8].try_into()?) >= self.next_generated)
            {
                return Err("Generated item ID exceeds the saved allocator".into());
            }
            let mut item = if saved.origin_map.is_empty() && generated {
                Session::prototype_item(
                    vfs,
                    &mut frames,
                    saved.id,
                    saved.prototype,
                    saved.category,
                )?
            } else {
                let index = map_index(vfs, catalog, &mut indices, &saved.origin_map)?;
                let (_, bytes) = read_bounded(vfs, &saved.instance, MAX_PROTOTYPE_BYTES)?;
                let original = objects::decode_instance(&bytes)?.id;
                if (!generated && original != saved.id)
                    || index.path(original) != Some(&saved.instance)
                {
                    return Err("Saved item no longer matches its original record".into());
                }
                let mut records = records(vfs, &saved.origin_map, Some(index));
                records.item(original, &State::default())?
            };
            if generated
                && !saved.origin_map.is_empty()
                && !matches!(item.category, 6 | 8)
                && !session.magick.generated_inventory_source(&item)
                || item.prototype != saved.prototype
                || item.category != saved.category
                || item.stats.quantity.is_some() != saved.quantity.is_some()
                || saved
                    .quantity
                    .is_some_and(|quantity| quantity > i32::MAX as u32)
            {
                return Err("Saved item does not match its original definition".into());
            }

            item.id = saved.id;
            item.generated = generated;
            if let Some(codes) = &saved.key_codes {
                if item.category != 12 {
                    return Err("Saved keyring contents on a non-ring item".into());
                }
                item.stats.key_ids.clone_from(codes);
                item.refresh_keyring_art(vfs);
            }
            if matches!(item.category, 11 | 12) {
                item.key_order = saved.key_order.or(Some(saved.order as u64));
            }
            if saved.identified {
                item.identify();
            }
            if let Some(hidden) = saved.no_display {
                item.flags =
                    (item.flags & !ITEM_NO_DISPLAY) | (u32::from(hidden) * ITEM_NO_DISPLAY);
            }
            if let Some(off) = saved.off {
                item.set_off(off);
            }
            if saved.broken {
                item.set_broken();
            }
            if let Some(adj) = saved.durability_adjustment {
                item.stats.hp[1] = adj;
                item.set_broken_art(saved.broken);
            }
            if let Some(damage) = saved.structural_damage {
                if damage < 0 {
                    return Err("Invalid saved item damage".into());
                }
                item.stats.hp[2] = damage;
            }
            item.insert_stat = saved.insert_stat;
            if let Some(uses) = saved.uses_remaining {
                if item.category != 14 || uses < 0 {
                    return Err("Invalid saved healing kit charges".into());
                }
                item.stats.uses_remaining = uses;
            }
            if let Some(start) = saved.written_start {
                if item.category != 13 {
                    return Err("Saved written text on a non-written item".into());
                }
                item.stats.written_start = start;
            }
            item.stats.quantity = saved.quantity;
            match &saved.place {
                Place::Owned(Owner::Player)
                    if saved.slot.is_some_and(|s| {
                        (HOTKEY_START..HOTKEY_START + HOTKEY_COUNT).contains(&s)
                    }) =>
                {
                    let index = saved.slot.unwrap() - HOTKEY_START;
                    owners.insert(Owner::Player);
                    if std::mem::replace(&mut occupied[index], true)
                        || matches!(item.category, 6 | 8)
                    {
                        return Err("Invalid or occupied physical hotkey location".into());
                    }
                }
                Place::Owned(owner) if saved.slot.is_some() => {
                    if let Owner::Container(map, id) = owner
                        && let Some(pile) = session.piles.get(id)
                    {
                        if &pile.map != map {
                            return Err("Invalid saved junk pile owner".into());
                        }
                        let tile = pile.container.tile;
                        session.ground.insert(
                            saved.id,
                            records(vfs, map, None).ground_art(&item, tile, tile)?,
                        );
                    }
                    owners.insert(owner.clone());
                }
                Place::Equipped(slot) if saved.slot.is_none() => {
                    if equipment.insert(*slot, saved.id).is_some() {
                        return Err("Duplicate equipment slot".into());
                    }
                }
                Place::Ground(map, tile) if saved.slot.is_none() => {
                    if !regions.contains_key(map) {
                        regions.insert(map.clone(), exact_map(catalog, map)?.files(vfs)?.bounds());
                    }
                    if regions[map].camera(*tile).is_none() {
                        return Err("Dropped item is outside the saved map".into());
                    }
                    let art = records(vfs, map, None).ground_art(&item, *tile, *tile)?;
                    session.ground.insert(saved.id, art);
                }
                Place::WornBy(map, id, slot) if saved.slot.is_none() => {
                    if !(session.magick.owns_spawn(map, *id)
                        || map_index(vfs, catalog, &mut indices, map)?.category(*id) == Some(16))
                        || !slot.accepts(
                            item.category,
                            item.inventory_art,
                            item.stats.equipment_flags.unwrap_or_default(),
                        )
                        || session
                            .state
                            .changes
                            .values()
                            .any(|c| c.place == saved.place)
                    {
                        return Err("Invalid summoned equipment slot".into());
                    }
                }
                Place::Consumed if saved.slot.is_none() => {}
                Place::Keyring(_) if item.category == 11 && saved.slot.is_none() => {}
                Place::Retired if saved.slot.is_none() => {}
                Place::Spent
                    if item.category == 8 && saved.quantity == Some(0) && saved.slot.is_none() => {}
                Place::Merged(target) if saved.slot.is_none() && *target != saved.id => {}
                _ => return Err("Invalid saved item placement".into()),
            }
            session.state.changes.insert(
                saved.id,
                super::super::super::inventory::Change {
                    item,
                    place: saved.place.clone(),
                    slot: saved.slot,
                    order: saved.order,
                },
            );
        }

        for &(id, due) in &self.decay {
            let change = session
                .state
                .changes
                .get(&id)
                .ok_or("Missing decaying item")?;
            if session.decay.insert(id, due).is_some() {
                return Err("Duplicate decay timer".into());
            }
            if !matches!(
                &change.place,
                Place::Ground(..) | Place::Owned(Owner::Container(..))
            ) {
                return Err("Invalid decaying item placement".into());
            }
        }
        session.restore_fuses(vfs, catalog)?;
        session.restore_magick(vfs)?;
        for saved in self
            .items
            .iter()
            .filter(|c| matches!(c.place, Place::Equipped(_) | Place::WornBy(..)))
        {
            let c = &session.state.changes[&saved.id];
            if let Some(entry) = session.prepare_wield(vfs, &c.item)? {
                if let Some(applied) = saved.wield {
                    if !(-100..=100).contains(&applied.aptitude)
                        || applied.branch.is_some() != entry.condition.is_some()
                        || applied.alignment.is_some() != entry.uses_alignment()
                        || applied
                            .alignment
                            .is_some_and(|a| !(-1000..=1000).contains(&a))
                    {
                        return Err("Invalid saved wield attachment state".into());
                    }
                    entry.applied.set(Some(applied));
                }
                session.wielded.insert(c.item.id, entry);
            }
        }
        session.refresh_worn();
        session.skill_random = self.skill_random;
        session.loot_random = self.loot_random;
        for (key, event) in &self.recharges {
            let id = parse_id(key)?;
            if event.spent <= 0
                || session
                    .state
                    .changes
                    .get(&id)
                    .is_none_or(|c| c.item.stats.mana_store < event.spent)
            {
                return Err("Invalid saved item mana expenditure".into());
            }
        }
        session.recharges = self.recharges.clone();
        for (&slot, id) in &equipment {
            session.check_equipment(&session.state.changes[id].item, slot)?;
        }
        for change in session.state.changes.values() {
            let mut next = change;
            let mut remaining = session.state.changes.len();
            while let Place::Merged(id) = next.place {
                let target = session
                    .state
                    .changes
                    .get(&id)
                    .ok_or("Missing merged stack target")?;
                if remaining == 0 || !next.item.same_stack_type(&target.item) {
                    return Err("Invalid merged stack chain".into());
                }
                remaining -= 1;
                next = target;
            }
        }
        let mut stored_keys = BTreeMap::<_, BTreeMap<i32, usize>>::new();
        for change in session.state.changes.values() {
            if let Place::Keyring(ring) = change.place {
                let code = change
                    .item
                    .stats
                    .key_ids
                    .first()
                    .copied()
                    .unwrap_or_default();
                *stored_keys
                    .entry(ring)
                    .or_default()
                    .entry(code)
                    .or_default() += 1;
            }
        }
        for (ring, mut counts) in stored_keys {
            let target = session
                .state
                .changes
                .get(&ring)
                .filter(|c| c.item.category == 12)
                .ok_or("Missing saved keyring")?;
            for code in &target.item.stats.key_ids {
                if let Some(count) = counts.get_mut(code) {
                    *count = count.saturating_sub(1);
                }
            }
            if counts.values().any(|&count| count > 0) {
                return Err("Saved keyring is missing a collected key code".into());
            }
        }
        for owner in owners {
            if let Owner::OriginalObject(map, id) = &owner
                && id.kind == u16::MAX
                && !session.magick.owns_spawn(map, *id)
            {
                return Err("Missing owner of generated creature inventory".into());
            }
            let (mut records, container) = if let Owner::Container(map, id) = &owner {
                let index = map_index(vfs, catalog, &mut indices, map)?;
                let mut records = records(vfs, map, Some(index));
                records.piles = Some(&session.piles);
                let container = records.container(*id)?;
                (records, Some(container))
            } else if let Owner::OriginalObject(map, _) = &owner {
                let index = map_index(vfs, catalog, &mut indices, map)?;
                (records(vfs, map, Some(index)), None)
            } else {
                (records(vfs, "", None), None)
            };
            let mut layout = records.layout(&session.state, &owner, container.as_ref())?;
            for (&id, &(slot, cells)) in &layout.grid.items {
                if layout.grid.fit(id, cells, owner.rows(), Some(slot)) != Some(slot) {
                    return Err("Saved items overlap or exceed inventory capacity".into());
                }
            }
            // Pre-M115 saves could leave already acquired keys loose beside the ring.
            if owner == Owner::Player
                && self.items.iter().any(|i| {
                    i.category == 12
                        && i.place == Place::Owned(Owner::Player)
                        && i.key_codes.is_none()
                })
            {
                let mut keys: Vec<_> = layout
                    .items
                    .values()
                    // Loading an old save must not fire quest/mod script events.
                    .filter(|i| i.category == 11 && i.check_key_retirement().is_ok())
                    .cloned()
                    .collect();
                keys.sort_by_key(|i| std::cmp::Reverse((i.key_order, i.id)));
                for key in keys {
                    layout.insert(&mut session.state, vfs, &owner, key, None)?;
                }
            }
        }
        for (map, ids) in &self.identified_originals {
            let index = map_index(vfs, catalog, &mut indices, map)?;
            if ids.iter().any(|id| {
                !matches!(index.category(*id), Some(5..=14))
                    || session.state.changes.contains_key(id)
            }) {
                return Err("Invalid saved original item identification".into());
            }
        }
        session.state.identified_originals = self.identified_originals.clone();
        for (map, accounts) in &self.accounts {
            let index = map_index(vfs, catalog, &mut indices, map)?;
            for (key, account) in accounts {
                let id = parse_id(key)?;
                if !merchant_exists(&session, index, map, id) || account.gold > i32::MAX as u32 {
                    return Err("Invalid saved merchant account".into());
                }
            }
        }
        if let Some(spent_sources) = &self.spent_sources {
            for (map, ids) in spent_sources {
                let index = map_index(vfs, catalog, &mut indices, map)?;
                if ids.iter().any(|id| index.category(*id) != Some(2)) {
                    return Err("Invalid saved container inventory source identity".into());
                }
            }
            session.state.spent_sources = spent_sources.clone();
        } else {
            // Pre-M98 saves can contain player deposits or withdrawals from a chest
            // without an open marker. Preserve those inventories on the first new open.
            let mut used = BTreeSet::new();
            for change in session.state.changes.values() {
                for place in [&change.item.original, &change.place] {
                    if let Place::Owned(Owner::Container(map, id)) = place
                        && id.kind != u16::MAX
                    {
                        used.insert((map, *id));
                    }
                }
            }
            for (map, id) in used {
                let index = map_index(vfs, catalog, &mut indices, map)?;
                let container = records(vfs, map, Some(index)).container(id)?;
                if container.subtype_flags & OCOF_INVEN_SPAWN_ONCE != 0
                    && container.inventory_source.unwrap_or_default() != 0
                {
                    session
                        .state
                        .spent_sources
                        .entry(map.clone())
                        .or_default()
                        .insert(id);
                }
            }
        }
        for (map, events) in &self.restocks {
            let index = map_index(vfs, catalog, &mut indices, map)?;
            for (key, event) in events {
                let merchant = parse_id(&event.merchant)?;
                let stock = parse_id(key)?;
                // Resolve the same NPC and substitute inventory as open_trade.
                // Generated residents have already been rebuilt by restore_magick.
                let mut records = records(vfs, map, Some(index));
                records.actors = Some(&session);
                if !merchant_exists(&session, index, map, merchant)
                    || records.npc_inventory(merchant)?.restock_owner(merchant) != Some(stock)
                {
                    return Err("Invalid merchant restock identity".into());
                }
                if event.legacy_once_completed {
                    if index.category(stock) != Some(2) {
                        return Err("Invalid completed merchant container identity".into());
                    }
                    session
                        .state
                        .spent_sources
                        .entry(map.clone())
                        .or_default()
                        .insert(stock);
                }
            }
        }
        session.restocks = self.restocks.clone();
        session.encounter = self.encounter.clone();
        session.accounts = self.accounts.clone();
        for (map, ids) in &self.unlocked {
            let index = map_index(vfs, catalog, &mut indices, map)?;
            let mut records = records(vfs, map, Some(index));
            let mut validated = BTreeSet::new();
            for &id in ids {
                records.container(id)?;
                if !validated.insert(id) {
                    return Err("Duplicate unlocked container identity".into());
                }
            }
            session.unlocked.insert(map.clone(), validated);
        }

        let armor = equipment
            .get(&EquipmentSlot::Armor)
            .map(|id| &session.state.changes[id].item);
        let art = session.body_art(armor)?;
        let appearance = Appearance::load(vfs, &mut frames, art)?;
        session.start_manual_turn();
        Ok((session, Arc::new(appearance)))
    }
}

fn merchant_exists(session: &Session, index: &Index, map: &str, id: OriginalId) -> bool {
    index.category(id) == Some(16) || session.magick.owns_spawn(map, id)
}

pub(super) fn records<'a>(vfs: &'a mut Vfs, map: &'a str, index: Option<&'a Index>) -> Records<'a> {
    Records {
        actors: None,
        scripts: None,
        vfs,
        map,
        index,
        piles: None,
        spent_sources: None,
        foreign: None,
        frames: FrameCache::default(),
        prototypes: Prototypes::default(),
    }
}

fn map_index<'a>(
    vfs: &mut Vfs,
    catalog: &Catalog,
    indices: &'a mut BTreeMap<String, Index>,
    map: &str,
) -> Result<&'a Index, String> {
    exact_map(catalog, map)?;
    Ok(indices
        .entry(map.into())
        .or_insert_with(|| Index::load(vfs, map)))
}

fn exact_map<'a>(
    catalog: &'a Catalog,
    directory: &str,
) -> Result<&'a crate::content::maps::Map, String> {
    catalog
        .maps
        .iter()
        .find(|map| map.directory == directory)
        .ok_or_else(|| format!("Save refers to unavailable map {directory:?}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed Shrouded Hills merchants and NPC inventory sources"]
    fn installed_m156_placed_and_generated_restock_identities() {
        let tile = (90243, 84157);
        let (mut w, mut r) = npc::tests::campaign_at(tile, None);
        // Exercise direct NPC stock using an installed prototype with its own
        // inventory source, alongside Lloyd's original substitute container.
        let generated = w.cache.inventory.state.generated_id().key();
        r.prepare_script_spawns(&w, &[(17305, tile)]).unwrap()(&mut w);
        let placed = "2:b134117462fad3118f1d00e02920220c";
        let chest = "2:7adf01cf2e3ad4118f1d00e02920220c";
        for (actor, stock) in [(placed, chest), (generated.as_str(), generated.as_str())] {
            w.open_trade(&mut r.vfs, actor, String::new(), 50, (0, 0))
                .unwrap();
            assert_eq!(w.cache.inventory.restocks[&w.map][stock].merchant, actor);
            w.trade = None;
        }
        let (active, mut reader) = npc::tests::campaign_at(tile, Some(&w));
        let snapshot = |w: &InteractiveWorld| {
            json!([w.save_objects(), w.script_state(), w.player_map_position()])
        };
        let before = snapshot(&active);
        assert_eq!(before[0]["restocks"], json!(w.cache.inventory.restocks));
        assert_eq!(before[0]["accounts"], json!(w.cache.inventory.accounts));
        let catalog = Catalog::load(&mut reader.vfs).unwrap();
        let other_map = &catalog.find("5011").unwrap().directory;
        let dangling = active.cache.inventory.state.generated_id().key();
        for (map, stock, actor) in [
            (&active.map, chest, dangling.as_str()),
            (&active.map, chest, chest),
            (&active.map, chest, generated.as_str()),
            (&active.map, &generated, placed),
            // The original generator is hidden, even though its references
            // match the live child's substitute stock.
            (
                &active.map,
                "2:f01210e3826fd4118f1d00a0cc6511c6",
                "2:eb5b5fe1bf54314582da84da2bc623fc",
            ),
            (other_map, &generated, &generated),
        ] {
            let mut invalid = active.save_objects();
            invalid
                .restocks
                .entry(map.clone())
                .or_default()
                .insert(stock.to_owned(), stock::Restock::new(actor));
            let vfs = Vfs::from_game(
                std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
                crate::vfs::Policy::Ce,
            )
            .unwrap();
            let candidate = WorldStream::new(vfs, active.map.clone(), active.region, tile).unwrap();
            let error = candidate
                .with_saved_player(Default::default(), &invalid, &catalog)
                .err()
                .unwrap();
            assert_eq!(error.to_string(), "Invalid merchant restock identity");
            assert_eq!(snapshot(&active), before);
        }
    }

    #[test]
    #[ignore = "requires installed key and ring prototypes and Classic campaign rules"]
    fn installed_keyring_legacy_hotkeys_and_inconsistent_membership() {
        let (mut w, mut r) = npc::tests::scene_at("5011", Some((80, 102)), None);
        for proto in [13081, 12081] {
            w.grant_items(
                &mut r.vfs,
                crate::prototype::SerializedPrototypeId(proto),
                1,
            )
            .unwrap();
        }
        let mut snapshot = w.save_objects();
        let catalog = Catalog::load(&mut r.vfs).unwrap();
        let ring = snapshot
            .items
            .iter_mut()
            .find(|i| i.category == 12)
            .unwrap();
        ring.key_codes.as_mut().unwrap().clear();
        assert!(
            snapshot
                .restore(&mut r.vfs, &catalog)
                .err()
                .unwrap()
                .to_string()
                .contains("missing a collected key")
        );
        snapshot.items.retain(|i| matches!(i.category, 11 | 12));
        for (i, item) in snapshot.items.iter_mut().enumerate() {
            item.order = i;
            item.slot = Some(HOTKEY_START + i);
            item.place = Place::Owned(Owner::Player);
            item.key_codes = None;
            item.key_order = None;
        }
        let legacy =
            serde_json::from_slice::<Objects>(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
        let (restored, _) = legacy.restore(&mut r.vfs, &catalog).unwrap();
        let ring = restored.matching_key(62).unwrap();
        assert_eq!(restored.state.changes[&ring].item.stats.key_ids, [62]);
        assert!(restored.state.changes[&ring].hotkey().is_some());
        assert_eq!(
            restored
                .state
                .changes
                .values()
                .filter(|c| c.place == Place::Keyring(ring))
                .count(),
            1
        );
    }
}
