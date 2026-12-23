use super::*;
use crate::content::{
    save,
    world::interaction::tests::{pickable_frame, pit::write_playtest, save_at, tulla},
};

const KREE: &str = "000000000000000018f1c7b89ce2b35d000aedb500000003";
const MAGNUS: &str = "000000000000000018f1c70fe6e8dd55000aeba700000000";
const BATES: &str = "000000000000000018ee6e6b9b963564000a473c00000001";
const WOMAN: &str = "2:04b413b3ab7ae04d9b96bd2fc154e9cd";
const MAN: &str = "2:27b2bab6beae4c48840f0695d64de88a";
const STAFF: &str = "2:17e3c465d1cea84682c32c743c7ac617";
const HEXED: &str = "2:464c660a45d8f9479c6d24a3f44e2a6d";

fn restore(s: &save::State) -> (InteractiveWorld, InventoryReader) {
    let (mut w, r) = tulla::restore(s);
    w.update_ability_time(
        crate::content::travel::Clock::from_save(s.clock).game_second(Duration::ZERO),
    );
    (w, r)
}

fn checkpoint(w: &InteractiveWorld, s: &mut save::State) -> save::State {
    let store = save::Store::temporary();
    save_at(w, s, &store, "Equipped");
    let saved = store.load("auto").unwrap();
    std::fs::remove_dir_all(store.directory()).unwrap();
    saved
}

fn export(s: &save::State, name: &str) {
    if std::env::var_os("ARCANUM_M155_EXPORT").is_some() {
        write_playtest(s, name, None);
    }
}

fn stats(w: &InteractiveWorld, id: OriginalId) -> CharacterStatistics {
    let (resident, _) = w.cache.npc(w.actor_order(id).unwrap()).unwrap();
    w.cache
        .inventory
        .npc_vitals(
            id,
            &resident.prototype.as_ref().unwrap().defaults,
            &resident.instance(),
        )
        .1
}

fn combat_entry(w: &mut InteractiveWorld, r: &mut InventoryReader, id: OriginalId, forced: bool) {
    let key = w.actor_order(id).unwrap();
    assert!(!w.cache.inventory.combat.active());
    w.toggle_combat();
    w.set_force_attack(forced);
    pickable_frame(w, key);
    assert!(w.can_attack(key));
    assert!(w.combat_click(key));
    assert_eq!(w.cache.inventory.combat.request, Some(id));
    r.tick_combat(w, Duration::ZERO);
    let combat = &w.cache.inventory.combat;
    assert!(
        combat
            .party
            .iter()
            .any(|p| p.actor == Some(id) && !p.ally && p.entered),
        "{}",
        w.combat_report()
    );
    assert_eq!(combat.focus, Some(id));
}

#[test]
#[ignore = "requires installed UAP and the neutral Kree campaign slot"]
fn installed_m155_kree_combat() {
    let s = save::Store::user().unwrap().load(KREE).unwrap();
    export(&s, "M155 - Kree woman - staff");
    export(&s, "M155 - Kree man - armor");
    for (actor, item, slot, pair) in [
        (WOMAN, STAFF, EquipmentSlot::Weapon, [30059, 30060]),
        (MAN, HEXED, EquipmentSlot::Armor, [30153, 30154]),
    ] {
        let id = parse_id(actor).unwrap();
        for forced in [false, true] {
            let (mut w, mut r) = restore(&s);
            assert_eq!(w.npc_reaction(actor), Some(52));
            let bare = stats(&w, id);
            combat_entry(&mut w, &mut r, id, forced);
            let gear = &w
                .cache
                .inventory
                .equipment_change(Some(id), slot)
                .unwrap()
                .item;
            assert_eq!(gear.id.key(), item);
            assert_eq!(gear.stats.wield_scripts.map(|x| x.0), pair);
            let worn = stats(&w, id);
            assert_eq!(worn.aptitude, 0);
            if actor == WOMAN {
                assert_eq!(gear.stats.hit_scripts.map(|x| x.0), [30056; 2]);
                // ST is already capped. 49% power rounds 3 copies to one.
                assert_eq!(&worn.attributes[..3], &[20, 19, 9]);
                assert_eq!(worn.current_fatigue, bare.current_fatigue);
            } else {
                // 48% power gives ten +1% resistance effects and one penalty group.
                assert_eq!(&worn.attributes[..6], &[19, 17, 8, 8, 8, 7]);
                assert_eq!(worn.skills[1].level, bare.skills[1].level - 1);
                assert_eq!(worn.resistance, [22, 0, 0, 22, 0]);
            }
            r.prepare_gear(&mut w, id).unwrap();
            assert_eq!(stats(&w, id).attributes, worn.attributes);
            let mut attacked = false;
            for step in 1..=32 {
                let now = Duration::from_millis(step * 500);
                w.advance_player(now, None);
                w.advance_effects(now);
                r.tick_combat(&mut w, now);
                let history = &w.cache.inventory.combat.history;
                if !attacked
                    && history
                        .iter()
                        .any(|e| e["event"] == "attack" && e["target"]["mobile"] == json!(id))
                {
                    attacked = w.end_combat_turn();
                } else if history
                    .iter()
                    .any(|e| e["event"] == "attack" && e["attacker"]["mobile"] == json!(id))
                {
                    break;
                }
            }
            let weapon = w
                .cache
                .inventory
                .worn(Some(id), EquipmentSlot::Weapon)
                .unwrap();
            assert!(
                attacked
                    && w.cache
                        .inventory
                        .combat
                        .history
                        .iter()
                        .any(|e| e["event"] == "attack"
                            && e["attacker"]["mobile"] == json!(id)
                            && e["weapon"] == weapon.id.key()
                            && e["target"] == "player"),
                "{}",
                w.combat_report()
            );
        }
    }
}

#[test]
#[ignore = "requires installed UAP and the neutral Kree campaign slot"]
fn installed_m155_hostile_staff_and_hit_rewield() {
    let mut s = save::Store::user().unwrap().load(KREE).unwrap();
    let (mut w, mut r) = restore(&s);
    let actor = parse_id(WOMAN).unwrap();
    let staff = parse_id(STAFF).unwrap();
    r.tick_combat(&mut w, Duration::ZERO);
    assert!(!w.cache.inventory.combat.active());
    // Let the AI acquire the player through its normal reaction scan.
    let mut staged = w.cache.scripts.clone();
    staged.interaction = Some(script::Interaction {
        operations: vec![script::Transfer::Reaction(-100)],
        ..Default::default()
    });
    w.commit_script_inventory(&mut r.vfs, WOMAN, &mut staged)
        .unwrap();
    w.cache.replace_scripts(staged);
    r.tick_combat(&mut w, Duration::from_secs(1));
    assert_eq!(
        w.combat_report()["turn"]["mobile"],
        json!(actor),
        "{}",
        w.combat_report()
    );
    assert_eq!(
        w.cache
            .inventory
            .worn(Some(actor), EquipmentSlot::Weapon)
            .unwrap()
            .id,
        staff
    );
    let mut attacker = r.fighter(&w, Some(actor)).unwrap();
    // A hit during combat acquisition can already have drawn from the script
    // stream. Start the explicit Hit and CriticalHit pair at the saved draw.
    script::tests::restore_random(&mut w.cache.scripts, &s.scripts);
    let apt = w.character_statistics().aptitude;
    assert!(r.weapon_hit_scripts(&mut w, staff, &mut attacker, apt, true));
    assert!(w.cache.scripts.global_flag(2531), "{}", w.combat_report());
    for event in w.cache.inventory.combat.history.iter().rev().take(2) {
        assert_eq!(event["script"], 30056);
        assert!(event["result"]["Ok"].is_object(), "{event}");
    }
    let cursed = stats(&w, actor);
    assert_eq!(&cursed.attributes[..3], &[18, 16, 6]);
    let saved = checkpoint(&w, &mut s);
    let (mut w, mut r) = restore(&saved);
    r.prepare_gear(&mut w, actor).unwrap();
    assert_eq!(stats(&w, actor).attributes, cursed.attributes);
    let report = w.progression_report();
    let mut copies: Vec<_> = report["wield_effects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|effect| effect["item"] == STAFF)
        .map(|effect| {
            (
                effect["effect"].as_i64().unwrap(),
                effect["count"].as_i64().unwrap(),
            )
        })
        .collect();
    copies.sort_unstable();
    assert_eq!(copies, [(220, 2), (222, 2), (224, 2)]);
    let mut attacker = r.fighter(&w, Some(actor)).unwrap();
    // The first post-reload roll (63) exceeds the staff's 49% power.
    assert!(!r.weapon_hit_scripts(&mut w, staff, &mut attacker, apt, false));
    let event = w.cache.inventory.combat.history.back().unwrap();
    assert_eq!(event["result"]["Ok"]["statement"], 3, "{event}");
    assert!(w.cache.scripts.global_flag(2531));
    assert_eq!(stats(&w, actor).attributes, cursed.attributes);
    // Replay the next roll (1) against full tech opposition and the actual PC.
    let before_hit = w.cache.scripts.clone();
    assert!(!r.weapon_hit_scripts(&mut w, staff, &mut attacker, -100, false));
    let event = w.cache.inventory.combat.history.back().unwrap();
    assert_eq!(event["result"]["Ok"]["statement"], 3, "{event}");
    assert!(w.cache.scripts.global_flag(2531));
    assert_eq!(stats(&w, actor).attributes, cursed.attributes);
    w.cache.replace_scripts(before_hit);
    assert!(r.weapon_hit_scripts(&mut w, staff, &mut attacker, apt, false));
    assert!(!w.cache.scripts.global_flag(2531));
    assert_eq!(&stats(&w, actor).attributes[..3], &[20, 19, 9]);
}

#[test]
#[ignore = "requires installed Kree equipment instances"]
fn installed_m155_wear_remove_and_reload() {
    use crate::content::world::npc::tests::campaign_at;
    let at = (40592, 76963);
    let (mut w, mut r) = campaign_at(at, None);
    r.change_equipment(&mut w, EquipmentSlot::Armor, None, None)
        .unwrap();
    let bare = w.character_statistics();
    for (key, slot) in [
        (STAFF, EquipmentSlot::Weapon),
        (HEXED, EquipmentSlot::Armor),
    ] {
        let id = parse_id(key).unwrap();
        let item = w
            .records(&mut r.vfs)
            .item(id, &w.cache.inventory.state)
            .unwrap();
        w.cache
            .inventory
            .state
            .put(item, Place::Owned(Owner::Player), Some(60));
        for pass in 0..2 {
            r.change_equipment(&mut w, slot, Some(key), None).unwrap();
            let worn = w.character_statistics();
            let mut expected = bare.attributes;
            if key == STAFF {
                for stat in &mut expected[..3] {
                    *stat += 1;
                }
            } else {
                for i in [0, 1, 5] {
                    expected[i] -= 1;
                }
            }
            assert_eq!(worn.attributes, expected);
            if pass == 0 {
                (w, r) = campaign_at(at, Some(&w));
                assert_eq!(w.character_statistics().attributes, expected);
                assert_eq!(w.character_statistics().resistance, worn.resistance);
            }
            r.change_equipment(&mut w, slot, None, None).unwrap();
            assert!(!w.cache.inventory.wielded.contains_key(&id));
            let after = w.character_statistics();
            assert_eq!(after.attributes, bare.attributes);
            assert_eq!(after.resistance, bare.resistance);
        }
        r.drop_item(&mut w, key).unwrap();
    }
}

#[test]
#[ignore = "requires installed UAP and the pre-recruitment Magnus slot"]
fn installed_m155_magnus() {
    let s = save::Store::user().unwrap().load(MAGNUS).unwrap();
    export(&s, "M155 - Magnus before recruitment");
    let (mut w, mut r) = restore(&s);
    let id = crate::content::world::npc::tests::actors(&w, script::Event::Dialogue, 1046)[0];
    assert!(!w.cache.scripts.following(&id.key()));
    combat_entry(&mut w, &mut r, id, false);
    assert!(
        w.combat_report()["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|event| event["event"] == "attack" && event["target"]["mobile"] == json!(id))
    );
}

#[test]
#[ignore = "requires installed UAP and the technologist bates? slot"]
fn installed_m155_machined_plate() {
    let mut s = save::Store::user().unwrap().load(BATES).unwrap();
    s.tile = (62106, 65651);
    s.camera_offset = None;
    let (mut w, mut r) = restore(&s);
    for proto in [8065, 8081, 8093, 8101, 8311] {
        let id = crate::prototype::SerializedPrototypeId(proto);
        let (_, bytes) = crate::content::sector::read_static_prototype(&mut r.vfs, id).unwrap();
        let defaults = crate::sector::objects::prototype_defaults(&bytes, id, 7).unwrap();
        let stats = defaults.item.unwrap();
        assert_eq!(stats.wield_scripts.map(|x| x.0), [30303, 28005]);
        assert_eq!(stats.complexity, Some(-30));
    }
    let item = &w
        .cache
        .inventory
        .state
        .changes
        .values()
        .find(|c| c.item.prototype == 8093 && matches!(c.place, Place::Ground(..)))
        .unwrap()
        .item;
    assert_eq!(item.stats.wield_scripts.map(|x| x.0), [30303, 28005]);
    let key = item.id.key();
    // Clear the bottom of the technologist's crowded pack in this copy.
    let clear: Vec<_> = w
        .cache
        .inventory
        .state
        .changes
        .values()
        .filter(|c| {
            c.place == Place::Owned(Owner::Player) && c.slot.is_some_and(|s| (70..120).contains(&s))
        })
        .map(|c| c.item.id.key())
        .collect();
    for id in clear {
        r.drop_item(&mut w, &id).unwrap();
    }
    r.pickup(&mut w, &key).unwrap();
    let ready = checkpoint(&w, &mut s);
    export(&ready, "M155 - Machined Plate in pack");
    let (mut w, mut r) = restore(&ready);
    let before = w.character_statistics();
    r.change_equipment(&mut w, EquipmentSlot::Armor, Some(&key), None)
        .unwrap();
    let worn = w.character_statistics();
    assert_eq!(worn.current_health, before.current_health);
    assert_eq!(worn.attributes[0], before.attributes[0] + 3);
    let equipped = checkpoint(&w, &mut s);
    let (mut w, mut r) = restore(&equipped);
    assert_eq!(w.character_statistics().attributes, worn.attributes);
    assert_eq!(w.character_statistics().current_health, worn.current_health);
    r.change_equipment(&mut w, EquipmentSlot::Armor, None, None)
        .unwrap();
    let after = w.character_statistics();
    assert_eq!(after.attributes[0], before.attributes[0]);
    assert_eq!(worn.armor_class, after.armor_class + 25);
    assert_eq!(worn.resistance[0], after.resistance[0] + 45);
    r.drop_item(&mut w, &key).unwrap();
    // Also check the exact Machined Platemail prototype absent from these saves.
    let key = w
        .player_command(
            &mut r.vfs,
            crate::developer::PlayerCommand::AddItem(
                crate::prototype::SerializedPrototypeId(8065),
                1,
            ),
        )
        .unwrap()["items"][0]
        .as_str()
        .unwrap()
        .to_owned();
    r.change_equipment(&mut w, EquipmentSlot::Armor, Some(&key), None)
        .unwrap();
    assert_eq!(
        w.character_statistics().attributes[0],
        before.attributes[0] + 3
    );
    r.change_equipment(&mut w, EquipmentSlot::Armor, None, None)
        .unwrap();
    assert_eq!(w.character_statistics().attributes[0], before.attributes[0]);
}
