//! Shadow membership follows the projected raster, including runtime placements.
use super::*;
use crate::sector::objects::OriginalId;
use std::borrow::Cow;

pub(super) struct ActorShadow {
    pub(super) actor: Option<OriginalId>,
    caster: Caster,
    scale: u32,
    style: mobile::ShadowStyle,
    bank: Arc<MobileShadows>,
    masks: Vec<shadow::Mask>,
}

/// Selected at the unmodified ground anchor. CE lowers only the blit rectangle in water.
pub(super) struct Sample<'a> {
    bank: &'a MobileShadows,
    pub(super) anchor: (i32, i32),
    pub(super) scale: u32,
    wading: bool,
    masks: Cow<'a, [shadow::Mask]>,
}

impl<'a> Sample<'a> {
    pub(super) fn new(
        cache: &SectorCache,
        bank: &'a MobileShadows,
        caster: Caster,
        scale: u32,
        style: mobile::ShadowStyle,
        masks: Cow<'a, [shadow::Mask]>,
    ) -> Self {
        let wading = !style.disallow_wading
            && cache
                .terrain_flags_at(caster.tile)
                .is_some_and(|(_, sinkable)| sinkable);
        let (x, y) = caster.anchor;
        Self {
            bank,
            masks,
            scale,
            wading,
            anchor: (
                x,
                y + if wading && !style.water_walking {
                    15
                } else {
                    0
                },
            ),
        }
    }

    pub(super) fn masks(self) -> impl Iterator<Item = shadow::Mask> + 'a {
        (0..self.masks.len()).map(move |i| {
            let mut mask = self.masks[i];
            if self.wading {
                mask.gray = crate::compositor::multiply([mask.gray; 3], [92; 3])[0];
            }
            mask
        })
    }

    pub(super) fn draws(self, viewport: Viewport) -> impl Iterator<Item = WorldDraw<'a>> {
        let Self {
            bank,
            anchor,
            scale,
            ..
        } = self;
        self.masks().filter_map(move |mask| {
            let asset = bank.asset(mask);
            let sprite = SpriteDraw {
                frame: &asset.decoded.frame,
                anchor,
            };
            Some(WorldDraw {
                asset,
                sprite: viewport.place(sprite, RasterBounds::scaled(sprite, scale))?,
                scale,
                modulation: mask.modulation(),
            })
        })
    }
}

impl SectorCache {
    pub(super) fn rebuild_shadows(&mut self) {
        self.shadows.clear();
        for index in 0..self.ordered.len() {
            if self.ordered[index].shadow.is_some() {
                self.update_actor_shadow(index);
            }
        }
    }

    pub(super) fn update_actor_shadow(&mut self, index: usize) {
        let original = &self.ordered[index];
        let key = original.key;
        let raster = self
            .walking
            .as_ref()
            .filter(|_| {
                self.walk_subject
                    .as_ref()
                    .is_some_and(|(source, _)| *source == index)
            })
            .map_or(original, |moving| &moving.raster);
        let (Some(style), Some((ambient, _))) = (raster.shadow, self.ambient) else {
            return;
        };
        let actor = self.active_actors.get(&key).copied();
        if raster.hidden
            || !raster.key.1.0
            || actor.is_some_and(|id| self.inventory.flat_corpse(id, self.effect_time))
        {
            return;
        }
        let Some(bank) = self.player_shadows.as_ref().or_else(|| {
            self.entries
                .get(&tile_sector_id((key.1.2, key.1.1)))?
                .0
                .mobile_shadows
                .as_ref()
        }) else {
            return;
        };
        let caster = Caster {
            tile: (raster.key.1.2, raster.key.1.1),
            anchor: raster.anchor,
        };
        let (masks, error) = self.caster_masks(bank, caster, ambient, Some(key));
        self.shadows.insert(
            key,
            ActorShadow {
                actor,
                caster,
                scale: raster.scale,
                style,
                bank: Arc::clone(bank),
                masks,
            },
        );
        self.note_shadow_error(error);
    }

    pub(super) fn refresh_shadows(&mut self) -> bool {
        let Some((ambient, _)) = self.ambient else {
            return false;
        };
        let mut shadows = std::mem::take(&mut self.shadows);
        let mut changed = false;
        let mut error = None;
        for (&key, shadow) in &mut shadows {
            let (masks, invalid) =
                self.caster_masks(&shadow.bank, shadow.caster, ambient, Some(key));
            changed |= masks != shadow.masks;
            shadow.masks = masks;
            error = error.or(invalid);
        }
        self.shadows = shadows;
        self.note_shadow_error(error);
        changed && !self.shadows_disabled
    }

    fn note_shadow_error(&mut self, error: Option<shadow::Error>) {
        if let Some(invalid) = error
            && self.shadow_error != error
        {
            eprintln!(
                "Original directional shadow lookup rejected a sample: {invalid}; using ambient mask for the affected caster"
            );
            self.shadow_error = error;
        }
    }

    pub(super) fn actor_shadow_sample<'a>(
        &self,
        key: WorldOrder,
        shadow: &'a ActorShadow,
        elapsed: Duration,
    ) -> Option<Sample<'a>> {
        let mut caster = shadow.caster;
        if self.shadows_disabled
            || self.roof_covered(caster.tile)
            || shadow.actor.is_some_and(|id| {
                self.inventory.flat_corpse(id, elapsed)
                    || self.inventory.combat.unconcealing(Some(id), elapsed)
            })
        {
            return None;
        }
        let offset = shadow
            .actor
            .and_then(|id| self.inventory.combat.sprite(Some(id), elapsed))
            .map(|(_, offset)| offset);
        let masks = if let Some((dx, dy)) = offset.filter(|o| *o != (0, 0)) {
            caster.anchor = (caster.anchor.0 + dx, caster.anchor.1 + dy);
            self.caster_masks(&shadow.bank, caster, self.ambient?.0, Some(key))
                .0
                .into()
        } else {
            Cow::Borrowed(shadow.masks.as_slice())
        };
        Some(Sample::new(
            self,
            &shadow.bank,
            caster,
            shadow.scale,
            shadow.style,
            masks,
        ))
    }
}
