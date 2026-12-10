use super::*;
use crate::content::{character::EquipmentSlot, map_atlas::Atlas, quest::Status};

const PLATES: [Tile; 5] = [
    (28393, 31167),
    (28384, 31169),
    (28387, 31174),
    (28387, 31165),
    (28393, 31173),
];
const PELOJIAN: &str = "2:997bb4f5c89ee54c95e6594ab93192da";
const CONTROLLER: &str = "2:fea5308663912f4dbcdfe3be4300187f";

fn stage(w: &InteractiveWorld) -> i32 {
    let a = Attachment {
        owner: String::new(),
        event: Event::Tile,
        script: 2226,
        initial: Default::default(),
    };
    w.script_state()
        .read(&a, Slot::GlobalVariable(1071))
        .unwrap()
}

fn set_clock(w: &mut InteractiveWorld, r: &mut InventoryReader, clock: &Clock) -> u64 {
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    let second = clock.game_second(Duration::ZERO);
    w.update_ability_time(second);
    r.tick_script_calls(w, second);
    second
}

fn beat(w: &mut InteractiveWorld, r: &mut InventoryReader, second: u64, tick: &mut u64) {
    *tick += 24;
    let elapsed = Duration::from_millis(*tick * 500);
    r.tick_heartbeats(w, elapsed, (1280, 720));
    r.tick_magick(w, second, elapsed);
    r.present_script_speech(w);
}

fn spirit(w: &InteractiveWorld) -> bool {
    w.cache
        .inventory
        .magick
        .actor_spell_flags(inventory::parse_id(PELOJIAN).unwrap())
        & 0x0200_0000
        != 0
}

#[test]
#[ignore = "requires installed data and the isolated M132 - Amulet and four cantos campaign slot"]
fn installed_pelojian_ritual_and_vendigroth() {
    let mut s = reference("M132 - Amulet and four cantos");
    let previous = s.scripts.clone();
    let store = save::Store::temporary();
    let (mut w, mut r) = tulla::restore(&s);
    let mut clock = Clock::from_save(s.clock);
    let second = set_clock(&mut w, &mut r, &clock);
    let party = r.party_portraits(&w);
    assert_eq!(party.len(), 2);
    let xp = w.character_statistics().base[18];
    let inventory = r.contents(&w, None).unwrap();
    let amulet = inventory.entries.iter().find(|e| e.id == AMULET).unwrap();
    assert_eq!(
        (amulet.prototype, amulet.name.as_str()),
        (8181, "Pelojian's Amulet")
    );
    let mut tick = 0;
    assert!(!w.script_state().marked_areas.contains(&22));
    assert_eq!(
        w.script_state().quests.status(1139, false),
        Some(Status::Accepted)
    );
    assert!(!spirit(&w));
    assert_eq!(stage(&w), 0);
    walk(&mut w, &mut r, (28394, 31167), &mut tick);
    checkpoint(&w, &mut s, &store, "M133 - Before Pelojian ritual");
    export(&s, "M133 - Before Pelojian ritual");
    walk(&mut w, &mut r, PLATES[0], &mut tick);
    assert_eq!(stage(&w), 0);
    r.change_equipment(&mut w, EquipmentSlot::Medallion, Some(AMULET), None)
        .unwrap();
    let equipped = serde_json::to_value(w.save_objects()).unwrap()["items"].clone();
    walk(&mut w, &mut r, (28394, 31167), &mut tick);
    for (i, tile) in PLATES.into_iter().enumerate() {
        if i == 4 {
            walk(&mut w, &mut r, (28394, 31173), &mut tick);
            checkpoint(&w, &mut s, &store, "M133 - Before final pressure plate");
            export(&s, "M133 - Before final pressure plate");
        }
        walk(&mut w, &mut r, tile, &mut tick);
        assert_eq!(
            stage(&w),
            i as i32 + 1,
            "plate {i} {}",
            w.heartbeat_report()
        );
        assert!(rune_art(&w, tile).ends_with("_on.art"));
        assert_eq!(w.script_state().global_flag(2552), i == 4);
        if i < 4 {
            beat(&mut w, &mut r, second, &mut tick);
            assert!((2513..=2517).all(|flag| !w.script_state().global_flag(flag)));
            assert!(
                PLATES[..=i]
                    .iter()
                    .all(|&tile| rune_art(&w, tile).ends_with("_on.art"))
            );
        }
        checkpoint(&w, &mut s, &store, "Ritual in progress");
        (w, r) = tulla::restore(&s);
        set_clock(&mut w, &mut r, &clock);
        assert_eq!(stage(&w), i as i32 + 1);
    }
    beat(&mut w, &mut r, second, &mut tick);
    let owner = Some(w.active_npc(PELOJIAN).unwrap());
    for entry in [28, 1362, 1363] {
        assert!(
            w.cache.effects.contains_key(&(owner, entry)),
            "missing overlay {entry}"
        );
    }
    w.advance_effects(Duration::from_millis(tick * 500));
    assert!(
        w.take_sounds()
            .any(|cue| matches!(cue, SoundEvent::Effect(9010)))
    );
    assert!(
        spirit(&w),
        "{} {:?}",
        w.heartbeat_report(),
        w.combat_report()
    );
    checkpoint(&w, &mut s, &store, "M133 - Pelojian apparition");
    export(&s, "M133 - Pelojian apparition");
    (w, r) = tulla::restore(&s);
    let due = w.script_state().next_call().unwrap();
    assert_eq!(due, second + 8);
    clock.advance_seconds(8);
    set_clock(&mut w, &mut r, &clock);
    assert!(spirit(&w));
    assert!(
        r.present_script_speech(&mut w),
        "{:?}",
        serde_json::to_value(w.script_state()).unwrap()["last_call"]
    );
    assert_eq!(
        w.conversation().map(|d| d.turn.line),
        Some(1),
        "{:?}",
        w.dialogue_status
    );
    assert_eq!(
        w.script_state().quests.status(1139, false),
        Some(Status::Completed)
    );
    use npc::tests::reply;
    for line in [2, 6, 10, 18, 37, 40, 19, 43, 20, 46, 17] {
        reply(&mut r, &mut w, line);
    }
    assert_eq!(w.conversation().unwrap().turn.line, 25);
    assert!(w.script_state().marked_areas.contains(&22));
    let mut atlas = Atlas::load(r.resources()).unwrap();
    atlas.discovered = s.discovered.clone();
    assert!(atlas.observe_markers(w.script_state()));
    atlas.select(22, r.resources()).unwrap();
    assert_eq!(atlas.destination.as_ref().unwrap().tile, (19704, 37452));
    assert_eq!(atlas.areas[&22].name, "Vendigroth Ruins");
    let mut terrain = crate::content::travel::TravelMap::load(r.resources(), &s.map).unwrap();
    terrain.observe_blocks(w.script_state());
    // The east pillar exits inside town. World travel unlocks in the next sector.
    let (exterior, _) = placed_scene(5000, (28484, 31171));
    let (outside, town) = exterior.player_map_position().unwrap();
    let map = atlas.catalog.find(&s.map).unwrap();
    assert!(atlas.travel_available_from(map.worldmap.unwrap_or(0), map.id, town));
    assert!(terrain.can_depart(outside));
    drop(exterior);
    let route = terrain
        .route(outside, atlas.destination.as_ref().unwrap().tile)
        .unwrap();
    let mut trip = crate::content::travel::Journey::new(route, Duration::ZERO).unwrap();
    assert!(trip.next_step(trip.deadline()).is_some());
    s.discovered = atlas.discovered;
    for line in [26, 31, 34, 17, 27, 21, 49] {
        reply(&mut r, &mut w, line);
    }
    assert!(w.conversation().is_none());
    assert!(w.script_state().global_flag(2553));
    beat(&mut w, &mut r, due, &mut tick);
    assert!(!spirit(&w));
    assert!(w.script_state().detached[CONTROLLER].contains(&Event::Heartbeat));
    assert_eq!(w.script_state().followers, previous.followers);
    assert_eq!(w.script_state().story_state, previous.story_state);
    assert_eq!(w.script_state().reputations, previous.reputations);
    assert_eq!(w.script_state().rumors, previous.rumors);
    let other_quests = |ledger: &crate::content::quest::Ledger| {
        let mut records = serde_json::to_value(ledger).unwrap();
        for field in ["player", "global"] {
            records[field].as_object_mut().unwrap().remove("1139");
        }
        records
    };
    assert_eq!(
        other_quests(&w.script_state().quests),
        other_quests(&previous.quests)
    );
    assert_eq!(
        serde_json::to_value(w.save_objects()).unwrap()["items"],
        equipped
    );
    for (before, after) in party.iter().zip(r.party_portraits(&w)) {
        assert_eq!(
            (&before.id, before.health, before.fatigue),
            (&after.id, after.health, after.fatigue)
        );
    }
    assert_eq!(w.character_statistics().base[18] - xp, 9900);
    s.clock = clock.for_save(Duration::ZERO);
    checkpoint(&w, &mut s, &store, "M133 - Vendigroth Ruins revealed");
    export(&s, "M133 - Vendigroth Ruins revealed");
    assert!(s.discovered.contains(&22));
    for (map, tile) in [(5031, (507, 221)), (5000, (28378, 31171))] {
        let destination = Destination {
            map: Some(map),
            tile,
        };
        let key = w
            .cache
            .ordered
            .iter()
            .find_map(|r| {
                (w.cache.target(r.key)?.action.destination() == Some(destination)).then_some(r.key)
            })
            .unwrap();
        let at = w.cache.target(key).unwrap().tile;
        approach(&mut w, &mut r, at, &mut tick);
        use_scenery(&mut w, &mut r, key);
        assert_eq!(w.take_transition().unwrap().0, destination);
        (w, r) = pit::arrive(&mut w, &mut s, &mut clock, destination);
    }
    walk(&mut w, &mut r, PLATES[0], &mut tick);
    beat(&mut w, &mut r, due + 60, &mut tick);
    assert_eq!(stage(&w), 5);
    assert!(!spirit(&w));
    assert!(w.conversation().is_none());
    assert_eq!(w.character_statistics().base[18] - xp, 9900);
    assert!(w.script_state().marked_areas.contains(&22));
    std::fs::remove_dir_all(store.directory()).unwrap();
}

#[test]
#[ignore = "requires installed data and the isolated M132 campaign slot"]
fn installed_pelojian_midnight_preview_and_equipment() {
    let s = reference("M132 - Amulet and four cantos");
    let (mut w, mut r) = tulla::restore(&s);
    let mut tick = 0;
    let mut clock = Clock::from_save((s.clock.0 / 24 * 24 + 23, 0));
    clock.advance_seconds(3599);
    let mut now = set_clock(&mut w, &mut r, &clock);
    // The party is together at the tower in this save. Give the original to a follower.
    let follower = r.party_portraits(&w)[0].id.clone();
    let transfer = r
        .transfer(&mut w, AMULET, "player", &follower, None)
        .unwrap();
    assert_eq!(transfer["auto_equipped"], true);
    walk(&mut w, &mut r, (28394, 31167), &mut tick);
    for circuit in [&ELEMENTAL, &PHANTASM, &NATURE, &TEMPORAL] {
        r.drop_item(&mut w, circuit.canto.0).unwrap();
    }
    walk(&mut w, &mut r, PLATES[0], &mut tick);
    assert_eq!(stage(&w), 0);
    // The spiral is four tiles from the center, on the walkable rim of the pool.
    let near = PLATES[1];
    walk(&mut w, &mut r, near, &mut tick);
    beat(&mut w, &mut r, now, &mut tick);
    assert!(!spirit(&w));
    clock.advance_seconds(1);
    now = set_clock(&mut w, &mut r, &clock);
    beat(&mut w, &mut r, now, &mut tick);
    assert!(spirit(&w), "{}", w.heartbeat_report());
    r.present_script_speech(&mut w); // Attached Dialog script's floating line.
    assert!(
        w.ability.message.contains("says nothing"),
        "{}",
        w.heartbeat_report()
    );
    assert!(w.conversation().is_none());
    assert!(!w.script_state().marked_areas.contains(&22));
    clock.advance_seconds(7199);
    now = set_clock(&mut w, &mut r, &clock);
    beat(&mut w, &mut r, now, &mut tick);
    assert!(spirit(&w));
    clock.advance_seconds(1);
    now = set_clock(&mut w, &mut r, &clock);
    beat(&mut w, &mut r, now, &mut tick);
    assert!(!spirit(&w));
    // Bring the medallion's wearer across the symbol through an ordinary movement order.
    let id = inventory::parse_id(&follower).unwrap();
    w.complete_follower_order(id, false, None, Some(PLATES[0]))
        .unwrap();
    for step in 0..90 {
        r.tick_combat(&mut w, Duration::from_secs(step));
        r.tick_tile_scripts(&mut w);
        if w.cache.npc(w.actor_order(id).unwrap()).unwrap().1 == PLATES[0] {
            break;
        }
    }
    assert_eq!(
        w.cache.npc(w.actor_order(id).unwrap()).unwrap().1,
        PLATES[0]
    );
    assert_eq!(stage(&w), 0);
    walk(&mut w, &mut r, (28394, 31167), &mut tick);
    // Move the follower's medallion to their backpack, keeping its identity.
    r.transfer(&mut w, AMULET, &follower, &follower, None)
        .unwrap();
    assert_eq!(
        w.inspect_item_owner(r.resources(), AMULET).unwrap()["current"]["kind"],
        "original_object"
    );
    walk(&mut w, &mut r, PLATES[1], &mut tick);
    assert_eq!(stage(&w), 0);
    assert!(rune_art(&w, PLATES[1]).ends_with("_off.art"));
    walk(&mut w, &mut r, (28394, 31167), &mut tick);
    r.transfer(&mut w, AMULET, &follower, "player", None)
        .unwrap();
    r.change_equipment(&mut w, EquipmentSlot::Medallion, Some(AMULET), None)
        .unwrap();
    // Check the stepping actor separately, even when the local-PC equipment test would pass.
    let mut time = 90;
    for dest in [(28394, 31166), PLATES[0], (28394, 31166)] {
        w.complete_follower_order(id, false, None, Some(dest))
            .unwrap();
        for _ in 0..20 {
            time += 1;
            r.tick_combat(&mut w, Duration::from_secs(time));
            r.tick_tile_scripts(&mut w);
            if w.cache.npc(w.actor_order(id).unwrap()).unwrap().1 == dest {
                break;
            }
        }
        assert_eq!(w.cache.npc(w.actor_order(id).unwrap()).unwrap().1, dest);
        assert_eq!(stage(&w), 0);
    }
    clock.advance_hours(21);
    clock.advance_seconds(3599);
    set_clock(&mut w, &mut r, &clock);
    for (tile, expected) in [
        (PLATES[0], 1),
        ((28394, 31167), 1),
        (PLATES[0], 1),
        (PLATES[2], 0),
        (PLATES[0], 1),
    ] {
        walk(&mut w, &mut r, tile, &mut tick);
        assert_eq!(stage(&w), expected);
    }
    r.change_equipment(&mut w, EquipmentSlot::Medallion, None, None)
        .unwrap();
    walk(&mut w, &mut r, PLATES[1], &mut tick);
    assert_eq!(stage(&w), 1);
    clock.advance_seconds(1);
    set_clock(&mut w, &mut r, &clock);
    r.change_equipment(&mut w, EquipmentSlot::Medallion, Some(AMULET), None)
        .unwrap();
    walk(&mut w, &mut r, (28385, 31169), &mut tick);
    for (i, tile) in PLATES.into_iter().skip(1).enumerate() {
        walk(&mut w, &mut r, tile, &mut tick);
        assert_eq!(stage(&w), i as i32 + 2);
    }
    r.change_equipment(&mut w, EquipmentSlot::Medallion, None, None)
        .unwrap();
    // Exercise the alternate authored response tree on this disposable branch of the save.
    w.player_command(
        r.resources(),
        crate::developer::PlayerCommand::SetStat("IN".into(), 1),
    )
    .unwrap();
    now = set_clock(&mut w, &mut r, &clock);
    walk(&mut w, &mut r, near, &mut tick);
    beat(&mut w, &mut r, now, &mut tick);
    assert!(spirit(&w));
    assert_eq!(w.conversation().unwrap().turn.line, 1);
    assert_eq!(stage(&w), 5);
    for line in [3, 7, 11, 22, 28, 23, 49] {
        npc::tests::reply(&mut r, &mut w, line);
    }
    assert!(w.script_state().marked_areas.contains(&22));
}
