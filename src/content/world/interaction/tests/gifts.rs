use super::*;
use crate::content::{inventory::Grid, quest::Status};
use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};
use npc::tests::{actors, reply};

const GARRET: &str = "000000000000000018f12f6202b2b97900077bb700000001";
const NORIAN: &str = "000000000000000018f13102d6767240000786f400000000";
const LOGHAIRE: &str = "000000000000000018ef9b846dc83a0b0000e79b00000001";
const LLOYD: &str = "000000000000000018ee6d42d10e6c13000a3ed000000000";
const TRUNK: &str = "2:3e7df55cb291614e8390ea78c33f277c";
const STRONGBOX: &str = "2:daff47216d1fb24a93b6bfe84a60969d";
const BESIDE_TRUNK: Tile = (70220, 92106);

fn checkpoint(slot: &str) -> (save::State, InteractiveWorld, InventoryReader) {
    let s = save::Store::user().unwrap().load(slot).unwrap();
    let (mut w, r) = tulla::restore(&s);
    let clock = crate::content::travel::Clock::from_save(s.clock);
    w.set_game_hour(clock.hour(Duration::ZERO));
    w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
    w.update_ability_time(clock.game_second(Duration::ZERO));
    (s, w, r)
}

fn speaker(w: &mut InteractiveWorld, script: i32) -> String {
    let id = actors(w, Event::Dialogue, script)[0].key();
    let at = w.cache.target(w.active_npc(&id).unwrap()).unwrap().tile;
    if !npc::in_range(w.player_map_position().unwrap().0, at) {
        w.cache.player.as_mut().unwrap().relocate((at.0 + 1, at.1));
    }
    id
}

fn named(w: &InteractiveWorld, r: &mut InventoryReader, npc: &str, name: u32) -> String {
    let facts = w.dialogue_inventory(r.resources(), npc, None).unwrap();
    facts
        .items
        .iter()
        .find(|(side, n, _)| *side != 0 && *n == name)
        .unwrap()
        .2
        .clone()
}

fn replies(w: &mut InteractiveWorld, r: &mut InventoryReader, ids: &[i32]) {
    for &id in ids {
        reply(r, w, id);
    }
}

// Use a light, single-cell item already carried in this campaign. The sole
// fixture adjustment is backpack occupancy. All additions use normal fit checks.
fn fill_pack(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let inv = w.inspect_inventory(r.resources(), "player").unwrap();
    let entries = inv["items"].as_array().unwrap();
    let cells: u64 = entries
        .iter()
        .filter(|i| i["slot"].as_u64().is_some_and(|s| s < 120))
        .map(|i| i["footprint"][0].as_u64().unwrap() * i["footprint"][1].as_u64().unwrap())
        .sum();
    let proto = entries
        .iter()
        .filter(|i| i["footprint"] == serde_json::json!([1, 1]) && i["category"] == "generic")
        .min_by_key(|i| i["item_statistics"]["weight"].as_i64().unwrap_or_default())
        .expect("one-cell pack filler")["prototype"]
        .as_u64()
        .unwrap() as u32;
    if cells < 120 {
        w.player_command(
            r.resources(),
            PlayerCommand::AddItem(SerializedPrototypeId(proto), (120 - cells) as u32),
        )
        .unwrap();
    }
}

fn make_space(w: &mut InteractiveWorld, r: &mut InventoryReader) {
    let largest = r
        .contents(w, None)
        .unwrap()
        .entries
        .into_iter()
        .filter(|i| i.movable && i.removable && i.slot < 120 && i.category != 12)
        .max_by_key(|i| i.cells[0] * i.cells[1])
        .unwrap();
    r.drop_item(w, &largest.id).unwrap();
}

fn make_space_for(w: &mut InteractiveWorld, r: &mut InventoryReader, item: &serde_json::Value) {
    let id = inventory::parse_id(item["id"].as_str().unwrap()).unwrap();
    let cells = serde_json::from_value(item["footprint"].clone()).unwrap();
    let pack = r.contents(w, None).unwrap();
    let mut grid = Grid::default();
    let mut removable = Vec::new();
    for entry in pack
        .entries
        .into_iter()
        .filter(|e| e.slot < pack.rows * pack.columns)
    {
        let id = inventory::parse_id(&entry.id).unwrap();
        grid.items.insert(id, (entry.slot, entry.cells));
        if entry.movable && entry.removable && !matches!(entry.category, 11 | 12) {
            removable.push((entry.cells[0] * entry.cells[1], id));
        }
    }
    removable.sort();
    while grid.fit(id, cells, pack.rows, None).is_none() {
        let (_, remove) = removable.pop().expect("enough removable backpack items");
        r.drop_item(w, &remove.key()).unwrap();
        grid.items.remove(&remove);
    }
}

fn export(w: &InteractiveWorld, s: &mut save::State, name: &str) {
    if std::env::var_os("ARCANUM_M144_EXPORT").is_some() {
        let temp = save::Store::temporary();
        save_at(w, s, &temp, name);
        let metadata = temp.slots().unwrap().pop().unwrap().metadata.unwrap();
        save::Store::user()
            .unwrap()
            .write(None, metadata, s, &[])
            .unwrap();
        std::fs::remove_dir_all(temp.directory()).unwrap();
    }
}

fn assert_same_item(before: &serde_json::Value, after: &serde_json::Value) {
    for field in [
        "id",
        "prototype",
        "instance_source",
        "original",
        "item_statistics",
        "durability",
        "identified",
    ] {
        assert_eq!(before[field], after[field], "{field}");
    }
}

fn pickup_target(w: &InteractiveWorld, item: &str) -> bool {
    w.cache.ordered.iter().any(|row| {
        matches!(w.cache.target(row.key).map(|t| &t.action),
        Some(Action::Pickup(id)) if id.key() == item)
    })
}

fn recover(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    s: &mut save::State,
    before: &serde_json::Value,
) {
    let item = before["id"].as_str().unwrap();
    let after = w.inspect_item_owner(r.resources(), item).unwrap();
    assert_same_item(before, &after);
    assert_eq!(
        after["current"],
        serde_json::json!({"kind":"world","map":w.map,"tile":w.player_map_position().unwrap().0})
    );
    assert!(pickup_target(w, item));
    assert!(r.pickup(w, item).unwrap_err().contains("does not fit"));
    let active = w.cache.active.clone();
    let sector = tile_sector_id(w.player_map_position().unwrap().0);
    w.cache.activate(
        &active
            .iter()
            .copied()
            .filter(|id| *id != sector)
            .collect::<Vec<_>>(),
    );
    assert!(!pickup_target(w, item));
    w.cache.activate(&active);
    assert!(pickup_target(w, item));

    let temp = save::Store::temporary();
    save_at(w, s, &temp, "Dropped gift");
    (*w, *r) = tulla::restore(&temp.load("auto").unwrap());
    w.update_ability_time(
        crate::content::travel::Clock::from_save(s.clock).game_second(Duration::ZERO),
    );
    std::fs::remove_dir_all(temp.directory()).unwrap();
    assert!(pickup_target(w, item));
    assert_eq!(w.inspect_item_owner(r.resources(), item).unwrap(), after);
    make_space_for(w, r, before);
    r.pickup(w, item).unwrap();
    let carried = w.inspect_item_owner(r.resources(), item).unwrap();
    assert_same_item(before, &carried);
    assert_eq!(carried["current"]["kind"], "player");
    assert!(!pickup_target(w, item));
    assert!(r.pickup(w, item).is_err());
}

// Compare the previous named transfer with the negative DLG operation on
// the same instance. A later bad operation must roll the entire effect back.
fn check_rollback(w: &mut InteractiveWorld, r: &mut InventoryReader, npc: &str, name: u32) {
    let before = serde_json::to_value(w.save_objects()).unwrap();
    for gift in [false, true] {
        let mut facts = w.dialogue_inventory(r.resources(), npc, None).unwrap();
        if gift {
            facts.dialogue_gift(name);
            facts.give(name, 0, 1).unwrap();
        } else {
            facts.give(name, 1, 0).unwrap();
        }
        let mut scripts = w.cache.scripts.clone();
        scripts.interaction = Some(facts);
        let error = w
            .commit_script_inventory(r.resources(), npc, &mut scripts)
            .unwrap_err();
        assert!(
            error.contains(if gift {
                "specified source"
            } else {
                "does not fit"
            }),
            "{error}"
        );
        assert_eq!(serde_json::to_value(w.save_objects()).unwrap(), before);
    }
    let mut facts = w.dialogue_inventory(r.resources(), npc, None).unwrap();
    facts.dialogue_gift(name);
    let mut staged = w.cache.scripts.clone();
    staged.interaction = Some(facts);
    let pc = w.cache.player.take();
    let refused = w.commit_script_inventory(r.resources(), npc, &mut staged);
    w.cache.player = pc;
    assert!(refused.is_err());
    assert_eq!(serde_json::to_value(w.save_objects()).unwrap(), before);
}

// Exercise a divisible named gift on the full grid with two real coin stacks.
// The outer transaction discards the stack setup before playing the quest.
fn check_stack(w: &mut InteractiveWorld, r: &mut InventoryReader, npc: &str) {
    let result: Result<(), String> = w.exchange(|w| {
        let coins = r
            .contents(w, None)?
            .entries
            .into_iter()
            .find(|i| i.category == 8)
            .unwrap();
        let report = w.inspect_item_owner(r.resources(), &coins.id)?;
        let name = report["item_statistics"]["name"].as_u64().unwrap() as u32;
        let mut facts = w.dialogue_inventory(r.resources(), npc, None)?;
        facts.give(name, 0, 1)?;
        let mut staged = w.cache.scripts.clone();
        staged.interaction = Some(facts);
        w.commit_script_inventory(r.resources(), npc, &mut staged)?;
        w.player_command(r.resources(), PlayerCommand::AddGold(1))?;
        let incoming = named(w, r, npc, name);
        let quantity = w.inspect_item_owner(r.resources(), &incoming)?["quantity"]
            .as_u64()
            .unwrap();
        let prior = w.inventory_counters()[0];
        let mut facts = w.dialogue_inventory(r.resources(), npc, None)?;
        facts.dialogue_gift(name);
        staged.interaction = Some(facts);
        w.commit_script_inventory(r.resources(), npc, &mut staged)?;
        assert_eq!(
            w.inspect_item_owner(r.resources(), &incoming)?["current"]["kind"],
            "merged"
        );
        assert_eq!(w.inventory_counters()[0], prior + quantity);
        Err("restore full-pack checkpoint".into())
    });
    assert_eq!(result.unwrap_err(), "restore full-pack checkpoint");
}

#[test]
#[ignore = "requires installed data and the M144 Isle of Despair checkpoint"]
fn installed_norian_moonshine() {
    for full in [true, false] {
        let (mut s, mut w, mut r) = checkpoint(NORIAN);
        let npc = speaker(&mut w, 1348);
        let jug = named(&w, &mut r, &npc, 3602);
        let before = w.inspect_item_owner(r.resources(), &jug).unwrap();
        assert_eq!(before["current"]["id"], npc);
        assert_eq!(
            w.script_state().quests.status(1070, false),
            Some(Status::Mentioned)
        );
        assert!(!w.script_state().marked_areas.contains(&31));
        if !full {
            make_space_for(&mut w, &mut r, &before);
            export(&w, &mut s, "M144 Norian - space");
        }
        let jugs = |w: &InteractiveWorld, r: &mut InventoryReader| {
            w.dialogue_inventory(r.resources(), &npc, None)
                .unwrap()
                .items
                .into_iter()
                .filter_map(|(_, name, id)| (name == 3602).then_some(id))
                .collect::<BTreeSet<_>>()
        };
        let original = jugs(&w, &mut r);
        r.talk_to_actor(&mut w, &npc).unwrap();
        replies(&mut w, &mut r, &[3, 69, 58]);
        assert_eq!(w.conversation().unwrap().turn.line, 63);
        reply(&mut r, &mut w, 64);
        if full {
            recover(&mut w, &mut r, &mut s, &before);
        }
        let carried = w.inspect_item_owner(r.resources(), &jug).unwrap();
        assert_same_item(&before, &carried);
        assert_eq!(carried["current"]["kind"], "player");
        assert_eq!(
            w.script_state().quests.status(1070, false),
            Some(Status::Accepted)
        );
        assert!(w.script_state().marked_areas.contains(&31));
        r.talk_to_actor(&mut w, &npc).unwrap();
        replies(&mut w, &mut r, &[3, 70, 80]);
        assert_eq!(jugs(&w, &mut r), original);
    }
}

#[test]
#[ignore = "requires installed data and the M144 Black Root checkpoint"]
fn installed_garret_trunk_key() {
    for mode in ["full", "space", "original keyring"] {
        let (mut s, mut w, mut r) = checkpoint(GARRET);
        let npc = speaker(&mut w, 1727);
        let ring = r
            .contents(&w, None)
            .unwrap()
            .entries
            .into_iter()
            .find(|i| i.category == 12)
            .unwrap();
        if mode != "original keyring" {
            r.drop_item(&mut w, &ring.id).unwrap();
            if mode == "full" {
                fill_pack(&mut w, &mut r);
                check_stack(&mut w, &mut r, &npc);
                // Exercise rollback with an occupied tile before stepping off the ring.
                check_rollback(&mut w, &mut r, &npc, 4420);
                let player_tile = w.player_map_position().unwrap().0;
                w.cache.player.as_mut().unwrap().relocate(BESIDE_TRUNK);
                let trunk = inventory::parse_id(TRUNK).unwrap();
                assert!(
                    r.use_container(&mut w, trunk)
                        .unwrap_err()
                        .contains("locked")
                );
                assert_eq!(
                    w.inspect_item_owner(r.resources(), STRONGBOX).unwrap()["current"]["id"],
                    TRUNK
                );
                w.cache.player.as_mut().unwrap().relocate(player_tile);
            }
            walk(&mut w, &mut r, (70219, 92110), &mut 0);
            export(&w, &mut s, &format!("M144 Garret - {mode}"));
        }
        let key = named(&w, &mut r, &npc, 4420);
        let before = w.inspect_item_owner(r.resources(), &key).unwrap();
        assert_eq!(before["current"]["id"], npc);
        assert_eq!(before["prototype"], 12080);
        r.talk_to_actor(&mut w, &npc).unwrap();
        replies(&mut w, &mut r, &[4, 24, 30, 47, 71, 76, 85, 178, 185]);
        assert_eq!(w.conversation().unwrap().turn.line, 190);
        reply(&mut r, &mut w, 191);
        assert!(w.cache.scripts.global_flag(2325));
        assert_eq!(
            w.cache.scripts.quests.status(1083, false),
            Some(Status::Achieved)
        );
        let after = w.inspect_item_owner(r.resources(), &key).unwrap();
        assert_same_item(&before, &after);
        match mode {
            "full" => recover(&mut w, &mut r, &mut s, &before),
            "space" => assert_eq!(after["current"]["kind"], "player"),
            _ => assert_eq!(
                after["current"],
                serde_json::json!({"kind":"keyring","id":ring.id})
            ),
        }
        r.talk_to_actor(&mut w, &npc).unwrap();
        assert!(
            !w.conversation()
                .unwrap()
                .turn
                .responses
                .iter()
                .any(|r| matches!(r.id, Some(6..=11)))
        );
        w.close_dialogue("cancelled");
        if mode == "full" {
            let contents = w.inspect_inventory(r.resources(), TRUNK).unwrap();
            assert_eq!(contents["container"]["matching_key"], key);
            assert!(
                contents["items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|i| i["id"] == STRONGBOX && i["item_statistics"]["name"] == 5645)
            );
            w.cache.player.as_mut().unwrap().relocate(BESIDE_TRUNK);
            r.use_container(&mut w, inventory::parse_id(TRUNK).unwrap())
                .unwrap();
            let strongbox = w.inspect_item_owner(r.resources(), STRONGBOX).unwrap();
            make_space_for(&mut w, &mut r, &strongbox);
            r.transfer(&mut w, STRONGBOX, TRUNK, "player", None)
                .unwrap();
            assert_eq!(
                w.inspect_item_owner(r.resources(), STRONGBOX).unwrap()["current"]["kind"],
                "player"
            );
        }
    }
}

#[test]
#[ignore = "requires installed data and the M144 Wheel Clan checkpoint"]
fn installed_loghaire_letter() {
    for full in [true, false] {
        let (mut s, mut w, mut r) = checkpoint(LOGHAIRE);
        let npc = speaker(&mut w, 1071);
        let letter = named(&w, &mut r, &npc, 5203);
        let before = w.inspect_item_owner(r.resources(), &letter).unwrap();
        assert_eq!(before["current"]["id"], npc);
        assert_eq!(before["prototype"], 14083);
        if full {
            fill_pack(&mut w, &mut r);
            check_rollback(&mut w, &mut r, &npc, 5203);
        } else {
            make_space_for(&mut w, &mut r, &before);
        }
        export(
            &w,
            &mut s,
            if full {
                "M144 Loghaire - full"
            } else {
                "M144 Loghaire - space"
            },
        );
        r.talk_to_actor(&mut w, &npc).unwrap();
        replies(
            &mut w,
            &mut r,
            &[
                3, 8, 63, 26, 75, 90, 101, 104, 109, 117, 120, 123, 132, 146, 153, 182, 186, 190,
                193, 209, 212, 216, 299,
            ],
        );
        assert_eq!(w.conversation().unwrap().turn.line, 301);
        assert_eq!(w.cache.scripts.story_state, 8);
        assert_eq!(
            w.cache.scripts.quests.status(1017, false),
            Some(Status::Completed)
        );
        assert_eq!(
            w.cache.scripts.quests.status(1018, false),
            Some(Status::Accepted)
        );
        reply(&mut r, &mut w, 302);
        assert!(w.conversation().is_none());
        if full {
            recover(&mut w, &mut r, &mut s, &before);
        }
        let after = w.inspect_item_owner(r.resources(), &letter).unwrap();
        assert_same_item(&before, &after);
        assert_eq!(after["current"]["kind"], "player");
        r.use_backpack_item(&mut w, &letter, true).unwrap();
        assert_eq!(w.script_state().written.unwrap().start, 1180);
        w.close_written();
        r.talk_to_actor(&mut w, &npc).unwrap();
        assert_ne!(w.conversation().map(|s| s.turn.line), Some(1));
        let facts = w.dialogue_inventory(r.resources(), &npc, None).unwrap();
        assert_eq!(facts.items.iter().filter(|(_, n, _)| *n == 5203).count(), 1);
    }
}

#[test]
#[ignore = "requires installed data and the M144 Shrouded Hills checkpoint"]
fn installed_lloyd_dagger() {
    for full in [false, true] {
        let (mut s, mut w, mut r) = checkpoint(LLOYD);
        let npc = speaker(&mut w, 1140);
        assert!(w.cache.scripts.global_flag(2069));
        assert_eq!(
            w.cache.scripts.quests.status(1036, false),
            Some(Status::Completed)
        );
        if full {
            fill_pack(&mut w, &mut r);
        } else {
            make_space(&mut w, &mut r);
        }
        export(
            &w,
            &mut s,
            if full {
                "M144 Lloyd - full"
            } else {
                "M144 Lloyd - space"
            },
        );
        let daggers = |w: &InteractiveWorld| {
            serde_json::to_value(w.save_objects()).unwrap()["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|c| {
                    c["prototype"]
                        == crate::prototype::BasicPrototypeId(6051)
                            .serialized()
                            .unwrap()
                            .0
                })
                .map(|c| {
                    serde_json::from_value::<crate::sector::objects::OriginalId>(c["id"].clone())
                        .unwrap()
                })
                .collect::<BTreeSet<_>>()
        };
        let old = daggers(&w);
        r.talk_to_actor(&mut w, &npc).unwrap();
        reply(&mut r, &mut w, 9);
        assert_eq!(w.conversation().unwrap().turn.line, 101);
        reply(&mut r, &mut w, 103);
        let rewarded = daggers(&w);
        let new: Vec<_> = rewarded.difference(&old).collect();
        assert_eq!(new.len(), 1);
        let dagger = w.inspect_item_owner(r.resources(), &new[0].key()).unwrap();
        assert_eq!(dagger["generated"], true);
        assert_eq!(
            dagger["current"]["kind"],
            if full { "world" } else { "player" }
        );
        r.talk_to_actor(&mut w, &npc).unwrap();
        assert!(
            !w.conversation()
                .unwrap()
                .turn
                .responses
                .iter()
                .any(|r| matches!(r.id, Some(9 | 15)))
        );
        reply(&mut r, &mut w, 10);
        assert_eq!(daggers(&w), rewarded);
    }
}
