use super::*;
use crate::content::player::path::take_search_peak;

const TELEGRAPH: &str = "000000000000000018f15b74b8cf1b310008217e00000001";
const PANARII: &str = "000000000000000018efcc106bf21b190001b56a00000002";
const VIRGIL: &str = "2:a09dcd637a15d4118f1d00e02920220c";
const DOORWAY: Tile = (62119, 65658);
const OUTSIDE: Tile = (62118, 65660);
const INSIDE: Tile = (62119, 65656);

fn traverse(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    goal: Tile,
    tick: &mut u64,
) -> Vec<Tile> {
    take_search_peak();
    w.walk_to_tile(goal, false).unwrap();
    let peak = take_search_peak();
    assert!(peak < 128, "short doorway order explored {peak} nodes");
    let mut visited = Vec::new();
    for _ in 0..24 {
        *tick += 1;
        let now = Duration::from_millis(*tick * 500);
        w.advance_effects(now);
        w.advance_player(now, None);
        r.read_scenery(w);
        let tile = w.player_map_position().unwrap().0;
        if visited.last() != Some(&tile) {
            visited.push(tile);
        }
        if !w.player_moving() {
            return visited;
        }
    }
    panic!("Unfinished order to {goal:?}, visited {visited:?}");
}

// Start at the deployed NPC stage. The item-to-NPC transform itself is a
// separate dependency. Read its prototype operand, then execute the installed
// script's remaining statements to establish the actual follower relationship.
fn constructed_follower(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    script: i32,
) -> OriginalId {
    let program = Script::load(r.resources(), script).unwrap();
    let transform = &program.code().statements[0].action;
    assert_eq!(transform.opcode, 40);
    let proto =
        crate::prototype::BasicPrototypeId(transform.literal(0).unwrap().try_into().unwrap())
            .serialized()
            .unwrap()
            .0;
    let at = w.player_map_position().unwrap().0;
    r.prepare_script_spawns(w, &[(proto, at)]).unwrap()(w);
    let id = w
        .cache
        .active_actors
        .iter()
        .find_map(|(&k, &id)| {
            w.cache
                .npc(k)
                .is_some_and(|(npc, _)| npc.prototype_id == proto && npc.placement == "generated")
                .then_some(id)
        })
        .unwrap();
    let attachment = Attachment {
        owner: id.key(),
        event: Event::Hit,
        script,
        initial: Default::default(),
    };
    let mut state = w.script_state().clone();
    state.interaction = Some(w.script_inventory(r.resources(), &id.key(), None).unwrap());
    program
        .execute(
            &Invocation {
                attachment: &attachment,
                triggerer: Actor::Player,
                position: 1,
                hour: w.cache.hour,
                follows_player: Some(false),
                npc_flags: None,
                locations: [Some(at), Some(at)],
                met: None,
            },
            &mut state,
        )
        .unwrap();
    assert!(state.following(&id.key()));
    state.interaction = None;
    w.restore_script_state(state);
    id
}

#[test]
#[ignore = "requires installed data and the isolated Panarii and Telegraph checkpoints"]
fn mixed_party_walks_through_the_door_and_follows_a_reversal() {
    let store = save::Store::user().unwrap();
    let (mut temple, _) = tulla::restore(&store.load(PANARII).unwrap());
    let (mut w, mut r) = tulla::restore(&store.load(TELEGRAPH).unwrap());
    w.inherit_object_state(&mut temple);
    let followers = r.party_portraits(&w);
    assert_eq!(followers.len(), 2);
    // Controlled setup: grant the college, then cast both installed programs.
    // The spells choose their creatures and apply normal allegiance and costs.
    let spell = w
        .player_command(
            r.resources(),
            crate::developer::PlayerCommand::LearnSpell("74".into()),
        )
        .unwrap();
    assert_eq!(spell["spell"], 74);
    for (n, spell) in [74, 73].into_iter().enumerate() {
        w.select_spell(spell);
        let at = w.player_map_position().unwrap().0;
        let tile = (0..8)
            .find_map(|dir| {
                collision::step(at, dir, |t| {
                    SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, t)
                })
            })
            .unwrap();
        w.ability.request = Some((abilities::Aim::Tile(tile), w.ability.selected.unwrap()));
        for sec in [0, 3, 6] {
            let second = n as u64 * 8 + sec;
            let now = Duration::from_secs(second);
            w.update_ability_time(second);
            r.resolve_targeted_action(&mut w, now);
            r.tick_magick(&mut w, second, now);
            w.advance_effects(now);
        }
        assert_eq!(
            r.party_portraits(&w).len(),
            n + 3,
            "{}",
            w.ability_message()
        );
    }

    let party = r.party_portraits(&w);
    assert_eq!(party.len(), 4);
    let mut ids = followers
        .iter()
        .map(|p| inventory::parse_id(&p.id).unwrap())
        .collect::<Vec<_>>();
    ids.extend(
        party
            .iter()
            .filter(|p| !followers.iter().any(|f| f.id == p.id))
            .map(|p| inventory::parse_id(&p.id).unwrap()),
    );
    assert_eq!(w.player_map_position().unwrap().0, OUTSIDE);
    for script in [30008, 30300] {
        ids.push(constructed_follower(&mut w, &mut r, script));
    }
    // Occupy three consecutive tiles of the approach, including a mixed stack.
    // Only the starting arrangement is placed. All crossings below use walk orders.
    for (&id, tile) in ids.iter().zip([
        (62119, 65657),
        (62119, 65659),
        (62119, 65657),
        DOORWAY,
        DOORWAY,
        (62119, 65657),
    ]) {
        let key = w.actor_order(id).unwrap();
        let from = w.cache.target(key).unwrap().tile;
        w.relocate_actor(id, Some(key), from, tile);
    }
    w.cache.activate(&w.cache.active.clone());
    let mut tick = 30;
    for goal in [INSIDE, OUTSIDE] {
        let visited = traverse(&mut w, &mut r, goal, &mut tick);
        assert!(
            visited.contains(&DOORWAY) && visited.contains(&(62119, 65657)),
            "{visited:?} {:?}",
            w.notice
        );
        assert_eq!(visited.last(), Some(&goal));
    }
    // The leader occupies the bottleneck; two followers have opposing orders.
    // The remaining party continues its ordinary formation while both orders execute.
    w.cache.player.as_mut().unwrap().relocate(DOORWAY);
    for (&id, goal) in ids.iter().take(2).zip([OUTSIDE, INSIDE]) {
        w.complete_follower_order(id, false, None, Some(goal))
            .unwrap();
    }
    let mut crossed = [false; 2];
    let mut arrived = [false; 2];
    for k in 0..20 {
        r.tick_combat(&mut w, Duration::from_secs(30 + k));
        for (i, &id) in ids[..2].iter().enumerate() {
            let key = w.actor_order(id).unwrap();
            let tile = w.cache.target(key).unwrap().tile;
            crossed[i] |= tile == DOORWAY;
            arrived[i] |= tile == [OUTSIDE, INSIDE][i];
        }
        if arrived == [true; 2] {
            break;
        }
    }
    assert!(
        crossed == [true; 2] && arrived == [true; 2],
        "{crossed:?} {arrived:?}"
    );
    for (i, goal) in [(62119, 65655), (62118, 65662)].into_iter().enumerate() {
        let mut tick = 100 + i as u64 * 50;
        w.walk_to_tile(goal, false).unwrap();
        let mut settled = None;
        for step in 0..24 {
            tick += 1;
            let now = Duration::from_secs(tick);
            w.advance_player(now, None);
            r.tick_combat(&mut w, now);
            if step >= 20 {
                let tiles: Vec<_> = r
                    .party_portraits(&w)
                    .iter()
                    .map(|member| member.tile)
                    .collect();
                assert_eq!(settled.get_or_insert_with(|| tiles.clone()), &tiles);
            }
        }
        assert_eq!(w.player_map_position().unwrap().0, goal);
        let members = r.party_portraits(&w);
        assert_eq!(members.len(), 6);
        for member in members {
            let distance = member
                .tile
                .0
                .abs_diff(goal.0)
                .max(member.tile.1.abs_diff(goal.1));
            assert!(
                (1..=2).contains(&distance),
                "{} at {:?}, leader {goal:?}, vitals {:?} {:?}, history {}",
                member.id,
                member.tile,
                member.health,
                member.fatigue,
                w.combat_report()["history"]
            );
        }
        assert!(!w.combat_blocks_travel());
    }
}

#[test]
#[ignore = "requires installed data and the isolated virgil block door checkpoint"]
fn telegraph_waiting_follower_passage() {
    let mut s = save::Store::user().unwrap().load(TELEGRAPH).unwrap();
    assert_eq!(s.tile, OUTSIDE);
    let party = s.scripts.followers.clone();
    assert!(party[VIRGIL].waiting && !party[VIRGIL].dead);
    let temp = save::Store::temporary();
    for pass in 0..2 {
        let (mut w, mut r) = tulla::restore(&s);
        assert!(w.debug_door_at(DOORWAY).is_some());
        let mut tick = 0;
        for goal in [INSIDE, OUTSIDE] {
            let visited = traverse(&mut w, &mut r, goal, &mut tick);
            assert!(visited.contains(&DOORWAY), "{visited:?}");
            assert_eq!(visited.last(), Some(&goal));
            r.tick_combat(&mut w, Duration::from_millis(tick * 500));
            assert!(!w.combat_blocks_travel());
        }
        let approach = traverse(&mut w, &mut r, DOORWAY, &mut tick);
        let at = *approach.last().unwrap();
        assert_eq!(at.0.abs_diff(DOORWAY.0).max(at.1.abs_diff(DOORWAY.1)), 1);
        let key = w.active_npc(VIRGIL).unwrap();
        assert_eq!(w.cache.target(key).unwrap().tile, DOORWAY);
        assert_eq!(w.script_state().followers, party);
        if pass == 0 {
            assert_eq!(
                traverse(&mut w, &mut r, OUTSIDE, &mut tick).last(),
                Some(&OUTSIDE)
            );
            save_at(&w, &mut s, &temp, "Telegraph passage");
            s = temp.load("auto").unwrap();
        }
    }
    std::fs::remove_dir_all(temp.directory()).unwrap();
}

#[test]
#[ignore = "requires installed data and the isolated Telegraph checkpoint"]
fn occupied_doorway_in_and_out_of_combat() {
    use crate::content::script::party::Order;
    let s = save::Store::user().unwrap().load(TELEGRAPH).unwrap();
    let (mut w, mut r) = tulla::restore(&s);
    // Introduce a non-party resident on the same tile after the route is issued.
    let other = w
        .cache
        .active_actors
        .iter()
        .find_map(|(&k, &id)| {
            let (resident, at) = w.cache.npc(k)?;
            (resident.blocks_when_active()
                && id.key() != VIRGIL
                && !w.cache.inventory.magick.down(id))
            .then_some((id, k, at))
        })
        .unwrap();
    w.walk_to_tile(INSIDE, false).unwrap();
    w.relocate_actor(other.0, Some(other.1), other.2, DOORWAY);
    w.cache.activate(&w.cache.active.clone());
    for n in 0..10 {
        w.advance_player(Duration::from_secs(n), None);
    }
    assert!(!w.player_moving());
    assert_ne!(w.player_map_position().unwrap().0, INSIDE);
    assert_ne!(w.player_map_position().unwrap().0, DOORWAY);
    assert!(w.walk_to_tile(INSIDE, false).is_err());
    // Return the independent actor to its original position. Membership changes
    // must take effect even if the remaining actor has not moved.
    w.relocate_actor(other.0, w.actor_order(other.0), DOORWAY, other.2);
    w.cache.activate(&w.cache.active.clone());
    w.walk_to_tile(INSIDE, false).unwrap();
    w.toggle_combat();
    assert!(w.walk_to_tile(INSIDE, false).is_err());
    w.toggle_combat();
    w.cache.scripts.order(VIRGIL, Order::Leave, false).unwrap();
    assert!(w.walk_to_tile(INSIDE, false).is_err());
    w.set_combat_mode(inventory::combat::CombatMode {
        turn_based: true,
        fast_turn_based: true,
    });
    r.engage(&mut w, inventory::parse_id(VIRGIL).unwrap(), false, None)
        .unwrap();
    let ap = w.combat_ap().unwrap();
    assert!(w.walk_to_tile(INSIDE, false).is_err());
    assert_eq!(w.combat_ap(), Some(ap));
    let from = w.player_map_position().unwrap().0;
    let next = if from == OUTSIDE {
        (62119, 65659)
    } else {
        OUTSIDE
    };
    w.walk_to_tile(next, false).unwrap();
    w.advance_player(Duration::from_secs(11), None);
    assert_eq!(w.player_map_position().unwrap().0, next);
    assert_eq!(w.combat_ap(), Some(ap - 2));
    assert!(w.end_combat_turn());
    w.walk_to_tile(from, false).unwrap();
    w.advance_player(Duration::from_secs(12), None);
    assert_eq!(w.player_map_position().unwrap().0, next);
}
