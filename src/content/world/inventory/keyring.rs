//! CE item_check_insert / item_insert: a critter's ring carries lock codes.
use super::*;
use std::cmp::Reverse;

impl Item {
    pub(super) fn refresh_keyring_art(&mut self, vfs: &mut Vfs) {
        // TIG inventory disposition, item type 7, art number 1 (empty) or 0 (full).
        let art = Some(0x6000_1007 | (u32::from(self.stats.key_ids.is_empty()) << 17));
        if self.inventory_art != art {
            self.inventory_art = art;
            self.footprint = Footprint::load(vfs, &mut FrameCache::default(), art);
        }
    }

    fn key_code(&self) -> i32 {
        self.stats.key_ids.first().copied().unwrap_or(0)
    }

    fn retirement_script(&self) -> Option<i32> {
        self.effective
            .appearance
            .structure
            .scripts
            .map(|s| s[2].0)
            .filter(|&id| id > 0)
            .or_else(|| {
                (self.scripted && self.stats.carry_scripts[1].0 > 0)
                    .then_some(self.stats.carry_scripts[1].0)
            })
    }

    pub(super) fn check_key_retirement(&self) -> Result<(), String> {
        if let Some(script) = self.retirement_script() {
            return Err(format!(
                "Key {} requires retirement script {script}",
                self.id.key()
            ));
        }
        Ok(())
    }
}

// item_find_key_ring prefers the first filled ring, otherwise the last empty one.
fn preferred_ring<'a>(items: impl Iterator<Item = &'a Item>) -> Option<&'a Item> {
    items.filter(|i| i.category == 12).min_by_key(|i| {
        let order = i.key_order.unwrap_or_default();
        if i.stats.key_ids.is_empty() {
            (true, u64::MAX - order, i.id)
        } else {
            (false, order, i.id)
        }
    })
}

impl InteractiveWorld {
    pub fn journal_keys(&self) -> &[i32] {
        preferred_ring(
            self.cache
                .inventory
                .state
                .changes
                .values()
                .filter_map(|c| (c.place == Place::Owned(Owner::Player)).then_some(&c.item)),
        )
        .map_or(&[], |ring| &ring.stats.key_ids)
    }
}

impl Layout {
    pub(super) fn collects_key(&self, owner: &Owner, item: &Item) -> bool {
        item.category == 11
            && !matches!(owner, Owner::Container(..))
            && self.items.values().any(|i| i.category == 12)
    }

    fn record(&mut self, state: &mut State, item: Item, place: Place, slot: Option<usize>) {
        if let Some(slot) = slot {
            if slot < HOTKEY_START {
                self.grid
                    .items
                    .insert(item.id, (slot, item.footprint.cells));
            }
            self.items.insert(item.id, item.clone());
        } else {
            self.grid.items.remove(&item.id);
            self.items.remove(&item.id);
        }
        state.put(item, place, slot);
    }

    /// Insert a newly acquired item. All capacity checks precede ownership changes.
    pub(super) fn insert(
        &mut self,
        state: &mut State,
        vfs: &mut Vfs,
        owner: &Owner,
        item: Item,
        requested: Option<usize>,
    ) -> Result<Value, String> {
        self.insert_with(state, vfs, owner, item, requested, |_, item| {
            if item.category == 11 {
                item.check_key_retirement()?;
            }
            Ok(())
        })
        .map_err(Into::into)
    }

    pub(super) fn insert_with(
        &mut self,
        state: &mut State,
        vfs: &mut Vfs,
        owner: &Owner,
        mut item: Item,
        requested: Option<usize>,
        mut key_event: impl FnMut(&mut Vfs, &mut Item) -> Result<(), String>,
    ) -> Result<Value, PlacementError> {
        let destination = Place::Owned(owner.clone());
        let from = state.place(&item).report();
        let id = item.id;
        let mut place = destination.clone();
        let mut slot = if self.collects_key(owner, &item) {
            None
        } else {
            Some(
                self.grid
                    .fit(id, item.footprint.cells, owner.rows(), requested)
                    .ok_or(PlacementError::CannotInsert(
                        "Item does not fit in the requested destination",
                    ))?,
            )
        };
        if !matches!(owner, Owner::Container(..)) && matches!(item.category, 11 | 12) {
            item.key_order = Some(
                self.items
                    .values()
                    .filter_map(|i| i.key_order)
                    .max()
                    .unwrap_or_default()
                    .checked_add(1)
                    .ok_or("Key inventory order exhausted")?,
            );
            if let Some(mut ring) = preferred_ring(self.items.values()).cloned() {
                let ring_slot = state
                    .changes
                    .get(&ring.id)
                    .and_then(|c| c.slot)
                    .or_else(|| self.grid.items.get(&ring.id).map(|p| p.0))
                    .ok_or("Carried keyring is missing its inventory location")?;
                if item.category == 11 {
                    key_event(vfs, &mut item)?;
                    ring.stats.key_ids.push(item.key_code());
                    place = Place::Keyring(ring.id);
                } else {
                    ring.stats
                        .key_ids
                        .extend(item.stats.key_ids.drain(..).rev());
                    item.refresh_keyring_art(vfs);
                }
                ring.refresh_keyring_art(vfs);
                // Replacement artwork may have a different footprint in a mod.
                if ring_slot < HOTKEY_START
                    && self
                        .grid
                        .fit(ring.id, ring.footprint.cells, owner.rows(), Some(ring_slot))
                        .is_none()
                {
                    return Err(PlacementError::CannotInsert(
                        "Populated keyring does not fit in its inventory location",
                    ));
                }
                if item.category == 12 {
                    let mut grid = self.grid.clone();
                    if ring_slot < HOTKEY_START {
                        grid.items
                            .insert(ring.id, (ring_slot, ring.footprint.cells));
                    }
                    slot = Some(
                        grid.fit(id, item.footprint.cells, owner.rows(), slot)
                            .ok_or(PlacementError::CannotInsert(
                                "Incoming keyring does not fit in its inventory location",
                            ))?,
                    );
                    key_event(vfs, &mut item)?;
                    for c in state
                        .changes
                        .values_mut()
                        .filter(|c| c.place == Place::Keyring(id))
                    {
                        c.place = Place::Keyring(ring.id);
                    }
                }
                self.record(state, ring, destination, Some(ring_slot));
            } else if item.category == 12 {
                let mut keys: Vec<_> = self
                    .items
                    .values()
                    .filter(|i| i.category == 11)
                    .cloned()
                    .collect();
                keys.sort_by_key(|i| Reverse((i.key_order, i.id)));
                for key in &mut keys {
                    key_event(vfs, key)?;
                }
                item.stats.key_ids.extend(keys.iter().map(Item::key_code));
                item.refresh_keyring_art(vfs);
                let mut grid = self.grid.clone();
                for key in &keys {
                    grid.items.remove(&key.id);
                }
                slot = Some(
                    grid.fit(id, item.footprint.cells, owner.rows(), slot)
                        .ok_or(PlacementError::CannotInsert(
                            "Populated keyring does not fit in its inventory location",
                        ))?,
                );
                key_event(vfs, &mut item)?;
                for key in keys {
                    self.record(state, key, Place::Keyring(id), None);
                }
            }
        }
        let result = json!({"id":id.key(),"from":from,"to":place.report(),"slot":slot,
            "footprint":item.footprint.cells,"quantity":item.stats.quantity});
        self.record(state, item, place, slot);
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};

    fn fixture(index: u8, category: u32, codes: &[i32]) -> Item {
        let id = OriginalId {
            kind: 2,
            payload: [index; 16],
        };
        let mut item = crate::content::inventory::tests::fixture_item(id, category, category);
        item.stats.key_ids = codes.to_vec();
        item
    }

    #[test]
    fn keyring_capacity_eligibility_and_multiple_ring_ownership() {
        let mut vfs = Vfs::new(crate::vfs::Policy::Ce);
        let mut layout = Layout::default();
        let mut state = State::default();
        let pc = Owner::Player;
        let key = fixture(1, 11, &[27]);
        let ring = fixture(2, 12, &[]);
        let spare = fixture(3, 12, &[62, 23]);
        let mut blocker = fixture(4, 14, &[]);
        blocker.footprint.cells = [10, 11];
        layout
            .insert(&mut state, &mut vfs, &pc, blocker, Some(10))
            .unwrap();
        for n in 10..19 {
            layout
                .insert(&mut state, &mut vfs, &pc, fixture(n, 14, &[]), None)
                .unwrap();
        }
        layout
            .insert(&mut state, &mut vfs, &pc, key.clone(), Some(9))
            .unwrap();
        assert!(
            layout
                .insert(&mut state, &mut vfs, &pc, ring.clone(), None)
                .is_err()
        );
        assert_eq!(state.place(&key), &Place::Owned(pc.clone()));
        assert!(!state.changes.contains_key(&ring.id));
        let freed = fixture(18, 14, &[]);
        layout.record(&mut state, freed, Place::Consumed, None);
        layout
            .insert(&mut state, &mut vfs, &pc, ring.clone(), None)
            .unwrap();
        assert_eq!(state.place(&key), &Place::Keyring(ring.id));
        // Fill the freed key cell. Keys, including duplicate and zero codes, still fit.
        layout
            .insert(&mut state, &mut vfs, &pc, fixture(24, 14, &[]), None)
            .unwrap();
        for (n, code) in [(25, 27), (26, 0)] {
            layout
                .insert(&mut state, &mut vfs, &pc, fixture(n, 11, &[code]), None)
                .unwrap();
        }
        assert_eq!(layout.items[&ring.id].stats.key_ids, [27, 27, 0]);
        assert_eq!(
            layout.items.values().filter(|i| i.category == 11).count(),
            0
        );
        assert!(
            layout
                .insert(&mut state, &mut vfs, &pc, spare.clone(), None)
                .is_err()
        );
        assert_eq!(layout.items[&ring.id].stats.key_ids, [27, 27, 0]);
        layout.record(&mut state, fixture(24, 14, &[]), Place::Consumed, None);
        let stored = fixture(30, 11, &[62]);
        state.put(stored.clone(), Place::Keyring(spare.id), None);
        layout
            .insert(&mut state, &mut vfs, &pc, spare.clone(), None)
            .unwrap();
        assert!(layout.items[&spare.id].stats.key_ids.is_empty());
        assert_eq!(layout.items[&ring.id].stats.key_ids, [27, 27, 0, 23, 62]);
        assert_eq!(state.place(&stored), &Place::Keyring(ring.id));
        // Destroying the ring leaves no usable key behind.
        let destroyed = state.changes[&ring.id].item.clone();
        layout.record(&mut state, destroyed, Place::Consumed, None);
        assert!(
            preferred_ring(layout.items.values())
                .unwrap()
                .stats
                .key_ids
                .is_empty()
        );
        let mut chest = Layout::default();
        let owner = Owner::Container("test".into(), fixture(50, 2, &[]).id);
        chest
            .insert(&mut state, &mut vfs, &owner, fixture(51, 12, &[]), None)
            .unwrap();
        chest
            .insert(&mut state, &mut vfs, &owner, fixture(52, 11, &[62]), None)
            .unwrap();
        assert_eq!(chest.items.len(), 2);
    }

    fn grant(w: &mut InteractiveWorld, r: &mut InventoryReader, proto: u32) -> OriginalId {
        let grant = w
            .player_command(
                &mut r.vfs,
                PlayerCommand::AddItem(SerializedPrototypeId(proto), 1),
            )
            .unwrap();
        parse_id(grant["items"][0].as_str().unwrap()).unwrap()
    }

    #[test]
    fn keyring_prefers_last_empty_then_first_populated_ring() {
        let mut vfs = Vfs::new(crate::vfs::Policy::Ce);
        let mut layout = Layout::default();
        let mut state = State::default();
        let pc = Owner::Player;
        let older = fixture(7, 12, &[]);
        let newer = fixture(2, 12, &[]);
        for item in [&older, &newer] {
            layout
                .insert(&mut state, &mut vfs, &pc, item.clone(), None)
                .unwrap();
        }
        let key = fixture(9, 11, &[23]);
        layout
            .insert(&mut state, &mut vfs, &pc, key.clone(), None)
            .unwrap();
        assert_eq!(state.place(&key), &Place::Keyring(newer.id));
        layout
            .insert(&mut state, &mut vfs, &pc, fixture(3, 12, &[]), None)
            .unwrap();
        let key = fixture(10, 11, &[27]);
        layout
            .insert(&mut state, &mut vfs, &pc, key.clone(), None)
            .unwrap();
        assert_eq!(state.place(&key), &Place::Keyring(newer.id));
        assert_eq!(layout.items[&newer.id].stats.key_ids, [23, 27]);
        assert!(layout.items[&older.id].stats.key_ids.is_empty());
    }

    #[test]
    fn keyring_rejected_retirement_preserves_all_loose_keys() {
        let mut vfs = Vfs::new(crate::vfs::Policy::Ce);
        let mut layout = Layout::default();
        let mut state = State::default();
        let ordinary = fixture(4, 11, &[27]);
        let mut scripted = fixture(3, 11, &[62]);
        scripted.scripted = true;
        scripted.stats.carry_scripts[1].0 = 123;
        for key in [&scripted, &ordinary] {
            layout
                .insert(&mut state, &mut vfs, &Owner::Player, key.clone(), None)
                .unwrap();
        }
        let ring = fixture(5, 12, &[]);
        assert!(
            layout
                .insert(&mut state, &mut vfs, &Owner::Player, ring.clone(), None)
                .unwrap_err()
                .contains("123")
        );
        assert_eq!(layout.items.len(), 2);
        assert_eq!(state.place(&ordinary), &Place::Owned(Owner::Player));
        assert_eq!(state.place(&scripted), &Place::Owned(Owner::Player));
        assert!(!state.changes.contains_key(&ring.id));
        let mut events = Vec::new();
        let refused = layout.insert_with(
            &mut state,
            &mut vfs,
            &Owner::Player,
            ring.clone(),
            None,
            |_, i| {
                events.push(i.id);
                if i.category == 12 {
                    return Err("ring script fault".into());
                }
                Ok(())
            },
        );
        assert!(refused.is_err());
        assert_eq!(events, [ordinary.id, scripted.id, ring.id]);
        assert_eq!(layout.items.len(), 2);
        assert_eq!(state.place(&scripted), &Place::Owned(Owner::Player));
    }

    #[test]
    #[ignore = "requires installed general-store stock, keyring ART and original key prototypes"]
    fn installed_keyring_purchase_collects_carried_keys() {
        let (mut w, mut r) = npc::tests::campaign_at((62122, 65647), None);
        let vendor = "2:7b4d4703313ad4118f1d00e02920220c";
        let keys = [grant(&mut w, &mut r, 12080), grant(&mut w, &mut r, 12081)];
        assert_eq!(w.cache.inventory.matching_key(62), Some(keys[1]));
        w.open_trade(
            &mut r.vfs,
            vendor,
            "Tarant general store".into(),
            50,
            (0, 0),
        )
        .unwrap();
        let stock = w.trade.as_ref().unwrap().stock.clone();
        let Owner::Container(_, chest) = &stock else {
            panic!("expected shop stock chest")
        };
        let source = w
            .records(&mut r.vfs)
            .container(*chest)
            .unwrap()
            .inventory_source
            .unwrap();
        let table = load_mes(&mut r.vfs, "rules/invensource.mes").unwrap();
        assert_eq!(source, 2);
        w.generate_inventory(
            &mut r.vfs,
            &table,
            stock,
            source,
            &mut serde_json::from_value(json!(1)).unwrap(),
        )
        .unwrap();
        let ring = r
            .contents(&w, Some(vendor))
            .unwrap()
            .entries
            .into_iter()
            .find(|i| i.prototype == 13081)
            .unwrap();
        assert_eq!(ring.examination.name, "Key Ring");
        assert_eq!(ring.cells, [1, 2]);
        assert_eq!(
            ring.icon.as_ref().unwrap().source.virtual_path,
            "art/item/i_keyringempty0.art"
        );
        let price = ring.price.unwrap();
        let gold = w.inventory_counters()[0];
        r.transfer(&mut w, &ring.id, vendor, "player", None)
            .unwrap();
        assert_eq!(w.inventory_counters()[0], gold - u64::from(price));
        let ring_id = parse_id(&ring.id).unwrap();
        for key in keys {
            assert_eq!(
                w.cache.inventory.state.changes[&key].place,
                Place::Keyring(ring_id)
            );
        }
        assert_eq!(w.journal_keys(), [62, 0]);
        let item = r
            .contents(&w, None)
            .unwrap()
            .entries
            .into_iter()
            .find(|i| i.id == ring.id)
            .unwrap();
        assert_eq!(item.examination.properties, "Keys: 2");
        assert_eq!(item.examination.weight, "Weight: 1 stone");
        assert_eq!(item.cells, [1, 2]);
        assert_eq!(
            item.icon.unwrap().source.virtual_path,
            "art/item/i_keyring01.art"
        );
    }

    #[test]
    #[ignore = "requires installed Tarant Magick Shoppe door, Iron Clan Chest and original keys"]
    fn installed_keyring_doors_containers_transfers_and_persistence() {
        let (mut w, mut r) = npc::tests::campaign_at((62030, 65626), None);
        let merchant = parse_id("2:1d902fc1ce710c4cbb0482040169b2f3").unwrap();
        let shop_key = w
            .mobile_index
            .get()
            .unwrap()
            .personal_keys(merchant)
            .iter()
            .find(|(_, code)| *code == 27)
            .unwrap()
            .0;
        let door = w.cache.entries[&tile_sector_id((62030, 65626))].0.doors_at[&(62030, 65626)][0];
        let interaction::Action::Door(d) = &w.cache.target(door).unwrap().action else {
            panic!()
        };
        let outside = interaction::neighbor((62030, 65626), d.direction).unwrap();
        w.cache.player.as_mut().unwrap().relocate(outside);
        assert!(
            w.cache
                .use_target(door, Duration::ZERO, &mut None)
                .unwrap()
                .unwrap_err()
                .contains("locked")
        );
        let iron = grant(&mut w, &mut r, 12081);
        w.drop_item(&mut r.vfs, &iron.key()).unwrap();
        w.move_item(
            &mut r.vfs,
            &shop_key.key(),
            Move::Transfer(w.actor_owner(merchant), Owner::Player, None, Access::Script),
            12,
            None,
        )
        .unwrap();
        let ring = grant(&mut w, &mut r, 13081);
        assert_eq!(w.journal_keys(), [27]);
        let weight = w.cache.inventory.weight();
        w.pickup_item(&mut r.vfs, &iron.key(), None).unwrap();
        assert_eq!(w.cache.inventory.weight(), weight);
        assert!(w.pickup_item(&mut r.vfs, &iron.key(), None).is_err());
        assert_eq!(w.journal_keys(), [27, 62]);
        assert!(!w.npc_keys(merchant, false).contains(&27));
        assert!(w.npc_keys(merchant, true).contains(&27));
        w.drop_item(&mut r.vfs, &ring.key()).unwrap();
        assert!(w.journal_keys().is_empty());
        assert!(
            w.cache
                .use_target(door, Duration::ZERO, &mut None)
                .unwrap()
                .is_err()
        );
        let (mut w, mut r) = npc::tests::campaign_at(outside, Some(&w));
        w.pickup_item(&mut r.vfs, &ring.key(), None).unwrap();
        w.arrange_inventory(&mut r.vfs, None, true).unwrap();
        assert_eq!(w.journal_keys(), [27, 62]);
        w.cache
            .use_target(door, Duration::ZERO, &mut None)
            .unwrap()
            .unwrap();
        w.set_game_hour(22);
        let street_door = (62038, 65633);
        let shop = w.cache.entries[&tile_sector_id(street_door)].0.doors_at[&street_door][0];
        let interaction::Action::Door(d) = &w.cache.target(shop).unwrap().action else {
            panic!()
        };
        // The shop's public leaf has no assigned key; its night lock still applies.
        assert_eq!(d.key_id, 0);
        let street = interaction::neighbor(street_door, d.direction).unwrap();
        w.cache.player.as_mut().unwrap().relocate(street);
        assert!(
            w.cache
                .use_target(shop, Duration::from_secs(2), &mut None)
                .unwrap()
                .unwrap_err()
                .contains("locked")
        );
        // Cross a real map boundary and return with the same authoritative inventory.
        let (mut away, _) = npc::tests::scene_at("5011", Some((80, 102)), None);
        away.inherit_object_state(&mut w);
        assert_eq!(away.cache.inventory.matching_key(62), Some(ring));
        let (mut w, mut r) = npc::tests::campaign_at(outside, None);
        w.inherit_object_state(&mut away);
        let chest = parse_id("2:18ace9524e752a4bba691e647e0d96fa").unwrap();
        let target = w.records(&mut r.vfs).container(chest).unwrap();
        assert_eq!((target.tile, target.key_id), ((61985, 65605), 62));
        let cell = |tile| SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, tile);
        let adjacent = (0..8)
            .filter_map(|dir| interaction::neighbor(target.tile, dir))
            .find(|&tile| {
                collision::can_stand(cell(tile))
                    && collision::can_reach_container(tile, target.tile, cell)
            })
            .unwrap();
        w.cache.player.as_mut().unwrap().relocate(adjacent);
        r.use_container(&mut w, chest).unwrap();
        assert_eq!(w.take_container_request(), Some(chest.key()));
        w.transfer_item(&mut r.vfs, &ring.key(), "player", &chest.key(), None, None)
            .unwrap();
        assert!(
            r.use_container(&mut w, chest)
                .unwrap_err()
                .contains("locked")
        );
        let (w, mut r) = npc::tests::campaign_at(adjacent, Some(&w));
        let report = w.inspect_item_owner(&mut r.vfs, &ring.key()).unwrap();
        assert_eq!(report["current"]["id"], chest.key());
        assert_eq!(report["item_statistics"]["key_ids"], json!([27, 62]));
        assert_eq!(
            w.cache.inventory.state.changes[&shop_key].place,
            Place::Keyring(ring)
        );
        assert_eq!(
            w.cache.inventory.state.changes[&iron].place,
            Place::Keyring(ring)
        );
        assert_eq!(w.cache.inventory.matching_key(62), None);
    }
}
