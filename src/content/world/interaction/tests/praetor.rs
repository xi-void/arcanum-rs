use super::*;
use crate::content::{
    fate::Fate,
    quest::Status,
    script::{Attachment, Slot},
};
use npc::tests::{actors, reply};
use shrouded_hills::{arrive, checkpoint, restore, talk};

const MAGE: &str = "000000000000000018f256897697d2d0000e739f00000000";
const TECH: &str = "000000000000000018f2569a7c7cf4b8000e739f00000001";
const TOWN: &str = "000000000000000018ed6485476d9d92000335eb00000000";
const KING: &str = "000000000000000018edac0bde69435a00053b5f00000000";
const JOB: &str = "000000000000000018edac12445ed12b00053b5f00000001";
const VIRGIL: &str = "2:a09dcd637a15d4118f1d00e02920220c";
const PAPER: &str = "2:72456153a5542e4b9fb0e4cf1675f35f";
const DANTE: &str = "2:b1797f3e26b3ac45890145d870e0c67f";
const MAYOR: Tile = (70118, 92168);
const THIEF: Tile = (70156, 92005);
const PRIEST: Tile = (70135, 92108);
const WIZARD: Tile = (70288, 92090);
const CHEST: &str = "2:3131f92da277d4118f1d00a0cc6511c6";
const STATUE: &str = "2:8f43015ad8b85540aee19cdaae9edadb";
const SHOP: Tile = (70218, 92141);
const COURT: Tile = (203, 224);

fn export(w: &InteractiveWorld, s: &mut save::State, label: &str) {
    if std::env::var("ARCANUM_M163_EXPORT").as_deref() == Ok("1") {
        snapshot(w, s);
        s.camera_offset = None;
        s.discovered
            .extend(w.script_state().marked_areas.iter().copied());
        let name = format!("M163 - {label}");
        let old = save::Store::user()
            .unwrap()
            .slots()
            .unwrap()
            .into_iter()
            .find(|slot| slot.metadata.as_ref().is_ok_and(|m| m.name == name));
        pit::write_playtest(s, &name, old.as_ref().map(|slot| slot.id.as_str()));
    }
}

pub(super) fn variable(w: &InteractiveWorld, n: i32) -> i32 {
    w.script_state()
        .read(
            &Attachment {
                owner: String::new(),
                event: Event::Dialogue,
                script: 0,
                initial: Default::default(),
            },
            Slot::GlobalVariable(n),
        )
        .unwrap()
}

pub(super) fn offered(w: &InteractiveWorld, line: i32) -> bool {
    w.conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .any(|r| r.id == Some(line) && r.available)
}

pub(super) fn at(w: &mut InteractiveWorld, tile: Tile) {
    w.cache.player.as_mut().unwrap().relocate(tile);
    let mut camera = w.region.camera(w.reference).unwrap();
    let size = (1280, 720);
    camera.pan(project_world_tile(tile, w.reference).unwrap(), size);
    let until = std::time::Instant::now() + Duration::from_secs(60);
    while !w.prepare(&camera, size, (0, 0)).unwrap().ready {
        assert!(std::time::Instant::now() < until);
        std::thread::sleep(Duration::from_millis(5));
        w.receive();
    }
}

fn named(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    script: i32,
    side: u8,
    name: u32,
) -> String {
    let key = actors(w, Event::Dialogue, script)[0].key();
    let items = crash_site::items(w, r, &key, side);
    let id = items
        .into_iter()
        .find(|i| i.0 == name)
        .unwrap_or_else(|| panic!("{name} absent on side {side} of {key}"))
        .1;
    let report = w.inspect_item_owner(r.resources(), &id).unwrap();
    let (prototype, insert) = match name {
        2002 => (6071, 0),
        3611 => (10085, 0),
        5201 => (14084, 0),
        5601 => (15119, 1027),
        5604 => (15118, 0),
        _ => unreachable!(),
    };
    assert_eq!(report["prototype"], prototype);
    assert_eq!(report["item_statistics"]["carry_scripts"][0][0], insert);
    id
}

pub(super) fn replies(w: &mut InteractiveWorld, r: &mut InventoryReader, lines: &[i32]) {
    for &line in lines {
        reply(r, w, line)
    }
}

fn meet_dante(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    talk(w, r, 1013, &[]);
    let intro = if offered(w, 2) { [2, 11] } else { [3, 102] };
    replies(w, r, &intro);
}

pub(super) fn skill(w: &mut InteractiveWorld, id: usize, ranks: u32) {
    w.cache
        .inventory
        .character
        .set_skill_investment(id, ranks)
        .unwrap();
}

pub(super) fn status(w: &InteractiveWorld, id: i32, expected: Status) {
    assert_eq!(
        w.script_state().quests.status(id, false),
        Some(expected),
        "quest {id}"
    );
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_controls() {
    for slot in [MAGE, TECH, TOWN, KING, JOB] {
        let s = checkpoint(slot);
        let (mut w, mut r) = restore(&s);
        let stats = w.character_statistics();
        let inv = r.contents(&w, None).unwrap();
        let expected = match slot {
            MAGE => (1, 21, 100, 91589, 46),
            TECH => (0, 9, -66, 93344, 55),
            TOWN => (1, 4, 70, 91589, 46),
            _ => (2, 18, 90, 50527, 64),
        };
        assert_eq!(
            (
                w.script_state().story_state,
                stats.level,
                stats.aptitude,
                w.inventory_counters()[0],
                inv.entries.len()
            ),
            expected
        );
        assert_eq!(w.script_state().follower_count(), 1);
        assert!(w.script_state().following(VIRGIL));
        for flag in [1000, 1003, 1004, 2686] {
            assert!(!w.script_state().global_flag(flag));
        }
        for n in [1000, 1001, 1003, 1004] {
            assert_eq!(variable(&w, n), 0);
        }
        let facts = w.dialogue_inventory(r.resources(), VIRGIL, None).unwrap();
        for name in [2002, 3611, 5201, 5601, 5604] {
            assert!(!facts.items.iter().any(|(_, n, _)| *n == name));
        }
        status(
            &w,
            1000,
            if slot == JOB {
                Status::Accepted
            } else {
                Status::Unknown
            },
        );
        for id in 1005..=1007 {
            status(&w, id, Status::Unknown);
        }
        if slot != TOWN {
            at(&mut w, COURT);
            match slot {
                TECH => {
                    talk(&mut w, &mut r, 1000, &[245, 249, 254]);
                }
                JOB => {
                    talk(&mut w, &mut r, 1000, &[303, 178]);
                }
                _ => {
                    talk(&mut w, &mut r, 1000, &[4, 38, 43, 48]);
                }
            }
            status(&w, 1000, Status::Accepted);
        }
    }
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_audience() {
    let mut s = checkpoint(MAGE);
    let (mut w, mut r) = restore(&s);
    talk(&mut w, &mut r, 1000, &[4, 40]);
    status(&w, 1000, Status::Mentioned);
    talk(&mut w, &mut r, 1000, &[302, 44, 52]);
    status(&w, 1000, Status::Accepted);
    talk(&mut w, &mut r, 1000, &[303, 178]);
    (w, r) = arrive(&mut w, &mut s, 5000, MAYOR);
    let taxes = named(&mut w, &mut r, 1009, 1, 5601);
    talk(&mut w, &mut r, 1009, &[2, 31, 41, 52, 61, 211, 222, 81, 91]);
    status(&w, 1005, Status::Accepted);
    at(&mut w, THIEF);
    let dagger = named(&mut w, &mut r, 1010, 1, 2002);
    let money = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1010, &[3, 9, 25, 46, 72, 75, 95, 102, 112]);
    assert_eq!(w.inventory_counters()[0], money - 300);
    assert_eq!(named(&mut w, &mut r, 1010, 0, 2002), dagger);
    status(&w, 1005, Status::Achieved);
    return_dagger(&mut w, &mut r, &mut s, &taxes, true);
}

fn return_dagger(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    s: &mut save::State,
    taxes: &str,
    bought: bool,
) {
    at(w, MAYOR);
    let dagger = named(w, r, 1009, 0, 2002);
    if bought {
        export(w, s, "Mayor reward");
    }
    let before = w.character_statistics().base;
    talk(w, r, 1009, &[4, 101, 111, 121, 131]);
    status(w, 1005, Status::Completed);
    assert_eq!(named(w, r, 1009, 1, 2002), dagger);
    assert_eq!(named(w, r, 1009, 0, 5601), taxes);
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(w.character_statistics().base[19], before[19] + 50);
    let (court, reader) = arrive(w, s, 5070, COURT);
    if bought {
        export(&court, s, "Return to Praetor");
    }
    handover(court, reader, s, taxes, true);
}

fn finish(
    w: &mut InteractiveWorld,
    s: &mut save::State,
    taxes: &str,
    allied: bool,
) -> InteractiveWorld {
    let (court, reader) = arrive(w, s, 5070, COURT);
    handover(court, reader, s, taxes, allied)
}

fn handover(
    mut w: InteractiveWorld,
    mut r: InventoryReader,
    s: &mut save::State,
    taxes: &str,
    allied: bool,
) -> InteractiveWorld {
    status(&w, 1000, Status::Achieved);
    assert_eq!(w.script_state().global_flag(1000), allied);
    assert_eq!(named(&mut w, &mut r, 1000, 0, 5601), taxes);
    let before = w.character_statistics().base;
    let gold = w.inventory_counters()[0];
    let reps = w.script_state().reputations.clone();
    if !allied && w.character_statistics().skills[11].level >= 8 {
        let tile = (200..=206)
            .flat_map(|x| (221..=227).map(move |y| (x, y)))
            .filter(|&t| {
                collision::can_stand(SectorCache::player_cell(
                    &w.cache.entries,
                    &w.cache.door_states,
                    t,
                ))
            })
            .min_by_key(|&(x, y)| x.abs_diff(COURT.0) + y.abs_diff(COURT.1))
            .unwrap();
        at(&mut w, tile);
        export(&w, s, "Bargain");
        r.drop_item(&mut w, taxes).unwrap();
        talk(&mut w, &mut r, 1000, &[304, 437, 286]);
        status(&w, 1000, Status::Achieved);
        assert_eq!(w.inventory_counters()[0], gold);
        r.pickup(&mut w, taxes).unwrap();
    }
    talk(&mut w, &mut r, 1000, &[304]);
    let give = if offered(&w, 432) { 432 } else { 431 };
    reply(&mut r, &mut w, give);
    status(&w, 1000, Status::Completed);
    assert_eq!(w.inventory_counters()[0], gold + 200);
    let bargain = w.character_statistics().skills[11].level >= 8;
    if bargain {
        replies(&mut w, &mut r, &[110, 116]);
    } else {
        replies(&mut w, &mut r, &[112, 411, 421]);
    }
    assert_eq!(named(&mut w, &mut r, 1000, 1, 5601), taxes);
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(w.character_statistics().base[19], before[19] + 50);
    assert_eq!(
        w.inventory_counters()[0],
        gold + if bargain { 275 } else { 200 }
    );
    talk(&mut w, &mut r, 1000, &[306, 411, 421]);
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(
        w.inventory_counters()[0],
        gold + if bargain { 275 } else { 200 }
    );
    assert_eq!(w.script_state().global_flag(1000), allied);
    assert_eq!(w.script_state().reputations, reps);
    assert_eq!(w.character_statistics().base[20], before[20]);
    if bargain && !allied {
        export(&w, s, "Paid");
        w.cache.scripts.story_state = 12;
        talk(&mut w, &mut r, 1000, &[306]);
        assert!(offered(&w, 412) && !offered(&w, 411));
    }
    w
}

fn black_root(tile: Tile) -> (save::State, InteractiveWorld, InventoryReader) {
    static ACCEPTED: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    let bytes = ACCEPTED.get_or_init(|| {
        let mut s = checkpoint(MAGE);
        let (mut w, mut r) = restore(&s);
        talk(&mut w, &mut r, 1000, &[4, 39, 52]);
        (w, _) = arrive(&mut w, &mut s, 5000, MAYOR);
        snapshot(&w, &mut s);
        s.camera_offset = None;
        serde_json::to_vec(&s).unwrap()
    });
    let mut s: save::State = serde_json::from_slice(bytes).unwrap();
    s.tile = tile;
    let (w, r) = restore(&s);
    (s, w, r)
}

fn assignment() -> (save::State, InteractiveWorld, InventoryReader, String) {
    let (s, mut w, mut r) = black_root(MAYOR);
    let taxes = named(&mut w, &mut r, 1009, 1, 5601);
    talk(&mut w, &mut r, 1009, &[2, 31, 41, 52, 61, 211, 222, 81, 91]);
    status(&w, 1005, Status::Accepted);
    at(&mut w, THIEF);
    (s, w, r, taxes)
}

fn loot(w: &mut InteractiveWorld, r: &mut InventoryReader, script: i32, name: u32) -> String {
    let id = actors(w, Event::Dialogue, script)[0];
    let key = id.key();
    let item = named(w, r, script, 1, name);
    crash_site::defeat(w, r, id, 8);
    w.advance_effects(Duration::from_secs(60));
    r.open_corpse(w, id).unwrap();
    r.transfer(w, &item, &key, "player", None).unwrap();
    assert!(r.transfer(w, &item, &key, "player", None).is_err());
    item
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_dagger_theft() {
    let (mut s, mut w, mut r, taxes) = assignment();
    steal(&mut w, &mut r, 1010, 2002);
    status(&w, 1005, Status::Accepted);
    return_dagger(&mut w, &mut r, &mut s, &taxes, false);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_dagger_combat() {
    let (mut s, mut w, mut r, taxes) = assignment();
    talk(&mut w, &mut r, 1010, &[3, 9, 25, 48, 79, 62, 66]);
    talk(&mut w, &mut r, 1010, &[135, 95, 104]);
    loot(&mut w, &mut r, 1010, 2002);
    status(&w, 1006, Status::Botched);
    return_dagger(&mut w, &mut r, &mut s, &taxes, false);
}

fn exchange(w: &mut InteractiveWorld, r: &mut InventoryReader, quest: i32, item: &str) {
    let (line, other, name) = if quest == 1006 {
        (130, 129, 5604)
    } else {
        (129, 130, 3611)
    };
    status(w, quest, Status::Accepted);
    let before = w.character_statistics().base;
    at(w, THIEF);
    talk(w, r, 1010, &[]);
    assert!(!offered(w, other));
    replies(w, r, &[line, 148]);
    status(w, quest, Status::Completed);
    status(w, 1005, Status::Achieved);
    assert_eq!(named(w, r, 1010, 1, name), item);
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(w.character_statistics().base[19], before[19] - 200);
    talk(w, r, 1010, &[]);
    assert!(w.conversation().is_none());
    assert!(r.present_script_speech(w));
    assert_eq!(w.farewell().unwrap().1, 161);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_poison() {
    let (mut s, mut w, mut r, taxes) = assignment();
    export(&w, &mut s, "Two jobs");
    talk(&mut w, &mut r, 1010, &[3, 9, 25, 48, 80, 83, 89]);
    status(&w, 1007, Status::Accepted);
    at(&mut w, SHOP);
    export(&w, &mut s, "Infestation");
    let poison = named(&mut w, &mut r, 1012, 1, 3611);
    let gold = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1012, &[2, 7, 12, 35, 39, 113]);
    status(&w, 1007, Status::Accepted);
    talk(&mut w, &mut r, 1012, &[3, 12, 35, 38, 44, 50, 55, 64, 75]);
    assert_eq!(w.inventory_counters()[0], gold - 100);
    exchange(&mut w, &mut r, 1007, &poison);
    return_dagger(&mut w, &mut r, &mut s, &taxes, false);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_poison_theft() {
    let (mut s, mut w, mut r, taxes) = assignment();
    talk(&mut w, &mut r, 1010, &[3, 9, 25, 48, 80, 83, 89]);
    at(&mut w, SHOP);
    let poison = steal(&mut w, &mut r, 1012, 3611);
    exchange(&mut w, &mut r, 1007, &poison);
    return_dagger(&mut w, &mut r, &mut s, &taxes, false);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_statuette() {
    let (mut s, mut w, mut r, taxes) = assignment();
    talk(&mut w, &mut r, 1010, &[3, 9, 25, 48, 79, 62, 66]);
    status(&w, 1006, Status::Accepted);
    at(&mut w, WIZARD);
    export(&w, &mut s, "Hedgewizard");
    let report = w.inspect_inventory(r.resources(), CHEST).unwrap();
    assert_eq!(report["container"]["difficulty"], 60);
    assert_eq!(report["items"][0]["id"], STATUE);
    assert_eq!(report["items"][0]["item_statistics"]["name"], 5604);
    assert_eq!(report["container"]["trap"]["script"], 30000);
    assert_eq!(
        r.transfer(&mut w, STATUE, CHEST, "player", None)
            .unwrap_err(),
        "Container is locked"
    );
    pick_chest(&mut w, &mut r);
    let wizard = actors(&w, Event::Dialogue, 1011)[0];
    let (npc, tile) = w.cache.npc(w.actor_order(wizard).unwrap()).unwrap();
    assert_eq!(npc.script_name(), Some(6619));
    assert_eq!(tile, (70286, 92094));
    assert!(!w.cache.inventory.combat.opposing_player(wizard));
    assert_eq!(
        r.transfer(&mut w, STATUE, CHEST, "player", None)
            .unwrap_err(),
        "The container's Use trap is armed"
    );
    r.use_container(&mut w, inventory::parse_id(CHEST).unwrap())
        .unwrap();
    r.transfer(&mut w, STATUE, CHEST, "player", None).unwrap();
    exchange(&mut w, &mut r, 1006, STATUE);
    return_dagger(&mut w, &mut r, &mut s, &taxes, false);
}

fn pick_chest(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let key = chest_key(w);
    pick_lock(w, r, key);
    assert_eq!(w.ability.last.as_ref().unwrap()["notify_npc"], 6619);
}

pub(super) fn pick_lock(w: &mut InteractiveWorld, r: &mut InventoryReader, key: WorldOrder) {
    let tools = w
        .player_command(
            r.resources(),
            crate::developer::PlayerCommand::AddItem(
                crate::prototype::SerializedPrototypeId(15104),
                1,
            ),
        )
        .unwrap();
    w.set_fate(Fate::PickLocks, true).unwrap();
    w.select_tool(tools["items"][0].as_str().unwrap()).unwrap();
    w.ability.request = Some((abilities::Aim::Object(key), w.ability.selected.unwrap()));
    r.resolve_targeted_action(w, Duration::ZERO);
    assert_eq!(w.ability.last.as_ref().unwrap()["outcome"], "success");
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_witness() {
    let (_, mut w, mut r) = black_root(WIZARD);
    let wizard = actors(&w, Event::Dialogue, 1011)[0];
    let key = w.actor_order(wizard).unwrap();
    let from = w.cache.npc(key).unwrap().1;
    w.relocate_actor(wizard, Some(key), from, (WIZARD.0 + 1, WIZARD.1));
    w.cache.activate(&w.cache.active.clone());
    assert!(!w.cache.inventory.combat.opposing_player(wizard));
    pick_chest(&mut w, &mut r);
    assert!(w.cache.inventory.combat.opposing_player(wizard));
}

fn chest_key(w: &InteractiveWorld) -> WorldOrder {
    container_key(w, CHEST)
}

pub(super) fn container_key(w: &InteractiveWorld, id: &str) -> WorldOrder {
    let chest = inventory::parse_id(id).unwrap();
    w.cache
        .ordered
        .iter()
        .find_map(|row| {
            matches!(w.cache.target(row.key)?.action, Action::Container(id) if id == chest)
                .then_some(row.key)
        })
        .unwrap()
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_force() {
    let (mut s, mut w, mut r, taxes) = assignment();
    talk(&mut w, &mut r, 1010, &[3, 9, 25, 48, 79, 62, 66]);
    at(&mut w, WIZARD);
    let key = chest_key(&w);
    r.damage_structure(&mut w, key, 999, crate::content::script::Actor::Player)
        .unwrap();
    let wizard = actors(&w, Event::Dialogue, 1011)[0];
    assert!(w.cache.inventory.combat.opposing_player(wizard));
    let p = w.inspect_item_owner(r.resources(), STATUE).unwrap();
    assert_eq!(p["current"]["kind"], "world");
    r.pickup(&mut w, STATUE).unwrap();
    exchange(&mut w, &mut r, 1006, STATUE);
    return_dagger(&mut w, &mut r, &mut s, &taxes, false);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_cantrip() {
    let (_, mut w, mut r) = black_root(WIZARD);
    let key = chest_key(&w);
    let wizard = actors(&w, Event::Dialogue, 1011)[0];
    assert!(!w.cache.inventory.combat.opposing_player(wizard));
    cast(&mut w, &mut r, key, "Unlocking Cantrip");
    assert!(w.cache.inventory.combat.opposing_player(wizard));
    assert_eq!(
        r.transfer(&mut w, STATUE, CHEST, "player", None)
            .unwrap_err(),
        "The container's Use trap is armed"
    );
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_newspaper() {
    let (mut s, mut w, mut r) = black_root((79132, 105619));
    let p = w.inspect_item_owner(r.resources(), PAPER).unwrap();
    assert_eq!(p["item_statistics"]["written_start"], 1090);
    assert_eq!(p["item_statistics"]["name"], 5201);
    r.pickup(&mut w, PAPER).unwrap();
    at(&mut w, PRIEST);
    meet_dante(&mut w, &mut r);
    replies(&mut w, &mut r, &[24, 39]);
    assert_eq!(variable(&w, 1001), 1);
    at(&mut w, MAYOR);
    let taxes = named(&mut w, &mut r, 1009, 1, 5601);
    assert_eq!(named(&mut w, &mut r, 1009, 0, 5201), PAPER);
    export(&w, &mut s, "Editorial");
    talk(&mut w, &mut r, 1009, &[2, 33, 151, 161, 173, 281, 181, 191]);
    status(&w, 1005, Status::Unknown);
    finish(&mut w, &mut s, &taxes, true);
}

fn read_paper(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let known = variable(w, 1001);
    r.use_backpack_item(w, PAPER, true).unwrap();
    let request = w.script_state().written.unwrap();
    assert_eq!(request.start, 1090);
    r.written_document(request).unwrap();
    w.close_written();
    assert_eq!(known, variable(w, 1001));
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_paper_timing() {
    let mut s = checkpoint(TOWN);
    let (mut w, mut r) = restore(&s);
    at(&mut w, (79132, 105619));
    r.pickup(&mut w, PAPER).unwrap();
    read_paper(&mut w, &mut r);
    at(&mut w, MAYOR);
    talk(&mut w, &mut r, 1009, &[9, 401, 411]);
    status(&w, 1000, Status::Unknown);
    at(&mut w, PRIEST);
    meet_dante(&mut w, &mut r);
    assert!(!offered(&w, 21));
    replies(&mut w, &mut r, &[24, 33, 51]);
    assert!(!offered(&w, 64));
    reply(&mut r, &mut w, 69);
    (w, r) = arrive(&mut w, &mut s, 5070, COURT);
    talk(&mut w, &mut r, 1000, &[4, 39, 52]);
    w.cache.inventory.character.base[7] = 9;
    skill(&mut w, 11, 2);
    (w, r) = arrive(&mut w, &mut s, 5000, MAYOR);
    let taxes = named(&mut w, &mut r, 1009, 1, 5601);
    r.transfer(&mut w, PAPER, "player", VIRGIL, None).unwrap();
    export(&w, &mut s, "Virgil has the paper");
    talk(&mut w, &mut r, 1009, &[2, 33, 151, 161]);
    assert!(!offered(&w, 171) && !offered(&w, 173));
    replies(&mut w, &mut r, &[172, 181, 191]);
    status(&w, 1005, Status::Unknown);
    assert_eq!(
        w.inspect_item_owner(r.resources(), PAPER).unwrap()["current"]["id"],
        VIRGIL
    );
    r.transfer(&mut w, &taxes, "player", VIRGIL, None).unwrap();
    at(&mut w, PRIEST);
    meet_dante(&mut w, &mut r);
    replies(&mut w, &mut r, &[22, 192]);
    (w, r) = arrive(&mut w, &mut s, 5070, COURT);
    talk(&mut w, &mut r, 1000, &[304, 432, 110, 116]);
    status(&w, 1000, Status::Completed);
    assert_eq!(named(&mut w, &mut r, 1000, 1, 5601), taxes);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_no_editorial_retry() {
    let (mut s, mut w, mut r) = black_root((79132, 105619));
    r.pickup(&mut w, PAPER).unwrap();
    read_paper(&mut w, &mut r);
    at(&mut w, MAYOR);
    talk(&mut w, &mut r, 1009, &[2]);
    assert!(!offered(&w, 33));
    replies(&mut w, &mut r, &[31, 41, 52, 61, 212]);
    assert_eq!(variable(&w, 1001), 1);
    read_paper(&mut w, &mut r);
    talk(&mut w, &mut r, 1009, &[]);
    assert!(!offered(&w, 2) && !offered(&w, 33));
    reply(&mut r, &mut w, 14);
    (w, _) = arrive(&mut w, &mut s, 5070, COURT);
    (w, r) = arrive(&mut w, &mut s, 5000, MAYOR);
    export(&w, &mut s, "Asked too soon");
    talk(&mut w, &mut r, 1009, &[]);
    assert!(!offered(&w, 2) && !offered(&w, 33));
    status(&w, 1000, Status::Accepted);
    status(&w, 1005, Status::Unknown);
}

fn steal(w: &mut InteractiveWorld, r: &mut InventoryReader, script: i32, name: u32) -> String {
    let owner = actors(w, Event::Dialogue, script)[0].key();
    let id = named(w, r, script, 1, name);
    steal_item(w, r, &owner, &id);
    id
}

pub(super) fn steal_item(w: &mut InteractiveWorld, r: &mut InventoryReader, owner: &str, id: &str) {
    w.set_fate(Fate::PickPocket, true).unwrap();
    r.activate_skill(w, 5).unwrap();
    w.select_party_actor(owner, false);
    assert!(r.resolve_targeted_action(w, Duration::ZERO));
    assert!(w.pick_pocket_open(), "{}", w.ability_message());
    let take = r.transfer(w, id, owner, "player", None).unwrap();
    assert_eq!(take["success"], true, "{take}");
    w.close_theft_inventory();
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_tax_theft() {
    let (mut s, mut w, mut r) = black_root(MAYOR);
    export(&w, &mut s, "Pick Pocket");
    let taxes = steal(&mut w, &mut r, 1009, 5601);
    status(&w, 1000, Status::Achieved);
    export(&w, &mut s, "Stolen taxes");
    talk(&mut w, &mut r, 1009, &[12, 141, 231, 241, 251, 261, 271]);
    status(&w, 1005, Status::Unknown);
    finish(&mut w, &mut s, &taxes, true);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_direct() {
    let (mut s, mut w, mut r) = black_root(MAYOR);
    let taxes = steal(&mut w, &mut r, 1009, 5601);
    assert!(!w.script_state().global_flag(1000));
    w.cache.inventory.character.base[7] = 9;
    skill(&mut w, 11, 2);
    finish(&mut w, &mut s, &taxes, false);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_mayor_death() {
    let (mut s, mut w, mut r) = black_root(MAYOR);
    talk(&mut w, &mut r, 1009, &[2, 31, 41, 52, 61, 211, 222, 81, 91]);
    let taxes = loot(&mut w, &mut r, 1009, 5601);
    status(&w, 1005, Status::Botched);
    finish(&mut w, &mut s, &taxes, false);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_detected() {
    let (s, _, _) = black_root(MAYOR);
    let mut data = serde_json::to_value(&s).unwrap();
    data["objects"]["skill_random"] = 1630.into();
    let (mut w, mut r) = restore(&serde_json::from_value(data).unwrap());
    let mayor = actors(&w, Event::Dialogue, 1009)[0];
    let key = mayor.key();
    let taxes = named(&mut w, &mut r, 1009, 1, 5601);
    r.activate_skill(&mut w, 5).unwrap();
    w.select_party_actor(&key, false);
    assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
    let take = r.transfer(&mut w, &taxes, &key, "player", None).unwrap();
    assert_eq!(take["success"], false);
    assert_eq!(take["detected"], true);
    assert!(!w.pick_pocket_open());
    assert!(w.cache.inventory.combat.opposing_player(mayor));
    assert_eq!(named(&mut w, &mut r, 1009, 1, 5601), taxes);
    status(&w, 1000, Status::Accepted);
    let guards = actors(&w, Event::Dying, 1018);
    assert!(!guards.is_empty());
    r.tick_combat(&mut w, Duration::ZERO);
    assert!(w.cache.inventory.combat.opposing_player(mayor));
    assert!(
        guards
            .iter()
            .all(|&id| !w.cache.inventory.combat.opposing_player(id))
    );
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_guards() {
    let (mut s, mut w, mut r) = black_root(MAYOR);
    // Count effective placed Dying handlers, including prototype inheritance.
    let mut prototypes = mobile::population::Prototypes::default();
    let mut placed = std::collections::BTreeSet::new();
    for path in mobile::population::paths(r.resources(), &w.map) {
        let (_, bytes) = crate::content::read_bounded(
            r.resources(),
            &path,
            crate::prototype::MAX_PROTOTYPE_BYTES,
        )
        .unwrap();
        let obj = crate::sector::objects::decode_instance(&bytes).unwrap();
        if obj.category != 16 {
            continue;
        }
        let p = prototypes.get(r.resources(), &obj).unwrap();
        let f = mobile::population::Effective::new(&obj, Some(&p)).appearance;
        if f.dying.is_some_and(|(id, _)| id == 1018) {
            placed.insert(obj.id);
        }
    }
    let guards = actors(&w, Event::Dying, 1018);
    assert_eq!(placed.len(), 5);
    assert_eq!(
        guards
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>(),
        placed
    );
    for &id in &guards {
        r.script_kill(&mut w, id, Duration::ZERO).unwrap();
    }
    assert_eq!(variable(&w, 1003), 5);
    talk(&mut w, &mut r, 1009, &[]);
    assert!(!offered(&w, 10));
    reply(&mut r, &mut w, 14);
    // The mayor counts deaths, not distinct guards. Try a sixth death
    // through the original spell instead of setting the variable.
    let id = guards[0];
    let key = w.actor_order(id).unwrap();
    let (x, y) = w.cache.npc(key).unwrap().1;
    at(&mut w, (x + 1, y));
    let key = w.actor_order(id).unwrap();
    let impact = cast(&mut w, &mut r, key, "Resurrect");
    assert!(w.corpse_tile(id).is_none(), "{}", w.ability.message);
    r.script_kill(&mut w, id, impact).unwrap();
    assert_eq!(variable(&w, 1003), 6);
    at(&mut w, MAYOR);
    let taxes = named(&mut w, &mut r, 1009, 1, 5601);
    export(&w, &mut s, "No guards");
    talk(&mut w, &mut r, 1009, &[10, 201, 191]);
    finish(&mut w, &mut s, &taxes, true);
}

pub(super) fn cast(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    key: WorldOrder,
    name: &str,
) -> Duration {
    w.cache.inventory.character.fatigue_damage = 0;
    let spell = w
        .player_command(
            r.resources(),
            crate::developer::PlayerCommand::LearnSpell(name.into()),
        )
        .unwrap();
    let spell = spell["spell"].as_u64().unwrap() as usize;
    w.ability.request = Some((abilities::Aim::Object(key), abilities::Method::Spell(spell)));
    r.resolve_targeted_action(w, Duration::ZERO);
    let impact = w
        .ability
        .casting
        .unwrap_or_else(|| panic!("{}", w.ability.message))
        .2;
    w.advance_effects(impact);
    w.advance_player(impact, None);
    r.resolve_targeted_action(w, impact);
    let now = w.game_second;
    r.tick_magick(w, now, impact);
    let done = impact + Duration::from_secs(15);
    r.tick_magick(w, now + 120, done);
    done
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_low_intelligence() {
    let mut s = checkpoint(MAGE);
    let (mut w, mut r) = restore(&s);
    w.cache.inventory.character.base[4] = 4;
    talk(&mut w, &mut r, 1000, &[218, 221, 224, 227]);
    status(&w, 1000, Status::Accepted);
    (w, r) = arrive(&mut w, &mut s, 5000, MAYOR);
    talk(&mut w, &mut r, 1009, &[7, 362]);
    let taxes = steal(&mut w, &mut r, 1009, 5601);
    status(&w, 1000, Status::Achieved);
    (w, r) = arrive(&mut w, &mut s, 5070, COURT);
    export(&w, &mut s, "Low Intelligence");
    let gold = w.inventory_counters()[0];
    let before = w.character_statistics().base;
    talk(&mut w, &mut r, 1000, &[234, 239]);
    status(&w, 1000, Status::Completed);
    assert_eq!(named(&mut w, &mut r, 1000, 1, 5601), taxes);
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(w.character_statistics().base[19], before[19] + 50);
    assert_eq!(w.inventory_counters()[0], gold);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_cash() {
    for (ranks, offer, deal, cost, payment) in [(3, 98, 106, 200, 100), (4, 100, 108, 150, 200)] {
        let (mut s, mut w, mut r, taxes) = assignment();
        w.cache.inventory.character.base[7] = 15;
        w.cache.inventory.character.base[6] = 18;
        skill(&mut w, 9, ranks);
        let gold = w.inventory_counters()[0];
        talk(
            &mut w,
            &mut r,
            1010,
            &[3, 9, 25, 46, 72, 75, offer, deal, 112],
        );
        assert_eq!(w.inventory_counters()[0], gold - cost);
        at(&mut w, MAYOR);
        if ranks == 4 {
            export(&w, &mut s, "Cash");
        }
        talk(&mut w, &mut r, 1009, &[4, 102]);
        assert_eq!(offered(&w, 432), ranks == 4);
        replies(
            &mut w,
            &mut r,
            if ranks == 4 { &[432, 461] } else { &[431, 443] },
        );
        status(&w, 1005, Status::Completed);
        status(&w, 1000, Status::Accepted);
        assert_eq!(w.inventory_counters()[0], gold - cost + payment);
        talk(&mut w, &mut r, 1009, &[]);
        assert!(!offered(&w, 4) && !offered(&w, 2));
        reply(&mut r, &mut w, 14);
        assert!(!w.script_state().global_flag(1000));
        assert_eq!(steal(&mut w, &mut r, 1009, 5601), taxes);
        finish(&mut w, &mut s, &taxes, false);
    }
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_late_dagger() {
    // Completing 1000 by theft doesn't close the mayor's independent job.
    // His later gift instruction must not fabricate another case.
    let (mut s, mut w, mut r, taxes) = assignment();
    talk(&mut w, &mut r, 1010, &[3, 9, 25, 46, 72, 75, 95, 102, 112]);
    at(&mut w, MAYOR);
    assert_eq!(steal(&mut w, &mut r, 1009, 5601), taxes);
    w = finish(&mut w, &mut s, &taxes, false);
    w.cache.inventory.character.base[7] = 15;
    (w, r) = arrive(&mut w, &mut s, 5000, MAYOR);
    let before = w.character_statistics().base;
    let gold = w.inventory_counters()[0];
    let mayor = actors(&w, Event::Dialogue, 1009)[0].key();
    talk(&mut w, &mut r, 1009, &[4, 103, 341, 111]);
    let reaction = w.npc_reaction(&mayor).unwrap();
    reply(&mut r, &mut w, 122);
    assert_eq!(w.npc_reaction(&mayor), Some(reaction));
    replies(&mut w, &mut r, &[351, 131]);
    status(&w, 1000, Status::Completed);
    status(&w, 1005, Status::Completed);
    assert!(w.script_state().global_flag(1000));
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    let facts = w.dialogue_inventory(r.resources(), &mayor, None).unwrap();
    assert_eq!(facts.dialogue_item_side(5601), None);
    talk(&mut w, &mut r, 1009, &[]);
    assert!(!offered(&w, 4) && !offered(&w, 12));
    reply(&mut r, &mut w, 14);
    (w, r) = arrive(&mut w, &mut s, 5070, COURT);
    assert_eq!(named(&mut w, &mut r, 1000, 1, 5601), taxes);
    talk(&mut w, &mut r, 1000, &[306, 411, 421]);
    assert_eq!(w.inventory_counters()[0], gold);
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_early_dagger() {
    let mut s = checkpoint(TOWN);
    let (mut w, mut r) = restore(&s);
    at(&mut w, THIEF);
    let dagger = steal(&mut w, &mut r, 1010, 2002);
    at(&mut w, MAYOR);
    talk(&mut w, &mut r, 1009, &[]);
    assert!(!offered(&w, 4));
    replies(&mut w, &mut r, &[9, 401, 411]);
    status(&w, 1005, Status::Unknown);
    (w, r) = arrive(&mut w, &mut s, 5070, COURT);
    talk(&mut w, &mut r, 1000, &[4, 39, 52]);
    (w, r) = arrive(&mut w, &mut s, 5000, MAYOR);
    let taxes = named(&mut w, &mut r, 1009, 1, 5601);
    talk(
        &mut w,
        &mut r,
        1009,
        &[2, 31, 41, 52, 61, 211, 222, 84, 101, 111, 121, 131],
    );
    assert_eq!(named(&mut w, &mut r, 1009, 1, 2002), dagger);
    status(&w, 1005, Status::Completed);
    finish(&mut w, &mut s, &taxes, true);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_dante() {
    let (mut s, mut w, _) = black_root(PRIEST);
    // Sold Your Soul caps effective alignment at -200. Reload after
    // changing background so the character rules are rebuilt.
    w.cache.inventory.character.background = 0;
    w.cache.inventory.character.base[7] = 12;
    w.cache.inventory.character.base[19] = 0;
    skill(&mut w, 11, 2);
    snapshot(&w, &mut s);
    let (mut w, mut r) = restore(&s);
    export(&w, &mut s, "Dante");
    meet_dante(&mut w, &mut r);
    replies(&mut w, &mut r, &[21, 35, 161, 141]);
    assert!(w.script_state().following(DANTE));
    at(&mut w, MAYOR);
    let taxes = steal(&mut w, &mut r, 1009, 5601);
    (w, r) = arrive(&mut w, &mut s, 5070, COURT);
    export(&w, &mut s, "With Dante");
    dante_handover(&mut w, &mut r, true);
    assert_eq!(named(&mut w, &mut r, 1000, 1, 5601), taxes);
    export(&w, &mut s, "Dante dismissed");
}

fn dante_handover(w: &mut InteractiveWorld, r: &mut InventoryReader, bargain: bool) {
    let before = w.character_statistics().base;
    let gold = w.inventory_counters()[0];
    let reps = w.script_state().reputations.clone();
    talk(w, r, 1000, &[351]);
    assert_eq!(variable(w, 1004), 1);
    assert!(r.present_script_speech(w));
    let due = w.script_state().next_call().unwrap();
    r.tick_script_calls(w, due);
    assert!(r.present_script_speech(w));
    replies(w, r, &[304, 432]);
    assert!(!offered(w, 110) && !offered(w, 112));
    replies(
        w,
        r,
        if bargain {
            &[113, 391, 381]
        } else {
            &[111, 381]
        },
    );
    assert!(r.present_script_speech(w), "{}", w.heartbeat_report());
    reply(r, w, 331);
    assert!(r.present_script_speech(w));
    reply(r, w, 402);
    assert!(!w.script_state().following(DANTE));
    status(w, 1000, Status::Completed);
    assert_eq!(w.character_statistics().base[18], before[18] + 800);
    assert_eq!(w.character_statistics().base[19], before[19] + 50);
    assert_eq!(
        w.inventory_counters()[0],
        gold + if bargain { 275 } else { 200 }
    );
    assert_eq!(w.character_statistics().base[20], before[20]);
    assert_eq!(w.script_state().reputations, reps);
    assert!(!w.script_state().global_flag(1000));
}

pub(super) fn rejected(w: &mut InteractiveWorld, r: &mut InventoryReader, line: i32, error: &str) {
    let index = w
        .conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .position(|row| row.id == Some(line))
        .unwrap();
    assert!(!r.choose_dialogue_response(w, index));
    let result = w.dialogue_diagnostic();
    assert_eq!(result["last_result"]["error"], error);
    assert_eq!(result["last_result"]["writes_committed"], false);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_recruitment() {
    let (mut s, mut w, mut r) = black_root(PRIEST);
    let candidate = w
        .dialogue_inventory(r.resources(), DANTE, None)
        .unwrap()
        .candidate
        .unwrap();
    assert_eq!((candidate.level, candidate.alignment), (12, 350));
    assert_eq!(candidate.packet.unwrap()[5..=8], [15, 2001, 410, 2]);
    meet_dante(&mut w, &mut r);
    replies(&mut w, &mut r, &[21, 35]);
    reply(&mut r, &mut w, 161);
    let turn = &w.conversation().unwrap().turn;
    assert_eq!(turn.line, 12016);
    assert!(!turn.text.is_empty() && turn.responses.len() == 1);
    assert!(!w.script_state().following(DANTE));
    assert!(r.choose_dialogue_response(&mut w, 0));
    reply(&mut r, &mut w, 209);
    // Take the separate "not at present" reply to unlock the later offer.
    (w, r) = restore(&s);
    meet_dante(&mut w, &mut r);
    replies(&mut w, &mut r, &[21, 35, 163]);
    w.cache.inventory.character.background = 0;
    w.cache.inventory.character.base[19] = 0;
    w.cache.inventory.character.base[7] = 5;
    snapshot(&w, &mut s);
    (w, r) = restore(&s);
    talk(&mut w, &mut r, 1013, &[]);
    reply(&mut r, &mut w, 5);
    assert_eq!(w.conversation().unwrap().turn.line, 12026);
    assert!(r.choose_dialogue_response(&mut w, 0));
    reply(&mut r, &mut w, 209);
    assert!(!w.script_state().following(DANTE));
    w.cache.inventory.character.base[7] = 12;
    w.cache.inventory.character.base[27] = 6;
    snapshot(&w, &mut s);
    (w, r) = restore(&s);
    talk(&mut w, &mut r, 1013, &[5, 141]);
    assert!(w.script_state().following(DANTE));
    talk(&mut w, &mut r, 1013, &[222, 315]);
    assert!(!w.script_state().following(DANTE));
    talk(&mut w, &mut r, 1013, &[256, 271]);
    assert!(w.script_state().following(DANTE));
    talk(&mut w, &mut r, 1013, &[222, 313]);
    assert!(!w.script_state().following(DANTE));
    at(&mut w, MAYOR);
    let taxes = steal(&mut w, &mut r, 1009, 5601);
    w = finish(&mut w, &mut s, &taxes, false);
    (w, r) = arrive(&mut w, &mut s, 5000, PRIEST);
    talk(&mut w, &mut r, 1013, &[222, 314, 271]);
    assert!(w.script_state().following(DANTE));
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_mentioned() {
    let mut s = checkpoint(MAGE);
    let (mut w, mut r) = restore(&s);
    talk(&mut w, &mut r, 1000, &[4, 40]);
    w.cache.inventory.character.background = 0;
    w.cache.inventory.character.base[19] = 0;
    w.cache.inventory.character.base[7] = 15;
    (w, _) = arrive(&mut w, &mut s, 5000, PRIEST);
    snapshot(&w, &mut s);
    for high in [false, true] {
        (w, r) = restore(&s);
        if high {
            skill(&mut w, 11, 4);
        }
        meet_dante(&mut w, &mut r);
        replies(&mut w, &mut r, &[21, 33, 51, 63]);
        assert_eq!(offered(&w, 72), high);
        assert_eq!(offered(&w, 73), !high);
        replies(&mut w, &mut r, if high { &[72, 81] } else { &[73, 91, 81] });
        status(
            &w,
            1000,
            if high {
                Status::Accepted
            } else {
                Status::Mentioned
            },
        );
        assert!(w.script_state().following(DANTE));
    }
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_regicide() {
    let s = checkpoint(JOB);
    let (mut w, mut r) = restore(&s);
    let king = actors(&w, Event::Dialogue, 1000)[0];
    let reps = w.script_state().reputations.clone();
    r.script_kill(&mut w, king, Duration::ZERO).unwrap();
    status(&w, 1000, Status::Botched);
    assert!(w.script_state().global_flag(2686));
    assert!(w.script_state().has_reputation(1067));
    assert_ne!(w.script_state().reputations, reps);
}

fn destroy(w: &mut InteractiveWorld, r: &mut InventoryReader, item: &str, quest: i32) {
    destroy_item(w, r, item);
    assert_eq!(
        w.script_state().quests.status(quest, true),
        Some(Status::Accepted)
    );
    status(w, quest, Status::Accepted);
}

pub(super) fn destroy_item(w: &mut InteractiveWorld, r: &mut InventoryReader, item: &str) {
    let tile = w.player_map_position().unwrap().0;
    let target = inventory::parse_id(item).unwrap();
    for _ in 0..2 {
        let key = w
            .cache
            .ordered
            .iter()
            .find_map(|row| {
                matches!(w.cache.target(row.key)?.action, Action::Pickup(id) if id == target)
                    .then_some(row.key)
            })
            .unwrap();
        r.ground_item_impact(w, key, 999);
        at(w, tile);
    }
    let report = w.inspect_item_owner(r.resources(), item).unwrap();
    assert_eq!(report["current"]["kind"], "consumed");
    assert!(r.pickup(w, item).is_err());
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_lost_statue() {
    let (_, mut w, mut r, _) = assignment();
    talk(&mut w, &mut r, 1010, &[3, 9, 25, 48, 79, 62, 66]);
    at(&mut w, WIZARD);
    let key = chest_key(&w);
    r.damage_structure(&mut w, key, 999, Actor::Player).unwrap();
    destroy(&mut w, &mut r, STATUE, 1006);
    at(&mut w, THIEF);
    talk(&mut w, &mut r, 1010, &[]);
    assert!(!offered(&w, 130));
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_lost_poison() {
    let (_, mut w, mut r, _) = assignment();
    talk(&mut w, &mut r, 1010, &[3, 9, 25, 48, 80, 83, 89]);
    at(&mut w, SHOP);
    let poison = steal(&mut w, &mut r, 1012, 3611);
    r.drop_item(&mut w, &poison).unwrap();
    destroy(&mut w, &mut r, &poison, 1007);
    at(&mut w, THIEF);
    talk(&mut w, &mut r, 1010, &[]);
    assert!(!offered(&w, 129));
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_lost_dagger() {
    let (mut s, mut w, mut r, taxes) = assignment();
    let dagger = steal(&mut w, &mut r, 1010, 2002);
    r.drop_item(&mut w, &dagger).unwrap();
    destroy(&mut w, &mut r, &dagger, 1005);
    at(&mut w, MAYOR);
    talk(&mut w, &mut r, 1009, &[]);
    assert!(!offered(&w, 4));
    reply(&mut r, &mut w, 14);
    w.player_command(
        r.resources(),
        crate::developer::PlayerCommand::AddFatePoints(1),
    )
    .unwrap();
    assert_eq!(steal(&mut w, &mut r, 1009, 5601), taxes);
    finish(&mut w, &mut s, &taxes, false);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_early_poison() {
    let (mut s, mut w, mut r, taxes) = assignment();
    at(&mut w, SHOP);
    let poison = steal(&mut w, &mut r, 1012, 3611);
    at(&mut w, THIEF);
    talk(&mut w, &mut r, 1010, &[3, 9, 25, 48, 80, 83, 90, 171, 148]);
    status(&w, 1007, Status::Mentioned);
    status(&w, 1005, Status::Achieved);
    assert_eq!(named(&mut w, &mut r, 1010, 1, 3611), poison);
    return_dagger(&mut w, &mut r, &mut s, &taxes, false);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_early_statue() {
    let (_, mut w, mut r, _) = assignment();
    at(&mut w, WIZARD);
    let key = chest_key(&w);
    r.damage_structure(&mut w, key, 999, Actor::Player).unwrap();
    r.pickup(&mut w, STATUE).unwrap();
    at(&mut w, THIEF);
    talk(&mut w, &mut r, 1010, &[3, 9, 25, 48, 79, 62, 67]);
    // D1010.67 sets lf9 but 172 tests the unknown "l9" condition.
    assert!(!offered(&w, 172));
    reply(&mut r, &mut w, 173);
    status(&w, 1006, Status::Mentioned);
    assert_eq!(named(&mut w, &mut r, 1010, 0, 5604), STATUE);
    talk(&mut w, &mut r, 1010, &[153, 50, 79, 62, 66]);
    exchange(&mut w, &mut r, 1006, STATUE);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_wizard() {
    let (mut s, mut w, mut r, taxes) = assignment();
    talk(&mut w, &mut r, 1010, &[3, 9, 25, 48, 79, 62, 66]);
    at(&mut w, (70287, 92094));
    let id = actors(&w, Event::Dialogue, 1011)[0];
    let tile = w.cache.npc(w.actor_order(id).unwrap()).unwrap().1;
    at(&mut w, (tile.0 + 1, tile.1));
    talk(&mut w, &mut r, 1011, &[2, 6, 10, 15]);
    at(&mut w, THIEF);
    talk(&mut w, &mut r, 1010, &[134]);
    let thief = actors(&w, Event::Dialogue, 1010)[0];
    assert!(w.cache.inventory.combat.opposing_player(thief));
    loot(&mut w, &mut r, 1010, 2002);
    status(&w, 1006, Status::Botched);
    return_dagger(&mut w, &mut r, &mut s, &taxes, false);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_switch() {
    let (mut s, mut w, mut r, taxes) = assignment();
    talk(&mut w, &mut r, 1010, &[3, 9, 25, 48, 80, 83, 89]);
    let gold = w.inventory_counters()[0];
    w.adjust_player_gold(r.resources(), 299 - i64::try_from(gold).unwrap())
        .unwrap();
    talk(&mut w, &mut r, 1010, &[136]);
    assert!(!offered(&w, 95));
    replies(&mut w, &mut r, &[96, 115]);
    assert_eq!(w.inventory_counters()[0], 299);
    w.adjust_player_gold(r.resources(), 1).unwrap();
    let key = actors(&w, Event::Dialogue, 1010)[0].key();
    let before = crash_site::items(&mut w, &mut r, &key, 1);
    talk(&mut w, &mut r, 1010, &[136, 95, 102, 112]);
    assert_eq!(w.inventory_counters()[0], 0);
    status(&w, 1007, Status::Accepted);
    status(&w, 1006, Status::Unknown);
    let after = crash_site::items(&mut w, &mut r, &key, 0);
    let goods: Vec<_> = before.iter().filter(|(name, _)| *name == 5602).collect();
    assert_eq!(goods.len(), 3);
    assert!(goods.iter().all(|i| after.contains(i)));
    return_dagger(&mut w, &mut r, &mut s, &taxes, false);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_early_taxes() {
    let mut s = checkpoint(MAGE);
    let (mut w, _) = restore(&s);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, MAYOR);
    let taxes = steal(&mut w, &mut r, 1009, 5601);
    status(&w, 1000, Status::Unknown);
    talk(&mut w, &mut r, 1009, &[12, 141, 231, 241, 251, 261, 271]);
    status(&w, 1000, Status::Achieved);
    (w, r) = arrive(&mut w, &mut s, 5070, COURT);
    talk(&mut w, &mut r, 1000, &[4, 39, 52]);
    status(&w, 1000, Status::Achieved);
    talk(&mut w, &mut r, 1000, &[304, 432, 112, 411, 421]);
    status(&w, 1000, Status::Completed);
    assert_eq!(named(&mut w, &mut r, 1000, 1, 5601), taxes);
}

#[test]
#[ignore = "requires installed UAP and isolated Praetor saves"]
fn installed_m163_bad_reaction() {
    let (mut s, mut w, mut r) = black_root(MAYOR);
    let taxes = steal(&mut w, &mut r, 1009, 5601);
    (w, r) = arrive(&mut w, &mut s, 5070, COURT);
    let king = actors(&w, Event::Dialogue, 1000)[0].key();
    // Same spell refusal as the M105 entry regression. Each refusal
    // lowers Praetor's reaction by five.
    w.cache.inventory.character.spell_flags |= 0x40000;
    for _ in 0..20 {
        if w.npc_reaction(&king).unwrap() < 20 {
            break;
        }
        talk(&mut w, &mut r, 1000, &[]);
        assert!(r.present_script_speech(&mut w));
    }
    w.cache.inventory.character.spell_flags &= !0x40000;
    assert!(w.npc_reaction(&king).unwrap() < 20);
    let gold = w.inventory_counters()[0];
    export(&w, &mut s, "Bad reaction");
    talk(&mut w, &mut r, 1000, &[317, 112, 411, 421]);
    status(&w, 1000, Status::Completed);
    assert_eq!(w.inventory_counters()[0], gold - 500 + 200);
    assert_eq!(named(&mut w, &mut r, 1000, 0, 5601), taxes);
}

#[test]
#[ignore = "requires M163 exports from a previous test process"]
fn installed_reload_m163() {
    let slots = save::Store::user().unwrap().slots().unwrap();
    for label in [
        "Editorial",
        "Asked too soon",
        "Virgil has the paper",
        "Stolen taxes",
        "Return to Praetor",
        "Bad reaction",
        "Paid",
        "With Dante",
        "Dante dismissed",
    ] {
        let name = format!("M163 - {label}");
        let slot = slots
            .iter()
            .find(|slot| slot.metadata.as_ref().is_ok_and(|m| m.name == name))
            .unwrap_or_else(|| panic!("Missing {name}"));
        let s = checkpoint(&slot.id);
        let (mut w, mut r) = restore(&s);
        match label {
            "Editorial" | "Virgil has the paper" => {
                talk(&mut w, &mut r, 1009, &[2, 33, 151, 161]);
                if label == "Editorial" {
                    reply(&mut r, &mut w, 171);
                    status(&w, 1000, Status::Accepted);
                    assert!(!w.script_state().global_flag(1000));
                } else {
                    replies(&mut w, &mut r, &[172, 181, 191]);
                    status(&w, 1000, Status::Achieved);
                }
                status(&w, 1005, Status::Unknown);
            }
            "Asked too soon" => {
                talk(&mut w, &mut r, 1009, &[]);
                assert!(!offered(&w, 2));
            }
            "Stolen taxes" => {
                talk(&mut w, &mut r, 1009, &[12, 141, 231, 241, 251, 261, 271]);
                assert!(w.script_state().global_flag(1000));
                talk(&mut w, &mut r, 1009, &[]);
                assert!(!offered(&w, 12) && !offered(&w, 2));
            }
            "Return to Praetor" => {
                assert!(w.script_state().global_flag(1000));
                status(&w, 1005, Status::Completed);
                status(&w, 1000, Status::Achieved);
                talk(&mut w, &mut r, 1000, &[304, 432, 112, 411, 421]);
                status(&w, 1000, Status::Completed);
            }
            "Bad reaction" => {
                let gold = i64::try_from(w.inventory_counters()[0]).unwrap();
                w.adjust_player_gold(r.resources(), 499 - gold).unwrap();
                let king = actors(&w, Event::Dialogue, 1000)[0];
                talk(&mut w, &mut r, 1000, &[317]);
                status(&w, 1000, Status::Achieved);
                assert_eq!(w.inventory_counters()[0], 499);
                assert!(w.cache.inventory.combat.opposing_player(king));
            }
            "Paid" => {
                status(&w, 1000, Status::Completed);
                let before = w.inventory_counters();
                let xp = w.character_statistics().base[18];
                talk(&mut w, &mut r, 1000, &[306, 411, 421]);
                assert_eq!(w.inventory_counters(), before);
                assert_eq!(w.character_statistics().base[18], xp);
                assert_eq!(
                    named(&mut w, &mut r, 1000, 1, 5601),
                    "2:c67c009364a85046b141d88c8a65336f"
                );
                assert!(!w.script_state().global_flag(1000));
            }
            "With Dante" => {
                assert!(w.script_state().following(DANTE));
                status(&w, 1000, Status::Achieved);
                dante_handover(&mut w, &mut r, false);
            }
            "Dante dismissed" => {
                status(&w, 1000, Status::Completed);
                assert!(!w.script_state().following(DANTE));
                assert_eq!(variable(&w, 1004), 1);
                talk(&mut w, &mut r, 1000, &[306, 411, 421]);
            }
            _ => unreachable!(),
        }
    }
}
