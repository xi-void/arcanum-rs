//! Run original death, resurrection and party kill attachments over the actor transaction.
use super::*;
use crate::content::script::{Actor as Trigger, Attachment, Event, Invocation, Script};

impl InventoryReader {
    /// CE ai_should_flee and SF_SURRENDER_SPEECH for a scripted opponent facing the PC.
    pub(super) fn surrender_to_player(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        t: &Target,
    ) -> bool {
        const NO_FLEE: u32 = 0x0800_0000;
        if t.critter & (NO_FLEE | mobile::SURRENDERED) != 0
            || t.spell & 0x0800_0000 != 0
            || t.maximum <= 0
        {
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
        let Some(ai) = w.progression_rules().ai_packets.get(&packet) else {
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
        if !*allowed {
            return false;
        }
        let player = w.character_statistics();
        if player.current_health * 100 < i64::from(ai[3]) * player.max_health {
            return false;
        }
        let followers = w
            .cache
            .scripts
            .followers
            .values()
            .filter(|f| !f.waiting && !f.dead)
            .count() as i32;
        let level = t.stats.as_ref().map_or(1, |s| s.level);
        if i64::from(t.maximum - t.hp) * 100 / i64::from(t.maximum) > i64::from(ai[0])
            && followers < ai[1]
            && i64::from(player.level) * (1 + i64::from(followers)) - i64::from(level)
                < i64::from(ai[2])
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
        let allowed =
            match self.actor_script(w, id, Some(Subject::Player), Event::Examine, "examine") {
                Ok(Some((_, allowed))) => allowed,
                Ok(None) => true,
                Err(reason) => {
                    w.ability.message = reason;
                    false
                }
            };
        w.examined = Some((key, allowed));
        allowed
    }

    pub(super) fn run_dying_scripts(&mut self, w: &mut InteractiveWorld) {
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
    ) {
        self.dispatch_actor_event(w, id, killer, Event::Dying);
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
            Event::Resurrect => "resurrect_script",
            Event::LeaderKilling => "leader_killing_script",
            _ => return false,
        };
        match self.actor_script(w, id, source, event, label) {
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
                false
            }
        }
    }
    fn actor_script(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        killer: Option<Subject>,
        event: Event,
        label: &str,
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
            Event::Resurrect => props.appearance.party_events.map(|a| a[0]),
            Event::LeaderKilling => props.appearance.party_events.map(|a| a[1]),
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
        if event == Event::Examine
            && w.cache
                .scripts
                .detached
                .get(&attachment.owner)
                .is_some_and(|events| events.contains(&event))
        {
            return Ok(None);
        }
        let program = Script::load(&mut self.vfs, script)?;
        let mut staged = w.cache.scripts.clone();
        let reaction = if event == Event::Examine {
            staged.print_lines = Some(Vec::new());
            w.npc_reaction(&attachment.owner)
        } else {
            None
        };
        staged.interaction = Some(w.script_inventory(&mut self.vfs, &id.key(), reaction)?);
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
        let result = if event == Event::Examine {
            program.execute_in(&mut self.vfs, &input, &mut staged)
        } else {
            program.execute(&input, &mut staged)
        }
        .map_err(|e| format!("{}: {e}", program.source))?;
        let feedback = self.script_feedback(&mut staged, &program, w)?;
        w.commit_script_inventory(&mut self.vfs, &id.key(), &mut staged)?;
        w.cache.replace_scripts(staged);
        if let Some(message) = feedback {
            w.ability.message = message;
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
}
