use super::*;
use crate::content::{quest::Status, travel::Clock};
use npc::tests::{actors, reply, restored_scene};

fn reference() -> save::State {
    let store = save::Store::user().unwrap();
    let slot = store
        .slots()
        .unwrap()
        .into_iter()
        .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == "falcons ache"))
        .expect("requires the isolated falcons ache save");
    store.load(&slot.id).unwrap()
}

fn scene(s: &save::State) -> (InteractiveWorld, InventoryReader) {
    let (mut w, reader) = restored_scene(
        &s.map,
        Some(s.tile),
        Some((&s.objects, &s.doors[&s.map], &s.scripts)),
    );
    let clock = Clock::from_save(s.clock);
    w.cache.scripts.game_second = clock.game_second(Duration::ZERO);
    w.update_ability_time(clock.game_second(Duration::ZERO));
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    (w, reader)
}

#[test]
#[ignore = "requires installed data and the isolated falcons ache save"]
fn provocation_and_hand_in() {
    let mut s = reference();
    let (mut w, mut reader) = scene(&s);
    let bench = actors(&w, Event::Dialogue, 1080)[0];
    let key = w.actor_order(bench).unwrap();
    assert_eq!(
        w.script_state().quests.status(1019, false),
        Some(Status::Accepted)
    );
    pillar::approach(&mut w, &mut reader, key);
    assert_eq!(w.conversation().unwrap().turn.line, 1);
    for r in [2, 13, 23, 33, 39] {
        reply(&mut reader, &mut w, r);
    }
    let responses = &w.conversation().unwrap().turn.responses;
    assert!(responses.iter().any(|r| r.id == Some(46)));
    assert!(!responses.iter().any(|r| r.id == Some(45)));
    for r in [47, 176] {
        reply(&mut reader, &mut w, r);
    }
    reader.present_script_speech(&mut w);
    reader.talk_to_actor(&mut w, &bench.key()).unwrap();
    for r in [187, 211, 216, 222, 226] {
        reply(&mut reader, &mut w, r);
    }
    assert!(w.conversation().is_none(), "{}", w.dialogue_diagnostic());
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "After the dare");
    drop((w, reader));
    s = store.load("auto").unwrap();
    let (mut w, mut reader) = scene(&s);
    let surveyors = actors(&w, Event::Dying, 1075);
    assert_eq!(surveyors.len(), 4);
    s.clock = encounter(&mut w, &mut reader, s.clock, false);
    assert!(w.script_state().global_flag(2530));
    assert!(w.script_state().global_flag(1070));
    assert!(!w.player_is_dead());
    for id in &surveyors {
        assert!(w.corpse_tile(*id).is_some());
    }
    assert_eq!(
        serde_json::to_value(w.script_state()).unwrap()["variables"]["1006"],
        4
    );
    assert!(w.script_state().followers.values().all(|f| !f.dead));
    save_at(&w, &mut s, &store, "After the curse");
    let mut s = store.load("auto").unwrap();
    let (mut w, mut reader) = scene(&s);
    assert!(w.script_state().global_flag(1070));
    let mut clock = Clock::from_save(s.clock);
    clock.advance_seconds(100);
    let second = clock.game_second(Duration::ZERO);
    w.update_ability_time(second);
    reader.tick_script_calls(&mut w, second);
    reader.tick_magick(&mut w, second, Duration::ZERO);
    assert!(surveyors.iter().all(|id| w.corpse_tile(*id).is_some()));
    assert!(!w.player_is_dead());
    let state = serde_json::to_value(w.script_state()).unwrap();
    assert_eq!(state["variables"]["1006"], 4);
    assert!(
        !state["calls"]
            .as_object()
            .into_iter()
            .flatten()
            .flat_map(|(_, calls)| calls.as_array().unwrap())
            .any(|call| call["script"] == 2351)
    );
    s.clock = clock.for_save(Duration::ZERO);
    let (mut town, mut reader) = placed_scene(5018, (1976, 2061));
    town.restore_door_states(DoorStates::from_save(&s.doors[&town.map]).unwrap());
    town.inherit_object_state(&mut w);
    let raven = actors(&town, Event::Dialogue, 1074)[0];
    s.camera_offset = None;
    speech_checkpoint(&town, &mut s, &store, "Raven - Silver Lady");
    let key = town.actor_order(raven).unwrap();
    pillar::approach(&mut town, &mut reader, key);
    let before = town.character_statistics().base[18];
    for r in [52, 110, 281, 284, 287, 290] {
        reply(&mut reader, &mut town, r);
    }
    let warning = &town.conversation().unwrap().turn;
    assert_eq!(warning.speech_id, Some(45));
    assert!(warning.voice.is_some() && warning.text.ends_with("come and find me..."));
    reply(&mut reader, &mut town, 293);
    assert_eq!(
        town.script_state().quests.status(1019, false),
        Some(Status::Completed)
    );
    let rewarded = town.character_statistics().base[18];
    assert_eq!(rewarded - before, 6400);
    save_at(&town, &mut s, &store, "After Raven's hand-in");
    let mut s = store.load("auto").unwrap();
    let (mut town, mut reader) = scene(&s);
    reader.talk_to_actor(&mut town, &raven.key()).unwrap();
    reply(&mut reader, &mut town, 52);
    assert!(
        !town
            .conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .any(|r| r.id == Some(110) && r.available)
    );
    reply(&mut reader, &mut town, 121);
    assert_eq!(town.character_statistics().base[18], rewarded);
    let dest = chamber_entrance(&mut town, &mut reader);
    let (mut chambers, mut reader) = placed_scene(dest.map.unwrap(), dest.tile);
    chambers.inherit_object_state(&mut town);
    let lady = actors(&chambers, Event::Dialogue, 1073);
    assert_eq!(lady.len(), 1);
    let key = chambers.actor_order(lady[0]).unwrap();
    pillar::approach(&mut chambers, &mut reader, key);
    for r in [2, 12, 18, 21, 26] {
        reply(&mut reader, &mut chambers, r);
    }
    assert_eq!(chambers.conversation().unwrap().turn.line, 63);
    assert!(chambers.script_state().global_flag(1083));
    for id in [64, 67, 70, 73, 76, 80, 41, 44, 47, 50, 53, 56, 61, 86] {
        reply(&mut reader, &mut chambers, id);
    }
    reader.present_script_speech(&mut chambers);
    let (mut town, mut reader) = placed_scene(5018, s.tile);
    town.restore_door_states(DoorStates::from_save(&s.doors[&town.map]).unwrap());
    town.inherit_object_state(&mut chambers);
    speech_checkpoint(&town, &mut s, &store, "Raven - Dark Elves");
    reader.talk_to_actor(&mut town, &raven.key()).unwrap();
    for id in [52, 111, 298, 319, 400, 403, 406, 410, 419] {
        reply(&mut reader, &mut town, id);
    }
    let elves = &town.conversation().unwrap().turn;
    assert_eq!(elves.speech_id, Some(72));
    assert!(elves.voice.is_some() && elves.text.ends_with("picked to play..."));
    for id in [423, 426, 434, 437, 440, 446, 454, 471, 475, 477, 488] {
        reply(&mut reader, &mut town, id);
    }
    assert_eq!(
        town.script_state().quests.status(1021, false),
        Some(Status::Accepted)
    );
    let clerk = inventory::parse_id("2:5be00e36033cd4118f1d00e02920220c").unwrap();
    let (mut hall, mut reader) = placed_scene(5022, (96, 93));
    if let Some(doors) = s.doors.get(&hall.map) {
        hall.restore_door_states(DoorStates::from_save(doors).unwrap());
    }
    hall.inherit_object_state(&mut town);
    let key = hall.actor_order(clerk).unwrap();
    speech_checkpoint(&hall, &mut s, &store, "Hall of Records");
    pillar::approach(&mut hall, &mut reader, key);
    for id in [2, 14, 21, 54, 69, 75, 80, 84, 89, 76, 92, 94] {
        reply(&mut reader, &mut hall, id);
    }
    let obituary = &hall.conversation().unwrap().turn;
    assert!(obituary.voice.is_none() && obituary.text.ends_with("what a dreadful incident."));
    std::fs::remove_dir_all(store.directory()).unwrap();
}

fn speech_checkpoint(w: &InteractiveWorld, s: &mut save::State, store: &save::Store, label: &str) {
    assert!(w.conversation().is_none());
    if std::env::var_os("ARCANUM_M158_EXPORT").is_some() {
        save_at(w, s, store, label);
        pit::write_playtest(s, &format!("M158 - {label}"), None);
    }
}

pub(super) fn chamber_entrance(
    town: &mut InteractiveWorld,
    reader: &mut InventoryReader,
) -> Destination {
    let gate = town
        .cache
        .ordered
        .iter()
        .find_map(|r| {
            let target = town.cache.target(r.key)?;
            match &target.action {
                Action::SceneryUse(h) if h.0.script == 1410 => Some(r.key),
                _ => None,
            }
        })
        .expect("scripted entrance to the queen's chambers");
    use_scenery(town, reader, gate);
    let dest = town
        .take_transition_with_effect()
        .expect("Raven's introduction opens the chambers")
        .0;
    assert_eq!(dest.map, Some(5019));
    dest
}

fn encounter(
    w: &mut InteractiveWorld,
    reader: &mut InventoryReader,
    saved_clock: (u64, u64),
    player_first: bool,
) -> (u64, u64) {
    let mut clock = Clock::from_save(saved_clock);
    let mut play = Duration::ZERO;
    let bench = actors(w, Event::Dialogue, 1080)[0].key();
    let mut played_effect = false;
    let mut played_sound = false;
    for tick in 0..400 {
        let dt = Duration::from_millis(100);
        let now = dt * tick;
        if w.combat_ap().is_none() {
            play += dt;
        }
        clock.step_combat(w.take_elapsed_combat_rounds());
        let second = clock.game_second(play);
        reader.tick_script_calls(w, second);
        reader.tick_magick(w, second, now);
        played_effect |= w.cache.effects.keys().any(|(_, entry)| *entry == 2212);
        played_sound |= w
            .take_sounds()
            .any(|s| matches!(s, SoundEvent::Effect(20050)));
        w.update_ability_time(second);
        w.advance_effects(now);
        reader.tick_heartbeats(w, now, (1280, 720));
        if player_first && !w.script_state().global_flag(2529) && !w.player_is_dead() {
            w.order_actor_attack(&bench, true).unwrap();
        }
        reader.tick_combat(w, now);
        if w.combat_ap().is_some() && (!player_first || w.combat_ap().is_some_and(|ap| ap < 5)) {
            w.end_combat_turn();
        }
        if w.player_is_dead() || w.script_state().global_flag(1070) {
            break;
        }
    }
    assert!(
        played_effect && played_sound,
        "Quench Life target effect {played_effect}, sound {played_sound}"
    );
    clock.for_save(play)
}

#[test]
#[ignore = "requires installed data and the isolated falcons ache save"]
fn attacking_first() {
    let s = reference();
    let (mut w, mut reader) = scene(&s);
    let bench = actors(&w, Event::Dialogue, 1080)[0];
    let key = w.actor_order(bench).unwrap();
    pillar::approach(&mut w, &mut reader, key);
    reply(&mut reader, &mut w, 7);
    encounter(&mut w, &mut reader, s.clock, true);
    assert!(w.script_state().global_flag(2529));
    assert!(!w.script_state().global_flag(2530));
    assert!(w.player_is_dead());
    assert_eq!(w.script_state().followers.len(), 1);
    assert!(w.script_state().followers.keys().all(|k| {
        w.cache
            .inventory
            .magick
            .down(inventory::parse_id(k).unwrap())
    }));
    assert!(
        w.script_state()
            .followers
            .keys()
            .all(|k| w.script_state().replacements[k][&Event::Dialogue] == 1849)
    );
    assert!(
        actors(&w, Event::Dying, 1075)
            .into_iter()
            .all(|id| w.corpse_tile(id).is_none())
    );
}
