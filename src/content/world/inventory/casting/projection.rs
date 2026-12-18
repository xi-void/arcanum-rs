//! Project saved object identities, forms and poses into the current sector set.
use super::*;

fn actor_key(tile: Tile, sequence: u64) -> WorldOrder {
    (
        true,
        crate::content::scenery::order(tile, (0, 0), false, usize::MAX - 2 - 2 * sequence as usize),
    )
}

impl State {
    pub(in crate::content::world) fn project_concealment(
        &self,
        resident: &mobile::population::Resident,
        raster: &mut Raster,
    ) {
        if let Some(clip) = &resident.concealment
            && !self
                .actors
                .get(&resident.id.key())
                .is_some_and(|delta| delta.dead || delta.critter_off & mobile::CONCEALED != 0)
        {
            raster.frame = clip.frames[0].clone();
            raster.bounds = raster.frame_bounds(&raster.frame);
            raster.animation = None;
            raster.shadow = None;
        }
    }

    pub(in crate::content::world) fn placed_key(&self, id: OriginalId) -> Option<WorldOrder> {
        if id.kind == u16::MAX
            && let Some(spawn) = self.spawn(id)
        {
            Some(actor_key(spawn.tile, spawn.sequence()))
        } else {
            let placement = self.offsets.get(&id.key())?;
            Some(actor_key(placement.tile, placement.sequence))
        }
    }

    fn resident_raster(
        &self,
        id: OriginalId,
        placement: &Placement,
        reference: Tile,
    ) -> Option<Raster> {
        let (resident, frame) = self.moved.get(&id)?;
        let anchor = project_world_tile(placement.tile, reference)?;
        let mut appearance =
            mobile::population::Effective::new(&resident.instance(), resident.prototype.as_deref())
                .appearance;
        let mut r = Raster::scaled(
            actor_key(placement.tile, placement.sequence),
            frame,
            anchor,
            appearance.scale.unwrap_or(100).max(1) as u32,
        );
        r.facing = self.facing(id);
        r.actor_art = resident.current_art.value();
        if appearance.blit_flags == Some(0x100) {
            r.constant_alpha = appearance.alpha.map(|a| a as u8);
        }
        if resident.concealment.is_some() {
            appearance.critter_flags = appearance.critter_flags.map(|f| f & !mobile::CONCEALED);
        }
        r.shadow = mobile::ShadowStyle::from_appearance(appearance);
        self.project_concealment(resident, &mut r);
        r.object_light = if appearance.blit_flags == Some(0x10) {
            ObjectLight::Additive
        } else {
            ObjectLight::Point
        };
        Some(r)
    }

    fn apply_visual(&self, b: &Binding, r: &mut Raster, see_invisible: bool) {
        if let Some(model) = b
            .form
            .and_then(|n| self.art.get(&ModelKey::Form(n, b.form_palette)))
        {
            let shadow = r.shadow;
            *r = model.raster(
                r.key,
                r.anchor,
                r.facing.unwrap_or(r.frame.decoded.stored_rotation),
            );
            // A form replaces the body ART. OBJ_F_SHADOW belongs to the object.
            r.shadow = shadow;
        }
        if let Some(clip) = b.stun.and_then(|art| self.stun.get(&art)) {
            r.frame = clip.frames[0].clone();
            r.set_animation(clip, 0);
        }
        if b.spell & 0x80000 != 0 {
            r.scale = (r.scale / 2).max(1);
            r.bounds = RasterBounds::scaled(r.frame_draw(&r.frame), r.scale);
        }
        if b.spell & 1 != 0 {
            r.translucent = true;
            r.hidden |= !see_invisible;
        }
        if b.critter & 1 != 0 {
            r.shadow = None;
        }
        if b.spell & 0x0020_0000 != 0
            && let Some(style) = &mut r.shadow
        {
            style.water_walking = true;
        }
    }
}

impl Spawn {
    fn sequence(&self) -> u64 {
        u64::from_le_bytes(self.id.payload[..8].try_into().unwrap())
    }

    fn raster(&self, inventory: &Session, reference: Tile) -> Option<Raster> {
        let model = inventory
            .magick
            .art
            .get(&self.model_key(&inventory.state))?;
        let anchor = project_world_tile(self.tile, reference)?;
        let mut r = model.raster(actor_key(self.tile, self.sequence()), anchor, self.facing);
        r.hidden = self.hidden;
        if self.critter_flags & 1 != 0 {
            r.shadow = None;
        }
        if self.spell_flags & 0x0020_0000 != 0
            && let Some(style) = &mut r.shadow
        {
            style.water_walking = true;
        }
        Some(r)
    }
}

impl SectorCache {
    /// CE object_list_location includes living critters even if their body
    /// has no visible sprite or does not normally block movement.
    pub(in crate::content::world) fn living_npc_at(&self, map: &str, tile: Tile) -> bool {
        let state = &self.inventory.magick;
        let alive = |r: &mobile::population::Resident| {
            let instance = r.instance();
            let defaults = r.prototype.as_ref().map(|p| &p.defaults);
            !state.down(r.id)
                && !self.scripts.actor_off(&r.id.key(), r.initially_off)
                && instance
                    .field(18)
                    .and_then(objects::FieldValue::scalar)
                    .or_else(|| defaults?.appearance.flags)
                    .unwrap_or_default()
                    & 1
                    == 0
                && defaults.is_none_or(|d| {
                    self.inventory
                        .npc_vitals(r.id, d, &instance)
                        .1
                        .current_health
                        > 0
                })
        };
        let originals = &self.entries[&tile_sector_id(tile)].0.mobiles;
        originals.iter().any(|r| {
            matches!(r.category, 15 | 16)
                && r.placement == "world"
                && r.tile == Some(tile)
                && !state.moved.contains_key(&r.id)
                && alive(r)
        }) || state.offsets.iter().any(|(key, p)| {
            p.map == map
                && p.tile == tile
                && parse_id(key)
                    .ok()
                    .and_then(|id| state.moved.get(&id))
                    .is_some_and(|(r, _)| alive(r))
        }) || state.active.iter().flat_map(|r| &r.summons).any(|s| {
            s.map == map
                && s.tile == tile
                && !s.hidden
                && !state.down(s.id)
                && state
                    .art
                    .get(&s.model_key(&self.inventory.state))
                    .is_some_and(|m| m.actor)
        })
    }

    /// Update the projection after the authoritative step, before the next actor
    /// checks collision. Sector activation also reconstructs this from placements.
    pub(in crate::content::world) fn project_actor_step(
        &mut self,
        id: OriginalId,
        old: WorldOrder,
        from: Tile,
        to: Tile,
    ) -> Option<WorldOrder> {
        let (_, reference) = self.inventory_context.as_ref().expect("playable map");
        let state = &self.inventory.magick;
        self.dropped_targets.remove(&old);
        let visible = self.active.contains(&tile_sector_id(to));
        let (blocks, action, raster) = if let Some(spawn) = state.spawn(id) {
            (
                spawn.blocks,
                interaction::Action::Summon(id),
                visible
                    .then(|| spawn.raster(&self.inventory, *reference))
                    .flatten(),
            )
        } else {
            let resident = &state.moved[&id].0;
            let placement = &state.offsets[&id.key()];
            (
                resident.blocks_when_active(),
                interaction::Action::Npc(id),
                visible
                    .then(|| state.resident_raster(id, placement, *reference))
                    .flatten(),
            )
        };
        if blocks && !self.inventory.flat_corpse(id, self.effect_time) {
            self.door_states.leave_actor_tile(from, id);
            self.door_states.occupy_actor_tile(to, id);
        }
        let see_invisible = self.player_spell_flags() & 0x200 != 0;
        let raster = raster.map(|mut raster| {
            self.inventory.project_clothing(id, &mut raster);
            for binding in state.bindings(&Subject::Mobile(id)) {
                state.apply_visual(binding, &mut raster, see_invisible);
            }
            self.dropped_targets
                .insert(raster.key, interaction::Target { tile: to, action });
            raster
        });
        let key = raster.as_ref().map(|r| r.key);
        self.sync_spell_fx |= !state.active.is_empty() || !self.effects.is_empty();
        self.replace_actor_raster(old, raster);
        if self.hover == Some(old) {
            self.hover = key;
        }
        if self.speaking_pose.as_ref().is_some_and(|(k, _)| *k == old) {
            self.speaking_pose = self
                .speaking_pose
                .take()
                .and_then(|(_, art)| Some((key?, art)));
        }
        key
    }

    pub(in crate::content::world) fn project_spells(&mut self) {
        let Some((map, reference)) = &self.inventory_context else {
            return;
        };
        let state = &self.inventory.magick;
        self.sync_spell_fx = true;
        let mut off = BTreeSet::new();
        let inventory = &self.inventory;
        let flat = |id| inventory.flat_corpse(id, self.effect_time);
        self.door_states.spell_holds = state
            .active
            .iter()
            .flat_map(|r| &r.bindings)
            .filter_map(|b| match &b.target {
                Subject::Lock(m, lock) if m == map && b.portal != 0 => Some(*lock),
                _ => None,
            })
            .collect();
        self.door_states.clear_actor_occupancy();
        for s in state
            .active
            .iter()
            .flat_map(|r| &r.summons)
            .filter(|s| s.blocks && &s.map == map && !flat(s.id))
        {
            self.door_states.occupy_actor_tile(s.tile, s.id);
        }
        self.door_states.vacated.clear();
        for sector in &self.active {
            for r in self.entries[sector]
                .0
                .mobiles
                .iter()
                .filter(|r| r.category == 16)
            {
                let Some(tile) = r.tile else { continue };
                let key = r.id.key();
                let disabled = state.decayed(&key) || self.scripts.actor_off(&key, r.initially_off);
                if disabled {
                    off.insert(r.id);
                }
                if !state.moved.contains_key(&r.id) {
                    // Replace the anonymous baked count with this actor's identity.
                    if r.blocks {
                        self.door_states.vacated.entry(tile).or_default().mobiles += 1;
                    }
                    if !disabled && !flat(r.id) && r.blocks_when_active() {
                        self.door_states.occupy_actor_tile(tile, r.id);
                    }
                }
            }
        }
        if !off.is_empty() || !state.offsets.is_empty() || state.actors.values().any(|d| d.decayed)
        {
            self.ordered.retain(|r| {
                let id = self
                    .entries
                    .get(&tile_sector_id((r.key.1.2, r.key.1.1)))
                    .and_then(|s| s.0.interactions.get(&r.key))
                    .and_then(|t| {
                        if let interaction::Action::Npc(id) = t.action {
                            Some(id)
                        } else {
                            None
                        }
                    });
                !id.is_some_and(|id| {
                    off.contains(&id)
                        || state.moved.contains_key(&id)
                        || state.actors.get(&id.key()).is_some_and(|d| d.decayed)
                })
            });
            for (id, (resident, _)) in &state.moved {
                let p = &state.offsets[&id.key()];
                if p.origin() == map && resident.blocks && id.kind == 2 {
                    self.door_states
                        .vacated
                        .entry(p.source)
                        .or_default()
                        .mobiles += 1;
                }
                if &p.map != map || state.decayed(&id.key()) {
                    continue;
                }
                let disabled = self.scripts.actor_off(&id.key(), resident.initially_off);
                if !disabled && resident.blocks_when_active() && !flat(*id) {
                    self.door_states.occupy_actor_tile(p.tile, *id);
                }
                if !self.active.contains(&tile_sector_id(p.tile)) {
                    continue;
                }
                // Off actors remain eligible for their own activating heartbeat.
                self.dropped_targets.insert(
                    actor_key(p.tile, p.sequence),
                    interaction::Target {
                        tile: p.tile,
                        action: interaction::Action::Npc(*id),
                    },
                );
                if !disabled && let Some(raster) = state.resident_raster(*id, p, *reference) {
                    self.ordered.push(raster);
                }
            }
        }
        for spawn in state
            .active
            .iter()
            .flat_map(|r| &r.summons)
            .filter(|s| s.map == *map && self.active.contains(&tile_sector_id(s.tile)))
        {
            let Some(r) = spawn.raster(&self.inventory, *reference) else {
                continue;
            };
            self.dropped_targets.insert(
                r.key,
                interaction::Target {
                    tile: spawn.tile,
                    action: interaction::Action::Summon(spawn.id),
                },
            );
            self.ordered.push(r)
        }
        if state.actors.values().any(|a| a.clothing_base.is_some()) {
            for r in &mut self.ordered {
                let target = self.dropped_targets.get(&r.key).or_else(|| {
                    self.entries
                        .get(&tile_sector_id((r.key.1.2, r.key.1.1)))?
                        .0
                        .interactions
                        .get(&r.key)
                });
                if let Some(interaction::Action::Npc(id)) = target.map(|t| &t.action) {
                    self.inventory.project_clothing(*id, r);
                }
            }
        }
        for run in &state.active {
            for b in &run.bindings {
                let Subject::Mobile(id) = b.target else {
                    continue;
                };
                if b.stun.is_none()
                    && b.form.is_none()
                    && b.spell & 0x0028_0001 == 0
                    && b.critter & 1 == 0
                {
                    continue;
                }
                for r in &mut self.ordered {
                    let tile = (r.key.1.2, r.key.1.1);
                    let subject = self.dropped_targets.get(&r.key).or_else(|| {
                        self.entries
                            .get(&tile_sector_id(tile))?
                            .0
                            .interactions
                            .get(&r.key)
                    });
                    if !matches!(subject.map(|t|&t.action),Some(interaction::Action::Npc(i)|interaction::Action::Summon(i)) if *i==id)
                    {
                        continue;
                    }
                    state.apply_visual(
                        b,
                        r,
                        self.inventory.character.spell_flags & 0x200 != 0
                            || state.flags(&Subject::Player).0 & 0x200 != 0,
                    );
                }
            }
        }
    }
    pub(in crate::content::world) fn spell_models(&self) -> Value {
        let now = self.effect_time;
        let models:Vec<_>=self.ordered.iter().filter_map(|r|{
            let action=&self.target(r.key)?.action;
            let (interaction::Action::Summon(id)|interaction::Action::Npc(id))=action else{return None};
            if !matches!(action,interaction::Action::Summon(_)) && self.inventory.magick.form(&Subject::Mobile(*id)).is_none(){return None}
            let frame=r.asset_at(now,self.fidget);
            Some(json!({"id":id,"serialized_prototype":self.inventory.magick.spawn(*id).and_then(|s|crate::prototype::BasicPrototypeId(s.prototype).serialized()).map(|p|p.0),"tile":[r.key.1.2,r.key.1.1],"source":crate::content::diagnostics::source(&frame.source),"scale":r.scale,"facing":r.facing,"palette":frame.decoded.stored_palette,"hidden":r.hidden,"frames":frame.decoded.frame_count,"additive":matches!(r.object_light,ObjectLight::Additive)}))
        }).collect();
        let player=self.player.as_ref().map(|p|{
            let pose=p.sample(now);
            let art=self.form_asset(now).unwrap_or(pose.asset);
            json!({"source":crate::content::diagnostics::source(&art.source),"facing":p.facing(),"gait_frame":pose.gait_frame,"frames":art.decoded.frame_count,"form":self.inventory.magick.form(&Subject::Player),"additive":self.player_form().is_some_and(|m|m.additive)})
        });
        json!({"player":player,"objects":models})
    }
    pub(in crate::content::world) fn player_spell_flags(&self) -> u32 {
        self.inventory.character.spell_flags | self.inventory.magick.flags(&Subject::Player).0
    }
    pub(in crate::content::world) fn player_concealed(&self) -> bool {
        (self.inventory.character.critter_flags | self.inventory.rules.temporary_critter) & 1 != 0
    }
    pub(in crate::content::world) fn player_scale(&self) -> u32 {
        if self.player_spell_flags() & 0x80000 != 0 {
            50
        } else {
            100
        }
    }
    pub(in crate::content::world) fn player_form(&self) -> Option<&Model> {
        let state = &self.inventory.magick;
        state
            .bindings(&Subject::Player)
            .find_map(|b| state.art.get(&ModelKey::Form(b.form?, b.form_palette)))
    }
    pub(in crate::content::world) fn form_asset(
        &self,
        elapsed: Duration,
    ) -> Option<&Arc<LoadedFrame>> {
        if let Some(clip) = self.player_stun_clip() {
            return Some(&clip.frames[clip.index(0, elapsed)]);
        }
        let model = self.player_form()?;
        let player = self.player.as_ref()?;
        let pose = player.sample(elapsed);
        Some(model.sample(
            player.facing(),
            pose.gait_phase,
            player.is_running(),
            elapsed,
        ))
    }
    pub(in crate::content::world) fn player_stun_clip(&self) -> Option<&FrameLoop> {
        let state = &self.inventory.magick;
        state
            .bindings(&Subject::Player)
            .find_map(|b| Some(state.stun.get(&b.stun?)?.as_ref()))
    }
}
