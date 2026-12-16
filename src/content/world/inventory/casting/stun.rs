//! CDF_STUN starts one critter animation goal per recipient. Neither a
//! spell's End nor the lifetime of a summoned impact owns that goal.
use super::*;

const STUNNED: u32 = 0x20;

impl Component {
    pub(super) fn stuns(&self) -> bool {
        matches!(&self.operation, Operation::Vital { heal: false, flags, .. } if has(flags, "stunned"))
    }
}

impl Target {
    pub(super) fn can_stun(&self) -> bool {
        self.kind == Kind::Actor
            && self.object_flags & 3 == 0
            && (self.object_flags & 0x100 == 0 || self.critter & 0x1000 != 0)
            && !self.shielded()
            && !self.protected_from_damage(false)
            && !self.unable()
    }

    pub(in crate::content::world::inventory) fn stunned(&self) -> bool {
        self.critter & STUNNED != 0
    }
}

impl InventoryReader {
    pub(super) fn prepare_stun(
        &mut self,
        w: &InteractiveWorld,
        t: &Target,
    ) -> Result<(u32, Arc<FrameLoop>), String> {
        let state = &w.cache.inventory.magick;
        let art = match t.subject {
            Subject::Player => w
                .cache
                .player_form()
                .map(|m| m.art)
                .or_else(|| w.player_appearance()),
            Subject::Mobile(_) => t.key.and_then(|key| {
                w.cache
                    .raster_index(key)
                    .and_then(|i| w.cache.ordered[i].actor_art)
                    .or_else(|| w.cache.npc(key)?.0.current_art.value())
            }),
            _ => None,
        }
        .ok_or("Missing actor ART for stun")?;
        let facing = t
            .mobile()
            .map_or_else(|| w.player_facing(), |id| state.facing(id));
        let art = facing.map_or(art, |dir| (art & !(7 << 11)) | (u32::from(dir) << 11));
        let clip = match state.stun.get(&art) {
            Some(clip) => clip.clone(),
            None => stun_clip(&mut self.vfs, &mut self.frames, art)?,
        };
        Ok((art, clip))
    }
}

fn cycle(clip: &FrameLoop) -> Duration {
    clip.period().saturating_mul(clip.frames.len() as u32)
}

impl InteractiveWorld {
    pub(super) fn begin_stun(
        &mut self,
        t: &Target,
        b: &mut Binding,
        art: u32,
        clip: Arc<FrameLoop>,
    ) {
        // anim_goal_animate_stunned always starts the first animation.
        let cycles = ((20 - t.attributes[2]) / 2).max(1) as u32;
        b.stun = Some(art);
        b.stun_left = Some(cycle(&clip).saturating_mul(cycles));
        b.critter |= STUNNED;
        self.cache.inventory.magick.stun.insert(art, clip);
        if t.subject == Subject::Player {
            self.interrupt_player_movement();
        }
        self.cache.inventory.combat.interrupt_for_stun(t);
    }

    pub(in crate::content::world::inventory) fn skip_stunned_turn(&mut self, actor: &Subject) {
        if self
            .cache
            .inventory
            .magick
            .advance_stuns(Some(actor), Duration::ZERO, self.game_second)
        {
            self.cache.inventory.revision += 1;
            self.refresh_spell_state();
        }
    }
}

impl Active {
    pub(super) fn has_stuns(&self) -> bool {
        self.bindings.iter().any(|b| b.stun.is_some())
    }

    pub(super) fn retire_stun_impacts(&mut self) {
        // Once only the stun goals keep the run alive, a finite EyeCandy
        // belongs to its current playback. Rebuilding the actor from the
        // binding must not start it again while the turn clock is frozen.
        if self.due.is_none()
            && self.callback.is_none()
            && self.summons.is_empty()
            && self.has_stuns()
        {
            for binding in &mut self.bindings {
                binding
                    .visuals
                    .retain(|fx| fx.until.is_none() || fx.hazard.is_some());
            }
        }
    }
}

impl State {
    // AGendAnimStunAnim counts animation loops in real time. In turn-based
    // combat sub_427000 consumes three loops only on the victim's skipped turn.
    pub(super) fn advance_stuns(
        &mut self,
        turn: Option<&Subject>,
        elapsed: Duration,
        second: u64,
    ) -> bool {
        let mut recovered = false;
        self.active.retain_mut(|run| {
            let mut expired = false;
            for b in &mut run.bindings {
                let Some(art) = b.stun else { continue };
                // Older saves used one game-clock deadline for single-target Stun.
                let left = b.stun_left.get_or_insert_with(|| {
                    let remaining = run.due.take().unwrap_or(second).saturating_sub(second);
                    Duration::from_millis(remaining.saturating_mul(125))
                });
                let spent = match turn {
                    Some(actor) if *actor == b.target => cycle(&self.stun[&art]).saturating_mul(3),
                    Some(_) => continue,
                    None => elapsed,
                };
                *left = left.saturating_sub(spent);
                if left.is_zero() {
                    b.stun = None;
                    b.stun_left = None;
                    b.critter &= !STUNNED;
                    expired = true;
                }
            }
            recovered |= expired;
            !expired
                || run.has_stuns()
                || run.due.is_some()
                || run.callback.is_some()
                || !run.summons.is_empty()
        });
        recovered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor() -> Target {
        let id = OriginalId {
            kind: 2,
            payload: [1; 16],
        };
        let mut t = Target::new(Subject::Mobile(id), (0, 0), None, Kind::Actor);
        t.maximum = 10;
        t
    }

    #[test]
    fn stun_requires_an_active_unprotected_actor_and_cannot_refresh_itself() {
        let mut t = actor();
        assert!(t.can_stun());
        for flag in [STUNNED, 0x40] {
            t.critter = flag;
            assert!(t.unable() && !t.can_stun());
        }
        t.critter = 0;
        for flag in [mobile::OSF_STONED, 0x800] {
            t.spell = flag;
            assert!(!t.can_stun());
        }
        t.spell = 0;
        t.object_flags = 0x0040_0000;
        assert!(!t.can_stun());
        t.object_flags = 0;
        t.critter2 = 0x200;
        assert!(!t.can_stun());
        t.critter2 = 0;
        t.hp = t.maximum;
        assert!(!t.can_stun());
    }

    #[test]
    #[ignore = "requires installed spell programs"]
    fn installed_m151_component_filters() {
        let root = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut vfs = Vfs::from_game(&root, crate::vfs::Policy::Ce).unwrap();
        let list = load_mes(&mut vfs, "rules/spelllist.mes").unwrap();
        let device = Program::decode(&list.mes, 179).unwrap();
        let spell = Program::decode(&list.mes, 36).unwrap();
        assert!(device.technological && device.save.is_none());
        assert_eq!(spell.save, Some((6, -5)));
        let mut t = actor();
        t.attributes[6] = 20;
        let mut inv = Session::default();
        assert_eq!(
            saving_throw(179, &device, &t, false, false, &mut inv),
            (true, 0)
        );
        assert_eq!(
            saving_throw(36, &spell, &t, false, false, &mut inv),
            (false, 100)
        );
        assert!(t.matches(&spell.targets).unwrap());
        t.critter = 0x20000000;
        assert!(!t.matches(&spell.targets).unwrap());
        assert!(t.can_stun());
        let objects: Vec<_> = device
            .targets
            .iter()
            .filter(|s| *s != "tgt_tile")
            .cloned()
            .collect();
        assert!(t.matches(&objects).unwrap());
        t.party = true;
        assert!(!t.matches(&objects).unwrap());
        t.party = false;
        let source = Subject::Item(OriginalId {
            kind: 2,
            payload: [2; 16],
        });
        let floor = Target::new(
            Subject::Tile(String::new(), (0, 0)),
            (0, 0),
            None,
            Kind::Tile,
        );
        let prop = Target::new(
            Subject::Scenery(String::new(), (0, 0)),
            (0, 0),
            None,
            Kind::Scenery,
        );
        let explosive = Program::decode(&list.mes, 175).unwrap();
        let stun = device.components.iter().find(|c| c.stuns()).unwrap();
        let knockback = explosive
            .components
            .iter()
            .find(|c| matches!(c.operation, Operation::Goal(_)))
            .unwrap();
        for c in [stun, knockback] {
            assert!(t.accepts_component(c, &source).unwrap());
            assert!(!floor.accepts_component(c, &source).unwrap());
            assert!(!prop.accepts_component(c, &source).unwrap());
        }
        let summon = device
            .components
            .iter()
            .find(|c| matches!(c.operation, Operation::Summon { .. }))
            .unwrap();
        assert!(floor.accepts_component(summon, &source).unwrap());
        assert!(!t.accepts_component(summon, &source).unwrap());
        let damage = explosive
            .components
            .iter()
            .find(|c| matches!(c.operation, Operation::Vital { .. }))
            .unwrap();
        assert!(prop.accepts_component(damage, &source).unwrap());
        assert!(!floor.accepts_component(damage, &source).unwrap());
    }
}
