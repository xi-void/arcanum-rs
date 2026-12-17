use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

#[test]
#[ignore = "requires installed UAP and M160 exit choice"]
fn installed_m160_agent_pass() {
    let s = crate::content::save::Store::user()
        .unwrap()
        .load("000000000000000018f20f471748b70b000c79160000000f")
        .unwrap();
    let agent = inventory::parse_id("2:5f34ca2e741b5b469e702fb1c5aff1bf").unwrap();
    let size = (1280, 720);
    for (with_virgil, run) in [(false, false), (false, true), (true, false), (true, true)] {
        let (mut w, mut r) = if with_virgil {
            interaction::tests::tulla::restore(&s)
        } else {
            npc::tests::scene_at("5000", Some(s.tile), None)
        };
        assert_eq!(
            w.script_state()
                .following("2:a09dcd637a15d4118f1d00e02920220c"),
            with_virgil
        );
        w.heartbeats.random = serde_json::from_str("1").unwrap();
        // Compare first registration before and just after crossing S1716.
        // The latter gives the two moving actors time to pass between pulses.
        if run {
            w.walk_to_tile((92964, 82670), true).unwrap();
            w.advance_player(Duration::ZERO, None);
            w.advance_player(Duration::from_secs(2), None);
            r.tick_tile_scripts(&mut w);
            assert!(w.script_state().global_flag(2320));
        }
        let mut tick = 0;
        for goal in [(92964, 82690), (92965, 82670)] {
            w.walk_to_tile(goal, run)
                .unwrap_or_else(|e| panic!("{goal:?} {e}"));
            for _ in 0..550 {
                let now = Duration::from_millis(2000 + tick * 50);
                tick += 1;
                w.advance_effects(now);
                r.tick_tile_scripts(&mut w);
                r.present_script_speech(&mut w);
                let pc = w.player_map_position().unwrap().0;
                let sample = w
                    .heartbeats
                    .pending
                    .get(&agent)
                    .filter(|p| p.due <= now)
                    .and_then(|p| w.cache.npc(p.key))
                    .map(|(_, tile)| tile);
                r.tick_heartbeats(&mut w, now, size);
                if let Some(at) = sample {
                    let near = pc.0.abs_diff(at.0).max(pc.1.abs_diff(at.1)) <= 4;
                    assert_eq!(
                        w.conversation().is_some(),
                        near && w.script_state().global_flag(2320),
                        "party {with_virgil} run {run} {now:?} {pc:?} {at:?}"
                    );
                }
                if w.conversation().is_some() {
                    break;
                }
                r.tick_combat(&mut w, now);
                w.advance_player(now, None);
                if goal.1 == 82690
                    && pc == goal
                    && !w.player_moving()
                    && now >= Duration::from_secs(21)
                {
                    break;
                }
            }
            assert!(w.script_state().global_flag(2320));
            if goal.1 == 82690 {
                assert_eq!(w.conversation().is_some(), !run);
            }
            if w.conversation().is_some() {
                break;
            }
            assert_eq!(w.player_map_position().unwrap().0, goal);
            assert!(!w.script_state().global_flag(2322));
            assert_eq!(w.player_map_position().unwrap().1, 0);
            let atlas = crate::content::map_atlas::Atlas::load(r.resources()).unwrap();
            assert!(atlas.travel_available_from(0, 5000, w.player_map_position().unwrap().1));
            assert!(!w.combat_blocks_travel());
        }
        let session = w.conversation().unwrap();
        assert_eq!((session.script_id(), session.turn.line), (1714, 1));
        assert!(w.script_state().global_flag(2322));
        let pc = w.player_map_position().unwrap().0;
        w.advance_player(Duration::from_secs(90), None);
        assert!(w.player_map_position().unwrap().0.1.abs_diff(pc.1) <= 1);
        assert!(!w.player_moving());
    }
}

#[test]
#[ignore = "requires installed NPC and item data"]
fn installed_heartbeat_fault_preserves_inventory_and_allows_ai() {
    use crate::content::script::tests::fixture;
    let (mut w, mut r) = npc::tests::scene_at("5065", Some((325, 367)), None);
    let id = npc::tests::actors(&w, Event::Dialogue, 1653)[0];
    let script = 6000;
    w.cache
        .scripts
        .replacements
        .entry(id.key())
        .or_default()
        .insert(Event::Heartbeat, script);
    // Create a scroll on the PC, then call a nonexistent dialogue statement.
    let rejected = fixture(
        3,
        &[
            (108, 66),
            (112, 0x1503),
            (120, 11139),
            (240, 81),
            (244, 0x15030301),
            (256, 9),
            (260, 999999),
            (372, 2),
        ],
    );
    w.heartbeats.programs.insert(script, Ok(Arc::new(rejected)));
    let key = w.actor_order(id).unwrap();
    let dialogue_error = r.open_npc_dialogue(&mut w, key, Some(999999)).unwrap_err();
    let before = serde_json::to_value(w.save_objects()).unwrap();
    assert!(r.turn_heartbeat(&mut w, id, Duration::ZERO));
    assert_eq!(
        w.heartbeats.history.back().unwrap()["result"]["Err"],
        dialogue_error
    );
    assert_eq!(serde_json::to_value(w.save_objects()).unwrap(), before);
    assert!(w.dialogue.is_none());
    w.heartbeats
        .programs
        .insert(script, Ok(Arc::new(fixture(1, &[(108, 1)]))));
    assert!(!r.turn_heartbeat(&mut w, id, Duration::ZERO));
}

fn settle(w: &mut InteractiveWorld, camera: &Camera, size: (u32, u32)) {
    let wait = Instant::now();
    loop {
        while w.receive() {}
        if w.prepare(camera, size, (0, 0)).unwrap().ready && w.stats().pending == 0 {
            return;
        }
        assert!(wait.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(2));
    }
}

// Fixed simulation time. All inspection, streaming and reporting is outside the timed paths.
#[test]
#[ignore = "installed game, optionally ARCANUM_REPLAY_SLOT for a saved party"]
fn installed_scene_ticks() {
    let game = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
    let open = || Vfs::from_game(&game, crate::vfs::Policy::Ce).unwrap();
    let load = |id: String| {
        crate::content::save::Store::user()
            .unwrap()
            .load(&id)
            .unwrap()
    };
    let save = std::env::var("ARCANUM_REPLAY_SLOT").ok().map(load);
    let hills = std::env::var("ARCANUM_REPLAY_HILLS_SLOT").ok().map(load);
    let size = (1280, 720);
    for (scene, map, tile) in [
        ("hills", "5000", (90223, 84177)),
        ("tarant", "5000", (62136, 65665)),
        ("bates", "5011", (80, 102)),
    ] {
        let save = if scene == "hills" {
            hills.as_ref().or(save.as_ref())
        } else {
            save.as_ref()
        };
        let mut vfs = open();
        let catalog = crate::content::maps::Catalog::load(&mut vfs).unwrap();
        let map = catalog.find(map).unwrap();
        let region = map.files(&mut vfs).unwrap().bounds();
        let camera = region.camera(tile).unwrap();
        let stream = WorldStream::new(vfs, map.directory.clone(), region, tile).unwrap();
        let mut stream = if let Some(s) = save {
            let doors = s
                .doors
                .get(&map.directory)
                .map(DoorStates::from_save)
                .transpose()
                .unwrap()
                .unwrap_or_default();
            stream.with_saved_player(doors, &s.objects, &catalog)
        } else {
            stream.with_player()
        }
        .unwrap()
        .with_lighting(12)
        .unwrap();
        stream.prepare(&camera, size).unwrap();
        let mut w = stream.into_interactive(|| {}, false).unwrap();
        if let Some(s) = save {
            w.restore_script_state(s.scripts.clone());
        }
        w.start_player().unwrap();
        settle(&mut w, &camera, size);
        w.heartbeats.random = serde_json::from_value(json!(87)).unwrap();
        let mut reader = InventoryReader::new(open());
        let clock = crate::content::travel::Clock::from_save(save.map_or((0, 0), |s| s.clock));
        let actors = |w: &InteractiveWorld| {
            w.cache
                .ordered
                .iter()
                .filter_map(|r| {
                    let (npc, at) = w.cache.npc(r.key)?;
                    Some((npc.id, at))
                })
                .collect::<BTreeMap<_, _>>()
        };
        let mut previous = actors(&w);
        assert!(!previous.is_empty(), "{scene} has no active residents");
        let mut ticks = Vec::new();
        let mut digest = DefaultHasher::new();
        for i in 0..68 {
            if i == 36 && scene == "bates" {
                let (&target, _) = previous
                    .iter()
                    .min_by_key(|(_, at)| at.0.abs_diff(tile.0).max(at.1.abs_diff(tile.1)))
                    .unwrap();
                reader.engage(&mut w, target, false, Some(target)).unwrap();
                w.set_combat_mode(Default::default());
            }
            let now = Duration::from_millis(i * 100);
            let second = clock.game_second(now);
            let generation = w.cache.step;
            w.cache.effect_time = now;
            let sim = Instant::now();
            w.update_ability_time(second);
            reader.tick_tile_scripts(&mut w);
            reader.tick_script_calls(&mut w, second);
            reader.tick_heartbeats(&mut w, now, size);
            let tick = Instant::now();
            reader.tick_combat(&mut w, now);
            let combat = tick.elapsed();
            reader.tick_magick(&mut w, second, now);
            let simulation = sim.elapsed();
            let prep = Instant::now();
            let draws = w
                .visible_assets_at(&camera, size, now)
                .map(std::hint::black_box)
                .count();
            let preparation = prep.elapsed();
            let current = actors(&w);
            let steps = current
                .iter()
                .filter(|(id, at)| previous.get(id) != Some(at))
                .count();
            current.hash(&mut digest);
            draws.hash(&mut digest);
            let combat_state = w.combat_report();
            combat_state.to_string().hash(&mut digest);
            w.heartbeat_report().to_string().hash(&mut digest);
            if i >= 5 {
                ticks.push(json!([
                    combat.as_nanos(),
                    simulation.as_nanos(),
                    preparation.as_nanos(),
                    steps,
                    w.cache.step - generation,
                    draws,
                    combat_state["participants"].as_array().unwrap().len()
                ]));
            }
            previous = current;
        }
        eprintln!(
            "SCENE {}",
            json!({"scene":scene, "actors":previous.len(),"rasters":w.cache.ordered.len(),
            "digest":digest.finish(),"ticks":ticks})
        );
        if scene == "tarant" {
            let mut away = camera.clone();
            away.follow(crate::isometric::project_world_tile((tile.0 + 40, tile.1), tile).unwrap());
            let home_sectors = w.cache.active.clone();
            settle(&mut w, &away, size);
            assert_ne!(home_sectors, w.cache.active);
            settle(&mut w, &camera, size);
            let mut swaps = Vec::new();
            for view in [&away, &camera].into_iter().cycle().take(12) {
                let generation = w.cache.step;
                let before = w.stats().cache;
                let start = Instant::now();
                settle(&mut w, view, size);
                let elapsed = start.elapsed();
                let after = w.stats().cache;
                swaps.push(json!([
                    elapsed.as_nanos(),
                    w.cache.step - generation,
                    after.sector_reads - before.sector_reads,
                    after.sector_evictions - before.sector_evictions
                ]));
            }
            eprintln!("SECTORS {}", json!(swaps));
        }
    }
}
