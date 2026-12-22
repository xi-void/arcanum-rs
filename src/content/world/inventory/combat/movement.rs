//! Ordinary actor routes use the same collision, step transaction and directional gait as pursuit.
use super::*;

fn location(n: u64) -> Tile {
    (n as u32, (n >> 32) as u32)
}

struct Schedule {
    goal: Tile,
    waypoint: Option<usize>,
    standpoint: bool,
    wanders: bool,
    range: u32,
}

impl InteractiveWorld {
    fn npc_schedule(&self, resident: &mobile::population::Resident, at: Tile) -> Option<Schedule> {
        let obj = resident.instance();
        if obj.field(129).and_then(FieldValue::reference).is_some() {
            return None;
        }
        let day = (6..21).contains(&self.cache.hour);
        let flags = obj
            .field(128)
            .and_then(FieldValue::scalar)
            .or_else(|| resident.prototype.as_ref()?.defaults.npc_flags)
            .unwrap_or(0);
        if flags & (if day { 2 } else { 4 }) != 0
            && let Some(points) = obj.field(135)
        {
            let point = |n| {
                Some(location(u64::from_le_bytes(
                    points.array_entry(n)?.try_into().ok()?,
                )))
            };
            let index = self
                .cache
                .inventory
                .magick
                .waypoint(resident.id)
                .or_else(|| obj.field(136)?.scalar().map(|n| n as usize))
                .unwrap_or(0);
            if let Some(goal) = point(index).or_else(|| point(0)) {
                let next = (distance(at, goal) <= 3).then(|| {
                    let next = index.saturating_add(1);
                    if point(next).is_some() { next } else { 0 }
                });
                return Some(Schedule {
                    goal: next.and_then(point).unwrap_or(goal),
                    waypoint: next,
                    standpoint: false,
                    wanders: false,
                    range: 3,
                });
            }
        }
        let goal = self
            .cache
            .scripts
            .standpoints
            .get(&resident.id.key())
            .and_then(|pair| pair[usize::from(!day)])
            .or_else(|| match obj.field(if day { 137 } else { 138 }) {
                Some(FieldValue::Wide(n)) if n != 0 => Some(location(n)),
                _ => None,
            })?;
        Some(Schedule {
            goal,
            waypoint: None,
            standpoint: true,
            wanders: flags & 0x1000 != 0,
            range: if flags & 0x3000 == 0 { 1 } else { 4 },
        })
    }

    pub(in crate::content::world) fn wander_center(
        &self,
        resident: &mobile::population::Resident,
        at: Tile,
    ) -> Option<Tile> {
        let s = self.npc_schedule(resident, at)?;
        (s.wanders && distance(at, s.goal) <= s.range).then_some(s.goal)
    }
}

impl InventoryReader {
    // CE ai_timeevent_process settles independent actors at their current
    // shift before running the first heartbeat. Ordinary shift changes walk.
    pub(in crate::content::world) fn settle_npc_schedule(
        &mut self,
        w: &mut InteractiveWorld,
        key: WorldOrder,
    ) -> Result<Option<WorldOrder>, String> {
        let Some((r, at)) = w.cache.npc(key) else {
            return Ok(None);
        };
        let id = r.id;
        if w.cache
            .inventory
            .combat
            .party
            .iter()
            .any(|p| p.actor == Some(id))
            || w.cache.scripts.followers.contains_key(&id.key())
            || w.cache.scripts.walk_targets.contains_key(&id.key())
            || w.cache.inventory.magick.down(id)
            || w.cache
                .inventory
                .combat
                .blocks_gait(Some(id), w.cache.effect_time)
            || w.cache
                .raster_index(key)
                .is_none_or(|i| w.cache.ordered[i].hidden)
            || w.cache.scripts.actor_off(&id.key(), r.initially_off)
            || r.single_generator().is_some()
        {
            return Ok(None);
        }
        let Some(schedule) = w.npc_schedule(r, at) else {
            return Ok(None);
        };
        if distance(at, schedule.goal) <= schedule.range
            || !w
                .cache
                .simulation_sectors()
                .contains(&tile_sector_id(schedule.goal))
        {
            return Ok(None);
        }
        if r.prototype.as_ref().is_none_or(|p| {
            let (actor, stats) = w.cache.inventory.npc_vitals(id, &p.defaults, &r.instance());
            stats.current_health <= 0 || actor.critter_flags & 4 == 0 && stats.current_fatigue <= 0
        }) {
            return Ok(None);
        }
        let dir = w
            .cache
            .inventory
            .magick
            .facing(id)
            .unwrap_or_else(|| ((r.current_art.value().unwrap_or_default() >> 11) & 7) as u8);
        let moved = self.place_actor_facing(w, id, key, at, schedule.goal, dir)?;
        if let Some(next) = schedule.waypoint {
            w.cache.inventory.magick.set_waypoint(id, next);
        }
        Ok(moved)
    }
    /// CE ai_action_perform_combat occasionally withdraws to the packet's minimum range.
    pub(super) fn follower_withdrawal(
        &self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        actor: &Target,
        enemy: Tile,
    ) -> Option<(u8, Tile)> {
        let (npc, _) = w.cache.npc(actor.key?)?;
        let packet = npc
            .instance()
            .field(130)
            .and_then(FieldValue::scalar)
            .or_else(|| Some(npc.prototype.as_ref()?.defaults.ai_packet))?;
        let minimum = w.progression_rules().ai_packets.get(&packet)?[15];
        let close = minimum > 1
            && distance(actor.tile, enemy) < minimum as u32
            && !prevents_movement(actor.spell);
        let inv = &mut w.cache.inventory;
        let index = inv.combat.party.iter().position(|p| p.actor == Some(id))?;
        let retreat =
            close && (inv.combat.party[index].withdrawing || inv.skill_random.below(20) == 0);
        let step = retreat
            .then(|| combat_step(w, actor, enemy, true))
            .flatten();
        w.cache.inventory.combat.party[index].withdrawing = step.is_some();
        step
    }

    pub(super) fn ordinary_movement(
        &mut self,
        w: &mut InteractiveWorld,
        now: Duration,
        pc: Tile,
    ) -> bool {
        let c = &mut w.cache.inventory.combat;
        if now < c.next_ordinary {
            return false;
        }
        c.ordinary_due = None;
        c.next_ordinary = now
            + Duration::from_millis(if w.cache.scripts.followers.is_empty() {
                160
            } else {
                80
            });
        let in_combat = c.active();
        if w.unconscious() || w.ability.casting.is_some() {
            return false;
        }
        let check_loyalty = !in_combat
            && !w.cache.scripts.followers.is_empty()
            && now >= w.cache.inventory.combat.next_loyalty;
        let player = check_loyalty.then(|| w.character_statistics());
        if check_loyalty {
            w.cache.inventory.combat.next_loyalty = now + Duration::from_secs(2);
        }
        let mut departures = Vec::new();
        let mut routes = Vec::new();
        let mut changing_shift = BTreeSet::new();
        let mut arrived = Vec::new();
        let mut followers = Vec::new();
        for r in w.cache.mobile_rasters() {
            let Some((resident, at)) = w.cache.npc(r.key) else {
                continue;
            };
            if r.hidden || !w.cache.simulates(at) || w.cache.inventory.magick.down(resident.id) {
                continue;
            }
            if in_combat {
                if w.cache.inventory.combat.contains_actor(resident.id)
                    || !w
                        .cache
                        .scripts
                        .walk_targets
                        .contains_key(&resident.id.key())
                {
                    continue;
                }
            } else if let Some(member) = w.cache.scripts.followers.get(&resident.id.key()) {
                if member.waiting || member.dead {
                    continue;
                }
                let actor_key = resident.id.key();
                if !member.forced
                    && let Some(pc) = player.as_ref().filter(|s| s.skills[11].training < 3)
                    && let Some(d) = resident.prototype.as_ref().map(|p| &p.defaults)
                {
                    let o = resident.instance();
                    let field = |i| o.field(i).and_then(FieldValue::scalar);
                    let (actor, stats) = w.cache.inventory.npc_vitals(resident.id, d, &o);
                    if actor.spell_flags & 0x08000000 == 0
                        && let Some(packet) = w
                            .progression_rules()
                            .ai_packets
                            .get(&field(130).unwrap_or(d.ai_packet))
                        && let Some(reaction) = npc::NpcReaction::new(
                            &o,
                            d,
                            actor.critter_flags,
                            actor.spell_flags,
                            &stats,
                        )
                        .score(w, pc, &actor_key)
                        && let Err(reason) = crate::content::script::party::eligibility(
                            packet,
                            reaction,
                            [pc.level, stats.level],
                            [pc.alignment, stats.alignment],
                        )
                    {
                        departures.push((actor_key, reason.message().1));
                        continue;
                    }
                }
                followers.push(resident.id);
            }
            if let Some(&goal) = w.cache.scripts.walk_targets.get(&resident.id.key()) {
                if at != goal {
                    routes.push((resident.id, at, goal, None, false));
                } else {
                    arrived.push(resident.id);
                }
                continue;
            }
            if let Some(orders) = w.follower_orders(resident.id) {
                if let Some((goal, retreat)) = orders.route(at, pc, distance(at, pc)) {
                    routes.push((resident.id, at, goal, None, retreat));
                } else if orders.destination == Some(at) {
                    arrived.push(resident.id);
                }
                continue;
            }
            if distance(at, pc) > crate::content::world::heartbeat::AI_RANGE {
                continue;
            }
            if let Some(s) = w.npc_schedule(resident, at) {
                if s.standpoint && matches!(w.cache.hour, 6 | 21) {
                    changing_shift.insert((resident.id, s.goal));
                }
                if distance(at, s.goal) > s.range {
                    routes.push((resident.id, at, s.goal, s.waypoint, false))
                } else if s.wanders
                    && let Some(goal) = w.heartbeats.wander_goal(resident.id)
                    && goal != at
                    && distance(goal, s.goal) <= s.range
                {
                    routes.push((resident.id, at, goal, None, false))
                }
            }
        }
        if !in_combat {
            for (id, tile) in w
                .cache
                .inventory
                .magick
                .following_summons(&w.map, &w.cache.inventory.state)
            {
                let orders = w.follower_orders(id).copied().unwrap_or_default();
                if let Some((goal, retreat)) = orders.route(tile, pc, distance(tile, pc)) {
                    routes.push((id, tile, goal, None, retreat));
                } else if orders.destination == Some(tile) {
                    arrived.push(id);
                }
            }
        }
        for id in arrived {
            if w.cache.scripts.walk_targets.remove(&id.key()).is_some() {
                w.cache.scripts.running_to_tile.remove(&id.key());
                continue;
            }
            if let Some(orders) = w.follower_orders_mut(id) {
                orders.destination = None;
            }
        }
        let mut moved = !departures.is_empty();
        for (id, reason) in departures {
            w.cache.scripts.followers.remove(&id);
            w.cache.scripts.jilted.insert(id.clone());
            w.cache
                .inventory
                .combat
                .log(json!({"event":"follower_departed","actor":id,"reason":reason}));
            w.ability.message = reason.into();
        }
        for id in followers {
            if self.follower_cast(w, id, None, now) {
                moved = true;
                w.cache.inventory.combat.ordinary_due = Some(now + Duration::from_secs(1));
            }
        }
        w.cache
            .inventory
            .combat
            .departing
            .retain(|route| changing_shift.contains(route));
        w.cache
            .inventory
            .combat
            .blocked_routes
            .retain(|_, (_, _, due)| *due > now);
        for (id, at, destination, waypoint, retreat) in routes {
            let c = &mut w.cache.inventory.combat;
            c.ordinary_due = Some(c.next_ordinary);
            if c.blocked_routes
                .get(&id)
                .is_some_and(|&(from, to, _)| (from, to) == (at, destination))
            {
                continue;
            }
            // ai_standpoints_process staggers departures during the first
            // hour of each shift. Once walking, finish the accepted order.
            let retry =
                now + Duration::from_millis(250 + 4750 * u64::from(distance(at, pc).min(30)) / 30);
            if changing_shift.contains(&(id, destination))
                && !c.departing.contains(&(id, destination))
            {
                if w.cache.inventory.skill_random.below(1000) != 0 {
                    c.blocked_routes.insert(id, (at, destination, retry));
                    continue;
                }
                c.departing.insert((id, destination));
            }
            if c.actor_busy_for_spell(id, now) {
                continue;
            }
            let Ok(t) = self.fighter(w, Some(id)) else {
                continue;
            };
            if t.unable() || prevents_movement(t.spell) {
                continue;
            }
            // A separated member walks towards the leader through a short loaded section of the route.
            // Only request an intermediate tile when the two sectors do not touch.
            let range = distance(at, destination);
            let goal = if destination == pc && range > 64 {
                let along = |a: u32, b: u32| {
                    (i64::from(a) + (i64::from(b) - i64::from(a)) * 16 / i64::from(range)) as u32
                };
                (along(at.0, destination.0), along(at.1, destination.1))
            } else {
                destination
            };
            let door_user = t.key.and_then(|key| {
                let (resident, _) = w.cache.npc(key)?;
                let packet = resident
                    .instance()
                    .field(130)
                    .and_then(FieldValue::scalar)
                    .or_else(|| Some(resident.prototype.as_ref()?.defaults.ai_packet))?;
                if retreat || w.progression_rules().ai_packets.get(&packet)?[16] == 0 {
                    return None;
                }
                let following = w.follower_orders(id).is_some();
                Some(interaction::NpcDoorAccess {
                    actor: crate::content::script::Actor::Npc(id, resident.script_name()),
                    following,
                    keys: w.npc_keys(id, following),
                    can_jump: actor_can_jump_window(w, &t),
                })
            });
            let step = if let Some(user) = door_user {
                match w.cache.npc_door_step(at, goal, now, &user) {
                    Some(interaction::NpcDoorStep::Move(dir, to)) => Some((dir, to)),
                    Some(interaction::NpcDoorStep::Opened(sound)) => {
                        if let Some(sound) = sound {
                            w.queue_sound(SoundEvent::Effect(sound));
                        }
                        moved = true;
                        continue;
                    }
                    None => None,
                }
            } else {
                combat_step(w, &t, goal, retreat)
            };
            if step.is_none() && !retreat {
                // Retry a failed order on CE's distance-dependent AI cadence.
                // No failure is permanent: keys, scripts and occupancy can all
                // change between attempts. A different destination is immediate.
                w.cache
                    .inventory
                    .combat
                    .blocked_routes
                    .insert(id, (at, destination, retry));
            }
            if let Some((dir, to)) = step {
                // Party travel can place followers on the leader. When spreading
                // out, keep a walkable edge for the leader to leave the landing.
                if retreat && at == pc && destination == pc {
                    let can_jump = w.cache.player_can_jump_window();
                    let exit = [1, 3, 5, 7].into_iter().any(|dir| {
                        collision::step(pc, dir, |tile| {
                            let cell = SectorCache::player_cell(
                                &w.cache.entries,
                                &w.cache.door_states,
                                tile,
                            )?
                            .for_window_traversal(can_jump);
                            Some(if tile == to { cell.occupied() } else { cell })
                        })
                        .is_some()
                    });
                    if !exit {
                        continue;
                    }
                }
                match w.unconceal_for_action(&t, now).and_then(|started| {
                    if started {
                        Ok(false)
                    } else {
                        self.walk_actor(w, &t, id, dir, to, now).map(|_| true)
                    }
                }) {
                    Ok(stepped) => {
                        moved = true;
                        if stepped && let Some(n) = waypoint {
                            w.cache.inventory.magick.set_waypoint(id, n)
                        }
                    }
                    Err(reason) => {
                        w.cache.inventory.combat.log(
                            json!({"event":"animation_unavailable","actor":id,"reason":reason}),
                        )
                    }
                }
            }
        }
        moved
    }
}
