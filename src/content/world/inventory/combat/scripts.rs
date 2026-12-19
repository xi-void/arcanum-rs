//! Run original death, resurrection and party kill attachments over the actor transaction.
use super::*;
use crate::content::script::{Actor as Trigger, Attachment, Event, Invocation, Script};

impl InventoryReader {
    pub(in crate::content::world::inventory) fn allow_actor_damage(
        &mut self,
        w: &mut InteractiveWorld,
        target: &mut Target,
        source: Option<&Subject>,
    ) -> bool {
        if let Subject::Mobile(id) = target.subject
            && w.cache.inventory.magick.decayed(&id.key())
        {
            return false;
        }
        if self.resolving_damage_spell {
            return true;
        }
        let Some((r, _)) = target.key.and_then(|key| w.cache.npc(key)) else {
            return true;
        };
        let slots = r
            .instance()
            .appearance()
            .structure
            .scripts
            .or_else(|| r.prototype.as_ref()?.defaults.appearance.structure.scripts);
        if slots.is_none_or(|a| a[0].0 <= 0) {
            return true;
        }
        let id = r.id;
        let allowed = self.dispatch_actor_event(w, id, source.cloned(), Event::TakingDamage);
        if w.cache.inventory.magick.decayed(&id.key()) {
            return false;
        }
        if w.cache.inventory.magick.down(id) {
            if let Ok(current) = self.fighter(w, Some(id)) {
                *target = current;
            }
            return false;
        }
        allowed
    }

    pub(super) fn weapon_hit_scripts(
        &mut self,
        w: &mut InteractiveWorld,
        weapon: OriginalId,
        attacker: &mut Target,
        target_aptitude: i32,
        critical: bool,
    ) -> bool {
        let Some(change) = w.cache.inventory.state.changes.get(&weapon) else {
            return false;
        };
        let slots = change.item.stats.hit_scripts;
        let mut rewielded = false;
        for (index, event) in [Event::Hit, Event::CriticalHit].into_iter().enumerate() {
            let (script, initial) = slots[index];
            if script <= 0 || index == 1 && !critical {
                continue;
            }
            let attachment = Attachment {
                owner: weapon.key(),
                event,
                script,
                initial,
            };
            if w.cache
                .scripts
                .detached
                .get(&attachment.owner)
                .is_some_and(|events| events.contains(&event))
            {
                continue;
            }
            let result = (|| {
                let program = Script::load(&mut self.vfs, script)?;
                let triggerer = match attacker.subject {
                    Subject::Player => Trigger::Player,
                    Subject::Mobile(id) => Trigger::Npc(
                        id,
                        attacker
                            .key
                            .filter(|_| attacker.spell & 0x0800_0000 == 0)
                            .and_then(|k| w.cache.npc(k)?.0.script_name()),
                    ),
                    _ => return Err("Missing weapon wielder".to_owned()),
                };
                let input = Invocation {
                    attachment: &attachment,
                    triggerer,
                    position: 0,
                    hour: w.cache.hour,
                    follows_player: None,
                    npc_flags: None,
                    locations: [Some(attacker.tile); 2],
                    met: None,
                };
                let mut staged = w.cache.scripts.clone();
                staged.player_context = Some(w.player_script_context());
                let inv = &w.cache.inventory;
                let item = &inv.state.changes[&weapon].item;
                let aptitude = attacker.stats.as_ref().unwrap().aptitude;
                let wearer = attacker.mobile();
                staged.weapon_hit = Some(script::WeaponHit {
                    power_ratio: item.stats.power_ratio(aptitude),
                    opposition: item.stats.opposition(aptitude, target_aptitude),
                    remove_entry: inv
                        .worn(wearer, EquipmentSlot::Weapon)
                        .filter(|item| item.id == weapon)
                        .and_then(|_| inv.wielded.get(&weapon))
                        .and_then(|effect| effect.remove_entry),
                    ..Default::default()
                });
                let execution = program
                    .execute_in(&mut self.vfs, &input, &mut staged)
                    .map_err(|e| format!("{}: {e}", program.source))?;
                staged.player_context = None;
                let hit = staged.weapon_hit.take().unwrap();
                if hit.removed && !hit.reapplied {
                    return Err(format!("{}: incomplete weapon rewield", program.source));
                }
                // A projectile can outlive its wielder. Validate the live
                // actor before publishing either the script or the new effects.
                if hit.reapplied {
                    self.fighter(w, wearer)?;
                }
                w.cache.replace_scripts(staged);
                if hit.reapplied {
                    // The script called the removal entry, changed its inputs
                    // and called WieldOn again. Replace just this item's copies.
                    w.cache.inventory.wielded[&weapon].applied.set(None);
                    let after = if wearer.is_some() {
                        w.cache.bind_wield_flags();
                        w.capture_npc_wield(weapon)
                            .ok_or("Weapon wearer unavailable")?
                    } else {
                        w.cache.update_character_movement();
                        w.character_statistics()
                    };
                    w.cache.inventory.preserve_effect_vitals(
                        wearer,
                        attacker.stats.as_ref().unwrap(),
                        &after,
                    );
                    w.present_wield(&mut self.vfs, weapon);
                    *attacker = self.fighter(w, wearer)?;
                    w.cache.inventory.revision += 1;
                    rewielded = true;
                }
                Ok(execution)
            })();
            w.cache.inventory.combat.log(json!({"event":"weapon_script","attachment":event,"actor":attacker.subject,"weapon":weapon,"script":script,"result":result}));
        }
        rewielded
    }

    /// CE ai_should_flee and SF_SURRENDER_SPEECH for a scripted opponent facing the PC.
    pub(super) fn surrender_to_player(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        t: &Target,
    ) -> bool {
        if t.critter & mobile::SURRENDERED != 0 {
            return false;
        }
        let Some((r, _)) = t.key.and_then(|key| w.cache.npc(key)) else {
            return false;
        };
        let instance = r.instance();
        let Some(d) = r.prototype.as_ref().map(|p| &p.defaults) else {
            return false;
        };
        let packet = instance
            .field(130)
            .and_then(FieldValue::scalar)
            .unwrap_or(d.ai_packet);
        let Some(stats) = t.stats.as_ref() else {
            return false;
        };
        let Some(script) = mobile::population::Effective::new(&instance, r.prototype.as_deref())
            .appearance
            .dialog_script
            .filter(|&s| s > 0)
        else {
            return false;
        };
        let allowed = self.surrender_scripts.entry(script).or_insert_with(|| {
            Script::load(&mut self.vfs, script).is_ok_and(|s| s.surrender_speech())
        });
        if !*allowed
            || !w.should_flee_player(packet, t.critter, t.spell, stats, &w.character_statistics())
        {
            return false;
        }
        w.cache.inventory.permanent_flags(
            &Subject::Mobile(id),
            crate::content::magick::Field::Critter,
            mobile::SURRENDERED,
            true,
        );
        w.cache
            .inventory
            .combat
            .log(json!({"event":"surrender","actor":id}));
        self.remove_fighter(w, Some(id));
        true
    }

    pub(in crate::content::world::inventory) fn allow_npc_examine(
        &mut self,
        w: &mut InteractiveWorld,
        key: WorldOrder,
        id: OriginalId,
    ) -> bool {
        if let Some((last, allowed)) = w.examined
            && last == key
        {
            return allowed;
        }
        let allowed = match self.actor_script(
            w,
            id,
            Some(Subject::Player),
            Event::Examine,
            "examine",
            None,
        ) {
            Ok(Some((_, allowed))) => allowed,
            Ok(None) => true,
            Err(reason) => {
                w.ability_feedback(reason);
                false
            }
        };
        w.examined = Some((key, allowed));
        allowed
    }

    pub(in crate::content::world::inventory) fn run_dying_scripts(
        &mut self,
        w: &mut InteractiveWorld,
    ) {
        for (id, killer) in std::mem::take(&mut w.cache.inventory.combat.deaths) {
            self.dispatch_dying_script(w, id, Some(subject(killer)));
        }
        for (id, source) in std::mem::take(&mut w.cache.inventory.combat.device_deaths) {
            self.dispatch_dying_script(w, id, source);
        }
        for victim in std::mem::take(&mut w.cache.inventory.combat.leader_kills) {
            let followers: Vec<_> = w
                .cache
                .scripts
                .followers
                .keys()
                .filter(|k| w.cache.scripts.following(k))
                .filter_map(|k| parse_id(k).ok())
                .collect();
            for actor in followers {
                self.dispatch_actor_event(
                    w,
                    actor,
                    Some(Subject::Mobile(victim)),
                    Event::LeaderKilling,
                );
            }
        }
    }

    pub(super) fn dispatch_dying_script(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        killer: Option<Subject>,
    ) -> bool {
        let allowed = self.dispatch_actor_event(w, id, killer, Event::Dying);
        let inv = &mut w.cache.inventory;
        let credit = inv.combat.pending_kill_rewards.remove(&id.key());
        if !allowed || inv.magick.decayed(&id.key()) {
            // CE critter_notify_killed returns before the default fall, body decay,
            // kill bonus and LeaderKilling notifications when Dying intercepts it.
            inv.magick.skip_default_death(id);
            inv.combat.clear_actor_pose(id);
            inv.combat.falls.remove(&id);
            inv.combat.leader_kills.retain(|victim| *victim != id);
            return false;
        }
        if let Some((xp, alignment)) = credit {
            inv.combat.pools.insert(id.key(), [0; 2]);
            inv.adjust_alignment(alignment, true);
            inv.gain_experience(xp);
        }
        true
    }
    pub(in crate::content::world::inventory) fn dispatch_actor_event(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        source: Option<Subject>,
        event: Event,
    ) -> bool {
        let label = match event {
            Event::Dying => "dying_script",
            Event::TakingDamage => "taking_damage_script",
            Event::Resurrect => "resurrect_script",
            Event::LeaderKilling => "leader_killing_script",
            Event::WillKos => "will_kos",
            Event::EnterCombat => "enter_combat_script",
            _ => return false,
        };
        match self.actor_script(w, id, source, event, label, None) {
            Ok(Some((entry, allowed))) => {
                w.cache.inventory.combat.log(entry);
                allowed
            }
            Ok(None) => true,
            Err(reason) => {
                w.cache
                    .inventory
                    .combat
                    .log(json!({"event":format!("{label}_rejected"),"actor":id,"reason":reason}));
                // Only an authored skip-default can replace the normal death
                // lifecycle or override the ordinary faction/reaction decision.
                matches!(event, Event::WillKos | Event::Dying)
            }
        }
    }
    pub(super) fn actor_script(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        killer: Option<Subject>,
        event: Event,
        label: &str,
        extra: Option<(String, Option<u32>)>,
    ) -> Result<Option<(Value, bool)>, String> {
        let Some(Aim::Object(key)) = Self::subject_aim(w, &Subject::Mobile(id)) else {
            return Err("Scripted actor is outside the loaded map".into());
        };
        let (resident, tile) = w
            .cache
            .npc(key)
            .ok_or("Original scripted actor is unavailable")?;
        let object = resident.instance();
        let props = mobile::population::Effective::new(&object, resident.prototype.as_deref());
        let Some((script, initial)) = (match event {
            Event::Examine => props.appearance.structure.examine,
            Event::Dying => props.appearance.dying,
            Event::EnterCombat => props.appearance.enter_combat,
            Event::TakingDamage => props.appearance.structure.scripts.map(|a| a[0]),
            Event::CatchingThiefPc => props.appearance.theft_events.map(|a| a[0]),
            Event::Resurrect => props.appearance.party_events.map(|a| a[0]),
            Event::LeaderKilling => props.appearance.party_events.map(|a| a[1]),
            Event::WillKos => object.will_kos(resident.prototype.as_ref().map(|p| &p.defaults)),
            _ => None,
        })
        .filter(|(n, _)| *n > 0) else {
            return Ok(None);
        };
        let attachment = Attachment {
            owner: id.key(),
            event,
            script,
            initial,
        };
        let npc_flags = object
            .field(128)
            .and_then(FieldValue::scalar)
            .or_else(|| resident.prototype.as_ref()?.defaults.npc_flags);
        if w.cache
            .scripts
            .detached
            .get(&attachment.owner)
            .is_some_and(|events| events.contains(&event))
        {
            return Ok(None);
        }
        let program = Script::load(&mut self.vfs, script)?;
        let mut staged = w.cache.scripts.clone();
        w.prepare_actor_vicinity(&program, || attachment.owner.clone(), tile, &mut staged);
        let reaction = if matches!(event, Event::Examine | Event::WillKos) {
            staged.print_lines = Some(Vec::new());
            w.npc_reaction(&attachment.owner)
        } else {
            None
        };
        staged.interaction = Some(if event == Event::WillKos {
            w.dialogue_inventory(&mut self.vfs, &id.key(), reaction)?
        } else {
            w.script_inventory(&mut self.vfs, &id.key(), reaction)?
        });
        if extra.is_some() {
            staged.interaction.as_mut().unwrap().item_use = Some(crate::content::script::ItemUse {
                extra,
                ..Default::default()
            });
        }
        if let Some(Subject::Mobile(triggerer)) = killer.as_ref() {
            staged.interaction.as_mut().unwrap().triggerer_follows_pc =
                Some(w.follower_orders(*triggerer).is_some());
        }
        if event == Event::TakingDamage {
            staged.player_context = Some(w.player_script_context());
        }
        let loc = match &killer {
            Some(Subject::Player) => w.cache.player.as_ref().map(Player::tile),
            Some(k) => Self::subject_aim(w, k).and_then(|a| {
                if let Aim::Object(key) = a {
                    w.cache.target(key).map(|t| t.tile)
                } else {
                    None
                }
            }),
            None => None,
        };
        let input = Invocation {
            attachment: &attachment,
            triggerer: match &killer {
                Some(Subject::Player) => Trigger::Player,
                Some(Subject::Mobile(actor)) => Trigger::Npc(
                    *actor,
                    w.actor_order(*actor)
                        .and_then(|key| w.cache.npc(key)?.0.script_name()),
                ),
                Some(Subject::Item(id)) => w
                    .cache
                    .inventory
                    .state
                    .changes
                    .get(id)
                    .map_or(Trigger::None, |c| Trigger::Item(c.item.stats.name)),
                _ => Trigger::None,
            },
            position: 0,
            hour: w.cache.hour,
            follows_player: Some(w.cache.scripts.followers.contains_key(&id.key())),
            npc_flags,
            locations: [loc, Some(tile)],
            met: Some(w.cache.scripts.met_npcs.contains(&id.key())),
        };
        let result = program
            .execute_in(&mut self.vfs, &input, &mut staged)
            .map_err(|e| format!("{}: {e}", program.source))?;
        staged.player_context = None;
        staged.actor_vicinity = None;
        let feedback = self.script_feedback(&mut staged, &program, w)?;
        let kill_owner = staged.interaction.as_ref().is_some_and(|i| i.kill_owner);
        let current = self.commit_actor_script(w, id, staged)?;
        if kill_owner {
            self.script_kill(w, current, w.cache.effect_time)?;
        }
        if let Some(message) = feedback {
            w.set_feedback(message.for_event(event));
        }
        let allow = matches!(
            result.outcome,
            crate::content::script::Outcome::Return { run_default: true }
        );
        Ok(Some((
            json!({"event":label,"actor":id,"killer":killer,"source":crate::content::diagnostics::source(&program.source),"execution":result}),
            allow,
        )))
    }

    pub(in crate::content::world) fn commit_actor_script(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        mut staged: crate::content::script::State,
    ) -> Result<OriginalId, String> {
        let replacement = staged
            .interaction
            .as_ref()
            .and_then(|i| i.transform)
            .map(|(proto, start)| {
                Ok::<_, String>((self.prepare_transformation(w, id, proto)?, start))
            })
            .transpose()?;
        w.commit_script_inventory(&mut self.vfs, &id.key(), &mut staged)?;
        w.cache.replace_scripts(staged);
        if let Some(((member, rng, ratios), start)) = replacement {
            let new = member.transform(w, id, rng, ratios);
            // CE replaces the invocation's attachee before executing the next statement.
            use crate::content::script::SpellRequest;
            for request in &mut w.cache.scripts.spell_requests[start..] {
                match request {
                    SpellRequest::Cast { target, .. }
                    | SpellRequest::ScriptEye { target, .. }
                    | SpellRequest::Stop { target, .. }
                        if *target == Some(id) =>
                    {
                        *target = Some(new)
                    }
                    _ => {}
                }
            }
            let inv = &mut w.cache.inventory;
            if inv.combat.focus == Some(id) {
                inv.combat.focus = Some(new);
            }
            let resident = inv.displaced_actor(new).unwrap();
            let defaults = &resident.prototype.as_ref().unwrap().defaults;
            let faction = defaults.faction;
            let speed = inv
                .npc_vitals(new, defaults, &resident.instance())
                .1
                .speed
                .unwrap_or(5);
            if let Some(p) = inv.combat.party.iter_mut().find(|p| p.actor == Some(id)) {
                p.actor = Some(new);
                p.entered = false;
                p.speed = speed;
                p.faction = faction;
            }
            inv.combat
                .log(json!({"event":"transform","from":id,"to":new}));
            return Ok(new);
        }
        Ok(id)
    }
}
