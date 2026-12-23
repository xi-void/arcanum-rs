use super::*;
use crate::content::{quest::Status, travel::Clock};

mod sale;

const FACTORY: &str = "000000000000000018f3845a9eefb1a60001f3ba00000003";
const MORNING: &str = "000000000000000018f38466c23653b40001f3ba00000004";
const INTACT: &str = "000000000000000018f385a7a1f241780001f96c00000001";
const GATE: Tile = (61998, 65660);
const GUARDS: &str = "000000000000000018f38572f92c7ae70001f96c00000000";

#[test]
#[ignore = "requires installed Tarant and the mansion guard save"]
fn installed_m172_mansion_guards() {
    let s = shrouded_hills::checkpoint(GUARDS);
    assert!(s.scripts.global_flag(2117));
    assert!(!s.scripts.global_flag(1024));
    for talk in [false, true] {
        let (mut w, mut r) = shrouded_hills::restore(&s);
        let at = w.player_map_position().unwrap().0;
        let guards = npc::tests::actors(&w, Event::Dialogue, 1160);
        assert_eq!(guards.len(), 4);
        let mut witnesses = vec![];
        for &id in &guards {
            let (g, _) = w.cache.npc(w.actor_order(id).unwrap()).unwrap();
            let kos = g
                .instance()
                .will_kos(g.prototype.as_ref().map(|p| &p.defaults));
            assert_eq!(kos.unwrap().0, 2833);
            let facts = w
                .dialogue_inventory(r.resources(), &id.key(), w.npc_reaction(&id.key()))
                .unwrap();
            if facts.sees_player.unwrap() {
                witnesses.push(id);
            }
        }
        assert_eq!(witnesses.len(), 1);
        let guard = witnesses[0];
        pulse(&mut w, &mut r, 0);
        if talk {
            // Isolate normal dialogue from the separate sight check.
            let key = w.actor_order(guard).unwrap();
            pillar::approach(&mut w, &mut r, key);
            assert!(w.conversation().is_none());
            assert_eq!(w.script_state().speeches.last().unwrap().line, 2);
            assert!(r.present_script_speech(&mut w));
            assert_eq!(w.dialogue_diagnostic()["farewell"]["line"], 2);
        }
        assert!(!w.cache.inventory.combat.opposing_player(guard));
        r.tick_combat(&mut w, Duration::from_secs(30));
        if !talk {
            assert_eq!(w.player_map_position().unwrap().0, at);
            assert_eq!(
                w.combat_report()["history"][0]["execution"]["statement"],
                15
            );
        }
        assert!(
            w.cache.inventory.combat.opposing_player(guard),
            "{}",
            w.combat_report()["history"]
        );
        let shout = w.script_state().speeches.last().unwrap();
        assert_eq!(shout.owner, guard.key());
        assert_eq!((shout.script, shout.line), (Some(1160), 3));
    }
}

fn factory_time(w: &mut InteractiveWorld, r: &mut InventoryReader, clock: &Clock) {
    let now = Duration::ZERO;
    w.set_game_hour(clock.hour(now));
    w.set_quest_time(clock.hours(now), clock.minute(now));
    w.update_ability_time(clock.game_second(now));
    r.tick_script_calls(w, clock.game_second(now));
}

fn saboteurs(w: &InteractiveWorld) -> Vec<(OriginalId, Tile)> {
    let mut group = vec![];
    for (sector, _) in w.cache.entries.values() {
        for &key in sector.interactions.keys() {
            let Some((npc, tile)) = w.cache.npc(key) else {
                continue;
            };
            let obj = npc.instance();
            let fields =
                mobile::population::Effective::new(&obj, npc.prototype.as_deref()).appearance;
            if fields.heartbeat.is_some_and(|pair| pair[1].0 == 1169) {
                assert!(npc.initially_off);
                assert_eq!(fields.dying.unwrap().0, 1253);
                group.push((npc.id, tile));
            }
        }
    }
    group.sort_by_key(|&(id, _)| id);
    group
}

fn pulse(w: &mut InteractiveWorld, r: &mut InventoryReader, t: u64) {
    let now = Duration::from_secs(t);
    w.advance_effects(now);
    r.tick_heartbeats(w, now, (1280, 720));
    for row in w.heartbeat_report()["recent"].as_array().unwrap() {
        if row["script"] == 1169 {
            assert_ne!(row["result"]["status"], "rejected", "{row}");
        }
    }
}

fn wait(w: &mut InteractiveWorld, r: &mut InventoryReader, clock: &mut Clock, option: usize) {
    r.begin_rest(w, RestMode::Wait, option, Duration::ZERO)
        .unwrap();
    for _ in 0..8 {
        clock.advance_hours(1);
        factory_time(w, r, clock);
        w.finish_rest_hour(clock.hour(Duration::ZERO), Duration::ZERO);
        if w.rest_deadline().is_none() {
            return;
        }
    }
    panic!("Wait did not finish");
}

fn hidden(w: &InteractiveWorld, group: &[(OriginalId, Tile)]) {
    assert_eq!(group.len(), 3);
    assert!(!w.script_state().global_flag(2459));
    assert!(group.iter().all(|(id, _)| w.actor_order(*id).is_none()));
}

fn visible(w: &InteractiveWorld, group: &[(OriginalId, Tile)]) {
    assert!(w.script_state().global_flag(2459));
    assert_eq!(npc::tests::actors(w, Event::Dying, 1253).len(), 3);
    assert!(group.iter().all(|(id, _)| w.actor_order(*id).is_some()));
    assert!(w.script_state().spell_eyes.is_empty());
}

#[test]
#[ignore = "requires installed Tarant and both factory saves"]
fn installed_m172_factory_wait() {
    let store = save::Store::user().unwrap();
    let first = store.load(FACTORY).unwrap();
    let mut s = store.load(MORNING).unwrap();
    for state in [&first, &s] {
        let ledger = &state.scripts.quests;
        assert_eq!(ledger.status(1040, false), Some(Status::Accepted));
        assert_eq!(ledger.status(1041, true), Some(Status::Botched));
        assert!(state.scripts.global_flag(2438));
    }
    let (mut w, mut r) = shrouded_hills::restore(&first);
    let group = saboteurs(&w);
    hidden(&w, &group);
    let mut clock = Clock::from_save(first.clock);
    pulse(&mut w, &mut r, 0);
    wait(&mut w, &mut r, &mut clock, 3);
    assert_eq!(clock.hour(Duration::ZERO), 1);
    // Approach the corner occupied by the last saboteur in ID order.
    // Only that actor is in range. Both neighbours must see the shared
    // flag in this pass, before a combat tick can suspend heartbeats.
    let (_, (x, y)) = *group.last().unwrap();
    let boundary = (
        if group.iter().any(|&(_, (a, _))| a < x) {
            x + 30
        } else {
            x - 30
        },
        if group.iter().any(|&(_, (_, b))| b < y) {
            y + 30
        } else {
            y - 30
        },
    );
    assert_eq!(
        group
            .iter()
            .map(|&(_, (a, b))| a.abs_diff(boundary.0).max(b.abs_diff(boundary.1)))
            .collect::<Vec<_>>(),
        [31, 31, 30]
    );
    let east = group.iter().map(|&(_, tile)| tile).max().unwrap();
    let position = |w: &mut InteractiveWorld, distance: u32| {
        let tile = (east.0 + distance, east.1);
        w.cache.player.as_mut().unwrap().relocate(tile);
    };
    position(&mut w, 31);
    pulse(&mut w, &mut r, 11);
    hidden(&w, &group);
    w.cache.player.as_mut().unwrap().relocate(boundary);
    pulse(&mut w, &mut r, 17);
    visible(&w, &group);
    clock.advance_hours(3);
    factory_time(&mut w, &mut r, &clock);
    pulse(&mut w, &mut r, 29);
    hidden(&w, &group);
    position(&mut w, 30);
    // Let ordinary play time cross midnight the following night, without Wait.
    clock.advance_seconds(86399 - clock.game_second(Duration::ZERO) % 86400);
    factory_time(&mut w, &mut r, &clock);
    pulse(&mut w, &mut r, 35);
    hidden(&w, &group);
    clock = Clock::from_save(clock.for_save(Duration::from_secs(1)));
    factory_time(&mut w, &mut r, &clock);
    assert_eq!(clock.hour(Duration::ZERO), 0);
    pulse(&mut w, &mut r, 41);
    visible(&w, &group);
    drop((w, r));

    // Arriving in range at night must also work on first registration,
    // before the scheduler has cached any encounter scripts.
    let (mut w, mut r) = shrouded_hills::restore(&first);
    factory_time(&mut w, &mut r, &clock);
    w.cache.player.as_mut().unwrap().relocate(boundary);
    pulse(&mut w, &mut r, 0);
    visible(&w, &group);
    drop((w, r));

    let (mut w, mut r) = shrouded_hills::restore(&s);
    assert_eq!(saboteurs(&w), group);
    let mut clock = Clock::from_save(s.clock);
    position(&mut w, 1);
    clock.advance_seconds(23 * 3600 + 1800 - clock.game_second(Duration::ZERO) % 86400);
    factory_time(&mut w, &mut r, &clock);
    pulse(&mut w, &mut r, 0);
    hidden(&w, &group);
    if std::env::var("ARCANUM_M172_EXPORT").as_deref() == Ok("1") {
        s.clock = clock.for_save(Duration::ZERO);
        snapshot(&w, &mut s);
        s.camera_offset = None;
        pit::write_playtest(&s, "M172 - Bates factory 23:30", None);
    }
    wait(&mut w, &mut r, &mut clock, 0);
    assert_eq!(clock.hour(Duration::ZERO), 0);
    assert_eq!(clock.minute(Duration::ZERO), 30);
    // At ordinary frame intervals, the first reveal can immediately start
    // turn-based combat and suspend the remaining independent callbacks.
    for step in 1..=110 {
        let now = Duration::from_millis(step * 100);
        w.advance_effects(now);
        r.tick_heartbeats(&mut w, now, (1280, 720));
        if w.script_state().global_flag(2459) {
            break;
        }
        r.tick_combat(&mut w, now);
    }
    visible(&w, &group);
    for &(id, _) in &group {
        assert!(w.cache.effects.contains_key(&(w.actor_order(id), 42)));
    }
    s.clock = clock.for_save(Duration::ZERO);
    let temp = save::Store::temporary();
    save_at(&w, &mut s, &temp, "Bates factory during raid");
    drop((w, r));
    let mut s = temp.load("auto").unwrap();
    let (mut w, mut r) = shrouded_hills::restore(&s);
    pulse(&mut w, &mut r, 0);
    visible(&w, &group);
    assert!(!w.cache.effects.keys().any(|k| k.1 == 42));
    r.tick_combat(&mut w, Duration::ZERO);
    let combat = &w.cache.inventory.combat;
    assert!(group.iter().any(|(id, _)| combat.opposing_player(*id)));
    let guards: Vec<_> = w
        .cache
        .active_actors
        .keys()
        .filter_map(|&key| {
            let (npc, _) = w.cache.npc(key)?;
            let defaults = &npc.prototype.as_ref()?.defaults;
            let (script, _) = npc.instance().will_kos(Some(defaults))?;
            (script == 1989).then_some(npc.id)
        })
        .collect();
    assert!(!guards.is_empty());
    for step in 1..=600 {
        let now = Duration::from_millis(step * 250);
        w.advance_player(now, None);
        w.advance_effects(now);
        if let Some((id, _)) = group.iter().find(|(id, _)| w.corpse_tile(*id).is_none()) {
            if w.combat_ap().is_some_and(|ap| ap < 5 || step % 16 == 0) {
                w.end_combat_turn();
            } else if !w.player_moving() {
                w.order_actor_attack(&id.key(), false).unwrap();
            }
        } else {
            break;
        }
        r.tick_combat(&mut w, now);
        for &id in &guards {
            assert!(!w.cache.inventory.combat.opposing_player(id));
        }
        assert!(!w.player_is_dead());
    }
    assert!(w.script_state().global_flag(1023), "{}", w.combat_report());
    assert!(group.iter().all(|(id, _)| w.corpse_tile(*id).is_some()));
    let (mut w, mut r) = shrouded_hills::arrive(&mut w, &mut s, 5000, (61997, 65660));
    shrouded_hills::talk(&mut w, &mut r, 1060, &[]);
    assert!(w.conversation().is_none());
    assert_eq!(w.script_state().speeches.last().unwrap().line, 331);
    r.present_script_speech(&mut w);
    clock.advance_hours(10);
    factory_time(&mut w, &mut r, &clock);
    s.clock = clock.for_save(Duration::ZERO);
    if std::env::var("ARCANUM_M172_EXPORT").as_deref() == Ok("1") {
        snapshot(&w, &mut s);
        s.camera_offset = None;
        pit::write_playtest(&s, "M172 - Report to the captain", None);
    }
    std::fs::remove_dir_all(temp.directory()).unwrap();
    report(w, r, s);
}

#[test]
#[ignore = "requires installed Tarant and ARCANUM_M172_REPORT_SLOT after the raid"]
fn installed_bates_report() {
    let slot = std::env::var("ARCANUM_M172_REPORT_SLOT").unwrap();
    let s = shrouded_hills::checkpoint(&slot);
    let (w, r) = shrouded_hills::restore(&s);
    report(w, r, s);
}

fn report(mut w: InteractiveWorld, mut r: InventoryReader, mut s: save::State) {
    let temp = save::Store::temporary();
    let gate = doors::leaf(&w, doors::key_at(&w, GATE));
    assert_eq!(gate.unlock_script, 1151);
    let locked = gate.may_open(
        w.door_states(),
        10,
        false,
        w.script_state(),
        GATE,
        Actor::Player,
    );
    assert_eq!(locked.err().as_deref(), Some("door is locked"));
    let before = w.character_statistics().base[18];
    shrouded_hills::talk(&mut w, &mut r, 1060, &[5, 128]);
    assert_eq!(
        w.script_state().quests.status(1040, false),
        Some(Status::Completed)
    );
    assert!(w.script_state().global_flag(1024));
    let paid = w.character_statistics().base[18];
    assert!(paid > before);
    assert!(w.script_state().portals.is_none());
    // Let more than an hour elapse. The captain's lock command is permanent.
    let mut clock = Clock::from_save(s.clock);
    clock.advance_hours(2);
    factory_time(&mut w, &mut r, &clock);
    s.clock = clock.for_save(Duration::ZERO);
    save_at(&w, &mut s, &temp, "Bates factory reported");
    drop((w, r));
    let mut s = temp.load("auto").unwrap();
    let (mut w, mut r) = shrouded_hills::restore(&s);
    shrouded_hills::talk(&mut w, &mut r, 1060, &[]);
    assert!(w.conversation().is_none());
    assert_eq!(w.script_state().speeches.last().unwrap().line, 309);
    assert_eq!(w.character_statistics().base[18], paid);
    cross_gate(&mut w, &mut r, &mut s);
    // Test the living audience upstairs. S1195 replaces the original
    // dialogue attachment after Schuyler's lead.
    let (mut w, mut r) = shrouded_hills::arrive(&mut w, &mut s, 5012, (97, 84));
    r.tick_heartbeats(&mut w, Duration::ZERO, (1280, 720));
    let guards = npc::tests::actors(&w, Event::Dialogue, 1160);
    assert!(!guards.is_empty());
    r.tick_combat(&mut w, Duration::ZERO);
    let report = w.combat_report();
    assert!(
        report["history"].as_array().unwrap().iter().any(|entry| {
            entry["event"] == "will_kos"
                && entry["source"]["path"] == "scr/02833batesupstairsguardskos.scr"
                && entry["execution"]["outcome"]["run_default"] == false
        }),
        "{}",
        report["history"]
    );
    assert!(
        guards
            .iter()
            .all(|&id| !w.cache.inventory.combat.opposing_player(id))
    );
    // Keep an admitted visitor as a control for the intrusion checkpoint.
    s.camera_offset = None;
    save_at(&w, &mut s, &temp, "Bates upstairs after admission");
    let bates = npc::tests::actors(&w, Event::Dying, 1037)[0];
    let key = w.actor_order(bates).unwrap();
    pillar::approach(&mut w, &mut r, key);
    let session = w.conversation().expect("Bates should grant an audience");
    assert_eq!((session.script_id(), session.turn.line), (1047, 1));
    drop((w, r));
    let admitted = temp.load("auto").unwrap();
    let (mut w, mut r) = shrouded_hills::restore(&admitted);
    let (x, y) = admitted.tile;
    let guard = guards
        .iter()
        .filter_map(|&id| w.actor_order(id))
        .min_by_key(|key| x.abs_diff(key.1.2).max(y.abs_diff(key.1.1)))
        .unwrap();
    pillar::approach(&mut w, &mut r, guard);
    assert_eq!(w.script_state().speeches.last().unwrap().line, 2);
    r.tick_combat(&mut w, Duration::from_secs(30));
    assert!(
        guards
            .iter()
            .all(|&id| !w.cache.inventory.combat.opposing_player(id))
    );
    if std::env::var("ARCANUM_M172_EXPORT").as_deref() == Ok("1") {
        pit::write_playtest(&admitted, "M172 - Upstairs guards after admission", None);
    }
    std::fs::remove_dir_all(temp.directory()).unwrap();
}

#[test]
#[ignore = "requires installed Tarant and the intact gate save"]
fn installed_m172_intact_gate() {
    let mut s = shrouded_hills::checkpoint(INTACT);
    let (mut w, mut r) = shrouded_hills::restore(&s);
    cross_gate(&mut w, &mut r, &mut s);
}

fn cross_gate(w: &mut InteractiveWorld, r: &mut InventoryReader, s: &mut save::State) {
    let key = doors::key_at(w, GATE);
    let door = doors::leaf(w, key);
    let lock = abilities::LockId::Door(door.id);
    let from = GATE;
    let to = neighbor(GATE, door.direction).unwrap();
    let handler = door.unlock.as_ref().unwrap().as_ref().unwrap();
    let owner = handler.0.owner.clone();
    let detached = |w: &InteractiveWorld| {
        w.script_state()
            .detached
            .get(&owner)
            .is_some_and(|events| events.contains(&Event::Unlock))
    };
    assert_eq!(door.unlock_script, 1151);
    assert!(w.script_state().global_flag(1024));
    assert!(!w.door_states().is_open(door));
    let report = w.door_states().diagnostic(door, &w.cache);
    assert!(report["unlock_check"].is_null(), "{report}");
    assert_eq!(report["locked"], false, "{report}");
    assert_eq!(report["developer_unlock"], false);
    let mut tick = 0;
    // Both saves start one tile beside the near end of the gate edge.
    // Approach it without crossing, then preview the step through it.
    assert!(!detached(w));
    walk(w, r, from, &mut tick);
    assert!(!w.door_states().is_open(doors::leaf(w, key)));
    let preview = w.cache.player_path(from, to, true).unwrap();
    assert_eq!(preview.len(), 1);
    assert!(!detached(w));
    // Permission doesn't override a magical hold. A rejected interaction
    // must leave the Unlock callback available for the next attempt.
    assert!(w.cache.door_states.spell_holds.insert(lock));
    let held = w
        .cache
        .use_target(key, Duration::from_secs(tick), &mut None);
    assert_eq!(
        held.unwrap().err().as_deref(),
        Some("door is magically held")
    );
    assert!(!detached(w));
    assert!(w.cache.door_states.spell_holds.remove(&lock));
    walk(w, r, to, &mut tick);
    assert!(detached(w));
    assert!(w.door_states().is_open(doors::leaf(w, key)));
    w.cache
        .use_target(key, Duration::from_secs(tick + 2), &mut None)
        .unwrap()
        .unwrap();
    assert!(!w.door_states().is_open(doors::leaf(w, key)));
    let temp = save::Store::temporary();
    save_at(w, s, &temp, "Bates gate crossed");
    *s = temp.load("auto").unwrap();
    (*w, *r) = shrouded_hills::restore(s);
    assert!(detached(w));
    walk(w, r, from, &mut tick);
    assert!(w.door_states().is_open(doors::leaf(w, key)));
    std::fs::remove_dir_all(temp.directory()).unwrap();
}
