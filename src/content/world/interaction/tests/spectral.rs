use super::*;
use crate::content::travel::Clock;
use serde_json::json;

const CHAMPION: &str = "000000000000000018f0e0557248c3780006828500000002";
const BERSERKER: &str = "000000000000000018f0e0714bf4873f0006828500000003";
const BLUDGEONER: &str = "000000000000000018f0e08351c66f5f0006828500000004";
const GATE: &str = "000000000000000018f01d420194255c00039f1600000001";
const VICTIM: &str = "2:5ee7c8b04b155d4ba83fb8ab9673bb13";

#[test]
#[ignore = "requires installed UAP phantom animations"]
fn installed_m154_phantom_frames() {
    let mut vfs = Vfs::from_game(
        std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
        crate::vfs::Policy::Ce,
    )
    .unwrap();
    for (path, count, fps) in [
        ("art/monster/pha/phauwxah.art", 14, 12),
        ("art/monster/pha/phauwxas.art", 29, 24),
        ("art/monster/dkn/dknuwxas.art", 14, 11),
        ("art/monster/dkn/dknuwxah.art", 14, 11),
    ] {
        let art = crate::content::art::read_art(&mut vfs, path).unwrap();
        for dir in 0..8 {
            for index in 0..count {
                let f = art.decode_direction(index, dir, 0).unwrap().decoded;
                assert_eq!(
                    (f.frame_count, f.frames_per_second, f.action_frame),
                    (count, fps, count as i32 - 1)
                );
                let visible = f.frame.pixels.iter().filter(|p| p[3] != 0).count();
                assert!(visible > 0);
                if index == count - 1 {
                    for palette in 0..4 {
                        let f = art.decode_direction(index, dir, palette).unwrap().decoded;
                        let nonkey = f
                            .frame
                            .pixels
                            .iter()
                            .filter(|p| p[3] != 0 && p[..3] != f.palette_key)
                            .count();
                        assert_eq!(nonkey, visible);
                        assert!(f.frame.pixels.iter().any(|p| p[3] != 0 && p[..3] != [0; 3]));
                    }
                }
            }
        }
    }
}

fn restore(s: &save::State) -> (InteractiveWorld, InventoryReader) {
    let (mut w, mut r) = tulla::restore(s);
    let catalog = crate::content::maps::Catalog::load(r.resources()).unwrap();
    s.validate_maps(r.resources(), &catalog).unwrap();
    w.set_difficulty(crate::content::Difficulty::Easy);
    w.update_ability_time(Clock::from_save(s.clock).game_second(Duration::ZERO));
    tick(&mut w, &mut r, Duration::ZERO);
    (w, r)
}

fn tick(w: &mut InteractiveWorld, r: &mut InventoryReader, now: Duration) {
    w.advance_effects(now);
    r.tick_magick(w, w.game_second, now);
    r.tick_combat(w, now);
}

fn check_actor(w: &InteractiveWorld, id: OriginalId, proto: u32) -> Tile {
    let (a, tile) = w.cache.npc(w.actor_order(id).unwrap()).unwrap();
    assert_eq!(a.prototype_id, proto);
    let instance = a.instance();
    let fields = mobile::population::Effective::new(&instance, a.prototype.as_deref()).appearance;
    assert_eq!(
        crate::sector::objects::script_attachment(instance.field(31).unwrap(), 22).0,
        2973
    );
    assert_eq!(fields.flags, Some(0x4030));
    assert_eq!(fields.critter_flags, Some(0x0c00a004));
    assert_eq!(fields.critter_flags2, Some(0));
    assert_eq!(fields.dying.unwrap().0, 0);
    assert_eq!(fields.sound_effect, Some(340));
    assert!(a.inventory.is_empty());
    tile
}

fn sounds(w: &mut InteractiveWorld) -> Vec<i32> {
    w.take_sounds()
        .filter_map(|s| match s {
            SoundEvent::Effect(id @ (341 | 342)) => Some(id),
            _ => None,
        })
        .collect()
}

fn checkpoint(w: &InteractiveWorld, s: &mut save::State, name: &str) -> save::State {
    let store = save::Store::temporary();
    s.camera_offset = None;
    save_at(w, s, &store, name);
    let loaded = store.load("auto").unwrap();
    std::fs::remove_dir_all(store.directory()).unwrap();
    loaded
}

fn cast(w: &mut InteractiveWorld, r: &mut InventoryReader, aim: Tile, now: Duration) -> Duration {
    r.activate_hotkey(w, 1, false).unwrap();
    assert_eq!(w.selected_spell(), Some(22));
    w.ability.request = Some((abilities::Aim::Tile(aim), w.ability.selected.unwrap()));
    assert!(r.resolve_targeted_action(w, now));
    let impact = w
        .ability
        .casting
        .unwrap_or_else(|| panic!("{}", w.ability.message))
        .2;
    assert!(sounds(w).is_empty());
    w.advance_effects(impact);
    assert!(r.resolve_targeted_action(w, impact));
    tick(w, r, impact);
    impact
}

fn check_pose(w: &InteractiveWorld, id: OriginalId, frame: u32) {
    let report = w.combat_report();
    let pose = report["poses"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["actor"]["mobile"] == json!(id))
        .unwrap();
    assert_eq!(pose["action"], "fall");
    assert_eq!(pose["frame"], frame);
    assert_eq!(pose["path"], "art/monster/pha/phauwxas.art");
    let clip = w
        .cache
        .inventory
        .combat
        .pose(Some(id), w.cache.effect_time)
        .unwrap();
    let f = &clip.decoded;
    assert_eq!(
        (f.frame_count, f.frames_per_second, f.action_frame),
        (29, 24, 28)
    );
    assert!(f.frame.pixels.iter().any(|p| p[3] != 0));
}

fn removed(w: &mut InteractiveWorld, id: OriginalId, tile: Tile) {
    let actor = id.key();
    assert!(w.cache.inventory.magick.decayed(&actor));
    assert!(w.actor_order(id).is_none());
    assert!(
        w.cache
            .inventory
            .combat
            .pose(Some(id), w.cache.effect_time)
            .is_none()
    );
    assert_ne!(w.hovered_npc().as_deref(), Some(actor.as_str()));
    assert!(w.corpse_tile(id).is_none());
    assert!(!w.cache.inventory.combat.contains_actor(id));
    assert!(collision::can_stand(SectorCache::player_cell(
        &w.cache.entries,
        &w.cache.door_states,
        tile
    )));
    assert!(w.order_actor_attack(&actor, true).is_err());
    assert!(w.check_actor_inventory(id).is_err());
    assert!(sounds(w).is_empty());
}

fn fireflash(slot: &str, name: &str, proto: u32, actor: &str, aim: Tile, deaths: usize) {
    let mut s = save::Store::user().unwrap().load(slot).unwrap();
    let (mut w, mut r) = restore(&s);
    if slot == GATE {
        let mut clock = Clock::from_save(s.clock);
        (w, r) = pit::arrive(
            &mut w,
            &mut s,
            &mut clock,
            Destination {
                map: Some(5072),
                tile: (aim.0 + 3, aim.1),
            },
        );
        w.set_difficulty(crate::content::Difficulty::Easy);
        w.update_ability_time(clock.game_second(Duration::ZERO));
        tick(&mut w, &mut r, Duration::ZERO);
    }
    let id = inventory::parse_id(actor).unwrap();
    let tile = check_actor(&w, id, proto);
    assert_eq!(w.corpse_tile(id), None);
    let first = cast(&mut w, &mut r, aim, Duration::from_secs(1));
    tick(&mut w, &mut r, first + Duration::from_secs(2));
    assert!(sounds(&mut w).is_empty());
    assert!(!w.cache.inventory.magick.down(id));
    let before = checkpoint(&w, &mut s, name);
    (w, r) = restore(&before);
    let xp = w.character_statistics().base[18];
    let impact = cast(&mut w, &mut r, aim, Duration::from_secs(1));
    assert_eq!(sounds(&mut w), vec![342; deaths]);
    check_pose(&w, id, 0);
    let earned = w.character_statistics().base[18];
    assert!(earned > xp);
    assert_eq!(w.combat_report()["experience_pools"][actor], json!([0, 0]));
    assert_eq!(
        w.check_actor_inventory(id).unwrap_err(),
        "The creature is still falling"
    );
    let period = Duration::from_millis(1000 / 24);
    let end = impact + period * 29;
    assert!(
        !w.cache
            .inventory
            .flat_corpse(id, end - Duration::from_millis(1))
    );
    assert!(w.cache.inventory.flat_corpse(id, end));
    tick(&mut w, &mut r, impact + period * 10);
    check_pose(&w, id, 10);
    let mid = checkpoint(&w, &mut s, name);
    (w, r) = restore(&mid);
    check_pose(&w, id, 10);
    tick(&mut w, &mut r, period * 18);
    check_pose(&w, id, 28);
    let key = w.actor_order(id).unwrap();
    w.cache.hover = Some(key);
    assert!(sounds(&mut w).is_empty());
    tick(&mut w, &mut r, Duration::from_secs(4));
    removed(&mut w, id, tile);
    assert!(w.cache.target(key).is_none());
    let after = checkpoint(&w, &mut s, name);
    (w, r) = restore(&after);
    removed(&mut w, id, tile);
    let active = w.cache.active.clone();
    w.cache.activate(&[]);
    assert!(w.actor_order(id).is_none());
    w.cache.activate(&active);
    tick(&mut w, &mut r, Duration::from_secs(1));
    removed(&mut w, id, tile);
    assert!(r.contents(&w, Some(actor)).is_err());
    assert_eq!(w.character_statistics().base[18], earned);
    assert!(sounds(&mut w).is_empty());
    if std::env::var_os("ARCANUM_M154_EXPORT").is_some() {
        pit::write_playtest(&before, &format!("M154 - {name} before Fireflash"), None);
        pit::write_playtest(&after, &format!("M154 - {name} after Fireflash"), None);
    }
    if slot == BLUDGEONER {
        // The second hostile survived. A third cast covers the same area.
        let last = cast(&mut w, &mut r, aim, Duration::from_secs(2));
        tick(&mut w, &mut r, last + Duration::from_secs(4));
        assert_eq!(sounds(&mut w), [342]);
        assert!(!w.cache.inventory.combat.active());
        w.update_ability_time(w.game_second + 86400);
        assert!(!w.due_bodies().contains(&(id, tile)));
        tick(&mut w, &mut r, last + Duration::from_secs(5));
        assert!(w.cache.inventory.magick.decayed(actor));
        assert!(w.actor_order(id).is_none());
        assert!(sounds(&mut w).is_empty());
    }
}

#[test]
#[ignore = "requires installed data and the M141 pre-cast slot"]
fn installed_m154_bludgeoner() {
    fireflash(BLUDGEONER, "Bludgeoner", 28431, VICTIM, (401, 111), 1);
}

#[test]
#[ignore = "requires installed data and the M135 gate slot"]
fn installed_m154_dark_champion() {
    fireflash(
        GATE,
        "Dark Champion",
        28427,
        "2:f6864ffbfac9ae43a94e0658d721f047",
        (544, 90),
        1,
    );
}

#[test]
#[ignore = "requires installed data and the M135 gate slot"]
fn installed_m154_berserker() {
    fireflash(
        GATE,
        "Berserker",
        28426,
        "2:03b8626bc4b1ea4bbeb3b1e5d0b29791",
        (392, 125),
        2,
    );
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Method {
    Harm,
    Melee,
    Ranged,
    Disintegrate,
}

fn bludgeoner_death(method: Method) {
    let mut s = save::Store::user().unwrap().load(BLUDGEONER).unwrap();
    let id = inventory::parse_id(VICTIM).unwrap();
    // Wound the live actor in the copy so a low-damage hit can finish it.
    if method != Method::Disintegrate {
        let mut objects = serde_json::to_value(&s.objects).unwrap();
        objects["magick"]["actors"][VICTIM]["health"] = json!(111);
        s.objects = serde_json::from_value(objects).unwrap();
    }
    let (mut w, mut r) = restore(&s);
    let tile = check_actor(&w, id, 28431);
    if method == Method::Melee {
        w.cache.player.as_mut().unwrap().relocate((401, 111));
    }
    if method == Method::Ranged {
        use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};
        // Make space in the packed M141 backpack for the bow and displaced
        // staff. The existing arrows go back in after the swap.
        let pack = r.contents(&w, None).unwrap();
        let arrows = pack.entries.iter().find(|i| i.prototype == 7058).unwrap();
        for item in &pack.entries {
            if item.slot % 10 < 2 && item.slot < 40 {
                r.drop_item(&mut w, &item.id).unwrap();
            }
        }
        let bow = w
            .player_command(
                r.resources(),
                PlayerCommand::AddItem(SerializedPrototypeId(6117), 1),
            )
            .unwrap();
        r.change_equipment(
            &mut w,
            crate::content::character::EquipmentSlot::Weapon,
            bow["items"][0].as_str(),
            None,
        )
        .unwrap();
        r.pickup(&mut w, &arrows.id).unwrap();
    }
    if matches!(method, Method::Melee | Method::Ranged) {
        w.set_fate(crate::content::fate::Fate::CriticalHit, true)
            .unwrap();
    }
    let before = checkpoint(&w, &mut s, "Before death");
    (w, r) = restore(&before);
    let key = w.actor_order(id).unwrap();
    let (actor, _) = w.cache.npc(key).unwrap();
    let hp = w
        .cache
        .inventory
        .npc_vitals(
            id,
            &actor.prototype.as_ref().unwrap().defaults,
            &actor.instance(),
        )
        .1
        .current_health;
    assert_eq!(
        hp,
        if method == Method::Disintegrate {
            84
        } else {
            1
        }
    );
    let xp = w.character_statistics().base[18];
    let now = Duration::from_secs(1);
    let impact = if matches!(method, Method::Melee | Method::Ranged) {
        w.order_actor_attack(VICTIM, false).unwrap();
        w.advance_player(now, None);
        tick(&mut w, &mut r, now);
        let hit = if method == Method::Ranged {
            assert_eq!(
                w.combat_report()["projectiles"].as_array().unwrap().len(),
                1
            );
            assert!(sounds(&mut w).is_empty());
            let arrival = now + Duration::from_millis(200);
            tick(&mut w, &mut r, arrival);
            arrival
        } else {
            now
        };
        let history = w.combat_report()["history"].take();
        let attack = history
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["event"] == "attack")
            .unwrap_or_else(|| panic!("{history}"));
        assert_eq!(attack["target"]["mobile"], json!(id));
        assert_eq!(attack["ammo"] != 0, method == Method::Ranged);
        assert!(
            (1..=20).contains(&attack["health_damage"].as_i64().unwrap()),
            "{attack}"
        );
        hit
    } else {
        let slot = if method == Method::Harm { 0 } else { 2 };
        r.activate_hotkey(&mut w, slot, false).unwrap();
        assert_eq!(
            w.selected_spell(),
            Some(if method == Method::Harm { 55 } else { 34 })
        );
        w.target_selected_spell(VICTIM).unwrap();
        assert!(r.resolve_targeted_action(&mut w, now));
        let impact = w.ability.casting.unwrap().2;
        tick(&mut w, &mut r, impact);
        assert!(sounds(&mut w).is_empty());
        assert!(r.resolve_targeted_action(&mut w, impact));
        let result = w.ability.last.as_ref().unwrap();
        assert_eq!(result["outcome"], "success");
        let target = &result["targets"][0];
        assert_eq!(target["target"]["mobile"], json!(id));
        assert_eq!(target["remaining_hp"], 0);
        tick(&mut w, &mut r, impact + Duration::from_millis(80));
        impact
    };
    assert!(w.cache.inventory.magick.down(id));
    let destroyed = method == Method::Disintegrate;
    assert_eq!(sounds(&mut w), [if destroyed { 342 } else { 341 }]);
    assert_eq!(w.cache.inventory.magick.destroying(id), destroyed);
    let pose = w.cache.inventory.combat.pose(Some(id), w.cache.effect_time);
    if destroyed {
        assert!(pose.is_none());
        assert!(w.cache.effects.contains_key(&(Some(key), 342)));
    } else {
        let pose = pose.unwrap();
        assert_eq!(pose.source.virtual_path, "art/monster/pha/phauwxah.art");
        let end = w.cache.effect_time + Duration::from_millis(14 * (1000 / 12));
        assert!(
            !w.cache
                .inventory
                .flat_corpse(id, end - Duration::from_millis(1))
        );
        assert!(w.cache.inventory.flat_corpse(id, end));
    }
    let earned = w.character_statistics().base[18];
    assert!(earned > xp);
    tick(&mut w, &mut r, impact + Duration::from_millis(300));
    let mid = checkpoint(&w, &mut s, "Death in progress");
    (w, r) = restore(&mid);
    assert_eq!(w.cache.inventory.magick.destroying(id), destroyed);
    assert!(w.actor_order(id).is_some());
    assert!(sounds(&mut w).is_empty());
    tick(&mut w, &mut r, Duration::from_secs(5));
    removed(&mut w, id, tile);
    let after = checkpoint(&w, &mut s, "After death");
    (w, r) = restore(&after);
    let active = w.cache.active.clone();
    w.cache.activate(&[]);
    w.cache.activate(&active);
    tick(&mut w, &mut r, Duration::from_secs(1));
    removed(&mut w, id, tile);
    assert_eq!(w.character_statistics().base[18], earned);
    if std::env::var_os("ARCANUM_M154_EXPORT").is_some() {
        pit::write_playtest(
            &before,
            &format!("M154 - Bludgeoner before {method:?}"),
            None,
        );
        pit::write_playtest(&after, &format!("M154 - Bludgeoner after {method:?}"), None);
    }
}

#[test]
#[ignore = "requires installed data and the M141 pre-cast slot"]
fn installed_m154_harm() {
    bludgeoner_death(Method::Harm);
}

#[test]
#[ignore = "requires installed data and the M141 pre-cast slot"]
fn installed_m154_melee() {
    bludgeoner_death(Method::Melee);
}

#[test]
#[ignore = "requires installed data and the M141 pre-cast slot"]
fn installed_m154_ranged() {
    bludgeoner_death(Method::Ranged);
}

#[test]
#[ignore = "requires installed data and the M141 pre-cast slot"]
fn installed_m154_disintegrate() {
    bludgeoner_death(Method::Disintegrate);
}

#[test]
#[ignore = "requires installed Schuyler undead"]
fn installed_m154_undead_control() {
    let tile = (97, 115);
    let (mut w, mut r) = placed_scene(5003, (97, 116));
    let mut s = save::State {
        map: w.map.clone(),
        tile: (97, 116),
        camera_offset: None,
        facing: 0,
        clock: (12, 0),
        objects: w.save_objects(),
        scripts: Default::default(),
        doors: Default::default(),
        discovered: Default::default(),
        explored: Default::default(),
        interrupted_travel: None,
        town_notes: Default::default(),
    };
    w.update_ability_time(Clock::from_save(s.clock).game_second(Duration::ZERO));
    let id = w
        .cache
        .active_actors
        .keys()
        .find_map(|&key| {
            let (npc, at) = w.cache.npc(key)?;
            (at == tile && npc.prototype_id == 28342).then_some(npc.id)
        })
        .unwrap();
    for ms in [0, 400, 2000] {
        tick(&mut w, &mut r, Duration::from_millis(ms));
    }
    r.script_kill(&mut w, id, Duration::from_secs(3)).unwrap();
    tick(&mut w, &mut r, Duration::from_secs(7));
    let body = checkpoint(&w, &mut s, "Ordinary undead");
    (w, _) = restore(&body);
    assert_eq!(w.corpse_tile(id), Some(tile));
    assert!(w.cache.inventory.flat_corpse(id, Duration::ZERO));
    assert!(
        w.cache
            .inventory
            .combat
            .pose(Some(id), Duration::ZERO)
            .is_some()
    );
    if std::env::var_os("ARCANUM_M154_EXPORT").is_some() {
        pit::write_playtest(&body, "M154 - Ordinary undead corpse", None);
    }
}

#[test]
#[ignore = "requires installed data and isolated M141 slots"]
fn installed_m154_aftermath() {
    for (slot, proto, count) in [(CHAMPION, 28427, 4), (BERSERKER, 28426, 6)] {
        let s = save::Store::user().unwrap().load(slot).unwrap();
        let (mut w, _) = restore(&s);
        let mut found = 0;
        for (&key, &id) in &w.cache.active_actors {
            let Some((a, tile)) = w.cache.npc(key) else {
                continue;
            };
            if a.prototype_id == proto && w.corpse_tile(id) == Some(tile) {
                check_actor(&w, id, proto);
                assert!(w.cache.inventory.flat_corpse(id, Duration::ZERO));
                found += 1;
            }
        }
        assert_eq!(found, count);
        assert!(sounds(&mut w).is_empty());
    }
}
