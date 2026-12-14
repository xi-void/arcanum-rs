use super::*;
use crate::content::travel::Clock;

const BEFORE: &str = "000000000000000018f0e04e0448d1540006828500000001";
const DOWN: &str = "000000000000000018f0e0493b4ae3c00006828500000000";

fn restore(s: &save::State) -> (InteractiveWorld, InventoryReader) {
    let (mut w, mut r) = super::tulla::restore(s);
    w.update_ability_time(Clock::from_save(s.clock).game_second(Duration::ZERO));
    tick(&mut w, &mut r, Duration::ZERO);
    (w, r)
}

fn tick(w: &mut InteractiveWorld, r: &mut InventoryReader, now: Duration) {
    w.advance_effects(now);
    r.tick_combat(w, now);
}

fn pose(w: &InteractiveWorld) -> serde_json::Value {
    w.combat_report()["poses"]
        .as_array()
        .unwrap()
        .iter()
        .find(|pose| pose["actor"] == "player")
        .cloned()
        .unwrap_or_default()
}

fn reload(w: &InteractiveWorld, s: &mut save::State) -> (InteractiveWorld, InventoryReader) {
    let store = save::Store::temporary();
    let mut clock = Clock::from_save(s.clock);
    clock.advance_seconds(
        w.game_second
            .saturating_sub(clock.game_second(Duration::ZERO)),
    );
    s.clock = clock.for_save(Duration::ZERO);
    save_at(w, s, &store, "Fatigue checkpoint");
    *s = store.load("auto").unwrap();
    std::fs::remove_dir_all(store.directory()).unwrap();
    let restored = restore(s);
    assert_eq!(restored.0.fatigue(), w.fatigue());
    assert_eq!(restored.0.player_map_position(), w.player_map_position());
    assert_eq!(restored.0.player_facing(), w.player_facing());
    restored
}

fn walk(w: &mut InteractiveWorld, now: Duration) {
    let at = w.player_map_position().unwrap().0;
    w.walk_to_tile((at.0, at.1 + 1), false).unwrap();
    w.advance_player(now, None);
    let player = w.cache.player.as_ref().unwrap();
    let sample = player.sample(now);
    assert!(sample.gait_frame.is_some());
    let (_, draw) = w
        .cache
        .player_draw(Viewport::new(sample.anchor, (800, 600)), now)
        .unwrap();
    assert!(Arc::ptr_eq(draw.asset, sample.asset));
    w.advance_player(now + Duration::from_secs(2), None);
    assert_ne!(w.player_map_position().unwrap().0, at);
}

#[test]
#[ignore = "requires installed data and the two isolated M143 playtest slots"]
fn installed_m143_fireflash_and_natural_recovery() {
    let mut s = save::Store::user().unwrap().load(BEFORE).unwrap();
    let (mut w, mut r) = restore(&s);
    let at = s.tile;
    let destination = (at.0, at.1 + 1);
    assert!(pose(&w).is_null());
    assert!(w.fatigue().0 > 0);
    w.walk_to_tile(destination, false).unwrap();
    w.advance_player(Duration::ZERO, None);
    assert!(w.cache.player.as_ref().unwrap().in_stride());
    let spell = w
        .progression_rules()
        .spells
        .iter()
        .position(|s| s.name == "Fireflash")
        .unwrap();
    let before = w.fatigue().0;
    let hp = w.character_statistics().current_health;
    w.select_spell(spell);
    // Aim at the nearby defeated actor so the radius has an eligible recipient
    // without starting another encounter.
    let target = w
        .cache
        .active_actors
        .iter()
        .filter(|(_, id)| w.cache.inventory.magick.down(**id))
        .map(|(key, _)| (key.1.2, key.1.1))
        .min_by_key(|t| at.0.abs_diff(t.0) + at.1.abs_diff(t.1))
        .expect("Void corpse");
    w.ability.request = Some((abilities::Aim::Tile(target), w.ability.selected.unwrap()));
    assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
    let impact = w
        .ability
        .casting
        .unwrap_or_else(|| panic!("{}", w.ability.message))
        .2;
    w.advance_effects(impact);
    assert!(r.resolve_targeted_action(&mut w, impact));
    assert_eq!(
        w.fatigue().0,
        before
            - w.ability.last.as_ref().unwrap()["fatigue_cost"]
                .as_i64()
                .unwrap()
    );
    assert!(w.fatigue().0 <= 0);
    eprintln!(
        "Fireflash at {target:?}: {before} to {} fatigue",
        w.fatigue().0
    );
    assert!(
        w.combat_report()["participants"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(w.character_statistics().current_health, hp);
    assert!(!w.player_moving());
    assert_eq!(w.player_map_position().unwrap().0, at);
    assert_eq!(pose(&w)["action"], "fall");
    assert_eq!(pose(&w)["frame"], 0);
    assert!(pose(&w)["path"].as_str().unwrap().ends_with("h.art"));
    let later = impact + Duration::from_secs(3);
    tick(&mut w, &mut r, later);
    let prone = pose(&w);
    assert_eq!(prone["action"], "prone");
    assert_eq!(prone["frame"].as_u64().unwrap() + 1, prone["frames"]);
    assert!(w.walk_to_tile(destination, false).is_err());
    w.advance_player(later, None);
    tick(&mut w, &mut r, later + Duration::from_secs(1));
    assert_eq!(pose(&w), prone);
    assert_eq!(w.player_map_position().unwrap().0, at);
    let (mut w, mut r) = reload(&w, &mut s);
    assert_eq!(pose(&w), prone);
    assert!(w.walk_to_tile(destination, false).is_err());
    for _ in 0..16 {
        if w.fatigue().0 > 0 {
            break;
        }
        w.update_ability_time(w.cache.inventory.character.recover_at.unwrap());
    }
    assert!(w.fatigue().0 > 0);
    tick(&mut w, &mut r, Duration::from_secs(1));
    assert_eq!(pose(&w)["action"], "get_up");
    assert!(pose(&w)["path"].as_str().unwrap().ends_with("i.art"));
    tick(&mut w, &mut r, Duration::from_secs(4));
    assert!(pose(&w).is_null());
    walk(&mut w, Duration::from_secs(4));
    let (mut w, _) = reload(&w, &mut s);
    assert!(pose(&w).is_null());
    walk(&mut w, Duration::ZERO);
}

#[test]
#[ignore = "requires installed data and the isolated unconscious M143 slot"]
fn installed_m143_restore_fatigue_from_backpack() {
    let mut s = save::Store::user().unwrap().load(DOWN).unwrap();
    let (mut w, mut r) = restore(&s);
    let before = w.fatigue().0;
    assert!(before <= 0, "saved fatigue {before}");
    assert_eq!(pose(&w)["action"], "prone");
    let contents = r.contents(&w, None).unwrap();
    let find = |prototype| {
        &contents
            .entries
            .iter()
            .find(|i| i.prototype == prototype)
            .unwrap()
            .id
    };
    let potion = find(10155);
    let unrelated = find(10158);
    assert!(r.use_backpack_item(&mut w, unrelated, true).is_err());
    assert_eq!(w.fatigue().0, before);
    r.use_backpack_item(&mut w, potion, false).unwrap();
    let after = w.fatigue().0;
    assert!(after > 0);
    eprintln!("Light Fatigue Restore: {before} to {after} fatigue");
    assert_eq!(pose(&w)["action"], "get_up");
    assert!(r.use_backpack_item(&mut w, potion, true).is_err());
    let fps = w
        .cache
        .inventory
        .combat
        .pose(None, Duration::ZERO)
        .unwrap()
        .decoded
        .frames_per_second;
    tick(&mut w, &mut r, Duration::from_millis(1000 / fps as u64));
    let rising = pose(&w);
    assert_eq!(rising["frame"], 1);
    let (mut w, mut r) = reload(&w, &mut s);
    assert_eq!(pose(&w), rising);
    assert!(r.use_backpack_item(&mut w, potion, true).is_err());
    assert_eq!(w.fatigue().0, after);
    assert!(
        r.contents(&w, None)
            .unwrap()
            .entries
            .iter()
            .any(|i| &i.id == unrelated)
    );
    tick(&mut w, &mut r, Duration::from_secs(3));
    walk(&mut w, Duration::from_secs(3));
}
