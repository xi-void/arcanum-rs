//! Original single-resident NPC generators (CE monstergen_process / generate).
use super::*;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Progress {
    group: u8,
    spawned: u8,
    child: Option<OriginalId>,
    due: u64,
}

impl InventoryReader {
    pub(in crate::content::world) fn tick_generator(
        &mut self,
        w: &mut InteractiveWorld,
        key: WorldOrder,
        data: u32,
        interval: u64,
        viewport: Viewport,
    ) -> Result<bool, String> {
        let (source, tile) = w.cache.npc(key).ok_or("Generator unavailable")?;
        let id = source.id;
        let group = (data >> 19) as u8;
        let now = w.cache.scripts.game_second;
        let inv = &w.cache.inventory;
        let progress = inv
            .magick
            .generators
            .get(&id.key())
            .cloned()
            .unwrap_or_default();
        if now < progress.due {
            return Ok(false);
        }
        let day = (6..18).contains(&w.cache.hour);
        let flags = data >> 27;
        let limited = flags & 16 == 0;
        let raster = w.cache.entries[&tile_sector_id(tile)]
            .0
            .draws
            .iter()
            .find(|draw| draw.key == key)
            .ok_or("Generator has no source frame")?;
        let total = u32::from(progress.spawned) + (data & 127);
        let max_total = (data >> 7) & 127;
        let eligible = !w.cache.scripts.disabled_generators.contains(&group)
            && flags & if day { 1 } else { 2 } != 0
            && (flags & 4 == 0 || !viewport.intersects(raster.bounds))
            && (!limited || total < max_total)
            && !inv
                .magick
                .generators
                .values()
                .any(|p| p.group == group && p.child.is_some_and(|id| !inv.magick.down(id)));
        let mut next = Progress {
            group,
            due: now.saturating_add(interval),
            ..progress
        };
        if eligible {
            let mut clone = source.clone();
            let child = inv.state.generated_id();
            clone.duplicate_generator(child);
            let frame = raster.frame.clone();
            // Read the immutable source's authored items. Each duplicate gets
            // distinct inventory identities, equipment slots and script locals.
            let mut layout =
                w.records(&mut self.vfs)
                    .layout(&Default::default(), &w.actor_owner(id), None)?;
            // CE item_wield_get uses the first match in the actor's list.
            // Some generators have two original weapons in the same slot.
            let index = w.mobile_index.get().ok_or("Missing generator index")?;
            let mut originals: Vec<_> = layout.items.into_values().collect();
            originals.sort_by_key(|i| index.inventory_position(id, i.id).unwrap_or(u64::MAX));
            let owner = Owner::OriginalObject(w.map.clone(), child);
            let mut equipped = BTreeSet::new();
            let mut items = Vec::new();
            for item in originals {
                let worn = item
                    .authored_slot
                    .and_then(|n| EquipmentSlot::ALL.get(n.checked_sub(1000)? as usize))
                    .copied()
                    .filter(|s| {
                        s.accepts(
                            item.category,
                            item.inventory_art,
                            item.stats.equipment_flags.unwrap_or_default(),
                        ) && equipped.insert(*s)
                    });
                let (place, slot) = if let Some(slot) = worn {
                    (Place::WornBy(w.map.clone(), child, slot), None)
                } else {
                    let cells = item.footprint.cells;
                    let cell = match layout.grid.items.get(&item.id) {
                        Some(&(cell, _)) => cell,
                        None => {
                            let cell = layout
                                .grid
                                .fit(item.id, cells, owner.rows(), None)
                                .ok_or("No room for generated creature inventory")?;
                            layout.grid.items.insert(item.id, (cell, cells));
                            cell
                        }
                    };
                    (Place::Owned(owner.clone()), Some(cell))
                };
                items.push((item, place, slot));
            }
            let inv = &mut w.cache.inventory;
            let sequence = inv.state.next_generated;
            sequence
                .checked_add(items.len() as u64 + 1)
                .filter(|n| *n < (usize::MAX / 2 - 2) as u64)
                .ok_or("Generator identity overflow")?;
            inv.state.next_generated += 1;
            for (mut item, place, slot) in items {
                item.id = inv.state.generated_id();
                inv.state.next_generated += 1;
                item.generated = true;
                inv.state.put(item, place, slot);
            }
            inv.magick.offsets.insert(
                child.key(),
                Placement {
                    generator: Some(id),
                    origin_map: None,
                    prototype: None,
                    map: w.map.clone(),
                    source: tile,
                    tile,
                    sequence,
                },
            );
            inv.magick.moved.insert(child, (Arc::new(clone), frame));
            next.child = Some(child);
            if limited {
                next.spawned += 1;
            }
            w.cache.inventory.revision += 1;
            w.cache.activate(&w.cache.active.clone());
        }
        w.cache.inventory.magick.generators.insert(id.key(), next);
        Ok(eligible)
    }
}
