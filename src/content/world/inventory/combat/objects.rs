//! CE combat_hit, combat_dmg, combat_apply_weapon_wear and object_bust.
use super::*;
use crate::content::script::{self, Attachment, Event, Invocation, Outcome, SceneryAction, Script};
use destruction::{Damage, ObjectId};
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
            names: nearby.iter().map(|v| v.1).collect(),
            tiles: nearby.iter().map(|v| v.2).collect(),
            actions: vec![],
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
        let execution = program
            .execute(&invocation, staged)
            .map_err(|e| format!("{}: {e}", program.source))?;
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
            w.cache.scripts = state;
        }
        for event in self.events {
            w.cache.inventory.combat.log(event)
        }
        for effect in self.actions {
            match effect {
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
            return Ok(w.cache.inventory.strike(a, t, weapon, ammo));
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
            damage = weapon.roll_channels(a.spell, &mut inv.skill_random);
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
                    self.wear_weapon(w, id, wear_amount)?;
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
        t.hp = damage;
        t.item = Some(item);
        w.cache.activate(&w.cache.active.clone());
        callbacks.commit(self, w, t.key, &mut pending);
        self.apply_damage_queue(w, pending)
    }
    fn wear_weapon(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        wear: i32,
    ) -> Result<(), String> {
        if wear == 0 {
            return Ok(());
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
            return Ok(());
        }
        // A broken weapon keeps its identity. CE tries the backpack, then the wielder's tile.
        let mut broken = item.clone();
        let tile = w.cache.player.as_ref().ok_or("Missing wielder")?.tile();
        let mut callbacks = Callbacks::item(&broken, tile, script::Actor::Player);
        callbacks.invoke(self, w, 1, Event::Bust)?;
        broken.set_broken();
        let layout =
            w.records(&mut self.vfs)
                .layout(&w.cache.inventory.state, &Owner::Player, None)?;
        let slot = layout
            .grid
            .fit(id, broken.footprint.cells, Owner::Player.rows(), None);
        let place = if slot.is_some() {
            Place::Owned(Owner::Player)
        } else {
            let tile = w.cache.player.as_ref().ok_or("Missing wielder")?.tile();
            let art = w
                .records(&mut self.vfs)
                .ground_art(&broken, tile, w.reference)?;
            w.cache.inventory.ground.insert(id, art);
            Place::Ground(w.map.clone(), tile)
        };
        w.cache.inventory.wielded.remove(&id);
        w.cache.inventory.state.put(broken, place, slot);
        w.cache.update_character_movement();
        let mut pending = DamageQueue::new();
        callbacks.commit(self, w, None, &mut pending);
        self.apply_damage_queue(w, pending)
    }

    pub(in crate::content::world::inventory) fn damage_structure(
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
            if !s.eligible(&w.cache.door_states) {
                continue;
            }
            let old = s.state(&w.cache.door_states);
            let damage = old
                .damage
                .saturating_add(amount.saturating_sub(s.reduction()).max(0));
            let busted = damage >= s.maximum();
            let owner = match s.id {
                ObjectId::Container(id) => id.key(),
                ObjectId::Record(_) => format!("{}/{}", w.map, s.id.label()),
            };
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
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            reader.tick_combat(&mut w, now + Duration::from_secs(4));
            assert_eq!(damage(&w), after);
            w.cache.inventory.combat.leave();
        }
        w.toggle_combat();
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
