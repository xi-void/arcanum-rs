use super::*;
use crate::camera::Zoom;
use shrouded_hills::{arrive, checkpoint, restore};

const SCHUYLER: &str = "000000000000000018f299976febe91000002e9a00000006";
const TARANT: &str = "000000000000000018f2e8f9af2f4f860001f1e400000001";
const HD: (u32, u32) = (1920, 1080);

pub(super) fn settle_view(world: &mut InteractiveWorld, camera: &Camera, zoom: Zoom) {
    let deadline = Instant::now() + Duration::from_secs(120);
    while !world.prepare_view(camera, HD, zoom, (0, 0)).unwrap().ready {
        assert!(Instant::now() < deadline);
        if !world.receive() {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
#[ignore = "installed M166 Tarant save"]
fn installed_m167_zoom_does_not_activate_distant_scripts() {
    let (mut w, mut r) = restore(&checkpoint(TARANT));
    let mut camera = w.region.camera(w.reference).unwrap();
    camera.pan((7, -11), HD);
    let center = camera.position();
    settle_view(&mut w, &camera, Zoom::One);
    let tick = |w: &mut InteractiveWorld, r: &mut InventoryReader| {
        r.tick_tile_scripts(w);
        r.tick_heartbeats(w, Duration::ZERO, HD);
        r.tick_combat(w, Duration::ZERO);
    };
    tick(&mut w, &mut r);
    tick(&mut w, &mut r);
    let sectors = w.cache.active.clone();
    let state = serde_json::to_value(w.script_state()).unwrap();
    let events = w.heartbeat_report();
    let combat = w.combat_report();
    let (x, y) = w.reference;
    assert!(w.in_script_vicinity((x, y), (x + 26, y)));
    assert_eq!(super::super::super::heartbeat::AI_RANGE, 30);
    assert!(
        !w.prepare_view(&camera, HD, Zoom::Quarter, (0, 0))
            .unwrap()
            .ready
    );
    assert_eq!(w.cache.active, sectors);
    // Supersede an outstanding wide request without dismantling the old scene.
    settle_view(&mut w, &camera, Zoom::Three);
    for zoom in Zoom::ALL {
        camera.resize(HD);
        assert_eq!(camera.position(), center);
        settle_view(&mut w, &camera, zoom);
        assert_eq!(w.cache.simulation_sectors(), sectors);
        if zoom == Zoom::Quarter {
            assert!(w.cache.active.len() > 12);
        }
        assert!(!w.in_script_vicinity((x, y), (x + 27, y)));
        tick(&mut w, &mut r);
        assert_eq!(w.heartbeat_report(), events, "{zoom:?}");
        assert_eq!(w.combat_report(), combat, "{zoom:?}");
        assert_eq!(
            serde_json::to_value(w.script_state()).unwrap(),
            state,
            "{zoom:?}"
        );
        assert!(w.conversation().is_none() && w.transition.is_none());
    }
}

#[test]
#[ignore = "installed Shrouded Hills and exterior sectors"]
fn installed_m167_six_points_with_cold_final_leg() {
    let start = (90236, 84209);
    let inn = (90228, 84211);
    let end = (90241, 84209);
    let route = [
        start,
        inn,
        (90230, 84211),
        start,
        (90237, 84209),
        (90238, 84209),
        end,
    ];
    for (before, after, interval) in [
        (Zoom::One, Zoom::Quarter, 40),
        (Zoom::Quarter, Zoom::One, 40),
        // A sufficiently delayed return reaches a reclosed inn door.
        (Zoom::One, Zoom::Quarter, 250),
    ] {
        let (mut w, mut r) = placed_scene(5000, start);
        let mut camera = w.region.camera(start).unwrap();
        // Keep the party and the inn, but detach far enough that the
        // sector across the street is outside even the quarter-scale view.
        camera.pan((6400, -3200), HD);
        settle_view(&mut w, &camera, before);
        let active = w.cache.active.clone();
        assert!(active.contains(&tile_sector_id(start)));
        for at in w.party_navigation_tiles() {
            assert!(active.contains(&tile_sector_id(at)));
        }
        let cold = tile_sector_id(end);
        assert!(!active.contains(&cold));
        w.cache.entries.remove(&cold);
        for n in 2..route.len() {
            assert_eq!(
                w.preview_walk_segment(&route[..n]),
                Some(true),
                "leg {}",
                n - 1
            );
        }
        assert_eq!(w.preview_walk_segment(&route), None);
        let deadline = Instant::now() + Duration::from_secs(90);
        while !w.cache.entries.contains_key(&cold) {
            assert!(Instant::now() < deadline);
            if !w.receive() {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        assert_eq!(w.preview_walk_segment(&route), Some(true));
        assert_eq!(w.cache.active, active);
        assert_eq!(w.player_map_position().unwrap().0, start);
        assert_eq!(
            w.preview_walk_segment(&[start, (start.0 + 201, start.1)]),
            Some(false)
        );
        w.walk_waypoints(&route[1..], true).unwrap();
        let mut next = 1;
        let mut opened = false;
        for i in 0..500 {
            let now = Duration::from_millis(i * interval);
            w.advance_effects(now);
            w.advance_player(now, None);
            r.read_scenery(&mut w);
            r.tick_tile_scripts(&mut w);
            opened |= w.door_states().poses.values().any(|change| change.open);
            if i == 2 {
                assert!(w.player_moving());
            }
            settle_view(&mut w, &camera, if i < 2 { before } else { after });
            if w.player_map_position().unwrap().0 == route[next] {
                next += 1;
                if next == route.len() {
                    break;
                }
            }
            if !w.player_moving() {
                break;
            }
        }
        assert!(opened);
        if interval == 250 {
            assert_eq!(next, 3);
            assert!(w.door_states().poses.values().any(|change| !change.open));
            assert_eq!(w.notice.as_deref(), Some("Walking route is blocked"));
            assert!(!w.player_moving());
            continue;
        }
        assert_eq!(
            next,
            route.len(),
            "{before:?} at {:?}, {:?} {:?}",
            w.player_map_position(),
            w.notice,
            w.debug_navigation()
        );
    }
}

#[test]
#[ignore = "installed M165 expert melee checkpoint"]
fn installed_m167_combat_picks_at_all_scales() {
    let (mut w, mut r) = restore(&checkpoint(
        "000000000000000018f2abb5d511095b0000f61300000000",
    ));
    let camera = w.region.camera(w.reference).unwrap();
    let now = Duration::ZERO;
    for z in Zoom::ALL {
        settle_view(&mut w, &camera, z);
        let viewport = z.logical(HD);
        let target = *w
            .cache
            .active_actors
            .keys()
            .find(|&&k| w.cache.npc(k).is_some_and(|(_, tile)| tile == (99, 92)))
            .unwrap();
        let draw = w
            .cache
            .visible_raster(
                w.cache.raster_index(target).unwrap(),
                Viewport::new(camera.position(), viewport),
                now,
            )
            .unwrap();
        let ((x, y), (width, height)) = scaled_sprite_rect(draw.sprite, draw.scale);
        let (left, top) = z.anchor((x as i32, y as i32));
        let (right, bottom) = z.anchor(((x + width) as i32, (y + height) as i32));
        let point = std::iter::once(((left + right) / 2, (top + bottom) / 2))
            .chain(
                (top..bottom)
                    .rev()
                    .flat_map(|v| (left..right).map(move |u| (u, v))),
            )
            .map(|(u, v)| z.pixel((u as u32, v as u32)))
            .find(|&(u, v)| {
                w.cache.pick(
                    (
                        i64::from(u) - i64::from(viewport.0 / 2),
                        i64::from(v) - i64::from(viewport.1 / 2),
                    ),
                    w.reference,
                    now,
                ) == Some(target)
            })
            .unwrap();
        w.update_hover(Some(point), viewport, &camera, now, Some(&mut r));
        assert_eq!(w.cache.hover, Some(target));
        let npc = r.examined_npc(&mut w).unwrap();
        assert_eq!(npc.name, "Zombie");
        assert_eq!(npc.combat_hint.unwrap().percent, 125);
        w.update_hover(None, viewport, &camera, now, None);
    }
}

#[test]
#[ignore = "installed data and isolated M167 playtest store"]
fn installed_m167_checkpoints() {
    use crate::content::travel::Clock;
    let store = save::Store::user().unwrap();
    assert!(
        store
            .directory()
            .ends_with("m167-playtest/arcanum-rs/saves")
    );
    for (name, slot, hour) in [
        ("Tarant daytime", TARANT, Some(12)),
        ("Tarant nighttime", TARANT, Some(23)),
        ("Caladon", SCHUYLER, Some(23)),
        (
            "Shrouded Hills",
            "000000000000000018f2e8efcfbfb2810001f1e400000000",
            None,
        ),
        ("Schuyler basement", SCHUYLER, None),
        (
            "Schuyler combat",
            "000000000000000018f2abb5d511095b0000f61300000000",
            None,
        ),
    ] {
        let mut state = checkpoint(slot);
        if name == "Caladon" {
            let (mut original, _) = restore(&state);
            let (world, _) = arrive(&mut original, &mut state, 5000, (102630, 116943));
            world.cache.validate_arrival((102630, 116943)).unwrap();
            snapshot(&world, &mut state);
        }
        state.camera_offset = None;
        if let Some(hour) = hour {
            let mut clock = Clock::from_save(state.clock);
            clock.set_hour(hour, Duration::ZERO);
            state.clock = clock.for_save(Duration::ZERO);
        }
        let label = format!("M167 - {name}");
        let find = || {
            store
                .slots()
                .unwrap()
                .into_iter()
                .find(|slot| slot.metadata.as_ref().is_ok_and(|m| m.name == label))
        };
        if find().is_none() && std::env::var("ARCANUM_M167_EXPORT").as_deref() == Ok("1") {
            pit::write_playtest(&state, &label, None);
        }
        let id = find()
            .expect("create isolated slots with ARCANUM_M167_EXPORT=1")
            .id;
        let saved = checkpoint(&id);
        assert_eq!(saved.tile, state.tile);
        assert_eq!(saved.clock, state.clock);
        assert_eq!(
            serde_json::to_value(&saved.scripts).unwrap(),
            serde_json::to_value(&state.scripts).unwrap()
        );
        let (world, _) = restore(&saved);
        assert_eq!(world.player_map_position().unwrap().0, state.tile);
        eprintln!("{label} {id} {:?} hour {}", state.tile, state.clock.0 % 24);
    }
}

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
