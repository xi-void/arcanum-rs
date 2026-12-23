use super::*;
use crate::prototype::SerializedPrototypeId;

const SCHEMES: &str = "000000000000000018f394d57bfa219700026ad200000001";
const HARM: &str = "000000000000000018f38b49d1184f5c000223f300000001";
const WEAKEN: &str = "000000000000000018f38b4f52380bd1000223f300000003";
const VOLLINGER: &str = "000000000000000018f356eb610514aa0001172800000003";

fn checkpoint(w: &InteractiveWorld, slot: &str, name: &str) {
    use crate::content::world::interaction::tests::{pit::write_playtest, save_at};
    let store = save::Store::user().unwrap();
    let mut state = store.load(slot).unwrap();
    state.camera_offset = None;
    let tmp = save::Store::temporary();
    save_at(w, &mut state, &tmp, name);
    tmp.load("auto").unwrap();
    std::fs::remove_dir_all(tmp.directory()).unwrap();
    if std::env::var("ARCANUM_M171_EXPORT").as_deref() == Ok("1") {
        assert!(
            store
                .directory()
                .ends_with("m171-playtest/arcanum-rs/saves")
        );
        let name = format!("M171 - {name}");
        let old = store
            .slots()
            .unwrap()
            .into_iter()
            .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name));
        write_playtest(&state, &name, old.as_ref().map(|s| s.id.as_str()));
    }
}

fn grant(w: &mut InteractiveWorld, r: &mut InventoryReader, proto: u32) -> String {
    w.grant_items(&mut r.vfs, SerializedPrototypeId(proto), 1)
        .unwrap()["items"][0]
        .as_str()
        .unwrap()
        .into()
}

fn give(w: &mut InteractiveWorld, r: &mut InventoryReader, who: &str, proto: u32) -> String {
    let item = grant(w, r, proto);
    r.transfer(w, &item, "player", who, None).unwrap();
    item
}

fn book(w: &mut InteractiveWorld, r: &mut InventoryReader, who: &str, row: i32) {
    r.talk_to_actor(w, who).unwrap();
    reply(r, w, row);
    assert!(w.conversation().is_none());
    assert_eq!(w.take_schematic_request().as_deref(), Some(who));
    assert!(w.take_schematic_request().is_none() && w.take_follower_sheet_request().is_none());
    assert_eq!(w.dialogue_diagnostic()["farewell"]["line"], 12020);
}

#[test]
#[ignore = "installed M169 Vollinger checkpoint"]
fn installed_m171_second_crafter() {
    let (mut w, mut r, _) = load_slot(VOLLINGER);
    let key = actors(&w, Event::Dialogue, 1650)[0].key();
    r.talk_to_actor(&mut w, &key).unwrap();
    if w.conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .any(|a| a.available && a.id == Some(2))
    {
        reply(&mut r, &mut w, 2);
    } else {
        for id in [3, 24, 37] {
            reply(&mut r, &mut w, id);
        }
    }
    for (line, skill) in [(52, 4), (62, 5), (62, 7)] {
        reply(&mut r, &mut w, line);
        let index = w
            .conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .position(|a| a.text == w.progression_rules().skills[skill])
            .unwrap();
        for i in [index, 0, 0] {
            assert!(r.choose_dialogue_response(&mut w, i));
        }
    }
    for id in [57, 67, 81, 89, 104, 111, 130, 134] {
        reply(&mut r, &mut w, id);
    }
    let s = r.follower_statistics(&w, &key).unwrap();
    eprintln!(
        "Vollinger {key} {:?} {:?} {:?}",
        s.degrees, s.expertise, s.base
    );
    book(&mut w, &mut r, &key, 148);
    for proto in [10087, 10088] {
        w.create_script_item(&mut r.vfs, SerializedPrototypeId(proto), &key)
            .unwrap();
    }
    checkpoint(&w, VOLLINGER, "Vollinger");
    r.craft(&mut w, Some(&key), 1, 1).unwrap();
}

#[test]
#[ignore = "installed M170 Schemes checkpoint"]
fn installed_m171_manufacturing() {
    use crate::content::script::party::Order;
    let (mut w, mut r, _) = load_slot(SCHEMES);
    let id = actors(&w, Event::Dialogue, 1046)[0];
    let key = id.key();
    let crafter = Some(key.as_str());
    let pc = w.character_statistics();
    let report = r.learned_recipe(&w, crafter, 6, 1).unwrap();
    assert!(r.learned_recipe(&w, None, 6, 1).is_err());
    book(&mut w, &mut r, &key, 404);
    assert!(r.craft(&mut w, crafter, 6, 1).is_err());
    let ore = grant(&mut w, &mut r, 15106);
    assert!(r.craft(&mut w, crafter, 6, 1).is_err());
    let steel = grant(&mut w, &mut r, 15107);
    checkpoint(&w, SCHEMES, "Barter");
    let carriers = |w: &InteractiveWorld, r: &mut InventoryReader| {
        r.schematic_components(w, crafter, &report)
            .unwrap()
            .into_iter()
            .filter_map(|c| c.source.map(|s| s.name))
            .collect::<Vec<_>>()
    };
    assert_eq!(carriers(&w, &mut r), [pc.name.clone(), pc.name.clone()]);
    r.talk_to_actor(&mut w, &key).unwrap();
    reply(&mut r, &mut w, 401);
    assert_eq!(w.take_container_request(), Some(key.clone()));
    r.transfer(&mut w, &ore, "player", &key, None).unwrap();
    assert!(carriers(&w, &mut r).contains(&pc.name));
    r.transfer(&mut w, &steel, "player", &key, None).unwrap();
    checkpoint(&w, SCHEMES, "Smithy");
    book(&mut w, &mut r, &key, 404);
    assert!(
        r.schematic_components(&w, crafter, &report)
            .unwrap()
            .iter()
            .all(|c| c.present && c.expertise)
    );
    r.transfer(&mut w, &ore, &key, "player", None).unwrap();
    r.transfer(&mut w, &ore, "player", VIRGIL, None).unwrap();
    assert!(carriers(&w, &mut r).contains(&"Virgil".to_owned()));
    let original = w.cache.scripts.followers[VIRGIL].clone();
    for order in [Order::Wait, Order::Leave] {
        w.cache.scripts.order(VIRGIL, order, false).unwrap();
        let before = json!(w.save_objects());
        assert_eq!(carriers(&w, &mut r), ["Magnus"]);
        assert!(r.craft(&mut w, crafter, 6, 1).is_err());
        assert_eq!(before, json!(w.save_objects()));
        w.cache
            .scripts
            .followers
            .insert(VIRGIL.into(), original.clone());
    }
    w.cache
        .inventory
        .magick
        .actors
        .get_mut(VIRGIL)
        .unwrap()
        .dead = true;
    assert!(r.craft(&mut w, crafter, 6, 1).is_err());
    w.cache
        .inventory
        .magick
        .actors
        .get_mut(VIRGIL)
        .unwrap()
        .dead = false;
    r.transfer(&mut w, &ore, VIRGIL, "player", None).unwrap();
    r.transfer(&mut w, &ore, "player", &key, None).unwrap();
    let ingredient = parse_id(&steel).unwrap();
    let good = w.cache.inventory.state.changes[&ingredient].item.clone();
    w.cache
        .inventory
        .state
        .changes
        .get_mut(&ingredient)
        .unwrap()
        .item
        .set_broken();
    assert!(r.craft(&mut w, crafter, 6, 1).is_err());
    w.cache
        .inventory
        .state
        .changes
        .get_mut(&ingredient)
        .unwrap()
        .item = good;
    w.cache
        .inventory
        .magick
        .actors
        .entry(key.clone())
        .or_default()
        .dead = true;
    assert!(r.craft(&mut w, crafter, 6, 1).is_err());
    w.cache.inventory.magick.actors.get_mut(&key).unwrap().dead = false;
    let follower = w.cache.scripts.followers[&key].clone();
    for order in [Order::Wait, Order::Leave] {
        w.cache.scripts.order(&key, order, false).unwrap();
        assert!(r.craft(&mut w, crafter, 6, 1).is_err());
        w.cache
            .scripts
            .followers
            .insert(key.clone(), follower.clone());
    }
    let extra = grant(&mut w, &mut r, 15106);
    assert_eq!(carriers(&w, &mut r), ["Magnus", "Magnus"]);
    r.craft(&mut w, crafter, 6, 1).unwrap();
    assert_eq!(carriers(&w, &mut r), [pc.name.as_str()]);
    assert_eq!(
        w.cache.inventory.state.changes[&parse_id(&extra).unwrap()].place,
        Place::Owned(Owner::Player)
    );
    assert!(r.craft(&mut w, crafter, 6, 1).is_err());
    let owner = w.actor_owner(id);
    let product = w
        .cache
        .inventory
        .state
        .changes
        .values()
        .find(|c| c.item.prototype == 15105 && c.place == Place::Owned(owner.clone()))
        .unwrap()
        .item
        .id
        .key();
    r.talk_to_actor(&mut w, &key).unwrap();
    reply(&mut r, &mut w, 401);
    assert_eq!(w.take_container_request(), Some(key.clone()));
    r.transfer(&mut w, &product, &key, "player", None).unwrap();
    assert_eq!(w.character_statistics().base, pc.base);
    // Both parts on the PC, followed by a split PC/follower craft.
    grant(&mut w, &mut r, 15107);
    r.craft(&mut w, crafter, 6, 1).unwrap();
    give(&mut w, &mut r, &key, 15106);
    grant(&mut w, &mut r, 15107);
    r.craft(&mut w, crafter, 6, 1).unwrap();
    assert!(r.craft(&mut w, crafter, 6, 1).is_err());
    for proto in [15103, 15163] {
        give(&mut w, &mut r, &key, proto);
    }
    let (_, mut magnus, _, _) = w.managed_follower(&key).unwrap();
    magnus.base[4] = 7;
    w.cache
        .inventory
        .magick
        .actors
        .entry(key.clone())
        .or_default()
        .advancement = Some(magnus.follower_profile());
    assert_eq!(r.follower_statistics(&w, &key).unwrap().expertise[5], 10);
    let manuals = [(); 2].map(|_| grant(&mut w, &mut r, 15213));
    checkpoint(&w, SCHEMES, "Manuals");
    // Even when the player alone meets the requirement, Magnus still fails.
    grant(&mut w, &mut r, 15213);
    assert!(w.character_statistics().expertise[5] >= 20);
    assert!(r.craft(&mut w, crafter, 5, 2).is_err());
    for manual in &manuals {
        r.transfer(&mut w, manual, "player", &key, None).unwrap();
    }
    assert_eq!(r.follower_statistics(&w, &key).unwrap().expertise[5], 24);
    r.transfer(&mut w, &manuals[0], &key, "player", None)
        .unwrap();
    assert_eq!(r.follower_statistics(&w, &key).unwrap().expertise[5], 17);
    assert!(r.craft(&mut w, crafter, 5, 2).is_err());
    r.transfer(&mut w, &manuals[0], "player", &key, None)
        .unwrap();
    r.craft(&mut w, crafter, 5, 2).unwrap();
    assert_eq!(
        w.cache
            .inventory
            .state
            .changes
            .values()
            .filter(|c| c.place == Place::Owned(owner.clone()) && c.item.prototype == 15122)
            .count(),
        3
    );
}

// Run in a separate invocation against the exported post-transaction save.
#[test]
#[ignore = "installed M171 Manuals checkpoint"]
fn installed_m171_reloaded_result() {
    let slot = save::Store::user()
        .unwrap()
        .slots()
        .unwrap()
        .into_iter()
        .find(|slot| {
            slot.metadata
                .as_ref()
                .is_ok_and(|m| m.name == "M171 - Manuals")
        })
        .unwrap();
    let (mut w, mut r, _) = load_slot(&slot.id);
    let id = actors(&w, Event::Dialogue, 1046)[0];
    let key = id.key();
    let state = &w.cache.inventory.state;
    for (owner, expected) in [(Owner::Player, 1), (w.actor_owner(id), 2)] {
        let layout = w.records(&mut r.vfs).layout(state, &owner, None).unwrap();
        let products = layout
            .items
            .values()
            .filter(|item| item.prototype == 15105)
            .collect::<Vec<_>>();
        assert_eq!(products.len(), expected);
        for item in products {
            assert_eq!(
                state.changes[&item.id].slot,
                Some(layout.grid.items[&item.id].0)
            );
        }
        assert!(
            !layout
                .items
                .values()
                .any(|item| matches!(item.prototype, 15106 | 15107))
        );
    }
    let before = json!(w.save_objects());
    assert!(r.craft(&mut w, Some(&key), 6, 1).is_err());
    assert_eq!(before, json!(w.save_objects()));
}

#[test]
#[ignore = "installed M170 Schemes checkpoint"]
fn installed_m171_shared_components() {
    let (mut w, mut r, _) = load_slot(SCHEMES);
    let id = actors(&w, Event::Dialogue, 1046)[0];
    let key = id.key();
    let who = Some(key.as_str());
    book(&mut w, &mut r, &key, 404);
    let (_, mut smith, _, _) = w.managed_follower(&key).unwrap();
    smith.base[4] = 13;
    smith.set_degree_rank(6, 4);
    w.cache
        .inventory
        .magick
        .actors
        .get_mut(&key)
        .unwrap()
        .advancement = Some(smith.follower_profile());
    let metal = give(&mut w, &mut r, VIRGIL, 15145);
    let gloves = grant(&mut w, &mut r, 8076);
    let recipe = r.learned_recipe(&w, who, 6, 4).unwrap();
    assert_eq!(r.follower_statistics(&w, &key).unwrap().expertise[6], 50);
    let parts = r.schematic_components(&w, who, &recipe).unwrap();
    assert!(parts.iter().all(|c| c.present && c.expertise));
    assert_eq!(parts[0].source.as_ref().unwrap().name, "Virgil");
    assert_eq!(
        parts[1].source.as_ref().unwrap().name,
        w.character_statistics().name
    );
    checkpoint(&w, SCHEMES, "Gauntlets");
    // Fail output creation after both other owners have been charged.
    let counter = w.cache.inventory.state.next_generated;
    w.cache.inventory.state.next_generated = u64::MAX;
    let before = json!(w.save_objects());
    assert!(
        r.craft(&mut w, who, 6, 4)
            .unwrap_err()
            .contains("identities exhausted")
    );
    assert_eq!(before, json!(w.save_objects()));
    w.cache.inventory.state.next_generated = counter;
    let product = w.cache.inventory.state.generated_id();
    r.craft(&mut w, who, 6, 4).unwrap();
    let verify = |w: &InteractiveWorld| {
        let changes = &w.cache.inventory.state.changes;
        for item in [&metal, &gloves] {
            assert_eq!(changes[&parse_id(item).unwrap()].place, Place::Consumed);
        }
        assert_eq!(changes[&product].item.prototype, 8195);
        assert_eq!(changes[&product].place, Place::Owned(w.actor_owner(id)));
    };
    verify(&w);
    let (mut restored, mut reader) = campaign_at(w.player_map_position().unwrap().0, Some(&w));
    verify(&restored);
    assert!(reader.craft(&mut restored, who, 6, 4).is_err());
}

#[test]
#[ignore = "installed M170 Schemes checkpoint"]
fn installed_m171_player_and_variants() {
    use crate::{
        content::{items, schematics, sector},
        developer::PlayerCommand,
        prototype::BasicPrototypeId,
    };
    let (mut w, mut r, _) = load_slot(SCHEMES);
    let id = actors(&w, Event::Dialogue, 1046)[0];
    let key = id.key();
    let crafter = Some(key.as_str());
    let fuel = grant(&mut w, &mut r, 14100);
    r.use_backpack_item(&mut w, &fuel, true).unwrap();
    w.player_command(&mut r.vfs, PlayerCommand::LearnTech("2200".into()))
        .unwrap();
    let aqua = give(&mut w, &mut r, &key, 10087);
    let cleaner = give(&mut w, &mut r, VIRGIL, 10088);
    checkpoint(&w, SCHEMES, "Player");
    book(&mut w, &mut r, &key, 404);
    assert!(r.learned_recipe(&w, crafter, 1, 1).is_err());
    assert_eq!(r.found_recipes(&w, 3).unwrap(), [4230]);
    r.craft(&mut w, None, 1, 1).unwrap();
    for item in [aqua, cleaner] {
        assert_eq!(
            w.cache.inventory.state.changes[&parse_id(&item).unwrap()].place,
            Place::Consumed
        );
    }

    // Both armour variants are available. The smith's own small suit
    // takes priority over Virgil's regular suit, even in reverse file order.
    let (_, mut smith, _, _) = w.managed_follower(&key).unwrap();
    smith.base[4] = 17;
    smith.set_degree_rank(6, 6);
    w.cache
        .inventory
        .magick
        .actors
        .entry(key.clone())
        .or_default()
        .advancement = Some(smith.follower_profile());
    let owner = w.actor_owner(id);
    let other = w.actor_owner(parse_id(VIRGIL).unwrap());
    for (pack, proto) in [(&other, 8111), (&owner, 8119)] {
        let mut layout = w
            .records(&mut r.vfs)
            .layout(&w.cache.inventory.state, pack, None)
            .unwrap();
        let state = &mut w.cache.inventory.state;
        let item = Session::load_item_prototype(
            &mut r.vfs,
            &mut r.frames,
            state.generated_id(),
            SerializedPrototypeId(proto),
        )
        .unwrap();
        state.next_generated += 1;
        layout.insert(state, &mut r.vfs, pack, item, None).unwrap();
    }
    for result in [8151, 8150] {
        give(&mut w, &mut r, &key, 15143);
        r.craft(&mut w, crafter, 6, 6).unwrap();
        assert!(
            w.cache
                .inventory
                .state
                .changes
                .values()
                .any(|c| c.item.prototype == result && !matches!(c.place, Place::Consumed))
        );
    }

    // A modded two-bullet input exercises reservations and stack consumption
    // through the same recipe cache as installed content.
    let mut recipe =
        schematics::load_schematic(&mut r.vfs, schematics::LegacyRecipeId(3200)).unwrap();
    let ammo = BasicPrototypeId(7039);
    let (source, _) =
        sector::read_static_prototype(&mut r.vfs, ammo.serialized().unwrap()).unwrap();
    recipe.items.entry(ammo).or_default().prototype =
        Some(items::load_prototype(&mut r.vfs, &source.virtual_path).unwrap());
    recipe.legacy.variants[0].ingredients = [ammo; 2];
    r.schematic_reports.insert(3200, Ok(Arc::new(recipe)));
    let bullets = |w: &InteractiveWorld, owner: Owner| {
        w.cache
            .inventory
            .state
            .changes
            .values()
            .find(|c| c.item.prototype == 7059 && c.place == Place::Owned(owner.clone()))
            .unwrap()
            .item
            .id
    };
    let pc_stack = bullets(&w, Owner::Player);
    r.transfer_quantity(&mut w, &pc_stack.key(), ("player", &key), None, 3)
        .unwrap();
    let stack = bullets(&w, owner.clone());
    let pc_slot = w.cache.inventory.state.changes[&pc_stack].slot;
    w.cache
        .inventory
        .state
        .changes
        .get_mut(&pc_stack)
        .unwrap()
        .item
        .stats
        .quantity = Some(2);
    let stats = &mut w
        .cache
        .inventory
        .state
        .changes
        .get_mut(&stack)
        .unwrap()
        .item
        .stats;
    assert_eq!(stats.quantity, Some(3));
    let discipline = stats.discipline as usize;
    assert_eq!(
        r.craft(&mut w, crafter, 6, 1).unwrap_err(),
        w.progression_rules().schematic_messages[1]
    );
    smith.base[4] = 19;
    smith.set_degree_rank(discipline, 7);
    w.cache
        .inventory
        .magick
        .actors
        .get_mut(&key)
        .unwrap()
        .advancement = Some(smith.follower_profile());
    r.craft(&mut w, crafter, 6, 1).unwrap();
    assert_eq!(
        w.cache.inventory.state.changes[&stack].item.stats.quantity,
        Some(1)
    );
    r.craft(&mut w, crafter, 6, 1).unwrap();
    let remaining = &w.cache.inventory.state.changes[&pc_stack];
    assert_eq!(remaining.place, Place::Owned(Owner::Player));
    assert_eq!(remaining.slot, pc_slot);
    assert_eq!(remaining.item.stats.quantity, Some(1));
    assert_eq!(
        w.cache.inventory.state.changes[&stack].place,
        Place::Consumed
    );
    assert!(r.craft(&mut w, crafter, 6, 1).is_err());
    assert_eq!(
        w.cache.inventory.state.changes[&pc_stack]
            .item
            .stats
            .quantity,
        Some(1)
    );
}

#[test]
#[ignore = "installed M170 Schemes checkpoint"]
fn installed_m171_progression() {
    let (mut w, mut r, _) = load_slot(SCHEMES);
    let id = actors(&w, Event::Dialogue, 1046)[0];
    let key = id.key();
    let who = Some(key.as_str());
    w.select_advancement_scheme(Some(VIRGIL), 0).unwrap();
    w.invest_follower(VIRGIL, Investment::Spell(55), false)
        .unwrap();
    w.select_advancement_scheme(Some(VIRGIL), 91).unwrap();
    w.select_advancement_scheme(who, 0).unwrap();
    gain_level(&mut w, &mut r);
    // At level 13 Magnus can invest in Herbology independently of Smithy.
    assert!(r.learned_recipe(&w, who, 0, 1).is_err());
    w.begin_follower_advancement(&key);
    w.invest_follower(
        &key,
        Investment::Degree {
            discipline: 0,
            rank: 1,
        },
        false,
    )
    .unwrap();
    assert!(r.learned_recipe(&w, who, 0, 1).is_ok());
    for proto in [10081, 10082] {
        give(&mut w, &mut r, &key, proto);
    }
    let stats = r.follower_statistics(&w, &key).unwrap();
    let virgil = r.follower_statistics(&w, VIRGIL).unwrap();
    eprintln!(
        "party Magnus {:?} {:?} Virgil {:?} {:?}",
        stats.base, stats.degrees, virgil.base, virgil.colleges
    );
    checkpoint(&w, SCHEMES, "Party");
    book(&mut w, &mut r, &key, 404);
    let base = w.character_statistics().base;
    r.craft(&mut w, who, 0, 1).unwrap();
    let owner = w.actor_owner(id);
    let salves = |w: &InteractiveWorld| {
        w.cache
            .inventory
            .state
            .changes
            .values()
            .filter(|c| c.place == Place::Owned(owner.clone()) && c.item.prototype == 10079)
            .map(|c| (c.item.id, c.slot))
            .collect::<Vec<_>>()
    };
    let items = salves(&w);
    assert_eq!(items.len(), 5);
    assert_eq!(w.character_statistics().base, base);
    let (mut w, mut r) = campaign_at(w.player_map_position().unwrap().0, Some(&w));
    assert_eq!(salves(&w), items);
    assert_eq!(w.advancement_scheme(Some(VIRGIL)), 91);
    assert_eq!(r.follower_statistics(&w, VIRGIL).unwrap().colleges[11], 1);
    assert_eq!(w.advancement_scheme(who), 0);
    assert_eq!(
        r.follower_statistics(&w, &key).unwrap().degrees,
        stats.degrees
    );
    let item = items[0].0.key();
    r.transfer(&mut w, &item, &key, "player", None).unwrap();
    w.cache.inventory.character.health_damage = 15;
    r.use_backpack_item(&mut w, &item, true).unwrap();
    assert!(w.cache.inventory.character.health_damage < 15);
    w.select_advancement_scheme(who, 93).unwrap();
    for _ in 0..15 {
        gain_level(&mut w, &mut r);
        let next = r.follower_statistics(&w, &key).unwrap();
        if let Some(d) = (5..=6).find(|&d| next.degrees[d] > stats.degrees[d]) {
            eprintln!(
                "automatic {} {:?} {:?}",
                next.level, next.degrees, next.expertise
            );
            assert!(r.learned_recipe(&w, who, d, next.degrees[d]).is_ok());
            assert_eq!((d, next.degrees[d]), (6, 3));
            for proto in [6195, 15142] {
                w.create_script_item(&mut r.vfs, SerializedPrototypeId(proto), &key)
                    .unwrap();
            }
            // Oak Axe Handle is a usable weapon. Inserting a better weapon
            // returns it to the pack, where it becomes a legal component.
            assert_eq!(
                w.cache
                    .inventory
                    .equipment_change(Some(id), EquipmentSlot::Weapon)
                    .unwrap()
                    .item
                    .prototype,
                6195
            );
            assert!(r.craft(&mut w, who, 6, 3).is_err());
            w.create_script_item(&mut r.vfs, SerializedPrototypeId(6068), &key)
                .unwrap();
            r.craft(&mut w, who, 6, 3).unwrap();
            let axe = w
                .cache
                .inventory
                .state
                .changes
                .values()
                .find(|c| c.item.prototype == 6089 && !matches!(c.place, Place::Consumed))
                .unwrap();
            let (axe_id, place, slot) = (axe.item.id, axe.place.clone(), axe.slot);
            let remaining = salves(&w);
            let (arrived, mut reader) = arrive(&mut w, "5015", (172, 178));
            assert_eq!(salves(&arrived), remaining);
            assert_eq!(arrived.cache.inventory.state.changes[&axe_id].place, place);
            assert_eq!(arrived.cache.inventory.state.changes[&axe_id].slot, slot);
            assert_eq!(
                reader.follower_statistics(&arrived, &key).unwrap().degrees[6],
                3
            );
            return;
        }
    }
    panic!("original scheme did not teach another degree");
}

#[test]
#[ignore = "installed M170 Schemes checkpoint"]
fn installed_m171_capacity() {
    let (mut w, mut r, _) = load_slot(SCHEMES);
    let id = actors(&w, Event::Dialogue, 1046)[0];
    let key = id.key();
    let owner = w.actor_owner(id);
    book(&mut w, &mut r, &key, 404);
    let spring = give(&mut w, &mut r, &key, 15103);
    let casing = give(&mut w, &mut r, &key, 15163);
    let crafter = Some(key.as_str());
    let mut layout = w
        .records(&mut r.vfs)
        .layout(&w.cache.inventory.state, &owner, None)
        .unwrap();
    let mut filler = Vec::new();
    let small = w.cache.inventory.state.changes[&parse_id(&spring).unwrap()]
        .item
        .prototype;
    assert_eq!(
        w.cache.inventory.state.changes[&parse_id(&spring).unwrap()]
            .item
            .footprint
            .cells,
        [1, 1]
    );
    while layout
        .grid
        .fit(
            w.cache.inventory.state.generated_id(),
            [1, 1],
            owner.rows(),
            None,
        )
        .is_some()
    {
        let inv = &mut w.cache.inventory;
        let item = Session::load_item_prototype(
            &mut r.vfs,
            &mut r.frames,
            inv.state.generated_id(),
            SerializedPrototypeId(small),
        )
        .unwrap();
        inv.state.next_generated += 1;
        filler.push(item.id);
        layout
            .insert(&mut inv.state, &mut r.vfs, &owner, item, None)
            .unwrap();
    }
    let tile = w.cache.npc(w.actor_order(id).unwrap()).unwrap().1;
    let products = |w: &InteractiveWorld| {
        w.cache
            .inventory
            .state
            .changes
            .values()
            .filter(|c| c.item.prototype == 15122)
            .map(|c| (c.item.id, c.place.clone(), c.slot))
            .collect::<Vec<_>>()
    };
    let (mut near, mut near_reader) = campaign_at(w.player_map_position().unwrap().0, Some(&w));
    r.craft(&mut w, crafter, 5, 2).unwrap();
    let after = products(&w);
    eprintln!("full {after:?}");
    assert_eq!(after.len(), 3);
    assert!(
        after
            .iter()
            .any(|(_, place, _)| *place == Place::Ground(w.map.clone(), tile))
    );
    let (mut restored, mut reader) = campaign_at(w.player_map_position().unwrap().0, Some(&w));
    assert_eq!(products(&restored), after);
    let dropped = after
        .iter()
        .find(|(_, p, _)| matches!(p, Place::Ground(..)))
        .unwrap()
        .0;
    reader.pickup(&mut restored, &dropped.key()).unwrap();
    // Prepare the one-free-cell case from the same ingredients.
    let filler = near.cache.inventory.state.changes[&filler[0]].item.clone();
    near.cache
        .inventory
        .state
        .put(filler, Place::Consumed, None);
    for k in [spring, casing] {
        assert_eq!(
            near.cache.inventory.state.changes[&parse_id(&k).unwrap()].place,
            Place::Owned(owner.clone())
        );
    }
    checkpoint(&near, SCHEMES, "Pack");
    near_reader.craft(&mut near, crafter, 5, 2).unwrap();
    assert_eq!(products(&near).len(), 3);
}

fn spell_targets() -> (Target, Target) {
    let caster = Target::new(
        Subject::Mobile(parse_id(VIRGIL).unwrap()),
        (1, 1),
        None,
        Kind::Actor,
    );
    let mut target = Target::new(Subject::Player, (1, 2), None, Kind::Actor);
    target.maximum = 30;
    (caster, target)
}

fn damage_component(channel: Channel, min: i32, max: i32, flags: Vec<String>) -> Component {
    Component {
        phase: Phase::Begin,
        targets: vec![],
        apply: vec![],
        palette: None,
        spell_flags: 0,
        operation: Operation::Vital {
            heal: false,
            channel,
            min,
            max,
            flags,
        },
    }
}

#[test]
fn m171_reserve_and_spell_estimate_do_not_roll_for_damage() {
    let inv = Session::default();
    assert!(offensive_reserve(21, 78, 5));
    assert!(!offensive_reserve(20, 78, 5));
    let (mut caster, mut target) = spell_targets();
    caster.aptitude = 50;
    let mut p = Program::default();
    p.components.push(damage_component(
        Channel::Normal,
        4,
        12,
        vec!["scaled".into()],
    ));
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(200));
    target.hp = 29;
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(25));
    target.hp = 0;
    caster.aptitude = 25;
    target.resistance[4] = 20;
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(125));
}

#[test]
fn m171_spell_difficulty_applies_per_component_before_hp_cap() {
    use crate::content::Difficulty;

    let (caster, mut target) = spell_targets();
    let mut inv = Session::default();
    let mut p = Program::default();
    p.components
        .push(damage_component(Channel::Normal, 8, 8, vec![]));
    let before = inv.skill_random;
    for (difficulty, score) in [
        (Difficulty::Normal, 200),
        (Difficulty::Easy, 300),
        (Difficulty::Hard, 150),
    ] {
        inv.difficulty = difficulty;
        assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(score));
    }
    target.hp = 25; // Six Hard damage still takes the last five HP.
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(125));

    // Resistance leaves three normal damage and one fire damage. Rounding
    // each component separately gives four HP on Hard and five on Easy.
    target.hp = 0;
    target.resistance[0] = 63;
    p.components
        .push(damage_component(Channel::Fire, 1, 1, vec![]));
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(100));
    inv.difficulty = Difficulty::Easy;
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(125));
    assert_eq!(inv.skill_random, before);
}

#[test]
fn m171_full_and_death_damage_take_remaining_hp_even_on_hard() {
    let (caster, mut target) = spell_targets();
    target.hp = 18;
    target.resistance[0] = 50;
    let inv = Session {
        difficulty: crate::content::Difficulty::Hard,
        ..Default::default()
    };
    for flag in ["full", "death"] {
        let mut p = Program::default();
        p.components
            .push(damage_component(Channel::Normal, 1, 1, vec![flag.into()]));
        assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(300));
    }
}

#[test]
fn m171_spell_resistance_precedes_remaining_hp_cap() {
    let (caster, mut target) = spell_targets();
    target.hp = 26; // Accumulated damage leaves four HP.
    target.resistance[4] = 20;
    let mut p = Program {
        aggressive: true,
        ai: [("ai_offensive".into(), 1)].into(),
        range: 1,
        components: vec![damage_component(Channel::Normal, 10, 10, vec![])],
        ..Default::default()
    };
    let mut inv = Session::default();
    let before = inv.skill_random;
    assert!(action::supported(&p) && action::valid_target(&p, &caster, &target));
    assert!(action::ai_accepts_spell(
        &p,
        &caster,
        &target,
        &mut inv.skill_random
    ));
    let score = inv.direct_spell_score(&p, &caster, &target);
    assert_eq!(inv.skill_random, before);
    assert_eq!(score, Some(100));
    assert!(score.unwrap() > 4 * 90 / 4);

    target.hp = 0;
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(200));
    target.hp = 21; // Eight damage after resistance, nine HP left.
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(200));
    target.hp = 0;
    target.resistance[4] = 0;
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(250));

    // Magick removes two, then physical resistance removes four of eight.
    target.resistance[4] = 20;
    target.resistance[0] = 60;
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(100));
    target.resistance[0] = 50;
    p.technological = true;
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(125));
    p.technological = false;
    p.no_resist = true;
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(125));
}

#[test]
fn m171_spell_resistance_deducts_at_least_one_per_health_component() {
    let inv = Session::default();
    let (caster, mut target) = spell_targets();
    target.aptitude = -20;
    let mut p = Program::default();
    p.components
        .push(damage_component(Channel::Fatigue, 10, 10, vec![]));
    p.components
        .push(damage_component(Channel::Poison, 10, 10, vec![]));
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), None);
    p.components
        .push(damage_component(Channel::Normal, 1, 1, vec![]));
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(0));
    p.components
        .push(damage_component(Channel::Fire, 2, 4, vec![]));
    p.components
        .push(damage_component(Channel::Normal, 3, 3, vec![]));
    target.resistance[1] = 50;
    // Fire contributes one after both deductions, normal contributes two.
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(75));
    target.hp = 28;
    assert_eq!(inv.direct_spell_score(&p, &caster, &target), Some(50));
}

#[test]
#[ignore = "installed M170 Harm checkpoint"]
fn installed_m171_wounded_spell_choice() {
    let (mut w, mut r, _) = load_slot(HARM);
    let foe = actors(&w, Event::Dialogue, 1046)[0];
    let virgil = parse_id(VIRGIL).unwrap();
    let harm = w.cache.inventory.program(55).unwrap();
    // Give Virgil a four-AP weapon in reach at the initial separation.
    let mut weapon = crate::content::inventory::tests::fixture_item(
        w.cache.inventory.state.generated_id(),
        6068,
        5,
    );
    weapon.stats.range = 4;
    let trained = r.follower_statistics(&w, VIRGIL).unwrap().skills[2].training > 0;
    weapon.stats.weapon_speed = Some(if trained { 7 } else { 12 });
    weapon.stats.weapon_hit_bonus = Some(10);
    weapon.stats.damage[0][0] = 10;
    weapon.stats.damage[1][0] = 10;
    let place = Place::WornBy(
        w.actor_origin(virgil).to_owned(),
        virgil,
        EquipmentSlot::Weapon,
    );
    w.cache.inventory.state.put(weapon, place, None);
    let caster = r
        .target(&w, Aim::Object(w.actor_order(virgil).unwrap()))
        .unwrap();
    let aim = Aim::Object(w.actor_order(foe).unwrap());
    let mut target = r.target(&w, aim).unwrap();
    let before = w.cache.inventory.skill_random;
    let weapon = r.immediate_weapon_score(&w, &caster, &target);
    let inv = &w.cache.inventory;
    assert!(weapon > inv.direct_spell_score(&harm, &caster, &target).unwrap());
    // The same equipped weapon loses to Harm against a skilled dodger.
    let mut dodger = r.target(&w, aim).unwrap();
    dodger.stats.as_mut().unwrap().skills[1].level = 20;
    let dodged = r.immediate_weapon_score(&w, &caster, &dodger);
    assert!(dodged < inv.direct_spell_score(&harm, &caster, &dodger).unwrap());
    assert_eq!(w.cache.inventory.skill_random, before);
    assert!(!r.follower_cast(&mut w, virgil, Some(foe), Duration::ZERO));

    let wound = target.maximum - target.hp - 4;
    w.cache
        .inventory
        .change_vitals(&mut target, Channel::Normal, wound);
    let mut target = r.target(&w, aim).unwrap();
    assert_eq!(target.maximum - target.hp, 4);
    let before = w.cache.inventory.skill_random;
    // Magnus can dodge 20% of hits. Remove Dodge only in the comparison snapshot.
    assert_eq!(target.stats.as_ref().unwrap().skills[1].level, 4);
    assert_eq!(r.immediate_weapon_score(&w, &caster, &target), 72);
    let inv = &w.cache.inventory;
    assert_eq!(inv.direct_spell_score(&harm, &caster, &target), Some(100));
    target.stats.as_mut().unwrap().skills[1].level = 0;
    assert_eq!(r.immediate_weapon_score(&w, &caster, &target), 90);
    assert_eq!(w.cache.inventory.skill_random, before);
    assert!(r.follower_cast(&mut w, virgil, Some(foe), Duration::ZERO));
    r.advance_follower_casts(&mut w, Duration::from_secs(1));
    let cast = spells(&w).pop().unwrap();
    assert_eq!(cast["spell"], 55);
    assert_eq!(cast["ap_spent"], 4);
    assert!(cast["health_damage_after"].as_i64().unwrap() >= i64::from(target.maximum));
}

fn durable(w: &mut InteractiveWorld, id: OriginalId) {
    let (npc, _) = w.cache.npc(w.actor_order(id).unwrap()).unwrap();
    let (mut pc, _) = w.cache.inventory.npc_vitals(
        id,
        &npc.prototype.as_ref().unwrap().defaults,
        &npc.instance(),
    );
    pc.hp[0] += 100;
    pc.fatigue[0] += 100;
    w.cache
        .inventory
        .magick
        .actors
        .entry(id.key())
        .or_default()
        .advancement = Some(pc.follower_profile());
}

// Drive normal turn ownership and animation completion. Only the player passes.
fn encounter(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    clock: &mut Clock,
    limit: u64,
    step: usize,
    mut wound_after_cast: bool,
) -> (u64, Vec<serde_json::Value>) {
    let virgil = json!(parse_id(VIRGIL).unwrap());
    let turn_based = w.combat_mode().turn_based;
    let mut previous = w.combat_report()["history"].as_array().unwrap().clone();
    let mut rounds = 0;
    let mut events = Vec::new();
    for ms in (0..120000).step_by(step) {
        w.end_combat_turn();
        let elapsed = w.take_elapsed_combat_rounds();
        rounds += elapsed;
        if rounds >= limit
            || !turn_based && ms >= limit * 1000
            || !w.cache.inventory.combat.active()
        {
            break;
        }
        clock.step_combat(elapsed);
        let now = Duration::from_millis(ms);
        let second = clock.game_second(if turn_based { Duration::ZERO } else { now });
        r.tick_magick(w, second, now);
        w.update_ability_time(second);
        w.advance_effects(now);
        r.tick_combat(w, now);
        let report = w.combat_report();
        let history = report["history"].as_array().unwrap();
        let overlap = (0..=previous.len().min(history.len()))
            .rev()
            .find(|&n| previous.ends_with(&history[..n]))
            .unwrap();
        for event in &history[overlap..] {
            if event["caster"] == VIRGIL
                || event["actor"]["mobile"] == virgil
                || event["attacker"]["mobile"] == virgil
            {
                if event["event"] == "spell" {
                    if wound_after_cast {
                        w.cache.inventory.character.health_damage =
                            w.character_statistics().max_health as i32 - 5;
                        wound_after_cast = false;
                    }
                    let wait = w.cache.inventory.magick.actors[VIRGIL]
                        .cast_again
                        .saturating_sub(second);
                    assert_eq!(wait, if turn_based { 1 } else { 8 });
                    eprintln!(
                        "t={ms} r={} s={second} ap={} wait={wait} {event}",
                        report["round"], report["ap"]
                    );
                }
                events.push(event.clone());
            }
        }
        previous.clone_from(history);
    }
    (rounds, events)
}

#[test]
#[ignore = "installed M170 combat checkpoints"]
fn installed_m171_combat_controls() {
    for mode in ["Both", "Resistant", "Weapon", "Low", "Healing", "Triage"] {
        let (mut w, mut r, mut clock) = load_slot(HARM);
        let foe = actors(&w, Event::Dialogue, 1046)[0];
        let virgil = parse_id(VIRGIL).unwrap();
        durable(&mut w, foe);
        match mode {
            "Triage" => {}
            "Low" => {
                w.cache
                    .inventory
                    .magick
                    .actors
                    .get_mut(VIRGIL)
                    .unwrap()
                    .fatigue = Some(60)
            }
            "Healing" => {
                w.cache.inventory.character.health_damage =
                    w.character_statistics().max_health as i32 - 5
            }
            "Both" => {
                while r.follower_statistics(&w, VIRGIL).unwrap().base[21] < 2 {
                    gain_level(&mut w, &mut r);
                }
                w.begin_follower_advancement(VIRGIL);
                for spell in [45, 46] {
                    w.invest_follower(VIRGIL, Investment::Spell(spell), false)
                        .unwrap();
                }
            }
            "Resistant" => {
                let (npc, _) = w.cache.npc(w.actor_order(foe).unwrap()).unwrap();
                let (mut pc, _) = w.cache.inventory.npc_vitals(
                    foe,
                    &npc.prototype.as_ref().unwrap().defaults,
                    &npc.instance(),
                );
                pc.base[23] = 30;
                w.cache
                    .inventory
                    .magick
                    .actors
                    .get_mut(&foe.key())
                    .unwrap()
                    .advancement = Some(pc.follower_profile());
                let t = r
                    .target(&w, Aim::Object(w.actor_order(foe).unwrap()))
                    .unwrap();
                assert!(t.magick_resistance(&w.cache.inventory.program(55).unwrap(), false) >= 38);
            }
            _ => {
                w.create_script_item(&mut r.vfs, SerializedPrototypeId(6068), VIRGIL)
                    .unwrap();
                assert!(
                    w.cache
                        .inventory
                        .equipment_change(Some(virgil), EquipmentSlot::Weapon)
                        .is_some()
                );
            }
        }
        if matches!(mode, "Low" | "Both" | "Healing") {
            checkpoint(&w, HARM, mode);
        }
        let before = r.follower_statistics(&w, VIRGIL).unwrap();
        let (rounds, events) = encounter(&mut w, &mut r, &mut clock, 3, 125, mode == "Triage");
        assert_eq!(rounds, 3);
        let casts = events
            .iter()
            .filter(|e| e["event"] == "spell")
            .map(|e| e["spell"].as_u64().unwrap())
            .collect::<Vec<_>>();
        let after = r.follower_statistics(&w, VIRGIL).unwrap();
        let attacks = events.iter().filter(|e| e["event"] == "attack").count();
        eprintln!(
            "{mode} {rounds} rounds {casts:?} attacks {attacks}, fatigue {} -> {}, target {}",
            before.current_fatigue,
            after.current_fatigue,
            r.follower_statistics(&w, &foe.key())
                .unwrap()
                .current_health
        );
        match mode {
            "Healing" => assert_eq!(casts.first(), Some(&62)),
            "Triage" => assert!(casts.starts_with(&[55, 62])),
            "Both" => {
                assert!(casts.starts_with(&[46, 55]));
                assert_eq!(casts.iter().filter(|&&id| id == 46).count(), 1);
            }
            "Weapon" => assert!(attacks > 0 && casts.len() < 3),
            _ => assert!(attacks > 0 && casts.is_empty()),
        }
    }
}

#[test]
#[ignore = "installed M170 combat checkpoints"]
fn installed_m171_sustained() {
    for (slot, turn_based, fast_turn_based) in [
        (HARM, true, false),
        (HARM, true, true),
        (HARM, false, false),
        (WEAKEN, false, false),
    ] {
        let (mut w, mut r, mut clock) = load_slot(slot);
        let foe = actors(&w, Event::Dialogue, 1046)[0];
        let virgil = parse_id(VIRGIL).unwrap();
        durable(&mut w, foe);
        w.set_combat_mode(combat::CombatMode {
            turn_based,
            fast_turn_based,
        });
        if turn_based && !fast_turn_based {
            checkpoint(&w, slot, "Harm");
        }
        let initial = r.follower_statistics(&w, VIRGIL).unwrap();
        let target = r.follower_statistics(&w, &foe.key()).unwrap();
        let (npc, _) = w.cache.npc(w.actor_order(virgil).unwrap()).unwrap();
        let packet = npc
            .instance()
            .field(130)
            .and_then(FieldValue::scalar)
            .unwrap_or(npc.prototype.as_ref().unwrap().defaults.ai_packet);
        eprintln!(
            "START {turn_based}/{fast_turn_based} {} packet {packet} {:?} colleges {:?} hp {} fatigue {}/{} target {} res {:?} apt {}",
            w.game_second,
            w.progression_rules().ai_packets[&packet],
            initial.colleges,
            initial.current_health,
            initial.current_fatigue,
            initial.max_fatigue,
            target.current_health,
            target.resistance,
            target.aptitude
        );
        let (rounds, events) = encounter(&mut w, &mut r, &mut clock, 12, 100, false);
        let after = r.follower_statistics(&w, VIRGIL).unwrap();
        let end = r.follower_statistics(&w, &foe.key()).unwrap();
        let count = |kind: &str| events.iter().filter(|e| e["event"] == kind).count();
        let sum = |kind: &str, field: &str| {
            events
                .iter()
                .filter(|e| e["event"] == kind)
                .filter_map(|e| e[field].as_i64())
                .sum::<i64>()
        };
        eprintln!(
            "END rounds={rounds} casts={} starts={} attacks={} movement={} costs={}/{}/{} fatigue={} left={} hp={} dmg={} enemy={}",
            count("spell"),
            count("spell_started"),
            count("attack"),
            count("move"),
            sum("spell_started", "ap_spent"),
            sum("attack", "cost"),
            sum("move", "ap_spent"),
            sum("spell", "fatigue_cost"),
            after.current_fatigue,
            after.current_health,
            target.current_health - end.current_health,
            end.current_health
        );
        assert_eq!(count("spell"), count("spell_started"));
        if turn_based {
            assert_eq!(rounds, 12);
            assert!(count("spell") >= 5);
            assert_eq!(sum("spell_started", "ap_spent"), count("spell") as i64 * 4);
        } else {
            assert!(count("spell") > 0);
        }
    }
}
