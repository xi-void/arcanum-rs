use super::*;
use crate::content::{map_atlas::Atlas, quest::Status, travel::Clock};
use crate::sector::objects::OriginalId;
use npc::tests::{actors, reply, restored_scene};

fn reference(name: &str) -> save::State {
    let store = save::Store::user().unwrap();
    let slot = store
        .slots()
        .unwrap()
        .into_iter()
        .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name))
        .expect("M126 requires isolated campaign fixtures in XDG_DATA_HOME");
    store.load(&slot.id).unwrap()
}

fn scene(s: &save::State, tile: Tile) -> (InteractiveWorld, InventoryReader) {
    let (mut w, reader) = restored_scene(
        &s.map,
        Some(tile),
        Some((&s.objects, &s.doors[&s.map], &s.scripts)),
    );
    let clock = Clock::from_save(s.clock);
    w.cache.scripts.game_second = clock.game_second(Duration::ZERO);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    (w, reader)
}

fn speaker(w: &InteractiveWorld, script: i32) -> WorldOrder {
    let ids = actors(w, Event::Dialogue, script);
    assert_eq!(ids.len(), 1, "dialogue {script}: {}", w.heartbeat_report());
    let id = ids[0];
    let key = w.actor_order(id).unwrap();
    assert!(w.cache.interactable(key));
    key
}

const MYRTH: &str = "2:a352f131aa49d2429f105dcc49bc47c1";
const AMULET: &str = "2:564679491df971428ef88a697f9ea583";

fn checkpoint(
    w: &InteractiveWorld,
    s: &mut save::State,
    store: &save::Store,
    name: &str,
) -> save::State {
    s.camera_offset = None;
    save_at(w, s, store, name);
    let restored = store.load("auto").unwrap();
    assert_eq!(restored.scripts.followers, s.scripts.followers);
    assert_eq!(
        serde_json::to_value(&restored.objects).unwrap(),
        serde_json::to_value(&s.objects).unwrap()
    );
    if std::env::var_os("ARCANUM_PREPARE_M126").is_some() {
        save::Store::user()
            .unwrap()
            .write(
                None,
                save::Metadata {
                    name: format!("M126 - {name}"),
                    location: s.map.clone(),
                    hours: s.clock.0,
                    saved_at_ms: 0,
                },
                s,
                &[],
            )
            .unwrap();
    }
    restored
}

fn discoveries(w: &InteractiveWorld, reader: &mut InventoryReader, s: &mut save::State) {
    let mut atlas = Atlas::load(&mut reader.vfs).unwrap();
    atlas.discovered.extend(&s.discovered);
    assert!(atlas.observe_markers(w.script_state()));
    for id in [6, 17] {
        atlas.select(id, &reader.vfs).unwrap();
    }
    s.discovered = atlas.discovered;
}

fn owner(w: &InteractiveWorld, reader: &mut InventoryReader, item: &str) -> serde_json::Value {
    w.inspect_item_owner(&mut reader.vfs, item).unwrap()["current"].clone()
}

fn assert_empty_case_art(w: &InteractiveWorld, case: OriginalId) {
    let objects = serde_json::to_value(w.save_objects()).unwrap();
    let art: Vec<(OriginalId, u32)> =
        serde_json::from_value(objects["container_art"].clone()).unwrap();
    assert!(
        art.iter()
            .any(|&(id, aid)| id == case && (aid >> 19) & 511 == 73)
    );
}

#[test]
#[ignore = "requires installed data and the M126 isolated campaign fixtures"]
fn corpse_amulet() {
    let s = reference("no note");
    let (mut w, mut reader) = scene(&s, s.tile);
    let key = w.actor_order(inventory::parse_id(MYRTH).unwrap()).unwrap();
    w.approach_interaction(key, false);
    for step in 0..40 {
        w.advance_player(Duration::from_millis(step * 500), None);
    }
    let contents = reader.contents(&w, Some(MYRTH)).unwrap();
    let item = contents.entries.iter().find(|i| i.id == AMULET).unwrap();
    // Both description IDs point to 30967. PATCH6 omits that row, so
    // the M133 inventory fallback resolves the name from PATCH1.
    assert_eq!(
        (item.name.as_str(), item.prototype),
        ("Amulet of N'Tala", 8181)
    );
    reader
        .transfer(&mut w, AMULET, MYRTH, "player", None)
        .unwrap();
    assert_eq!(owner(&w, &mut reader, AMULET)["kind"], "player");
}
#[test]
#[ignore = "requires installed data and the M126 isolated campaign fixtures"]
fn gaylin() {
    let mut s = reference("gaylin in srhouded hills missing");
    let (mut w, mut reader) = scene(&s, s.tile);
    assert!(actors(&w, Event::Dialogue, 2816).is_empty());
    let mut clock = Clock::from_save(s.clock);
    clock.advance_hours(2);
    s.clock = clock.for_save(Duration::ZERO);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    reader.tick_script_calls(&mut w, clock.game_second(Duration::ZERO));
    // The generator can fire within 30 tiles with the shop outside the view.
    let mut camera = w.region.camera(s.tile).unwrap();
    camera.follow((960, 0));
    w.prepare(&camera, (800, 600), (0, 0)).unwrap();
    reader.tick_heartbeats(&mut w, Duration::ZERO, (800, 600));
    let key = speaker(&w, 2816);
    pillar::approach(&mut w, &mut reader, key);
    for response in [28, 116, 120, 128] {
        reply(&mut reader, &mut w, response);
    }
    let store = save::Store::temporary();
    let gaylin = w.cache.npc(key).unwrap().0.id.key();
    checkpoint(&w, &mut s, &store, "Gaylin hand-in");
    assert_eq!(owner(&w, &mut reader, AMULET)["kind"], "player");
    pillar::approach(&mut w, &mut reader, key);
    let gold = w.inventory_counters()[0];
    let xp = w.character_statistics().base[18];
    for response in [24, 130, 135, 140] {
        reply(&mut reader, &mut w, response);
    }
    assert_eq!(w.inventory_counters()[0], gold + 1000);
    assert_eq!(w.character_statistics().base[18], xp + 1700);
    assert_eq!(
        w.script_state().quests.status(1160, false),
        Some(Status::Completed)
    );
    assert!(w.script_state().marked_areas.is_superset(&[6, 17].into()));
    assert_eq!(owner(&w, &mut reader, AMULET)["id"], gaylin);
    assert_eq!(w.script_state().story_state, 9);
    discoveries(&w, &mut reader, &mut s);
    let s = checkpoint(&w, &mut s, &store, "Gaylin - Qintarra revealed");
    drop((w, reader));
    let (mut w, _) = scene(&s, s.tile);
    let (mut away, _) = placed_scene(5078, (2087, 2018));
    away.inherit_object_state(&mut w);
    let (mut town, mut reader) = placed_scene(5000, s.tile);
    town.restore_door_states(DoorStates::from_save(&s.doors[&s.map]).unwrap());
    town.inherit_object_state(&mut away);
    reader.talk_to_actor(&mut town, &gaylin).unwrap();
    assert!(
        !town
            .conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .any(|r| r.id == Some(24))
    );
    assert_eq!(town.inventory_counters()[0], gold + 1000);
    assert_eq!(owner(&town, &mut reader, AMULET)["id"], gaylin);
    assert!(
        town.script_state()
            .marked_areas
            .is_superset(&[6, 17].into())
    );
    std::fs::remove_dir_all(store.directory()).unwrap();
}

#[test]
#[ignore = "requires installed data and the M126 isolated campaign fixtures"]
fn museum_purchase() {
    museum(true);
}

#[test]
#[ignore = "requires installed data and the M126 isolated campaign fixtures"]
fn museum_theft() {
    museum(false);
}

fn museum(purchase: bool) {
    let mut s = reference("cant loot pelt");
    let store = save::Store::temporary();
    let (mut w, mut reader) = scene(&s, s.tile);
    assert_eq!(
        w.script_state().quests.status(1043, false),
        Some(Status::Accepted)
    );
    let case = w
        .cache
        .ordered
        .iter()
        .find_map(|r| {
            let s = w.cache.structure(r.key)?;
            match s.id {
                destruction::ObjectId::Container(id) if s.fields.name == Some(1208) => Some(id),
                _ => None,
            }
        })
        .unwrap();
    reader.use_container(&mut w, case).unwrap();
    let case_key = case.key();
    let contents = reader.contents(&w, Some(&case_key)).unwrap();
    let pelt = contents.entries.first().unwrap().id.clone();
    assert_eq!(
        w.inspect_item_owner(&mut reader.vfs, &pelt).unwrap()["item_statistics"]["name"],
        5612
    );
    let gold = w.inventory_counters()[0];
    let xp = w.character_statistics().base[18];
    if purchase {
        let parnell = w.cache.npc(speaker(&w, 1079)).unwrap().0.id;
        let gar = w.cache.npc(speaker(&w, 1605)).unwrap().0.id;
        let near_standpoints = |w: &InteractiveWorld| {
            [(parnell, (62020, 65649)), (gar, (62025, 65646))]
                .iter()
                .all(|&(id, (x, y))| {
                    let at = w.cache.npc(w.actor_order(id).unwrap()).unwrap().1;
                    at.0.abs_diff(x).max(at.1.abs_diff(y)) <= 1
                })
        };
        reader.tick_heartbeats(&mut w, Duration::ZERO, (1280, 720));
        assert!(
            near_standpoints(&w),
            "daytime museum positions {:?}",
            [parnell, gar].map(|id| w.cache.npc(w.actor_order(id).unwrap()).unwrap().1)
        );
        let key = speaker(&w, 1079);
        checkpoint(&w, &mut s, &store, "Museum purchase");
        pillar::approach(&mut w, &mut reader, key);
        for id in [2, 42, 66] {
            reply(&mut reader, &mut w, id);
        }
        let accept = w
            .conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .position(|r| r.id == Some(237))
            .unwrap();
        let excess = i64::try_from(gold).unwrap() - 1999;
        w.adjust_player_gold(&mut reader.vfs, -excess).unwrap();
        assert!(!reader.choose_dialogue_response(&mut w, accept));
        assert_eq!(w.inventory_counters()[0], 1999);
        assert!(!w.script_state().global_flag(1093));
        assert_eq!(owner(&w, &mut reader, &pelt)["id"], case_key);
        w.adjust_player_gold(&mut reader.vfs, excess).unwrap();
        for id in [237, 301] {
            reply(&mut reader, &mut w, id);
        }
        assert_eq!(w.inventory_counters()[0], gold - 2000);
        assert!(w.script_state().global_flag(1093));
        assert_eq!(w.character_statistics().base[18], xp + 2000);
        assert!(
            w.inspect_inventory(&mut reader.vfs, &case_key).unwrap()["container"]["matching_key"]
                .is_string()
        );
        assert_eq!(owner(&w, &mut reader, &pelt)["id"], case_key);
        pillar::approach(&mut w, &mut reader, key);
        reply(&mut reader, &mut w, 3);
        assert!(
            !w.conversation()
                .unwrap()
                .turn
                .responses
                .iter()
                .any(|r| r.id == Some(66))
        );
        w.close_dialogue("cancelled");
        let key = speaker(&w, 1605);
        pillar::approach(&mut w, &mut reader, key);
        assert!(w.conversation().unwrap().turn.text.contains("I Gar"));
        assert!(w.script_state().global_flag(1089));
        reply(&mut reader, &mut w, 4);
        save_at(&w, &mut s, &store, "After purchase");
        (w, reader) = scene(&store.load("auto").unwrap(), (62020, 65648));
    } else {
        checkpoint(&w, &mut s, &store, "Museum theft");
    }
    reader.use_container(&mut w, case).unwrap();
    // The failed grid placement must roll back the already evaluated InsertItem.
    let before = w.inventory_counters()[0];
    let xp_before = w.character_statistics().base[18];
    let flags_before = w.script_state().clone();
    let denied = reader
        .transfer(&mut w, &pelt, &case_key, "player", Some(999))
        .unwrap_err();
    assert!(denied.contains("fit"), "{denied}");
    assert_eq!(w.script_state(), &flags_before);
    assert_eq!(w.inventory_counters()[0], before);
    assert_eq!(w.character_statistics().base[18], xp_before);
    assert_eq!(owner(&w, &mut reader, &pelt)["id"], case_key);
    reader
        .transfer(&mut w, &pelt, &case_key, "player", None)
        .unwrap();
    assert_eq!(owner(&w, &mut reader, &pelt)["kind"], "player");
    assert_eq!(w.script_state().global_flag(1092), !purchase);
    assert!(w.script_state().global_flag(2102));
    assert_empty_case_art(&w, case);
    assert_eq!(w.character_statistics().base[18], xp + 2000);
    assert!(w.script_state().detached[&pelt].contains(&Event::InsertItem));
    assert!(
        reader
            .transfer(&mut w, &pelt, &case_key, "player", None)
            .is_err()
    );
    assert!(
        reader
            .contents(&w, Some(&case_key))
            .unwrap()
            .entries
            .is_empty()
    );
    let money = w.inventory_counters()[0];
    assert_eq!(money, gold - if purchase { 2000 } else { 0 });
    let (mut stillwater, _) = placed_scene(5000, (76074, 48124));
    stillwater.restore_door_states(DoorStates::from_save(&w.door_states().for_save()).unwrap());
    stillwater.inherit_object_state(&mut w);
    stillwater.set_game_hour(8);
    if purchase {
        // Spend the fixture character's spare points on the character sheet
        // to qualify for Myrth's response that actually takes the pelt.
        use crate::content::character::progression::Investment;
        while stillwater.character_statistics().attributes[7] < 9 {
            stillwater.invest(Investment::Attribute(7), false).unwrap();
        }
        while stillwater.character_statistics().skills[11].level < 8 {
            stillwater.invest(Investment::Skill(11), false).unwrap();
        }
    }
    let s_name = if purchase {
        "Myrth - purchased pelt"
    } else {
        "Myrth - stolen pelt"
    };
    let s = checkpoint(&stillwater, &mut s, &store, s_name);
    drop((stillwater, w));
    let (mut w, mut reader) = scene(&s, s.tile);
    reader.talk_to_actor(&mut w, MYRTH).unwrap();
    let offer = w
        .conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .find(|r| matches!(r.id, Some(30 | 65)))
        .unwrap()
        .id
        .unwrap();
    for id in [offer, 49] {
        reply(&mut reader, &mut w, id);
    }
    for &id in if purchase {
        &[205, 209, 212, 214, 217][..]
    } else {
        &[206, 224]
    } {
        reply(&mut reader, &mut w, id);
    }
    let mut s = s;
    discoveries(&w, &mut reader, &mut s);
    assert_eq!(
        w.script_state().quests.status(1043, false),
        Some(Status::Completed)
    );
    assert_eq!(
        w.script_state().quests.status(1018, false),
        Some(Status::Completed)
    );
    assert!(w.script_state().global_flag(2681));
    assert_eq!(w.script_state().story_state, 9);
    let s = checkpoint(
        &w,
        &mut s,
        &store,
        if purchase {
            "Purchased pelt - Qintarra revealed"
        } else {
            "Stolen pelt - Qintarra revealed"
        },
    );
    let (w, mut reader) = scene(&s, (62020, 65648));
    assert_eq!(w.inventory_counters()[0], money);
    assert!(
        reader
            .contents(&w, Some(&case_key))
            .unwrap()
            .entries
            .is_empty()
    );
    let destination = owner(&w, &mut reader, &pelt);
    if purchase {
        assert_eq!(destination["id"], MYRTH);
    } else {
        assert_eq!(destination["kind"], "player");
    }
    assert_empty_case_art(&w, case);
    assert_eq!(w.script_state().global_flag(1093), purchase);
    assert_eq!(w.script_state().global_flag(1092), !purchase);
    assert!(s.discovered.is_superset(&[6, 17].into()));
    std::fs::remove_dir_all(store.directory()).unwrap();
}

#[test]
#[ignore = "run in a fresh process against the three prepared M126 endings"]
fn restart_completed_campaigns() {
    let pelt = "2:3a6c739df40bd4118f1d00e02920220c";
    for (name, original, balance) in [
        ("Gaylin", "gaylin in srhouded hills missing", 1000),
        ("Purchased pelt", "cant loot pelt", -2000),
        ("Stolen pelt", "cant loot pelt", 0),
    ] {
        let initial = reference(original);
        let s = reference(&format!("M126 - {name} - Qintarra revealed"));
        assert!(s.discovered.is_superset(&initial.discovered));
        assert!(s.discovered.is_superset(&[6, 17].into()));
        assert_eq!(
            s.scripts.followers.keys().collect::<Vec<_>>(),
            initial.scripts.followers.keys().collect::<Vec<_>>()
        );
        let (old, mut reader) = scene(&initial, initial.tile);
        let money = old.inventory_counters()[0]
            .checked_add_signed(balance)
            .unwrap();
        let equipment =
            old.inspect_inventory(&mut reader.vfs, "player").unwrap()["equipment"].clone();
        drop((old, reader));
        let (w, mut reader) = scene(&s, s.tile);
        assert_eq!(
            w.inspect_inventory(&mut reader.vfs, "player").unwrap()["equipment"],
            equipment
        );
        assert_eq!(w.inventory_counters()[0], money);
        assert_eq!(w.script_state().story_state, 9);
        if name == "Gaylin" {
            let key = speaker(&w, 2816);
            assert_eq!(
                owner(&w, &mut reader, AMULET)["id"],
                w.cache.npc(key).unwrap().0.id.key()
            );
            assert!(s.scripts.quests.status(1160, false) == Some(Status::Completed));
        } else {
            let bought = name == "Purchased pelt";
            let place = owner(&w, &mut reader, pelt);
            if bought {
                assert_eq!(place["id"], MYRTH);
            } else {
                assert_eq!(place["kind"], "player");
            }
            assert_eq!(s.scripts.global_flag(1093), bought);
            assert_eq!(s.scripts.global_flag(1092), !bought);
            assert_eq!(
                s.scripts.quests.status(1018, false),
                Some(Status::Completed)
            );
            assert_eq!(
                s.scripts.quests.status(1043, false),
                Some(Status::Completed)
            );
        }
    }
}
