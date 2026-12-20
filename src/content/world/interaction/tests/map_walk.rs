use super::*;
use shrouded_hills::{arrive, checkpoint, restore};

const SCHUYLER: &str = "000000000000000018f299976febe91000002e9a00000006";

#[test]
#[ignore = "requires installed campaign and isolated M165 Schuyler Esquire save"]
fn installed_m166_map_checkpoints() {
    for (name, tile) in [
        ("Shrouded Hills", (90236, 84209)),
        ("Tarant", (62182, 65662)),
        ("Overland", (92960, 82692)),
    ] {
        let mut state = checkpoint(SCHUYLER);
        let (mut original, _) = restore(&state);
        let (world, _) = arrive(&mut original, &mut state, 5000, tile);
        let (at, town) = world.player_map_position().unwrap();
        assert_eq!(tile, at);
        assert_eq!(town == 0, name == "Overland");
        assert!(!world.combat_blocks_travel());
        world.cache.validate_arrival(tile).unwrap();
        snapshot(&world, &mut state);
        state.camera_offset = None;
        if std::env::var("ARCANUM_M166_EXPORT").as_deref() == Ok("1") {
            let store = save::Store::user().unwrap();
            assert!(
                store
                    .directory()
                    .ends_with("m166-playtest/arcanum-rs/saves")
            );
            let label = format!("M166 - {name}");
            if !store
                .slots()
                .unwrap()
                .iter()
                .any(|slot| slot.metadata.as_ref().is_ok_and(|m| m.name == label))
            {
                pit::write_playtest(&state, &label, None);
            }
        }
        let (restored, _) = restore(&state);
        assert_eq!(restored.player_map_position(), Some((tile, town)));
        assert!(!restored.player_moving());
    }
}

#[test]
#[ignore = "requires installed campaign and isolated M165 Schuyler Esquire save"]
fn installed_m166_trap_interrupts_walk() {
    let (mut world, mut reader) = restore(&checkpoint(SCHUYLER));
    let trap = (99, 94);
    let start = (100, 94);
    let floor = world.cache.floor_trap(trap).unwrap().clone();
    assert_eq!(floor.report(world.script_state())["state"], "armed");
    assert!(
        world.can_walk_segment(start, trap),
        "{:?}",
        world.cache.player_path(start, trap, true)
    );
    let beyond = (0..8)
        .filter_map(|dir| neighbor(trap, dir))
        .find(|&tile| tile != start && world.can_walk_segment(trap, tile))
        .unwrap();
    world.walk_waypoints(&[trap, beyond], false).unwrap();
    for tick in 0..15 {
        world.advance_player(Duration::from_millis(tick * 250), None);
        reader.tick_tile_scripts(&mut world);
    }
    let state = floor.report(world.script_state());
    assert!(matches!(
        state["state"].as_str(),
        Some("triggered" | "discovered")
    ));
    assert_eq!(
        world.player_map_position().unwrap().0,
        if state["state"] == "triggered" {
            trap
        } else {
            start
        }
    );
    assert!(!world.player_moving() && world.route_goal.is_none());
}

#[test]
#[ignore = "requires installed campaign"]
fn installed_m166_walk_orders() {
    let start = (90236, 84209);
    let goal = (90228, 84211);
    let (mut world, mut reader) = placed_scene(5000, start);
    let route = [goal, start, goal, start, goal, start];
    assert!(world.walk_waypoints(&[goal; 7], true).is_err());
    assert!(world.walk_waypoints(&[goal, (0, 0)], true).is_err());
    assert!(!world.player_moving());
    world.walk_waypoints(&route, true).unwrap();
    let mut remaining = route.as_slice();
    for tick in 0..400 {
        let now = Duration::from_millis(tick * 250);
        world.advance_effects(now);
        world.advance_player(now, None);
        reader.read_scenery(&mut world);
        reader.tick_tile_scripts(&mut world);
        if remaining.first().copied() == Some(world.player_map_position().unwrap().0) {
            remaining = &remaining[1..];
        }
        if !world.player_moving() {
            break;
        }
    }
    assert!(
        remaining.is_empty(),
        "{remaining:?} {:?} {:?} {}",
        world.player_map_position(),
        world.notice,
        world.debug_navigation()
    );
    assert!(!world.player_moving());
    world.walk_waypoints(&route, false).unwrap();
    world.walk_to_tile(goal, true).unwrap();
    for tick in 400..500 {
        let now = Duration::from_millis(tick * 250);
        world.advance_effects(now);
        world.advance_player(now, None);
        reader.read_scenery(&mut world);
    }
    assert_eq!(world.player_map_position().unwrap().0, goal);
    assert!(!world.player_moving());
    // The first step was legal at plot time. Losing collision data before
    // taking it must stop both this leg and the queued turn back.
    world.walk_waypoints(&[start, goal], false).unwrap();
    let sector = tile_sector_id(goal);
    let collision = world
        .cache
        .entries
        .get_mut(&sector)
        .unwrap()
        .0
        .collision
        .take();
    world.advance_player(Duration::from_secs(130), None);
    world.cache.entries.get_mut(&sector).unwrap().0.collision = collision;
    assert_eq!(world.player_map_position().unwrap().0, goal);
    assert!(!world.player_moving() && world.route_goal.is_none());
    world.walk_waypoints(&[start, goal], false).unwrap();
    world.set_turn_based(true);
    world.toggle_combat();
    assert!(!world.player_moving());
    assert!(world.walk_waypoints(&[start], true).is_err());
}

#[test]
#[ignore = "requires installed Tarant sectors"]
fn installed_m166_walk_preview_streams_without_moving() {
    let start = (62182, 65662);
    let (mut world, _) = placed_scene(5000, start);
    let active = world.cache.active.clone();
    let target = (62062, 65662);
    assert!(!world.cache.entries.contains_key(&tile_sector_id(target)));
    assert_eq!(world.preview_walk_segment(&[start, target]), None);
    let deadline = Instant::now() + Duration::from_secs(90);
    while !world.cache.entries.contains_key(&tile_sector_id(target)) {
        assert!(Instant::now() < deadline);
        if !world.receive() {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    assert_eq!(world.cache.active, active);
    assert_eq!(world.player_map_position().unwrap().0, start);
    assert!(!world.player_moving());
    assert!(
        world.cache.entries[&tile_sector_id(target)]
            .0
            .collision
            .is_some()
    );
}
