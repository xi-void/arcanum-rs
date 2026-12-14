use super::*;
use crate::content::{
    map_atlas::Atlas,
    travel::{Clock, Journey, TravelMap},
};
use npc::tests::{actors, reply, restored_scene};

fn reference(variable: &str) -> (save::State, InteractiveWorld, InventoryReader, Clock) {
    let slot = std::env::var(variable).unwrap();
    let s = save::Store::user().unwrap().load(&slot).unwrap();
    let (mut w, reader) = restored_scene(
        &s.map,
        Some(s.tile),
        Some((&s.objects, &s.doors[&s.map], &s.scripts)),
    );
    let clock = Clock::from_save(s.clock);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    (s, w, reader, clock)
}

#[test]
#[ignore = "requires installed data and ARCANUM_WHEEL_SLOT in an isolated store"]
fn installed_wheel_entrance() {
    for already_equipped in [true, false] {
        entrance(already_equipped);
    }
}

fn entrance(already_equipped: bool) {
    use crate::content::character::EquipmentSlot;
    let (mut s, mut w, mut reader, _) = reference("ARCANUM_WHEEL_SLOT");
    let key = w
        .cache
        .ordered
        .iter()
        .find_map(|r| match &w.cache.target(r.key)?.action {
            Action::SceneryUse(h) if h.0.script == 1201 => Some(r.key),
            _ => None,
        })
        .unwrap();
    let tile = (61043, 42558);
    assert_eq!(w.cache.tile_script(tile).unwrap().0, 1202);
    w.cache.hover = Some(key);
    assert!(reader.examined_object(&mut w).is_none());
    let id = reader
        .contents(&w, None)
        .unwrap()
        .equipment
        .into_iter()
        .find(|i| i.prototype == 8227)
        .unwrap()
        .id;
    let mut tick = 0;
    if !already_equipped {
        reader
            .change_equipment(&mut w, EquipmentSlot::Helmet, None, None)
            .unwrap();
        walk(&mut w, &mut reader, tile, &mut tick);
        assert!(!w.script_state().global_flag(2095));
        use_scenery(&mut w, &mut reader, key);
        assert!(w.transition.is_none());
        reader
            .change_equipment(&mut w, EquipmentSlot::Helmet, Some(&id), None)
            .unwrap();
        assert!(!w.script_state().global_flag(2095));
    }
    walk(&mut w, &mut reader, tile, &mut tick);
    assert!(
        w.cache.scripts.global_flag(2095),
        "{}",
        w.heartbeat_report()
    );
    let revealed = "art/scenery/ancientcaveentrance.art";
    check_pickable_frame(&w, key, revealed);
    w.cache.hover = Some(key);
    assert!(reader.examined_object(&mut w).is_some());
    if !already_equipped {
        reader
            .change_equipment(&mut w, EquipmentSlot::Helmet, None, None)
            .unwrap();
    }
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "Revealed entrance");
    let mut s = store.load("auto").unwrap();
    let (mut w, mut reader) = restored_scene(
        &s.map,
        Some(s.tile),
        Some((&s.objects, &s.doors[&s.map], &s.scripts)),
    );
    check_pickable_frame(&w, key, revealed);
    let before = serde_json::to_value(w.save_objects()).unwrap();
    let party = reader.party_portraits(&w);
    assert_eq!(party.len(), 1);
    use_scenery(&mut w, &mut reader, key);
    let dest = w.take_transition_with_effect().unwrap().0;
    assert_eq!(
        dest,
        Destination {
            map: Some(5006),
            tile: (696, 96)
        }
    );
    let (mut inside, mut reader) = placed_scene(dest.map.unwrap(), dest.tile);
    inside.inherit_object_state(&mut w);
    assert_eq!(inside.map, "wheel clan");
    assert_eq!(inside.player_map_position().unwrap().0, dest.tile);
    let after = serde_json::to_value(inside.save_objects()).unwrap();
    for field in ["items", "accounts", "character", "hotkeys"] {
        assert_eq!(before[field], after[field], "{field}");
    }
    let inside_party = reader.party_portraits(&inside);
    assert_eq!(party[0].id, inside_party[0].id);
    assert!(npc::in_range(dest.tile, inside_party[0].tile));
    assert_eq!(inside.script_state().followers, s.scripts.followers);
    assert_eq!(inside.script_state().quests, s.scripts.quests);
    assert_eq!(inside.script_state().reputations, s.scripts.reputations);
    assert_eq!(inside.script_state().story_state, s.scripts.story_state);
    save_at(&inside, &mut s, &store, "Inside the Wheel Clan");
    let s = store.load("auto").unwrap();
    assert_eq!(s.map, "wheel clan");
    assert!(s.scripts.global_flag(2095));
    if !already_equipped {
        let exit = inside
            .cache
            .ordered
            .iter()
            .find_map(|r| {
                let destination = inside.cache.target(r.key)?.action.destination()?;
                (destination.map == Some(5000)).then_some(r.key)
            })
            .expect("Wheel Clan return stairs");
        use_scenery(&mut inside, &mut reader, exit);
        let outside = inside.take_transition_with_effect().unwrap().0;
        assert_eq!(outside.tile, (61050, 42562));
        let (mut revisited, mut reader) = placed_scene(outside.map.unwrap(), outside.tile);
        revisited.inherit_object_state(&mut inside);
        check_pickable_frame(&revisited, key, revealed);
        use_scenery(&mut revisited, &mut reader, key);
        assert_eq!(revisited.take_transition_with_effect().unwrap().0, dest);
    }
    std::fs::remove_dir_all(store.directory()).unwrap();
}

#[test]
#[ignore = "requires installed data and ARCANUM_APPROACH_SLOT in an isolated store"]
fn installed_wheel_approach() {
    approach(false);
}

#[test]
#[ignore = "requires installed data and ARCANUM_APPROACH_SLOT in an isolated store"]
fn installed_wheel_road_encounter() {
    approach(true);
}

#[test]
#[ignore = "requires installed Wheel Clan map, apparition SCR and DLG"]
fn installed_wheel_solo_dialogue_and_story_gate() {
    let (mut w, mut reader) = placed_scene(5000, (61050, 42562));
    w.cache.scripts.story_state = 7;
    reader.tick_heartbeats(&mut w, Duration::ZERO, (1280, 720));
    assert!(w.conversation().is_none());
    w.cache.scripts.story_state = 6;
    w.cache.scripts.set_global_flag(2701).unwrap();
    reader.tick_heartbeats(&mut w, Duration::from_secs(10), (1280, 720));
    assert!(w.conversation().is_none());
    w.cache.scripts.story_state = 7;
    w.cache.scripts.set_global_flag(2344).unwrap();
    reader.tick_heartbeats(&mut w, Duration::from_secs(20), (1280, 720));
    for line in [2, 7, 20] {
        reply(&mut reader, &mut w, line);
    }
    assert_eq!(w.conversation().unwrap().turn.line, 33);
    reply(&mut reader, &mut w, 34);
    assert!(w.conversation().is_none());
    assert!(w.character_statistics().current_fatigue <= 0);
}

fn approach(road: bool) {
    let (mut s, mut w, mut reader, mut clock) = reference("ARCANUM_APPROACH_SLOT");
    let atlas = Atlas::load(&mut reader.vfs).unwrap();
    let destination = atlas
        .areas
        .values()
        .find(|a| a.name.contains("Wheel Clan"))
        .unwrap();
    let mut terrain = TravelMap::load(&mut reader.vfs, &w.map).unwrap();
    terrain.observe_blocks(w.script_state());
    let mut route = Vec::new();
    // The reference save is on the Ashbury docks, inside the town map.
    let departure = (32257, 62593);
    let mut camera = w.region.camera(s.tile).unwrap();
    let viewport = (2560, 1440);
    camera.pan(
        project_world_tile((32236, 62546), s.tile).unwrap(),
        viewport,
    );
    let timeout = std::time::Instant::now() + Duration::from_secs(30);
    while !w.prepare(&camera, viewport, (0, 0)).unwrap().ready {
        assert!(
            std::time::Instant::now() < timeout,
            "Loading the outskirts of Ashbury"
        );
        std::thread::sleep(Duration::from_millis(5));
        w.receive();
    }
    walk(&mut w, &mut reader, departure, &mut 0);
    let (mut at, town) = w.player_map_position().unwrap();
    assert!(atlas.travel_available_from(0, 5000, town) && terrain.can_depart(at));
    let mut stops = vec![(60192, 45472)];
    if road {
        stops.extend([(60320, 45344), (61088, 42720)]);
        // An ordinary atlas route that spends a full encounter interval in the chart.
        for _ in 0..2 {
            stops.extend([(61152, 42464), (61088, 42656)]);
        }
    }
    stops.push(destination.tile);
    for stop in stops {
        route.extend(
            terrain
                .route(at, stop)
                .unwrap_or_else(|e| panic!("{at:?} to {stop:?}: {e}")),
        );
        at = stop;
    }
    let mut journey = Journey::new(route, Duration::ZERO).unwrap();
    while let Some(tile) = journey.next_step(journey.deadline()) {
        clock.advance_hours(1);
        if journey.finished() {
            break;
        }
        if let Some(encounter) = reader
            .travel_encounter(&mut w, &terrain, tile, clock.game_second(Duration::ZERO))
            .unwrap()
        {
            let (mut next, _) = placed_scene(5000, tile);
            let group = reader.prepare_encounter(&next, &w, &encounter).unwrap();
            next.inherit_object_state(&mut w);
            group.enter(&mut next, &encounter);
            w = next;
            if actors(&w, Event::Dialogue, 1864)
                .iter()
                .any(|id| id.kind == u16::MAX)
            {
                eprintln!("Road encounter at {tile:?}");
                break;
            }
        }
    }
    if journey.finished() {
        let (mut next, _) = placed_scene(5000, destination.tile);
        next.inherit_object_state(&mut w);
        w = next;
    }
    let now = clock.game_second(Duration::ZERO);
    w.update_ability_time(now);
    reader.tick_script_calls(&mut w, now);
    reader.tick_heartbeats(&mut w, Duration::ZERO, (1280, 720));
    assert!(
        w.conversation().is_some(),
        "at {:?}, {}",
        w.player_map_position(),
        w.heartbeat_report()
    );
    assert!(w.script_state().global_flag(2648));
    let speaker = inventory::parse_id(&w.conversation().unwrap().target).unwrap();
    assert_eq!(speaker.kind == u16::MAX, road);
    for line in [2, 6, 12, 16, 24] {
        reply(&mut reader, &mut w, line);
    }
    assert_eq!(w.conversation().unwrap().turn.line, 29);
    assert!(reader.party_portraits(&w)[0].fatigue[0] <= 0);
    reply(&mut reader, &mut w, 30);
    assert!(w.conversation().is_none());
    assert!(!w.script_state().global_flag(2701));
    assert!(w.character_statistics().current_fatigue <= 0);
    assert_eq!(w.script_state().story_state, s.scripts.story_state);
    assert_eq!(w.script_state().rumors, s.scripts.rumors);
    assert_eq!(w.script_state().quests, s.scripts.quests);
    assert!(reader.present_script_speech(&mut w));
    assert!(
        w.ability_message()
            .contains("Remember what I have shown you")
    );
    let follower = inventory::parse_id(&reader.party_portraits(&w)[0].id).unwrap();
    reader.tick_combat(&mut w, Duration::ZERO);
    for actor in [None, Some(follower)] {
        let frame = w
            .cache
            .inventory
            .combat
            .pose(actor, Duration::ZERO)
            .unwrap();
        assert!(frame.source.virtual_path.ends_with("h.art"));
    }
    let store = save::Store::temporary();
    s.clock = clock.for_save(Duration::ZERO);
    save_at(&w, &mut s, &store, "After the apparition");
    let s = store.load("auto").unwrap();
    let (mut w, mut reader) = restored_scene(
        &s.map,
        Some(s.tile),
        Some((&s.objects, &s.doors[&s.map], &s.scripts)),
    );
    assert!(w.actor_order(speaker).is_some());
    reader.tick_combat(&mut w, Duration::ZERO);
    reader.tick_script_calls(&mut w, now + 95);
    assert!(w.actor_order(speaker).is_some());
    reader.tick_script_calls(&mut w, now + 96);
    assert!(w.actor_order(speaker).is_none());
    reader.tick_heartbeats(&mut w, Duration::ZERO, (1280, 720));
    assert!(w.conversation().is_none());
    w.update_ability_time(now + 3600);
    assert!(!w.combat_blocks_travel());
    let recovered = Duration::from_secs(3);
    reader.tick_combat(&mut w, recovered);
    for actor in [None, Some(follower)] {
        assert!(w.cache.inventory.combat.getting_up(actor, recovered));
    }
    if road {
        let remaining = terrain.route(s.tile, destination.tile).unwrap();
        assert!(!remaining.is_empty());
        for tile in remaining {
            clock.advance_hours(1);
            assert!(
                reader
                    .travel_encounter(&mut w, &terrain, tile, clock.game_second(Duration::ZERO))
                    .unwrap()
                    .is_none()
            );
        }
        let (mut arrived, mut reader) = placed_scene(5000, destination.tile);
        arrived.inherit_object_state(&mut w);
        reader.tick_heartbeats(&mut arrived, Duration::ZERO, (1280, 720));
        assert!(arrived.conversation().is_none());
        assert!(arrived.script_state().global_flag(2648));
        assert_eq!(reader.party_portraits(&arrived).len(), 1);
    }
    std::fs::remove_dir_all(store.directory()).unwrap();
}
