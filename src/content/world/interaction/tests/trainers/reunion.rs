//! A pending scripted departure is different from a completed quest.
//! These controls also run against byte copies of the maintainer's saves.
use super::*;
use crate::camera::Zoom;
use serde_json::{Value, json};

const LADY: &str = "2:57e7742e13b8bb4aa04db7f61503080a";
const ADKIN: &str = "2:19aa84c534b34a4b9e23ed26a12fd1dc";
const BARRACKS: Tile = (79070, 105593);
pub(super) const HOME: Tile = (111957, 96973);

fn detached(w: &InteractiveWorld, owner: &str) -> bool {
    w.script_state()
        .detached
        .get(owner)
        .is_some_and(|events| events.contains(&Event::Heartbeat))
}

pub(super) fn pending(w: &InteractiveWorld) {
    assert_eq!(w.script_state().replacements[LADY][&Event::Heartbeat], 3072);
    assert!(!detached(w, LADY));
    assert!(!w.script_state().followers.contains_key(LADY));
}

fn position(w: &InteractiveWorld, owner: &str) -> Value {
    w.cache.inventory.magick.report()["positions"][owner].clone()
}

fn rewards(w: &InteractiveWorld) -> Value {
    let s = w.script_state();
    let pc = w.character_statistics();
    json!([
        s.quests,
        s.reputations,
        pc.base[18..22],
        pc.skills[1].training,
        pc.skills[2].training,
        w.inventory_counters(),
        s.global_flag(2291),
        s.global_flag(2292)
    ])
}

fn together(w: &InteractiveWorld) {
    for (dlg, owner, tile) in [
        (1680, LADY, (111957, 96972)),
        (1626, ADKIN, (111956, 96974)),
    ] {
        assert_eq!(
            actors(w, Event::Dialogue, dlg),
            [inventory::parse_id(owner).unwrap()],
            "{owner} at {}",
            position(w, owner)
        );
        assert_eq!(position(w, owner)["tile"], json!(tile));
        assert!(detached(w, owner));
    }
}

pub(super) fn direct_arrival(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let before = rewards(w);
    let remaining = variable(w, 1062) - i32::from(!detached(w, ADKIN));
    assert!(!w.cache.entries.contains_key(&tile_sector_id(BARRACKS)));
    tick(w, r);
    together(w);
    assert_eq!(variable(w, 1062), remaining);
    assert!(!w.cache.entries.contains_key(&tile_sector_id(BARRACKS)));
    assert_eq!(rewards(w), before);
    assert!(!w.script_state().actor_effects.contains_key(ADKIN));
}

#[test]
#[ignore = "isolated native M169 saves"]
fn installed_m169_reunion_native() {
    for name in ["adkinroseboroughnodruella", "druellaaftergoingtodernholm"] {
        let mut s = named_save(name);
        let (mut w, mut r) = restore(&s);
        let old = position(&w, LADY);
        let adkin = position(&w, ADKIN);
        if name == "adkinroseboroughnodruella" {
            pending(&w);
            assert_eq!(old["tile"], json!(BARRACKS));
            assert!(actors(&w, Event::Dialogue, 1680).is_empty());
        } else {
            together(&w);
        }
        let before = rewards(&w);
        let items = serde_json::to_value(w.save_objects()).unwrap()["items"].clone();
        direct_arrival(&mut w, &mut r);
        let lady = position(&w, LADY);
        for field in ["source", "sequence", "map"] {
            assert_eq!(old[field], lady[field]);
        }
        assert_eq!(adkin, position(&w, ADKIN));
        assert_eq!(
            serde_json::to_value(w.save_objects()).unwrap()["items"],
            items
        );
        let store = save::Store::temporary();
        save_at(&w, &mut s, &store, "Reunion");
        let (mut w, _) = restore(&store.load("auto").unwrap());
        together(&w);
        let remaining = variable(&w, 1062);
        for (tile, dlg) in [(STOUT, 1680), (CHAMBERS, 1626)] {
            // Move the whole party. Moving just the PC leaves Virgil
            // keeping Roseborough active even when the camera is away.
            let (mut town, mut r) = arrive(&mut w, &mut s, 5000, tile);
            tick(&mut town, &mut r);
            assert!(!town.cache.active.contains(&tile_sector_id(HOME)));
            assert!(actors(&town, Event::Dialogue, dlg).is_empty());
            w = town;
        }
        let (mut w, mut r) = arrive(&mut w, &mut s, 5000, HOME);
        tick(&mut w, &mut r);
        together(&w);
        assert_eq!(position(&w, LADY), lady);
        assert_eq!(position(&w, ADKIN), adkin);
        assert_eq!(variable(&w, 1062), remaining);
        for dlg in [1626, 1680] {
            beside(&mut w, dlg);
            talk(&mut w, &mut r, dlg, &[]);
            if dlg == 1626 {
                assert!(!offered(&w, 362) && !offered(&w, 368));
            }
            w.close_dialogue("completed");
        }
        assert_eq!(rewards(&w), before);
    }
}

#[test]
#[ignore = "isolated native Stillwater save"]
fn installed_m169_reunion_direct() {
    use crate::content::{map_atlas::Atlas, travel::Clock};

    let mut s = named_save("good master in dodge and melee");
    let (mut w, mut r) = restore(&s);
    pending(&w);
    assert_eq!(position(&w, LADY)["tile"], json!(BARRACKS));
    let before = rewards(&w);
    // Let the same game time pass as on the native journey. Do not visit
    // Dernholm or move the player or camera toward the source.
    let clock = Clock::from_save(s.clock);
    let away = Duration::from_millis(238_362);
    assert_eq!(
        clock.for_save(away),
        named_save("adkinroseboroughnodruella").clock
    );
    for elapsed in [Duration::ZERO, away] {
        w.set_quest_time(clock.hours(elapsed), clock.minute(elapsed));
        w.update_ability_time(clock.game_second(elapsed));
        r.tick_script_calls(&mut w, clock.game_second(elapsed));
        r.tick_heartbeats(&mut w, elapsed, (1920, 1080));
    }
    pending(&w);
    assert!(!w.cache.entries.contains_key(&tile_sector_id(BARRACKS)));
    s.clock = clock.for_save(away);
    // Raethrys already knows Teleportation and has discovered the town.
    // Use the ordinary cast and atlas selection, without any waypoints.
    w.select_spell(4);
    r.resolve_targeted_action(&mut w, away);
    r.resolve_targeted_action(&mut w, away + Duration::from_secs(30));
    assert!(w.selecting_spell_destination());
    let mut atlas = Atlas::load(r.resources()).unwrap();
    atlas.discovered.clone_from(&s.discovered);
    let area = atlas
        .areas
        .values()
        .find(|a| a.name == "Roseborough")
        .unwrap()
        .id;
    atlas.select(area, r.resources()).unwrap();
    let target = atlas.destination.unwrap();
    w.select_spell_destination(crate::content::jumps::Destination {
        map: Some(target.map),
        tile: target.tile,
    });
    let (dest, _) = w.take_transition().unwrap();
    assert_eq!(dest.tile, target.tile);
    let (mut w, mut r) = arrive(&mut w, &mut s, dest.map.unwrap(), dest.tile);
    // Streaming the residence while the PC is still at the atlas
    // arrival point must not trigger the pending departure.
    let mut camera = w.region.camera(w.reference).unwrap();
    camera.pan(project_world_tile(HOME, w.reference).unwrap(), (1920, 1080));
    map_walk::settle_view(&mut w, &camera, Zoom::One);
    r.tick_heartbeats(&mut w, Duration::ZERO, (1920, 1080));
    pending(&w);
    assert_eq!(w.player_map_position().unwrap().0, target.tile);
    assert!(!w.cache.entries.contains_key(&tile_sector_id(BARRACKS)));
    at(&mut w, HOME);
    direct_arrival(&mut w, &mut r);
    assert_eq!(rewards(&w), before);
}

#[test]
#[ignore = "isolated native Dernholm save"]
fn installed_m169_reunion_approach() {
    let mut s = named_save("druellaindernholm");
    let (mut w, mut r) = restore(&s);
    let initial = w.player_map_position().unwrap().0;
    let mut camera = w.region.camera(w.reference).unwrap();
    camera.pan(
        project_world_tile(BARRACKS, w.reference).unwrap(),
        (1920, 1080),
    );
    for (n, zoom) in Zoom::ALL.into_iter().enumerate() {
        map_walk::settle_view(&mut w, &camera, zoom);
        r.tick_heartbeats(&mut w, Duration::from_secs(n as u64 * 12), (1920, 1080));
        assert_eq!(w.player_map_position().unwrap().0, initial);
        assert_eq!(position(&w, LADY)["tile"], json!(BARRACKS));
        pending(&w);
    }
    let (x, y) = BARRACKS;
    at(&mut w, (x + 31, y));
    r.tick_heartbeats(&mut w, Duration::from_secs(200), (1920, 1080));
    pending(&w);
    w.walk_to_tile((x + 27, y), false).unwrap();
    for step in 0..=200 {
        let now = Duration::from_millis(200000 + 50 * step);
        w.advance_player(now, None);
        r.tick_heartbeats(&mut w, now, (1920, 1080));
        if detached(&w, LADY) {
            break;
        }
    }
    let pc = w.player_map_position().unwrap().0;
    assert!(
        (10..=30).contains(&x.abs_diff(pc.0).max(y.abs_diff(pc.1))),
        "{pc:?}"
    );
    assert!(detached(&w, LADY));
    assert_eq!(position(&w, LADY)["tile"], json!([111957, 96972]));
    assert!(
        w.heartbeat_report()["recent"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["actor"] == LADY
                && e["event"] == "heartbeat"
                && e["script"] == 3072
                && e["result"]["actor_changed"] == true)
    );
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, HOME);
    direct_arrival(&mut w, &mut r);
}

#[test]
#[ignore = "isolated native Dernholm save"]
fn installed_m169_reunion_distance() {
    let mut s = named_save("druellaindernholm");
    let (mut w, _) = restore(&s);
    // No local heartbeat before leaving Dernholm again.
    let (mut home, mut reader) = arrive(&mut w, &mut s, 5000, HOME);
    direct_arrival(&mut home, &mut reader);
    let (mut w, mut r) = restore(&s);
    let (x, y) = BARRACKS;
    at(&mut w, (x + 9, y));
    tick(&mut w, &mut r);
    pending(&w);
    at(&mut w, (x + 10, y));
    r.tick_heartbeats(&mut w, Duration::from_secs(30), (1920, 1080));
    assert!(detached(&w, LADY));
    assert_eq!(position(&w, LADY)["tile"], json!([111957, 96972]));
}

#[test]
#[ignore = "isolated M169 alternative outcomes"]
fn installed_m169_reunion_alternatives() {
    for label in [
        "Rescue declined",
        "Lost Lady",
        "Stout lives",
        "Pact broken",
        "Other demand",
    ] {
        let mut s = prepared(label);
        let (mut w, _) = restore(&s);
        assert_eq!(w.script_state().replacements[LADY][&Event::Heartbeat], 3073);
        let old = position(&w, LADY);
        let before = rewards(&w);
        let (mut w, mut r) = arrive(&mut w, &mut s, 5000, HOME);
        tick(&mut w, &mut r);
        assert_eq!(position(&w, LADY), old, "{label}");
        for dlg in [1680, 1626] {
            assert!(actors(&w, Event::Dialogue, dlg).is_empty(), "{label}");
        }
        assert_eq!(rewards(&w), before, "{label}");
    }
}
