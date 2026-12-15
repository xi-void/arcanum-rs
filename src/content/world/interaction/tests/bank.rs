use super::*;
use crate::content::{quest::Status, travel::Clock};
use npc::tests::{campaign_at, reply};

const ESQUIRE: &str = "000000000000000018f1675c9c6687960008896500000005";
const SAFE: &str = "2:98eda831fc12d4118f1d00e02920220c";
const GOLD: &str = "2:f940df77fe12d4118f1d00e02920220c";
const JACOB: &str = "2:9cbf964a2813d4118f1d00e02920220c";
const BANK: Tile = (90242, 84167);
const INN: Tile = (90239, 84191);
// Esquire's clock reads 11:06:56. SCR 1309 uses only the hour and
// schedules a relative delay, preserving the minutes and seconds.
const ESQUIRE_DEADLINE: u64 = 302_816;

fn restore(s: &save::State) -> (InteractiveWorld, InventoryReader) {
    let (mut w, mut r) = tulla::restore(s);
    let clock = Clock::from_save(s.clock);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    r.tick_script_calls(&mut w, clock.game_second(Duration::ZERO));
    (w, r)
}

fn open(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    r.use_container(w, inventory::parse_id(SAFE).unwrap())
        .unwrap();
    assert_eq!(
        w.take_container_request().as_deref(),
        Some(SAFE),
        "{}",
        w.ability_message()
    );
    assert!(w.script_state().global_flag(2106));
}

fn checkpoint(w: &InteractiveWorld, s: &mut save::State, name: &str) -> save::State {
    let store = save::Store::temporary();
    save_at(w, s, &store, name);
    let saved = store.load("auto").unwrap();
    if std::env::var_os("ARCANUM_M148_EXPORT").is_some() {
        let metadata = store.slots().unwrap().pop().unwrap().metadata.unwrap();
        save::Store::user()
            .unwrap()
            .write(None, metadata, &saved, &[])
            .unwrap();
    }
    std::fs::remove_dir_all(store.directory()).unwrap();
    saved
}

#[test]
#[ignore = "requires installed Shrouded Hills and Jacob Bens"]
fn installed_bank_combination_from_jacob() {
    let (mut w, mut r) = placed_scene(5000, BANK);
    let mut s = save::State {
        map: w.map.clone(),
        tile: BANK,
        camera_offset: None,
        facing: 0,
        clock: (12, 0),
        objects: w.save_objects(),
        scripts: Default::default(),
        doors: Default::default(),
        discovered: Default::default(),
        explored: Default::default(),
        interrupted_travel: None,
        town_notes: Default::default(),
    };
    checkpoint(&w, &mut s, "M148 Before combination");
    assert!(!w.script_state().global_flag(2126));
    r.use_container(&mut w, inventory::parse_id(SAFE).unwrap())
        .unwrap();
    assert!(w.take_container_request().is_none());
    let speech = w.script_state().speeches.last().unwrap();
    assert_eq!((speech.script, speech.line), (Some(1346), 2));
    assert!(!w.script_state().global_flag(2106));
    assert!(r.transfer(&mut w, GOLD, SAFE, "player", None).is_err());
    assert!(r.take_all(&mut w, SAFE).is_err());
    assert!(!w.script_state().global_flag(2482));

    let (mut w, mut r) = campaign_at(INN, Some(&w));
    r.talk_to_actor(&mut w, JACOB).unwrap();
    for line in [2, 31, 48, 52, 58, 61, 73, 86] {
        reply(&mut r, &mut w, line);
    }
    assert_eq!(w.conversation().unwrap().turn.line, 90);
    assert_eq!(
        w.script_state().quests.status(1059, false),
        Some(Status::Accepted)
    );
    assert!(w.script_state().global_flag(2126));
    assert!(!w.script_state().global_flag(2106));
    reply(&mut r, &mut w, 91);
    assert!(
        w.dialogue_inventory(r.resources(), JACOB, None)
            .unwrap()
            .items
            .iter()
            .any(|(side, name, _)| *side == 0 && *name == 5218)
    );
    let (w, _) = campaign_at(BANK, Some(&w));
    let (mut w, mut r) = restore(&checkpoint(&w, &mut s, "M148 With Jacob's slip"));
    open(&mut w, &mut r);
    assert!(w.ability_message().contains("combination opens"));
    let before = w.inventory_counters()[0];
    r.transfer(&mut w, GOLD, SAFE, "player", None).unwrap();
    assert_eq!(w.inventory_counters()[0], before + 500);
    check_pending(&w, 36 * 3600);

    // Use the independent slip route. In Esquire's later save Jacob is hostile.
    let (w, _) = campaign_at(INN, Some(&w));
    let (mut w, mut r) = restore(&checkpoint(&w, &mut s, "M148 Pay Jacob"));
    let gold = w.inventory_counters()[0] as i64;
    w.adjust_player_gold(r.resources(), 249 - gold).unwrap();
    r.talk_to_actor(&mut w, JACOB).unwrap();
    reply(&mut r, &mut w, 8);
    assert_eq!(w.conversation().unwrap().turn.line, 93);
    reply(&mut r, &mut w, 94);
    assert_eq!(w.inventory_counters()[0], 249);
    w.adjust_player_gold(r.resources(), 1).unwrap();
    let before = w.character_statistics().base;
    r.talk_to_actor(&mut w, JACOB).unwrap();
    reply(&mut r, &mut w, 9);
    assert_eq!(w.conversation().unwrap().turn.line, 108);
    reply(&mut r, &mut w, 109);
    assert_eq!(w.inventory_counters()[0], 0);
    let after = w.character_statistics().base;
    assert_eq!(after[18], before[18] + 1000);
    assert_eq!(after[19], before[19] - 25);
    let (mut w, mut r) = campaign_at(INN, Some(&w));
    resolve_deadline(&mut w, &mut r, 36 * 3600, Status::Completed);
    r.talk_to_actor(&mut w, JACOB).unwrap();
    assert!(w.conversation().is_none());
    assert_eq!(w.script_state().speeches.last().unwrap().line, 111);
    assert_eq!(w.character_statistics().base, after);
    assert_eq!(w.inventory_counters()[0], 0);
}

fn check_pending(w: &InteractiveWorld, due: u64) {
    let state = w.script_state();
    assert!(state.global_flag(2106) && state.global_flag(2126));
    assert!(state.global_flag(2482) && state.global_flag(2341));
    assert!(!state.global_flag(2115));
    assert_eq!(state.next_call(), Some(due));
    let calls = &serde_json::to_value(state).unwrap()["calls"];
    let batch = calls[due.to_string()].as_array().unwrap();
    assert_eq!(batch.len(), 1);
    let call = &batch[0];
    assert_eq!(call["script"], 1308);
    assert_eq!(call["line"], 0);
    assert_eq!(call["triggerer"], "player");
    assert_eq!(call["owner"], "player");
}

fn resolve_deadline(w: &mut InteractiveWorld, r: &mut InventoryReader, due: u64, status: Status) {
    assert_eq!(w.script_state().quests.status(1059, false), Some(status));
    assert!(!r.tick_script_calls(w, due - 1));
    check_pending(w, due);
    assert!(r.tick_script_calls(w, due));
    let state = w.script_state();
    assert_eq!(state.next_call(), None);
    assert_eq!(state.global_flag(2115), status == Status::Accepted);
    assert_eq!(state.quests.status(1059, false), Some(status));
    let last = &serde_json::to_value(state).unwrap()["last_call"];
    assert!(last["result"]["Ok"].is_string(), "{last}");
    assert!(!r.tick_script_calls(w, due + 1));
}

#[test]
#[ignore = "requires installed data and an isolated esquirecantlootsafeeither slot"]
fn installed_bank_gold_transfer() {
    let user = save::Store::user().unwrap();
    for bulk in [false, true] {
        let mut s = user.load(ESQUIRE).unwrap();
        let (mut w, mut r) = restore(&s);
        assert_eq!(w.player_map_position().unwrap().0, BANK);
        assert_eq!(
            w.script_state().quests.status(1059, false),
            Some(Status::Accepted)
        );
        let before = w.inventory_counters()[0];
        assert_eq!(before, 94_734);
        assert_eq!(w.script_state().next_call(), None);
        open(&mut w, &mut r);
        let loot = r.contents(&w, Some(SAFE)).unwrap();
        assert_eq!(loot.entries.len(), 1);
        let item = &loot.entries[0];
        assert_eq!(
            (item.id.as_str(), item.prototype, item.quantity),
            (GOLD, 9076, Some(500))
        );
        if bulk {
            r.take_all(&mut w, SAFE).unwrap();
        } else {
            let result = r.transfer(&mut w, GOLD, SAFE, "player", None).unwrap();
            assert_eq!(result["total"], before + 500);
        }
        assert_eq!(w.inventory_counters()[0], before + 500);
        let event = w.script_state().last_item_event.as_ref().unwrap();
        assert_eq!(event["attachment"]["owner"], GOLD);
        assert_eq!(event["attachment"]["event"], "insert_item");
        assert_eq!(event["attachment"]["script"], 1309);
        assert_eq!(event["triggerer"], "player");
        assert_eq!(event["execution"]["statement"], 9);
        check_pending(&w, ESQUIRE_DEADLINE);
        open(&mut w, &mut r);
        assert!(r.contents(&w, Some(SAFE)).unwrap().entries.is_empty());
        let method = if bulk { "Take All" } else { "Individual" };
        let saved = checkpoint(&w, &mut s, &format!("M148 Pending - {method}"));
        let (mut w, mut r) = restore(&saved);
        open(&mut w, &mut r);
        assert!(r.contents(&w, Some(SAFE)).unwrap().entries.is_empty());
        assert!(r.transfer(&mut w, GOLD, SAFE, "player", None).is_err());
        r.take_all(&mut w, SAFE).unwrap();
        assert_eq!(w.inventory_counters()[0], before + 500);
        resolve_deadline(&mut w, &mut r, ESQUIRE_DEADLINE, Status::Accepted);
    }
}

#[test]
#[ignore = "requires installed data and an isolated esquirecantlootsafeeither slot"]
fn installed_bank_rejected_placement_rolls_back_insert_item() {
    let s = save::Store::user().unwrap().load(ESQUIRE).unwrap();
    let (mut w, mut r) = restore(&s);
    open(&mut w, &mut r);
    // Split ordinary coins into the same container and merge them back.
    let pack = r.contents(&w, None).unwrap();
    let coins = pack.entries.iter().find(|i| i.category == 8).unwrap();
    let split = r
        .transfer_quantity(&mut w, &coins.id, ("player", SAFE), None, 25)
        .unwrap();
    assert_eq!(w.inventory_counters()[0], 94_709);
    r.transfer(&mut w, split["id"].as_str().unwrap(), SAFE, "player", None)
        .unwrap();
    assert_eq!(w.inventory_counters()[0], 94_734);
    assert!(!w.script_state().global_flag(2482));

    // Remove the merge target so placement can fail after staging the callback.
    w.adjust_player_gold(r.resources(), -94_734).unwrap();
    fill_pack(&mut w, &mut r);
    let objects = serde_json::to_value(w.save_objects()).unwrap();
    let scripts = serde_json::to_value(w.script_state()).unwrap();
    for error in [
        r.transfer(&mut w, GOLD, SAFE, "player", None).unwrap_err(),
        r.take_all(&mut w, SAFE).unwrap_err(),
    ] {
        assert!(error.contains("does not fit"), "{error}");
    }
    assert_eq!(serde_json::to_value(w.save_objects()).unwrap(), objects);
    assert_eq!(serde_json::to_value(w.script_state()).unwrap(), scripts);
    assert_eq!(w.inventory_counters()[0], 0);
    assert_eq!(
        r.contents(&w, Some(SAFE)).unwrap().entries[0].quantity,
        Some(500)
    );
}

#[test]
#[ignore = "requires installed data and an isolated esquirecantlootsafeeither slot"]
fn installed_bank_jacob_deadline() {
    let user = save::Store::user().unwrap();
    let mut s = if let Ok(slot) = std::env::var("ARCANUM_M148_PENDING") {
        user.load(&slot).unwrap()
    } else {
        let mut s = user.load(ESQUIRE).unwrap();
        let (mut w, mut r) = restore(&s);
        open(&mut w, &mut r);
        r.take_all(&mut w, SAFE).unwrap();
        s.objects = w.save_objects();
        s.scripts = w.script_state().clone();
        s
    };
    // Position each independent copy beside Jacob, keeping the pending timer.
    s.tile = INN;
    for status in [Status::Accepted, Status::Botched] {
        let (mut w, mut r) = restore(&s);
        check_pending(&w, ESQUIRE_DEADLINE);
        assert_eq!(w.inventory_counters()[0], 95_234);
        if status == Status::Botched {
            // Jacob's own Dying script 2072 botches the accepted job.
            r.script_kill(&mut w, inventory::parse_id(JACOB).unwrap(), Duration::ZERO)
                .unwrap();
        }
        resolve_deadline(&mut w, &mut r, ESQUIRE_DEADLINE, status);
        if status != Status::Botched {
            let stats = w.character_statistics().base;
            r.talk_to_actor(&mut w, JACOB).unwrap();
            assert!(w.conversation().is_none());
            assert_eq!(w.script_state().speeches.last().unwrap().line, 136);
            assert_eq!(w.character_statistics().base, stats);
        }
    }
}
