//! Replay the Classic purchase path without creating a window or submitting GPU work.
use super::*;
use crate::viewer::interaction_tests::{resources, scene};
use arcanum_rs::content::{save, travel::Clock};
use std::time::{Duration, Instant};

const SHOP: &str = "000000000000000018f3866c81f403a90001f96c00000006";
const CLERK: &str = "2:1d902fc1ce710c4cbb0482040169b2f3";
const SIZE: (u32, u32) = (1280, 720);

fn open(s: &save::State) -> (InteractiveWorld, InventoryReader, Hud) {
    let mut world = scene(s.tile, Some(s));
    let mut reader = InventoryReader::new(resources());
    let clock = Clock::from_save(s.clock);
    world.set_game_hour(clock.hour(Duration::ZERO));
    world.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    reader.talk_to_actor(&mut world, CLERK).unwrap();
    let response = world
        .conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .position(|r| r.barter && r.available)
        .unwrap_or_else(|| panic!("{}", world.dialogue_diagnostic()));
    assert!(reader.choose_dialogue_response(&mut world, response));
    assert_eq!(world.trade_target(), Some(CLERK));
    let mut hud = Hud::load(&ThemeSource::hud(), reader.resources(), Some(120)).unwrap();
    hud.refresh_inventory(&mut reader, &mut world);
    hud.layout(SIZE);
    (world, reader, hud)
}

#[test]
#[ignore = "requires installed Tarant, Classic inventory and the laggymerchant save"]
fn installed_m173_magick_shoppe_purchases() {
    let mut s = save::Store::user().unwrap().load(SHOP).unwrap();
    let (mut world, mut reader, mut hud) = open(&s);
    let gold = |w: &InteractiveWorld| w.trade_diagnostic().unwrap()["gold"].as_u64().unwrap();
    let stock = |h: &Hud| {
        h.inventory
            .contents(1)
            .unwrap()
            .entries
            .iter()
            .map(|e| (e.id.clone(), e.quantity))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let mut expected = stock(&hud);
    let mut purse = gold(&world);
    let mut cash = world.inventory_counters()[0];
    let mut purchased = Vec::new();
    assert_eq!((cash, purse, expected.len()), (604, 4604, 29));
    // A second pass over the already displayed backpack must reuse the ART
    // tables and frames. Check reads rather than setting a hardware time limit.
    let reads = reader.resources().read_attempts();
    reader.contents(&world, None).unwrap();
    assert_eq!(reader.resources().read_attempts(), reads);
    // The first two sales improve the clerk's reaction. Later prices must
    // still follow the live quote even though the artwork is shared.
    for expected_price in [142, 141, 35, 35, 35, 141] {
        let items = hud.inventory.contents(1).unwrap();
        let item = items
            .entries
            .iter()
            .filter(|e| {
                e.movable
                    && e.quantity.is_none()
                    && e.cells == [1, 1]
                    && e.price.is_some_and(|p| u64::from(p) < cash)
            })
            .min_by_key(|e| e.slot)
            .unwrap();
        let (id, price, slot, columns) = (
            item.id.clone(),
            item.price.unwrap(),
            item.slot,
            items.columns,
        );
        assert_eq!(price, expected_price);
        hud.inventory.scroll[1] = slot / columns;
        let rect = hud.grid(1).unwrap().0.item_area(slot, columns, [1, 1]);
        let point = (rect.x as u32 + 1, rect.y as u32 + 1);
        assert_eq!(hud.grid_item(point).unwrap().2.id, id);
        hud.inventory_hover(Some(point));
        let start = Instant::now();
        hud.quick_inventory_transfer(&mut reader, &mut world, point);
        let transfer = start.elapsed();
        hud.refresh_inventory(&mut reader, &mut world);
        let refresh = start.elapsed();
        hud.layout(SIZE);
        hud.inventory_hover(Some(point));
        let draws = hud.inventory_draws().count();
        let total = start.elapsed();
        eprintln!(
            "transfer {transfer:?} refresh {:?} layout/draws {:?} total {total:?}",
            refresh - transfer,
            total - refresh
        );
        assert!(draws > 0);
        assert!(hud.inventory.error.is_none(), "{:?}", hud.inventory.error);
        cash -= u64::from(price);
        purse += u64::from(price);
        assert_eq!(world.inventory_counters()[0], cash);
        assert_eq!(gold(&world), purse);
        assert_eq!(expected.remove(&id), Some(None));
        assert_eq!(stock(&hud), expected);
        assert!(
            hud.inventory
                .contents(0)
                .unwrap()
                .entries
                .iter()
                .any(|e| e.id == id)
        );
        purchased.push(id);
    }
    assert!(reader.finish_trade(&mut world));
    world.close_dialogue("cancelled");
    s.objects = world.save_objects();
    s.scripts = world.script_state().clone();
    drop((world, reader, hud));
    let encoded = serde_json::to_vec(&s).unwrap();
    let (world, _, hud) = open(&serde_json::from_slice(&encoded).unwrap());
    assert_eq!(gold(&world), purse);
    assert_eq!(world.inventory_counters()[0], cash);
    assert_eq!(stock(&hud), expected);
    for id in purchased {
        assert!(
            hud.inventory
                .contents(0)
                .unwrap()
                .entries
                .iter()
                .any(|e| e.id == id)
        );
    }
}
