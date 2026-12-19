use super::*;
use crate::content::{script::SpellRequest, travel::Clock};

const BEFORE: &str = "000000000000000018f17a71de1c60ba00093cfc00000000";
const COMBAT: &str = "000000000000000018f17a8b48bb0afe00093cfc00000002";
const AFTER: &str = "000000000000000018f17a96706556a200093dc400000000";
const LATER: &str = "000000000000000018f17a9ba573710f00093dc400000001";
const TRAP: Tile = (104, 108);
const PASSAGE: Tile = (95, 111);
const END: u64 = 1_610_066;

fn restore(s: &save::State) -> (InteractiveWorld, InventoryReader) {
    let (mut w, r) = super::tulla::restore(s);
    w.update_ability_time(Clock::from_save(s.clock).game_second(Duration::ZERO));
    (w, r)
}

fn object(w: &InteractiveWorld, tile: Tile) -> WorldOrder {
    w.cache
        .ordered
        .iter()
        .find_map(|r| {
            let t = w.cache.target(r.key)?;
            (t.tile == tile && matches!(t.action, Action::Container(_) | Action::Travel(_)))
                .then_some(r.key)
        })
        .unwrap()
}

fn blocked(w: &mut InteractiveWorld, key: WorldOrder) {
    let at = w.player_map_position().unwrap().0;
    let ap = w.combat_ap();
    assert!(
        w.walk_to_tile((at.0 + 1, at.1), false)
            .unwrap_err()
            .contains("Entangle")
    );
    crate::content::player::path::take_search_peak();
    w.approach_interaction(key, true);
    assert_eq!(crate::content::player::path::take_search_peak(), 0);
    assert_eq!(w.cache.player.as_ref().unwrap().route_destination(), None);
    w.advance_player(Duration::ZERO, None);
    w.advance_player(Duration::from_secs(1), None);
    assert_eq!(w.player_map_position().unwrap().0, at);
    assert_eq!(w.combat_ap(), ap);
    assert!(!w.player_moving());
    assert!(w.pending_use.is_none() && w.scenery_use.is_none() && w.transition.is_none());
}

fn tick(w: &mut InteractiveWorld, r: &mut InventoryReader, second: u64) {
    w.update_ability_time(second);
    r.tick_magick(w, second, Duration::ZERO);
}

fn checkpoint(w: &InteractiveWorld, s: &mut save::State, name: &str) -> save::State {
    let temp = save::Store::temporary();
    s.camera_offset = None;
    save_at(w, s, &temp, name);
    let loaded = temp.load("auto").unwrap();
    std::fs::remove_dir_all(temp.directory()).unwrap();
    if std::env::var_os("ARCANUM_M150_EXPORT").is_some() {
        pit::write_playtest(&loaded, name, None);
    }
    loaded
}

#[test]
#[ignore = "requires installed data and the M150 post-combat slots"]
fn installed_m150_post_combat() {
    let store = save::Store::user().unwrap();
    for slot in [AFTER, LATER] {
        let s = store.load(slot).unwrap();
        let (mut w, mut r) = restore(&s);
        assert!(!w.cache.inventory.combat.active());
        let key = object(&w, (96, 115));
        let passage = object(&w, PASSAGE);
        blocked(&mut w, key);
        if slot == AFTER {
            blocked(&mut w, passage);
        } else {
            use_scenery(&mut w, &mut r, passage);
            assert_eq!(w.player_map_position().unwrap().0, s.tile);
            assert_eq!(w.take_transition().unwrap().0.map, Some(5004));
        }
        tick(&mut w, &mut r, END - 1);
        blocked(&mut w, key);
        tick(&mut w, &mut r, END);
        assert!(!w.player_moving());
        if slot == AFTER {
            w.approach_interaction(passage, false);
            assert_eq!(w.pending_use, Some(passage));
            assert_eq!(
                w.cache.player.as_ref().unwrap().route_destination(),
                Some((96, 111))
            );
            w.cancel_player_route();
        }
        w.walk_to_tile((97, 114), true).unwrap();
        w.cancel_player_route();
        assert!(!w.player_moving());
        use_scenery(&mut w, &mut r, key);
        assert_ne!(w.player_map_position().unwrap().0, s.tile);
        assert!(w.take_container_request().is_some(), "{:?}", w.notice);
    }
}

#[test]
#[ignore = "requires installed data and the M150 trap and combat slots"]
fn installed_m150_trap_and_combat() {
    let store = save::Store::user().unwrap();
    let s = store.load(BEFORE).unwrap();
    let (mut w, mut r) = restore(&s);
    let trap = w.cache.floor_trap(TRAP).unwrap().report(&w.cache.scripts);
    assert_eq!(trap["script"], 30000);
    assert_eq!(trap["counters"][3], 51);
    walk(&mut w, &mut r, TRAP, &mut 0);
    assert!(w.cache.floor_trap(TRAP).is_none());
    let key = object(&w, PASSAGE);
    blocked(&mut w, key);
    let mut s = store.load(COMBAT).unwrap();
    let (mut w, mut r) = restore(&s);
    assert!(w.cache.inventory.combat.active());
    let key = object(&w, (96, 115));
    blocked(&mut w, key);
    // The slot opens on an enemy turn. Let the original encounter reach the PC.
    let mut now = Duration::ZERO;
    for _ in 0..60 {
        if w.combat_ap().is_some_and(|ap| ap > 0) {
            break;
        }
        now += Duration::from_millis(500);
        w.advance_effects(now);
        r.tick_combat(&mut w, now);
    }
    let ap = w.combat_ap().unwrap();
    assert!(ap > 0);
    assert!(w.request_attack(key, true));
    r.tick_combat(&mut w, now);
    assert_eq!(w.combat_report()["message"], "Entangle prevents movement");
    assert!(!w.player_moving());
    assert_eq!(w.combat_ap(), Some(ap));
    let foe = w
        .cache
        .active_actors
        .keys()
        .copied()
        .filter(|&k| w.can_attack(k))
        .min_by_key(|k| k.1.2.abs_diff(TRAP.0).max(k.1.1.abs_diff(TRAP.1)))
        .unwrap();
    assert!(w.combat_click(foe));
    r.tick_combat(&mut w, now);
    assert_eq!(
        w.combat_report()["history"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["reason"],
        "Entangle prevents movement"
    );
    assert_eq!(w.combat_ap(), Some(ap));
    assert_eq!(w.player_map_position().unwrap().0, TRAP);
    assert!(!w.player_moving());
    // Even the closest opponent is outside melee range on the first PC turn.
    // Set up the in-range control with the same opponent and equipment.
    let tile = w.cache.target(foe).unwrap().tile;
    let cell = |t| SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, t);
    let adjacent = (0..8)
        .filter_map(|dir| neighbor(tile, dir))
        .find(|&at| {
            collision::can_stand(cell(at)) && collision::can_reach_container(at, tile, cell)
        })
        .unwrap();
    w.cache.player.as_mut().unwrap().relocate(adjacent);
    checkpoint(&w, &mut s, "M150 Melee");
    assert!(w.combat_click(foe));
    r.tick_combat(&mut w, now);
    assert!(
        w.combat_ap().unwrap() < ap,
        "{}",
        w.combat_report()["message"]
    );
    assert_eq!(w.player_map_position().unwrap().0, adjacent);
    assert!(!w.player_moving());
}

pub(super) fn cast_on(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    spell: usize,
    target: Option<OriginalId>,
) {
    w.cache.scripts.spell_requests.push(SpellRequest::Cast {
        spell,
        target,
        during_damage: false,
        resistible: false,
    });
    r.apply_script_spell_requests(w, Duration::ZERO);
}

fn resolve_cast(w: &mut InteractiveWorld, r: &mut InventoryReader, spell: usize) {
    assert!(r.resolve_targeted_action(w, Duration::ZERO));
    let impact = w
        .ability
        .casting
        .unwrap_or_else(|| panic!("{}", w.ability.message))
        .2;
    w.advance_effects(impact);
    w.advance_player(impact, None);
    assert!(r.resolve_targeted_action(w, impact));
    assert!(
        w.maintained_spells().any(|id| id == spell),
        "{}",
        w.ability.message
    );
}

#[test]
#[ignore = "requires installed data and the M150 pre-trap slot"]
fn installed_m150_entangle_spell() {
    let mut s = save::Store::user().unwrap().load(BEFORE).unwrap();
    let (mut w, mut r) = restore(&s);
    // Entangle excludes self. Use Reflection Shield on Virgil, then cast
    // the learned spell through its normal targeting and action frame.
    let virgil = inventory::parse_id("2:a09dcd637a15d4118f1d00e02920220c").unwrap();
    cast_on(&mut w, &mut r, 44, Some(virgil));
    assert_ne!(
        w.cache.inventory.magick.actor_spell_flags(virgil) & 0x2000,
        0
    );
    w.cache.inventory.character.colleges[10] = 2;
    w.select_spell(51);
    w.target_selected_spell(&virgil.key()).unwrap();
    resolve_cast(&mut w, &mut r, 51);
    let key = object(&w, PASSAGE);
    blocked(&mut w, key);
    let loaded = checkpoint(&w, &mut s, "M150 Reflected Entangle");
    let (mut w, mut r) = restore(&loaded);
    blocked(&mut w, key);
    // Shield of Protection can be cast in place during the binding.
    w.select_spell(30);
    w.ability.request = Some((abilities::Aim::Player, w.ability.selected.unwrap()));
    resolve_cast(&mut w, &mut r, 30);
    blocked(&mut w, key);
    let expiry = w.game_second + 160;
    tick(&mut w, &mut r, expiry);
    w.approach_interaction(key, true);
    assert_eq!(w.pending_use, Some(key));
    assert!(w.cache.player.as_ref().unwrap().moving());
}

#[test]
#[ignore = "requires installed data and the M150 post-combat slot"]
fn installed_m150_stationary_chest_reload() {
    let mut s = save::Store::user().unwrap().load(AFTER).unwrap();
    let (mut w, _) = restore(&s);
    w.cache.player.as_mut().unwrap().relocate((97, 115));
    let saved = checkpoint(&w, &mut s, "M150 Chest");
    let (mut w, mut r) = restore(&saved);
    let passage = object(&w, PASSAGE);
    blocked(&mut w, passage);
    let key = object(&w, (96, 115));
    w.approach_interaction(key, false);
    assert_eq!(w.pending_use, Some(key));
    assert!(!w.cache.player.as_ref().unwrap().moving());
    w.advance_player(Duration::ZERO, None);
    assert!(r.read_scenery(&mut w));
    assert!(w.take_container_request().is_some());
    assert_eq!(w.player_map_position().unwrap().0, saved.tile);
    tick(&mut w, &mut r, END);
    w.walk_to_tile((97, 114), false).unwrap();
}

#[test]
#[ignore = "requires installed data and the M150 pre-trap slot"]
fn installed_m150_interrupted_door_and_stationary_use() {
    let mut s = save::Store::user().unwrap().load(BEFORE).unwrap();
    s.map = "bates mansion lev 1".into();
    s.tile = (103, 99);
    let (mut w, mut r) = restore(&s);
    let door = doors::key_at(&w, (103, 98));
    w.approach_interaction(door, false);
    assert_eq!(w.pending_use, Some(door));
    w.advance_player(Duration::ZERO, None);
    assert!(w.cache.player.as_ref().unwrap().in_stride());
    cast_on(&mut w, &mut r, 51, None);
    assert!(!w.player_moving());
    w.advance_player(Duration::from_secs(1), None);
    assert_eq!(w.player_map_position().unwrap().0, s.tile);
    blocked(&mut w, door);
    checkpoint(&w, &mut s, "M150 Door");
    let expiry = w.game_second + 160;
    tick(&mut w, &mut r, expiry);
    assert!(!w.player_moving());
    w.walk_to_tile((103, 97), false).unwrap();
    w.advance_player(Duration::from_secs(2), None);
    w.advance_player(Duration::from_secs(3), None);
    assert!(w.player_moving() && w.route_goal.is_some() && w.pending_use.is_none());
    cast_on(&mut w, &mut r, 51, None);
    assert!(!w.player_moving() && w.route_goal.is_none());
    let at = w.player_map_position().unwrap().0;
    assert_eq!(at, (103, 98));
    w.approach_interaction(door, false);
    assert_eq!(w.pending_use, Some(door));
    w.advance_player(Duration::from_secs(5), None);
    assert!(!w.cache.door_states.is_open(doors::leaf(&w, door)));
    assert_eq!(w.player_map_position().unwrap().0, at);
}
