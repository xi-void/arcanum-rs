use super::*;
use crate::content::{quest::Status, save, travel::Clock};
use npc::tests::{actors, reply, restored_scene};

fn chamber() -> (InteractiveWorld, InventoryReader, Option<save::State>) {
    let save = std::env::var("ARCANUM_BMC_SLOT")
        .ok()
        .map(|id| save::Store::user().unwrap().load(&id).unwrap());
    if let Some(s) = &save {
        assert_eq!(s.map, "bmc");
        let (mut w, reader) = restored_scene(
            &s.map,
            Some(s.tile),
            Some((&s.objects, &s.doors[&s.map], &s.scripts)),
        );
        let clock = Clock::from_save(s.clock);
        w.set_game_hour(clock.hour(Duration::ZERO));
        w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
        (w, reader, save)
    } else {
        let (mut w, reader) = placed_scene(5005, (86, 157));
        // The journal route enters the chamber at story state four.
        w.cache.scripts.story_state = 4;
        (w, reader, None)
    }
}

pub(super) fn approach(w: &mut InteractiveWorld, reader: &mut InventoryReader, key: WorldOrder) {
    w.approach_interaction(key, false);
    for step in 0..40 {
        w.advance_player(Duration::from_millis(step * 500), None);
        if let Some(result) = reader.start_npc_interaction(w) {
            result.unwrap();
            return;
        }
    }
    panic!("Could not approach speaker: {}", w.debug_navigation());
}

#[test]
#[ignore = "requires installed Black Mountain Mines, optionally ARCANUM_BMC_SLOT"]
fn installed_pillar_of_truth() {
    let (mut w, mut reader, save) = chamber();
    let id = inventory::parse_id("2:415548cd9764e14890a0dd18104974b1").unwrap();
    let key = w.actor_order(id).expect("Pillar NPC has no world raster");
    let (resident, tile) = w.cache.npc(key).unwrap();
    assert_eq!((resident.prototype_id, tile), (17087, (87, 151)));
    assert_eq!(resident.current_art.value(), Some(0x4138_0ac0));
    check_pickable_frame(&w, key, "art/scenery/df_column.art");
    w.cache.hover = Some(key);
    assert!(reader.examined_npc(&mut w).is_none());
    assert!(
        w.ability_message().contains("roughly hewn writing"),
        "{}",
        w.ability_message()
    );
    assert!(!w.cache.scripts.global_flag(1007));
    assert_eq!(
        w.cache.scripts.quests.status(1015, false),
        Some(Status::Unknown)
    );
    approach(&mut w, &mut reader, key);
    let turn = &w.conversation().unwrap().turn;
    assert_eq!(turn.line, 1);
    assert!(
        turn.text
            .contains("banishment of the Black Mountain Clan to the Isle of Despair")
    );
    assert!(w.cache.scripts.global_flag(1007));
    assert_eq!(w.cache.scripts.story_state, 5);
    assert_eq!(
        w.cache.scripts.quests.status(1015, false),
        Some(Status::Mentioned)
    );
    for response in [
        2,
        4,
        6,
        if w.cache.scripts.global_flag(1009) {
            8
        } else {
            9
        },
    ] {
        reply(&mut reader, &mut w, response);
    }
    assert!(w.cache.scripts.rumors.contains_key(&2023));
    let catalog = crate::content::quest::Catalog::load(&mut reader.vfs);
    let note = catalog
        .rumor(2023, w.character_statistics().attributes[4])
        .unwrap();
    assert!(note.contains("Pillar of Truth") && note.contains("Isle of Despair"));
    if let Some(mut s) = save {
        assert!(!s.discovered.contains(&8) && !s.scripts.marked_areas.contains(&8));
        reply(&mut reader, &mut w, 12);
        assert_eq!(
            w.cache.scripts.quests.status(1014, false),
            Some(Status::Completed)
        );
        s.scripts = w.script_state().clone();
        s.objects = w.save_objects();
        s.tile = w.player_map_position().unwrap().0;
        s.facing = w.player_facing().unwrap();
        s.doors.insert(s.map.clone(), w.door_states().for_save());
        let store = save::Store::temporary();
        store
            .quicksave(
                save::Metadata {
                    name: "After the pillar".into(),
                    location: s.map.clone(),
                    hours: s.clock.0,
                    saved_at_ms: 0,
                },
                &s,
                &[],
            )
            .unwrap();
        let loaded = store.load("auto").unwrap();
        assert!(loaded.scripts.global_flag(1007) && loaded.scripts.global_flag(1009));
        assert_eq!(loaded.scripts.story_state, 5);
        assert_eq!(
            loaded.scripts.rumors.get(&2023),
            w.cache.scripts.rumors.get(&2023)
        );
        assert!(!loaded.scripts.marked_areas.contains(&8));
        assert_eq!(
            loaded.scripts.quests.status(1014, false),
            Some(Status::Completed)
        );
        assert_eq!(
            loaded.scripts.quests.status(1015, false),
            Some(Status::Mentioned)
        );
        std::fs::remove_dir_all(store.directory()).unwrap();
    }
}

#[test]
#[ignore = "requires installed Black Mountain Mines and ARCANUM_BMC_SLOT"]
fn installed_gudmund_before_the_pillar() {
    if std::env::var_os("ARCANUM_BMC_SLOT").is_none() {
        return;
    }
    let (mut w, mut reader, _) = chamber();
    let id = actors(&w, Event::Dialogue, 1065)[0];
    let key = w.actor_order(id).unwrap();
    assert!(
        w.cache.npc(key).unwrap().0.initially_off && !w.script_state().actor_off(&id.key(), true)
    );
    approach(&mut w, &mut reader, key);
    for response in [4, 21, 40, 46] {
        reply(&mut reader, &mut w, response);
    }
    assert!(
        w.conversation()
            .unwrap()
            .turn
            .text
            .contains("began to carve the pillar")
    );
    reply(&mut reader, &mut w, 54);
    assert_eq!(w.cache.scripts.story_state, 4);
    assert!(!w.cache.scripts.global_flag(1007));
    assert_eq!(
        w.cache.scripts.quests.status(1015, false),
        Some(Status::Unknown)
    );
}

#[test]
#[ignore = "requires a Bates-dead post-pillar campaign in ARCANUM_TEACH_SLOT"]
fn installed_teach_paid_passage_after_the_pillar() {
    let Ok(slot) = std::env::var("ARCANUM_TEACH_SLOT") else {
        return;
    };
    let s = save::Store::user().unwrap().load(&slot).unwrap();
    assert!(s.scripts.global_flag(1009) && !s.scripts.global_flag(1008));
    assert_eq!(
        s.scripts.quests.status(1015, false),
        Some(Status::Mentioned)
    );
    let (mut port, mut reader) = restored_scene(
        "5000",
        Some((32196, 62497)),
        Some((&s.objects, &s.doors["arcanum1-024-fixed"], &s.scripts)),
    );
    let teach = actors(&port, Event::Dialogue, 1061)[0];
    reader.talk_to_actor(&mut port, &teach.key()).unwrap();
    let intro = port
        .conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .find(|r| r.available && r.text.contains("we've met"))
        .unwrap()
        .id
        .unwrap();
    let newspaper = 207 + port.character_statistics().race;
    for response in [intro, 52, 67, newspaper, 562] {
        reply(&mut reader, &mut port, response);
    }
    assert!(
        port.conversation()
            .unwrap()
            .turn
            .text
            .contains("500 gold pieces")
    );
    let gold = port.inventory_counters()[0];
    for answer in [222, 197, 201] {
        reply(&mut reader, &mut port, answer);
    }
    assert!(!reader.choose_dialogue_response(&mut port, 0));
    assert_eq!(port.inventory_counters()[0], gold - 500);
    assert_eq!(port.take_transition().unwrap().0.tile, (20691, 56027));
    assert!(port.take_transition().is_none());
}
