use super::*;
use crate::content::{
    map_atlas::Atlas,
    maps::Catalog,
    travel::{Journey, TravelMap},
};
use serde_json::{Value, json};

const AT: Tile = (92957, 82632);
const LEGACY: Tile = (92957, 82630);
const NEAR: Tile = (92958, 82632);
const CORPSE: &str = "art/critter/hmm/hmmcdxah.art";
const DEADLINE: u64 = 54000 + 86400;

fn victims(w: &InteractiveWorld, r: &InventoryReader) {
    for id in [MERIK, PRESTON, ISAAC, WILHEMINA, PILOT] {
        let (n, tile) = w.cache.npc(w.active_npc(id).unwrap()).unwrap();
        let obj = n.instance();
        let f = mobile::population::Effective::new(&obj, n.prototype.as_deref()).appearance;
        // All inherit zero CRITTER_FLAGS2. Only a runtime kill starts decay.
        assert!(obj.field(65).is_none());
        let proto = &n.prototype.as_ref().unwrap().defaults.appearance;
        assert_eq!(proto.critter_flags2, Some(0));
        assert_eq!(f.critter_flags2, Some(0));
        let damage = obj.field(28).unwrap().scalar();
        if id == MERIK {
            assert_eq!(
                (n.prototype_id, tile, r.npc_name(n, true).as_str()),
                (17232, AT, "Merik Luggerton")
            );
            assert_eq!(damage, Some(2));
            assert_eq!(f.heartbeat.unwrap().map(|a| a.0), [0, 1787]);
            assert_eq!(f.dying.unwrap().0, 0);
        } else {
            assert_eq!((damage, f.flags), (Some(32000), Some(0x4434)));
            assert_eq!(w.corpse_tile(n.id), Some(tile));
        }
    }
}

fn trace(w: &InteractiveWorld, r: &InventoryReader, boundary: &str) -> Value {
    let id = inventory::parse_id(MERIK).unwrap();
    let saved = serde_json::to_value(w.save_objects()).unwrap();
    let scripts = serde_json::to_value(w.script_state()).unwrap();
    let report = w.combat_report();
    let who = json!(id);
    let events = report["history"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["actor"]["mobile"] == who || e["actor"] == who)
        .collect::<Vec<_>>();
    let pose = report["poses"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["actor"]["mobile"] == who);
    let actor = w.actor_order(id).and_then(|k| {
        let (n, tile) = w.cache.npc(k)?;
        let instance = n.instance();
        let f = mobile::population::Effective::new(&instance, n.prototype.as_deref()).appearance;
        let (_, stats) =
            w.cache
                .inventory
                .npc_vitals(id, &n.prototype.as_ref()?.defaults, &instance);
        let index = w.cache.raster_index(k)?;
        let raster = &w.cache.ordered[index];
        let now = w.cache.effect_time;
        let frame = w
            .cache
            .interaction_frame(raster, now)
            .map_or(&raster.frame, |p| p.0);
        let mut camera = w.region.camera(w.reference).unwrap();
        w.follow_player(now, &mut camera);
        let draw = w
            .cache
            .visible_raster(index, Viewport::new(camera.position(), SIZE), now);
        Some(json!({
            "name": r.npc_name(n, true), "tile": tile, "proto": n.prototype_id,
            "flags": f.flags, "critter2": f.critter_flags2, "hp": stats.current_health,
            "hidden": raster.hidden, "click": w.cache.pointer_enabled(raster),
            "draw": draw.is_some(), "art": frame.source.virtual_path,
        }))
    });
    let hb = w.heartbeat_report();
    let runs = hb["recent"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["actor"] == MERIK && e["script"] == 1787)
        .count();
    let fall = saved["combat"]["fall_progress"]
        .as_array()
        .and_then(|a| a.iter().find(|f| f[0] == who))
        .map(|f| &f[1]);
    let sector = tile_sector_id(AT);
    let record = json!({
        "map": w.map, "pc": w.player_map_position(), "now": w.game_second, "id": MERIK,
        "actor": actor, "sector": sector, "active": w.cache.active.contains(&sector),
        "ai_sector": scripts["recent_ai_sectors"]["arcanum1-024-fixed"][sector.to_string()],
        "runs": runs, "f2356": w.script_state().global_flag(2356), "xp": w.character_statistics().base[18],
        "delta": saved["magick"]["actors"][MERIK], "pose": pose, "events": events,
        "locals": scripts["attachments"][MERIK], "detached": scripts["detached"][MERIK],
        "off": w.script_state().switched_off.contains(MERIK), "fall_ms": fall,
    });
    eprintln!("{boundary} {record}");
    assert!(record["locals"].is_null() && record["detached"].is_null());
    assert_eq!(record["off"], false);
    assert_eq!(record["f2356"], false);
    record
}

pub(super) fn pulse(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    clock: &Clock,
    elapsed: Duration,
) {
    let now = clock.game_second(elapsed);
    w.set_game_hour(clock.hour(elapsed));
    r.tick_script_calls(w, now);
    r.tick_fuses(w, now, elapsed);
    r.tick_magick(w, now, elapsed);
    w.update_ability_time(now);
    w.set_quest_time(clock.hours(elapsed), clock.minute(elapsed));
    w.advance_effects(elapsed);
    r.tick_tile_scripts(w);
    r.present_script_speech(w);
    r.tick_heartbeats(w, elapsed, SIZE);
    r.tick_combat(w, elapsed);
}

// Exercise the destination stream and handoff used by LocationMode::Travel
// and Teleport. Start with a new sector cache on each leg.
fn arrive(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    clock: &Clock,
    elapsed: Duration,
    map: i32,
    tile: Tile,
) {
    let mut vfs = Vfs::from_game(
        std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
        crate::vfs::Policy::Ce,
    )
    .unwrap();
    let catalog = Catalog::load(&mut vfs).unwrap();
    let entry = catalog.find(&map.to_string()).unwrap();
    let region = entry.files(&mut vfs).unwrap().bounds();
    let camera = region.camera(tile).unwrap();
    let mut stream = WorldStream::new(vfs, entry.directory.clone(), region, tile)
        .unwrap()
        .with_lighting(clock.hour(elapsed))
        .unwrap()
        .with_arriving_player(w)
        .unwrap();
    stream.reuse_mobile_discovery(w);
    stream.set_arrival_facing(w.player_facing().unwrap());
    stream.prepare(&camera, SIZE).unwrap();
    let mut next = stream.into_interactive(|| {}, false).unwrap();
    let teleport = next.map != w.map;
    if teleport {
        next.start_placed_player().unwrap()
    } else {
        next.start_player().unwrap()
    }
    next.inherit_object_state(w);
    if teleport {
        next.enter_teleport_tile(w)
    }
    *w = next;
    w.update_ability_time(clock.game_second(elapsed));
    assert!(w.prepare(&camera, SIZE, (0, 0)).unwrap().ready);
    r.restore_corpse_poses(w, elapsed);
}

fn settled(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    label: &str,
    deadline: u64,
    sounds: usize,
) {
    let t = trace(w, r, label);
    let id = inventory::parse_id(MERIK).unwrap();
    assert_eq!(t["delta"]["decay_at"], deadline);
    assert_eq!(t["delta"]["health"], 32000);
    assert_eq!(t["delta"]["dead"], true);
    assert_eq!(t["delta"]["decayed"], false);
    assert_eq!(t["delta"]["death_anim"], 7);
    assert_eq!(t["actor"]["hp"], -31972);
    assert_eq!(t["actor"]["art"], CORPSE);
    assert_eq!(t["actor"]["flags"], 0x4030);
    assert_eq!(t["actor"]["hidden"], false);
    assert_eq!(t["actor"]["click"], true);
    assert_eq!(t["pose"]["action"], "corpse");
    assert_eq!(t["pose"]["frame"], 10);
    assert_eq!(
        t["events"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["event"] == "death_sound")
            .count(),
        sounds
    );
    assert_eq!(w.corpse_tile(id), Some(AT));
    assert!(w.cache.inventory.flat_corpse(id, w.cache.effect_time));
    assert!(items(w, r, MERIK, 1).is_empty());
    assert!(t["fall_ms"].is_null());
    if w.reference == NEAR || w.reference == LEGACY {
        assert_eq!(t["actor"]["draw"], true);
        check_pickable_frame(w, w.active_npc(MERIK).unwrap(), CORPSE);
    }
}

#[test]
#[ignore = "requires installed UAP"]
fn installed_m160_merik_lifecycle() {
    const RESUME: &str = "ARCANUM_M160_PASSENGER_RESUME";
    const EXPIRED: &str = "ARCANUM_M160_PASSENGER_EXPIRED";
    let id = inventory::parse_id(MERIK).unwrap();
    if std::env::var_os(RESUME).is_some() {
        let mut s = save::Store::user().unwrap().load("auto").unwrap();
        let (mut w, mut r) = tulla::restore(&s);
        let mut clock = Clock::from_save(s.clock);
        w.update_ability_time(clock.game_second(Duration::ZERO));
        r.restore_corpse_poses(&mut w, Duration::ZERO);
        assert_eq!(s.tile, NEAR);
        if std::env::var_os(EXPIRED).is_some() {
            pulse(&mut w, &mut r, &clock, Duration::ZERO);
            let t = trace(&w, &r, "expired-reload");
            assert_eq!(t["delta"]["decayed"], true);
            assert!(t["delta"]["decay_at"].is_null() && t["actor"].is_null());
            assert!(t["pose"].is_null() && t["events"] == json!([]));
            assert_eq!(t["runs"], 0);
            assert!(w.due_bodies().is_empty());
            return;
        }
        settled(&mut w, &mut r, "reload", DEADLINE, 0);
        pulse(&mut w, &mut r, &clock, Duration::ZERO);
        assert_eq!(trace(&w, &r, "after-reload")["runs"], 0);
        clock.advance_seconds(DEADLINE - 1 - clock.game_second(Duration::from_secs(1)));
        pulse(&mut w, &mut r, &clock, Duration::from_secs(1));
        assert_eq!(w.game_second, DEADLINE - 1);
        settled(&mut w, &mut r, "before-expiry", DEADLINE, 0);
        let elapsed = Duration::from_millis(1125);
        pulse(&mut w, &mut r, &clock, elapsed);
        assert_eq!(w.game_second, DEADLINE);
        assert_eq!(trace(&w, &r, "expired")["delta"]["decayed"], true);
        assert_eq!(w.corpse_tile(id), None);
        s.clock = clock.for_save(elapsed);
        let store = save::Store::temporary();
        save_at(&w, &mut s, &store, "After decay");
        void::restore_in_fresh_process(&store, EXPIRED);
        return;
    }
    let (mut w, mut r, mut s) = opening(true);
    let xp = w.character_statistics().base[18];
    let clock = Clock::from_save(s.clock);
    let deadline = clock.game_second(Duration::ZERO) + 86400;
    assert_eq!(deadline, DEADLINE);
    victims(&w, &r);
    let initial = trace(&w, &r, "initial");
    assert_eq!(initial["actor"]["hp"], 26);
    assert_eq!(w.corpse_tile(id), None);
    pulse(&mut w, &mut r, &clock, Duration::ZERO);
    let killed = trace(&w, &r, "offscreen");
    assert_eq!(killed["runs"], 1);
    assert_eq!(killed["delta"]["decay_at"], deadline);
    assert_eq!(killed["pose"]["action"], "fall");
    assert_eq!(killed["fall_ms"], 0);
    assert_eq!(killed["actor"]["draw"], false);
    assert!(w.active_npc(AGENT).is_err());
    lines(
        &mut w,
        &mut r,
        &[2, 10, 16, 20, 26, 31, 33, 39, 79, 115, 118, 122, 212],
    );
    pulse(&mut w, &mut r, &clock, Duration::from_secs(8));
    let key = w.active_npc(MERIK).unwrap();
    w.cache.approach_adjacent(key, false).unwrap();
    let mut elapsed = Duration::from_secs(8);
    for _ in 0..180 {
        elapsed += Duration::from_millis(500);
        w.advance_player(elapsed, None);
        r.tick_tile_scripts(&mut w);
        if !w.player_moving() {
            break;
        }
    }
    pulse(&mut w, &mut r, &clock, elapsed);
    settled(&mut w, &mut r, "approach", deadline, 1);
    assert_eq!(w.player_map_position().unwrap().0, NEAR);
    r.open_corpse(&mut w, id).unwrap();
    w.close_container_access();
    for (map, tile) in [(5078, (2087, 2018)), (5000, (92960, 83232))] {
        arrive(&mut w, &mut r, &clock, elapsed, map, tile);
        pulse(&mut w, &mut r, &clock, elapsed);
        let away = trace(&w, &r, "away");
        assert_eq!(away["delta"], killed["delta"]);
        assert_eq!(away["active"], false);
        assert!(away["actor"].is_null() && away["pose"].is_null());
        arrive(&mut w, &mut r, &clock, elapsed, 5000, NEAR);
        settled(&mut w, &mut r, "return", deadline, 1);
        for _ in 0..15 {
            elapsed += Duration::from_millis(500);
            pulse(&mut w, &mut r, &clock, elapsed);
        }
        assert_eq!(trace(&w, &r, "reentry")["runs"], 0);
        settled(&mut w, &mut r, "settled", deadline, 1);
        assert_eq!(w.character_statistics().base[18], xp);
    }
    s.clock = clock.for_save(elapsed);
    export(&w, &mut s, "Merik - near");
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "After re-entry");
    void::restore_in_fresh_process(&store, RESUME);
}

#[test]
#[ignore = "requires installed UAP and M160 Merik return"]
fn installed_m160_merik_saved_return() {
    let s = save::Store::user()
        .unwrap()
        .load("000000000000000018f21954501bf30a000cbfeb00000003")
        .unwrap();
    let (mut w, mut r) = tulla::restore(&s);
    let clock = Clock::from_save(s.clock);
    w.update_ability_time(clock.game_second(Duration::ZERO));
    r.restore_corpse_poses(&mut w, Duration::ZERO);
    assert_eq!(s.tile, LEGACY);
    settled(&mut w, &mut r, "legacy", 86400, 0);
    for t in [0, 1, 6] {
        pulse(&mut w, &mut r, &clock, Duration::from_secs(t));
        assert_eq!(trace(&w, &r, "pulse")["runs"], 0);
    }
    for (slot, deadline, arrival) in [
        (
            "000000000000000018f21bb147ed8bf5000ce90d00000000",
            86400,
            100941,
        ),
        (
            "000000000000000018f21bd472f75ceb000ce9a700000000",
            DEADLINE,
            119086,
        ),
    ] {
        let s = save::Store::user().unwrap().load(slot).unwrap();
        (w, r) = tulla::restore(&s);
        let mut clock = Clock::from_save(s.clock);
        pulse(&mut w, &mut r, &clock, Duration::ZERO);
        assert_eq!(trace(&w, &r, "travel-start")["delta"]["decay_at"], deadline);
        let mut atlas = Atlas::load(r.resources()).unwrap();
        atlas.discovered.extend(&s.discovered);
        atlas.select(2, r.resources()).unwrap();
        let dst = atlas.destination.unwrap();
        let terrain = TravelMap::load(r.resources(), &s.map).unwrap();
        let mut journey =
            Journey::new(terrain.route(s.tile, dst.tile).unwrap(), Duration::ZERO).unwrap();
        clock.advance_hours(journey.advance(Duration::from_secs(90)) as u64);
        assert!(journey.finished());
        arrive(&mut w, &mut r, &clock, Duration::ZERO, dst.map, dst.tile);
        assert_eq!(trace(&w, &r, "travel-arrive")["now"], arrival);
        pulse(&mut w, &mut r, &clock, Duration::from_millis(100));
        let t = trace(&w, &r, "travel-end");
        assert_eq!(t["runs"], 0);
        assert_eq!(t["delta"]["decayed"], arrival >= deadline);
        if arrival < deadline {
            settled(&mut w, &mut r, "end", deadline, 0)
        } else {
            assert!(t["actor"].is_null() && t["pose"].is_null());
        }
    }
}
