use super::*;
use crate::content::{script::SpellRequest, travel::Clock};

const HUB: Tile = (1049, 1049);

fn use_passage(w: &mut InteractiveWorld, r: &mut InventoryReader, tile: Tile) {
    let key = w
        .cache
        .ordered
        .iter()
        .find_map(|row| {
            let target = w.cache.target(row.key)?;
            (target.tile == tile
                && matches!(target.action, Action::SceneryUse(_) | Action::Travel(_)))
            .then_some(row.key)
        })
        .unwrap();
    use_scenery(w, r, key);
    assert!(w.ability.message.is_empty(), "{}", w.ability.message);
}

#[test]
#[ignore = "requires installed data and both isolated M135 campaign saves"]
fn installed_fortress_admission() {
    const GATE: Tile = (1051, 871);
    let store = save::Store::user().unwrap();
    if std::env::var_os("ARCANUM_FORTRESS_RESUME").is_some() {
        let s = store.load("auto").unwrap();
        let (mut w, mut r) = tulla::restore(&s);
        assert_eq!(w.player_map_position().unwrap().0, (696, 93));
        assert!(w.script_state().global_flag(2718));
        assert_eq!(w.script_state().followers, s.scripts.followers);
        let after = serde_json::to_value(w.save_objects()).unwrap();
        let before = serde_json::to_value(s.objects).unwrap();
        for field in ["items", "character", "accounts", "hotkeys"] {
            assert!(after[field] == before[field], "{field} changed on restart");
        }
        r.tick_tile_scripts(&mut w);
        assert!(w.take_transition().is_none());
        use_passage(&mut w, &mut r, (703, 94));
        assert_eq!(w.take_transition().unwrap().0.tile, (1052, 871));
        return;
    }
    let post = store
        .load("000000000000000018f01a219db259e70003889200000001")
        .unwrap();
    let (mut w, mut r) = tulla::restore(&post);
    use_passage(&mut w, &mut r, GATE);
    assert!(!w.script_state().global_flag(2718) && w.take_transition().is_none());
    let mut s = store
        .load("000000000000000018f01ad6ab5a287000038af400000000")
        .unwrap();
    (w, r) = tulla::restore(&s);
    let guard = inventory::parse_id("2:884d7bb77f4c3e4897f44d1d8c637b95").unwrap();
    let other = inventory::parse_id("2:7287a2038ff0af479a32665eb8d50a4f").unwrap();
    for id in [guard, other] {
        let (npc, _) = w.cache.npc(w.actor_order(id).unwrap()).unwrap();
        assert_eq!(npc.script_name(), Some(6675));
    }
    use_passage(&mut w, &mut r, GATE);
    assert!(w.take_transition().is_none() && w.cache.scripts.speeches.is_empty());
    r.talk_to_actor(&mut w, &guard.key()).unwrap();
    assert_eq!(w.conversation().unwrap().turn.line, 1);
    npc::tests::reply(&mut r, &mut w, 4);
    assert!(!w.script_state().global_flag(2718));

    let temp = save::Store::temporary();
    for (count, id) in [(1, guard), (2, other)] {
        // Use the PC's saved Disintegrate hotkey. Its delayed callback destroys the corpse.
        r.activate_hotkey(&mut w, 2, false).unwrap();
        assert_eq!(w.selected_spell(), Some(34));
        w.target_selected_spell(&id.key()).unwrap();
        let clock = Clock::from_save(s.clock);
        for step in 0..12 {
            let elapsed = Duration::from_millis(step * 500);
            r.tick_magick(&mut w, clock.game_second(elapsed), elapsed);
            w.advance_effects(elapsed);
            r.tick_combat(&mut w, elapsed);
            r.resolve_targeted_action(&mut w, elapsed);
        }
        let a = Attachment {
            owner: id.key(),
            event: Event::Dying,
            script: 2972,
            initial: Default::default(),
        };
        assert!(
            w.script_state()
                .detached
                .get(&a.owner)
                .is_some_and(|events| events.contains(&Event::Dying)),
            "{}; {}",
            w.ability.message,
            w.combat_report()
        );
        assert_eq!(
            w.script_state()
                .read(&a, crate::content::script::Slot::GlobalVariable(1091)),
            Some(count)
        );
        assert_eq!(w.script_state().global_flag(2718), count == 2);
        assert!(w.cache.inventory.magick.decayed(&id.key()));
        save_at(&w, &mut s, &temp, "Guard death");
        (w, r) = tulla::restore(&temp.load("auto").unwrap());
        assert!(w.script_state().detached[&a.owner].contains(&Event::Dying));
        use_passage(&mut w, &mut r, GATE);
        if count == 1 {
            assert!(w.take_transition().is_none());
        }
    }
    let mut clock = Clock::from_save(s.clock);
    let before = serde_json::to_value(w.save_objects()).unwrap();
    for (map, tile, passage) in [
        (5072, (696, 93), (703, 94)),
        (5007, (1052, 871), GATE),
        (5072, (696, 93), (703, 94)),
    ] {
        let dest = w.take_transition().unwrap().0;
        assert_eq!(
            dest,
            Destination {
                map: Some(map),
                tile
            }
        );
        (w, _) = pit::arrive(&mut w, &mut s, &mut clock, dest);
        save_at(&w, &mut s, &temp, "Passage");
        (w, r) = tulla::restore(&temp.load("auto").unwrap());
        assert_eq!(w.player_map_position().unwrap().0, tile);
        assert!(w.script_state().global_flag(2718));
        let after = serde_json::to_value(w.save_objects()).unwrap();
        for field in ["items", "accounts", "character", "hotkeys"] {
            assert!(before[field] == after[field], "{field} changed on passage");
        }
        use_passage(&mut w, &mut r, passage);
    }
    restore_in_fresh_process(&temp, "ARCANUM_FORTRESS_RESUME");

    let (mut w, mut r) = placed_scene(5007, (1052, 871));
    w.cache.scripts.set_global_flag(2029).unwrap();
    r.talk_to_actor(&mut w, &guard.key()).unwrap();
    assert_eq!(w.conversation().unwrap().turn.line, 20);
    assert!(w.script_state().global_flag(2718) && w.script_state().global_flag(2735));
}

#[test]
#[ignore = "requires installed fortress sectors and scripts"]
fn installed_fortress_encounter_tile() {
    let (mut from, mut reader) = placed_scene(5072, (427, 112));
    let (dest, _) = cross(&mut from, &mut reader, (428, 112));
    assert_eq!(dest.tile, (96, 667));
    let (mut w, _, mut reader) = npc::tests::prepared_scene("5072", Some(dest.tile), None);
    w.start_placed_player().unwrap();
    w.inherit_object_state(&mut from);
    w.enter_teleport_tile(&from);
    reader.tick_tile_scripts(&mut w);
    assert_eq!(
        w.cache.scripts.speeches.len(),
        1,
        "{}",
        w.heartbeat_report()
    );
    reader.tick_tile_scripts(&mut w);
    assert_eq!(w.cache.scripts.speeches.len(), 1);
    assert!(reader.present_script_speech(&mut w));
    assert!(w.conversation().is_some(), "{}", w.heartbeat_report());
    let active = &w.dialogue_diagnostic()["active"];
    assert_eq!(active["script_id"], 1105);
    assert_eq!(active["turn"]["line"], 1);
}

#[test]
#[ignore = "requires installed data and the isolated b4khergan campaign save"]
fn installed_kerghan_cinematic_and_conversation() {
    use npc::tests::reply;
    const VIRGIL: &str = "2:a09dcd637a15d4118f1d00e02920220c";
    let store = save::Store::user().unwrap();
    if std::env::var_os("ARCANUM_KERGHAN_RESUME").is_some() {
        let s = store.load("auto").unwrap();
        let (mut w, mut r) = tulla::restore(&s);
        r.tick_tile_scripts(&mut w);
        assert!(!w.script_fade_pending() && !r.present_script_speech(&mut w));
        assert!(!r.finish_script_fade(&mut w).unwrap());
        assert!(w.conversation().is_none());
        assert!(w.script_state().rumors.contains_key(&2090));
        let objects = serde_json::to_value(w.save_objects()).unwrap();
        let saved = serde_json::to_value(s.objects).unwrap();
        for field in ["character", "items", "accounts", "hotkeys"] {
            assert!(objects[field] == saved[field], "{field} changed on reload");
        }
        assert_eq!(w.script_state().followers, s.scripts.followers);
        assert_eq!(
            w.script_state().replacements[VIRGIL][&Event::Dialogue],
            1881
        );
        r.talk_to_actor(&mut w, VIRGIL).unwrap();
        assert_eq!(
            w.script_state().replacements[VIRGIL][&Event::Dialogue],
            1324
        );
        r.talk_to_actor(&mut w, VIRGIL).unwrap();
        assert_eq!(w.dialogue_diagnostic()["active"]["script_id"], 1324);
        return;
    }
    let mut s = store
        .load("000000000000000018f0213b020175190003db0200000001")
        .unwrap();
    let (mut from, mut r) = tulla::restore(&s);
    let (dest, _) = cross(&mut from, &mut r, (428, 112));
    let mut clock = Clock::from_save(s.clock);
    let (mut w, mut r) = pit::arrive(&mut from, &mut s, &mut clock, dest);
    w.enter_teleport_tile(&from);
    r.tick_tile_scripts(&mut w);
    assert!(r.present_script_speech(&mut w));
    let speaker = "2:2ebfa03658b6a746af4aff0dec930380";
    assert_eq!(w.conversation().unwrap().target, speaker);
    // Take the optional Dark Elves question, which also leads to the movie.
    for id in [4, 47, 80, 85, 89, 94, 101] {
        reply(&mut r, &mut w, id);
    }
    assert_eq!(w.conversation().unwrap().turn.line, 97);
    let scripts = serde_json::to_value(w.script_state()).unwrap();
    let objects = serde_json::to_value(w.save_objects()).unwrap();
    let second = w.script_state().game_second;
    reply(&mut r, &mut w, 98);
    assert_eq!(w.conversation().unwrap().turn.line, 97);
    assert!(!r.choose_dialogue_response(&mut w, 0));
    let fade = w.take_script_fade().unwrap();
    assert_eq!(
        (fade.seconds, fade.sound, fade.movie, fade.delay),
        (10800, 0, 6, 2)
    );
    assert!(!r.choose_dialogue_response(&mut w, 0));
    clock.advance_seconds(fade.seconds);
    assert!(r.finish_script_fade(&mut w).unwrap());
    assert!(!r.finish_script_fade(&mut w).unwrap());
    assert!(w.take_script_fade().is_none() && w.script_state().speeches.is_empty());
    assert_eq!(w.script_state().game_second, second + 10800);
    let active = w.conversation().unwrap();
    assert_eq!((active.target.as_str(), active.turn.line), (speaker, 117));
    assert_eq!(active.turn.speech_id, Some(26));
    assert!(scripts == serde_json::to_value(w.script_state()).unwrap());
    assert!(objects == serde_json::to_value(w.save_objects()).unwrap());
    reply(&mut r, &mut w, 121);
    assert_eq!(
        w.script_state().replacements[VIRGIL][&Event::Dialogue],
        1881
    );
    assert!(r.present_script_speech(&mut w)); // Virgil, row 5
    assert!(r.present_script_speech(&mut w)); // Kerghan, row 30
    assert_eq!(w.conversation().unwrap().target, speaker);
    assert_eq!(w.conversation().unwrap().turn.line, 129);
    assert!(w.script_state().speeches.is_empty());
    for id in [133, 532, 555, 533, 130, 146, 157, 160] {
        reply(&mut r, &mut w, id);
    }
    let turn = &w.conversation().unwrap().turn;
    assert_eq!(turn.line, 165);
    assert!(
        turn.responses
            .iter()
            .any(|r| r.id == Some(168) && r.available)
    );
    assert!(w.script_state().rumors.contains_key(&2090));
    assert!(objects == serde_json::to_value(w.save_objects()).unwrap());
    // Ordinary saves require leaving dialogue. A reload must not replay the movie.
    w.close_dialogue("cancelled");
    let temp = save::Store::temporary();
    s.clock = clock.for_save(Duration::ZERO);
    save_at(&w, &mut s, &temp, "After Kerghan's explanation");
    restore_in_fresh_process(&temp, "ARCANUM_KERGHAN_RESUME");
}

const VIRGIL_ID: &str = "2:a09dcd637a15d4118f1d00e02920220c";
const KERGHAN_ID: &str = "2:2ebfa03658b6a746af4aff0dec930380";

fn kerghan_choice() -> (save::State, InteractiveWorld, InventoryReader) {
    let mut s = save::Store::user()
        .unwrap()
        .load("000000000000000018f0265391c4f1190003f82100000000")
        .unwrap();
    let (mut from, mut r) = tulla::restore(&s);
    let (dest, _) = cross(&mut from, &mut r, (428, 112));
    let mut clock = Clock::from_save(s.clock);
    let (mut w, mut r) = pit::arrive(&mut from, &mut s, &mut clock, dest);
    w.enter_teleport_tile(&from);
    r.tick_tile_scripts(&mut w);
    assert!(r.present_script_speech(&mut w));
    for id in [4, 47, 80, 85, 89, 93, 98] {
        npc::tests::reply(&mut r, &mut w, id);
    }
    let fade = w.take_script_fade().unwrap();
    assert_eq!(fade.movie, 6);
    clock.advance_seconds(fade.seconds);
    r.finish_script_fade(&mut w).unwrap();
    npc::tests::reply(&mut r, &mut w, 121);
    assert!(r.present_script_speech(&mut w));
    assert!(r.present_script_speech(&mut w));
    for id in [130, 146, 157, 160] {
        npc::tests::reply(&mut r, &mut w, id);
    }
    assert_eq!(w.conversation().unwrap().turn.line, 165);
    s.clock = clock.for_save(Duration::ZERO);
    (s, w, r)
}

fn verify_kerghan_reload(w: &InteractiveWorld, saved: &save::State) {
    let restored = serde_json::to_value(w.save_objects()).unwrap();
    let original = serde_json::to_value(&saved.objects).unwrap();
    for field in ["items", "accounts", "character", "hotkeys"] {
        assert!(
            restored[field] == original[field],
            "{field} changed on reload"
        );
    }
    assert_eq!(w.script_state().followers, saved.scripts.followers);
    assert_eq!(w.script_state().reputations, saved.scripts.reputations);
    assert!(restored["magick"]["active"] == original["magick"]["active"]);
    assert!(w.script_state().speeches.is_empty() && !w.script_fade_pending());
}

#[test]
#[ignore = "requires installed data and the M136 portal checkpoint"]
fn installed_kerghan_join() {
    if std::env::var_os("ARCANUM_JOIN_RESUME").is_some() {
        let s = save::Store::user().unwrap().load("auto").unwrap();
        let (w, _) = tulla::restore(&s);
        verify_kerghan_reload(&w, &s);
        assert!(w.script_state().has_reputation(1068));
        let virgil = inventory::parse_id(VIRGIL_ID).unwrap();
        let report = w.combat_report();
        let hostiles: Vec<_> = report["participants"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|p| p["ally"] == false)
            .map(|p| p["actor"].clone())
            .collect();
        assert_eq!(hostiles, [serde_json::json!(virgil)]);
        return;
    }
    let (mut s, mut w, mut r) = kerghan_choice();
    let before = serde_json::to_value(w.save_objects()).unwrap();
    let fate_points = w.character_statistics().base[20];
    let mut remaining = w.script_state().followers.clone();
    assert!(remaining.remove(VIRGIL_ID).is_some());
    for id in [167, 198] {
        npc::tests::reply(&mut r, &mut w, id);
    }
    assert!(
        w.script_state().global_flag(2632),
        "{}",
        w.dialogue_diagnostic()
    );
    assert_eq!(w.script_state().followers, remaining);
    // Let dialogue presentation run ahead of the combat clock. A third party's
    // pending attack must not close Kerghan's authored continuation.
    assert!(r.present_script_speech(&mut w));
    while r.present_script_speech(&mut w) {}
    r.tick_combat(&mut w, Duration::ZERO);
    assert_eq!(
        w.conversation().map(|c| c.turn.line),
        Some(324),
        "{}",
        w.heartbeat_report()
    );
    npc::tests::reply(&mut r, &mut w, 327);
    assert_eq!(w.conversation().unwrap().turn.line, 336);
    assert!(w.script_state().has_reputation(1068));
    assert_eq!(w.character_statistics().base[20], fate_points + 1);
    let after = serde_json::to_value(w.save_objects()).unwrap();
    assert!(before["items"] == after["items"]);
    let summon = &before["magick"]["active"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["spell"] == 74)
        .unwrap()["summons"][0];
    assert_eq!(summon["prototype"], 27374);
    assert!(
        after["magick"]["active"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["spell"] == 74
                && r["summons"][0]["id"] == summon["id"]
                && r["ending"] == false)
    );
    w.close_dialogue("cancelled");
    let temp = save::Store::temporary();
    save_at(&w, &mut s, &temp, "Joined Kerghan");
    restore_in_fresh_process(&temp, "ARCANUM_JOIN_RESUME");
}

#[test]
#[ignore = "requires installed data and the M136 portal checkpoint"]
fn installed_kerghan_player_opens_combat() {
    let (_, mut w, mut r) = kerghan_choice();
    w.close_dialogue("cancelled");
    w.set_turn_based(true);
    w.order_actor_attack(KERGHAN_ID, true).unwrap();
    r.tick_combat(&mut w, Duration::ZERO);
    let report = w.combat_report();
    let history = report["history"].as_array().unwrap();
    assert!(
        history
            .iter()
            .any(|e| e["event"] == "engaged" && e["initiator"].is_null()),
        "{report}"
    );
    let replacement = history
        .iter()
        .find(|e| e["event"] == "transform")
        .expect("opening attack must trigger the transformation");
    assert_eq!(report["turn"], "player");
    assert_eq!(
        replacement["from"],
        serde_json::json!(inventory::parse_id(KERGHAN_ID).unwrap())
    );
    assert!(history.iter().all(|e| e["event"] != "attack"));
    let dragon = serde_json::from_value(replacement["to"].clone()).unwrap();
    assert_eq!(
        w.cache
            .npc(w.actor_order(dragon).unwrap())
            .unwrap()
            .0
            .prototype_id,
        27388
    );
}

#[test]
#[ignore = "requires installed data and the M136 portal checkpoint"]
fn installed_kerghan_spell_opens_combat() {
    let (_, mut w, mut r) = kerghan_choice();
    w.close_dialogue("cancelled");
    let harm = w
        .progression_rules()
        .spells
        .iter()
        .position(|s| s.name == "Harm")
        .unwrap();
    w.select_spell(harm);
    w.target_selected_spell(KERGHAN_ID).unwrap();
    r.resolve_targeted_action(&mut w, Duration::ZERO);
    r.resolve_targeted_action(&mut w, Duration::from_secs(30));
    let cast = w.ability.last.as_ref().unwrap();
    assert_eq!(cast["outcome"], "target_gone", "{cast}");
    assert_eq!(cast["targets"][0]["outcome"], "target_gone");
    assert!(
        w.actor_order(inventory::parse_id(KERGHAN_ID).unwrap())
            .is_none()
    );
}

#[test]
#[ignore = "requires installed data and the M136 confrontation checkpoint"]
fn installed_kerghan_first_attack() {
    if std::env::var_os("ARCANUM_DRAGON_RESUME").is_some() {
        let s = save::Store::user().unwrap().load("auto").unwrap();
        let (mut w, mut r) = tulla::restore(&s);
        verify_kerghan_reload(&w, &s);
        let report = w.combat_report();
        let participants = report["participants"].as_array().unwrap();
        let hostile = participants.iter().find(|p| p["ally"] == false).unwrap();
        let id = serde_json::from_value(hostile["actor"].clone()).unwrap();
        assert_eq!(
            w.cache
                .npc(w.actor_order(id).unwrap())
                .unwrap()
                .0
                .prototype_id,
            27388
        );
        assert!(
            w.actor_order(inventory::parse_id(KERGHAN_ID).unwrap())
                .is_none()
        );
        r.tick_combat(&mut w, Duration::ZERO);
        assert!(
            w.combat_report()["history"]
                .as_array()
                .unwrap()
                .iter()
                .all(|e| e["event"] != "transform")
        );
        return;
    }
    let s = save::Store::user()
        .unwrap()
        .load("000000000000000018f0267f9520d5170003f82100000001")
        .unwrap();
    let (mut w, mut r) = tulla::restore(&s);
    first_dragon_attack(&mut w, &mut r);
    let (mut s, mut w, mut r) = kerghan_choice();
    npc::tests::reply(&mut r, &mut w, 168);
    assert!(r.present_script_speech(&mut w));
    first_dragon_attack(&mut w, &mut r);
    let temp = save::Store::temporary();
    save_at(&w, &mut s, &temp, "After Kerghan's first attack");
    restore_in_fresh_process(&temp, "ARCANUM_DRAGON_RESUME");
}

fn first_dragon_attack(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let possessions = |w: &InteractiveWorld| {
        let objects = serde_json::to_value(w.save_objects()).unwrap();
        objects["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| {
                let id: crate::sector::objects::OriginalId =
                    serde_json::from_value(item["id"].clone()).unwrap();
                (id, (item["place"].clone(), item["slot"].clone()))
            })
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let before = possessions(w);
    let device = inventory::parse_id("2:68edd5cf0317ea489de072b0d07cf444").unwrap();
    assert_eq!(before[&device].0["Owned"], "Player");
    let followers = w.script_state().followers.clone();
    let id = inventory::parse_id(KERGHAN_ID).unwrap();
    let (resident, _) = w.cache.npc(w.actor_order(id).unwrap()).unwrap();
    let instance = resident.instance();
    assert_eq!(resident.prototype_id, 27387);
    assert!(resident.inventory.is_empty());
    assert_eq!(
        crate::sector::objects::script_attachment(instance.field(31).unwrap(), 13).0,
        2794
    );
    for frame in 0..160 {
        r.tick_combat(w, Duration::from_millis(frame * 150));
        let report = w.combat_report();
        let history = report["history"].as_array().unwrap();
        assert!(
            !history
                .iter()
                .any(|e| e["event"] == "enter_combat_script_rejected"),
            "{history:?}"
        );
        if let Some(transform) = history.iter().find(|e| e["event"] == "transform") {
            let new = serde_json::from_value(transform["to"].clone()).unwrap();
            let (dragon, _) = w
                .cache
                .npc(w.actor_order(new).expect("dragon must be visible"))
                .unwrap();
            assert_eq!(dragon.prototype_id, 27388);
            if let Some(attack) = history
                .iter()
                .find(|e| e["event"] == "attack" && e["attacker"]["mobile"] == transform["to"])
            {
                let proto = &dragon.prototype.as_ref().unwrap().defaults;
                eprintln!(
                    "Dragon AI packet {}, inventory source {:?}, natural damage {:?}, attack {attack}",
                    proto.ai_packet, proto.inventory_source, proto.natural_damage
                );
                assert_eq!(attack["cost"], 5);
                assert!(attack["weapon"].is_null());
                assert!(attack["outcome"].is_string() && attack["roll"].is_number());
                assert!(report["participants"].as_array().unwrap().iter().any(|p| {
                    p["ally"] == true
                        && if p["actor"].is_null() {
                            attack["target"] == "player"
                        } else {
                            p["actor"] == attack["target"]["mobile"]
                        }
                }));
                let pose = report["poses"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|pose| pose["actor"] == attack["attacker"] && pose["action"] == "attack")
                    .expect("dragon must have an original attack animation");
                assert!(pose["frames"].as_u64().unwrap() > 1, "{pose}");
                assert!(w.actor_order(id).is_none());
                assert_eq!(
                    history.iter().filter(|e| e["event"] == "transform").count(),
                    1
                );
                let after = possessions(w);
                for (id, place) in &before {
                    assert_eq!(after.get(id), Some(place), "ownership of {id:?}");
                }
                assert_eq!(w.script_state().followers, followers);
                return;
            }
        }
        w.end_combat_turn();
    }
    panic!(
        "No attack after transformation: {}",
        w.combat_report()["history"]
    );
}

fn cross(w: &mut InteractiveWorld, r: &mut InventoryReader, pad: Tile) -> (Destination, u8) {
    w.walk_to_tile(pad, false).unwrap();
    for step in 0..180 {
        w.advance_player(Duration::from_millis(step * 500), None);
        r.tick_tile_scripts(w);
        // The viewer changes scenes at the first tile of the pad the route enters.
        if let Some(transition) = w.take_transition() {
            return transition;
        }
    }
    panic!(
        "No crossing on the route to {pad:?} from {:?}",
        w.player_map_position()
    );
}

#[test]
#[ignore = "requires installed original Void scripts and sectors"]
fn installed_void_hub_and_island_scripts() {
    let (mut hub, mut r) = placed_scene(5007, HUB);
    for (number, pad, island) in [
        (2549, (1039, 1039), (1077, 875)),
        (2550, (1037, 1046), (942, 843)),
        (2551, (1038, 1054), (915, 991)),
        (2552, (1046, 1061), (947, 1100)),
        (2553, (1054, 1061), (1068, 1166)),
        (2554, (1060, 1055), (1159, 1178)),
        (2555, (1061, 1047), (1161, 1102)),
        (2556, (1055, 1039), (1173, 1060)),
        (2557, (1046, 1036), (1167, 865)),
    ] {
        let (script, initial) = hub.cache.tile_script(pad).unwrap();
        assert_eq!(script, number);
        let program = Script::load(r.resources(), script).unwrap();
        let owner = Attachment {
            owner: "tile".into(),
            event: Event::Tile,
            script,
            initial,
        };
        for (actor, worn, expected) in [
            (Actor::Player, false, Some(island)),
            (Actor::Player, true, Some(HUB)),
            (Actor::Mobile, false, None),
        ] {
            let mut input = invocation(&owner, 12, pad, None);
            input.triggerer = actor;
            let mut state = State::default();
            state.tile_worn = Some(if worn {
                [2857].into()
            } else {
                Default::default()
            });
            program
                .execute_in(r.resources(), &input, &mut state)
                .unwrap();
            assert_eq!(
                state.journey.map(|j| j.destination),
                expected.map(|tile| Destination {
                    map: Some(5007),
                    tile
                })
            );
            if expected.is_some() {
                assert_eq!(
                    state.spell_requests,
                    [SpellRequest::ScriptEye {
                        eye: 27,
                        target: None
                    }]
                );
            } else {
                assert!(state.spell_requests.is_empty());
            }
        }
    }
    assert_eq!(
        cross(&mut hub, &mut r, (1039, 1039)).0,
        Destination {
            map: Some(5007),
            tile: (1077, 875)
        }
    );
    let (mut island, mut r) = placed_scene(5007, (1060, 832));
    // A landing on another teleport tile still runs its effect, but CE rejects
    // a second immediate PC teleport until the current same-map transfer finishes.
    let (mut landing, mut reader) = placed_scene(5007, (1061, 832));
    landing.enter_teleport_tile(&island);
    reader.tick_tile_scripts(&mut landing);
    assert!(landing.take_transition().is_none());
    assert!(
        landing
            .cache
            .scripts
            .spell_requests
            .contains(&SpellRequest::ScriptEye {
                eye: 27,
                target: None
            })
    );
    let id = inventory::parse_id("2:4e238da67d846e4fa195c7bae4ccf3bf").unwrap();
    let key = island.actor_order(id).unwrap();
    let actor = Actor::Npc(id, island.cache.npc(key).unwrap().0.script_name());
    island.cache.enter_script_tile((1061, 832), actor);
    r.tick_tile_scripts(&mut island);
    assert!(island.transition.is_none() && island.actor_order(id).is_none());
    let saved = serde_json::to_value(island.save_objects()).unwrap();
    assert_eq!(
        saved["magick"]["offsets"][id.key()]["tile"],
        serde_json::json!(HUB)
    );
    island.advance_effects(Duration::ZERO);
    assert!(
        island
            .take_sounds()
            .any(|s| matches!(s, SoundEvent::Effect(9010)))
    );
    assert_eq!(
        cross(&mut island, &mut r, (1061, 832)).0,
        Destination {
            map: Some(5007),
            tile: HUB
        }
    );
}

#[test]
#[ignore = "requires installed data and the isolated voidportalsnotworking campaign slot"]
fn installed_void_campaign_crossings() {
    let store = save::Store::user().unwrap();
    if std::env::var_os("ARCANUM_VOID_RESUME").is_some() {
        let s = store.load("auto").unwrap();
        let (mut w, mut r) = tulla::restore(&s);
        assert_eq!(w.player_map_position().unwrap().0, (1068, 1166));
        assert_eq!(w.script_state().followers, s.scripts.followers);
        assert_eq!(
            serde_json::to_value(w.save_objects()).unwrap()["items"],
            serde_json::to_value(&s.objects).unwrap()["items"]
        );
        r.tick_tile_scripts(&mut w);
        assert!(w.transition.is_none());
        return;
    }
    let slot = store
        .slots()
        .unwrap()
        .into_iter()
        .find(|slot| {
            slot.metadata
                .as_ref()
                .is_ok_and(|m| m.name == "voidportalsnotworking")
        })
        .expect("requires the M134 campaign fixture");
    let mut s = store.load(&slot.id).unwrap();
    let mut clock = Clock::from_save(s.clock);
    let temp = save::Store::temporary();
    let (mut w, mut r) = tulla::restore(&s);
    let state = w.script_state().clone();
    let objects = serde_json::to_value(w.save_objects()).unwrap();
    let party = r.party_portraits(&w);
    assert!(
        r.contents(&w, None)
            .unwrap()
            .entries
            .iter()
            .any(|entry| entry.name == "Vendigroth Device")
    );
    for (pad, arrival) in [((1038, 1191), (947, 1100)), ((938, 1100), (1068, 1166))] {
        save_at(&w, &mut s, &temp, "Before crossing");
        (w, r) = tulla::restore(&temp.load("auto").unwrap());
        let (dest, facing) = cross(&mut w, &mut r, pad);
        assert_eq!(
            dest,
            Destination {
                map: Some(5007),
                tile: arrival
            }
        );
        (w, r) = pit::arrive(&mut w, &mut s, &mut clock, dest);
        w.cache.player.as_mut().unwrap().set_facing(facing);
        r.tick_magick(&mut w, clock.game_second(Duration::ZERO), Duration::ZERO);
        assert!(w.cache.effects.contains_key(&(None, 27)));
        w.advance_effects(Duration::ZERO);
        assert_eq!(
            w.take_sounds()
                .filter(|s| matches!(s, SoundEvent::Effect(9010)))
                .count(),
            1
        );
        r.tick_tile_scripts(&mut w);
        r.tick_magick(&mut w, clock.game_second(Duration::ZERO), Duration::ZERO);
        w.advance_effects(Duration::ZERO);
        assert_eq!(
            w.take_sounds()
                .filter(|s| matches!(s, SoundEvent::Effect(9010)))
                .count(),
            usize::from(arrival == (1068, 1166)),
            "sector entry at {arrival:?}"
        );
        r.tick_combat(&mut w, Duration::ZERO);
        r.tick_combat(&mut w, Duration::from_secs(1));
        save_at(&w, &mut s, &temp, "After crossing");
        (w, r) = tulla::restore(&temp.load("auto").unwrap());
        r.tick_tile_scripts(&mut w);
        r.tick_magick(&mut w, clock.game_second(Duration::ZERO), Duration::ZERO);
        assert_eq!(w.player_map_position().unwrap().0, arrival);
        assert!(w.transition.is_none() && !w.player_moving());
        assert!(!w.cache.effects.contains_key(&(None, 27)));
        let saved = serde_json::to_value(w.save_objects()).unwrap();
        for key in ["items", "accounts", "character", "hotkeys"] {
            assert!(
                saved[key] == objects[key],
                "{key} changed during a crossing"
            );
        }
        for (id, follower) in &state.followers {
            let offset = &saved["magick"]["offsets"][id];
            if follower.waiting {
                assert_eq!(offset, &objects["magick"]["offsets"][id]);
            } else {
                assert_eq!(offset["map"], w.map);
                let at: Tile = serde_json::from_value(offset["tile"].clone()).unwrap();
                assert!(at.0.abs_diff(arrival.0) <= 2 && at.1.abs_diff(arrival.1) <= 2);
            }
        }
        let after = r.party_portraits(&w);
        assert_eq!(party.len(), after.len());
        for (a, b) in party.iter().zip(after) {
            assert_eq!((&a.id, a.health, a.fatigue), (&b.id, b.health, b.fatigue));
        }
        let mut before = serde_json::to_value(&state).unwrap();
        if arrival == (1068, 1166) {
            // This sector's first-entry SCR 3041 plays its own effect and marks the visit.
            before["flags"]["2740"] = true.into();
        }
        let after = serde_json::to_value(w.script_state()).unwrap();
        for key in [
            "followers",
            "quests",
            "flags",
            "variables",
            "reputations",
            "story_state",
        ] {
            assert_eq!(before[key], after[key], "{key} changed during a crossing");
        }
    }
    restore_in_fresh_process(&temp, "ARCANUM_VOID_RESUME");
}

fn restore_in_fresh_process(temp: &save::Store, resume: &str) {
    let child_store = temp.directory().join("arcanum-rs/saves");
    std::fs::create_dir_all(&child_store).unwrap();
    std::fs::copy(
        temp.directory().join("auto.ars"),
        child_store.join("auto.ars"),
    )
    .unwrap();
    let resumed = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            std::thread::current().name().unwrap(),
        ])
        .env("XDG_DATA_HOME", temp.directory())
        .env(resume, "1")
        .status()
        .unwrap();
    assert!(resumed.success());
    std::fs::remove_dir_all(temp.directory()).unwrap();
}

#[test]
#[ignore = "requires installed prison, cave and fortress resources"]
fn installed_void_interior_transitions() {
    for (map, from, record, dest_map, tile) in [
        (5007, (932, 1126), (1140850702, 54), 5071, (361, 349)),
        (5071, (361, 349), (335544325, 164), 5007, (932, 1126)),
    ] {
        let (mut world, mut reader) = placed_scene(map, from);
        world.use_world_object(record, false).unwrap();
        for step in 0..40 {
            world.advance_player(Duration::from_millis(step * 500), None);
            reader.read_scenery(&mut world);
            if world.transition.is_some() {
                break;
            }
        }
        assert_eq!(
            world.take_transition().unwrap().0,
            Destination {
                map: Some(dest_map),
                tile
            }
        );
    }
    let (mut prison, mut reader) = placed_scene(5071, (351, 308));
    assert_eq!(
        cross(&mut prison, &mut reader, (351, 307)).0,
        Destination {
            map: Some(5007),
            tile: (1077, 875)
        }
    );
    assert!(prison.script_state().journey.is_none());
    for (number, map, tile) in [
        (2645, 5007, (1052, 871)),
        (2724, 5074, (435, 379)),
        (2723, 5007, (957, 996)),
    ] {
        let script = Script::load(reader.resources(), number).unwrap();
        assert_eq!(
            crate::content::jumps::decode_use(script.code()).unwrap(),
            Destination {
                map: Some(map),
                tile
            }
        );
    }
    let jumps = crate::content::jumps::load(reader.resources(), "void-kerghans castle").unwrap();
    assert_eq!(jumps.len(), 4);
    for (from, to) in [
        ((653, 93), (564, 96)),
        ((565, 96), (654, 93)),
        ((439, 71), (552, 105)),
        ((553, 106), (439, 72)),
    ] {
        assert_eq!(
            jumps[&from],
            Destination {
                map: Some(5072),
                tile: to
            }
        );
    }
    for (script, has_reputation, expected) in [
        (3069, false, None),
        (3069, true, Some((426, 109))),
        (3070, false, Some((96, 667))),
    ] {
        let attachment = Attachment {
            owner: "tile".into(),
            event: Event::Tile,
            script,
            initial: Default::default(),
        };
        let program = Script::load(reader.resources(), script).unwrap();
        let mut state = State::default();
        state.set_reputation(1068, has_reputation);
        program
            .execute_in(
                reader.resources(),
                &invocation(&attachment, 12, (0, 0), None),
                &mut state,
            )
            .unwrap();
        assert_eq!(
            state.journey.map(|j| j.destination),
            expected.map(|tile| Destination {
                map: Some(5072),
                tile
            })
        );
    }
}
