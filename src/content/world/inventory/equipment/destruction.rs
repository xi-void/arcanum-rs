//! Synthetic InsertItem on original gear. No installed wearable has this callback.
use super::{
    wearables::{grant, virgil},
    *,
};
use crate::content::{tests::Fixture, world::npc::tests::scene_at};
use EquipmentSlot::*;

fn scripts(r: &mut InventoryReader) -> Fixture {
    let files = Fixture::new();
    // Set a flag, destroy the attachee, then award quest XP. The reward
    // distinguishes one execution from repeated writes of the same flag.
    let bytes = script::tests::original_rows(
        4,
        &[
            (108, 100),
            (112, 3),
            (120, 3100),
            (240, 68),
            (244, 1),
            (372, 63),
            (376, 0x0315),
            (388, 1),
            (504, 1),
        ],
    );
    files.write("scr/59999consume.scr", &bytes);
    r.vfs.mount_directory(&files.0).unwrap();
    files
}

fn attach(w: &mut InteractiveWorld, key: &str) {
    let id = parse_id(key).unwrap();
    let item = &mut w.cache.inventory.state.changes.get_mut(&id).unwrap().item;
    item.scripted = true;
    item.stats.carry_scripts[0].0 = 59999;
}

fn consumed(w: &InteractiveWorld, key: &str) {
    let id = parse_id(key).unwrap();
    let change = &w.cache.inventory.state.changes[&id];
    assert_eq!(change.place, Place::Consumed);
    assert_eq!(change.slot, None);
    assert!(!w.cache.inventory.wielded.contains_key(&id));
}

fn scene(save: Option<&InteractiveWorld>) -> (InteractiveWorld, InventoryReader) {
    scene_at("5011", Some((80, 102)), save)
}

fn snapshot(w: &InteractiveWorld) -> (Value, script::State, Option<u32>, u64) {
    (
        json!(w.save_objects()),
        w.script_state().clone(),
        w.player_appearance(),
        w.inventory_revision(),
    )
}

#[test]
#[ignore = "requires installed armor, wield scripts and body ART"]
fn incoming_armor_is_consumed_without_wielding() {
    let (mut w, mut r) = scene(None);
    let _files = scripts(&mut r);
    let suit = w.cache.inventory.equipped(Armor).unwrap().item.id.key();
    let armor = grant(&mut w, &mut r, 8068);
    attach(&mut w, &armor);
    let before = w.character_statistics();
    let bare = w.cache.inventory.body_art(None).unwrap();
    let result = r
        .change_equipment(&mut w, Armor, Some(&armor), None)
        .unwrap();
    assert!(w.script_state().global_flag(3100));
    consumed(&w, &armor);
    assert!(w.cache.inventory.equipped(Armor).is_none());
    assert_eq!(w.player_appearance(), Some(bare));
    assert_eq!(
        w.character_statistics().reaction_adjustment,
        before.reaction_adjustment
    );
    assert!(result["equipped"].is_null());
    assert_eq!(result["consumed"], json!([armor]));
    assert_eq!(result["unequipped"][0], suit);
    let returned = &w.cache.inventory.state.changes[&parse_id(&suit).unwrap()];
    assert_eq!(returned.place, Place::Owned(Owner::Player));
    assert_eq!(result["unequipped"][1], json!(returned.slot));
}

#[test]
#[ignore = "requires installed armor, wield scripts and body ART"]
fn displaced_armor_is_consumed_and_replacement_survives() {
    let (mut w, mut r) = scene(None);
    let _files = scripts(&mut r);
    let suit = w.cache.inventory.equipped(Armor).unwrap().item.id.key();
    attach(&mut w, &suit);
    let armor = grant(&mut w, &mut r, 8068);
    let before = w.character_statistics();
    let result = r
        .change_equipment(&mut w, Armor, Some(&armor), None)
        .unwrap();
    consumed(&w, &suit);
    assert_eq!(result["equipped"], armor);
    assert!(result["unequipped"].is_null());
    assert_eq!(result["consumed"], json!([suit]));
    assert_eq!(
        w.character_statistics().reaction_adjustment,
        before.reaction_adjustment - 10
    );
    let worn = &w.cache.inventory.equipped(Armor).unwrap().item;
    assert_eq!(
        w.player_appearance(),
        Some(w.cache.inventory.body_art(Some(worn)).unwrap())
    );
}

#[test]
#[ignore = "requires installed armor and XP rules"]
fn both_armor_callbacks_commit_once_and_survive_reload() {
    let (mut w, mut r) = scene(None);
    let _files = scripts(&mut r);
    let suit = w.cache.inventory.equipped(Armor).unwrap().item.id.key();
    let armor = grant(&mut w, &mut r, 8068);
    attach(&mut w, &suit);
    attach(&mut w, &armor);
    // The displaced item has staged its removal, flag and XP by the time the
    // incoming insertion fails. None of those changes may escape.
    w.cache.scripts.replacements.insert(
        armor.clone(),
        BTreeMap::from([(script::Event::InsertItem, 59998)]),
    );
    let before = snapshot(&w);
    assert!(
        r.change_equipment(&mut w, Armor, Some(&armor), None)
            .unwrap_err()
            .contains("59998")
    );
    assert_eq!(snapshot(&w), before);
    w.cache.scripts.replacements.remove(&armor);
    let xp = w.character_statistics().base[18] + 2 * w.progression_rules().reward(1).unwrap();
    let result = r
        .change_equipment(&mut w, Armor, Some(&armor), None)
        .unwrap();
    assert_eq!(w.character_statistics().base[18], xp);
    assert_eq!(
        w.script_state().last_item_event.as_ref().unwrap()["attachment"]["owner"],
        armor
    );
    consumed(&w, &suit);
    consumed(&w, &armor);
    assert!(result["equipped"].is_null() && result["unequipped"].is_null());
    assert_eq!(result["consumed"], json!([suit, armor]));
    let (mut w, mut r) = scene(Some(&w));
    for key in [&armor, &suit] {
        consumed(&w, key);
        assert!(r.change_equipment(&mut w, Armor, Some(key), None).is_err());
    }
    assert_eq!(w.character_statistics().base[18], xp);
    assert!(w.script_state().global_flag(3100));
    assert_eq!(
        w.player_appearance(),
        Some(w.cache.inventory.body_art(None).unwrap())
    );
}

#[test]
#[ignore = "requires installed helmets and wield scripts"]
fn unequip_checks_room_before_consumption_and_removes_bonuses() {
    let (mut w, mut r) = scene(None);
    let _files = scripts(&mut r);
    let key = grant(&mut w, &mut r, 8071);
    let bare = w.character_statistics();
    r.change_equipment(&mut w, Helmet, Some(&key), None)
        .unwrap();
    assert_eq!(
        w.character_statistics().attributes[5],
        bare.attributes[5] - 1
    );
    attach(&mut w, &key);
    // Let the existing gold cover the whole grid for the rejection.
    let gold = w
        .cache
        .inventory
        .state
        .changes
        .values()
        .find(|c| c.item.category == 8)
        .unwrap()
        .item
        .id;
    let cells = &mut w
        .cache
        .inventory
        .state
        .changes
        .get_mut(&gold)
        .unwrap()
        .item
        .footprint
        .cells;
    let size = std::mem::replace(cells, [COLUMNS, Owner::Player.rows()]);
    let before = snapshot(&w);
    let inventory = w.inspect_inventory(&mut r.vfs, "player").unwrap();
    assert!(
        r.change_equipment(&mut w, Helmet, None, None)
            .unwrap_err()
            .contains("No room")
    );
    assert_eq!(snapshot(&w), before);
    assert_eq!(
        w.inspect_inventory(&mut r.vfs, "player").unwrap(),
        inventory
    );
    w.cache
        .inventory
        .state
        .changes
        .get_mut(&gold)
        .unwrap()
        .item
        .footprint
        .cells = size;
    let result = r.change_equipment(&mut w, Helmet, None, None).unwrap();
    consumed(&w, &key);
    assert!(result["unequipped"].is_null());
    assert_eq!(result["consumed"], json!([key]));
    assert_eq!(w.character_statistics().attributes, bare.attributes);
    assert_eq!(w.character_statistics().armor_class, bare.armor_class);
}

#[test]
#[ignore = "requires installed weapons, shield and attack ART"]
fn empty_slot_consumption_respects_weapon_and_shield_compatibility() {
    let (mut w, mut r) = scene(None);
    let _files = scripts(&mut r);
    let shield = grant(&mut w, &mut r, 8213);
    let bow = grant(&mut w, &mut r, 6117);
    let ac = w.character_statistics().armor_class;
    r.change_equipment(&mut w, Shield, Some(&shield), None)
        .unwrap();
    attach(&mut w, &bow);
    assert!(
        r.change_equipment(&mut w, Weapon, Some(&bow), None)
            .unwrap_err()
            .contains("both hands")
    );
    assert!(!w.script_state().global_flag(3100));
    r.change_equipment(&mut w, Shield, None, None).unwrap();
    attach(&mut w, &shield);
    for (slot, key) in [(Weapon, &bow), (Shield, &shield)] {
        let result = r.change_equipment(&mut w, slot, Some(key), None).unwrap();
        consumed(&w, key);
        assert!(result["equipped"].is_null());
        assert!(w.cache.inventory.equipped(slot).is_none());
        assert_eq!(w.weapon_counter().0, WeaponResource::Gold);
        assert_eq!(w.character_statistics().armor_class, ac);
    }
}

#[test]
#[ignore = "requires installed Virgil and wearable equipment"]
fn follower_replacement_honors_both_insertions() {
    let (mut w, mut r, actor) = virgil();
    let _files = scripts(&mut r);
    let npc = actor.key();
    let stats = |w: &InteractiveWorld, r: &mut InventoryReader| {
        r.target(w, abilities::Aim::Object(w.actor_order(actor).unwrap()))
            .unwrap()
            .stats
            .unwrap()
    };
    let bare = stats(&w, &mut r);
    for (destroy_old, destroy_new) in [(true, false), (false, true), (true, true)] {
        let old = grant(&mut w, &mut r, 8071);
        let new = grant(&mut w, &mut r, 8287);
        assert_eq!(
            r.transfer(&mut w, &old, "player", &npc, None).unwrap()["auto_equipped"],
            true
        );
        if destroy_old {
            attach(&mut w, &old);
        }
        if destroy_new {
            attach(&mut w, &new);
        }
        let xp = w.character_statistics().base[18];
        let result = r.transfer(&mut w, &new, "player", &npc, None).unwrap();
        let count = i32::from(destroy_old) + i32::from(destroy_new);
        assert_eq!(
            w.character_statistics().base[18],
            xp + count * w.progression_rules().reward(1).unwrap()
        );
        assert_eq!(result["consumed"].as_array().unwrap().len(), count as usize);
        if destroy_old {
            consumed(&w, &old);
            assert!(result["unequipped"].is_null());
        } else {
            let change = &w.cache.inventory.state.changes[&parse_id(&old).unwrap()];
            assert_eq!(change.place, Place::Owned(w.actor_owner(actor)));
            assert!(change.slot.is_some());
            assert_eq!(result["unequipped"], json!([old, change.slot]));
            assert!(!w.cache.inventory.wielded.contains_key(&change.item.id));
        }
        let worn = w.cache.inventory.equipment_change(Some(actor), Helmet);
        if destroy_new {
            consumed(&w, &new);
            assert!(worn.is_none());
            assert_eq!(result["to"]["kind"], "consumed");
            assert_eq!(result["auto_equipped"], false);
            let after = stats(&w, &mut r);
            assert_eq!(after.attributes, bare.attributes);
            assert_eq!(after.armor_class, bare.armor_class);
        } else {
            assert_eq!(worn.unwrap().item.id.key(), new);
            assert_eq!(result["auto_equipped"], true);
            r.transfer(&mut w, &new, &npc, "player", None).unwrap();
        }
    }
}
