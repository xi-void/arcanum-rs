use super::*;
use serde_json::{Value, json};

const SLOT: &str = "000000000000000018f13cb39a7904270007c92400000001";
const CORPSE: &str = "2:06775d283bbf764da47e36bbdbb06ba2";
const AMULET: &str = "2:fd68e454bade8849b23021ffd9f3b598";

fn checkpoint() -> (save::State, InteractiveWorld, InventoryReader) {
    let s = save::Store::user().unwrap().load(SLOT).unwrap();
    assert_eq!(s.tile, (92912, 82548));
    let (mut w, r) = tulla::restore(&s);
    let clock = crate::content::travel::Clock::from_save(s.clock);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    w.update_ability_time(clock.game_second(Duration::ZERO));
    (s, w, r)
}

fn open(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let key = w.active_npc(CORPSE).unwrap();
    pillar::approach(w, r, key);
    assert_eq!(w.take_container_request().as_deref(), Some(CORPSE));
}

fn journal(w: &InteractiveWorld) -> Value {
    let s = serde_json::to_value(w.script_state()).unwrap();
    json!([
        s["flags"],
        s["variables"],
        s["quests"],
        s["rumors"],
        s["logbook_notice"]
    ])
}

fn player_has_amulet(w: &InteractiveWorld, r: &mut InventoryReader) -> bool {
    // The same possession facts feed the original in2807 dialogue condition.
    w.dialogue_inventory(r.resources(), CORPSE, None)
        .unwrap()
        .items
        .iter()
        .any(|(side, name, id)| *side == 0 && *name == 2807 && id == AMULET)
}

fn assert_looted(w: &mut InteractiveWorld, r: &mut InventoryReader, carried: &Value) {
    open(w, r);
    assert!(r.contents(w, Some(CORPSE)).unwrap().entries.is_empty());
    assert!(r.transfer(w, AMULET, CORPSE, "player", None).is_err());
    r.take_all(w, CORPSE).unwrap();
    assert!(w.take_inventory_feedback().is_none());
    assert_eq!(
        r.contents(w, None)
            .unwrap()
            .entries
            .iter()
            .filter(|i| i.id == AMULET)
            .count(),
        1
    );
    assert_eq!(
        w.inspect_item_owner(r.resources(), AMULET).unwrap(),
        *carried
    );
}

fn loot(bulk: bool) {
    let (mut s, mut w, mut r) = checkpoint();
    let previous = journal(&w);
    let key = w.active_npc(CORPSE).unwrap();
    let (resident, _) = w.cache.npc(key).unwrap();
    assert_eq!(r.npc_name(resident, false), "Ogre Bandit");
    let effective =
        mobile::population::Effective::new(&resident.instance(), resident.prototype.as_deref());
    assert_eq!(effective.appearance.use_script.unwrap_or_default(), 0);
    assert_eq!(w.corpse_tile(resident.id), Some((92913, 82547)));
    assert_eq!(resident.prototype_id, 17262);
    assert!(!w.script_state().global_flag(1085));
    assert!(!player_has_amulet(&w, &mut r));
    let last_event = w.script_state().last_item_event.clone();
    open(&mut w, &mut r);
    let loot = r.contents(&w, Some(CORPSE)).unwrap();
    let [item] = loot.entries.as_slice() else {
        panic!("Expected only the amulet")
    };
    assert_eq!((&*item.id, item.slot, item.cells), (AMULET, 0, [2, 1]));
    assert_eq!(w.script_state().last_item_event, last_event);
    let before = w.inspect_item_owner(r.resources(), AMULET).unwrap();
    assert_eq!(before["prototype"], 8179);
    assert_eq!(before["current"]["id"], CORPSE);
    assert_eq!(before["item_statistics"]["carry_scripts"][0][0], 1341);
    assert_eq!(before["item_statistics"]["carry_scripts"][1][0], 0);
    let pack = r.contents(&w, None).unwrap();
    assert!((0..pack.rows * pack.columns).any(|cell| pack.fits(item, cell, false)));
    let (run_default, description) = r.examine_selected_item(&mut w, AMULET).unwrap();
    let description = description.unwrap();
    assert!(!run_default && description.contains("eye in a hexagram"));
    assert_eq!(
        w.script_state().last_item_event.as_ref().unwrap()["attachment"]["event"],
        "examine"
    );
    if bulk {
        r.take_all(&mut w, CORPSE).unwrap();
    } else {
        r.transfer(&mut w, AMULET, CORPSE, "player", None).unwrap();
    }
    let event = w.script_state().last_item_event.as_ref().unwrap();
    assert_eq!(event["attachment"]["event"], "insert_item");
    assert_eq!(event["attachment"]["script"], 1341);
    assert_eq!(event["attachment"]["owner"], AMULET);
    assert_eq!(event["triggerer"], "player");
    assert_eq!(event["source"]["path"], "scr/01341deadorcamuletexamine.scr");
    assert_eq!(
        event["execution"],
        json!({"statement":2,"outcome":{"kind":"return","run_default":false}})
    );
    assert_eq!(w.take_inventory_feedback(), Some(description));
    assert!(player_has_amulet(&w, &mut r));
    let carried = w.inspect_item_owner(r.resources(), AMULET).unwrap();
    assert_eq!(carried["current"]["kind"], "player");
    for field in [
        "id",
        "prototype",
        "original",
        "instance_source",
        "prototype_source",
        "item_statistics",
        "identified",
    ] {
        assert_eq!(carried[field], before[field], "{field}");
    }
    assert_eq!(journal(&w), previous);
    assert_looted(&mut w, &mut r, &carried);
    let store = save::Store::temporary();
    save_at(&w, &mut s, &store, "Looted Crash Site corpse");
    let (mut loaded, mut r) = tulla::restore(&store.load("auto").unwrap());
    assert_looted(&mut loaded, &mut r, &carried);
    assert_eq!(journal(&loaded), previous);
    std::fs::remove_dir_all(store.directory()).unwrap();
}

#[test]
#[ignore = "requires installed data and the crashshiteogre slot"]
fn installed_m145_individual() {
    loot(false);
}

#[test]
#[ignore = "requires installed data and the crashshiteogre slot"]
fn installed_m145_bulk() {
    loot(true);
}

#[test]
#[ignore = "requires installed data and the crashshiteogre slot"]
fn installed_m145_capacity() {
    let (_, mut w, mut r) = checkpoint();
    fill_pack(&mut w, &mut r);
    open(&mut w, &mut r);
    let pack = r.contents(&w, None).unwrap();
    let loot = r.contents(&w, Some(CORPSE)).unwrap();
    assert!(!(0..pack.rows * pack.columns).any(|cell| pack.fits(&loot.entries[0], cell, false)));
    let before = serde_json::to_value(w.save_objects()).unwrap();
    let scripts = serde_json::to_value(w.script_state()).unwrap();
    assert!(
        r.transfer(&mut w, AMULET, CORPSE, "player", None)
            .unwrap_err()
            .contains("does not fit")
    );
    let error = r.take_all(&mut w, CORPSE).unwrap_err();
    assert!(
        error.starts_with("1 item(s) left") && error.contains("does not fit"),
        "{error}"
    );
    assert!(w.take_inventory_feedback().is_none());
    assert_eq!(serde_json::to_value(w.save_objects()).unwrap(), before);
    assert_eq!(serde_json::to_value(w.script_state()).unwrap(), scripts);
    open(&mut w, &mut r);
    assert_eq!(r.contents(&w, Some(CORPSE)).unwrap().entries[0].id, AMULET);
}
