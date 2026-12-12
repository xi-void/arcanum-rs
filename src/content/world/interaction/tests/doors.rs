use super::*;
use crate::content::fate::Fate;
use crate::developer::PlayerCommand;

#[test]
#[ignore = "requires the installed Falchion altar sector"]
fn installed_saved_scenery_switch_still_rejects_missing_records_and_invalid_doors() {
    let mut vfs = Vfs::from_game(
        std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
        crate::vfs::Policy::Ce,
    )
    .unwrap();
    let map = "void - cave of kriggyrd's falchion";
    let altar = (335544326, 74);
    let mut saved = DoorStates::default().for_save();
    saved.switched_off.insert(altar);
    saved.validate(&mut vfs, map).unwrap();
    saved.changed.push((altar, true));
    assert_eq!(
        saved.validate(&mut vfs, map).unwrap_err().to_string(),
        format!("Saved door {map}/335544326:74 is unavailable")
    );
    saved.changed.clear();
    saved.switched_off.insert((altar.0, usize::MAX));
    assert!(saved.validate(&mut vfs, map).is_err());
}

pub(super) fn key_at(world: &InteractiveWorld, tile: Tile) -> WorldOrder {
    world.cache.entries[&tile_sector_id(tile)].0.doors_at[&tile][0]
}

pub(super) fn leaf(world: &InteractiveWorld, key: WorldOrder) -> &Door {
    let Action::Door(d) = &world.cache.target(key).unwrap().action else {
        panic!("expected portal")
    };
    d
}

#[test]
fn closing_goal_polls_then_closes_and_preserves_remaining_time() {
    let ms = Duration::from_millis;
    for flags in [0x100, 0x101, 0x80] {
        assert!(PendingClose::after_open(Kind::Door, flags, ms(100), ms(0)).is_none());
    }
    let mut goal = PendingClose::after_open(Kind::Door, 1, ms(100), ms(0)).unwrap();
    assert!(!goal.poll(ms(1799), false));
    assert!(!goal.clear);
    assert!(!goal.poll(ms(1800), true));
    assert!(!goal.poll(ms(3300), false));
    assert!(goal.clear);
    // A follower steps back into the opening during the final delay.
    assert!(!goal.poll(ms(4800), true));
    assert!(!goal.poll(ms(6300), false));
    let id = (10, 4);
    let mut states = DoorStates::default();
    states.poses.insert(
        id,
        Change {
            open: true,
            started: None,
        },
    );
    states.pending.insert(id, goal);
    states.last_tick = ms(6900);
    let wire = serde_json::to_value(states.for_save()).unwrap();
    let mut restored =
        DoorStates::from_save(&serde_json::from_value(wire.clone()).unwrap()).unwrap();
    let goal = restored.pending.get_mut(&id).unwrap();
    assert!(!goal.poll(ms(20), false));
    assert!(!goal.poll(ms(919), false));
    assert!(goal.poll(ms(920), false));
    let mut old = wire;
    old.as_object_mut().unwrap().remove("pending");
    let old = DoorStates::from_save(&serde_json::from_value(old).unwrap()).unwrap();
    assert!(!old.pending[&id].clear);
}

#[test]
#[ignore = "requires installed Shrouded Hills and Dernholm merchants and portals"]
fn installed_other_settlement_shifts() {
    for (center, merchant, code, day, night, public, bedroom) in [
        (
            (90230, 84152),
            "2:ded3224facf0d31194190048543afaa6",
            Some(23),
            (90227, 84154),
            (90226, 84147),
            (90228, 84158),
            (90227, 84150),
        ),
        (
            (79124, 105625),
            "2:a501f64217696847a2db3cb5c9c8af21",
            None,
            (79124, 105623),
            (79122, 105631),
            (79130, 105626),
            (79125, 105630),
        ),
    ] {
        let (mut w, mut r) = placed_scene(5000, center);
        let id = inventory::parse_id(merchant).unwrap();
        let keys = w.npc_keys(id, false);
        assert_eq!(keys.first().copied(), code);
        let public = key_at(&w, public);
        let private = key_at(&w, bedroom);
        assert_eq!(leaf(&w, private).key_id, code.unwrap_or(0));
        let mut tick = 0;
        for (hour, goal) in [(22, night), (7, day)] {
            w.set_game_hour(hour);
            assert_eq!(locked(leaf(&w, public).flags, w.cache.hour), hour == 22);
            for _ in 0..180 {
                tick += 1;
                let now = Duration::from_millis(tick * 400);
                w.advance_effects(now);
                r.tick_combat(&mut w, now);
                let (_, at) = w.cache.npc(w.actor_order(id).unwrap()).unwrap();
                if at.0.abs_diff(goal.0).max(at.1.abs_diff(goal.1)) <= 1 {
                    break;
                }
            }
            let (_, at) = w.cache.npc(w.actor_order(id).unwrap()).unwrap();
            assert!(
                at.0.abs_diff(goal.0).max(at.1.abs_diff(goal.1)) <= 1,
                "{merchant} hour {hour} at {at:?} expected {goal:?}"
            );
        }
    }
}

#[test]
#[ignore = "requires Tarant private and public portal records and original Unlocking Cantrip"]
fn installed_party_permissions_and_after_hours_bypass() {
    let (mut w, mut r) = placed_scene(5000, (62038, 65632));
    let private = key_at(&w, (62030, 65626));
    let door = leaf(&w, private);
    let from = neighbor(door.tile, door.direction).unwrap();
    let bedroom = door.tile;
    assert_eq!(door.flags, 1);
    let id = inventory::parse_id("2:1d902fc1ce710c4cbb0482040169b2f3").unwrap();
    let visitor = inventory::parse_id("2:021c021825d2a1478af9ac7853c33327").unwrap();
    for (actor, following, allowed) in [
        (id, true, true),
        (visitor, true, false),
        (visitor, false, true),
    ] {
        let user = NpcDoorAccess {
            actor: Actor::Npc(actor, None),
            following,
            keys: w.npc_keys(actor, following),
            can_jump: true,
        };
        assert_eq!(
            door.may_open(
                &w.cache.door_states,
                22,
                user.authorized(&w.cache, door, from),
                &w.cache.scripts,
                from,
                user.actor
            )
            .is_ok(),
            allowed
        );
    }

    for (actor, has_key) in [(visitor, false), (id, true)] {
        let follower = NpcDoorAccess {
            actor: Actor::Npc(actor, None),
            following: true,
            keys: w.npc_keys(actor, true),
            can_jump: true,
        };
        let step = w
            .cache
            .npc_door_step(from, bedroom, Duration::ZERO, &follower);
        assert_eq!(matches!(step, Some(NpcDoorStep::Opened(_))), has_key);
        assert_eq!(w.cache.door_states.is_open(leaf(&w, private)), has_key);
        if has_key {
            assert!(matches!(
                w.cache.npc_door_step(from, bedroom, Duration::from_secs(1), &follower),
                Some(NpcDoorStep::Move(_, to)) if to == bedroom
            ));
        }
    }

    w.set_game_hour(22);
    let key = key_at(&w, (62038, 65633));
    let d = leaf(&w, key);
    let street = neighbor(d.tile, d.direction).unwrap();
    w.cache.player.as_mut().unwrap().relocate(street);
    assert!(
        w.cache
            .use_target(key, Duration::ZERO, &mut None)
            .unwrap()
            .is_err()
    );
    w.player_command(&mut r.vfs, PlayerCommand::SetStat("WP".into(), 18))
        .unwrap();
    let learned = w
        .player_command(
            &mut r.vfs,
            PlayerCommand::LearnSpell("Unlocking Cantrip".into()),
        )
        .unwrap();
    w.player_command(&mut r.vfs, PlayerCommand::AddFatePoints(1))
        .unwrap();
    w.set_fate(Fate::MaximumSpell, true).unwrap();
    w.ability.request = Some((
        abilities::Aim::Object(key),
        abilities::Method::Spell(learned["spell"].as_u64().unwrap() as usize),
    ));
    r.resolve_targeted_action(&mut w, Duration::ZERO);
    r.resolve_targeted_action(&mut w, Duration::from_secs(2));
    assert!(
        !locked(
            w.cache
                .door_states
                .flags(w.lock_id(key).unwrap(), leaf(&w, key).flags),
            22
        ),
        "{:?}",
        w.ability.last
    );
    w.cache
        .use_target(key, Duration::from_secs(3), &mut None)
        .unwrap()
        .unwrap();
    assert!(w.cache.door_states.is_open(leaf(&w, key)));
    w.advance_doors(Duration::from_secs(6));
    w.advance_doors(Duration::from_secs(8));
    assert!(!w.cache.door_states.is_open(leaf(&w, key)));
    assert!(!locked(
        w.cache
            .door_states
            .flags(w.lock_id(key).unwrap(), leaf(&w, key).flags),
        22
    ));

    // The other leaf is still locked. Pick it after hours using the same
    // targeted tool action and Fate choice available from the Classic HUD.
    let other = key_at(&w, (62038, 65634));
    let d = leaf(&w, other);
    let street = neighbor(d.tile, d.direction).unwrap();
    w.cache.player.as_mut().unwrap().relocate(street);
    let tools = w
        .player_command(
            &mut r.vfs,
            PlayerCommand::AddItem(crate::prototype::SerializedPrototypeId(15104), 1),
        )
        .unwrap();
    w.player_command(&mut r.vfs, PlayerCommand::AddFatePoints(1))
        .unwrap();
    w.set_fate(Fate::PickLocks, true).unwrap();
    w.select_tool(tools["items"][0].as_str().unwrap()).unwrap();
    w.ability.request = Some((abilities::Aim::Object(other), w.ability.selected.unwrap()));
    r.resolve_targeted_action(&mut w, Duration::from_secs(10));
    assert_eq!(w.ability.last.as_ref().unwrap()["outcome"], "success");
    let (loaded, _) = npc::tests::campaign_at(street, Some(&w));
    assert!(!locked(
        loaded
            .cache
            .door_states
            .flags(loaded.lock_id(other).unwrap(), leaf(&loaded, other).flags),
        22
    ));
}

#[test]
#[ignore = "requires installed Bates Mansion billiard-room door and resident"]
fn installed_non_shop_door_occupancy_combat_and_reload() {
    let (mut w, mut r) = placed_scene(5011, (80, 102));
    let key = w.cache.entries[&67108865]
        .0
        .doors_at
        .values()
        .flatten()
        .copied()
        .find(|&k| leaf(&w, k).id.1 == 244)
        .unwrap();
    let door = leaf(&w, key);
    let at = door.tile;
    let side = neighbor(at, door.direction).unwrap();
    let ms = Duration::from_millis;
    w.cache.player.as_mut().unwrap().relocate(at);
    w.cache.use_target(key, ms(0), &mut None).unwrap().unwrap();
    assert!(!w.advance_doors(ms(4000)));
    assert!(w.cache.door_states.is_open(leaf(&w, key)));
    let (mut w, _) = npc::tests::scene_at("5011", Some(at), Some(&w));
    assert!(w.cache.door_states.is_open(leaf(&w, key)));
    w.advance_doors(ms(0));
    w.cache.player.as_mut().unwrap().relocate(side);
    let (source, &actor) = w
        .cache
        .active_actors
        .iter()
        .find(|(k, _)| w.cache.npc(**k).is_some())
        .unwrap();
    let origin = (source.1.2, source.1.1);
    w.relocate_actor(actor, Some(*source), origin, at);
    w.cache.activate(&w.cache.active.clone());
    assert!(!w.advance_doors(ms(1500)));
    assert!(w.cache.living_npc_at(&w.map, at));
    w.relocate_actor(actor, w.actor_order(actor), at, origin);
    w.cache.activate(&w.cache.active.clone());
    assert!(!w.advance_doors(ms(3000)));
    w.set_combat_mode(inventory::combat::CombatMode {
        turn_based: true,
        fast_turn_based: false,
    });
    r.engage(&mut w, actor, false, None).unwrap();
    assert!(w.cache.inventory.combat.timed());
    assert!(!w.advance_doors(ms(4500)));
    w.cache.inventory.combat.leave();
    assert!(!w.advance_doors(ms(6000)));
    assert!(w.advance_doors(ms(7500)));
    assert!(!w.cache.door_states.is_open(leaf(&w, key)));
    assert!(!w.advance_doors(ms(9000)));
    assert!(w.cache.door_states.locks.is_empty());
}
