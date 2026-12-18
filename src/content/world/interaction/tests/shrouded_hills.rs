use super::*;
use crate::content::{quest::Status, travel::Clock};
use npc::tests::{actors, reply};

const MINE: &str = "000000000000000018f1d25d8ea70edf000b5fe300000001";
const BESSIE: &str = "2:0229604619878346b3a5d48026faaa63";
const CAN: &str = "2:abea7cf7c937d4118f1d00e02920220c";
const BOOT: &str = "2:b1014c5fcefad3118f1d00e02920220c";
const PERCIVAL: Tile = (90335, 84125);
const SARAH: Tile = (79111, 105603);
const STANTON: Tile = (62050, 65729);
const SALE: &str = "000000000000000018f2213d42696120000d2cfc00000002";
const SIZE: (u32, u32) = (1280, 720);
const ESQUIRE: &str = "000000000000000018f1673f588eafd10008896500000004";
const RAETHRYS: &str = "000000000000000018f1661f429d74130008896500000000";
const LUKAN: &str = "000000000000000018f1d367528f57c2000b5fe30000000a";
const VIRGIL: &str = "2:a09dcd637a15d4118f1d00e02920220c";
const NOTE: &str = "2:2d3ea5c66c5c964eb49a39e86585da11";
mod bridge;
mod followup;
mod town;

pub(super) fn checkpoint(slot: &str) -> save::State {
    save::Store::user().unwrap().load(slot).unwrap()
}

fn export(w: &InteractiveWorld, s: &mut save::State, label: &str) {
    if std::env::var("ARCANUM_M161_EXPORT").as_deref() == Ok("1") {
        snapshot(w, s);
        s.camera_offset = None;
        pit::write_playtest(s, &format!("M161 - {label}"), None);
    }
}

pub(super) fn restore(s: &save::State) -> (InteractiveWorld, InventoryReader) {
    let (mut w, mut r) = tulla::restore(s);
    w.learn_areas(&s.discovered);
    let clock = Clock::from_save(s.clock);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    w.update_ability_time(clock.game_second(Duration::ZERO));
    r.tick_script_calls(&mut w, clock.game_second(Duration::ZERO));
    (w, r)
}

pub(super) fn arrive(
    w: &mut InteractiveWorld,
    s: &mut save::State,
    map: i32,
    tile: Tile,
) -> (InteractiveWorld, InventoryReader) {
    let mut clock = Clock::from_save(s.clock);
    pit::arrive(
        w,
        s,
        &mut clock,
        Destination {
            map: Some(map),
            tile,
        },
    )
}

pub(super) fn talk(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    script: i32,
    lines: &[i32],
) -> String {
    let id = actors(w, Event::Dialogue, script)[0].key();
    r.talk_to_actor(w, &id).unwrap();
    for &line in lines {
        assert!(
            w.conversation().is_some(),
            "D{script} before reply {line}: {}",
            w.dialogue_diagnostic()
        );
        reply(r, w, line);
    }
    id
}

fn carried(w: &mut InteractiveWorld, r: &mut InventoryReader, npc: &str, name: u32) -> Vec<String> {
    w.dialogue_inventory(r.resources(), npc, None)
        .unwrap()
        .items
        .into_iter()
        .filter_map(|(side, n, id)| (side == 0 && n == name).then_some(id))
        .collect()
}

#[test]
#[ignore = "requires installed UAP and isolated esquireb4bank"]
fn installed_m161_inn_entry() {
    let mut s = checkpoint(ESQUIRE);
    let (mut w, _) = restore(&s);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, (90236, 84209));
    assert!(w.script_state().following(VIRGIL));
    assert!(!(2301..=2303).any(|flag| w.script_state().global_flag(flag)));
    export(&w, &mut s, "Inn room");
    w.walk_to_tile((90228, 84211), false).unwrap();
    for step in 0..180 {
        let now = Duration::from_millis(step * 100);
        w.advance_effects(now);
        r.tick_tile_scripts(&mut w);
        r.present_script_speech(&mut w);
        if w.script_state().global_flag(2303) {
            break;
        }
        r.tick_combat(&mut w, now);
        w.advance_player(now, None);
    }
    let key = w.active_npc(VIRGIL).unwrap();
    let (_, tile) = w.cache.npc(key).unwrap();
    assert!(
        w.script_state().global_flag(2303),
        "{tile:?} {}",
        w.heartbeat_report()
    );
    assert_eq!(tile.0, 90233);
    assert!((84207..=84211).contains(&tile.1));
    let (owner, line, text) = w.farewell().unwrap();
    assert_eq!((owner, line), (VIRGIL, 24));
    assert!(text.starts_with("Good god!  What's happened here?"));
    assert!(w.take_sounds().any(
        |e| matches!(e,SoundEvent::Dialogue(Some(path)) if path=="sound/speech/01687/v7_m.mp3")
    ));
    snapshot(&w, &mut s);
    (w, r) = restore(&s);
    w.cache.enter_script_tile(
        tile,
        Actor::Npc(inventory::parse_id(VIRGIL).unwrap(), Some(6409)),
    );
    r.tick_tile_scripts(&mut w);
    r.present_script_speech(&mut w);
    assert!(matches!(w.farewell(), Some((VIRGIL, 25, _))));
}

fn read_note(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    r.use_backpack_item(w, NOTE, true).unwrap();
    let request = w.script_state().written.unwrap();
    assert_eq!(request.start, 1080);
    let doc = r.written_document(request).unwrap();
    assert!(doc.body[0].text.trim_end().ends_with("Joachim"));
    assert!(w.script_state().global_flag(1100));
    assert!(w.script_state().rumors.contains_key(&2146));
    w.close_written();
}

#[test]
#[ignore = "requires installed UAP and both historical inn saves"]
fn installed_m161_note() {
    for slot in [
        "000000000000000018f1cdf8e1458cbf000b220d00000000",
        "000000000000000018f1ce0b24ba7175000b220d00000001",
    ] {
        let mut s = checkpoint(slot);
        let (mut w, mut r) = restore(&s);
        assert!(w.script_state().global_flag(2302) && w.script_state().global_flag(2303));
        assert!(!w.script_state().global_flag(2301));
        let due = w.script_state().game_second + 160;
        read_note(&mut w, &mut r);
        assert_eq!(w.script_state().next_call(), Some(due));
        if slot.ends_with('1') {
            export(&w, &mut s, "Virgil pending");
            read_note(&mut w, &mut r);
        }
        let store = save::Store::temporary();
        save_at(&w, &mut s, &store, "Read");
        (w, r) = restore(&store.load("auto").unwrap());
        r.tick_script_calls(&mut w, due - 1);
        assert!(!r.present_script_speech(&mut w));
        r.tick_script_calls(&mut w, due);
        assert!(r.present_script_speech(&mut w));
        let d = w.conversation().unwrap();
        assert_eq!((d.script_id(), d.turn.line), (1687, 1));
        assert!(d.turn.text.starts_with("Sorry to interrupt"));
        assert!(w.script_state().global_flag(2301));
        for id in [4, 15, 19] {
            reply(&mut r, &mut w, id);
        }
        r.tick_script_calls(&mut w, due + 60);
        assert!(
            !r.present_script_speech(&mut w),
            "{}",
            w.dialogue_diagnostic()
        );
        read_note(&mut w, &mut r);
        assert!(w.script_state().next_call().is_none());
    }
}

#[test]
#[ignore = "requires installed UAP"]
fn installed_m161_solo_note_before_crossing() {
    let (mut w, mut r) = placed_scene(5000, (90228, 84211));
    assert!(!w.script_state().following(VIRGIL));
    r.pickup(&mut w, NOTE).unwrap();
    assert!(w.script_state().global_flag(2302));
    read_note(&mut w, &mut r);
    assert!(w.script_state().next_call().is_none());
    assert!(!w.script_state().global_flag(2301) && !w.script_state().global_flag(2303));
}

#[test]
#[ignore = "requires installed UAP and M161 Stanton"]
fn installed_m161_stanton_prices() {
    for (haggle, choice, cost) in [(1, 192, 250), (2, 193, 200), (0, 92, 0)] {
        let s = checkpoint(SALE);
        let (mut w, mut r) = restore(&s);
        r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
        assert!(
            !actors(&w, Event::Dialogue, 2639).is_empty(),
            "{}",
            w.heartbeat_report()
        );
        w.cache.inventory.character.basic_skills[9] = haggle;
        if haggle == 2 {
            w.cache.inventory.character.base[6] = 9;
        }
        w.cache.inventory.character.basic_skills[11] = 1;
        let cash = w.inventory_counters()[0];
        let lines = if cost == 0 {
            &[4, 251, 21, 32, 61, 71, 82, 92, 101][..]
        } else {
            &[4, 251, 21, 31, 41, 52, choice, 201][..]
        };
        let actor = talk(&mut w, &mut r, 2639, lines);
        assert_eq!(w.inventory_counters()[0] + cost, cash);
        assert_eq!(carried(&mut w, &mut r, &actor, 6698).len(), 1);
        assert!(w.script_state().global_flag(2587));
    }
}

#[test]
#[ignore = "requires installed UAP and isolated ptone"]
fn installed_m161_percival_offer() {
    let s = checkpoint("000000000000000018f1d24ac7f66d0d000b5fe300000000");
    let (mut w, mut r) = restore(&s);
    assert!(!w.script_state().global_flag(2577));
    w.cache.player.as_mut().unwrap().relocate(PERCIVAL);
    talk(&mut w, &mut r, 2636, &[]);
    if w.conversation().unwrap().reaction().unwrap() <= 40 {
        reply(&mut r, &mut w, 4);
        reply(&mut r, &mut w, 271);
    } else {
        reply(&mut r, &mut w, 2);
    }
    for line in [22, 51, 61] {
        reply(&mut r, &mut w, line);
    }
    assert_eq!(
        w.script_state().quests.status(1152, false),
        Some(Status::Accepted)
    );
    assert!(!w.script_state().global_flag(2577));
}

#[test]
#[ignore = "requires installed UAP and isolated nosarahtooneghost"]
fn installed_m161_bessie() {
    let mut s = checkpoint(MINE);
    let (mut w, mut r) = restore(&s);
    assert_eq!(
        w.script_state().quests.status(1152, false),
        Some(Status::Accepted)
    );
    assert!(!w.script_state().global_flag(2577));
    let n = w
        .cache
        .active
        .iter()
        .flat_map(|sector| &w.cache.entries[sector].0.mobiles)
        .find(|n| n.id.key() == BESSIE)
        .unwrap();
    let f = mobile::population::Effective::new(&n.instance(), n.prototype.as_deref()).appearance;
    assert_eq!(
        (n.tile, n.prototype_id, f.structure.name),
        (Some((120, 87)), 17087, Some(6400))
    );
    assert_eq!(
        w.script_state()
            .actor_object_flags(BESSIE, f.flags.unwrap()),
        0x00404030
    );
    assert_eq!(f.dialog_script, Some(2638));
    assert_eq!(n.current_art.value(), Some(0xd1102020));
    assert_eq!(f.heartbeat.unwrap()[1].0, 2637);
    let key = w.active_npc(BESSIE).unwrap();
    check_pickable_frame(&w, key, "art/unique_npc/hmfc2/hmfc2xaa.art");
    let index = w.cache.raster_index(key).unwrap();
    let camera = w.region.camera(w.reference).unwrap();
    let draw = w
        .cache
        .visible_raster(
            index,
            Viewport::new(camera.position(), (1280, 720)),
            Duration::ZERO,
        )
        .unwrap();
    assert!(matches!(
        draw.modulation,
        Modulation::Fade {
            corners: [95, 95, 95, 95],
            ..
        }
    ));
    w.cache.hover = Some(key);
    let hover = r.examined_npc(&mut w).unwrap();
    assert!(!hover.dead);
    for _ in 0..2 {
        pillar::approach(&mut w, &mut r, key);
        r.present_script_speech(&mut w);
        assert!(w.script_state().global_flag(2577));
        assert!(w.farewell().is_some_and(
            |(owner, _, text)| owner == BESSIE && text.contains("Sarah, my dear Sarah")
        ));
    }
    walk(&mut w, &mut r, (116, 85), &mut 0);
    // The historical pack lacks space for the boot. Leave bulky items
    // on the mine floor, making room for the eventual deed and sword too.
    for _ in 0..3 {
        gifts::make_space(&mut w, &mut r);
    }
    r.transfer(&mut w, BOOT, CAN, "player", None).unwrap();
    assert_eq!(carried(&mut w, &mut r, BESSIE, 5606), [BOOT]);
    assert!(r.transfer(&mut w, BOOT, CAN, "player", None).is_err());
    (w, r) = arrive(&mut w, &mut s, 5000, PERCIVAL);
    export(&w, &mut s, "Tell Percival");
    let pc = talk(&mut w, &mut r, 2636, &[7, 81, 93]);
    assert!(w.script_state().global_flag(2578));
    assert!(w.script_state().rumors.contains_key(&2210));
    assert_eq!(carried(&mut w, &mut r, &pc, 5606), [BOOT]);
    let line = if w.script_state().marked_areas.contains(&5) || s.discovered.contains(&5) {
        149
    } else {
        141
    };
    reply(&mut r, &mut w, line);
    if line == 141 {
        for i in [121, 131] {
            reply(&mut r, &mut w, i);
        }
    }
    (w, r) = arrive(&mut w, &mut s, 5000, SARAH);
    export(&w, &mut s, "Hear Sarah");
    talk(
        &mut w,
        &mut r,
        2635,
        &[2, 21, 31, 41, 52, 71, 81, 91, 101, 111, 124, 131, 141, 169],
    );
    assert!(w.script_state().global_flag(2584));
    assert_eq!(
        w.script_state().quests.status(1163, false),
        Some(Status::Accepted)
    );
    assert!(w.script_state().rumors.contains_key(&2207));
    (w, r) = arrive(&mut w, &mut s, 5000, STANTON);
    export(&w, &mut s, "Stanton");
    r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
    assert_eq!(
        actors(&w, Event::Dialogue, 2639).len(),
        1,
        "{}",
        w.heartbeat_report()
    );
}

#[test]
#[ignore = "requires installed UAP and M161 Stanton"]
fn installed_m161_deed() {
    let mut s = checkpoint(SALE);
    let (mut w, mut r) = restore(&s);
    r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
    assert_eq!(
        actors(&w, Event::Dialogue, 2639).len(),
        1,
        "{}",
        w.heartbeat_report()
    );
    let gold = w.inventory_counters()[0];
    let actor = talk(&mut w, &mut r, 2639, &[4, 251, 21, 31, 41, 52, 191, 201]);
    assert_eq!(w.inventory_counters()[0] + 350, gold);
    assert!(w.script_state().global_flag(2587));
    let deeds = carried(&mut w, &mut r, &actor, 6698);
    assert_eq!(deeds.len(), 1);
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "Deed");
    for (script, tile, label, lines) in [
        (
            2636,
            PERCIVAL,
            "Give Percival deed",
            &[9, 216, 226, 236][..],
        ),
        (2635, SARAH, "Give Sarah deed", &[8, 221][..]),
    ] {
        let mut branch = store.load("auto").unwrap();
        if script == 2635 {
            (w, _) = restore(&branch);
        }
        let (mut w, mut r) = arrive(&mut w, &mut branch, 5000, tile);
        export(&w, &mut branch, label);
        let before = w.character_statistics().base;
        let cash = w.inventory_counters()[0];
        let npc = talk(&mut w, &mut r, script, lines);
        let after = w.character_statistics().base;
        let sarah = script == 2635;
        assert_eq!(after[18], before[18] + if sarah { 4500 } else { 1700 });
        assert_eq!(after[19], before[19] + if sarah { 225 } else { 0 });
        assert_eq!(after[20], before[20]);
        assert_eq!(
            w.inventory_counters()[0],
            cash + if sarah { 0 } else { 500 }
        );
        assert_eq!(
            w.script_state().quests.status(1163, false),
            Some(if sarah {
                Status::Completed
            } else {
                Status::Botched
            })
        );
        assert_eq!(w.script_state().global_flag(2586), sarah);
        assert_eq!(w.script_state().global_flag(2585), !sarah);
        assert_eq!(
            w.script_state().quests.status(1152, false),
            Some(Status::Completed)
        );
        assert!(w.script_state().has_reputation(1047));
        assert!(carried(&mut w, &mut r, &npc, 6698).is_empty());
        assert_eq!(
            w.inspect_item_owner(r.resources(), &deeds[0]).unwrap()["current"]["kind"],
            "consumed"
        );
        r.talk_to_actor(&mut w, &npc).unwrap();
        assert!(w.conversation().is_none());
        r.present_script_speech(&mut w);
        assert!(
            matches!(w.farewell(),Some((owner,line,_)) if owner==npc && line==if sarah{229}else{250})
        );
        assert_eq!(w.character_statistics().base[18..21], after[18..21]);
        (w, r) = arrive(&mut w, &mut branch, 5001, (120, 91));
        export(&w, &mut branch, &format!("Mine after {script}"));
        r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
        assert!(w.active_npc(BESSIE).is_err(), "{}", w.heartbeat_report());
        let ore = |w: &InteractiveWorld| {
            serde_json::to_value(w.save_objects()).unwrap()["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|c| c["prototype"] == 15105)
                .map(|c| {
                    serde_json::from_value::<crate::sector::objects::OriginalId>(c["id"].clone())
                        .unwrap()
                        .key()
                })
                .collect::<BTreeSet<_>>()
        };
        let ids = ore(&w);
        assert_eq!(ids.len(), 3);
        for id in &ids {
            let owner = w.inspect_item_owner(r.resources(), id).unwrap();
            assert_eq!(owner["current"]["kind"], "world");
            let tile: Tile = serde_json::from_value(owner["current"]["tile"].clone()).unwrap();
            assert!(tile.0.abs_diff(120).max(tile.1.abs_diff(87)) <= 3);
        }
        snapshot(&w, &mut branch);
        (w, r) = restore(&branch);
        r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
        assert!(w.active_npc(BESSIE).is_err());
        assert_eq!(ore(&w), ids);
    }
}
