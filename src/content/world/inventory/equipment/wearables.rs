use super::*;
use crate::content::world::npc::tests::{campaign_at, scene_at};

pub(super) fn grant(w: &mut InteractiveWorld, r: &mut InventoryReader, proto: u32) -> String {
    w.player_command(
        &mut r.vfs,
        crate::developer::PlayerCommand::AddItem(crate::prototype::SerializedPrototypeId(proto), 1),
    )
    .unwrap()["items"][0]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
#[ignore = "requires installed Virgil and party portraits"]
fn installed_m165_follower_poison() {
    let (mut w, mut reader, actor) = virgil();
    let key = w.actor_order(actor).unwrap();
    let mut target = reader
        .target(&w, crate::content::world::abilities::Aim::Object(key))
        .unwrap();
    let poison = crate::content::vitals::Channel::Poison;
    let before = target.stats.as_ref().unwrap().current_health;
    w.cache.inventory.change_vitals(&mut target, poison, 101);
    let portrait = |w: &InteractiveWorld, r: &mut InventoryReader| {
        r.party_portraits(w)
            .into_iter()
            .find(|p| p.id == actor.key())
            .unwrap()
    };
    assert_eq!(portrait(&w, &mut reader).poison_level, 101);
    assert!(w.take_poison_notice().is_none());
    let (mut w, mut reader) = campaign_at((92960, 82595), Some(&w));
    let showing = portrait(&w, &mut reader);
    assert_eq!(showing.poison_level, 101);
    assert_eq!(showing.health[0], before - 2);
    w.update_ability_time(15);
    assert_eq!(portrait(&w, &mut reader).health[0], before - 3);
    assert_eq!(w.character_statistics().poison_level, 0);
}

#[test]
#[ignore = "requires installed original armour prototypes and SCRs"]
fn installed_head_and_hand_slot_prototypes_support_wielding() {
    let (mut w, mut r) = scene_at("5011", Some((80, 102)), None);
    let prototypes: Vec<_> = r
        .vfs
        .paths_with_prefix("proto/008")
        .into_iter()
        .filter_map(|p| {
            p.strip_prefix("proto/")?
                .split_once(" - ")?
                .0
                .parse::<u32>()
                .ok()
        })
        .collect();
    let mut helmets = Vec::new();
    let mut gloves = Vec::new();
    let body = w.player_appearance();
    for prototype in prototypes {
        let id = crate::prototype::SerializedPrototypeId(prototype);
        let (_, bytes) = crate::content::sector::read_static_prototype(&mut r.vfs, id).unwrap();
        let defaults = objects::prototype_defaults(&bytes, id, 7).unwrap();
        let Some(slot) = [EquipmentSlot::Helmet, EquipmentSlot::Gauntlet]
            .into_iter()
            .find(|s| s.accepts(7, defaults.inventory_art, 0))
        else {
            continue;
        };
        if slot == EquipmentSlot::Helmet {
            helmets.push(prototype);
        } else {
            gloves.push(prototype);
        }
        let key = grant(&mut w, &mut r, prototype);
        r.change_equipment(&mut w, slot, Some(&key), None)
            .unwrap_or_else(|e| panic!("{slot:?} prototype {prototype}: {e}"));
        let entry = r
            .contents(&w, None)
            .unwrap()
            .equipment
            .into_iter()
            .find(|e| e.id == key)
            .unwrap();
        assert_eq!(entry.equipment, Some(slot));
        assert!(entry.icon.is_ok(), "{prototype}: {:?}", entry.icon.err());
        assert_eq!(w.player_appearance(), body);
        r.change_equipment(&mut w, slot, None, None).unwrap();
        r.drop_item(&mut w, &key).unwrap();
    }
    for id in [8071, 8201, 8204, 8219, 8224, 8284, 8285, 8286, 8287] {
        assert!(
            helmets.contains(&id),
            "missing installed head-slot prototype {id}"
        );
    }
    for id in [8076, 8198, 8200, 8291] {
        assert!(
            gloves.contains(&id),
            "missing installed hand-slot prototype {id}"
        );
    }
    eprintln!(
        "Verified {} head and {} hand prototypes",
        helmets.len(),
        gloves.len()
    );
}

#[test]
#[ignore = "requires installed armour, aptitude rules, wield scripts and save resources"]
fn installed_wearable_bonuses_and_replacement_survive_reload() {
    use EquipmentSlot::*;
    let scene = |save: Option<&InteractiveWorld>| scene_at("5011", Some((80, 102)), save);
    let (mut w, mut r) = scene(None);
    let ordinary = grant(&mut w, &mut r, 8071);
    let arcane = grant(&mut w, &mut r, 8287);
    let medallion = grant(&mut w, &mut r, 8180);
    let dex_gloves = grant(&mut w, &mut r, 8200);
    let chain = grant(&mut w, &mut r, 8198);
    // Keep the invested rank below the Dexterity cap so a penalty is visible.
    w.cache.inventory.character.basic_skills[5] = 1;
    let bare = w.character_statistics();
    r.change_equipment(&mut w, Helmet, Some(&ordinary), None)
        .unwrap();
    assert!(
        r.change_equipment(&mut w, Gauntlet, Some(&arcane), None)
            .is_err()
    );
    let helmet = w.character_statistics();
    assert_eq!(helmet.attributes[5], bare.attributes[5] - 1);
    assert_eq!(helmet.armor_class, bare.armor_class + 2);
    assert_eq!(helmet.resistance[0], bare.resistance[0] + 5);
    r.change_equipment(&mut w, Helmet, Some(&arcane), None)
        .unwrap();
    r.change_equipment(&mut w, Medallion, Some(&medallion), None)
        .unwrap();
    r.change_equipment(&mut w, Gauntlet, Some(&dex_gloves), None)
        .unwrap();
    for (magic, tech, ac, dr, beauty, dexterity) in [
        (0, 0, 15, 16, 1, 1),
        (20, 0, 20, 20, 2, 2),
        (0, 20, 10, 12, 0, 0),
    ] {
        w.cache.inventory.character.base[22] = magic;
        w.cache.inventory.character.base[23] = tech;
        w.cache.update_character_movement();
        let s = w.character_statistics();
        assert_eq!(s.attributes[3], bare.attributes[3] + beauty);
        assert_eq!(s.attributes[1], bare.attributes[1] + dexterity);
        assert_eq!(s.attributes[5], bare.attributes[5] - 1);
        // These gloves also contribute physical resistance.
        let gloves = &w.cache.inventory.equipped(Gauntlet).unwrap().item.stats;
        assert_eq!(
            s.armor_class - s.ac_adjustment,
            bare.armor_class - bare.ac_adjustment + ac + gloves.armor_class.unwrap_or(0)
        );
        assert_eq!(
            s.resistance[0],
            bare.resistance[0] + dr + gloves.resistance.unwrap_or_default()[0].unwrap_or(0)
        );
    }
    w.cache.inventory.character.base[23] = 0;
    w.cache.update_character_movement();
    let (mut w, mut r) = scene(Some(&w));
    assert_eq!(
        w.cache.inventory.equipped(Helmet).unwrap().item.id.key(),
        arcane
    );
    assert_eq!(
        w.character_statistics().attributes[3],
        bare.attributes[3] + 1
    );
    for _ in 0..2 {
        r.change_equipment(&mut w, Gauntlet, Some(&chain), None)
            .unwrap();
        let worn = w.character_statistics();
        assert_eq!(worn.attributes[1], bare.attributes[1]);
        assert_eq!(worn.skills[5].level, bare.skills[5].level - 1);
        r.change_equipment(&mut w, Gauntlet, None, None).unwrap();
        assert_eq!(
            w.character_statistics().skills[5].level,
            bare.skills[5].level
        );
    }
    for slot in [Helmet, Medallion] {
        r.change_equipment(&mut w, slot, None, None).unwrap();
    }
    assert_eq!(w.character_statistics().attributes, bare.attributes);
    for (proto, slot) in [
        (8291, Gauntlet),
        (8076, Gauntlet),
        (8194, Boots),
        (8258, Armor),
        (8295, Ring2),
    ] {
        let item = grant(&mut w, &mut r, proto);
        r.change_equipment(&mut w, slot, Some(&item), None).unwrap();
        r.change_equipment(&mut w, slot, None, None).unwrap();
    }
}

#[test]
#[ignore = "requires installed stat-dependent eyeglasses and original saves"]
fn installed_wearable_conditional_snapshots_the_unhelmeted_wearer() {
    let scene = |save: Option<&InteractiveWorld>| scene_at("5011", Some((80, 102)), save);
    let (mut w, mut r) = scene(None);
    let glasses = grant(&mut w, &mut r, 8204);
    let helmet = grant(&mut w, &mut r, 8071);
    let head = EquipmentSlot::Helmet;
    r.change_equipment(&mut w, head, Some(&helmet), None)
        .unwrap();
    assert_eq!(w.character_statistics().attributes[5], 7);
    r.change_equipment(&mut w, head, Some(&glasses), None)
        .unwrap();
    assert_eq!(w.character_statistics().attributes[5], 7);
    w.cache.inventory.character.base[5] = 7;
    let (mut w, mut r) = scene(Some(&w));
    assert_eq!(w.character_statistics().attributes[5], 6);
    r.change_equipment(&mut w, head, None, None).unwrap();
    r.change_equipment(&mut w, head, Some(&glasses), None)
        .unwrap();
    assert_eq!(w.character_statistics().attributes[5], 8);
    w.cache.inventory.character.base[5] = 8;
    // Environmental aptitude changes leave the stored WieldOn branch intact.
    w.cache.inventory.character.sector_aptitude = 20;
    w.cache.inventory.refresh_worn();
    assert_eq!(w.character_statistics().attributes[5], 9);
    let (mut w, _) = scene(Some(&w));
    assert_eq!(w.character_statistics().attributes[5], 9);
    w.cache.inventory.character.base[22] += 1;
    w.cache.update_character_movement();
    assert_eq!(w.character_statistics().attributes[5], 7);
}

#[test]
#[ignore = "requires installed Tarant and the shadowshieldequipdoesnotwork save"]
fn installed_m173_shadow_shield() {
    use crate::content::{
        save,
        world::interaction::tests::{save_at, tulla},
    };
    use EquipmentSlot::Shield;

    let mut saved = save::Store::user()
        .unwrap()
        .load("000000000000000018f3868cd2b4dbd90001f96c00000007")
        .unwrap();
    let (mut w, mut r) = tulla::restore(&saved);
    let shield = &w
        .cache
        .inventory
        .state
        .changes
        .values()
        .find(|c| c.place == Place::Owned(Owner::Player) && c.item.prototype == 8216)
        .unwrap()
        .item;
    assert!(shield.identified());
    assert_eq!(shield.stats.wield_scripts.map(|a| a.0), [30304, 30305]);
    let id = shield.id;
    let key = id.key();
    let before = w.character_statistics();
    // Sold Your Soul lowers the effective alignment used by GET_STAT.
    assert_eq!(
        (before.base[19], before.alignment, before.aptitude),
        (-214, -414, 100)
    );
    r.change_equipment(&mut w, Shield, Some(&key), None)
        .unwrap();
    let check = |w: &InteractiveWorld| {
        let inv = &w.cache.inventory;
        let item = &inv.equipped(Shield).unwrap().item;
        assert_eq!(item.id, id);
        let effects = inv.wielded[&id]
            .active_modifiers(&item.stats)
            .map(|(modifier, count)| (modifier.id, count))
            .collect::<Vec<_>>();
        assert_eq!(effects, [(63, 10)]);
        let worn = w.character_statistics();
        assert_eq!(worn.ac_adjustment, before.ac_adjustment + 10);
        assert_eq!(worn.armor_class, before.armor_class + 20);
    };
    check(&w);
    // The WieldOff callback uses the stored copies even if alignment has changed.
    w.player_command(
        &mut r.vfs,
        crate::developer::PlayerCommand::SetStat("19".into(), 100),
    )
    .unwrap();
    assert_eq!(w.character_statistics().alignment, -200);
    check(&w);
    let store = save::Store::temporary();
    save_at(&w, &mut saved, &store, "Wearing Shadow Shield");
    let (mut w, mut r) = tulla::restore(&store.load("auto").unwrap());
    check(&w);
    r.change_equipment(&mut w, Shield, None, None).unwrap();
    assert_eq!(w.character_statistics().armor_class, before.armor_class);
    assert!(!w.cache.inventory.wielded.contains_key(&id));
    save_at(&w, &mut saved, &store, "Removed Shadow Shield");
    let (mut w, mut r) = tulla::restore(&store.load("auto").unwrap());
    std::fs::remove_dir_all(store.directory()).unwrap();
    assert_eq!(w.character_statistics().armor_class, before.armor_class);
    assert_eq!(
        w.cache.inventory.state.changes[&id].place,
        Place::Owned(Owner::Player)
    );
    r.change_equipment(&mut w, Shield, Some(&key), None)
        .unwrap();
    assert_eq!(
        w.character_statistics().armor_class,
        before.armor_class + 10
    );
}

#[test]
#[ignore = "requires installed shields, wield scripts and power rules"]
fn installed_m173_shadow_shield_replacement() {
    use EquipmentSlot::Shield;
    let (mut w, mut r) = scene_at("5011", Some((80, 102)), None);
    let ordinary = grant(&mut w, &mut r, 8210);
    let shadow = grant(&mut w, &mut r, 8216);
    let bare = w.character_statistics();
    assert_eq!(bare.aptitude, 0);
    for (alignment, copies) in [(0, 0), (200, 0), (-39, 0), (-40, 1), (-200, 3)] {
        w.cache.inventory.character.base[19] = alignment;
        r.change_equipment(&mut w, Shield, Some(&shadow), None)
            .unwrap();
        assert_eq!(
            w.character_statistics().ac_adjustment,
            bare.ac_adjustment + copies
        );
        r.change_equipment(&mut w, Shield, Some(&ordinary), None)
            .unwrap();
        assert_eq!(w.character_statistics().armor_class, bare.armor_class + 15);
        assert!(
            !w.cache
                .inventory
                .wielded
                .contains_key(&parse_id(&shadow).unwrap())
        );
    }
    r.change_equipment(&mut w, Shield, None, None).unwrap();
    assert_eq!(w.character_statistics().armor_class, bare.armor_class);
}

#[test]
#[ignore = "requires installed Dark Helm, Medallion of Beauty and wield scripts"]
fn installed_wearable_power_samples_other_worn_items() {
    let scene = |save: Option<&InteractiveWorld>| scene_at("5011", Some((80, 102)), save);
    let (mut w, mut r) = scene(None);
    let helm = grant(&mut w, &mut r, 8224);
    let charm = grant(&mut w, &mut r, 8180);
    w.cache.inventory.character.base[22] = 2;
    let before = w.character_statistics();
    assert_eq!(before.aptitude, 10);
    r.change_equipment(&mut w, EquipmentSlot::Helmet, Some(&helm), None)
        .unwrap();
    assert_eq!(w.character_statistics().aptitude, 20);
    r.change_equipment(&mut w, EquipmentSlot::Medallion, Some(&charm), None)
        .unwrap();
    assert_eq!(
        w.character_statistics().attributes[3],
        before.attributes[3] + 2
    );
    r.change_equipment(&mut w, EquipmentSlot::Helmet, None, None)
        .unwrap();
    let (mut w, mut r) = scene(Some(&w));
    assert_eq!(w.character_statistics().aptitude, 10);
    assert_eq!(
        w.character_statistics().attributes[3],
        before.attributes[3] + 2
    );
    r.change_equipment(&mut w, EquipmentSlot::Medallion, None, None)
        .unwrap();
    assert_eq!(w.character_statistics().attributes[3], before.attributes[3]);
}

#[test]
#[ignore = "requires installed campaign helmet instances with custom SCR overrides"]
fn installed_wearable_campaign_helmets_use_instance_scripts() {
    let (mut w, mut r) = campaign_at((92960, 82595), None);
    // These campaign MOBs override the base prototype's attachments.
    for (key, script) in [
        ("2:4743002295d61d4a8d2408d4ca6f8e8c", 30182),
        ("2:8b4fb68190204e4987661f4f491c10fd", 30180),
        ("2:e74fdfff61b451459c849dad6fff315d", 30030),
    ] {
        let id = parse_id(key).unwrap();
        let item = w
            .records(&mut r.vfs)
            .item(id, &w.cache.inventory.state)
            .unwrap();
        assert_eq!(item.stats.wield_scripts[0].0, script);
        if script == 30030 {
            // Daniel McPherson's mastery dialogue (1510, line 133) gives
            // the named item from his original worn slot via "in -2815".
            assert_eq!(item.authored_slot, Some(1000));
            assert_ne!(item.effective.flags.value().unwrap() & 2, 0);
            let Place::Owned(Owner::OriginalObject(_, npc)) = item.original else {
                panic!("expected Daniel's inventory")
            };
            let npc = npc.key();
            let mut facts = w.script_inventory(&mut r.vfs, &npc, None).unwrap();
            facts.dialogue_gift(2815);
            let mut scripts = w.cache.scripts.clone();
            scripts.interaction = Some(facts);
            w.commit_script_inventory(&mut r.vfs, &npc, &mut scripts)
                .unwrap();
            w.cache.scripts = scripts;
            assert_eq!(
                w.cache.inventory.state.changes[&id]
                    .item
                    .effective
                    .flags
                    .value()
                    .unwrap()
                    & 2,
                0
            );
            assert!(
                w.cache.scripts.detached[key].contains(&crate::content::script::Event::InsertItem)
            );
        } else {
            w.cache
                .inventory
                .state
                .put(item, Place::Owned(Owner::Player), Some(20));
        }
        let before = w.character_statistics();
        r.change_equipment(&mut w, EquipmentSlot::Helmet, Some(key), None)
            .unwrap();
        let worn = w.character_statistics();
        if script == 30182 {
            assert_eq!(worn.attributes[5], before.attributes[5] - 1);
            assert!(worn.resistance[0] > before.resistance[0]);
        }
        if script == 30180 {
            assert!(worn.attributes[5] > before.attributes[5]);
            assert!(worn.max_health < before.max_health && worn.max_fatigue < before.max_fatigue);
        }
        if script == 30030 {
            (w, r) = campaign_at((92960, 82595), Some(&w));
            assert_eq!(
                w.cache
                    .inventory
                    .equipped(EquipmentSlot::Helmet)
                    .unwrap()
                    .item
                    .id,
                id
            );
        }
        r.change_equipment(&mut w, EquipmentSlot::Helmet, None, None)
            .unwrap();
        let removed = w.character_statistics();
        assert_eq!(
            (removed.attributes, removed.alignment),
            (before.attributes, before.alignment)
        );
        assert_eq!(removed.max_health, before.max_health);
        r.drop_item(&mut w, key).unwrap();
    }
}

#[test]
#[ignore = "requires installed campaign hand equipment and Magnus"]
fn installed_campaign_gauntlet_overrides() {
    let (mut w, mut r) = campaign_at((62116, 65641), None);
    let id = parse_id("2:89df4ba704eebe4fb11ad438a8d1443b").unwrap();
    let gauntlets = w
        .records(&mut r.vfs)
        .item(id, &w.cache.inventory.state)
        .unwrap();
    assert_eq!(gauntlets.authored_slot, Some(1007));
    assert_eq!(gauntlets.stats.wield_scripts[0].0, 30134);
    let Place::Owned(Owner::OriginalObject(_, actor)) = gauntlets.original else {
        panic!("expected an authored NPC owner")
    };
    r.prepare_gear(&mut w, actor).unwrap();
    let worn = w
        .cache
        .inventory
        .equipment_change(Some(actor), EquipmentSlot::Gauntlet)
        .unwrap();
    assert_eq!(worn.item.id, id);
    let compare = |w: &InteractiveWorld| {
        let (resident, _) = w.cache.npc(w.actor_order(actor).unwrap()).unwrap();
        w.cache.inventory.npc_vitals(
            actor,
            &resident.prototype.as_ref().unwrap().defaults,
            &resident.instance(),
        )
    };
    let (dwarf, with_gloves) = compare(&w);
    assert_eq!(dwarf.race(), 1);
    let effect = w.cache.inventory.wielded.remove(&id).unwrap();
    let (_, without_effect) = compare(&w);
    for (attribute, amount) in [(0, 1), (1, 2), (2, 1)] {
        assert_eq!(
            with_gloves.attributes[attribute],
            without_effect.attributes[attribute] + amount
        );
    }
    assert_eq!(effect.applied.get().unwrap().branch, Some(true));
    let baneful = parse_id("2:07d43473fcb4e743a81b3117f440b860").unwrap();
    let item = w
        .records(&mut r.vfs)
        .item(baneful, &w.cache.inventory.state)
        .unwrap();
    assert_eq!(item.stats.wield_scripts[0].0, 30197);
    let Err(error) = w.cache.inventory.prepare_wield(&mut r.vfs, &item) else {
        panic!("quest timer must not be discarded")
    };
    assert!(
        error.contains("30197") && error.contains("30198"),
        "{error}"
    );
}

#[test]
#[ignore = "requires installed Kree bandit inventories"]
fn installed_wearable_kree_gear_allows_harm() {
    use crate::content::world::abilities::{Aim, Method};
    for key in [
        "2:50134be011e15b41b4e71c1ef63631e0",
        "2:75d0168b8fb0c14096c562c3b4bad231",
    ] {
        let (mut w, mut r) = campaign_at((40664, 76964), None);
        let harm = w
            .progression_rules()
            .spells
            .iter()
            .position(|s| s.name == "Harm")
            .unwrap();
        w.cache.inventory.character.colleges[harm / 5] = 1;
        let target = w.active_npc(key).unwrap();
        let fatigue = w.character_statistics().current_fatigue;
        w.select_spell(harm);
        assert!(matches!(w.ability.selected, Some(Method::Spell(id)) if id == harm));
        w.ability.request = Some((Aim::Object(target), Method::Spell(harm)));
        assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
        if w.ability.casting.is_some() {
            assert!(r.resolve_targeted_action(&mut w, Duration::from_secs(30)));
        }
        assert!(
            w.character_statistics().current_fatigue < fatigue,
            "{:?}",
            w.ability.last
        );
    }
}

pub(super) fn virgil() -> (InteractiveWorld, InventoryReader, OriginalId) {
    use crate::content::script::{Event, party::Follower};
    let at = (92960, 82595);
    let (mut w, mut r) = campaign_at(at, None);
    let actor = crate::content::world::npc::tests::actors(&w, Event::Dialogue, 1324)[0];
    let npc = actor.key();
    w.cache.scripts.followers.insert(
        npc.clone(),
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
    r.prepare_gear(&mut w, actor).unwrap();
    (w, r, actor)
}

#[test]
#[ignore = "requires installed Virgil and original equipment"]
fn installed_wearable_follower_uses_own_aptitude_and_equipment() {
    let (mut w, mut r, actor) = virgil();
    let npc = actor.key();
    let stats = |w: &InteractiveWorld| {
        let (resident, _) = w.cache.npc(w.actor_order(actor).unwrap()).unwrap();
        w.cache
            .inventory
            .npc_vitals(
                actor,
                &resident.prototype.as_ref().unwrap().defaults,
                &resident.instance(),
            )
            .1
    };
    let before = stats(&w);
    w.cache.inventory.character.base[23] = 20;
    let helmet = grant(&mut w, &mut r, 8287);
    let medallion = grant(&mut w, &mut r, 8180);
    for key in [&helmet, &medallion] {
        assert_eq!(
            r.transfer(&mut w, key, "player", &npc, None).unwrap()["auto_equipped"],
            true
        );
    }
    let worn = stats(&w);
    assert_eq!(worn.attributes[5], before.attributes[5] - 1);
    assert_eq!(worn.attribute_changes[5], -1);
    assert_eq!(worn.attribute_changes[3], 1);
    let inspected = r.contents(&w, Some(&npc)).unwrap().ratings.unwrap();
    assert_eq!(inspected.defense, worn.defense);
    assert!(worn.attributes[3] > before.attributes[3]);
    assert!(worn.armor_class > before.armor_class && worn.resistance[0] > before.resistance[0]);
    assert_eq!(w.character_statistics().attributes, [8; 8]);
    let (mut w, mut r) = campaign_at((92960, 82595), Some(&w));
    assert_eq!(stats(&w).attributes, worn.attributes);
    for key in [&medallion, &helmet] {
        r.transfer(&mut w, key, &npc, "player", None).unwrap();
    }
    assert_eq!(stats(&w).attributes, before.attributes);
    assert_eq!(stats(&w).resistance, before.resistance);

    // The party click is consumed without an order unless Ctrl is held.
    let key = w.actor_order(actor).unwrap();
    w.toggle_combat();
    assert!(!w.can_attack(key));
    assert!(w.combat_click(key));
    assert!(w.cache.inventory.combat.request.is_none());
    w.set_force_attack(true);
    assert!(w.can_attack(key));
    assert!(w.combat_click(key));
    assert_eq!(w.cache.inventory.combat.request, Some(actor));
}
