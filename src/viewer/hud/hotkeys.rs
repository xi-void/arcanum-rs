use super::*;
use arcanum_rs::content::world::{HOTKEY_COUNT, Hotkey, HotkeyAbility, InventoryReader};

#[derive(Default)]
pub(super) struct Bank {
    revision: Option<u64>,
    slots: [Option<Slot>; HOTKEY_COUNT],
    pub(super) drag: Option<(Action, Arc<LoadedFrame>)>,
    pub(super) pointer: Option<(u32, u32)>,
}

struct Slot {
    component: usize,
    icon: Arc<LoadedFrame>,
    count: Option<usize>,
    badge: Option<Arc<LoadedFrame>>,
}

// CE clamps width and height independently before centering in the slot.
fn icon_rect(slot: Rect, scale: u32, frame: &SpriteFrame) -> Rect {
    let w = (frame.width * scale / 100).clamp(1, slot.w.max(1));
    let h = (frame.height * scale / 100).clamp(1, slot.h.max(1));
    Rect {
        x: slot.x + (slot.w.saturating_sub(w) / 2) as i32,
        y: slot.y + (slot.h.saturating_sub(h) / 2) as i32,
        w,
        h,
    }
}

impl Hud {
    pub(in crate::viewer) fn toggle_skills(&mut self) {
        self.spells_open = false;
        self.skills_open = !self.skills_open;
        self.clear_layout();
    }

    pub(in crate::viewer) fn refresh_hotkeys(
        &mut self,
        reader: &mut InventoryReader,
        world: &InteractiveWorld,
    ) {
        if self.hotkeys.revision == Some(world.inventory_revision()) {
            return;
        }
        self.hotkeys.revision = Some(world.inventory_revision());
        let slots = world.hotkeys();
        let rules = world.progression_rules();
        let skills = world.character_statistics().skills;
        for (i, c) in self.components.iter_mut().enumerate() {
            if let Some(Action::UseSkill(skill)) = c.config.action {
                c.config.hover_message = rules.skills.get(skill).cloned();
                c.config.disabled = skill != 5 && skills.get(skill).is_none_or(|s| s.level <= 0);
                continue;
            }
            let Some(Action::Hotkey(index)) = c.config.action else {
                continue;
            };
            let Some(entry) = slots.get(index) else {
                continue;
            };
            let previous = self.hotkeys.slots[index].take();
            c.config.hover_message = None;
            let Some(entry) = entry else { continue };
            let (display, quantity) = match entry {
                Hotkey::Item { id, quantity } => {
                    (reader.hotkey_item_art(world, id), Some(*quantity))
                }
                Hotkey::Ability(ability) => {
                    let (name, art) = match *ability {
                        HotkeyAbility::Spell(id) => (
                            rules.spells.get(id).map(|s| s.name.as_str()),
                            self.sheet_style
                                .as_ref()
                                .and_then(|s| s.spell_icon_bases.get(id / 5))
                                .map(|base| base + 1 + (id % 5) as i32),
                        ),
                        HotkeyAbility::Skill(id) => (
                            rules.skills.get(id).map(String::as_str),
                            arcanum_rs::content::world::ACTIVE_SKILLS
                                .iter()
                                .position(|&s| s == id)
                                .map(|n| [279, 280, 282, 278][n]),
                        ),
                    };
                    (
                        art.and_then(|n| rules.interface.get(&n))
                            .and_then(|path| reader.sheet_art(path, 0).ok())
                            .map(|art| (name.unwrap_or("").to_owned(), art)),
                        None,
                    )
                }
            };
            if let Some((name, icon)) = display {
                c.config.hover_message = Some(name);
                let badge = if let Some(slot) = previous.filter(|s| s.count == quantity) {
                    slot.badge
                } else {
                    quantity
                        .filter(|n| *n < 10_000)
                        .zip(c.label.as_ref())
                        .map(|(count, label)| {
                            let text = label.text(&count.to_string());
                            let [w, h] = c.config.size;
                            let mut frame = sprite([w, h], [0; 4]);
                            let rect = Rect { x: 0, y: 0, w, h };
                            draw_text(&mut frame, &text, &c.config, rect, rect, 100);
                            generated_frame("hotkey-count", frame)
                        })
                };
                self.hotkeys.slots[index] = Some(Slot {
                    component: i,
                    icon,
                    count: quantity,
                    badge,
                });
            }
        }
    }

    pub(in crate::viewer) fn hovered_hotkey_label(&self) -> Option<&str> {
        let config = &self.components.get(self.hover?)?.config;
        if self.hotkeys.drag.is_some()
            || !matches!(
                config.action,
                Some(Action::Hotkey(_) | Action::UseSkill(_) | Action::CastSpell(_))
            )
        {
            return None;
        }
        config.hover_message.as_deref()
    }

    pub(in crate::viewer) fn begin_hotkey_drag(&mut self, point: (u32, u32)) -> bool {
        let Some(i) = self.select(point) else {
            return false;
        };
        let Some(action) = self.available_action(i) else {
            return false;
        };
        let icon = match action {
            Action::Hotkey(n) => self
                .hotkeys
                .slots
                .get(n)
                .and_then(Option::as_ref)
                .map(|s| &s.icon),
            Action::CastSpell(_) | Action::UseSkill(_) => Some(&self.components[i].art),
            _ => None,
        };
        if let Some(icon) = icon {
            self.hotkeys.drag = Some((action, icon.clone()));
            true
        } else {
            false
        }
    }

    pub(in crate::viewer) fn cancel_hotkey_drag(&mut self) -> bool {
        self.hotkeys.drag.take().is_some()
    }

    pub(in crate::viewer) fn finish_hotkey_drag(
        &mut self,
        reader: &mut InventoryReader,
        world: &mut InteractiveWorld,
        point: Option<(u32, u32)>,
    ) -> bool {
        let Some((action, _)) = self.hotkeys.drag.take() else {
            return false;
        };
        let Some(point) = point else { return true };
        let dest = match self.hit(point) {
            Hit::Button(Action::Hotkey(n)) => Some(n),
            _ => None,
        };
        let result = match (action, dest) {
            (Action::Hotkey(from), Some(to)) => world.swap_hotkeys(from, to),
            (Action::CastSpell(id), Some(to)) => {
                reader.assign_hotkey(world, to, Some(HotkeyAbility::Spell(id)), None)
            }
            (Action::UseSkill(id), Some(to)) => {
                reader.assign_hotkey(world, to, Some(HotkeyAbility::Skill(id)), None)
            }
            (Action::Hotkey(from), None) => self.remove_hotkey_at(reader, world, from, point),
            _ => Ok(()),
        };
        if let Err(e) = result {
            world.ability_feedback(e);
        }
        true
    }

    pub(super) fn hotkey_draws(&self) -> impl Iterator<Item = OverlayDraw<'_>> {
        let slots = self
            .hotkeys
            .slots
            .iter()
            .enumerate()
            .flat_map(|(i, slot)| {
                let slot = slot.as_ref()?;
                if matches!(self.hotkeys.drag, Some((Action::Hotkey(n), _)) if i == n) {
                    return None;
                }
                let p = self.placed.get(slot.component)?.as_ref()?;
                let rect = icon_rect(p.full, p.scale, &slot.icon.decoded.frame);
                let count = Rect {
                    x: p.full.x + (2 * p.scale / 100) as i32,
                    y: p.full.y - (4 * p.scale / 100) as i32,
                    ..p.full
                };
                Some([
                    Some(overlay(&slot.icon, rect, rect.intersect(p.rect)?)),
                    slot.badge
                        .as_ref()
                        .map(|badge| overlay(badge, count, count)),
                ])
            })
            .flatten()
            .flatten();
        let drag = self
            .hotkeys
            .drag
            .as_ref()
            .zip(self.hotkeys.pointer)
            .map(|((_, art), point)| {
                let side = (32 * self.effective_scale / 100).max(1);
                let rect = Rect {
                    x: point.0 as i32 - (side / 2) as i32,
                    y: point.1 as i32 - (side / 2) as i32,
                    w: side,
                    h: side,
                };
                let icon = icon_rect(rect, self.effective_scale, &art.decoded.frame);
                overlay(art, icon, icon)
            });
        slots.chain(drag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_icons_center_small_items_and_fit_original_interface_art() {
        let slot = Rect {
            x: 10,
            y: 20,
            w: 40,
            h: 40,
        };
        assert_eq!(icon_rect(slot, 125, &sprite([64, 64], [0; 4])), slot);
        assert_eq!(
            icon_rect(slot, 125, &sprite([16, 8], [0; 4])),
            Rect {
                x: 20,
                y: 35,
                w: 20,
                h: 10
            }
        );
    }
}
