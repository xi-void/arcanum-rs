use super::*;
use crate::content::{quest::Status, script::awards::AwardKind, travel::Clock};
use npc::tests::{actors, reply};

fn checkpoint(name: &str) -> save::State {
    let store = save::Store::user().unwrap();
    let slot = store
        .slots()
        .unwrap()
        .into_iter()
        .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name))
        .expect("missing M147 checkpoint in isolated save store");
    store.load(&slot.id).unwrap()
}

fn restore(s: &save::State) -> (InteractiveWorld, InventoryReader) {
    let (mut w, r) = tulla::restore(s);
    let clock = Clock::from_save(s.clock);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    w.update_ability_time(clock.game_second(Duration::ZERO));
    (w, r)
}

fn responses(w: &InteractiveWorld) -> Vec<i32> {
    w.conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .filter(|r| r.available)
        .filter_map(|r| r.id)
        .collect()
}

fn artifact(w: &mut InteractiveWorld, r: &mut InventoryReader, speaker: &str) -> (u8, String) {
    let items = w
        .dialogue_inventory(r.resources(), speaker, None)
        .unwrap()
        .items;
    let found: Vec<_> = items.iter().filter(|(_, name, _)| *name == 5697).collect();
    let [item] = found.as_slice() else {
        panic!("expected one sacred artifact: {found:?}")
    };
    (item.0, item.2.clone())
}

#[test]
#[ignore = "requires installed data and the isolated getblessingfromarbalah save"]
fn installed_arbalah_checkpoint_hand_in_farewell_and_reload() {
    let mut s = checkpoint("getblessingfromarbalah");
    let (mut w, mut r) = restore(&s);
    let priest = actors(&w, Event::Dialogue, 2786)[0].key();
    assert_eq!(
        w.script_state().quests.status(1158, false),
        Some(Status::Botched)
    );
    assert_eq!(
        w.script_state().quests.status(1159, false),
        Some(Status::Accepted)
    );
    assert!(w.script_state().logbook_awards().next().is_none());
    let before = w.character_statistics();
    assert_eq!(
        (before.level, before.base[18], before.reaction_modifier),
        (25, 257473, -3)
    );
    let (owner, item) = artifact(&mut w, &mut r, &priest);
    assert_eq!(owner, 0);
    r.talk_to_actor(&mut w, &priest).unwrap();
    assert_eq!(w.conversation().unwrap().turn.line, 1);
    assert_eq!(responses(&w), [9, 19]);
    reply(&mut r, &mut w, 9);
    assert_eq!(w.conversation().unwrap().turn.line, 260);
    assert_eq!(artifact(&mut w, &mut r, &priest), (1, item.clone()));
    assert_eq!(
        w.script_state().quests.status(1159, false),
        Some(Status::Completed)
    );
    let returned = w.character_statistics();
    assert_eq!(returned.base[18], before.base[18] + 1700);
    assert_eq!(returned.base[19], before.base[19] + 100);
    assert_eq!(returned.reaction_modifier, -3);
    assert!(w.take_award_notices().is_empty());
    reply(&mut r, &mut w, 261);
    assert!(w.conversation().is_none());
    assert_eq!(w.take_award_notices(), [(AwardKind::Blessing, 67)]);
    let after = w.character_statistics();
    eprintln!(
        "M147 before: {}\nafter: {}",
        serde_json::to_value(&before).unwrap(),
        serde_json::to_value(&after).unwrap()
    );
    let mut expected = returned;
    expected.reaction_modifier = 2;
    let expected = serde_json::to_value(expected).unwrap();
    assert_eq!(serde_json::to_value(&after).unwrap(), expected);
    let awards: Vec<_> = w.script_state().logbook_awards().collect();
    assert_eq!(awards.len(), 1);
    assert_eq!((awards[0].0, awards[0].1.id), (AwardKind::Blessing, 67));
    assert_eq!(awards[0].1.second / 60, w.script_state().game_minute);
    let text = r
        .quest_catalog
        .award_text(awards[0].0, awards[0].1.id)
        .unwrap();
    assert!(text.name.contains("returning Arbalah's sacred artifact"));
    assert!(text.description.contains("warm, pleasant sensation"));
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "After Arbalah's farewell");
    drop((w, r));
    let (mut w, mut r) = restore(&store.load("auto").unwrap());
    assert_eq!(
        w.script_state().logbook_awards().collect::<Vec<_>>(),
        awards
    );
    assert_eq!(artifact(&mut w, &mut r, &priest), (1, item));
    assert!(w.take_award_notices().is_empty());
    r.talk_to_actor(&mut w, &priest).unwrap();
    assert!(w.conversation().is_none());
    assert!(r.present_script_speech(&mut w));
    assert!(w.ability_message().contains("holiest of possessions"));
    assert_eq!(
        serde_json::to_value(w.character_statistics()).unwrap(),
        expected
    );
    assert!(w.take_award_notices().is_empty());
    assert_eq!(
        w.script_state().quests.status(1158, false),
        Some(Status::Botched)
    );
    std::fs::remove_dir_all(store.directory()).unwrap();
}

#[test]
#[ignore = "requires installed data and the isolated b4enteringcrashsitecave save"]
fn installed_brehgo_cave_approach_and_first_dialogue() {
    let mut s = checkpoint("b4enteringcrashsitecave");
    let (mut outside, _) = restore(&s);
    assert!(outside.script_state().global_flag(2672));
    // Resume at the authored cave arrival, retaining the pre-entry campaign.
    let mut clock = Clock::from_save(s.clock);
    let (mut w, mut r) = pit::arrive(
        &mut outside,
        &mut s,
        &mut clock,
        Destination {
            map: Some(5078),
            tile: (2087, 2018),
        },
    );
    let ghost = inventory::parse_id("2:589f66b481072f4480cba3ace5703c4a").unwrap();
    let spirit =
        |w: &InteractiveWorld| w.cache.inventory.magick.actor_spell_flags(ghost) & 0x0200_0000 != 0;
    assert!(!spirit(&w));
    assert!(!w.script_state().global_flag(2642));
    let mut tick = 0;
    walk(&mut w, &mut r, (2068, 2001), &mut tick);
    let second = clock.game_second(Duration::ZERO);
    r.tick_magick(&mut w, second, Duration::from_millis(tick * 500));
    assert!(spirit(&w), "{}", w.heartbeat_report());
    assert!(!w.script_state().global_flag(2672));
    // SCR 2768 invokes the corpse's dialogue attachment at statement 9.
    // That continuation floats line 1 before the player starts dialogue.
    assert!(r.present_script_speech(&mut w));
    assert!(r.present_script_speech(&mut w));
    assert!(w.ability_message().contains("help me"));
    r.talk_to_actor(&mut w, &ghost.key()).unwrap();
    assert_eq!(w.conversation().unwrap().turn.line, 2);
    assert!(w.script_state().global_flag(2642));
    assert!(responses(&w).contains(&3));
    reply(&mut r, &mut w, 3);
    assert!(
        w.conversation()
            .unwrap()
            .turn
            .text
            .contains("cursed with madness")
    );
    assert!(responses(&w).contains(&26));
    reply(&mut r, &mut w, 23);
    assert!(w.script_state().marked_areas.contains(&67));
    assert_eq!(
        w.script_state().quests.status(1158, false),
        Some(Status::Mentioned)
    );
    reply(&mut r, &mut w, 35);
    assert_eq!(
        w.script_state().quests.status(1158, false),
        Some(Status::Accepted)
    );
    assert!(w.script_state().logbook_awards().next().is_none());
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "After Brehgo's offer");
    let (mut w, mut r) = restore(&store.load("auto").unwrap());
    assert!(spirit(&w));
    r.talk_to_actor(&mut w, &ghost.key()).unwrap();
    assert!(!responses(&w).contains(&3));
    reply(&mut r, &mut w, 21);
    std::fs::remove_dir_all(store.directory()).unwrap();

    // Change only the test viewpoint between conversations. All quest state,
    // inventory, actor bindings and local flags come from the preceding scene.
    let mut visit = |w: &mut InteractiveWorld, map, tile| {
        let (mut arrived, mut reader) = pit::arrive(
            w,
            &mut s,
            &mut clock,
            Destination {
                map: Some(map),
                tile,
            },
        );
        reader.tick_heartbeats(&mut arrived, Duration::ZERO, (1280, 720));
        (arrived, reader)
    };
    (w, r) = visit(&mut w, 5000, (92894, 83342));
    let priest = actors(&w, Event::Dialogue, 2786)[0].key();
    r.talk_to_actor(&mut w, &priest).unwrap();
    let greeting = if responses(&w).contains(&2) {
        [2, 21]
    } else {
        [4, 241]
    };
    for line in greeting
        .into_iter()
        .chain([31, 41, 51, 61, 71, 81, 91, 101])
    {
        reply(&mut r, &mut w, line);
    }
    assert!(w.script_state().global_flag(2644));
    assert_eq!(
        w.script_state().quests.status(1159, false),
        Some(Status::Accepted)
    );
    (w, r) = visit(&mut w, 5078, (2068, 2001));
    r.talk_to_actor(&mut w, &ghost.key()).unwrap();
    for line in [5, 143, 164, 185] {
        reply(&mut r, &mut w, line);
    }
    assert_eq!(
        w.script_state().quests.status(1158, false),
        Some(Status::Botched)
    );
    assert!(w.script_state().global_flag(2647) && w.script_state().marked_areas.contains(&66));
    (w, r) = visit(&mut w, 5000, (92824, 84702));
    let fahrkus = actors(&w, Event::Dialogue, 2792)[0].key();
    let (owner, item) = artifact(&mut w, &mut r, &fahrkus);
    assert_eq!(owner, 1);
    let key = w.active_npc(&fahrkus).unwrap();
    pillar::approach(&mut w, &mut r, key);
    let greeting = if responses(&w).contains(&2) {
        [2, 21]
    } else {
        [5, 151]
    };
    for line in greeting.into_iter().chain([31, 41]) {
        reply(&mut r, &mut w, line);
    }
    assert_eq!(artifact(&mut w, &mut r, &fahrkus), (0, item));
}
