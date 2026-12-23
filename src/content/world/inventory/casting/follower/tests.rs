use super::*;
use crate::content::script::{Event, party::Follower};
use crate::content::world::npc::tests::reply;
use crate::content::world::npc::tests::{actors, campaign_at, prepared_scene};
use crate::content::{save, travel::Clock};

mod m171;

const MAGNUS: &str = "000000000000000018f1c70fe6e8dd55000aeba700000000";
const BEFORE: &str = "000000000000000018f1c9543525bf24000aff7900000005";
const KREE: &str = "000000000000000018f1cbaff239b952000b1a9800000000";
const VIRGIL: &str = "2:a09dcd637a15d4118f1d00e02920220c";

fn invite(w: &mut InteractiveWorld, r: &mut InventoryReader) -> String {
    let id = actors(w, Event::Dialogue, 1046)[0].key();
    r.talk_to_actor(w, &id).unwrap();
    // Break off before the separate Virgil etiquette exchange.
    for row in [7, 254, 258, 263, 20] {
        reply(r, w, row);
    }
    r.talk_to_actor(w, &id).unwrap();
    for row in [8, 40, 46, 50, 55, 62, 76, 122, 130, 135, 140, 155, 181, 194] {
        reply(r, w, row);
    }
    id
}

#[test]
#[ignore = "requires installed data and the two isolated Magnus saves"]
fn installed_m170_refusal() {
    for slot in [MAGNUS, BEFORE] {
        let (mut w, mut r, _) = load_slot(slot);
        let pc = w.character_statistics();
        assert!(pc.alignment < 0);
        let id = invite(&mut w, &mut r);
        let turn = &w.conversation().unwrap().turn;
        assert_eq!(turn.voice.as_deref(), Some("sound/speech/01868/v20_m.mp3"));
        assert_eq!(turn.responses[0].text, "[continue]");
        assert_eq!(
            turn.text,
            "No, you're just too damned evil for my tastes..."
        );
        assert_eq!((turn.speech_script, turn.speech_id), (Some(1868), Some(20)));
        assert_eq!(turn.responses.len(), 1);
        assert!(!w.cache.scripts.following(&id));
        assert!(r.choose_dialogue_response(&mut w, 0));
        assert_eq!(w.conversation().unwrap().turn.line, 201);
        reply(&mut r, &mut w, 202);
        assert!(w.conversation().is_none());
        r.talk_to_actor(&mut w, &id).unwrap();
        assert!(!w.cache.scripts.following(&id));
    }
}

#[test]
#[ignore = "requires installed data and the isolated Kree statue save"]
fn installed_m170_sheet() {
    let (mut w, mut r, _) = load_slot(KREE);
    let stats = r.follower_statistics(&w, VIRGIL).unwrap();
    let id = parse_id(VIRGIL).unwrap();
    let gear = &w
        .cache
        .inventory
        .equipment_change(Some(id), EquipmentSlot::Armor)
        .unwrap()
        .item;
    assert_eq!(
        (
            stats.armor_class,
            stats.reaction_adjustment,
            stats.resistance
        ),
        (37, -10, [5, 2, 0, 20, 0])
    );
    assert_eq!(stats.next_level_xp, Some(179300));
    assert_eq!(gear.id.key(), "65535:8f000000000000000000000000000000");
    assert_eq!(w.follower_manual(VIRGIL), Some(false));
    for _ in 0..2 {
        r.talk_to_actor(&mut w, VIRGIL).unwrap();
        reply(&mut r, &mut w, 388);
        reply(&mut r, &mut w, 396);
        assert!(w.conversation().is_none());
        assert_eq!(w.take_follower_sheet_request().as_deref(), Some(VIRGIL));
        assert!(w.take_follower_sheet_request().is_none());
    }
}

fn export(w: &InteractiveWorld, slot: &str, name: &str) {
    if std::env::var("ARCANUM_M170_EXPORT").as_deref() != Ok("1") {
        return;
    }
    use crate::content::world::interaction::tests::{pit::write_playtest, save_at};
    let store = save::Store::user().unwrap();
    assert!(
        store
            .directory()
            .ends_with("m170-playtest/arcanum-rs/saves")
    );
    let mut state = store.load(slot).unwrap();
    state.camera_offset = None;
    let tmp = save::Store::temporary();
    save_at(w, &mut state, &tmp, name);
    std::fs::remove_dir_all(tmp.directory()).unwrap();
    let name = format!("M170 - {name}");
    let old = store
        .slots()
        .unwrap()
        .into_iter()
        .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name));
    write_playtest(&state, &name, old.as_ref().map(|s| s.id.as_str()));
}

fn gain_level(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let pc = w.character_statistics();
    w.cache
        .inventory
        .gain_experience(pc.next_level_xp.unwrap() - pc.base[18]);
    assert_eq!(w.character_statistics().level, pc.level + 1);
    r.advance_followers(w);
}

#[test]
#[ignore = "requires installed data and the isolated Magnus save"]
fn installed_m170_advancement() {
    let (mut w, _, _) = load_slot(MAGNUS);
    w.cache.inventory.character.background = 0;
    w.cache.inventory.character.base[19] = 500;
    w.cache.inventory.character.base[7] = 12;
    let (mut w, mut r) = campaign_at(w.player_map_position().unwrap().0, Some(&w));
    assert_eq!(w.character_statistics().alignment, 500);
    export(&w, MAGNUS, "Eligible");
    let magnus = invite(&mut w, &mut r);
    assert!(
        w.cache.scripts.following(&magnus),
        "{}",
        w.dialogue_diagnostic()
    );
    reply(&mut r, &mut w, 199);
    let companion = r.follower_statistics(&w, &magnus).unwrap();
    assert_eq!((companion.level, companion.aptitude), (8, -22));
    assert_eq!(companion.degrees, [0, 0, 0, 0, 0, 2, 2, 0]);
    assert_eq!(w.follower_manual(&magnus), Some(false));
    w.cache.inventory.character.base[18] = w.character_statistics().next_level_xp.unwrap() - 1;
    export(&w, MAGNUS, "Automatic");
    let before = r.follower_statistics(&w, VIRGIL).unwrap();
    assert_eq!(before.base[21], 0);
    let authored = w.advancement_scheme(Some(VIRGIL));
    w.select_advancement_scheme(Some(VIRGIL), 0).unwrap();
    for _ in 0..4 {
        gain_level(&mut w, &mut r);
    }
    let manual = r.follower_statistics(&w, VIRGIL).unwrap();
    let automatic = r.follower_statistics(&w, &magnus).unwrap();
    assert_eq!((manual.level, manual.base[21]), (25, 5));
    assert_eq!(automatic.level, companion.level + 4);
    assert_eq!(automatic.base[21], 0);
    export(&w, MAGNUS, "Manual");
    let pc = w.character_statistics().base;
    let funds = w.inventory_counters();
    for purchase in [
        Investment::Skill(0),
        Investment::Attribute(0),
        Investment::Health,
        Investment::Fatigue,
        Investment::Degree {
            discipline: 0,
            rank: 1,
        },
        Investment::Spell(55),
    ] {
        w.invest_follower(VIRGIL, purchase, false).unwrap();
        assert!(w.invest_follower(&magnus, purchase, true).is_err());
        w.invest_follower(VIRGIL, purchase, true).unwrap();
        assert_eq!(r.follower_statistics(&w, VIRGIL).unwrap().base, manual.base);
    }
    assert!(
        w.invest_follower(VIRGIL, Investment::Spell(46), false)
            .is_err()
    );
    assert!(
        w.invest_follower(VIRGIL, Investment::Spell(60), true)
            .is_err()
    );
    w.invest_follower(VIRGIL, Investment::Spell(55), false)
        .unwrap();
    for _ in 0..2 {
        w.select_advancement_scheme(Some(VIRGIL), authored).unwrap();
        w.select_advancement_scheme(Some(VIRGIL), 0).unwrap();
        let next = r.follower_statistics(&w, VIRGIL).unwrap();
        assert_eq!((next.base[21], next.colleges[11]), (4, 1));
        assert!(
            w.invest_follower(VIRGIL, Investment::Spell(55), true)
                .is_err()
        );
    }
    assert_eq!(w.character_statistics().base, pc);
    assert_eq!(w.inventory_counters(), funds);
    assert_eq!(
        r.follower_statistics(&w, &magnus).unwrap().base,
        automatic.base
    );
}

#[test]
#[ignore = "requires installed data and the isolated Magnus save"]
fn installed_m170_offense() {
    let (base, _, clock) = load_slot(MAGNUS);
    let tile = base.player_map_position().unwrap().0;
    let virgil = parse_id(VIRGIL).unwrap();
    let foe = actors(&base, Event::Dialogue, 1046)[0];
    for (spell, turn_based) in [(None, true), (Some(55), true), (Some(46), false)] {
        let (mut w, mut r) = campaign_at(tile, Some(&base));
        w.update_ability_time(clock.game_second(Duration::ZERO));
        w.set_combat_mode(combat::CombatMode {
            turn_based,
            fast_turn_based: false,
        });
        if spell.is_some() {
            w.select_advancement_scheme(Some(VIRGIL), 0).unwrap();
        }
        for _ in 0..2 {
            gain_level(&mut w, &mut r);
        }
        if let Some(spell) = spell {
            if spell == 46 {
                w.invest_follower(VIRGIL, Investment::Spell(45), false)
                    .unwrap();
            }
            w.invest_follower(VIRGIL, Investment::Spell(spell), false)
                .unwrap();
            let p = w.cache.inventory.program(spell).unwrap();
            assert!(action::supported(&p), "{p:?}");
            assert_eq!(p.ai["ai_offensive"], 1);
        }
        w.cache.inventory.skill_random = serde_json::from_str("42").unwrap();
        r.engage(&mut w, virgil, true, Some(virgil)).unwrap();
        r.engage(&mut w, foe, false, Some(virgil)).unwrap();
        let before = r.follower_statistics(&w, VIRGIL).unwrap();
        let enemy = r.follower_statistics(&w, &foe.key()).unwrap();
        assert!(before.colleges[12] > 0);
        if let Some(id) = spell {
            export(&w, MAGNUS, if id == 55 { "Harm" } else { "Weaken" });
        } else {
            assert_eq!((before.colleges[9], before.colleges[11]), (0, 0));
        }
        let start = w.combat_report()["ap"].as_i64().unwrap();
        for ms in (0..=1800).step_by(100) {
            tick(&mut w, &mut r, &clock, ms);
            if !spells(&w).is_empty() {
                break;
            }
        }
        let history = spells(&w);
        let Some(spell) = spell else {
            assert!(history.is_empty());
            continue;
        };
        assert_eq!(history.len(), 1, "{}", w.combat_report());
        let cast = &history[0];
        assert_eq!(cast["spell"], spell, "{cast}");
        assert_eq!(cast["caster"], VIRGIL);
        assert_eq!(cast["target"]["mobile"], json!(foe));
        let paid = if spell == 55 { 5 } else { 15 };
        assert_eq!(cast["fatigue_cost"], paid);
        let after = r.follower_statistics(&w, VIRGIL).unwrap();
        assert_eq!(before.current_fatigue - after.current_fatigue, paid);
        assert_eq!(cast["ap_spent"], if turn_based { 4 } else { 0 });
        if turn_based {
            assert_eq!(w.combat_report()["ap"], start - 4);
        }
        let victim = r.follower_statistics(&w, &foe.key()).unwrap();
        if spell == 55 {
            assert!(victim.current_health < enemy.current_health, "{cast}");
        } else {
            assert!(victim.attributes[0] < enemy.attributes[0]);
            assert!(victim.resistance[0] < enemy.resistance[0]);
            let p = w.cache.inventory.program(spell).unwrap();
            for aim in [
                Aim::Player,
                Aim::Object(w.actor_order(virgil).unwrap()),
                Aim::Object(w.actor_order(foe).unwrap()),
            ] {
                let t = r.target(&w, aim).unwrap();
                assert!(!action::accepts_offense(&w, virgil, &t, spell, &p, 12));
            }
            let (mut w, mut r) = campaign_at(tile, Some(&w));
            let run = w
                .cache
                .inventory
                .magick
                .active
                .iter()
                .find(|r| r.spell == spell)
                .unwrap();
            assert_eq!(run.caster, Some(virgil));
            assert_eq!(run.bindings[0].target, Subject::Mobile(foe));
            let due = run.due.unwrap();
            let energy = w.character_statistics().current_fatigue;
            assert!(w.maintained_spells().next().is_none());
            r.dismiss_spell(&mut w, 0, Duration::ZERO);
            r.tick_magick(&mut w, due, Duration::from_secs(10));
            let upkeep = r.follower_statistics(&w, VIRGIL).unwrap();
            assert_eq!(upkeep.current_fatigue, after.current_fatigue - 2);
            assert_eq!(w.character_statistics().current_fatigue, energy);
            assert_eq!(
                r.follower_statistics(&w, &foe.key()).unwrap().attributes,
                victim.attributes
            );
            assert!(spells(&w).is_empty());
            for id in [foe, virgil] {
                let (mut copy, mut reader) = campaign_at(tile, Some(&w));
                let mut actor = reader
                    .target(&copy, Aim::Object(copy.actor_order(id).unwrap()))
                    .unwrap();
                copy.cache
                    .inventory
                    .damage_vital(&mut actor, Channel::Normal, 1000);
                reader.tick_magick(&mut copy, due + 1, Duration::from_secs(11));
                assert!(
                    !copy
                        .cache
                        .inventory
                        .magick
                        .active
                        .iter()
                        .any(|r| r.spell == spell)
                );
            }
        }
    }
}

#[test]
#[ignore = "installed M170 Manual checkpoint and original level tables"]
fn installed_m170_schemes() {
    let store = save::Store::user().unwrap();
    let slots = store.slots().unwrap();
    let manual = slots
        .iter()
        .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == "M170 - Manual"))
        .unwrap();
    let (mut w, mut r, _) = load_slot(&manual.id);
    let magnus = actors(&w, Event::Dialogue, 1046)[0].key();
    let rules = w.progression_rules();
    assert_eq!(rules.scheme_names.len(), 60);
    assert_eq!(rules.scheme_names[&0], "No Scheme");
    assert_eq!(rules.scheme_names[&1], "User Test Scheme");
    assert_eq!(rules.scheme_names[&91], rules.scheme_names[&101]);
    let authored = w.authored_follower_scheme(VIRGIL).unwrap();
    let other = w.advancement_scheme(Some(&magnus));
    assert_eq!((authored, other), (91, 93));
    assert_eq!(w.advancement_scheme(None), 0);
    assert_eq!(w.advancement_scheme(Some(VIRGIL)), 0);
    let initial = r.follower_statistics(&w, VIRGIL).unwrap();
    assert_eq!((initial.base[21], initial.base[4]), (5, 12));
    let pc = w.character_statistics().base;
    let counters = w.inventory_counters();
    for scheme in [1, 66, 101, authored, 0, 1] {
        w.select_advancement_scheme(Some(VIRGIL), scheme).unwrap();
        w.select_advancement_scheme(None, scheme).unwrap();
        assert_eq!(w.advancement_scheme(Some(VIRGIL)), scheme);
        assert_eq!(w.advancement_scheme(None), scheme);
        assert_eq!(w.advancement_scheme(Some(&magnus)), other);
        assert_eq!(w.character_statistics().base, pc);
        assert_eq!(
            r.follower_statistics(&w, VIRGIL).unwrap().base,
            initial.base
        );
        assert_eq!(w.inventory_counters(), counters);
        if scheme == authored {
            assert_eq!(w.cache.inventory.magick.actors[VIRGIL].level_scheme, None);
        }
    }
    for who in [None, Some(VIRGIL)] {
        assert!(w.select_advancement_scheme(who, 49).is_err());
        assert_eq!(w.advancement_scheme(who), 1);
    }
    w.select_advancement_scheme(None, 66).unwrap();
    w.cache.inventory.character.base[18] = w.character_statistics().next_level_xp.unwrap() - 1;
    export(&w, &manual.id, "Schemes");
    let (mut w, mut r) = campaign_at(w.player_map_position().unwrap().0, Some(&w));
    let verify = |w: &mut InteractiveWorld, r: &mut InventoryReader| {
        assert_eq!(w.advancement_scheme(None), 66);
        assert_eq!(w.advancement_scheme(Some(VIRGIL)), 1);
        assert_eq!(w.advancement_scheme(Some(&magnus)), other);
        assert_eq!(w.character_statistics().base[21], pc[21]);
        assert_eq!(r.follower_statistics(w, VIRGIL).unwrap().base, initial.base);
        w.select_advancement_scheme(Some(VIRGIL), 0).unwrap();
        w.select_advancement_scheme(None, 0).unwrap();
        assert_eq!(w.character_statistics().base[21], pc[21]);
        assert_eq!(r.follower_statistics(w, VIRGIL).unwrap().base[21], 5);
        w.select_advancement_scheme(Some(VIRGIL), 1).unwrap();
        w.select_advancement_scheme(None, 66).unwrap();
        gain_level(w, r);
        let after = r.follower_statistics(w, VIRGIL).unwrap();
        assert_eq!((after.level, after.base[4], after.base[21]), (26, 18, 0));
        assert!(w.character_statistics().base[21] < pc[21] + 1);
        let companion = r.follower_statistics(w, &magnus).unwrap();
        assert_eq!((companion.level, companion.base[21]), (13, 0));
    };
    verify(&mut w, &mut r);
    if let Some(slot) = slots.iter().find(|s| {
        s.metadata
            .as_ref()
            .is_ok_and(|m| m.name == "M170 - Schemes")
    }) {
        let (mut saved, mut reader, _) = load_slot(&slot.id);
        verify(&mut saved, &mut reader);
    }
}

#[test]
#[ignore = "reload M170 playtest checkpoints from disk in a separate process"]
fn installed_m170_checkpoints() {
    let slots = save::Store::user().unwrap().slots().unwrap();
    let reload = |name: &str| {
        let slot = slots
            .iter()
            .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name))
            .unwrap();
        load_slot(&slot.id)
    };
    for (name, manual, balance) in [("M170 - Automatic", false, 0), ("M170 - Manual", true, 5)] {
        let (mut w, mut r, _) = reload(name);
        let companion = actors(&w, Event::Dialogue, 1046)[0].key();
        assert_eq!(w.follower_manual(VIRGIL), Some(manual));
        assert_eq!(w.follower_manual(&companion), Some(false));
        let before = r.follower_statistics(&w, VIRGIL).unwrap();
        assert_eq!(before.base[21], balance);
        if !manual {
            assert_eq!(w.character_statistics().base[18], 179299);
            gain_level(&mut w, &mut r);
            let after = r.follower_statistics(&w, VIRGIL).unwrap();
            assert_eq!((after.level, after.base[21]), (before.level + 1, 0));
        } else {
            use crate::content::script::party::Order;
            w.begin_follower_advancement(VIRGIL);
            for flag in [0, 1, 2, 3] {
                let member = w.cache.scripts.followers.get_mut(VIRGIL).unwrap();
                member.dead = flag == 0;
                member.waiting = flag == 1;
                member.scripted = flag == 2;
                member.forced = flag == 3;
                assert_eq!(w.follower_manual(VIRGIL), None);
                assert!(w.select_advancement_scheme(Some(VIRGIL), 1).is_err());
                assert!(
                    w.invest_follower(VIRGIL, Investment::Health, false)
                        .is_err()
                );
            }
            let mut original = w.cache.scripts.followers[VIRGIL].clone();
            original.forced = false;
            w.cache.scripts.order(VIRGIL, Order::Leave, false).unwrap();
            assert_eq!(w.follower_manual(VIRGIL), None);
            w.cache.scripts.followers.insert(VIRGIL.into(), original);
            assert_eq!(w.follower_manual(VIRGIL), Some(true));
            assert_eq!(r.follower_statistics(&w, VIRGIL).unwrap().base, before.base);
        }
    }
    for (name, spell) in [("M170 - Harm", 55), ("M170 - Weaken", 46)] {
        let (mut w, mut r, clock) = reload(name);
        assert_eq!(w.follower_manual(VIRGIL), Some(true));
        assert!(spells(&w).is_empty());
        if spell == 55 {
            // Same learned offensive spell, but a critically wounded ally
            // must still receive the original healing action first.
            let (mut injured, mut reader) =
                campaign_at(w.player_map_position().unwrap().0, Some(&w));
            injured.cache.inventory.character.health_damage =
                injured.character_statistics().max_health as i32 - 5;
            for ms in (0..=1800).step_by(100) {
                tick(&mut injured, &mut reader, &clock, ms);
                if !spells(&injured).is_empty() {
                    break;
                }
            }
            let heal = spells(&injured);
            assert_eq!(heal.len(), 1);
            // SpellList 4104 gives Major Healing medium priority 3.
            // At 5 HP this precedes Minor Healing (light priority 1).
            assert_eq!(heal[0]["spell"], 62);
            assert_eq!(heal[0]["category"], "ai_healingmedium");
            assert_eq!(heal[0]["fatigue_cost"], 20);
            assert_eq!(heal[0]["target"], "player");
            assert_eq!(heal[0]["caster"], VIRGIL);
            assert!(injured.character_statistics().current_health > 5);
        }
        for ms in (0..=1800).step_by(100) {
            tick(&mut w, &mut r, &clock, ms);
            if !spells(&w).is_empty() {
                break;
            }
        }
        let history = spells(&w);
        assert_eq!(history.len(), 1, "{name}: {}", w.combat_report());
        assert_eq!(history[0]["caster"], VIRGIL);
        assert_eq!(history[0]["spell"], spell);
        assert_eq!(history[0]["resisted"], false);
    }
}

fn tick(w: &mut InteractiveWorld, r: &mut InventoryReader, clock: &Clock, ms: u64) {
    let now = Duration::from_millis(ms);
    w.update_ability_time(clock.game_second(now));
    w.advance_effects(now);
    r.tick_combat(w, now);
}

fn spells(w: &InteractiveWorld) -> Vec<Value> {
    w.combat_report()["history"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["event"] == "spell")
        .cloned()
        .collect()
}

fn load_slot(slot: &str) -> (InteractiveWorld, InventoryReader, Clock) {
    let save = save::Store::user().unwrap().load(slot).unwrap();
    let (mut w, cam, r) = prepared_scene(
        &save.map,
        Some(save.tile),
        Some((&save.objects, &save.doors[&save.map], &save.scripts)),
    );
    w.start_placed_player().unwrap();
    w.prepare(&cam, (1280, 720), (0, 0)).unwrap();
    let clock = Clock::from_save(save.clock);
    w.update_ability_time(clock.game_second(Duration::ZERO));
    (w, r, clock)
}

#[test]
#[ignore = "isolated M169 lair and Stout saves"]
fn installed_m169_hostile_actions() {
    let (mut w, mut r, _) = load_slot("000000000000000018f35692e910226d0001130600000007");
    let foes = actors(&w, Event::Dying, 2713);
    let stats = w.character_statistics();
    assert!(stats.attributes[6] >= 20);
    // The regular specialist has an automatic WP save. Expose a susceptible
    // recipient to the same learned-spell selector on a disposable reload.
    let p = w.cache.inventory.program(36).unwrap();
    assert!(action::supported(&p));
    let pc = r.target(&w, Aim::Player).unwrap();
    let caster = r
        .target(
            &w,
            InventoryReader::subject_aim(&w, &Subject::Mobile(foes[0])).unwrap(),
        )
        .unwrap();
    assert!(!action::ai_accepts_spell(
        &p,
        &caster,
        &pc,
        &mut w.cache.inventory.skill_random
    ));
    w.cache.inventory.character.set_base_stat(6, 4).unwrap();
    w.cache.inventory.character.base_resistance[4] -= pc.resistance[4] + 35;
    assert_eq!(
        r.target(&w, Aim::Player)
            .unwrap()
            .magick_resistance(&p, false),
        0
    );
    let mut cast = false;
    for id in foes.iter().cycle().take(80) {
        if r.npc_cast(&mut w, *id, Some(Subject::Player), false, Duration::ZERO) {
            cast = true;
            break;
        }
    }
    assert!(
        cast,
        "{:?} {}",
        caster.stats.as_ref().unwrap().colleges,
        w.combat_report()["history"]
    );
    r.advance_follower_casts(&mut w, Duration::from_secs(8));
    assert_eq!(spells(&w).last().unwrap()["spell"], 36);
    assert!(
        r.target(&w, Aim::Player).unwrap().stunned(),
        "{}",
        w.combat_report()["history"]
    );
    r.tick_magick(&mut w, 10, Duration::from_secs(10));
    r.tick_magick(&mut w, 70, Duration::from_secs(70));
    assert!(!r.target(&w, Aim::Player).unwrap().stunned());

    let (mut w, mut r, _) = load_slot("000000000000000018f356f83729d70c0001172800000005");
    let stout = actors(&w, Event::Dialogue, 1672)[0];
    let before = r.target(&w, Aim::Player).unwrap();
    let mut uses = 0;
    for _ in 0..50 {
        uses +=
            usize::from(r.npc_cast(&mut w, stout, Some(Subject::Player), false, Duration::ZERO));
    }
    assert_eq!(uses, 1, "{}", w.combat_report()["history"]);
    let after = r.target(&w, Aim::Player).unwrap();
    assert_eq!(
        after.poison - before.poison,
        Channel::Poison.after_resistance(290, &before.resistance)
    );
    assert!(
        w.cache
            .inventory
            .state
            .changes
            .values()
            .any(|c| c.item.prototype == 10095 && c.place == Place::Consumed)
    );
}

fn arrive(w: &mut InteractiveWorld, map: &str, tile: Tile) -> (InteractiveWorld, InventoryReader) {
    let (mut arrived, camera, r) = prepared_scene(map, Some(tile), None);
    arrived.start_placed_player().unwrap();
    arrived.prepare(&camera, (1280, 720), (0, 0)).unwrap();
    arrived.inherit_object_state(w);
    (arrived, r)
}

#[test]
#[ignore = "requires installed Exiting scroll, Tarant sewer exit and campaign"]
fn installed_scroll_and_walking_exit_preserve_follower_healing() {
    use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};
    for (walk, slot_var) in [
        (false, "ARCANUM_M110_EXIT_SLOT"),
        (true, "ARCANUM_M110_EXIT_SLOT"),
        (false, "ARCANUM_M110_SLOT"),
        (true, "ARCANUM_M110_SLOT"),
    ] {
        let (mut w, mut r, clock) = if let Ok(slot) = std::env::var(slot_var) {
            load_slot(&slot)
        } else {
            let (mut crash, _) = campaign_at((92960, 82595), None);
            let id = actors(&crash, Event::Dialogue, 1324)[0];
            recruit(&mut crash, id);
            let (w, r) = arrive(&mut crash, "5011", (109, 94));
            (w, r, Clock::from_save((0, 0)))
        };
        if walk {
            // Both saved parties traverse the same ordinary stair interaction.
            (w, r) = arrive(&mut w, "5015", (172, 178));
        }
        let party = r.party_portraits(&w)[0].clone();
        let delta = w
            .cache
            .inventory
            .magick
            .actors
            .get(&party.id)
            .map_or(0, |a| a.cast_again);
        let pc = w.character_statistics();
        let origin = w.map.clone();
        if walk {
            let exit = w
                .cache
                .ordered
                .iter()
                .find_map(|row| {
                    let dest = w.cache.target(row.key)?.action.destination()?;
                    (dest.map == Some(5000) && dest.tile == (62135, 65666)).then_some(row.key)
                })
                .expect("placed Tarant return ladder");
            w.approach_interaction(exit, false);
            for step in 0..40 {
                w.advance_player(Duration::from_millis(step * 500), None);
                r.read_scenery(&mut w);
                if w.transition.is_some() {
                    break;
                }
            }
            assert!(w.transition.is_some(), "{}", w.debug_navigation());
        } else {
            let carried = w
                .cache
                .inventory
                .state
                .changes
                .values()
                .find(|c| c.item.prototype == 11161 && c.place == Place::Owned(Owner::Player))
                .map(|c| c.item.id.key());
            let scroll = carried.unwrap_or_else(|| {
                // The outdoor checkpoint has already consumed its scroll.
                w.player_command(
                    &mut r.vfs,
                    PlayerCommand::AddItem(SerializedPrototypeId(11161), 1),
                )
                .unwrap()["items"][0]
                    .as_str()
                    .unwrap()
                    .to_owned()
            });
            r.use_backpack_item(&mut w, &scroll, false).unwrap();
            r.resolve_targeted_action(&mut w, Duration::ZERO);
            r.resolve_targeted_action(&mut w, Duration::from_secs(2));
            assert_eq!(
                w.cache.inventory.state.changes[&parse_id(&scroll).unwrap()].place,
                Place::Consumed
            );
        }
        let transition = w.take_transition_with_effect();
        eprintln!(
            "{} walk={walk} transition={transition:?}, {}",
            w.map,
            w.ability_message()
        );
        let (dest, _, eye) = transition.expect("authored exit");
        let map = dest.map.map_or(origin, |id| id.to_string());
        (w, r) = arrive(&mut w, &map, dest.tile);
        if let Some(eye) = eye {
            r.present_spell_arrival(&mut w, eye, Duration::ZERO);
        }
        let after = r.party_portraits(&w)[0].clone();
        assert_eq!(
            (&after.id, after.health, after.fatigue),
            (&party.id, party.health, party.fatigue)
        );
        assert_eq!(w.character_statistics().current_health, pc.current_health);
        assert_eq!(
            w.cache
                .inventory
                .magick
                .actors
                .get(&party.id)
                .map_or(0, |a| a.cast_again),
            delta
        );
        assert!(w.cache.inventory.combat.casts.is_empty());
        for ms in (0..=4000).step_by(80) {
            tick(&mut w, &mut r, &clock, ms);
        }
        if pc.current_health * 100 >= pc.max_health * 90 {
            assert!(spells(&w).is_empty());
        } else {
            assert!(
                spells(&w)
                    .iter()
                    .any(|e| e["target"] == "player" && e["resisted"] == false)
            );
        }
    }
}

#[test]
fn healing_failure_estimate_and_saving_throw_use_stored_resistance() {
    let caster = Target::new(Subject::Player, (0, 0), None, Kind::Actor);
    let id = OriginalId {
        kind: 2,
        payload: [1; 16],
    };
    let mut patient = Target::new(Subject::Mobile(id), (0, 1), None, Kind::Actor);
    patient.resistance[4] = 95;
    let mut p = Program::default();
    p.components.push(Component {
        phase: Phase::Begin,
        targets: vec![],
        apply: vec![],
        palette: None,
        spell_flags: 0,
        operation: Operation::Vital {
            heal: true,
            channel: Channel::Normal,
            min: 5,
            max: 30,
            flags: vec![],
        },
    });
    let mut inv = Session::default();
    assert!(action::ai_accepts_spell(
        &p,
        &caster,
        &patient,
        &mut inv.skill_random
    ));
    assert_eq!(
        saving_throw(0, &p, &patient, false, false, &mut inv),
        (true, 0)
    );
    patient.stored_magic_resistance = 37;
    assert!(action::ai_accepts_spell(
        &p,
        &caster,
        &patient,
        &mut inv.skill_random
    ));
    patient.stored_magic_resistance = 38;
    assert!(!action::ai_accepts_spell(
        &p,
        &caster,
        &patient,
        &mut inv.skill_random
    ));
    assert!(action::ai_accepts_spell(
        &p,
        &patient,
        &patient,
        &mut inv.skill_random
    ));
    patient.aptitude = -50;
    assert_eq!(patient.magick_resistance(&p, false), 69);
    p.aggressive = true;
    assert_eq!(patient.magick_resistance(&p, true), 95);
}

fn recruit(w: &mut InteractiveWorld, id: OriginalId) {
    w.cache.scripts.followers.insert(
        id.key(),
        Follower {
            scripted: false,
            leader_level: 1,
            name: 0,
            forced: true,
            dead: false,
            waiting: false,
            orders: Default::default(),
        },
    );
}

#[test]
#[ignore = "requires installed Teleportation, world atlas and Virgil"]
fn installed_worldmap_teleport_keeps_the_party_through_arrival_and_reload() {
    let (mut world, mut reader) = campaign_at((92960, 82595), None);
    let virgil = actors(&world, Event::Dialogue, 1324)[0];
    recruit(&mut world, virgil);
    let order = world.actor_order(virgil).unwrap();
    assert!(
        world
            .party_navigation_tiles()
            .any(|at| at == (order.1.2, order.1.1))
    );
    let initial = reader.party_portraits(&world);
    assert_eq!(initial.len(), 1);
    let mut atlas = crate::content::map_atlas::Atlas::load(&mut reader.vfs).unwrap();
    let tarant = atlas
        .areas
        .values()
        .find(|a| a.name == "Tarant")
        .unwrap()
        .id;
    atlas.discovered.insert(tarant);
    world.cache.inventory.character.base[6] = 18;
    world.cache.inventory.character.base[2] = 20;
    world.cache.inventory.character.colleges[0] = 5;
    world.select_spell(4);
    reader.resolve_targeted_action(&mut world, Duration::ZERO);
    reader.resolve_targeted_action(&mut world, Duration::from_secs(30));
    assert!(world.selecting_spell_destination());
    atlas.select(tarant, &reader.vfs).unwrap();
    let selected = atlas.destination.unwrap();
    world.select_spell_destination(crate::content::jumps::Destination {
        map: Some(selected.map),
        tile: selected.tile,
    });
    let (destination, _) = world.take_transition().unwrap();
    let map = destination.map.unwrap().to_string();
    let (arrived, mut reader) = arrive(&mut world, &map, destination.tile);
    let check = |world: &InteractiveWorld, reader: &mut InventoryReader| {
        assert_eq!(world.player_map_position().unwrap().0, selected.tile);
        let members = reader.party_portraits(world);
        assert_eq!(members.len(), 1);
        assert_eq!(
            (&members[0].id, members[0].health, members[0].fatigue),
            (&initial[0].id, initial[0].health, initial[0].fatigue)
        );
        assert!(InventoryReader::subject_aim(world, &Subject::Mobile(virgil)).is_some());
    };
    check(&arrived, &mut reader);
    let (mut reloaded, mut reader) = campaign_at(destination.tile, Some(&arrived));
    check(&reloaded, &mut reader);
    let mut camera = reloaded.region.camera(destination.tile).unwrap();
    let hd = (1920, 1080);
    camera.pan((8800, -4400), hd);
    let deadline = std::time::Instant::now() + Duration::from_secs(120);
    while !reloaded
        .prepare_view(&camera, hd, crate::camera::Zoom::Quarter, (0, 0))
        .unwrap()
        .ready
    {
        assert!(std::time::Instant::now() < deadline);
        if !reloaded.receive() {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    assert!(reloaded.party_navigation_tiles().next().is_some());
    assert_eq!(
        reloaded
            .cache
            .active_actors
            .values()
            .filter(|&&id| id == virgil)
            .count(),
        1
    );
    check(&reloaded, &mut reader);
}

#[test]
#[ignore = "requires installed campaign"]
fn installed_full_health_party_skips_healing() {
    let (mut w, mut r) = campaign_at((92960, 82595), None);
    let id = actors(&w, Event::Dialogue, 1324)[0];
    recruit(&mut w, id);
    let tile = w.cache.npc(w.actor_order(id).unwrap()).unwrap().1;
    w.cache
        .player
        .as_mut()
        .unwrap()
        .relocate((tile.0 + 1, tile.1));
    let caster = r.follower_statistics(&w, &id.key()).unwrap();
    assert_eq!(caster.current_health, caster.max_health);
    let pc = w.character_statistics();
    assert_eq!(pc.current_health, pc.max_health);
    for tick in 0..=120 {
        let ms = tick * 80;
        w.update_ability_time(ms / 125);
        r.tick_combat(&mut w, Duration::from_millis(ms));
        assert_eq!(
            r.follower_statistics(&w, &id.key())
                .unwrap()
                .current_fatigue,
            caster.current_fatigue
        );
    }
    assert!(
        !w.combat_report()["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["event"] == "spell")
    );
}

#[test]
#[ignore = "requires installed Crash Site, Virgil and Minor Healing ART"]
fn installed_follower_healing_lifecycle() {
    let (mut w, mut r) = campaign_at((92960, 82595), None);
    let id = actors(&w, Event::Dialogue, 1324)[0];
    recruit(&mut w, id);
    let key = w.actor_order(id).unwrap();
    let tile = w.cache.npc(key).unwrap().1;
    let pc = (tile.0 + 4, tile.1);
    w.cache.player.as_mut().unwrap().relocate(pc);
    let max = w.character_statistics().max_health;
    w.cache.inventory.character.health_damage = max as i32 - 1;
    let fatigue = r
        .follower_statistics(&w, &id.key())
        .unwrap()
        .current_fatigue;
    r.tick_combat(&mut w, Duration::ZERO);
    let clock = Clock::from_save((0, 0));
    let cast_key = w.actor_order(id).unwrap();
    assert!(w.cache.effects.contains_key(&(Some(cast_key), 600)));
    for ms in [80, 160] {
        tick(&mut w, &mut r, &clock, ms);
        assert_eq!(w.actor_order(id), Some(cast_key));
        assert!(spells(&w).is_empty());
        assert_eq!(w.character_statistics().current_health, 1);
        assert_eq!(
            r.follower_statistics(&w, &id.key())
                .unwrap()
                .current_fatigue,
            fatigue
        );
    }
    tick(&mut w, &mut r, &clock, 210);
    let paid = spells(&w);
    assert_eq!(paid.len(), 1);
    assert_eq!(paid[0]["target"], "player");
    assert_eq!(paid[0]["fatigue_cost"], 5);
    assert_eq!(w.character_statistics().current_health, 7);
    assert_eq!(w.actor_order(id), Some(cast_key));
    assert!(w.cache.effects.contains_key(&(None, 602)));
    assert_eq!(w.cache.inventory.spell_deadline(), Some(w.game_second + 8));
    tick(&mut w, &mut r, &clock, 320);
    assert_ne!(w.cache.npc(w.actor_order(id).unwrap()).unwrap().1, tile);
    for ms in (400..=8000).step_by(80) {
        tick(&mut w, &mut r, &clock, ms);
    }
    let paid = spells(&w);
    assert_eq!(paid.len(), 5);
    assert_eq!(w.character_statistics().current_health, max);
    assert!(paid.windows(2).all(
        |e| e[1]["game_second"].as_u64().unwrap() >= e[0]["game_second"].as_u64().unwrap() + 8
    ));
    assert_eq!(
        r.follower_statistics(&w, &id.key())
            .unwrap()
            .current_fatigue,
        fatigue - 25
    );
}

#[test]
#[ignore = "requires installed campaign and Arcane equipment"]
fn installed_armoured_patient_after_loading() {
    use crate::developer::PlayerCommand;
    use crate::prototype::SerializedPrototypeId;
    let (mut w, mut r, clock) = if let Ok(slot) = std::env::var("ARCANUM_M110_SLOT") {
        load_slot(&slot)
    } else {
        let tile = (92960, 82595);
        let (mut w, mut r) = campaign_at(tile, None);
        let id = actors(&w, Event::Dialogue, 1324)[0];
        recruit(&mut w, id);
        let item = w
            .player_command(
                &mut r.vfs,
                PlayerCommand::AddItem(SerializedPrototypeId(8258), 1),
            )
            .unwrap();
        let key = item["items"][0].as_str().unwrap();
        r.change_equipment(&mut w, EquipmentSlot::Armor, Some(key), None)
            .unwrap();
        w.cache.inventory.character.health_damage = 10;
        let (w, r) = campaign_at(tile, Some(&w));
        (w, r, Clock::from_save((0, 0)))
    };
    let before = r.party_portraits(&w)[0].clone();
    let pc = r.target(&w, Aim::Player).unwrap();
    let spell = w.cache.inventory.program(60).unwrap();
    assert_eq!(pc.magick_resistance(&spell, false), 0);
    assert!(pc.resistance[4] > 0);
    assert_eq!(before.health[0], before.health[1]);
    let id = parse_id(&before.id).unwrap();
    let actor = w.cache.npc(w.actor_order(id).unwrap()).unwrap().0;
    let packet = actor
        .instance()
        .field(130)
        .and_then(FieldValue::scalar)
        .unwrap_or(actor.prototype.as_ref().unwrap().defaults.ai_packet);
    eprintln!(
        "load: game second {}, player {}/{}, MR {}/{}, caster {}, HP {:?}, fatigue {:?}, AI packet {}, cooldown {:?}, casts {}",
        w.game_second,
        pc.maximum - pc.hp,
        pc.maximum,
        pc.stored_magic_resistance,
        pc.resistance[4],
        before.id,
        before.health,
        before.fatigue,
        packet,
        w.cache
            .inventory
            .magick
            .actors
            .get(&before.id)
            .map(|d| d.cast_again),
        w.combat_report()["casts"]
    );
    for ms in (0..=7000).step_by(80) {
        tick(&mut w, &mut r, &clock, ms);
    }
    let events = spells(&w);
    assert!(!events.is_empty());
    assert!(events.iter().all(|e| e["target"] == "player"
        && e["caster"] == before.id
        && e["spell"] == 60
        && e["self_cast"] == false
        && e["fatigue_cost"] == 5
        && e["resisted"] == false
        && 10 * e["health_damage_before"].as_i64().unwrap() > i64::from(pc.maximum)
        && e["health_damage_after"].as_i64() < e["health_damage_before"].as_i64()));
    assert!(
        w.character_statistics().current_health * 100 >= 90 * w.character_statistics().max_health
    );
    eprintln!("paid: {events:?}; final {:?}", r.party_portraits(&w)[0]);
}

#[test]
#[ignore = "requires installed Dante and Virgil"]
fn installed_follower_healing_patients_and_interruptions() {
    let (mut crash, _) = campaign_at((92960, 82595), None);
    let virgil = actors(&crash, Event::Dialogue, 1324)[0];
    recruit(&mut crash, virgil);
    let (mut w, mut r) = campaign_at((70135, 92108), None);
    w.inherit_object_state(&mut crash);
    let dante = actors(&w, Event::Dialogue, 1013)[0];
    recruit(&mut w, dante);
    let clock = Clock::from_save((0, 0));
    let mut selected = |w: &InteractiveWorld, id| {
        r.target(w, Aim::Object(w.actor_order(id).unwrap()))
            .unwrap()
    };
    let mut healer = selected(&w, dante);
    let mut ally = selected(&w, virgil);
    let damage = healer.maximum / 2;
    w.cache
        .inventory
        .change_vitals(&mut healer, Channel::Normal, damage);
    w.cache
        .inventory
        .change_vitals(&mut ally, Channel::Normal, 12);
    let max_ft = ally.stats.as_ref().unwrap().max_fatigue as i32;
    w.cache
        .inventory
        .change_vitals(&mut ally, Channel::Fatigue, max_ft - 5);
    assert!(!r.follower_cast(&mut w, virgil, None, Duration::ZERO));
    assert!(r.follower_cast(&mut w, dante, None, Duration::ZERO));
    r.advance_follower_casts(&mut w, Duration::from_secs(1));
    let first = &spells(&w)[0];
    assert_eq!(first["caster"], dante.key());
    assert_eq!(first["target"], json!(Subject::Mobile(dante)));
    assert_eq!(first["self_cast"], true);
    assert!(first["health_damage_after"].as_i64() < first["health_damage_before"].as_i64());
    let mut healer = r
        .target(&w, Aim::Object(w.actor_order(dante).unwrap()))
        .unwrap();
    w.cache
        .inventory
        .change_vitals(&mut healer, Channel::Normal, -i32::MAX);
    w.update_ability_time(clock.game_second(Duration::from_secs(2)));
    assert!(r.follower_cast(&mut w, dante, None, Duration::from_secs(2)));
    r.advance_follower_casts(&mut w, Duration::from_secs(3));
    assert_eq!(spells(&w)[1]["target"], json!(Subject::Mobile(virgil)));

    w.update_ability_time(32);
    w.cache.inventory.character.health_damage = 12;
    assert!(r.follower_cast(&mut w, dante, None, Duration::from_secs(4)));
    w.cache.player.as_mut().unwrap().relocate((70270, 92108));
    let before = r
        .follower_statistics(&w, &dante.key())
        .unwrap()
        .current_fatigue;
    r.advance_follower_casts(&mut w, Duration::from_secs(5));
    assert_eq!(spells(&w).len(), 2);
    assert_eq!(
        r.follower_statistics(&w, &dante.key())
            .unwrap()
            .current_fatigue,
        before
    );
    assert_eq!(
        w.combat_report()["history"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["event"],
        "spell_interrupted"
    );
    // Interrupt a new goal by downing its caster on each side of the marker.
    w.cache.player.as_mut().unwrap().relocate((70135, 92108));
    for (begin, chan) in [(false, Channel::Fatigue), (true, Channel::Normal)] {
        let start = Duration::from_secs(if begin { 10 } else { 6 });
        w.update_ability_time(clock.game_second(start));
        assert!(r.follower_cast(&mut w, dante, None, start));
        if begin {
            r.advance_follower_casts(&mut w, start + Duration::from_millis(210));
        }
        let pc = w.character_statistics().current_health;
        let mut caster = r
            .target(&w, Aim::Object(w.actor_order(dante).unwrap()))
            .unwrap();
        w.cache.inventory.change_vitals(&mut caster, chan, 200);
        r.advance_follower_casts(&mut w, start + Duration::from_millis(250));
        let report = w.combat_report();
        let interrupted = report["history"].as_array().unwrap().last().unwrap();
        assert_eq!(interrupted["event"], "spell_interrupted");
        assert_eq!(interrupted["committed"], begin);
        assert_eq!(spells(&w).len(), 2 + usize::from(begin));
        assert_eq!(w.character_statistics().current_health, pc);
        w.cache.inventory.change_vitals(&mut caster, chan, -200);
    }
}

#[test]
#[ignore = "requires installed Virgil and Crash Site creatures"]
fn installed_follower_combat_cast_modes_and_save() {
    let tile = (92960, 82595);
    let (mut fixture, _) = campaign_at(tile, None);
    let virgil = actors(&fixture, Event::Dialogue, 1324)[0];
    recruit(&mut fixture, virgil);
    fixture.cache.inventory.character.health_damage = 28;
    for (turn_based, fast_turn_based) in [(false, false), (true, false), (true, true)] {
        let (mut w, mut r) = campaign_at(tile, Some(&fixture));
        w.set_combat_mode(combat::CombatMode {
            turn_based,
            fast_turn_based,
        });
        let foe = w
            .cache
            .active_actors
            .iter()
            .filter_map(|(&key, &id)| {
                let at = w.cache.npc(key)?.1;
                let distance = at.0.abs_diff(tile.0).max(at.1.abs_diff(tile.1));
                (id != virgil && r.follower_statistics(&w, &id.key())?.current_health > 0)
                    .then_some((distance, id))
            })
            .min_by_key(|(distance, _)| distance.abs_diff(12))
            .expect("living Crash Site opponent");
        let (distance, foe) = foe;
        if !(4..=24).contains(&distance) {
            let key = w.actor_order(foe).unwrap();
            let from = w.cache.npc(key).unwrap().1;
            r.place_actor_facing(&mut w, foe, key, from, (tile.0 + 12, tile.1), 0)
                .unwrap();
        }
        r.engage(&mut w, virgil, true, Some(virgil)).unwrap();
        r.engage(&mut w, foe, false, Some(virgil)).unwrap();
        let ap = w.combat_report()["ap"].as_i64().unwrap();
        assert!(r.follower_cast(&mut w, virgil, Some(foe), Duration::ZERO));
        let during = w.combat_report();
        assert_eq!(
            during["ap"].as_i64().unwrap(),
            ap - if turn_based { 4 } else { 0 }
        );
        r.tick_combat(&mut w, Duration::from_millis(80));
        assert_eq!(w.combat_report()["casts"].as_array().unwrap().len(), 1);
        assert_eq!(
            w.combat_report()["ap"],
            during["ap"],
            "{}",
            w.combat_report()
        );
        w.advance_effects(Duration::from_millis(100));
        // A fresh world has a new presentation clock. Resume the unpaid marker.
        let (mut w, mut r) = campaign_at(tile, Some(&w));
        r.advance_follower_casts(&mut w, Duration::ZERO);
        assert!(spells(&w).is_empty());
        r.advance_follower_casts(&mut w, Duration::from_millis(110));
        assert_eq!(spells(&w).len(), 1);
        assert_eq!(spells(&w)[0]["ap_spent"], if turn_based { 4 } else { 0 });
        assert_eq!(w.combat_report()["ap"], during["ap"]);
        w.advance_effects(Duration::from_millis(110));
        let hp = w.character_statistics().current_health;
        let ft = r
            .follower_statistics(&w, &virgil.key())
            .unwrap()
            .current_fatigue;
        let (mut w, mut r) = campaign_at(tile, Some(&w));
        r.advance_follower_casts(&mut w, Duration::ZERO);
        r.advance_follower_casts(&mut w, Duration::from_secs(1));
        assert!(spells(&w).is_empty());
        assert_eq!(w.character_statistics().current_health, hp);
        assert_eq!(
            r.follower_statistics(&w, &virgil.key())
                .unwrap()
                .current_fatigue,
            ft
        );
        assert!(w.combat_report()["casts"].as_array().unwrap().is_empty());
    }
}
