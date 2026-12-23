use super::*;
use crate::content::{
    save,
    travel::Clock,
    world::{
        interaction::tests::{pit::write_playtest, save_at, tulla},
        npc::tests::{campaign_at, reply},
    },
};

const BEFORE: &str = "000000000000000018f1ce36a79dafe3000b220d00000002";
const RECOVERED: &str = "000000000000000018f1ce568e748920000b220d00000003";
const MERCHANT: &str = "65535:5b000000000000000000000000000000";
const STOCK: &str = "2:f01210e3826fd4118f1d00a0cc6511c6";
const SCHEMATICS: [(&str, i32, &str); 2] = [
    ("2:9e3bb4002b11a049a04cd161de690c75", 4220, "Fortifier"),
    ("2:e03e8da71d634c4584931d5ff487a34f", 4230, "Fuel"),
];

fn restore(s: &save::State) -> (InteractiveWorld, InventoryReader) {
    let (mut w, reader) = tulla::restore(s);
    let clock = Clock::from_save(s.clock);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    w.cache.scripts.game_second = clock.game_second(Duration::ZERO);
    w.update_ability_time(w.cache.scripts.game_second);
    (w, reader)
}

fn checkpoint(
    w: &InteractiveWorld,
    s: &mut save::State,
    name: &str,
) -> (InteractiveWorld, InventoryReader) {
    let store = save::Store::temporary();
    save_at(w, s, &store, name);
    let saved = store.load("auto").unwrap();
    std::fs::remove_dir_all(store.directory()).unwrap();
    let (loaded, reader) = restore(&saved);
    let before = json!(s.objects);
    let after = json!(loaded.save_objects());
    for field in [
        "accounts",
        "restocks",
        "items",
        "character",
        "next_generated",
    ] {
        assert_eq!(before[field], after[field], "{name} {field}");
    }
    assert_eq!(
        before["magick"]["generators"],
        after["magick"]["generators"]
    );
    assert_eq!(
        before["magick"]["offsets"][MERCHANT],
        after["magick"]["offsets"][MERCHANT]
    );
    if std::env::var_os("ARCANUM_M156_EXPORT").is_some() {
        write_playtest(&saved, &format!("M156 - {name}"), None);
    }
    (loaded, reader)
}

fn barter(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    r.talk_to_actor(w, MERCHANT).unwrap();
    let responses = &w.conversation().unwrap().turn.responses;
    if !responses.iter().any(|c| c.available && c.barter) {
        let ask = if responses.iter().any(|c| c.id == Some(11) && c.available) {
            11
        } else {
            13
        };
        reply(r, w, ask);
    }
    let index = w
        .conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .position(|c| c.available && c.barter)
        .unwrap();
    assert!(
        r.choose_dialogue_response(w, index),
        "{}",
        w.dialogue_diagnostic()
    );
    assert_eq!(w.trade_target(), Some(MERCHANT));
}

fn train(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let gold = w.inventory_counters()[0];
    let restocks = json!(w.cache.inventory.restocks);
    r.talk_to_actor(w, MERCHANT).unwrap();
    let responses = &w.conversation().unwrap().turn.responses;
    if let Some(ask) = responses
        .iter()
        .find(|c| matches!(c.id, Some(11 | 13)) && c.available)
    {
        let ask = ask.id.unwrap();
        reply(r, w, ask);
        reply(r, w, if ask == 11 { 59 } else { 71 });
    } else {
        reply(r, w, 3);
    }
    assert_eq!(w.conversation().unwrap().turn.responses[0].text, "Heal");
    for _ in 0..3 {
        assert!(r.choose_dialogue_response(w, 0));
    }
    assert!(w.inventory_counters()[0] < gold);
    assert_eq!(w.character_statistics().skills[10].training, 1);
    assert_eq!(json!(w.cache.inventory.restocks), restocks);
    // Payment prevents cancellation. Leave through the authored farewell.
    reply(r, w, 90);
    assert!(w.conversation().is_none());
}

fn buy(w: &mut InteractiveWorld, r: &mut InventoryReader, item: &str) {
    let gold = w.inventory_counters()[0];
    let purse = w.npc_gold(&mut r.vfs, MERCHANT).unwrap();
    let result = r.transfer(w, item, MERCHANT, "player", None).unwrap();
    let paid = result["total"].as_u64().unwrap() as u32;
    assert!(paid > 0);
    assert_eq!(w.inventory_counters()[0], gold - u64::from(paid));
    assert_eq!(w.npc_gold(&mut r.vfs, MERCHANT).unwrap(), purse + paid);
    assert_eq!(
        w.inspect_item_owner(&mut r.vfs, item).unwrap()["current"]["kind"],
        "player"
    );
}

fn purchases(w: &InteractiveWorld) -> Vec<String> {
    // Replay the twelve actual purchases in transaction order, including
    // multiple instances of the same prototype. Only read their IDs here.
    let (reference, _) = restore(&save::Store::user().unwrap().load(RECOVERED).unwrap());
    let mut changes: Vec<_> = reference
        .cache
        .inventory
        .state
        .changes
        .values()
        .filter(|c| {
            c.place == Place::Owned(Owner::Player)
                && !w.cache.inventory.state.changes.contains_key(&c.item.id)
        })
        .collect();
    changes.sort_by_key(|c| c.order);
    let purchases: Vec<_> = changes.iter().map(|c| c.item.id.key()).collect();
    assert_eq!(purchases.len(), 12);
    assert_eq!(purchases[0], SCHEMATICS[1].0);
    assert_eq!(purchases[1], SCHEMATICS[0].0);
    purchases
}

#[test]
#[ignore = "requires installed data and both M156 shop slots"]
fn installed_m156_barter_purchase_training() {
    let mut s = save::Store::user().unwrap().load(BEFORE).unwrap();
    let (mut w, mut r) = restore(&s);
    assert!(!w.cache.inventory.restocks[&w.map].contains_key(STOCK));
    let purchases = purchases(&w);
    barter(&mut w, &mut r);
    assert_eq!(w.cache.inventory.restocks[&w.map][STOCK].merchant, MERCHANT);
    assert!(r.finish_trade(&mut w));
    w.close_dialogue("cancelled");
    (w, r) = checkpoint(&w, &mut s, "Barter only");
    for (items, name) in [
        (&purchases[..1], "Fuel bought"),
        (&purchases[1..2], "Fortifier bought"),
        (&purchases[2..], "All purchases"),
    ] {
        barter(&mut w, &mut r);
        for item in items {
            buy(&mut w, &mut r, item);
        }
        assert!(r.finish_trade(&mut w));
        w.close_dialogue("cancelled");
        (w, r) = checkpoint(&w, &mut s, name);
    }
    train(&mut w, &mut r);
    (w, r) = checkpoint(&w, &mut s, "Heal apprentice");
    // The trade improved reaction by 12, reducing the training fee by 24.
    assert_eq!(w.reaction_delta(MERCHANT), 12);
    assert_eq!(w.inventory_counters()[0], 93368);
    assert_eq!(w.npc_gold(&mut r.vfs, MERCHANT).unwrap(), 2509);
    let due = w.next_stock_minute().unwrap();
    let mut clock = Clock::from_save(s.clock);
    clock.advance_seconds(due * 60 - clock.game_second(Duration::ZERO));
    s.clock = clock.for_save(Duration::ZERO);
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    assert!(r.update_merchant_stock(&mut w, (i32::MAX / 2, 0), (1, 1)));
    let (w, _) = checkpoint(&w, &mut s, "Restocked after training");
    assert_eq!(w.character_statistics().skills[10].training, 1);
    assert_eq!(w.next_stock_minute(), None);
}

#[test]
#[ignore = "requires installed data and both M156 shop slots"]
fn installed_m156_greeting_and_training_before_barter() {
    let mut s = save::Store::user().unwrap().load(BEFORE).unwrap();
    let (mut w, mut r) = restore(&s);
    r.talk_to_actor(&mut w, MERCHANT).unwrap();
    w.close_dialogue("cancelled");
    (w, r) = checkpoint(&w, &mut s, "Greeting only");
    train(&mut w, &mut r);
    (w, r) = checkpoint(&w, &mut s, "Training only");
    assert!(!w.cache.inventory.restocks[&w.map].contains_key(STOCK));
    assert_eq!(w.inventory_counters()[0], 94590);
    // Paying for training first and buying in one visit reproduces both
    // balances of the original slot, independent of its own saved timer.
    let purchases = purchases(&w);
    barter(&mut w, &mut r);
    for item in purchases {
        buy(&mut w, &mut r, &item);
    }
    assert!(r.finish_trade(&mut w));
    w.close_dialogue("cancelled");
    (w, r) = checkpoint(&w, &mut s, "Training then purchases");
    assert_eq!(w.inventory_counters()[0], 93344);
    assert_eq!(w.npc_gold(&mut r.vfs, MERCHANT).unwrap(), 2533);
    assert_eq!(w.character_statistics().skills[10].training, 1);
}

#[test]
#[ignore = "requires installed data and the M156 learning schematic slot"]
fn installed_m156_pending_across_sectors() {
    let s = save::Store::user().unwrap().load(RECOVERED).unwrap();
    let (here, _) = restore(&s);
    here.active_npc(MERCHANT).unwrap();
    // Reconstruct from the previous world with a distant sector loaded, then
    // return. No elapsed time or new barter to replace the pending event.
    let (away, _) = campaign_at((92960, 82595), Some(&here));
    assert!(away.active_npc(MERCHANT).is_err());
    let (back, _) = campaign_at(s.tile, Some(&away));
    back.active_npc(MERCHANT).unwrap();
    for w in [&away, &back] {
        assert_eq!(
            json!(w.cache.inventory.restocks),
            json!(here.cache.inventory.restocks)
        );
        assert_eq!(
            json!(w.cache.inventory.accounts),
            json!(here.cache.inventory.accounts)
        );
    }
}

#[test]
#[ignore = "requires installed data and the M156 learning schematic slot"]
fn installed_m156_recovered_merchant() {
    let mut s = save::Store::user().unwrap().load(RECOVERED).unwrap();
    let (mut w, mut reader) = restore(&s);
    let event = &w.cache.inventory.restocks[&w.map][STOCK];
    assert_eq!(event.merchant, MERCHANT);
    assert_eq!(event.due, Some(10179));
    assert_eq!(w.npc_gold(&mut reader.vfs, MERCHANT).unwrap(), 2533);
    assert_eq!(w.inventory_counters()[0], 93344);
    assert_eq!(w.character_statistics().skills[10].training, 1);
    let saved = json!(s.objects);
    let loaded = json!(w.save_objects());
    for field in ["items", "accounts", "restocks"] {
        assert_eq!(saved[field], loaded[field], "{field}");
    }
    let stock = |w: &InteractiveWorld, r: &mut InventoryReader| {
        w.inspect_inventory(&mut r.vfs, STOCK).unwrap()["items"].clone()
    };
    let initial = stock(&w, &mut reader);
    let mut clock = Clock::from_save(s.clock);
    clock.advance_seconds(10175 * 60 - clock.game_second(Duration::ZERO));
    s.clock = clock.for_save(Duration::ZERO);
    (w, reader) = checkpoint(&w, &mut s, "Before restock");
    let offscreen = (i32::MAX / 2, 0);
    assert!(!reader.update_merchant_stock(&mut w, offscreen, (1, 1)));
    assert_eq!(w.next_stock_minute(), Some(10179));
    clock.advance_seconds(4 * 60);
    s.clock = clock.for_save(Duration::ZERO);
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    assert!(reader.update_merchant_stock(&mut w, offscreen, (1, 1)));
    let replenished = stock(&w, &mut reader);
    assert_ne!(initial, replenished);
    (w, reader) = checkpoint(&w, &mut s, "Restocked");
    assert!(!reader.update_merchant_stock(&mut w, offscreen, (1, 1)));
    assert_eq!(stock(&w, &mut reader), replenished);
    w.open_trade(&mut reader.vfs, MERCHANT, "Gaylin".into(), 50, (0, 0))
        .unwrap();
    let item = reader
        .contents(&w, Some(MERCHANT))
        .unwrap()
        .entries
        .into_iter()
        .find(|i| i.price.is_some_and(|p| p > 0) && i.quantity.is_none())
        .unwrap();
    buy(&mut w, &mut reader, &item.id);
    w.trade = None;
    let (w, _) = checkpoint(&w, &mut s, "Bought after restock");
    assert!(w.next_stock_minute().unwrap() > 10179);
}

#[test]
#[ignore = "requires installed data and the M156 learning schematic slot"]
fn installed_m156_purchased_schematics() {
    let mut s = save::Store::user().unwrap().load(RECOVERED).unwrap();
    let (mut w, mut r) = restore(&s);
    let restocks = json!(w.cache.inventory.restocks);
    assert!(w.cache.inventory.character.found_schematics.is_empty());
    assert_eq!(w.character_statistics().expertise[1], 0);
    for (item, recipe, name) in SCHEMATICS {
        let discipline = r.found_discipline(recipe).unwrap() as usize;
        assert!(!r.found_recipes(&w, discipline).unwrap().contains(&recipe));
        assert!(r.found_recipe(&w, recipe).is_err());
        r.use_backpack_item(&mut w, item, true).unwrap();
        assert!(w.script_state().written.is_none());
        assert!(r.found_recipes(&w, discipline).unwrap().contains(&recipe));
        (w, r) = checkpoint(&w, &mut s, &format!("{name} learned"));
        assert!(r.found_recipes(&w, discipline).unwrap().contains(&recipe));
        let report = r.found_recipe(&w, recipe).unwrap();
        let components = r.schematic_components(&w, None, &report).unwrap();
        assert!(components[0].expertise);
        assert!(!components[1].expertise);
        assert_eq!(
            w.inspect_item_owner(&mut r.vfs, item).unwrap()["current"]["kind"],
            "consumed"
        );
        assert_eq!(json!(w.cache.inventory.restocks), restocks);
    }
    assert_eq!(w.cache.inventory.character.found_schematics, [4220, 4230]);
}
