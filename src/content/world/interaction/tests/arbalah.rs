use super::crash_site::{defeat, export};
use super::*;
use crate::content::{quest::Status, script::awards::AwardKind, travel::Clock};
use npc::tests::{actors, reply};

const GHOST: &str = "2:589f66b481072f4480cba3ace5703c4a";
const HOUSE: Tile = (92894, 83342);
const CAVE: Tile = (2068, 2001);

const BEFORE_CAVE: &str = "000000000000000018f15f9b7ad38cd70008519000000000";
const BEFORE_REWARD: &str = "000000000000000018f15fc1ffda321a0008519000000001";

fn checkpoint(slot: &str) -> save::State {
    save::Store::user().unwrap().load(slot).unwrap()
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
#[ignore = "requires installed UAP and isolated arbalah"]
fn installed_m164_arbalah_notice() {
    let s = checkpoint("000000000000000018f2178127a2509a000ca77200000005");
    let (mut w, mut r) = restore(&s);
    let priest = actors(&w, Event::Dialogue, 2786)[0].key();
    r.talk_to_actor(&mut w, &priest).unwrap();
    assert!(responses(&w).contains(&9));
    reply(&mut r, &mut w, 9);
    assert!(w.take_award_notices().is_empty());
    reply(&mut r, &mut w, 261);
    let notices = w.take_award_notices();
    assert_eq!(notices, [(AwardKind::Blessing, 67)]);
    let (kind, id) = notices[0];
    let text = r.quest_catalog.award_text(kind, id).unwrap();
    w.set_feedback(Feedback::award(kind, text.notice, text.description));
    assert_eq!(w.feedback().kind, FeedbackKind::Award(kind));
    assert!(w.ability_message().contains("warm, pleasant sensation"));
    w.ability_feedback("replaced".to_owned());
    assert_eq!(w.feedback().kind, FeedbackKind::Plain);
}

#[test]
#[ignore = "requires installed data and the isolated getblessingfromarbalah save"]
fn installed_arbalah_checkpoint_hand_in_farewell_and_reload() {
    let mut s = checkpoint(BEFORE_REWARD);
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
    let (speaker, _, text) = w.farewell().unwrap();
    assert_eq!(speaker, priest);
    assert!(text.contains("holiest of possessions"));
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
#[ignore = "requires installed UAP and M160 bregofloat"]
fn installed_m160_brehgo_reapproach() {
    // The player's slot is already past S2768. Cross the same trigger again.
    let s = checkpoint("000000000000000018f2170b701fd81c000ca77200000002");
    let (mut w, mut r) = restore(&s);
    assert!(w.script_state().global_flag(2642) && !w.script_state().global_flag(2672));
    let mut tick = 0;
    walk(&mut w, &mut r, (2087, 2018), &mut tick);
    assert!(
        w.script_state().global_flag(2672),
        "{}",
        w.heartbeat_report()
    );
    assert!(!r.present_script_speech(&mut w));
    walk(&mut w, &mut r, CAVE, &mut tick);
    assert!(
        w.heartbeat_report()["recent"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["script"] == 2768)
    );
    assert!(!w.script_state().global_flag(2672));
    assert!(r.present_script_speech(&mut w));
    assert!(r.present_script_speech(&mut w));
    let (speaker, line, text) = w.farewell().unwrap();
    assert_eq!((speaker, line), (GHOST, 1));
    assert!(text.contains("help me"));
    assert!(!r.present_script_speech(&mut w));
    r.talk_to_actor(&mut w, GHOST).unwrap();
    assert_eq!(w.conversation().unwrap().script_id(), 2789);
}

#[test]
#[ignore = "requires installed data and the isolated b4enteringcrashsitecave save"]
fn installed_brehgo_cave_approach_and_first_dialogue() {
    let (mut w, mut r, mut s) = competing_accounts(false);
    r.talk_to_actor(&mut w, GHOST).unwrap();
    for line in [5, 143, 164, 185] {
        reply(&mut r, &mut w, line);
    }
    assert_eq!(
        w.script_state().quests.status(1158, false),
        Some(Status::Botched)
    );
    assert!(w.script_state().global_flag(2647) && w.script_state().marked_areas.contains(&66));
    (w, r) = visit(&mut w, &mut s, 5000, (92824, 84702));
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

fn competing_accounts(reconsider: bool) -> (InteractiveWorld, InventoryReader, save::State) {
    let mut s = checkpoint(BEFORE_CAVE);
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
    let ghost = inventory::parse_id(GHOST).unwrap();
    let spirit =
        |w: &InteractiveWorld| w.cache.inventory.magick.actor_spell_flags(ghost) & 0x0200_0000 != 0;
    assert!(!spirit(&w));
    assert!(!w.script_state().global_flag(2642));
    if !reconsider {
        export(&w, &mut s, "Spirit approach");
    }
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
    let (speaker, line, text) = w.farewell().unwrap();
    assert_eq!((speaker, line), (GHOST, 1));
    assert!(text.contains("help me") && !w.ability_message().contains("help me"));
    assert!(w.dialogue_anchor().is_some() && w.conversation().is_none());
    let now = w.cache.effect_time;
    w.advance_effects(now + Duration::from_secs(5));
    assert!(w.farewell().is_some());
    w.advance_effects(now + Duration::from_secs(6));
    assert!(w.farewell().is_none());
    assert!(!r.present_script_speech(&mut w));
    if reconsider {
        export(&w, &mut s, "Hear Brehgo");
    }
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
    if reconsider {
        for line in [26, 73, 90] {
            reply(&mut r, &mut w, line);
        }
    } else {
        reply(&mut r, &mut w, 23);
    }
    assert!(w.script_state().marked_areas.contains(&67));
    assert_eq!(
        w.script_state().quests.status(1158, false),
        Some(Status::Mentioned)
    );
    if reconsider {
        r.talk_to_actor(&mut w, GHOST).unwrap();
        reply(&mut r, &mut w, 9);
    } else {
        reply(&mut r, &mut w, 35);
    }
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
    (w, r) = visit(&mut w, &mut s, 5000, HOUSE);
    if reconsider {
        export(&w, &mut s, "Hear Arbalah");
    }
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
    (w, r) = visit(&mut w, &mut s, 5078, CAVE);
    (w, r, s)
}

fn visit(
    w: &mut InteractiveWorld,
    s: &mut save::State,
    map: i32,
    tile: Tile,
) -> (InteractiveWorld, InventoryReader) {
    let mut clock = Clock::from_save(s.clock);
    let (mut arrived, mut r) = pit::arrive(
        w,
        s,
        &mut clock,
        Destination {
            map: Some(map),
            tile,
        },
    );
    r.tick_heartbeats(&mut arrived, Duration::ZERO, (1280, 720));
    (arrived, r)
}

fn check_death(w: &InteractiveWorld, blessed: bool) {
    let st = w.script_state();
    assert!(st.global_flag(2643), "{}", w.combat_report());
    assert_eq!(
        st.quests.status(1159, false),
        Some(if blessed {
            Status::Completed
        } else {
            Status::Botched
        })
    );
    assert_eq!(
        st.logbook_awards()
            .map(|(kind, a)| (kind, a.id))
            .collect::<Vec<_>>(),
        if blessed {
            vec![(AwardKind::Blessing, 67)]
        } else {
            vec![]
        }
    );
    assert_eq!(
        w.character_statistics().reaction_modifier,
        if blessed { 2 } else { -3 }
    );
}

fn kill_priest(w: &mut InteractiveWorld, r: &mut InventoryReader, blessed: bool) {
    let priest = actors(w, Event::Dying, 2788)[0];
    assert!(!w.script_state().global_flag(2643));
    let pc = w.character_statistics();
    let reps = w.reputation_entries().count();
    let awards: Vec<_> = w.script_state().logbook_awards().collect();
    let combat_xp = defeat(w, r, priest, 8);
    check_death(w, blessed);
    assert_eq!(
        w.script_state().logbook_awards().collect::<Vec<_>>(),
        awards
    );
    assert!(w.take_award_notices().is_empty());
    assert_eq!(w.reputation_entries().count(), reps);
    let after = w.character_statistics();
    // Per-hit rounding varies with the sequence of impacts. The 160-point
    // pool and 32-point kill bonus are separate from either quest payout.
    assert!((32..=192).contains(&combat_xp));
    assert_eq!(after.base[18] - pc.base[18], combat_xp);
    assert_eq!(after.base[19] - pc.base[19], -12);
    assert_eq!(after.base[20], pc.base[20]);
    assert_eq!(
        w.combat_report()["history"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["event"] == "dying_script" && e["actor"] == serde_json::json!(priest))
            .count(),
        1
    );
}

fn report(w: &mut InteractiveWorld, r: &mut InventoryReader, last_line: i32) {
    let botched = last_line == 261;
    let before = w.character_statistics();
    r.talk_to_actor(w, GHOST).unwrap();
    if botched {
        assert_eq!(w.conversation().unwrap().turn.line, 250);
        reply(r, w, 253);
    } else {
        reply(r, w, 7);
        reply(r, w, 113);
    }
    reply(r, w, last_line);
    assert!(w.script_state().global_flag(2645));
    assert_eq!(
        w.script_state().quests.status(1158, false),
        Some(if botched {
            Status::Botched
        } else {
            Status::Completed
        })
    );
    let after = w.character_statistics();
    assert_eq!(
        after.base[18] - before.base[18],
        if botched { 0 } else { 1700 }
    );
    assert_eq!(
        after.base[19] - before.base[19],
        match last_line {
            261 => -50,
            125 => -100,
            123 => 0,
            _ => unreachable!(),
        }
    );
    assert_eq!(after.base[20], before.base[20]);
    r.tick_magick(w, w.script_state().game_second, Duration::from_secs(10));
    assert_eq!(
        w.cache
            .inventory
            .magick
            .actor_spell_flags(inventory::parse_id(GHOST).unwrap())
            & npc::SPOKEN_WITH_DEAD,
        0
    );
    assert!(r.talk_to_actor(w, GHOST).is_err());
    assert_eq!(w.character_statistics().base, after.base);
}

#[test]
#[ignore = "requires installed UAP and the isolated M160 playtest store"]
fn installed_crash_site_playtest_immediate_death() {
    let store = save::Store::user().unwrap();
    let mut before = None;
    for slot in store.slots().unwrap() {
        let name = slot.metadata.unwrap().name;
        if name.starts_with("M160 - ") {
            let s = store.load(&slot.id).unwrap();
            if name == "M160 - Hear Arbalah" {
                before = Some(s);
            }
        }
    }
    let mut s = before.expect("missing pre-conversation checkpoint");
    let (mut w, mut r) = restore(&s);
    assert_eq!(
        w.script_state().quests.status(1159, false),
        Some(Status::Unknown)
    );
    assert_eq!(
        w.script_state().quests.status(1158, false),
        Some(Status::Accepted)
    );
    kill_priest(&mut w, &mut r, false);
    (w, r) = visit(&mut w, &mut s, 5078, CAVE);
    check_death(&w, false);
    report(&mut w, &mut r, 125);
}

#[test]
#[ignore = "requires installed UAP and isolated getblessingfromarbalah"]
fn installed_m160_arbalah_death_before_hand_in() {
    let mut s = checkpoint(BEFORE_REWARD);
    let (mut w, mut r) = restore(&s);
    let at = (92892, 83346);
    let key = w.cache.entries[&tile_sector_id(at)].0.doors_at[&at][0];
    let Action::Door(d) = &w.cache.target(key).unwrap().action else {
        panic!()
    };
    for (hour, locked) in [(6, true), (7, false), (21, false), (22, true)] {
        assert_eq!(
            d.may_open(
                w.door_states(),
                hour,
                false,
                w.script_state(),
                at,
                Actor::Player
            )
            .is_err(),
            locked
        );
    }
    kill_priest(&mut w, &mut r, false);
    (w, r) = visit(&mut w, &mut s, 5078, CAVE);
    check_death(&w, false);
    export(&w, &mut s, "Release after betrayal");
    report(&mut w, &mut r, 261);
}

// Fork at the same living NPC before the theft. Vary only the social
// prerequisites. Both alternatives must preserve the artifact's identity.
fn alternative_acquisitions(s: &save::State, thief: &str, id: &str) {
    for bluff in [false, true] {
        let (mut w, mut r) = restore(s);
        w.cache.inventory.character.base[3] = 20;
        if bluff {
            w.cache.inventory.character.basic_skills[11] = 2;
        }
        r.talk_to_actor(&mut w, thief).unwrap();
        for line in [2, 23, 51] {
            reply(&mut r, &mut w, line);
        }
        if bluff {
            reply(&mut r, &mut w, 61);
            reply(&mut r, &mut w, 71);
            r.talk_to_actor(&mut w, thief).unwrap();
            reply(&mut r, &mut w, 9);
            reply(&mut r, &mut w, 81);
            r.tick_combat(&mut w, Duration::from_secs(1));
            assert!(w.conversation().is_none() && w.combat_blocks_travel());
        } else {
            reply(&mut r, &mut w, 62);
            reply(&mut r, &mut w, 98);
            assert_eq!(artifact(&mut w, &mut r, thief), (1, id.into()));
            let actor = inventory::parse_id(thief).unwrap();
            defeat(&mut w, &mut r, actor, 8);
            w.advance_effects(Duration::from_secs(15));
            let key = w.active_npc(thief).unwrap();
            pillar::approach(&mut w, &mut r, key);
            assert_eq!(w.take_container_request().as_deref(), Some(thief));
            r.transfer(&mut w, id, thief, "player", None).unwrap();
        }
        assert_eq!(artifact(&mut w, &mut r, thief), (0, id.into()));
        for q in [1158, 1159] {
            assert_eq!(
                w.script_state().quests.status(q, false),
                Some(Status::Accepted)
            );
        }
    }
}

#[test]
#[ignore = "requires installed UAP and isolated b4enteringcrashsitecave"]
fn installed_m160_arbalah_death_after_blessing() {
    const RESUME: &str = "ARCANUM_M160_RESUME";
    if std::env::var_os(RESUME).is_some() {
        let s = save::Store::user().unwrap().load("auto").unwrap();
        let (mut w, mut r) = restore(&s);
        check_death(&w, true);
        assert_eq!(
            s.scripts.logbook_awards().collect::<Vec<_>>(),
            w.script_state().logbook_awards().collect::<Vec<_>>()
        );
        assert!(w.take_award_notices().is_empty());
        report(&mut w, &mut r, 123);
        check_death(&w, true);
        return;
    }
    let (mut w, mut r, mut s) = competing_accounts(true);
    r.talk_to_actor(&mut w, GHOST).unwrap();
    for line in [5, 143, 164, 183] {
        reply(&mut r, &mut w, line);
    }
    assert!(w.script_state().global_flag(2647) && w.script_state().marked_areas.contains(&66));
    assert_eq!(
        w.script_state().quests.status(1158, false),
        Some(Status::Accepted)
    );
    (w, r) = visit(&mut w, &mut s, 5000, (92824, 84702));
    let thief = actors(&w, Event::Dialogue, 2792)[0].key();
    let (owner, id) = artifact(&mut w, &mut r, &thief);
    assert_eq!(owner, 1);
    let key = w.active_npc(&thief).unwrap();
    let tile = w.cache.npc(key).unwrap().1;
    let cell = |at| SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, at);
    let adjacent = (0..8)
        .filter_map(|dir| neighbor(tile, dir))
        .find(|&at| {
            collision::can_stand(cell(at))
                && collision::can_reach_container(at, tile, cell)
                && collision::sight(at, tile, false, cell)
        })
        .unwrap();
    walk(&mut w, &mut r, adjacent, &mut 0);
    export(&w, &mut s, "Fahrkus");
    snapshot(&w, &mut s);
    alternative_acquisitions(&s, &thief, &id);
    let fate = w.character_statistics().base[20];
    w.set_fate(crate::content::fate::Fate::PickPocket, true)
        .unwrap();
    r.activate_skill(&mut w, 5).unwrap();
    w.select_party_actor(&thief, false);
    assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
    assert!(w.pick_pocket_open(), "{}", w.ability_message());
    assert_eq!(
        r.transfer(&mut w, &id, &thief, "player", None).unwrap()["success"],
        true
    );
    w.close_theft_inventory();
    assert_eq!(w.character_statistics().base[20], fate - 1);
    assert_eq!(artifact(&mut w, &mut r, &thief), (0, id.clone()));
    (w, r) = visit(&mut w, &mut s, 5000, HOUSE);
    let priest = actors(&w, Event::Dialogue, 2786)[0].key();
    export(&w, &mut s, "Before blessing - both accepted");
    let before = w.character_statistics();
    r.talk_to_actor(&mut w, &priest).unwrap();
    reply(&mut r, &mut w, 9);
    assert_eq!(artifact(&mut w, &mut r, &priest), (1, id));
    assert!(w.take_award_notices().is_empty());
    reply(&mut r, &mut w, 261);
    assert_eq!(w.take_award_notices(), [(AwardKind::Blessing, 67)]);
    let after = w.character_statistics();
    assert_eq!(after.reaction_modifier, before.reaction_modifier + 5);
    assert_eq!(after.base[18], before.base[18] + 1700);
    assert_eq!(after.base[19], before.base[19] + 100);
    assert_eq!(after.base[20], before.base[20]);
    export(&w, &mut s, "After blessing - before attack");
    kill_priest(&mut w, &mut r, true);
    (w, _) = visit(&mut w, &mut s, 5078, CAVE);
    check_death(&w, true);
    export(&w, &mut s, "Report for reward");
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "After Arbalah's death");
    void::restore_in_fresh_process(&store, RESUME);
}
