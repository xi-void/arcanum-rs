use super::*;
use abilities::Aim;

const GAYLIN: &str = "000000000000000018f22811f343bb32000d65b400000000";
const MOLOTOV: &str = "000000000000000018f22797301420e8000d61e600000002";
const RUN: &str = "000000000000000018f226fde1f9c5fa000d61e600000000";
const CONTROL: &str = "000000000000000018f222297bc73f27000d3b6b00000003";
const HERBALIST: &str = "000000000000000018f1ce36a79dafe3000b220d00000002";
const MYRTH: &str = "2:a352f131aa49d2429f105dcc49bc47c1";
const AMULET: &str = "2:564679491df971428ef88a697f9ea583";

#[test]
#[ignore = "requires installed UAP and isolated mine and temple saves"]
fn installed_m161r_hover() {
    for (slot, script, spectral) in [(CONTROL, 2601, false), (MINE, 2638, true)] {
        let (mut w, mut r) = restore(&checkpoint(slot));
        let id = actors(&w, Event::Dialogue, script)[0];
        let key = w.active_npc(&id.key()).unwrap();
        let camera = w.region.camera(w.reference).unwrap();
        let now = Duration::ZERO;
        let index = w.cache.raster_index(key).unwrap();
        let draw = w
            .cache
            .visible_raster(index, Viewport::new(camera.position(), SIZE), now)
            .unwrap();
        let ((x, y), (width, height)) = scaled_sprite_rect(draw.sprite, draw.scale);
        let anchor = draw.sprite.anchor;
        let asset = draw.asset.clone();
        let screen = (0..height)
            .flat_map(|dy| (0..width).map(move |dx| ((x + dx) as u32, (y + dy) as u32)))
            .find(|&point| {
                w.update_hover(Some(point), SIZE, &camera, now, Some(&mut r));
                w.cache.hover == Some(key)
            })
            .unwrap();
        assert_eq!(w.hovered_npc(), Some(id.key()));
        let layers = w
            .visible_assets_at(&camera, SIZE, now)
            .filter(|d| Arc::ptr_eq(&asset, d.asset) && d.sprite.anchor == anchor)
            .map(|d| d.modulation)
            .collect::<Vec<_>>();
        assert_eq!(
            layers.len(),
            if spectral { 1 } else { 2 },
            "script {script} at {screen:?}"
        );
        if spectral {
            assert!(matches!(
                layers[0],
                Modulation::Fade {
                    color: [0, 0, 0],
                    corners: [95, 95, 95, 95],
                    ..
                }
            ));
            pillar::approach(&mut w, &mut r, key);
            r.present_script_speech(&mut w);
            assert!(w.script_state().global_flag(2577));
        } else {
            assert!(matches!(
                layers[1],
                Modulation::AdditiveTint([200, 200, 200])
            ));
        }
    }
}

#[test]
#[ignore = "requires installed UAP and isolated M161 native saves"]
fn installed_m161r_inquiries() {
    for slot in [
        "000000000000000018f227696c7cc37b000d61e600000001",
        "000000000000000018f227bf7ca9a9f3000d61e600000003",
    ] {
        let s = checkpoint(slot);
        let (mut w, mut r) = restore(&s);
        let npc = talk(&mut w, &mut r, 1040, &[]);
        let money = w.inventory_counters()[0];
        let xp = w.character_statistics().base[18];
        let ring = carried(&mut w, &mut r, &npc, 2804);
        assert_eq!(ring.len(), 1);
        assert_eq!(w.script_state().story_state, 1);
        assert_eq!(
            w.script_state().quests.status(1037, false),
            Some(Status::Completed)
        );
        assert_eq!(
            w.script_state().quests.status(1011, false),
            Some(Status::Accepted)
        );
        assert!(w.script_state().marked_areas.contains(&21));
        for line in [3, 32, 104, 121, 110, 121, 113] {
            let d = w.conversation().unwrap();
            // 120 is the one-off question about town. Only one save used it.
            if d.turn.line == 119 {
                assert_eq!(
                    d.turn.responses.iter().any(|r| r.id == Some(120)),
                    slot.ends_with('3')
                );
            }
            assert!(
                !d.turn
                    .responses
                    .iter()
                    .any(|r| matches!(r.id, Some(35..=39 | 105 | 111 | 122)))
            );
            reply(&mut r, &mut w, line);
        }
        assert!(w.conversation().is_none());
        assert_eq!(w.inventory_counters()[0], money);
        assert_eq!(w.character_statistics().base[18], xp);
        assert_eq!(carried(&mut w, &mut r, &npc, 2804), ring);
    }
}

#[test]
#[ignore = "requires installed UAP and isolated M161 native saves"]
fn installed_m161r_expert() {
    let s = checkpoint(GAYLIN);
    let (mut w, mut r) = restore(&s);
    assert_eq!(
        w.script_state().quests.status(1160, false),
        Some(Status::Mentioned)
    );
    let npc = talk(&mut w, &mut r, 2816, &[]);
    assert_eq!(npc, "65535:5b000000000000000000000000000000");
    let d = w.conversation().unwrap();
    assert_eq!(d.reaction(), Some(55));
    assert_eq!(w.character_statistics().skills[10].level, 4);
    assert!(!d.turn.responses.iter().any(|r| r.id == Some(28)));
    reply(&mut r, &mut w, 26);
    let d = w.conversation().unwrap();
    assert!(d.turn.text.contains("do not have the skill"));
    assert_eq!(d.turn.responses.len(), 1, "{}", w.dialogue_diagnostic());
    assert!(r.choose_dialogue_response(&mut w, 0));
    reply(&mut r, &mut w, 90);
    assert!(w.conversation().is_none());
    // At effective IN 11 the skill cap is 11. Lose the apprentice
    // prerequisite first, then retry with the native training bit.
    let cash = w.inventory_counters()[0];
    w.cache.inventory.character.basic_skills[10] = 2;
    assert!(w.character_statistics().skills[10].level >= 9);
    talk(&mut w, &mut r, 2816, &[26]);
    assert!(
        w.conversation()
            .unwrap()
            .turn
            .text
            .contains("trained as an apprentice")
    );
    assert!(r.choose_dialogue_response(&mut w, 0));
    reply(&mut r, &mut w, 90);
    assert_eq!(w.inventory_counters()[0], cash);
    w.cache.inventory.character.basic_skills[10] = 64 + 2;
    assert_eq!(w.character_statistics().attributes[4], 11);
    assert_eq!(w.character_statistics().skills[10].level, 11);
    let difference = i64::try_from(cash).unwrap() - 499;
    w.adjust_player_gold(r.resources(), -difference).unwrap();
    talk(&mut w, &mut r, 2816, &[26, 104, 90]);
    assert_eq!(w.inventory_counters()[0], 499);
    assert_eq!(w.character_statistics().skills[10].training, 1);
    w.adjust_player_gold(r.resources(), difference).unwrap();
    let mut trained = s;
    export(&w, &mut trained, "Expert Heal");
    talk(&mut w, &mut r, 2816, &[26, 103, 109, 90]);
    assert_eq!(w.inventory_counters()[0] + 500, cash);
    assert!(w.script_state().rumors.contains_key(&2170));
    snapshot(&w, &mut trained);
    (w, r) = restore(&trained);
    assert_eq!(w.character_statistics().skills[10].training, 2);
    talk(&mut w, &mut r, 2816, &[]);
    assert!(
        !w.conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .any(|a| a.id == Some(26))
    );
}

#[test]
#[ignore = "requires installed UAP and isolated Raethrys bank checkpoint"]
fn installed_m161r_doc_training_refusal() {
    let mut s = checkpoint(RAETHRYS);
    let (mut w, _) = restore(&s);
    let (mut w, mut r) = arrive(&mut w, &mut s, 5000, (90209, 84148));
    let before = w.inventory_counters()[0];
    talk(&mut w, &mut r, 1280, &[7]);
    let d = w.conversation().unwrap();
    assert!(d.turn.text.contains("do not have the skill"));
    assert!(r.choose_dialogue_response(&mut w, 0));
    assert_eq!(w.conversation().unwrap().turn.line, 46);
    assert_eq!(w.inventory_counters()[0], before);
    assert_eq!(w.character_statistics().skills[13].training, 0);
}

#[test]
#[ignore = "requires installed UAP and isolated shrouded hills herbalist"]
fn installed_m161r_amulet() {
    let mut s = checkpoint(HERBALIST);
    let (mut w, mut r) = restore(&s);
    let gaylin = actors(&w, Event::Dialogue, 2816)[0].key();
    assert!(!w.script_state().met_npcs.contains(&gaylin));
    assert_eq!(
        w.script_state().quests.status(1160, false),
        Some(Status::Unknown)
    );
    assert!(carried(&mut w, &mut r, &gaylin, 2864).is_empty());
    talk(&mut w, &mut r, 2816, &[28, 116, 120, 128]);
    assert_eq!(
        w.script_state().quests.status(1160, false),
        Some(Status::Mentioned)
    );
    assert_eq!(w.script_state().story_state, 0);
    (w, r) = arrive(&mut w, &mut s, 5000, (76074, 48124));
    r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
    assert!(w.active_npc(MYRTH).is_err());
    // Isolate the two sides of S2516's story test without changing
    // Myrth, his OFF bit, or the inventory. The campaign control below
    // already has the real Loghaire journal entry.
    w.cache.scripts.story_state = 7;
    r.tick_heartbeats(&mut w, Duration::from_secs(8), SIZE);
    assert!(w.active_npc(MYRTH).is_err());
    w.cache.scripts.story_state = 8;
    r.tick_heartbeats(&mut w, Duration::from_secs(16), SIZE);
    let key = w.active_npc(MYRTH).unwrap();
    let (myrth, at) = w.cache.npc(key).unwrap();
    assert_eq!((at, myrth.prototype_id), ((76072, 48124), 17132));
    let id = myrth.id;
    r.script_kill(&mut w, id, Duration::ZERO).unwrap();
    w.advance_effects(Duration::from_secs(3));
    r.tick_combat(&mut w, Duration::from_secs(3));
    let key = w.actor_order(id).unwrap();
    w.approach_interaction(key, false);
    for step in 0..40 {
        w.advance_player(Duration::from_millis(step * 500), None);
    }
    // The amulet starts equipped. Opening the corpse unpacks worn gear.
    r.open_corpse(&mut w, id).unwrap();
    let contents = r.contents(&w, Some(MYRTH)).unwrap();
    assert!(
        contents
            .entries
            .iter()
            .any(|entry| entry.id == AMULET && entry.prototype == 8181)
    );
    r.transfer(&mut w, AMULET, MYRTH, "player", None).unwrap();
    (w, r) = arrive(&mut w, &mut s, 5000, (90216, 84110));
    assert_eq!(carried(&mut w, &mut r, &gaylin, 2864), [AMULET]);
    let gold = w.inventory_counters()[0];
    let xp = w.character_statistics().base[18];
    assert_eq!(talk(&mut w, &mut r, 2816, &[24, 130, 135, 140]), gaylin);
    assert_eq!(
        w.script_state().quests.status(1160, false),
        Some(Status::Completed)
    );
    assert!(w.script_state().marked_areas.is_superset(&[6, 17].into()));
    assert_eq!(w.inventory_counters()[0], gold + 1000);
    assert_eq!(w.character_statistics().base[18], xp + 1700);
    assert_eq!(
        w.inspect_item_owner(r.resources(), AMULET).unwrap()["current"]["id"],
        gaylin
    );
}

#[test]
#[ignore = "requires installed UAP and isolated stillwater elf"]
fn installed_m161r_myrth() {
    let mut s = checkpoint("000000000000000018ef9bbd07af707a0000e79b00000002");
    let (mut w, mut r) = restore(&s);
    assert_eq!(w.script_state().story_state, 8);
    assert_eq!(
        w.script_state().quests.status(1018, false),
        Some(Status::Accepted)
    );
    r.tick_heartbeats(&mut w, Duration::ZERO, SIZE);
    let key = w.active_npc(MYRTH).unwrap();
    let (_, tile) = w.cache.npc(key).unwrap();
    assert_eq!(tile, (76072, 48124));
    (w, r) = arrive(&mut w, &mut s, 5000, (76074, 48124));
    export(&w, &mut s, "Myrth");
    let key = w.active_npc(MYRTH).unwrap();
    pillar::approach(&mut w, &mut r, key);
    assert_eq!(w.conversation().unwrap().script_id(), 1076);
}

#[test]
#[ignore = "requires installed UAP and isolated M161 native saves"]
fn installed_m161r_spectral() {
    let (mut w, mut r) = restore(&checkpoint(MOLOTOV));
    let key = w.active_npc(BESSIE).unwrap();
    let (n, at) = w.cache.npc(key).unwrap();
    let obj = n.instance();
    assert_eq!(obj.field(128).and_then(|v| v.scalar()), Some(0x1006));
    let i = w.cache.raster_index(key).unwrap();
    let camera = w.region.camera(w.reference).unwrap();
    let draw = w
        .cache
        .visible_raster(i, Viewport::new(camera.position(), SIZE), Duration::ZERO)
        .unwrap();
    assert!(matches!(
        draw.modulation,
        Modulation::Fade {
            color: [0, 0, 0],
            corners: [95, 95, 95, 95],
            ..
        }
    ));
    w.toggle_combat();
    assert!(!w.combat_click(key));
    w.toggle_combat();
    let item = r
        .contents(&w, None)
        .unwrap()
        .entries
        .into_iter()
        .find(|i| i.prototype == 15229)
        .unwrap();
    r.use_backpack_item(&mut w, &item.id, true).unwrap();
    let method = w.ability.selected.unwrap();
    assert!(!r.accepts_aim(&w, method, Aim::Object(key)));
    w.ability.request = Some((Aim::Tile(at), method));
    assert!(r.resolve_targeted_action(&mut w, Duration::ZERO));
    let result = w.ability.last.as_ref().unwrap();
    assert_eq!(result["spell"], 219);
    let hit: Tile = serde_json::from_value(result["throw"]["destination"].clone()).unwrap();
    assert!(at.0.abs_diff(hit.0).max(at.1.abs_diff(hit.1)) <= 2);
    for tick in 0..=3 {
        r.tick_combat(&mut w, Duration::from_millis(tick * 100));
    }
    assert!(
        w.combat_report()["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["event"] == "grenade_detonated" && e["result"].get("Ok").is_some())
    );
    assert_eq!(w.cache.npc(w.active_npc(BESSIE).unwrap()).unwrap().1, at);
    assert!(!w.combat_blocks_travel());
    pillar::approach(&mut w, &mut r, key);
    r.present_script_speech(&mut w);
    assert!(w.script_state().global_flag(2577));
}

#[test]
#[ignore = "requires installed UAP and isolated M161 native saves"]
fn installed_m161r_wander() {
    let (mut w, mut r) = restore(&checkpoint(MINE));
    let key = w.active_npc(BESSIE).unwrap();
    let start = w.cache.npc(key).unwrap().1;
    for tick in 0..150 {
        let now = Duration::from_millis(100 * tick);
        r.tick_heartbeats(&mut w, now, SIZE);
        r.tick_combat(&mut w, now);
        let key = w.active_npc(BESSIE).unwrap();
        let at = w.cache.npc(key).unwrap().1;
        if at != start {
            assert!(start.0.abs_diff(at.0).max(start.1.abs_diff(at.1)) <= 4);
            let id = inventory::parse_id(BESSIE).unwrap();
            let frame = w.cache.inventory.combat.pose(Some(id), now).unwrap();
            assert!(
                frame.source.virtual_path.ends_with("b.art"),
                "{}",
                frame.source.virtual_path
            );
            assert_eq!(
                w.cache.ordered[w.cache.raster_index(key).unwrap()].constant_alpha,
                Some(95)
            );
            return;
        }
    }
    panic!("stationary: {}", w.combat_report()["history"]);
}

#[test]
#[ignore = "requires installed UAP and isolated M161 native saves"]
fn installed_m161r_manual() {
    let mut s = checkpoint(RUN);
    let (mut w, mut r) = restore(&s);
    assert!(w.combat_ready() && w.combat_mode().fast_turn_based);
    let before = w.combat_ap().unwrap();
    w.walk_to_tile((90106, 84189), false).unwrap();
    w.advance_player(Duration::ZERO, None);
    r.tick_combat(&mut w, Duration::ZERO);
    let spent = before - w.combat_ap().unwrap();
    assert!(spent >= 2 && spent % 2 == 0);
    assert!(!w.cache.player.as_ref().unwrap().in_stride());
    assert_ne!(w.player_map_position().unwrap().0, s.tile);
    snapshot(&w, &mut s);
    (w, r) = restore(&s);
    assert_eq!(w.combat_ap(), Some(before - spent));
    assert!(w.end_combat_turn());
    assert_eq!(w.combat_ap(), Some(before));
    w.toggle_combat();
    assert!(!w.combat_ready());
    let origin = (90108, 84187);
    w.set_combat_mode(CombatMode {
        turn_based: true,
        fast_turn_based: false,
    });
    assert!(w.combat_ap().is_none());
    w.toggle_combat();
    w.walk_to_tile(origin, true).unwrap();
    w.advance_player(Duration::ZERO, None);
    assert_eq!(w.combat_ap(), Some(before - 1));
    assert!(w.cache.player.as_ref().unwrap().in_stride());
    walk(&mut w, &mut r, origin, &mut 0);
    w.set_turn_based(false);
    assert!(w.combat_ready() && w.combat_ap().is_none());
    assert!(!w.combat_blocks_travel());
    w.set_turn_based(true);
    assert_eq!(w.combat_ap(), Some(before));
    w.toggle_combat();
    assert!(w.combat_ap().is_none());
}

#[test]
#[ignore = "requires installed UAP and isolated M161 native saves"]
fn installed_m161r_scenery() {
    let (mut w, mut r) = restore(&checkpoint(CONTROL));
    let control = super::town::engine(&w, 89);
    w.toggle_combat();
    w.set_force_attack(true);
    let before = w.combat_ap().unwrap();
    let fatigue = w.character_statistics().current_fatigue;
    assert!(w.combat_click(control));
    for step in 0..15 {
        let now = Duration::from_millis(step * 100);
        r.tick_combat(&mut w, now);
        w.advance_player(now, None);
    }
    assert_eq!(w.combat_ap(), Some(before - 2));
    let damage = |w: &InteractiveWorld| {
        w.cache
            .structure(control)
            .unwrap()
            .state(&w.cache.door_states)
            .damage
    };
    let first = damage(&w);
    assert!(first > 0);
    assert_eq!(w.character_statistics().current_fatigue, fatigue);
    // Same weapon in ordinary TB. No automatic repeat after its cooldown.
    w.set_combat_mode(CombatMode {
        turn_based: true,
        fast_turn_based: false,
    });
    r.tick_combat(&mut w, Duration::from_secs(3));
    assert_eq!(damage(&w), first);
    assert!(w.combat_click(control));
    r.tick_combat(&mut w, Duration::from_secs(4));
    assert_eq!(w.combat_ap(), Some(before - 4));
    r.tick_combat(&mut w, Duration::from_secs(5));
    // CE permits the local PC to overspend one remaining AP for two fatigue.
    w.cache.inventory.pay_combat_ap(None, before - 5);
    assert_eq!(w.combat_ap(), Some(1));
    assert!(w.combat_click(control));
    r.tick_combat(&mut w, Duration::from_secs(6));
    assert_eq!(w.character_statistics().current_fatigue, fatigue - 2);
    r.tick_combat(&mut w, Duration::from_secs(7));
    assert_eq!(w.combat_ap(), Some(before));
    w.cache.inventory.pay_combat_ap(None, before);
    let ammo = w.weapon_counter();
    let guard = actors(&w, Event::Dying, 2604)[0].key();
    let reaction = w.npc_reaction(&guard);
    assert!(w.combat_click(control));
    r.tick_combat(&mut w, Duration::from_secs(8));
    assert_eq!(w.weapon_counter(), ammo);
    assert_eq!(w.npc_reaction(&guard), reaction);
    assert_eq!(w.combat_ap(), Some(before));
    w.toggle_combat();
    assert!(!w.combat_ready());
}

#[test]
#[ignore = "requires installed UAP and isolated M161 - Control box"]
fn installed_m161r_guard() {
    let mut s = checkpoint(CONTROL);
    let (mut w, mut r) = restore(&s);
    let dwarf = actors(&w, Event::Dying, 2604)[0];
    let actor = dwarf.key();
    let control = super::town::engine(&w, 89);
    let obj = w.cache.structure(control).unwrap();
    assert_eq!((obj.proto, obj.tile, obj.maximum()), (4032, (73, 83), 200));
    assert_eq!(obj.fields.scripts.unwrap().map(|(n, _)| n), [0, 2020, 0]);
    assert_eq!(w.npc_reaction(&actor), Some(85));
    w.toggle_combat();
    let ap = w.combat_ap().unwrap();
    for (shot, expected) in [65, 45, 25, 5, -15].into_iter().enumerate() {
        let control = super::town::engine(&w, 89);
        w.set_force_attack(true);
        assert!(w.combat_click(control));
        assert_eq!(w.npc_reaction(&actor), Some(expected + 20));
        for step in 0..15 {
            let now = Duration::from_millis(shot as u64 * 2000 + step * 100);
            r.tick_combat(&mut w, now);
            w.advance_player(now, None);
        }
        assert_eq!(w.combat_ap(), Some(ap - 2 * (shot as i32 + 1)));
        assert_eq!(w.npc_reaction(&actor), Some(expected));
        if shot == 0 {
            assert!(
                matches!(w.farewell(),Some((target,4000,text)) if target==actor && !text.is_empty())
            );
        }
        assert_eq!(
            w.cache.inventory.combat.opposing_player(dwarf),
            expected <= 0
        );
        assert_eq!(
            w.cache.inventory.combat.contains_actor(dwarf),
            expected <= 0
        );
        assert!(!w.script_state().global_flag(1017));
        assert_eq!(
            w.script_state().quests.status(1034, false),
            Some(Status::Accepted)
        );
        if shot == 0 || shot == 4 {
            let damage = w
                .cache
                .structure(control)
                .unwrap()
                .state(&w.cache.door_states)
                .damage;
            assert!((1..200).contains(&damage));
            snapshot(&w, &mut s);
            (w, r) = restore(&s);
            let key = super::town::engine(&w, 89);
            assert_eq!(
                w.cache
                    .structure(key)
                    .unwrap()
                    .state(&w.cache.door_states)
                    .damage,
                damage
            );
            assert_eq!(w.npc_reaction(&actor), Some(expected));
            assert_eq!(
                w.cache.inventory.combat.opposing_player(dwarf),
                expected <= 0
            );
            assert_eq!(
                w.script_state().quests.status(1034, false),
                Some(Status::Accepted)
            );
            assert!(!w.script_state().global_flag(1017));
            assert_eq!(w.combat_ap(), Some(ap - 2 * (shot as i32 + 1)));
        }
    }

    // Uncredited script damage still runs both Bust handlers, without
    // accusing the nearby PC of the attack.
    let (mut w, mut r) = restore(&checkpoint(CONTROL));
    let control = super::town::engine(&w, 89);
    r.damage_structure(&mut w, control, 200, Actor::None)
        .unwrap();
    assert!(w.script_state().global_flag(1017));
    assert_eq!(w.npc_reaction(&actor), Some(85));
    assert!(!w.cache.inventory.combat.opposing_player(dwarf));
}
