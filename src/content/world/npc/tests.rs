use super::*;
use crate::content::quest::Status;
use crate::content::save;
use crate::sector::objects::OriginalId;

fn magnus_scene() -> (InteractiveWorld, InventoryReader, String) {
    let s = save::Store::user()
        .unwrap()
        .load("000000000000000018f1c70fe6e8dd55000aeba700000000")
        .unwrap();
    let (w, reader) = restored_scene(
        &s.map,
        Some(s.tile),
        Some((&s.objects, &s.doors[&s.map], &s.scripts)),
    );
    let magnus = actors(&w, Event::Dialogue, 1046)[0].key();
    (w, reader, magnus)
}

#[test]
#[ignore = "requires installed UAP and an isolated pre-recruitment magnus save"]
fn installed_m158_voiced_script_handoff() {
    let (mut w, mut reader, magnus) = magnus_scene();
    reader.talk_to_actor(&mut w, &magnus).unwrap();
    reply(&mut reader, &mut w, 7);
    w.take_sounds().for_each(drop);
    // Supply the result of a nested SAT_DIALOG with a voiced attachment.
    // The railway scripts exercise the actual SCR handoff with silent lines.
    let mut scripts = w.script_state().clone();
    let pending = scripts.speeches.len();
    scripts
        .replacements
        .entry(magnus.clone())
        .or_default()
        .insert(Event::Dialogue, 1868);
    scripts.speeches.push(crate::content::script::Speech {
        owner: magnus,
        script: Some(1868),
        statement: 0,
        line: 11001,
        dialogue: true,
    });
    let session = w.dialogue.take().unwrap();
    let balance = w.inventory_counters()[0];
    reader.publish_dialogue(&mut w, session, scripts, balance, pending, false);
    let next = w.conversation().unwrap();
    assert_eq!((next.script_id(), next.turn.line), (1868, 11001));
    assert!(
        w.take_sounds()
            .filter_map(|s| match s {
                SoundEvent::Dialogue(clip) => Some(clip),
                _ => None,
            })
            .eq([Some("sound/speech/01868/v15_m.mp3".to_owned())])
    );
    assert!(!reader.present_script_speech(&mut w));
}

#[test]
#[ignore = "requires installed UAP and an isolated pre-recruitment magnus save"]
fn installed_m158_magnus_voice_and_farewell() {
    let (mut w, mut reader, magnus) = magnus_scene();
    reader.talk_to_actor(&mut w, &magnus).unwrap();
    let voices = |w: &mut InteractiveWorld| {
        w.take_sounds()
            .filter_map(|s| match s {
                SoundEvent::Dialogue(clip) => Some(clip),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let turn = &w.conversation().unwrap().turn;
    assert_eq!(
        (turn.line, turn.speech_script, turn.speech_id),
        (1, Some(1868), Some(15))
    );
    assert!(turn.text.starts_with("What?  You're bothering me"));
    assert_eq!(
        voices(&mut w),
        [Some("sound/speech/01868/v15_m.mp3".to_owned())]
    );
    w.escape_dialogue(false);
    assert!(w.conversation().is_some() && voices(&mut w).is_empty());
    reply(&mut reader, &mut w, 7);
    let turn = &w.conversation().unwrap().turn;
    assert_eq!(
        (turn.line, turn.speech_script, turn.speech_id),
        (252, Some(1046), Some(51))
    );
    assert_eq!(
        voices(&mut w),
        [Some("sound/speech/01046/v51_m.mp3".to_owned())]
    );
    let anchor = w.dialogue_anchor().unwrap();
    w.ability_feedback("Independent message".into());
    reply(&mut reader, &mut w, 255);
    assert!(w.conversation().is_none());
    let (target, line, text) = w
        .farewell()
        .unwrap_or_else(|| panic!("pending speech: {:?}", w.script_state().speeches));
    assert_eq!((target, line), (magnus.as_str(), 277));
    assert!(text.ends_with("Goodbye and good riddance."));
    assert_eq!(w.dialogue_anchor(), Some(anchor));
    assert_eq!(w.ability_message(), "Independent message");
    assert_eq!(
        voices(&mut w),
        [Some("sound/speech/01046/v54_m.mp3".to_owned())]
    );
    assert!(!reader.present_script_speech(&mut w));
    w.advance_effects(Duration::from_millis(5999));
    assert!(w.farewell().is_some());
    assert!(w.advance_effects(Duration::from_secs(6)));
    assert!(w.farewell().is_none() && voices(&mut w).is_empty());
}

pub(in crate::content::world) fn campaign_at(
    tile: Tile,
    save: Option<&InteractiveWorld>,
) -> (InteractiveWorld, InventoryReader) {
    scene_at("5000", Some(tile), save)
}

pub(in crate::content::world) fn scene_at(
    map: &str,
    tile: Option<Tile>,
    save: Option<&InteractiveWorld>,
) -> (InteractiveWorld, InventoryReader) {
    let saved = save.map(|world| {
        (
            serde_json::from_slice(&serde_json::to_vec(&world.save_objects()).unwrap()).unwrap(),
            world.door_states().for_save(),
            serde_json::from_slice(&serde_json::to_vec(world.script_state()).unwrap()).unwrap(),
        )
    });
    restored_scene(map, tile, saved.as_ref().map(|(o, d, s)| (o, d, s)))
}

pub(in crate::content::world) fn restored_scene(
    map: &str,
    tile: Option<Tile>,
    saved: Option<(&Objects, &SavedDoors, &State)>,
) -> (InteractiveWorld, InventoryReader) {
    let (mut world, camera, reader) = prepared_scene(map, tile, saved);
    if saved.is_some() {
        world.start_placed_player().unwrap();
    } else {
        world.start_player().unwrap();
    }
    world.prepare(&camera, (1280, 720), (0, 0)).unwrap();
    (world, reader)
}

pub(in crate::content::world) fn prepared_scene(
    map: &str,
    tile: Option<Tile>,
    saved: Option<(&Objects, &SavedDoors, &State)>,
) -> (InteractiveWorld, Camera, InventoryReader) {
    prepare_player(map, tile, saved, None)
}

pub(in crate::content::world) fn prepare_player(
    map: &str,
    tile: Option<Tile>,
    saved: Option<(&Objects, &SavedDoors, &State)>,
    build: Option<&CreationBuild>,
) -> (InteractiveWorld, Camera, InventoryReader) {
    let game = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
    let open = || Vfs::from_game(&game, crate::vfs::Policy::Ce).unwrap();
    let mut vfs = open();
    let catalog = crate::content::maps::Catalog::load(&mut vfs).unwrap();
    let map = catalog.find(map).unwrap();
    let tile = tile.unwrap_or(map.map_list_center);
    let region = map.files(&mut vfs).unwrap().bounds();
    let camera = region.camera(tile).unwrap();
    let size = (1280, 720);
    let stream = WorldStream::new(vfs, map.directory.clone(), region, tile).unwrap();
    let stream = if let Some((objects, doors, _)) = saved {
        stream.with_saved_player(DoorStates::from_save(doors).unwrap(), objects, &catalog)
    } else if let Some(build) = build {
        stream.with_creation(build)
    } else {
        stream.with_player()
    };
    let mut stream = stream.unwrap().with_lighting(12).unwrap();
    stream.prepare(&camera, size).unwrap();
    let mut world = stream.into_interactive(|| {}, false).unwrap();
    if let Some((_, _, scripts)) = saved {
        world.restore_script_state(scripts.clone());
    }
    (world, camera, InventoryReader::new(open()))
}

pub(in crate::content::world) fn actors(
    world: &InteractiveWorld,
    event: Event,
    number: i32,
) -> Vec<OriginalId> {
    world
        .cache
        .ordered
        .iter()
        .filter_map(|row| {
            let (resident, _) = world.cache.npc(row.key)?;
            let obj = resident.instance();
            let fields =
                mobile::population::Effective::new(&obj, resident.prototype.as_deref()).appearance;
            let script = match event {
                Event::Dying => fields.dying.map(|(s, _)| s),
                Event::Dialogue => fields.dialog_script,
                _ => unreachable!(),
            };
            (script == Some(number)).then_some(resident.id)
        })
        .collect()
}

pub(in crate::content::world) fn reply(
    reader: &mut InventoryReader,
    world: &mut InteractiveWorld,
    id: i32,
) {
    let session = world.conversation().unwrap();
    let index = session
        .turn
        .responses
        .iter()
        .position(|r| r.id == Some(id) && r.available)
        .unwrap_or_else(|| panic!("response {id} unavailable: {}", world.dialogue_diagnostic()));
    assert!(
        reader.choose_dialogue_response(world, index),
        "{}",
        world.dialogue_diagnostic()
    );
}

pub(in crate::content::world) fn nearest_script_tile(
    world: &InteractiveWorld,
    script: i32,
    near: Tile,
) -> Tile {
    world
        .cache
        .entries
        .values()
        .flat_map(|(s, _)| {
            s.tile_scripts.iter().filter_map(|(&local, &(number, _))| {
                let c = Coordinates::from_id(s.report.id)?;
                (number == script).then(|| {
                    (
                        c.x * 64 + u32::from(local % 64),
                        c.y * 64 + u32::from(local / 64),
                    )
                })
            })
        })
        .min_by_key(|t| t.0.abs_diff(near.0) + t.1.abs_diff(near.1))
        .unwrap()
}

#[test]
#[ignore = "requires installed Shrouded Hills guards, SCRs and training dialogue"]
fn installed_guard_training_uses_the_speakers_area_and_authored_services() {
    use crate::developer::PlayerCommand;
    for (tile, script, offer, skills) in [
        ((90219, 84158), 1934, 12, &[1, 2, 3, 7][..]),
        ((90253, 84160), 2877, 14, &[0, 6][..]),
    ] {
        let (mut w, mut reader) = campaign_at(tile, None);
        let id = actors(&w, Event::Dialogue, script)
            .into_iter()
            .find(|id| {
                let key = w.active_npc(&id.key()).unwrap();
                in_range(tile, w.cache.npc(key).unwrap().1)
            })
            .expect("nearby trainer");
        w.player_command(&mut reader.vfs, PlayerCommand::AddGold(500))
            .unwrap();
        for &skill in skills {
            w.player_command(&mut reader.vfs, PlayerCommand::BuySkill(skill.to_string()))
                .unwrap();
        }
        let key = w.active_npc(&id.key()).unwrap();
        assert!(w.cache.interactable(key));
        w.approach_interaction(key, false);
        w.advance_player(Duration::ZERO, None);
        reader.start_npc_interaction(&mut w).unwrap().unwrap();
        assert_eq!(w.conversation().unwrap().turn.line, 1);
        reply(&mut reader, &mut w, 2);
        reply(&mut reader, &mut w, offer);
        let offers = &w.conversation().unwrap().turn.responses;
        assert_eq!(offers.len(), skills.len() + 1);
        for (response, &index) in offers.iter().zip(skills) {
            assert_eq!(response.text, w.progression_rules().skills[index]);
        }
        let repeat_offer = if script == 1934 { 23 } else { 20 };
        for (index, &skill) in skills.iter().enumerate() {
            let gold = w.inventory_counters()[0];
            assert!(reader.choose_dialogue_response(&mut w, index));
            assert_eq!(w.character_statistics().skills[skill].training, 0);
            assert_eq!(w.inventory_counters()[0], gold);
            assert!(
                reader.choose_dialogue_response(&mut w, 0),
                "{}",
                w.dialogue_diagnostic()
            );
            assert_eq!(w.character_statistics().skills[skill].training, 1);
            assert!(w.inventory_counters()[0] < gold);
            assert!(reader.choose_dialogue_response(&mut w, 0));
            reply(&mut reader, &mut w, repeat_offer);
        }
        let gold = w.inventory_counters()[0];
        assert!(reader.choose_dialogue_response(&mut w, 0));
        assert_eq!(w.conversation().unwrap().turn.responses.len(), 1);
        assert!(reader.choose_dialogue_response(&mut w, 0));
        assert_eq!(w.inventory_counters()[0], gold);
        let (restored, _) = campaign_at(tile, Some(&w));
        assert!(
            skills
                .iter()
                .all(|&i| restored.character_statistics().skills[i].training == 1)
        );
        assert_eq!(restored.inventory_counters()[0], w.inventory_counters()[0]);
    }
}

#[test]
#[ignore = "requires installed Doc Roberts and bank encounter"]
fn installed_doctor_reaches_bank_joins_and_collects_reward() {
    let (mut w, mut reader) = campaign_at((90209, 84148), None);
    let doc = actors(&w, Event::Dialogue, 1280)[0];
    reader.talk_to_actor(&mut w, &doc.key()).unwrap();
    for id in [2, 53, 58, 64, 79, 93, 108, 113] {
        reply(&mut reader, &mut w, id);
    }
    assert!(w.cache.scripts.global_flag(2107));
    // Keep both the NPC's route and the rendezvous in the active scene.
    let (mut bank, _) = campaign_at((90240, 84184), None);
    bank.inherit_object_state(&mut w);
    let mut w = bank;
    for second in 1..=100 {
        reader.tick_combat(&mut w, Duration::from_secs(second));
        reader.tick_tile_scripts(&mut w);
        if w.cache.scripts.global_flag(2288)
            && !w.cache.scripts.walk_targets.contains_key(&doc.key())
        {
            break;
        }
    }
    assert_eq!(
        w.cache.npc(w.active_npc(&doc.key()).unwrap()).unwrap().1,
        (90240, 84183),
        "goals {:?}, combat {}, events {}",
        w.cache.scripts.walk_targets,
        w.combat_report(),
        w.heartbeat_report()
    );
    reader.talk_to_actor(&mut w, &doc.key()).unwrap();
    reply(&mut reader, &mut w, 153);
    assert!(w.cache.scripts.followers[&doc.key()].forced);
    assert_eq!(
        w.cache.scripts.quests.status(1060, false),
        Some(Status::Accepted)
    );
    assert!(w.logbook_notice());
    reply(&mut reader, &mut w, 266);
    let doc_key = w.active_npc(&doc.key()).unwrap();
    let armed = w.combat_ready();
    assert!(w.attack_actor(&doc.key()).is_err());
    assert_eq!(w.combat_ready(), armed);
    if !w.combat_ready() {
        w.toggle_combat();
    }
    assert!(!w.can_attack(doc_key));
    assert!(w.combat_click(doc_key));
    assert!(w.attack_actor(&doc.key()).is_err());
    w.set_force_attack(true);
    assert!(w.can_attack(doc_key));
    w.set_force_attack(false);
    let placed: Vec<_> = w
        .cache
        .active
        .iter()
        .flat_map(|sector| &w.cache.entries[sector].0.mobiles)
        .filter(|r| {
            r.initially_off
                && mobile::population::Effective::new(&r.instance(), r.prototype.as_deref())
                    .appearance
                    .dying
                    .is_some_and(|(script, _)| script == 1323)
        })
        .map(|r| (r.id, r.tile.unwrap()))
        .collect();
    assert_eq!(placed.len(), 3);
    for &(id, tile) in &placed {
        assert!(w.actor_order(id).is_none());
        assert!(w.attack_actor(&id.key()).is_err());
        assert!(w.debug_collision(tile).unwrap().standable);
    }
    let scripted_tile = nearest_script_tile(&w, 1303, (90242, 84184));
    w.cache.player.as_mut().unwrap().relocate(scripted_tile);
    w.cache.enter_script_tile(scripted_tile, Actor::Player);
    reader.tick_tile_scripts(&mut w);
    assert!(w.cache.scripts.global_flag(2124));
    reader.tick_heartbeats(&mut w, Duration::from_secs(101), (1280, 720));
    let robbers = actors(&w, Event::Dying, 1323);
    assert_eq!(robbers.len(), 3, "{}", w.heartbeat_report());
    for &(id, tile) in &placed {
        assert!(w.active_npc(&id.key()).is_ok());
        assert!(!w.debug_collision(tile).unwrap().standable);
    }
    w.attack_actor(&robbers[0].key()).unwrap();
    reader.tick_combat(&mut w, Duration::from_secs(102));
    assert_eq!(
        w.combat_report()["target"],
        robbers[0].key(),
        "{}",
        w.combat_report()
    );
    assert!(
        w.combat_report()["participants"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["ally"] == true && p["actor"] == json!(doc)),
        "{}",
        w.combat_report()
    );
    for robber in robbers {
        reader
            .script_kill(&mut w, robber, Duration::from_secs(103))
            .unwrap();
    }
    assert!(w.cache.scripts.global_flag(2108));
    assert!(!w.cache.scripts.has_reputation(1049));
    w.set_quest_time(35, 18);
    for second in 104..=120 {
        reader.tick_combat(&mut w, Duration::from_secs(second));
        reader.tick_heartbeats(&mut w, Duration::from_secs(second), (1280, 720));
        if w.conversation().is_some() {
            break;
        }
    }
    assert!(
        !w.cache.scripts.following(&doc.key()),
        "{}",
        w.heartbeat_report()
    );
    assert_eq!(w.conversation().unwrap().turn.line, 186);
    assert!(w.logbook_notice());
    reply(&mut reader, &mut w, 189);
    reply(&mut reader, &mut w, 192);
    assert_eq!(
        w.cache.scripts.quests.status(1060, false),
        Some(Status::Completed)
    );
    assert!(w.cache.scripts.has_reputation(1049));
    let (w, mut reader) = campaign_at((90240, 84184), Some(&w));
    let entries: Vec<_> = w.reputation_entries().collect();
    assert_eq!(entries.len(), 1);
    assert_eq!((entries[0].0, entries[0].1), (1049, Some(35 * 60 + 18)));
    assert!(entries[0].2.unwrap().starts_with("Hero of Shrouded Hills."));
    let reward = "2:0641df77fe12d4118f1d00e02920220c";
    let inv = w.inspect_inventory(&mut reader.vfs, "player").unwrap();
    assert!(
        inv["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == reward)
    );
    assert!(w.cache.scripts.detached[reward].contains(&Event::InsertItem));
}

#[test]
#[ignore = "requires installed Shrouded Hills guard and AI packet"]
fn installed_stationary_guard_rescans_after_personal_reaction_changes() {
    use crate::content::script::{Interaction, Transfer};

    let (mut w, mut reader) = campaign_at((90219, 84158), None);
    let guard = actors(&w, Event::Dialogue, 1934)[0];
    let before = w.npc_reaction(&guard.key()).unwrap();
    let tile = w.cache.npc(w.active_npc(&guard.key()).unwrap()).unwrap().1;
    w.cache.player.as_mut().unwrap().relocate(tile);
    reader.tick_combat(&mut w, Duration::from_secs(1));
    assert!(
        w.combat_report()["participants"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // Commit the same personal-reaction operation used by SCR and DLG.
    // Neither the player's tile nor their reputation changes between scans.
    let mut staged = w.cache.scripts.clone();
    staged.interaction = Some(Interaction {
        operations: vec![Transfer::Reaction(-100)],
        ..Interaction::default()
    });
    w.commit_script_inventory(&mut reader.vfs, &guard.key(), &mut staged)
        .unwrap();
    w.cache.scripts = staged;
    assert_eq!(w.npc_reaction(&guard.key()), Some(before - 100));
    reader.tick_combat(&mut w, Duration::from_secs(2));
    assert!(
        w.combat_report()["participants"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["actor"] == json!(guard) && p["ally"] == false)
    );
}

#[test]
#[ignore = "requires installed Shrouded Hills guard and Medallion of Beauty"]
fn installed_npc_reaction_tracks_beauty_and_equipment_between_conversations() {
    use crate::{
        content::character::EquipmentSlot, developer::PlayerCommand,
        prototype::SerializedPrototypeId,
    };

    let (mut w, mut reader) = campaign_at((90219, 84158), None);
    let guard = actors(&w, Event::Dialogue, 1934)[0].key();
    w.cache.hover = Some(w.active_npc(&guard).unwrap());
    let base = w.npc_reaction(&guard).unwrap();
    let detail = |w: &InteractiveWorld, score| {
        format!(
            "Reaction: {score} ({})",
            w.progression_rules().reaction_name(score)
        )
    };
    assert_eq!(
        reader.examined_npc(&mut w).unwrap().detail,
        detail(&w, base)
    );
    for (low, high, label) in [
        (-500, 0, "Hatred"),
        (1, 20, "Dislike"),
        (21, 40, "Suspicious"),
        (41, 60, "Neutral"),
        (61, 80, "Courteous"),
        (81, 100, "Amiable"),
        (101, 197, "Love"),
    ] {
        assert_eq!(w.progression_rules().reaction_name(low), label);
        assert_eq!(w.progression_rules().reaction_name(high), label);
    }
    let initial = w.character_statistics().reaction_modifier;
    w.player_command(&mut reader.vfs, PlayerCommand::SetStat("BE".into(), 16))
        .unwrap();
    let beautiful = w.character_statistics().reaction_modifier;
    assert!(beautiful > initial);
    let expected = base + beautiful - initial;
    assert_eq!(w.npc_reaction(&guard), Some(expected));
    assert_eq!(
        reader.examined_npc(&mut w).unwrap().detail,
        detail(&w, expected)
    );

    let grant = w
        .player_command(
            &mut reader.vfs,
            PlayerCommand::AddItem(SerializedPrototypeId(8180), 1),
        )
        .unwrap();
    reader
        .change_equipment(
            &mut w,
            EquipmentSlot::Medallion,
            grant["items"][0].as_str(),
            None,
        )
        .unwrap();
    let worn = w.character_statistics().reaction_modifier;
    assert!(worn > beautiful);
    assert_eq!(w.npc_reaction(&guard), Some(base + worn - initial));
    assert_eq!(
        reader.examined_npc(&mut w).unwrap().detail,
        detail(&w, base + worn - initial)
    );
    reader
        .change_equipment(&mut w, EquipmentSlot::Medallion, None, None)
        .unwrap();
    assert_eq!(w.npc_reaction(&guard), Some(expected));
    assert_eq!(
        reader.examined_npc(&mut w).unwrap().detail,
        detail(&w, expected)
    );
    w.cache.inventory.character.spell_flags |= 0x80;
    assert!(
        reader
            .examined_npc(&mut w)
            .unwrap()
            .detail
            .starts_with("Alignment: ")
    );
    w.cache.inventory.character.critter_flags |= 1;
    assert_eq!(
        reader.examined_npc(&mut w).unwrap().detail,
        "Prowling state"
    );
    reader
        .script_kill(
            &mut w,
            OriginalId::parse_key(&guard).unwrap(),
            Duration::ZERO,
        )
        .unwrap();
    let corpse = reader.examined_npc(&mut w).unwrap();
    assert!(corpse.dead && corpse.level.is_empty() && corpse.vitals.is_none());
    assert_eq!(corpse.detail, "Dead");
    w.cache.hover = None;
    assert!(reader.examined_npc(&mut w).is_none());
}

#[test]
#[ignore = "requires installed Dernholm castle, Praetor SCR and DLG"]
fn installed_praetor_greeting_and_refusal_use_live_dialogue_state() {
    let (mut castle, mut reader) = scene_at("5070", None, None);
    let king = actors(&castle, Event::Dialogue, 1000)[0].key();
    let key = castle.active_npc(&king).unwrap();
    let tile = castle.cache.npc(key).unwrap().1;
    castle.cache.player.as_mut().unwrap().relocate(tile);
    let before = castle.npc_reaction(&king).unwrap();

    castle.cache.inventory.character.spell_flags |= 0x40000;
    reader.talk_to_actor(&mut castle, &king).unwrap();
    assert!(castle.conversation().is_none());
    assert_eq!(castle.cache.scripts.speeches.last().unwrap().line, 165);
    assert_eq!(castle.npc_reaction(&king), Some(before - 5));
    castle.cache.inventory.character.spell_flags &= !0x40000;
    let (mut castle, mut reader) = scene_at("5070", Some(tile), Some(&castle));
    assert_eq!(castle.npc_reaction(&king), Some(before - 5));
    reader.talk_to_actor(&mut castle, &king).unwrap();
    // At 40 reaction or below the unacquainted greeting is line 244.
    assert!(before - 5 <= 40);
    assert_eq!(castle.conversation().unwrap().turn.line, 244);
}

#[test]
#[ignore = "requires installed bank teller, revolver and town NPCs"]
fn installed_bank_teller_reputation_depends_on_weapon_and_changes_local_reaction() {
    use crate::{
        content::character::EquipmentSlot, developer::PlayerCommand,
        prototype::SerializedPrototypeId,
    };
    let (mut w, mut reader) = campaign_at((90232, 84178), None);
    let teller = actors(&w, Event::Dialogue, 1279)[0];
    let key = w.active_npc(&teller.key()).unwrap();
    let at = w.cache.npc(key).unwrap().1;
    let guard = actors(&w, Event::Dialogue, 1934)[0];
    let guard_at = w.cache.npc(w.active_npc(&guard.key()).unwrap()).unwrap().1;
    w.cache.player.as_mut().unwrap().relocate(guard_at);
    reader.talk_to_actor(&mut w, &guard.key()).unwrap();
    let guard_base = w.conversation().unwrap().reaction().unwrap();
    assert_eq!(w.npc_reaction(&guard.key()), Some(guard_base));
    w.close_dialogue("cancelled");
    w.cache.player.as_mut().unwrap().relocate(at);
    // Mentioned quest enables the teller's hold-up response. An existing
    // Hero award exposes the explicit removal on her successful branch.
    w.cache
        .scripts
        .set_player_quest(1060, Status::Mentioned, || crate::content::quest::Origin {
            resource: "fixture".into(),
            mount: "fixture".into(),
            line: 0,
            object: "player".into(),
        })
        .unwrap();
    reader.talk_to_actor(&mut w, &teller.key()).unwrap();
    let base = w.conversation().unwrap().reaction().unwrap();
    reply(&mut reader, &mut w, 5);
    assert_eq!(w.conversation().unwrap().turn.line, 13);
    assert!(!w.cache.scripts.has_reputation(1050));
    reply(&mut reader, &mut w, 14);
    w.cache.scripts.set_reputation(1049, true);
    assert_eq!(w.npc_reaction(&guard.key()), Some(guard_base + 15));
    w.cache.player.as_mut().unwrap().relocate(guard_at);
    reader.talk_to_actor(&mut w, &guard.key()).unwrap();
    assert_eq!(w.conversation().unwrap().reaction(), Some(guard_base + 15));
    let guard_display = reader.examined_npc(&mut w).unwrap();
    assert_eq!(
        guard_display.detail,
        format!(
            "Reaction: {} ({})",
            guard_base + 15,
            w.progression_rules().reaction_name(guard_base + 15)
        )
    );
    w.close_dialogue("cancelled");
    w.cache.player.as_mut().unwrap().relocate(at);
    let grant = w
        .player_command(
            &mut reader.vfs,
            PlayerCommand::AddItem(SerializedPrototypeId(6053), 1),
        )
        .unwrap();
    reader
        .change_equipment(
            &mut w,
            EquipmentSlot::Weapon,
            grant["items"][0].as_str(),
            None,
        )
        .unwrap();
    reader.talk_to_actor(&mut w, &teller.key()).unwrap();
    // The teller's authored origin is 46. Being in the bank does not
    // make her eligible for an origin-1 reputation modifier.
    assert_eq!(w.conversation().unwrap().reaction(), Some(base));
    reply(&mut reader, &mut w, 5);
    assert_eq!(w.conversation().unwrap().turn.line, 10);
    assert_eq!(w.conversation().unwrap().reaction(), Some(base));
    assert!(!w.cache.scripts.has_reputation(1049));
    assert_eq!(w.npc_reaction(&teller.key()), Some(base));
    assert_eq!(w.npc_reaction(&guard.key()), Some(guard_base - 500));
    assert!(
        w.reputation_entries()
            .any(|(id, _, text)| id == 1050
                && text.unwrap().starts_with("Outlaw of Shrouded Hills."))
    );
    w.close_dialogue("cancelled");
    w.cache.player.as_mut().unwrap().relocate(guard_at);
    w.cache.hover = Some(w.active_npc(&guard.key()).unwrap());
    assert_eq!(
        reader.examined_npc(&mut w).unwrap().detail,
        format!("Reaction: {} (Hatred)", guard_base - 500)
    );
    assert!(
        reader
            .talk_to_actor(&mut w, &guard.key())
            .unwrap_err()
            .contains("hostile")
    );
    reader.tick_combat(&mut w, Duration::from_secs(5));
    assert!(
        w.combat_report()["participants"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["actor"] == json!(guard) && p["ally"] == false),
        "{}",
        w.combat_report()
    );
    let (mut other, _) = scene_at("5017", None, None);
    other.inherit_object_state(&mut w);
    assert_eq!(
        other
            .reputation_entries()
            .map(|(id, _, _)| id)
            .collect::<Vec<_>>(),
        [1050]
    );
}

#[test]
#[ignore = "requires installed Shrouded Hills actors and temple"]
fn installed_overdue_corpse_only_runs_in_its_active_scene() {
    let tile = (90226, 84154);
    let (mut town, mut reader) = campaign_at(tile, None);
    let victim = actors(&town, Event::Dialogue, 1040)[0];
    let key = town.active_npc(&victim.key()).unwrap();
    let source = town.cache.npc(key).unwrap().1;
    assert!(town.cache.shadows.contains_key(&key));
    town.relocate_actor(victim, Some(key), source, (source.0 + 1, source.1));
    town.cache.activate(&town.cache.active.clone());
    town.cache.scripts.walk_targets.insert(victim.key(), source);
    reader
        .script_kill(&mut town, victim, Duration::ZERO)
        .unwrap();
    let (mut church, _) = scene_at("5017", None, None);
    church.inherit_object_state(&mut town);
    assert!(
        church
            .cache
            .shadows
            .values()
            .all(|s| s.actor != Some(victim))
    );
    church.update_ability_time(86400);
    assert!(church.due_bodies().is_empty());
    reader.tick_combat(&mut church, Duration::from_secs(1));

    // A different sector of the same outdoor map must also leave the deadline intact.
    let (mut tarant, _) = campaign_at((62136, 65665), None);
    tarant.inherit_object_state(&mut church);
    tarant.update_ability_time(86401);
    assert!(tarant.due_bodies().is_empty());
    reader.tick_combat(&mut tarant, Duration::from_secs(2));

    // Restore persisted object state in the original sector and dispatch the overdue event once.
    let (mut town, mut reader) = campaign_at(tile, Some(&tarant));
    town.update_ability_time(86402);
    let key = town.active_npc(&victim.key()).unwrap();
    assert_eq!(
        town.due_bodies(),
        [(victim, town.cache.npc(key).unwrap().1)]
    );
    reader.tick_combat(&mut town, Duration::from_secs(3));
    assert!(town.due_bodies().is_empty(), "{}", town.combat_report());
    assert!(town.actor_order(victim).is_none());
    assert!(!town.script_state().walk_targets.contains_key(&victim.key()));
    assert!(town.cache.inventory.displaced_actor(victim).is_none());
    assert!(town.cache.shadows.values().all(|s| s.actor != Some(victim)));
}

#[test]
#[ignore = "requires installed Tarant actors and Crash Site passenger scripts"]
fn installed_off_actors_follow_script_state_across_placements() {
    let (mut tarant, _) = campaign_at((62136, 65665), None);
    let id = OriginalId::parse_key("2:fc77bdc01838d4118f1d00e02920220c").unwrap();
    let source = (62122, 65647);
    assert!(tarant.actor_order(id).is_none());
    assert!(tarant.debug_collision(source).unwrap().standable);
    assert!(tarant.attack_actor(&id.key()).is_err());
    // Load an activation override, then move the actor outside its original sector.
    let mut activated = tarant.script_state().clone();
    activated.switched_off.insert(id.key());
    tarant.restore_script_state(activated);
    let key = tarant.active_npc(&id.key()).unwrap();
    assert!(tarant.cache.shadows.contains_key(&key));
    assert!(!tarant.debug_collision(source).unwrap().standable);
    let destination = (90226, 84154);
    tarant.relocate_actor(id, Some(key), source, destination);
    let (mut town, _) = campaign_at((90223, 84177), Some(&tarant));
    assert!(town.active_npc(&id.key()).is_ok());
    assert!(
        town.cache
            .shadows
            .contains_key(&town.actor_order(id).unwrap())
    );
    assert!(!town.debug_collision(destination).unwrap().standable);
    let mut off = town.script_state().clone();
    off.switched_off.remove(&id.key());
    town.restore_script_state(off);
    assert!(town.actor_order(id).is_none());
    assert!(town.cache.shadows.values().all(|s| s.actor != Some(id)));
    assert!(town.attack_actor(&id.key()).is_err());
    assert!(town.debug_collision(destination).unwrap().standable);

    // Crash Site passengers take their authored toggle-and-detach branch under GF2350.
    let (mut crash, mut reader) = campaign_at((92960, 82595), None);
    let actors: Vec<_> = crash
        .cache
        .active_actors
        .iter()
        .filter_map(|(&key, &id)| {
            let (r, tile) = crash.cache.npc(key)?;
            let props = mobile::population::Effective::new(&r.instance(), r.prototype.as_deref());
            props
                .appearance
                .heartbeat?
                .iter()
                .any(|&(s, _)| s == 1781)
                .then_some((id, tile))
        })
        .collect();
    assert!(!actors.is_empty());
    crash.cache.scripts.set_global_flag(2350).unwrap();
    reader.tick_heartbeats(&mut crash, Duration::ZERO, (1280, 720));
    for (id, _) in actors {
        assert!(crash.cache.scripts.switched_off.contains(&id.key()));
        assert!(crash.actor_order(id).is_none());
        assert!(crash.cache.shadows.values().all(|s| s.actor != Some(id)));
        assert!(crash.attack_actor(&id.key()).is_err());
    }
}

#[test]
#[ignore = "requires installed Ristezze and original inventory"]
fn installed_corpse_inventory_survives_process_restart_and_decays_once() {
    // The writer exits before the reader opens its native save. Both use an isolated store.
    let stage = std::env::var("ARCANUM_TEST_CORPSE_STAGE");
    if stage.is_err() {
        let dir = std::env::temp_dir().join(format!("arcanum-corpse-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        for stage in ["save", "resume"] {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--ignored",
                    "--exact",
                    std::thread::current().name().unwrap(),
                ])
                .env("XDG_DATA_HOME", &dir)
                .env("ARCANUM_TEST_CORPSE_STAGE", stage)
                .status()
                .unwrap();
            assert!(status.success(), "{stage}");
        }
        std::fs::remove_dir_all(dir).unwrap();
        return;
    }
    let tile = (90226, 84154);
    let store = save::Store::user().unwrap();
    if stage.unwrap() == "save" {
        let (mut town, mut reader) = campaign_at(tile, None);
        let victim = actors(&town, Event::Dialogue, 1040)[0];
        town.update_ability_time(3600);
        reader
            .script_kill(&mut town, victim, Duration::ZERO)
            .unwrap();
        // The fall is still upright. Its last frame is the CE flat corpse.
        let key = town.actor_order(victim).unwrap();
        assert!(town.cache.shadows.contains_key(&key));
        assert!(!town.cache.inventory.flat_corpse(victim, Duration::ZERO));
        assert!(
            town.cache
                .inventory
                .flat_corpse(victim, Duration::from_secs(8))
        );
        assert!(
            town.debug_actor_shadow(victim, Duration::from_secs(8))
                .is_none()
        );
        town.update_ability_time(86400);
        assert!(town.due_bodies().is_empty());
        let state = save::State {
            map: town.map.clone(),
            tile,
            facing: 0,
            camera_offset: None,
            clock: (24, 0),
            doors: BTreeMap::from([(town.map.clone(), town.door_states().for_save())]),
            scripts: town.script_state().clone(),
            objects: town.save_objects(),
            discovered: Default::default(),
            explored: Default::default(),
            town_notes: Default::default(),
            interrupted_travel: None,
        };
        store
            .quicksave(
                save::Metadata {
                    name: "Corpse".into(),
                    location: town.map.clone(),
                    hours: 24,
                    saved_at_ms: 0,
                },
                &state,
                &[],
            )
            .unwrap();
        return;
    }
    let state = store.load("auto").unwrap();
    let (mut town, mut reader) = restored_scene(
        &state.map,
        Some(state.tile),
        Some((&state.objects, &state.doors[&state.map], &state.scripts)),
    );
    let victim = actors(&town, Event::Dialogue, 1040)[0];
    town.update_ability_time(state.clock.0 * 3600);
    assert!(town.due_bodies().is_empty());
    town.update_ability_time(89999);
    assert!(town.due_bodies().is_empty());
    let inventory = town
        .inspect_inventory(&mut reader.vfs, &victim.key())
        .unwrap();
    let key = inventory["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["category"] == "key")
        .unwrap()["id"]
        .as_str()
        .unwrap();
    assert_eq!(
        town.inspect_item_owner(&mut reader.vfs, key).unwrap()["current"]["id"],
        victim.key()
    );
    town.update_ability_time(90000);
    assert_eq!(town.due_bodies().len(), 1);
    reader.tick_combat(&mut town, Duration::from_secs(2));
    assert!(town.actor_order(victim).is_none());
    assert!(town.cache.shadows.values().all(|s| s.actor != Some(victim)));
    assert!(town.due_bodies().is_empty());
    let owner = town.inspect_item_owner(&mut reader.vfs, key).unwrap()["current"].clone();
    assert_eq!(owner["kind"], "container", "{owner}");
    let pile = owner["id"].as_str().unwrap();
    let items = town.inspect_inventory(&mut reader.vfs, pile).unwrap()["items"].clone();
    // Every original carried or worn identity is either in the pile or explicitly retired.
    for item in inventory["items"].as_array().unwrap().iter().chain(
        inventory["equipment"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| !i.is_null()),
    ) {
        let id = item["id"].as_str().unwrap();
        let after = town.inspect_item_owner(&mut reader.vfs, id).unwrap();
        assert_eq!(after["prototype"], item["prototype"]);
        assert!(
            after["current"] == owner || after["current"]["kind"] == "restocked",
            "{after}"
        );
    }
    let snapshot = serde_json::to_value(town.save_objects()).unwrap();
    let timed_items: Vec<OriginalId> = snapshot["decay"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| {
            assert_eq!(t[1], 90000 + 172800);
            serde_json::from_value(t[0].clone()).unwrap()
        })
        .collect();
    assert!(timed_items.iter().any(|id| id.key() != key));
    assert_eq!(
        items
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["id"] == key)
            .count(),
        1
    );
    let (mut town, mut reader) = campaign_at(tile, Some(&town));
    town.update_ability_time(90001);
    reader.tick_combat(&mut town, Duration::from_secs(3));
    assert!(town.active_npc(&victim.key()).is_err());
    assert!(town.cache.shadows.values().all(|s| s.actor != Some(victim)));
    assert!(town.due_bodies().is_empty());
    assert_eq!(
        town.inspect_inventory(&mut reader.vfs, pile).unwrap()["items"],
        items
    );
    reader
        .transfer(&mut town, key, pile, "player", None)
        .unwrap();
    town.update_ability_time(90000 + 172800);
    assert_eq!(
        town.inspect_item_owner(&mut reader.vfs, key).unwrap()["current"]["kind"],
        "player"
    );
    for id in timed_items.into_iter().filter(|id| id.key() != key) {
        assert_eq!(
            town.inspect_item_owner(&mut reader.vfs, &id.key()).unwrap()["current"]["kind"],
            "consumed"
        );
    }
}

#[test]
#[ignore = "requires installed Factory inventory and ARCANUM_M113_SLOT"]
fn installed_dark_shop_saved_stock() {
    let Ok(slot) = std::env::var("ARCANUM_M113_SLOT") else {
        eprintln!("Set ARCANUM_M113_SLOT to replay the named merchant save");
        return;
    };
    let save = save::Store::user().unwrap().load(&slot).unwrap();
    let doors = &save.doors[&save.map];
    let (mut w, mut reader) = restored_scene(
        &save.map,
        Some(save.tile),
        Some((&save.objects, doors, &save.scripts)),
    );
    let clock = crate::content::travel::Clock::from_save(save.clock);
    let open = |reader: &mut InventoryReader, w: &mut InteractiveWorld| {
        w.set_game_hour(clock.hour(Duration::ZERO));
        w.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
        let clerk = actors(w, Event::Dialogue, 1820)[0].key();
        reader.talk_to_actor(w, &clerk).unwrap();
        reply(reader, w, 16);
        assert_eq!(w.trade_target(), Some(clerk.as_str()));
        clerk
    };
    let clerk = open(&mut reader, &mut w);
    let stock = |reader: &mut InventoryReader, w: &InteractiveWorld| {
        reader
            .contents(w, Some(&clerk))
            .unwrap()
            .entries
            .into_iter()
            .map(|i| {
                (
                    i.id,
                    i.prototype,
                    i.quantity,
                    i.price,
                    i.slot,
                    i.icon.unwrap().source.virtual_path.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    let before = stock(&mut reader, &w);
    assert_eq!(before.len(), 80);
    assert!(
        before
            .iter()
            .any(|entry| entry.1 == 8287 && entry.3.is_some())
    );
    assert_eq!(stock(&mut reader, &w), before);
    assert!(reader.finish_trade(&mut w));
    w.close_dialogue("cancelled");
    let (mut loaded, mut reader) = campaign_at(save.tile, Some(&w));
    assert_eq!(open(&mut reader, &mut loaded), clerk);
    assert_eq!(stock(&mut reader, &loaded), before);
}

#[test]
#[ignore = "requires the original M113 Black Magick Shoppe save and installed data"]
fn installed_dark_shop_saved_schedule_search_budget() {
    use crate::content::player::path::take_search_peak;
    let Ok(slot) = std::env::var("ARCANUM_M113_SLOT") else {
        eprintln!("Set ARCANUM_M113_SLOT to replay the named merchant save");
        return;
    };
    let save = save::Store::user().unwrap().load(&slot).unwrap();
    let (mut w, mut r) = restored_scene(
        &save.map,
        Some(save.tile),
        Some((&save.objects, &save.doors[&save.map], &save.scripts)),
    );
    let clock = crate::content::travel::Clock::from_save(save.clock);
    assert_eq!(clock.hour(Duration::ZERO), 23);
    w.set_game_hour(23);
    let activations = w.cache.activations;
    take_search_peak();
    for tick in 1..=200 {
        let now = Duration::from_millis(tick * 160);
        w.advance_effects(now);
        r.tick_combat(&mut w, now);
    }
    let peak = take_search_peak();
    eprintln!("M113 saved shop, 200 AI ticks, largest route search: {peak} discovered tiles");
    assert!((1..8192).contains(&peak));
    assert_eq!(w.cache.activations, activations);
}

#[test]
#[ignore = "requires installed Tarant shop doorway tile scripts"]
fn installed_shop_doorway_selects_and_retains_authored_sound_scheme() {
    let (mut w, mut reader) = campaign_at((62021, 65626), None);
    reader.tick_tile_scripts(&mut w);
    let scheme = |w: &InteractiveWorld| w.sound_location().unwrap().1;
    assert_eq!(scheme(&w), Some([5, 33]));
    let inner = (62020, 65630);
    w.cache.enter_script_tile(inner, Actor::Mobile);
    reader.tick_tile_scripts(&mut w);
    assert_eq!(scheme(&w), Some([5, 33]));
    w.cache.enter_script_tile(inner, Actor::Player);
    reader.tick_tile_scripts(&mut w);
    assert_eq!(scheme(&w), Some([29, 56]), "{}", w.heartbeat_report());
    let (mut loaded, mut reader) = campaign_at((62021, 65626), Some(&w));
    reader.tick_tile_scripts(&mut loaded);
    assert_eq!(scheme(&loaded), Some([29, 56]));
    loaded
        .cache
        .enter_script_tile((62020, 65631), Actor::Player);
    reader.tick_tile_scripts(&mut loaded);
    assert_eq!(scheme(&loaded), Some([5, 33]));
}

#[test]
#[ignore = "requires installed Arbalah dialogue script, blessing and effect tables"]
fn installed_logbook_arbalah_blessing_persists_with_its_effect() {
    use crate::content::script::Invocation;
    let tile = (90230, 84211);
    let (mut world, mut reader) = campaign_at(tile, None);
    let before = world.character_statistics().reaction_modifier;
    let award = |w: &mut InteractiveWorld, r: &mut InventoryReader| {
        let script = Script::load(r.resources(), 2786).unwrap();
        let owner = Attachment {
            owner: "arbalah".into(),
            event: Event::Dialogue,
            script: 2786,
            initial: Local::default(),
        };
        // DLG response 261 ends the reward conversation at SCR continuation -4.
        let input = Invocation {
            attachment: &owner,
            position: 4,
            triggerer: Actor::Player,
            hour: 12,
            locations: [None; 2],
            follows_player: None,
            npc_flags: None,
            met: Some(true),
        };
        let mut staged = w.script_state().clone();
        script
            .execute_in(r.resources(), &input, &mut staged)
            .unwrap();
        w.cache.replace_scripts(staged);
    };
    let rejected: Result<(), String> = world.exchange(|w| {
        award(w, &mut reader);
        Err("declined".to_owned())
    });
    assert!(rejected.is_err());
    assert!(world.take_award_notices().is_empty());
    assert_eq!(world.character_statistics().reaction_modifier, before);
    award(&mut world, &mut reader);
    assert!(world.logbook_notice());
    assert_eq!(world.character_statistics().reaction_modifier, before + 5);
    let (mut restored, mut reader) = campaign_at(tile, Some(&world));
    assert!(restored.logbook_notice());
    assert_eq!(
        restored.character_statistics().reaction_modifier,
        before + 5
    );
    drop(restored.open_logbook());
    award(&mut restored, &mut reader);
    assert!(!restored.logbook_notice());
    assert_eq!(
        restored.character_statistics().reaction_modifier,
        before + 5
    );
}

#[test]
#[ignore = "requires installed Velorien blessing and character effects"]
fn installed_logbook_blessing_vitals_survive_load_removal_and_rollback() {
    let tile = (90230, 84211);
    let (mut w, _) = campaign_at(tile, None);
    w.cache.inventory.character.health_damage = 4;
    w.cache.inventory.character.fatigue_damage = 6;
    let before = w.character_statistics();
    let mut granted = w.script_state().clone();
    granted
        .blessings
        .push(crate::content::script::awards::Award {
            id: 66,
            second: 94 * 60,
        });
    w.cache.replace_scripts(granted);
    let buffed = w.character_statistics();
    assert_eq!(buffed.max_health, before.max_health + 100);
    assert_eq!(buffed.max_fatigue, before.max_fatigue + 100);
    assert_eq!(buffed.current_health, before.current_health);
    assert_eq!(buffed.current_fatigue, before.current_fatigue);
    let (mut w, _) = campaign_at(tile, Some(&w));
    let loaded = w.character_statistics();
    assert_eq!(loaded.current_health, before.current_health);
    assert_eq!(loaded.current_fatigue, before.current_fatigue);
    w.cache.inventory.character.health_damage = 1;
    w.cache.inventory.character.fatigue_damage = 2;
    let mut removed = w.script_state().clone();
    removed.blessings.clear();
    let result: Result<(), String> = w.exchange(|world| {
        world.cache.replace_scripts(removed.clone());
        Err("declined".into())
    });
    assert!(result.is_err());
    assert!(w.script_state().blessings.iter().any(|a| a.id == 66));
    assert_eq!(
        w.character_statistics().current_health,
        buffed.max_health - 1
    );
    assert_eq!(
        w.character_statistics().current_fatigue,
        buffed.max_fatigue - 2
    );
    w.cache.replace_scripts(removed);
    assert_eq!(w.character_statistics().current_health, before.max_health);
    assert_eq!(w.character_statistics().current_fatigue, before.max_fatigue);
}

#[test]
#[ignore = "requires installed Virgil, inn tile attachments and Joachim's note"]
fn installed_virgil_arrival_room_and_reading_joachims_note() {
    let (mut crash, mut reader) = campaign_at((92960, 82595), None);
    let virgil = actors(&crash, Event::Dialogue, 1324)[0];
    let (_, tile) = crash
        .cache
        .npc(crash.active_npc(&virgil.key()).unwrap())
        .unwrap();
    crash
        .cache
        .player
        .as_mut()
        .unwrap()
        .relocate((tile.0 + 1, tile.1));
    reader.talk_to_actor(&mut crash, &virgil.key()).unwrap();
    for id in [4, 10, 16, 20, 25, 31, 33, 53, 372] {
        reply(&mut reader, &mut crash, id);
    }
    assert!(crash.cache.scripts.following(&virgil.key()));

    let (mut inn, _) = campaign_at((90230, 84211), None);
    inn.inherit_object_state(&mut crash);
    let follower = inn.actor_order(virgil).unwrap();
    assert!(inn.cache.shadows.contains_key(&follower));
    assert_ne!((follower.1.2, follower.1.1), tile);
    reader.tick_tile_scripts(&mut inn);
    let due = inn
        .cache
        .scripts
        .next_call()
        .expect("Shrouded Hills NewSector callback");
    reader.tick_script_calls(&mut inn, due);
    reader.present_script_speech(&mut inn);
    assert!(
        inn.farewell().is_some_and(
            |(owner, _, line)| owner == virgil.key() && line.contains("inn next to the bank")
        ),
        "{}",
        inn.heartbeat_report()
    );
    let tile = nearest_script_tile(&inn, 1688, (90229, 84211));
    let entrant = Actor::Npc(virgil, Some(6409));
    inn.cache.enter_script_tile(tile, Actor::Player);
    reader.tick_tile_scripts(&mut inn);
    assert!(!inn.cache.scripts.global_flag(2303));
    inn.cache.enter_script_tile(tile, entrant);
    reader.tick_tile_scripts(&mut inn);
    reader.present_script_speech(&mut inn);
    assert!(inn.farewell().is_some_and(|(owner,_,line)| owner==virgil.key() && line.contains("happened here")));
    inn.cache.enter_script_tile(tile, entrant);
    reader.tick_tile_scripts(&mut inn);
    reader.present_script_speech(&mut inn);
    assert!(inn.farewell().is_some_and(
        |(owner, _, line)| owner == virgil.key() && line.contains("note on the floor")
    ));

    let note = "2:2d3ea5c66c5c964eb49a39e86585da11";
    reader.pickup(&mut inn, note).unwrap();
    assert!(inn.is_readable(note));
    assert!(inn.cache.scripts.global_flag(2302));
    drop(inn.open_logbook());
    reader.use_backpack_item(&mut inn, note, true).unwrap();
    assert!(inn.cache.scripts.global_flag(1100));
    let request = inn.script_state().written.unwrap();
    assert_eq!(request.start, 1080);
    let doc = reader.written_document(request).unwrap();
    assert!(doc.body[0].text.trim_end().ends_with("Joachim"));
    assert!(!inn.ability_message().contains("Joachim"));
    assert!(inn.cache.scripts.rumors.contains_key(&2146));
    assert!(inn.logbook_notice());
    // Reload the waiting call and drive the actual DLG opening effect (gf2301).
    let (mut inn, mut reader) = campaign_at((90230, 84211), Some(&inn));
    assert!(inn.logbook_notice());
    assert!(
        inn.cache
            .shadows
            .contains_key(&inn.actor_order(virgil).unwrap())
    );
    assert!(inn.is_readable(note));
    assert!(inn.script_state().written.is_none());
    let due = inn.cache.scripts.next_call().unwrap();
    reader.tick_script_calls(&mut inn, due);
    reader.present_script_speech(&mut inn);
    assert_eq!(inn.conversation().unwrap().turn.line, 1);
    assert!(inn.cache.scripts.global_flag(2301));
    for id in [4, 15, 19] {
        reply(&mut reader, &mut inn, id);
    }
    reader.present_script_speech(&mut inn);
    reader.tick_script_calls(&mut inn, due + 3600);
    drop(inn.open_logbook());
    reader.use_backpack_item(&mut inn, note, true).unwrap();
    assert!(!inn.logbook_notice());
    assert!(inn.cache.scripts.next_call().is_none());
    assert!(inn.cache.scripts.speeches.is_empty());
}

#[test]
#[ignore = "requires installed note and telegram prototypes and original Use scripts"]
fn installed_written_letters_and_telegrams_open_their_authored_resources() {
    use crate::{
        content::written::Kind, developer::PlayerCommand, prototype::SerializedPrototypeId,
    };
    let (mut world, mut reader) = campaign_at((79132, 105619), None);
    for (prototype, kind, start) in [
        (14086, Kind::Note, 1030),
        (14091, Kind::Telegram, 1050),
        (15208, Kind::Book, 1530),
    ] {
        let grant = world
            .player_command(
                reader.resources(),
                PlayerCommand::AddItem(SerializedPrototypeId(prototype), 1),
            )
            .unwrap();
        reader
            .use_backpack_item(&mut world, grant["items"][0].as_str().unwrap(), true)
            .unwrap();
        let request = world.script_state().written.unwrap();
        assert_eq!((request.kind, request.start), (kind, start));
        world.close_written();
    }
}

#[test]
#[ignore = "requires installed Dernholm newspaper object and schematic prototypes"]
fn installed_written_dernholm_issue_and_schematic_ownership_survive_reload() {
    use crate::{developer::PlayerCommand, prototype::SerializedPrototypeId};
    let tile = (79132, 105619);
    let (mut world, mut reader) = campaign_at(tile, None);
    let paper = "2:72456153a5542e4b9fb0e4cf1675f35f";
    reader.pickup(&mut world, paper).unwrap();
    reader.use_backpack_item(&mut world, paper, false).unwrap();
    let issue = world.script_state().written.unwrap();
    assert_eq!(issue.kind, crate::content::written::Kind::Newspaper);
    assert_eq!(issue.start, 1090);
    let doc = reader.written_document(issue).unwrap();
    assert!(doc.body[0].text.contains("WAR ON CALADON"));
    world.close_written();
    let items = world
        .player_command(
            reader.resources(),
            PlayerCommand::AddItem(SerializedPrototypeId(14093), 2),
        )
        .unwrap();
    let first = items["items"][0].as_str().unwrap();
    let second = items["items"][1].as_str().unwrap();
    reader.use_backpack_item(&mut world, first, true).unwrap();
    let pamphlet = world
        .player_command(
            reader.resources(),
            PlayerCommand::AddItem(SerializedPrototypeId(14089), 1),
        )
        .unwrap();
    let pamphlet = pamphlet["items"][0].as_str().unwrap();
    reader
        .use_backpack_item(&mut world, pamphlet, true)
        .unwrap();
    let selected = world.script_state().written.unwrap();
    assert!((1090..=1130).contains(&selected.start));
    let (mut world, mut reader) = campaign_at(tile, Some(&world));
    reader
        .use_backpack_item(&mut world, pamphlet, true)
        .unwrap();
    assert_eq!(world.script_state().written, Some(selected));
    let manual = world
        .player_command(
            reader.resources(),
            PlayerCommand::AddItem(SerializedPrototypeId(15208), 1),
        )
        .unwrap();
    reader
        .use_backpack_item(&mut world, manual["items"][0].as_str().unwrap(), true)
        .unwrap();
    assert_eq!(world.script_state().written.unwrap().start, 1530);
    reader.use_backpack_item(&mut world, paper, true).unwrap();
    assert_eq!(world.script_state().written, Some(issue));
    world.close_written();
    reader.use_backpack_item(&mut world, second, false).unwrap();
    assert!(reader.use_backpack_item(&mut world, first, true).is_err());
    assert_eq!(world.cache.inventory.character.found_schematics, [4000]);
    assert_eq!(reader.found_recipes(&world, 0).unwrap(), [4000]);
    for (id, place) in [(first, "consumed"), (second, "player"), (paper, "player")] {
        assert_eq!(
            world.inspect_item_owner(reader.resources(), id).unwrap()["current"]["kind"],
            place
        );
    }
    assert!(
        reader
            .found_recipe(&world, 4000)
            .unwrap()
            .illustration
            .is_some()
    );
}

#[test]
#[ignore = "requires installed Ter'el altar scenery, Use script and plaque text"]
fn installed_written_altar_use_opens_authored_plaque() {
    use super::super::interaction::{Action, neighbor};
    let (mut world, camera, mut reader) = prepared_scene("5000", Some((104170, 35978)), None);
    world.prepare(&camera, (1280, 720), (0, 0)).unwrap();
    let key = world
        .cache
        .ordered
        .iter()
        .find_map(|r| match &world.cache.target(r.key)?.action {
            Action::SceneryUse(handler) if handler.0.script == 2802 => Some(r.key),
            _ => None,
        })
        .expect("missing Ter'el altar Use target");
    let at = world.cache.target(key).unwrap().tile;
    let adjacent = [1, 3, 5, 7]
        .into_iter()
        .filter_map(|d| neighbor(at, d))
        .find(|&tile| {
            world
                .debug_collision(tile)
                .is_some_and(|cell| cell.standable)
        })
        .expect("altar needs an accessible adjacent tile");
    world.cache.player.as_mut().unwrap().relocate(adjacent);
    world.start_player().unwrap();
    world.approach_interaction(key, false);
    world.advance_player(Duration::ZERO, None);
    assert!(reader.read_scenery(&mut world));
    let request = world
        .script_state()
        .written
        .unwrap_or_else(|| panic!("{}", world.ability_message()));
    assert_eq!(request.kind, crate::content::written::Kind::Plaque);
    let doc = reader.written_document(request).unwrap();
    assert!(doc.body[0].text.contains("Your soul, made of trees"));
}

#[test]
#[ignore = "requires installed bridge crew and Owens dialogue"]
fn installed_bridge_assignment_three_deaths_and_single_turn_in() {
    let (mut bridge, mut reader) = campaign_at((90106, 84189), None);
    let lukan = actors(&bridge, Event::Dialogue, 1041)[0];
    bridge.cache.inventory.character.base[20] = 1;
    bridge
        .set_fate(crate::content::fate::Fate::GoodReaction, true)
        .unwrap();
    reader.talk_to_actor(&mut bridge, &lukan.key()).unwrap();
    assert_eq!(bridge.conversation().unwrap().reaction(), Some(100));
    assert_eq!(bridge.npc_reaction(&lukan.key()), Some(100));
    assert_eq!(bridge.fate_flags(), 0);
    for id in [2, 20] {
        reply(&mut reader, &mut bridge, id);
    }
    assert!(bridge.cache.scripts.global_flag(2363));
    bridge.close_dialogue("cancelled");
    let (mut owens, _) = campaign_at((90226, 84176), None);
    owens.inherit_object_state(&mut bridge);
    let officer = actors(&owens, Event::Dialogue, 1039)[0];
    reader.talk_to_actor(&mut owens, &officer.key()).unwrap();
    for id in [6, 20, 76, 83, 101, 106, 121] {
        reply(&mut reader, &mut owens, id);
    }
    assert_eq!(
        owens.cache.scripts.quests.status(1032, false),
        Some(Status::Accepted)
    );
    bridge.inherit_object_state(&mut owens);
    let crew = actors(&bridge, Event::Dying, 1043);
    assert_eq!(crew.len(), 3);
    let fate = bridge.character_statistics().base[20];
    for (i, &id) in crew.iter().enumerate() {
        reader
            .script_kill(&mut bridge, id, Duration::from_secs(1))
            .unwrap();
        assert_eq!(bridge.cache.scripts.global_flag(1016), i == 2);
        assert_eq!(
            bridge.character_statistics().base[20],
            fate + i32::from(i == 2)
        );
    }
    let (mut bridge, mut reader) = campaign_at((90106, 84189), Some(&bridge));
    reader
        .script_kill(&mut bridge, crew[2], Duration::from_secs(2))
        .unwrap();
    assert_eq!(bridge.character_statistics().base[20], fate + 1);
    owens.inherit_object_state(&mut bridge);
    let gold = owens.inventory_counters()[0];
    let xp = owens.character_statistics().base[18];
    reader.talk_to_actor(&mut owens, &officer.key()).unwrap();
    for id in [7, 27, 127] {
        reply(&mut reader, &mut owens, id);
    }
    assert_eq!(owens.inventory_counters()[0], gold + 50);
    assert!(owens.character_statistics().base[18] > xp);
    assert_eq!(
        owens.cache.scripts.quests.status(1032, false),
        Some(Status::Completed)
    );
    reader.talk_to_actor(&mut owens, &officer.key()).unwrap();
    reply(&mut reader, &mut owens, 7);
    assert!(
        owens
            .conversation()
            .unwrap()
            .turn
            .responses
            .iter()
            .all(|r| r.id != Some(27))
    );
}

#[test]
#[ignore = "requires the installed bridge crew and their living and dead ART"]
fn installed_overlapping_actors_and_corpses_keep_individual_targets() {
    let pc = (90106, 84189);
    let (mut w, mut reader) = campaign_at(pc, None);
    let camera = w.region.camera(pc).unwrap();
    let size = (1280, 720);
    let actors = actors(&w, Event::Dying, 1043);
    let pair = &actors[..2];
    let tile = (pc.0 + 1, pc.1);
    for &id in pair {
        let key = w.active_npc(&id.key()).unwrap();
        let from = w.cache.npc(key).unwrap().1;
        w.relocate_actor(id, Some(key), from, tile);
    }
    w.cache.activate(&w.cache.active.clone());
    for dead in [false, true] {
        if dead {
            w.toggle_combat();
            for &id in pair {
                reader.script_kill(&mut w, id, Duration::ZERO).unwrap();
            }
            reader.tick_combat(&mut w, Duration::from_secs(3));
        } else {
            w.toggle_combat();
        }
        let now = Duration::from_secs(4);
        let keys = pair
            .iter()
            .map(|id| w.active_npc(&id.key()).unwrap())
            .collect::<Vec<_>>();
        for &key in &keys {
            let aim = abilities::Aim::Object(key);
            assert_eq!(
                reader.accepts_aim(&w, abilities::Method::Spell(55), aim),
                !dead
            );
            assert_eq!(
                reader.accepts_aim(&w, abilities::Method::Spell(56), aim),
                dead
            );
        }
        let sprites: Vec<_> = keys
            .iter()
            .map(|&key| {
                let r = &w.cache.ordered[w.cache.raster_index(key).unwrap()];
                (
                    w.cache
                        .interaction_frame(r, now)
                        .map_or_else(|| r.frame_draw(r.asset_at(now, w.cache.fidget)), |(_, s)| s),
                    r.scale,
                )
            })
            .collect();
        let bounds = RasterBounds::scaled(sprites[0].0, sprites[0].1);
        let point = (bounds.min.1..bounds.max.1)
            .flat_map(|y| (bounds.min.0..bounds.max.0).map(move |x| (x, y)))
            .find(|&p| {
                sprites
                    .iter()
                    .all(|&(s, scale)| interaction::hits_scaled(s, p, scale))
                    && w.cache
                        .raster_hits(p, w.reference, now, false)
                        .take(2)
                        .filter(|k| keys.contains(k))
                        .count()
                        == 2
            })
            .expect("both original sprites have an unobstructed shared opaque pixel");
        let (cx, cy) = camera.position();
        let screen = (
            (point.0 - i64::from(cx) + 640) as u32,
            (point.1 - i64::from(cy) + 360) as u32,
        );
        w.update_hover(None, size, &camera, now, Some(&mut reader));
        w.update_hover(Some(screen), size, &camera, now, Some(&mut reader));
        let mut selected = BTreeSet::new();
        for _ in 0..2 {
            let id = w.hovered_npc().unwrap();
            assert!(selected.insert(id.clone()));
            w.set_player_destination(screen, size, &camera, false, now, Some(&mut reader));
            if dead {
                w.advance_player(now, None);
                reader.start_npc_interaction(&mut w).unwrap().unwrap();
                assert_eq!(w.take_container_request().as_deref(), Some(id.as_str()));
                reader.contents(&w, Some(&id)).unwrap();
            } else {
                assert_eq!(w.cache.inventory.combat.request.unwrap().key(), id);
                assert!(w.hover_attack_cursor());
            }
            w.cycle_hovered_actor(screen, size, &camera, now);
            w.update_hover(Some(screen), size, &camera, now, Some(&mut reader));
        }
        assert_eq!(selected, pair.iter().map(|id| id.key()).collect());
    }
}

#[test]
#[ignore = "requires installed Ristezze and original corpse inventory"]
fn installed_ristezze_death_retains_original_loot() {
    let (mut w, mut reader) = campaign_at((90226, 84154), None);
    let merchant = actors(&w, Event::Dialogue, 1040)[0];
    reader.talk_to_actor(&mut w, &merchant.key()).unwrap();
    for id in [2, 17, 33, 105, 205, 354, 358] {
        reply(&mut reader, &mut w, id);
    }
    reader
        .script_kill(&mut w, merchant, Duration::from_secs(1))
        .unwrap();
    assert_eq!(
        w.cache.scripts.quests.status(1037, false),
        Some(Status::Botched)
    );
    w.cache.effect_time = Duration::from_secs(10);
    let inventory = reader.contents(&w, Some(&merchant.key())).unwrap();
    let key = inventory
        .entries
        .iter()
        .find(|item| item.category == 11)
        .expect("original shop key");
    reader
        .transfer(&mut w, &key.id, &merchant.key(), "player", None)
        .unwrap();
    let chest = "2:784546d70a0cd4118f1d00e02920220c";
    let map = "2:9007f39577801c42bdccc440048fb50f";
    let receipt = "2:da5439209061d4118f1d00a0cc6511c6";
    w.cache.player.as_mut().unwrap().relocate((90228, 84146));
    for item in [map, receipt] {
        reader
            .transfer(&mut w, item, chest, "player", None)
            .unwrap();
        reader.use_backpack_item(&mut w, item, true).unwrap();
    }
    assert!(w.cache.scripts.marked_areas.contains(&21));
    assert!(w.cache.scripts.rumors.contains_key(&2007));
    assert_eq!(w.cache.scripts.story_state, 1);
    assert_eq!(
        w.cache.scripts.quests.status(1011, false),
        Some(Status::Accepted)
    );
}
