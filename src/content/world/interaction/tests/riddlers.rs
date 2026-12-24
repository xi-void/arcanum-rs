use super::*;
use crate::content::{quest::Status, script};
use npc::tests::{actors, reply};
use praetor::{at, replies, status};
use shrouded_hills::{checkpoint, restore, talk};

const ASK_AWAY: &str = "000000000000000018eba67a566b9b0d0004ec7d00000000";
const INN: &str = "000000000000000018f12f459037e61800077bb700000000";
const SECOND: Tile = (70201, 91992);
const THIRD: Tile = (70170, 91953);

// XRiddlers selects a speaker line via SAT_RANDOM. Each row gives the question,
// the correct response and one wrong response from that question.
const FIRST_ROUND: &[(i32, i32, i32)] = &[
    (26, 28, 27),
    (47, 48, 49),
    (53, 55, 54),
    (59, 62, 60),
    (65, 69, 66),
];
const SECOND_ROUND: &[(i32, i32, i32)] = &[
    (14, 17, 15),
    (31, 32, 33),
    (37, 39, 38),
    (43, 46, 44),
    (49, 53, 50),
];
const THIRD_ROUND: &[(i32, i32, i32)] = &[
    (9, 12, 10),
    (26, 27, 28),
    (32, 34, 33),
    (38, 41, 39),
    (44, 48, 45),
    (50, 55, 51),
];

fn export(w: &InteractiveWorld, s: &mut save::State, label: &str) {
    if std::env::var("ARCANUM_M175_EXPORT").as_deref() == Ok("1") {
        assert!(w.conversation().is_none());
        snapshot(w, s);
        s.camera_offset = None;
        pit::write_playtest(s, &format!("M175 - {label}"), None);
    }
}

fn questions(script: i32) -> (i32, &'static [(i32, i32, i32)]) {
    match script {
        1034 => (23, FIRST_ROUND),
        1035 => (6, SECOND_ROUND),
        1036 => (6, THIRD_ROUND),
        _ => unreachable!(),
    }
}

fn win_round(w: &mut InteractiveWorld, r: &mut InventoryReader, script: i32) {
    let (prompt, questions) = questions(script);
    talk(w, r, script, &[2, prompt]);
    let line = w.conversation().unwrap().turn.line;
    let &(_, answer, _) = questions.iter().find(|q| q.0 == line).unwrap();
    eprintln!("D{script}.{line} -> {answer}");
    reply(r, w, answer);
    match script {
        1034 => {
            status(w, 1009, Status::Accepted);
            replies(w, r, &[if answer == 28 { 36 } else { 72 }, 40]);
        }
        1035 => {
            status(w, 1009, Status::Achieved);
            reply(r, w, 23);
        }
        1036 => {
            status(w, 1009, Status::Completed);
            reply(r, w, 17);
        }
        _ => unreachable!(),
    }
    assert!(w.conversation().is_none());
}

fn helpers(w: &InteractiveWorld) -> Vec<crate::sector::objects::OriginalId> {
    w.cache
        .active_actors
        .keys()
        .filter_map(|&key| {
            let (npc, _) = w.cache.npc(key)?;
            (npc.prototype_id == 27412 && npc.placement == "generated").then_some(npc.id)
        })
        .collect()
}

#[test]
#[ignore = "requires installed XRiddlers and the isolated ask away save"]
fn installed_m175_riddlers_prize() {
    let mut s = checkpoint(ASK_AWAY);
    let (mut w, mut r) = restore(&s);
    status(&w, 1009, Status::Mentioned);
    let before = w.character_statistics().base;
    assert!(!w.script_state().global_flag(2730));
    assert!(!w.script_state().has_reputation(1071));
    export(&w, &mut s, "First Riddler");
    win_round(&mut w, &mut r, 1034);
    at(&mut w, SECOND);
    export(&w, &mut s, "Second Riddler");
    win_round(&mut w, &mut r, 1035);
    at(&mut w, THIRD);
    let last = actors(&w, Event::Dialogue, 1036)[0].key();
    let prize = gifts::named(&w, &mut r, &last, 5700);
    export(&w, &mut s, "Third Riddler");
    win_round(&mut w, &mut r, 1036);
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "Won the ancient game");
    s = store.load("auto").unwrap();
    (w, r) = restore(&s);
    export(&w, &mut s, "Riddlers prize");
    talk(&mut w, &mut r, 1036, &[]);
    assert!(w.conversation().is_none());
    assert!(r.present_script_speech(&mut w));
    assert_eq!(w.farewell().unwrap().1, 23);
    status(&w, 1009, Status::Completed);
    assert_eq!(
        w.script_state().quests.status(1009, true),
        Some(Status::Completed)
    );
    assert!(w.script_state().global_flag(2730));
    assert!(w.script_state().has_reputation(1071));
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(w.character_statistics().base[19], before[19]);
    let item = w.inspect_item_owner(r.resources(), &prize).unwrap();
    assert_eq!(item["current"]["kind"], "player");
    assert_eq!(item["prototype"], 15150);
    assert!(helpers(&w).is_empty());
    assert!(w.can_quick_use_script_item(&prize));
    w.set_turn_based(true);
    w.toggle_combat();
    let ap = w.combat_ap().unwrap();
    r.use_backpack_item(&mut w, &prize, false).unwrap();
    assert_eq!(w.combat_ap(), Some(ap - 4));
    assert!(!w.can_quick_use_script_item(&prize));
    assert!(
        w.take_sounds()
            .any(|e| matches!(e, SoundEvent::Effect(8812)))
    );
    let helper = helpers(&w);
    assert_eq!(helper.len(), 1);
    let (npc, position) = w.cache.npc(w.actor_order(helper[0]).unwrap()).unwrap();
    eprintln!("Gem created {} at {position:?}", r.npc_name(npc, true));
    assert!(position.0.abs_diff(THIRD.0) <= 3 && position.1.abs_diff(THIRD.1) <= 3);
    assert!(r.use_backpack_item(&mut w, &prize, false).is_err());
    assert_eq!(w.combat_ap(), Some(ap - 4));
    w.toggle_combat();
    save_at(&w, &mut s, &store, "Used the gem");
    (w, r) = restore(&store.load("auto").unwrap());
    std::fs::remove_dir_all(store.directory()).unwrap();
    assert_eq!(helpers(&w), helper);
    assert!(
        !r.contents(&w, None)
            .unwrap()
            .entries
            .iter()
            .any(|i| i.id == prize)
    );
    assert!(r.use_backpack_item(&mut w, &prize, false).is_err());
    assert_eq!(helpers(&w), helper);
    r.talk_to_actor(&mut w, &helper[0].key()).unwrap();
    assert!(r.present_script_speech(&mut w));
    let (owner, line, _) = w.farewell().unwrap();
    assert_eq!(owner, helper[0].key());
    assert_eq!(line, 1);
}

#[test]
#[ignore = "requires installed XRiddlers and the isolated ask away save"]
fn installed_m175_riddlers_questions() {
    let s = checkpoint(ASK_AWAY);
    let (mut w, mut r) = restore(&s);
    let xp = w.character_statistics().base[18];
    for (number, tile, success, failure_line) in [
        (1034, s.tile, Status::Accepted, 33),
        (1035, SECOND, Status::Achieved, 20),
        (1036, THIRD, Status::Completed, 20),
    ] {
        at(&mut w, tile);
        let actor = actors(&w, Event::Dialogue, number)[0];
        let (prompt, rows) = questions(number);
        for (index, &(question, right, wrong)) in rows.iter().enumerate() {
            // Seed only the random stream, then let the installed SCR pick the line.
            let random = (1u64..=1024)
                .map(|n| serde_json::from_value::<crate::random::Random>(n.into()).unwrap())
                .find(|candidate| {
                    let mut rng = *candidate;
                    rng.below(rows.len() as u64) == index as u64
                })
                .unwrap();
            for answer in [right, wrong] {
                strongbox::alternative(&mut w, |w| {
                    talk(w, &mut r, number, &[2]);
                    script::tests::set_random(&mut w.cache.scripts, random);
                    reply(&mut r, w, prompt);
                    assert_eq!(w.conversation().unwrap().turn.line, question);
                    reply(&mut r, w, answer);
                    if answer == right {
                        status(w, 1009, success);
                    } else {
                        status(w, 1009, Status::Botched);
                        assert_eq!(w.farewell().unwrap().1, failure_line);
                        assert_eq!(
                            w.cache.inventory.combat.opposing_player(actor),
                            number == 1036
                        );
                        assert_eq!(w.character_statistics().base[18], xp);
                        assert!(!w.script_state().has_reputation(1071));
                        assert!(!w.script_state().global_flag(2730));
                    }
                });
            }
        }
        win_round(&mut w, &mut r, number);
    }
}

#[test]
#[ignore = "requires installed XRiddlers and the isolated M168 inn save"]
fn installed_m175_riddlers_death() {
    let mut s = checkpoint(INN);
    let (mut w, mut r) = restore(&s);
    status(&w, 1009, Status::Unknown);
    at(&mut w, SECOND);
    talk(&mut w, &mut r, 1035, &[]);
    assert!(r.present_script_speech(&mut w));
    assert_eq!(w.farewell().unwrap().1, 25);
    status(&w, 1009, Status::Unknown);
    at(&mut w, (70112, 92211));
    talk(&mut w, &mut r, 1034, &[2, 24]);
    status(&w, 1009, Status::Mentioned);
    let first = actors(&w, Event::Dialogue, 1034)[0];
    assert!(actors(&w, Event::Dying, 2176).contains(&first));
    r.script_kill(&mut w, first, Duration::ZERO).unwrap();
    assert!(w.script_state().global_flag(2731));
    status(&w, 1009, Status::Botched);
    at(&mut w, SECOND);
    snapshot(&w, &mut s);
    (w, r) = restore(&s);
    let second = actors(&w, Event::Dialogue, 1035)[0];
    talk(&mut w, &mut r, 1035, &[]);
    assert!(w.cache.inventory.combat.opposing_player(second));
    assert!(r.present_script_speech(&mut w));
    assert_eq!(w.farewell().unwrap().1, 29);
    status(&w, 1009, Status::Botched);
}

#[test]
#[ignore = "requires installed XRiddlers and the isolated ask away save"]
fn installed_m175_riddlers_unearned_gem() {
    let s = checkpoint(ASK_AWAY);
    let (mut w, mut r) = restore(&s);
    at(&mut w, THIRD);
    let last = actors(&w, Event::Dialogue, 1036)[0];
    let gem = gifts::named(&w, &mut r, &last.key(), 5700);
    r.script_kill(&mut w, last, Duration::ZERO).unwrap();
    w.advance_effects(Duration::from_secs(60));
    let corpse = w.corpse_tile(last).unwrap();
    at(&mut w, corpse);
    r.open_corpse(&mut w, last).unwrap();
    r.transfer(&mut w, &gem, &last.key(), "player", None)
        .unwrap();
    assert!(!w.script_state().global_flag(2730));
    r.use_backpack_item(&mut w, &gem, true).unwrap();
    // S2988 casts Quench Life without a resistance check on a non-winner.
    assert!(matches!(
        w.script_state().spell_requests.as_slice(),
        [script::SpellRequest::Cast {
            spell: 59,
            target: None,
            resistible: false,
            ..
        }]
    ));
    let start = w.script_state().game_second;
    for tick in 0..100 {
        let elapsed = Duration::from_millis(61000 + tick * 100);
        r.tick_magick(&mut w, start + tick / 10, elapsed);
        w.advance_effects(elapsed);
        r.tick_combat(&mut w, elapsed);
        if w.player_is_dead() {
            break;
        }
    }
    assert!(w.player_is_dead(), "{}", w.combat_report());
    assert!(helpers(&w).is_empty());
}
