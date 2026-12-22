//! Classic advancement pages use the same component layout, input and labels as the HUD.
use super::*;
mod schemes;
use arcanum_rs::content::{
    character::{
        CharacterStatistics,
        progression::{DEGREE_INT, Investment, ProgressionRules, SPELL_LEVEL, recipe_id},
    },
    schematics::SchematicReport,
    world::{InventoryReader, SchematicComponent, SchematicSource},
};
pub(super) use schemes::ThumbPart;

#[derive(Clone, Copy, Debug, Default, Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(in crate::viewer) enum Page {
    #[default]
    Skills,
    Technology,
    Magick,
    Schemes,
    Schematics,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(in crate::viewer) enum Entry {
    Attribute(usize),
    Health,
    Fatigue,
    Skill(usize),
    Spell(usize),
    Degree(usize),
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(in crate::viewer) enum Control {
    PreviousFollower,
    NextFollower,
    Scheme(usize),
    SchemeUp,
    SchemeDown,
    SchemeTrack,
    Page(Page),
    Group(usize),
    College(usize),
    Discipline(usize),
    Buy(Entry),
    Refund(Entry),
    Previous,
    Next,
    Combine,
    Found,
    Learned,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Value {
    CurrentScheme,
    Scheme(usize),
    Name,
    Attribute(usize),
    Points,
    Level,
    XpNext,
    Race,
    Gender,
    Age,
    Health,
    Fatigue,
    Magic,
    Tech,
    Alignment,
    Derived(usize),
    Resist(usize),
    Skill(usize),
    Training(usize),
    Spell(usize),
    Requirement(usize),
    Degree(usize),
    DegreeRequirement(usize),
    Discipline,
    DisciplineGlyph,
    Recipe,
    Description,
    Component(usize),
    IngredientGlyph(usize),
    Complexity(usize),
}
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Image {
    Spell(usize),
    Degree(usize),
    Illustration,
    Alignment,
    Portrait,
    Component(usize),
    Availability(usize),
    SchematicReadiness,
}

#[derive(Deserialize)]
pub(super) struct Style {
    pub(super) scheme_row: Option<Element>,
    #[serde(default)]
    pub(super) authored_label: String,
    #[serde(default)]
    follower_labels: [String; 3],
    #[serde(default)]
    pub(super) follower_help: [String; 5],
    pub spell_icon_bases: [i32; 16],
    pub degree_icons: [i32; 8],
    next_spell_color: Option<Color>,
    next_rank_color: Option<Color>,
    locked_color: Option<Color>,
    positive_color: Option<Color>,
    negative_color: Option<Color>,
    #[serde(default)]
    help_areas: Vec<[u16; 5]>,
    #[serde(default)]
    skill_rows: Vec<[u16; 4]>,
    #[serde(default)]
    spell_rows: Vec<[u16; 4]>,
    #[serde(default)]
    degree_rows: Vec<[u16; 4]>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Hint {
    Schematic(usize),
    Ingredient(usize),
    Product,
    Scheme(i32, Option<i32>),
    Follower(usize),
    General(usize),
    Skill(usize),
    College(usize),
    Spell(usize),
    Discipline(usize),
    Degree(usize, usize),
}

impl Style {
    fn rank_color(&self, field: Value, sheet: &Sheet) -> Option<Color> {
        let (row, known, next) = match field {
            Value::Spell(i) => (i, sheet.known, self.next_spell_color),
            Value::Requirement(i) => (i, sheet.known, self.next_rank_color),
            Value::Degree(i) | Value::DegreeRequirement(i) => {
                (i, sheet.degree, self.next_rank_color)
            }
            _ => return None,
        };
        match row.cmp(&(known as usize)) {
            std::cmp::Ordering::Less => None,
            std::cmp::Ordering::Equal if sheet.editable() => next,
            _ => self.locked_color,
        }
    }
}

#[derive(Default)]
pub(super) struct Sheet {
    schemes: schemes::List,
    pub(super) hint: Option<Hint>,
    pub(super) caster: (i32, Option<u32>),
    pub(super) investments: [u32; 16],
    follower: Option<String>,
    manual: Option<bool>,
    cycle: bool,
    monstrous: bool,
    character_view: Option<Arc<()>>,
    pub(super) level_up_notice: bool,
    pub open: bool,
    page: Page,
    group: usize,
    college: usize,
    discipline: usize,
    rank: u32,
    pub aptitude: i32,
    pub levels: [u32; 4],
    known: u32,
    degree: u32,
    found: bool,
    found_ids: Vec<i32>,
    learned_selection: SchematicSelection,
    found_selection: SchematicSelection,
    player_found: Option<bool>,
    recipe_inputs: Option<(i32, Vec<Option<SchematicSource>>)>,
    pub(super) ingredients: Vec<String>,
    pub(super) product: String,
    refund_spell: bool,
    refund_degree: bool,
    revision: Option<u64>,
    message: String,
}
#[derive(Clone, Copy, Default)]
struct SchematicSelection {
    discipline: usize,
    page: u32,
}
impl Sheet {
    fn editable(&self) -> bool {
        self.follower.is_none() || self.manual == Some(true)
    }

    fn mode_index(&self) -> usize {
        self.manual.map_or(2, usize::from)
    }

    fn schematic_control_sound(&self, control: Control) -> Option<UiSound> {
        match control {
            Control::Previous => self.can_page_back().then_some(UiSound::PageTurn),
            Control::Next => self.can_page_forward().then_some(UiSound::PageTurn),
            // TIG latches the selected discipline and the current Found/Learned view.
            Control::Discipline(i) => (i < 8 && i != self.discipline).then_some(UiSound::PageTurn),
            Control::Found | Control::Learned => {
                ((control == Control::Found) != self.found).then_some(UiSound::BookSwitch)
            }
            Control::Combine if self.is_intro() => None,
            _ => Some(UiSound::Button),
        }
    }

    fn page_count(&self) -> u32 {
        if self.found {
            self.found_ids.len() as u32
        } else {
            self.degree
        }
    }
    fn can_page_back(&self) -> bool {
        self.rank > 0
    }
    fn can_page_forward(&self) -> bool {
        self.rank.saturating_add(1) < self.page_count()
    }
    fn previous_page(&mut self) {
        self.rank = self.rank.saturating_sub(1);
    }
    fn next_page(&mut self) {
        let count = self.page_count();
        if count > 0 {
            self.rank = self.rank.saturating_add(1).min(count - 1);
        }
    }
    fn remember_selection(&mut self) {
        if self.follower.is_some() {
            return;
        }
        let selection = SchematicSelection {
            discipline: self.discipline,
            page: self.rank,
        };
        if self.found {
            self.found_selection = selection;
        } else {
            self.learned_selection = selection;
        }
    }
    fn restore_selection(&mut self) {
        let selection = if self.found {
            self.found_selection
        } else {
            self.learned_selection
        };
        self.discipline = selection.discipline;
        self.rank = selection.page;
    }
    fn is_intro(&self) -> bool {
        self.page == Page::Schematics
            && if self.found {
                self.found_ids.is_empty()
            } else {
                self.degree == 0
            }
    }
    pub(super) fn visible(&self, c: &Element) -> bool {
        if c.sheet_panel
            && (!self.open
                || (self.page == Page::Schematics) != (c.sheet_page == Some(Page::Schematics)))
        {
            return false;
        }
        if c.sheet_page.is_some_and(|p| p != self.page || !self.open) {
            return false;
        }
        if let Some(Action::Sheet(control)) = c.action {
            match control {
                Control::PreviousFollower | Control::NextFollower => return self.cycle,
                Control::Scheme(row) => return self.schemes.id(row).is_some(),
                Control::Page(Page::Schematics) if self.follower.is_some() => {
                    return false;
                }
                Control::Buy(_) | Control::Refund(_) if !self.editable() => return false,
                _ => {}
            }
        }
        if matches!(c.action, Some(Action::Sheet(Control::Previous))) && !self.can_page_back() {
            return false;
        }
        if matches!(c.action, Some(Action::Sheet(Control::Next))) && !self.can_page_forward() {
            return false;
        }
        match c.action {
            Some(Action::Sheet(Control::Buy(Entry::Spell(r)))) => r == self.known as usize,
            Some(Action::Sheet(Control::Buy(Entry::Degree(r)))) => r == self.degree as usize,
            Some(Action::Sheet(Control::Refund(Entry::Spell(r)))) => {
                self.refund_spell && r.checked_add(1) == Some(self.known as usize)
            }
            Some(Action::Sheet(Control::Refund(Entry::Degree(r)))) => {
                self.refund_degree && r.checked_add(1) == Some(self.degree as usize)
            }
            _ => true,
        }
    }
    pub(super) fn selected(&self, action: Option<Action>) -> bool {
        self.open
            && match action {
                Some(Action::ToggleCharacter) => self.page != Page::Schematics,
                Some(Action::ToggleSchematics) => self.page == Page::Schematics,
                Some(Action::Sheet(Control::Found)) => self.found,
                Some(Action::Sheet(Control::Learned)) => !self.found,
                Some(Action::Sheet(Control::Page(p))) => p == self.page,
                Some(Action::Sheet(Control::Group(g))) => g == self.group,
                Some(Action::Sheet(Control::College(c))) => c == self.college,
                Some(Action::Sheet(Control::Discipline(d))) => d == self.discipline,
                _ => false,
            }
    }
    fn investment(&self, entry: Entry) -> Option<Investment> {
        Some(match entry {
            Entry::Attribute(i) if i < 8 => Investment::Attribute(i),
            Entry::Health => Investment::Health,
            Entry::Fatigue => Investment::Fatigue,
            Entry::Skill(r) if r < 4 => Investment::Skill(self.group * 4 + r),
            Entry::Spell(r) if r < 5 => Investment::Spell(self.college * 5 + r),
            Entry::Degree(r) if r < 7 => Investment::Degree {
                discipline: self.discipline,
                rank: r as u32 + 1,
            },
            _ => return None,
        })
    }
    fn text(
        &self,
        field: Value,
        s: &CharacterStatistics,
        r: &ProgressionRules,
        recipe: Option<&SchematicReport>,
        components: &[SchematicComponent],
    ) -> String {
        let label = |i| {
            r.sheet_labels
                .get(i as usize)
                .map(String::as_str)
                .unwrap_or("?")
        };
        let stat = |i| {
            r.stat_names
                .get(i as usize)
                .map(String::as_str)
                .unwrap_or("?")
        };
        let named = |id, value: String| format!("{}  {value}", label(id));
        match field {
            Value::CurrentScheme => self.schemes.name(r, self.schemes.current),
            Value::Scheme(row) => self
                .schemes
                .id(row)
                .map(|id| self.schemes.name(r, id))
                .unwrap_or_default(),
            Value::Name => s.name.clone(),
            Value::Attribute(i) => s
                .attributes
                .get(i)
                .map_or_else(String::new, ToString::to_string),
            Value::Points => named(0, s.base[21].to_string()),
            Value::Level => named(1, s.level.to_string()),
            Value::XpNext => named(
                2,
                s.next_level_xp
                    .map_or_else(|| "—".into(), |x| (x - s.base[18]).to_string()),
            ),
            Value::Race | Value::Gender if self.monstrous => String::new(),
            Value::Race => named(4, stat(30 + s.race).into()),
            Value::Gender => named(5, stat(28 + s.gender).into()),
            Value::Age => named(6, s.age.to_string()),
            Value::Health => s.current_health.to_string(),
            Value::Fatigue => s.current_fatigue.to_string(),
            Value::Magic => s.aptitude.max(0).to_string(),
            Value::Tech => (-s.aptitude).max(0).to_string(),
            Value::Alignment => (s.alignment / 10).to_string(),
            Value::Derived(i) => [
                s.carry_capacity / 10,
                s.damage_bonus,
                s.ac_adjustment,
                s.speed.unwrap_or(0),
                s.heal_rate,
                s.poison_recovery,
                s.reaction_modifier,
                s.max_followers,
            ]
            .get(i)
            .map_or_else(String::new, |v| format!("{}  {v}", stat(8 + i as i32))),
            Value::Resist(i) => [0, 4, 1, 3, 2].get(i).map_or_else(String::new, |&j| {
                format!("{}  {}%", label(12 + i as i32), s.resistance[j])
            }),
            Value::Skill(row) => r
                .skills
                .get(self.group * 4 + row)
                .cloned()
                .unwrap_or_default(),
            Value::Training(row) => s
                .skills
                .get(self.group * 4 + row)
                .and_then(|v| r.training.get(v.training as usize))
                .cloned()
                .unwrap_or_default(),
            Value::Spell(row) => r
                .spells
                .get(self.college * 5 + row)
                .map_or_else(String::new, |s| s.name.clone()),
            Value::Requirement(row) if row < 5 => r.spells[self.college * 5 + row]
                .willpower
                .as_ref()
                .map_or_else(Clone::clone, |wp| {
                    format!("Level {}   WP {wp}   IN 5", SPELL_LEVEL[row])
                }),
            Value::Degree(row) => recipe_id(self.discipline, row as u32 + 1)
                .and_then(|id| r.recipes.get(&id.0))
                .map_or_else(String::new, |rec| {
                    rec.as_ref().map_or_else(Clone::clone, |g| g.title.clone())
                }),
            Value::DegreeRequirement(row) if row < 7 => {
                format!("IN {}   ·   1 CP", DEGREE_INT[row + 1])
            }
            Value::Discipline => format!(
                "{} {}  {}%",
                r.disciplines[self.discipline],
                r.degree_titles[s.degrees[self.discipline] as usize],
                s.expertise[self.discipline]
            ),
            Value::DisciplineGlyph => char::from_digit(self.discipline as u32, 10)
                .map_or_else(String::new, |glyph| glyph.to_string()),
            Value::Recipe => recipe.and_then(|rec| rec.title.as_ref()).map_or_else(
                || {
                    if self.is_intro() {
                        r.schematic_pages
                            .get(self.discipline)
                            .map_or_else(String::new, |page| page.title.clone())
                    } else if self.found {
                        "No found schematic".into()
                    } else {
                        "No learned schematic".into()
                    }
                },
                |v| v.text.clone(),
            ),
            Value::Description => recipe.and_then(|rec| rec.description.as_ref()).map_or_else(
                || {
                    if self.is_intro() {
                        r.schematic_pages
                            .get(self.discipline)
                            .map_or_else(String::new, |page| page.description.clone())
                    } else {
                        String::new()
                    }
                },
                |v| v.text.clone(),
            ),
            Value::Component(i) => components
                .get(i)
                .map_or_else(String::new, |c| c.name.clone()),
            Value::IngredientGlyph(i) => components
                .get(i)
                .filter(|c| c.required > 0 && (0..8).contains(&c.discipline))
                .map_or_else(String::new, |c| (c.discipline + 1).to_string()),
            Value::Complexity(i) => components
                .get(i)
                .filter(|c| c.required > 0)
                .map_or_else(String::new, |c| c.required.to_string()),
            _ => String::new(),
        }
    }
}

impl Hud {
    // Passive CE hint regions are deliberately independent of button hit
    // testing. Unlearned icons and disabled rows still describe their entry.
    fn sheet_hint_at(&self, point: (u32, u32)) -> Option<Hint> {
        use Hint::*;
        if !self.sheet.open || self.messages.is_none() {
            return None;
        }
        let style = self.sheet_style.as_ref()?;
        let sheet = &self.sheet;
        let skill = |n: usize| Skill(sheet.group * 4 + n);
        let spell = |n: usize| Spell(sheet.college * 5 + n);
        let degree = |n: usize| Degree(sheet.discipline, n + 1);
        let mut panel = None;
        for (c, p) in self.components.iter().zip(&self.placed).rev() {
            let Some(p) = p.as_ref().filter(|p| p.rect.contains(point)) else {
                continue;
            };
            let c = &c.config;
            if c.sheet_panel {
                if self.schematics_open() {
                    return None;
                }
                panel = Some(p);
                break;
            }
            if let Some(Action::Sheet(action)) = c.action {
                return match action {
                    Control::Combine => Some(Schematic(3)),
                    Control::Learned => Some(Schematic(4)),
                    Control::Found if sheet.follower.is_none() => Some(Schematic(5)),
                    Control::Page(Page::Schemes) => Some(General(140)),
                    Control::Scheme(row) => {
                        Some(Scheme(sheet.schemes.id(row)?, sheet.schemes.authored))
                    }
                    Control::PreviousFollower => Some(Follower(3)),
                    Control::NextFollower => Some(Follower(4)),
                    Control::Page(Page::Skills) => Some(General(132)),
                    Control::Page(Page::Technology) => Some(General(133)),
                    Control::Page(Page::Magick) => Some(General(134)),
                    Control::Page(Page::Schematics) => None,
                    Control::Group(n) if n < 4 => Some(General(135 + n)),
                    Control::College(n) if n < 16 => Some(College(n)),
                    Control::Discipline(n) if n < 8 => Some(Discipline(n)),
                    Control::Buy(entry) | Control::Refund(entry) => match entry {
                        Entry::Attribute(n) => {
                            Some(General(*[109, 111, 110, 112, 113, 115, 114, 116].get(n)?))
                        }
                        Entry::Health => Some(General(106)),
                        Entry::Fatigue => Some(General(107)),
                        Entry::Skill(n) if n < 4 => Some(skill(n)),
                        Entry::Spell(n) if n < 5 => Some(spell(n)),
                        Entry::Degree(n) if n < 7 => Some(degree(n)),
                        _ => None,
                    },
                    _ => None,
                };
            }
            match (c.sheet_value, c.sheet_image) {
                (_, Some(Image::Component(i))) if i < sheet.ingredients.len() => {
                    return Some(Ingredient(i));
                }
                (_, Some(Image::Illustration)) if !sheet.product.is_empty() => {
                    return Some(Product);
                }
                (Some(Value::CurrentScheme), _) => {
                    return Some(Scheme(sheet.schemes.current, sheet.schemes.authored));
                }
                (Some(Value::Age), _) if sheet.follower.is_some() => {
                    return Some(Follower(sheet.mode_index()));
                }
                (Some(Value::Level), _) => return Some(General(104)),
                (Some(Value::Points), _) => return Some(General(103)),
                (Some(Value::XpNext), _) => return Some(General(105)),
                (Some(Value::Name | Value::Race | Value::Gender | Value::Age), _) => {
                    return Some(General(101));
                }
                (Some(Value::Derived(n)), _) if n < 8 => return Some(General(118 + n)),
                (Some(Value::Resist(n)), _) if n < 5 => return Some(General(127 + n)),
                (Some(Value::Discipline | Value::DisciplineGlyph), _) => return Some(General(139)),
                (Some(Value::Magic | Value::Tech), _) => return Some(General(108)),
                (Some(Value::Skill(n) | Value::Training(n)), _) if n < 4 => return Some(skill(n)),
                (Some(Value::Spell(n) | Value::Requirement(n)), _) | (_, Some(Image::Spell(n)))
                    if n < 5 =>
                {
                    return Some(spell(n));
                }
                (Some(Value::Degree(n) | Value::DegreeRequirement(n)), _)
                | (_, Some(Image::Degree(n)))
                    if n < 7 =>
                {
                    return Some(degree(n));
                }
                _ => {}
            }
        }
        let p = panel?;
        let contains = |[x, y, w, h]: [u16; 4]| {
            Rect {
                x: p.full.x + (u32::from(x) * p.scale / 100) as i32,
                y: p.full.y + (u32::from(y) * p.scale / 100) as i32,
                w: u32::from(w) * p.scale / 100,
                h: u32::from(h) * p.scale / 100,
            }
            .contains(point)
        };
        let row = |areas: &[[u16; 4]]| areas.iter().copied().position(contains);
        match sheet.page {
            Page::Skills => row(&style.skill_rows).filter(|i| *i < 4).map(skill),
            Page::Magick => row(&style.spell_rows).filter(|i| *i < 5).map(spell),
            Page::Technology => row(&style.degree_rows).filter(|i| *i < 7).map(degree),
            Page::Schemes | Page::Schematics => None,
        }
        .or_else(|| {
            style.help_areas.iter().find_map(|&[id, x, y, w, h]| {
                contains([x, y, w, h]).then_some(General(id as usize))
            })
        })
    }

    pub(super) fn track_sheet_hint(&mut self, point: Option<(u32, u32)>, moved: bool) -> bool {
        let hint = point.and_then(|p| self.sheet_hint_at(p));
        if self.sheet.hint == hint {
            return false;
        }
        if moved && hint.is_some() {
            self.sheet.message.clear();
        }
        self.sheet.hint = hint;
        true
    }

    pub(in crate::viewer) fn has_sheet(&self) -> bool {
        self.sheet_style.is_some()
            && self
                .components
                .iter()
                .any(|c| c.config.sheet_panel && !c.config.hidden)
    }
    pub(in crate::viewer) fn sheet_open(&self) -> bool {
        self.sheet.open
    }
    pub(in crate::viewer) fn schematics_open(&self) -> bool {
        self.sheet.open && self.sheet.page == Page::Schematics
    }
    pub(in crate::viewer) fn follower_crafter(&self) -> Option<&str> {
        self.sheet
            .follower
            .as_deref()
            .filter(|_| self.schematics_open())
    }
    pub(in crate::viewer) fn sheet_message(&self) -> &str {
        &self.sheet.message
    }
    pub(in crate::viewer) fn close_sheet_action(&self) -> Action {
        if self.sheet.page == Page::Schematics {
            Action::ToggleSchematics
        } else {
            Action::ToggleCharacter
        }
    }
    pub(in crate::viewer) fn open_follower_sheet(
        &mut self,
        world: &mut InteractiveWorld,
        key: String,
    ) {
        if !self.has_sheet() || world.conversation().is_some() {
            return;
        }
        self.close_sheet();
        self.reset_panel_input();
        self.close_party_menu();
        self.close_inventory();
        self.close_journal();
        self.sheet.open = true;
        self.sheet.page = Page::Skills;
        world.begin_follower_advancement(&key);
        self.sheet.manual = world.follower_manual(&key);
        self.sheet.follower = Some(key);
        self.sheet.character_view = Some(world.open_character_sheet(false));
        self.sheet.revision = None;
        self.sheet.message.clear();
        self.clear_layout();
    }
    pub(in crate::viewer) fn open_follower_schematics(
        &mut self,
        world: &InteractiveWorld,
        key: String,
    ) {
        if !self.has_sheet() || world.conversation().is_some() || !world.can_manufacture(&key) {
            return;
        }
        self.close_sheet();
        self.reset_panel_input();
        self.close_party_menu();
        self.close_inventory();
        self.close_journal();
        let sheet = &mut self.sheet;
        sheet.player_found = Some(sheet.found);
        sheet.found = false;
        sheet.found_ids.clear();
        sheet.follower = Some(key);
        sheet.open = true;
        sheet.page = Page::Schematics;
        sheet.discipline = 0;
        sheet.rank = 0;
        sheet.revision = None;
        sheet.message.clear();
        self.clear_layout();
    }
    pub(in crate::viewer) fn close_sheet(&mut self) {
        if self.sheet.open {
            if let Some(found) = self.sheet.player_found.take() {
                self.sheet.found = found;
                self.sheet.restore_selection();
                self.set_label(Binding::NpcContext, "");
            }
            self.sheet.hint = None;
            self.sheet.recipe_inputs = None;
            self.clear_message();
            self.sheet.character_view = None;
            self.sheet.follower = None;
            self.sheet.manual = None;
            self.sheet.cycle = false;
            self.sheet.monstrous = false;
            self.sheet.schemes = Default::default();
            self.sheet.open = false;
            self.sheet.revision = None;
            self.sheet.message.clear();
            self.focus = None;
            self.cancel_press();
            self.clear_layout();
        }
    }
    pub(in crate::viewer) fn sheet_action(
        &mut self,
        action: Action,
        world: &mut InteractiveWorld,
        reader: &mut InventoryReader,
    ) -> Option<UiSound> {
        if !self.has_sheet() || world.conversation().is_some() {
            return None;
        }
        let was_schematic = self.schematics_open();
        if self.sheet.open && action == self.close_sheet_action() {
            self.close_sheet();
            return Some(if was_schematic {
                UiSound::BookClose
            } else {
                UiSound::Button
            });
        }
        if self.sheet.follower.is_some() && was_schematic {
            if !matches!(
                action,
                Action::Sheet(
                    Control::Discipline(_) | Control::Next | Control::Previous | Control::Combine
                )
            ) {
                return None;
            }
        } else if self.sheet.follower.is_some()
            && matches!(
                action,
                Action::ToggleSchematics
                    | Action::Sheet(
                        Control::Page(Page::Schematics)
                            | Control::Combine
                            | Control::Found
                            | Control::Learned
                            | Control::Next
                            | Control::Previous
                    )
            )
        {
            return None;
        }
        let mut sound = if let Action::Sheet(control) = action
            && was_schematic
        {
            if control == Control::Combine {
                // An introductory page has no transaction to revalidate.
                // Leave its layout intact when the inactive button is pressed.
                if self.sheet.is_intro() {
                    return None;
                }
                // A transfer, movement or party order can precede the next
                // redraw. Never substitute a different owner or item on click.
                let displayed = self.sheet.recipe_inputs.take();
                self.sheet.revision = None;
                self.refresh_sheet(reader, world);
                if self.schematics_open() && displayed != self.sheet.recipe_inputs {
                    self.sheet.message.clear();
                    self.clear_layout();
                    return Some(UiSound::Button);
                }
            } else {
                self.refresh_sheet(reader, world);
            }
            if !self.schematics_open() {
                return None;
            }
            self.sheet.schematic_control_sound(control)?
        } else {
            UiSound::Button
        };
        self.sheet.message.clear();
        match action {
            Action::ToggleCharacter | Action::ToggleSchematics => {
                self.close_inventory();
                self.close_journal();
                self.cancel_press();
                self.focus = None;
                self.sheet.open = true;
                self.sheet.page = if action == Action::ToggleSchematics {
                    Page::Schematics
                } else {
                    Page::Skills
                };
                world.begin_advancement();
            }
            Action::Sheet(control) if self.sheet.open => match control {
                Control::PreviousFollower | Control::NextFollower => {
                    let key = self.sheet.follower.as_ref()?;
                    let party = reader.party_portraits(world);
                    let Some(index) = party.iter().position(|member| member.id == *key) else {
                        self.close_sheet();
                        return None;
                    };
                    let step = if control == Control::NextFollower {
                        1
                    } else {
                        party.len() - 1
                    };
                    let next = &party[(index + step) % party.len()].id;
                    if next == key {
                        return None;
                    }
                    self.open_follower_sheet(world, next.clone());
                }
                Control::Scheme(row) if self.sheet.page == Page::Schemes => {
                    let id = self.sheet.schemes.id(row)?;
                    if let Err(e) =
                        world.select_advancement_scheme(self.sheet.follower.as_deref(), id)
                    {
                        self.sheet.message = e;
                    }
                }
                Control::SchemeUp | Control::SchemeDown if self.sheet.page == Page::Schemes => {
                    self.move_schemes(if control == Control::SchemeUp { -1 } else { 1 });
                }
                Control::Page(page) => {
                    self.sheet.page = page;
                    self.sheet.hint = None;
                }
                Control::Group(i) if i < 4 => self.sheet.group = i,
                Control::College(i) if i < 16 => self.sheet.college = i,
                Control::Discipline(i) if i < 8 => {
                    self.sheet.discipline = i;
                    self.sheet.rank = 0;
                    self.sheet.remember_selection();
                }
                Control::Buy(entry) | Control::Refund(entry) => {
                    if self.sheet.editable()
                        && let Some(purchase) = self.sheet.investment(entry)
                    {
                        let undo = matches!(control, Control::Refund(_));
                        let result = if let Some(key) = &self.sheet.follower {
                            world.invest_follower(key, purchase, undo)
                        } else {
                            world.invest(purchase, undo)
                        };
                        if let Err(e) = result {
                            self.sheet.message = e;
                        }
                    }
                }
                Control::Previous => {
                    self.sheet.previous_page();
                    self.sheet.remember_selection();
                }
                Control::Found | Control::Learned => {
                    let found = control == Control::Found;
                    if self.sheet.found != found {
                        self.sheet.remember_selection();
                        self.sheet.found = found;
                        self.sheet.restore_selection();
                    }
                }
                Control::Next => {
                    self.sheet.next_page();
                    self.sheet.remember_selection();
                }
                Control::Combine if was_schematic => {
                    let result = if self.sheet.found {
                        self.sheet
                            .found_ids
                            .get(self.sheet.rank as usize)
                            .ok_or_else(|| "No found schematic".to_owned())
                            .and_then(|&id| reader.craft_found(world, id))
                    } else {
                        reader.craft(
                            world,
                            self.sheet.follower.as_deref(),
                            self.sheet.discipline,
                            self.sheet.rank + 1,
                        )
                    };
                    self.sheet.message = match result {
                        Ok(message) => {
                            sound = UiSound::Combine(self.sheet.discipline);
                            message
                        }
                        Err(error) => error,
                    };
                }
                _ => {}
            },
            _ => return None,
        }
        if self.schematics_open() {
            self.sheet.character_view = None;
        } else if self.sheet.character_view.is_none() {
            self.sheet.character_view =
                Some(world.open_character_sheet(self.sheet.follower.is_none()));
            self.sheet.level_up_notice = world.level_up_notice();
        }
        self.sheet.revision = None;
        self.clear_layout();
        if self.schematics_open() || self.sheet.page == Page::Schemes {
            // Another press may arrive before redraw. Publish the new page bounds now.
            self.refresh_sheet(reader, world);
        }
        Some(match (was_schematic, self.schematics_open()) {
            (false, true) => UiSound::BookOpen,
            (true, false) => UiSound::BookClose,
            _ => sound,
        })
    }
    pub(in crate::viewer) fn refresh_sheet(
        &mut self,
        reader: &mut InventoryReader,
        world: &InteractiveWorld,
    ) {
        if !self.sheet.open {
            return;
        }
        if self.schematics_open() && self.sheet.revision == Some(world.inventory_revision()) {
            return;
        }
        if self.schematics_open()
            && let Some(key) = &self.sheet.follower
        {
            if !world.can_manufacture(key) {
                self.close_sheet();
                return;
            }
        } else if self.sheet.follower.is_some() {
            self.refresh_party(reader, world);
            let Some(member) = self
                .party
                .iter()
                .find(|p| Some(&p.id) == self.sheet.follower.as_ref())
            else {
                self.close_sheet();
                return;
            };
            self.sheet.cycle = self.party.len() > 1;
            self.sheet.monstrous = member.monstrous;
        }
        if self.sheet.revision == Some(world.inventory_revision()) {
            return;
        }
        let s = if let Some(key) = &self.sheet.follower {
            self.sheet.manual = world.follower_manual(key);
            let Some(stats) = reader.follower_statistics(world, key) else {
                self.close_sheet();
                return;
            };
            stats
        } else {
            world.character_statistics()
        };
        let r = world.progression_rules();
        if self.sheet.page == Page::Schemes {
            self.sheet
                .schemes
                .refresh(world, self.sheet.follower.as_deref());
        }
        self.clear_message();
        self.sheet.caster = (s.race, s.mastery);
        self.sheet.investments = s.skills.map(|skill| skill.points);
        self.sheet.known = s.colleges[self.sheet.college];
        self.sheet.degree = s.degrees[self.sheet.discipline];
        let refundable = |purchase| match &self.sheet.follower {
            Some(key) => world.follower_refundable(key, purchase),
            None => world.refundable(purchase),
        };
        self.sheet.refund_spell = self.sheet.known > 0
            && refundable(Investment::Spell(
                self.sheet.college * 5 + self.sheet.known.saturating_sub(1) as usize,
            ));
        self.sheet.refund_degree = refundable(Investment::Degree {
            discipline: self.sheet.discipline,
            rank: self.sheet.degree,
        });
        self.sheet.aptitude = s.aptitude;
        self.sheet.levels =
            std::array::from_fn(|i| s.skills[self.sheet.group * 4 + i].level as u32);
        if !self.sheet.found {
            self.sheet.rank = if self.sheet.degree == 0 {
                0
            } else {
                self.sheet.rank.min(self.sheet.degree - 1)
            };
            self.sheet.remember_selection();
        }
        let recipe = if self.sheet.page == Page::Schematics && self.sheet.found {
            self.sheet.found_ids = reader
                .found_recipes(world, self.sheet.discipline)
                .unwrap_or_else(|e| {
                    self.sheet.message = e;
                    Vec::new()
                });
            self.sheet.rank = if self.sheet.found_ids.is_empty() {
                0
            } else {
                self.sheet.rank.min(self.sheet.found_ids.len() as u32 - 1)
            };
            self.sheet.remember_selection();
            self.sheet
                .found_ids
                .get(self.sheet.rank as usize)
                .and_then(|&id| {
                    reader
                        .found_recipe(world, id)
                        .map_err(|e| self.sheet.message = e)
                        .ok()
                })
        } else if self.sheet.page == Page::Schematics
            && self.sheet.degree > 0
            && self.sheet.rank < self.sheet.degree
        {
            match reader.learned_recipe(
                world,
                self.sheet.follower.as_deref(),
                self.sheet.discipline,
                self.sheet.rank + 1,
            ) {
                Ok(report) => Some(report),
                Err(e) => {
                    self.sheet.message = e;
                    None
                }
            }
        } else {
            None
        };
        let title_components = if self.sheet.is_intro() {
            reader
                .schematic_page_components(
                    world,
                    self.sheet.follower.as_deref(),
                    self.sheet.discipline,
                )
                .unwrap_or_else(|e| {
                    self.sheet.message = e;
                    Vec::new()
                })
        } else {
            Vec::new()
        };
        let components = recipe
            .as_ref()
            .and_then(|report| {
                reader
                    .schematic_components(world, self.sheet.follower.as_deref(), report)
                    .map_err(|e| self.sheet.message = e)
                    .ok()
            })
            .unwrap_or(title_components);
        self.sheet.recipe_inputs = recipe.as_ref().map(|report| {
            (
                report.legacy.id.0,
                components.iter().map(|c| c.source.clone()).collect(),
            )
        });
        self.sheet.product = recipe
            .as_ref()
            .and_then(|rec| rec.definition.as_ref())
            .map_or_else(String::new, |d| format!("{} × {}", d.quantity, d.title));
        self.sheet.ingredients = components
            .iter()
            .map(|component| {
                let mut text = component.name.clone();
                if let Some(source) = &component.source {
                    text.push_str(&format!(" ({})", source.name));
                }
                if let Some(discipline) = r.disciplines.get(component.discipline as usize)
                    && component.required > 0
                {
                    text.push_str(&format!(
                        " · {discipline} {}/{}",
                        s.expertise[component.discipline as usize], component.required
                    ));
                }
                if !component.expertise || !component.present {
                    text.push('\n');
                    text.push_str(&r.schematic_messages[usize::from(!component.expertise)]);
                }
                text
            })
            .collect();
        for i in 0..self.components.len() {
            let c = &self.components[i].config;
            if c.sheet_page.is_some_and(|p| p != self.sheet.page) {
                continue;
            }
            if let Some(field) = c.sheet_value {
                let text = if matches!(field, Value::Age) && self.sheet.follower.is_some() {
                    self.sheet_style.as_ref().unwrap().follower_labels[self.sheet.mode_index()]
                        .clone()
                } else {
                    self.sheet
                        .text(field, &s, r, recipe.as_deref(), &components)
                };
                let color = self.sheet_style.as_ref().and_then(|style| match field {
                    Value::Attribute(index) => match s.attribute_changes.get(index)? {
                        1 => style.positive_color,
                        -1 => style.negative_color,
                        _ => None,
                    },
                    _ => style.rank_color(field, &self.sheet),
                });
                self.write_label_colored(i, &text, color);
            } else if let Some(image) = c.sheet_image {
                if matches!(image, Image::Portrait) {
                    self.components[i].art = reader.portrait(s.portrait).unwrap_or_else(|e| {
                        self.sheet.message = e;
                        generated_frame("empty", sprite([1, 1], [0; 4]))
                    });
                    continue;
                }
                if let Image::Component(row) = image {
                    self.components[i].art = components
                        .get(row)
                        .and_then(|c| {
                            let icon = c.icon.as_ref()?;
                            if c.expertise {
                                return Some(icon.clone());
                            }
                            // CE applies the two TIG palette operations in this order.
                            // Keep the shared item ART untouched for the inventory.
                            let mut frame = icon.decoded.frame.clone();
                            for [r, g, b, _] in &mut frame.pixels {
                                let gray = arcanum_rs::shadow::grayscale([*r, *g, *b]);
                                *r = gray;
                                *g = (u16::from(gray) * 204 / 255) as u8;
                                *b = (u16::from(gray) * 102 / 255) as u8;
                            }
                            Some(generated_frame("schematic-insufficient", frame))
                        })
                        .unwrap_or_else(|| generated_frame("empty", sprite([1, 1], [0; 4])));
                    continue;
                }
                let style = self.sheet_style.as_ref().unwrap();
                let interface = |id: &i32| r.interface.get(id).map(|p| (p.as_str(), 0));
                let art = match image {
                    Image::Spell(row) if row < (self.sheet.known as usize) => {
                        interface(&(style.spell_icon_bases[self.sheet.college] + row as i32 + 1))
                    }
                    Image::Degree(row) if row < (self.sheet.degree as usize) => {
                        interface(&style.degree_icons[self.sheet.discipline])
                    }
                    Image::Availability(row) => components
                        .get(row)
                        .filter(|c| c.expertise)
                        .and_then(|c| interface(&(if c.present { 831 } else { 830 }))),
                    Image::SchematicReadiness => {
                        let readiness = if components.iter().take(2).any(|c| !c.expertise) {
                            358
                        } else if components.len() >= 2
                            && components.iter().take(2).all(|c| c.present)
                        {
                            360
                        } else {
                            359
                        };
                        interface(&readiness)
                    }
                    Image::Alignment => r
                        .interface
                        .get(&254)
                        .map(|p| (p.as_str(), (10 + s.alignment / 100) as usize)),
                    Image::Illustration => recipe
                        .as_ref()
                        .and_then(|rec| rec.illustration.as_ref())
                        .map(|a| (a.asset_source.virtual_path.as_str(), 0))
                        .or_else(|| {
                            self.sheet
                                .is_intro()
                                .then(|| {
                                    r.schematic_pages
                                        .get(self.sheet.discipline)
                                        .map(|page| (page.illustration.as_str(), 0))
                                })
                                .flatten()
                        }),
                    _ => None,
                };
                let frame = art.and_then(|(p, f)| {
                    reader
                        .sheet_art(p, f)
                        .map_err(|e| self.sheet.message = e)
                        .ok()
                });
                self.components[i].art =
                    frame.unwrap_or_else(|| generated_frame("empty", sprite([1, 1], [0; 4])));
            }
        }
        self.sheet.revision = Some(world.inventory_revision());
        self.clear_layout();
    }
    pub(super) fn sheet_diagnostic(&self) -> serde_json::Value {
        let controls: BTreeMap<_, _> = self
            .components
            .iter()
            .zip(&self.placed)
            .filter(|(c, _)| {
                matches!(
                    c.config.action,
                    Some(Action::ToggleCharacter | Action::ToggleSchematics | Action::Sheet(_))
                )
            })
            .filter_map(|(c, p)| {
                let r = p.as_ref()?.rect;
                Some((&c.config.id, [r.x, r.y, r.w as i32, r.h as i32]))
            })
            .collect();
        serde_json::json!({"open":self.sheet.open,"page":self.sheet.page,"group":self.sheet.group,"college":self.sheet.college,"discipline":self.sheet.discipline,"schematic_rank":self.sheet.rank,"schematic_intro":self.sheet.is_intro(),"feedback":self.sheet.message,"controls":controls,
            "crafter": self.follower_crafter(), "found": self.sheet.found,
            "schemes": (self.sheet.page == Page::Schemes).then(|| self.sheet.schemes.diagnostic())})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed Classic panels and Herbology recipes"]
    fn installed_book_audio_schematic_actions() {
        use super::super::inventory::tests::installed_inventory_hud;
        use arcanum_rs::{developer::PlayerCommand, prototype::SerializedPrototypeId};

        let (mut world, mut reader, mut hud) = installed_inventory_hud();
        for command in [
            PlayerCommand::LearnTech("2020".into()),
            PlayerCommand::AddItem(SerializedPrototypeId(10081), 1),
            PlayerCommand::AddItem(SerializedPrototypeId(10082), 1),
        ] {
            world.player_command(reader.resources(), command).unwrap();
        }
        let mut act = |hud: &mut Hud, action| {
            let sound = hud.sheet_action(action, &mut world, &mut reader);
            hud.layout((800, 600));
            sound
        };
        use Action::{Sheet, ToggleCharacter, ToggleSchematics};
        use UiSound::{BookClose, BookOpen, BookSwitch, Button, PageTurn};
        assert_eq!(act(&mut hud, ToggleSchematics), Some(BookOpen));
        assert_eq!(act(&mut hud, Sheet(Control::Previous)), None);
        assert_eq!(
            act(&mut hud, Sheet(Control::Combine)),
            Some(UiSound::Combine(0))
        );
        assert_eq!(hud.sheet_message(), "Created 5 × Healing Salve");

        let next = hud
            .components
            .iter()
            .position(|c| c.config.id == "schematic-next")
            .unwrap();
        let rect = hud.placed[next].as_ref().unwrap().rect;
        let point = (rect.x as u32 + rect.w / 2, rect.y as u32 + rect.h / 2);
        let action = hud.press_book_button(point).unwrap();
        assert_eq!(action, Sheet(Control::Next));
        assert_eq!(act(&mut hud, action), Some(PageTurn));
        assert!(hud.is_pressed());
        assert_eq!(hud.release_book_button(point), None);
        assert_eq!(hud.sheet.rank, 1);
        assert_eq!(act(&mut hud, Sheet(Control::Next)), Some(PageTurn));
        assert_eq!(act(&mut hud, Sheet(Control::Next)), None);
        assert!(hud.placed[next].is_none());
        assert_eq!(act(&mut hud, Sheet(Control::Discipline(0))), None);
        assert_eq!(hud.sheet.rank, 2);
        assert_eq!(act(&mut hud, Sheet(Control::Combine)), Some(Button));
        assert_eq!(
            hud.sheet_message(),
            "Required components are missing from the backpack"
        );
        assert_eq!(act(&mut hud, Sheet(Control::Discipline(0))), None);
        assert_eq!(
            hud.sheet_message(),
            "Required components are missing from the backpack"
        );

        assert_eq!(act(&mut hud, Sheet(Control::Found)), Some(BookSwitch));
        assert_eq!(act(&mut hud, Sheet(Control::Found)), None);
        assert_eq!(act(&mut hud, Sheet(Control::Next)), None);
        assert_eq!(act(&mut hud, Sheet(Control::Combine)), None);
        assert_eq!(act(&mut hud, Sheet(Control::Discipline(2))), Some(PageTurn));
        assert_eq!(act(&mut hud, ToggleSchematics), Some(BookClose));
        assert_eq!(act(&mut hud, ToggleSchematics), Some(BookOpen));
        assert_eq!(hud.sheet.discipline, 2);
        assert_eq!(act(&mut hud, Sheet(Control::Learned)), Some(BookSwitch));
        assert_eq!((hud.sheet.discipline, hud.sheet.rank), (0, 2));
        assert_eq!(act(&mut hud, Sheet(Control::Previous)), Some(PageTurn));
        assert_eq!(act(&mut hud, ToggleCharacter), Some(BookClose));
        assert_eq!(
            act(&mut hud, Sheet(Control::Page(Page::Technology))),
            Some(Button)
        );
        assert_eq!(act(&mut hud, Sheet(Control::Discipline(1))), Some(Button));
        assert_eq!(act(&mut hud, ToggleSchematics), Some(BookOpen));
        assert_eq!(act(&mut hud, Sheet(Control::Discipline(0))), Some(PageTurn));
        assert!(hud.placed[next].is_some());
        assert_eq!(act(&mut hud, Sheet(Control::Discipline(1))), Some(PageTurn));
        assert!(hud.placed[next].is_none());
        assert_eq!(act(&mut hud, Sheet(Control::Next)), None);
    }

    #[test]
    #[ignore = "requires installed Classic panels and Vulkan"]
    fn installed_level_feedback_character_button_and_point_purchase() {
        use super::super::{
            inventory::tests::installed_inventory_hud,
            tests::{capture_panel, readable_hud, render_hud},
        };
        use arcanum_rs::developer::PlayerCommand;
        let (mut world, mut reader, original) = installed_inventory_hud();
        let readable = readable_hud(reader.resources());
        for (mut hud, size) in [(original, (800, 600)), (readable, (1920, 1080))] {
            let stats = world.character_statistics();
            world
                .player_command(
                    reader.resources(),
                    PlayerCommand::AddXp(stats.next_level_xp.unwrap() - stats.base[18]),
                )
                .unwrap();
            hud.refresh_player_hud(&world);
            hud.layout(size);
            let red = |hud: &Hud| {
                hud.draws(false)
                    .find(|d| d.asset.source.virtual_path == "art/interface/char_on.art")
                    .map(|d| d.rect)
            };
            let [x, y, w, h] =
                red(&hud).expect("pending level shows the original notification ART");
            let point = ((x + w / 2.) as u32, (y + h / 2.) as u32);
            assert_eq!(hud.hit(point), Hit::Button(Action::ToggleCharacter));
            let (pixels, stride) = render_hud(&hud, size);
            assert!((y as usize..(y + h) as usize).any(|row| {
                let offset = row * stride as usize;
                pixels[offset + 4 * x as usize..offset + 4 * (x + w) as usize]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[0] > 180 && p[1] < 60 && p[2] < 60)
            }));
            capture_panel("level-up", size, (pixels, stride));
            let points = world.character_statistics().base[21];
            hud.sheet_action(Action::ToggleSchematics, &mut world, &mut reader);
            assert!(world.level_up_notice());
            hud.sheet_action(Action::ToggleCharacter, &mut world, &mut reader);
            assert!(!world.level_up_notice());
            assert_eq!(world.character_statistics().base[21], points);
            hud.layout(size);
            assert!(red(&hud).is_none());
            // The vanilla editor shows the released character button with the pointer away.
            let button = hud
                .components
                .iter()
                .find(|c| c.config.id == "character")
                .unwrap();
            assert!(
                hud.draws(false)
                    .any(|draw| Arc::ptr_eq(draw.asset, &button.art))
            );
            for _ in 0..points {
                hud.sheet_action(
                    Action::Sheet(Control::Buy(Entry::Health)),
                    &mut world,
                    &mut reader,
                );
            }
            assert_eq!(world.character_statistics().base[21], 0);
            hud.sheet_action(Action::ToggleCharacter, &mut world, &mut reader);
            hud.refresh_player_hud(&world);
            hud.layout(size);
            assert!(red(&hud).is_none());
        }
    }

    #[test]
    #[ignore = "requires installed learned and found schematic items"]
    fn installed_crafting_feedback_uses_the_successful_recipe_discipline() {
        use arcanum_rs::{developer::PlayerCommand, prototype::SerializedPrototypeId};
        let (mut world, mut reader, mut hud) =
            super::super::inventory::tests::installed_inventory_hud();
        let grant = |w: &mut InteractiveWorld, r: &mut InventoryReader, proto| {
            w.player_command(
                r.resources(),
                PlayerCommand::AddItem(SerializedPrototypeId(proto), 1),
            )
            .unwrap()["items"][0]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let invig = grant(&mut world, &mut reader, 14093);
        reader.use_backpack_item(&mut world, &invig, true).unwrap();
        for proto in [10080, 10099, 10087, 10088] {
            grant(&mut world, &mut reader, proto);
        }
        world
            .player_command(reader.resources(), PlayerCommand::LearnTech("2200".into()))
            .unwrap();
        hud.sheet_action(Action::ToggleSchematics, &mut world, &mut reader);
        hud.sheet_action(
            Action::Sheet(Control::Discipline(1)),
            &mut world,
            &mut reader,
        );
        let combine = Action::Sheet(Control::Combine);
        assert_eq!(
            hud.sheet_action(combine, &mut world, &mut reader),
            Some(UiSound::Combine(1))
        );
        assert_eq!(hud.sheet_message(), "Created 3 × Strong Poison");
        hud.sheet_action(Action::Sheet(Control::Found), &mut world, &mut reader);
        assert_eq!(
            hud.sheet_action(combine, &mut world, &mut reader),
            Some(UiSound::Button)
        );
        assert_eq!(
            hud.sheet_message(),
            "Insufficient expertise for this component"
        );
        for command in [
            PlayerCommand::SetStat("IN".into(), 19),
            PlayerCommand::LearnTech("2060".into()),
        ] {
            world.player_command(reader.resources(), command).unwrap();
        }
        assert_eq!(
            hud.sheet_action(combine, &mut world, &mut reader),
            Some(UiSound::Combine(0))
        );
        assert_eq!(hud.sheet_message(), "Created 3 × Invigorator");
        assert_eq!(
            hud.sheet_action(combine, &mut world, &mut reader),
            Some(UiSound::Button)
        );
        assert_eq!(
            hud.sheet_message(),
            "Required components are missing from the backpack"
        );
    }

    #[test]
    fn schematic_title_page_and_learned_page_navigation_match_classic_indices() {
        let mut sheet = Sheet {
            page: Page::Schematics,
            ..Default::default()
        };
        assert!(sheet.is_intro());
        assert!(!sheet.can_page_back());
        assert!(!sheet.can_page_forward());
        sheet.next_page();
        assert_eq!(sheet.rank, 0);

        sheet.degree = 3;
        assert!(!sheet.is_intro());
        assert!(sheet.can_page_forward());
        sheet.next_page();
        assert_eq!(sheet.rank, 1);
        assert!(sheet.can_page_back());
        sheet.previous_page();
        assert_eq!(sheet.rank, 0);
        sheet.next_page();
        sheet.next_page();
        sheet.next_page();
        assert_eq!(sheet.rank, 2);
        assert!(!sheet.can_page_forward());

        sheet.found = true;
        sheet.found_ids = vec![4100, 4110];
        sheet.rank = 0;
        assert!(sheet.can_page_forward());
        assert_eq!(
            sheet.schematic_control_sound(Control::Next),
            Some(UiSound::PageTurn)
        );
        sheet.next_page();
        assert_eq!(sheet.rank, 1);
        assert!(!sheet.can_page_forward());
        assert_eq!(sheet.schematic_control_sound(Control::Next), None);
        assert_eq!(
            sheet.schematic_control_sound(Control::Previous),
            Some(UiSound::PageTurn)
        );

        sheet.discipline = 5;
        sheet.rank = 2;
        sheet.found = false;
        sheet.remember_selection();
        sheet.found = true;
        sheet.restore_selection();
        assert_eq!((sheet.discipline, sheet.rank), (0, 0));
        sheet.discipline = 3;
        sheet.rank = 1;
        sheet.remember_selection();
        sheet.found = false;
        sheet.restore_selection();
        assert_eq!((sheet.discipline, sheet.rank), (5, 2));
        sheet.found = true;
        sheet.found_ids.clear();
        assert!(sheet.is_intro());
    }
}
