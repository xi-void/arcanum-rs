use super::*;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::content::world::inventory) enum FloaterAnchor {
    Player,
    Mobile(OriginalId),
    Object(WorldOrder),
}

impl FloaterAnchor {
    fn target(t: &Target) -> Option<Self> {
        match t.subject {
            Subject::Player => Some(Self::Player),
            Subject::Mobile(id) => Some(Self::Mobile(id)),
            _ => t.key.map(Self::Object),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CombatCaption {
    Damage { health: i32, fatigue: i32 },
    Poison(i32),
    Message(i32),
}

pub struct CombatLabel {
    pub caption: CombatCaption,
    pub color: [u8; 3],
    pub opacity: u8,
    pub anchor: (i32, i32),
}

#[derive(Clone)]
struct Entry {
    anchor: FloaterAnchor,
    caption: CombatCaption,
    color: [u8; 3],
    start: Option<(Duration, i32)>,
}

#[derive(Default, Clone)]
pub(super) struct Floaters {
    enabled: bool,
    lines: VecDeque<Entry>,
}

impl Floaters {
    fn push(&mut self, anchor: FloaterAnchor, color: [u8; 3], caption: CombatCaption) {
        if self.enabled {
            if self.lines.len() == 128 {
                self.lines.pop_front();
            }
            self.lines.push_back(Entry {
                anchor,
                color,
                caption,
                start: None,
            });
        }
    }

    fn advance(&mut self, now: Duration, h: i32) {
        // tf_add spaces lines for one recipient independently of other recipients.
        // CE's default speed is three original pixels every 50 ms.
        for i in 0..self.lines.len() {
            if self.lines[i].start.is_none() {
                let anchor = self.lines[i].anchor;
                let previous = self
                    .lines
                    .range(..i)
                    .rev()
                    .find(|line| line.anchor == anchor);
                let offset = previous
                    .and_then(|e| e.offset(now))
                    .map_or(4 * h, |v| (v + h).max(4 * h));
                self.lines[i].start = Some((now, offset));
            }
        }
        self.lines.retain(|e| e.offset(now).is_some_and(|v| v >= 0));
    }
}

impl Entry {
    fn offset(&self, now: Duration) -> Option<i32> {
        let (start, offset) = self.start?;
        let steps = now.saturating_sub(start).as_millis() / 50;
        Some(offset.saturating_sub((steps * 3).min(i32::MAX as u128) as i32))
    }
}

impl Combat {
    pub(in crate::content::world::inventory) fn caption(
        &mut self,
        target: &Target,
        caption: CombatCaption,
    ) {
        if !self.floaters.enabled {
            return;
        }
        let Some(anchor) = FloaterAnchor::target(target) else {
            return;
        };
        let color = match caption {
            CombatCaption::Message(11) => [255; 3],
            CombatCaption::Poison(_) => [0, 255, 0],
            _ if target.subject == Subject::Player => [255, 0, 0],
            _ if target.party || target.spell & 0x08004000 != 0 => [255, 255, 0],
            _ => [255; 3],
        };
        self.floaters.push(anchor, color, caption);
    }

    pub(super) fn structure_caption(&mut self, key: WorldOrder, damage: i32) {
        self.floaters.push(
            FloaterAnchor::Object(key),
            [255; 3],
            CombatCaption::Damage {
                health: damage,
                fatigue: 0,
            },
        );
    }
}

impl InteractiveWorld {
    pub fn enable_combat_text(&mut self, enabled: bool) {
        let floats = &mut self.cache.inventory.combat.floaters;
        floats.enabled = enabled;
        if !enabled {
            floats.lines.clear();
        }
    }

    pub(in crate::content::world) fn combat_text_delay(&self) -> Option<Duration> {
        (!self.cache.inventory.combat.floaters.lines.is_empty())
            .then_some(Duration::from_millis(50))
    }

    pub fn combat_labels(&mut self, now: Duration, line_height: u32) -> Vec<CombatLabel> {
        self.combat_labels_at_zoom(now, line_height, crate::camera::Zoom::One)
    }

    pub fn combat_labels_at_zoom(
        &mut self,
        now: Duration,
        line_height: u32,
        zoom: crate::camera::Zoom,
    ) -> Vec<CombatLabel> {
        let h = line_height.clamp(2, 128) as i32;
        self.cache.inventory.combat.floaters.advance(now, h);
        self.cache
            .inventory
            .combat
            .floaters
            .lines
            .iter()
            .filter_map(|line| {
                let offset = line.offset(now)?;
                if offset > 4 * h {
                    return None;
                }
                let mid = h / 2;
                let mut pos = offset + mid;
                if pos > 3 * h {
                    pos = 5 * h - pos;
                }
                let opacity = ((pos - mid) * 255 / (2 * h - mid)).clamp(0, 255) as u8;
                if opacity == 0 {
                    return None;
                }
                let (x, y) = match line.anchor {
                    FloaterAnchor::Player => self.cache.player.as_ref()?.sample(now).anchor,
                    anchor => {
                        let (key, object) = match anchor {
                            FloaterAnchor::Mobile(id) => (self.actor_order(id)?, false),
                            FloaterAnchor::Object(k) => (k, true),
                            FloaterAnchor::Player => unreachable!(),
                        };
                        if let Some(raster) =
                            self.cache.raster_index(key).map(|i| &self.cache.ordered[i])
                        {
                            if raster.hidden || !self.cache.raster_revealed(raster) {
                                return None;
                            }
                            self.cache
                                .interaction_frame(raster, now)
                                .map_or(raster.anchor, |(_, draw)| draw.anchor)
                        } else {
                            // The final hit may remove a destructible object's raster.
                            let tile = (key.1.2, key.1.1);
                            if !object
                                || !self.cache.active.contains(&tile_sector_id(tile))
                                || self.cache.roof_covered(tile)
                            {
                                return None;
                            }
                            project_world_tile(tile, self.reference)?
                        }
                    }
                };
                // Preserve line spacing and speed for unscaled text over a
                // reduced world. The actor and head clearance stay in world units.
                let rise = (5 * h - offset) as u32;
                let rise = zoom.logical((0, rise)).1.max(rise);
                Some(CombatLabel {
                    caption: line.caption,
                    color: line.color,
                    opacity,
                    anchor: (x, y - 90 - rise as i32),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simultaneous_damage_queues_by_recipient_and_expires() {
        let mut combat = Combat::default();
        let pc = Target::new(Subject::Player, (1, 1), None, Kind::Actor);
        let mut ally = Target::new(
            Subject::Mobile(OriginalId {
                kind: 2,
                payload: [1; 16],
            }),
            (2, 1),
            None,
            Kind::Actor,
        );
        ally.party = true;
        let hit = CombatCaption::Damage {
            health: 54,
            fatigue: 0,
        };
        combat.caption(&pc, hit);
        assert!(combat.floaters.lines.is_empty());
        combat.floaters.enabled = true;
        combat.caption(&pc, hit);
        combat.caption(&pc, CombatCaption::Message(12));
        combat.caption(&ally, hit);
        let floats = &mut combat.floaters;
        floats.advance(Duration::ZERO, 14);
        let tick = Duration::from_millis(100);
        let lines: Vec<_> = floats
            .lines
            .iter()
            .map(|e| (e.offset(tick), e.color))
            .collect();
        assert_eq!(
            lines,
            [
                (Some(50), [255, 0, 0]),
                (Some(64), [255, 0, 0]),
                (Some(50), [255, 255, 0])
            ]
        );
        floats.advance(Duration::from_secs(2), 14);
        assert!(floats.lines.is_empty());
    }
}
