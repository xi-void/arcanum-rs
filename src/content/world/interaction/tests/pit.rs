use super::*;
use crate::content::{save, travel::Clock};
use crate::sector::objects::OriginalId;
use npc::tests::{actors, reply, restored_scene};

#[test]
#[ignore = "requires installed data and ARCANUM_PIT_SLOT in an isolated save store"]
fn installed_pit_campaign() {
    campaign(false);
}

#[test]
#[ignore = "requires installed data and ARCANUM_PIT_SLOT in an isolated save store"]
fn installed_pit_campaign_surrender() {
    campaign(true);
}

pub(in crate::content::world) fn write_playtest(s: &save::State, name: &str, slot: Option<&str>) {
    let user = save::Store::user().unwrap();
    user.write(
        slot,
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
    eprintln!("{name}: {}", user.recent().unwrap());
}

pub(super) fn arrive(
    from: &mut InteractiveWorld,
    s: &mut save::State,
    clock: &mut Clock,
    dest: Destination,
) -> (InteractiveWorld, InventoryReader) {
    s.doors
        .insert(from.map.clone(), from.door_states().for_save());
    let (mut to, mut reader) = placed_scene(dest.map.unwrap(), dest.tile);
    if let Some(doors) = s.doors.get(&to.map) {
        to.restore_door_states(DoorStates::from_save(doors).unwrap());
    }
    to.inherit_object_state(from);
    to.finish_script_journey(clock, dest);
    to.set_game_hour(clock.hour(Duration::ZERO));
    to.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    reader.tick_script_calls(&mut to, clock.game_second(Duration::ZERO));
    (to, reader)
}

fn reload(
    w: &InteractiveWorld,
    state: &mut save::State,
    store: &save::Store,
    clock: &Clock,
) -> (InteractiveWorld, InventoryReader) {
    state.clock = clock.for_save(Duration::ZERO);
    save_at(w, state, store, "Pit checkpoint");
    *state = store.load("auto").unwrap();
    let (mut restored, mut reader) = restored_scene(
        &state.map,
        Some(state.tile),
        Some((&state.objects, &state.doors[&state.map], &state.scripts)),
    );
    restored.set_game_hour(clock.hour(Duration::ZERO));
    restored.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    let before = serde_json::to_value(&state.objects).unwrap();
    let after = serde_json::to_value(restored.save_objects()).unwrap();
    for field in ["items", "character", "accounts", "hotkeys"] {
        assert_eq!(before[field], after[field], "{field} changed on reload");
    }
    assert_eq!(
        w.script_state().followers,
        restored.script_state().followers
    );
    reader.tick_script_calls(&mut restored, clock.game_second(Duration::ZERO));
    (restored, reader)
}

fn visit_thorvald(w: &mut InteractiveWorld, reader: &mut InventoryReader, spared_borag: bool) {
    let guard = actors(w, Event::Dialogue, 1069)[0];
    let key = w.actor_order(guard).unwrap();
    pillar::approach(w, reader, key);
    if spared_borag {
        reply(reader, w, 10);
        reply(reader, w, 19);
    } else {
        reply(reader, w, 9);
    }
    assert_eq!(w.conversation().unwrap().turn.line, 145);
    assert!(reader.choose_dialogue_response(w, 0));
    assert!(w.cache.scripts.global_flag(1036));
    assert!(w.journal_keys().contains(&29));
    reader.talk_to_actor(w, &guard.key()).unwrap();
    assert!(
        !w.conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .any(|r| r.available && matches!(r.id, Some(9 | 10)))
    );
    w.close_dialogue("completed");
    for at in [(20703, 55938), (20703, 55930)] {
        let key = doors::key_at(w, at);
        assert_eq!(doors::leaf(w, key).key_id, 29);
        w.approach_interaction(key, false);
        for step in 0..60 {
            w.advance_player(Duration::from_millis(step * 500), None);
            if w.cache.door_states.is_open(doors::leaf(w, key)) {
                break;
            }
        }
        assert!(
            w.cache.door_states.is_open(doors::leaf(w, key)),
            "failed to open {at:?}"
        );
    }
    let thorvald = actors(w, Event::Dialogue, 1066)[0];
    let key = w.actor_order(thorvald).unwrap();
    pillar::approach(w, reader, key);
    assert_eq!(w.dialogue_diagnostic()["active"]["script_id"], 1066);
    w.close_dialogue("completed");
}

fn duel(
    w: &mut InteractiveWorld,
    reader: &mut InventoryReader,
    opponent: OriginalId,
    spare: bool,
    tick: &mut u64,
) {
    let id = opponent.key();
    for _ in 0..800 {
        *tick += 1;
        let now = Duration::from_millis(*tick * 250);
        w.advance_effects(now);
        if w.corpse_tile(opponent).is_some() {
            assert!(!spare, "Borag died before yielding");
            return;
        }
        if spare && !w.combat_blocks_travel() {
            let key = w.actor_order(opponent).unwrap();
            pillar::approach(w, reader, key);
            reply(reader, w, 2);
            reply(reader, w, 11);
            assert!(w.cache.scripts.global_flag(1059));
            assert!(reader.talk_to_actor(w, &id).is_err());
            return;
        }
        if spare && w.ability.casting.is_none() && w.combat_ap().is_none_or(|ap| ap >= 5) {
            let (r, _) = w.cache.npc(w.actor_order(opponent).unwrap()).unwrap();
            let (_, stats) = w.cache.inventory.npc_vitals(
                opponent,
                &r.prototype.as_ref().unwrap().defaults,
                &r.instance(),
            );
            // Harm first, then the less damaging weapon. Leave Borag conscious for his turn.
            if stats.current_health == stats.max_health {
                w.select_spell(55);
                w.select_party_actor(&id, false);
            } else if stats.current_health * 100 <= stats.max_health * 30 {
                w.end_combat_turn();
            } else {
                w.order_actor_attack(&id, false).unwrap();
            }
        } else if !spare {
            w.order_actor_attack(&id, false).unwrap();
        }
        reader.resolve_targeted_action(w, now);
        reader.tick_combat(w, now);
        if w.combat_ap().is_some_and(|ap| ap < 5) {
            w.end_combat_turn();
        }
        assert!(!w.player_is_dead(), "player died fighting {id}");
    }
    panic!("Bout did not finish: {}", w.combat_report());
}

fn campaign(spare: bool) {
    let slot = std::env::var("ARCANUM_PIT_SLOT").unwrap();
    let mut s = save::Store::user().unwrap().load(&slot).unwrap();
    let mut clock = Clock::from_save(s.clock);
    let (mut w, mut reader) = restored_scene(
        &s.map,
        Some(s.tile),
        Some((&s.objects, &s.doors[&s.map], &s.scripts)),
    );
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    reader.tick_heartbeats(&mut w, Duration::ZERO, (1280, 720));
    let id = inventory::parse_id("2:ddc5b1d17f0ad4118f1d00e02920220c").unwrap();
    let (resident, night) = w.cache.npc(w.actor_order(id).unwrap()).unwrap();
    assert_eq!(night, (20691, 55938));
    assert_eq!(resident.prototype_id, 27330);
    assert!(resident.single_generator().is_none() && !resident.initially_off);
    assert_eq!(actors(&w, Event::Dialogue, 1243), [id]);
    assert!(w.script_state().global_flag(1060));
    let mode = reader.rest_mode(&mut w, false).unwrap();
    reader.begin_rest(&mut w, mode, 5, Duration::ZERO).unwrap();
    while w.rest_deadline().is_some() {
        clock.advance_hours(1);
        w.set_game_hour(clock.hour(Duration::ZERO));
        w.finish_rest_hour(clock.hour(Duration::ZERO), Duration::ZERO);
    }
    let day = (20698u32, 55946u32);
    for step in 0..180 {
        let now = Duration::from_millis(step * 400);
        w.advance_effects(now);
        reader.tick_combat(&mut w, now);
        let (_, at) = w.cache.npc(w.actor_order(id).unwrap()).unwrap();
        if at.0.abs_diff(day.0).max(at.1.abs_diff(day.1)) <= 1 {
            break;
        }
    }
    let key = w.actor_order(id).unwrap();
    let at = w.cache.npc(key).unwrap().1;
    assert!(
        at.0.abs_diff(day.0).max(at.1.abs_diff(day.1)) <= 1,
        "{at:?}"
    );
    assert!(pickable_frame(&w, key).starts_with("art/unique_npc/hmmvg/"));
    let store = save::Store::temporary();
    let prepare = std::env::var("ARCANUM_PREPARE_PIT_SLOT").ok();
    if !spare && prepare.as_deref() == Some("start") {
        s.clock = clock.for_save(Duration::ZERO);
        save_at(&w, &mut s, &store, "At the pit entrance");
        write_playtest(&s, "M124 - Gorrin at the pit entrance", None);
    }
    pillar::approach(&mut w, &mut reader, key);
    for r in [2, 11, 40, 50, 76] {
        reply(&mut reader, &mut w, r);
    }
    assert_eq!(w.conversation().unwrap().turn.line, 150);
    reply(&mut reader, &mut w, 151);
    let virgil = s.scripts.followers.keys().next().unwrap().clone();
    reader.issue_follower_order(&mut w, &virgil, 5).unwrap();
    reader.talk_to_actor(&mut w, &id.key()).unwrap();
    for r in [33, 50, 76] {
        reply(&mut reader, &mut w, r);
    }
    let mut tick = 1000;
    for bout in 1..=5 {
        let (dest, _) = w.take_transition().unwrap();
        assert_eq!((dest.map, dest.tile), (Some(5010), (94, 95)));
        let (mut arena, mut fight) = arrive(&mut w, &mut s, &mut clock, dest);
        let start = clock.game_second(Duration::ZERO);
        fight.tick_heartbeats(&mut arena, Duration::ZERO, (1280, 720));
        assert!(arena.active_npc(&virgil).is_err());
        let deaths = [1257, 1244, 1244, 1244, 1250];
        let opponents = actors(&arena, Event::Dying, deaths[bout - 1])
            .into_iter()
            .filter(|id| arena.corpse_tile(*id).is_none())
            .collect::<Vec<_>>();
        assert_eq!(
            opponents.len(),
            if bout == 5 { 3 } else { 1 },
            "bout {bout} {}",
            arena.heartbeat_report()
        );
        tick += 1;
        fight.tick_combat(&mut arena, Duration::from_millis(tick * 250));
        assert!(arena.combat_blocks_travel(), "bout {bout} did not engage");
        if bout == 3 {
            (arena, fight) = reload(&arena, &mut s, &store, &clock);
            assert!(arena.combat_blocks_travel());
        }
        for opponent in opponents {
            assert!(arena.cache.scripts.next_call().is_none());
            duel(&mut arena, &mut fight, opponent, spare, &mut tick);
        }
        tick += 1;
        fight.tick_combat(&mut arena, Duration::from_millis(tick * 250));
        let due = arena
            .cache
            .scripts
            .next_call()
            .expect("dying script queued the return");
        assert_eq!(due - start, if bout == 5 { 80 } else { 40 });
        if bout == 1 {
            (arena, fight) = reload(&arena, &mut s, &store, &clock);
            assert_eq!(arena.cache.scripts.next_call(), Some(due));
        }
        assert!(arena.take_transition().is_none());
        clock.advance_seconds(due - start);
        fight.tick_script_calls(&mut arena, due);
        fight.tick_script_calls(&mut arena, due);
        let (dest, _) = arena.take_transition().expect("scheduled return");
        assert_eq!(arena.cache.scripts.next_call(), None);
        if spare {
            assert!(actors(&arena, Event::Dialogue, 2532).is_empty());
        }
        assert_eq!((dest.map, dest.tile), (Some(5000), (20696, 55947)));
        assert!(arena.take_transition().is_none());
        (w, reader) = arrive(&mut arena, &mut s, &mut clock, dest);
        assert!(w.cache.scripts.followers[&virgil].waiting);
        if bout == 2 {
            (w, reader) = reload(&w, &mut s, &store, &clock);
        }
        if bout == 1 {
            assert_eq!(w.cache.scripts.global_flag(1038), !spare);
            visit_thorvald(&mut w, &mut reader, spare);
        }
        let key = w.actor_order(id).unwrap();
        pillar::approach(&mut w, &mut reader, key);
        assert_eq!(
            w.conversation().unwrap().turn.line,
            [96, 109, 109, 109, 114][bout - 1]
        );
        assert!(!w.cache.scripts.has_reputation(1042));
        if spare {
            break;
        }
        if bout == 5 {
            reply(&mut reader, &mut w, 115);
            reply(&mut reader, &mut w, 121);
        } else {
            reply(&mut reader, &mut w, if bout == 1 { 97 } else { 110 });
            reply(&mut reader, &mut w, 106);
        }
    }
    if !spare {
        let award = |w: &InteractiveWorld| {
            w.reputation_entries()
                .filter(|(id, _, _)| *id == 1042)
                .map(|(_, minute, description)| {
                    assert!(
                        description
                            .unwrap()
                            .starts_with("Champion of the Pit on the Isle of Despair.")
                    );
                    minute.unwrap()
                })
                .collect::<Vec<_>>()
        };
        let before = award(&w);
        assert_eq!(before.len(), 1);
        (w, reader) = reload(&w, &mut s, &store, &clock);
        if prepare.as_deref() == Some("champion") {
            write_playtest(&s, "M124 - Champion after five bouts", None);
        }
        reader.talk_to_actor(&mut w, &id.key()).unwrap();
        reply(&mut reader, &mut w, 33);
        assert_eq!(w.conversation().unwrap().turn.line, 44);
        assert!(
            !w.conversation()
                .unwrap()
                .turn
                .responses
                .iter()
                .any(|r| r.available && matches!(r.id, Some(49..=51)))
        );
        assert_eq!(award(&w), before);
    }
    std::fs::remove_dir_all(store.directory()).unwrap();
}
