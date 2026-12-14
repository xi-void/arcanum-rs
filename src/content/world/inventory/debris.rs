//! CE item.c sub_463730 and sub_466EF0. Ejected items retain their identity and ownership.
use super::*;

const JUNK_PILE: crate::prototype::BasicPrototypeId = crate::prototype::BasicPrototypeId(3023);

pub(in crate::content::world) fn junk_pile(prototype: u32) -> bool {
    JUNK_PILE.serialized().is_some_and(|p| p.0 == prototype)
}

#[derive(Clone)]
pub(super) struct Pile {
    pub map: String,
    pub container: Container,
    pub art: GroundArt,
}

impl Pile {
    pub(super) fn load(
        vfs: &mut Vfs,
        map: &str,
        id: OriginalId,
        tile: Tile,
    ) -> Result<Self, String> {
        let proto = JUNK_PILE
            .serialized()
            .ok_or("Invalid junk pile prototype")?;
        let instance = objects::Instance::from_prototype(id, proto.0, 2);
        let mut records = save::records(vfs, map, None);
        let proto = records
            .prototypes
            .get(records.vfs, &instance)
            .map_err(|e| e.to_string())?;
        let effective = Effective::new(&instance, Some(&proto));
        let frame = mobile::load_prop(
            records.vfs,
            &mut records.frames,
            &mut BTreeMap::new(),
            &effective,
            (2, tile),
            tile,
        )
        .map_err(|e| e.to_string())?;
        Ok(Self {
            map: map.to_owned(),
            container: records.container_fields(
                instance,
                proto.source.clone(),
                tile,
                BTreeSet::new(),
            )?,
            art: GroundArt {
                asset: frame.asset,
                flat: frame.flat,
            },
        })
    }
}

/// CE sub_463540 collapses a junk pile when zero or one item remains.
/// Resolve the survivor and its ground ART before committing a transfer.
pub(super) struct PileCollapse {
    id: OriginalId,
    tile: Tile,
    survivor: Option<(Item, GroundArt)>,
}

impl Container {
    pub(super) fn plan_collapse(
        &self,
        records: &mut Records<'_>,
        w: &InteractiveWorld,
        id: OriginalId,
        removing: Option<OriginalId>,
    ) -> Result<Option<PileCollapse>, String> {
        if !junk_pile(self.prototype) {
            return Ok(None);
        }
        let owner = Owner::Container(w.map.clone(), id);
        let mut members = records
            .layout(&w.cache.inventory.state, &owner, Some(self))?
            .items;
        if let Some(id) = removing {
            members.remove(&id);
        }
        if members.len() > 1 {
            return Ok(None);
        }
        let survivor = if let Some((_, item)) = members.pop_first() {
            let art = records.ground_art(&item, self.tile, w.reference)?;
            Some((item, art))
        } else {
            None
        };
        Ok(Some(PileCollapse {
            id,
            tile: self.tile,
            survivor,
        }))
    }
}

impl PileCollapse {
    pub(super) fn commit(self, w: &mut InteractiveWorld) {
        let inv = &mut w.cache.inventory;
        if inv.piles.remove(&self.id).is_none() {
            // Authored piles keep their immutable record. The same map-local
            // tombstone as a destroyed chest retires its raster and collision.
            w.cache.door_states.structures.insert(
                destruction::ObjectId::Container(self.id),
                destruction::Damage {
                    busted: true,
                    ..Default::default()
                },
            );
        }
        if let Some((item, art)) = self.survivor {
            inv.ground.insert(item.id, art);
            inv.state
                .put(item, Place::Ground(w.map.clone(), self.tile), None);
        }
        inv.revision += 1;
        w.cache.activate(&w.cache.active.clone());
    }
}

impl InventoryReader {
    pub(super) fn spill_container(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        tile: Tile,
    ) -> Result<(), String> {
        let inv = &w.cache.inventory;
        let owner = Owner::Container(w.map.clone(), id);
        let mut records = w.records(&mut self.vfs);
        let container = records.container(id)?;
        let contents = records.layout(&inv.state, &owner, Some(&container))?.items;
        let spill = Spill::prepare(&mut self.vfs, w, tile, contents, inv.state.next_generated)?;
        spill.commit(&mut w.cache.inventory, w.game_second);
        Ok(())
    }
}

impl Spill {
    pub(super) fn dialogue_gift(
        vfs: &mut Vfs,
        w: &InteractiveWorld,
        tile: Tile,
        item: Item,
        callbacks: &mut ItemCallbacks,
    ) -> Result<Self, String> {
        let id = item.id;
        let mut spill = Self::prepare(
            vfs,
            w,
            tile,
            BTreeMap::from([(id, item)]),
            w.cache.inventory.state.next_generated,
        )?;
        for moved in &mut spill.moves {
            if matches!(moved.place, Place::Owned(_)) {
                w.stage_inventory_event(
                    vfs,
                    callbacks,
                    &mut moved.item,
                    &moved.place,
                    script::Event::InsertItem,
                )?;
            }
            if moved.item.id == id
                && (!item_visible(&moved.item)
                    || moved.item.effective.flags.value().unwrap_or_default() & CLICK_THROUGH != 0)
            {
                return Err("Dialogue gift would not be selectable on the ground".into());
            }
        }
        Ok(spill)
    }

    pub(super) fn prepare(
        vfs: &mut Vfs,
        w: &InteractiveWorld,
        tile: Tile,
        contents: BTreeMap<OriginalId, Item>,
        mut allocated: u64,
    ) -> Result<Spill, String> {
        if contents.is_empty() {
            return Ok(Spill {
                allocated,
                created: Vec::new(),
                moves: Vec::new(),
            });
        }
        let inv = &w.cache.inventory;
        let mut records = w.records(vfs);
        // Include loose original and runtime items already occupying the destination.
        let mut loose = BTreeMap::new();
        let mut piles = Vec::new();
        if let Some((sector, _)) = w.cache.entries.get(&tile_sector_id(tile)) {
            for r in sector
                .mobiles
                .iter()
                .filter(|r| r.tile == Some(tile) && r.raster.is_some())
            {
                if sector.authored_piles.contains_key(&r.id)
                    && !w.cache.door_states.container_removed(r.id)
                {
                    piles.push(r.id);
                } else if (5..=14).contains(&r.category) && !inv.state.changes.contains_key(&r.id) {
                    let item = records.item(r.id, &inv.state)?;
                    if item.original == Place::Ground(w.map.clone(), tile) {
                        loose.insert(r.id, item);
                    }
                }
            }
        }
        for change in inv
            .state
            .changes
            .values()
            .filter(|c| c.place == Place::Ground(w.map.clone(), tile))
        {
            loose.insert(change.item.id, change.item.clone());
        }
        piles.extend(
            inv.piles
                .iter()
                .filter_map(|(&id, p)| (p.map == w.map && p.container.tile == tile).then_some(id)),
        );
        let mut grids = Vec::new();
        for id in piles {
            let owner = Owner::Container(w.map.clone(), id);
            let place = Place::Owned(owner.clone());
            // A collapsing source pile cannot also receive its own contents.
            if contents.values().all(|i| inv.state.place(i) != &place) {
                let container = records.container(id)?;
                grids.push((
                    id,
                    records.layout(&inv.state, &owner, Some(&container))?.grid,
                ));
            }
        }
        let pile_needed = loose.len() + contents.len() > 1 || !grids.is_empty();
        let mut created = Vec::new();
        let mut moves = Vec::new();
        for (item, ejected) in loose
            .into_values()
            .map(|i| (i, false))
            .chain(contents.into_values().map(|i| (i, true)))
        {
            let art = records.ground_art(&item, tile, w.reference)?;
            let destination = if pile_needed {
                let cells = item.footprint.cells;
                let rows = crate::content::inventory::CONTAINER_ROWS;
                let (pile, slot) = if let Some((pile, slot)) =
                    grids.iter_mut().find_map(|(pile, g)| {
                        let slot = g.fit(item.id, cells, rows, None)?;
                        g.items.insert(item.id, (slot, cells));
                        Some((*pile, slot))
                    }) {
                    (pile, slot)
                } else {
                    let allocator = State {
                        next_generated: allocated,
                        ..Default::default()
                    };
                    let pile = allocator.generated_id();
                    allocated = allocator.next_item_counter()?;
                    let mut grid = Grid::default();
                    let slot = grid
                        .fit(item.id, cells, rows, None)
                        .ok_or("Item exceeds junk pile capacity")?;
                    grid.items.insert(item.id, (slot, cells));
                    grids.push((pile, grid));
                    created.push((pile, Pile::load(records.vfs, &w.map, pile, tile)?));
                    (pile, slot)
                };
                (
                    Place::Owned(Owner::Container(w.map.clone(), pile)),
                    Some(slot),
                )
            } else {
                (Place::Ground(w.map.clone(), tile), None)
            };
            moves.push(SpilledItem {
                item,
                art,
                place: destination.0,
                slot: destination.1,
                ejected,
            });
        }
        Ok(Spill {
            allocated,
            created,
            moves,
        })
    }
}

pub(super) struct Spill {
    allocated: u64,
    created: Vec<(OriginalId, Pile)>,
    moves: Vec<SpilledItem>,
}

struct SpilledItem {
    item: Item,
    art: GroundArt,
    place: Place,
    slot: Option<usize>,
    ejected: bool,
}

impl Spill {
    pub(super) fn commit(self, inv: &mut Session, now: u64) {
        inv.state.next_generated = self.allocated;
        inv.piles.extend(self.created);
        for SpilledItem {
            item,
            art,
            place,
            slot,
            ejected,
        } in self.moves
        {
            if ejected && item.flags & ITEM_NO_DECAY == 0 {
                inv.decay.insert(item.id, now.saturating_add(172800));
            }
            inv.ground.insert(item.id, art);
            inv.state.put(item, place, slot);
        }
    }
}

impl Session {
    pub(super) fn collapse_piles(&mut self) -> bool {
        let mut removed = false;
        self.piles.retain(|&id, p| {
            let place = Place::Owned(Owner::Container(p.map.clone(), id));
            let mut members = self.state.changes.values_mut().filter(|c| c.place == place);
            let first = members.next();
            if members.next().is_some() {
                return true;
            }
            if let Some(c) = first {
                c.place = Place::Ground(p.map.clone(), p.container.tile);
                c.slot = None;
            }
            removed = true;
            false
        });
        removed
    }
    pub(super) fn decay_debris(&mut self, now: u64) -> bool {
        let mut changed = false;
        self.decay.retain(|id, due| {
            if now < *due {
                return true;
            }
            if let Some(c) = self.state.changes.get_mut(id)
                && c.item.flags & ITEM_NO_DECAY == 0
                && (matches!(c.place, Place::Ground(..))
                    || matches!(&c.place, Place::Owned(Owner::Container(_, id)) if self.piles.contains_key(id))) {
                c.place = Place::Consumed;
                c.slot = None;
                self.ground.remove(id);
                changed = true;
            }
            false
        });
        if changed {
            self.collapse_piles();
            self.revision += 1;
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the installed Crash Site Cave junk pile"]
    fn installed_authored_pile_collapses_on_transfer_and_take_all() {
        let map = "5078";
        let tile = Some((2085, 2014));
        let pile = "2:6c2017625a4ada43b0556eca8722762d";
        let (mut w, mut reader) = npc::tests::scene_at(map, tile, None);
        let report = w.inspect_inventory(&mut reader.vfs, pile).unwrap();
        let ids: Vec<_> = report["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["id"].as_str().unwrap().to_owned())
            .collect();
        assert!(ids.len() >= 2, "{report}");
        let key = w.cache.ordered.iter().map(|r| r.key)
            .find(|&k| matches!(w.cache.target(k).map(|t| &t.action), Some(interaction::Action::Container(id)) if id.key() == pile)).unwrap();
        assert!(
            reader
                .transfer(&mut w, &ids[0], pile, "player", Some(usize::MAX))
                .is_err()
        );
        assert!(w.cache.target(key).is_some());
        for id in &ids[..ids.len() - 1] {
            reader.transfer(&mut w, id, pile, "player", None).unwrap();
        }
        let last = ids.last().unwrap();
        assert_eq!(
            w.inspect_item_owner(&mut reader.vfs, last).unwrap()["current"]["kind"],
            "world"
        );
        assert!(w.cache.target(key).is_none() && w.cache.raster_index(key).is_none());
        let (mut saved, mut reader) = npc::tests::scene_at(map, tile, Some(&w));
        assert!(saved.cache.raster_index(key).is_none());
        reader.pickup(&mut saved, last).unwrap();
        assert_eq!(
            saved.inspect_item_owner(&mut reader.vfs, last).unwrap()["current"]["kind"],
            "player"
        );
        let (mut w, mut reader) = npc::tests::scene_at(map, tile, None);
        reader.take_all(&mut w, pile).unwrap();
        assert!(w.cache.raster_index(key).is_none() && w.cache.target(key).is_none());
        for id in ids {
            assert_eq!(
                w.inspect_item_owner(&mut reader.vfs, &id).unwrap()["current"]["kind"],
                "player"
            );
        }
        // A pre-M88 save contains the same transactions without a removal record.
        w.cache.door_states.structures.clear();
        let (legacy, _) = npc::tests::scene_at(map, tile, Some(&w));
        assert!(legacy.cache.raster_index(key).is_none() && legacy.cache.target(key).is_none());
    }
}
