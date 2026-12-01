use super::resolution::Weapon;
use super::*;

#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum Payload {
    Weapon { weapon: Weapon, ammo: u32 },
    Device { device: OriginalId, spell: usize },
}

/// Ammunition and AP belong to release. Carry the weapon roll parameters through a save
/// so that changing equipment between release and impact cannot change the shot.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Shot {
    pub(super) from: Actor,
    pub(super) to: Actor,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    object: Option<Subject>,
    origin: Tile,
    destination: Tile,
    #[serde(flatten)]
    payload: Payload,
    remaining: u64,
    duration: u64,
    #[serde(skip)]
    visible: bool,
}
impl Shot {
    pub(super) fn valid(&self) -> bool {
        self.remaining <= self.duration
            && self.duration > 0
            && match &self.payload {
                Payload::Weapon { weapon, .. } => {
                    (self.from != self.to || self.object.is_some())
                        && weapon.valid()
                        && weapon.missile.is_some()
                }
                Payload::Device { .. } => self.from.is_none() && self.to.is_none(),
            }
    }
}
impl InventoryReader {
    pub(super) fn release(
        &mut self,
        w: &mut InteractiveWorld,
        attacker: &Target,
        target: &Target,
        weapon: Weapon,
        ammo: u32,
        now: Duration,
    ) {
        let id = |t: &Target| {
            if let Subject::Mobile(id) = t.subject {
                Some(id)
            } else {
                None
            }
        };
        let duration = u64::from(distance(attacker.tile, target.tile)).max(1) * 35;
        let art = weapon.missile;
        let mut shot = Shot {
            from: id(attacker),
            to: id(target),
            object: (target.kind != Kind::Actor).then(|| target.subject.clone()),
            origin: attacker.tile,
            destination: target.tile,
            payload: Payload::Weapon { weapon, ammo },
            remaining: duration,
            duration,
            visible: false,
        };
        self.show_shot(w, &mut shot, now);
        let combat = &mut w.cache.inventory.combat;
        combat.log(json!({"event":"projectile_released","attacker":attacker.subject,"target":target.subject,"ammo":ammo,"duration_ms":duration,"art":art}));
        combat.shots.push(shot);
    }
    pub(in crate::content::world::inventory) fn throw_device(
        &mut self,
        w: &mut InteractiveWorld,
        device: OriginalId,
        spell: usize,
        path: [Tile; 2],
        now: Duration,
    ) {
        let [origin, destination] = path;
        let duration = u64::from(distance(origin, destination)).max(1) * 35;
        let mut shot = Shot {
            from: None,
            to: None,
            object: None,
            origin,
            destination,
            payload: Payload::Device { device, spell },
            remaining: duration,
            duration,
            visible: false,
        };
        self.show_shot(w, &mut shot, now);
        w.cache.inventory.combat.shots.push(shot);
    }
    fn show_shot(&mut self, w: &mut InteractiveWorld, shot: &mut Shot, now: Duration) {
        let result = (|| {
            let dir = npc::facing(shot.origin, shot.destination).unwrap_or(0);
            let clip = match &shot.payload {
                Payload::Device { device, .. } => {
                    let item = &w
                        .cache
                        .inventory
                        .state
                        .changes
                        .get(device)
                        .ok_or("Missing thrown device")?
                        .item;
                    let art =
                        w.records(&mut self.vfs)
                            .ground_art(item, shot.origin, w.reference)?;
                    FrameLoop::timed(vec![art.asset], 1)?
                }
                Payload::Weapon { weapon, .. } => {
                    let art = crate::content::scenery::SceneryArt::decode(
                        weapon.missile.ok_or("Missing missile ART")?,
                    )?;
                    let names = load_mes(&mut self.vfs, "art/scenery/scenery.mes")?;
                    let path = art.resource_path(&names.mes)?;
                    let load = |vfs: &mut Vfs, cache: &mut FrameCache, i| {
                        cache.load_rotated(vfs, &path, i, art.palette, false, dir)
                    };
                    let first = load(&mut self.vfs, &mut self.frames, 0)?;
                    let count = first.decoded.frame_count;
                    let fps = first.decoded.frames_per_second;
                    let mut frames = vec![first];
                    for i in 1..count {
                        frames.push(load(&mut self.vfs, &mut self.frames, i)?)
                    }
                    FrameLoop::timed(frames, fps.max(1) as u32)?
                }
            };
            let origin = project_world_tile(shot.origin, w.reference)
                .ok_or("Projectile origin outside map")?;
            let dest = project_world_tile(shot.destination, w.reference)
                .ok_or("Projectile destination outside map")?;
            // Resume a saved flight at the same fraction along its path.
            let f = 1. - shot.remaining as f64 / shot.duration as f64;
            let interpolate = |a: i32, b: i32| a + ((b - a) as f64 * f) as i32;
            let at = (interpolate(origin.0, dest.0), interpolate(origin.1, dest.1));
            w.cache.weapon_missile(
                shot.origin,
                [at, dest],
                dir,
                now,
                Duration::from_millis(shot.remaining.max(1)),
                clip,
            );
            Ok::<(), Box<dyn std::error::Error>>(())
        })();
        shot.visible = true;
        if let Err(e) = result {
            w.cache
                .inventory
                .combat
                .log(json!({"event":"projectile_art_unavailable","reason":e.to_string()}))
        }
    }
    pub(super) fn advance_shots(
        &mut self,
        w: &mut InteractiveWorld,
        dt: u64,
        now: Duration,
    ) -> bool {
        if w.cache.inventory.combat.shots.is_empty() {
            return false;
        }
        for mut shot in std::mem::take(&mut w.cache.inventory.combat.shots) {
            shot.remaining = shot.remaining.saturating_sub(dt);
            if shot.remaining != 0 {
                if !shot.visible {
                    self.show_shot(w, &mut shot, now)
                }
                w.cache.inventory.combat.shots.push(shot);
                continue;
            }
            let (weapon, ammo) = match shot.payload {
                Payload::Device { device, spell } => {
                    let result = self.run_program(
                        w,
                        spell,
                        Aim::Tile(shot.destination),
                        now,
                        true,
                        crate::content::world::abilities::Method::Explosive(device),
                    );
                    w.cache.inventory.combat.log(json!({"event":"grenade_detonated","item":device.key(),"tile":shot.destination,"result":result}));
                    continue;
                }
                Payload::Weapon { weapon, ammo } => (weapon, ammo),
            };
            let result = self.fighter(w, shot.from).and_then(|mut a| {
                let mut t = if let Some(id) = &shot.object {
                    let aim = Self::subject_aim(w, id).ok_or("Projectile target disappeared")?;
                    self.target(w, aim)?
                } else {
                    self.fighter(w, shot.to)?
                };
                if t.hp >= t.maximum {
                    return Err("Projectile target already dead".into());
                }
                if !attack_reachable(w, shot.origin, &t, weapon.range) {
                    return Err("Projectile lost line of sight or range".into());
                }
                let event = self.resolve_strike(w, &mut a, &mut t, &weapon, ammo)?;
                self.attack_feedback(w, &a, &t, &weapon, event, now);
                Ok(())
            });
            if let Err(e) = result {
                w.cache
                    .inventory
                    .combat
                    .log(json!({"event":"projectile_missed","reason":e}))
            }
        }
        true
    }
}
