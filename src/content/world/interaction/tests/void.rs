use super::*;
use crate::content::{script::SpellRequest, travel::Clock};

const HUB: Tile = (1049, 1049);

fn cross(w: &mut InteractiveWorld, r: &mut InventoryReader, pad: Tile) -> (Destination, u8) {
    w.walk_to_tile(pad, false).unwrap();
    for step in 0..180 {
        w.advance_player(Duration::from_millis(step * 500), None);
        r.tick_tile_scripts(w);
        // The viewer changes scenes at the first tile of the pad the route enters.
        if let Some(transition) = w.take_transition() {
            return transition;
        }
    }
    panic!(
        "No crossing on the route to {pad:?} from {:?}",
        w.player_map_position()
    );
}

#[test]
#[ignore = "requires installed original Void scripts and sectors"]
fn installed_void_hub_and_island_scripts() {
    let (mut hub, mut r) = placed_scene(5007, HUB);
    for (number, pad, island) in [
        (2549, (1039, 1039), (1077, 875)),
        (2550, (1037, 1046), (942, 843)),
        (2551, (1038, 1054), (915, 991)),
        (2552, (1046, 1061), (947, 1100)),
        (2553, (1054, 1061), (1068, 1166)),
        (2554, (1060, 1055), (1159, 1178)),
        (2555, (1061, 1047), (1161, 1102)),
        (2556, (1055, 1039), (1173, 1060)),
        (2557, (1046, 1036), (1167, 865)),
    ] {
        let (script, initial) = hub.cache.tile_script(pad).unwrap();
        assert_eq!(script, number);
        let program = Script::load(r.resources(), script).unwrap();
        let owner = Attachment {
            owner: "tile".into(),
            event: Event::Tile,
            script,
            initial,
        };
        for (actor, worn, expected) in [
            (Actor::Player, false, Some(island)),
            (Actor::Player, true, Some(HUB)),
            (Actor::Mobile, false, None),
        ] {
            let mut input = invocation(&owner, 12, pad, None);
            input.triggerer = actor;
            let mut state = State::default();
            state.tile_worn = Some(if worn {
                [2857].into()
            } else {
                Default::default()
            });
            program
                .execute_in(r.resources(), &input, &mut state)
                .unwrap();
            assert_eq!(
                state.journey.map(|j| j.destination),
                expected.map(|tile| Destination {
                    map: Some(5007),
                    tile
                })
            );
            if expected.is_some() {
                assert_eq!(
                    state.spell_requests,
                    [SpellRequest::ScriptEye {
                        eye: 27,
                        target: None
                    }]
                );
            } else {
                assert!(state.spell_requests.is_empty());
            }
        }
    }
    assert_eq!(
        cross(&mut hub, &mut r, (1039, 1039)).0,
        Destination {
            map: Some(5007),
            tile: (1077, 875)
        }
    );
    let (mut island, mut r) = placed_scene(5007, (1060, 832));
    let id = inventory::parse_id("2:4e238da67d846e4fa195c7bae4ccf3bf").unwrap();
    let key = island.actor_order(id).unwrap();
    let actor = Actor::Npc(id, island.cache.npc(key).unwrap().0.script_name());
    island.cache.enter_script_tile((1061, 832), actor);
    r.tick_tile_scripts(&mut island);
    assert!(island.transition.is_none() && island.actor_order(id).is_none());
    let saved = serde_json::to_value(island.save_objects()).unwrap();
    assert_eq!(
        saved["magick"]["offsets"][id.key()]["tile"],
        serde_json::json!(HUB)
    );
    island.advance_effects(Duration::ZERO);
    assert!(
        island
            .take_sounds()
            .any(|s| matches!(s, SoundEvent::Effect(9010)))
    );
    assert_eq!(
        cross(&mut island, &mut r, (1061, 832)).0,
        Destination {
            map: Some(5007),
            tile: HUB
        }
    );
}

#[test]
#[ignore = "requires installed data and the isolated voidportalsnotworking campaign slot"]
fn installed_void_campaign_crossings() {
    let store = save::Store::user().unwrap();
    if std::env::var_os("ARCANUM_VOID_RESUME").is_some() {
        let s = store.load("auto").unwrap();
        let (mut w, mut r) = tulla::restore(&s);
        assert_eq!(w.player_map_position().unwrap().0, (1068, 1166));
        assert_eq!(w.script_state().followers, s.scripts.followers);
        assert_eq!(
            serde_json::to_value(w.save_objects()).unwrap()["items"],
            serde_json::to_value(&s.objects).unwrap()["items"]
        );
        r.tick_tile_scripts(&mut w);
        assert!(w.transition.is_none());
        return;
    }
    let slot = store
        .slots()
        .unwrap()
        .into_iter()
        .find(|slot| {
            slot.metadata
                .as_ref()
                .is_ok_and(|m| m.name == "voidportalsnotworking")
        })
        .expect("requires the M134 campaign fixture");
    let mut s = store.load(&slot.id).unwrap();
    let mut clock = Clock::from_save(s.clock);
    let temp = save::Store::temporary();
    let (mut w, mut r) = tulla::restore(&s);
    let state = w.script_state().clone();
    let objects = serde_json::to_value(w.save_objects()).unwrap();
    let party = r.party_portraits(&w);
    assert!(
        r.contents(&w, None)
            .unwrap()
            .entries
            .iter()
            .any(|entry| entry.name == "Vendigroth Device")
    );
    for (pad, arrival) in [((1038, 1191), (947, 1100)), ((938, 1100), (1068, 1166))] {
        save_at(&w, &mut s, &temp, "Before crossing");
        (w, r) = tulla::restore(&temp.load("auto").unwrap());
        let (dest, facing) = cross(&mut w, &mut r, pad);
        assert_eq!(
            dest,
            Destination {
                map: Some(5007),
                tile: arrival
            }
        );
        (w, r) = pit::arrive(&mut w, &mut s, &mut clock, dest);
        w.cache.player.as_mut().unwrap().set_facing(facing);
        r.tick_magick(&mut w, clock.game_second(Duration::ZERO), Duration::ZERO);
        assert!(w.cache.effects.contains_key(&(None, 27)));
        w.advance_effects(Duration::ZERO);
        assert_eq!(
            w.take_sounds()
                .filter(|s| matches!(s, SoundEvent::Effect(9010)))
                .count(),
            1
        );
        r.tick_tile_scripts(&mut w);
        r.tick_magick(&mut w, clock.game_second(Duration::ZERO), Duration::ZERO);
        w.advance_effects(Duration::ZERO);
        assert_eq!(
            w.take_sounds()
                .filter(|s| matches!(s, SoundEvent::Effect(9010)))
                .count(),
            usize::from(arrival == (1068, 1166)),
            "sector entry at {arrival:?}"
        );
        r.tick_combat(&mut w, Duration::ZERO);
        r.tick_combat(&mut w, Duration::from_secs(1));
        save_at(&w, &mut s, &temp, "After crossing");
        (w, r) = tulla::restore(&temp.load("auto").unwrap());
        r.tick_tile_scripts(&mut w);
        r.tick_magick(&mut w, clock.game_second(Duration::ZERO), Duration::ZERO);
        assert_eq!(w.player_map_position().unwrap().0, arrival);
        assert!(w.transition.is_none() && !w.player_moving());
        assert!(!w.cache.effects.contains_key(&(None, 27)));
        let saved = serde_json::to_value(w.save_objects()).unwrap();
        for key in ["items", "accounts", "character", "hotkeys"] {
            assert!(
                saved[key] == objects[key],
                "{key} changed during a crossing"
            );
        }
        for (id, follower) in &state.followers {
            let offset = &saved["magick"]["offsets"][id];
            if follower.waiting {
                assert_eq!(offset, &objects["magick"]["offsets"][id]);
            } else {
                assert_eq!(offset["map"], w.map);
                let at: Tile = serde_json::from_value(offset["tile"].clone()).unwrap();
                assert!(at.0.abs_diff(arrival.0) <= 2 && at.1.abs_diff(arrival.1) <= 2);
            }
        }
        let after = r.party_portraits(&w);
        assert_eq!(party.len(), after.len());
        for (a, b) in party.iter().zip(after) {
            assert_eq!((&a.id, a.health, a.fatigue), (&b.id, b.health, b.fatigue));
        }
        let mut before = serde_json::to_value(&state).unwrap();
        if arrival == (1068, 1166) {
            // This sector's first-entry SCR 3041 plays its own effect and marks the visit.
            before["flags"]["2740"] = true.into();
        }
        let after = serde_json::to_value(w.script_state()).unwrap();
        for key in [
            "followers",
            "quests",
            "flags",
            "variables",
            "reputations",
            "story_state",
        ] {
            assert_eq!(before[key], after[key], "{key} changed during a crossing");
        }
    }
    let child_store = temp.directory().join("arcanum-rs/saves");
    std::fs::create_dir_all(&child_store).unwrap();
    std::fs::copy(
        temp.directory().join("auto.ars"),
        child_store.join("auto.ars"),
    )
    .unwrap();
    let resumed = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            std::thread::current().name().unwrap(),
        ])
        .env("XDG_DATA_HOME", temp.directory())
        .env("ARCANUM_VOID_RESUME", "1")
        .status()
        .unwrap();
    assert!(resumed.success());
    std::fs::remove_dir_all(temp.directory()).unwrap();
}

#[test]
#[ignore = "requires installed prison, cave and fortress resources"]
fn installed_void_interior_transitions() {
    for (map, from, record, dest_map, tile) in [
        (5007, (932, 1126), (1140850702, 54), 5071, (361, 349)),
        (5071, (361, 349), (335544325, 164), 5007, (932, 1126)),
    ] {
        let (mut world, mut reader) = placed_scene(map, from);
        world.use_world_object(record, false).unwrap();
        for step in 0..40 {
            world.advance_player(Duration::from_millis(step * 500), None);
            reader.read_scenery(&mut world);
            if world.transition.is_some() {
                break;
            }
        }
        assert_eq!(
            world.take_transition().unwrap().0,
            Destination {
                map: Some(dest_map),
                tile
            }
        );
    }
    let (mut prison, mut reader) = placed_scene(5071, (351, 308));
    assert_eq!(
        cross(&mut prison, &mut reader, (351, 307)).0,
        Destination {
            map: Some(5007),
            tile: (1077, 875)
        }
    );
    assert!(prison.script_state().journey.is_none());
    for (number, map, tile) in [
        (2645, 5007, (1052, 871)),
        (2724, 5074, (435, 379)),
        (2723, 5007, (957, 996)),
    ] {
        let script = Script::load(reader.resources(), number).unwrap();
        assert_eq!(
            crate::content::jumps::decode_use(script.code()).unwrap(),
            Destination {
                map: Some(map),
                tile
            }
        );
    }
    let jumps = crate::content::jumps::load(reader.resources(), "void-kerghans castle").unwrap();
    assert_eq!(jumps.len(), 4);
    for (from, to) in [
        ((653, 93), (564, 96)),
        ((565, 96), (654, 93)),
        ((439, 71), (552, 105)),
        ((553, 106), (439, 72)),
    ] {
        assert_eq!(
            jumps[&from],
            Destination {
                map: Some(5072),
                tile: to
            }
        );
    }
    for (script, has_reputation, expected) in [
        (3069, false, None),
        (3069, true, Some((426, 109))),
        (3070, false, Some((96, 667))),
    ] {
        let attachment = Attachment {
            owner: "tile".into(),
            event: Event::Tile,
            script,
            initial: Default::default(),
        };
        let program = Script::load(reader.resources(), script).unwrap();
        let mut state = State::default();
        state.set_reputation(1068, has_reputation);
        program
            .execute_in(
                reader.resources(),
                &invocation(&attachment, 12, (0, 0), None),
                &mut state,
            )
            .unwrap();
        assert_eq!(
            state.journey.map(|j| j.destination),
            expected.map(|tile| Destination {
                map: Some(5072),
                tile
            })
        );
    }
}
