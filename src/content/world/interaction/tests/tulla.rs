use super::*;
use crate::content::{quest::Status, travel::Clock};
use npc::tests::{actors, reply, restored_scene};

const ENTRY: Tile = (28450, 31171);
const EXIT: Tile = (28437, 31171);
const INSIDE: Tile = (28432, 31167);
const OUTSIDE: Tile = (28454, 31171);

pub(in crate::content::world) fn restore(s: &save::State) -> (InteractiveWorld, InventoryReader) {
    let doors = s
        .doors
        .get(&s.map)
        .cloned()
        .unwrap_or_else(|| DoorStates::default().for_save());
    let (mut w, r) = restored_scene(&s.map, Some(s.tile), Some((&s.objects, &doors, &s.scripts)));
    w.cache.player.as_mut().unwrap().set_facing(s.facing);
    (w, r)
}

fn guard(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let id = actors(w, Event::Dialogue, 2348)[0];
    r.talk_to_actor(w, &id.key()).unwrap();
    assert_eq!(w.conversation().unwrap().turn.line, 1);
}

fn expect_effects(w: &InteractiveWorld, followers: &[inventory::PartyPortrait], pillars: [u32; 2]) {
    for (name, eye) in pillars.into_iter().zip([1200, 1201]) {
        let key = w
            .cache
            .ordered
            .iter()
            .find(|r| {
                w.cache
                    .structure(r.key)
                    .is_some_and(|s| s.fields.name == Some(name))
            })
            .unwrap()
            .key;
        assert!(
            w.cache.effects.contains_key(&(Some(key), eye)),
            "missing scenery effect {eye} on {name}"
        );
    }
    assert!(w.cache.effects.contains_key(&(None, 1202)));
    for f in followers {
        let id = inventory::parse_id(&f.id).unwrap();
        assert!(
            w.cache
                .effects
                .contains_key(&(Some(w.actor_order(id).unwrap()), 1202))
        );
    }
}

fn arrive(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    now: u64,
    tile: Tile,
    clock: &mut Clock,
) {
    r.tick_script_calls(w, now + 7);
    assert!(w.transition.is_none());
    r.tick_script_calls(w, now + 8);
    let (destination, facing, eye) = w.take_transition_with_effect().unwrap();
    assert_eq!(
        destination,
        Destination {
            map: Some(5000),
            tile
        }
    );
    assert_eq!(Some(facing), w.player_facing());
    assert!(eye.is_none());
    let (mut arrived, reader) = placed_scene(5000, tile);
    arrived.cache.player.as_mut().unwrap().set_facing(facing);
    arrived.inherit_object_state(w);
    arrived.finish_script_journey(clock, destination);
    assert_eq!(arrived.player_map_position().unwrap().0, tile);
    assert_eq!(arrived.player_facing(), Some(facing));
    (*w, *r) = (arrived, reader);
}

#[test]
#[ignore = "requires installed data and a copy of the tulla campaign slot"]
fn installed_tulla_admission_and_return() {
    let store = save::Store::user().unwrap();
    let slot = store
        .slots()
        .unwrap()
        .into_iter()
        .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == "tulla"))
        .unwrap();
    let mut s = store.load(&slot.id).unwrap();
    let campaign = s.scripts.clone();
    let temp = save::Store::temporary();
    let (mut w, mut r) = restore(&s);
    let mut clock = Clock::from_save(s.clock);
    let now = clock.game_second(Duration::ZERO);
    r.tick_script_calls(&mut w, now);
    let mut tick = 0;
    let party = r.party_portraits(&w);
    assert_eq!(party.len(), 2);
    let before = serde_json::to_value(w.save_objects()).unwrap();
    assert_eq!(s.scripts.quests.status(1051, false), Some(Status::Accepted));
    assert_eq!(
        s.scripts.quests.status(1053, false),
        Some(Status::Completed)
    );
    assert_eq!(s.scripts.story_state, 18);
    assert!(!w.script_state().global_flag(2527));
    walk(&mut w, &mut r, ENTRY, &mut tick);
    r.tick_script_calls(&mut w, now + 8);
    assert!(w.transition.is_none());
    walk(&mut w, &mut r, (28454, 31169), &mut tick);
    guard(&mut w, &mut r);
    reply(&mut r, &mut w, 9);
    assert_eq!(w.conversation().unwrap().turn.line, 33);
    assert!(w.script_state().global_flag(2527));
    reply(&mut r, &mut w, 34);
    walk(&mut w, &mut r, (28451, 31171), &mut tick);
    r.tick_script_calls(&mut w, now + 16);
    assert!(w.transition.is_none());
    walk(&mut w, &mut r, ENTRY, &mut tick);
    expect_effects(&w, &party, [1655, 1666]);

    // Saving during the one-second effect preserves the original delayed call.
    clock.advance_seconds(16);
    s.clock = clock.for_save(Duration::ZERO);
    save_at(&w, &mut s, &temp, "Crossing the pillars");
    let pending = temp.load("auto").unwrap();
    (w, r) = restore(&pending);
    r.tick_tile_scripts(&mut w);
    clock = Clock::from_save(pending.clock);
    let crossing = clock.game_second(Duration::ZERO);
    assert_eq!(w.script_state().next_call(), Some(crossing + 8));
    arrive(&mut w, &mut r, crossing, INSIDE, &mut clock);
    let after = serde_json::to_value(w.save_objects()).unwrap();
    for key in ["items", "character", "accounts", "hotkeys"] {
        assert_eq!(before[key], after[key], "{key}");
    }
    assert_eq!(w.script_state().followers, campaign.followers);
    assert_eq!(w.script_state().quests, campaign.quests);
    assert_eq!(w.script_state().reputations, campaign.reputations);
    assert_eq!(w.script_state().marked_areas, campaign.marked_areas);
    assert_eq!(w.script_state().story_state, 18);
    let arrived = r.party_portraits(&w);
    assert_eq!(arrived.len(), party.len());
    for (old, new) in party.iter().zip(arrived) {
        assert_eq!(
            (&old.id, old.health, old.fatigue),
            (&new.id, new.health, new.fatigue)
        );
        assert!(npc::in_range(INSIDE, new.tile));
    }
    clock.advance_seconds(8);
    s.clock = clock.for_save(Duration::ZERO);
    save_at(&w, &mut s, &temp, "Inside Tulla");
    (w, r) = restore(&temp.load("auto").unwrap());
    r.tick_tile_scripts(&mut w);
    r.tick_script_calls(&mut w, now + 48);
    assert!(w.transition.is_none());
    walk(&mut w, &mut r, EXIT, &mut tick);
    expect_effects(&w, &party, [1653, 1654]);
    arrive(&mut w, &mut r, now + 48, OUTSIDE, &mut clock);
    r.tick_script_calls(&mut w, now + 64);
    guard(&mut w, &mut r);
    reply(&mut r, &mut w, 2);
    walk(&mut w, &mut r, ENTRY, &mut tick);
    arrive(&mut w, &mut r, now + 64, INSIDE, &mut clock);

    // Visit a resident through the city streets. Students answer with floating speech.
    r.tick_heartbeats(&mut w, Duration::ZERO, (1280, 720));
    walk(&mut w, &mut r, (28434, 31162), &mut tick);
    r.tick_combat(&mut w, Duration::from_secs(1));
    assert!(!w.combat_blocks_travel(), "{}", w.combat_report());
    let student = inventory::parse_id("2:534cd1ed1d9b774abdd74d257dc4b0f9").unwrap();
    let key = w.actor_order(student).unwrap();
    pillar::approach(&mut w, &mut r, key);
    assert!(
        w.script_state()
            .speeches
            .iter()
            .any(|s| s.script == Some(2727))
    );
    r.tick_combat(&mut w, Duration::from_secs(2));
    assert!(!w.combat_blocks_travel(), "{}", w.combat_report());
    // Shorten the separate tower route to check Jorian's ordinary first meeting.
    let (mut tower, mut reader) = placed_scene(5031, (285, 217));
    tower.inherit_object_state(&mut w);
    let jorian = actors(&tower, Event::Dialogue, 1835)[0];
    reader.talk_to_actor(&mut tower, &jorian.key()).unwrap();
    assert_eq!(tower.conversation().unwrap().turn.line, 1);
    std::fs::remove_dir_all(temp.directory()).unwrap();
}

#[test]
#[ignore = "requires installed Tulla guard and sector tile scripts"]
fn installed_tulla_premature_visit() {
    let (mut w, mut r) = placed_scene(5000, (28454, 31169));
    guard(&mut w, &mut r);
    reply(&mut r, &mut w, 4);
    assert_eq!(w.conversation().unwrap().turn.line, 17);
    reply(&mut r, &mut w, 29);
    guard(&mut w, &mut r);
    reply(&mut r, &mut w, 11);
    assert_eq!(w.conversation().unwrap().turn.line, 42);
    reply(&mut r, &mut w, 54);
    let mut tick = 0;
    walk(&mut w, &mut r, ENTRY, &mut tick);
    r.tick_script_calls(&mut w, 16);
    assert!(!w.script_state().global_flag(2527));
    assert!(w.transition.is_none());

    let guard = actors(&w, Event::Dying, 2342)[0];
    r.script_kill(&mut w, guard, Duration::ZERO).unwrap();
    assert!(w.script_state().has_reputation(1045));
    assert!(!w.script_state().global_flag(2527));
    walk(&mut w, &mut r, (28451, 31171), &mut tick);
    walk(&mut w, &mut r, ENTRY, &mut tick);
    r.tick_script_calls(&mut w, 24);
    assert_eq!(w.take_transition().unwrap().0.tile, INSIDE);
}

#[test]
#[ignore = "requires installed Albert and Tulla's gate"]
fn installed_tulla_npc_tile_teleport() {
    let (mut w, mut r) = placed_scene(5000, OUTSIDE);
    // The placed actor starts switched off until his own campaign encounter.
    let albert = inventory::parse_id("2:48c869ff4617544d82a01163b43fe4c0").unwrap();
    let mut setup = w.script_state().clone();
    setup.switched_off.insert(albert.key());
    w.restore_script_state(setup);
    let key = w.actor_order(albert).unwrap();
    let (actor, start) = w.cache.npc(key).unwrap();
    let triggerer = crate::content::script::Actor::Npc(albert, actor.script_name());
    w.cache.enter_script_tile(ENTRY, triggerer);
    r.tick_tile_scripts(&mut w);
    assert_eq!(w.cache.npc(key).unwrap().1, start);
    w.cache.scripts.set_global_flag(2395).unwrap();
    w.cache.enter_script_tile(ENTRY, triggerer);
    r.tick_tile_scripts(&mut w);
    let key = w.actor_order(albert).unwrap();
    assert_eq!(w.cache.npc(key).unwrap().1, INSIDE);
    assert_eq!(w.player_map_position().unwrap().0, OUTSIDE);
    assert!(w.transition.is_none());
}
