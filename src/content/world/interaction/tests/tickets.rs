use super::*;
use crate::content::{script::Slot, travel::Clock};
use npc::tests::{campaign_at, reply};

const AGENT: &str = "2:4ee615482f5cd4118f1d00a0cc6511c6";
const CONDUCTOR: &str = "2:4fe615482f5cd4118f1d00a0cc6511c6";
const ESQUIRE: &str = "000000000000000018f1d386a205a148000b5fe30000000b";
const RAETHRYS: &str = "000000000000000018f1d428ae6e3249000b666300000000";

#[derive(Clone, Copy)]
struct Route {
    buy: i32,
    refund: i32,
    script: i32,
    seats: i32,
    flag: i32,
}

const ASHBURY: Route = Route {
    buy: 2,
    refund: 13,
    script: 1751,
    seats: 1037,
    flag: 2327,
};
const BLACKROOT: Route = Route {
    buy: 3,
    refund: 14,
    script: 2233,
    seats: 1066,
    flag: 2487,
};

fn restore(s: &save::State) -> (InteractiveWorld, InventoryReader) {
    let (mut w, r) = tulla::restore(s);
    let clock = Clock::from_save(s.clock);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    w.cache.scripts.game_second = clock.game_second(Duration::ZERO);
    (w, r)
}

fn variable(w: &InteractiveWorld, id: i32) -> i32 {
    let a = Attachment {
        owner: AGENT.into(),
        event: Event::Dialogue,
        script: 2232,
        initial: Default::default(),
    };
    w.script_state().read(&a, Slot::GlobalVariable(id)).unwrap()
}

fn reserved(w: &InteractiveWorld, route: Route, count: i32) {
    assert_eq!(variable(w, route.seats), count);
    assert_eq!(w.script_state().global_flag(route.flag), count != 0);
}

fn choices(w: &InteractiveWorld) -> Vec<i32> {
    w.conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .filter(|c| c.available)
        .filter_map(|c| c.id)
        .collect()
}

fn select(w: &mut InteractiveWorld, r: &mut InventoryReader, route: Route, refund: bool) {
    r.talk_to_actor(w, AGENT).unwrap();
    assert_eq!(w.conversation().unwrap().turn.line, 1);
    assert_eq!(choices(w), [2, 3, 5, 6]);
    if refund {
        reply(r, w, 5);
        assert_eq!(choices(w), [13, 14, 19]);
    }
    reply(r, w, if refund { route.refund } else { route.buy });
    // The replacement is active before the next input, without a timer tick.
    assert!(w.script_state().speeches.is_empty());
    assert_eq!(
        w.script_state().replacements[AGENT][&Event::Dialogue],
        route.script
    );
    let session = w.conversation().unwrap();
    let active = session.diagnostic();
    assert_eq!(active["script_id"], route.script);
    assert_eq!(active["entry_statement"], if refund { 10 } else { 8 });
    assert_eq!(session.turn.line, if refund { 339 } else { 1 });
}

fn closed(w: &InteractiveWorld) {
    assert!(w.conversation().is_none());
    assert_eq!(w.script_state().replacements[AGENT][&Event::Dialogue], 2232);
}

fn quote(w: &mut InteractiveWorld, r: &mut InventoryReader, route: Route, mage: bool) {
    select(w, r, route, false);
    assert_eq!(variable(w, 1035), 2);
    // Both recommendations lead to the same fares.
    let answers: &[i32] = if mage {
        &[3, 68, 87, 95, 143]
    } else {
        &[3, 68, 86, 100, 115, 122, 129, 150]
    };
    for &id in answers {
        reply(r, w, id);
    }
    assert_eq!(choices(w), [18, 32, 33]);
    reply(r, w, 18);
    assert_eq!(w.conversation().unwrap().turn.line, 177);
    reserved(w, route, 0);
}

fn buy(w: &mut InteractiveWorld, r: &mut InventoryReader, route: Route, mage: bool) {
    let gold = w.inventory_counters()[0];
    quote(w, r, route, mage);
    reply(r, w, 178);
    assert_eq!(w.conversation().unwrap().turn.line, 310);
    assert_eq!(w.inventory_counters()[0], gold - 150);
    reserved(w, route, 2);
    reply(r, w, 311);
    closed(w);
}

fn refund(w: &mut InteractiveWorld, r: &mut InventoryReader, route: Route) {
    let gold = w.inventory_counters()[0];
    select(w, r, route, true);
    assert_eq!(choices(w), [341, 369, 394]);
    reply(r, w, 369);
    assert_eq!(w.conversation().unwrap().turn.line, 325);
    assert_eq!(w.inventory_counters()[0], gold + 100);
    reserved(w, route, 0);
    reply(r, w, 326);
    closed(w);
}

fn no_refund(w: &mut InteractiveWorld, r: &mut InventoryReader, route: Route) {
    let gold = w.inventory_counters()[0];
    select(w, r, route, true);
    assert_eq!(choices(w), [353, 394]);
    reply(r, w, 353);
    assert_eq!(w.conversation().unwrap().turn.line, 320);
    reply(r, w, 322);
    closed(w);
    reserved(w, route, 0);
    assert_eq!(w.inventory_counters()[0], gold);
}

fn checkpoint(w: &InteractiveWorld, s: &mut save::State, label: &str) {
    closed(w);
    let store = save::Store::temporary();
    save_at(w, s, &store, label);
    *s = store.load("auto").unwrap();
    std::fs::remove_dir_all(store.directory()).unwrap();
    if std::env::var_os("ARCANUM_M157_EXPORT").is_some() {
        let name = w.character_statistics().name;
        pit::write_playtest(s, &format!("M157 - {name} - {label}"), None);
    }
}

fn campaign(slot: &str, aptitude: i32, gold: u64) {
    let mut s = save::Store::user().unwrap().load(slot).unwrap();
    let (mut w, mut r) = restore(&s);
    let stats = w.character_statistics();
    assert_eq!(
        (
            stats.aptitude,
            stats.skills[11].level,
            stats.skills[9].level
        ),
        (aptitude, 0, 0)
    );
    assert_eq!(w.inventory_counters()[0], gold);
    let mage = aptitude > 0;
    let pack = |w: &InteractiveWorld, r: &mut InventoryReader| {
        w.inspect_inventory(r.resources(), "player").unwrap()["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| (i["id"].clone(), i["prototype"].clone()))
            .collect::<Vec<_>>()
    };
    let items = pack(&w, &mut r);
    buy(&mut w, &mut r, ASHBURY, mage);
    assert_eq!(pack(&w, &mut r), items);
    checkpoint(&w, &mut s, "Ashbury purchased");
    (w, r) = restore(&s);
    reserved(&w, ASHBURY, 2);
    assert_eq!(w.inventory_counters()[0], gold - 150);
    assert_eq!(pack(&w, &mut r), items);

    // Approach, but save before the very first conductor conversation.
    let agent_tile = s.tile;
    let key = w.active_npc(CONDUCTOR).unwrap();
    w.approach_interaction(key, false);
    for step in 0..80 {
        w.advance_player(Duration::from_millis(step * 500), None);
        if w.npc_request.is_some() {
            break;
        }
    }
    assert!(w.npc_request.is_some(), "{}", w.debug_navigation());
    assert!(!w.script_state().met_npcs.contains(CONDUCTOR));
    s.camera_offset = None;
    checkpoint(&w, &mut s, "Conductor");
    // Verify the reservation and the first eligibility check on a copy.
    r.start_npc_interaction(&mut w).unwrap().unwrap();
    for id in [2, 8, 12] {
        reply(&mut r, &mut w, id);
    }
    assert!(w.script_state().speeches.is_empty());
    assert_eq!(w.conversation().unwrap().diagnostic()["script_id"], 1748);
    reply(&mut r, &mut w, 2);
    assert_eq!(w.conversation().unwrap().turn.line, 20);
    assert_eq!(choices(&w)[0], 21);
    if !r.choose_dialogue_response(&mut w, 0) {
        eprintln!(
            "Conductor check: {}",
            w.dialogue_diagnostic()["last_result"]
        );
        reserved(&w, ASHBURY, 2);
        assert_eq!(w.inventory_counters()[0], gold - 150);
        w.escape_dialogue(false);
        assert!(w.conversation().is_none());
        reserved(&w, ASHBURY, 2);
        assert_eq!(w.inventory_counters()[0], gold - 150);
    }
    // Start the return from the saved copy, without any conductor interaction.
    (w, _) = restore(&s);
    assert!(npc::in_range(
        s.tile,
        w.cache.npc(w.active_npc(CONDUCTOR).unwrap()).unwrap().1
    ));
    let (away, _) = campaign_at((92960, 82595), Some(&w));
    assert!(away.active_npc(AGENT).is_err());
    reserved(&away, ASHBURY, 2);
    (w, r) = campaign_at(agent_tile, Some(&away));
    reserved(&w, ASHBURY, 2);
    assert_eq!(w.inventory_counters()[0], gold - 150);
    checkpoint(&w, &mut s, "Before refund");
    select(&mut w, &mut r, ASHBURY, false);
    assert!(!choices(&w).contains(&3));
    for id in [2, 66] {
        reply(&mut r, &mut w, id);
    }
    closed(&w);
    no_refund(&mut w, &mut r, BLACKROOT);
    reserved(&w, ASHBURY, 2);
    refund(&mut w, &mut r, ASHBURY);
    checkpoint(&w, &mut s, "Refunded");
    (w, r) = restore(&s);
    assert_eq!(w.inventory_counters()[0], gold - 50);
    assert_eq!(pack(&w, &mut r), items);
    no_refund(&mut w, &mut r, ASHBURY);
    buy(&mut w, &mut r, BLACKROOT, !mage);
    buy(&mut w, &mut r, ASHBURY, mage);
    refund(&mut w, &mut r, BLACKROOT);
    reserved(&w, ASHBURY, 2);
    refund(&mut w, &mut r, ASHBURY);
    assert_eq!(w.inventory_counters()[0], gold - 150);
    assert_eq!(pack(&w, &mut r), items);
}

#[test]
#[ignore = "requires installed UAP and a copy of the M157 Esquire slot"]
fn installed_m157_esquire() {
    campaign(ESQUIRE, -86, 90_896);
}

#[test]
#[ignore = "requires installed UAP and a copy of the M157 Raethrys slot"]
fn installed_m157_raethrys() {
    campaign(RAETHRYS, 100, 91_589);
}

#[test]
#[ignore = "requires installed UAP and a copy of the M157 Esquire slot"]
fn installed_m157_quote_cancellation_and_affordability() {
    let s = save::Store::user().unwrap().load(ESQUIRE).unwrap();
    let (mut w, mut r) = restore(&s);
    let gold = w.inventory_counters()[0];
    r.talk_to_actor(&mut w, AGENT).unwrap();
    reply(&mut r, &mut w, 6);
    assert!(w.conversation().is_none());
    quote(&mut w, &mut r, ASHBURY, false);
    w.escape_dialogue(false);
    assert_eq!(choices(&w), [178, 182]);
    w.escape_dialogue(true);
    closed(&w);
    assert_eq!(w.inventory_counters()[0], gold);
    no_refund(&mut w, &mut r, ASHBURY);

    // The offered price is valid at exactly 150. A stale selection must
    // recheck live money and leave the same quote available for a retry.
    w.adjust_player_gold(r.resources(), 150 - gold as i64)
        .unwrap();
    quote(&mut w, &mut r, ASHBURY, false);
    assert_eq!(choices(&w), [178, 182]);
    w.adjust_player_gold(r.resources(), -1).unwrap();
    let scripts = w.script_state().clone();
    let objects = serde_json::to_value(w.save_objects()).unwrap();
    let turn = w.conversation().unwrap().diagnostic();
    assert!(!r.choose_dialogue_response(&mut w, 0));
    assert!(w.script_state() == &scripts);
    assert!(serde_json::to_value(w.save_objects()).unwrap() == objects);
    assert_eq!(w.conversation().unwrap().diagnostic(), turn);
    reply(&mut r, &mut w, 182);
    closed(&w);
    assert_eq!(w.farewell().unwrap().0, AGENT);
    assert!(!r.present_script_speech(&mut w));
    quote(&mut w, &mut r, ASHBURY, false);
    assert_eq!(choices(&w), [180, 182]);
    reply(&mut r, &mut w, 180);
    closed(&w);
    assert_eq!(w.farewell().unwrap().1, 313);
    assert!(!r.present_script_speech(&mut w));
    assert_eq!(w.inventory_counters()[0], 149);
    no_refund(&mut w, &mut r, ASHBURY);

    // Controlled skill setup for the authored Haggle 12 branch.
    w.cache.inventory.character.base[6] = 18;
    w.cache.inventory.character.basic_skills[9] = 3;
    select(&mut w, &mut r, BLACKROOT, false);
    for id in [3, 68, 87, 95, 143, 30, 60, 37, 171, 311] {
        reply(&mut r, &mut w, id);
    }
    assert_eq!(w.inventory_counters()[0], 49);
    reserved(&w, BLACKROOT, 2);
    refund(&mut w, &mut r, BLACKROOT);
    assert_eq!(w.inventory_counters()[0], 149);
}
