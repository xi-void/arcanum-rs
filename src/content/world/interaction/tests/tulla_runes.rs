use super::*;
use crate::content::script::{Slot, SpellRequest};
use crate::content::travel::Clock;

mod pool;

struct Circuit {
    first: i32,
    variable: i32,
    plates: [Tile; 4],
    door: (Id, Tile),
    canto: (&'static str, Tile),
}

const ELEMENTAL: Circuit = Circuit {
    first: 2214,
    variable: 1070,
    plates: [
        (28434, 31194),
        (28437, 31142),
        (28369, 31138),
        (28389, 31142),
    ],
    door: ((32614908347, 123), (28386, 31142)),
    canto: ("2:00b5b8a350752b4e88e20d20f7f1054c", (28379, 31142)),
};
const PHANTASM: Circuit = Circuit {
    first: 2218,
    variable: 1067,
    plates: [
        (28423, 31142),
        (28391, 31134),
        (28437, 31154),
        (28385, 31154),
    ],
    door: ((32614908347, 250), (28382, 31154)),
    canto: ("2:e176a69480699f4abcc8f06331ea96bc", (28375, 31154)),
};
const NATURE: Circuit = Circuit {
    first: 2222,
    variable: 1068,
    plates: [
        (28426, 31197),
        (28365, 31145),
        (28370, 31199),
        (28385, 31186),
    ],
    door: ((32682017211, 42), (28382, 31186)),
    canto: ("2:f21c9006564bbe489c8d7b13445c4103", (28375, 31186)),
};
const TEMPORAL: Circuit = Circuit {
    first: 2210,
    variable: 1069,
    plates: [
        (28437, 31186),
        (28394, 31205),
        (28365, 31190),
        (28389, 31198),
    ],
    door: ((32682017211, 133), (28386, 31198)),
    canto: ("2:b2a990e82839b949a5e82f5012b05055", (28379, 31198)),
};
const AMULET: &str = "2:4c8de83dcc171c4b8da1a798de089c06";

#[test]
#[ignore = "requires installed Tulla doors, lockpicks and Unlocking Cantrip"]
fn installed_tulla_lock_methods_do_not_open_the_sealed_leaf() {
    use crate::{content::fate::Fate, developer::PlayerCommand, prototype::SerializedPrototypeId};
    let (mut w, mut r) = placed_scene(5000, ELEMENTAL.plates[3]);
    let key = doors::key_at(&w, ELEMENTAL.door.1);
    let door = doors::leaf(&w, key);
    assert_eq!(
        (door.flags, door.use_script, door.unlock_script),
        (0, 1893, 0)
    );
    let street = neighbor(door.tile, door.direction).unwrap();
    w.cache.player.as_mut().unwrap().relocate(street);
    let lock = w.lock_id(key).unwrap();
    let tools = w
        .player_command(
            &mut r.vfs,
            PlayerCommand::AddItem(SerializedPrototypeId(15104), 1),
        )
        .unwrap();
    w.player_command(&mut r.vfs, PlayerCommand::AddFatePoints(2))
        .unwrap();
    w.set_fate(Fate::PickLocks, true).unwrap();
    w.select_tool(tools["items"][0].as_str().unwrap()).unwrap();
    w.ability.request = Some((abilities::Aim::Object(key), w.ability.selected.unwrap()));
    r.resolve_targeted_action(&mut w, Duration::ZERO);
    assert_eq!(w.ability.last.as_ref().unwrap()["outcome"], "success");
    assert!(locked(w.cache.door_states.flags(lock, 0), 12));
    w.player_command(&mut r.vfs, PlayerCommand::SetStat("WP".into(), 18))
        .unwrap();
    let spell = w
        .player_command(
            &mut r.vfs,
            PlayerCommand::LearnSpell("Unlocking Cantrip".into()),
        )
        .unwrap();
    w.set_fate(Fate::MaximumSpell, true).unwrap();
    w.ability.request = Some((
        abilities::Aim::Object(key),
        abilities::Method::Spell(spell["spell"].as_u64().unwrap() as usize),
    ));
    r.resolve_targeted_action(&mut w, Duration::from_secs(2));
    r.resolve_targeted_action(&mut w, Duration::from_secs(4));
    assert!(!locked(w.cache.door_states.flags(lock, 0), 12));
    use_scenery(&mut w, &mut r, key);
    assert!(!access(&w, &ELEMENTAL));
}

fn reference(name: &str) -> save::State {
    let store = save::Store::user().unwrap();
    let slot = store
        .slots()
        .unwrap()
        .into_iter()
        .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name))
        .expect("requires isolated M132 campaign slots");
    store.load(&slot.id).unwrap()
}

fn counter(w: &InteractiveWorld, circuit: &Circuit) -> i32 {
    let attachment = Attachment {
        owner: String::new(),
        event: Event::Tile,
        script: circuit.first,
        initial: Default::default(),
    };
    w.script_state()
        .read(&attachment, Slot::GlobalVariable(circuit.variable))
        .unwrap()
}

fn access(w: &InteractiveWorld, circuit: &Circuit) -> bool {
    let id = circuit.door.0;
    if circuit.first == PHANTASM.first {
        w.door_states().switched_off.contains(&id)
    } else {
        w.door_states().poses.get(&id).is_some_and(|p| p.open)
    }
}

fn rune_art(w: &InteractiveWorld, tile: Tile) -> &str {
    &w.cache
        .ordered
        .iter()
        .find(|r| (r.key.1.2, r.key.1.1) == tile && r.frame.source.virtual_path.contains("_rune_"))
        .unwrap()
        .frame
        .source
        .virtual_path
}

// Shorten travel between districts. Only a committed walk from the approach
// tile fires the SCR. Let the original local controllers process pending flags.
fn approach(w: &mut InteractiveWorld, r: &mut InventoryReader, tile: Tile, tick: &mut u64) {
    let from = (tile.0 + 1, tile.1);
    w.cache.player.as_mut().unwrap().relocate(from);
    let mut camera = w.region.camera(w.reference).unwrap();
    let size = (1280, 720);
    camera.pan(project_world_tile(from, w.reference).unwrap(), size);
    let limit = std::time::Instant::now() + Duration::from_secs(60);
    while !w.prepare(&camera, size, (0, 0)).unwrap().ready {
        assert!(std::time::Instant::now() < limit);
        std::thread::sleep(Duration::from_millis(5));
        w.receive();
    }
    *tick += 12;
    r.tick_heartbeats(w, Duration::from_millis(*tick * 500), size);
}

fn activate(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    circuit: &Circuit,
    step: usize,
    tick: &mut u64,
) {
    let tile = circuit.plates[step];
    approach(w, r, tile, tick);
    assert_eq!(
        w.cache.tile_script(tile).unwrap().0,
        circuit.first + step as i32
    );
    walk(w, r, tile, tick);
    assert!(
        rune_art(w, tile).ends_with("_on.art"),
        "{tile:?} {} {}",
        rune_art(w, tile),
        w.heartbeat_report()
    );
}

fn checkpoint(w: &InteractiveWorld, s: &mut save::State, store: &save::Store, name: &str) {
    s.camera_offset = None;
    save_at(w, s, store, name);
    *s = store.load("auto").unwrap();
}

fn export(s: &save::State, name: &str) {
    if std::env::var_os("ARCANUM_EXPORT_TULLA").is_some() {
        save::Store::user()
            .unwrap()
            .write(
                None,
                save::Metadata {
                    name: name.into(),
                    location: s.map.clone(),
                    hours: s.clock.0,
                    saved_at_ms: 0,
                },
                s,
                &[],
            )
            .unwrap();
    }
}

#[test]
#[ignore = "requires installed data and the earlier isolated tulla portals save"]
fn installed_tulla_elemental_sequence_and_resets() {
    let mut s = reference("tulla portals");
    let (mut tower, _) = tulla::restore(&s);
    let mut clock = Clock::from_save(s.clock);
    let (mut w, mut r) = pit::arrive(
        &mut tower,
        &mut s,
        &mut clock,
        Destination {
            map: Some(5000),
            tile: (28435, 31194),
        },
    );
    drop(tower);
    let store = save::Store::temporary();
    let mut tick = 0;
    assert_eq!(counter(&w, &ELEMENTAL), 0);
    checkpoint(&w, &mut s, &store, "Before the circuit");
    let follower = r.party_portraits(&w)[0].id.clone();
    let id = inventory::parse_id(&follower).unwrap();
    w.complete_follower_order(id, false, None, Some(ELEMENTAL.plates[0]))
        .unwrap();
    for step in 0..20 {
        r.tick_combat(&mut w, Duration::from_secs(step));
        r.tick_tile_scripts(&mut w);
        if w.cache.npc(w.actor_order(id).unwrap()).unwrap().1 == ELEMENTAL.plates[0] {
            break;
        }
    }
    assert_eq!(
        w.cache.npc(w.actor_order(id).unwrap()).unwrap().1,
        ELEMENTAL.plates[0]
    );
    assert_eq!(counter(&w, &ELEMENTAL), 0);
    assert!(rune_art(&w, ELEMENTAL.plates[0]).ends_with("_off.art"));
    (w, r) = tulla::restore(&s);
    walk(&mut w, &mut r, (28435, 31193), &mut tick);
    assert_eq!(counter(&w, &ELEMENTAL), 0);
    activate(&mut w, &mut r, &ELEMENTAL, 3, &mut tick);
    assert_eq!(counter(&w, &ELEMENTAL), 0);
    assert!(!access(&w, &ELEMENTAL));
    activate(&mut w, &mut r, &ELEMENTAL, 0, &mut tick);
    activate(&mut w, &mut r, &ELEMENTAL, 2, &mut tick);
    assert_eq!(counter(&w, &ELEMENTAL), 0);
    approach(&mut w, &mut r, ELEMENTAL.plates[0], &mut tick);
    assert!(rune_art(&w, ELEMENTAL.plates[0]).ends_with("_off.art"));
    assert!(!w.script_state().global_flag(2501));
    for step in 0..4 {
        activate(&mut w, &mut r, &ELEMENTAL, step, &mut tick);
        let expected = (step as i32 + 1).min(3);
        assert_eq!(counter(&w, &ELEMENTAL), expected);
        assert_eq!(access(&w, &ELEMENTAL), step == 3);
        if step == 0 {
            activate(&mut w, &mut r, &ELEMENTAL, 0, &mut tick);
            activate(&mut w, &mut r, &NATURE, 0, &mut tick);
            assert_eq!(counter(&w, &NATURE), 1);
        }
        checkpoint(&w, &mut s, &store, "Elemental circuit");
        (w, r) = tulla::restore(&s);
        assert_eq!(counter(&w, &ELEMENTAL), expected);
        assert_eq!(access(&w, &ELEMENTAL), step == 3);
    }
    assert_eq!(counter(&w, &NATURE), 1);
    std::fs::remove_dir_all(store.directory()).unwrap();
}

#[test]
#[ignore = "requires installed data and the isolated firedoesnotactivate save"]
fn installed_tulla_four_cantos() {
    let mut s = reference("firedoesnotactivate");
    let store = save::Store::temporary();
    let (mut w, mut r) = tulla::restore(&s);
    let mut tick = 0;
    assert_eq!(counter(&w, &ELEMENTAL), 3);
    let art = &w.cache.inventory.scenery_art[&s.map];
    for record in [(32682017212, 122), (32614908348, 36), (32614908347, 69)] {
        assert!(art[&record].1.source.virtual_path.ends_with("_on.art"));
    }
    assert!((2502..=2504).all(|flag| w.script_state().global_flag(flag)));
    let mut held = Vec::new();
    for (i, circuit) in [&ELEMENTAL, &PHANTASM, &NATURE, &TEMPORAL]
        .into_iter()
        .enumerate()
    {
        assert!(!access(&w, circuit));
        let first = if i == 0 { 3 } else { 0 };
        assert_eq!(counter(&w, circuit), first);
        for step in first as usize..4 {
            if i == 0 {
                // From the supplied PC's actual saved position.
                r.tick_heartbeats(&mut w, Duration::ZERO, (1280, 720));
                walk(&mut w, &mut r, circuit.plates[step], &mut tick);
                assert!(rune_art(&w, circuit.plates[step]).ends_with("_on.art"));
            } else {
                if step == 3 && std::env::var_os("ARCANUM_EXPORT_TULLA").is_some() {
                    approach(&mut w, &mut r, circuit.plates[step], &mut tick);
                    let name = ["Fire", "Phantasm", "Nature", "Temporal"][i];
                    let label = format!("M132 - Before {name}");
                    checkpoint(&w, &mut s, &store, &label);
                    export(&s, &label);
                }
                activate(&mut w, &mut r, circuit, step, &mut tick);
            }
            assert_eq!(counter(&w, circuit), (step as i32 + 1).min(3));
            assert_eq!(access(&w, circuit), step == 3);
        }
        assert_eq!(
            w.cache
                .scripts
                .spell_requests
                .contains(&SpellRequest::Sound(8065)),
            i != 2
        );
        r.tick_magick(&mut w, s.clock.0 * 3600, Duration::ZERO);
        // Re-entering the last rune keeps the door accessible without replaying the sound.
        walk(
            &mut w,
            &mut r,
            (circuit.plates[3].0 + 1, circuit.plates[3].1),
            &mut tick,
        );
        walk(&mut w, &mut r, circuit.plates[3], &mut tick);
        assert!(
            !w.cache
                .scripts
                .spell_requests
                .contains(&SpellRequest::Sound(8065))
        );
        assert!(access(&w, circuit));
        for (j, other) in [&ELEMENTAL, &PHANTASM, &NATURE, &TEMPORAL]
            .into_iter()
            .enumerate()
        {
            assert_eq!(access(&w, other), j <= i);
        }
        checkpoint(&w, &mut s, &store, "Opened Tulla doorway");
        (w, r) = tulla::restore(&s);
        assert!(access(&w, circuit));
        assert!(!w.door_states().pending.contains_key(&circuit.door.0));
        walk(&mut w, &mut r, circuit.door.1, &mut tick);
        walk(&mut w, &mut r, circuit.canto.1, &mut tick);
        if i == 0 {
            r.pickup(&mut w, AMULET).unwrap();
            held.push(AMULET);
        }
        r.pickup(&mut w, circuit.canto.0).unwrap();
        r.use_backpack_item(&mut w, circuit.canto.0, false).unwrap();
        assert!(w.script_state().written.is_some());
        w.close_written();
        held.push(circuit.canto.0);
        checkpoint(&w, &mut s, &store, "Collected canto");
        (w, r) = tulla::restore(&s);
        for item in &held {
            assert_eq!(
                w.inspect_item_owner(&mut r.vfs, item).unwrap()["current"]["kind"],
                "player"
            );
            assert!(r.pickup(&mut w, item).is_err());
        }
    }
    // Load the tower and return through its authored exterior/interior Use records.
    let mut clock = Clock::from_save(s.clock);
    for (map, arrival) in [(5031, (507, 221)), (5000, (28378, 31171))] {
        let destination = Destination {
            map: Some(map),
            tile: arrival,
        };
        let key = w
            .cache
            .ordered
            .iter()
            .find_map(|r| {
                (w.cache.target(r.key)?.action.destination() == Some(destination)).then_some(r.key)
            })
            .expect("placed tower transition");
        let at = w.cache.target(key).unwrap().tile;
        approach(&mut w, &mut r, at, &mut tick);
        use_scenery(&mut w, &mut r, key);
        assert_eq!(w.take_transition().unwrap().0, destination);
        (w, r) = pit::arrive(&mut w, &mut s, &mut clock, destination);
    }
    for circuit in [&ELEMENTAL, &PHANTASM, &NATURE, &TEMPORAL] {
        assert!(access(&w, circuit));
        assert_eq!(counter(&w, circuit), 3);
    }
    for item in held {
        assert_eq!(
            w.inspect_item_owner(&mut r.vfs, item).unwrap()["current"]["kind"],
            "player"
        );
    }
    let party = r.party_portraits(&w);
    assert_eq!(party.len(), 2);
    assert!(
        party
            .iter()
            .all(|p| s.scripts.followers.contains_key(&p.id)
                && npc::in_range((28378, 31171), p.tile))
    );
    s.clock = clock.for_save(Duration::ZERO);
    checkpoint(&w, &mut s, &store, "M132 - Amulet and four cantos");
    export(&s, "M132 - Amulet and four cantos");
    std::fs::remove_dir_all(store.directory()).unwrap();
}
