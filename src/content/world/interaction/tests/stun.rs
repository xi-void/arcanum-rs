use super::*;
use crate::content::{script::SpellRequest, travel::Clock};
use inventory::casting::Subject;
use serde_json::{Value, json};

const ESQUIRE: &str = "000000000000000018f1673f588eafd10008896500000004";
const BEFORE_THROW: &str = "000000000000000018f18ea050ac53ec0009b52600000009";
const GUARD: &str = "2:0001e9cb7519d4118f1d00e02920220c";
const AIM: Tile = (90249, 84173);
const IMPACT: Tile = (90249, 84172);

fn restore(s: &save::State) -> (InteractiveWorld, InventoryReader) {
    let (mut w, mut r) = tulla::restore(s);
    let catalog = crate::content::maps::Catalog::load(r.resources()).unwrap();
    s.validate_maps(r.resources(), &catalog).unwrap();
    let second = Clock::from_save(s.clock).game_second(Duration::ZERO);
    w.update_ability_time(second);
    r.tick_magick(&mut w, second, Duration::ZERO);
    (w, r)
}

fn bank() -> (
    save::State,
    InteractiveWorld,
    InventoryReader,
    [OriginalId; 2],
) {
    let s = save::Store::user().unwrap().load(ESQUIRE).unwrap();
    let (mut w, mut r) = restore(&s);
    walk(&mut w, &mut r, (90248, 84173), &mut 0);
    let guard = inventory::parse_id(GUARD).unwrap();
    let teller = npc::tests::actors(&w, Event::Dialogue, 1279)[0];
    r.tick_combat(&mut w, Duration::ZERO);
    (s, w, r, [guard, teller])
}

fn round_trip(w: &InteractiveWorld, s: &mut save::State, name: &str) -> save::State {
    let temp = save::Store::temporary();
    s.camera_offset = None;
    save_at(w, s, &temp, name);
    let loaded = temp.load("auto").unwrap();
    std::fs::remove_dir_all(temp.directory()).unwrap();
    loaded
}

fn checkpoint(w: &InteractiveWorld, s: &mut save::State, name: &str) -> save::State {
    let loaded = round_trip(w, s, name);
    if std::env::var_os("ARCANUM_M151_EXPORT").is_some() {
        pit::write_playtest(&loaded, name, None);
    }
    loaded
}

fn stunned(w: &InteractiveWorld, actor: OriginalId) -> bool {
    w.cache.inventory.magick.flags(&Subject::Mobile(actor)).1 & 0x20 != 0
}

fn tile(w: &InteractiveWorld, id: OriginalId) -> Tile {
    w.cache.npc(w.actor_order(id).unwrap()).unwrap().1
}

fn check_pose(w: &InteractiveWorld, id: OriginalId, active: bool) {
    let k = w.actor_order(id).unwrap();
    let frame = &w.cache.ordered[w.cache.raster_index(k).unwrap()].frame;
    assert_eq!(stunned(w, id), active);
    assert_eq!(
        frame.source.virtual_path.ends_with("xbx.art"),
        active,
        "{}",
        frame.source.virtual_path
    );
    assert!(!w.cache.inventory.magick.down(id));
}

fn tick(w: &mut InteractiveWorld, r: &mut InventoryReader, now: Duration) {
    w.advance_effects(now);
    r.tick_magick(w, w.game_second, now);
    r.tick_combat(w, now);
}

fn grenades(w: &InteractiveWorld, r: &mut InventoryReader) -> Vec<String> {
    let inv = w.inspect_inventory(r.resources(), "player").unwrap();
    inv["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["prototype"] == 15172)
        .map(|item| item["id"].as_str().unwrap().to_owned())
        .collect()
}

fn throw(
    w: &mut InteractiveWorld,
    r: &mut InventoryReader,
    aim: abilities::Aim,
    now: Duration,
) -> Value {
    let ids = grenades(w, r);
    assert_eq!(ids.len(), 2);
    r.use_backpack_item(w, &ids[0], false).unwrap();
    w.ability.request = Some((aim, w.ability.selected.unwrap()));
    assert!(r.resolve_targeted_action(w, now));
    let release = w.ability.last.as_ref().unwrap();
    assert_eq!(release["spell"], 179, "{release}");
    assert_eq!(release["radius"], 3);
    assert_eq!(grenades(w, r), ids[1..]);
    assert_eq!(
        w.combat_report()["projectiles"].as_array().unwrap().len(),
        1
    );
    tick(w, r, now + Duration::from_millis(100));
    assert_eq!(grenades(w, r), ids[1..]);
    let report = w.combat_report();
    let event = report["history"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["event"] == "grenade_detonated")
        .unwrap();
    assert_eq!(event["result"]["Ok"][1]["outcome"], "success", "{event}");
    event.clone()
}

fn impact_count(w: &InteractiveWorld, entry: i32) -> usize {
    w.cache
        .effects
        .keys()
        .filter(|(_, id)| *id == entry)
        .count()
}

fn impact_sounds(w: &mut InteractiveWorld) -> usize {
    w.take_sounds()
        .filter(|e| matches!(e, SoundEvent::Effect(8808)))
        .count()
}

#[test]
#[ignore = "requires installed data and a copy of M151 Before throw"]
fn installed_m151_impact_once() {
    let mut s = save::Store::user().unwrap().load(BEFORE_THROW).unwrap();
    let (mut w, mut r) = restore(&s);
    r.tick_combat(&mut w, Duration::ZERO);
    let mut clock = Clock::from_save(s.clock);
    let event = throw(&mut w, &mut r, abilities::Aim::Player, Duration::ZERO);
    assert_eq!(event["tile"], json!(s.tile));
    assert_eq!(impact_count(&w, 1792), 3);
    w.advance_effects(Duration::from_millis(110));
    assert_eq!(impact_sounds(&mut w), 3);
    // The viewer advances animation while the turn clock is held, then
    // steps that clock by one game second per completed combat round.
    for ms in [400, 710, 750, 900, 1100, 1300, 1900, 2100, 2300] {
        if matches!(ms, 1100 | 2100) {
            assert!(w.end_combat_turn());
        }
        clock.step_combat(w.take_elapsed_combat_rounds());
        let second = clock.game_second(Duration::ZERO);
        let elapsed = Duration::from_millis(ms);
        // Isolate FX reconciliation from the companion's normal combat AI rolls.
        let rng = json!(w.save_objects())["skill_random"].clone();
        r.tick_magick(&mut w, second, elapsed);
        w.update_ability_time(second);
        w.advance_effects(elapsed);
        assert_eq!(json!(w.save_objects())["skill_random"], rng);
        r.tick_combat(&mut w, elapsed);
        assert_eq!(impact_sounds(&mut w), 0);
        assert_eq!(
            impact_count(&w, 1792),
            if ms == 400 { 3 } else { 0 },
            "at {ms} ms"
        );
        let report = w.combat_report();
        let history = report["history"].as_array().unwrap();
        assert_eq!(
            history
                .iter()
                .filter(|e| e["event"] == "grenade_detonated")
                .count(),
            1
        );
        assert_eq!(
            history
                .iter()
                .filter(|e| e["event"] == "spell" && e["spell"] == 179)
                .count(),
            1
        );
        let times: Vec<_> = w.cache.inventory.magick.report()["active"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["spell"] == 179)
            .flat_map(|run| run["bindings"].as_array().unwrap())
            .filter_map(|b| b.get("stun_left"))
            .cloned()
            .collect();
        match ms {
            ..1100 => assert_eq!(times, vec![json!(Duration::from_millis(7968)); 2]),
            1100..2100 => assert_eq!(times, vec![json!(Duration::from_millis(3984)); 2]),
            _ => assert!(times.is_empty()),
        }
        if ms == 400 {
            // 300 ms into the 594 ms impact. Resume all three clips silently.
            let saved = round_trip(&w, &mut s, "M151 mid-impact");
            let (mut loaded, mut reader) = restore(&saved);
            assert_eq!(impact_count(&loaded, 1792), 3);
            tick(&mut loaded, &mut reader, Duration::from_millis(293));
            assert_eq!(impact_count(&loaded, 1792), 3);
            tick(&mut loaded, &mut reader, Duration::from_millis(294));
            assert_eq!(impact_count(&loaded, 1792), 0);
            assert_eq!(impact_sounds(&mut loaded), 0);
        }
    }
    assert_eq!(grenades(&w, &mut r).len(), 1);
}

#[test]
#[ignore = "requires installed data and a copy of esquireb4bank"]
fn installed_m151_stun_grenade() {
    let (mut s, mut w, mut r, actors) = bank();
    let before = actors.map(|id| tile(&w, id));
    assert!(
        w.cache
            .active_actors
            .keys()
            .all(|k| (k.1.2, k.1.1) != IMPACT)
    );
    checkpoint(&w, &mut s, "M151 Before throw");
    // The saved Throwing roll scatters onto empty ground between two NPCs.
    let event = throw(&mut w, &mut r, abilities::Aim::Tile(AIM), Duration::ZERO);
    assert_eq!(event["tile"], json!(IMPACT));
    let result = &event["result"]["Ok"][1];
    let fx = result["effects"].as_array().unwrap();
    assert_eq!(fx.len(), 3);
    assert!(fx.iter().all(|v| v["sound"] == 8808
        && v["layers"][1]["source"]["path"] == "art/eye_candy/tech-stungrenade_f.art"));
    assert!(
        fx.iter()
            .any(|v| v["role"] == "summoned" && v["tile"] == json!(IMPACT))
    );
    assert!(
        result["targets"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["health_damage"] == t["health_damage_before"])
    );
    assert_eq!(w.player_flags().1 & 0x20, 0);
    for id in actors {
        check_pose(&w, id, true);
    }
    tick(&mut w, &mut r, Duration::from_secs(1));
    let spells = w.cache.inventory.magick.report();
    let run = spells["active"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["spell"] == 179)
        .unwrap();
    assert!(run["summons"].as_array().unwrap().is_empty());
    assert_eq!(
        run["bindings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|b| b["stun"].is_number())
            .count(),
        2
    );
    assert!(
        w.take_sounds()
            .any(|e| matches!(e, SoundEvent::Effect(8808)))
    );
    let active = checkpoint(&w, &mut s, "M151 Stunned");
    let (mut w, mut r) = restore(&active);
    assert_eq!(impact_count(&w, 1792), 0);
    assert_eq!(grenades(&w, &mut r).len(), 1);
    assert!(
        w.combat_report()["projectiles"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let mut now = Duration::from_secs(30);
    tick(&mut w, &mut r, now);
    assert!(w.combat_ap().is_some_and(|ap| ap > 0));
    for id in actors {
        check_pose(&w, id, true);
    }
    for round in 1..=2 {
        assert!(w.end_combat_turn());
        now += Duration::from_secs(1);
        tick(&mut w, &mut r, now);
        assert_eq!(impact_count(&w, 1792), 0);
        assert_eq!(impact_sounds(&mut w), 0);
        assert_eq!(actors.map(|id| tile(&w, id)), before);
        for id in actors {
            check_pose(&w, id, round == 1);
        }
        assert!(
            w.combat_ap().is_some_and(|ap| ap > 0),
            "{}",
            w.combat_report()
        );
    }
    let recovered = checkpoint(&w, &mut s, "M151 Recovered");
    let (mut w, mut r) = restore(&recovered);
    assert!(
        w.cache.inventory.magick.report()["active"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["spell"] != 179)
    );
    for id in actors {
        check_pose(&w, id, false);
    }
    assert!(w.end_combat_turn());
    for i in 0..10 {
        tick(&mut w, &mut r, Duration::from_millis(200 * i));
        if tile(&w, actors[0]) != before[0] {
            return;
        }
    }
    panic!("guard did not resume movement: {}", w.combat_report());
}

#[test]
#[ignore = "requires installed data and a copy of esquireb4bank"]
fn installed_m151_real_time_interrupt() {
    let (mut s, mut w, mut r, [guard, _]) = bank();
    w.set_turn_based(false);
    r.engage(&mut w, guard, false, None).unwrap();
    let start = Duration::from_millis(400);
    tick(&mut w, &mut r, start);
    let walking = w.combat_report();
    assert!(
        walking["poses"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["actor"] == json!(Subject::Mobile(guard)) && p["action"] == "walk"),
        "{walking}"
    );
    let at = tile(&w, guard);
    throw(&mut w, &mut r, abilities::Aim::Player, start);
    check_pose(&w, guard, true);
    assert!(
        w.cache
            .inventory
            .combat
            .pose(Some(guard), start + Duration::from_millis(100))
            .is_none()
    );
    tick(&mut w, &mut r, Duration::from_millis(3500));
    assert_eq!(tile(&w, guard), at);
    assert_eq!(impact_count(&w, 1792), 0);
    assert_eq!(impact_sounds(&mut w), 3);
    let active = checkpoint(&w, &mut s, "M151 Real time");
    let (mut w, mut r) = restore(&active);
    assert_eq!(impact_count(&w, 1792), 0);
    tick(&mut w, &mut r, Duration::from_millis(4967));
    check_pose(&w, guard, true);
    assert_eq!(tile(&w, guard), at);
    tick(&mut w, &mut r, Duration::from_millis(4968));
    check_pose(&w, guard, false);
    tick(&mut w, &mut r, Duration::from_secs(6));
    assert_eq!(impact_sounds(&mut w), 0);
    assert_ne!(tile(&w, guard), at, "{}", w.combat_report());
}

#[test]
#[ignore = "requires installed data and a copy of esquireb4bank"]
fn installed_m151_shield() {
    let (mut s, mut w, mut r, [guard, teller]) = bank();
    w.cache.scripts.spell_requests.push(SpellRequest::Cast {
        spell: 42,
        target: Some(guard),
        during_damage: false,
        resistible: false,
    });
    r.apply_script_spell_requests(&mut w, Duration::ZERO);
    assert_ne!(w.cache.inventory.magick.actor_spell_flags(guard) & 0x800, 0);
    let event = throw(&mut w, &mut r, abilities::Aim::Player, Duration::ZERO);
    assert!(
        event["result"]["Ok"][1]["targets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["target"] == json!(Subject::Mobile(guard)) && t["outcome"] == "resisted")
    );
    check_pose(&w, guard, false);
    check_pose(&w, teller, true);
    tick(&mut w, &mut r, Duration::from_secs(1));
    assert_eq!(impact_count(&w, 1792), 0);
    assert_eq!(impact_sounds(&mut w), 2);
    checkpoint(&w, &mut s, "M151 Shielded guard");
}

#[test]
#[ignore = "requires installed data and a copy of esquireb4bank"]
fn installed_m151_spell_control() {
    let (mut s, mut w, mut r, [guard, teller]) = bank();
    w.cache.inventory.character.colleges[7] = 2;
    w.cache.inventory.character.base[6] = 18;
    checkpoint(&w, &mut s, "M151 Before spell");
    w.select_spell(36);
    w.target_selected_spell(GUARD).unwrap();
    assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
    let impact = w
        .ability
        .casting
        .unwrap_or_else(|| panic!("{}", w.ability.message))
        .2;
    assert!(!stunned(&w, guard));
    w.advance_effects(impact);
    assert!(r.resolve_targeted_action(&mut w, impact));
    let result = w.ability.last.as_ref().unwrap();
    assert_eq!(result["outcome"], "success", "{result}");
    assert_eq!(result["targets"].as_array().unwrap().len(), 1);
    assert_eq!(result["target_effect"]["sound"], 16025);
    assert_eq!(impact_count(&w, 362), 1);
    check_pose(&w, guard, true);
    check_pose(&w, teller, false);
    checkpoint(&w, &mut s, "M151 Stun spell");
    for turn in 1..=2 {
        assert!(w.end_combat_turn());
        tick(&mut w, &mut r, impact + Duration::from_secs(turn));
        check_pose(&w, guard, turn == 1);
    }
    assert_eq!(impact_count(&w, 362), 0);
    assert_eq!(
        w.take_sounds()
            .filter(|e| matches!(e, SoundEvent::Effect(16025)))
            .count(),
        1
    );
}
