use super::*;
use crate::content::{character::progression::Investment, fate::Fate, quest::Status};
use npc::tests::{actors, reply};
use shrouded_hills::{arrive, checkpoint, restore, talk};

const RAETHRYS: &str = "000000000000000018f2503bc5c28c7d000e366f00000000";
const ESQUIRE: &str = "000000000000000018f2508710c1d6e9000e366f00000002";
const HOUSE: Tile = (79109, 105564);
const DOCKS: Tile = (79103, 105640);
const GLADYS: &str = "2:eefb0809d07083449486600b4ab27ca3";
const ARCHIBALD: &str = "2:f4bd4e5a2e2ff7478b2729aebc529eb5";
const BERNARD: &str = "2:f8ad35c95cc8ff429a21174879587188";
const RING: &str = "2:166f94af9e89bb44a8394d3b46b5ffb1";

fn status(w: &InteractiveWorld, expected: Status) {
    assert_eq!(w.script_state().quests.status(1003, false), Some(expected));
    let global = match expected {
        Status::Completed | Status::Botched => expected,
        _ => Status::Accepted,
    };
    assert_eq!(w.script_state().quests.status(1003, true), Some(global));
}

fn offered(w: &InteractiveWorld, id: i32) -> bool {
    w.conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .any(|r| r.available && r.id == Some(id))
}

fn ring(w: &InteractiveWorld, r: &mut InventoryReader, owner: &str) {
    let item = w.inspect_item_owner(r.resources(), RING).unwrap();
    assert_eq!(item["prototype"], 8074);
    assert_eq!(item["item_statistics"]["name"], 2801);
    assert_eq!(item["original"]["id"], ARCHIBALD);
    if owner == "player" {
        assert_eq!(item["current"]["kind"], "player");
    } else {
        assert_eq!(item["current"]["id"], owner);
    }
    let pack = r.contents(w, None).unwrap();
    assert_eq!(
        pack.entries.iter().filter(|e| e.id == RING).count(),
        usize::from(owner == "player")
    );
}

fn beside(w: &mut InteractiveWorld, id: &str) {
    let (_, tile) = w.cache.npc(w.active_npc(id).unwrap()).unwrap();
    let to = match id {
        GLADYS => HOUSE,
        ARCHIBALD => DOCKS,
        _ => (tile.0 + 1, tile.1),
    };
    w.cache.player.as_mut().unwrap().relocate(to);
}

fn export(w: &InteractiveWorld, s: &mut save::State, label: &str) {
    if std::env::var("ARCANUM_M162_EXPORT").as_deref() == Ok("1") {
        snapshot(w, s);
        s.camera_offset = None;
        pit::write_playtest(s, &format!("M162 - {label}"), None);
    }
}

fn fresh(slot: &str) -> (save::State, InteractiveWorld, InventoryReader) {
    let mut s = checkpoint(slot);
    // Load both sides of the sector boundary for the house and docks.
    s.tile = (79104, 105600);
    let (mut w, mut r) = restore(&s);
    beside(&mut w, GLADYS);
    let stats = w.character_statistics();
    assert_eq!((stats.skills[11].level, stats.skills[5].level), (0, 0));
    assert_eq!(
        (
            stats.speech_intelligence,
            stats.aptitude,
            w.script_state().story_state
        ),
        if slot == RAETHRYS {
            (8, 100, 1)
        } else {
            (11, -66, 0)
        }
    );
    status(&w, Status::Unknown);
    assert!(
        [1001, 1002, 2618, 2619, 2620, 2621, 2622]
            .into_iter()
            .all(|f| !w.script_state().global_flag(f))
    );
    for (script, actor, prototype) in [
        (1006, GLADYS, 17101),
        (1007, ARCHIBALD, 17102),
        (2600, BERNARD, 27330),
    ] {
        let id = actors(&w, Event::Dialogue, script)[0];
        assert_eq!(id.key(), actor);
        assert_eq!(
            w.cache
                .npc(w.actor_order(id).unwrap())
                .unwrap()
                .0
                .prototype_id,
            prototype
        );
    }
    ring(&w, &mut r, ARCHIBALD);
    (s, w, r)
}

fn start(slot: &str) -> (save::State, InteractiveWorld, InventoryReader) {
    let (s, mut w, mut r) = fresh(slot);
    talk(&mut w, &mut r, 1006, &[161, 11]);
    status(&w, Status::Mentioned);
    for line in [22, 81, 92, 181, 191, 49] {
        reply(&mut r, &mut w, line);
    }
    status(&w, Status::Accepted);
    assert!(w.script_state().global_flag(2620));
    assert!(w.script_state().rumors.contains_key(&2212));
    beside(&mut w, ARCHIBALD);
    assert!(
        r.quest_catalog
            .rumor(2212, 8)
            .unwrap()
            .contains("Archibald")
    );
    let log = r.quest_catalog.entries(&w.script_state().quests, 8);
    let row = log.iter().find(|e| e.id == 1003).unwrap();
    assert_eq!(
        (row.status, row.minute),
        (Status::Accepted, w.script_state().game_minute)
    );
    assert!(row.description.unwrap().contains("heirloom"));
    assert!(
        !crash_site::items(&mut w, &mut r, ARCHIBALD, 0)
            .iter()
            .any(|(n, _)| *n == 2801)
    );
    (s, w, r)
}

fn family(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    talk(w, r, 1007, &[2, 11, 61, 89]);
    assert!(w.script_state().global_flag(2618));
    beside(w, BERNARD);
    if w.npc_reaction(BERNARD).unwrap() <= 40 {
        talk(w, r, 2600, &[4]);
        assert!(!offered(w, 19) && !offered(w, 48));
        reply(r, w, 54);
        assert_eq!(w.npc_reaction(BERNARD), Some(41));
    }
    talk(w, r, 2600, &[2, 19, 61, 71, 81]);
    assert!(!w.script_state().global_flag(2619));
    for line in [91, 109] {
        reply(r, w, line);
    }
    assert!(w.script_state().global_flag(2619));
    beside(w, ARCHIBALD);
}

#[test]
#[ignore = "requires installed UAP and isolated Gladys controls"]
fn installed_m162_controls() {
    for slot in [RAETHRYS, ESQUIRE] {
        let (mut s, mut w, mut r) = start(slot);
        family(&mut w, &mut r);
        if slot == ESQUIRE {
            export(&w, &mut s, "Persuasion check");
        }
        talk(&mut w, &mut r, 1007, &[101, 111]);
        assert!(!offered(&w, 121) && offered(&w, 122));
        let failed = w.conversation().unwrap().turn.responses[0].text.clone();
        reply(&mut r, &mut w, 122);
        assert_eq!(w.farewell().unwrap().1, 130);
        status(&w, Status::Accepted);
        ring(&w, &mut r, ARCHIBALD);
        if slot == ESQUIRE {
            w.invest(Investment::Skill(11), false).unwrap();
        } else {
            w.cache
                .inventory
                .character
                .set_skill_investment(11, 1)
                .unwrap();
        }
        assert_eq!(w.character_statistics().skills[11].level, 4);
        talk(&mut w, &mut r, 1007, &[101, 111]);
        assert!(offered(&w, 121) && !offered(&w, 122));
        assert_eq!(w.conversation().unwrap().turn.responses[0].text, failed);
        for id in [121, 21, 33, 42] {
            reply(&mut r, &mut w, id);
        }
        assert!(w.script_state().global_flag(1001));
        ring(&w, &mut r, "player");
        talk(&mut w, &mut r, 1007, &[]);
        assert!(r.present_script_speech(&mut w));
        assert_eq!(w.farewell().unwrap().1, 162);
        hand_in(&mut w, &mut r, true);
        if slot == ESQUIRE {
            let before = w.character_statistics().base;
            (w, _) = arrive(&mut w, &mut s, 5017, (73, 84));
            (w, _) = arrive(&mut w, &mut s, 5000, HOUSE);
            let store = save::Store::temporary();
            save_at(&w, &mut s, &store, "After reconciliation");
            (w, r) = restore(&store.load("auto").unwrap());
            assert_eq!(before, w.character_statistics().base);
            assert!(w.script_state().global_flag(1002));
            repeat(&mut w, &mut r);
        }
    }
}

fn hand_in(w: &mut InteractiveWorld, r: &mut InventoryReader, peace: bool) {
    beside(w, GLADYS);
    let before = w.character_statistics().base;
    let gold = w.inventory_counters()[0];
    let reaction = w.reaction_delta(GLADYS);
    talk(
        w,
        r,
        1006,
        if peace { &[165, 102] } else { &[165, 101, 261] },
    );
    status(w, Status::Completed);
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert!(!w.script_state().global_flag(1002));
    if peace {
        reply(r, w, 131);
        reply(r, w, 209);
    } else {
        reply(r, w, 111);
    }
    assert_eq!(
        w.reaction_delta(GLADYS) - reaction,
        // CE completion bonus plus the explicit D1006.130 or .110 change.
        10 + if peace { 25 } else { 10 }
    );
    assert_eq!(w.script_state().global_flag(1002), peace);
    assert_eq!(
        w.character_statistics().base[18],
        before[18] + if peace { 1600 } else { 800 }
    );
    assert_eq!(w.character_statistics().base[19], before[19] + 70);
    assert_eq!(w.inventory_counters()[0], gold);
    repeat(w, r);
}

fn repeat(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let before = w.character_statistics().base;
    let gold = w.inventory_counters()[0];
    talk(w, r, 1006, &[]);
    assert!(w.conversation().is_none());
    assert!(r.present_script_speech(w));
    assert_eq!(w.farewell().unwrap().1, 150);
    status(w, Status::Completed);
    ring(w, r, GLADYS);
    assert_eq!(w.character_statistics().base, before);
    assert_eq!(w.inventory_counters()[0], gold);
}

fn steal(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let before = w.character_statistics().base;
    w.set_fate(Fate::PickPocket, true).unwrap();
    r.activate_skill(w, 5).unwrap();
    w.select_party_actor(ARCHIBALD, false);
    assert!(r.resolve_targeted_action(w, Duration::ZERO));
    assert!(w.pick_pocket_open(), "{}", w.ability_message());
    let loot = r.contents(w, Some(ARCHIBALD)).unwrap();
    assert!(loot.equipment.iter().any(|e| e.id == RING));
    let take = r.transfer(w, RING, ARCHIBALD, "player", None).unwrap();
    assert_eq!(take["success"], true);
    assert_eq!(take["critical"], true);
    w.close_theft_inventory();
    assert_eq!(w.character_statistics().base[20], 0);
    assert_eq!(w.character_statistics().base[19], before[19]);
    ring(w, r, "player");
}

#[test]
#[ignore = "requires installed UAP and isolated gladysesquire"]
fn installed_m162_theft() {
    let (mut s, mut w, mut r) = start(ESQUIRE);
    export(&w, &mut s, "First confrontation");
    steal(&mut w, &mut r);
    hand_in(&mut w, &mut r, false);
}

#[test]
#[ignore = "requires installed UAP and isolated gladysraethrys"]
fn installed_m162_hostile() {
    let (mut s, mut w, mut r) = start(RAETHRYS);
    talk(&mut w, &mut r, 1007, &[2, 11, 62, 81]);
    let a = actors(&w, Event::Dying, 2708)[0];
    assert_eq!(a.key(), ARCHIBALD);
    assert!(w.cache.inventory.combat.opposing_player(a));
    assert!(!w.script_state().global_flag(2618));
    let before = w.character_statistics().base;
    let xp = crash_site::defeat(&mut w, &mut r, a, 8);
    assert_eq!(w.character_statistics().base[18], before[18] + xp);
    assert_eq!(w.character_statistics().base[19], before[19] - 1);
    assert!(w.script_state().global_flag(2621));
    w.advance_effects(Duration::from_secs(60));
    r.open_corpse(&mut w, a).unwrap();
    assert!(
        r.contents(&w, Some(ARCHIBALD))
            .unwrap()
            .entries
            .iter()
            .any(|e| e.id == RING)
    );
    r.transfer(&mut w, RING, ARCHIBALD, "player", None).unwrap();
    assert!(r.transfer(&mut w, RING, ARCHIBALD, "player", None).is_err());
    beside(&mut w, GLADYS);
    snapshot(&w, &mut s);
    let (mut w, mut r) = restore(&s);
    export(&w, &mut s, "Tell the truth");
    talk(&mut w, &mut r, 1006, &[165, 103]);
    status(&w, Status::Botched);
    assert_eq!(w.farewell().unwrap().1, 270);
    ring(&w, &mut r, "player");
    talk(&mut w, &mut r, 1006, &[]);
    assert!(r.present_script_speech(&mut w));
    assert_eq!(w.farewell().unwrap().1, 280);
    (w, r) = restore(&s);
    hand_in(&mut w, &mut r, false);
}

#[test]
#[ignore = "requires installed UAP and isolated gladysraethrys"]
fn installed_m162_prior_contacts_and_fee() {
    let (_, mut w, mut r) = fresh(RAETHRYS);
    beside(&mut w, ARCHIBALD);
    talk(&mut w, &mut r, 1007, &[2]);
    assert!(!offered(&w, 11));
    reply(&mut r, &mut w, 19);
    beside(&mut w, BERNARD);
    talk(&mut w, &mut r, 2600, &[2]);
    assert!(!offered(&w, 19));
    reply(&mut r, &mut w, 24);
    beside(&mut w, GLADYS);
    talk(&mut w, &mut r, 1006, &[161, 11, 21, 39]);
    status(&w, Status::Mentioned);
    talk(&mut w, &mut r, 1006, &[162, 51, 62, 41, 81, 92, 181, 199]);
    status(&w, Status::Accepted);
    beside(&mut w, ARCHIBALD);
    talk(&mut w, &mut r, 1007, &[5, 62, 89]);
    assert!(w.script_state().global_flag(2618));
    ring(&w, &mut r, ARCHIBALD);
    beside(&mut w, GLADYS);
    talk(&mut w, &mut r, 1006, &[166, 291]);
    assert_eq!(w.farewell().unwrap().1, 240);
    beside(&mut w, BERNARD);
    talk(&mut w, &mut r, 2600, &[8, 48, 61, 71, 81, 91, 101, 49]);
    beside(&mut w, GLADYS);
    talk(&mut w, &mut r, 1006, &[167, 301]);
    assert_eq!(w.farewell().unwrap().1, 310);
    talk(&mut w, &mut r, 1006, &[]);
    assert!(!offered(&w, 167) && !offered(&w, 166));
    reply(&mut r, &mut w, 169);
    beside(&mut w, ARCHIBALD);
    // At CH 5 and 8, even two invested ranks cap out just below each gate.
    w.cache
        .inventory
        .character
        .set_skill_investment(11, 2)
        .unwrap();
    w.cache.inventory.character.base[7] = 5;
    assert_eq!(w.character_statistics().skills[11].level, 3);
    talk(&mut w, &mut r, 1007, &[101, 111, 122]);
    assert_eq!(w.farewell().unwrap().1, 130);
    w.cache.inventory.character.base[7] = 8;
    assert_eq!(w.character_statistics().skills[11].level, 7);
    talk(&mut w, &mut r, 1007, &[101, 111, 121, 23, 142, 151]);
    assert!(offered(&w, 43) && !offered(&w, 41));
    reply(&mut r, &mut w, 43);
    reply(&mut r, &mut w, 179);
    ring(&w, &mut r, ARCHIBALD);
    talk(&mut w, &mut r, 1007, &[102]);
    ring(&w, &mut r, "player");
    hand_in(&mut w, &mut r, true);
}

#[test]
#[ignore = "requires installed UAP and isolated gladysraethrys"]
fn installed_m162_bargain() {
    let (mut s, mut w, mut r) = start(RAETHRYS);
    family(&mut w, &mut r);
    // These are character-only derivatives. Keep both actors and the original ring.
    w.cache.inventory.character.base[7] += 1;
    w.cache
        .inventory
        .character
        .set_skill_investment(11, 2)
        .unwrap();
    assert_eq!(w.character_statistics().skills[11].level, 8);
    snapshot(&w, &mut s);
    export(&w, &mut s, "Nominal fee");
    let gold = w.inventory_counters()[0];
    let before = w.character_statistics().base;
    for choice in [51, 52, 53] {
        if choice != 51 {
            (w, r) = restore(&s);
        }
        talk(&mut w, &mut r, 1007, &[101, 111, 121, 21, 33]);
        assert!(offered(&w, 41) && !offered(&w, 43));
        reply(&mut r, &mut w, 41);
        reply(&mut r, &mut w, choice);
        assert_eq!(
            w.inventory_counters()[0],
            gold + if choice == 51 { 50 } else { 0 }
        );
        assert_eq!(
            w.character_statistics().base[19],
            before[19] + if choice == 52 { 50 } else { 0 }
        );
        assert_eq!(w.script_state().global_flag(1001), choice != 53);
        if choice == 53 {
            assert!(
                w.cache
                    .inventory
                    .combat
                    .opposing_player(inventory::parse_id(ARCHIBALD).unwrap())
            );
            status(&w, Status::Accepted);
            break;
        }
        ring(&w, &mut r, "player");
        if choice == 52 {
            (w, r) = arrive(&mut w, &mut s, 5000, HOUSE);
        }
        hand_in(&mut w, &mut r, true);
        assert_eq!(w.character_statistics().base[18], before[18] + 1600);
    }
}

#[test]
#[ignore = "requires installed UAP and isolated gladysraethrys"]
fn installed_m162_early_ring() {
    let (mut s, mut w, mut r) = fresh(RAETHRYS);
    beside(&mut w, ARCHIBALD);
    steal(&mut w, &mut r);
    beside(&mut w, GLADYS);
    talk(&mut w, &mut r, 1006, &[]);
    assert!(!offered(&w, 165));
    for id in [161, 11, 21, 39] {
        reply(&mut r, &mut w, id);
    }
    status(&w, Status::Mentioned);
    snapshot(&w, &mut s);
    let before = w.character_statistics().base;
    let gold = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1006, &[165, 101, 260, 142]);
    status(&w, Status::Botched);
    assert_eq!(w.character_statistics().base[19], before[19] - 50);
    assert_eq!(w.character_statistics().base[18], before[18]);
    assert_eq!(w.inventory_counters()[0], gold);
    let store = save::Store::temporary();
    let mut branch = checkpoint(RAETHRYS);
    save_at(&w, &mut branch, &store, "Demand refused");
    (w, r) = restore(&store.load("auto").unwrap());
    status(&w, Status::Botched);
    ring(&w, &mut r, "player");
    talk(&mut w, &mut r, 1006, &[]);
    assert!(r.present_script_speech(&mut w));
    assert_eq!(w.farewell().unwrap().1, 213);
    (w, r) = restore(&s);
    talk(&mut w, &mut r, 1006, &[165, 101, 260, 141, 111]);
    assert_eq!(w.character_statistics().base[19], before[19] + 70);
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(w.inventory_counters()[0], gold);
    repeat(&mut w, &mut r);
}

#[test]
#[ignore = "requires installed UAP and isolated gladysraethrys"]
fn installed_m162_speech_and_unbound_death() {
    let (_, mut w, mut r) = fresh(RAETHRYS);
    w.cache.inventory.character.base[4] = 4;
    assert_eq!(w.character_statistics().speech_intelligence, 4);
    talk(&mut w, &mut r, 1006, &[]);
    assert!(!offered(&w, 161));
    reply(&mut r, &mut w, 169);
    beside(&mut w, ARCHIBALD);
    talk(&mut w, &mut r, 1007, &[4]);
    assert_eq!(w.farewell().unwrap().1, 90);
    beside(&mut w, BERNARD);
    talk(&mut w, &mut r, 2600, &[7, 18, 29]);
    status(&w, Status::Unknown);
    w.cache.inventory.character.base[4] = 5;
    assert_eq!(w.character_statistics().speech_intelligence, 5);
    beside(&mut w, GLADYS);
    talk(
        &mut w,
        &mut r,
        1006,
        &[161, 11, 21, 32, 62, 41, 81, 92, 181, 199],
    );
    status(&w, Status::Accepted);
    let log = r.quest_catalog.entries(&w.script_state().quests, 4);
    assert!(
        log.iter()
            .any(|e| e.id == 1003 && e.description.unwrap().contains("hair bloom"))
    );
    let id = actors(&w, Event::Dialogue, 1006)[0];
    assert!(!actors(&w, Event::Dying, 2116).contains(&id));
    crash_site::defeat(&mut w, &mut r, id, 8);
    status(&w, Status::Accepted);
}

#[test]
#[ignore = "requires installed UAP and isolated gladysesquire"]
fn installed_m162_bernard_and_missing_gift() {
    let (_, mut w, mut r) = start(ESQUIRE);
    talk(&mut w, &mut r, 1007, &[3, 71, 61, 89]);
    // The alternate greeting for a low reaction doesn't itself give the lead.
    beside(&mut w, BERNARD);
    w.cache
        .inventory
        .character
        .set_skill_investment(2, 3)
        .unwrap();
    assert_eq!(w.character_statistics().skills[2].level, 12);
    talk(&mut w, &mut r, 2600, &[5]);
    assert!(!offered(&w, 19) && !offered(&w, 48));
    reply(&mut r, &mut w, 59);
    w.cache.inventory.character.base[7] += 3;
    assert_eq!(w.character_statistics().attributes[7], 10);
    talk(&mut w, &mut r, 2600, &[3, 41, 19, 61, 71, 81, 91, 109]);
    assert!(w.script_state().global_flag(2619));
    beside(&mut w, ARCHIBALD);
    steal(&mut w, &mut r);
    // There is no ownership condition on the offer. CE skips the missing gift.
    w.invest(Investment::Skill(11), false).unwrap();
    let gold = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1007, &[101, 111, 121, 21, 33, 43, 171]);
    assert!(w.script_state().global_flag(1001));
    let copies = crash_site::items(&mut w, &mut r, ARCHIBALD, 0);
    assert_eq!(copies.iter().filter(|(n, _)| *n == 2801).count(), 1);
    assert_eq!(w.inventory_counters()[0], gold);
    hand_in(&mut w, &mut r, true);
}

#[test]
#[ignore = "requires installed UAP and isolated gladysraethrys"]
fn installed_m162_bernard_retaliation() {
    let (_, mut w, mut r) = start(RAETHRYS);
    talk(&mut w, &mut r, 1007, &[2, 11, 62, 89]);
    let father = actors(&w, Event::Dying, 2708)[0];
    crash_site::defeat(&mut w, &mut r, father, 8);
    assert!(w.script_state().global_flag(2618) && w.script_state().global_flag(2621));
    beside(&mut w, BERNARD);
    talk(&mut w, &mut r, 2600, &[2, 19, 62]);
    assert!(
        w.cache
            .inventory
            .combat
            .opposing_player(inventory::parse_id(BERNARD).unwrap())
    );
    assert!(!w.script_state().global_flag(2619));
    status(&w, Status::Accepted);
}

#[test]
#[ignore = "requires installed UAP and isolated gladysraethrys"]
fn installed_m162_refused_help() {
    let (_, mut w, mut r) = fresh(RAETHRYS);
    talk(&mut w, &mut r, 1006, &[161, 11, 21, 32, 61]);
    assert_eq!(w.farewell().unwrap().1, 210);
    talk(&mut w, &mut r, 1006, &[]);
    assert!(r.present_script_speech(&mut w));
    assert_eq!(w.farewell().unwrap().1, 213);
    status(&w, Status::Mentioned);
    assert!(!w.script_state().global_flag(2620));
}
