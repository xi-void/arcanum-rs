//! Directional actor poses sampled by the world renderer and pointer picking.
use super::*;
use crate::content::player::{gait_period, stride_offset, tile_period};

pub(super) enum FallStart {
    New,
    Resume(Duration),
    Settled,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) enum FatigueMotion {
    Falling(u32),
    Prone,
    Rising(u32),
}

#[derive(Clone, Copy)]
enum Action {
    Strike,
    Unconceal {
        elapsed: Duration,
    },
    Fall {
        dead: bool,
        settled: bool,
        vanish: bool,
        elapsed: Duration,
    },
    GetUp {
        elapsed: Duration,
    },
    Walk {
        delta: (i32, i32),
        duration: Duration,
        period: Duration,
        phase: Duration,
    },
}
#[derive(Clone)]
pub(super) struct Motion {
    clip: Arc<FrameLoop>,
    start: Duration,
    dir: u8,
    action: Action,
}
impl Motion {
    fn index(&self, now: Duration) -> Option<usize> {
        let elapsed = now.saturating_sub(self.start);
        match self.action {
            Action::Walk {
                duration,
                period,
                phase,
                ..
            } => (elapsed < duration).then(|| {
                ((phase + elapsed).as_nanos() / period.as_nanos() % self.clip.frames.len() as u128)
                    as usize
            }),
            Action::Strike => self.clip.one_shot_index(elapsed),
            Action::Unconceal { elapsed: prior } | Action::GetUp { elapsed: prior } => {
                self.clip.one_shot_index(prior + elapsed)
            }
            Action::Fall {
                settled,
                elapsed: prior,
                ..
            } => Some(if settled {
                self.clip.frames.len() - 1
            } else {
                self.clip
                    .one_shot_index(elapsed + prior)
                    .unwrap_or(self.clip.frames.len() - 1)
            }),
        }
    }
    pub(super) fn animating(&self, now: Duration) -> bool {
        match self.action {
            // A permanent corpse holds its last frame. A disappearing actor
            // still needs to display that frame for its full authored period.
            Action::Fall {
                vanish: true,
                settled,
                elapsed,
                ..
            } => {
                !settled
                    && self
                        .clip
                        .one_shot_index(elapsed + now.saturating_sub(self.start))
                        .is_some()
            }
            Action::Fall { settled, .. } => {
                !settled && self.index(now) != Some(self.clip.frames.len() - 1)
            }
            _ => self.index(now).is_some(),
        }
    }
    pub(super) fn awaiting_frame(&self, now: Duration) -> bool {
        matches!(self.action, Action::Fall { settled: false, .. }) || self.animating(now)
    }
    pub(super) fn needs_redraw(&self, last: Option<Duration>, now: Duration) -> bool {
        self.animating(now) || last.is_some_and(|t| self.animating(t))
    }
    pub(super) fn settle(&mut self, now: Duration) -> bool {
        if !self.animating(now)
            && let Action::Fall { settled, .. } = &mut self.action
            && !*settled
        {
            *settled = true;
            return true;
        }
        false
    }
    pub(super) fn marker(&self) -> Duration {
        let n = self.clip.frames[0]
            .decoded
            .action_frame
            .clamp(0, self.clip.frames.len() as i32 - 1);
        self.start + self.clip.period() * n as u32
    }
    pub(super) fn hold(&self) -> bool {
        matches!(self.action, Action::Fall { .. })
    }
    pub(super) fn dead(&self) -> bool {
        matches!(self.action, Action::Fall { dead: true, .. })
    }
    fn fatigue_motion(&self, now: Duration) -> Option<FatigueMotion> {
        let age = |prior: Duration| {
            (prior + now.saturating_sub(self.start))
                .as_millis()
                .min(u32::MAX.into()) as u32
        };
        match self.action {
            Action::Fall {
                dead: false,
                elapsed,
                ..
            } if self.animating(now) => Some(FatigueMotion::Falling(age(elapsed))),
            Action::Fall { dead: false, .. } => Some(FatigueMotion::Prone),
            Action::GetUp { elapsed } if self.animating(now) => {
                Some(FatigueMotion::Rising(age(elapsed)))
            }
            _ => None,
        }
    }
    pub(super) fn unconcealing(&self, now: Duration) -> bool {
        matches!(self.action, Action::Unconceal { .. }) && self.animating(now)
    }
    fn offset(&self, now: Duration) -> (i32, i32) {
        if let Action::Walk {
            delta, duration, ..
        } = self.action
        {
            let moved = stride_offset(delta, now.saturating_sub(self.start), duration);
            (moved.0 - delta.0, moved.1 - delta.1)
        } else {
            (0, 0)
        }
    }
    pub(super) fn adjoining_step(&self, now: Duration) -> bool {
        matches!(self.action, Action::Walk { duration, .. } if now <= self.start + duration + Duration::from_millis(160))
    }
    fn continuation(&self, dir: u8, now: Duration) -> Duration {
        if let Action::Walk {
            phase, duration, ..
        } = self.action
            && self.dir == dir
            && self.adjoining_step(now)
        {
            phase + duration
        } else {
            Duration::ZERO
        }
    }
}
impl Combat {
    pub(super) fn player_striking(&self, now: Duration) -> bool {
        self.poses
            .get(&None)
            .is_some_and(|p| matches!(p.action, Action::Strike) && p.animating(now))
    }

    pub(in crate::content::world) fn blocks_gait(&self, actor: Actor, now: Duration) -> bool {
        self.poses.get(&actor).is_some_and(Motion::hold) || self.getting_up(actor, now)
    }

    pub(in crate::content::world) fn getting_up(&self, actor: Actor, now: Duration) -> bool {
        self.poses
            .get(&actor)
            .is_some_and(|p| matches!(p.action, Action::GetUp { .. }) && p.animating(now))
    }

    pub(in crate::content::world) fn unconcealing(&self, actor: Actor, now: Duration) -> bool {
        self.poses.get(&actor).is_some_and(|p| p.unconcealing(now))
    }

    pub(in crate::content::world::inventory) fn snapshot(&self, now: Duration) -> Self {
        let mut saved = self.clone();
        for cast in &mut saved.casts {
            cast.snapshot_clock(now);
        }
        saved.floaters = Default::default();
        for &id in &self.falls {
            saved.fall_progress.push((id, 0));
        }
        for (id, p) in &self.poses {
            if let Some(motion) = p.fatigue_motion(now) {
                saved.fatigue_progress.push((*id, motion));
            }
            if let Some(id) = id
                && let Action::Unconceal { elapsed } = p.action
                && p.animating(now)
            {
                saved.unconceal_progress.push((
                    *id,
                    (elapsed + now.saturating_sub(p.start)).as_millis() as u64,
                ));
            }
            if let Some(id) = id
                && let Action::Fall {
                    dead: true,
                    elapsed,
                    ..
                } = p.action
                && p.animating(now)
            {
                saved.fall_progress.push((
                    *id,
                    (elapsed + now.saturating_sub(p.start)).as_millis() as u64,
                ));
            }
        }
        saved
    }
    pub(in crate::content::world) fn sprite(
        &self,
        actor: Actor,
        now: Duration,
    ) -> Option<(&Arc<LoadedFrame>, (i32, i32))> {
        let p = self.poses.get(&actor)?;
        Some((&p.clip.frames[p.index(now)?], p.offset(now)))
    }
    pub(in crate::content::world) fn pose(
        &self,
        actor: Actor,
        now: Duration,
    ) -> Option<&Arc<LoadedFrame>> {
        Some(self.sprite(actor, now)?.0)
    }
    pub(in crate::content::world::inventory) fn prone(&self, id: OriginalId) -> bool {
        self.poses.get(&Some(id)).is_some_and(|pose| pose.hold())
    }
    pub(in crate::content::world::inventory) fn falling(
        &self,
        id: OriginalId,
        now: Duration,
    ) -> bool {
        self.fall_progress.iter().any(|(saved, _)| *saved == id)
            || self.falls.contains(&id)
            || self
                .poses
                .get(&Some(id))
                .is_some_and(|p| p.dead() && p.animating(now))
    }
    pub(in crate::content::world) fn player_corpse(&self, now: Duration) -> bool {
        self.poses
            .get(&None)
            .is_some_and(|p| p.dead() && !p.animating(now))
    }

    pub(super) fn pose_report(&self, now: Duration) -> Value {
        json!(self.poses.iter().map(|(id,p)|json!({"actor":subject(*id),"path":p.clip.frames[0].source.virtual_path,
            "frame":p.index(now),"frames":p.clip.frames.len(),"facing":p.dir,"offset":p.offset(now),"down":p.hold(),"dead":p.dead(),
            "action": match p.action {Action::Walk{..}=>"walk",Action::Strike=>"attack",Action::GetUp{..}=>"get_up",Action::Unconceal{..}=>"unconceal",Action::Fall{..} if p.animating(now)=>"fall",Action::Fall{dead:true,..}=>"corpse",Action::Fall{..}=>"prone"}})).collect::<Vec<_>>())
    }
}
impl InteractiveWorld {
    pub(super) fn fatigue_stamp(&self) -> (u64, u64, i32) {
        let inv = &self.cache.inventory;
        (
            inv.revision,
            self.cache.activations,
            inv.character.fatigue_damage,
        )
    }

    pub fn player_is_dead(&self) -> bool {
        self.playing() && self.character_statistics().current_health <= 0
    }

    fn unconceal_motion(
        &self,
        key: WorldOrder,
        start: Duration,
        elapsed: Duration,
    ) -> Option<Motion> {
        let resident = self.cache.npc(key)?.0;
        Some(Motion {
            clip: resident.concealment.clone()?,
            dir: ((resident.current_art.value()? >> 11) & 7) as u8,
            start,
            action: Action::Unconceal { elapsed },
        })
    }

    pub(super) fn restore_unconcealment(&mut self, now: Duration) {
        for (id, ms) in std::mem::take(&mut self.cache.inventory.combat.unconceal_progress) {
            if self.cache.inventory.magick.down(id) {
                continue;
            }
            if let Some(key) = self.actor_order(id) {
                if let Some(motion) = self.unconceal_motion(key, now, Duration::from_millis(ms)) {
                    self.cache.inventory.combat.poses.insert(Some(id), motion);
                }
            } else {
                self.cache
                    .inventory
                    .combat
                    .unconceal_progress
                    .push((id, ms));
            }
        }
    }

    pub(super) fn unconceal_for_action(
        &mut self,
        actor: &Target,
        now: Duration,
    ) -> Result<bool, String> {
        let Subject::Mobile(id) = actor.subject else {
            return Ok(false);
        };
        if actor.critter & mobile::CONCEALED == 0 {
            return Ok(false);
        }
        let Some(motion) = actor
            .key
            .and_then(|key| self.unconceal_motion(key, now, Duration::ZERO))
        else {
            return Ok(false);
        };
        let inv = &mut self.cache.inventory;
        inv.combat.check(Some(id), 2, 0)?;
        inv.pay_combat_ap(Some(id), 2);
        // Commit the paid goal to this identity. Restoring a save resumes its
        // animation without charging again or putting the actor back underground.
        inv.permanent_flags(
            &actor.subject,
            crate::content::magick::Field::Critter,
            mobile::CONCEALED | mobile::MOVING_SILENTLY,
            false,
        );
        inv.combat.poses.insert(Some(id), motion);
        inv.revision += 1;
        self.cache.activate(&self.cache.active.clone());
        Ok(true)
    }
}
impl InventoryReader {
    /// Reconcile both encounter and ordinary actors against their authoritative vitals.
    /// Repeated animation frames do not require re-reading character or equipment stats.
    pub(in crate::content::world::inventory) fn sync_fatigue_poses(
        &mut self,
        w: &mut InteractiveWorld,
        now: Duration,
    ) -> bool {
        let inv = &w.cache.inventory;
        let stamp = w.fatigue_stamp();
        if inv.combat.fatigue_checked == Some(stamp) || w.cache.player.is_none() {
            return false;
        }
        let mut actors = Vec::new();
        if inv.character.fatigue_damage > 0 || inv.combat.poses.contains_key(&None) {
            actors.push(None);
        }
        for (&key, &id) in &w.cache.active_actors {
            if !w.cache.simulates((key.1.2, key.1.1)) {
                continue;
            }
            if inv.magick.actor_fatigue_damage(id).unwrap_or_else(|| {
                w.cache
                    .npc(key)
                    .map_or(0, |(r, _)| r.initial_fatigue_damage)
            }) > 0
                || inv
                    .combat
                    .poses
                    .get(&Some(id))
                    .is_some_and(|p| p.hold() && !p.dead())
            {
                actors.push(Some(id));
            }
        }
        let combat = &mut w.cache.inventory.combat;
        combat.fatigue_checked = Some(stamp);
        let restored = std::mem::take(&mut combat.restoring_fatigue);
        let mut progress: BTreeMap<_, _> = std::mem::take(&mut combat.fatigue_progress)
            .into_iter()
            .collect();
        actors.extend(progress.keys().copied());
        actors.sort_unstable();
        actors.dedup();
        let mut changed = false;
        for actor in actors {
            if let Ok(t) = self.fighter(w, actor) {
                let saved = progress.remove(&actor);
                if t.hp < t.maximum {
                    changed |= self.sync_fatigue_pose(w, actor, &t, now, saved, restored);
                }
            }
        }
        w.cache.inventory.combat.fatigue_progress.extend(progress);
        changed
    }

    fn sync_fatigue_pose(
        &mut self,
        w: &mut InteractiveWorld,
        actor: Actor,
        t: &Target,
        now: Duration,
        saved: Option<FatigueMotion>,
        restored: bool,
    ) -> bool {
        let pose = w.cache.inventory.combat.poses.get(&actor);
        let prone = pose.is_some_and(|p| p.hold() && !p.dead());
        if t.exhausted() && !prone {
            if actor.is_none() {
                w.interrupt_player_movement();
            }
            let start = match saved {
                Some(FatigueMotion::Falling(ms)) => {
                    FallStart::Resume(Duration::from_millis(ms.into()))
                }
                Some(FatigueMotion::Prone) => FallStart::Settled,
                None if restored => FallStart::Settled,
                _ => FallStart::New,
            };
            self.start_fall(w, actor, now, false, start);
            return true;
        } else if !t.unable() && (prone || saved.is_some()) {
            let dir = pose
                .map(|p| p.dir)
                .unwrap_or_else(|| self.fall_direction(w, actor));
            let elapsed = if let Some(FatigueMotion::Rising(ms)) = saved {
                Duration::from_millis(ms.into())
            } else {
                Duration::ZERO
            };
            let clip = self.actor_clip(w, actor, None, dir, &[8]);
            // A missing get-up clip must still release the held fall.
            w.cache.inventory.combat.poses.remove(&actor);
            self.install_pose(w, actor, dir, now, Action::GetUp { elapsed }, clip);
            return true;
        }
        false
    }

    /// Begin (or observe) the local PC's existing dying goal. The returned play
    /// time is when its directional ART reaches the held final frame.
    pub fn player_death_frame(
        &mut self,
        w: &mut InteractiveWorld,
        now: Duration,
    ) -> Result<Option<Duration>, String> {
        if !w.player_is_dead() {
            let poses = &mut w.cache.inventory.combat.poses;
            if poses.get(&None).is_some_and(Motion::dead) {
                poses.remove(&None);
            }
            return Ok(None);
        }
        w.cancel_player_route();
        w.cache.inventory.combat.leave();
        self.downed_pose(w, None, now, true);
        let motion = w
            .cache
            .inventory
            .combat
            .poses
            .get(&None)
            .filter(|p| p.dead())
            .ok_or("Player death animation unavailable (see combat history)")?;
        Ok(Some(
            motion.start + motion.clip.period() * (motion.clip.frames.len() - 1) as u32,
        ))
    }

    fn actor_clip(
        &mut self,
        w: &InteractiveWorld,
        id: Actor,
        weapon: Option<u8>,
        dir: u8,
        actions: &[u8],
    ) -> Result<Arc<FrameLoop>, String> {
        let frame = if let Some(id) = id {
            let Some(Aim::Object(key)) = Self::subject_aim(w, &Subject::Mobile(id)) else {
                return Err("Actor outside the loaded map".into());
            };
            &w.cache.ordered[w
                .cache
                .ordered
                .binary_search_by_key(&key, |r| r.key)
                .map_err(|_| "Missing actor raster")?]
            .frame
        } else {
            let player = w.cache.player.as_ref().ok_or("Missing player")?;
            w.cache
                .form_asset(w.cache.effect_time)
                .unwrap_or(player.sample(w.cache.effect_time).asset)
        };
        let path = &frame.source.virtual_path;
        let stem = path
            .strip_suffix(".art")
            .and_then(|s| s.get(..s.len().checked_sub(2)?))
            .ok_or("Invalid critter ART path")?;
        let weapon_code = match weapon {
            Some(kind) => b"abcdefghijkxynz"
                .get(usize::from(kind))
                .copied()
                .unwrap_or(b'b'),
            None => path.as_bytes()[stem.len()],
        };
        for &anim in actions {
            for code in [weapon_code, b'b', b'a'] {
                let path = format!("{stem}{}{}.art", char::from(code), char::from(b'a' + anim));
                if self
                    .vfs
                    .resolve(&path)
                    .map_err(|e| e.to_string())?
                    .winner()
                    .is_none()
                {
                    continue;
                }
                let pose = mobile::Pose::new(u32::from(frame.decoded.stored_palette) << 4, path)
                    .in_direction(dir);
                return casting::motion_clip(&mut self.vfs, &mut self.frames, &pose);
            }
        }
        Err(format!(
            "No directional ART for {path}, actions {actions:?}, weapon code {}",
            char::from(weapon_code)
        ))
    }
    pub(super) fn strike_pose(
        &mut self,
        w: &mut InteractiveWorld,
        id: Actor,
        weapon: u8,
        dir: u8,
        now: Duration,
    ) {
        if let Some(id) = id {
            w.cache.inventory.magick.face(id, dir)
        }
        let clip = self.actor_clip(w, id, Some(weapon), dir, &[20]);
        self.install_pose(w, id, dir, now, Action::Strike, clip);
    }
    fn install_pose(
        &self,
        w: &mut InteractiveWorld,
        id: Actor,
        dir: u8,
        now: Duration,
        action: Action,
        clip: Result<Arc<FrameLoop>, String>,
    ) {
        let c = &mut w.cache.inventory.combat;
        match clip {
            Ok(clip) => {
                c.poses.insert(
                    id,
                    Motion {
                        clip,
                        start: now,
                        dir,
                        action,
                    },
                );
            }
            Err(reason) => {
                c.log(json!({"event":"animation_unavailable","actor":subject(id),"reason":reason}))
            }
        }
    }
    pub(super) fn downed_pose(
        &mut self,
        w: &mut InteractiveWorld,
        id: Actor,
        now: Duration,
        dead: bool,
    ) {
        if w.cache
            .inventory
            .combat
            .poses
            .get(&id)
            .is_some_and(|p| p.hold() && p.dead() == dead)
        {
            return;
        }
        // A corpse re-entering view resumes its final pose. Only a fresh lethal hit starts a fall.
        let fresh = id.is_some_and(|id| w.cache.inventory.combat.falls.remove(&id));
        let start = if dead && id.is_some() && !fresh {
            FallStart::Settled
        } else {
            FallStart::New
        };
        self.start_fall(w, id, now, dead, start);
    }
    pub(super) fn start_fall(
        &mut self,
        w: &mut InteractiveWorld,
        id: Actor,
        now: Duration,
        dead: bool,
        start: FallStart,
    ) {
        if id.is_some_and(|id| {
            w.cache.inventory.magick.destroying(id)
                || dead && w.cache.inventory.magick.death_handled_by_script(id)
        }) {
            w.cache.inventory.combat.poses.remove(&id);
            return;
        }
        let dir = self.fall_direction(w, id);
        let anim = if dead {
            id.map_or_else(
                || w.cache.inventory.combat.player_death_anim.unwrap_or(7),
                |id| w.cache.inventory.magick.death_anim(id),
            )
        } else {
            7
        };
        let clip = self.actor_clip(w, id, dead.then_some(0), dir, &[anim, 7]);
        if dead
            && matches!(start, FallStart::New)
            && let Ok(t) = self.fighter(w, id)
        {
            w.death_sound(id, t.sound, anim);
        }
        self.install_pose(
            w,
            id,
            dir,
            now,
            Action::Fall {
                dead,
                vanish: dead && id.is_some_and(|id| w.cache.inventory.magick.vanish_after_fall(id)),
                settled: matches!(start, FallStart::Settled),
                elapsed: if let FallStart::Resume(age) = start {
                    age
                } else {
                    Duration::ZERO
                },
            },
            clip,
        );
    }

    fn fall_direction(&self, w: &InteractiveWorld, id: Actor) -> u8 {
        let Some(id) = id else {
            return w.cache.player.as_ref().map_or(4, Player::facing);
        };
        w.cache
            .inventory
            .magick
            .facing(id)
            .or_else(|| {
                let k = w.actor_order(id)?;
                w.cache
                    .npc(k)
                    .and_then(|(r, _)| r.current_art.value().map(|a| ((a >> 11) & 7) as u8))
                    .or_else(|| w.cache.ordered.iter().find(|r| r.key == k)?.facing)
            })
            .unwrap_or(4)
    }
    pub(super) fn walk_actor(
        &mut self,
        w: &mut InteractiveWorld,
        t: &Target,
        id: OriginalId,
        dir: u8,
        to: Tile,
        now: Duration,
    ) -> Result<Duration, String> {
        let key = t.key.ok_or("No actor raster")?;
        if let Some(trap) = w.cache.floor_trap(to).cloned()
            && w.cache.spot_trap(&trap, Some(t))
        {
            w.cache.activate(&w.cache.active.clone());
            return Err("Actor spotted a trap".into());
        }
        let gait = if w.cache.inventory.combat.instant_movement(Some(id)) {
            None
        } else {
            let fighting = w.cache.inventory.combat.contains_actor(id);
            let weapon = if fighting {
                w.cache.inventory.weapon(Some(id), t).art
            } else {
                0
            };
            let run = !fighting
                && (w.cache.scripts.running_to_tile.contains(&id.key())
                    || w.cache.scripts.following(&id.key())
                        && w.cache
                            .player
                            .as_ref()
                            .is_some_and(|pc| distance(t.tile, pc.tile()) > 4 || pc.is_running()));
            let clip = self.actor_clip(
                w,
                Some(id),
                Some(weapon),
                dir,
                if run { &[6, 1] } else { &[1] },
            )?;
            let running = run && clip.frames[0].source.virtual_path.ends_with("g.art");
            let art = w
                .cache
                .npc(key)
                .and_then(|(r, _)| r.current_art.value())
                .or_else(|| w.cache.ordered[w.cache.raster_index(key)?].actor_art)
                .unwrap_or(0);
            let speed = t.stats.as_ref().and_then(|s| s.speed).unwrap_or(8);
            let period = gait_period(art, speed, running, clip.period());
            let duration = tile_period(
                dir,
                clip.frames.iter().map(|f| f.decoded.frame.offset),
                period,
            )
            .ok_or_else(|| {
                format!(
                    "Invalid directional stride in {} facing {dir}",
                    clip.frames[0].source.virtual_path
                )
            })?;
            let delta = project_world_tile(to, t.tile).ok_or("Unprojectable actor step")?;
            let phase = w
                .cache
                .inventory
                .combat
                .poses
                .get(&Some(id))
                .map_or(Duration::ZERO, |p| p.continuation(dir, now));
            Some((
                clip,
                Action::Walk {
                    delta,
                    duration,
                    period,
                    phase,
                },
                duration,
            ))
        };
        self.place_actor_facing(w, id, key, t.tile, to, dir)?;
        if let Some((clip, action, duration)) = gait {
            self.install_pose(w, Some(id), dir, now, action, Ok(clip));
            Ok(duration)
        } else {
            w.cache.inventory.combat.poses.remove(&Some(id));
            Ok(Duration::ZERO)
        }
    }

    pub(in crate::content::world::inventory) fn place_actor_facing(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        key: WorldOrder,
        from: Tile,
        to: Tile,
        dir: u8,
    ) -> Result<Option<WorldOrder>, String> {
        // Prepare the original model's facing before committing the turn or step.
        let standing = w
            .cache
            .npc(key)
            .map(|(resident, _)| {
                let aid = resident.current_art.value().ok_or("Missing resident ART")?;
                super::super::casting::standing(
                    &mut self.vfs,
                    &mut self.frames,
                    (aid & !(7 << 11)) | u32::from(dir) << 11,
                )
            })
            .transpose()?;
        if from != to && (w.cache.tile_script(to).is_some() || w.cache.floor_trap(to).is_some()) {
            let name = w.cache.npc(key).and_then(|(r, _)| r.script_name());
            w.cache
                .enter_script_tile(to, crate::content::script::Actor::Npc(id, name));
        }
        w.relocate_actor(id, Some(key), from, to);
        w.cache.inventory.magick.face(id, dir);
        if let Some(frame) = standing {
            w.cache.inventory.magick.set_resident_frame(id, frame);
        }
        let next = w.cache.project_actor_step(id, key, from, to);
        w.heartbeats.actor_moved(id, next);
        w.retarget_actor_step(key, next);
        Ok(next)
    }
}

pub(super) struct Indicator {
    definition: spell_fx::Definition,
    art: FrameLoop,
    hostile: [u8; 3],
    friendly: [u8; 3],
}
impl Indicator {
    pub(super) fn load(vfs: &mut Vfs, frames: &mut FrameCache) -> Result<Arc<Self>, String> {
        let definition = spell_fx::Definition::from_table(vfs, "rules/combateyecandy.mes", 0)
            .map_err(|e| e.to_string())?
            .ok_or("Missing combat EyeCandy")?;
        let ([back, _], _) = definition
            .clips(vfs, frames, 0)
            .map_err(|e| e.to_string())?;
        let table = load_mes(vfs, "rules/reaction_colors.mes").map_err(|e| e.to_string())?;
        let color = |n| -> Result<[u8; 3], String> {
            table
                .mes
                .get(n)
                .ok_or("Missing reaction color")?
                .split(',')
                .map(|c| c.trim().parse::<u8>().map_err(|e| e.to_string()))
                .collect::<Result<Vec<_>, _>>()?
                .try_into()
                .map_err(|_| "Expected RGB reaction color".into())
        };
        Ok(Arc::new(Self {
            definition,
            art: back.ok_or("Combat EyeCandy has no underlay")?,
            hostile: color(6)?,
            friendly: color(0)?,
        }))
    }
}
impl Combat {
    pub(in crate::content::world) fn indicator(
        &self,
        cache: &SectorCache,
        r: &Raster,
        v: Viewport,
        elapsed: Duration,
    ) -> Option<WorldDraw<'_>> {
        if !self.timed() {
            return None;
        }
        let indicator = self.indicator.as_ref()?.as_ref().ok()?;
        let actor = actor_at(cache, r.key)?;
        let member = self.party.iter().find(|p| p.actor == Some(actor))?;
        let asset = &indicator.art.frames[indicator.art.index(0, elapsed)];
        let offset = self
            .poses
            .get(&Some(actor))
            .map_or((0, 0), |p| p.offset(elapsed));
        let draw = SpriteDraw {
            frame: &asset.decoded.frame,
            anchor: (r.anchor.0 + offset.0, r.anchor.1 + offset.1),
        };
        let scale = indicator.definition.scale(
            r.actor_art
                .or_else(|| cache.npc(r.key)?.0.current_art.value()),
        );
        let friendly = member.ally
            || cache.inventory.magick.flags(&Subject::Mobile(actor)).0 & 0x08000000 != 0;
        Some(WorldDraw {
            asset,
            scale,
            sprite: v.place(draw, RasterBounds::scaled(draw, scale))?,
            modulation: Modulation::AdditiveTint(if friendly {
                indicator.friendly
            } else {
                indicator.hostile
            }),
        })
    }
}

impl InteractiveWorld {
    pub(in crate::content::world::inventory) fn death_sound(
        &mut self,
        id: Actor,
        base: Option<i32>,
        anim: u8,
    ) {
        let Some(base) = base.filter(|n| *n > 0) else {
            return;
        };
        // AGbeginAnimDying reads the animation ID. Resolving missing ART
        // to fall-down changes the frames, but leaves that ID intact.
        let sound = base + if anim == 7 { 1 } else { 2 };
        self.queue_sound(SoundEvent::Effect(sound));
        self.cache
            .inventory
            .combat
            .log(json!({"event":"death_sound","actor":subject(id),"sound":sound}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed Widower and player attack ART"]
    fn installed_rapid_clicks_preserve_the_paid_player_strike() {
        for fast_turn_based in [false, true] {
            let tile = (80, 102);
            let (mut w, mut r) = npc::tests::scene_at("5011", Some(tile), None);
            let id = w.cache.inventory.state.generated_id();
            r.prepare_script_spawns(&w, &[(28372, tile)]).unwrap()(&mut w);
            let key = w.actor_order(id).unwrap();
            let target = r.fighter(&w, Some(id)).unwrap();
            let adjacent = (0..8)
                .filter_map(|dir| interaction::neighbor(target.tile, dir))
                .find(|&at| attack_reachable(&w, at, &target, 1))
                .unwrap();
            w.cache.player.as_mut().unwrap().relocate(adjacent);
            w.set_combat_mode(CombatMode {
                turn_based: true,
                fast_turn_based,
            });
            w.toggle_combat();
            w.set_force_attack(true);
            r.engage(&mut w, id, false, None).unwrap();
            // Leave enough AP for multiple swings so exhaustion cannot mask a restart.
            w.cache.inventory.combat.ap = 20;
            let attacks = |w: &InteractiveWorld| {
                w.cache
                    .inventory
                    .combat
                    .history
                    .iter()
                    .filter(|e| e["event"] == "attack" && e["attacker"] == "player")
                    .cloned()
                    .collect::<Vec<_>>()
            };
            let start = Duration::from_secs(1);
            assert!(w.combat_click(key));
            r.tick_combat(&mut w, start);
            let first = attacks(&w);
            assert_eq!(first.len(), 1, "{}", w.combat_report());
            let cost = first[0]["cost"].as_i64().unwrap() as i32;
            assert_eq!(w.combat_ap(), Some(20 - cost));
            let strike = &w.cache.inventory.combat.poses[&None];
            assert!(matches!(strike.action, Action::Strike));
            let end = start + strike.clip.period() * strike.clip.frames.len() as u32;
            let rng = w.cache.inventory.skill_random;
            for now in [
                start + Duration::from_millis(1),
                end - Duration::from_millis(1),
            ] {
                assert!(w.combat_click(key));
                r.tick_combat(&mut w, now);
                assert_eq!(w.combat_ap(), Some(20 - cost));
                assert_eq!(w.cache.inventory.combat.poses[&None].start, start);
                assert_eq!(w.cache.inventory.skill_random, rng);
                assert_eq!(attacks(&w), first);
            }
            // A discarded click cannot fire later. A fresh click at expiry can.
            r.tick_combat(&mut w, end);
            assert_eq!(attacks(&w), first);
            assert!(w.combat_click(key));
            r.tick_combat(&mut w, end);
            assert_eq!(attacks(&w).len(), 2);
            assert_eq!(w.combat_ap(), Some(20 - 2 * cost));
            assert_eq!(w.cache.inventory.combat.poses[&None].start, end);
        }
    }

    #[test]
    #[ignore = "requires the installed original game"]
    fn installed_falling_actor_resumes_its_clip_and_holds_the_corpse_frame() {
        let game = std::env::var_os("ARCANUM_GAME_DIR").expect("set ARCANUM_GAME_DIR");
        let mut vfs = Vfs::from_game(&game, crate::vfs::Policy::Ce).unwrap();
        let pose = mobile::Pose::new(0, "art/monster/wlf/wlfuwxas.art".into()).in_direction(1);
        let clip = casting::motion_clip(&mut vfs, &mut FrameCache::default(), &pose).unwrap();
        let period = clip.period();
        let final_frame = clip.frames.len() - 1;
        assert!(final_frame > 3);
        let start = Duration::from_secs(15);
        let mut motion = Motion {
            clip,
            start,
            dir: 1,
            action: Action::Fall {
                dead: true,
                vanish: false,
                settled: false,
                elapsed: period * 2,
            },
        };
        assert_eq!(motion.index(start), Some(2));
        assert_eq!(motion.index(start + period), Some(3));
        assert!(!motion.settle(start + period));
        let end = start + period * (final_frame as u32 - 2);
        assert!(motion.settle(end));
        assert!(!motion.settle(end + period));
        assert_eq!(
            motion.index(end + Duration::from_secs(60)),
            Some(final_frame)
        );
        assert!(!motion.animating(end));
    }
}
