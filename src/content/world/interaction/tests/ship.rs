use super::*;
use crate::content::{map_atlas::Atlas, quest::Status, save, travel::Clock};
use npc::tests::{actors, reply, restored_scene};

fn save_at(w: &InteractiveWorld, state: &mut save::State, store: &save::Store, name: &str) {
    state.map = w.map.clone();
    state.tile = w.player_map_position().unwrap().0;
    state.scripts = w.script_state().clone();
    state.objects = w.save_objects();
    state
        .doors
        .insert(w.map.clone(), w.door_states().for_save());
    state.facing = w.player_facing().unwrap();
    store
        .quicksave(
            save::Metadata {
                name: name.into(),
                location: w.map.clone(),
                hours: state.clock.0,
                saved_at_ms: 0,
            },
            state,
            &[],
        )
        .unwrap();
}

fn write_dock_slot(user: &save::Store, state: &save::State, city: &str) {
    user.write(
        None,
        save::Metadata {
            name: format!("M123 - {city} docks"),
            location: city.into(),
            hours: state.clock.0,
            saved_at_ms: 0,
        },
        state,
        &[],
    )
    .unwrap();
    eprintln!("M123 {city} playtest slot {}", user.recent().unwrap());
}

fn meet_teach(w: &mut InteractiveWorld, reader: &mut InventoryReader) {
    let teach = actors(w, Event::Dialogue, 1061)[0];
    reader.talk_to_actor(w, &teach.key()).unwrap();
    let first = &w.conversation().unwrap().turn;
    let choice = first
        .responses
        .iter()
        .find(|r| {
            r.available && (r.text.contains("we've met") || r.text.contains("again, Captain"))
        })
        .unwrap()
        .id
        .unwrap();
    reply(reader, w, choice);
    if w.conversation().unwrap().turn.line == 51 {
        reply(reader, w, 52);
    }
}

fn paid_offer(w: &mut InteractiveWorld, reader: &mut InventoryReader) {
    meet_teach(w, reader);
    let race = w.character_statistics().race;
    for response in [67, 207 + race, 562] {
        reply(reader, w, response);
    }
    assert_eq!(w.conversation().unwrap().turn.line, 221);
}

#[test]
#[ignore = "requires installed data and ARCANUM_TARANT_SLOT at the docks after the pillar"]
fn installed_ship_voyage() {
    let Ok(slot) = std::env::var("ARCANUM_TARANT_SLOT") else {
        return;
    };
    let user = save::Store::user().unwrap();
    let mut s = user.load(&slot).unwrap();
    let mut clock = Clock::from_save(s.clock);
    assert!(s.scripts.global_flag(1009) && !s.scripts.global_flag(1008));
    assert_eq!(
        s.scripts.quests.status(1014, false),
        Some(Status::Completed)
    );
    assert!(s.scripts.rumors.contains_key(&2023));
    assert!(!s.discovered.contains(&8) && !s.scripts.marked_areas.contains(&8));
    let (mut town, mut reader) = restored_scene(
        &s.map,
        Some(s.tile),
        Some((&s.objects, &s.doors[&s.map], &s.scripts)),
    );
    let start = clock.game_second(Duration::ZERO);
    town.set_game_hour(clock.hour(Duration::ZERO));
    town.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    town.cache.scripts.game_second = start;
    let source = inventory::parse_id("2:2e408f90c35dd4118f1d00a0cc6511c6").unwrap();
    assert!(actors(&town, Event::Dialogue, 1749).is_empty());
    // At the player's saved tile the source is close enough. A narrow
    // viewport leaves the source off-screen on its first eligible heartbeat.
    reader.tick_heartbeats(&mut town, Duration::ZERO, (32, 32));
    let captains = actors(&town, Event::Dialogue, 1749);
    assert_eq!(captains.len(), 1, "{}", town.heartbeat_report());
    let captain = captains[0];
    assert_ne!(captain, source);
    let store = save::Store::temporary();
    save_at(&town, &mut s, &store, "Tarant docks");
    let prepare = std::env::var("ARCANUM_PREPARE_SHIP_SLOT").ok();
    if prepare.as_deref().is_some_and(|name| name != "ashbury") {
        write_dock_slot(&user, &s, "Tarant");
    }
    let mut s = store.load("auto").unwrap();
    drop((town, reader));
    let (mut town, mut reader) = restored_scene(
        &s.map,
        Some(s.tile),
        Some((&s.objects, &s.doors[&s.map], &s.scripts)),
    );
    assert_eq!(actors(&town, Event::Dialogue, 1749), [captain]);
    let key = town.actor_order(captain).unwrap();
    check_pickable_frame(&town, key, "art/critter/hmm/hmmv1xaa.art");
    pillar::approach(&mut town, &mut reader, key);
    let mut atlas = Atlas::load(&mut reader.vfs).unwrap();
    atlas.discovered.extend(&s.discovered);
    assert!(atlas.select(8, &reader.vfs).is_err());
    for answer in [2, 31, 522, 526] {
        reply(&mut reader, &mut town, answer);
    }
    assert!(town.cache.scripts.marked_areas.contains(&8));
    assert!(atlas.observe_markers(town.script_state()));
    atlas.select(8, &reader.vfs).unwrap();
    assert_eq!(atlas.destination.as_ref().unwrap().area, 8);
    let mut terrain = crate::content::travel::TravelMap::load(&mut reader.vfs, &town.map).unwrap();
    terrain.observe_blocks(town.script_state());
    let destination = atlas.destination.as_ref().unwrap().tile;
    assert!(terrain.has_sector(destination));
    assert!(
        !terrain
            .route(atlas.areas[&21].tile, destination)
            .unwrap()
            .is_empty()
    );
    s.discovered.clone_from(&atlas.discovered);
    save_at(&town, &mut s, &store, "Ashbury marked");
    let marked = store.load("auto").unwrap();
    assert!(marked.scripts.marked_areas.contains(&8) && marked.discovered.contains(&8));
    let (mut port, mut reader) = placed_scene(5000, (32196, 62497));
    port.inherit_object_state(&mut town);
    drop(town);
    if prepare.as_deref() == Some("ashbury") {
        s.camera_offset = None;
        save_at(&port, &mut s, &store, "Ashbury docks");
        write_dock_slot(&user, &s, "Ashbury");
    }
    let gold = port.inventory_counters()[0];
    assert!(gold >= 500);
    paid_offer(&mut port, &mut reader);
    let index = port
        .conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .position(|r| r.id == Some(222))
        .unwrap();
    let removed = i64::try_from(gold - 499).unwrap();
    port.adjust_player_gold(&mut reader.vfs, -removed).unwrap();
    assert!(!reader.choose_dialogue_response(&mut port, index));
    assert_eq!(port.inventory_counters()[0], 499);
    assert!(port.take_transition().is_none());
    assert!(!reader.choose_dialogue_response(&mut port, usize::MAX));
    port.close_dialogue("cancelled");
    paid_offer(&mut port, &mut reader);
    assert!(
        !port
            .conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .any(|r| r.id == Some(222))
    );
    reply(&mut reader, &mut port, 223);
    port.adjust_player_gold(&mut reader.vfs, removed).unwrap();
    assert_eq!(port.inventory_counters()[0], gold);
    assert!(port.take_transition().is_none());
    paid_offer(&mut port, &mut reader);
    reply(&mut reader, &mut port, 222);
    assert_eq!(port.inventory_counters()[0], gold - 500);
    port.close_dialogue("cancelled");
    assert_eq!(port.conversation().unwrap().turn.line, 196);
    reply(&mut reader, &mut port, 198);
    assert!(port.take_transition().is_none());
    meet_teach(&mut port, &mut reader);
    reply(&mut reader, &mut port, 79);
    reply(&mut reader, &mut port, 232);
    assert!(
        port.conversation().is_none(),
        "{}",
        port.dialogue_diagnostic()
    );
    let (dest, _) = port.take_transition().unwrap();
    assert_eq!((dest.map, dest.tile), (Some(5000), (20691, 56027)));
    let objects = serde_json::to_value(port.save_objects()).unwrap();
    let followers = port.cache.scripts.followers.clone();
    let (mut island, mut reader) = placed_scene(dest.map.unwrap(), dest.tile);
    island.inherit_object_state(&mut port);
    island.finish_script_journey(&mut clock, dest);
    island.finish_script_journey(&mut clock, dest);
    let arrived = clock.game_second(Duration::ZERO);
    assert_eq!(arrived - start, 240000);
    assert_eq!(island.inventory_counters()[0], gold - 500);
    assert_eq!(island.cache.scripts.followers, followers);
    assert!(
        followers
            .keys()
            .filter(|id| island.cache.scripts.following(id))
            .all(|id| island.active_npc(id).is_ok())
    );
    assert!(
        island
            .cache
            .scripts
            .marked_areas
            .is_superset(&[8, 19].into())
    );
    assert_eq!(island.cache.scripts.story_state, 6);
    reader.tick_script_calls(&mut island, arrived + 8);
    let teach = actors(&island, Event::Dialogue, 1061);
    assert_eq!(teach.len(), 1);
    assert_eq!(
        island
            .cache
            .npc(island.actor_order(teach[0]).unwrap())
            .unwrap()
            .1,
        (20680, 56024)
    );
    s.clock = clock.for_save(Duration::ZERO);
    save_at(&island, &mut s, &store, "Isle of Despair");
    let s = store.load("auto").unwrap();
    drop((island, reader));
    let (loaded, _) = restored_scene(
        &s.map,
        Some(s.tile),
        Some((&s.objects, &s.doors[&s.map], &s.scripts)),
    );
    let after = serde_json::to_value(loaded.save_objects()).unwrap();
    for field in ["items", "character"] {
        assert_eq!(after[field], objects[field], "{field}");
    }
    assert_eq!(after["magick"]["actors"], objects["magick"]["actors"]);
    assert_eq!(loaded.cache.scripts.followers, followers);
    assert_eq!(loaded.cache.scripts.story_state, 6);
    assert!(s.discovered.contains(&8) && loaded.script_state().marked_areas.contains(&8));
    assert!(
        loaded.cache.scripts.global_flag(1029) && loaded.cache.scripts.rumors.contains_key(&2023)
    );
    assert_eq!(loaded.inventory_counters()[0], gold - 500);
    std::fs::remove_dir_all(store.directory()).unwrap();
}

#[test]
#[ignore = "requires installed Tarant docks and Ashbury dialogue"]
fn installed_ship_fresh_generators_and_free_referral() {
    let (mut town, mut reader) = placed_scene(5000, (62183, 65723));
    reader.tick_heartbeats(&mut town, Duration::ZERO, (1280, 720));
    assert!(actors(&town, Event::Dialogue, 1749).is_empty());
    // The failed on-screen attempt starts the original weekly timer.
    town.cache.scripts.game_second = 604799;
    reader.tick_heartbeats(&mut town, Duration::from_secs(10), (32, 32));
    assert!(actors(&town, Event::Dialogue, 1749).is_empty());
    town.cache.scripts.game_second = 604800;
    reader.tick_heartbeats(&mut town, Duration::from_secs(20), (32, 32));
    let child = actors(&town, Event::Dialogue, 1749);
    assert_eq!(child.len(), 1);
    town.cache.scripts.game_second += 604800;
    reader.tick_heartbeats(&mut town, Duration::from_secs(30), (32, 32));
    assert_eq!(actors(&town, Event::Dialogue, 1749), child);
    drop((town, reader));
    let (mut port, mut reader) = placed_scene(5000, (32196, 62497));
    let teach = actors(&port, Event::Dialogue, 1061)[0];
    port.cache
        .scripts
        .set_player_quest(1015, Status::Mentioned, || crate::content::quest::Origin {
            resource: "fixture".into(),
            mount: "test".into(),
            line: 0,
            object: teach.key(),
        })
        .unwrap();
    port.cache.scripts.set_global_flag(1008).unwrap();
    let gold = port.inventory_counters()[0];
    meet_teach(&mut port, &mut reader);
    for answer in [65, 108, 112] {
        reply(&mut reader, &mut port, answer);
    }
    assert_eq!(port.take_transition().unwrap().0.tile, (20691, 56027));
    assert_eq!(port.inventory_counters()[0], gold);
}
