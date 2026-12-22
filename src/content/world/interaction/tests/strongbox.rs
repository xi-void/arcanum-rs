use super::*;
use crate::content::{quest::Status, travel::Clock};
use gifts::{BESIDE_TRUNK, GARRET, STRONGBOX, TRUNK, assert_same_item, make_space_for, named};
use npc::tests::{actors, reply};
use praetor::{at, offered, replies, skill, status, variable};
use shrouded_hills::{checkpoint, restore, talk};

const INN: &str = "000000000000000018f12f459037e61800077bb700000000";
const DESK: Tile = (70215, 92086);
const SMITH: Tile = (70220, 92110);
const VIRGIL: &str = "2:a09dcd637a15d4118f1d00e02920220c";
const HALLAWAY: &str = "2:1c98eef69c4fca4b81a991ef77800ea0";
const ALMSTEAD: &str = "2:3bd0aa342f784244831ed0b5a31b7bd3";
const KEY: &str = "2:d1835f281ac4724ead73b7511a6e6fcd";
const GLOVES: &str = "2:f68fa536a032cd47a4401f56f8c5ac99";

fn export(w: &InteractiveWorld, s: &mut save::State, label: &str) {
    if std::env::var("ARCANUM_M168_EXPORT").as_deref() != Ok("1") {
        return;
    }
    assert!(w.conversation().is_none());
    snapshot(w, s);
    s.camera_offset = None;
    let name = format!("M168 - {label}");
    let old = save::Store::user()
        .unwrap()
        .slots()
        .unwrap()
        .into_iter()
        .find(|slot| slot.metadata.as_ref().is_ok_and(|m| m.name == name));
    pit::write_playtest(s, &name, old.as_ref().map(|slot| slot.id.as_str()));
}

// Compare choices against exactly the same inventory, accounts and script locals.
pub(super) fn alternative(w: &mut InteractiveWorld, run: impl FnOnce(&mut InteractiveWorld)) {
    let result: Result<(), String> = w.exchange(|w| {
        run(w);
        w.close_dialogue("cancelled");
        Err("restore control".into())
    });
    assert_eq!(result.unwrap_err(), "restore control");
}

fn start(slot: &str) -> (save::State, InteractiveWorld, InventoryReader) {
    let s = checkpoint(slot);
    let (mut w, mut r) = restore(&s);
    let (tile, quest) = if slot == INN {
        ((70218, 92096), Status::Unknown)
    } else {
        (SMITH, Status::Accepted)
    };
    assert_eq!(s.tile, tile);
    status(&w, 1000, Status::Accepted);
    status(&w, 1083, quest);
    assert!(w.script_state().following(VIRGIL));
    let stats = w.character_statistics();
    assert_eq!(stats.attributes, [14, 19, 7, 9, 8, 7, 21, 8]);
    assert_eq!(w.inventory_counters()[0], 39756);
    assert_eq!((stats.skills[9].level, stats.skills[11].level), (0, 0));
    let inv = r.contents(&w, None).unwrap();
    assert!(inv.entries.iter().any(|e| e.category == 12));
    assert_eq!(
        inv.entries
            .iter()
            .filter(|e| e.slot < 120)
            .map(|e| e.cells[0] * e.cells[1])
            .sum::<usize>(),
        120
    );
    assert_eq!(actors(&w, Event::Dialogue, 1726)[0].key(), HALLAWAY);
    assert_eq!(actors(&w, Event::Dialogue, 1727)[0].key(), ALMSTEAD);
    assert_eq!(named(&w, &mut r, ALMSTEAD, 4420), KEY);
    assert_eq!(named(&w, &mut r, ALMSTEAD, 2824), GLOVES);
    assert_eq!(
        (w.npc_reaction(HALLAWAY), w.npc_reaction(ALMSTEAD)),
        (Some(52), Some(32))
    );
    if slot == INN {
        at(&mut w, DESK);
    }
    (s, w, r)
}

fn bed(w: &mut InteractiveWorld, r: &mut InventoryReader, dirty: bool) -> Result<RestMode, String> {
    let (x, script) = if dirty { (70218, 2452) } else { (70213, 2429) };
    at(w, (x, 92076));
    let key = w
        .cache
        .ordered
        .iter()
        .find_map(|row| {
            let target = w.cache.target(row.key)?;
            let Action::Bed {
                handler: Some(Ok(pair)),
                occupied: false,
            } = &target.action
            else {
                return None;
            };
            (target.tile == (x, 92075)
                && pair.0.script == script
                && pair.0.initial.counter_bytes()[0] == 9)
                .then_some(row.key)
        })
        .unwrap();
    w.approach_interaction(key, false);
    for step in 1..=10 {
        w.advance_player(Duration::from_millis(step * 500), None);
        if w.take_bed_request() {
            return r.rest_mode(w, true);
        }
    }
    panic!("{}", w.debug_navigation())
}

fn sleep(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    s: &mut save::State,
    option: usize,
    hours: u64,
) {
    let mut time = Clock::from_save(s.clock);
    let start = s.clock.0;
    r.begin_rest(w, RestMode::Bed, option, Duration::ZERO)
        .unwrap();
    for _ in 0..hours {
        let next = w.rest_deadline().unwrap();
        time.advance_hours(1);
        let now = time.game_second(Duration::ZERO);
        w.set_game_hour(time.hour(Duration::ZERO));
        r.tick_script_calls(w, now);
        w.update_ability_time(now);
        w.set_quest_time(time.hours(Duration::ZERO), time.minute(Duration::ZERO));
        w.finish_rest_hour(time.hour(Duration::ZERO), next);
    }
    s.clock = time.for_save(Duration::ZERO);
    assert_eq!(s.clock.0, start + hours);
    assert_eq!(w.rest_report()["last"]["hours"], hours);
    assert_eq!(w.rest_report()["last"]["reason"], "finished");
    assert!(w.rest_deadline().is_none());
}

pub(super) fn cash(w: &mut InteractiveWorld, r: &mut InventoryReader, gold: i64) {
    let delta = gold - w.inventory_counters()[0] as i64;
    w.adjust_player_gold(r.resources(), delta).unwrap();
}

pub(super) fn rejected(w: &mut InteractiveWorld, r: &mut InventoryReader, line: i32) {
    let before = serde_json::to_value(w.save_objects()).unwrap();
    let scripts = serde_json::to_value(w.script_state()).unwrap();
    praetor::rejected(w, r, line, "Insufficient gold or currency limit exceeded");
    assert_eq!(serde_json::to_value(w.save_objects()).unwrap(), before);
    assert_eq!(serde_json::to_value(w.script_state()).unwrap(), scripts);
}

fn reaction(w: &mut InteractiveWorld, r: &mut InventoryReader, score: i32) {
    set_reaction(w, r, HALLAWAY, score)
}

pub(super) fn set_reaction(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    speaker: &str,
    score: i32,
) {
    let mut facts = w
        .dialogue_inventory(r.resources(), speaker, w.npc_reaction(speaker))
        .unwrap();
    facts
        .react(crate::content::character::progression::Alignment::Set(
            score,
        ))
        .unwrap();
    let mut staged = w.script_state().clone();
    staged.interaction = Some(facts);
    w.commit_script_inventory(r.resources(), speaker, &mut staged)
        .unwrap();
    assert_eq!(w.npc_reaction(speaker), Some(score));
}

#[test]
#[ignore = "requires installed UAP and isolated Black Root saves"]
fn installed_m168_rental() {
    let (mut s, mut w, mut r) = start(INN);
    let gold = w.inventory_counters()[0];
    assert_eq!(r.rest_mode(&mut w, false), Ok(RestMode::Wait));
    for dirty in [true, false] {
        assert!(bed(&mut w, &mut r, dirty).is_err());
    }
    at(&mut w, DESK);
    export(&w, &mut s, "Inn");
    alternative(&mut w, |w| {
        cash(w, &mut r, 24);
        reaction(w, &mut r, 41);
        talk(w, &mut r, 1726, &[2, 55]);
        assert!(offered(w, 61) && !offered(w, 63));
        reply(&mut r, w, 62);
        talk(w, &mut r, 1726, &[5, 76]);
        rejected(w, &mut r, 119);
        assert_eq!(variable(w, 1051), 0);
    });
    alternative(&mut w, |w| {
        reaction(w, &mut r, 40);
        cash(w, &mut r, 34);
        talk(w, &mut r, 1726, &[3, 30, 51, 56]);
        assert!(!offered(w, 70));
        reply(&mut r, w, 69);
        cash(w, &mut r, 35);
        talk(w, &mut r, 1726, &[6, 82, 126]);
        assert_eq!(w.conversation().unwrap().turn.line, 141);
        assert_eq!(w.inventory_counters()[0], 0);
        assert_eq!(w.npc_reaction(HALLAWAY), Some(43));
        w.close_dialogue("completed");
        assert!(bed(w, &mut r, false).is_err());
        assert_eq!(bed(w, &mut r, true), Ok(RestMode::Bed));
        at(w, DESK);
    });
    talk(&mut w, &mut r, 1726, &[2, 55, 63, 119, 138]);
    assert_eq!(variable(&w, 1051), 1303);
    assert!(w.script_state().global_flag(2326));
    assert!(!w.script_state().global_flag(2400));
    assert_eq!(w.inventory_counters()[0], gold - 25);
    status(&w, 1083, Status::Unknown);
    talk(&mut w, &mut r, 1726, &[5]);
    assert!(!offered(&w, 76));
    reply(&mut r, &mut w, 79);
    assert!(bed(&mut w, &mut r, true).is_err());
    assert_eq!(bed(&mut w, &mut r, false), Ok(RestMode::Bed));
    export(&w, &mut s, "Paid room");
    sleep(&mut w, &mut r, &mut s, 4, 24);
    assert_eq!(
        w.character_statistics().current_health,
        w.character_statistics().max_health
    );
    assert_eq!(bed(&mut w, &mut r, false), Ok(RestMode::Bed));
    sleep(&mut w, &mut r, &mut s, 0, 1);
    assert!(bed(&mut w, &mut r, false).is_err());
    at(&mut w, DESK);
    talk(&mut w, &mut r, 1726, &[5, 76, 120, 87, 93, 100]);
    status(&w, 1083, Status::Mentioned);
    reply(&mut r, &mut w, 105);
    talk(&mut w, &mut r, 1726, &[9, 104, 109]);
    status(&w, 1083, Status::Accepted);
    assert_eq!(w.inventory_counters()[0], gold - 25);
    check_record(&w, 104);
}

fn check_record(w: &InteractiveWorld, line: i32) {
    let ledger = serde_json::to_value(&w.script_state().quests).unwrap();
    let entry = &ledger["player"]["1083"];
    assert_eq!(entry["origin"]["line"], line);
    assert_eq!(entry["minute"], w.script_state().game_minute);
}

fn social(w: &mut InteractiveWorld, persuasion: u32, haggle: u32) {
    w.cache.inventory.character.set_base_stat(7, 18).unwrap();
    skill(w, 11, persuasion);
    skill(w, 9, haggle);
    let stats = w.character_statistics();
    assert_eq!(&stats.attributes[6..], &[21, 18]);
    for (index, points) in [(11, persuasion), (9, haggle)] {
        let rank = stats.skills[index];
        assert_eq!(
            (rank.points, rank.level, rank.training),
            (points, 4 * points as i32, 0)
        );
    }
}

fn ask(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    talk(w, r, 1727, &[]);
    let lines: &[i32] = if offered(w, 4) {
        &[4, 24, 30]
    } else if offered(w, 2) {
        &[2, 24, 30]
    } else if offered(w, 3) {
        &[3, 37]
    } else {
        &[5, 30]
    };
    replies(w, r, lines);
}

// Start from the speaker's own introductory or returning greeting. Keep
// the comparison independent of the quest branch's locals and purse.
fn smith_services(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    alternative(w, |w| {
        talk(w, r, 1727, &[]);
        assert!(offered(w, 18) && offered(w, 20));
        if offered(w, 4) {
            replies(w, r, &[4, 24]);
        } else if offered(w, 2) {
            replies(w, r, &[2, 24]);
        } else if offered(w, 3) {
            reply(r, w, 3);
        } else {
            reply(r, w, 5);
        }
        let (training, trade) = if offered(w, 28) { (28, 31) } else { (34, 36) };
        assert!(offered(w, training));
        reply(r, w, trade);
        assert_eq!(w.trade_target(), Some(ALMSTEAD));
        assert!(!r.contents(w, Some(ALMSTEAD)).unwrap().entries.is_empty());
        w.close_dialogue("completed");
    });
}

fn sympathy(w: &mut InteractiveWorld, r: &mut InventoryReader, full: bool) {
    let before = w.inspect_item_owner(r.resources(), GLOVES).unwrap();
    assert_eq!(before["current"]["id"], ALMSTEAD);
    if !full {
        make_space_for(w, r, &before);
    }
    let quests = w.script_state().quests.clone();
    let stats = w.character_statistics().base;
    let gold = w.inventory_counters()[0];
    let reaction = w.reaction_delta(ALMSTEAD);
    ask(w, r);
    let assignment = matches!(
        quests.status(1083, false),
        Some(Status::Accepted | Status::Mentioned)
    );
    assert_eq!(offered(w, 47), assignment);
    replies(w, r, &[49, 57, 63, 68, 44]);
    assert_eq!(w.script_state().quests, quests);
    assert_eq!(w.character_statistics().base, stats);
    assert_eq!(w.inventory_counters()[0], gold);
    assert_eq!(w.reaction_delta(ALMSTEAD), reaction + 10);
    let after = w.inspect_item_owner(r.resources(), GLOVES).unwrap();
    assert_same_item(&before, &after);
    assert_eq!(
        after["current"]["kind"],
        if full { "world" } else { "player" }
    );
    ask(w, r);
    assert!(!offered(w, 49));
    assert_eq!(offered(w, 47), assignment);
    replies(w, r, &[54, 44]);
    assert_eq!(w.inspect_item_owner(r.resources(), GLOVES).unwrap(), after);
    smith_services(w, r);
}

#[test]
#[ignore = "requires installed UAP and isolated Black Root saves"]
fn installed_m168_loss() {
    let (mut s, mut w, mut r) = start(INN);
    at(&mut w, SMITH);
    alternative(&mut w, |w| {
        w.cache.inventory.character.set_base_stat(4, 4).unwrap();
        talk(w, &mut r, 1727, &[14, 25, 30, 53, 59]);
        talk(w, &mut r, 1727, &[15, 30, 53, 58, 65, 69, 44]);
        assert_eq!(w.reaction_delta(ALMSTEAD), 10);
        assert_eq!(
            w.inspect_item_owner(r.resources(), GLOVES).unwrap()["current"]["kind"],
            "world"
        );
        status(w, 1083, Status::Unknown);
    });
    for (response, delta) in [(61, -5), (62, 0), (66, 0)] {
        alternative(&mut w, |w| {
            ask(w, &mut r);
            assert!(!offered(w, 47));
            replies(w, &mut r, &[49, 57, response]);
            if response != 66 {
                reply(&mut r, w, 44);
            }
            assert_eq!(w.reaction_delta(ALMSTEAD), delta);
            assert_eq!(named(w, &mut r, ALMSTEAD, 2824), GLOVES);
            smith_services(w, &mut r);
            ask(w, &mut r);
            assert!(!offered(w, 49));
            status(w, 1083, Status::Unknown);
        });
    }
    let gloves = w.inspect_item_owner(r.resources(), GLOVES).unwrap();
    make_space_for(&mut w, &mut r, &gloves);
    export(&w, &mut s, "Gurney");
    sympathy(&mut w, &mut r, false);
    at(&mut w, DESK);
    talk(&mut w, &mut r, 1726, &[2, 55, 61, 87, 92, 105]);
    status(&w, 1083, Status::Mentioned);
    at(&mut w, SMITH);
    ask(&mut w, &mut r);
    assert!(!offered(&w, 49));
    replies(&mut w, &mut r, &[47, 71, 76, 85, 178, 185, 191]);
    status(&w, 1083, Status::Achieved);
    assert_eq!(
        w.inspect_item_owner(r.resources(), GLOVES).unwrap()["current"]["kind"],
        "player"
    );
}

#[test]
#[ignore = "requires installed UAP and isolated Black Root saves"]
fn installed_m168_loss_full() {
    let (mut s, mut w, mut r) = start(GARRET);
    let before = w.inspect_item_owner(r.resources(), GLOVES).unwrap();
    sympathy(&mut w, &mut r, true);
    gifts::recover(&mut w, &mut r, &mut s, &before);
    ask(&mut w, &mut r);
    assert!(!offered(&w, 49));
    replies(&mut w, &mut r, &[47, 71, 76, 85, 178, 185, 191]);
    status(&w, 1083, Status::Achieved);
    assert_eq!(w.reaction_delta(ALMSTEAD), -10);
}

#[test]
#[ignore = "requires installed UAP and isolated Black Root saves"]
fn installed_m168_half_orc() {
    let (mut s, mut w, _) = start(GARRET);
    w.cache.inventory.character.base[27] = 6;
    snapshot(&w, &mut s);
    let (mut w, mut r) = restore(&s);
    assert_eq!(w.character_statistics().race, 6);
    sympathy(&mut w, &mut r, false);
}

pub(super) fn take_box(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    r.use_container(w, inventory::parse_id(TRUNK).unwrap())
        .unwrap();
    let before = w.inspect_item_owner(r.resources(), STRONGBOX).unwrap();
    make_space_for(w, r, &before);
    r.transfer(w, STRONGBOX, TRUNK, "player", None).unwrap();
    w.close_container_access();
    let after = w.inspect_item_owner(r.resources(), STRONGBOX).unwrap();
    assert_same_item(&before, &after);
    assert_eq!(after["current"]["kind"], "player");
    assert!(!w.script_state().global_flag(2325));
}

#[test]
#[ignore = "requires installed UAP and isolated Black Root saves"]
fn installed_m168_early() {
    let (mut s, mut w, mut r) = start(INN);
    at(&mut w, (70219, 92110));
    gifts::make_space(&mut w, &mut r);
    praetor::steal_item(&mut w, &mut r, ALMSTEAD, KEY);
    at(&mut w, BESIDE_TRUNK);
    take_box(&mut w, &mut r);
    status(&w, 1083, Status::Unknown);
    at(&mut w, DESK);
    export(&w, &mut s, "Early box");
    alternative(&mut w, |w| {
        talk(w, &mut r, 1726, &[2, 55, 61, 87, 92, 104, 109]);
        status(w, 1083, Status::Accepted);
        talk(w, &mut r, 1726, &[11, 145, 156, 133]);
        status(w, 1083, Status::Completed);
    });
    talk(&mut w, &mut r, 1726, &[2, 55, 61, 87, 94]);
    status(&w, 1083, Status::Botched);
    check_record(&w, 113);
    assert_eq!(named(&w, &mut r, HALLAWAY, 5645), STRONGBOX);
    assert_eq!(w.reaction_delta(HALLAWAY), -10);
    reply(&mut r, &mut w, 114);
    assert!(
        w.cache
            .inventory
            .combat
            .opposing_player(inventory::parse_id(HALLAWAY).unwrap())
    );
}

#[test]
#[ignore = "requires installed UAP and isolated Black Root saves"]
fn installed_m168_lock_and_breakage() {
    let (_, mut w, mut r) = start(GARRET);
    at(&mut w, BESIDE_TRUNK);
    assert!(
        r.use_container(&mut w, inventory::parse_id(TRUNK).unwrap())
            .unwrap_err()
            .contains("locked")
    );
    let item = w.inspect_item_owner(r.resources(), STRONGBOX).unwrap();
    make_space_for(&mut w, &mut r, &item);
    let key = praetor::container_key(&w, TRUNK);
    praetor::pick_lock(&mut w, &mut r, key);
    take_box(&mut w, &mut r);
    status(&w, 1083, Status::Achieved);
    check_record(&w, 5);
    at(&mut w, DESK);
    r.drop_item(&mut w, STRONGBOX).unwrap();
    praetor::destroy_item(&mut w, &mut r, STRONGBOX);
    status(&w, 1083, Status::Botched);
    check_record(&w, 0);
    assert_eq!(w.character_statistics().base[18], 257281);
}

#[test]
#[ignore = "requires installed UAP and isolated Black Root saves"]
fn installed_m168_cantrip() {
    let (_, mut w, mut r) = start(GARRET);
    at(&mut w, BESIDE_TRUNK);
    let key = praetor::container_key(&w, TRUNK);
    praetor::cast(&mut w, &mut r, key, "Unlocking Cantrip");
    take_box(&mut w, &mut r);
    status(&w, 1083, Status::Achieved);
}

#[test]
#[ignore = "requires installed UAP and isolated Black Root saves"]
fn installed_m168_force() {
    let (_, mut w, mut r) = start(GARRET);
    at(&mut w, BESIDE_TRUNK);
    let key = praetor::container_key(&w, TRUNK);
    r.damage_structure(&mut w, key, 999, Actor::Player).unwrap();
    let item = w.inspect_item_owner(r.resources(), STRONGBOX).unwrap();
    assert_eq!(item["current"]["kind"], "world");
    make_space_for(&mut w, &mut r, &item);
    r.pickup(&mut w, STRONGBOX).unwrap();
    status(&w, 1083, Status::Achieved);
    assert!(!w.script_state().global_flag(2325));
}

#[test]
#[ignore = "requires installed UAP and isolated Black Root saves"]
fn installed_m168_smith_death() {
    let (_, mut w, mut r) = start(GARRET);
    gifts::make_space(&mut w, &mut r);
    let id = inventory::parse_id(ALMSTEAD).unwrap();
    crash_site::defeat(&mut w, &mut r, id, 8);
    w.advance_effects(Duration::from_secs(60));
    let (x, y) = w.corpse_tile(id).unwrap();
    at(&mut w, (x + 1, y));
    r.open_corpse(&mut w, id).unwrap();
    r.transfer(&mut w, KEY, ALMSTEAD, "player", None).unwrap();
    status(&w, 1083, Status::Accepted);
    at(&mut w, BESIDE_TRUNK);
    take_box(&mut w, &mut r);
    status(&w, 1083, Status::Achieved);
}

#[test]
#[ignore = "requires installed UAP and isolated Black Root saves"]
fn installed_m168_social() {
    let (mut s, mut w, mut r) = start(GARRET);
    for (p, h, label) in [
        (0, 0, "Charisma"),
        (5, 0, "Persuasion"),
        (0, 5, "Haggle"),
        (5, 5, "Social"),
    ] {
        alternative(&mut w, |w| {
            social(w, p, h);
            export(w, &mut s, label);
            ask(w, &mut r);
            replies(w, &mut r, &[47, 71, 76, 83, 95, 101, 105, 109, 147, 152]);
            assert_eq!(w.inventory_counters()[0], 39756);
            assert_eq!(w.reaction_delta(ALMSTEAD), 5);
            status(w, 1083, Status::Achieved);
            assert!(w.script_state().global_flag(2325));
            assert_eq!(
                w.inspect_item_owner(r.resources(), KEY).unwrap()["current"]["kind"],
                "keyring"
            );
        });
    }
    // Independent B: service. Hold stock, reaction and supporting stats fixed
    // across each one-unit purchase, rolling it back before the next quote.
    social(&mut w, 0, 0);
    talk(&mut w, &mut r, 1727, &[4, 24, 31]);
    assert_eq!(w.trade_target(), Some(ALMSTEAD));
    let item = r
        .contents(&w, Some(ALMSTEAD))
        .unwrap()
        .entries
        .into_iter()
        .filter(|e| e.quantity.is_none() && e.price.is_some_and(|cost| cost <= 5000))
        .max_by_key(|e| e.price)
        .unwrap();
    let report = w.inspect_item_owner(r.resources(), &item.id).unwrap();
    w.close_dialogue("completed");
    make_space_for(&mut w, &mut r, &report);
    talk(&mut w, &mut r, 1727, &[5, 31]);
    let trade = w.trade_diagnostic().unwrap();
    assert_eq!(w.inventory_counters()[0], 39756);
    assert_eq!(w.npc_reaction(ALMSTEAD), Some(32));
    let mut prices = Vec::new();
    let mut sales = Vec::new();
    for (p, h) in [(0, 0), (5, 0), (0, 5), (5, 5)] {
        social(&mut w, p, h);
        assert_eq!(w.trade_diagnostic().unwrap(), trade);
        let cost = r
            .contents(&w, Some(ALMSTEAD))
            .unwrap()
            .entries
            .into_iter()
            .find(|e| e.id == item.id)
            .unwrap()
            .price
            .unwrap();
        let result: Result<(), String> = w.exchange(|w| {
            let gold = w.inventory_counters()[0];
            let purchase = r.transfer(w, &item.id, ALMSTEAD, "player", None).unwrap();
            assert_eq!(purchase["total"], cost);
            assert_eq!(w.inventory_counters()[0], gold - u64::from(cost));
            let quote = r
                .contents(w, None)
                .unwrap()
                .entries
                .into_iter()
                .find(|e| e.id == item.id)
                .unwrap()
                .price
                .unwrap();
            let sale = r.transfer(w, &item.id, "player", ALMSTEAD, None).unwrap();
            assert_eq!(sale["total"], quote);
            assert_eq!(
                w.inventory_counters()[0],
                gold - u64::from(cost) + u64::from(quote)
            );
            sales.push(quote);
            Err("restore stock".into())
        });
        assert_eq!(result.unwrap_err(), "restore stock");
        prices.push(cost);
    }
    eprintln!(
        "{} {} prices {prices:?} sales {sales:?}",
        item.name, item.id
    );
    assert_eq!(sales[0], sales[1]);
    assert_eq!(sales[2], sales[3]);
    assert!(sales[2] > sales[0]);
    assert_eq!(prices[0], prices[1]);
    assert_eq!(prices[2], prices[3]);
    assert!(prices[2] < prices[0]);
    // Same stock and skills, vary only the merchant's reaction.
    let before = prices[3];
    w.close_dialogue("completed");
    w.open_trade(
        r.resources(),
        ALMSTEAD,
        "Garret Almstead".into(),
        75,
        (0, 0),
    )
    .unwrap();
    let cost = r
        .contents(&w, Some(ALMSTEAD))
        .unwrap()
        .entries
        .into_iter()
        .find(|e| e.id == item.id)
        .unwrap()
        .price
        .unwrap();
    assert!(cost < before);
    let purse = w.trade_diagnostic().unwrap()["gold"].as_i64().unwrap();
    let gold = w.inventory_counters()[0];
    let purchase = r
        .transfer(&mut w, &item.id, ALMSTEAD, "player", None)
        .unwrap();
    assert_eq!(purchase["total"], cost);
    let quote = |w: &InteractiveWorld, r: &mut InventoryReader| {
        r.contents(w, None)
            .unwrap()
            .entries
            .into_iter()
            .find(|e| e.id == item.id)
            .unwrap()
            .price
    };
    assert_eq!(quote(&w, &mut r), Some(sales[3]));
    let mut facts = w
        .dialogue_inventory(r.resources(), ALMSTEAD, w.npc_reaction(ALMSTEAD))
        .unwrap();
    facts.adjust(1, 17 - purse - i64::from(cost)).unwrap();
    let mut staged = w.script_state().clone();
    staged.interaction = Some(facts);
    w.commit_script_inventory(r.resources(), ALMSTEAD, &mut staged)
        .unwrap();
    assert_eq!(quote(&w, &mut r), Some(17));
    let sale = r
        .transfer(&mut w, &item.id, "player", ALMSTEAD, None)
        .unwrap();
    assert_eq!(sale["total"], 17);
    assert_eq!(w.inventory_counters()[0], gold - u64::from(cost) + 17);
    assert_eq!(w.trade_diagnostic().unwrap()["gold"], 0);
    eprintln!("Higher reaction {cost}, capped sale 17");
}

#[test]
#[ignore = "requires installed UAP and isolated Black Root saves"]
fn installed_m168_bargains() {
    let (mut s, mut w, _) = start(GARRET);
    // Background 61 (effect 341) caps effective alignment at -200.
    // Reload a background-free control for the adjacent NA thresholds.
    assert_eq!(w.character_statistics().alignment, -517);
    w.cache.inventory.character.background = 0;
    snapshot(&w, &mut s);
    let (mut w, mut r) = restore(&s);
    for (ch, alignment, route, cost, line, delta) in [
        (6, -49, &[84, 158, 140][..], 140, 171, 0),
        (7, -50, &[83, 96, 105, 110, 116, 123], 80, 154, -10),
        (10, -49, &[83, 96, 105, 110, 116, 124, 129], 80, 154, -10),
        (11, -49, &[83, 95, 101, 105, 110, 115, 135], 50, 154, -5),
        (14, -49, &[83, 95, 101, 105, 110, 115, 135], 50, 154, -5),
        (15, -49, &[83, 95, 101, 105, 109, 148], 0, 151, 5),
        (8, -49, &[86, 142, 168], 150, 171, -5),
        (8, -50, &[87, 179, 186], 0, 190, -20),
        (
            6,
            -50,
            &[84, 159, 180, 96, 105, 110, 117, 140],
            140,
            171,
            -20,
        ),
    ] {
        alternative(&mut w, |w| {
            w.cache.inventory.character.set_base_stat(7, ch).unwrap();
            w.cache
                .inventory
                .character
                .set_base_stat(19, alignment)
                .unwrap();
            assert_eq!(w.character_statistics().alignment, alignment);
            if cost > 0 {
                cash(w, &mut r, cost);
            }
            if ch == 11 {
                export(w, &mut s, "50 coins");
            }
            ask(w, &mut r);
            replies(w, &mut r, &[48, 72, 77]);
            assert_eq!(offered(w, 83), ch >= 7);
            assert_eq!(offered(w, 84), ch < 7);
            assert_eq!(offered(w, 85), alignment <= -50);
            assert_eq!(offered(w, 86), alignment >= -49);
            let purse = w
                .dialogue_inventory(r.resources(), ALMSTEAD, None)
                .unwrap()
                .gold[1];
            replies(w, &mut r, route);
            assert_eq!(w.conversation().unwrap().turn.line, line);
            reply(&mut r, w, line + 1);
            status(w, 1083, Status::Achieved);
            check_record(w, line);
            assert_eq!(w.reaction_delta(ALMSTEAD), delta);
            assert_eq!(w.inventory_counters()[0], if cost > 0 { 0 } else { 39756 });
            assert_eq!(
                w.dialogue_inventory(r.resources(), ALMSTEAD, None)
                    .unwrap()
                    .gold[1],
                purse + cost
            );
            assert!(w.script_state().global_flag(2325));
            assert_eq!(
                w.inspect_item_owner(r.resources(), KEY).unwrap()["current"]["kind"],
                "keyring"
            );
        });
    }
    for (price, route, buy) in [
        (50, &[83, 95, 101, 105, 110, 115][..], 135),
        (80, &[83, 96, 105, 110, 116], 123),
        (140, &[86], 140),
        (150, &[86, 142], 168),
    ] {
        alternative(&mut w, |w| {
            cash(w, &mut r, price - 1);
            w.cache.inventory.character.base[19] = -49;
            if price == 50 {
                w.cache.inventory.character.base[7] = 11;
            }
            ask(w, &mut r);
            replies(w, &mut r, &[47, 71, 76]);
            replies(w, &mut r, route);
            assert!(!offered(w, buy));
            w.close_dialogue("cancelled");
            status(w, 1083, Status::Accepted);
            assert!(!w.script_state().global_flag(2325));
            assert_eq!(named(w, &mut r, ALMSTEAD, 4420), KEY);
            if price == 80 {
                talk(w, &mut r, 1727, &[]);
                rejected(w, &mut r, 7);
                w.close_dialogue("cancelled");
            }
            cash(w, &mut r, price);
            let resume: &[i32] = match price {
                50 => &[6, 135, 155],
                80 => &[7, 155],
                140 => &[8, 140, 172],
                _ => &[8, 142, 168, 172],
            };
            talk(w, &mut r, 1727, resume);
            status(w, 1083, Status::Achieved);
            assert_eq!(w.inventory_counters()[0], 0);
        });
    }
    w.cache.inventory.character.base[19] = -49;
    ask(&mut w, &mut r);
    replies(&mut w, &mut r, &[47, 71, 76, 86, 139]);
    status(&w, 1083, Status::Accepted);
    assert!(
        w.cache
            .inventory
            .combat
            .opposing_player(inventory::parse_id(ALMSTEAD).unwrap())
    );
}

#[test]
#[ignore = "requires installed UAP and isolated Black Root saves"]
fn installed_m168_greetings() {
    let (_, mut w, mut r) = start(INN);
    for (ch, dx, melee, first, next) in [
        (10, 10, 11, 3, 31),
        (10, 11, 12, 3, 32),
        (11, 11, 12, 4, 47),
    ] {
        alternative(&mut w, |w| {
            w.cache.inventory.character.base[7] = ch;
            w.cache.inventory.character.base[1] = dx;
            skill(w, 2, 3);
            assert_eq!(w.character_statistics().skills[2].level, melee);
            reaction(w, &mut r, 40);
            talk(w, &mut r, 1726, &[first, next]);
            if next == 31 {
                reply(&mut r, w, 39);
                assert_eq!(w.npc_reaction(HALLAWAY), Some(30));
                talk(w, &mut r, 1726, &[7]);
                talk(w, &mut r, 1726, &[7]);
                talk(w, &mut r, 1726, &[8]);
                assert!(
                    w.cache
                        .inventory
                        .combat
                        .opposing_player(inventory::parse_id(HALLAWAY).unwrap())
                );
            } else {
                assert_eq!(w.npc_reaction(HALLAWAY), Some(50));
            }
        });
    }
    for (int, lines) in [
        (4, &[15, 57, 64, 88, 95, 106, 109][..]),
        (5, &[2, 55, 61, 87, 92, 104, 109][..]),
    ] {
        alternative(&mut w, |w| {
            w.cache.inventory.character.base[4] = int;
            assert_eq!(w.character_statistics().speech_intelligence, int);
            talk(w, &mut r, 1726, lines);
            status(w, 1083, Status::Accepted);
            check_record(w, lines[5]);
        });
    }
    assert_eq!(
        actors(&w, Event::Dying, 1725),
        actors(&w, Event::Dialogue, 1726)
    );
    talk(&mut w, &mut r, 1726, &[2, 55, 61, 87, 92, 104, 109]);
    talk(&mut w, &mut r, 1726, &[10, 112]);
    r.script_kill(
        &mut w,
        inventory::parse_id(HALLAWAY).unwrap(),
        Duration::ZERO,
    )
    .unwrap();
    status(&w, 1083, Status::Botched);
}

#[test]
#[ignore = "requires installed UAP and isolated Black Root saves"]
fn installed_m168_return() {
    let (mut s, mut w, mut r) = start(GARRET);
    smith_services(&mut w, &mut r);
    let original = w.inspect_item_owner(r.resources(), STRONGBOX).unwrap();
    assert_eq!(original["prototype"], 15085);
    assert_eq!(original["item_statistics"]["carry_scripts"][0][0], 2109);
    talk(
        &mut w,
        &mut r,
        1727,
        &[4, 24, 30, 47, 71, 76, 85, 178, 185, 191],
    );
    status(&w, 1083, Status::Achieved);
    check_record(&w, 190);
    smith_services(&mut w, &mut r);
    alternative(&mut w, |w| sympathy(w, &mut r, false));
    at(&mut w, BESIDE_TRUNK);
    export(&w, &mut s, "Trunk");
    let trunk = w.inspect_inventory(r.resources(), TRUNK).unwrap();
    assert_eq!(trunk["container"]["difficulty"], 40);
    let key = w.inspect_item_owner(r.resources(), KEY).unwrap();
    assert_eq!(key["current"]["kind"], "keyring");
    assert_eq!(trunk["container"]["matching_key"], key["current"]["id"]);
    r.use_container(&mut w, inventory::parse_id(TRUNK).unwrap())
        .unwrap();
    let unchanged = serde_json::to_value(w.save_objects()).unwrap();
    assert!(
        r.transfer(&mut w, STRONGBOX, TRUNK, "player", None)
            .unwrap_err()
            .contains("does not fit")
    );
    assert_eq!(serde_json::to_value(w.save_objects()).unwrap(), unchanged);
    assert_eq!(
        w.inspect_item_owner(r.resources(), STRONGBOX).unwrap(),
        original
    );
    make_space_for(&mut w, &mut r, &original);
    r.transfer(&mut w, STRONGBOX, TRUNK, "player", None)
        .unwrap();
    w.close_container_access();
    at(&mut w, DESK);
    r.drop_item(&mut w, STRONGBOX).unwrap();
    talk(&mut w, &mut r, 1726, &[]);
    assert!(!offered(&w, 11));
    w.close_dialogue("cancelled");
    r.pickup(&mut w, STRONGBOX).unwrap();
    assert!(r.pickup(&mut w, STRONGBOX).is_err());
    assert_same_item(
        &original,
        &w.inspect_item_owner(r.resources(), STRONGBOX).unwrap(),
    );
    export(&w, &mut s, "Return");
    assert_eq!(w.inventory_counters()[0], 39756);
    let before = w.character_statistics().base;
    for (route, delta, room) in [
        (&[147, 156, 133][..], 10, true),
        (&[149, 159, 133], 20, true),
        (&[146, 162, 167, 173, 133], 15, true),
        (&[148, 179, 186, 191], 5, false),
        (&[148, 177, 184, 196], 5, true),
    ] {
        alternative(&mut w, |w| {
            let reaction = w.reaction_delta(HALLAWAY);
            talk(w, &mut r, 1726, &[11]);
            replies(w, &mut r, route);
            status(w, 1083, Status::Completed);
            assert_eq!(w.reaction_delta(HALLAWAY) - reaction, delta);
            assert_eq!(w.script_state().global_flag(2400), room);
            assert_eq!(w.script_state().global_flag(2326), room);
            assert_eq!(w.character_statistics().base[18], before[18] + 3100);
            assert_eq!(w.character_statistics().base[19], before[19] + 10);
            assert_eq!(w.inventory_counters()[0], 39756);
            if !room {
                assert!(bed(w, &mut r, false).is_err());
                at(w, DESK);
            }
        });
    }
    alternative(&mut w, |w| {
        let (_, (x, y)) = w.cache.npc(w.active_npc(VIRGIL).unwrap()).unwrap();
        at(w, (x + 1, y));
        r.transfer(w, STRONGBOX, "player", VIRGIL, None).unwrap();
        at(w, DESK);
        assert_eq!(
            w.inspect_item_owner(r.resources(), STRONGBOX).unwrap()["current"]["id"],
            VIRGIL
        );
        talk(w, &mut r, 1726, &[11, 145, 156, 133]);
        assert_eq!(named(w, &mut r, HALLAWAY, 5645), STRONGBOX);
        status(w, 1083, Status::Completed);
    });
    let hallaway = talk(&mut w, &mut r, 1726, &[11]);
    let reaction = w.reaction_delta(&hallaway);
    let after = w.inspect_item_owner(r.resources(), STRONGBOX).unwrap();
    assert_same_item(&original, &after);
    assert_eq!(after["current"]["id"], hallaway);
    replies(&mut w, &mut r, &[145, 156, 133]);
    status(&w, 1083, Status::Completed);
    let after = w.character_statistics().base;
    assert_eq!((after[18] - before[18], after[19] - before[19]), (3100, 10));
    assert_eq!(w.reaction_delta(&hallaway) - reaction, 10);
    check_record(&w, 145);
    let ledger = w.script_state().quests.clone();
    talk(&mut w, &mut r, 1726, &[5]);
    assert!(!offered(&w, 76));
    reply(&mut r, &mut w, 79);
    at(&mut w, (70213, 92076));
    export(&w, &mut s, "Suite");
    assert_eq!(bed(&mut w, &mut r, false), Ok(RestMode::Bed));
    sleep(&mut w, &mut r, &mut s, 4, 24);
    at(&mut w, SMITH);
    smith_services(&mut w, &mut r);
    sympathy(&mut w, &mut r, false);
    export(&w, &mut s, "After both");
    assert_eq!(w.script_state().quests, ledger);
    assert_eq!(w.character_statistics().base, after);
}

#[test]
#[ignore = "requires M168 playtest exports from a previous test process"]
fn installed_reload_m168() {
    let store = save::Store::user().unwrap();
    let slots = store.slots().unwrap();
    for label in ["Paid room", "After both", "Social"] {
        let name = format!("M168 - {label}");
        let slot = slots
            .iter()
            .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name))
            .unwrap();
        let mut s = store.load(&slot.id).unwrap();
        let (mut w, mut r) = restore(&s);
        if label == "Social" {
            let stats = w.character_statistics();
            assert_eq!((stats.skills[9].level, stats.skills[11].level), (20, 20));
            status(&w, 1083, Status::Accepted);
            assert_eq!(named(&w, &mut r, ALMSTEAD, 4420), KEY);
            continue;
        }
        let permanent = label == "After both";
        assert_eq!(w.script_state().global_flag(2400), permanent);
        if permanent {
            status(&w, 1083, Status::Completed);
            assert_eq!(w.character_statistics().base[18], 260381);
            assert_eq!(w.character_statistics().base[19], -307);
            assert_eq!(w.reaction_delta(HALLAWAY), 10);
            assert_eq!(named(&w, &mut r, HALLAWAY, 5645), STRONGBOX);
            assert_eq!(
                w.inspect_item_owner(r.resources(), GLOVES).unwrap()["current"]["kind"],
                "player"
            );
            ask(&mut w, &mut r);
            for id in [47, 48, 49] {
                assert!(!offered(&w, id));
            }
            replies(&mut w, &mut r, &[54, 44]);
        } else {
            status(&w, 1083, Status::Unknown);
            assert_eq!(w.inventory_counters()[0], 39731);
        }
        let mut ledger = w.script_state().quests.clone();
        let base = w.character_statistics().base;
        // Recreate both maps using the same native transition and door state.
        (w, _) = shrouded_hills::arrive(&mut w, &mut s, 5070, (203, 224));
        (w, r) = shrouded_hills::arrive(&mut w, &mut s, 5000, DESK);
        // The viewer synchronizes simulation seconds on the first frame
        // after arrival, before the next bed interaction.
        w.update_ability_time(Clock::from_save(s.clock).game_second(Duration::ZERO));
        assert_eq!(w.script_state().quests, ledger);
        assert_eq!(bed(&mut w, &mut r, false), Ok(RestMode::Bed));
        sleep(&mut w, &mut r, &mut s, 4, 24);
        assert_eq!(bed(&mut w, &mut r, false), Ok(RestMode::Bed));
        sleep(&mut w, &mut r, &mut s, 0, 1);
        assert_eq!(bed(&mut w, &mut r, false).is_ok(), permanent);
        at(&mut w, DESK);
        talk(&mut w, &mut r, 1726, &[]);
        assert!(!offered(&w, 11));
        replies(&mut w, &mut r, &[5]);
        assert_eq!(offered(&w, 76), !permanent);
        if permanent {
            // Only the second day crosses an existing campaign timer.
            // Expect that one independent transition and no other writes.
            let records = serde_json::to_value(&w.script_state().quests).unwrap();
            let origin: crate::content::quest::Origin =
                serde_json::from_value(records["player"]["1013"]["origin"].clone()).unwrap();
            assert_eq!(origin.resource, "scr/01037gilbertsdeath.scr");
            assert_eq!(origin.line, 11);
            ledger
                .set_player(1013, Status::Botched, 79166, || origin)
                .unwrap();
        }
        assert_eq!(w.script_state().quests, ledger);
        assert_eq!(w.character_statistics().base, base);
    }
}
