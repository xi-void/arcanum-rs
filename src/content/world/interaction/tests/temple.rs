use super::*;
use crate::content::quest::Status;
use crate::content::travel::Clock;
use npc::tests::reply;

fn slot(name: &str) -> save::State {
    let store = save::Store::user().unwrap();
    let slot = store
        .slots()
        .unwrap()
        .into_iter()
        .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name))
        .expect("requires the isolated Panarii campaign slots");
    store.load(&slot.id).unwrap()
}

const TEMPLE: &str = "caladon-panarrii temple";

fn scene(s: &save::State, at: Tile) -> (InteractiveWorld, InventoryReader) {
    let doors = s
        .doors
        .get(TEMPLE)
        .cloned()
        .unwrap_or_else(|| DoorStates::default().for_save());
    let (mut w, mut r) =
        npc::tests::restored_scene(TEMPLE, Some(at), Some((&s.objects, &doors, &s.scripts)));
    let clock = Clock::from_save(s.clock);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    r.tick_script_calls(&mut w, clock.game_second(Duration::ZERO));
    (w, r)
}

const HADRIAN: &str = "2:f2a40495f69d92439597a5a72436401a";
const GUNTHER: &str = "2:85423abcd558d4118f1d00a0cc6511c6";
const TOMB: &str = "2:f7a2d6a5981b184fb7bef63e1c9b50d3";
const CASES: [(&str, i32, i32); 3] = [
    ("2:7e423abcd558d4118f1d00a0cc6511c6", 2018, 2733),
    ("2:80423abcd558d4118f1d00a0cc6511c6", 2017, 2734),
    ("2:7f423abcd558d4118f1d00a0cc6511c6", 2019, 2732),
];

fn container(w: &InteractiveWorld, id: &str) -> WorldOrder {
    let id = inventory::parse_id(id).unwrap();
    w.cache.ordered.iter().find(|r| matches!(w.cache.target(r.key).map(|t|&t.action),Some(Action::Container(c)) if *c==id)).unwrap().key
}

fn examine(w: &mut InteractiveWorld, r: &mut InventoryReader, key: WorldOrder) {
    w.cache.hover = Some(key);
    r.examined_object(w);
}

fn talk(w: &mut InteractiveWorld, r: &mut InventoryReader, id: &str, lines: &[i32]) {
    let key = w.active_npc(id).unwrap_or_else(|e| panic!("{id}: {e}"));
    let at = w.cache.target(key).unwrap().tile;
    w.cache.player.as_mut().unwrap().relocate((at.0 + 1, at.1));
    r.talk_to_actor(w, id).unwrap();
    for &line in lines {
        reply(r, w, line);
    }
}

fn checkpoint(w: &InteractiveWorld, s: &mut save::State, store: &save::Store, name: &str) {
    save_at(w, s, store, name);
    *s = store.load("auto").unwrap();
    if std::env::var_os("ARCANUM_TEMPLE_EXPORT").is_some() {
        let metadata = store.slots().unwrap().pop().unwrap().metadata.unwrap();
        let store = save::Store::user().unwrap();
        let slots = store.slots().unwrap();
        let existing = slots.iter().find(|slot| {
            slot.metadata
                .as_ref()
                .is_ok_and(|m| m.name == metadata.name)
        });
        store
            .write(existing.map(|slot| slot.id.as_str()), metadata, s, &[])
            .unwrap();
    }
}

#[test]
#[ignore = "requires installed data and the isolated Panarii campaign saves"]
fn investigation() {
    let mut s = slot("cantopentomb");
    let store = save::Store::temporary();
    let (mut w, mut r) = scene(&s, (87, 89));
    assert!(w.script_state().global_flag(2087));
    let key = w.active_npc(HADRIAN).unwrap();
    w.cache.hover = Some(key);
    assert_eq!(r.examined_npc(&mut w).unwrap().name, "Gnome Priest");
    talk(&mut w, &mut r, HADRIAN, &[]);
    assert_eq!(w.conversation().unwrap().speaker, "Gnome Priest");
    for line in [
        2, 11, 21, 33, 48, 65, 68, 71, 78, 158, 161, 164, 260, 263, 266, 271,
    ] {
        reply(&mut r, &mut w, line);
    }
    assert_eq!(
        w.script_state().quests.status(1049, false),
        Some(Status::Accepted)
    );
    for (id, flag, _) in CASES {
        let key = container(&w, id);
        let at = w.cache.target(key).unwrap().tile;
        w.cache.player.as_mut().unwrap().relocate((at.0, at.1 + 1));
        examine(&mut w, &mut r, key);
        assert!(w.script_state().global_flag(flag));
        use_scenery(&mut w, &mut r, key);
        assert!(w.take_container_request().is_none());
        if flag == 2018 {
            assert!(
                w.ability_message().contains("magickally locked"),
                "{}",
                w.ability_message()
            );
        }
        assert!(!w.ability_message().contains("unresolved"));
    }
    talk(
        &mut w,
        &mut r,
        HADRIAN,
        &[3, 21, 32, 40, 282, 290, 294, 41, 308, 42, 299, 304],
    );
    checkpoint(&w, &mut s, &store, "M129 Hadrian asked for evidence");
    // Return through the campaign's already-unlocked entrance after accepting Hadrian's assignment.
    let entrance = (54, 93);
    w.cache.player.as_mut().unwrap().relocate(entrance);
    let key = doors::key_at(&w, entrance);
    use_scenery(&mut w, &mut r, key);
    assert!(is_open(&w, key));
    let mut clock = Clock::from_save(s.clock);
    clock.advance_seconds(80);
    s.clock = clock.for_save(Duration::ZERO);
    save_at(&w, &mut s, &store, "Through the burial entrance");
    (w, r) = scene(&s, (87, 40));
    let tomb = container(&w, TOMB);
    examine(&mut w, &mut r, tomb);
    assert!(
        w.ability_message().contains("runes"),
        "{}",
        w.ability_message()
    );
    use_scenery(&mut w, &mut r, tomb);
    assert_eq!(
        w.take_container_request().as_deref(),
        Some(TOMB),
        "{}",
        w.ability_message()
    );
    assert!(w.script_state().global_flag(2016));
    assert_eq!(
        (w.cache.inventory.container_art[&inventory::parse_id(TOMB).unwrap()].0 >> 19) & 511,
        13
    );
    assert!(w.script_state().rumors.contains_key(&2003));
    examine(&mut w, &mut r, tomb);
    assert!(
        w.ability_message().contains("missing its right finger"),
        "{}",
        w.ability_message()
    );
    let lid = w
        .cache
        .ordered
        .iter()
        .find_map(|r| (w.cache.structure(r.key)?.fields.examine?.0 == 1203).then_some(r.key))
        .unwrap();
    examine(&mut w, &mut r, lid);
    let record = w
        .cache
        .structure(lid)
        .unwrap()
        .script_object(TEMPLE)
        .unwrap()
        .record;
    assert_eq!(
        (w.cache.inventory.scenery_art[TEMPLE][&record].0 >> 19) & 511,
        17
    );
    assert!(w.script_state().global_flag(2096));
    let items = w.inspect_inventory(&mut r.vfs, TOMB).unwrap();
    let skull = items["items"][0]["id"].as_str().unwrap().to_string();
    r.transfer(&mut w, &skull, TOMB, "player", None).unwrap();
    use_scenery(&mut w, &mut r, tomb);
    assert_eq!(w.take_container_request().as_deref(), Some(TOMB));
    assert!(
        w.inspect_inventory(&mut r.vfs, TOMB).unwrap()["items"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    checkpoint(&w, &mut s, &store, "M129 Tomb evidence");
    (w, r) = scene(&s, (87, 89));
    let key = w.active_npc(HADRIAN).unwrap();
    w.cache.hover = Some(key);
    assert_eq!(
        r.examined_npc(&mut w).unwrap().name,
        "Hadrian the Archaeologist"
    );
    r.talk_to_actor(&mut w, HADRIAN).unwrap();
    assert_eq!(
        w.conversation().unwrap().speaker,
        "Hadrian the Archaeologist"
    );
    for line in [
        3, 27, 274, 278, 201, 204, 207, 211, 214, 219, 237, 225, 230, 233,
    ] {
        reply(&mut r, &mut w, line);
    }
    assert!(w.script_state().global_flag(2033) && w.script_state().global_flag(2034));
    assert_eq!(
        w.script_state().quests.status(1049, false),
        Some(Status::Completed)
    );
    assert_eq!(
        w.inspect_item_owner(&mut r.vfs, &skull).unwrap()["current"]["id"],
        HADRIAN
    );
    talk(
        &mut w,
        &mut r,
        GUNTHER,
        &[2, 11, 16, 22, 206, 215, 219, 222, 174, 183, 186, 190],
    );
    assert!(
        w.conversation()
            .unwrap()
            .turn
            .text
            .contains("Isle of Thanatos")
    );
    assert!(w.script_state().rumors.contains_key(&2073));
    assert!(w.script_state().global_flag(2037));
    assert_eq!(w.script_state().story_state, 17);
    reply(&mut r, &mut w, 194);
    reply(&mut r, &mut w, 198);
    checkpoint(&w, &mut s, &store, "M129 Thanatos lead");
    let before = serde_json::to_value(&s.objects).unwrap();
    let original = slot("cantopentomb");
    let old = serde_json::to_value(original.objects).unwrap();
    assert_eq!(s.scripts.followers, original.scripts.followers);
    for (field, value) in old.as_object().unwrap() {
        if !matches!(
            field.as_str(),
            "character" | "items" | "container_art" | "scenery_art"
        ) {
            assert_eq!(before[field], *value, "{field}");
        }
    }
    let mut expected = old["character"].clone();
    for (index, reward) in [(18, 6000), (19, 15)] {
        expected["base"][index] =
            serde_json::json!(expected["base"][index].as_i64().unwrap() + reward);
    }
    assert_eq!(before["character"], expected);
    for item in old["items"].as_array().unwrap() {
        assert!(before["items"].as_array().unwrap().contains(item));
    }
    (w, r) = scene(&s, (87, 89));
    talk(&mut w, &mut r, HADRIAN, &[]);
    assert!(w.conversation().is_none() || w.conversation().unwrap().turn.line == 239);
    assert_eq!(
        serde_json::to_value(w.save_objects()).unwrap()["character"],
        before["character"]
    );
    assert_eq!(
        w.inspect_item_owner(&mut r.vfs, &skull).unwrap()["current"]["id"],
        HADRIAN
    );
    std::fs::remove_dir_all(store.directory()).unwrap();
}

const OFFICE_GUARD: &str = "2:2855bad9fee7624e831a49e584d0f6bc";
fn office(w: &InteractiveWorld) -> WorldOrder {
    w.cache.entries[&tile_sector_id((114, 148))].0.doors_at[&(114, 148)][0]
}

#[test]
#[ignore = "requires installed data and the isolated Panarii campaign saves"]
fn unlocked_burial_entrance_closes_after_reload() {
    let mut s = slot("cantopentomb");
    let tile = (54, 93);
    let (mut w, mut r) = scene(&s, tile);
    let clock = Clock::from_save(s.clock);
    let now = clock.game_second(Duration::ZERO);
    r.tick_script_calls(&mut w, now);
    let key = doors::key_at(&w, tile);
    use_scenery(&mut w, &mut r, key);
    assert!(is_open(&w, key), "{}", w.ability_message());
    assert_eq!(w.script_state().next_call(), Some(now + 80));
    let store = save::Store::temporary();
    checkpoint(&w, &mut s, &store, "M129 Tomb entrance open");
    (w, r) = scene(&s, tile);
    assert!(is_open(&w, key));
    r.tick_script_calls(&mut w, now + 80);
    assert!(!is_open(&w, key));
    assert_eq!(w.script_state().next_call(), None);
    // Close the restored door normally before the first timer, then leave the map.
    // The timer must keep its original target while it waits for an open door.
    (w, r) = scene(&s, tile);
    r.tick_script_calls(&mut w, now);
    use_scenery(&mut w, &mut r, key);
    assert!(!is_open(&w, key));
    let mut inactive = BTreeMap::from([(w.map.clone(), w.take_door_states())]);
    let (mut elsewhere, mut reader) = placed_scene(5011, (80, 102));
    elsewhere.restore_script_state(w.script_state().clone());
    reader.tick_script_calls_with_doors(&mut elsewhere, now + 80, &mut inactive);
    assert!(
        elsewhere
            .script_state()
            .next_call()
            .is_some_and(|t| t > now + 80)
    );
    elsewhere.script_state().validate().unwrap();
    s.doors
        .insert(TEMPLE.to_owned(), inactive[TEMPLE].for_save());
    save_at(&elsewhere, &mut s, &store, "Rescheduled burial entrance");
    let reloaded = store.load("auto").unwrap();
    reloaded.scripts.validate().unwrap();
    std::fs::remove_dir_all(store.directory()).unwrap();
}
fn is_open(w: &InteractiveWorld, key: WorldOrder) -> bool {
    let Action::Door(d) = &w.cache.target(key).unwrap().action else {
        panic!()
    };
    w.cache.door_states.is_open(d)
}

#[test]
#[ignore = "requires installed data and the isolated Panarii campaign saves"]
fn office_and_hostility() {
    let s = slot("panariitemplecaladon");
    let (mut w, mut r) = scene(&s, (99, 95));
    let alex = "2:81423abcd558d4118f1d00a0cc6511c6";
    // The Panarii begin switched off. Their heartbeats enable them for this story stage.
    for second in 0..=6 {
        let now = Duration::from_secs(second);
        r.tick_heartbeats(&mut w, now, (1280, 720));
        r.tick_combat(&mut w, now);
    }
    assert!(
        w.combat_report()["participants"]
            .as_array()
            .unwrap()
            .is_empty(),
        "{}",
        w.combat_report()
    );
    let access = (98, 87);
    w.cache.player.as_mut().unwrap().relocate(access);
    let key = doors::key_at(&w, access);
    use_scenery(&mut w, &mut r, key);
    assert!(!is_open(&w, key), "scholars' offices before permission");
    talk(&mut w, &mut r, alex, &[2, 11, 23, 41, 46]);
    assert!(w.script_state().global_flag(2087));
    w.cache.player.as_mut().unwrap().relocate(access);
    let key = doors::key_at(&w, access);
    use_scenery(&mut w, &mut r, key);
    assert!(is_open(&w, key), "{}", w.ability_message());
    // PATCH1 explicitly clears the base mobile's Bates-estate Will KOS attachment.
    let human_guard = inventory::parse_id("2:e20dbdf5ce6b2d4fbdb8c07fb7719392").unwrap();
    let (mut w, mut r) = scene(&s, (122, 91));
    let (guard, at) = w.cache.npc(w.actor_order(human_guard).unwrap()).unwrap();
    let instance = guard.instance();
    assert_eq!(
        crate::sector::objects::script_attachment(instance.field(31).unwrap(), 22).0,
        0
    );
    assert!(
        instance
            .will_kos(guard.prototype.as_ref().map(|p| &p.defaults))
            .is_none()
    );
    w.cache.player.as_mut().unwrap().relocate((at.0 + 1, at.1));
    for sec in 0..3 {
        r.tick_combat(&mut w, Duration::from_secs(sec));
    }
    assert!(
        w.combat_report()["participants"]
            .as_array()
            .unwrap()
            .is_empty(),
        "{}",
        w.combat_report()
    );
    assert!(
        !w.combat_report().to_string().contains("will_kos_rejected"),
        "{}",
        w.combat_report()
    );
    // The later office save includes the deaths of the two dark elf guards.
    let office_save = slot("kanhuaofficedoor");
    let (mut w, mut r) = scene(&office_save, office_save.tile);
    let id = inventory::parse_id(OFFICE_GUARD).unwrap();
    assert!(w.corpse_tile(id).is_some());
    let key = office(&w);
    use_scenery(&mut w, &mut r, key);
    assert!(is_open(&w, key), "{}", w.ability_message());
    assert!(!w.script_state().global_flag(2090));
    let (mut w, mut r) = scene(&s, (114, 148));
    r.tick_combat(&mut w, Duration::ZERO);
    assert!(
        !w.combat_report()["participants"]
            .as_array()
            .unwrap()
            .is_empty(),
        "the original T'sen-Ang reputation still applies"
    );
}

#[test]
#[ignore = "requires installed Caladon data"]
fn office_live_guard_controls() {
    let at = (114, 148);
    let (mut w, mut r) = placed_scene(5058, at);
    let store = save::Store::temporary();
    let mut control = save::State {
        map: w.map.clone(),
        tile: at,
        camera_offset: None,
        facing: 0,
        clock: (12, 0),
        objects: w.save_objects(),
        scripts: Default::default(),
        doors: Default::default(),
        discovered: Default::default(),
        explored: Default::default(),
        interrupted_travel: None,
        town_notes: Default::default(),
    };
    checkpoint(&w, &mut control, &store, "M129 Control - guarded office");
    let key = office(&w);
    for (attempt, warning) in [
        "Leave the master's door alone",
        "Leave the master's door alone",
        "Leave the master's door alone",
        "I told you to leave",
    ]
    .iter()
    .enumerate()
    {
        use_scenery(&mut w, &mut r, key);
        assert!(
            !is_open(&w, key),
            "attempt {attempt}: {}",
            w.ability_message()
        );
        assert!(
            r.present_script_speech(&mut w),
            "attempt {attempt}: {}",
            w.ability_message()
        );
        assert!(
            w.ability_message().contains(warning),
            "{}",
            w.ability_message()
        );
    }
    r.tick_combat(&mut w, Duration::ZERO);
    assert!(
        !w.combat_report()["participants"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // Separate invited campaign. The guard himself must issue permission.
    let (mut w, mut r) = placed_scene(5058, at);
    w.cache
        .scripts
        .quests
        .set_player(1026, Status::Accepted, 0, || {
            crate::content::quest::Origin {
                resource: "invited control".into(),
                mount: String::new(),
                line: 0,
                object: "player".into(),
            }
        })
        .unwrap();
    talk(&mut w, &mut r, OFFICE_GUARD, &[3, 21]);
    assert!(w.script_state().global_flag(2090));
    w.cache.player.as_mut().unwrap().relocate(at);
    checkpoint(&w, &mut control, &store, "M129 Control - invited office");
    (w, r) = scene(&control, at);
    let key = office(&w);
    use_scenery(&mut w, &mut r, key);
    assert!(is_open(&w, key), "{}", w.ability_message());
    std::fs::remove_dir_all(store.directory()).unwrap();
}

#[test]
#[ignore = "requires installed data and the isolated Panarii campaign saves"]
fn journal_reward_cases() {
    let mut s = slot("strangeglassdevice");
    let (mut w, mut r) = scene(&s, s.tile);
    assert_eq!(
        w.script_state().quests.status(1049, false),
        Some(Status::Accepted)
    );
    assert!(!w.script_state().global_flag(2097));
    for (id, flag, _) in CASES {
        assert!(w.script_state().global_flag(flag));
        let key = container(&w, id);
        let at = w.cache.target(key).unwrap().tile;
        w.cache.player.as_mut().unwrap().relocate((at.0, at.1 + 1));
        use_scenery(&mut w, &mut r, key);
        assert!(w.take_container_request().is_none());
    }
    // Independent post-journal branch. Hadrian grants the actual reward.
    w.cache.scripts.set_global_flag(2020).unwrap();
    talk(&mut w, &mut r, HADRIAN, &[243, 246, 249, 252, 395]);
    assert!(w.script_state().global_flag(2097));
    let store = save::Store::temporary();
    checkpoint(&w, &mut s, &store, "M129 Control - relic reward");
    (w, r) = scene(&s, s.tile);
    let mut collected = Vec::new();
    for (id, _, flag) in CASES {
        let key = container(&w, id);
        let at = w.cache.target(key).unwrap().tile;
        w.cache.player.as_mut().unwrap().relocate((at.0, at.1 + 1));
        use_scenery(&mut w, &mut r, key);
        assert_eq!(
            w.take_container_request().as_deref(),
            Some(id),
            "{}",
            w.ability_message()
        );
        let loot = w.inspect_inventory(&mut r.vfs, id).unwrap();
        let item = loot["items"][0]["id"].as_str().unwrap();
        r.transfer(&mut w, item, id, "player", None).unwrap();
        // The placed rewards have Insert handlers. Their case supplies the examination text.
        assert_eq!(r.examine_backpack_item(&mut w, item).unwrap(), (true, None));
        assert!(w.script_state().global_flag(flag), "{} {}", id, flag);
        let reason = r.transfer(&mut w, item, "player", id, None).unwrap_err();
        assert!(reason.contains("will not accept"), "{reason}");
        use_scenery(&mut w, &mut r, key);
        assert!(w.take_container_request().is_none());
        assert_eq!(
            w.inspect_item_owner(&mut r.vfs, item).unwrap()["current"]["kind"],
            "player"
        );
        collected.push(item.to_owned());
    }
    save_at(&w, &mut s, &store, "Relics collected");
    let reloaded = store.load("auto").unwrap();
    (w, r) = scene(&reloaded, reloaded.tile);
    for ((id, _, flag), item) in CASES.into_iter().zip(collected) {
        assert!(w.script_state().global_flag(flag));
        assert_eq!(
            (w.cache.inventory.container_art[&inventory::parse_id(id).unwrap()].0 >> 19) & 511,
            12
        );
        assert_eq!(
            w.inspect_item_owner(&mut r.vfs, &item).unwrap()["current"]["kind"],
            "player"
        );
        let key = container(&w, id);
        let at = w.cache.target(key).unwrap().tile;
        w.cache.player.as_mut().unwrap().relocate((at.0, at.1 + 1));
        use_scenery(&mut w, &mut r, key);
        assert!(w.take_container_request().is_none());
    }
    std::fs::remove_dir_all(store.directory()).unwrap();
}
