use super::*;
use crate::content::world::destruction::ObjectId;

const JONGLE: Tile = (90271, 84173);
const TEMPLE: Tile = (74, 83);
const OWENS: Tile = (90229, 84175);
const RISTEZZE: &str = "2:ded3224facf0d31194190048543afaa6";

#[test]
#[ignore = "requires installed UAP and isolated raethrysbank"]
fn installed_m161_doc_betrayal() {
    let mut s = checkpoint(RAETHRYS);
    let (mut w, _) = restore(&s);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, (90209, 84148));
    assert_eq!(
        w.script_state().quests.status(1059, false),
        Some(Status::Accepted)
    );
    let before = w.character_statistics().base[19];
    let doc = talk(&mut w, &mut r, 1280, &[2, 55, 381, 64, 75]);
    assert_eq!(w.character_statistics().base[19], before + 15);
    assert_eq!(
        w.script_state().quests.status(1059, false),
        Some(Status::Botched)
    );
    assert!(w.script_state().global_flag(2105));
    for line in [141, 92, 103, 113] {
        reply(&mut r, &mut w, line);
    }
    (w, r) = arrive(&mut w, &mut s, 5000, (90240, 84184));
    for second in 1..=100 {
        r.tick_combat(&mut w, Duration::from_secs(second));
        r.tick_tile_scripts(&mut w);
        if w.script_state().global_flag(2288) && !w.script_state().walk_targets.contains_key(&doc) {
            break;
        }
    }
    talk(&mut w, &mut r, 1280, &[153, 266]);
    assert_eq!(
        w.script_state().quests.status(1060, false),
        Some(Status::Accepted)
    );
    export(&w, &mut s, "Protect Doc");
    r.script_kill(
        &mut w,
        inventory::parse_id(&doc).unwrap(),
        Duration::from_secs(101),
    )
    .unwrap();
    assert!(w.script_state().global_flag(2640));
    assert_eq!(
        w.script_state().quests.status(1060, false),
        Some(Status::Botched)
    );
    assert!(!w.script_state().has_reputation(1049));
}

#[test]
#[ignore = "requires installed UAP and isolated M148 Pay Jacob"]
fn installed_m161_jacob_low_intelligence() {
    let s = checkpoint("000000000000000018f16929df6894b20008ab1a00000009");
    let (mut w, mut r) = restore(&s);
    w.cache.inventory.character.base[4] = 3;
    let gold = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1278, &[15, 110]);
    // D1278.15 lacks the ordinary response's $$-250 effect.
    assert_eq!(w.inventory_counters()[0], gold);
    assert_eq!(
        w.script_state().quests.status(1059, false),
        Some(Status::Completed)
    );
    assert!(!w.script_state().has_reputation(1050));
}

fn greeting(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    script: i32,
    good: &[i32],
    poor: &[i32],
) -> String {
    let id = talk(w, r, script, &[]);
    let lines = if w.conversation().unwrap().reaction().unwrap() >= 41 {
        good
    } else {
        poor
    };
    for &line in lines {
        reply(r, w, line);
    }
    id
}

#[test]
#[ignore = "requires installed UAP and isolated esquireb4bank"]
fn installed_m161_appraisal() {
    let mut s = checkpoint(ESQUIRE);
    let (mut w, _) = restore(&s);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, (90226, 84154));
    let ring = carried(&mut w, &mut r, RISTEZZE, 2804);
    assert_eq!(ring.len(), 1);
    let cash = w.inventory_counters()[0];
    greeting(&mut w, &mut r, 1040, &[2, 17], &[4, 468, 477, 482, 17]);
    for line in [32, 103, 110, 120, 126, 131, 137] {
        reply(&mut r, &mut w, line);
    }
    assert_eq!(w.inventory_counters()[0], cash + 50);
    assert_eq!(carried(&mut w, &mut r, RISTEZZE, 2804), ring);
    talk(&mut w, &mut r, 1040, &[3, 32, 106, 165, 191]);
    assert_eq!(w.inventory_counters()[0], cash + 200);
    assert!(carried(&mut w, &mut r, RISTEZZE, 2804).is_empty());
    assert_eq!(
        w.inspect_item_owner(r.resources(), &ring[0]).unwrap()["current"]["id"],
        RISTEZZE
    );
    assert_ne!(
        w.script_state().quests.status(1037, false),
        Some(Status::Completed)
    );
}

#[test]
#[ignore = "requires installed UAP and isolated riztezze test 02"]
fn installed_m161_ristezze() {
    let s = checkpoint("000000000000000018f1d301b9ff7f00000b5fe300000007");
    for (given, kept, choice, end) in [(5606, 5607, 376, 368), (5607, 5606, 375, 371)] {
        let (mut w, mut r) = restore(&s);
        assert_eq!(carried(&mut w, &mut r, RISTEZZE, 5606), [BOOT]);
        let keep = carried(&mut w, &mut r, RISTEZZE, kept);
        let payment = carried(&mut w, &mut r, RISTEZZE, given);
        let ring = carried(&mut w, &mut r, RISTEZZE, 2804);
        assert_eq!((keep.len(), payment.len()), (1, 1));
        let xp = w.character_statistics().base[18];
        greeting(&mut w, &mut r, 1040, &[3], &[5, 468, 477, 483]);
        for line in [39, choice, end] {
            reply(&mut r, &mut w, line);
        }
        assert_eq!(carried(&mut w, &mut r, RISTEZZE, kept), keep);
        assert!(carried(&mut w, &mut r, RISTEZZE, given).is_empty());
        assert_eq!(carried(&mut w, &mut r, RISTEZZE, 2804), ring);
        let dest = w.inspect_item_owner(r.resources(), &payment[0]).unwrap();
        assert_eq!(dest["current"]["kind"], "container", "{dest}");
        assert_eq!(w.character_statistics().base[18], xp + 1200);
        assert!(w.script_state().marked_areas.contains(&21));
        assert_eq!(
            w.script_state().quests.status(1037, false),
            Some(Status::Completed)
        );
        assert_eq!(
            w.script_state().quests.status(1011, false),
            Some(Status::Accepted)
        );
    }
}

#[test]
#[ignore = "requires installed UAP and M161 Mine after 2635"]
fn installed_m161_lloyd_low_intelligence() {
    let mut s = checkpoint("000000000000000018f222064e7a30bc000d38fd00000006");
    let (mut w, mut r) = restore(&s);
    r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
    let objects = serde_json::to_value(w.save_objects()).unwrap();
    let ore = objects["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["prototype"] == 15105)
        .unwrap();
    let id = serde_json::from_value::<OriginalId>(ore["id"].clone())
        .unwrap()
        .key();
    let ground = w.inspect_item_owner(r.resources(), &id).unwrap();
    let tile: Tile = serde_json::from_value(ground["current"]["tile"].clone()).unwrap();
    w.cache.player.as_mut().unwrap().relocate(tile);
    gifts::make_space(&mut w, &mut r);
    r.pickup(&mut w, &id).unwrap();
    (w, r) = arrive(&mut w, &mut s, 5000, (90242, 84156));
    let npc = actors(&w, Event::Dialogue, 1140)[0].key();
    assert!(carried(&mut w, &mut r, &npc, 5622).contains(&id));
    w.cache.inventory.character.base[4] -= w.character_statistics().attributes[4] - 4;
    assert!(w.character_statistics().speech_intelligence <= 4);
    let xp = w.character_statistics().base[18];
    talk(&mut w, &mut r, 1140, &[13, 46, 128, 91, 98]);
    assert_eq!(
        w.script_state().quests.status(1036, false),
        Some(Status::Completed)
    );
    assert_eq!(w.character_statistics().base[18], xp + 800);
    assert_eq!(
        w.inspect_item_owner(r.resources(), &id).unwrap()["current"]["id"],
        npc
    );
    let due = w.script_state().game_second + 150 * 8;
    snapshot(&w, &mut s);
    (w, r) = restore(&s);
    r.tick_script_calls(&mut w, due - 1);
    assert!(!w.script_state().global_flag(2069));
    r.tick_script_calls(&mut w, due);
    assert!(w.script_state().global_flag(2069));
    talk(&mut w, &mut r, 1140, &[15, 103]);
    r.talk_to_actor(&mut w, &npc).unwrap();
    assert!(
        w.conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .all(|a| a.id != Some(15) || !a.available)
    );
}

#[test]
#[ignore = "requires installed UAP and isolated esquireb4bank"]
fn installed_m161_sogg() {
    let mut s = checkpoint(ESQUIRE);
    let (mut w, _) = restore(&s);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, (90239, 84191));
    let count = w.script_state().follower_count();
    w.cache.inventory.character.base[7] += 1;
    assert_eq!(w.character_statistics().attributes[7], 8);
    let id = greeting(&mut w, &mut r, 1644, &[2, 29], &[4, 12, 24, 29]);
    for line in [43, 62, 78] {
        reply(&mut r, &mut w, line);
    }
    assert!(!w.script_state().following(&id));
    w.cache.inventory.character.base[7] += 1;
    assert_eq!(w.character_statistics().attributes[7], 9);
    export(&w, &mut s, "Sogg");
    talk(&mut w, &mut r, 1644, &[3, 44, 74]);
    assert!(w.script_state().following(&id));
    assert_eq!(w.script_state().follower_count(), count + 1);
    snapshot(&w, &mut s);
    (w, r) = restore(&s);
    assert!(w.script_state().following(&id));
    talk(&mut w, &mut r, 1644, &[82, 199, 215]);
    assert!(!w.script_state().following(&id));
    talk(&mut w, &mut r, 1644, &[218, 226]);
    assert!(w.script_state().following(&id));
}

pub(super) fn engine(w: &InteractiveWorld, n: usize) -> WorldOrder {
    w.cache
        .ordered
        .iter()
        .find(|row| {
            w.cache
                .structure(row.key)
                .is_some_and(|o| o.id == ObjectId::Record((67108865, n)))
        })
        .unwrap()
        .key
}

#[test]
#[ignore = "requires installed UAP and M161 Control box"]
fn installed_m161_witness() {
    for dies in [false, true] {
        let mut s = checkpoint("000000000000000018f222297bc73f27000d3b6b00000003");
        let (mut w, mut r) = restore(&s);
        let control = engine(&w, 89);
        r.damage_structure(&mut w, control, 200, Actor::Player)
            .unwrap();
        let hervor = actors(&w, Event::Dying, 2604)[0];
        assert!(w.cache.inventory.combat.opposing_player(hervor));
        assert!(w.script_state().global_flag(1017));
        let tile = npc::tests::nearest_script_tile(&w, 2606, TEMPLE);
        w.cache.enter_script_tile(tile, Actor::Player);
        r.tick_tile_scripts(&mut w);
        let due = w.script_state().game_second + 180 * 8;
        assert_eq!(
            w.script_state().next_call(),
            Some(due),
            "{}",
            w.heartbeat_report()
        );
        if dies {
            r.script_kill(&mut w, hervor, Duration::from_secs(1))
                .unwrap();
            assert!(w.script_state().global_flag(2572));
        }
        (w, r) = arrive(&mut w, &mut s, 5000, OWENS);
        r.tick_script_calls(&mut w, due - 1);
        assert!(!w.script_state().global_flag(2573));
        r.tick_script_calls(&mut w, due);
        assert_eq!(w.script_state().global_flag(2573), !dies);
        let alignment = w.character_statistics().base[19];
        talk(&mut w, &mut r, 1039, &[]);
        assert_eq!(
            w.conversation().unwrap().turn.line,
            if dies { 1 } else { 515 }
        );
        assert_eq!(
            w.character_statistics().base[19],
            alignment - if dies { 0 } else { 10 }
        );
    }
}

#[test]
#[ignore = "requires installed UAP and Doc Roberts"]
fn installed_m161_doc_night() {
    let (mut w, mut r) = npc::tests::campaign_at((90209, 84148), None);
    w.set_game_hour(23);
    let doc = talk(&mut w, &mut r, 1280, &[2, 53, 58, 64, 79, 91, 98]);
    assert_eq!(w.conversation().unwrap().turn.line, 285);
    reply(&mut r, &mut w, 286);
    assert_eq!(w.script_state().standpoints[&doc][0], Some((90218, 84155)));
    assert!(!w.script_state().following(&doc));
    assert_eq!(
        w.script_state().quests.status(1060, false),
        Some(Status::Mentioned)
    );
}

#[test]
#[ignore = "requires installed UAP and isolated payluka"]
fn installed_m161_engine() {
    let mut s = checkpoint(LUKAN);
    let (mut w, _) = restore(&s);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, JONGLE);
    let jongle = greeting(&mut w, &mut r, 1128, &[2], &[4, 14]);
    for line in [27, 37, 48, 76, 81, 86, 93, 101, 105, 109] {
        reply(&mut r, &mut w, line);
    }
    assert_eq!(
        w.script_state().quests.status(1034, false),
        Some(Status::Accepted)
    );
    (w, r) = arrive(&mut w, &mut s, 5017, TEMPLE);
    export(&w, &mut s, "Control box");
    let control = engine(&w, 89);
    r.damage_structure(&mut w, control, 200, Actor::Player)
        .unwrap();
    assert!(w.script_state().global_flag(1017));
    assert!(!w.script_state().global_flag(2573));
    (w, r) = arrive(&mut w, &mut s, 5000, JONGLE);
    let before = w.character_statistics().base;
    talk(&mut w, &mut r, 1128, &[6, 52, 122, 126, 129, 133, 137]);
    assert_eq!(
        w.script_state().quests.status(1034, false),
        Some(Status::Completed)
    );
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(w.character_statistics().base[19], before[19] - 50);
    assert_eq!(
        w.script_state().quests.status(1058, false),
        Some(Status::Accepted)
    );
    assert!(w.script_state().marked_areas.contains(&5));
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "Jongle");
    (w, r) = arrive(&mut w, &mut s, 5000, (79137, 105588));
    export(&w, &mut s, "Dolan");
    let dolan = talk(&mut w, &mut r, 2111, &[24, 87]);
    let packet = carried(&mut w, &mut r, &dolan, 5623);
    assert_eq!(packet.len(), 1);
    (w, r) = arrive(&mut w, &mut s, 5000, JONGLE);
    let cash = w.inventory_counters()[0];
    let xp = w.character_statistics().base[18];
    talk(&mut w, &mut r, 1128, &[6, 56, 141]);
    assert_eq!(
        w.script_state().quests.status(1058, false),
        Some(Status::Completed)
    );
    assert_eq!(w.inventory_counters()[0], cash + 70);
    assert_eq!(w.character_statistics().base[18], xp + 800);
    assert!(carried(&mut w, &mut r, &jongle, 5623).is_empty());
    s = store.load("auto").unwrap();
    (w, _) = restore(&s);
    (w, r) = arrive(&mut w, &mut s, 5000, OWENS);
    export(&w, &mut s, "Repair first");
    let cash = w.inventory_counters()[0];
    let before = w.character_statistics().base;
    repair(&mut w, &mut r);
    assert_eq!(w.inventory_counters()[0], cash + 100);
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(w.character_statistics().base[19], before[19] + 50);
}

fn repair(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let sheriff = talk(w, r, 1039, &[8, 399, 408, 413, 30, 247, 266, 292]);
    assert!(carried(w, r, &sheriff, 5605).is_empty());
    assert_eq!(
        w.script_state().quests.status(1035, false),
        Some(Status::Completed)
    );
}

#[test]
#[ignore = "requires installed UAP and M161 Repair first"]
fn installed_m161_repair_first() {
    let mut s = checkpoint("000000000000000018f22239ba29bfa4000d3b6b00000006");
    let (mut w, mut r) = restore(&s);
    repair(&mut w, &mut r);
    (w, r) = arrive(&mut w, &mut s, 5000, JONGLE);
    talk(&mut w, &mut r, 1128, &[171]);
    assert_eq!(
        w.script_state().quests.status(1058, false),
        Some(Status::Botched)
    );
    (w, _) = arrive(&mut w, &mut s, 5017, TEMPLE);
    snapshot(&w, &mut s);
    (w, _) = restore(&s);
    assert!(
        w.cache
            .structure(engine(&w, 88))
            .unwrap()
            .state(&w.cache.door_states)
            .busted
    );
    assert_eq!(
        w.script_state().quests.status(1035, false),
        Some(Status::Completed)
    );
}
