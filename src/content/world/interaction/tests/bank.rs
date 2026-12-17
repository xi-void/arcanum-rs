use super::*;
use crate::content::{quest::Status, script::Slot, travel::Clock};
use npc::tests::{actors, campaign_at, reply};
use serde_json::json;

const RAETHRYS_BANK: &str = "000000000000000018f1661f429d74130008896500000000";
const ESQUIRE_BANK: &str = "000000000000000018f1673f588eafd10008896500000004";
const GUARD: &str = "2:0001e9cb7519d4118f1d00e02920220c";
const RESIDENT: &str = "2:747472af3424d4118f1d00e02920220c";
const KEY: &str = "2:47a5c5de092f5d469f40247c71041d4f";
const ESCAPE: Tile = (90232, 84175);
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

fn approach_teller(w: &mut InteractiveWorld, r: &mut InventoryReader) -> String {
    let teller = actors(w, Event::Dialogue, 1279)[0].key();
    // Esquire is outside talking range. Walk up to the same counter as Raethrys.
    if w.player_map_position().unwrap().0 != (90248, 84173) {
        walk(w, r, (90248, 84173), &mut 0);
    }
    r.talk_to_actor(w, &teller).unwrap();
    teller
}

fn teller_attachment(teller: &str) -> Attachment {
    Attachment {
        owner: teller.to_owned(),
        event: Event::Dialogue,
        script: 1279,
        initial: Default::default(),
    }
}

fn check_teller(w: &InteractiveWorld, r: &mut InventoryReader, teller: &str, armed: bool) {
    let state = w.script_state();
    assert_eq!(state.quests.status(1059, false), Some(Status::Accepted));
    assert!(state.global_flag(2126));
    assert!(!state.global_flag(2106));
    assert!(!state.global_flag(2482));
    assert_eq!(state.global_flag(2116), armed);
    assert_eq!(
        state.read(&teller_attachment(teller), Slot::LocalFlag(2)),
        Some(i32::from(armed))
    );
    let awards: Vec<_> = w.reputation_entries().filter(|a| a.0 == 1050).collect();
    assert_eq!(awards.len(), usize::from(armed));
    if armed {
        assert!(awards[0].1.is_some());
        assert!(
            awards[0]
                .2
                .unwrap()
                .starts_with("Outlaw of Shrouded Hills.")
        );
    }
    assert!(!state.has_reputation(1049));
    assert_eq!(
        state.standpoints.get(teller).copied(),
        armed.then_some([Some(ESCAPE); 2])
    );
    let key = w.inspect_item_owner(r.resources(), KEY).unwrap();
    assert_eq!(key["original"]["id"], teller);
    if armed {
        assert_eq!(key["current"]["kind"], "player");
    } else {
        assert_eq!(key["current"], key["original"]);
    }
    let facts = w.dialogue_inventory(r.resources(), teller, None).unwrap();
    let mut keys = facts.items.into_iter().filter(|(_, name, _)| *name == 4409);
    assert_eq!(keys.next(), Some((u8::from(!armed), 4409, KEY.to_owned())));
    assert!(keys.next().is_none());
}

fn alarm(w: &mut InteractiveWorld, r: &mut InventoryReader, teller: &str, doc: Option<OriginalId>) {
    let Some(id) = doc else {
        let (actor, line, text) = w.farewell().unwrap();
        assert_eq!((actor, line), (teller, 22));
        assert!(text.contains("Thief!"));
        assert!(!r.present_script_speech(w));
        return;
    };
    // The ordered two-speaker sequence stays on the script queue.
    for (owner, statement, line) in [(teller.to_owned(), 18, 22), (id.key(), 21, 20)] {
        let speech = &w.script_state().speeches[0];
        assert_eq!(
            (&speech.owner, speech.script, speech.statement, speech.line),
            (&owner, Some(1279), statement, line)
        );
        assert!(r.present_script_speech(w));
        let (speaker, id, text) = w.farewell().unwrap();
        assert_eq!((speaker, id), (owner.as_str(), line));
        assert!(text.contains(if line == 22 { "Thief!" } else { "NOBODY" }));
    }
    assert!(!r.present_script_speech(w));
}

fn attackers(w: &mut InteractiveWorld, r: &mut InventoryReader, expected: &[OriginalId]) {
    assert_eq!(
        serde_json::to_value(w.save_objects()).unwrap()["combat"]["provoked"],
        json!(expected)
    );
    for step in 1..=12 {
        let now = Duration::from_millis(step * 500);
        w.advance_effects(now);
        r.tick_combat(w, now);
    }
    let report = w.combat_report();
    let history = report["history"].as_array().unwrap();
    for id in expected {
        assert!(
            history.iter().any(|e| e["event"] == "attack"
                && e["attacker"]["mobile"] == json!(id)
                && e["target"] == "player"),
            "{report}"
        );
    }
    check_hostiles(w, expected);
}

fn check_hostiles(w: &InteractiveWorld, expected: &[OriginalId]) {
    let report = w.combat_report();
    let hostiles: Vec<_> = report["participants"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["ally"] == false)
        .map(|p| &p["actor"])
        .collect();
    assert_eq!(json!(hostiles), json!(expected), "{report}");
    assert!(serde_json::to_value(w.save_objects()).unwrap()["combat"]["provoked"].is_null());
}

fn robbery_checkpoint(w: &InteractiveWorld, s: &mut save::State, name: &str, restart: bool) {
    let temp = save::Store::temporary();
    save_at(w, s, &temp, name);
    if std::env::var_os("ARCANUM_M149_EXPORT").is_some() {
        pit::write_playtest(s, name, None);
    }
    if restart {
        void::restore_in_fresh_process(&temp, "ARCANUM_BANK_RESUME");
    } else {
        std::fs::remove_dir_all(temp.directory()).unwrap();
    }
}

fn robbery(slot: &str, armed: bool) {
    let resumed = std::env::var_os("ARCANUM_BANK_RESUME").is_some();
    let mut s = save::Store::user()
        .unwrap()
        .load(if resumed { "auto" } else { slot })
        .unwrap();
    let (mut w, mut r) = restore(&s);
    let guard = inventory::parse_id(GUARD).unwrap();
    // Both saves have Jacob's slip, no prior reputation, and no Doc at the counter.
    let reaction = if armed { 38 } else { 52 };
    if resumed {
        let teller = actors(&w, Event::Dialogue, 1279)[0].key();
        check_hostiles(&w, &[guard]);
        check_teller(&w, &mut r, &teller, armed);
        assert_eq!(
            w.npc_reaction(RESIDENT),
            Some(if armed { reaction - 500 } else { reaction })
        );
        assert_eq!(w.script_state().reputations, s.scripts.reputations);
        assert_eq!(w.logbook_notice(), armed);
        assert!(w.script_state().speeches.is_empty());
        assert!(!r.choose_dialogue_response(&mut w, 0));
        if armed {
            // A new interaction can repeat the authored cry, never the gift or guard order.
            drop(w.open_logbook());
            r.talk_to_actor(&mut w, &teller).unwrap();
            assert!(w.conversation().is_none());
            assert_eq!(w.script_state().speeches[0].statement, 5);
            assert!(r.present_script_speech(&mut w));
            assert!(!w.logbook_notice());
            w.set_turn_based(false);
            r.tick_combat(&mut w, Duration::from_secs(1));
            assert_ne!(
                w.cache.npc(w.active_npc(&teller).unwrap()).unwrap().1,
                (90248, 84171)
            );
        }
        check_hostiles(&w, &[guard]);
        check_teller(&w, &mut r, &teller, armed);
        assert_eq!(w.script_state().reputations, s.scripts.reputations);
        assert!(w.script_state().speeches.is_empty());
        return;
    }
    let teller = approach_teller(&mut w, &mut r);
    drop(w.open_logbook());
    let facts = w.dialogue_inventory(r.resources(), &teller, None).unwrap();
    assert_eq!(facts.weapon_types[0], Some(if armed { 10 } else { 1 }));
    assert_eq!(w.npc_reaction(RESIDENT), Some(reaction));
    let gold = w.inventory_counters()[0];
    check_teller(&w, &mut r, &teller, false);
    reply(&mut r, &mut w, 3);
    assert_eq!(
        w.conversation().unwrap().turn.line,
        if armed { 10 } else { 13 }
    );
    assert_eq!(w.script_state().has_reputation(1050), armed);
    assert_eq!(w.logbook_notice(), armed);
    assert!(!w.script_state().global_flag(2116));
    assert_eq!(
        w.inspect_item_owner(r.resources(), KEY).unwrap()["current"]["id"],
        teller
    );
    reply(&mut r, &mut w, if armed { 11 } else { 15 });
    assert!(w.conversation().is_none());
    assert_eq!(
        w.dialogue_diagnostic()["last_result"]["conversation"]["continuation"]["statement"],
        29
    );
    assert!(!r.choose_dialogue_response(&mut w, 0));
    check_teller(&w, &mut r, &teller, armed);
    assert_eq!(w.inventory_counters()[0], gold);
    assert_eq!(
        w.script_state().walk_targets.get(&teller).copied(),
        armed.then_some(ESCAPE)
    );
    assert_eq!(w.script_state().running_to_tile.contains(&teller), armed);
    if armed {
        alarm(&mut w, &mut r, &teller, None);
    }
    assert!(w.script_state().speeches.is_empty());
    attackers(&mut w, &mut r, &[guard]);
    let name = if armed {
        "M149 Outlaw"
    } else {
        "M149 Dismissal"
    };
    robbery_checkpoint(&w, &mut s, name, true);
}

#[test]
#[ignore = "requires installed data and an isolated esquireb4bank slot"]
fn installed_bank_robbery_doc() {
    let mut s = save::Store::user().unwrap().load(ESQUIRE_BANK).unwrap();
    let (mut w, mut r) = restore(&s);
    let doc = actors(&w, Event::Dialogue, 1280)[0];
    let key = w.actor_order(doc).unwrap();
    let from = w.cache.npc(key).unwrap().1;
    let counter = (90249, 84174);
    w.relocate_actor(doc, Some(key), from, counter);
    w.cache
        .scripts
        .standpoints
        .insert(doc.key(), [Some(counter); 2]);
    w.cache.activate(&w.cache.active.clone());
    let base = w.npc_reaction(RESIDENT).unwrap();
    w.cache.scripts.set_reputation(1049, true);
    assert_eq!(w.npc_reaction(RESIDENT), Some(base + 15));
    robbery_checkpoint(&w, &mut s, "M149 Hero and Doc", false);
    w.cache.inventory.character.base[4] = 1;
    let teller = approach_teller(&mut w, &mut r);
    // Both originals already know the combination. Exercise the write on
    // the alternate speech path with this one prerequisite cleared.
    w.cache
        .scripts
        .write(&teller_attachment(&teller), Slot::GlobalFlag(2126), 0)
        .unwrap();
    reply(&mut r, &mut w, 7);
    assert_eq!(w.conversation().unwrap().turn.line, 10);
    assert!(!w.script_state().global_flag(2126));
    assert_eq!(w.npc_reaction(RESIDENT), Some(base - 500));
    reply(&mut r, &mut w, 12);
    check_teller(&w, &mut r, &teller, true);
    alarm(&mut w, &mut r, &teller, Some(doc));
    attackers(&mut w, &mut r, &[doc, inventory::parse_id(GUARD).unwrap()]);
}

#[test]
#[ignore = "requires installed data and an isolated raethrysbank slot"]
fn installed_bank_robbery_peaceful_and_low_intelligence() {
    let s = save::Store::user().unwrap().load(RAETHRYS_BANK).unwrap();
    let (mut w, mut r) = restore(&s);
    for (threat, exit) in [(3, 14), (7, 16), (7, 17)] {
        if threat == 7 {
            w.cache.inventory.character.base[4] = 1;
        }
        let teller = approach_teller(&mut w, &mut r);
        reply(&mut r, &mut w, threat);
        assert_eq!(w.conversation().unwrap().turn.line, 13);
        reply(&mut r, &mut w, exit);
        assert!(w.conversation().is_none());
        assert!(w.script_state().speeches.is_empty());
        assert!(!w.script_state().walk_targets.contains_key(&teller));
        check_teller(&w, &mut r, &teller, false);
        if exit == 17 {
            attackers(&mut w, &mut r, &[inventory::parse_id(GUARD).unwrap()]);
        } else {
            check_hostiles(&w, &[]);
        }
    }
}

#[test]
#[ignore = "requires installed data and an isolated raethrysbank slot"]
fn installed_bank_robbery_dead_guard() {
    let s = save::Store::user().unwrap().load(RAETHRYS_BANK).unwrap();
    let (mut w, mut r) = restore(&s);
    let guard = inventory::parse_id(GUARD).unwrap();
    r.script_kill(&mut w, guard, Duration::ZERO).unwrap();
    let teller = approach_teller(&mut w, &mut r);
    let facts = w.dialogue_inventory(r.resources(), &teller, None).unwrap();
    assert!(
        facts
            .speaker
            .unwrap()
            .vicinity
            .contains(&Actor::Npc(guard, Some(6566)))
    );
    reply(&mut r, &mut w, 3);
    reply(&mut r, &mut w, 15);
    assert!(w.conversation().is_none());
    check_hostiles(&w, &[]);
    check_teller(&w, &mut r, &teller, false);
}

#[test]
#[ignore = "requires installed data and an isolated esquireb4bank slot"]
fn installed_bank_robbery_absent() {
    let mut s = save::Store::user().unwrap().load(ESQUIRE_BANK).unwrap();
    s.scripts.switched_off.insert(GUARD.to_owned());
    let (mut w, mut r) = restore(&s);
    assert!(w.active_npc(GUARD).is_err());
    robbery_checkpoint(&w, &mut s, "M149 No guard", false);
    let teller = approach_teller(&mut w, &mut r);
    reply(&mut r, &mut w, 3);
    reply(&mut r, &mut w, 11);
    check_teller(&w, &mut r, &teller, true);
    alarm(&mut w, &mut r, &teller, None);
    check_hostiles(&w, &[]);
    for step in 1..=48 {
        let now = Duration::from_millis(step * 500);
        w.advance_effects(now);
        r.tick_combat(&mut w, now);
        r.tick_tile_scripts(&mut w);
        let tile = w.cache.npc(w.active_npc(&teller).unwrap()).unwrap().1;
        if step == 1 {
            let id = inventory::parse_id(&teller).unwrap();
            let frame = w.cache.inventory.combat.pose(Some(id), now).unwrap();
            assert!(frame.source.virtual_path.ends_with("g.art"));
        }
        if !w.script_state().walk_targets.contains_key(&teller) {
            assert!(tile.0.abs_diff(ESCAPE.0).max(tile.1.abs_diff(ESCAPE.1)) <= 3);
            assert!(!w.script_state().running_to_tile.contains(&teller));
            check_hostiles(&w, &[]);
            check_teller(&w, &mut r, &teller, true);
            robbery_checkpoint(&w, &mut s, "M149 After escape", false);
            return;
        }
    }
    panic!("teller did not escape");
}

#[test]
#[ignore = "requires installed data and an isolated raethrysbank slot"]
fn installed_bank_robbery_dismissal() {
    robbery(RAETHRYS_BANK, false);
}

#[test]
#[ignore = "requires installed data and an isolated esquireb4bank slot"]
fn installed_bank_robbery_surrender() {
    robbery(ESQUIRE_BANK, true);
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
