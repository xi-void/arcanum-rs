use super::*;
use crate::content::quest::Status;
use npc::tests::{actors, reply, restored_scene};

const NOTE: &str = "2:0c33cefe2a623c4ba41998d15285e819";
const GIDEON: &str = "2:86c89c65f05bd2469f770ef5b43d06fc";

fn slot(name: &str) -> save::State {
    let store = save::Store::user().unwrap();
    let slot = store
        .slots()
        .unwrap()
        .into_iter()
        .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name))
        .expect("requires the isolated T'sen-Ang campaign slots");
    store.load(&slot.id).unwrap()
}

fn scene(s: &save::State, map: &str, tile: Tile) -> (InteractiveWorld, InventoryReader) {
    restored_scene(
        map,
        Some(tile),
        Some((
            &s.objects,
            &s.doors
                .get(map)
                .cloned()
                .unwrap_or_else(|| DoorStates::default().for_save()),
            &s.scripts,
        )),
    )
}

fn read_note(w: &mut InteractiveWorld, reader: &mut InventoryReader) {
    let before = w.character_statistics().base[18];
    for _ in 0..2 {
        let (default, message) = reader.examine_backpack_item(w, NOTE).unwrap();
        assert!(!default && message.unwrap().contains("K'an Hua"));
        assert!(w.script_state().global_flag(1099));
        reader.use_backpack_item(w, NOTE, true).unwrap();
        assert_eq!(w.script_state().written.unwrap().start, 1030);
        w.close_written();
    }
    assert_eq!(w.character_statistics().base[18], before);
}

#[test]
#[ignore = "requires installed data and mingoradnoteraven"]
fn previously_deferred_report() {
    let s = slot("mingoradnoteraven");
    let (mut w, mut r) = scene(&s, &s.map, s.tile);
    assert!(!w.script_state().global_flag(1099));
    read_note(&mut w, &mut r);
    let raven = actors(&w, Event::Dialogue, 1074)[0];
    r.talk_to_actor(&mut w, &raven.key()).unwrap();
    for id in [52, 116] {
        reply(&mut r, &mut w, id);
    }
    // This older slot deferred the report after RS skipped the lc4 write.
    // Reading repairs the note flag, but cannot replay a past conversation.
    let turn = &w.conversation().unwrap().turn;
    assert_eq!(turn.line, 710);
    assert!(
        !turn
            .responses
            .iter()
            .any(|r| r.id == Some(717) && r.available)
    );
}

#[test]
#[ignore = "requires installed data and tsenang"]
fn corpse_note_report_and_nasrudin() {
    let mut s = slot("tsenang");
    let (mut w, mut reader) = scene(&s, "t'sen-ang", (1935, 1954));
    reader.tick_heartbeats(&mut w, Duration::ZERO, (1280, 720));
    let gorad = actors(&w, Event::Dying, 1088)[0];
    reader.script_kill(&mut w, gorad, Duration::ZERO).unwrap();
    assert!(w.script_state().global_flag(1097), "{}", w.combat_report());
    assert_eq!(
        w.script_state().quests.status(1025, false),
        Some(Status::Botched)
    );
    w.advance_effects(Duration::from_secs(8));
    reader
        .transfer(&mut w, NOTE, &gorad.key(), "player", None)
        .unwrap();
    assert!(w.script_state().global_flag(2744));
    assert!(!w.script_state().global_flag(1099));
    reader.use_backpack_item(&mut w, NOTE, true).unwrap();
    w.close_written();
    assert_eq!(
        w.script_state().quests.status(1016, false),
        Some(Status::Completed)
    );
    read_note(&mut w, &mut reader);
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "Read the note");
    s = store.load("auto").unwrap();
    let (mut town, mut reader) = scene(&s, "qintarra", (1978, 2061));
    let raven = actors(&town, Event::Dialogue, 1074)[0];
    reader.talk_to_actor(&mut town, &raven.key()).unwrap();
    for id in [52, 114, 517, 553, 566, 701] {
        reply(&mut reader, &mut town, id);
    }
    reader.talk_to_actor(&mut town, &raven.key()).unwrap();
    for id in [52, 116, 717, 646, 654] {
        reply(&mut reader, &mut town, id);
    }
    assert!(town.script_state().global_flag(1098));
    save_at(&town, &mut s, &store, "Reported to Raven");
    s = store.load("auto").unwrap();
    let (mut town, mut reader) = scene(&s, &s.map, s.tile);
    reader.talk_to_actor(&mut town, &raven.key()).unwrap();
    reply(&mut reader, &mut town, 52);
    assert!(
        !town
            .conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .any(|r| r.available && matches!(r.id, Some(113 | 114 | 116 | 117)))
    );
    reply(&mut reader, &mut town, 121);
    let dest = falcons_ache::chamber_entrance(&mut town, &mut reader);
    let (mut chambers, mut reader) = placed_scene(dest.map.unwrap(), dest.tile);
    chambers.inherit_object_state(&mut town);
    let lady = actors(&chambers, Event::Dialogue, 1073)[0];
    let key = chambers.actor_order(lady).unwrap();
    pillar::approach(&mut chambers, &mut reader, key);
    for id in [98, 102, 106, 110, 114, 118] {
        reply(&mut reader, &mut chambers, id);
    }
    assert!(chambers.script_state().global_flag(1088));
    assert_eq!(chambers.script_state().story_state, 16);
    assert_eq!(
        chambers.script_state().quests.status(1024, false),
        Some(Status::Accepted)
    );
    save_at(&chambers, &mut s, &store, "Nasrudin");
    s = store.load("auto").unwrap();
    let (mut town, mut reader) = scene(&s, "qintarra", (1978, 2061));
    reader.talk_to_actor(&mut town, &raven.key()).unwrap();
    for id in [52, 118, 736, 739, 742, 745, 748] {
        reply(&mut reader, &mut town, id);
    }
    assert!(
        town.conversation()
            .unwrap()
            .turn
            .text
            .contains("First Temple of the Panarii")
    );
    assert!(town.script_state().rumors.contains_key(&2056));
    std::fs::remove_dir_all(store.directory()).unwrap();
}

#[test]
#[ignore = "requires installed data and T'sen-Ang campaign saves"]
fn gideon_heartbeat_and_departure() {
    let before = slot("tsenang");
    let at = (2015, 2004);
    let (mut w, mut reader) = scene(&before, "t'sen-ang", at);
    reader.tick_heartbeats(&mut w, Duration::ZERO, (1280, 720));
    assert!(w.script_state().actor_off(GIDEON, true));
    assert!(w.conversation().is_none());
    let mut after = slot("tsenangblacksquare");
    let (mut w, mut reader) = scene(&after, &after.map, after.tile);
    reader.tick_heartbeats(&mut w, Duration::ZERO, (1280, 720));
    reader.present_script_speech(&mut w);
    assert!(w.conversation().is_some(), "{}", w.heartbeat_report());
    assert!(w.script_state().global_flag(2600));
    for id in [2, 6, 21, 33, 44, 50, 66, 126, 130, 136] {
        reply(&mut reader, &mut w, id);
    }
    let store = save::Store::temporary();
    save_at(&w, &mut after, &store, "Gideon departing");
    let mut after = store.load("auto").unwrap();
    let (mut w, mut reader) = scene(&after, &after.map, after.tile);
    for tick in 1..160 {
        let now = Duration::from_secs(tick);
        reader.tick_combat(&mut w, now);
        reader.tick_tile_scripts(&mut w);
        if w.cache.inventory.magick.decayed(GIDEON) {
            break;
        }
    }
    assert!(
        w.cache.inventory.magick.decayed(GIDEON),
        "goals {:?}, events {}",
        w.script_state().walk_targets,
        w.heartbeat_report()
    );
    reader.tick_heartbeats(&mut w, Duration::from_secs(180), (1280, 720));
    assert!(w.conversation().is_none());
    save_at(&w, &mut after, &store, "Gideon departed");
    let after = store.load("auto").unwrap();
    let (mut w, mut reader) = scene(&after, &after.map, after.tile);
    reader.tick_heartbeats(&mut w, Duration::ZERO, (1280, 720));
    assert!(w.cache.inventory.magick.decayed(GIDEON));
    assert!(w.script_state().global_flag(2600));
    assert!(w.conversation().is_none());
    std::fs::remove_dir_all(store.directory()).unwrap();
}
