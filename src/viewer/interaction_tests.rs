use super::*;
mod overview;
use arcanum_rs::{
    content::maps::Catalog,
    vfs::{Policy, Vfs},
};

const VIRGIL: &str = "2:a09dcd637a15d4118f1d00e02920220c";
const TEACH: &str = "2:dea47a1ed25bd4118f1d00a0cc6511c6";

pub(super) fn resources() -> Vfs {
    Vfs::from_game(std::env::var_os("ARCANUM_GAME_DIR").unwrap(), Policy::Ce).unwrap()
}

#[cfg(target_os = "linux")]
pub(super) fn rpc_interaction(
    server: &arcanum_rs::developer_ipc::Server,
    world: &mut InteractiveWorld,
    reader: &mut InventoryReader,
    command: &str,
    argument: &str,
) -> serde_json::Value {
    use arcanum_rs::developer::dispatch_args;
    use arcanum_rs::developer_ipc::{Call, Reply, VERSION, call};
    let path = server.path().to_owned();
    let request = Call {
        version: VERSION,
        id: 1,
        command: command.into(),
        args: vec![argument.into()],
    };
    let client = std::thread::spawn(move || call(&path, &request).unwrap());
    let job = server.jobs.recv_timeout(Duration::from_secs(5)).unwrap();
    let mut runtime = super::development::WorldInteraction {
        world,
        reader: Some(reader),
    };
    let (name, result) = dispatch_args(&job.call.command, &job.call.args, &mut runtime);
    job.reply
        .send(Reply::result(job.call.id, name, result))
        .unwrap();
    client.join().unwrap()
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires installed UAP and the isolated M168 playtest store"]
fn installed_m168_rpc_return() {
    let store = save::Store::user().unwrap();
    let mut reader = InventoryReader::new(resources());
    let catalog = Catalog::load(reader.resources()).unwrap();
    let mut handover = None;
    for slot in store.slots().unwrap() {
        let state = store.load(&slot.id).unwrap();
        state.validate_maps(reader.resources(), &catalog).unwrap();
        if slot.metadata.unwrap().name == "M168 - Return" {
            handover = Some(state);
        }
    }
    let s = handover.unwrap();
    let mut world = scene(s.tile, Some(&s));
    let clock = Clock::from_save(s.clock);
    world.set_game_hour(clock.hour(Duration::ZERO));
    world.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    let server = arcanum_rs::developer_ipc::Server::bind_automatic(|| {}).unwrap();
    let npc = "2:1c98eef69c4fca4b81a991ef77800ea0";
    let result = rpc_interaction(&server, &mut world, &mut reader, "talk", npc);
    assert_eq!(result["status"], "completed", "{result}");
    let before = world.character_statistics().base;
    for id in [11, 145, 156, 133] {
        let index = world
            .conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .position(|r| r.available && r.id == Some(id))
            .unwrap();
        assert!(reader.choose_dialogue_response(&mut world, index));
    }
    let after = world.character_statistics().base;
    assert_eq!((after[18] - before[18], after[19] - before[19]), (3100, 10));
    assert_eq!(
        world
            .inspect_item_owner(reader.resources(), "2:daff47216d1fb24a93b6bfe84a60969d")
            .unwrap()["current"]["id"],
        npc
    );
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires installed UAP and the isolated M155 playtest store"]
fn installed_equipment_checkpoint_interactions() {
    use arcanum_rs::content::character::EquipmentSlot;
    let store = save::Store::user().unwrap();
    let slots = store.slots().unwrap();
    let mut reader = InventoryReader::new(resources());
    let catalog = Catalog::load(reader.resources()).unwrap();
    let server = arcanum_rs::developer_ipc::Server::bind_automatic(|| {}).unwrap();
    for (name, actor) in [
        (
            "M155 - Kree woman - staff",
            Some("2:04b413b3ab7ae04d9b96bd2fc154e9cd"),
        ),
        (
            "M155 - Kree man - armor",
            Some("2:27b2bab6beae4c48840f0695d64de88a"),
        ),
        (
            "M155 - Magnus before recruitment",
            Some("2:799f51fcb9f0d31194190048543afaa6"),
        ),
        ("M155 - Machined Plate in pack", None),
    ] {
        let slot = slots
            .iter()
            .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name))
            .unwrap();
        let s = store.load(&slot.id).unwrap();
        s.validate_maps(reader.resources(), &catalog).unwrap();
        let mut world = scene(s.tile, Some(&s));
        if let Some(id) = actor {
            let result = rpc_interaction(&server, &mut world, &mut reader, "attack", id);
            assert_eq!(result["status"], "completed", "{name}: {result}");
            reader.tick_combat(&mut world, Duration::ZERO);
            assert_eq!(world.combat_report()["target"], id, "{name}");
        } else {
            let plate = "65535:a7010000000000000000000000000000";
            let strength = world.character_statistics().attributes[0];
            reader
                .change_equipment(&mut world, EquipmentSlot::Armor, Some(plate), None)
                .unwrap();
            assert_eq!(world.character_statistics().attributes[0], strength + 3);
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires installed data and the three M140 playtest slots"]
fn installed_arronax_checkpoint_interactions() {
    let store = save::Store::user().unwrap();
    let slots = store.slots().unwrap();
    let mut reader = InventoryReader::new(resources());
    let catalog = Catalog::load(reader.resources()).unwrap();
    let server = arcanum_rs::developer_ipc::Server::bind_automatic(|| {}).unwrap();
    for (name, command, status) in [
        ("M140 - Arronax imprisoned", "attack", "failed"),
        ("M140 - Arronax released", "talk", "completed"),
        ("M140 - Arronax combat", "attack", "completed"),
    ] {
        let slot = slots
            .iter()
            .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name))
            .unwrap();
        let s = store.load(&slot.id).unwrap();
        s.validate_maps(reader.resources(), &catalog).unwrap();
        let mut world = scene(s.tile, Some(&s));
        let result = rpc_interaction(
            &server,
            &mut world,
            &mut reader,
            command,
            "2:53870ee904ecf040b79e770f156d41c2",
        );
        assert_eq!(result["status"], status, "{name}: {result}");
        if status == "failed" {
            assert_eq!(result["error"]["message"], "Attack unavailable");
        }
    }
}

fn campaign() -> save::State {
    save::Store::user()
        .unwrap()
        .load(&std::env::var("ARCANUM_TARANT_SLOT").unwrap())
        .unwrap()
}

pub(super) fn scene(tile: (u32, u32), saved: Option<&save::State>) -> InteractiveWorld {
    let mut vfs = resources();
    let maps = Catalog::load(&mut vfs).unwrap();
    let map = maps.find(saved.map_or("5000", |s| s.map.as_str())).unwrap();
    let bounds = map.files(&mut vfs).unwrap().bounds();
    let camera = bounds.camera(tile).unwrap();
    let size = (1280, 720);
    let stream = WorldStream::new(vfs, map.directory.clone(), bounds, tile).unwrap();
    let mut stream = if let Some(s) = saved {
        stream.with_saved_player(
            DoorStates::from_save(&s.doors[&s.map]).unwrap(),
            &s.objects,
            &maps,
        )
    } else {
        stream.with_player()
    }
    .unwrap();
    stream.prepare(&camera, size).unwrap();
    let mut world = stream.into_interactive(|| {}, false).unwrap();
    if let Some(s) = saved {
        world.restore_script_state(s.scripts.clone());
    }
    world.start_placed_player().unwrap();
    world.prepare(&camera, size, (0, 0)).unwrap();
    world
}

/// Dispatch the visible choice through the Classic HUD. The subsequent
/// end-of-event-batch update receives neither a pointer event nor a walk order.
pub(super) fn reply(
    world: &mut InteractiveWorld,
    reader: &mut InventoryReader,
    hud: &mut Hud,
    id: i32,
) -> InteractionUpdate {
    let index = world
        .conversation()
        .unwrap()
        .turn
        .responses
        .iter()
        .position(|r| r.id == Some(id) && r.available)
        .unwrap_or_else(|| panic!("missing response {id}: {}", world.dialogue_diagnostic()));
    assert!(
        hud.choose_dialogue_response(reader, world, index).unwrap(),
        "{}",
        world.dialogue_diagnostic()
    );
    assert!(!world.player_moving());
    update_interactions(world, Some(hud), Some(reader))
}

impl InteractionUpdate {
    pub(super) fn assert_idle(self) {
        assert!(self.inventory.is_none() && self.transition.is_none() && !self.world_map);
    }
}

#[test]
#[ignore = "requires installed data and ARCANUM_PIT_CHAMPION_SLOT after the five original bouts"]
fn installed_pit_classic_reputations() {
    let slot = std::env::var("ARCANUM_PIT_CHAMPION_SLOT").unwrap();
    let saved = save::Store::user().unwrap().load(&slot).unwrap();
    let mut world = scene(saved.tile, Some(&saved));
    let mut reader = InventoryReader::new(resources());
    let mut hud = Hud::load(&ThemeSource::hud(), reader.resources(), Some(100)).unwrap();
    hud.layout((1280, 720));
    hud.toggle_journal(&mut world).unwrap();
    hud.select_journal(hud::Action::JournalReputations).unwrap();
    hud.refresh_journal(&reader.quest_catalog, &world);
    let diagnostic = hud.diagnostics();
    let rows = diagnostic["journal"]["entries"].as_array().unwrap();
    assert_eq!(
        rows.iter()
            .filter(|r| r
                .as_str()
                .unwrap()
                .contains("Champion of the Pit on the Isle of Despair."))
            .count(),
        1
    );
}

#[test]
#[ignore = "requires the isolated Kree statue save and installed Classic data"]
fn installed_m170_dialogue_sheet() {
    let s = save::Store::user()
        .unwrap()
        .load("000000000000000018f1cbaff239b952000b1a9800000000")
        .unwrap();
    let mut world = scene(s.tile, Some(&s));
    let mut r = InventoryReader::new(resources());
    let mut hud = Hud::load(&ThemeSource::hud(), r.resources(), Some(100)).unwrap();
    for _ in 0..2 {
        r.talk_to_actor(&mut world, VIRGIL).unwrap();
        reply(&mut world, &mut r, &mut hud, 388);
        assert!(
            hud.sheet_action(hud::Action::ToggleCharacter, &mut world, &mut r)
                .is_none()
        );
        reply(&mut world, &mut r, &mut hud, 396);
        hud.refresh_sheet(&mut r, &world);
        assert!(hud.sheet_open() && world.conversation().is_none());
        hud.sheet_action(hud.close_sheet_action(), &mut world, &mut r);
        update_interactions(&mut world, Some(&mut hud), Some(&mut r)).assert_idle();
        assert!(!hud.sheet_open());
    }
}

#[test]
#[ignore = "requires installed data and ARCANUM_TARANT_SLOT with Virgil at the docks"]
fn installed_stationary_dialogue_virgil_opens_inventory_once() {
    let s = campaign();
    let mut world = scene(s.tile, Some(&s));
    let mut reader = InventoryReader::new(resources());
    let mut hud = Hud::load(&ThemeSource::hud(), reader.resources(), Some(100)).unwrap();
    reader.talk_to_actor(&mut world, VIRGIL).unwrap();
    let update = reply(&mut world, &mut reader, &mut hud, 386);
    assert!(world.conversation().is_none());
    assert!(update.transition.is_none());
    update
        .inventory
        .expect("expected an inventory update")
        .unwrap();
    assert!(hud.inventory_open());
    hud.layout((1280, 720));
    assert_eq!(hud.diagnostics()["inventory"]["container_id"], VIRGIL);
    update_interactions(&mut world, Some(&mut hud), Some(&mut reader)).assert_idle();
    assert!(hud.inventory_open());
}

#[test]
#[ignore = "requires installed data and a Bates-dead post-pillar ARCANUM_TARANT_SLOT"]
fn installed_stationary_dialogue_teach_immediate_and_deferred_departure() {
    let s = campaign();
    let mut reader = InventoryReader::new(resources());
    let mut hud = Hud::load(&ThemeSource::hud(), reader.resources(), Some(100)).unwrap();
    for defer in [false, true] {
        let mut port = scene((32196, 62497), Some(&s));
        let gold = port.inventory_counters()[0];
        reader.talk_to_actor(&mut port, TEACH).unwrap();
        let intro = port
            .conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .find(|r| r.next == 51 && r.available)
            .unwrap()
            .id
            .unwrap();
        let newspaper = 207 + port.character_statistics().race;
        for id in [intro, 52, 67, newspaper, 562, 222] {
            reply(&mut port, &mut reader, &mut hud, id).assert_idle();
        }
        assert_eq!(port.inventory_counters()[0], gold - 500);
        let last = if defer {
            reply(&mut port, &mut reader, &mut hud, 198).assert_idle();
            assert!(port.conversation().is_none());
            update_interactions(&mut port, Some(&mut hud), Some(&mut reader)).assert_idle();
            reader.talk_to_actor(&mut port, TEACH).unwrap();
            let again = port
                .conversation()
                .unwrap()
                .turn
                .responses
                .iter()
                .find(|r| r.next == 61 && r.available)
                .unwrap()
                .id
                .unwrap();
            for id in [again, 79] {
                reply(&mut port, &mut reader, &mut hud, id).assert_idle();
            }
            232
        } else {
            reply(&mut port, &mut reader, &mut hud, 197).assert_idle();
            201
        };
        let update = reply(&mut port, &mut reader, &mut hud, last);
        assert!(port.conversation().is_none() && update.inventory.is_none());
        let (dest, _, _) = update
            .transition
            .expect("expected departure on the response");
        assert_eq!((dest.map, dest.tile), (Some(5000), (20691, 56027)));
        update_interactions(&mut port, Some(&mut hud), Some(&mut reader)).assert_idle();
        let mut island = scene(dest.tile, None);
        island.inherit_object_state(&mut port);
        let mut clock = Clock::from_save(s.clock);
        let start = clock.game_second(Duration::ZERO);
        island.finish_script_journey(&mut clock, dest);
        assert_eq!(island.player_map_position().unwrap().0, dest.tile);
        assert_eq!(clock.game_second(Duration::ZERO) - start, 240000);
        assert_eq!(island.inventory_counters()[0], gold - 500);
        update_interactions(&mut island, Some(&mut hud), Some(&mut reader)).assert_idle();
    }
}
