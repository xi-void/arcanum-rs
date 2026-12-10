use super::*;
use crate::content::{quest::Status, travel::Clock};
use npc::tests::{actors, reply, restored_scene};

fn campaign(s: &save::State) -> (InteractiveWorld, InventoryReader, String) {
    let doors = s
        .doors
        .get(&s.map)
        .cloned()
        .unwrap_or_else(|| DoorStates::default().for_save());
    let (mut w, mut r) =
        restored_scene(&s.map, Some(s.tile), Some((&s.objects, &doors, &s.scripts)));
    let clock = Clock::from_save(s.clock);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    r.tick_script_calls(&mut w, clock.game_second(Duration::ZERO));
    let id = actors(&w, Event::Dialogue, 1108).first().unwrap().key();
    let at = w.cache.target(w.active_npc(&id).unwrap()).unwrap().tile;
    w.cache.player.as_mut().unwrap().relocate((at.0 + 1, at.1));
    r.talk_to_actor(&mut w, &id).unwrap();
    (w, r, id)
}

#[test]
#[ignore = "requires installed data and the nasrudin campaign slot"]
fn installed_nasrudin_movie_and_bogaroth_objective() {
    let store = save::Store::user().unwrap();
    if std::env::var_os("ARCANUM_NASRUDIN_RELOAD").is_some() {
        let s = store.load("auto").unwrap();
        let (mut w, mut r, _) = campaign(&s);
        assert_eq!(w.conversation().unwrap().turn.line, 540);
        for line in [542, 546] {
            reply(&mut r, &mut w, line);
        }
        assert!(!w.script_fade_pending());
        assert_eq!(w.script_state().quests, s.scripts.quests);
        assert_eq!(w.script_state().rumors, s.scripts.rumors);
        assert_eq!(w.script_state().story_state, 17);
        assert!(s.discovered.contains(&52));
        assert_eq!(w.script_state().followers, s.scripts.followers);
        let objects = serde_json::to_value(w.save_objects()).unwrap();
        let saved = serde_json::to_value(s.objects).unwrap();
        for field in ["character", "items"] {
            assert_eq!(objects[field], saved[field]);
        }
        return;
    }
    let slot = store
        .slots()
        .unwrap()
        .into_iter()
        .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == "nasrudin"))
        .unwrap();
    let temp = save::Store::temporary();
    temp.quicksave(slot.metadata.unwrap(), &store.load(&slot.id).unwrap(), &[])
        .unwrap();
    let mut s = temp.load("auto").unwrap();
    let old_rumors = s.scripts.rumors.clone();
    let (mut w, mut r, id) = campaign(&s);
    // Compare the restored records, including ownership, transaction order,
    // equipment and container contents. Older saves can encode empty wield state.
    let old_items = serde_json::to_value(w.save_objects()).unwrap()["items"].clone();
    assert_eq!(old_items.as_array().unwrap().len(), 1257);
    for line in [3, 27, 108, 113, 47, 55, 60, 66, 71, 77, 84, 1506] {
        reply(&mut r, &mut w, line);
    }
    let before = w.save_objects();
    let xp = w.character_statistics().base[18];
    let position = w.player_map_position();
    reply(&mut r, &mut w, 1508);
    assert_eq!(w.conversation().unwrap().turn.line, 1507);
    assert!(!w.script_state().global_flag(2063));
    assert_eq!(w.character_statistics().base[18], xp);
    assert!(!r.choose_dialogue_response(&mut w, 0));
    let fade = w.take_script_fade().unwrap();
    assert_eq!(
        (fade.seconds, fade.sound, fade.movie, fade.delay),
        (0, 0, 4, 0)
    );
    assert!(!r.choose_dialogue_response(&mut w, 0));
    assert!(r.finish_script_fade(&mut w).unwrap());
    assert!(!r.finish_script_fade(&mut w).unwrap());
    let session = w.conversation().unwrap();
    assert_eq!(session.target, id);
    assert_eq!(session.turn.line, 90);
    assert_eq!(w.player_map_position(), position);
    assert!(w.script_state().global_flag(2063));
    assert_eq!(w.character_statistics().base[18], xp + 12600);
    assert_eq!(
        w.script_state().quests.status(1024, false),
        Some(Status::Completed)
    );
    assert_eq!(
        serde_json::to_value(before).unwrap()["items"],
        serde_json::to_value(w.save_objects()).unwrap()["items"]
    );
    for line in [95, 500, 505, 510, 515, 525] {
        reply(&mut r, &mut w, line);
    }
    assert!(w.conversation().is_none());
    assert_eq!(
        w.script_state().quests.status(1053, false),
        Some(Status::Accepted)
    );
    assert_eq!(w.script_state().story_state, 17);
    assert!(w.script_state().marked_areas.contains(&52));
    let acquired: Vec<_> = w
        .script_state()
        .rumors
        .keys()
        .filter(|id| !old_rumors.contains_key(id))
        .copied()
        .collect();
    assert_eq!(acquired, [2111, 2117]);
    assert_eq!(w.script_state().followers, s.scripts.followers);
    assert_eq!(
        serde_json::to_value(w.save_objects()).unwrap()["items"],
        old_items
    );

    let mut atlas = crate::content::map_atlas::Atlas::load(r.resources()).unwrap();
    atlas.discovered = s.discovered;
    assert!(atlas.observe_markers(w.script_state()));
    s.discovered = atlas.discovered;
    save_at(&w, &mut s, &temp, "Bogaroth objective");
    // Load through the normal XDG store in an independent process.
    let saves = temp.directory().join("arcanum-rs/saves");
    std::fs::create_dir_all(&saves).unwrap();
    std::fs::rename(temp.directory().join("auto.ars"), saves.join("auto.ars")).unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "installed_nasrudin_movie_and_bogaroth_objective",
            "--ignored",
            "--nocapture",
        ])
        .env("XDG_DATA_HOME", temp.directory())
        .env("ARCANUM_NASRUDIN_RELOAD", "1")
        .status()
        .unwrap();
    std::fs::remove_dir_all(temp.directory()).unwrap();
    assert!(status.success());
}
