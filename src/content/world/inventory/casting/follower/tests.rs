use super::*;
use crate::content::script::{Event, party::Follower};
use crate::content::world::npc::tests::{actors, campaign_at, prepared_scene};
use crate::content::{save, travel::Clock};

fn tick(w: &mut InteractiveWorld, r: &mut InventoryReader, clock: &Clock, ms: u64) {
    let now = Duration::from_millis(ms);
    w.update_ability_time(clock.game_second(now));
    w.advance_effects(now);
    r.tick_combat(w, now);
}

fn spells(w: &InteractiveWorld) -> Vec<Value> {
    w.combat_report()["history"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["event"] == "spell")
        .cloned()
        .collect()
}

fn load_slot(slot: &str) -> (InteractiveWorld, InventoryReader, Clock) {
    let save = save::Store::user().unwrap().load(slot).unwrap();
    let (mut w, cam, r) = prepared_scene(
        &save.map,
        Some(save.tile),
        Some((&save.objects, &save.doors[&save.map], &save.scripts)),
    );
    w.start_placed_player().unwrap();
    w.prepare(&cam, (1280, 720), (0, 0)).unwrap();
    let clock = Clock::from_save(save.clock);
    w.update_ability_time(clock.game_second(Duration::ZERO));
    (w, r, clock)
}

#[test]
#[ignore = "isolated M169 lair and Stout saves"]
fn installed_m169_hostile_actions() {
    let (mut w, mut r, _) = load_slot("000000000000000018f35692e910226d0001130600000007");
    let foes = actors(&w, Event::Dying, 2713);
    let stats = w.character_statistics();
    assert!(stats.attributes[6] >= 20);
    // The regular specialist has an automatic WP save. Expose a susceptible
    // recipient to the same learned-spell selector on a disposable reload.
    let p = w.cache.inventory.program(36).unwrap();
    assert!(action::supported(&p));
    let pc = r.target(&w, Aim::Player).unwrap();
    let caster = r
        .target(
            &w,
            InventoryReader::subject_aim(&w, &Subject::Mobile(foes[0])).unwrap(),
        )
        .unwrap();
    assert!(!action::ai_accepts_spell(
        &p,
        &caster,
        &pc,
        &mut w.cache.inventory.skill_random
    ));
    w.cache.inventory.character.set_base_stat(6, 4).unwrap();
    w.cache.inventory.character.base_resistance[4] -= pc.resistance[4] + 35;
    assert_eq!(
        r.target(&w, Aim::Player)
            .unwrap()
            .magick_resistance(&p, false),
        0
    );
    let mut cast = false;
    for id in foes.iter().cycle().take(80) {
        if r.npc_cast(&mut w, *id, Some(Subject::Player), false, Duration::ZERO) {
            cast = true;
            break;
        }
    }
    assert!(
        cast,
        "{:?} {}",
        caster.stats.as_ref().unwrap().colleges,
        w.combat_report()["history"]
    );
    r.advance_follower_casts(&mut w, Duration::from_secs(8));
    assert_eq!(spells(&w).last().unwrap()["spell"], 36);
    assert!(
        r.target(&w, Aim::Player).unwrap().stunned(),
        "{}",
        w.combat_report()["history"]
    );
    r.tick_magick(&mut w, 10, Duration::from_secs(10));
    r.tick_magick(&mut w, 70, Duration::from_secs(70));
    assert!(!r.target(&w, Aim::Player).unwrap().stunned());

    let (mut w, mut r, _) = load_slot("000000000000000018f356f83729d70c0001172800000005");
    let stout = actors(&w, Event::Dialogue, 1672)[0];
    let before = r.target(&w, Aim::Player).unwrap();
    let mut uses = 0;
    for _ in 0..50 {
        uses +=
            usize::from(r.npc_cast(&mut w, stout, Some(Subject::Player), false, Duration::ZERO));
    }
    assert_eq!(uses, 1, "{}", w.combat_report()["history"]);
    let after = r.target(&w, Aim::Player).unwrap();
    assert_eq!(
        after.poison - before.poison,
        Channel::Poison.after_resistance(290, &before.resistance)
    );
    assert!(
        w.cache
            .inventory
            .state
            .changes
            .values()
            .any(|c| c.item.prototype == 10095 && c.place == Place::Consumed)
    );
}

fn arrive(w: &mut InteractiveWorld, map: &str, tile: Tile) -> (InteractiveWorld, InventoryReader) {
    let (mut arrived, camera, r) = prepared_scene(map, Some(tile), None);
    arrived.start_placed_player().unwrap();
    arrived.prepare(&camera, (1280, 720), (0, 0)).unwrap();
    arrived.inherit_object_state(w);
    (arrived, r)
}

#[test]
#[ignore = "requires installed Exiting scroll, Tarant sewer exit and campaign"]
fn installed_scroll_and_walking_exit_preserve_follower_healing() {
    use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};
    for (walk, slot_var) in [
        (false, "ARCANUM_M110_EXIT_SLOT"),
        (true, "ARCANUM_M110_EXIT_SLOT"),
        (false, "ARCANUM_M110_SLOT"),
        (true, "ARCANUM_M110_SLOT"),
    ] {
        let (mut w, mut r, clock) = if let Ok(slot) = std::env::var(slot_var) {
            load_slot(&slot)
        } else {
            let (mut crash, _) = campaign_at((92960, 82595), None);
            let id = actors(&crash, Event::Dialogue, 1324)[0];
            recruit(&mut crash, id);
            let (w, r) = arrive(&mut crash, "5011", (109, 94));
            (w, r, Clock::from_save((0, 0)))
        };
        if walk {
            // Both saved parties traverse the same ordinary stair interaction.
            (w, r) = arrive(&mut w, "5015", (172, 178));
        }
        let party = r.party_portraits(&w)[0].clone();
        let delta = w
            .cache
            .inventory
            .magick
            .actors
            .get(&party.id)
            .map_or(0, |a| a.cast_again);
        let pc = w.character_statistics();
        let origin = w.map.clone();
        if walk {
            let exit = w
                .cache
                .ordered
                .iter()
                .find_map(|row| {
                    let dest = w.cache.target(row.key)?.action.destination()?;
                    (dest.map == Some(5000) && dest.tile == (62135, 65666)).then_some(row.key)
                })
                .expect("placed Tarant return ladder");
            w.approach_interaction(exit, false);
            for step in 0..40 {
                w.advance_player(Duration::from_millis(step * 500), None);
                r.read_scenery(&mut w);
                if w.transition.is_some() {
                    break;
                }
            }
            assert!(w.transition.is_some(), "{}", w.debug_navigation());
        } else {
            let carried = w
                .cache
                .inventory
                .state
                .changes
                .values()
                .find(|c| c.item.prototype == 11161 && c.place == Place::Owned(Owner::Player))
                .map(|c| c.item.id.key());
            let scroll = carried.unwrap_or_else(|| {
                // The outdoor checkpoint has already consumed its scroll.
                w.player_command(
                    &mut r.vfs,
                    PlayerCommand::AddItem(SerializedPrototypeId(11161), 1),
                )
                .unwrap()["items"][0]
                    .as_str()
                    .unwrap()
                    .to_owned()
            });
            r.use_backpack_item(&mut w, &scroll, false).unwrap();
            r.resolve_targeted_action(&mut w, Duration::ZERO);
            r.resolve_targeted_action(&mut w, Duration::from_secs(2));
            assert_eq!(
                w.cache.inventory.state.changes[&parse_id(&scroll).unwrap()].place,
                Place::Consumed
            );
        }
        let transition = w.take_transition_with_effect();
        eprintln!(
            "{} walk={walk} transition={transition:?}, {}",
            w.map,
            w.ability_message()
        );
        let (dest, _, eye) = transition.expect("authored exit");
        let map = dest.map.map_or(origin, |id| id.to_string());
        (w, r) = arrive(&mut w, &map, dest.tile);
        if let Some(eye) = eye {
            r.present_spell_arrival(&mut w, eye, Duration::ZERO);
        }
        let after = r.party_portraits(&w)[0].clone();
        assert_eq!(
            (&after.id, after.health, after.fatigue),
            (&party.id, party.health, party.fatigue)
        );
        assert_eq!(w.character_statistics().current_health, pc.current_health);
        assert_eq!(
            w.cache
                .inventory
                .magick
                .actors
                .get(&party.id)
                .map_or(0, |a| a.cast_again),
            delta
        );
        assert!(w.cache.inventory.combat.casts.is_empty());
        for ms in (0..=4000).step_by(80) {
            tick(&mut w, &mut r, &clock, ms);
        }
        if pc.current_health * 100 >= pc.max_health * 90 {
            assert!(spells(&w).is_empty());
        } else {
            assert!(
                spells(&w)
                    .iter()
                    .any(|e| e["target"] == "player" && e["resisted"] == false)
            );
        }
    }
}

#[test]
fn healing_failure_estimate_and_saving_throw_use_stored_resistance() {
    let caster = Target::new(Subject::Player, (0, 0), None, Kind::Actor);
    let id = OriginalId {
        kind: 2,
        payload: [1; 16],
    };
    let mut patient = Target::new(Subject::Mobile(id), (0, 1), None, Kind::Actor);
    patient.resistance[4] = 95;
    let mut p = Program::default();
    p.components.push(Component {
        phase: Phase::Begin,
        targets: vec![],
        apply: vec![],
        palette: None,
        spell_flags: 0,
        operation: Operation::Vital {
            heal: true,
            channel: Channel::Normal,
            min: 5,
            max: 30,
            flags: vec![],
        },
    });
    let mut inv = Session::default();
    assert!(action::ai_accepts_spell(
        &p,
        &caster,
        &patient,
        &mut inv.skill_random
    ));
    assert_eq!(
        saving_throw(0, &p, &patient, false, false, &mut inv),
        (true, 0)
    );
    patient.stored_magic_resistance = 37;
    assert!(action::ai_accepts_spell(
        &p,
        &caster,
        &patient,
        &mut inv.skill_random
    ));
    patient.stored_magic_resistance = 38;
    assert!(!action::ai_accepts_spell(
        &p,
        &caster,
        &patient,
        &mut inv.skill_random
    ));
    assert!(action::ai_accepts_spell(
        &p,
        &patient,
        &patient,
        &mut inv.skill_random
    ));
    patient.aptitude = -50;
    assert_eq!(patient.magick_resistance(&p, false), 69);
    p.aggressive = true;
    assert_eq!(patient.magick_resistance(&p, true), 95);
}

fn recruit(w: &mut InteractiveWorld, id: OriginalId) {
    w.cache.scripts.followers.insert(
        id.key(),
        Follower {
            leader_level: 1,
            name: 0,
            forced: true,
            dead: false,
            waiting: false,
            orders: Default::default(),
        },
    );
}

#[test]
#[ignore = "requires installed Teleportation, world atlas and Virgil"]
fn installed_worldmap_teleport_keeps_the_party_through_arrival_and_reload() {
    let (mut world, mut reader) = campaign_at((92960, 82595), None);
    let virgil = actors(&world, Event::Dialogue, 1324)[0];
    recruit(&mut world, virgil);
    let order = world.actor_order(virgil).unwrap();
    assert!(
        world
            .party_navigation_tiles()
            .any(|at| at == (order.1.2, order.1.1))
    );
    let initial = reader.party_portraits(&world);
    assert_eq!(initial.len(), 1);
    let mut atlas = crate::content::map_atlas::Atlas::load(&mut reader.vfs).unwrap();
    let tarant = atlas
        .areas
        .values()
        .find(|a| a.name == "Tarant")
        .unwrap()
        .id;
    atlas.discovered.insert(tarant);
    world.cache.inventory.character.base[6] = 18;
    world.cache.inventory.character.base[2] = 20;
    world.cache.inventory.character.colleges[0] = 5;
    world.select_spell(4);
    reader.resolve_targeted_action(&mut world, Duration::ZERO);
    reader.resolve_targeted_action(&mut world, Duration::from_secs(30));
    assert!(world.selecting_spell_destination());
    atlas.select(tarant, &reader.vfs).unwrap();
    let selected = atlas.destination.unwrap();
    world.select_spell_destination(crate::content::jumps::Destination {
        map: Some(selected.map),
        tile: selected.tile,
    });
    let (destination, _) = world.take_transition().unwrap();
    let map = destination.map.unwrap().to_string();
    let (arrived, mut reader) = arrive(&mut world, &map, destination.tile);
    let check = |world: &InteractiveWorld, reader: &mut InventoryReader| {
        assert_eq!(world.player_map_position().unwrap().0, selected.tile);
        let members = reader.party_portraits(world);
        assert_eq!(members.len(), 1);
        assert_eq!(
            (&members[0].id, members[0].health, members[0].fatigue),
            (&initial[0].id, initial[0].health, initial[0].fatigue)
        );
        assert!(InventoryReader::subject_aim(world, &Subject::Mobile(virgil)).is_some());
    };
    check(&arrived, &mut reader);
    let (mut reloaded, mut reader) = campaign_at(destination.tile, Some(&arrived));
    check(&reloaded, &mut reader);
    let mut camera = reloaded.region.camera(destination.tile).unwrap();
    let hd = (1920, 1080);
    camera.pan((8800, -4400), hd);
    let deadline = std::time::Instant::now() + Duration::from_secs(120);
    while !reloaded
        .prepare_view(&camera, hd, crate::camera::Zoom::Quarter, (0, 0))
        .unwrap()
        .ready
    {
        assert!(std::time::Instant::now() < deadline);
        if !reloaded.receive() {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    assert!(reloaded.party_navigation_tiles().next().is_some());
    assert_eq!(
        reloaded
            .cache
            .active_actors
            .values()
            .filter(|&&id| id == virgil)
            .count(),
        1
    );
    check(&reloaded, &mut reader);
}

#[test]
#[ignore = "requires installed campaign"]
fn installed_full_health_party_skips_healing() {
    let (mut w, mut r) = campaign_at((92960, 82595), None);
    let id = actors(&w, Event::Dialogue, 1324)[0];
    recruit(&mut w, id);
    let tile = w.cache.npc(w.actor_order(id).unwrap()).unwrap().1;
    w.cache
        .player
        .as_mut()
        .unwrap()
        .relocate((tile.0 + 1, tile.1));
    let caster = r.follower_statistics(&w, &id.key()).unwrap();
    assert_eq!(caster.current_health, caster.max_health);
    let pc = w.character_statistics();
    assert_eq!(pc.current_health, pc.max_health);
    for tick in 0..=120 {
        let ms = tick * 80;
        w.update_ability_time(ms / 125);
        r.tick_combat(&mut w, Duration::from_millis(ms));
        assert_eq!(
            r.follower_statistics(&w, &id.key())
                .unwrap()
                .current_fatigue,
            caster.current_fatigue
        );
    }
    assert!(
        !w.combat_report()["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["event"] == "spell")
    );
}

#[test]
#[ignore = "requires installed Crash Site, Virgil and Minor Healing ART"]
fn installed_follower_healing_lifecycle() {
    let (mut w, mut r) = campaign_at((92960, 82595), None);
    let id = actors(&w, Event::Dialogue, 1324)[0];
    recruit(&mut w, id);
    let key = w.actor_order(id).unwrap();
    let tile = w.cache.npc(key).unwrap().1;
    let pc = (tile.0 + 4, tile.1);
    w.cache.player.as_mut().unwrap().relocate(pc);
    let max = w.character_statistics().max_health;
    w.cache.inventory.character.health_damage = max as i32 - 1;
    let fatigue = r
        .follower_statistics(&w, &id.key())
        .unwrap()
        .current_fatigue;
    r.tick_combat(&mut w, Duration::ZERO);
    let clock = Clock::from_save((0, 0));
    let cast_key = w.actor_order(id).unwrap();
    assert!(w.cache.effects.contains_key(&(Some(cast_key), 600)));
    for ms in [80, 160] {
        tick(&mut w, &mut r, &clock, ms);
        assert_eq!(w.actor_order(id), Some(cast_key));
        assert!(spells(&w).is_empty());
        assert_eq!(w.character_statistics().current_health, 1);
        assert_eq!(
            r.follower_statistics(&w, &id.key())
                .unwrap()
                .current_fatigue,
            fatigue
        );
    }
    tick(&mut w, &mut r, &clock, 210);
    let paid = spells(&w);
    assert_eq!(paid.len(), 1);
    assert_eq!(paid[0]["target"], "player");
    assert_eq!(paid[0]["fatigue_cost"], 5);
    assert_eq!(w.character_statistics().current_health, 7);
    assert_eq!(w.actor_order(id), Some(cast_key));
    assert!(w.cache.effects.contains_key(&(None, 602)));
    assert_eq!(w.cache.inventory.spell_deadline(), Some(w.game_second + 8));
    tick(&mut w, &mut r, &clock, 320);
    assert_ne!(w.cache.npc(w.actor_order(id).unwrap()).unwrap().1, tile);
    for ms in (400..=8000).step_by(80) {
        tick(&mut w, &mut r, &clock, ms);
    }
    let paid = spells(&w);
    assert_eq!(paid.len(), 5);
    assert_eq!(w.character_statistics().current_health, max);
    assert!(paid.windows(2).all(
        |e| e[1]["game_second"].as_u64().unwrap() >= e[0]["game_second"].as_u64().unwrap() + 8
    ));
    assert_eq!(
        r.follower_statistics(&w, &id.key())
            .unwrap()
            .current_fatigue,
        fatigue - 25
    );
}

#[test]
#[ignore = "requires installed campaign and Arcane equipment"]
fn installed_armoured_patient_after_loading() {
    use crate::developer::PlayerCommand;
    use crate::prototype::SerializedPrototypeId;
    let (mut w, mut r, clock) = if let Ok(slot) = std::env::var("ARCANUM_M110_SLOT") {
        load_slot(&slot)
    } else {
        let tile = (92960, 82595);
        let (mut w, mut r) = campaign_at(tile, None);
        let id = actors(&w, Event::Dialogue, 1324)[0];
        recruit(&mut w, id);
        let item = w
            .player_command(
                &mut r.vfs,
                PlayerCommand::AddItem(SerializedPrototypeId(8258), 1),
            )
            .unwrap();
        let key = item["items"][0].as_str().unwrap();
        r.change_equipment(&mut w, EquipmentSlot::Armor, Some(key), None)
            .unwrap();
        w.cache.inventory.character.health_damage = 10;
        let (w, r) = campaign_at(tile, Some(&w));
        (w, r, Clock::from_save((0, 0)))
    };
    let before = r.party_portraits(&w)[0].clone();
    let pc = r.target(&w, Aim::Player).unwrap();
    let spell = w.cache.inventory.program(60).unwrap();
    assert_eq!(pc.magick_resistance(&spell, false), 0);
    assert!(pc.resistance[4] > 0);
    assert_eq!(before.health[0], before.health[1]);
    let id = parse_id(&before.id).unwrap();
    let actor = w.cache.npc(w.actor_order(id).unwrap()).unwrap().0;
    let packet = actor
        .instance()
        .field(130)
        .and_then(FieldValue::scalar)
        .unwrap_or(actor.prototype.as_ref().unwrap().defaults.ai_packet);
    eprintln!(
        "load: game second {}, player {}/{}, MR {}/{}, caster {}, HP {:?}, fatigue {:?}, AI packet {}, cooldown {:?}, casts {}",
        w.game_second,
        pc.maximum - pc.hp,
        pc.maximum,
        pc.stored_magic_resistance,
        pc.resistance[4],
        before.id,
        before.health,
        before.fatigue,
        packet,
        w.cache
            .inventory
            .magick
            .actors
            .get(&before.id)
            .map(|d| d.cast_again),
        w.combat_report()["casts"]
    );
    for ms in (0..=7000).step_by(80) {
        tick(&mut w, &mut r, &clock, ms);
    }
    let events = spells(&w);
    assert!(!events.is_empty());
    assert!(events.iter().all(|e| e["target"] == "player"
        && e["caster"] == before.id
        && e["spell"] == 60
        && e["self_cast"] == false
        && e["fatigue_cost"] == 5
        && e["resisted"] == false
        && 10 * e["health_damage_before"].as_i64().unwrap() > i64::from(pc.maximum)
        && e["health_damage_after"].as_i64() < e["health_damage_before"].as_i64()));
    assert!(
        w.character_statistics().current_health * 100 >= 90 * w.character_statistics().max_health
    );
    eprintln!("paid: {events:?}; final {:?}", r.party_portraits(&w)[0]);
}

#[test]
#[ignore = "requires installed Dante and Virgil"]
fn installed_follower_healing_patients_and_interruptions() {
    let (mut crash, _) = campaign_at((92960, 82595), None);
    let virgil = actors(&crash, Event::Dialogue, 1324)[0];
    recruit(&mut crash, virgil);
    let (mut w, mut r) = campaign_at((70135, 92108), None);
    w.inherit_object_state(&mut crash);
    let dante = actors(&w, Event::Dialogue, 1013)[0];
    recruit(&mut w, dante);
    let clock = Clock::from_save((0, 0));
    let mut selected = |w: &InteractiveWorld, id| {
        r.target(w, Aim::Object(w.actor_order(id).unwrap()))
            .unwrap()
    };
    let mut healer = selected(&w, dante);
    let mut ally = selected(&w, virgil);
    let damage = healer.maximum / 2;
    w.cache
        .inventory
        .change_vitals(&mut healer, Channel::Normal, damage);
    w.cache
        .inventory
        .change_vitals(&mut ally, Channel::Normal, 12);
    let max_ft = ally.stats.as_ref().unwrap().max_fatigue as i32;
    w.cache
        .inventory
        .change_vitals(&mut ally, Channel::Fatigue, max_ft - 5);
    assert!(!r.follower_cast(&mut w, virgil, None, Duration::ZERO));
    assert!(r.follower_cast(&mut w, dante, None, Duration::ZERO));
    r.advance_follower_casts(&mut w, Duration::from_secs(1));
    let first = &spells(&w)[0];
    assert_eq!(first["caster"], dante.key());
    assert_eq!(first["target"], json!(Subject::Mobile(dante)));
    assert_eq!(first["self_cast"], true);
    assert!(first["health_damage_after"].as_i64() < first["health_damage_before"].as_i64());
    let mut healer = r
        .target(&w, Aim::Object(w.actor_order(dante).unwrap()))
        .unwrap();
    w.cache
        .inventory
        .change_vitals(&mut healer, Channel::Normal, -i32::MAX);
    w.update_ability_time(clock.game_second(Duration::from_secs(2)));
    assert!(r.follower_cast(&mut w, dante, None, Duration::from_secs(2)));
    r.advance_follower_casts(&mut w, Duration::from_secs(3));
    assert_eq!(spells(&w)[1]["target"], json!(Subject::Mobile(virgil)));

    w.update_ability_time(32);
    w.cache.inventory.character.health_damage = 12;
    assert!(r.follower_cast(&mut w, dante, None, Duration::from_secs(4)));
    w.cache.player.as_mut().unwrap().relocate((70270, 92108));
    let before = r
        .follower_statistics(&w, &dante.key())
        .unwrap()
        .current_fatigue;
    r.advance_follower_casts(&mut w, Duration::from_secs(5));
    assert_eq!(spells(&w).len(), 2);
    assert_eq!(
        r.follower_statistics(&w, &dante.key())
            .unwrap()
            .current_fatigue,
        before
    );
    assert_eq!(
        w.combat_report()["history"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["event"],
        "spell_interrupted"
    );
    // Interrupt a new goal by downing its caster on each side of the marker.
    w.cache.player.as_mut().unwrap().relocate((70135, 92108));
    for (begin, chan) in [(false, Channel::Fatigue), (true, Channel::Normal)] {
        let start = Duration::from_secs(if begin { 10 } else { 6 });
        w.update_ability_time(clock.game_second(start));
        assert!(r.follower_cast(&mut w, dante, None, start));
        if begin {
            r.advance_follower_casts(&mut w, start + Duration::from_millis(210));
        }
        let pc = w.character_statistics().current_health;
        let mut caster = r
            .target(&w, Aim::Object(w.actor_order(dante).unwrap()))
            .unwrap();
        w.cache.inventory.change_vitals(&mut caster, chan, 200);
        r.advance_follower_casts(&mut w, start + Duration::from_millis(250));
        let report = w.combat_report();
        let interrupted = report["history"].as_array().unwrap().last().unwrap();
        assert_eq!(interrupted["event"], "spell_interrupted");
        assert_eq!(interrupted["committed"], begin);
        assert_eq!(spells(&w).len(), 2 + usize::from(begin));
        assert_eq!(w.character_statistics().current_health, pc);
        w.cache.inventory.change_vitals(&mut caster, chan, -200);
    }
}

#[test]
#[ignore = "requires installed Virgil and Crash Site creatures"]
fn installed_follower_combat_cast_modes_and_save() {
    let tile = (92960, 82595);
    let (mut fixture, _) = campaign_at(tile, None);
    let virgil = actors(&fixture, Event::Dialogue, 1324)[0];
    recruit(&mut fixture, virgil);
    fixture.cache.inventory.character.health_damage = 28;
    for (turn_based, fast_turn_based) in [(false, false), (true, false), (true, true)] {
        let (mut w, mut r) = campaign_at(tile, Some(&fixture));
        w.set_combat_mode(combat::CombatMode {
            turn_based,
            fast_turn_based,
        });
        let foe = w
            .cache
            .active_actors
            .iter()
            .filter_map(|(&key, &id)| {
                let at = w.cache.npc(key)?.1;
                let distance = at.0.abs_diff(tile.0).max(at.1.abs_diff(tile.1));
                (id != virgil && r.follower_statistics(&w, &id.key())?.current_health > 0)
                    .then_some((distance, id))
            })
            .min_by_key(|(distance, _)| distance.abs_diff(12))
            .expect("living Crash Site opponent");
        let (distance, foe) = foe;
        if !(4..=24).contains(&distance) {
            let key = w.actor_order(foe).unwrap();
            let from = w.cache.npc(key).unwrap().1;
            r.place_actor_facing(&mut w, foe, key, from, (tile.0 + 12, tile.1), 0)
                .unwrap();
        }
        r.engage(&mut w, virgil, true, Some(virgil)).unwrap();
        r.engage(&mut w, foe, false, Some(virgil)).unwrap();
        let ap = w.combat_report()["ap"].as_i64().unwrap();
        assert!(r.follower_cast(&mut w, virgil, Some(foe), Duration::ZERO));
        let during = w.combat_report();
        assert_eq!(
            during["ap"].as_i64().unwrap(),
            ap - if turn_based { 4 } else { 0 }
        );
        r.tick_combat(&mut w, Duration::from_millis(80));
        assert_eq!(w.combat_report()["casts"].as_array().unwrap().len(), 1);
        assert_eq!(
            w.combat_report()["ap"],
            during["ap"],
            "{}",
            w.combat_report()
        );
        w.advance_effects(Duration::from_millis(100));
        // A fresh world has a new presentation clock. Resume the unpaid marker.
        let (mut w, mut r) = campaign_at(tile, Some(&w));
        r.advance_follower_casts(&mut w, Duration::ZERO);
        assert!(spells(&w).is_empty());
        r.advance_follower_casts(&mut w, Duration::from_millis(110));
        assert_eq!(spells(&w).len(), 1);
        assert_eq!(spells(&w)[0]["ap_spent"], if turn_based { 4 } else { 0 });
        assert_eq!(w.combat_report()["ap"], during["ap"]);
        w.advance_effects(Duration::from_millis(110));
        let hp = w.character_statistics().current_health;
        let ft = r
            .follower_statistics(&w, &virgil.key())
            .unwrap()
            .current_fatigue;
        let (mut w, mut r) = campaign_at(tile, Some(&w));
        r.advance_follower_casts(&mut w, Duration::ZERO);
        r.advance_follower_casts(&mut w, Duration::from_secs(1));
        assert!(spells(&w).is_empty());
        assert_eq!(w.character_statistics().current_health, hp);
        assert_eq!(
            r.follower_statistics(&w, &virgil.key())
                .unwrap()
                .current_fatigue,
            ft
        );
        assert!(w.combat_report()["casts"].as_array().unwrap().is_empty());
    }
}
