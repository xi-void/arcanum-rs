use super::*;
use crate::content::quest::Status;
use crate::sector::objects::OriginalId;

pub(super) const ARRONAX: &str = "2:53870ee904ecf040b79e770f156d41c2";
const WARVEN: &str = "2:1c84699b8a7d58478f49d600efcc5c8e";

fn hp(w: &InteractiveWorld, id: &str) -> i64 {
    let (npc, _) = w.cache.npc(w.active_npc(id).unwrap()).unwrap();
    w.cache
        .inventory
        .npc_vitals(
            npc.id,
            &npc.prototype.as_ref().unwrap().defaults,
            &npc.instance(),
        )
        .1
        .current_health
}

fn bubble(w: &InteractiveWorld) -> (WorldOrder, &destruction::Structure) {
    w.cache
        .entries
        .values()
        .flat_map(|(sector, _)| &sector.structures)
        .find_map(|(&key, s)| (s.category == 3 && s.fields.name == Some(1609)).then_some((key, s)))
        .expect("placed prison scenery")
}

fn check_prison(w: &InteractiveWorld, imprisoned: bool) {
    let (key, s) = bubble(w);
    let draw = w.cache.ordered.iter().find(|r| r.key == key);
    assert_eq!(draw.is_some(), imprisoned);
    if let Some(draw) = draw {
        assert_eq!(
            draw.frame.source.virtual_path,
            "art/scenery/void-arronaxbubbleloop.art"
        );
    }
    assert_eq!(s.switched_off(w.door_states()), !imprisoned);
    let (npc, _) = w.cache.npc(w.active_npc(ARRONAX).unwrap()).unwrap();
    let fields =
        mobile::population::Effective::new(&npc.instance(), npc.prototype.as_deref()).appearance;
    let original = fields.flags.unwrap();
    assert_eq!(fields.dying.unwrap().0, 1637);
    assert_eq!(fields.heartbeat.unwrap()[1].0, 1179);
    assert_eq!(original, 0x0040_4030);
    assert_eq!(fields.critter_flags2, Some(0));
    assert_eq!(
        w.script_state().actor_object_flags(ARRONAX, original) & 0x0040_0000 != 0,
        imprisoned
    );
    assert_eq!(w.script_state().global_flag(2068), !imprisoned);
    assert_eq!(
        w.script_state().quests.status(1057, false),
        Some(if imprisoned {
            Status::Accepted
        } else {
            Status::Completed
        })
    );
}

fn tick_release(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let size = w.viewport;
    for step in 0..3 {
        r.tick_heartbeats(w, Duration::from_secs(step * 10), size);
    }
    assert!(
        w.script_state()
            .detached
            .get(ARRONAX)
            .is_some_and(|events| events.contains(&Event::Heartbeat)),
        "{}",
        w.heartbeat_report()
    );
    check_prison(w, false);
}

#[test]
#[ignore = "requires installed data and isolated releasingarronax campaign"]
fn installed_arronax_release() {
    let mut s = playtest_state("releasingarronax");
    let temp = save::Store::temporary();
    let (mut w, mut r) = tulla::restore(&s);
    assert!(!w.script_state().global_flag(2091));
    assert!(hp(&w, WARVEN) > 0);
    check_prison(&w, true);
    assert!(w.order_actor_attack(ARRONAX, false).is_err());
    endgame_checkpoint(&w, &mut s, &temp, "M140 - Arronax imprisoned");
    let before = hp(&w, ARRONAX);
    let id = OriginalId::parse_key(ARRONAX).unwrap();
    assert!((0..40).any(|_| {
        let hit = r.equipped_weapon_impact(&mut w, id);
        matches!(hit["outcome"].as_str(), Some("Hit" | "Critical hit")) && hit["health_damage"] == 0
    }));
    assert_eq!(hp(&w, ARRONAX), before);

    // Discard the attack and play the peaceful release from the imprisoned checkpoint.
    (w, r) = tulla::restore(&temp.load("auto").unwrap());
    check_prison(&w, true);
    w.set_turn_based(false);
    let clock = Clock::from_save(s.clock);
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    r.activate_hotkey(&mut w, 2, false).unwrap();
    w.target_selected_spell(WARVEN).unwrap();
    for step in 0..16 {
        let now = Duration::from_millis(step * 500);
        r.tick_magick(&mut w, clock.game_second(now), now);
        w.advance_effects(now);
        r.tick_combat(&mut w, now);
        r.resolve_targeted_action(&mut w, now);
    }
    assert!(
        w.script_state().global_flag(2091),
        "{} {:?}",
        w.ability.message,
        w.ability.last
    );
    assert!(
        w.combat_report()["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["event"] == "dying_script"
                && e["actor"] == serde_json::json!(OriginalId::parse_key(WARVEN).unwrap()))
    );
    let experience = w.character_statistics().base[18];
    tick_release(&mut w, &mut r);
    assert_eq!(w.character_statistics().base[18] - experience, 6400);
    assert_eq!(w.script_state().spell_requests.iter().filter(|request| matches!(request, SpellRequest::ScriptEye {eye: 29, target: Some(target)} if *target == id)).count(), 1);
    r.apply_script_spell_requests(&mut w, Duration::from_secs(31));
    let eye = (w.actor_order(id), 29);
    assert!(w.cache.effects.contains_key(&eye));
    w.advance_effects(Duration::from_secs(60));
    assert!(!w.cache.effects.contains_key(&eye));
    assert_eq!(w.script_state().followers, s.scripts.followers);
    // The serpent's allies can join the fight. Finish that encounter before saving
    // the peaceful conversation, just as a player must before holstering a weapon.
    for step in 0..180 {
        let report = w.combat_report();
        let Some(enemy) = report["participants"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["ally"] == false)
        else {
            break;
        };
        let enemy: OriginalId = serde_json::from_value(enemy["actor"].clone()).unwrap();
        assert_ne!(enemy, id);
        if !w.cache.inventory.magick.down(enemy) && hp(&w, &enemy.key()) > 0 {
            w.order_actor_attack(&enemy.key(), false)
                .unwrap_or_else(|e| panic!("{}: {e}", enemy.key()));
        }
        let now = Duration::from_secs(61 + step);
        w.advance_player(now, None);
        r.tick_combat(&mut w, now);
    }
    assert!(!w.combat_blocks_travel(), "{}", w.combat_status());
    walk(&mut w, &mut r, (351, 332), &mut 500);
    if w.combat_ready() {
        w.toggle_combat();
    }
    assert!(!w.combat_ready());
    endgame_checkpoint(&w, &mut s, &temp, "M140 - Arronax released");
    (w, r) = tulla::restore(&temp.load("auto").unwrap());
    tick_release(&mut w, &mut r);
    assert!(w.script_state().spell_requests.is_empty());
    r.talk_to_actor(&mut w, ARRONAX).unwrap();
    assert!(matches!(w.conversation().unwrap().turn.line, 600 | 750));
    assert!(!w.script_state().global_flag(2043));
    w.close_dialogue("cancelled");
    w.order_actor_attack(ARRONAX, false).unwrap();
    r.tick_combat(&mut w, Duration::from_secs(31));
    assert!(
        w.combat_report()["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["event"] == "engaged" && e["initiator"].is_null()),
        "{}",
        w.combat_report()["history"]
    );
    std::fs::remove_dir_all(temp.directory()).unwrap();
}

#[test]
#[ignore = "requires installed data and isolated arronax invicible campaign"]
fn installed_arronax_assassination() {
    if std::env::var_os("ARCANUM_ARRONAX_RESUME").is_some() {
        let mut s = save::Store::user().unwrap().load("auto").unwrap();
        let (mut w, mut r) = tulla::restore(&s);
        check_prison(&w, false);
        assert!(
            w.cache
                .inventory
                .magick
                .down(OriginalId::parse_key(ARRONAX).unwrap())
        );
        r.tick_combat(&mut w, Duration::ZERO);
        assert!(w.script_state().global_flag(2043));
        assert_eq!(w.script_state().quests, s.scripts.quests);
        assert_eq!(w.script_state().followers, s.scripts.followers);
        let before = serde_json::to_value(&s.objects).unwrap();
        let after = serde_json::to_value(w.save_objects()).unwrap();
        for field in ["items", "accounts", "character"] {
            assert!(before[field] == after[field], "{field} changed on restart");
        }
        assert!(
            w.combat_report()["history"]
                .as_array()
                .unwrap()
                .iter()
                .all(|e| e["event"] != "dying_script")
        );
        // Bring the restored party to Kerghan for the original assignment check.
        let mut clock = Clock::from_save(s.clock);
        (w, r) = pit::arrive(
            &mut w,
            &mut s,
            &mut clock,
            Destination {
                map: Some(5072),
                tile: (94, 667),
            },
        );
        r.talk_to_actor(&mut w, KERGHAN_ID).unwrap();
        let turn = &w.conversation().unwrap().turn;
        assert_eq!(turn.line, 395);
        assert!(
            turn.responses
                .iter()
                .any(|r| r.available && matches!(r.id, Some(399 | 404)))
        );
        assert!(!turn.responses.iter().any(|r| r.available && r.next == 414));
        return;
    }
    let mut s = playtest_state("arronax invicible");
    let (mut w, mut r) = tulla::restore(&s);
    assert!(w.script_state().global_flag(2091));
    assert_eq!(
        w.script_state().quests.status(1031, false),
        Some(Status::Accepted)
    );
    check_prison(&w, true);
    let clock = Clock::from_save(s.clock);
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    assert!(w.end_combat_turn());
    for n in 0..30 {
        r.tick_combat(&mut w, Duration::from_millis(n * 200));
        if w.script_state().global_flag(2068) {
            break;
        }
    }
    check_prison(&w, false);
    assert!(!w.script_state().global_flag(2043));
    let temp = save::Store::temporary();
    endgame_checkpoint(&w, &mut s, &temp, "M140 - Arronax combat");
    (w, r) = tulla::restore(&temp.load("auto").unwrap());
    w.set_turn_based(false);
    let before = hp(&w, ARRONAX);
    let harm = w
        .progression_rules()
        .spells
        .iter()
        .position(|v| v.name == "Harm")
        .unwrap();
    cast_at(&mut w, &mut r, harm, ARRONAX, Duration::ZERO);
    assert!(hp(&w, ARRONAX) < before, "{:?}", w.ability.last);
    for step in 0..180 {
        w.order_actor_attack(ARRONAX, false).unwrap();
        let now = Duration::from_secs(step + 4);
        w.advance_player(now, None);
        r.tick_combat(&mut w, now);
        if w.script_state().global_flag(2043) {
            break;
        }
    }
    let report = w.combat_report();
    let history = report["history"].as_array().unwrap();
    assert!(
        history.iter().any(|e| e["event"] == "attack"
            && e["attacker"] == "player"
            && e["health_damage"].as_i64().is_some_and(|n| n > 0)),
        "{history:?}"
    );
    assert_eq!(
        history
            .iter()
            .filter(|e| e["event"] == "dying_script"
                && e["actor"] == serde_json::json!(OriginalId::parse_key(ARRONAX).unwrap()))
            .count(),
        1,
        "{history:?}"
    );
    assert!(w.script_state().global_flag(2043));
    assert!(!w.script_state().global_flag(2048));
    assert_eq!(
        w.script_state().quests.status(1031, false),
        Some(Status::Accepted)
    );
    save_at(&w, &mut s, &temp, "After Arronax's death");
    restore_in_fresh_process(&temp, "ARCANUM_ARRONAX_RESUME");
}

#[test]
#[ignore = "requires installed data and the pending release campaign"]
fn installed_arronax_threatened_release() {
    let s = playtest_state("arronax invicible");
    let (mut w, mut r) = tulla::restore(&s);
    let id = OriginalId::parse_key(ARRONAX).unwrap();
    let key = w.actor_order(id).unwrap();
    // Enter the authored hostile exchange before the pending release heartbeat.
    r.open_dialogue_event(&mut w, key, Some(0), Some((1116, 340)))
        .unwrap();
    assert!(w.script_state().global_flag(2067));
    w.close_dialogue("cancelled");
    r.turn_heartbeat(&mut w, id, Duration::ZERO);
    check_prison(&w, false);
    assert_eq!(
        w.script_state().replacements[ARRONAX][&Event::Heartbeat],
        1197
    );
    r.turn_heartbeat(&mut w, id, Duration::from_secs(10));
    check_prison(&w, false);
}
