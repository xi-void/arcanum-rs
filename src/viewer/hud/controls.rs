use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Selector {
    Spells,
    Skills,
}

impl Hud {
    pub(in crate::viewer) fn toggle_spells(&mut self) {
        self.toggle_selector(Selector::Spells);
    }

    pub(in crate::viewer) fn toggle_skills(&mut self) {
        self.toggle_selector(Selector::Skills);
    }

    fn toggle_selector(&mut self, selector: Selector) {
        self.selector = (self.selector != Some(selector)).then_some(selector);
        self.selector_hidden = false;
        self.clear_layout();
    }

    pub(in crate::viewer) fn close_spells(&mut self) -> bool {
        if self.selector.take().is_none() {
            return false;
        }
        self.selector_hidden = false;
        self.clear_layout();
        true
    }

    pub(super) fn visible_selector(&self) -> Option<Selector> {
        self.selector.filter(|_| {
            !self.selector_hidden
                && !self.dialogue_open
                && !self.inventory_open()
                && !self.sheet.open
                && !self.journal_open()
                && self.written.is_none()
                && self.external_panel.is_none()
        })
    }

    fn selector_hidden_at(&self, point: (u32, u32)) -> bool {
        match self.bounds(Binding::SelectorArea) {
            Some((area, _)) if i64::from(point.1) < i64::from(area.y) => true,
            Some((area, _)) if area.contains(point) => false,
            _ => self.selector_hidden,
        }
    }

    pub(super) fn help_visible(&self) -> bool {
        self.hover_deadline.is_none()
            && !self.showing_priority()
            && self.visible_selector().is_none()
            && !self.dialogue_open
            && !self.choosing_quantity()
            && self.hotkeys.drag.is_none()
            && !self.dragging_inventory()
            && self
                .hover
                .is_some_and(|i| self.components[i].config.help_entry.is_some())
    }

    pub(in crate::viewer) fn visible_clock_label(&self) -> Option<&str> {
        let control = &self.components[self.hover?].config;
        if control.binding == Some(Binding::GameClock) && self.help_visible() {
            control.hover_message.as_deref()
        } else {
            None
        }
    }

    pub(super) fn clock_feedback(&self, caption: &str) -> String {
        let (date, time) =
            arcanum_rs::content::travel::Clock::calendar(self.clock_seconds, self.clock_start_year);
        format!(
            "{caption}: {time}   {}: {date}",
            self.clock_date_label.as_deref().unwrap_or_default(),
        )
    }

    pub(super) fn track_control_hover(&mut self, point: Option<(u32, u32)>, changed: bool) {
        let control = self.hover.map(|i| &self.components[i].config);
        let clock = control.is_some_and(|c| c.binding == Some(Binding::GameClock));
        let help = control.is_some_and(|c| c.help_entry.is_some());
        let rotate = self.selector.is_some()
            && point.is_some_and(|p| self.selector_hidden_at(p) != self.selector_hidden);
        // TIG emits one idle event after the pointer has rested for 35 ms.
        self.hover_deadline = (rotate
            || self.sheet.hint.is_some() && (changed || self.hover_deadline.is_some())
            || help && !clock && (changed || self.hover_deadline.is_some()))
        .then(|| Instant::now() + Duration::from_millis(36));
        if !changed {
            return;
        }
        let caption = control
            .and_then(|c| c.hover_message.as_ref())
            .cloned()
            .unwrap_or_default();
        let action = control.and_then(|c| c.action);
        if help {
            let label = if clock {
                self.clock_feedback(&caption)
            } else {
                caption.clone()
            };
            self.set_label(Binding::FeedbackText, &label);
        }
        if self.selector.is_some() {
            self.set_label(
                Binding::SpellCaption,
                if matches!(action, Some(Action::SpellCollege(_) | Action::CastSpell(_))) {
                    &caption
                } else {
                    ""
                },
            );
            self.set_label(
                Binding::SkillCaption,
                if matches!(action, Some(Action::UseSkill(_))) {
                    &caption
                } else {
                    ""
                },
            );
        }
    }

    pub(in crate::viewer) fn hover_deadline(&self) -> Option<Instant> {
        self.hover_deadline
            .into_iter()
            .chain(self.messages.as_ref().and_then(|w| w.award_until))
            .min()
    }

    pub(in crate::viewer) fn settle_hover(&mut self, now: Instant) -> bool {
        let mut expired = false;
        if let Some(window) = &mut self.messages
            && window.award_until.is_some_and(|due| now >= due)
        {
            window.award_until = None;
            expired = true;
        }
        if self.hover_deadline.is_none_or(|due| now < due) {
            return expired;
        }
        self.hover_deadline = None;
        if self.selector.is_some()
            && let Some(point) = self.hotkeys.pointer
        {
            let hidden = self.selector_hidden_at(point);
            if self.selector_hidden != hidden {
                self.selector_hidden = hidden;
                self.clear_layout();
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::hud::tests::{capture_panel, readable_hud, render_scene};
    use arcanum_rs::{
        content::maps::Catalog, developer::PlayerCommand, prototype::SerializedPrototypeId,
    };

    fn center(hud: &Hud, id: &str) -> (u32, u32) {
        let i = hud
            .components
            .iter()
            .position(|c| c.config.id == id)
            .unwrap();
        let rect = hud.placed[i].as_ref().unwrap().rect;
        (rect.x as u32 + rect.w / 2, rect.y as u32 + rect.h / 2)
    }

    fn idle(hud: &mut Hud, point: (u32, u32)) {
        hud.hover(Some(point));
        if let Some(deadline) = hud.hover_deadline() {
            assert!(hud.settle_hover(deadline));
        }
    }

    #[test]
    #[ignore = "requires installed Classic clock artwork and messages"]
    fn stationary_clock_hover_updates_time_and_date() {
        let game = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut vfs = Vfs::from_game(game, Policy::Ce).unwrap();
        let mut hud = Hud::load(&ThemeSource::hud(), &mut vfs, Some(100)).unwrap();
        hud.layout((800, 600));
        let new_year = 360 * 86400;
        hud.set_game_time(new_year - 1);
        hud.hover(Some(center(&hud, "clock-daylight")));
        assert_eq!(
            hud.diagnostics()["hud_help"],
            "Current Time: 23:59:59   Current Date: 12/30/1885"
        );

        let redraw = hud.set_game_time(new_year);
        assert_eq!(
            hud.diagnostics()["hud_help"],
            "Current Time: 00:00:00   Current Date: 1/1/1886"
        );
        assert!(redraw);
        let clock = hud.bound(Binding::GameClock).unwrap();
        let face = hud.components[clock].art.clone();
        assert!(hud.set_game_time(new_year + 1));
        assert!(Arc::ptr_eq(&face, &hud.components[clock].art));
        assert_eq!(
            hud.diagnostics()["hud_help"],
            "Current Time: 00:00:01   Current Date: 1/1/1886"
        );
        assert!(!hud.set_game_time(new_year + 1));

        let spells = center(&hud, "spells");
        idle(&mut hud, spells);
        assert!(!hud.set_game_time(new_year + 2));
        assert_eq!(hud.diagnostics()["hud_help"], "Spells");
    }

    #[test]
    #[ignore = "requires installed HUD, weapons and hardware Vulkan"]
    fn installed_classic_control_feedback_selectors_and_weapon_art() {
        let (mut world, mut reader, original) = inventory::tests::installed_inventory_hud();
        let maps = Catalog::load(reader.resources()).unwrap();
        let region = maps
            .find("5011")
            .unwrap()
            .files(reader.resources())
            .unwrap()
            .bounds();
        let mut camera = region.camera((80, 102)).unwrap();
        let mut grant = |proto, qty| {
            world
                .player_command(
                    reader.resources(),
                    PlayerCommand::AddItem(SerializedPrototypeId(proto), qty),
                )
                .unwrap()["items"][0]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let sword = grant(6162, 1); // Charmed Great Sword, eight mana in the combat-hover reference.
        let mut weapons = Vec::new();
        for (proto, ammo, qty, icon) in [
            (6117, 7058, 70, "arrows"),
            (6128, 7059, 1015, "bullets"),
            (6174, 7060, 1038, "charges"),
            (6061, 7061, 83, "fuel"),
            (6183, 0, 80, "mana"),
        ] {
            if ammo != 0 {
                grant(ammo, qty);
            }
            weapons.push((grant(proto, 1), icon, qty));
        }
        for spell in ["Disarm", "Charm", "Harm", "Magelock"] {
            world
                .player_command(reader.resources(), PlayerCommand::LearnSpell(spell.into()))
                .unwrap();
        }
        let readable = readable_hud(reader.resources());
        for (mut hud, size, scale) in [(original, (800, 600), 100), (readable, (1280, 720), 125)] {
            hud.set_scale(scale);
            camera.resize(size);
            let capture = |hud: &Hud, world: &InteractiveWorld, name: &str| {
                if std::env::var_os("ARCANUM_TYPOGRAPHY_CAPTURES").is_none() {
                    return;
                }
                let pixels = render_scene(
                    hud,
                    size,
                    1,
                    world.visible_assets_at(&camera, size, Duration::ZERO),
                );
                capture_panel(name, size, pixels);
            };
            hud.refresh_player_hud(&world);
            hud.refresh_hotkeys(&mut reader, &world);
            hud.refresh_spellbook(&mut reader, &world);
            hud.layout(size);
            hud.set_game_time(86_400 + 7_384);
            hud.hover(Some(center(&hud, "clock-daylight")));
            assert_eq!(
                hud.diagnostics()["hud_help"],
                "Current Time: 02:03:04   Current Date: 1/2/1885"
            );
            for (id, name) in [
                ("character", "Character Editor"),
                ("journal", "Log Book"),
                ("inventory", "Inventory"),
                ("local-map", "Maps"),
                ("fate", "Fate Points"),
                ("rest", "Sleep"),
                ("schematics", "Schematics"),
                ("spells", "Spells"),
                ("skills", "Skills"),
                ("combat", "Combat Toggle"),
            ] {
                if id == "combat" {
                    reader
                        .change_equipment(&mut world, EquipmentSlot::Weapon, Some(&sword), None)
                        .unwrap();
                    hud.refresh_player_hud(&world);
                    hud.layout(size);
                }
                let point = center(&hud, id);
                assert!(matches!(hud.hit(point), Hit::Button(_)));
                hud.hover(Some(point));
                assert!(!hud.help_visible());
                assert!(hud.settle_hover(hud.hover_deadline().unwrap()));
                assert_eq!(hud.diagnostics()["hud_help"], name);
                assert!(
                    hud.draws(false)
                        .any(|d| d.asset.source.virtual_path == "ui/feedback-icon")
                );
                if matches!(id, "spells" | "skills" | "combat") {
                    capture(&hud, &world, &format!("hover-{id}"));
                }
            }
            reader
                .change_equipment(&mut world, EquipmentSlot::Weapon, None, None)
                .unwrap();
            hud.refresh_player_hud(&world);
            for (id, action, panel) in [
                ("spells", Action::ToggleSpells, "conveyance-panel"),
                ("skills", Action::ToggleSkills, "skill-panel"),
            ] {
                let point = center(&hud, id);
                assert!(hud.press(point));
                assert_eq!(hud.release(point), Some(action));
                if action == Action::ToggleSpells {
                    hud.toggle_spells();
                } else {
                    hud.toggle_skills();
                }
                hud.refresh_spellbook(&mut reader, &world);
                hud.layout(size);
                if action == Action::ToggleSpells {
                    let college = center(&hud, "select-college-11");
                    assert!(hud.press(college));
                    assert_eq!(hud.release(college), Some(Action::SpellCollege(11)));
                    hud.choose_college(11);
                    hud.refresh_spellbook(&mut reader, &world);
                    hud.layout(size);
                    idle(&mut hud, point);
                } else {
                    let path = world.progression_rules().interface.get(&274).unwrap();
                    assert!(hud.components.iter().any(|c| c.config.skill_panel
                        && c.config.image.as_deref()
                            == Some(&format!("vfs:{path}").to_lowercase())));
                }
                assert!(!hud.help_visible());
                let open = |hud: &Hud| {
                    hud.draws(false)
                        .any(|d| d.asset.source.virtual_path == format!("ui/{panel}"))
                };
                assert!(open(&hud));
                capture(&hud, &world, &format!("{id}-open"));
                let i = hud
                    .components
                    .iter()
                    .position(|c| c.config.action == Some(action))
                    .unwrap();
                let selected = hud.components[i].state_art[2].as_ref().unwrap().clone();
                idle(&mut hud, (size.0 / 2, size.1 / 2));
                hud.layout(size);
                assert!(!open(&hud));
                assert!(hud.draws(false).any(|d| Arc::ptr_eq(d.asset, &selected)));
                capture(&hud, &world, &format!("{id}-latched"));
                // Crossing from the empty world onto bare HUD art can change
                // the selector face even when neither pixel is a button.
                let area = hud.bounds(Binding::SelectorArea).unwrap().0;
                let inside = (area.x as u32 + 1, area.y as u32 + 1);
                assert!(hud.hover(Some(inside)));
                assert!(hud.settle_hover(hud.hover_deadline().unwrap()));
                hud.layout(size);
                assert!(open(&hud));
                let entry = if id == "skills" {
                    "pick-pocket"
                } else {
                    "disarm"
                };
                let point = center(&hud, entry);
                assert!(matches!(
                    hud.hit(point),
                    Hit::Button(Action::UseSkill(5) | Action::CastSpell(55))
                ));
                idle(&mut hud, point);
                let caption = if id == "skills" {
                    Binding::SkillCaption
                } else {
                    Binding::SpellCaption
                };
                assert_eq!(
                    hud.components[hud.bound(caption).unwrap()]
                        .label
                        .as_ref()
                        .unwrap()
                        .value,
                    if id == "skills" {
                        "Pick Pocket"
                    } else {
                        "Harm"
                    }
                );
                if id == "skills" {
                    capture(&hud, &world, "skills-pick-pocket");
                }
            }
            hud.toggle_skills();
            hud.layout(size);
            assert!(hud.visible_selector().is_none());
            for (id, kind, expected) in &weapons {
                reader
                    .change_equipment(&mut world, EquipmentSlot::Weapon, Some(id), None)
                    .unwrap();
                hud.open_inventory(&mut reader, &world, None).unwrap();
                hud.refresh_player_hud(&world);
                hud.layout(size);
                let point = center(&hud, "equipment-weapon");
                hud.hover(Some(point));
                assert_eq!(
                    hud.diagnostics()["weapon_counter"],
                    format!("{expected:06}")
                );
                assert!(
                    hud.draws(false)
                        .any(|d| d.asset.source.virtual_path == format!("ui/counter-{kind}"))
                );
                capture(&hud, &world, &format!("counter-{kind}"));
                hud.dismiss_inventory(&mut world);
            }
            reader
                .change_equipment(&mut world, EquipmentSlot::Weapon, None, None)
                .unwrap();
        }
    }
}
