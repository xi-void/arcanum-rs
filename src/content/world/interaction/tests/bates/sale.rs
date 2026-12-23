use super::*;
use shrouded_hills::{checkpoint, restore, talk};

const BROKEN: &str = "000000000000000018f386487ea2b7d50001f96c00000004";
const NEAR: &str = "000000000000000018f385d3ce96d0b60001f96c00000003";
const OWNED: &str = "000000000000000018f3865d0a527ee30001f96c00000005";

const SITE: Tile = (61997, 65598);
const MOREAU: &str = "2:6bdba288b165c14a85f33cc6dd564354";
const KEY: &str = "2:e336c860b2564642b9d8bb31d7785093";

fn unsold(w: &InteractiveWorld) {
    assert!(w.script_state().global_flag(1009));
    assert!(!w.script_state().global_flag(2676));
    assert!(!w.script_state().has_reputation(1069));
    assert!(w.cache.inventory.matching_key(64).is_none());
    assert_eq!(w.inventory_counters()[0], 91_589);
}

#[test]
#[ignore = "requires installed Tarant and the gate saves"]
fn installed_m172_sale_approach() {
    let id = OriginalId::parse_key(MOREAU).unwrap();
    let (mut w, mut r) = restore(&checkpoint(BROKEN));
    unsold(&w);
    // Load the seller's sector by camera alone while the PC is still at the gate.
    let gate = w.player_map_position().unwrap().0;
    let mut camera = w.region.camera(w.reference).unwrap();
    camera.follow(project_world_tile(SITE, w.reference).unwrap());
    map_walk::settle_view(&mut w, &camera, crate::camera::Zoom::One);
    pulse(&mut w, &mut r, 0);
    assert_eq!(w.player_map_position().unwrap().0, gate);
    assert!(w.cache.simulates(SITE));
    assert!(w.actor_order(id).is_none());
    // Start just outside the radius. Walk across before the five-second
    // distant heartbeat expires, keeping the camera on the seller.
    w.cache.player.as_mut().unwrap().relocate((61997, 65629));
    pulse(&mut w, &mut r, 11);
    assert!(w.actor_order(id).is_none());
    walk(&mut w, &mut r, (61997, 65628), &mut 22);
    pulse(&mut w, &mut r, 12);
    let key = w.actor_order(id).expect("seller visible on entering range");
    let (npc, tile) = w.cache.npc(key).unwrap();
    assert_eq!(tile, SITE);
    assert!(npc.initially_off && !w.script_state().actor_off(MOREAU, true));
    let view = Viewport::new(camera.position(), (1920, 1080));
    let index = w.cache.raster_index(key).unwrap();
    assert!(
        w.cache
            .visible_raster(index, view, Duration::from_secs(12))
            .is_some()
    );
    assert!(w.cache.interactable(key));
    unsold(&w);

    // The same approach with Bates alive must leave the seller hidden.
    drop((w, r));
    let (mut w, mut r) = restore(&checkpoint(FACTORY));
    assert!(!w.script_state().global_flag(1009));
    praetor::at(&mut w, (61997, 65599));
    pulse(&mut w, &mut r, 0);
    assert!(w.cache.simulates(SITE));
    assert!(w.actor_order(id).is_none());
}

fn ownership(w: &InteractiveWorld, r: &mut InventoryReader, gold: u64) {
    assert_eq!(w.inventory_counters()[0], gold);
    assert!(w.script_state().global_flag(2676));
    let awards = &w.script_state().reputations;
    assert_eq!(awards.iter().filter(|a| a.id == 1069).count(), 1);
    // The carried object is the ring. Check the original key on it as well.
    let ring = w.cache.inventory.matching_key(64).unwrap();
    let report = w.inspect_item_owner(r.resources(), &ring.key()).unwrap();
    let codes = report["item_statistics"]["key_ids"].as_array().unwrap();
    assert_eq!(codes.iter().filter(|n| **n == 64).count(), 1);
    let key = w.inspect_item_owner(r.resources(), KEY).unwrap();
    assert_eq!(key["item_statistics"]["name"], 4423);
    assert_eq!(key["current"]["kind"], "keyring");
    assert_eq!(key["current"]["id"], ring.key());
}

#[test]
#[ignore = "requires installed Tarant and the original seller and owner saves"]
fn installed_m172_sale_controls() {
    let (mut w, mut r) = restore(&checkpoint(NEAR));
    unsold(&w);
    assert_eq!(talk(&mut w, &mut r, 2890, &[2, 21]), MOREAU);
    assert!(!praetor::offered(&w, 33));
    npc::tests::reply(&mut r, &mut w, 39);
    assert!(w.conversation().is_none());
    unsold(&w);
    drop((w, r));

    let (mut w, mut r) = restore(&checkpoint(OWNED));
    ownership(&w, &mut r, 1588);
    r.talk_to_actor(&mut w, MOREAU).unwrap();
    assert!(w.conversation().is_none());
    ownership(&w, &mut r, 1588);
}

fn export(w: &InteractiveWorld, s: &mut save::State, title: &str) {
    if std::env::var("ARCANUM_M172_SALE_EXPORT").as_deref() == Ok("1") {
        snapshot(w, s);
        s.camera_offset = None;
        pit::write_playtest(s, title, None);
    }
}

#[test]
#[ignore = "requires installed Tarant and both gate saves"]
fn installed_m172_sale_purchase() {
    for slot in [INTACT, BROKEN] {
        let mut s = checkpoint(slot);
        let (mut w, mut r) = restore(&s);
        unsold(&w);
        strongbox::cash(&mut w, &mut r, 150_000);
        praetor::at(&mut w, (61997, 65629));
        pulse(&mut w, &mut r, 0);
        assert!(w.active_npc(MOREAU).is_err());
        if slot == INTACT {
            export(&w, &mut s, "M172 - Approach Bates mansion seller");
        }
        praetor::at(&mut w, (61997, 65599));
        pulse(&mut w, &mut r, 1);
        assert_eq!(talk(&mut w, &mut r, 2890, &[2, 21, 33, 61]), MOREAU);
        assert!(w.conversation().is_none());
        ownership(&w, &mut r, 50_000);
        let awards = w.script_state().reputations.clone();
        // Save before S2891 can replace itself with the departure callback.
        let temp = save::Store::temporary();
        save_at(&w, &mut s, &temp, "Bates estate purchased");
        s = temp.load("auto").unwrap();
        (w, r) = restore(&s);
        ownership(&w, &mut r, 50_000);
        r.talk_to_actor(&mut w, MOREAU).unwrap();
        assert!(w.conversation().is_none());
        pulse(&mut w, &mut r, 0);
        assert_eq!(
            w.script_state().replacements[MOREAU][&Event::Heartbeat],
            1338
        );
        praetor::at(&mut w, (61997, 65608));
        pulse(&mut w, &mut r, 11);
        assert!(w.active_npc(MOREAU).is_ok());
        praetor::at(&mut w, (61997, 65609));
        pulse(&mut w, &mut r, 17);
        assert!(
            w.cache.inventory.magick.decayed(MOREAU),
            "{}",
            w.heartbeat_report()
        );
        assert!(w.active_npc(MOREAU).is_err());
        save_at(&w, &mut s, &temp, "Bates seller departed");
        s = temp.load("auto").unwrap();
        (w, r) = restore(&s);
        praetor::at(&mut w, (61997, 65599));
        pulse(&mut w, &mut r, 0);
        assert!(w.cache.inventory.magick.decayed(MOREAU));
        assert!(w.active_npc(MOREAU).is_err());
        ownership(&w, &mut r, 50_000);
        praetor::at(&mut w, (61997, 65660));
        // A busted door is absent from live targets. Its original record
        // still identifies the edge to cross and the saved structural damage.
        let order = doors::key_at(&w, GATE);
        let sector = &w.cache.entries[&tile_sector_id(GATE)].0;
        let Action::Door(gate) = &sector.interactions[&order].action else {
            panic!("expected mansion gate");
        };
        assert_eq!(w.cache.target(order).is_none(), slot == BROKEN);
        assert_eq!(gate.key_id, 64);
        let record = destruction::ObjectId::Record(gate.id);
        assert_eq!(
            w.door_states()
                .structures
                .get(&record)
                .is_some_and(|s| s.busted),
            slot == BROKEN
        );
        if slot == INTACT {
            export(&w, &mut s, "M172 - Bates estate owner at gate");
            cross_gate(&mut w, &mut r, &mut s);
        } else {
            let other = neighbor(GATE, gate.direction).unwrap();
            let mut tick = 0;
            for tile in [GATE, other, GATE] {
                walk(&mut w, &mut r, tile, &mut tick);
            }
        }
        ownership(&w, &mut r, 50_000);
        assert_eq!(w.script_state().reputations, awards);
        std::fs::remove_dir_all(temp.directory()).unwrap();
    }
}
