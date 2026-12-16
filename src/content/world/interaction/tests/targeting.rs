use super::*;
use abilities::{Aim, Method};
use serde_json::json;

const WALLTEST: &str = "000000000000000018f1ac51575e9ac2000a14d600000000";
const VIRGIL: &str = "2:a09dcd637a15d4118f1d00e02920220c";
const SIZE: (u32, u32) = (1280, 720);
const NOW: Duration = Duration::ZERO;

fn hover(w: &mut InteractiveWorld, r: &mut InventoryReader, screen: Tile, valid: bool) {
    let camera = w.region.camera(w.reference).unwrap();
    w.update_hover(Some(screen), SIZE, &camera, NOW, Some(r));
    assert_eq!(
        w.ability_pointer_valid(),
        valid,
        "{screen:?} {:?}",
        w.ability.selected
    );
    let highlights = w
        .visible_assets_at(&camera, SIZE, NOW)
        .filter(|d| matches!(d.modulation, Modulation::AdditiveTint([200, 200, 200])))
        .count();
    assert_eq!(highlights, usize::from(w.cache.hover.is_some()));
}

fn click(w: &mut InteractiveWorld, r: &mut InventoryReader, screen: Tile) {
    let camera = w.region.camera(w.reference).unwrap();
    w.set_player_destination(screen, SIZE, &camera, false, NOW, Some(r));
}

fn cast(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    assert!(r.resolve_targeted_action(w, NOW));
    let (_, _, impact) = w
        .ability
        .casting
        .unwrap_or_else(|| panic!("{}", w.ability_message()));
    w.advance_effects(impact);
    w.advance_player(impact, None);
    assert!(r.resolve_targeted_action(w, impact));
    assert_eq!(
        w.ability.last.as_ref().unwrap()["outcome"],
        "success",
        "{}",
        w.ability_message()
    );
}

#[test]
#[ignore = "requires installed data and the isolated M152 walltest save"]
fn installed_m152_walltest() {
    let s = save::Store::user().unwrap().load(WALLTEST).unwrap();
    let (mut w, mut r) = tulla::restore(&s);
    let catalog = crate::content::maps::Catalog::load(r.resources()).unwrap();
    s.validate_maps(r.resources(), &catalog).unwrap();
    let wall = (540, 240);
    let key = w
        .cache
        .pick_raster((-100, -120), w.reference, NOW, false)
        .unwrap();
    assert!(matches!(
        w.cache.ordered[w.cache.raster_index(key).unwrap()].object_light,
        ObjectLight::Wall(_)
    ));
    let before = json!(w.save_objects());
    // The cone in entry 1600 takes a direction even though its critter
    // filters exclude the caster and apply only to the affected actors.
    assert!(r.accepts_aim(&w, Method::Spell(12), Aim::Tile((2083, 2015))));
    assert!(matches!(
        w.hotkeys()[3],
        Some(Hotkey::Item { quantity: 4, .. })
    ));
    for slot in [0, 2, 4, 5, 1, 3] {
        r.activate_hotkey(&mut w, slot, false).unwrap();
        let method = w.ability.selected.unwrap();
        hover(&mut w, &mut r, wall, false);
        assert!(w.cache.hover.is_none());
        click(&mut w, &mut r, wall);
        assert!(w.ability.request.is_none() && !r.resolve_targeted_action(&mut w, NOW));
        assert_eq!(w.ability.last.as_ref().unwrap()["outcome"], "rejected");
        if matches!(method, Method::Explosive(_)) {
            w.ability.request = Some((Aim::Object(key), method));
            assert!(r.resolve_targeted_action(&mut w, NOW));
            assert_eq!(w.ability.last.as_ref().unwrap()["outcome"], "rejected");
        } else {
            assert!(w.cancel_ability());
        }
        assert!(w.ability.selected.is_none() && !w.ability_pointer_valid());
        assert!(
            before == json!(w.save_objects()),
            "slot {slot} spent resources"
        );
    }

    // The screen projection through the foreground wall lands on visible
    // ground. A raw object pick would aim at (2087,2018) instead.
    let front = w
        .cache
        .pick_raster((-120, 65), w.reference, NOW, false)
        .unwrap();
    assert_eq!((front.1.2, front.1.1), (2087, 2018));
    assert!(matches!(
        w.cache.ordered[w.cache.raster_index(front).unwrap()].object_light,
        ObjectLight::Wall(_)
    ));
    let pc = (640, 335);
    r.activate_hotkey(&mut w, 5, false).unwrap();
    hover(&mut w, &mut r, pc, true);
    assert!(w.cache.hover.is_some());
    click(&mut w, &mut r, pc);
    assert!(matches!(
        w.ability.request,
        Some((Aim::Player, Method::Consumable(_)))
    ));
    assert!(r.resolve_targeted_action(&mut w, NOW));
    assert_eq!(
        w.ability.last.as_ref().unwrap()["outcome"],
        "consumed",
        "{}",
        w.ability_message()
    );
    for (slot, ground, tile) in [(3, (520, 425), (2085, 2016)), (1, (560, 360), (2083, 2015))] {
        r.activate_hotkey(&mut w, slot, false).unwrap();
        hover(&mut w, &mut r, ground, true);
        assert!(w.cache.hover.is_none());
        click(&mut w, &mut r, ground);
        assert!(matches!(w.ability.request, Some((Aim::Tile(t),_)) if t==tile));
        if slot == 3 {
            assert!(r.resolve_targeted_action(&mut w, NOW));
            let result = w.ability.last.as_ref().unwrap();
            assert_eq!(result["spell"], 219, "{result}");
            assert_eq!(result["tile"], json!(tile));
            assert_eq!(
                w.combat_report()["projectiles"].as_array().unwrap().len(),
                1
            );
            assert!(matches!(
                w.hotkeys()[3],
                Some(Hotkey::Item { quantity: 3, .. })
            ));
        } else {
            cast(&mut w, &mut r);
        }
    }
}

#[test]
#[ignore = "requires installed data and the isolated M152 walltest save"]
fn installed_m153_cave_items() {
    use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};

    let mut s = save::Store::user().unwrap().load(WALLTEST).unwrap();
    let (mut w, mut r) = tulla::restore(&s);
    // Free a cell in the crowded pack before granting each new hotkey.
    let restorer = r
        .contents(&w, None)
        .unwrap()
        .entries
        .into_iter()
        .find(|i| i.prototype == 10080)
        .unwrap();
    r.assign_hotkey(&mut w, 7, None, Some(&restorer.id))
        .unwrap();
    for (slot, proto) in [(6, 10079), (8, 15172), (9, 10154)] {
        let grant = w
            .player_command(
                r.resources(),
                PlayerCommand::AddItem(SerializedPrototypeId(proto), 1),
            )
            .unwrap();
        r.assign_hotkey(&mut w, slot, None, grant["items"][0].as_str())
            .unwrap();
    }
    // Light Fatigue Restore has OIF_NO_RANGED_USE. Virgil is initially
    // two tiles away. Put him within reach for the native comparison.
    let id = inventory::parse_id(VIRGIL).unwrap();
    let old = w.actor_order(id).unwrap();
    let from = w.cache.npc(old).unwrap().1;
    r.activate_hotkey(&mut w, 5, false).unwrap();
    assert!(!r.accepts_aim(&w, w.ability.selected.unwrap(), Aim::Object(old)));
    w.cancel_ability();
    let adjacent = (2082, 2017);
    assert!(collision::can_stand(SectorCache::player_cell(
        &w.cache.entries,
        &w.cache.door_states,
        adjacent
    )));
    w.relocate_actor(id, Some(old), from, adjacent);
    s.objects = w.save_objects();
    s.camera_offset = None;
    let (mut w, mut r) = tulla::restore(&s);
    let catalog = crate::content::maps::Catalog::load(r.resources()).unwrap();
    s.validate_maps(r.resources(), &catalog).unwrap();
    let before = json!(w.save_objects());
    r.activate_hotkey(&mut w, 5, false).unwrap();
    hover(&mut w, &mut r, (680, 355), true);
    assert_eq!(w.cache.hover, w.actor_order(id));
    assert!(w.targeted_item().unwrap().use_target);
    for (slot, complexity) in [(5, 50), (6, -65), (7, -40), (9, 80), (3, -20), (8, -30)] {
        r.activate_hotkey(&mut w, slot, false).unwrap();
        let item = w.targeted_item().unwrap();
        assert_eq!(item.complexity, complexity);
        assert!(!item.use_target);
        let thrown = matches!(slot, 3 | 8);
        assert_eq!(item.throw_art.is_some(), thrown);
        hover(&mut w, &mut r, (540, 240), false);
        assert!(!w.targeted_item().unwrap().use_target);
        hover(&mut w, &mut r, (640, 335), true);
        assert_eq!(w.targeted_item().unwrap().use_target, !thrown);
        hover(&mut w, &mut r, (520, 425), thrown);
        assert!(!w.targeted_item().unwrap().use_target);
    }
    assert!(w.cancel_ability());
    assert!(before == json!(w.save_objects()));
    if std::env::var_os("ARCANUM_M153_EXPORT").is_some() {
        pit::write_playtest(&s, "M153 Cave items", None);
    }
    r.activate_hotkey(&mut w, 6, false).unwrap();
    click(&mut w, &mut r, (640, 335));
    assert!(r.resolve_targeted_action(&mut w, NOW));
    assert_eq!(w.ability.last.as_ref().unwrap()["outcome"], "consumed");
    assert!(w.targeted_item().is_none() && w.hotkeys()[6].is_none());
}

#[test]
#[ignore = "requires installed data and the isolated M152 walltest save"]
fn installed_m152_overlap() {
    let mut s = save::Store::user().unwrap().load(WALLTEST).unwrap();
    let (mut w, mut r) = tulla::restore(&s);
    let id = inventory::parse_id(VIRGIL).unwrap();
    let old = w.actor_order(id).unwrap();
    let from = w.cache.npc(old).unwrap().1;
    let tile = (2086, 2017);
    w.relocate_actor(id, Some(old), from, tile);
    w.cache.activate(&w.cache.active.clone());
    let key = w.actor_order(id).unwrap();
    let bounds = w.cache.ordered[w.cache.raster_index(key).unwrap()].bounds;
    let point = (bounds.min.1..bounds.max.1)
        .flat_map(|y| (bounds.min.0..bounds.max.0).map(move |x| (x, y)))
        .find(|&p| {
            let mut hits = w.cache.raster_hits(p, w.reference, NOW, false);
            hits.next().is_some_and(|k| {
                matches!(
                    w.cache.ordered[w.cache.raster_index(k).unwrap()].object_light,
                    ObjectLight::Wall(_)
                )
            }) && hits.next() == Some(key)
        })
        .expect("visible actor pixel overlapped by a wall");
    let screen = ((640 + point.0) as u32, (360 + point.1) as u32);
    if std::env::var_os("ARCANUM_M152_EXPORT").is_some() {
        s.objects = w.save_objects();
        s.camera_offset = None;
        pit::write_playtest(&s, "M152 Wall overlap", None);
    }
    w.select_spell(55);
    hover(&mut w, &mut r, screen, false);
    w.set_force_attack(true);
    w.select_spell(55);
    hover(&mut w, &mut r, screen, true);
    assert_eq!(w.cache.hover, Some(key));
    assert!(w.cancel_ability());
    assert!(w.cache.hover.is_none());
    w.select_spell(55);
    click(&mut w, &mut r, screen);
    assert!(matches!(w.ability.request,Some((Aim::Object(k),Method::Spell(55))) if k==key));
    cast(&mut w, &mut r);
}

#[test]
#[ignore = "requires installed church scenery, combat gear and target programs"]
fn installed_m152_object_and_weapon_controls() {
    use crate::{
        content::character::EquipmentSlot, developer::PlayerCommand,
        prototype::SerializedPrototypeId,
    };
    let (mut w, mut r) = npc::tests::scene_at("5017", Some((74, 83)), None);
    let control = w
        .cache
        .ordered
        .iter()
        .map(|row| row.key)
        .find(|&k| {
            w.cache
                .structure(k)
                .is_some_and(|s| s.id == destruction::ObjectId::Record((67108865, 89)))
        })
        .unwrap();
    let tile = w.cache.structure(control).unwrap().tile;
    let cell = |p| SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, p);
    let adjacent = (0..8)
        .filter_map(|d| neighbor(tile, d))
        .find(|&t| collision::can_stand(cell(t)) && collision::can_reach_container(t, tile, cell))
        .unwrap();
    w.cache.player.as_mut().unwrap().relocate(adjacent);
    let wall = w
        .cache
        .ordered
        .iter()
        .find(|row| matches!(row.object_light, ObjectLight::Wall(_)))
        .unwrap()
        .key;
    let grant = |w: &mut InteractiveWorld, r: &mut InventoryReader, proto| {
        w.player_command(
            r.resources(),
            PlayerCommand::AddItem(SerializedPrototypeId(proto), 1),
        )
        .unwrap()["items"][0]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let potion = grant(&mut w, &mut r, 10155);
    r.use_backpack_item(&mut w, &potion, false).unwrap();
    let method = w.ability.selected.unwrap();
    assert!(!r.accepts_aim(&w, method, Aim::Object(control)));
    assert!(w.cancel_ability());
    assert!(r.accepts_aim(&w, Method::Spell(34), Aim::Object(control)));
    assert!(!r.accepts_aim(&w, Method::Spell(55), Aim::Object(control)));
    assert!(!r.accepts_aim(&w, Method::Spell(1), Aim::Object(control)));
    let tool = grant(&mut w, &mut r, 15104);
    w.select_tool(&tool).unwrap();
    let locks = w.ability.selected.unwrap();
    assert!(!r.accepts_aim(&w, locks, Aim::Object(control)));
    assert!(!r.accepts_aim(&w, locks, Aim::Object(wall)));
    let door = w
        .cache
        .ordered
        .iter()
        .map(|row| row.key)
        .find(|&k| w.lock_id(k).is_some())
        .unwrap();
    assert!(r.accepts_aim(&w, locks, Aim::Object(door)));
    w.cancel_ability();
    r.drop_item(&mut w, &potion).unwrap();
    let id = inventory::parse_id(&potion).unwrap();
    let pickup = w
        .cache
        .dropped_targets
        .iter()
        .find_map(|(&k, t)| matches!(t.action, Action::Pickup(item) if item==id).then_some(k))
        .unwrap();
    assert!(r.accepts_aim(&w, Method::Spell(34), Aim::Object(pickup)));
    assert!(!r.accepts_aim(&w, Method::Spell(55), Aim::Object(pickup)));
    for proto in [6130, 6117, 6128] {
        let weapon = grant(&mut w, &mut r, proto);
        r.change_equipment(&mut w, EquipmentSlot::Weapon, Some(&weapon), None)
            .unwrap();
        w.toggle_combat();
        w.set_force_attack(true);
        assert!(!w.can_attack(wall));
        assert!(!w.combat_click(wall));
        assert!(w.can_attack(control));
        assert!(w.combat_click(control));
        w.toggle_combat();
    }
}
