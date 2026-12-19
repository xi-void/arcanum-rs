use super::*;
use crate::content::{
    quest::Status,
    script::Slot,
    travel::{Clock, starting_hour},
};
use npc::tests::{actors, reply};

const VIRGIL: &str = "2:a09dcd637a15d4118f1d00e02920220c";
const PRESTON: &str = "2:b82c1dc3080bd4118f1d00e02920220c";
const PASSPORT: &str = "2:e15ad0723e15d4118f1d00e02920220c";
const MATCHBOOK: &str = "2:870a0cfbc658ac40949f01c8e4c7dae1";
const ISAAC: &str = "2:39ebe998f113d4118f1d00e02920220c";
const WILHEMINA: &str = "2:dd753c8fb655d4118f1d00a0cc6511c6";
const AGENT: &str = "2:5f34ca2e741b5b469e702fb1c5aff1bf";
const HAND: &str = "2:1e97ac78e379d4118f1d00a0cc6511c6";
const PILOT: &str = "2:06775d283bbf764da47e36bbdbb06ba2";
const SIZE: (u32, u32) = (1280, 720);
const EXIT: &str = "000000000000000018f20f471748b70b000c79160000000f";
const MERIK: &str = "2:8e0bbc5e56b7a9459a0f482eda09f693";

mod passenger;

pub(super) fn export(w: &InteractiveWorld, state: &mut save::State, label: &str) {
    if std::env::var("ARCANUM_M160_EXPORT").as_deref() == Ok("1") {
        snapshot(w, state);
        state.camera_offset = None;
        pit::write_playtest(state, &format!("M160 - {label}"), None);
    }
}

pub(super) fn opening(elf: bool) -> (InteractiveWorld, InventoryReader, save::State) {
    let mut vfs = Vfs::from_game(
        std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
        crate::vfs::Policy::Ce,
    )
    .unwrap();
    let catalog = CreationCatalog::load(&mut vfs).unwrap();
    let hour = starting_hour(&mut vfs).unwrap();
    let (name, race, sex, background, portrait) = if elf {
        ("Raethrys Telvanni", 2, 0, 61, 1006)
    } else {
        ("Esquire", 0, 1, 76, 1005)
    };
    let (mut build, _) = InventoryReader::new(vfs)
        .creation_preview(&catalog, None, race, sex, background, portrait)
        .unwrap();
    build.set_name(name.into());
    let (mut w, camera, r) = npc::tests::prepare_player("5000", None, None, Some(&build));
    w.start_player().unwrap();
    w.prepare(&camera, SIZE, (0, 0)).unwrap();
    let clock = Clock::new(hour);
    w.set_game_hour(hour);
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    w.update_ability_time(clock.game_second(Duration::ZERO));
    let state = save::State {
        map: w.map.clone(),
        tile: w.player_map_position().unwrap().0,
        facing: w.player_facing().unwrap(),
        clock: clock.for_save(Duration::ZERO),
        objects: w.save_objects(),
        scripts: w.script_state().clone(),
        doors: Default::default(),
        discovered: [2].into(),
        explored: Default::default(),
        camera_offset: None,
        interrupted_travel: None,
        town_notes: Default::default(),
    };
    assert_eq!(state.tile, (92958, 82592));
    (w, r, state)
}

fn advance(w: &mut InteractiveWorld, r: &mut InventoryReader, step: u64) {
    let now = Duration::from_millis(step * 500);
    w.advance_effects(now);
    r.tick_heartbeats(w, now, SIZE);
    r.tick_combat(w, now);
    r.tick_tile_scripts(w);
    r.present_script_speech(w);
}

#[test]
#[ignore = "requires installed UAP and isolated altarpasswordinventory"]
fn installed_m164_scripted_and_ordinary_examination() {
    let s = save::Store::user()
        .unwrap()
        .load("000000000000000018f216ee54b9f5cd000ca77200000000")
        .unwrap();
    let (mut w, mut r) = tulla::restore(&s);
    let (allow, passport) = r.hovered_item_script(&mut w, Some(PASSPORT));
    let passport = passport.unwrap();
    assert!(!allow && passport.contains("Preston Radcliffe"));
    assert_eq!(passport.kind, FeedbackKind::PrintLine(6));
    assert!(Arc::ptr_eq(
        &passport,
        &r.hovered_item_script(&mut w, Some(PASSPORT)).1.unwrap()
    ));
    assert_eq!(r.hovered_item_script(&mut w, Some(MATCHBOOK)), (true, None));
    let pack = r.contents(&w, None).unwrap();
    let book = &pack
        .entries
        .iter()
        .find(|i| i.id == MATCHBOOK)
        .unwrap()
        .examination;
    assert_eq!(book.name, "Matchbook from The Roseborough Inn");
    assert_eq!(book.weight, "Weight: 2 stone");
    assert_eq!(
        book.icon.as_ref().unwrap().source.virtual_path,
        "art/interface/levelupicon.art"
    );
    let ring = items(&mut w, &mut r, VIRGIL, 0)
        .into_iter()
        .find(|(n, _)| *n == 2804)
        .unwrap()
        .1;
    let (allow, ring) = r.hovered_item_script(&mut w, Some(&ring));
    let ring = ring.unwrap();
    assert!(!allow && ring.contains("P. Schuyler and Sons"));
    assert_eq!(ring.kind, FeedbackKind::PrintLine(6));
    assert_eq!(r.hovered_item_script(&mut w, None), (true, None));

    w.cache.hover = w
        .cache
        .ordered
        .iter()
        .find(|row| {
            w.cache
                .structure(row.key)
                .and_then(|s| s.fields.examine)
                .is_some_and(|(id, _)| id == 1238)
        })
        .map(|row| row.key);
    assert!(w.cache.hover.is_some() && r.examined_object(&mut w).is_none());
    assert_eq!(w.feedback().kind, FeedbackKind::Examine(6));
    assert!(w.ability_message().contains("wings of fire"));
    assert!(w.script_state().global_flag(2128) && w.script_state().rumors.contains_key(&2012));
    let camera = w.region.camera(s.tile).unwrap();
    w.update_hover(None, SIZE, &camera, Duration::ZERO, Some(&mut r));
    assert!(w.ability_message().is_empty());
}

#[test]
#[ignore = "requires installed UAP"]
fn installed_m164_scout_and_spells() {
    use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};
    let (w, r, mut s) = opening(true);
    let scout = w
        .cache
        .ordered
        .iter()
        .find_map(|row| {
            let (npc, tile) = w.cache.npc(row.key)?;
            (r.npc_name(npc, false) == "Kite Scout").then_some((npc.id, tile))
        })
        .expect("Kite Scout near the wreck");
    let (id, (x, y)) = scout;
    s.tile = (x + 1, y);
    let (mut w, mut r) = tulla::restore(&s);
    let key = w.actor_order(id).unwrap();
    pickable_frame(&w, key);
    w.player_command(r.resources(), PlayerCommand::LearnAllSpells)
        .unwrap();
    for (i, spell) in [55, 60, 15, 22, 71, 1].into_iter().enumerate() {
        r.assign_hotkey(&mut w, i, Some(HotkeyAbility::Spell(spell)), None)
            .unwrap();
    }
    let weapon = w
        .player_command(
            r.resources(),
            PlayerCommand::AddItem(SerializedPrototypeId(6117), 1),
        )
        .unwrap();
    let bow = weapon["items"][0].as_str().unwrap();
    w.player_command(
        r.resources(),
        PlayerCommand::AddItem(SerializedPrototypeId(7058), 20),
    )
    .unwrap();
    for ranged in [false, true] {
        if ranged {
            r.change_equipment(
                &mut w,
                crate::content::character::EquipmentSlot::Weapon,
                Some(bow),
                None,
            )
            .unwrap();
        }
        for (turn_based, fast_turn_based) in [(true, false), (true, true), (false, false)] {
            assert!(w.set_combat_mode(CombatMode {
                turn_based,
                fast_turn_based
            }));
            w.toggle_combat();
            w.cache.hover = Some(key);
            let npc = r.examined_npc(&mut w).unwrap();
            assert_eq!(npc.name, "Kite Scout");
            let hint = npc.combat_hint.unwrap();
            assert!(
                !hint.range && !hint.blocked && hint.percent <= 100,
                "{hint:?}"
            );
            assert!(npc.icon.is_none() && npc.vitals.is_some());
            w.toggle_combat();
            w.cache.hover = Some(key);
            assert!(r.examined_npc(&mut w).unwrap().combat_hint.is_none());
            w.cache.hover = None;
            assert!(r.examined_npc(&mut w).is_none());
        }
    }
    w.set_turn_based(true);
    w.toggle_combat();
    snapshot(&w, &mut s);
    if std::env::var("ARCANUM_M164_EXPORT").as_deref() == Ok("1") {
        pit::write_playtest(&s, "M164 - Scout and spells", None);
    }
    let store = save::Store::user().unwrap();
    if let Some(slot) = store.slots().unwrap().into_iter().find(|slot| {
        slot.metadata
            .as_ref()
            .is_ok_and(|m| m.name == "M164 - Scout and spells")
    }) {
        s = store.load(&slot.id).unwrap();
    }
    let (mut w, mut r) = tulla::restore(&s);
    w.cache.hover = w.actor_order(id);
    assert!(r.examined_npc(&mut w).unwrap().combat_hint.is_some());
    assert_eq!(
        w.hotkeys()[0],
        Some(Hotkey::Ability(HotkeyAbility::Spell(55)))
    );
    w.cache.inventory.character.mastery = Some(3);
    let buff = w.learned_spell_info(15).unwrap();
    assert_eq!((buff.fatigue, buff.upkeep), (2, Some((1, 20))));
    w.cache.inventory.character.base[27] = 1;
    let buff = w.learned_spell_info(15).unwrap();
    assert_eq!((buff.fatigue, buff.upkeep), (5, Some((2, 20))));
}

#[test]
#[ignore = "requires installed UAP and M160 exit choice"]
fn installed_m160_hostile_handoff() {
    let mut s = save::Store::user().unwrap().load(EXIT).unwrap();
    let (mut w, mut r) = tulla::restore(&s);
    walk(&mut w, &mut r, (92964, 82670), &mut 0);
    let mut step = 10;
    for (script, response) in [
        (1714, 5),
        (1715, 2),
        (1715, 7),
        (1715, 16),
        (1714, 33),
        (1714, 36),
        (1714, 41),
        (1714, 46),
        (1714, 51),
    ] {
        for _ in 0..80 {
            step += 1;
            let now = Duration::from_millis(step * 500);
            w.advance_effects(now);
            r.tick_tile_scripts(&mut w);
            r.present_script_speech(&mut w);
            r.tick_heartbeats(&mut w, now, SIZE);
            r.tick_combat(&mut w, now);
            if w.conversation().is_some() {
                break;
            }
        }
        let session = w.conversation().unwrap();
        assert_eq!(
            session.script_id(),
            script,
            "expected response {response}, line {}",
            session.turn.line
        );
        reply(&mut r, &mut w, response);
    }
    assert!(agent_flag(&w, 1) && !agent_flag(&w, 4));
    assert!(w.script_state().global_flag(1045));
    assert!(
        [2320, 2322]
            .into_iter()
            .all(|i| w.script_state().global_flag(i))
    );
    assert!(!w.script_state().global_flag(2323) && !w.script_state().global_flag(2324));
    for _ in 0..10 {
        step += 1;
        advance(&mut w, &mut r, step);
        assert!(
            w.conversation().is_none(),
            "repeated {:?}",
            w.conversation().map(|d| (d.script_id(), d.turn.line))
        );
    }
    assert!(w.combat_blocks_travel());
    snapshot(&w, &mut s);
    (w, r) = tulla::restore(&s);
    advance(&mut w, &mut r, 0);
    assert!(w.conversation().is_none() && w.combat_blocks_travel());
    let id = inventory::parse_id(AGENT).unwrap();
    w.cache.inventory.character.base[0] = 20;
    defeat(&mut w, &mut r, id, 10);
    assert!(w.script_state().global_flag(2324));
    let second = w.script_state().game_second;
    r.tick_script_calls(&mut w, second + 24);
    expect_dialogue(&mut w, &mut r, 25, 1780);
    lines(&mut w, &mut r, &[2, 6]);
    let at = w.corpse_tile(id);
    (w, r) = relocate_party(&mut w, &mut s, (92964, 82669));
    advance(&mut w, &mut r, 0);
    assert_eq!(w.corpse_tile(id), at);
    assert!(w.conversation().is_none() && !w.script_state().global_flag(2323));
}

#[test]
#[ignore = "requires installed UAP and M160 pre-dialogue save"]
fn installed_m160_passenger_activation() {
    let s = save::Store::user()
        .unwrap()
        .load("000000000000000018f20f32c7c482b4000c791600000003")
        .unwrap();
    let (mut w, mut r) = tulla::restore(&s);
    let id = inventory::parse_id(MERIK).unwrap();
    assert_eq!(s.tile, (92958, 82592));
    assert_eq!(w.corpse_tile(id), None);
    let clock = Clock::from_save(s.clock);
    passenger::pulse(&mut w, &mut r, &clock, Duration::ZERO);
    assert_eq!(w.corpse_tile(id), Some((92957, 82632)));
    let saved = serde_json::to_value(w.save_objects()).unwrap();
    assert_eq!(
        saved["magick"]["actors"][MERIK]["decay_at"],
        clock.game_second(Duration::ZERO) + 86400
    );
    assert!(w.active_npc(AGENT).is_err());
}

fn expect_dialogue(w: &mut InteractiveWorld, r: &mut InventoryReader, start: u64, script: i32) {
    for step in start..start + 90 {
        advance(w, r, step);
        if let Some(session) = w.conversation() {
            assert_eq!(session.script_id(), script);
            return;
        }
    }
    panic!(
        "expected {script}: {} {}",
        w.heartbeat_report(),
        w.ability_message()
    );
}

fn relocate_party(
    w: &mut InteractiveWorld,
    s: &mut save::State,
    tile: Tile,
) -> (InteractiveWorld, InventoryReader) {
    let mut clock = Clock::from_save(s.clock);
    pit::arrive(
        w,
        s,
        &mut clock,
        Destination {
            map: Some(5000),
            tile,
        },
    )
}

#[test]
#[ignore = "requires installed UAP and isolated crash site gnome corpse"]
fn installed_m160_radcliffe_checkpoint() {
    let s = save::Store::user()
        .unwrap()
        .load("000000000000000018f13caf2d61e7cf0007c92400000000")
        .unwrap();
    let (mut w, mut r) = tulla::restore(&s);
    let key = w.active_npc(PRESTON).unwrap();
    check_pickable_frame(&w, key, "art/unique_npc/ghmst/ghmstxah.art");
    w.cache.hover = Some(key);
    let hover = r.examined_npc(&mut w).unwrap();
    assert_eq!(hover.name, "Preston Radcliffe");
    assert!(hover.dead);
    pillar::approach(&mut w, &mut r, key);
    assert_eq!(w.take_container_request().as_deref(), Some(PRESTON));
    let loot = items(&mut w, &mut r, PRESTON, 1);
    assert_eq!(loot, [(5701, PASSPORT.into()), (5671, MATCHBOOK.into())]);
    let view = r.contents(&w, Some(PRESTON)).unwrap();
    let book = view.entries.iter().find(|i| i.id == MATCHBOOK).unwrap();
    assert_eq!(book.name, "Matchbook from The Roseborough Inn");
    let original = w.inspect_item_owner(r.resources(), MATCHBOOK).unwrap();
    for (name, id) in loot {
        r.transfer(&mut w, &id, PRESTON, "player", None).unwrap();
        assert!(items(&mut w, &mut r, PRESTON, 0).contains(&(name, id)));
    }
    let carried = w.inspect_item_owner(r.resources(), MATCHBOOK).unwrap();
    for field in [
        "id",
        "prototype",
        "original",
        "instance_source",
        "item_statistics",
    ] {
        assert_eq!(original[field], carried[field]);
    }
    assert!(items(&mut w, &mut r, PRESTON, 1).is_empty());
}

#[test]
#[ignore = "requires installed UAP"]
fn installed_m160_virgil_waiting_at_wreck() {
    let (mut w, mut r, mut s) = opening(false);
    r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
    lines(&mut w, &mut r, &[4, 10, 16, 20, 25, 31, 33, 53, 372]);
    (w, r) = relocate_party(&mut w, &mut s, (92914, 82555));
    r.issue_follower_order(&mut w, VIRGIL, 5).unwrap();
    snapshot(&w, &mut s);
    (w, r) = tulla::restore(&s);
    assert!(w.script_state().followers[VIRGIL].waiting);
    walk(&mut w, &mut r, (92914, 82549), &mut 0);
    for i in 10..25 {
        advance(&mut w, &mut r, i);
    }
    assert!(w.conversation().is_none() && !w.script_state().global_flag(2304));
    let key = w.active_npc(PILOT).unwrap();
    pillar::approach(&mut w, &mut r, key);
    assert_eq!(w.take_container_request().as_deref(), Some(PILOT));
    r.take_all(&mut w, PILOT).unwrap();
    assert!(items(&mut w, &mut r, PILOT, 0).iter().any(|i| i.0 == 2807));
    let key = w.active_npc(VIRGIL).unwrap();
    pillar::approach(&mut w, &mut r, key);
    lines(&mut w, &mut r, &[392, 519]);
    assert!(w.script_state().following(VIRGIL));
    walk(&mut w, &mut r, (92914, 82549), &mut 70);
    expect_dialogue(&mut w, &mut r, 80, 1696);
    assert!(!w.script_state().rumors.contains_key(&2015));
    lines(&mut w, &mut r, &[2, 7, 15, 18]);
}

#[test]
#[ignore = "requires installed UAP"]
fn installed_m160_virgil_discoveries_and_departure() {
    let (mut w, mut r, mut s) = opening(false);
    r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
    assert_eq!(w.conversation().unwrap().script_id(), 1324);
    lines(&mut w, &mut r, &[4, 10, 16, 20, 25, 31, 33, 53, 372]);
    assert!(w.script_state().following(VIRGIL));
    (w, r) = relocate_party(&mut w, &mut s, (92914, 82555));
    export(&w, &mut s, "Esquire - aircraft");
    walk(&mut w, &mut r, (92914, 82549), &mut 0);
    expect_dialogue(&mut w, &mut r, 10, 1696);
    lines(&mut w, &mut r, &[2, 7, 15, 18]);
    assert!(w.script_state().global_flag(2304));
    (w, r) = relocate_party(&mut w, &mut s, (92964, 82655));
    export(&w, &mut s, "Esquire - shrine");
    let shrine = w
        .cache
        .ordered
        .iter()
        .find(|row| {
            w.cache
                .structure(row.key)
                .and_then(|s| s.fields.examine)
                .is_some_and(|(id, _)| id == 1238)
        })
        .unwrap()
        .key;
    w.cache.hover = Some(shrine);
    assert!(r.examined_object(&mut w).is_none());
    assert!(
        w.ability_message().contains("wings of fire"),
        "{}",
        w.ability_message()
    );
    assert!(w.script_state().global_flag(2128) && w.script_state().rumors.contains_key(&2012));
    walk(&mut w, &mut r, (92964, 82662), &mut 0);
    expect_dialogue(&mut w, &mut r, 10, 1777);
    lines(&mut w, &mut r, &[2, 7]);
    assert!(w.script_state().global_flag(2348) && w.script_state().rumors.contains_key(&2127));
    walk(&mut w, &mut r, (92964, 82669), &mut 110);
    export(&w, &mut s, "Esquire - exit choice");
    assert!(!w.script_state().global_flag(2320));
    walk(&mut w, &mut r, (92964, 82670), &mut 130);
    expect_dialogue(&mut w, &mut r, 140, 1714);
    assert!(w.script_state().global_flag(2322));
    lines(
        &mut w,
        &mut r,
        &[3, 2, 6, 12, 101, 20, 106, 24, 111, 28, 116, 32, 36, 40],
    );
    assert!(agent_flag(&w, 1) && agent_flag(&w, 4));
    assert!(w.script_state().global_flag(2323));
    assert!(w.script_state().rumors.contains_key(&2177));
    for step in 240..330 {
        advance(&mut w, &mut r, step);
        if w.active_npc(AGENT).is_err() {
            break;
        }
    }
    assert!(
        w.cache.inventory.magick.decayed(AGENT),
        "{}",
        w.heartbeat_report()
    );
    assert!(!w.script_state().global_flag(2324));
    let mut atlas = crate::content::map_atlas::Atlas::load(r.resources()).unwrap();
    assert!(!atlas.travel_available_from(0, 5000, w.player_map_position().unwrap().1));
    walk(&mut w, &mut r, (92964, 82696), &mut 340);
    assert!(atlas.travel_available_from(0, 5000, w.player_map_position().unwrap().1));
    assert!(w.script_state().marked_areas.contains(&1));
    expect_dialogue(&mut w, &mut r, 380, 1324);
    assert_eq!(w.conversation().unwrap().turn.line, 250);
    check_hint(&w);
    reply(&mut r, &mut w, 252);
    assert!(w.conversation().is_none() && !w.take_world_map_request());
    assert!(w.script_state().global_flag(2380));
    atlas.discovered.extend(&s.discovered);
    atlas.select(2, r.resources()).unwrap();
    let crash = atlas.destination.unwrap();
    assert!(crash.sector_available);
    snapshot(&w, &mut s);
    (w, _) = tulla::restore(&s);
    (w, _) = relocate_party(&mut w, &mut s, crash.tile);
    assert_eq!(w.player_map_position().unwrap().1, 2);
    assert!(w.script_state().following(VIRGIL));
    (w, r) = relocate_party(&mut w, &mut s, (92964, 82669));
    walk(&mut w, &mut r, (92964, 82670), &mut 0);
    for step in 10..25 {
        advance(&mut w, &mut r, step);
    }
    assert!(w.conversation().is_none() && w.cache.inventory.magick.decayed(AGENT));
    assert!(
        [2320, 2322, 2323]
            .into_iter()
            .all(|i| w.script_state().global_flag(i))
    );
    assert!(!w.script_state().global_flag(2324));
}

fn check_hint(w: &InteractiveWorld) {
    let responses = &w.conversation().unwrap().turn.responses;
    assert_eq!(
        responses.iter().map(|r| r.id).collect::<Vec<_>>(),
        [Some(251), Some(252)]
    );
    assert_eq!(responses[0].text.trim(), "[begin WorldMap]");
    assert!(responses.iter().all(|r| r.available));
}

#[test]
#[ignore = "requires installed UAP and M160 exit choice"]
fn installed_m160_map_hint() {
    let mut s = save::Store::user().unwrap().load(EXIT).unwrap();
    let (mut original, mut reader) = tulla::restore(&s);
    walk(&mut original, &mut reader, (92964, 82670), &mut 0);
    expect_dialogue(&mut original, &mut reader, 10, 1714);
    lines(
        &mut original,
        &mut reader,
        &[3, 2, 6, 12, 101, 20, 106, 24, 111, 28, 116, 32, 36, 40],
    );
    for step in 110..200 {
        advance(&mut original, &mut reader, step);
        if original.active_npc(AGENT).is_err() {
            break;
        }
    }
    assert!(original.script_state().global_flag(2323));
    assert!(original.cache.inventory.magick.decayed(AGENT));
    let (mut w, mut r) = (original, reader);
    assert!(!w.script_state().global_flag(2380));
    export(&w, &mut s, "World map hint");
    walk(&mut w, &mut r, (92964, 82696), &mut 220);
    expect_dialogue(&mut w, &mut r, 270, 1324);
    check_hint(&w);
    assert!(!w.take_world_map_request());
    reply(&mut r, &mut w, 251);
    assert!(w.conversation().is_none() && w.take_world_map_request());
    assert!(!w.take_world_map_request());
    assert!(w.script_state().global_flag(2380));
    (w, r) = relocate_party(&mut w, &mut s, (92964, 82685));
    walk(&mut w, &mut r, (92964, 82696), &mut 0);
    for step in 20..45 {
        advance(&mut w, &mut r, step);
    }
    assert!(w.conversation().is_none() && !w.take_world_map_request());
}

fn lines(w: &mut InteractiveWorld, r: &mut InventoryReader, ids: &[i32]) {
    for &id in ids {
        // A speaker handoff can first call an attached SCR and then start
        // the dialogue it queues on the next frame.
        for _ in 0..3 {
            if w.conversation().is_some() || !r.present_script_speech(w) {
                break;
            }
        }
        assert!(
            w.conversation().is_some(),
            "reply {id}: {} {}",
            w.ability_message(),
            w.dialogue_diagnostic()
        );
        reply(r, w, id);
    }
}

pub(super) fn items(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    actor: &str,
    owner: u8,
) -> Vec<(u32, String)> {
    w.dialogue_inventory(r.resources(), actor, None)
        .unwrap()
        .items
        .into_iter()
        .filter_map(|(side, name, id)| (side == owner).then_some((name, id)))
        .collect()
}

#[test]
#[ignore = "requires installed UAP"]
fn installed_m160_virgil_and_passengers() {
    let (mut w, mut r, mut s) = opening(true);
    export(&w, &mut s, "Raethrys - Virgil");
    let passengers: Vec<_> = w
        .cache
        .active_actors
        .iter()
        .filter_map(|(&k, &id)| {
            let (npc, tile) = w.cache.npc(k)?;
            let f = mobile::population::Effective::new(&npc.instance(), npc.prototype.as_deref())
                .appearance;
            (f.heartbeat?.iter().any(|&(n, _)| n == 1781)
                && tile.0.abs_diff(92958).max(tile.1.abs_diff(82592)) <= 30)
                .then_some((id, tile))
        })
        .collect();
    assert!(!passengers.is_empty());
    r.tick_tile_scripts(&mut w);
    r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
    for (actor, at, proto) in [
        (PRESTON, (92959, 82592), 17198),
        (ISAAC, (92942, 82586), 17088),
        (WILHEMINA, (92939, 82609), 17099),
    ] {
        let key = w.active_npc(actor).unwrap();
        let (n, tile) = w.cache.npc(key).unwrap();
        let f =
            mobile::population::Effective::new(&n.instance(), n.prototype.as_deref()).appearance;
        if actor == PRESTON {
            let obj = n.instance();
            assert_eq!(
                obj.field(22).and_then(|v| v.scalar()).or(n
                    .prototype
                    .as_ref()
                    .unwrap()
                    .defaults
                    .description),
                Some(30105)
            );
            assert_eq!(obj.field(28).unwrap().scalar(), Some(32000));
            assert_eq!(f.structure.examine.unwrap().0, 1382);
        }
        assert_eq!(
            (tile, n.prototype_id, f.flags, w.corpse_tile(n.id)),
            (at, proto, Some(0x4434), Some(at))
        );
        assert!(!w.cache.ordered[w.cache.raster_index(key).unwrap()].hidden);
    }
    w.advance_effects(Duration::from_secs(8));
    for &(id, tile) in &passengers {
        assert_eq!(w.corpse_tile(id), Some(tile));
    }
    let key = w.active_npc(PRESTON).unwrap();
    assert_eq!(
        items(&mut w, &mut r, PRESTON, 1),
        [(5701, PASSPORT.into()), (5671, MATCHBOOK.into())]
    );
    check_pickable_frame(&w, key, "art/unique_npc/ghmst/ghmstxah.art");
    let turn = &w
        .conversation()
        .unwrap_or_else(|| panic!("{}", w.heartbeat_report()))
        .turn;
    assert_eq!(
        (turn.line, turn.speech_script, turn.speech_id),
        (1, Some(1324), Some(1))
    );
    assert!(w.take_sounds().any(
        |s| matches!(s,SoundEvent::Dialogue(Some(path)) if path=="sound/speech/01324/v1_m.mp3")
    ));
    assert_eq!(
        w.script_state().quests.status(1010, false),
        Some(Status::Accepted)
    );
    assert!(
        items(&mut w, &mut r, VIRGIL, 0)
            .iter()
            .any(|(n, _)| *n == 2804)
    );
    lines(
        &mut w,
        &mut r,
        &[2, 10, 16, 20, 26, 31, 33, 39, 79, 115, 118, 122, 212],
    );
    assert!(!w.script_state().following(VIRGIL));
    r.talk_to_actor(&mut w, VIRGIL).unwrap();
    assert_eq!(w.conversation().unwrap().turn.line, 235);
    reply(&mut r, &mut w, 236);
    assert!(w.script_state().following(VIRGIL));
    export(&w, &mut s, "Raethrys - Preston");
    let mut retained = Vec::new();
    for (actor, name) in [(PRESTON, 5701), (ISAAC, 5607), (WILHEMINA, 5242)] {
        let key = w.active_npc(actor).unwrap();
        pillar::approach(&mut w, &mut r, key);
        assert_eq!(w.take_container_request().as_deref(), Some(actor));
        let loot = items(&mut w, &mut r, actor, 1);
        let item = &loot.iter().find(|i| i.0 == name).unwrap().1;
        if actor == PRESTON {
            r.take_all(&mut w, actor).unwrap();
            assert!(!w.script_state().global_flag(2130));
        } else {
            r.transfer(&mut w, item, actor, "player", None).unwrap();
        }
        assert!(r.transfer(&mut w, item, actor, "player", None).is_err());
        let (default, description) = r.examine_selected_item(&mut w, item).unwrap();
        match actor {
            PRESTON => {
                assert!(
                    !default
                        && description
                            .unwrap()
                            .contains("This passport is for a man named Preston Radcliffe.")
                );
                assert!(w.script_state().global_flag(2130));
                assert_eq!(
                    w.script_state().last_item_event.as_ref().unwrap()["attachment"]["script"],
                    1327
                );
                assert_eq!(
                    r.examine_selected_item(&mut w, &loot[1].1).unwrap(),
                    (true, None)
                );
            }
            ISAAC => assert!(!default && description.unwrap().contains("damaged")),
            _ => {
                assert!(default && !w.script_state().global_flag(2346));
                r.use_backpack_item(&mut w, item, true).unwrap();
                assert!(w.script_state().global_flag(2346));
            }
        }
        retained.extend(loot.into_iter().filter(|(n, _)| *n != 5600));
    }
    let pc = items(&mut w, &mut r, VIRGIL, 0);
    let ring = pc.iter().find(|(n, _)| *n == 2804).unwrap().clone();
    let (default, description) = r.examine_selected_item(&mut w, &ring.1).unwrap();
    assert!(!default && description.unwrap().contains("P. Schuyler and Sons"));
    retained.push(ring);
    export(&w, &mut s, "Raethrys - passenger evidence");
    let mut clock = Clock::from_save(s.clock);
    (w, _) = pit::arrive(
        &mut w,
        &mut s,
        &mut clock,
        Destination {
            map: Some(5078),
            tile: (2087, 2018),
        },
    );
    let temp = save::Store::temporary();
    save_at(&w, &mut s, &temp, "Passengers looted");
    (w, _) = tulla::restore(&temp.load("auto").unwrap());
    std::fs::remove_dir_all(temp.directory()).unwrap();
    (w, r) = relocate_party(&mut w, &mut s, (92960, 82592));
    for (id, tile) in passengers {
        assert_eq!(w.corpse_tile(id), Some(tile));
    }
    r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
    assert!(
        w.heartbeat_report()["recent"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["script"] != 1781)
    );
    let pack = items(&mut w, &mut r, VIRGIL, 0);
    for item in retained {
        assert_eq!(pack.iter().filter(|i| **i == item).count(), 1);
    }
    assert!(items(&mut w, &mut r, PRESTON, 1).is_empty());
    assert_eq!(
        w.corpse_tile(inventory::parse_id(PRESTON).unwrap()),
        Some((92959, 82592))
    );
    assert!(pack.contains(&(5671, MATCHBOOK.into())));
    assert!(w.script_state().following(VIRGIL));
    assert_eq!(w.script_state().story_state, 0);
    assert_eq!(
        w.script_state().quests.status(1010, false),
        Some(Status::Accepted)
    );
    assert!(w.script_state().global_flag(2130) && w.script_state().global_flag(2346));
}

#[test]
#[ignore = "requires installed UAP"]
fn installed_m160_virgil_intelligence() {
    let (mut w, mut r, mut s) = opening(false);
    export(&w, &mut s, "Esquire - Virgil");
    w.cache.inventory.character.base[4] -= w.character_statistics().attributes[4] - 4;
    assert!(w.character_statistics().speech_intelligence <= 4);
    r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
    lines(&mut w, &mut r, &[5, 12, 221, 223, 227, 230]);
    assert!(!w.script_state().following(VIRGIL));
    assert!(w.script_state().rumors.contains_key(&2126));
    r.talk_to_actor(&mut w, VIRGIL).unwrap();
    reply(&mut r, &mut w, 237);
    assert!(w.script_state().following(VIRGIL));
    (w, r) = relocate_party(&mut w, &mut s, (92964, 82669));
    walk(&mut w, &mut r, (92964, 82670), &mut 0);
    expect_dialogue(&mut w, &mut r, 10, 1714);
    lines(&mut w, &mut r, &[9, 3, 9, 17, 34, 15, 21, 64]);
    assert!(agent_flag(&w, 1));
    assert!(w.script_state().global_flag(1045));
    assert!(w.script_state().rumors.contains_key(&2176));
    assert!(!w.script_state().global_flag(2323));
    r.script_kill(
        &mut w,
        inventory::parse_id(AGENT).unwrap(),
        Duration::from_secs(60),
    )
    .unwrap();
    assert!(w.script_state().global_flag(2324), "{}", w.combat_report());
    let second = w.script_state().game_second;
    r.tick_script_calls(&mut w, second + 24);
    expect_dialogue(&mut w, &mut r, 130, 1780);
    assert!(w.script_state().global_flag(2349));
    lines(&mut w, &mut r, &[3, 7]);
}

fn agent_flag(w: &InteractiveWorld, index: i32) -> bool {
    let a = Attachment {
        owner: AGENT.into(),
        event: Event::Dialogue,
        script: 1714,
        initial: Default::default(),
    };
    w.script_state().read(&a, Slot::LocalFlag(index)) == Some(1)
}

#[test]
#[ignore = "requires installed UAP"]
fn installed_m160_exit_agent() {
    let (mut w, mut r) = placed_scene(5000, (92964, 82669));
    for step in 0..10 {
        advance(&mut w, &mut r, step);
    }
    assert!(!w.script_state().global_flag(2320));
    assert!(w.active_npc(AGENT).is_err() && !w.cache.inventory.magick.decayed(AGENT));
    walk(&mut w, &mut r, (92964, 82670), &mut 0);
    assert!(w.script_state().global_flag(2320));
    expect_dialogue(&mut w, &mut r, 5, 1714);
    let agent = inventory::parse_id(AGENT).unwrap();
    assert_eq!(actors(&w, Event::Dialogue, 1714), [agent]);
    let (n, at) = w.cache.npc(w.active_npc(AGENT).unwrap()).unwrap();
    assert_eq!((n.prototype_id, n.initially_off), (17144, true));
    assert!(at.1.abs_diff(82670) <= 4);
    assert_eq!(w.script_state().standpoints[AGENT], [Some(at); 2]);
    assert!(!w.script_state().marked_areas.contains(&1));
    assert!(!w.script_state().global_flag(2380));
    assert!(
        w.script_state().global_flag(2322),
        "{}",
        w.heartbeat_report()
    );
    lines(&mut w, &mut r, &[6, 36, 41, 46, 51]);
    assert!(w.script_state().global_flag(1045));
    assert!(agent_flag(&w, 1) && !agent_flag(&w, 4));
    w.cache.inventory.character.base[0] = 20;
    defeat(&mut w, &mut r, agent, 50);
    assert!(w.script_state().global_flag(2324), "{}", w.combat_report());
    assert_eq!(items(&mut w, &mut r, AGENT, 1), [(2807, HAND.into())]);
    w.advance_effects(Duration::from_secs(60));
    let key = w.active_npc(AGENT).unwrap();
    pillar::approach(&mut w, &mut r, key);
    assert_eq!(w.take_container_request().as_deref(), Some(AGENT));
    r.transfer(&mut w, HAND, AGENT, "player", None).unwrap();
    assert!(items(&mut w, &mut r, AGENT, 0).contains(&(2807, HAND.into())));
}

pub(super) fn defeat(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    id: crate::sector::objects::OriginalId,
    second: u64,
) -> i32 {
    // Apply real player weapon impacts and drain the combat death queue.
    let mut xp = 0;
    for _ in 0..80 {
        let hit = r.equipped_weapon_impact(w, id);
        xp += hit["xp"].as_i64().unwrap() as i32;
        if hit["target_hp"] == 0 {
            break;
        }
    }
    r.tick_combat(w, Duration::from_secs(second));
    assert!(w.corpse_tile(id).is_some());
    xp
}
