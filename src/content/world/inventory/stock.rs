//! CE inventory-source generation and scheduled merchant restocks.
use super::*;
use crate::random::Random;
use serde::{Deserialize, Serialize};

pub(super) type Events = BTreeMap<String, BTreeMap<String, Restock>>;
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Restock {
    pub(super) merchant: String,
    due: Option<u64>,
    random: Random,
    // Older saves recorded consumed container sources only on merchant timers.
    #[serde(default, rename = "once_completed", skip_serializing)]
    pub(super) legacy_once_completed: bool,
    error: Option<String>,
}

impl Restock {
    pub(super) fn new(merchant: &str) -> Self {
        Self {
            merchant: merchant.into(),
            due: None,
            random: Random::fresh(),
            legacy_once_completed: false,
            error: None,
        }
    }
    pub(super) fn schedule(&mut self, now: u64, npc: &str) {
        self.merchant = npc.to_owned();
        self.error = None;
        self.due = Some(now.saturating_add(720 + self.random.below(721)));
    }
}

pub(super) struct SourceSet {
    coins: [i32; 2],
    items: Vec<(u32, u32)>,
}
impl SourceSet {
    pub(super) fn coins(&self, random: &mut Random) -> u32 {
        let [low, high] = self.coins;
        if low == high {
            return low.max(0) as u32;
        }
        (i64::from(low) + random.below((i64::from(high) - i64::from(low) + 1) as u64) as i64).max(0)
            as u32
    }

    pub(super) fn roll_items(
        self,
        random: &mut Random,
    ) -> impl Iterator<Item = crate::prototype::BasicPrototypeId> {
        self.items.into_iter().filter_map(move |(rate, base)| {
            (random.below(100) < u64::from(rate))
                .then_some(crate::prototype::BasicPrototypeId(base))
        })
    }
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        let (_, pairs) = text
            .split_once(':')
            .ok_or("Missing inventory source name")?;
        let mut pairs = pairs.split_ascii_whitespace().map(|pair| {
            let (a, b) = pair
                .split_once(',')
                .ok_or("Incomplete inventory source pair")?;
            Ok::<_, String>((
                a.parse::<i32>().map_err(|e| e.to_string())?,
                b.parse::<i32>().map_err(|e| e.to_string())?,
            ))
        });
        let (low, high) = pairs.next().transpose()?.unwrap_or_default();
        if low > high {
            return Err("Invalid inventory source gold range".into());
        }
        Ok(Self {
            coins: [low, high],
            items: pairs
                .map(|pair| {
                    let (rate, id) = pair?;
                    Ok::<_, String>((
                        rate.try_into().map_err(|_| "Negative inventory rate")?,
                        id.try_into().map_err(|_| "Negative inventory prototype")?,
                    ))
                })
                .collect::<Result<_, _>>()?,
        })
    }
}

impl InventoryReader {
    pub fn update_merchant_stock(
        &mut self,
        world: &mut InteractiveWorld,
        center: (i32, i32),
        size: (u32, u32),
    ) -> bool {
        let now = world.cache.scripts.game_minute;
        let Some(events) = world.cache.inventory.restocks.get(&world.map) else {
            return false;
        };
        let due: Vec<_> = events
            .iter()
            .filter(|(_, e)| e.due.is_some_and(|due| now >= due))
            .map(|(id, e)| (id.clone(), e.clone()))
            .collect();
        let mut changed = false;
        for (key, mut event) in due {
            event.due = None;
            let result = world.exchange(|world| {
                world.restock(
                    &mut self.vfs,
                    &key,
                    &mut event,
                    crate::camera::Viewport::new(center, size),
                )
            });
            match result {
                Ok(updated) => changed |= updated,
                Err(e) => {
                    eprintln!("Merchant restock {key}: {e}");
                    event.error = Some(e);
                }
            }
            world
                .cache
                .inventory
                .restocks
                .get_mut(&world.map)
                .unwrap()
                .insert(key, event);
        }
        changed
    }
}

impl InteractiveWorld {
    pub fn next_stock_minute(&self) -> Option<u64> {
        self.mobile_index.get()?;
        self.cache
            .inventory
            .restocks
            .get(&self.map)?
            .values()
            .filter_map(|event| event.due)
            .min()
    }

    fn restock(
        &mut self,
        vfs: &mut Vfs,
        key: &str,
        event: &mut Restock,
        viewport: crate::camera::Viewport,
    ) -> Result<bool, String> {
        let merchant = parse_id(&event.merchant)?;
        let stock = parse_id(key)?;
        let terms = self.records(vfs).npc_inventory(merchant)?;
        let npc = Owner::OriginalObject(self.map.clone(), merchant);
        let table = load_mes(vfs, "rules/invensource.mes").map_err(|e| e.to_string())?;
        if stock != merchant {
            let container = self.records(vfs).container(stock)?;
            let source = container.inventory_source.unwrap_or_default();
            if source == 0 {
                return Ok(false);
            }
            if container.subtype_flags & 0x400 == 0 {
                if self.cache.ordered.iter().any(|draw| {
                    let (_, (_, y, x, _, _, record, _)) = draw.key;
                    (x, y) == container.tile
                        && record
                            .checked_sub(mobile_draw_slot(0))
                            .and_then(|idx| {
                                self.cache
                                    .entries
                                    .get(&tile_sector_id((x, y)))?
                                    .0
                                    .mobiles
                                    .get(idx)
                            })
                            .is_some_and(|obj| obj.id == stock)
                        && viewport.intersects(draw.bounds)
                }) || self
                    .trade
                    .as_ref()
                    .is_some_and(|trade| trade.stock.key() == key)
                {
                    event.schedule(self.cache.scripts.game_minute, &event.merchant.clone());
                    return Ok(false);
                }
                if terms.substitute != Some(stock) {
                    return Ok(false);
                }
                if terms.source != 0 {
                    self.generate_inventory(vfs, &table, npc, terms.source, &mut event.random)?;
                }
            }
            self.generate_inventory(
                vfs,
                &table,
                Owner::Container(self.map.clone(), stock),
                source,
                &mut event.random,
            )?;
        } else if terms.source != 0 {
            self.generate_inventory(vfs, &table, npc, terms.source, &mut event.random)?;
        }
        self.cache.inventory.revision += 1;
        Ok(true)
    }

    pub(super) fn generate_inventory(
        &mut self,
        vfs: &mut Vfs,
        table: &crate::content::LoadedMes,
        owner: Owner,
        source: u32,
        random: &mut Random,
    ) -> Result<(), String> {
        let text = table
            .mes
            .get(i32::try_from(source).map_err(|e| e.to_string())?)
            .ok_or_else(|| format!("Missing inventory source {source} in {}", table.source))?;
        let set = SourceSet::parse(text)?;
        let mut records = self.records(vfs);
        let container = match &owner {
            Owner::Container(_, id) => Some(records.container(*id)?),
            _ => None,
        };
        let spawn_once = container
            .as_ref()
            .is_some_and(|c| c.subtype_flags & OCOF_INVEN_SPAWN_ONCE != 0);
        let layout = records.layout(&self.cache.inventory.state, &owner, container.as_ref())?;
        let mut grid = layout.grid;
        let mut retained = BTreeMap::new();
        for (id, item) in layout.items {
            if item.flags & 0x2000 != 0 {
                retained.insert(id, item);
                continue;
            }
            grid.items.remove(&id);
            self.cache.inventory.state.put(item, Place::Retired, None);
        }
        let coins = set.coins(random);
        let mut generated = Vec::new();
        if coins > 0 {
            if let Owner::OriginalObject(_, id) = &owner {
                self.adjust_npc_gold(vfs, &id.key(), i64::from(coins))?;
            } else {
                generated.push((9076, Some(coins)));
            }
        }
        for base in set.roll_items(random) {
            generated.push((
                base.serialized()
                    .ok_or("Invalid inventory source prototype")?
                    .0,
                None,
            ));
        }
        let state = &mut self.cache.inventory.state;
        let mut frames = FrameCache::default();
        for (proto, quantity) in generated {
            let mut item = Session::load_item_prototype(
                vfs,
                &mut frames,
                state.generated_id(),
                crate::prototype::SerializedPrototypeId(proto),
            )
            .map_err(|e| format!("Inventory source {source}: {e}"))?;
            if quantity.is_some() {
                item.stats.quantity = quantity;
            }
            if let Some(count) = item.stats.quantity
                && let Some(existing) = retained.values_mut().find(|i| i.same_stack(&item))
            {
                let qty = existing
                    .stats
                    .quantity
                    .unwrap_or_default()
                    .checked_add(count)
                    .filter(|n| *n <= i32::MAX as u32)
                    .ok_or("Stock quantity overflow")?;
                existing.stats.quantity = Some(qty);
                state.put(
                    existing.clone(),
                    Place::Owned(owner.clone()),
                    Some(grid.items[&existing.id].0),
                );
                continue;
            }
            let cells = item.footprint.cells;
            if let Some(slot) = grid.fit(item.id, cells, owner.rows(), None) {
                grid.items.insert(item.id, (slot, cells));
                state.next_generated = state.next_item_counter()?;
                retained.insert(item.id, item.clone());
                state.put(item, Place::Owned(owner.clone()), Some(slot));
            }
        }
        if spawn_once && let Owner::Container(map, id) = owner {
            state.spent_sources.entry(map).or_default().insert(id);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seeded(seed: u64) -> Random {
        serde_json::from_value(json!(seed)).unwrap()
    }

    #[test]
    fn inclusive_coins_and_independent_percentage_entries() {
        let mut coins = BTreeSet::new();
        let mut successes = BTreeSet::new();
        for seed in 1..=512 {
            let mut rng = seeded(seed);
            let set = SourceSet::parse("Stock: -2,2 0,1 100,2 50,3 50,3").unwrap();
            coins.insert(set.coins(&mut rng));
            let chosen: Vec<_> = set.roll_items(&mut rng).map(|p| p.0).collect();
            assert_eq!(chosen.first(), Some(&2));
            assert!(chosen[1..].iter().all(|&id| id == 3));
            successes.insert(chosen.len() - 1);

            let roll = seeded(seed).below(100) + 1;
            for (rate, expected) in [(roll - 1, 0), (roll, 1)] {
                let set = SourceSet::parse(&format!("Boundary: 0,0 {rate},1")).unwrap();
                assert_eq!(set.roll_items(&mut seeded(seed)).count(), expected);
            }
        }
        assert_eq!(coins, BTreeSet::from([0, 1, 2]));
        assert_eq!(successes, BTreeSet::from([0, 1, 2]));
    }

    fn item_list(w: &InteractiveWorld, r: &mut InventoryReader, key: &str) -> Vec<Value> {
        w.inspect_inventory(&mut r.vfs, key).unwrap()["items"]
            .as_array()
            .unwrap()
            .clone()
    }

    #[test]
    #[ignore = "requires installed Crash Site magickal chest and M1 treasure set"]
    fn installed_crash_site_magickal_chest_loot() {
        let at = (93000, 82591);
        let chest = "2:be02a7980bfcbe4c9b6ebf3ed9920e1a";
        let id = parse_id(chest).unwrap();
        let (mut w, mut r) = npc::tests::campaign_at(at, None);
        let source = w.records(&mut r.vfs).container(id).unwrap();
        assert_eq!(
            (source.tile, source.prototype, source.inventory_source),
            ((92999, 82591), 3055, Some(69))
        );
        assert_ne!(source.subtype_flags & OCOF_INVEN_SPAWN_ONCE, 0);
        assert!(item_list(&w, &mut r, chest).is_empty());
        w.cache.inventory.loot_random = seeded(1);
        let lock = abilities::LockId::Container(id);
        w.cache.door_states.locks.entry(lock).or_default().jammed = Some(true);
        assert!(r.use_container(&mut w, id).is_err());
        assert_eq!(w.cache.inventory.loot_random, seeded(1));
        w.cache.door_states.locks.remove(&lock);
        r.use_container(&mut w, id).unwrap();
        assert_eq!(w.take_container_request().as_deref(), Some(chest));
        let items = item_list(&w, &mut r, chest);
        let mut prototypes: Vec<_> = items
            .iter()
            .map(|i| i["prototype"].as_u64().unwrap())
            .collect();
        prototypes.sort_unstable();
        assert_eq!(prototypes, [8284, 9076, 10094, 15203]);
        assert_eq!(
            items.iter().find(|i| i["prototype"] == 9076).unwrap()["quantity"],
            122
        );
        let helmet = items.iter().find(|i| i["prototype"] == 8284).unwrap();
        let helmet_id = helmet["id"].as_str().unwrap();
        assert_eq!(helmet["item_statistics"]["magic_armor_class"], 4);
        assert_eq!(helmet["item_statistics"]["complexity"], 25);
        assert_eq!(
            w.cache.inventory.state.changes[&parse_id(helmet_id).unwrap()]
                .item
                .flags
                & 1,
            0
        );
        let consumed = w.records(&mut r.vfs).container(id).unwrap();
        assert_eq!(
            (
                consumed.subtype_flags & OCOF_INVEN_SPAWN_ONCE,
                consumed.inventory_source
            ),
            (0, Some(0))
        );

        r.transfer(&mut w, helmet_id, chest, "player", None)
            .unwrap();
        assert!(
            !w.inspect_item_owner(&mut r.vfs, helmet_id).unwrap()["identified"]
                .as_bool()
                .unwrap()
        );
        let remaining = item_list(&w, &mut r, chest);
        let random = w.cache.inventory.loot_random;
        assert_eq!(remaining.len(), 3);
        w.cache.activate(&[]);
        w.cache.activate(&[tile_sector_id(source.tile)]);
        r.use_container(&mut w, id).unwrap();
        assert_eq!(item_list(&w, &mut r, chest), remaining);
        (w, r) = npc::tests::campaign_at(at, Some(&w));
        assert!(
            !w.inspect_item_owner(&mut r.vfs, helmet_id).unwrap()["identified"]
                .as_bool()
                .unwrap()
        );
        r.use_container(&mut w, id).unwrap();
        assert_eq!(item_list(&w, &mut r, chest), remaining);
        assert_eq!(
            w.inspect_item_owner(&mut r.vfs, helmet_id).unwrap()["current"]["kind"],
            "player"
        );
        r.take_all(&mut w, chest).unwrap();
        (w, r) = npc::tests::campaign_at(at, Some(&w));
        r.use_container(&mut w, id).unwrap();
        assert!(item_list(&w, &mut r, chest).is_empty());
        assert_eq!(w.cache.inventory.loot_random, random);
    }

    #[test]
    #[ignore = "requires installed Crash Site magickal chest"]
    fn installed_empty_roll_consumes_source() {
        let at = (93000, 82591);
        let chest = "2:be02a7980bfcbe4c9b6ebf3ed9920e1a";
        let id = parse_id(chest).unwrap();
        let (mut w, mut r) = npc::tests::campaign_at(at, None);
        w.cache.inventory.loot_random = seeded(57);
        r.use_container(&mut w, id).unwrap();
        assert!(item_list(&w, &mut r, chest).is_empty());
        let random = w.cache.inventory.loot_random;
        assert_ne!(random, seeded(57));
        (w, r) = npc::tests::campaign_at(at, Some(&w));
        r.use_container(&mut w, id).unwrap();
        assert_eq!(w.cache.inventory.loot_random, random);
        assert_eq!(
            w.records(&mut r.vfs)
                .container(id)
                .unwrap()
                .inventory_source,
            Some(0)
        );
    }

    #[test]
    #[ignore = "requires installed Crash Site magickal chest"]
    fn installed_legacy_save_preserves_chest_deposit() {
        let at = (93000, 82591);
        let chest = "2:be02a7980bfcbe4c9b6ebf3ed9920e1a";
        let (mut w, mut r) = npc::tests::campaign_at(at, None);
        let grant = w
            .grant_items(&mut r.vfs, crate::prototype::SerializedPrototypeId(8284), 1)
            .unwrap();
        let item = grant["items"][0].as_str().unwrap();
        r.transfer(&mut w, item, "player", chest, None).unwrap();
        let deposited = item_list(&w, &mut r, chest);
        assert_eq!(deposited.len(), 1);
        let mut legacy = serde_json::to_value(w.save_objects()).unwrap();
        legacy.as_object_mut().unwrap().remove("spent_sources");
        legacy.as_object_mut().unwrap().remove("loot_random");
        let objects = serde_json::from_value(legacy).unwrap();
        let doors = w.door_states().for_save();
        let (mut w, camera, mut r) = npc::tests::prepared_scene(
            "5000",
            Some(at),
            Some((&objects, &doors, w.script_state())),
        );
        w.start_placed_player().unwrap();
        w.prepare(&camera, (1280, 720), (0, 0)).unwrap();
        r.use_container(&mut w, parse_id(chest).unwrap()).unwrap();
        assert_eq!(item_list(&w, &mut r, chest), deposited);
    }

    #[test]
    #[ignore = "requires installed Schuyler treasure chests and Crash Site factory discards"]
    fn installed_schuyler_and_technological_loot_sources() {
        for (map, tile, chest, prototype, source, coins, item, complexity) in [
            (
                "5003",
                (94, 107),
                "2:59ffd3a9f71079459e2a5d476e7e10ce",
                3055,
                69,
                122,
                8284,
                25,
            ),
            (
                "5004",
                (100, 74),
                "2:a5ce6e11126d544ca6ab442997d23f6f",
                3059,
                70,
                388,
                8273,
                50,
            ),
            (
                "5000",
                (92947, 82594),
                "2:ee1953e2d0ca284a90240ccae59a08a5",
                3067,
                56,
                0,
                6067,
                -1,
            ),
        ] {
            let id = parse_id(chest).unwrap();
            let (mut w, camera, mut r) =
                npc::tests::prepared_scene(map, Some((tile.0 + 1, tile.1)), None);
            w.start_placed_player().unwrap();
            w.prepare(&camera, (1280, 720), (0, 0)).unwrap();
            let container = w.records(&mut r.vfs).container(id).unwrap();
            assert_eq!(
                (
                    container.tile,
                    container.prototype,
                    container.inventory_source
                ),
                (tile, prototype, Some(source))
            );
            assert_ne!(container.subtype_flags & OCOF_INVEN_SPAWN_ONCE, 0);
            if container.check_open(&w, id, w.cache.hour).is_err() {
                assert!(w.unlock_container(&mut r.vfs, id).unwrap());
            }
            let before = w
                .records(&mut r.vfs)
                .layout(
                    &w.cache.inventory.state,
                    &Owner::Container(w.map.clone(), id),
                    Some(&container),
                )
                .unwrap();
            let persistent: BTreeSet<_> = before
                .items
                .values()
                .filter(|item| item.flags & 0x2000 != 0)
                .map(|item| item.id.key())
                .collect();
            w.cache.inventory.loot_random = seeded(1);
            r.use_container(&mut w, id).unwrap();
            let items = item_list(&w, &mut r, chest);
            let generated: Vec<_> = items.iter().filter(|i| i["generated"] == true).collect();
            assert_eq!(
                generated
                    .iter()
                    .find(|i| i["prototype"] == 9076)
                    .and_then(|i| i["quantity"].as_i64())
                    .unwrap_or_default(),
                coins
            );
            let rolled = generated.iter().find(|i| i["prototype"] == item).unwrap();
            assert_eq!(rolled["item_statistics"]["complexity"], complexity);
            assert_eq!(
                items
                    .iter()
                    .filter(|i| i["generated"] == false)
                    .map(|i| i["id"].as_str().unwrap().to_owned())
                    .collect::<BTreeSet<_>>(),
                persistent
            );
            r.use_container(&mut w, id).unwrap();
            assert_eq!(item_list(&w, &mut r, chest), items);
        }
    }
}
