use super::*;
use crate::content::{mobile::population, read_bounded};
use crate::sector::objects::decode_instance;
use crate::{
    content::{character::progression::Investment, quest::Status},
    developer::PlayerCommand,
};
use npc::tests::{actors, reply};
use praetor::{at, offered, replies, skill, status, variable};
use shrouded_hills::{arrive, checkpoint, restore, talk};

mod reunion;

const INN: &str = "000000000000000018f34b1bc5e431010000bb2f00000008";
const STOUT: Tile = (79072, 105592);
const CHAMBERS: Tile = (76152, 48129);
const HERKEMER: Tile = (70160, 92140);
const LAIR: Tile = (75642, 101203);
const READY: &str = "000000000000000018f35685dab9d4420001130600000003";

fn prepared(label: &str) -> save::State {
    named_save(&format!("M169 - {label}"))
}

fn named_save(name: &str) -> save::State {
    let store = save::Store::user().unwrap();
    let slot = store
        .slots()
        .unwrap()
        .into_iter()
        .find(|slot| slot.metadata.as_ref().is_ok_and(|m| m.name == name))
        .unwrap_or_else(|| panic!("Missing isolated checkpoint {name}"));
    store.load(&slot.id).unwrap()
}

fn save_point(w: &InteractiveWorld, s: &mut save::State, name: &str) {
    snapshot(w, s);
    s.camera_offset = None;
    s.discovered
        .extend(w.script_state().marked_areas.iter().copied());
    if std::env::var("ARCANUM_M169_EXPORT").as_deref() != Ok("1") {
        return;
    }
    assert!(w.conversation().is_none());
    let name = format!("M169 - {name}");
    if !save::Store::user()
        .unwrap()
        .slots()
        .unwrap()
        .iter()
        .any(|slot| slot.metadata.as_ref().is_ok_and(|m| m.name == name))
    {
        pit::write_playtest(s, &name, None);
    }
}

fn choose(w: &mut InteractiveWorld, r: &mut InventoryReader, index: usize) {
    assert!(
        r.choose_dialogue_response(w, index),
        "{}",
        w.dialogue_diagnostic()
    );
}

fn apprentice(w: &mut InteractiveWorld, r: &mut InventoryReader, skill: usize) {
    let label = &w.progression_rules().skills[skill];
    let index = w
        .conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .position(|v| v.text == *label)
        .unwrap();
    let cash = w.inventory_counters()[0];
    choose(w, r, index);
    let price = w
        .conversation()
        .unwrap()
        .turn
        .text
        .split(|c: char| !c.is_ascii_digit())
        .find_map(|s| s.parse::<u64>().ok())
        .unwrap();
    assert_eq!(cash, w.inventory_counters()[0]);
    choose(w, r, 0);
    assert_eq!(w.character_statistics().skills[skill].training, 1);
    assert_eq!(cash - price, w.inventory_counters()[0]);
    choose(w, r, 0);
}

fn guard(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let (id, (x, y)) = actors(w, Event::Dialogue, 1934)
        .into_iter()
        .filter_map(|id| Some((id, w.cache.npc(w.active_npc(&id.key()).ok()?)?.1)))
        .min_by_key(|(_, p)| p.0.abs_diff(70183) + p.1.abs_diff(92102))
        .unwrap();
    at(w, (x + 1, y));
    r.talk_to_actor(w, &id.key()).unwrap();
    if offered(w, 2) {
        replies(w, r, &[2, 12])
    } else if offered(w, 3) {
        replies(w, r, &[3, 34])
    } else {
        replies(w, r, &[4, 181, 12])
    }
}

#[test]
#[ignore = "isolated M168 Inn"]
fn installed_m169_rejections() {
    let mut s = checkpoint(INN);
    let (mut w, mut r) = restore(&s);
    at(&mut w, (70183, 92102));
    let gold = w.inventory_counters()[0];
    w.adjust_player_gold(r.resources(), -(gold as i64)).unwrap();
    save_point(&w, &mut s, "Broke");
    guard(&mut w, &mut r);
    for (skill, accept) in [(2, false), (2, true), (3, false)] {
        let before = w.character_statistics();
        let cash = w.inventory_counters()[0];
        let index = w
            .conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .position(|v| v.text == w.progression_rules().skills[skill])
            .unwrap();
        choose(&mut w, &mut r, index);
        assert_eq!(
            w.conversation().unwrap().turn.responses.len(),
            if skill == 3 { 1 } else { 2 }
        );
        choose(&mut w, &mut r, usize::from(!accept && skill != 3));
        if accept {
            choose(&mut w, &mut r, 0)
        }
        assert_eq!(w.inventory_counters()[0], cash);
        assert_eq!(w.character_statistics().base, before.base);
        assert_eq!(w.character_statistics().skills[skill].training, 0);
        reply(&mut r, &mut w, 23);
    }
    w.close_dialogue("cancelled");
    w.adjust_player_gold(r.resources(), gold as i64).unwrap();
    at(&mut w, (70220, 92110));
    for points in [0, 3] {
        skill(&mut w, 14, points);
        talk(&mut w, &mut r, 1727, &[20]);
        assert_ne!(w.conversation().unwrap().turn.line, 193);
        choose(&mut w, &mut r, 0);
        w.close_dialogue("cancelled");
        assert_eq!(w.character_statistics().skills[14].training, 0);
        assert_eq!(w.inventory_counters()[0], gold);
    }
    at(&mut w, STOUT);
    beside(&mut w, 1672);
    for i in [1, 2] {
        skill(&mut w, i, 5)
    }
    talk(&mut w, &mut r, 1672, &[]);
    assert!(!offered(&w, 3) && !offered(&w, 14));
    w.close_dialogue("cancelled");
    at(&mut w, CHAMBERS);
    tick(&mut w, &mut r);
    talk(&mut w, &mut r, 1626, &[2, 17, 22, 27]);
    assert!(!offered(&w, 47) && offered(&w, 48));
    status(&w, 1105, Status::Unknown);
    status(&w, 1114, Status::Unknown);
}

// Mounted magic item effects +1 Dodge and +1 Melee. Project the modifiers
// without changing equipment, rank or the original specialist checkpoint.
fn test_threshold(w: &mut InteractiveWorld, level: i32) {
    for i in [1, 2] {
        skill(w, i, (level / 4) as u32)
    }
    let mut next = w.script_state().clone();
    next.actor_effects.remove("player");
    for _ in 0..level % 4 {
        next.actor_effects
            .entry("player".into())
            .or_default()
            .extend([(258, 0), (260, 0)]);
    }
    w.cache.replace_scripts(next);
    for i in [1, 2] {
        assert_eq!(w.character_statistics().skills[i].level, level)
    }
}

#[test]
#[ignore = "isolated M168 Inn"]
fn installed_m169_modified_skills() {
    let mut s = checkpoint(INN);
    let (mut w, mut r) = restore(&s);
    at(&mut w, (70183, 92102));
    test_threshold(&mut w, 0);
    save_point(&w, &mut s, "Zero skill");
    guard(&mut w, &mut r);
    let gold = w.inventory_counters()[0];
    choose(&mut w, &mut r, 0);
    assert_eq!(w.conversation().unwrap().turn.responses.len(), 1);
    choose(&mut w, &mut r, 0);
    assert_eq!(w.inventory_counters()[0], gold);
    w.close_dialogue("cancelled");
    test_threshold(&mut w, 1);
    save_point(&w, &mut s, "Skill 1");
    guard(&mut w, &mut r);
    apprentice(&mut w, &mut r, 1);
    reply(&mut r, &mut w, 23);
    apprentice(&mut w, &mut r, 2);
    reply(&mut r, &mut w, 32);
    at(&mut w, HERKEMER);
    test_threshold(&mut w, 9);
    stories(&mut w, &mut r);
    assert!(offered(&w, 156) && offered(&w, 157));
    w.close_dialogue("cancelled");
    save_point(&w, &mut s, "Skill 9");
    talk(&mut w, &mut r, 1619, &[6, 157, 215]);
    test_threshold(&mut w, 8);
    assert_eq!(w.character_statistics().skills[2].training, 2);
}

#[test]
#[ignore = "isolated M169 Specialist"]
fn installed_m169_qualifications() {
    let mut s = checkpoint(READY);
    let (mut w, mut r) = restore(&s);
    at(&mut w, STOUT);
    beside(&mut w, 1672);
    save_point(&w, &mut s, "Stout first");
    for level in [17, 18] {
        test_threshold(&mut w, level);
        save_point(&w, &mut s, &format!("Skill {level}"));
        talk(&mut w, &mut r, 1672, &[]);
        let ask = if offered(&w, 3) { 3 } else { 14 };
        reply(&mut r, &mut w, ask);
        assert_eq!(offered(&w, 81), level == 18);
        assert_eq!(offered(&w, 82), level == 17);
        w.close_dialogue("cancelled");
    }
    test_threshold(&mut w, 20);
    talk(&mut w, &mut r, 1672, &[]);
    let ask = if offered(&w, 3) { 3 } else { 14 };
    replies(
        &mut w,
        &mut r,
        &[ask, 81, 94, 102, 107, 114, 119, 131, 136, 142, 148, 156],
    );
    status(&w, 1114, Status::Mentioned);
    save_point(&w, &mut s, "Declined Stout");
    talk(&mut w, &mut r, 1672, &[15, 155, 176]);
    talk(&mut w, &mut r, 1672, &[16, 181]);
    status(&w, 1114, Status::Accepted);
    save_point(&w, &mut s, "Commission");
    at(&mut w, CHAMBERS);
    tick(&mut w, &mut r);
    test_threshold(&mut w, 18);
    talk(&mut w, &mut r, 1626, &[2, 17, 22, 27, 47, 65, 70, 76]);
    assert!(!offered(&w, 82));
    replies(&mut w, &mut r, &[83, 192]);
    status(&w, 1105, Status::Unknown);
    test_threshold(&mut w, 20);
    talk(
        &mut w,
        &mut r,
        1626,
        &[3, 155, 140, 76, 82, 180, 92, 97, 108, 113, 119, 127],
    );
    status(&w, 1105, Status::Mentioned);
    save_point(&w, &mut s, "Declined revenge");
    talk(&mut w, &mut r, 1626, &[3, 155, 143, 135, 130]);
    status(&w, 1105, Status::Accepted);
    talk(&mut w, &mut r, 1626, &[3, 155, 152, 159]);
    status(&w, 1105, Status::Accepted);
}

#[test]
#[ignore = "isolated M169 Gyr Dolours"]
fn installed_m169_refusal() {
    let mut s = checkpoint("000000000000000018f35692e910226d0001130600000007");
    let (mut w, mut r) = restore(&s);
    clear_lair(&mut w, &mut r);
    save_point(&w, &mut s, "Awake");
    let lady = actors(&w, Event::Dialogue, 1680)[0];
    talk(
        &mut w,
        &mut r,
        1680,
        &[
            4, 38, 105, 112, 119, 126, 137, 142, 147, 155, 162, 169, 175, 181, 196, 213, 225,
        ],
    );
    status(&w, 1114, Status::Accepted);
    assert!(!w.script_state().following(&lady.key()));
    assert!(!w.script_state().has_reputation(1074));
    save_point(&w, &mut s, "Rescue declined");
    crash_site::defeat(&mut w, &mut r, lady, 64);
    assert!(w.script_state().global_flag(2290));
    status(&w, 1114, Status::Botched);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, STOUT);
    beside(&mut w, 1672);
    save_point(&w, &mut s, "Lost Lady");
    talk(&mut w, &mut r, 1672, &[]);
    assert!(offered(&w, 17));
    assert!(!offered(&w, 18) && !offered(&w, 19));
    assert_eq!(w.character_statistics().skills[2].training, 2);
}

#[test]
#[ignore = "isolated M169 Awake"]
fn installed_m169_coercion() {
    let mut s = prepared("Awake");
    let (mut w, mut r) = restore(&s);
    let raw = w.character_statistics().base[19];
    let lady = talk(
        &mut w,
        &mut r,
        1680,
        &[
            4, 38, 105, 112, 119, 126, 137, 142, 147, 155, 162, 169, 175, 181, 196, 215, 455,
        ],
    );
    status(&w, 1114, Status::Accepted);
    assert_eq!(w.character_statistics().base[19], raw - 300);
    assert!(w.script_state().following(&lady));
    save_point(&w, &mut s, "Coerced");
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, STOUT);
    beside(&mut w, 1672);
    talk(&mut w, &mut r, 1672, &[18, 192, 241, 245]);
    assert_eq!(w.character_statistics().skills[2].training, 3);
    status(&w, 1114, Status::Completed);
    status(&w, 1115, Status::Unknown);
    assert!(!w.script_state().following(&lady));
    save_point(&w, &mut s, "Stout lives");
}

#[test]
#[ignore = "installed UAP and isolated M168 Inn"]
fn installed_m169_dernholm() {
    let mut s = checkpoint(INN);
    let (mut w, mut r) = restore(&s);
    for i in [0, 3, 4, 5, 6, 7] {
        skill(&mut w, i, 3)
    }
    for i in [5, 7] {
        w.cache.inventory.character.set_base_stat(i, 18).unwrap();
    }
    at(&mut w, (70183, 92102));
    guard(&mut w, &mut r);
    apprentice(&mut w, &mut r, 3);
    reply(&mut r, &mut w, 32);
    at(&mut w, (79056, 105592));
    beside(&mut w, 1933);
    save_point(&w, &mut s, "Bow guard");
    talk(&mut w, &mut r, 1933, &[]);
    let greet = if offered(&w, 2) { 2 } else { 4 };
    replies(&mut w, &mut r, &[greet, 12]);
    apprentice(&mut w, &mut r, 0);
    reply(&mut r, &mut w, 18);
    apprentice(&mut w, &mut r, 6);
    reply(&mut r, &mut w, 21);
    beside(&mut w, 1936);
    save_point(&w, &mut s, "Bow captain");
    for (normal, low, i) in [(2, 3, 0), (6, 7, 6)] {
        let cash = w.inventory_counters()[0];
        talk(&mut w, &mut r, 1936, &[]);
        let cheap = offered(&w, normal);
        let line = if cheap { normal } else { low };
        let accept = if i == 0 { 26 } else { 46 } + if cheap { 0 } else { 30 };
        replies(&mut w, &mut r, &[line, accept, accept + 6]);
        assert_eq!(
            cash - w.inventory_counters()[0],
            if cheap { 500 } else { 600 }
        );
        assert_eq!(w.character_statistics().skills[i].training, 2);
    }
    at(&mut w, (79121, 105586));
    beside(&mut w, 1907);
    save_point(&w, &mut s, "Lianna");
    talk(&mut w, &mut r, 1907, &[]);
    if offered(&w, 2) {
        reply(&mut r, &mut w, 2)
    } else {
        replies(&mut w, &mut r, &[3, 16, 28])
    }
    replies(&mut w, &mut r, &[38, 50, 60, 64, 133, 147, 153]);
    assert_eq!(w.character_statistics().skills[3].training, 2);
    at(&mut w, (79104, 105625));
    beside(&mut w, 1650);
    w.cache
        .scripts
        .order(
            "2:a09dcd637a15d4118f1d00e02920220c",
            crate::content::script::party::Order::Wait,
            false,
        )
        .unwrap();
    save_point(&w, &mut s, "Vollinger");
    let id = talk(&mut w, &mut r, 1650, &[]);
    if offered(&w, 2) {
        reply(&mut r, &mut w, 2)
    } else {
        replies(&mut w, &mut r, &[3, 24, 37])
    }
    for (line, i) in [(52, 4), (62, 5), (62, 7)] {
        reply(&mut r, &mut w, line);
        apprentice(&mut w, &mut r, i);
    }
    replies(&mut w, &mut r, &[57, 67, 81, 89, 104, 111, 130, 134]);
    assert!(w.script_state().following(&id));
    talk(&mut w, &mut r, 1650, &[]);
    assert!(!offered(&w, 52));
    replies(&mut w, &mut r, &[146, 265, 276]);
    talk(&mut w, &mut r, 1650, &[]);
    assert!(!offered(&w, 52));
    replies(&mut w, &mut r, &[150, 273]);
    talk(&mut w, &mut r, 1650, &[146, 269, 279]);
    talk(&mut w, &mut r, 1650, &[]);
    assert!(!offered(&w, 52));
}

#[test]
#[ignore = "isolated M169 Bow captain"]
fn installed_m169_captain_prices() {
    let (mut w, mut r) = restore(&prepared("Bow captain"));
    let id = actors(&w, Event::Dialogue, 1936)[0].key();
    for (reaction, intelligence, gold, ask, buy, leave) in [
        (40, 4, 599, 14, 58, 59),
        (40, 5, 600, 3, 56, 62),
        (41, 5, 499, 2, 26, 27),
        (41, 4, 500, 13, 28, 33),
    ] {
        strongbox::alternative(&mut w, |w| {
            w.cache
                .inventory
                .character
                .set_base_stat(4, intelligence)
                .unwrap();
            strongbox::cash(w, &mut r, gold);
            strongbox::set_reaction(w, &mut r, &id, reaction);
            talk(w, &mut r, 1936, &[ask]);
            assert_eq!(w.character_statistics().skills[0].training, 1);
            if gold == 599 {
                assert!(!offered(w, buy));
            } else if gold == 499 {
                // Only the expensive branch guards its response with $$.
                strongbox::rejected(w, &mut r, buy);
            } else {
                reply(&mut r, w, buy);
            }
            reply(&mut r, w, leave);
            let paid = gold % 100 == 0;
            assert_eq!(
                w.inventory_counters()[0],
                if paid { 0 } else { gold as u64 }
            );
            assert_eq!(
                w.character_statistics().skills[0].training,
                if paid { 2 } else { 1 }
            );
            talk(w, &mut r, 1936, &[]);
            assert_eq!(offered(w, ask), !paid);
        });
    }
}

#[test]
#[ignore = "installed UAP and isolated M168 Inn"]
fn installed_m169_pub_alignment() {
    let mut s = checkpoint(INN);
    let (mut w, _) = restore(&s);
    // As in the smith's NA control, background 61 would keep both
    // effective values below zero even with a neutral base alignment.
    w.cache.inventory.character.background = 0;
    snapshot(&w, &mut s);
    let (mut w, mut r) = restore(&s);
    at(&mut w, (70223, 92082));
    beside(&mut w, 2017);
    skill(&mut w, 5, 2);
    for alignment in [0, -1] {
        w.cache.inventory.character.base[19] = alignment;
        assert_eq!(w.character_statistics().alignment, alignment);
        // Ask repeatedly for news until the dice topic appears.
        for _ in 0..32 {
            talk(&mut w, &mut r, 2017, &[]);
            if offered(&w, 242) {
                reply(&mut r, &mut w, 242);
            }
            if w.conversation().is_some_and(|c| c.turn.line == 245) {
                break;
            }
            w.close_dialogue("cancelled");
        }
        assert!(w.conversation().is_some(), "{}", w.dialogue_diagnostic());
        assert_eq!(offered(&w, 252), alignment < 0);
        if alignment < 0 {
            reply(&mut r, &mut w, 252);
            apprentice(&mut w, &mut r, 5);
        }
        w.close_dialogue("cancelled");
    }
}

#[test]
#[ignore = "installed UAP and isolated M168 Inn"]
fn installed_m169_shared_lists() {
    let (mut w, mut r) = restore(&checkpoint(INN));
    for i in [4, 9, 10, 11, 12] {
        skill(&mut w, i, 2);
    }
    // Independent placements and introductions that lead to the same
    // generated service. Verify the whole list and buy one lesson each.
    for (tile, dlg, lines, skills, buy) in [
        ((70215, 92084), 1726, &[75, 81][..], &[9_usize, 11][..], 11),
        ((70243, 92083), 1812, &[3, 9, 15, 26, 31, 36], &[10, 4], 10),
        ((70152, 92097), 1817, &[3, 9, 15, 20, 26, 31], &[9], 9),
        ((79060, 105592), 2852, &[14, 25], &[0, 6, 4], 4),
        (
            (79097, 105588),
            1824,
            &[3, 9, 15, 20, 26, 36],
            &[12, 14, 15],
            12,
        ),
        (
            (79137, 105588),
            2111,
            &[3, 28, 34, 39, 45, 49, 55, 60, 66],
            &[9],
            9,
        ),
    ] {
        at(&mut w, tile);
        beside(&mut w, dlg);
        strongbox::alternative(&mut w, |w| {
            talk(w, &mut r, dlg, &[]);
            match dlg {
                1726 => {
                    reply(&mut r, w, 2);
                    w.close_dialogue("cancelled");
                    talk(w, &mut r, 1726, &[5]);
                }
                2852 => {
                    let greeting = if offered(w, 2) { 2 } else { 4 };
                    reply(&mut r, w, greeting);
                }
                2111 if !offered(w, 3) => {
                    let greeting = (7..=14).find(|&n| offered(w, n)).unwrap();
                    reply(&mut r, w, greeting);
                }
                _ => {}
            }
            let line = lines
                .iter()
                .copied()
                .find(|&n| offered(w, n))
                .unwrap_or_else(|| panic!("D{dlg}: {}", w.dialogue_diagnostic()));
            reply(&mut r, w, line);
            let menu = &w.conversation().unwrap().turn.responses;
            assert_eq!(menu.len(), skills.len() + 1);
            for (&skill, choice) in skills.iter().zip(menu) {
                assert_eq!(choice.text, w.progression_rules().skills[skill]);
            }
            apprentice(w, &mut r, buy);
            w.close_dialogue("completed");
        });
    }
}

#[test]
#[ignore = "installed UAP and isolated M168 Inn"]
fn installed_m169_black_root() {
    let mut s = checkpoint(INN);
    let (mut w, mut r) = restore(&s);
    for i in [4, 5] {
        w.cache.inventory.character.set_base_stat(i, 18).unwrap();
    }
    for i in [1, 2, 7, 12, 13, 14, 15] {
        skill(&mut w, i, 3)
    }
    at(&mut w, (70220, 92110));
    save_point(&w, &mut s, "Garret");
    talk(&mut w, &mut r, 1727, &[]);
    if offered(&w, 4) {
        replies(&mut w, &mut r, &[4, 24, 28])
    } else {
        replies(&mut w, &mut r, &[2, 24, 28])
    }
    for i in [12, 14, 15] {
        if i != 12 {
            reply(&mut r, &mut w, 40)
        }
        apprentice(&mut w, &mut r, i);
    }
    reply(&mut r, &mut w, 44);
    let gold = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1727, &[20, 194, 208, 211]);
    talk(&mut w, &mut r, 1727, &[18, 217, 231, 234]);
    assert_eq!(gold - 1000, w.inventory_counters()[0]);
    for i in [12, 14] {
        assert_eq!(w.character_statistics().skills[i].training, 2)
    }
    status(&w, 1083, Status::Unknown);
    save_point(&w, &mut s, "Smith trained");
    at(&mut w, (70218, 92128));
    beside(&mut w, 1814);
    save_point(&w, &mut s, "Inventor");
    talk(&mut w, &mut r, 1814, &[]);
    let line = [3, 16, 22, 30, 48]
        .into_iter()
        .find(|n| offered(&w, *n))
        .unwrap();
    reply(&mut r, &mut w, line);
    apprentice(&mut w, &mut r, 13);
    w.close_dialogue("completed");
    at(&mut w, (70183, 92102));
    guard(&mut w, &mut r);
    for i in [1, 2, 7] {
        if i != 1 {
            reply(&mut r, &mut w, 23)
        }
        apprentice(&mut w, &mut r, i);
    }
    reply(&mut r, &mut w, 32);
    at(&mut w, HERKEMER);
    save_point(&w, &mut s, "War stories");
    stories(&mut w, &mut r);
    for n in 156..=159 {
        assert!(offered(&w, n))
    }
    w.close_dialogue("cancelled");
    let gold = w.inventory_counters()[0];
    w.adjust_player_gold(r.resources(), 499 - gold as i64)
        .unwrap();
    save_point(&w, &mut s, "Short of gold");
    talk(&mut w, &mut r, 1619, &[6]);
    assert!(offered(&w, 164) && !offered(&w, 156));
    replies(&mut w, &mut r, &[164, 180]);
    w.adjust_player_gold(r.resources(), gold as i64 - 499)
        .unwrap();
    skill(&mut w, 9, 3);
    for (n, end, i) in [(182, 206, 1), (183, 215, 2), (184, 237, 7), (185, 246, 13)] {
        talk(&mut w, &mut r, 1619, &[6, 165, n, end]);
        assert_eq!(w.character_statistics().skills[i].training, 2);
    }
    assert_eq!(gold - 1200, w.inventory_counters()[0]);
    save_point(&w, &mut s, "Four experts");
    at(&mut w, gifts::BESIDE_TRUNK);
    let key = praetor::container_key(&w, gifts::TRUNK);
    let before = w.npc_reaction("2:3bd0aa342f784244831ed0b5a31b7bd3");
    for _ in 0..4 {
        gifts::make_space(&mut w, &mut r)
    }
    praetor::pick_lock(&mut w, &mut r, key);
    status(&w, 1083, Status::Unknown);
    strongbox::take_box(&mut w, &mut r);
    // As with the M168 early key theft, S2109 only advances an assignment.
    status(&w, 1083, Status::Unknown);
    let after = w.npc_reaction("2:3bd0aa342f784244831ed0b5a31b7bd3");
    assert_eq!((before, after), (Some(32), Some(32)));
    at(&mut w, (70215, 92086));
    talk(&mut w, &mut r, 1726, &[2, 55, 61, 87, 92, 104, 109]);
    status(&w, 1083, Status::Accepted);
    talk(&mut w, &mut r, 1726, &[11, 145, 156, 133]);
    status(&w, 1083, Status::Completed);
}

fn beside(w: &mut InteractiveWorld, number: i32) {
    let id = actors(w, Event::Dialogue, number)[0];
    let (x, y) = w.cache.npc(w.active_npc(&id.key()).unwrap()).unwrap().1;
    for tile in [
        (x + 1, y),
        (x - 1, y),
        (x, y + 1),
        (x, y - 1),
        (x + 1, y + 1),
        (x - 1, y - 1),
    ] {
        if w.debug_collision(tile).is_some_and(|c| c.standable) {
            at(w, tile);
            return;
        }
    }
    at(w, (x + 1, y));
}

fn stories(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    talk(w, r, 1619, &[]);
    if offered(w, 3) {
        reply(r, w, 3)
    } else {
        replies(w, r, &[2, 13])
    }
    replies(
        w,
        r,
        &[20, 35, 70, 75, 82, 89, 98, 105, 111, 119, 125, 132, 50],
    );
}

#[test]
#[ignore = "isolated M168 Inn"]
fn installed_m169_services() {
    let mut s = checkpoint(INN);
    let (mut w, mut r) = restore(&s);
    for i in [4, 5, 7] {
        w.cache.inventory.character.set_base_stat(i, 18).unwrap();
    }
    for i in [3, 5, 8, 9, 10, 11, 12] {
        skill(&mut w, i, 3)
    }
    at(&mut w, (70236, 92105));
    beside(&mut w, 1993);
    save_point(&w, &mut s, "Tailor");
    talk(&mut w, &mut r, 1993, &[]);
    let n = [3, 9, 15, 20, 26, 31, 36]
        .into_iter()
        .find(|&n| offered(&w, n))
        .unwrap();
    reply(&mut r, &mut w, n);
    apprentice(&mut w, &mut r, 9);
    reply(&mut r, &mut w, 26);
    apprentice(&mut w, &mut r, 11);
    reply(&mut r, &mut w, 29);
    at(&mut w, (70217, 92140));
    beside(&mut w, 1012);
    talk(&mut w, &mut r, 1012, &[2, 7, 18]);
    apprentice(&mut w, &mut r, 10);
    w.close_dialogue("completed");
    at(&mut w, (70181, 92089));
    beside(&mut w, 1815);
    save_point(&w, &mut s, "Herbalist");
    talk(&mut w, &mut r, 1815, &[]);
    let line = w
        .conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .find(|v| v.effect.starts_with("et10"))
        .unwrap()
        .id
        .unwrap();
    let cash = w.inventory_counters()[0];
    replies(&mut w, &mut r, &[line, 59, 65]);
    assert_eq!(cash - w.inventory_counters()[0], 500);
    assert_eq!(w.character_statistics().skills[10].training, 2);
    w.close_dialogue("completed");
    at(&mut w, (70154, 92119));
    beside(&mut w, 1994);
    talk(&mut w, &mut r, 1994, &[]);
    let n = [3, 12, 22, 29, 40, 47, 54]
        .into_iter()
        .find(|&n| offered(&w, n))
        .unwrap_or_else(|| panic!("{}", w.dialogue_diagnostic()));
    reply(&mut r, &mut w, n);
    apprentice(&mut w, &mut r, 12);
    w.close_dialogue("completed");
    talk(&mut w, &mut r, 1994, &[]);
    let n = w
        .conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .find(|v| v.effect.starts_with("et12"))
        .unwrap()
        .id
        .unwrap();
    replies(&mut w, &mut r, &[n, 64]);
    assert_eq!(w.character_statistics().skills[12].training, 2);
    w.close_dialogue("completed");
    at(&mut w, (70132, 92111));
    // S1952 picks a topic after .242. Only the game-of-wits topic (.245)
    // has T: on this greeting. Ask again when a patron gives news instead.
    let patrons = actors(&w, Event::Dialogue, 1952);
    for id in patrons.into_iter().cycle().take(32) {
        let Some(key) = w.actor_order(id) else {
            continue;
        };
        let (x, y) = w.cache.npc(key).unwrap().1;
        at(&mut w, (x + 1, y));
        r.talk_to_actor(&mut w, &id.key()).unwrap();
        if offered(&w, 242) {
            reply(&mut r, &mut w, 242)
        }
        if offered(&w, 253) {
            break;
        }
        w.close_dialogue("cancelled");
    }
    assert!(w.conversation().is_some(), "{}", w.dialogue_diagnostic());
    reply(&mut r, &mut w, 253);
    apprentice(&mut w, &mut r, 8);
    w.close_dialogue("completed");
    beside(&mut w, 1961);
    save_point(&w, &mut s, "Bartender");
    let cash = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1961, &[]);
    let offer = if offered(&w, 6) { 6 } else { 17 };
    replies(&mut w, &mut r, &[offer, 95, 101]);
    w.close_dialogue("completed");
    talk(&mut w, &mut r, 1961, &[]);
    let offer = if offered(&w, 7) { 7 } else { 18 };
    replies(&mut w, &mut r, &[offer, 105, 111]);
    for i in [8, 9] {
        assert_eq!(w.character_statistics().skills[i].training, 2)
    }
    assert_eq!(cash - w.inventory_counters()[0], 1000);
    save_point(&w, &mut s, "Social experts");
}

#[test]
#[ignore = "isolated M169 Specialist"]
fn installed_m169_premature_deaths() {
    let mut s = checkpoint(READY);
    let (mut w, mut r) = restore(&s);
    at(&mut w, STOUT);
    beside(&mut w, 1672);
    let stout = actors(&w, Event::Dialogue, 1672)[0];
    talk(&mut w, &mut r, 1672, &[3, 81, 97]);
    // This Expert lacks the master's fumble protection. Spend the starting
    // Fate points on the first two attacks and allow for Stout's dodges.
    for i in 0..400 {
        if i < 2 {
            w.set_fate(crate::content::fate::Fate::CriticalHit, true)
                .unwrap();
        }
        let hit = r.equipped_weapon_impact(&mut w, stout);
        if hit["target_hp"] == 0 {
            break;
        }
        assert!(i < 399, "{hit}");
    }
    r.tick_combat(&mut w, Duration::from_secs(10));
    assert!(w.script_state().global_flag(2291));
    status(&w, 1114, Status::Unknown);
    assert!(
        crash_site::items(&mut w, &mut r, &stout.key(), 1)
            .iter()
            .any(|i| i.0 == 5660)
    );
    at(&mut w, CHAMBERS);
    tick(&mut w, &mut r);
    beside(&mut w, 1626);
    save_point(&w, &mut s, "Early kill");
    talk(
        &mut w,
        &mut r,
        1626,
        &[
            2, 17, 22, 27, 47, 65, 70, 76, 82, 180, 92, 99, 337, 340, 344,
        ],
    );
    status(&w, 1105, Status::Mentioned);
    status(&w, 1116, Status::Completed);
    assert_eq!(w.character_statistics().skills[1].training, 3);
    assert_eq!(w.character_statistics().skills[2].training, 2);
    w.close_dialogue("completed");
    save_point(&w, &mut s, "No proof");
}

#[test]
#[ignore = "isolated M169 Chambers"]
fn installed_m169_persuasion() {
    let mut s = prepared("Visit Chambers");
    let (mut w, mut r) = restore(&s);
    let chambers = actors(&w, Event::Dialogue, 1626)[0];
    crash_site::defeat(&mut w, &mut r, chambers, 12);
    assert!(
        w.script_state().global_flag(2286),
        "{}",
        w.combat_report()["history"]
    );
    at(&mut w, STOUT);
    beside(&mut w, 1672);
    skill(&mut w, 11, 3);
    for ch in [11, 12] {
        w.cache.inventory.character.set_base_stat(7, ch).unwrap();
        assert_eq!(w.character_statistics().skills[11].level, ch);
        save_point(&w, &mut s, &format!("Persuasion {ch}"));
        if ch == 11 {
            talk(
                &mut w,
                &mut r,
                1672,
                &[3, 81, 94, 102, 107, 114, 119, 131, 136, 142, 148, 153],
            );
        } else {
            talk(&mut w, &mut r, 1672, &[15, 153]);
        }
        assert_eq!(offered(&w, 210), ch == 12);
        assert_eq!(offered(&w, 211), ch == 11);
        if ch == 11 {
            w.close_dialogue("cancelled")
        } else {
            replies(&mut w, &mut r, &[210, 223, 228, 176])
        }
    }
    status(&w, 1114, Status::Accepted);
    save_point(&w, &mut s, "Deception");
    let (mut w, mut r) = rescue(&mut w, &mut s);
    let lady = talk(
        &mut w,
        &mut r,
        1680,
        &[
            4, 39, 105, 112, 121, 126, 137, 143, 147, 155, 162, 169, 175, 182, 188, 194, 202, 227,
        ],
    );
    assert!(w.script_state().following(&lady));
    status(&w, 1114, Status::Achieved);
    save_point(&w, &mut s, "False promise");
}

fn specialist() -> (save::State, InteractiveWorld, InventoryReader) {
    let mut s = checkpoint(INN);
    s.discovered.extend([10, 13]);
    let (mut w, mut r) = restore(&s);
    for q in [1105, 1114, 1115, 1116] {
        status(&w, q, Status::Unknown)
    }
    for _ in 0..3 {
        gifts::make_space(&mut w, &mut r)
    }
    at(&mut w, (70183, 92102));
    save_point(&w, &mut s, "Start");
    // Prepare all remaining investment points before either purchase.
    w.player_command(r.resources(), PlayerCommand::AddPoints(4))
        .unwrap();
    save_point(&w, &mut s, "Journey");
    guard(&mut w, &mut r);
    apprentice(&mut w, &mut r, 2);
    reply(&mut r, &mut w, 23);
    apprentice(&mut w, &mut r, 1);
    reply(&mut r, &mut w, 32);
    at(&mut w, HERKEMER);
    assert_eq!(w.character_statistics().base[21], 6);
    stories(&mut w, &mut r);
    assert!(!offered(&w, 156) && !offered(&w, 157));
    reply(&mut r, &mut w, 177);
    for i in [1, 2] {
        w.invest(Investment::Skill(i), false).unwrap();
    }
    assert_eq!(w.character_statistics().base[21], 4);
    save_point(&w, &mut s, "Expert route");
    let gold = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1619, &[6, 157, 215]);
    talk(&mut w, &mut r, 1619, &[6]);
    assert!(offered(&w, 156) && !offered(&w, 157));
    replies(&mut w, &mut r, &[156, 206]);
    assert_eq!(gold - 1000, w.inventory_counters()[0]);
    for i in [1, 2, 1, 2] {
        w.invest(Investment::Skill(i), false).unwrap();
    }
    assert_eq!(w.character_statistics().base[21], 0);
    for i in [1, 2] {
        let rank = w.character_statistics().skills[i];
        assert_eq!((rank.training, rank.level), (2, 20));
    }
    save_point(&w, &mut s, "Specialist");
    (s, w, r)
}

fn commission(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    talk(
        w,
        r,
        1672,
        &[3, 81, 94, 102, 107, 114, 119, 131, 136, 142, 148, 155, 176],
    );
    status(w, 1114, Status::Accepted);
    assert!(w.script_state().marked_areas.contains(&41));
}

fn revenge(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    talk(
        w,
        r,
        1626,
        &[
            2, 17, 22, 27, 47, 65, 70, 76, 82, 180, 92, 97, 108, 113, 119, 125, 135, 130,
        ],
    );
    status(w, 1105, Status::Accepted);
}

fn tick(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    for second in 0..=10 {
        r.tick_heartbeats(w, Duration::from_secs(second), (1920, 1080));
    }
}

#[test]
#[ignore = "installed UAP and isolated M168 Inn"]
fn installed_m169_mastery() {
    let (mut s, mut w, _) = specialist();
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, CHAMBERS);
    tick(&mut w, &mut r);
    beside(&mut w, 1626);
    save_point(&w, &mut s, "Visit Chambers");
    revenge(&mut w, &mut r);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, STOUT);
    beside(&mut w, 1672);
    save_point(&w, &mut s, "Stout");
    commission(&mut w, &mut r);
    save_point(&w, &mut s, "Lair marked");
    let (mut w, mut r) = rescue(&mut w, &mut s);
    let lady = actors(&w, Event::Dialogue, 1680)[0];
    talk(
        &mut w,
        &mut r,
        1680,
        &[
            4, 38, 105, 112, 119, 126, 137, 142, 147, 155, 162, 169, 175, 181, 194, 202, 227,
        ],
    );
    assert!(w.script_state().following(&lady.key()));
    assert!(w.script_state().has_reputation(1074));
    assert_eq!(w.character_statistics().skills[11].level, 5);
    status(&w, 1114, Status::Achieved);
    save_point(&w, &mut s, "Escort");
    deliver(&mut w, &mut s);
}

fn rescue(w: &mut InteractiveWorld, s: &mut save::State) -> (InteractiveWorld, InventoryReader) {
    let (mut w, mut r) = arrive(w, s, 5000, LAIR);
    tick(&mut w, &mut r);
    let foes = actors(&w, Event::Dying, 2713);
    assert_eq!(foes.len(), 11, "{}", w.heartbeat_report());
    let lady = actors(&w, Event::Dialogue, 1680)[0];
    assert!(
        w.active_npc(&lady.key()).is_ok(),
        "{}",
        w.heartbeat_report()
    );
    let revenge = w.script_state().quests.status(1105, false) == Some(Status::Accepted);
    let lie = w.script_state().global_flag(2286);
    if !lie {
        save_point(&w, s, if revenge { "Gyr Dolours" } else { "Lair first" });
    }
    clear_lair(&mut w, &mut r);
    save_point(
        &w,
        s,
        if lie {
            "Lie to Lady"
        } else if revenge {
            "Awake"
        } else {
            "No promise"
        },
    );
    (w, r)
}

fn clear_lair(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let lady = actors(w, Event::Dialogue, 1680)[0].key();
    let (resident, _) = w.cache.npc(w.active_npc(&lady).unwrap()).unwrap();
    let flags = population::Effective::new(&resident.instance(), resident.prototype.as_deref())
        .flags
        .value()
        .unwrap();
    let protected =
        |w: &InteractiveWorld| w.script_state().actor_object_flags(&lady, flags) & 0x0040_0000 != 0;
    assert!(protected(w));
    for (n, id) in actors(w, Event::Dying, 2713).into_iter().enumerate() {
        crash_site::defeat(w, r, id, n as u64 + 12);
        // The viewer processes pending calls before the next heartbeat.
        // Delaying the sixth death's dialogue call until after the fallback
        // heartbeat would toggle the original protection twice.
        while r.present_script_speech(w) {}
        assert_eq!(variable(w, 1074), n as i32 + 1);
        if n == 5 {
            assert!(!protected(w), "{}", w.heartbeat_report());
        }
    }
    assert_eq!(variable(w, 1074), 11, "{}", w.combat_report());
    w.advance_effects(Duration::from_secs(60));
    r.tick_heartbeats(w, Duration::from_secs(61), (1920, 1080));
    assert!(!protected(w), "{}", w.heartbeat_report());
    beside(w, 1680);
}

#[test]
#[ignore = "isolated M169 Commission"]
fn installed_m169_cure_first() {
    let mut s = checkpoint("000000000000000018f35760a73e9fab00011e9e00000003");
    let (mut w, _) = restore(&s);
    status(&w, 1105, Status::Unknown);
    let (mut w, mut r) = rescue(&mut w, &mut s);
    talk(
        &mut w,
        &mut r,
        1680,
        &[
            4, 38, 105, 112, 119, 126, 137, 142, 147, 155, 162, 169, 175, 182, 188, 194, 202, 227,
        ],
    );
    status(&w, 1114, Status::Achieved);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, STOUT);
    beside(&mut w, 1672);
    save_point(&w, &mut s, "Wedding");
    let stout = talk(&mut w, &mut r, 1672, &[19, 191, 197, 201]);
    status(&w, 1114, Status::Completed);
    status(&w, 1115, Status::Mentioned);
    assert!(!w.script_state().global_flag(2291));
    assert_eq!(w.character_statistics().skills[2].training, 3);
    save_point(&w, &mut s, "Pact broken");
    r.tick_script_calls(
        &mut w,
        crate::content::travel::Clock::from_save(s.clock).game_second(Duration::from_secs(10)),
    );
    r.present_script_speech(&mut w);
    if w.conversation().is_some() {
        replies(&mut w, &mut r, &[356, 366])
    }
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, CHAMBERS);
    tick(&mut w, &mut r);
    beside(&mut w, 1626);
    save_point(&w, &mut s, "Bring the cure");
    talk(&mut w, &mut r, 1626, &[4, 201, 213, 401, 354, 253]);
    status(&w, 1105, Status::Unknown);
    status(&w, 1115, Status::Completed);
    status(&w, 1116, Status::Accepted);
    assert_eq!(w.character_statistics().skills[1].training, 2);
    save_point(&w, &mut s, "Other demand");
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, STOUT);
    beside(&mut w, 1672);
    let eyes = crash_site::items(&mut w, &mut r, &stout, 1)
        .into_iter()
        .find(|i| i.0 == 5660)
        .unwrap()
        .1;
    let report = w.inspect_item_owner(r.resources(), &eyes).unwrap();
    gifts::make_space_for(&mut w, &mut r, &report);
    talk(&mut w, &mut r, 1672, &[13, 253]);
    crash_site::defeat(&mut w, &mut r, inventory::parse_id(&stout).unwrap(), 60);
    status(&w, 1116, Status::Achieved);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, CHAMBERS);
    beside(&mut w, 1626);
    save_point(&w, &mut s, "Second demand");
    talk(&mut w, &mut r, 1626, &[315, 263, 272, 221]);
    status(&w, 1116, Status::Completed);
    status(&w, 1105, Status::Unknown);
    assert_eq!(w.character_statistics().skills[1].training, 3);
    save_point(&w, &mut s, "Other masters");
}

fn deliver(w: &mut InteractiveWorld, s: &mut save::State) {
    let (mut w, mut r) = arrive(w, s, 5000, STOUT);
    beside(&mut w, 1672);
    let lady = actors(&w, Event::Dialogue, 1680)[0];
    save_point(&w, s, "Return to Stout");
    let base = w.character_statistics().base;
    let stout = talk(&mut w, &mut r, 1672, &[19, 191, 197, 203]);
    let after = w.character_statistics().base;
    assert_eq!((after[18] - base[18], after[19] - base[19]), (8500, -50));
    assert!(w.script_state().has_reputation(1014));
    status(&w, 1114, Status::Completed);
    assert_eq!(w.character_statistics().skills[2].training, 3);
    assert!(!w.script_state().following(&lady.key()));
    assert!(!w.script_state().has_reputation(1074));
    save_point(&w, s, "Duel");
    assert_eq!(stout, actors(&w, Event::Dialogue, 1672)[0].key());
    resolve(w, r, s);
}

fn resolve(mut w: InteractiveWorld, mut r: InventoryReader, s: &mut save::State) {
    let stout = actors(&w, Event::Dialogue, 1672)[0];
    let eyes = crash_site::items(&mut w, &mut r, &stout.key(), 1)
        .into_iter()
        .find(|i| i.0 == 5660)
        .unwrap()
        .1;
    let report = w.inspect_item_owner(r.resources(), &eyes).unwrap();
    gifts::make_space_for(&mut w, &mut r, &report);
    save_point(&w, s, "Fight");
    crash_site::defeat(&mut w, &mut r, stout, 65);
    w.advance_effects(Duration::from_secs(125));
    assert!(
        w.script_state().global_flag(2291),
        "{}",
        w.combat_report()["history"]
    );
    status(&w, 1105, Status::Achieved);
    assert_eq!(
        w.inspect_item_owner(r.resources(), &eyes).unwrap()["current"]["kind"],
        "player"
    );
    beside(&mut w, 1680);
    talk(&mut w, &mut r, 1680, &[374, 382, 387]);
    status(&w, 1115, Status::Accepted);
    // Leave immediately. Moving twenty tiles first used to run the
    // departure locally, hiding the missed heartbeat during travel.
    reunion::pending(&w);
    let (mut w, mut r) = arrive(&mut w, s, 5000, CHAMBERS);
    beside(&mut w, 1626);
    save_point(&w, s, "Claim Dodge");
    let chamber = actors(&w, Event::Dialogue, 1626)[0];
    let blind = r.follower_statistics(&w, &chamber.key()).unwrap();
    assert_eq!((blind.attributes[1], blind.attributes[5]), (1, 1));
    let base = w.character_statistics().base;
    talk(&mut w, &mut r, 1626, &[5, 163, 168]);
    status(&w, 1105, Status::Completed);
    assert_eq!(w.character_statistics().skills[1].training, 3);
    assert!(w.script_state().has_reputation(1013));
    let trained = w.character_statistics().base;
    assert_eq!(
        (trained[18] - base[18], trained[19] - base[19]),
        (8500, -100)
    );
    replies(&mut w, &mut r, &[173, 199, 204, 207, 212, 221]);
    status(&w, 1115, Status::Completed);
    let after = w.character_statistics().base;
    assert_eq!(
        (
            after[18] - trained[18],
            after[19] - trained[19],
            after[20] - trained[20]
        ),
        (6400, 200, 1)
    );
    assert!(w.script_state().global_flag(2292));
    assert!(w.script_state().actor_effects.is_empty());
    save_point(&w, s, "Both masters");
    let cured = r.follower_statistics(&w, &chamber.key()).unwrap();
    assert_eq!((cured.attributes[1], cured.attributes[5]), (17, 14));
    reunion::pending(&w);
    let (mut w, mut r) = arrive(&mut w, s, 5000, reunion::HOME);
    reunion::direct_arrival(&mut w, &mut r);
    assert_eq!(actors(&w, Event::Dialogue, 1626), vec![chamber]);
    assert_eq!(actors(&w, Event::Dialogue, 1680).len(), 1);
    save_point(&w, s, "Roseborough");
}

#[test]
#[ignore = "isolated M169 Return to Stout"]
fn installed_m169_full_potion() {
    let mut s = prepared("Return to Stout");
    let (mut w, mut r) = restore(&s);
    let stout = actors(&w, Event::Dialogue, 1672)[0].key();
    let potion = gifts::named(&w, &mut r, &stout, 3603);
    let before = w.inspect_item_owner(r.resources(), &potion).unwrap();
    assert_eq!(before["current"]["id"], stout);
    fill_pack(&mut w, &mut r);
    save_point(&w, &mut s, "No potion space");
    // This is a hidden gift. CE's bare object_drop doesn't run InsertItem.
    // Preserve M144's transaction guard against an unselectable loose item.
    talk(&mut w, &mut r, 1672, &[19]);
    let stats = w.character_statistics();
    assert!(offered(&w, 191));
    assert!(!r.choose_dialogue_response(&mut w, 0));
    assert_eq!(w.conversation().unwrap().turn.line, 190);
    assert_eq!(w.character_statistics().base, stats.base);
    status(&w, 1114, Status::Achieved);
    status(&w, 1115, Status::Unknown);
    assert_eq!(
        w.inspect_item_owner(r.resources(), &potion).unwrap(),
        before
    );
    // With an occupied tile sub_466EF0 instead inserts it into a junk
    // pile. That is a real insertion and runs the visibility script.
    let (mut w, mut r) = restore(&s);
    gifts::make_space(&mut w, &mut r);
    fill_pack(&mut w, &mut r);
    talk(&mut w, &mut r, 1672, &[19, 191, 197, 201]);
    status(&w, 1114, Status::Completed);
    status(&w, 1115, Status::Mentioned);
    assert_eq!(w.character_statistics().skills[2].training, 3);
    let after = w.inspect_item_owner(r.resources(), &potion).unwrap();
    let pile = after["current"]["id"]
        .as_str()
        .unwrap_or_else(|| panic!("{after}"));
    assert_ne!(pile, stout);
    r.use_container(&mut w, inventory::parse_id(pile).unwrap())
        .unwrap();
    assert!(
        r.contents(&w, Some(pile))
            .unwrap()
            .entries
            .iter()
            .any(|e| e.id == potion)
    );
}

#[test]
#[ignore = "isolated M169 Duel with full inventory"]
fn installed_m169_full_pack() {
    let mut s = checkpoint("000000000000000018f356f83729d70c0001172800000005");
    let (mut w, mut r) = restore(&s);
    let stout = actors(&w, Event::Dialogue, 1672)[0];
    let eyes = crash_site::items(&mut w, &mut r, &stout.key(), 1)
        .into_iter()
        .find(|i| i.0 == 5660)
        .unwrap()
        .1;
    crash_site::defeat(&mut w, &mut r, stout, 65);
    w.advance_effects(Duration::from_secs(125));
    assert!(w.script_state().global_flag(2291));
    status(&w, 1105, Status::Achieved);
    let report = w.inspect_item_owner(r.resources(), &eyes).unwrap();
    assert_eq!(report["current"]["id"], stout.key());
    r.open_corpse(&mut w, stout).unwrap();
    let visible = r
        .contents(&w, Some(&stout.key()))
        .unwrap()
        .entries
        .iter()
        .any(|e| e.id == eyes);
    // The failed insertion never runs S3059 to reveal the eyes.
    assert!(!visible);
    w.close_container_access();
    save_point(&w, &mut s, "Eyes on corpse");
}

#[test]
#[ignore = "requires isolated M169 Duel save"]
fn installed_after_m169_duel() {
    let mut s = checkpoint("000000000000000018f356f83729d70c0001172800000005");
    let (w, r) = restore(&s);
    resolve(w, r, &mut s);
}

#[test]
#[ignore = "requires isolated M169 Escort save"]
fn installed_reload_m169_escort() {
    let mut s = prepared("Escort");
    let (mut w, _) = restore(&s);
    assert!(w.script_state().has_reputation(1074));
    deliver(&mut w, &mut s);
}

#[test]
#[ignore = "fresh process against isolated M169 saves"]
fn installed_reload_m169_outcomes() {
    let store = save::Store::user().unwrap();
    for slot in store.slots().unwrap() {
        let name = slot.metadata.unwrap().name;
        if !name.starts_with("M169 - ") {
            continue;
        }
        store
            .load(&slot.id)
            .unwrap_or_else(|e| panic!("{name} {e}"));
    }
    let s = prepared("Roseborough");
    let (mut w, mut r) = restore(&s);
    for i in [1, 2] {
        let rank = w.character_statistics().skills[i];
        assert_eq!((rank.training, rank.level), (3, 20));
    }
    for q in [1105, 1114, 1115] {
        status(&w, q, Status::Completed)
    }
    for rep in [1013, 1014] {
        assert!(w.script_state().has_reputation(rep))
    }
    let before = w.character_statistics().base;
    for (number, id) in [
        (1626, "2:19aa84c534b34a4b9e23ed26a12fd1dc"),
        (1680, "2:57e7742e13b8bb4aa04db7f61503080a"),
    ] {
        assert_eq!(
            actors(&w, Event::Dialogue, number),
            [inventory::parse_id(id).unwrap()]
        );
        beside(&mut w, number);
        talk(&mut w, &mut r, number, &[]);
        if number == 1626 {
            assert!(!offered(&w, 362));
            assert!(!offered(&w, 368));
        }
        w.close_dialogue("completed");
    }
    assert_eq!(w.character_statistics().base, before);
    at(&mut w, CHAMBERS);
    assert!(actors(&w, Event::Dialogue, 1626).is_empty());
    at(&mut w, STOUT);
    assert!(actors(&w, Event::Dialogue, 1680).is_empty());
}

#[test]
#[ignore = "fresh process against isolated M169 Claim Dodge"]
fn installed_reload_m169_items() {
    let mut s = prepared("Claim Dodge");
    let (mut w, mut r) = restore(&s);
    beside(&mut w, 1626);
    let id = actors(&w, Event::Dialogue, 1626)[0].key();
    let items = crash_site::items(&mut w, &mut r, &id, 0);
    let potion = items.iter().find(|i| i.0 == 3603).unwrap().1.clone();
    let eyes = items.iter().find(|i| i.0 == 5660).unwrap().1.clone();
    r.drop_item(&mut w, &potion).unwrap();
    save_point(&w, &mut s, "Dropped cure");
    talk(&mut w, &mut r, 1626, &[]);
    assert!(!offered(&w, 4) && offered(&w, 5));
    w.close_dialogue("cancelled");
    r.pickup(&mut w, &potion).unwrap();
    assert_eq!(
        w.inspect_item_owner(r.resources(), &potion).unwrap()["current"]["kind"],
        "player"
    );
    // Both positive IN and the subsequent handover search the active
    // party. Keep the eyes in the player's own backpack.
    let virgil = "2:a09dcd637a15d4118f1d00e02920220c";
    let (_, (x, y)) = w.cache.npc(w.active_npc(virgil).unwrap()).unwrap();
    at(&mut w, (x + 1, y));
    r.transfer(&mut w, &potion, "player", virgil, None).unwrap();
    beside(&mut w, 1626);
    save_point(&w, &mut s, "Virgil has cure");
    talk(
        &mut w,
        &mut r,
        1626,
        &[4, 199, 204, 207, 212, 223, 163, 168, 171],
    );
    status(&w, 1105, Status::Completed);
    status(&w, 1115, Status::Completed);
    assert_eq!(gifts::named(&w, &mut r, &id, 3603), potion);
    assert_eq!(gifts::named(&w, &mut r, &id, 5660), eyes);
    save_point(&w, &mut s, "Sight then Dodge");
}

#[test]
#[ignore = "installed UAP regional placements"]
fn installed_m169_placements() {
    let (_, mut reader) = npc::tests::campaign_at((70220, 92110), None);
    let vfs = reader.resources();
    let mut prototypes = population::Prototypes::default();
    let mut counts = std::collections::BTreeMap::new();
    for path in population::paths(vfs, "arcanum1-024-fixed") {
        let (_, bytes) = read_bounded(vfs, &path, 1 << 20).unwrap();
        let obj = decode_instance(&bytes).unwrap();
        if obj.category != 16 {
            continue;
        }
        let Some((x, y)) = obj.tile() else { continue };
        let p = prototypes.get(vfs, &obj).unwrap();
        let a = population::Effective::new(&obj, Some(&p)).appearance;
        let d = a.dialog_script.unwrap_or_default();
        let death = a.dying.map_or(0, |s| s.0);
        let region = if x.abs_diff(79080) < 155 && y.abs_diff(105600) < 145 {
            "DE"
        } else if x.abs_diff(70200) < 200 && y.abs_diff(92110) < 155 {
            "BR"
        } else if matches!(d, 1626 | 1680) || death == 2713 {
            "quest"
        } else {
            continue;
        };
        *counts.entry((region, d, death)).or_insert(0) += 1;
    }
    for (region, d, death) in [
        ("BR", 1619, 2849),
        ("DE", 1672, 1676),
        ("quest", 1626, 1675),
        ("quest", 1680, 1674),
    ] {
        assert_eq!(counts.get(&(region, d, death)), Some(&1));
    }
    for (region, services) in [
        (
            "DE",
            &[
                1650, 1824, 1907, 1933, 1934, 1936, 1952, 1961, 1994, 2017, 2111, 2852,
            ][..],
        ),
        (
            "BR",
            &[
                1009, 1012, 1619, 1726, 1727, 1812, 1814, 1815, 1817, 1934, 1952, 1961, 1993, 1994,
                2017,
            ][..],
        ),
    ] {
        for &d in services {
            assert!(
                counts
                    .keys()
                    .any(|&(town, script, _)| town == region && script == d),
                "{region} D{d}"
            );
        }
    }
}
