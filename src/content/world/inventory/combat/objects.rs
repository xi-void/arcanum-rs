//! CE combat_hit, combat_dmg, combat_apply_weapon_wear and object_bust.
use super::*;
use crate::content::script::{self, Attachment, Event, Invocation, Outcome, SceneryAction, Script};
use destruction::{Damage, ObjectId, Structure};
use resolution::Weapon;

fn wear(material: Option<u32>, weapon: Option<&Item>, art: u8) -> i32 {
    let damage = match material {
        Some(0) => 4,
        Some(1) => 3,
        Some(2) => 2,
        Some(3) => 1,
        Some(5 | 12) => 5,
        Some(6) if weapon.is_none() => 5,
        _ => 0,
    };
    let Some(item) = weapon else { return damage };
    let complexity = item.stats.complexity.unwrap_or(0).unsigned_abs().min(100) as i32;
    (damage
        - damage * complexity / 100
        - match art {
            4 => 2,
            5 | 13 => 1,
            _ => 0,
        })
    .max(0)
}

enum Effect {
    Feedback(Feedback),
    Damage(WorldOrder, usize, i32, bool),
    SpellEye(i32),
    ScriptEye(i32),
}

type DamageQueue = std::collections::VecDeque<(WorldOrder, i32, script::Actor, bool, Option<Aim>)>;

struct Callbacks {
    owner: String,
    tile: Tile,
    slots: [(i32, script::Local); 3],
    source: script::Actor,
    attachee: script::Actor,
    state: Option<script::State>,
    events: Vec<Value>,
    actions: Vec<Effect>,
}
impl Callbacks {
    fn new(
        owner: String,
        tile: Tile,
        slots: Option<[(i32, script::Local); 3]>,
        source: script::Actor,
        attachee: script::Actor,
    ) -> Self {
        Self {
            owner,
            tile,
            slots: slots.unwrap_or_default(),
            source,
            attachee,
            state: None,
            events: Vec::new(),
            actions: Vec::new(),
        }
    }
    fn item(item: &Item, tile: Tile, source: script::Actor) -> Self {
        Self::new(
            item.id.key(),
            tile,
            item.effective.appearance.structure.scripts,
            source,
            script::Actor::Item(item.stats.name),
        )
    }
    fn invoke(
        &mut self,
        reader: &mut InventoryReader,
        w: &InteractiveWorld,
        slot: usize,
        event: Event,
    ) -> Result<bool, String> {
        let (script, initial) = self.slots[slot];
        if script <= 0 {
            return Ok(true);
        }
        let staged = self.state.get_or_insert_with(|| w.cache.scripts.clone());
        let a = Attachment {
            owner: self.owner.clone(),
            event,
            script,
            initial,
        };
        let program = Script::load(&mut reader.vfs, script)?;
        let nearby: Vec<_> = w
            .cache
            .ordered
            .iter()
            .filter_map(|r| {
                let obj = w.cache.structure(r.key)?;
                (obj.category == 3 && w.in_script_vicinity(self.tile, obj.tile)).then_some((
                    r.key,
                    obj.fields.name.unwrap_or(0),
                    obj.tile,
                ))
            })
            .collect();
        staged.scenery = Some(script::SceneryContext {
            structural_attachee: true,
            names: nearby.iter().map(|v| v.1).collect(),
            tiles: nearby.iter().map(|v| v.2).collect(),
            ..Default::default()
        });
        let invocation = Invocation {
            attachment: &a,
            triggerer: if event == Event::Destroy {
                self.attachee
            } else {
                self.source
            },
            position: 0,
            hour: w.cache.hour,
            follows_player: None,
            npc_flags: None,
            locations: [
                (self.source == script::Actor::Player)
                    .then(|| w.cache.player.as_ref().map(Player::tile))
                    .flatten(),
                Some(self.tile),
            ],
            met: None,
        };
        let outer_lines = staged.print_lines.replace(Vec::new());
        let execution = program
            .execute(&invocation, staged)
            .map_err(|e| format!("{}: {e}", program.source))?;
        if let Some(message) = reader.script_feedback(staged, &program, w)? {
            self.actions.push(Effect::Feedback(message));
        }
        staged.print_lines = outer_lines;
        for action in staged.scenery.take().unwrap().actions {
            self.actions.push(match action {
                SceneryAction::Damage(i, ch, n) => {
                    Effect::Damage(nearby[i].0, ch, n, event != Event::TakingDamage)
                }
                SceneryAction::Eye(n) => Effect::SpellEye(n),
                SceneryAction::ScriptEye(n) => Effect::ScriptEye(n),
            });
        }
        self.events.push(json!({"event":"object_script","attachment":event,"script":script,"source":program.source.to_string(),"object":self.owner,"execution":execution}));
        Ok(execution.outcome == Outcome::Return { run_default: true })
    }
    fn commit(
        self,
        reader: &mut InventoryReader,
        w: &mut InteractiveWorld,
        key: Option<WorldOrder>,
        pending: &mut DamageQueue,
    ) {
        if let Some(state) = self.state {
            w.cache.replace_scripts(state);
        }
        for event in self.events {
            w.cache.inventory.combat.log(event)
        }
        for effect in self.actions {
            match effect {
                Effect::Feedback(message) => w.set_feedback(message),
                Effect::Damage(target, ch, n, dispatch) => {
                    if matches!(ch, 0 | 2 | 3)
                        && let Some(s) = w.cache.structure(target)
                    {
                        let resistance = s
                            .fields
                            .resistance
                            .unwrap_or_default()
                            .map(|v| v.clamp(0, 95));
                        pending.push_back((
                            target,
                            CHANNELS[ch].after_resistance(n, &resistance),
                            script::Actor::None,
                            dispatch,
                            None,
                        ));
                    }
                }
                Effect::SpellEye(n) => {
                    reader.spell_eye(
                        w,
                        n,
                        key,
                        w.cache.effect_time,
                        crate::content::world::spell_fx::Cue::Forward,
                    );
                }
                Effect::ScriptEye(n) => {
                    reader.script_eye(w, n, key, w.cache.effect_time);
                }
            }
        }
    }
}
const CHANNELS: [Channel; 5] = [
    Channel::Normal,
    Channel::Poison,
    Channel::Electrical,
    Channel::Fire,
    Channel::Fatigue,
];

impl InventoryReader {
    pub(super) fn resolve_strike(
        &mut self,
        w: &mut InteractiveWorld,
        a: &mut Target,
        t: &mut Target,
        weapon: &Weapon,
        ammo: u32,
    ) -> Result<Value, String> {
        if t.kind == Kind::Actor {
            let light = w.cache.combat_light(t.tile);
            let roll = w.cache.inventory.roll_strike(a, t, weapon, light);
            // CE calculates damage after Hit and CriticalHit. A rewield
            // can change the wielder's strength on this very strike.
            let victim = if roll.hit { &*t } else { &*a };
            let aptitude = victim.stats.as_ref().unwrap().aptitude;
            let updated;
            let weapon = if (roll.hit || roll.critical)
                && let Some(id) = weapon.id
                && self.weapon_hit_scripts(w, id, a, aptitude, roll.critical_impact)
            {
                updated = w.cache.inventory.weapon(a.mobile(), a);
                &updated
            } else {
                weapon
            };
            let allow_damage = if roll.hit {
                self.allow_actor_damage(w, t, Some(&a.subject))
            } else {
                !roll.critical || self.allow_actor_damage(w, a, Some(&a.subject.clone()))
            };
            let location = roll.location;
            let (mut event, effects, died) =
                w.cache
                    .inventory
                    .finish_strike(a, t, weapon, ammo, roll, allow_damage);
            let receiver = if event["outcome"] == "Critical failure" {
                &*a
            } else {
                &*t
            };
            if effects.flags != 0 {
                let source = a
                    .mobile()
                    .map_or(script::Actor::Player, |id| script::Actor::Npc(id, None));
                let messages = event["messages"].as_array_mut().expect("attack messages");
                if let Err(fault) =
                    self.critical_equipment(w, receiver, source, effects.flags, location, messages)
                {
                    event["equipment_fault"] = json!(fault);
                }
                w.cache.update_character_movement();
            }
            if died {
                let before = w.cache.inventory.character.base[18];
                self.run_dying_scripts(w);
                let bonus = w.cache.inventory.character.base[18].saturating_sub(before);
                event["xp"] = json!(event["xp"].as_i64().unwrap_or(0) + i64::from(bonus));
            }
            return Ok(event);
        }
        if t.object_flags & 0x00400003 != 0 {
            return Err("Object is invulnerable or destroyed".into());
        }
        let inv = &mut w.cache.inventory;
        let critical = weapon.fate == Some(super::resolution::CriticalOutcome::Hit);
        let failed = weapon.aptitude_failure > 0
            && inv.skill_random.below(100) < weapon.aptitude_failure as u64
            && !critical;
        let mut damage = [0; 5];
        let before = t.hp;
        let attacker_before = a.hp;
        let mut wear_amount = 0;
        if !failed {
            damage = weapon.roll_channels(a.spell, t, &mut inv.skill_random);
            if !weapon.ignore_resistance {
                for (i, v) in damage.iter_mut().enumerate() {
                    *v = CHANNELS[i].after_resistance(*v, &t.resistance);
                }
            }
            let amount = inv.difficulty.adjust(
                damage[0]
                    .saturating_add(damage[2])
                    .saturating_add(damage[3]),
            );
            if t.kind == Kind::Item {
                self.damage_ground_item(w, t, amount, script::Actor::Player)?;
            } else {
                let key = t.key.ok_or("Missing object identity")?;
                let melee = (weapon.skill == 2).then_some(Aim::Player);
                self.apply_damage_queue(
                    w,
                    DamageQueue::from([(key, amount, script::Actor::Player, true, melee)]),
                )?;
                t.hp = w
                    .cache
                    .structure(key)
                    .ok_or("Missing object after damage")?
                    .state(&w.cache.door_states)
                    .damage;
            }
            if t.hp > before && t.hp < t.maximum && weapon.skill == 2 {
                let inv = &mut w.cache.inventory;
                let item = weapon
                    .id
                    .and_then(|id| inv.state.changes.get(&id))
                    .map(|c| &c.item);
                wear_amount = wear(t.material, item, weapon.art);
                if let Some(id) = weapon.id {
                    if wear_amount > 0 {
                        let broken =
                            self.wear_equipment(w, id, wear_amount, a, script::Actor::Player)?;
                        w.cache
                            .inventory
                            .combat
                            .caption(a, CombatCaption::Message(if broken { 23 } else { 8 }));
                    }
                } else {
                    wear_amount = wear_amount
                        .min(a.maximum.saturating_sub(a.hp).saturating_sub(1))
                        .max(0);
                    inv.change_vitals(a, Channel::Normal, wear_amount);
                }
            }
        }
        Ok(
            json!({"event":"attack","attacker":a.subject,"target":t.subject,"weapon":weapon.id.map(OriginalId::key),
            "outcome":if failed {"Malfunction"}else if critical {"Critical hit"}else{"Hit"},"damage":damage,"health_damage":t.hp-before,"target_hp":(t.maximum-t.hp).max(0),
            "attacker_health_damage":a.hp-attacker_before,"wear":wear_amount,"ammo":ammo,"cost":weapon.cost,"skill":weapon.skill}),
        )
    }
    pub(in crate::content::world::inventory) fn damage_ground_item(
        &mut self,
        w: &mut InteractiveWorld,
        t: &mut Target,
        amount: i32,
        source: script::Actor,
    ) -> Result<(), String> {
        if t.object_flags & 0x00400003 != 0 || amount <= 0 {
            return Ok(());
        }
        let mut item = t.item.clone().ok_or("Missing ground item")?;
        let current = w.cache.inventory.state.place(&item).clone();
        let Place::Ground(map, tile) = &current else {
            return Err("Damage target has moved".into());
        };
        if map != &w.map {
            return Err("Damage target is on another map".into());
        }
        let damage = item.stats.hp[2].saturating_add(amount);
        let busted = damage >= t.maximum;
        let mut callbacks = Callbacks::item(&item, *tile, source);
        let mut pending = DamageQueue::new();
        if !callbacks.invoke(self, w, 0, Event::TakingDamage)? {
            callbacks.commit(self, w, t.key, &mut pending);
            return self.apply_damage_queue(w, pending);
        }
        let removed = if busted && item.broken() {
            callbacks.invoke(self, w, 2, Event::Destroy)?
        } else {
            if busted {
                callbacks.invoke(self, w, 1, Event::Bust)?;
            }
            false
        };
        item.stats.hp[2] = damage;
        if busted && !removed {
            item.set_broken();
        }
        let art = if removed {
            None
        } else {
            Some(
                w.records(&mut self.vfs)
                    .ground_art(&item, *tile, w.reference)?,
            )
        };
        let inv = &mut w.cache.inventory;
        if let Some(art) = art {
            inv.ground.insert(item.id, art);
        } else {
            inv.ground.remove(&item.id);
            inv.decay.remove(&item.id);
        }
        inv.state.put(
            item.clone(),
            if removed { Place::Consumed } else { current },
            None,
        );
        inv.revision += 1;
        inv.combat.caption(
            t,
            CombatCaption::Damage {
                health: damage - t.hp,
                fatigue: 0,
            },
        );
        t.hp = damage;
        t.item = Some(item);
        w.cache.activate(&w.cache.active.clone());
        callbacks.commit(self, w, t.key, &mut pending);
        self.apply_damage_queue(w, pending)
    }
    fn wear_equipment(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        wear: i32,
        wearer: &Target,
        source: script::Actor,
    ) -> Result<bool, String> {
        if wear == 0 {
            return Ok(false);
        }
        let item = &w
            .cache
            .inventory
            .state
            .changes
            .get(&id)
            .ok_or("Missing equipped weapon")?
            .item;
        let damage = item.stats.hp[2].saturating_add(wear);
        if damage < item.stats.hp[0].saturating_add(item.stats.hp[1]) {
            w.cache
                .inventory
                .state
                .changes
                .get_mut(&id)
                .unwrap()
                .item
                .stats
                .hp[2] = damage;
            w.cache.inventory.revision += 1;
            return Ok(false);
        }
        // A broken weapon keeps its identity. CE tries the backpack, then the wielder's tile.
        let mut broken = item.clone();
        let tile = wearer.tile;
        let actor = wearer.mobile();
        let owner = actor.map_or(Owner::Player, |id| w.actor_owner(id));
        let body = w
            .cache
            .inventory
            .worn(actor, EquipmentSlot::Armor)
            .is_some_and(|item| item.id == id);
        let appearance = if body && actor.is_none() {
            Some(Arc::new(
                Appearance::load(
                    &mut self.vfs,
                    &mut self.frames,
                    w.cache.inventory.body_art(None)?,
                )
                .map_err(|e| e.to_string())?,
            ))
        } else {
            None
        };
        let clothing = if let Some(id) = actor.filter(|_| body) {
            w.prepare_clothing(&mut self.vfs, id, None)?
        } else {
            None
        };
        let mut callbacks = Callbacks::item(&broken, tile, source);
        callbacks.invoke(self, w, 1, Event::Bust)?;
        broken.set_broken();
        let layout = w
            .records(&mut self.vfs)
            .layout(&w.cache.inventory.state, &owner, None)?;
        let slot = layout
            .grid
            .fit(id, broken.footprint.cells, owner.rows(), None);
        let place = if slot.is_some() {
            Place::Owned(owner)
        } else {
            let art = w
                .records(&mut self.vfs)
                .ground_art(&broken, tile, w.reference)?;
            w.cache.inventory.ground.insert(id, art);
            Place::Ground(w.map.clone(), tile)
        };
        w.cache.inventory.wielded.remove(&id);
        w.cache.inventory.state.put(broken, place, slot);
        if let (Some(model), Some(player)) = (appearance, w.cache.player.as_mut()) {
            player.appearance = model;
        }
        if let Some(clothing) = clothing {
            clothing.commit(&mut w.cache.inventory);
        }
        w.cache.inventory.revision += 1;
        w.cache.activate(&w.cache.active.clone());
        w.cache.update_character_movement();
        let mut pending = DamageQueue::new();
        callbacks.commit(self, w, None, &mut pending);
        self.apply_damage_queue(w, pending)?;
        Ok(true)
    }

    fn critical_equipment(
        &mut self,
        w: &mut InteractiveWorld,
        target: &Target,
        source: script::Actor,
        flags: u32,
        location: critical::Location,
        messages: &mut Vec<Value>,
    ) -> Result<(), String> {
        use critical::*;
        let actor = target.mobile();
        let mut drops = Vec::new();
        let weapon = w
            .cache
            .inventory
            .worn(actor, EquipmentSlot::Weapon)
            .cloned();
        if flags & DAMAGE_ARMOR != 0
            && let Some(item) = w.cache.inventory.worn(actor, location.armor())
        {
            // CE combat_dmg applies worn armour wear before the weapon-only
            // OF_INVULNERABLE check. Direct attacks on objects check it separately.
            let broken = self.wear_equipment(w, item.id, 10, target, source)?;
            messages.push(json!(if broken { 24 } else { 7 }));
        }
        if flags & DROP_HELMET != 0 {
            drops.push((EquipmentSlot::Helmet, 20));
        }
        if let Some(item) = weapon {
            let vulnerable = item.effective.flags.value().unwrap_or(0) & 0x00400000 == 0;
            let broken = vulnerable
                && flags & DAMAGE_WEAPON != 0
                && self.wear_equipment(w, item.id, 10, target, source)?;
            if vulnerable && flags & DAMAGE_WEAPON != 0 {
                messages.push(json!(if broken { 23 } else { 8 }));
            }
            if vulnerable && flags & (DESTROY_WEAPON | EXPLODE_WEAPON) != 0 {
                if flags & EXPLODE_WEAPON != 0 {
                    self.script_eye(w, 55, target.key, w.cache.effect_time);
                }
                w.cache.inventory.ground.remove(&item.id);
                w.cache.inventory.wielded.remove(&item.id);
                w.cache.inventory.state.put(item, Place::Consumed, None);
                w.cache.inventory.revision += 1;
                w.cache.activate(&w.cache.active.clone());
                messages.push(json!(22));
            } else {
                if flags & (DESTROY_AMMO | LOST_AMMO) != 0 {
                    let ammo = item.stats.ammo_type.filter(|n| *n < 4).map(|kind| {
                        (
                            kind,
                            (item.stats.consumption.max(0) as u32).saturating_mul(5),
                        )
                    });
                    match self.ammo_quantity_plan(w, actor, ammo, flags & DESTROY_AMMO != 0) {
                        Ok(plan) => {
                            w.cache.inventory.consume_ammo(plan);
                        }
                        Err(e) if e != "Out of ammunition" => return Err(e),
                        _ => {}
                    }
                    // combat_dmg emits the caption even when combat_consume_ammo
                    // cannot pay for all five shots and leaves the reserve intact.
                    messages.push(json!(9));
                }
                let crippled = flags & CRIPPLE_ARM != 0
                    && (target.critter & 0x200 != 0
                        || target.critter & 0x100 != 0
                            && item.stats.equipment_flags.unwrap_or(0) & 0xc == 0xc);
                if !broken && (flags & DROP_WEAPON != 0 || crippled) {
                    drops.push((EquipmentSlot::Weapon, 19));
                }
            }
        }
        if flags & CRIPPLE_ARM != 0 && target.critter & 0x200 != 0 {
            drops.push((EquipmentSlot::Shield, 20));
        }
        for (slot, message) in drops {
            let Some(item) = w.cache.inventory.worn(actor, slot).cloned() else {
                continue;
            };
            if check_removal(&item).is_err() {
                continue;
            }
            if item.stats.other_inventory_events {
                return Err(format!(
                    "Drop script requires inventory dispatch for {}",
                    item.id.key()
                ));
            }
            let rng = &mut w.cache.inventory.skill_random;
            let distance = 2 + rng.below(3) as i32;
            let cell =
                |tile| SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, tile);
            let free = |tile| {
                w.cache.player.as_ref().is_none_or(|p| p.tile() != tile)
                    && !w.cache.active_actors.keys().any(|k| (k.1.2, k.1.1) == tile)
                    && collision::can_stand(cell(tile))
            };
            let tile = (0..10)
                .find_map(|_| {
                    casting::encounters::displacement(target.tile, distance, cell, free, rng)
                })
                .unwrap_or(target.tile);
            let art = w
                .records(&mut self.vfs)
                .ground_art(&item, tile, w.reference)?;
            w.cache.inventory.ground.insert(item.id, art);
            w.cache.inventory.wielded.remove(&item.id);
            w.cache
                .inventory
                .state
                .put(item, Place::Ground(w.map.clone(), tile), None);
            w.cache.inventory.revision += 1;
            w.cache.activate(&w.cache.active.clone());
            messages.push(json!(message));
        }
        Ok(())
    }

    pub(in crate::content::world) fn damage_structure(
        &mut self,
        w: &mut InteractiveWorld,
        key: WorldOrder,
        amount: i32,
        source: script::Actor,
    ) -> Result<(), String> {
        self.apply_damage_queue(w, DamageQueue::from([(key, amount, source, true, None)]))
    }
    fn apply_damage_queue(
        &mut self,
        w: &mut InteractiveWorld,
        mut pending: DamageQueue,
    ) -> Result<(), String> {
        while let Some((key, amount, source, taking_damage, trap_victim)) = pending.pop_front() {
            let s = w
                .cache
                .structure(key)
                .ok_or("Missing structural target")?
                .clone();
            if !s.eligible(&w.cache) {
                continue;
            }
            let old = s.state(&w.cache.door_states);
            let damage = old
                .damage
                .saturating_add(amount.saturating_sub(s.reduction()).max(0));
            let busted = damage >= s.maximum();
            let owner = s.id.script_owner(&w.map);
            let mut callbacks =
                Callbacks::new(owner, s.tile, s.fields.scripts, source, script::Actor::None);
            let mut callback = |slot, event| callbacks.invoke(self, w, slot, event);
            let allowed = !taking_damage || callback(0, Event::TakingDamage)?;
            let respawn = s.category == 3 && s.subtype & 0x20 != 0;
            let junk = s.category == 2 && debris::junk_pile(s.proto);
            let removing = s.removed_on_bust();
            let destroy = if allowed && busted && !junk {
                if removing {
                    callback(2, Event::Destroy)?
                } else {
                    callback(1, Event::Bust)?;
                    true
                }
            } else {
                false
            };
            let trap = if destroy && matches!(s.category, 1..=3) {
                self.object_trap(w, key)?
            } else {
                None
            };
            if destroy && let ObjectId::Container(id) = s.id {
                self.spill_container(w, id, s.tile)?;
            }
            if allowed {
                w.cache
                    .inventory
                    .combat
                    .structure_caption(key, damage - old.damage);
                let respawn_at = (destroy && respawn).then(|| {
                    let delay = s.fields.respawn_delay.unwrap_or(0);
                    w.game_second.saturating_add(match delay {
                        0 => 86400,
                        1.. => 8 * u64::from(delay.unsigned_abs()),
                        _ => 60 * u64::from(delay.unsigned_abs()),
                    })
                });
                let damage = if busted && (respawn || junk) {
                    0
                } else if busted && !removing {
                    s.maximum().max(0)
                } else {
                    damage
                };
                w.cache.door_states.structures.insert(
                    s.id,
                    Damage {
                        damage,
                        busted: destroy,
                        respawn: respawn_at,
                    },
                );
                w.cache.inventory.combat.log(json!({"event":"object_damage","object":s.id.label(),"before":old.damage,"damage":damage,"busted":destroy,"maximum":s.maximum()}));
            }
            callbacks.commit(self, w, Some(key), &mut pending);
            if let Some(trap) = trap {
                self.invoke_trap(w, &trap, trap_victim)?;
            }
            if destroy {
                w.cache.inventory.revision += 1;
                w.cache.activate(&w.cache.active.clone());
            }
            if allowed && s.notify != 0 {
                self.notify_structure_guards(w, &s, source, GuardNotice::Damage { busted });
            }
        }
        Ok(())
    }

    // CE combat_dmg, skill_pick_locks and magictech share
    // ai_notify_portal_container_guards. Only the PC's party can offend.
    pub(in crate::content::world::inventory) fn notify_structure_guards(
        &mut self,
        w: &mut InteractiveWorld,
        s: &Structure,
        source: script::Actor,
        notice: GuardNotice,
    ) {
        let silent = matches!(notice, GuardNotice::PickLocks { .. });
        let warn = matches!(
            notice,
            GuardNotice::Damage { busted: false } | GuardNotice::PickLocks { success: false }
        );
        let (attacker, tile, invisible, gender) = match source {
            script::Actor::Player => {
                let Some(pc) = &w.cache.player else { return };
                (
                    Subject::Player,
                    pc.tile(),
                    w.player_flags().0 & 1 != 0,
                    w.character_statistics().gender,
                )
            }
            script::Actor::Npc(id, _) if w.cache.scripts.following(&id.key()) => {
                let Some(key) = w.actor_order(id) else { return };
                let Some((r, at)) = w.cache.npc(key) else {
                    return;
                };
                let Ok(t) = w.npc_target(key, r, at) else {
                    return;
                };
                let Some(stats) = t.stats else { return };
                (Subject::Mobile(id), at, t.spell & 1 != 0, stats.gender)
            }
            _ => return,
        };
        let witnesses = w
            .cache
            .active_actors
            .keys()
            .filter(|key| w.cache.simulates((key.1.2, key.1.1)))
            .filter_map(|&key| {
                Guard::witness(w, key, s, tile, invisible, silent)
                    .filter(|guard| attacker != Subject::Mobile(guard.id))
            })
            .collect::<Vec<_>>();
        for guard in witnesses {
            let extra = (s.id.script_owner(&w.map), s.fields.name);
            // A fault in an observer's script cannot undo the original action.
            if let Err(reason) = guard.respond(self, w, attacker.clone(), gender, extra, warn) {
                w.cache.inventory.combat.log(
                    json!({"event":"guard_notification_rejected","actor":guard.id,"reason":reason}),
                );
            }
        }
    }
}

struct Guard {
    id: OriginalId,
    sleeping: bool,
    threshold: Option<i32>,
    gender: i32,
    override_script: i32,
}

impl Guard {
    fn witness(
        w: &InteractiveWorld,
        key: WorldOrder,
        s: &Structure,
        tile: Tile,
        invisible: bool,
        silent: bool,
    ) -> Option<Self> {
        let (r, at) = w.cache.npc(key)?;
        if distance(s.tile, at) > 10 {
            return None;
        }
        let id = r.id;
        let o = r.instance();
        let d = &r.prototype.as_ref()?.defaults;
        let class = o
            .field(144)
            .and_then(FieldValue::scalar)
            .map(|v| v as i32)
            .or(d.social_class);
        const SOCIAL_CLASS_GUARD: i32 = 5;
        if class != Some(SOCIAL_CLASS_GUARD)
            && !(s.notify > 0 && r.script_name() == Some(s.notify as u32))
        {
            return None;
        }
        let (actor, stats) = w.cache.inventory.npc_vitals(id, d, &o);
        if stats.current_health <= 0
            || (stats.current_fatigue <= 0 && actor.critter_flags & 4 == 0)
            || actor.critter_flags & 0x20 != 0
            || actor.spell_flags & 0x0800_0000 != 0
        {
            return None;
        }
        // CE ai_can_hear uses LOUDNESS_SILENT for lockpicks and
        // LOUDNESS_LOUD for damage and lock spells.
        // Sleeping halves perception. Only sight depends on facing.
        let sleeping = actor.critter_flags & 0x1000 != 0;
        let pe = stats.attributes[5];
        let hearing = if sleeping { pe / 2 } else { pe };
        let bonus = if silent { 0 } else { 15 - 2 };
        let audible = (bonus + (hearing - 4).clamp(1, 10)) as u32 / 2;
        let rotation = w
            .cache
            .inventory
            .magick
            .facing(id)
            .or_else(|| r.current_art.value().map(|a| ((a >> 11) & 7) as u8));
        let sees = !sleeping
            && actor.critter_flags & 0x80 == 0
            && (!invisible || pe >= 20 || actor.spell_flags & 0x200 != 0)
            && npc::facing(at, tile)
                .zip(rotation)
                .is_none_or(|(toward, rot)| matches!((toward+8-rot)%8,0..=2|6..=7));
        let range = if sees {
            audible.max(pe.clamp(1, 10) as u32)
        } else {
            audible
        };
        if !reachable(w, at, tile, range) {
            return None;
        }
        let packet = o
            .field(130)
            .and_then(FieldValue::scalar)
            .unwrap_or(d.ai_packet);
        let threshold = w
            .progression_rules()
            .ai_packets
            .get(&packet)
            .map(|ai| ai[10]);
        let appearance = mobile::population::Effective::new(&o, r.prototype.as_deref()).appearance;
        Some(Self {
            id,
            sleeping,
            threshold,
            gender: stats.gender,
            override_script: appearance.dialog_override_script.unwrap_or_default(),
        })
    }

    fn respond(
        &self,
        reader: &mut InventoryReader,
        w: &mut InteractiveWorld,
        attacker: Subject,
        listener: i32,
        extra: (String, Option<u32>),
        warn: bool,
    ) -> Result<(), String> {
        let id = self.id;
        if let Some((entry, allowed)) = reader.actor_script(
            w,
            id,
            Some(attacker),
            Event::CatchingThiefPc,
            "catching_thief_pc",
            Some(extra),
        )? {
            w.cache.inventory.combat.log(entry);
            if !allowed {
                return Ok(());
            }
        }
        if !warn || self.sleeping {
            return w.provoke_actor(id);
        }
        let delta = w.cache.inventory.rules.social(1).apply(-20);
        w.commit_reaction(&mut reader.vfs, &id.key(), delta)?;
        if w.npc_reaction(&id.key())
            .zip(self.threshold)
            .is_some_and(|(score, limit)| score <= limit)
        {
            w.provoke_actor(id)?;
        }
        let text = crate::content::dialogue::Conversation::npc_generic_message(
            &mut reader.vfs,
            self.override_script,
            Some(self.gender),
            listener,
            4000,
        )?;
        w.present_farewell(id.key(), 4000, text, None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed Caladon lamps and original save resources"]
    fn installed_nocturnal_lamp_respawn_survives_nighttime_reload() {
        use crate::content::{save, travel::Clock};
        let tile = (102630, 116943);
        let (mut w, _, mut reader) = npc::tests::prepared_scene("5000", Some(tile), None);
        let sector = tile_sector_id(tile);
        let lamp = *w.cache.entries[&sector]
            .0
            .structures
            .keys()
            .find(|key| key.1.5 == 38)
            .unwrap();
        let lit = |w: &InteractiveWorld| w.cache.entries[&sector].0.lights.active_nocturnal_count();
        assert_eq!(lit(&w), 0);
        assert!(!w.cache.structure(lamp).unwrap().attackable(&w.cache));
        let clock = Clock::new(23);
        w.set_game_hour(clock.hour(Duration::ZERO));
        assert_eq!(lit(&w), 2);
        assert!(w.cache.structure(lamp).unwrap().attackable(&w.cache));
        w.update_ability_time(clock.game_second(Duration::ZERO));
        reader
            .damage_structure(&mut w, lamp, 5, script::Actor::Player)
            .unwrap();
        let respawn = w
            .cache
            .structure(lamp)
            .unwrap()
            .state(&w.cache.door_states)
            .respawn
            .unwrap();
        assert!(w.cache.raster_index(lamp).is_none());
        assert_eq!(lit(&w), 1);

        let store = save::Store::temporary();
        let state = save::State {
            map: w.map.clone(),
            tile,
            facing: w.player_facing().unwrap(),
            camera_offset: None,
            clock: clock.for_save(Duration::ZERO),
            doors: [(w.map.clone(), w.door_states().for_save())].into(),
            scripts: w.script_state().clone(),
            objects: w.save_objects(),
            explored: Default::default(),
            discovered: Default::default(),
            town_notes: Default::default(),
            interrupted_travel: None,
        };
        store
            .quicksave(
                save::Metadata {
                    name: "Caladon lamp".into(),
                    location: w.map.clone(),
                    hours: state.clock.0,
                    saved_at_ms: 0,
                },
                &state,
                &[],
            )
            .unwrap();
        drop(w);
        let saved = store.load("auto").unwrap();
        let (mut w, _, _) = npc::tests::prepared_scene(
            &saved.map,
            Some(saved.tile),
            Some((&saved.objects, &saved.doors[&saved.map], &saved.scripts)),
        );
        w.set_game_hour(Clock::from_save(saved.clock).hour(Duration::ZERO));
        assert_eq!(lit(&w), 1);
        assert!(w.cache.raster_index(lamp).is_none());
        w.update_ability_time(respawn);
        assert_eq!(lit(&w), 2);
        assert!(w.cache.raster_index(lamp).is_some());
        store.remove("auto").unwrap();
        std::fs::remove_dir(store.directory()).unwrap();
    }

    #[test]
    fn unarmed_material_wear_uses_the_original_table() {
        for (material, damage) in [4, 3, 2, 1, 0, 5, 5, 0, 0, 0, 0, 0, 5]
            .into_iter()
            .enumerate()
        {
            assert_eq!(wear(Some(material as u32), None, 0), damage);
        }
    }

    #[test]
    #[ignore = "requires installed armour, flintlock and bullets"]
    fn installed_fumble_preserves_short_ammo_reserve_and_wears_struck_armour() {
        use crate::{content::mobile::population::Property, prototype::SerializedPrototypeId};
        let (mut w, mut reader) = npc::tests::scene_at("5011", Some((80, 102)), None);
        for (prototype, slot) in [(6136, EquipmentSlot::Weapon), (8111, EquipmentSlot::Armor)] {
            let grant = w
                .grant_items(&mut reader.vfs, SerializedPrototypeId(prototype), 1)
                .unwrap();
            let key = grant["items"][0].as_str().unwrap();
            reader
                .change_equipment(&mut w, slot, Some(key), None)
                .unwrap();
            let changes = &mut w.cache.inventory.state.changes;
            let item = &mut changes.get_mut(&parse_id(key).unwrap()).unwrap().item;
            item.effective.flags = Property::Instance(0x00400000);
        }
        let grant = w
            .grant_items(&mut reader.vfs, SerializedPrototypeId(7059), 3)
            .unwrap();
        let bullets = parse_id(grant["items"][0].as_str().unwrap()).unwrap();
        let pc = reader.target(&w, Aim::Player).unwrap();
        let mut apply = |w: &mut InteractiveWorld, flags| {
            let mut messages = vec![];
            reader
                .critical_equipment(
                    w,
                    &pc,
                    script::Actor::Player,
                    flags,
                    critical::Location::Torso,
                    &mut messages,
                )
                .unwrap();
            messages
        };
        let wear = critical::LOST_AMMO | critical::DAMAGE_ARMOR | critical::DAMAGE_WEAPON;
        assert_eq!(apply(&mut w, wear), [json!(7), json!(9)]);
        let inv = &w.cache.inventory;
        assert_eq!(
            inv.worn(None, EquipmentSlot::Armor).unwrap().stats.hp[2],
            10
        );
        assert_eq!(
            inv.worn(None, EquipmentSlot::Weapon).unwrap().stats.hp[2],
            0
        );
        assert_eq!(inv.state.changes[&bullets].item.stats.quantity, Some(3));
        assert_eq!(apply(&mut w, critical::DESTROY_AMMO), [json!(9)]);
        assert_eq!(
            w.cache.inventory.state.changes[&bullets].place,
            Place::Consumed
        );
    }

    #[test]
    #[ignore = "requires installed Torian Kel skeleton and its TakingDamage attachment"]
    fn installed_taking_damage_can_kill_the_attachee() {
        let (mut w, camera, mut reader) =
            npc::tests::prepared_scene("5065", Some((325, 367)), None);
        w.start_placed_player().unwrap();
        w.prepare(&camera, (1280, 720), (0, 0)).unwrap();
        let id = npc::tests::actors(&w, Event::Dialogue, 1653)[0];
        let mut target = reader.fighter(&w, Some(id)).unwrap();
        assert!(target.hp < target.maximum);
        assert!(!reader.allow_actor_damage(&mut w, &mut target, Some(&Subject::Player)));
        assert!(target.hp >= target.maximum && w.corpse_tile(id).is_some());
        // A missing actor's attachment cannot claim its default death effects.
        let absent = OriginalId {
            kind: 2,
            payload: [0xff; 16],
        };
        assert!(reader.dispatch_dying_script(&mut w, absent, None));
        assert_eq!(
            w.combat_report()["history"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()["event"],
            "dying_script_rejected"
        );
    }

    #[test]
    #[ignore = "requires installed church, Short Bow and arrows"]
    fn installed_weapon_counter_spends_arrow_at_projectile_release() {
        use crate::{content::world::WeaponResource, prototype::SerializedPrototypeId};
        let (mut w, mut reader) = npc::tests::scene_at("5017", Some((74, 83)), None);
        let bow = w
            .grant_items(&mut reader.vfs, SerializedPrototypeId(6117), 1)
            .unwrap();
        reader
            .change_equipment(
                &mut w,
                EquipmentSlot::Weapon,
                bow["items"][0].as_str(),
                None,
            )
            .unwrap();
        w.grant_items(&mut reader.vfs, SerializedPrototypeId(7058), 3)
            .unwrap();
        let (_, before) = w.weapon_counter();
        let target = w
            .cache
            .ordered
            .iter()
            .map(|row| row.key)
            .find(|&key| {
                w.cache
                    .structure(key)
                    .is_some_and(|s| s.id == ObjectId::Record((67108865, 89)))
            })
            .unwrap();
        let tile = w.cache.structure(target).unwrap().tile;
        let adjacent = (0..8)
            .filter_map(|dir| interaction::neighbor(tile, dir))
            .find(|&p| reachable(&w, p, tile, 1))
            .unwrap();
        w.cache.player.as_mut().unwrap().relocate(adjacent);
        w.toggle_combat();
        w.set_force_attack(true);
        assert!(w.combat_click(target));
        let revision = w.inventory_revision();
        reader.tick_combat(&mut w, Duration::ZERO);
        assert!(!w.cache.inventory.combat.shots.is_empty());
        assert!(w.inventory_revision() > revision);
        assert_eq!(w.weapon_counter(), (WeaponResource::Arrows, before - 1));
    }

    #[test]
    #[ignore = "requires the installed church and its original control box"]
    fn installed_scenery_attack_order_respects_stance_cooldown_and_turns() {
        let (mut w, mut reader) = npc::tests::scene_at("5017", Some((74, 83)), None);
        let control = w
            .cache
            .ordered
            .iter()
            .map(|r| r.key)
            .find(|&k| {
                w.cache
                    .structure(k)
                    .is_some_and(|s| s.id == ObjectId::Record((67108865, 89)))
            })
            .unwrap();
        let tile = w.cache.structure(control).unwrap().tile;
        let adjacent = (0..8)
            .filter_map(|d| interaction::neighbor(tile, d))
            .find(|&t| reachable(&w, t, tile, 1))
            .unwrap();
        w.cache.player.as_mut().unwrap().relocate(adjacent);
        let wall = w
            .cache
            .ordered
            .iter()
            .find(|r| matches!(r.object_light, ObjectLight::Wall(_)))
            .unwrap()
            .key;
        w.toggle_combat();
        w.set_force_attack(true);
        w.cache.hover = Some(wall);
        assert!(!w.hover_attack_cursor());
        assert!(!w.combat_click(wall));
        w.cache.hover = Some(control);
        assert!(w.hover_attack_cursor());
        assert!(w.combat_click(control));
        w.enable_combat_text(true);
        let damage = |w: &InteractiveWorld| {
            w.cache
                .structure(control)
                .unwrap()
                .state(&w.cache.door_states)
                .damage
        };
        reader.tick_combat(&mut w, Duration::ZERO);
        let first = damage(&w);
        assert!(first > 0, "{}", w.combat_report());
        let _ = w.combat_labels(Duration::ZERO, 14);
        let labels = w.combat_labels(Duration::from_millis(100), 14);
        assert!(labels.iter().any(|l| l.caption
            == CombatCaption::Damage {
                health: first,
                fatigue: 0
            }));
        w.enable_combat_text(false);
        assert!(w.combat_labels(Duration::from_millis(100), 14).is_empty());
        reader.tick_combat(&mut w, Duration::from_millis(80));
        assert_eq!(damage(&w), first);
        w.set_force_attack(false);
        reader.tick_combat(&mut w, Duration::from_secs(4));
        assert!(damage(&w) > first);
        let before_exit = damage(&w);
        w.toggle_combat();
        assert!(!w.combat_ready(), "{}", w.combat_report());
        assert!(!w.hover_attack_cursor());
        reader.tick_combat(&mut w, Duration::from_secs(8));
        assert_eq!(damage(&w), before_exit);

        let foe = *w.cache.active_actors.values().next().unwrap();
        for (turn, fast) in [false, true].into_iter().enumerate() {
            w.set_combat_mode(CombatMode {
                turn_based: true,
                fast_turn_based: fast,
            });
            reader.engage(&mut w, foe, false, None).unwrap();
            w.set_force_attack(true);
            let now = Duration::from_secs(12 + 8 * turn as u64);
            let before = damage(&w);
            let ap = w.combat_ap().unwrap();
            assert!(w.combat_click(control));
            reader.tick_combat(&mut w, now);
            assert!(damage(&w) > before);
            assert!(w.combat_ap().unwrap() < ap);
            let after = damage(&w);
            let remaining = w.combat_ap();
            assert!(w.combat_click(control));
            reader.tick_combat(&mut w, now + Duration::from_millis(1));
            assert_eq!(w.combat_ap(), remaining);
            assert_eq!(damage(&w), after);
            reader.tick_combat(&mut w, now + Duration::from_secs(4));
            assert_eq!(damage(&w), after);
            w.cache.inventory.combat.leave();
        }
        // Leaving the encounter kept fast TB selected. Drawing the weapon
        // again must still spend AP and stop after one order without a foe.
        w.toggle_combat();
        let ap = w.combat_ap().unwrap();
        let before = damage(&w);
        assert!(w.combat_click(control));
        reader.tick_combat(&mut w, Duration::from_secs(28));
        let after = damage(&w);
        assert!(after > before);
        assert!(w.combat_ap().unwrap() < ap);
        reader.tick_combat(&mut w, Duration::from_secs(32));
        assert_eq!(damage(&w), after);

        // Only real time repeats a single order through destruction.
        w.set_turn_based(false);
        assert!(w.combat_ready() && w.combat_ap().is_none());
        assert!(w.combat_click(control));
        for second in (40..440).step_by(4) {
            reader.tick_combat(&mut w, Duration::from_secs(second));
            if !w.can_attack(control) {
                break;
            }
        }
        assert!(
            w.cache
                .structure(control)
                .unwrap()
                .state(&w.cache.door_states)
                .busted
        );
        assert!(w.cache.inventory.combat.repeat_structure.is_none());
        assert!(!w.combat_click(control));
    }

    #[test]
    #[ignore = "requires installed original game data"]
    fn installed_control_box_dispatches_engine_bust_once() {
        let game = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let open = || Vfs::from_game(&game, crate::vfs::Policy::Ce).unwrap();
        let mut vfs = open();
        let catalog = crate::content::maps::Catalog::load(&mut vfs).unwrap();
        let map = catalog.find("5017").unwrap();
        let region = map.files(&mut vfs).unwrap().bounds();
        let tile = (74, 83);
        let camera = region.camera(tile).unwrap();
        let size = (1280, 720);
        let mut stream = WorldStream::new(vfs, map.directory.clone(), region, tile)
            .unwrap()
            .with_player()
            .unwrap();
        stream.prepare(&camera, size).unwrap();
        let mut w = stream.into_interactive(|| {}, false).unwrap();
        w.start_player().unwrap();
        w.prepare(&camera, size, (0, 0)).unwrap();
        let mut reader = InventoryReader::new(open());
        let key_for = |n| {
            w.cache
                .ordered
                .iter()
                .find(|r| {
                    w.cache
                        .structure(r.key)
                        .is_some_and(|s| s.id == ObjectId::Record((67108865, n)))
                })
                .unwrap()
                .key
        };
        let control = key_for(89);
        let engine = key_for(88);
        let before = w.cache.structure(control).unwrap().maximum();
        assert_eq!(before, 200);
        reader
            .damage_structure(&mut w, control, 40, script::Actor::Player)
            .unwrap();
        assert_eq!(
            w.cache
                .structure(control)
                .unwrap()
                .state(&w.cache.door_states)
                .damage,
            40
        );
        reader
            .damage_structure(&mut w, control, 160, script::Actor::Player)
            .unwrap();
        let saved = serde_json::to_value(w.door_states().for_save()).unwrap();
        assert_eq!(
            w.cache
                .structure(engine)
                .unwrap()
                .state(&w.cache.door_states)
                .damage,
            5000
        );
        let scripts = serde_json::to_value(&w.cache.scripts).unwrap();
        assert_eq!(scripts["flags"]["1017"], true);
        let history = w.combat_report()["history"].clone();
        reader
            .damage_structure(&mut w, control, 160, script::Actor::Player)
            .unwrap();
        assert_eq!(w.combat_report()["history"], history);
        assert_eq!(
            serde_json::to_value(w.door_states().for_save()).unwrap(),
            saved
        );
    }
}
