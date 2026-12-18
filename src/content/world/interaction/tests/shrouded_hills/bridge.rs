use super::*;
use crate::content::fate::Fate;
use npc::tests::nearest_script_tile;

const TOLL: Tile = (90106, 84189);

fn tollgate() -> (save::State, InteractiveWorld, InventoryReader) {
    let mut s = checkpoint(LUKAN);
    let (mut w, mut r) = restore(&s);
    walk(&mut w, &mut r, TOLL, &mut 0);
    snapshot(&w, &mut s);
    (s, w, r)
}

fn passage(w: &mut InteractiveWorld, r: &mut InventoryReader, id: &str) {
    assert_eq!(carried(w, r, id, 4402).len(), 1);
    assert_ne!(
        w.script_state().quests.status(1032, false),
        Some(Status::Completed)
    );
    assert!(!w.script_state().global_flag(1016));
}

#[test]
#[ignore = "requires installed UAP and isolated payluka"]
fn installed_m161_toll_and_theft() {
    let (s, mut w, mut r) = tollgate();
    let cash = w.inventory_counters()[0];
    let before = w.character_statistics().base;
    let id = talk(&mut w, &mut r, 1041, &[5, 384, 389, 28, 87, 97, 140]);
    passage(&mut w, &mut r, &id);
    assert_eq!(w.inventory_counters()[0] + 1000, cash);
    assert_eq!(w.character_statistics().base[18..21], before[18..21]);
    assert!(!w.script_state().global_flag(1015));
    (w, r) = restore(&s);
    let key = super::super::crash_site::items(&mut w, &mut r, &id, 1)
        .into_iter()
        .find(|(n, _)| *n == 4402)
        .unwrap()
        .1;
    w.cache.inventory.character.base[20] = 1;
    w.set_fate(Fate::PickPocket, true).unwrap();
    r.activate_skill(&mut w, 5).unwrap();
    w.select_party_actor(&id, false);
    assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
    assert!(w.pick_pocket_open(), "{}", w.ability_message());
    assert_eq!(
        r.transfer(&mut w, &key, &id, "player", None).unwrap()["success"],
        true
    );
    w.close_theft_inventory();
    assert_eq!(w.inventory_counters()[0], cash);
    assert_eq!(w.character_statistics().base[20], 0);
    assert!(!w.script_state().global_flag(1015));
    passage(&mut w, &mut r, &id);
}

fn bluff(w: &mut InteractiveWorld, r: &mut InventoryReader) -> String {
    let stats = w.character_statistics();
    assert!(stats.speech_intelligence >= 5 && stats.skills[11].level >= 4);
    assert!(!w.script_state().global_flag(1015));
    let cash = w.inventory_counters()[0];
    let before = w.character_statistics().base;
    let id = talk(
        w,
        r,
        1041,
        &[
            5, 384, 389, 28, 90, 152, 157, 164, 171, 176, 181, 189, 193, 200, 206, 212, 217, 223,
            229,
        ],
    );
    assert!(w.script_state().global_flag(1015));
    assert_eq!(w.inventory_counters()[0], cash + 200);
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(w.character_statistics().base[20], before[20] + 1);
    passage(w, r, &id);
    id
}

#[test]
#[ignore = "requires installed UAP and isolated payluka"]
fn installed_m161_bluff_and_fight() {
    let (mut s, mut w, mut r) = tollgate();
    w.cache.inventory.character.basic_skills[11] = 2;
    export(&w, &mut s, "Bluff Lukan");
    let before = w.character_statistics().base;
    bluff(&mut w, &mut r);
    let crew = actors(&w, Event::Dying, 1043);
    assert_eq!(crew.len(), 3);
    for member in crew {
        r.script_kill(&mut w, member, Duration::from_secs(1))
            .unwrap();
    }
    assert!(w.script_state().global_flag(1016));
    assert_eq!(w.character_statistics().base[20], before[20] + 1);
}

#[test]
#[ignore = "requires installed UAP and isolated M161 - Bluff Lukan"]
fn installed_m161r_lukan_gate() {
    let mut s = checkpoint("000000000000000018f222172eec0e20000d3b6b00000000");
    let (mut w, mut r) = restore(&s);
    let actor = actors(&w, Event::Dialogue, 1041)[0];
    let at = w.cache.npc(w.actor_order(actor).unwrap()).unwrap().1;
    let id = bluff(&mut w, &mut r);
    let reward = w.character_statistics().base[20];
    let leaf = |w: &InteractiveWorld| {
        w.cache
            .ordered
            .iter()
            .find_map(|row| {
                let Action::Door(d) = &w.cache.target(row.key)?.action else {
                    return None;
                };
                (d.use_script == 30019
                    && d.tile.0.abs_diff(TOLL.0) < 20
                    && d.tile.1.abs_diff(TOLL.1) < 20)
                    .then_some(row.key)
            })
            .unwrap()
    };
    let gate = leaf(&w);
    let open = |w: &InteractiveWorld| {
        w.cache
            .door_states
            .is_open(super::super::doors::leaf(w, leaf(w)))
    };
    assert_eq!(w.script_state().standpoints[&id], [Some((90081, 84168)); 2]);
    assert!(!open(&w));
    for tick in 0..50 {
        let now = Duration::from_millis(tick * 200);
        r.tick_heartbeats(&mut w, now, SIZE);
        r.tick_combat(&mut w, now);
    }
    assert!(
        w.actor_order(actor)
            .and_then(|k| w.cache.npc(k))
            .is_none_or(|(_, tile)| tile != at),
        "{}",
        w.combat_report()["history"]
    );
    use_scenery(&mut w, &mut r, gate);
    assert!(open(&w), "{:?}", w.notice);
    snapshot(&w, &mut s);
    (w, r) = restore(&s);
    assert!(open(&w));
    assert!(w.script_state().global_flag(1015));
    assert_eq!(w.character_statistics().base[20], reward);
    passage(&mut w, &mut r, &id);
}

#[test]
#[ignore = "requires installed UAP and isolated payluka"]
fn installed_m161_materials() {
    let (mut s, mut w, mut r) = tollgate();
    talk(&mut w, &mut r, 1041, &[5, 384, 389, 28, 89, 108, 113, 120]);
    assert_eq!(
        w.script_state().quests.status(1033, false),
        Some(Status::Accepted)
    );
    (w, r) = arrive(&mut w, &mut s, 5000, (90194, 84246));
    let keys: Vec<_> = w
        .cache
        .ordered
        .iter()
        .filter(|row| {
            w.cache
                .structure(row.key)
                .is_some_and(|o| o.fields.scripts.is_some_and(|s| s[1].0 == 1106))
        })
        .map(|r| r.key)
        .collect();
    assert_eq!(keys.len(), 3);
    for (i, key) in keys.into_iter().enumerate() {
        if i == 2 {
            export(&w, &mut s, "Last materials");
        }
        let piece = w.cache.structure(key).unwrap();
        let damage = piece.maximum() + piece.reduction();
        r.damage_structure(&mut w, key, damage, Actor::Player)
            .unwrap();
        assert_eq!(
            w.script_state().global_flag(1014),
            i == 2,
            "{}",
            w.heartbeat_report()
        );
    }
    assert!(
        w.ability_message()
            .contains("destroyed all the bridge materials")
    );
    (w, r) = arrive(&mut w, &mut s, 5000, TOLL);
    export(&w, &mut s, "Report sabotage");
    let before = w.character_statistics().base;
    let id = talk(&mut w, &mut r, 1041, &[3, 31, 303, 308, 312, 316, 319, 322]);
    passage(&mut w, &mut r, &id);
    assert_eq!(
        w.script_state().quests.status(1033, false),
        Some(Status::Completed)
    );
    assert!(w.script_state().rumors.contains_key(&2185));
    assert_eq!(w.character_statistics().base[18], before[18] + 1000);
    assert_eq!(w.character_statistics().base[19], before[19] - 100);
}

const WILLIAM: &str = "2:a07c55ab8f15d4118f1d00e02920220c";
const AMBUSH: &str = "2:91280550b68d53458801f8b18dd8965d";

fn pulse(w: &mut InteractiveWorld, r: &mut InventoryReader, script: i32) {
    for step in 0..=12 {
        r.tick_heartbeats(w, Duration::from_secs(step), SIZE);
        r.present_script_speech(w);
        if w.conversation().is_some() {
            break;
        }
    }
    let d = w
        .conversation()
        .unwrap_or_else(|| panic!("D{script} {}", w.heartbeat_report()));
    assert_eq!((d.script_id(), d.turn.line), (script, 1));
}

#[test]
#[ignore = "requires installed UAP and isolated esquireb4bank"]
fn installed_m161_william_approach() {
    let mut s = checkpoint(ESQUIRE);
    let (mut w, _) = restore(&s);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, (90221, 84164));
    let ring = carried(&mut w, &mut r, WILLIAM, 2804);
    assert_eq!(ring.len(), 1);
    export(&w, &mut s, "William");
    pulse(&mut w, &mut r, 1329);
    for line in [2, 14, 18, 40, 50, 62, 77, 83] {
        reply(&mut r, &mut w, line);
    }
    assert!(w.script_state().global_flag(2132) && w.script_state().global_flag(2312));
    assert!(!w.script_state().global_flag(2311));
    assert_eq!(carried(&mut w, &mut r, WILLIAM, 2804), ring);
    ambush(w, s, 6, 54);
}

#[test]
#[ignore = "requires installed UAP and isolated raethrysbank"]
fn installed_m161_william_sale() {
    let mut s = checkpoint(RAETHRYS);
    let (mut w, _) = restore(&s);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, (90220, 84164));
    let ring = carried(&mut w, &mut r, WILLIAM, 2804);
    assert_eq!(ring.len(), 1);
    let cash = w.inventory_counters()[0];
    talk(
        &mut w,
        &mut r,
        1329,
        &[2, 14, 18, 40, 50, 62, 76, 89, 124, 136],
    );
    assert_eq!(w.inventory_counters()[0], cash + 50);
    assert!(w.script_state().global_flag(2311) && w.script_state().global_flag(2312));
    assert!(carried(&mut w, &mut r, WILLIAM, 2804).is_empty());
    assert!(
        super::super::crash_site::items(&mut w, &mut r, WILLIAM, 1)
            .contains(&(2804, ring[0].clone()))
    );
    ambush(w, s, 5, 44);
}

fn ambush(mut w: InteractiveWorld, mut s: save::State, first: i32, last: i32) {
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, (90069, 84187));
    assert!(!w.script_state().global_flag(2315));
    let tile = nearest_script_tile(&w, 1707, (90069, 84187));
    assert_eq!(tile.0, 90082);
    w.cache.enter_script_tile(tile, Actor::Player);
    r.tick_tile_scripts(&mut w);
    assert!(
        w.script_state().global_flag(2315),
        "{}",
        w.heartbeat_report()
    );
    assert_eq!(w.script_state().pending_newspapers, [1190, 1230, 1070]);
    if first == 6 {
        export(&w, &mut s, "Bridge ambush");
    }
    pulse(&mut w, &mut r, 1704);
    for line in [first, last] {
        reply(&mut r, &mut w, line);
    }
    assert!(w.script_state().global_flag(1045));
    for second in 13..=15 {
        r.tick_combat(&mut w, Duration::from_secs(second));
    }
    assert!(w.combat_blocks_travel(), "{}", w.combat_report());
    let id = inventory::parse_id(AMBUSH).unwrap();
    r.script_kill(&mut w, id, Duration::from_secs(16)).unwrap();
    assert!(w.script_state().global_flag(2711));
    let loot = super::super::crash_site::items(&mut w, &mut r, AMBUSH, 1);
    let note = "2:b1a4922c277e9941900f4ada5a21e869";
    assert!(loot.contains(&(5200, note.to_owned())), "{loot:?}");
    assert!(loot.iter().any(|(n, _)| *n == 2807));
    w.cache.effect_time = Duration::from_secs(22);
    w.cache.player.as_mut().unwrap().relocate((90067, 84187));
    r.transfer(&mut w, note, AMBUSH, "player", None).unwrap();
    r.use_backpack_item(&mut w, note, true).unwrap();
    let request = w.script_state().written.unwrap();
    let doc = r.written_document(request).unwrap();
    assert_eq!(request.start, 1150);
    assert!(doc.body[0].text.contains("IFS Zephyr"));
    w.close_written();
    snapshot(&w, &mut s);
    (w, r) = restore(&s);
    r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
    assert!(w.script_state().global_flag(2711));
    assert!(w.conversation().is_none());
}
