//! Classic's rotating information window. Content selects a message, the
//! package supplies its artwork, label rectangles and typography.
use super::*;
use arcanum_rs::content::{
    feedback::Kind,
    load_mes,
    script::awards::AwardKind,
    world::{SpellInfo, TargetInfo},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Style {
    script_icons: [i32; 3],
    skill_icons: [i32; 4],
    curse: i32,
    blessing: i32,
    colleges: [i32; 16],
    target: i32,
    penalties: [i32; 7],
    penalty_slots: [[u16; 2]; 6],
    selector_lift: u16,
}

impl Style {
    fn icon(&self, kind: Kind) -> Option<i32> {
        match kind {
            Kind::PrintLine(n @ 4..=6) | Kind::Examine(n @ 4..=6) => {
                Some(self.script_icons[(n - 4) as usize])
            }
            Kind::Award(AwardKind::Blessing) => Some(self.blessing),
            Kind::Award(AwardKind::Curse) => Some(self.curse),
            Kind::Operation => Some(self.script_icons[0]),
            _ => None,
        }
    }
}

#[derive(PartialEq)]
enum Active {
    Notice(Feedback),
    Sheet(sheet::Hint),
    Spell {
        id: usize,
        fatigue: i32,
        upkeep: Option<(i32, u64)>,
    },
}

pub(super) struct Window {
    style: Style,
    art: BTreeMap<i32, Arc<LoadedFrame>>,
    active: Option<Active>,
    icon: Option<i32>,
    pub(super) target: Option<TargetInfo>,
    pub(super) award_until: Option<Instant>,
    to_hit: String,
}

impl Window {
    pub(super) fn load(
        style: Style,
        game: &mut Vfs,
        help: Option<&arcanum_rs::mes::Mes>,
    ) -> Result<Self, Box<dyn Error>> {
        let interface = load_mes(game, "art/interface/interface.mes")?;
        let mut art = BTreeMap::new();
        for id in style
            .script_icons
            .into_iter()
            .chain([style.curse, style.blessing, style.target])
            .chain(style.colleges)
            .chain(style.skill_icons)
            .chain(style.penalties)
        {
            let file = interface
                .mes
                .get(id)
                .ok_or_else(|| format!("Missing interface ART {id}"))?;
            let path = format!("art/interface/{}", file.trim());
            art.insert(id, Arc::new(load_frame(game, &path, 0)?));
        }
        Ok(Self {
            style,
            art,
            active: None,
            icon: None,
            target: None,
            award_until: None,
            to_hit: help
                .and_then(|m| m.get(20))
                .ok_or("Missing To Hit label")?
                .to_owned(),
        })
    }

    pub(super) fn icon(&self) -> Option<&Arc<LoadedFrame>> {
        self.art.get(&self.icon?)
    }
    pub(super) fn target_art(&self) -> &Arc<LoadedFrame> {
        &self.art[&self.style.target]
    }

    fn penalties(&self) -> impl Iterator<Item = &Arc<LoadedFrame>> {
        let t = self.target.unwrap_or_default();
        [
            t.strength,
            t.range,
            t.perception,
            t.light,
            t.injury,
            t.blocked,
            t.aptitude,
        ]
        .into_iter()
        .zip(self.style.penalties)
        .filter(|(active, _)| *active)
        .map(|(_, id)| &self.art[&id])
    }
}

fn cost_line<'a>(spell: SpellInfo<'_>, label: impl Fn(i32) -> &'a str) -> String {
    let mut line = format!("{}: {}", label(59), spell.fatigue);
    match spell.upkeep {
        Some((cost, 1)) => line.push_str(&format!("  ({cost} / {})", label(74))),
        Some((cost, seconds)) => line.push_str(&format!("  ({cost} / {seconds} {})", label(75))),
        None => (),
    }
    line
}

impl Hud {
    // CE sub_552770 gives a just-granted award three seconds before hover
    // information may replace it. The next explicit message still wins.
    pub(in crate::viewer) fn award_received(&mut self, now: Instant) {
        if let Some(window) = &mut self.messages {
            window.award_until = Some(now + Duration::from_secs(3));
        }
    }

    pub(in crate::viewer) fn award_priority(&self, world: &InteractiveWorld) -> bool {
        self.messages
            .as_ref()
            .is_some_and(|w| w.award_until.is_some())
            && matches!(world.feedback().kind, Kind::Award(_))
            && !self.dialogue_open
            && !self.inventory_open()
            && self.visible_selector().is_none()
    }

    pub(super) fn showing_priority(&self) -> bool {
        self.messages.as_ref().is_some_and(|w| {
            matches!(&w.active, Some(Active::Notice(n)) if n.kind == Kind::Operation
                || w.award_until.is_some() && matches!(n.kind, Kind::Award(_)))
        })
    }

    pub(in crate::viewer) fn has_messages(&self) -> bool {
        self.messages.is_some()
    }

    pub(in crate::viewer) fn accepts_operation(&self) -> bool {
        !self.dialogue_open
            && !self.sheet_open()
            && !self.journal_open()
            && !self.written_open()
            && !self.inventory_open()
            && self.visible_selector().is_none()
            && self.external_panel.is_none()
    }

    /// Front-end menus draw a separate bottom bar. Reuse the same rendered labels,
    /// icon and package offsets relative to that bar, independent of world zoom.
    pub(in crate::viewer) fn menu_message_parts(
        &self,
        bottom: Rect,
    ) -> impl Iterator<Item = (&Arc<LoadedFrame>, Rect)> {
        let panel = self.bound(Binding::FeedbackPanel);
        self.components.iter().filter_map(move |part| {
            if part.parent != panel || part.config.binding == Some(Binding::FeedbackText) {
                return None;
            }
            let panel = &self.components[panel?];
            let asset = if part.config.binding == Some(Binding::FeedbackIcon) {
                self.messages.as_ref()?.icon()?
            } else {
                if part.label.as_ref()?.value.is_empty() {
                    return None;
                }
                &part.art
            };
            let parent = layout_rect(&panel.config, bottom, 100);
            Some((asset, layout_rect(&part.config, parent, 100)))
        })
    }

    pub(super) fn clear_message(&mut self) {
        if let Some(window) = &mut self.messages {
            window.active = None;
            window.icon = None;
        }
    }

    pub(super) fn message_visible(&self, binding: Option<Binding>) -> bool {
        if self.help_visible() {
            return matches!(
                binding,
                None | Some(Binding::FeedbackPanel | Binding::FeedbackText | Binding::FeedbackIcon)
            );
        }
        binding != Some(Binding::FeedbackText)
            && self.messages.as_ref().is_some_and(|w| w.active.is_some())
    }

    // The selector occupies the message face itself. Lift the same window,
    // leaving every selector button, caption and hit region in place.
    pub(super) fn message_lift(&self) -> Option<i32> {
        let window = self.messages.as_ref()?;
        (self.visible_selector().is_some() && matches!(window.active, Some(Active::Spell { .. })))
            .then(|| (u32::from(window.style.selector_lift) * self.effective_scale / 100) as i32)
    }

    /// Returns true if the package consumed the message. Text-only packages
    /// continue to use npc-context and inventory-hover.
    pub(in crate::viewer) fn present_message(
        &mut self,
        world: &InteractiveWorld,
        notice: Option<&Feedback>,
    ) -> bool {
        use Binding::*;
        if self.messages.is_none() {
            return false;
        }
        let operation = notice.is_some_and(|n| n.kind == Kind::Operation);
        let hint = self.sheet.hint.filter(|_| {
            !operation
                && self.sheet_open()
                && self.hover_deadline.is_none()
                && self.sheet_message().is_empty()
        });
        if !operation
            && (self.dialogue_open
                || self.sheet_open() && hint.is_none()
                || self.journal_open()
                || self.written_open()
                || self.external_panel.is_some())
        {
            self.clear_message();
            return false;
        }
        let selector_visible = !operation && self.visible_selector().is_some();
        let (spell, notice) = if operation {
            (None, notice)
        } else if let Some(hint) = hint {
            let spell = if let sheet::Hint::Spell(id) = hint {
                let (race, mastery) = self.sheet.caster;
                world.spell_info_for(id, race, mastery)
            } else {
                None
            };
            (spell, None)
        } else if self.award_priority(world) {
            (None, Some(world.feedback()))
        } else {
            // Only the normal learned-spell targeting prompt gets promoted.
            // A target, error, consumable or completed action has its own context.
            let selected = match notice.map(|n| n.kind) {
                Some(Kind::TargetSpell(id))
                    if !selector_visible
                        && !self.inventory_open()
                        && world.selected_spell() == Some(id) =>
                {
                    Some(id)
                }
                _ => None,
            };
            (
                self.hovered_spell(world)
                    .or(selected)
                    .and_then(|id| world.learned_spell_info(id)),
                notice,
            )
        };
        let window = self.messages.as_mut().unwrap();
        let mut title = "";
        let mut text = "";
        let mut detail = "";
        let mut description = "";
        let mut wide = false;
        let mut requirement = String::new();
        let mut cost = String::new();
        let mut minimum = String::new();
        let mut minimum_field = SkillMinimum;
        if let Some(spell) = spell {
            let key = Active::Spell {
                id: spell.id,
                fatigue: spell.fatigue,
                upkeep: spell.upkeep,
            };
            if window.active.as_ref() == Some(&key) {
                return true;
            }
            window.active = Some(key);
            window.icon = Some(window.style.colleges[spell.id / 5]);
            title = spell.name;
            description = spell.description;
            requirement = format!("{}: {}", world.interface_message(73), spell.minimum_wp);
            cost = cost_line(spell, |n| world.interface_message(n));
        } else if let Some(hint) = hint {
            use sheet::Hint;
            if window.active == Some(Active::Sheet(hint)) {
                return true;
            }
            let rules = world.progression_rules();
            let mut icon = window.style.script_icons[2];
            match hint {
                Hint::General(id) => {
                    let entry = id
                        .checked_sub(100)
                        .and_then(|n| rules.sheet_help.get(n))
                        .map_or("", String::as_str);
                    if let Some((heading, body)) = entry.split_once('\n') {
                        title = heading.trim_end_matches('\r');
                        detail = body;
                    } else {
                        text = entry;
                    }
                }
                Hint::Skill(id) => {
                    title = &rules.skills[id];
                    detail = &rules.skill_descriptions[id];
                    icon = window.style.skill_icons[id / 4];
                    if let Some((label, value)) =
                        rules.next_skill_requirement(id, self.sheet.investments[id])
                    {
                        minimum = format!("{label}: {value}");
                    }
                }
                Hint::College(id) => {
                    title = &rules.colleges[id];
                    let mastered = self.sheet.caster.1 == Some(id as u32);
                    detail = &rules.college_descriptions[id][usize::from(mastered)];
                    icon = window.style.colleges[id];
                }
                Hint::Discipline(id) => {
                    title = &rules.disciplines[id];
                    detail = &rules.tech_descriptions[id];
                }
                Hint::Degree(id, rank) => {
                    title = &rules.degree_titles[rank];
                    detail = &rules.tech_descriptions[8 + 8 * id + rank];
                    minimum_field = DegreeMinimum;
                    minimum = format!(
                        "{}: {}",
                        world.interface_message(17),
                        arcanum_rs::content::character::progression::DEGREE_INT[rank]
                    );
                }
                Hint::Spell(_) => {}
            }
            if title.is_empty() && text.is_empty() {
                self.clear_message();
                return false;
            }
            window.active = Some(Active::Sheet(hint));
            window.icon = Some(icon);
        } else if let Some(notice) = notice
            && let Some(icon) = window.style.icon(notice.kind)
            && !notice.is_empty()
            && !selector_visible
        {
            if matches!(&window.active, Some(Active::Notice(prev)) if prev == notice) {
                return true;
            }
            window.active = Some(Active::Notice(notice.clone()));
            window.icon = Some(icon);
            let (binding, body) = if let Some((heading, body)) = notice.fields() {
                title = heading;
                detail = body;
                (MessageDetail, body)
            } else {
                text = notice;
                (MessageText, text)
            };
            // CE retries overflowing PRINT_LINE text over the entire window,
            // without the emblem. Awards and spells keep their icon.
            wide = matches!(notice.kind, Kind::PrintLine(_) | Kind::Examine(_))
                && self.bound(binding).is_some_and(|index| {
                    let c = &self.components[index];
                    c.label.as_ref().is_some_and(|l| {
                        l.text(body).height(c.config.size[0], true, 100) > c.config.size[1]
                    })
                });
            if wide {
                self.messages.as_mut().unwrap().icon = None;
            }
        } else {
            self.clear_message();
            return false;
        }
        for (normal, expanded, value) in [
            (MessageText, MessageWideText, text),
            (MessageDetail, MessageWideDetail, detail),
        ] {
            self.set_label(normal, if wide { "" } else { value });
            self.set_label(expanded, if wide { value } else { "" });
        }
        self.set_label(
            if minimum_field == SkillMinimum {
                DegreeMinimum
            } else {
                SkillMinimum
            },
            "",
        );
        self.set_label(MessageWideTitle, if wide { title } else { "" });
        self.examination_row([
            (MessageTitle, if wide { "" } else { title }),
            (minimum_field, &minimum),
        ]);
        self.set_label(SpellDescription, description);
        self.examination_row([(SpellRequirement, &requirement), (SpellCost, &cost)]);
        true
    }

    pub(super) fn target_message(&mut self, target: Option<TargetInfo>) -> String {
        use Binding::*;
        let Some(window) = &mut self.messages else {
            let hint = target.map_or_else(String::new, |t| format!("To Hit {}%", t.percent));
            self.set_label(NpcCombatHint, &hint);
            return hint;
        };
        if window.target != target {
            window.target = target;
            let penalties = window.penalties().next().is_some();
            let caption = if target.is_some() && !penalties {
                window.to_hit.clone()
            } else {
                String::new()
            };
            let chance = target.map_or_else(String::new, |t| format!("{}%", t.percent));
            self.set_label(NpcCombatHint, &caption);
            self.set_label(NpcChance, if penalties { "" } else { &chance });
            self.set_label(NpcPenaltyChance, if penalties { &chance } else { "" });
        }
        String::new()
    }

    pub(super) fn penalty_draws(&self) -> impl Iterator<Item = OverlayDraw<'_>> {
        self.messages
            .iter()
            .filter(|w| w.target.is_some())
            .flat_map(move |w| {
                let placement = self
                    .placed_bound(Binding::NpcTarget)
                    .and_then(|i| self.placed[i].as_ref());
                w.penalties()
                    .zip(w.style.penalty_slots)
                    .filter_map(move |(asset, [x, y])| {
                        let p = placement?;
                        let frame = &asset.decoded.frame;
                        let rect = Rect {
                            x: p.full.x + (u32::from(x) * p.scale / 100) as i32,
                            y: p.full.y + (u32::from(y) * p.scale / 100) as i32,
                            w: frame.width * p.scale / 100,
                            h: frame.height * p.scale / 100,
                        };
                        Some(overlay(asset, rect, rect.intersect(p.rect)?))
                    })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{capture_panel, readable_hud, render_hud};
    use super::*;
    use arcanum_rs::{content::world::HotkeyAbility, developer::PlayerCommand};

    #[test]
    fn classic_message_categories_use_interface_ids() {
        let style = parse(include_str!("../../../ui/classic/theme.toml"))
            .unwrap()
            .messages
            .unwrap();
        assert_eq!(style.icon(Kind::Plain), None);
        assert_eq!(style.icon(Kind::Operation), Some(442));
        assert_eq!(style.skill_icons, [799, 800, 801, 802]);
        assert_eq!(style.icon(Kind::PrintLine(7)), None);
        assert_eq!(style.icon(Kind::Award(AwardKind::Curse)), Some(440));
        assert_eq!(style.icon(Kind::Award(AwardKind::Blessing)), Some(441));
        for n in 4..=6 {
            assert_eq!(style.icon(Kind::PrintLine(n)), Some(438 + n));
        }
        assert_eq!(style.target, 582);
        assert!(style.colleges.into_iter().eq(446..=461));
    }

    fn value(hud: &Hud, binding: Binding) -> &str {
        &hud.components[hud.bound(binding).unwrap()]
            .label
            .as_ref()
            .unwrap()
            .value
    }

    fn point(hud: &Hud, action: Action) -> (u32, u32) {
        let i = hud
            .components
            .iter()
            .position(|c| c.config.action == Some(action))
            .unwrap();
        let r = hud.placed[i].as_ref().unwrap().rect;
        (r.x as u32 + r.w / 2, r.y as u32 + r.h / 2)
    }

    fn field(hud: &Hud, id: &str) -> usize {
        hud.components
            .iter()
            .position(|c| c.config.id == id)
            .unwrap_or_else(|| panic!("{id}"))
    }

    fn hint(hud: &mut Hud, world: &InteractiveWorld, id: &str, expected: sheet::Hint) {
        let r = hud.placed[field(hud, id)]
            .as_ref()
            .unwrap_or_else(|| panic!("{id}"))
            .rect;
        hud.hover(Some((r.x as u32 + r.w / 2, r.y as u32 + r.h / 2)));
        assert_eq!(hud.sheet.hint, Some(expected), "{id}");
        if let Some(deadline) = hud.hover_deadline() {
            assert!(!hud.present_message(world, None));
            assert!(hud.settle_hover(deadline));
        }
        assert!(hud.present_message(world, None), "{id} {expected:?}");
        for binding in [Binding::MessageDetail, Binding::SpellDescription] {
            let c = &hud.components[hud.bound(binding).unwrap()];
            if let Some(text) = c.text.as_ref().filter(|t| t.scalable()) {
                let [width, height] = c.config.size;
                assert!(text.height(width, true, 100) <= height, "{id} {expected:?}");
            }
        }
    }

    #[test]
    #[ignore = "requires installed Classic UI, isolated M164 saves and Vulkan"]
    fn installed_m164_sheet_hints_and_targeting() {
        use Binding::*;
        use sheet::{Control, Hint::*, Page};
        let (mut world, mut reader, original, _) =
            inventory::tests::saved_hud("000000000000000018f216ee54b9f5cd000ca77200000000");
        let stats = world.character_statistics();
        assert_eq!(stats.name, "Raethrys Telvanni");
        let readable = readable_hud(reader.resources());
        for (mut hud, capture_width) in [(original, 800), (readable, 1280)] {
            hud.refresh_player_hud(&world);
            hud.refresh_hotkeys(&mut reader, &world);
            for (size, scale) in [
                ((800, 600), 100),
                ((1280, 720), 125),
                ((1365, 813), 150),
                ((1920, 1080), 200),
                ((1027, 711), 75),
            ] {
                hud.set_scale(scale);
                hud.layout(size);
                let capture = |hud: &Hud, kind: &str| {
                    if size.0 == capture_width {
                        capture_panel(kind, size, render_hud(hud, size));
                    }
                };
                reader.activate_hotkey(&mut world, 0, false).unwrap();
                hud.hover(None);
                assert_eq!(world.feedback().kind, Kind::TargetSpell(55));
                assert!(hud.present_message(&world, Some(world.feedback())));
                assert!(hud.message_lift().is_none());
                assert_eq!(value(&hud, MessageTitle), "Harm");
                assert!(!hud.present_message(&world, None)); // target-specific examination
                assert!(hud.messages.as_ref().unwrap().icon.is_none());
                assert!(hud.present_message(&world, Some(world.feedback())));
                capture(&hud, "m164-selected");
                hud.sheet_action(Action::ToggleCharacter, &mut world, &mut reader)
                    .unwrap();
                hud.refresh_sheet(&mut reader, &world);
                hud.layout(size);
                assert!(!hud.present_message(&world, Some(world.feedback())));
                let name = &hud.components[field(&hud, "sheet-name")];
                assert_eq!(name.label.as_ref().unwrap().value, stats.name);
                let bounds = |id| hud.placed[field(&hud, id)].as_ref().unwrap().rect;
                assert!(
                    bounds("sheet-name")
                        .intersect(bounds("sheet-level"))
                        .is_none()
                );
                for (id, n) in [
                    ("sheet-portrait", 100),
                    ("sheet-name", 101),
                    ("alignment-value", 102),
                    ("sheet-points", 103),
                    ("sheet-level", 104),
                    ("sheet-xp-next", 105),
                    ("sheet-health", 106),
                    ("sheet-fatigue", 107),
                    ("sheet-magick-aptitude", 108),
                    ("sheet-derived", 117),
                    ("sheet-resistance", 126),
                    ("tab-skills", 132),
                    ("tab-technology", 133),
                    ("tab-magick", 134),
                ] {
                    hint(&mut hud, &world, id, General(n));
                }
                assert_eq!(value(&hud, MessageTitle), "Spell Colleges");
                assert_eq!(hud.messages.as_ref().unwrap().icon, Some(444));
                capture(&hud, "m164-category");
                for (i, n) in [109, 111, 110, 112, 113, 115, 114, 116]
                    .into_iter()
                    .enumerate()
                {
                    for prefix in ["attribute", "buy-attribute", "refund-attribute"] {
                        hint(&mut hud, &world, &format!("{prefix}-{i}"), General(n));
                    }
                    hint(&mut hud, &world, &format!("derived-{i}"), General(118 + i));
                    if i < 5 {
                        hint(&mut hud, &world, &format!("resist-{i}"), General(127 + i));
                    }
                }
                let change = |hud: &mut Hud,
                              world: &mut InteractiveWorld,
                              reader: &mut InventoryReader,
                              control| {
                    hud.sheet_action(Action::Sheet(control), world, reader)
                        .unwrap();
                    hud.refresh_sheet(reader, world);
                    hud.layout(size);
                };
                // Merely hovering over the other tabs left the Skills page visible.
                for group in 0..4 {
                    hint(
                        &mut hud,
                        &world,
                        &format!("skill-group-{group}"),
                        General(135 + group),
                    );
                    change(&mut hud, &mut world, &mut reader, Control::Group(group));
                    for row in 0..4 {
                        let skill = group * 4 + row;
                        hint(&mut hud, &world, &format!("skill-name-{row}"), Skill(skill));
                        assert_eq!(
                            hud.messages.as_ref().unwrap().icon,
                            Some(799 + group as i32)
                        );
                        assert_eq!(
                            value(&hud, MessageTitle),
                            world.progression_rules().skills[skill]
                        );
                        assert!(!value(&hud, MessageDetail).is_empty());
                        assert!(value(&hud, SkillMinimum).ends_with(": 6"));
                        if skill == 1 {
                            capture(&hud, "m164-skill");
                        }
                    }
                }
                if size.0 == capture_width {
                    world
                        .player_command(
                            reader.resources(),
                            PlayerCommand::SetSkill("bow".into(), 5),
                        )
                        .unwrap();
                    change(&mut hud, &mut world, &mut reader, Control::Group(0));
                    hint(&mut hud, &world, "skill-name-0", Skill(0));
                    assert_eq!(value(&hud, SkillMinimum), "");
                    capture(&hud, "m164-max-bow");
                    world
                        .player_command(
                            reader.resources(),
                            PlayerCommand::SetSkill("bow".into(), 0),
                        )
                        .unwrap();
                    let buy = Control::Buy(sheet::Entry::Skill(1));
                    let p = point(&hud, Action::Sheet(buy));
                    hud.hover(Some(p));
                    change(&mut hud, &mut world, &mut reader, buy);
                    hud.hover(Some(p));
                    assert!(!hud.sheet_message().is_empty());
                    assert!(!hud.present_message(&world, None));
                    hint(&mut hud, &world, "skill-name-0", Skill(0));
                    assert_eq!(value(&hud, SkillMinimum), "Minimum DX to raise: 6");
                }
                change(
                    &mut hud,
                    &mut world,
                    &mut reader,
                    Control::Page(Page::Technology),
                );
                let mut novice = std::collections::BTreeSet::new();
                for discipline in 0..8 {
                    hint(
                        &mut hud,
                        &world,
                        &format!("discipline-{discipline}"),
                        Discipline(discipline),
                    );
                    change(
                        &mut hud,
                        &mut world,
                        &mut reader,
                        Control::Discipline(discipline),
                    );
                    for row in 0..7 {
                        hint(
                            &mut hud,
                            &world,
                            &format!("degree-name-{row}"),
                            Degree(discipline, row + 1),
                        );
                        assert_eq!(value(&hud, SkillMinimum), "");
                        assert!(!value(&hud, MessageDetail).is_empty());
                        if row == 0 {
                            assert_eq!(value(&hud, MessageTitle), "Novice");
                            assert_eq!(value(&hud, DegreeMinimum), "Minimum IN: 5");
                            novice.insert(value(&hud, MessageDetail).to_owned());
                            if discipline == 0 {
                                capture(&hud, "m164-degree");
                            }
                        }
                    }
                }
                assert_eq!(novice.len(), 8);
                change(
                    &mut hud,
                    &mut world,
                    &mut reader,
                    Control::Page(Page::Magick),
                );
                for college in 0..16 {
                    let p = point(&hud, Action::Sheet(Control::College(college)));
                    hud.hover(Some(p));
                    assert_eq!(hud.sheet.hint, Some(College(college)));
                    hud.settle_hover(hud.hover_deadline().unwrap());
                    assert!(hud.present_message(&world, None));
                    assert_eq!(
                        hud.messages.as_ref().unwrap().icon,
                        Some(446 + college as i32)
                    );
                    change(&mut hud, &mut world, &mut reader, Control::College(college));
                    for row in 0..5 {
                        let id = college * 5 + row;
                        for prefix in ["known-spell", "spell-name", "spell-requirement"] {
                            hint(&mut hud, &world, &format!("{prefix}-{row}"), Spell(id));
                        }
                        assert_eq!(
                            value(&hud, MessageTitle),
                            world.progression_rules().spells[id].name
                        );
                        assert_eq!(value(&hud, DegreeMinimum), "");
                        assert!(!value(&hud, SpellDescription).is_empty());
                        if id == 55 {
                            capture(&hud, "m164-sheet-harm");
                        }
                        if id == 0 {
                            assert_eq!(value(&hud, MessageTitle), "Disarm");
                            capture(&hud, "m164-sheet-disarm");
                        }
                    }
                }
                hud.hover(None);
                assert!(!hud.present_message(&world, Some(world.feedback())));
                hud.close_sheet();
                hud.layout(size);
                assert!(hud.present_message(&world, Some(world.feedback())));
                assert_eq!(value(&hud, MessageTitle), "Harm");
                world.reject_selected_spell("Out of range");
                assert!(!hud.present_message(&world, Some(world.feedback())));
                assert!(world.cancel_ability());
                assert!(!hud.present_message(&world, Some(world.feedback())));
                assert_eq!(stats.base[21], world.character_statistics().base[21]);
            }
            hud.open_follower_sheet(&mut world, "2:a09dcd637a15d4118f1d00e02920220c".into());
            hud.refresh_sheet(&mut reader, &world);
            assert_eq!(
                hud.components[field(&hud, "sheet-name")]
                    .label
                    .as_ref()
                    .unwrap()
                    .value,
                "Virgil"
            );
            hud.close_sheet();
        }
    }

    #[test]
    #[ignore = "requires installed UAP, M160 altarpasswordinventory and hardware Vulkan"]
    fn installed_m164_message_transitions() {
        use Binding::*;
        let (mut world, mut reader, original, _) =
            inventory::tests::saved_hud("000000000000000018f216ee54b9f5cd000ca77200000000");
        let (_, passport) =
            reader.hovered_item_script(&mut world, Some("2:e15ad0723e15d4118f1d00e02920220c"));
        let passport = passport.unwrap();
        assert!(world.learned_spell_info(55).is_some());
        assert!(world.learned_spell_info(22).is_none());
        world
            .player_command(reader.resources(), PlayerCommand::LearnAllSpells)
            .unwrap();
        let spells = [
            (55, "Harm", 6, 5),
            (60, "Minor Healing", 6, 5),
            (15, "Strength of Earth", 6, 5),
            (22, "Fireflash", 12, 15),
            (71, "Orcish Champion", 9, 10),
            (1, "Unlocking Cantrip", 9, 10),
        ];
        for (slot, (id, name, wp, cost)) in spells.into_iter().enumerate() {
            let spell = world.learned_spell_info(id).unwrap();
            assert_eq!(
                (spell.name, spell.minimum_wp, spell.fatigue),
                (name, wp, cost)
            );
            reader
                .assign_hotkey(&mut world, slot, Some(HotkeyAbility::Spell(id)), None)
                .unwrap();
        }
        assert_eq!(world.learned_spell_info(15).unwrap().upkeep, Some((1, 10)));
        assert_eq!(world.learned_spell_info(71).unwrap().upkeep, Some((2, 10)));
        for id in 0..80 {
            let info = world.learned_spell_info(id).unwrap();
            assert!(!info.description.is_empty(), "{}", info.name);
        }
        let readable = readable_hud(reader.resources());
        for (mut hud, capture_width) in [(original, 800), (readable, 1280)] {
            hud.refresh_player_hud(&world);
            hud.refresh_hotkeys(&mut reader, &world);
            hud.refresh_spellbook(&mut reader, &world);
            let window = hud.messages.as_ref().unwrap();
            for id in 446..=461 {
                let frame = &window.art[&id].decoded.frame;
                assert_eq!((frame.width, frame.height), (64, 64));
            }
            for (size, scale) in [
                ((800, 600), 100),
                ((1280, 720), 125),
                ((1365, 813), 150),
                ((1920, 1080), 200),
                ((1027, 711), 75),
            ] {
                let capture = |hud: &Hud, name: &str| {
                    if size.0 == capture_width {
                        capture_panel(name, size, render_hud(hud, size));
                    }
                };
                hud.set_scale(scale);
                hud.layout(size);
                let (icon, _) = hud.bounds(FeedbackIcon).unwrap();
                let (panel, _) = hud.bounds(FeedbackPanel).unwrap();
                assert_eq!(icon.w, icon.h);
                for (slot, title) in [(0, "Harm"), (3, "Fireflash")] {
                    reader.activate_hotkey(&mut world, slot, false).unwrap();
                    hud.hover(None);
                    assert!(hud.present_message(&world, Some(world.feedback())));
                    assert_eq!(value(&hud, MessageTitle), title);
                }
                assert!(world.cancel_ability());
                let saved = Feedback::operation("Game Saved Successfully.".into());
                assert!(hud.present_message(&world, Some(&saved)));
                assert_eq!(hud.messages.as_ref().unwrap().icon, Some(442));
                assert_eq!(value(&hud, MessageText), saved.text());
                capture(&hud, "m164-save-notice");
                assert!(!hud.present_message(&world, Some(world.feedback())));
                for b in [
                    MessageTitle,
                    MessageDetail,
                    MessageText,
                    SpellCost,
                    SpellDescription,
                    SpellRequirement,
                ] {
                    let (field, _) = hud.bounds(b).unwrap();
                    assert!(field.x >= icon.x + icon.w as i32);
                    assert_eq!(field.intersect(panel), Some(field));
                }
                for (slot, (id, name, wp, cost)) in spells.into_iter().enumerate() {
                    let p = point(&hud, Action::Hotkey(slot));
                    hud.hover(Some(p));
                    assert!(hud.present_message(&world, None));
                    assert_eq!(value(&hud, MessageTitle), name);
                    assert_eq!(value(&hud, SpellRequirement), format!("Minimum WP: {wp}"));
                    assert!(value(&hud, SpellCost).starts_with(&format!("Fatigue: {cost}")));
                    assert_eq!(
                        value(&hud, SpellDescription),
                        world.learned_spell_info(id).unwrap().description
                    );
                    assert_eq!(
                        hud.messages.as_ref().unwrap().icon,
                        Some(446 + (id / 5) as i32)
                    );
                    let title = hud.components[hud.bound(MessageTitle).unwrap()].art.clone();
                    assert!(hud.present_message(&world, None));
                    assert!(Arc::ptr_eq(
                        &title,
                        &hud.components[hud.bound(MessageTitle).unwrap()].art
                    ));
                    if id == 55 {
                        assert!(
                            hud.draws(false).any(|d| d.asset.source.virtual_path
                                == "art/interface/necro_evilicon.art")
                        );
                        capture(&hud, "m164-harm");
                    }
                }
                assert!(hud.begin_hotkey_drag(point(&hud, Action::Hotkey(5))));
                assert!(!hud.present_message(&world, None));
                assert!(hud.cancel_hotkey_drag());
                hud.toggle_spells();
                hud.choose_college(11);
                hud.refresh_spellbook(&mut reader, &world);
                hud.layout(size);
                hud.hover(Some(point(&hud, Action::CastSpell(55))));
                assert!(hud.present_message(&world, None));
                assert_eq!(value(&hud, MessageTitle), "Harm");
                assert!(hud.message_lift().is_some());
                capture(&hud, "m164-selector");
                hud.close_spells();
                hud.layout(size);
                hud.hover(None);
                assert!(hud.present_message(&world, Some(&passport)));
                assert_eq!(value(&hud, MessageText), passport.text());
                assert_eq!(hud.messages.as_ref().unwrap().icon, Some(444));
                assert_eq!(value(&hud, SpellCost), "");
                capture(&hud, "m164-passport");
                // Line breaks are chosen by the package, not by the DLG.
                // Use the length and punctuation in the 800x600 comparison.
                let inscription = Feedback::printed(
                    6,
                    concat!(
                        "The Shrine before you is crude, made of rough stone and wood. ",
                        "Carved into one of the stones is this: \"And His spirit shall be ",
                        "reborn on wings of fire in hills shrouded in fog. Archaeon 5:16\""
                    ),
                );
                assert!(hud.present_message(&world, Some(&inscription)));
                assert_eq!(hud.messages.as_ref().unwrap().icon, Some(444));
                capture(&hud, "m164-shrine");
                let long = Feedback::printed(6, passport.repeat(8));
                assert!(hud.present_message(&world, Some(&long)));
                assert_eq!(hud.messages.as_ref().unwrap().icon, None);
                assert_eq!(value(&hud, MessageWideText), long.text());
                for (kind, id, art) in [(AwardKind::Blessing, 67, 441), (AwardKind::Curse, 50, 440)]
                {
                    let text = reader.quest_catalog.award_text(kind, id).unwrap();
                    assert!(!text.notice.is_empty() && !text.description.is_empty());
                    let notice = Feedback::award(kind, text.notice, text.description);
                    assert!(hud.present_message(&world, Some(&notice)));
                    assert_eq!(value(&hud, MessageTitle), text.notice);
                    assert_eq!(value(&hud, MessageDetail), text.description);
                    assert_eq!(hud.messages.as_ref().unwrap().icon, Some(art));
                    if art == 441 {
                        capture(&hud, "m164-blessing");
                        world.set_feedback(notice);
                        let now = Instant::now();
                        hud.award_received(now);
                        hud.hover(Some(point(&hud, Action::Hotkey(0))));
                        assert!(hud.present_message(&world, None));
                        assert_eq!(value(&hud, MessageTitle), text.notice);
                        assert!(hud.settle_hover(now + Duration::from_secs(3)));
                        assert!(hud.present_message(&world, None));
                        assert_eq!(value(&hud, MessageTitle), "Harm");
                        hud.hover(None);
                    }
                }
                assert!(!hud.present_message(&world, Some(&Feedback::from("plain"))));
                assert!(hud.messages.as_ref().unwrap().icon.is_none());
                let mut npc = NpcExamination {
                    name: "Kite Scout".into(),
                    detail: String::new(),
                    dead: false,
                    level: "Level: 1".into(),
                    icon: None,
                    vitals: None,
                    combat_hint: Some(TargetInfo {
                        percent: 37,
                        ..Default::default()
                    }),
                };
                hud.npc_examination(Some(&npc));
                assert!(
                    hud.draws(false)
                        .any(|d| d.asset.source.virtual_path == "art/interface/pen_bullseye.art")
                );
                assert_eq!(value(&hud, NpcChance), "37%");
                capture(&hud, "m164-target");
                npc.combat_hint = Some(TargetInfo {
                    range: true,
                    ..Default::default()
                });
                hud.npc_examination(Some(&npc));
                assert_eq!(hud.penalty_draws().count(), 1);
                assert_eq!(value(&hud, NpcChance), "");
                assert_eq!(value(&hud, NpcPenaltyChance), "0%");
                hud.npc_examination(None);
                assert_eq!(hud.penalty_draws().count(), 0);
                assert!(
                    !hud.draws(false)
                        .any(|d| d.asset.source.virtual_path == "art/interface/pen_bullseye.art")
                );
                if size.0 == capture_width {
                    hud.open_inventory(&mut reader, &world, None).unwrap();
                    hud.layout(size);
                    assert!(hud.present_message(&world, Some(&passport)));
                    hud.close_inventory();
                    assert!(hud.messages.as_ref().unwrap().icon.is_none());
                    hud.toggle_journal(&mut world);
                    assert!(!hud.present_message(&world, Some(&passport)));
                    hud.close_journal();
                    hud.layout(size);
                    assert!(hud.present_message(&world, Some(&passport)));
                    hud.layout_with_panel(size, [800, 400]);
                    assert!(!hud.present_message(&world, Some(&passport)));
                    hud.layout(size);
                }
            }
        }
        // A self-centred area cast queues its own target immediately.
        world.select_spell(50);
        assert_eq!(world.selected_spell(), Some(50));
        assert_ne!(world.feedback().kind, Kind::TargetSpell(50));
        assert!(reader.resolve_targeted_action(&mut world, Duration::ZERO));
        assert_ne!(world.feedback().kind, Kind::TargetSpell(50));
    }
}
