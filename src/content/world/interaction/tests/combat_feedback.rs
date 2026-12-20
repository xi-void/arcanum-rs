use super::*;
use crate::content::{character::EquipmentSlot, travel::Clock};
use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};
use shrouded_hills::{arrive, checkpoint, restore};

const MAGE: &str = "000000000000000018f256897697d2d0000e739f00000000";
const TECH: &str = "000000000000000018f2569a7c7cf4b8000e739f00000001";

fn grant(w: &mut InteractiveWorld, r: &mut InventoryReader, proto: u32) -> String {
    w.player_command(
        r.resources(),
        PlayerCommand::AddItem(SerializedPrototypeId(proto), 1),
    )
    .unwrap()["items"][0]
        .as_str()
        .unwrap()
        .to_owned()
}

fn export(w: &InteractiveWorld, s: &mut save::State, label: &str) {
    snapshot(w, s);
    s.camera_offset = None;
    let stats = w.character_statistics();
    eprintln!(
        "{label} {:?} attributes {:?} changes {:?} HP {}/{} AC {} resists {:?} poison {} time {}",
        s.tile,
        stats.attributes,
        stats.attribute_changes,
        stats.current_health,
        stats.max_health,
        stats.armor_class,
        stats.resistance,
        stats.poison_level,
        w.game_second
    );
    if std::env::var("ARCANUM_M165_EXPORT").as_deref() == Ok("1") {
        let name = format!("M165 - {label}");
        let store = save::Store::user().unwrap();
        assert!(
            store
                .directory()
                .ends_with("m165-playtest/arcanum-rs/saves")
        );
        let old = store
            .slots()
            .unwrap()
            .into_iter()
            .find(|slot| slot.metadata.as_ref().is_ok_and(|m| m.name == name));
        pit::write_playtest(s, &name, old.as_ref().map(|slot| slot.id.as_str()));
    }
}

#[test]
#[ignore = "requires installed UAP and the isolated Schuyler Esquire checkpoint"]
fn installed_m165_bullseye() {
    let mut s = checkpoint("000000000000000018f299976febe91000002e9a00000006");
    // Keep the same nearby zombie and illumination for both weapon skills.
    s.tile = (100, 92);
    let (mut w, mut r) = restore(&s);
    let key = *w
        .cache
        .active_actors
        .keys()
        .find(|&&k| w.cache.npc(k).is_some_and(|(_, at)| at == (99, 92)))
        .unwrap();
    let inspect = |w: &mut InteractiveWorld, r: &mut InventoryReader| {
        w.cache.hover = Some(key);
        let npc = r.examined_npc(w).unwrap();
        assert_eq!(npc.name, "Zombie");
        npc.combat_hint.unwrap()
    };
    w.set_turn_based(true);
    w.toggle_combat();
    let gun = inspect(&mut w, &mut r);
    assert_eq!(
        gun,
        TargetInfo {
            percent: 119,
            light: true,
            ..Default::default()
        }
    );
    w.toggle_combat();
    let rifle_id = loop {
        r.arrange(&mut w, None, true).unwrap();
        let pack = r.contents(&w, None).unwrap();
        let rifle = pack.equipment.iter().find(|i| i.prototype == 6065).unwrap();
        if (0..pack.rows * pack.columns).any(|cell| pack.fits(rifle, cell, true)) {
            break rifle.id.clone();
        }
        gifts::make_space(&mut w, &mut r);
    };
    r.change_equipment(&mut w, EquipmentSlot::Weapon, None, None)
        .unwrap();
    w.player_command(r.resources(), PlayerCommand::SetSkill("melee".into(), 5))
        .unwrap();
    w.toggle_combat();
    let clear = TargetInfo {
        percent: 125,
        ..Default::default()
    };
    for training in 0..=3 {
        let stats = w.character_statistics();
        w.cache
            .inventory
            .character
            .train(2, training, &stats)
            .unwrap();
        assert_eq!(
            inspect(&mut w, &mut r),
            if training >= 2 { clear } else { gun }
        );
        if training == 2 {
            export(&w, &mut s, "Expert melee");
        }
    }
    let (mut w, mut r) = restore(&s);
    assert_eq!(w.character_statistics().skills[2].training, 2);
    assert_eq!(inspect(&mut w, &mut r), clear);
    r.change_equipment(&mut w, EquipmentSlot::Weapon, Some(&rifle_id), None)
        .unwrap();
    assert_eq!(inspect(&mut w, &mut r), gun);
}

#[test]
#[ignore = "requires installed UAP and isolated M163 campaign saves"]
fn installed_m165_traps() {
    for (slot, name) in [(MAGE, "Raethrys"), (TECH, "Esquire")] {
        for (map, tile, script, label) in [
            (5002, (99, 94), 30006, "Schuyler"),
            (5032, (2035, 1927), 30005, "Vendigroth"),
        ] {
            let mut s = checkpoint(slot);
            let (mut original, _) = restore(&s);
            let (mut w, _) = arrive(&mut original, &mut s, map, (tile.0 + 1, tile.1));
            let now = Clock::from_save(s.clock).game_second(Duration::ZERO);
            w.update_ability_time(now);
            let trap = w.cache.floor_trap(tile).unwrap().clone();
            let report = trap.report(w.script_state());
            eprintln!("{report}");
            assert_eq!(report["script"], script);
            assert_eq!(report["state"], "armed");
            export(&w, &mut s, &format!("{label} - {name}"));
            let (mut w, mut r) = restore(&s);
            let before = w.character_statistics();
            let mut tick = 0;
            w.walk_to_tile(tile, false).unwrap();
            for i in 1..=12 {
                tick = i;
                w.advance_player(Duration::from_millis(i * 500), None);
                r.tick_tile_scripts(&mut w);
                if !w.player_moving() {
                    break;
                }
            }
            if w.cache.floor_trap(tile).is_some() {
                assert_eq!(trap.report(w.script_state())["state"], "discovered");
                walk(&mut w, &mut r, tile, &mut tick);
            }
            assert_eq!(trap.report(w.script_state())["state"], "triggered");
            assert_eq!(w.player_map_position().unwrap().0, tile);
            let after = w.character_statistics();
            eprintln!(
                "after HP {} poison {} fx {} notice {:?}",
                after.current_health,
                after.poison_level,
                w.cache.effect_report(),
                w.notice
            );
            let poison = script == 30006;
            let effects = w.cache.effect_report();
            let entry = if poison { 60 } else { 50 };
            let hit = effects
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["entry"] == entry)
                .unwrap();
            assert_eq!(hit["playback"]["layers"].as_array().unwrap().len(), 2);
            assert_eq!(hit["playback"]["additive"], true);
            assert_eq!(hit["playback"]["light"], true);
            w.advance_effects(Duration::from_millis(1));
            let (channel, low, high) = if poison {
                (crate::content::vitals::Channel::Poison, 10, 50)
            } else {
                (crate::content::vitals::Channel::Electrical, 5, 50)
            };
            let amount = if poison {
                assert_eq!(before.current_health, after.current_health);
                after.poison_level - before.poison_level
            } else {
                assert_eq!(before.poison_level, after.poison_level);
                (before.current_health - after.current_health) as i32
            };
            assert!(
                (channel.after_resistance(low, &before.resistance)
                    ..=channel.after_resistance(high, &before.resistance))
                    .contains(&amount)
            );
            assert_eq!(w.take_poison_notice().is_some(), poison);
            assert!(w.take_poison_notice().is_none());
            let sounds: Vec<_> = w
                .take_sounds()
                .filter_map(|s| match s {
                    SoundEvent::Effect(id) => Some(id),
                    _ => None,
                })
                .collect();
            assert_eq!(sounds.contains(&24105), !poison);
            assert_eq!(sounds.contains(&3006), poison);
            if poison && slot == MAGE {
                export(&w, &mut s, "Active poison");
            }
            snapshot(&w, &mut s);
            let (mut w, _) = restore(&s);
            assert!(w.cache.floor_trap(tile).is_none());
            assert_eq!(w.character_statistics().poison_level, after.poison_level);
            w.update_ability_time(now + 15);
            assert_eq!(
                w.character_statistics().current_health,
                after.current_health - i64::from(poison)
            );
            w.update_ability_time(now + 120);
            assert_eq!(
                w.character_statistics().poison_level,
                (after.poison_level - after.poison_recovery).max(0)
            );
        }
    }
}

#[test]
#[ignore = "requires installed UAP"]
fn installed_m165_equipment_and_wine() {
    use EquipmentSlot::*;
    let (mut w, mut r, mut s) = crash_site::opening(false);
    let base = w.character_statistics();
    assert_eq!(base.attribute_changes, [0; 8]);
    let helmet = grant(&mut w, &mut r, 8071);
    let gloves = grant(&mut w, &mut r, 8200);
    let wine = grant(&mut w, &mut r, 10113);
    r.change_equipment(&mut w, Helmet, Some(&helmet), None)
        .unwrap();
    r.change_equipment(&mut w, Gauntlet, Some(&gloves), None)
        .unwrap();
    let stats = w.character_statistics();
    eprintln!("gear {:?} {:?}", stats.attributes, stats.attribute_changes);
    assert_eq!(stats.attribute_changes[5], -1);
    assert_eq!(stats.attribute_changes[1], 1);
    let ratings = |r: &mut InventoryReader, w: &InteractiveWorld| {
        r.contents(w, None).unwrap().ratings.unwrap()
    };
    let bare = ratings(&mut r, &w);
    eprintln!("unarmed {bare:?}");
    for proto in [6117, 6053, 6058] {
        let weapon = grant(&mut w, &mut r, proto);
        r.change_equipment(&mut w, Weapon, Some(&weapon), None)
            .unwrap();
        let info = ratings(&mut r, &w);
        eprintln!("{proto} {info:?}");
        assert_ne!(info.damage, bare.damage);
        assert_eq!(
            info.damage[1],
            if proto == 6058 { [10, 35] } else { [0, 0] }
        );
    }
    for (slot, proto) in [(Shield, 8070), (Armor, 8111)] {
        let gear = grant(&mut w, &mut r, proto);
        r.change_equipment(&mut w, slot, Some(&gear), None).unwrap();
        let info = ratings(&mut r, &w);
        eprintln!("{proto} {info:?}");
        assert!(info.ac > bare.ac);
    }
    export(&w, &mut s, "Equipment");
    r.use_backpack_item(&mut w, &wine, true).unwrap();
    let drunk = w.character_statistics();
    assert_eq!(drunk.attributes[4], base.attributes[4] - 3);
    assert_eq!(drunk.attribute_changes[4], -1);
    assert_eq!(drunk.attribute_changes[1], 0);
    export(&w, &mut s, "Wine and gloves");
    let (mut w, mut r) = restore(&s);
    assert_eq!(
        w.character_statistics().attribute_changes,
        drunk.attribute_changes
    );
    let end = w.game_second + 360 * 8;
    w.update_ability_time(end);
    r.tick_magick(&mut w, end, Duration::ZERO);
    assert_eq!(
        w.character_statistics().attribute_changes,
        stats.attribute_changes
    );
    for slot in [Gauntlet, Helmet] {
        r.change_equipment(&mut w, slot, None, None).unwrap();
    }
    assert_eq!(
        w.character_statistics().attribute_changes,
        base.attribute_changes
    );
}

#[test]
#[ignore = "requires installed UAP consumables, maps and spell programs"]
fn installed_m165_cures_and_transition() {
    const RESUME: &str = "ARCANUM_M165_RESUME";
    if std::env::var_os(RESUME).is_some() {
        let state = checkpoint("auto");
        let (mut w, mut reader) = restore(&state);
        let before = w.character_statistics();
        assert_eq!(before.poison_level, 218);
        assert_eq!(before.attribute_changes[..2], [-1, -1]);
        assert!(w.take_poison_notice().is_none());
        let now = w.game_second;
        w.update_ability_time(now + 14);
        assert_eq!(
            w.character_statistics().current_health,
            before.current_health
        );
        w.update_ability_time(now + 15);
        assert_eq!(
            w.character_statistics().current_health,
            before.current_health - 2
        );
        let potion = grant(&mut w, &mut reader, 10157);
        reader.use_backpack_item(&mut w, &potion, true).unwrap();
        let after = w.character_statistics();
        eprintln!(
            "Heal Poison {} to {}",
            before.poison_level, after.poison_level
        );
        assert!(after.poison_level < before.poison_level);
        return;
    }
    let (mut w, mut r, mut s) = crash_site::opening(false);
    let dose = grant(&mut w, &mut r, 10095);
    let antidote = grant(&mut w, &mut r, 10097);
    let before = w.character_statistics();
    r.use_backpack_item(&mut w, &dose, true).unwrap();
    let poisoned = w.character_statistics();
    let level = crate::content::vitals::Channel::Poison.after_resistance(290, &before.resistance);
    assert_eq!(poisoned.poison_level, level);
    assert_eq!(poisoned.attribute_changes[..2], [-1, -1]);
    assert_eq!(poisoned.attributes[0], before.attributes[0] - level / 100);
    assert_eq!(poisoned.attributes[1], before.attributes[1] - level / 100);
    export(&w, &mut s, "Strong Poison");
    let temp = save::Store::temporary();
    save_at(&w, &mut s, &temp, "Poisoned");
    void::restore_in_fresh_process(&temp, RESUME);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5002, (100, 94));
    assert_eq!(w.character_statistics().poison_level, level);
    assert_eq!(w.character_statistics().attribute_changes[..2], [-1, -1]);
    r.use_backpack_item(&mut w, &antidote, true).unwrap();
    assert_eq!(w.character_statistics().poison_level, level - 80);
    assert_eq!(
        w.character_statistics().attributes[0],
        before.attributes[0] - (level - 80) / 100
    );
    for cured in [50, 100, 150] {
        entangle::cast_on(&mut w, &mut r, 61, None);
        assert_eq!(
            w.character_statistics().poison_level,
            (level - 80 - cured).max(0)
        );
    }
    assert_eq!(w.character_statistics().attributes, before.attributes);
    assert!(w.cache.inventory.character.poison_timer.is_none());
    entangle::cast_on(&mut w, &mut r, 15, None);
    let enhanced = w.character_statistics();
    assert_eq!(enhanced.attributes[0], before.attributes[0] + 4);
    assert_eq!(enhanced.attribute_changes[0], 1);
}

#[test]
#[ignore = "requires installed UAP NPC and item records"]
fn installed_m165_sources() {
    use crate::{prototype, sector::objects};
    let (w, mut reader, _) = crash_site::opening(false);
    let vfs = reader.resources();
    let mut weapons = Vec::new();
    let mut creatures = Vec::new();
    let paths: Vec<_> = vfs
        .paths_with_prefix("proto/")
        .into_iter()
        .filter(|p| p.ends_with(".pro") && vfs.resolve(p).unwrap().winner().is_some())
        .map(str::to_owned)
        .collect();
    for path in paths {
        let (_, bytes) =
            crate::content::read_bounded(vfs, &path, prototype::MAX_PROTOTYPE_BYTES).unwrap();
        let h = prototype::decode_header(&bytes).unwrap();
        if !matches!(h.object_type, 5 | 9 | 16) {
            continue;
        }
        let p = objects::prototype_defaults(&bytes, h.id, h.object_type).unwrap();
        if p.natural_damage[3] > 0 {
            creatures.push((
                h.id.0,
                p.description,
                p.natural_damage[2],
                p.natural_damage[3],
            ));
        }
        if let Some(item) = &p.item {
            if item.damage.iter().any(|d| d[1] > 0) {
                weapons.push((h.id.0, p.description, item.damage.map(|d| d[1])));
            }
            match h.id.0 {
                10085 => assert_eq!(item.spells[0], Some(164)),
                10095 => assert_eq!(item.spells[0], Some(171)),
                10097 => assert_eq!(item.spells[0], Some(152)),
                10113 => assert_eq!(item.spells[0], Some(172)),
                10157 => assert_eq!(p.appearance.use_script, Some(30282)),
                _ => {}
            }
        }
    }
    assert_eq!(
        weapons,
        [
            (6058, Some(6038), [10, 35, 0]),
            (6115, Some(6095), [1, 20, 0]),
            (6151, Some(6131), [20, 40, 0]),
            (6167, Some(6147), [10, 30, 0])
        ]
    );
    assert!(creatures.contains(&(28372, Some(28352), 50, 75)));
    assert_eq!(creatures.len(), 28);
    let mut inventories = std::collections::BTreeMap::new();
    let mut prototypes = mobile::population::Prototypes::default();
    let index = w.mobile_index.get().unwrap();
    for path in mobile::population::paths(vfs, &w.map) {
        let (_, bytes) =
            crate::content::read_bounded(vfs, &path, prototype::MAX_PROTOTYPE_BYTES).unwrap();
        let obj = objects::decode_instance(&bytes).unwrap();
        if obj.category != 16 {
            continue;
        }
        let p = prototypes.get(vfs, &obj).unwrap();
        let f = mobile::population::Effective::new(&obj, Some(&p)).appearance;
        if let Some(dialogue @ (1012 | 1626 | 1672)) = f.dialog_script {
            assert_eq!(p.defaults.inventory_source, Some(0));
            let items = inventories.entry(dialogue).or_insert_with(Vec::new);
            for id in index.members(obj.id) {
                let path = index.path(id).unwrap();
                let (_, bytes) =
                    crate::content::read_bounded(vfs, path, prototype::MAX_PROTOTYPE_BYTES)
                        .unwrap();
                let child = objects::decode_instance(&bytes).unwrap();
                items.push(child.prototype.0);
            }
            items.sort_unstable();
        }
    }
    assert_eq!(inventories[&1012], [6058, 10085]); // Grunwalde
    assert_eq!(inventories[&1626], [8062]); // Adkin Chambers
    assert!(inventories[&1672].contains(&10095)); // Sir Garrick Stout
}
