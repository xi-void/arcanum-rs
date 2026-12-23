//! Declarative HUD layout, assets and hit testing, in physical window pixels.
mod combat_text;
mod controls;
mod cursor;
mod dialogue;
mod hotkeys;
mod inventory;
mod journal;
mod messages;
pub(super) mod sheet;
pub(super) mod typography;
mod written;
use super::{ActiveEventLoop, Duration, ThemeSource, Window, audio::UiSound};
use arcanum_rs::{
    art::{DecodedFrame, SpriteFrame},
    content::{
        Source,
        art::{ArtResource, LoadedFrame, load_frame, read_art},
        character::EquipmentSlot,
        feedback::Feedback,
        world::{
            CombatHud, Examination, InteractiveWorld, InventoryReader, NpcExamination,
            WeaponResource,
        },
    },
    gpu::OverlayDraw,
    vfs::{MountId, Policy, Storage, Vfs},
};
use inventory::{InventoryPanel, InventoryView};
use serde::Deserialize;
use std::time::Instant;
use std::{collections::BTreeMap, error::Error, sync::Arc};
use typography::{Face, Typography, ui_pixels};

type Color = [u8; 4];

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Action {
    ToggleFate,
    Fate(arcanum_rs::content::fate::Fate),
    PartyHide,
    PartyShow,
    PartyPrevious,
    PartyNext,
    PartySlot(usize),
    PartyCommand(usize),
    Pause,
    ToggleRun,
    ToggleRest,
    Rest(usize),
    ToggleCombat,
    EndTurn,
    ResetZoom,
    OpenMap,
    ToggleInventory,
    ToggleSpells,
    ToggleSkills,
    UseSkill(usize),
    Hotkey(usize),
    CastCantrip, // Existing external packages may still bind this action.
    CastSpell(usize),
    DismissSpell(usize),
    SpellCollege(usize),
    ToggleJournal,
    ToggleCharacter,
    ToggleSchematics,
    Sheet(sheet::Control),
    JournalQuests,
    JournalRumors,
    JournalReputations,
    JournalBlessings,
    JournalBackground,
    JournalKeys,
    JournalPrevious,
    JournalNext,
    WrittenClose,
    WrittenPrevious,
    WrittenNext,
    InventoryScrollUp,
    InventoryScrollDown,
    InventoryTakeAll,
    InventoryArrange,
    NpcInventory,
    NpcEquipment,
    Quantity(inventory::QuantityAction),
    MapLocal,
    MapWorld,
    MapZoomIn,
    MapOverview,
    MapRecenter,
    MapTravel,
}

impl Action {
    pub(super) fn primary(self) -> bool {
        matches!(
            self,
            Self::OpenMap
                | Self::ToggleInventory
                | Self::ToggleCharacter
                | Self::ToggleJournal
                | Self::ToggleRest
        )
    }

    pub(super) fn over_map(self) -> bool {
        self.primary() || matches!(self, Self::ToggleFate | Self::Fate(_))
    }
}

#[derive(Clone, Copy, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
enum Anchor {
    #[default]
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Theme {
    typography: Option<String>,
    combat_text: Option<combat_text::Style>,
    fate: Option<FatePanel>,
    name: String,
    author: Option<String>,
    spell_cursor: Option<String>,
    #[serde(default)]
    cursors: BTreeMap<CursorMode, String>,
    #[serde(default = "default_scale")]
    scale: u16,
    fit_viewport: Option<[u32; 2]>,
    route_color: Option<Color>,
    selected_route_color: Option<Color>,
    rest_messages: Option<String>,
    help_messages: Option<String>,
    messages: Option<messages::Style>,
    party_messages: Option<String>,
    party_poison_image: Option<String>,
    journal: Option<journal::Style>,
    #[serde(default)]
    written: BTreeMap<String, written::Style>,
    sheet: Option<sheet::Style>,
    #[serde(default)]
    fonts: BTreeMap<String, Font>,
    #[serde(default)]
    hud: Vec<Element>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FatePanel {
    messages: String,
    row_height: i32,
    button: Element,
    label: Element,
}

fn default_scale() -> u16 {
    100
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum FontBlend {
    #[default]
    SourceAlpha,
    PaletteTint,
    BlackKey,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Font {
    source: String,
    role: Option<String>,
    #[serde(default)]
    size: u32,
    color: Color,
    #[serde(default)]
    bold: bool,
    #[serde(default)]
    blend: FontBlend,
    #[serde(default)]
    line_gap: u32,
    fallback: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Binding {
    MessageBackground,
    FeedbackPanel,
    FeedbackIcon,
    FeedbackText,
    MessageText,
    MessageTitle,
    SkillMinimum,
    DegreeMinimum,
    MessageDetail,
    CombatLine(usize),
    MessageWideText,
    MessageWideTitle,
    MessageWideDetail,
    SpellRequirement,
    SpellCost,
    SpellDescription,
    NpcTarget,
    NpcChance,
    NpcPenaltyChance,
    SelectorArea,
    SpellCaption,
    SkillCaption,
    WeaponCounter,
    FateValue,
    MapCanvas,
    PlayerLens,
    MapTitle,
    MapWest,
    MapSouth,
    MapStatus,
    PlaceLabel,
    PlaceMarker,
    TownNoteMarker,
    SelectedMarker,
    ContinentPlaceMarker,
    ContinentPlayerMarker,
    ContinentSelectedMarker,
    PlayerMarker,
    WaypointMarker,
    GameClock,
    Backpack,
    ContainerGrid,
    ContainerThumb,
    InventoryLens,
    JournalLens,
    WrittenLens,
    WrittenPaper,
    WrittenText,
    SheetLens,
    SchematicLens,
    SheetValue,
    HealthFill,
    PoisonFill,
    PoisonValue,
    HealthValue,
    ActionPointsValue,
    JournalLeft,
    JournalRight,
    JournalLeftHeader,
    JournalRightHeader,
    JournalLeftFooter,
    JournalRightFooter,
    InventoryHover,
    IdentificationPortrait,
    IdentificationOffer,
    ItemPortrait,
    ItemName,
    ItemMagicName,
    ItemHexedName,
    ItemSpeed,
    ItemProperties,
    ItemPower,
    ItemUses,
    ItemWeight,
    ItemCondition,
    NpcContext,
    NpcName,
    NpcDetail,
    NpcDead,
    NpcLevel,
    NpcCombatHint,
    ObjectPortrait,
    InventoryPortrait,
    ObjectContext,
    ObjectLock,
    ObjectHp,
    NpcHealth,
    NpcFatigue,
    NpcPoison,
    NpcHealthEmpty,
    NpcFatigueEmpty,
    NpcPoisonEmpty,
    NpcHpText,
    NpcFtText,
    DialogueText,
    DialogueResponse,
    InventoryGold,
    MerchantName,
    MerchantGold,
    MerchantPortrait,
    MerchantOffer,
    QuantityPanel,
    QuantityAmount,
    QuantityItem,
    InventoryArrows,
    InventoryBullets,
    InventoryCharges,
    InventoryFuel,
    InventoryWeight,
    InventoryBurden,
    InventorySpeed,
    InventoryWeaponMsr,
    InventoryAttack,
    InventoryDefense,
    NpcInventoryAttack,
    NpcInventoryDefense,
    InventoryDrop,
    InventoryUse,
    InventoryGamble,
    FatigueFill,
    FatigueValue,
}

impl Binding {
    fn is_label(self) -> bool {
        matches!(
            self,
            Self::SheetValue
                | Self::FeedbackText
                | Self::MessageText
                | Self::MessageTitle
                | Self::SkillMinimum
                | Self::DegreeMinimum
                | Self::MessageDetail
                | Self::CombatLine(_)
                | Self::MessageWideText
                | Self::MessageWideTitle
                | Self::MessageWideDetail
                | Self::SpellRequirement
                | Self::SpellCost
                | Self::SpellDescription
                | Self::NpcChance
                | Self::NpcPenaltyChance
                | Self::SpellCaption
                | Self::SkillCaption
                | Self::WeaponCounter
                | Self::FateValue
                | Self::HealthValue
                | Self::PoisonValue
                | Self::ActionPointsValue
                | Self::FatigueValue
                | Self::MapTitle
                | Self::MapWest
                | Self::MapSouth
                | Self::MapStatus
                | Self::PlaceLabel
                | Self::NpcHpText
                | Self::NpcFtText
                | Self::NpcContext
                | Self::NpcName
                | Self::NpcDetail
                | Self::NpcDead
                | Self::NpcLevel
                | Self::NpcCombatHint
                | Self::ObjectContext
                | Self::ObjectLock
                | Self::ObjectHp
                | Self::DialogueText
                | Self::DialogueResponse
                | Self::JournalLeft
                | Self::JournalRight
                | Self::JournalLeftHeader
                | Self::JournalRightHeader
                | Self::JournalLeftFooter
                | Self::JournalRightFooter
                | Self::InventoryHover
                | Self::IdentificationOffer
                | Self::ItemName
                | Self::ItemMagicName
                | Self::ItemHexedName
                | Self::ItemSpeed
                | Self::ItemProperties
                | Self::ItemPower
                | Self::ItemUses
                | Self::ItemWeight
                | Self::ItemCondition
                | Self::MerchantName
                | Self::MerchantOffer
                | Self::QuantityAmount
                | Self::MerchantGold
                | Self::InventoryGold
                | Self::InventoryArrows
                | Self::InventoryBullets
                | Self::InventoryCharges
                | Self::InventoryFuel
                | Self::InventoryWeight
                | Self::InventoryBurden
                | Self::InventorySpeed
                | Self::InventoryWeaponMsr
                | Self::InventoryAttack
                | Self::InventoryDefense
                | Self::NpcInventoryAttack
                | Self::NpcInventoryDefense
        )
    }

    fn is_marker(self) -> bool {
        matches!(
            self,
            Self::PlaceLabel
                | Self::PlaceMarker
                | Self::TownNoteMarker
                | Self::SelectedMarker
                | Self::PlayerMarker
                | Self::WaypointMarker
                | Self::ContinentPlaceMarker
                | Self::ContinentPlayerMarker
                | Self::ContinentSelectedMarker
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum MapView {
    Local,
    World,
    Continent,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct Counter {
    text_height: u16,
    outline_height: u16,
    bitmap_shadow: Color,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Element {
    #[serde(default)]
    fate_panel: bool,
    fate_label: Option<usize>,
    id: String,
    parent: Option<String>,
    #[serde(default)]
    anchor: Anchor,
    #[serde(default)]
    offset: [i32; 2],
    size: [u32; 2],
    image: Option<String>,
    notice_image: Option<String>,
    binding: Option<Binding>,
    rating: Option<inventory::Rating>,
    counter: Option<Counter>,
    #[serde(default)]
    preserve_art_font: bool,
    #[serde(default)]
    map_views: Vec<MapView>,
    navigation_center: Option<[u32; 4]>,
    travel_available: Option<bool>,
    #[serde(default)]
    turn_panel: bool,
    #[serde(default)]
    rest_panel: bool,
    rest_label: Option<usize>,
    party_slot: Option<usize>,
    #[serde(default)]
    party_portrait: bool,
    party_gauge: Option<usize>,
    #[serde(default)]
    party_menu: bool,
    party_label: Option<usize>,
    #[serde(default)]
    ap_offsets: Vec<i32>,
    #[serde(default)]
    inventory_panel: bool,
    #[serde(default)]
    journal_panel: bool,
    #[serde(default)]
    written_panel: bool,
    #[serde(default)]
    sheet_panel: bool,
    sheet_page: Option<sheet::Page>,
    sheet_value: Option<sheet::Value>,
    scheme_thumb: Option<sheet::ThumbPart>,
    sheet_image: Option<sheet::Image>,
    aptitude_travel: Option<i32>,
    skill_gauge: Option<usize>,
    #[serde(default)]
    dialogue_only: bool,
    #[serde(default)]
    spell_panel: bool,
    #[serde(default)]
    skill_panel: bool,
    required_conveyance: Option<u32>,
    spell_slot: Option<usize>,
    maintained_slot: Option<usize>,
    response: Option<usize>,
    hover_text_color: Option<Color>,
    disabled_text_color: Option<Color>,
    #[serde(default)]
    inventory_views: Vec<InventoryView>,
    #[serde(default)]
    npc_paperdoll: bool,
    cell: Option<u32>,
    equipment_slot: Option<EquipmentSlot>,
    msr_tint: Option<Color>,
    hover_message: Option<String>,
    help_entry: Option<i32>,
    resource_icon: Option<WeaponResource>,
    thumb_height: Option<u32>,
    thumb_middle: Option<String>,
    thumb_bottom: Option<String>,
    clock_phases: Option<[String; 8]>,
    source_rect: Option<[u32; 4]>,
    #[serde(default)]
    frame: usize,
    fill: Option<Color>,
    hover_fill: Option<Color>,
    valid_drop_fill: Option<Color>,
    invalid_drop_fill: Option<Color>,
    hover_frame: Option<usize>,
    pressed_frame: Option<usize>,
    selected_frame: Option<usize>,
    text: Option<String>,
    font: Option<String>,
    role: Option<String>,
    text_shadow: Option<Color>,
    #[serde(default)]
    align: Align,
    #[serde(default)]
    center_map_descriptions: bool,
    #[serde(default)]
    wrap: bool,
    #[serde(default)]
    capture: bool,
    action: Option<Action>,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    hidden: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub(super) fn contains(self, (x, y): (u32, u32)) -> bool {
        let (x, y) = (
            i64::from(x) - i64::from(self.x),
            i64::from(y) - i64::from(self.y),
        );
        x >= 0 && y >= 0 && x < i64::from(self.w) && y < i64::from(self.h)
    }
    fn intersect(self, other: Self) -> Option<Self> {
        let (left, top) = (self.x.max(other.x), self.y.max(other.y));
        let right = (self.x + self.w as i32).min(other.x + other.w as i32);
        let bottom = (self.y + self.h as i32).min(other.y + other.h as i32);
        (left < right && top < bottom).then(|| Self {
            x: left,
            y: top,
            w: (right - left) as u32,
            h: (bottom - top) as u32,
        })
    }
}

struct Component {
    config: Element,
    parent: Option<usize>,
    quantity_layer: bool,
    base: SpriteFrame,
    text: Option<Text>,
    label: Option<Label>,
    clock: Option<ClockArt>,
    art: Arc<LoadedFrame>,
    state_art: [Option<Arc<LoadedFrame>>; 3],
    notice_art: Option<[Arc<LoadedFrame>; 3]>,
    msr_tint: Option<Arc<LoadedFrame>>,
}

impl Component {
    fn repaint_label(&mut self, scale: u32) {
        let centered = self.label.as_ref().and_then(|label| label.centered_in);
        let scalable = self.text.as_ref().is_some_and(Text::scalable);
        if !scalable && centered.is_none() {
            self.art = native_art(self, &self.base, None);
            self.update_text_states(|c| native_art(c, &c.base, None));
            return;
        }
        let scale = if scalable { scale.max(1) } else { 100 };
        let size = centered.map_or(self.config.size, |panel| panel.size);
        let [w, h] = size.map(|n| (n * scale / 100).max(1));
        let rect = Rect { x: 0, y: 0, w, h };
        self.art = raster(self, &self.base, rect, rect, scale, None);
        self.update_text_states(|c| raster(c, &c.base, rect, rect, scale, None));
    }

    fn update_text_states(&mut self, rasterize: impl Fn(&Self) -> Arc<LoadedFrame>) {
        let Some(normal) = self.text.as_ref().map(|text| text.font.color) else {
            return;
        };
        for (variant, color) in [
            (0, self.config.hover_text_color),
            (2, self.config.disabled_text_color),
        ] {
            if let Some(color) = color {
                self.text.as_mut().unwrap().font.color = color;
                self.state_art[variant] = Some(rasterize(self));
            }
        }
        self.text.as_mut().unwrap().font.color = normal;
    }

    fn text_height(&self, width: u32) -> u32 {
        let shadow = u32::from(self.config.text_shadow.is_some());
        self.text
            .as_ref()
            .filter(|text| text.glyphs.len() != 0)
            .map_or(0, |text| text.height(width, self.config.wrap, 100) + shadow)
    }
}

struct ClockArt {
    day: LoadedFrame,
    moon: Vec<LoadedFrame>,
    sample: Option<(u64, usize)>,
}

impl ClockArt {
    fn paint(&mut self, dst: &mut SpriteFrame, seconds: u64, fill: Color) -> bool {
        let day = &self.day.decoded.frame;

        let age = seconds.saturating_add(43200) / 84600 % 28;
        let phase = [0, 4, 9, 13, 14, 18, 23, 27].partition_point(|&end| end < age);
        let moon = &self.moon[phase].decoded.frame;
        let width = u64::from(day.width) + u64::from(moon.width);
        let center = ((seconds % 86400 + 73800) % 86400) * width / 86400 + width;
        let start = (center - u64::from(dst.width / 2) % width) % width;
        if self.sample == Some((start, phase)) {
            return false;
        }
        self.sample = Some((start, phase));
        for y in 0..dst.height {
            for x in 0..dst.width {
                let col = ((start + u64::from(x)) % width) as u32;
                let (image, sx) = if col < day.width {
                    (day, col)
                } else {
                    (moon, col - day.width)
                };
                let pixel = if y < image.height {
                    image.pixels[(y * image.width + sx) as usize]
                } else {
                    fill
                };
                dst.pixels[(y * dst.width + x) as usize] = if pixel[3] == 0 { fill } else { pixel };
            }
        }
        true
    }
}

enum Glyphs {
    Bitmap(Vec<Option<(Arc<SpriteFrame>, char)>>),
    Outline(Arc<Face>, Vec<typography::Letter>),
}

impl Glyphs {
    fn len(&self) -> usize {
        match self {
            Self::Bitmap(g) => g.len(),
            Self::Outline(_, g) => g.len(),
        }
    }

    fn value(&self) -> String {
        match self {
            Self::Bitmap(g) => g.iter().map(|g| g.as_ref().map_or('\n', |g| g.1)).collect(),
            Self::Outline(_, g) => g.iter().map(|g| g.ch).collect(),
        }
    }
}

struct Text {
    glyphs: Glyphs,
    font: Font,
    native_height: u32,
}

#[derive(Debug, PartialEq, Eq)]
struct TextLine {
    inset: u32,
    glyphs: std::ops::Range<usize>,
    width: u32,
    advance: u32,
    ink_width: u32,
    top: u32,
    height: u32,
}

impl Text {
    fn slice(&self, range: std::ops::Range<usize>) -> Self {
        Self {
            glyphs: match &self.glyphs {
                Glyphs::Bitmap(g) => Glyphs::Bitmap(g[range].to_vec()),
                Glyphs::Outline(face, g) => Glyphs::Outline(face.clone(), g[range].to_vec()),
            },
            native_height: self.native_height,
            font: self.font.clone(),
        }
    }

    fn scalable(&self) -> bool {
        matches!(&self.glyphs, Glyphs::Outline(..))
    }

    fn strike_height(&self) -> Option<u32> {
        match &self.glyphs {
            Glyphs::Bitmap(g) => g.iter().flatten().next_back().map(|(last, _)| {
                self.pixels((last.hotspot.1.max(0) as u32).min(last.height), 100) / 2
            }),
            Glyphs::Outline(face, _) => Some(face.baseline * 2 / 3),
        }
    }
    fn size(&self) -> u32 {
        if self.font.size == 0 {
            self.native_height
        } else {
            self.font.size
        }
    }

    fn pixels(&self, units: u32, scale: u32) -> u32 {
        self.scale_units(units * self.size(), scale)
    }

    fn scale_units(&self, units: u32, scale: u32) -> u32 {
        let divisor = u64::from(self.native_height * 100);
        ((u64::from(units) * u64::from(scale) + divisor / 2) / divisor) as u32
    }

    fn lines(&self, width: u32, wrap: bool, scale: u32) -> impl Iterator<Item = TextLine> + '_ {
        self.lines_from(0, width, wrap, scale)
    }

    fn lines_from(
        &self,
        mut start: usize,
        width: u32,
        wrap: bool,
        scale: u32,
    ) -> impl Iterator<Item = TextLine> + '_ {
        let mut top = 0;
        std::iter::from_fn(move || {
            let glyphs = match &self.glyphs {
                Glyphs::Bitmap(glyphs) => glyphs,
                Glyphs::Outline(face, letters) => {
                    let mut line = face.line(letters, &mut start, width, wrap, scale, top)?;
                    let mut row_height = face.pitch;
                    if face.has_stroke_style() {
                        let (min, max) = face.vertical_span(&letters[line.glyphs.clone()], 100);
                        let above = (-min).max(0) as u32;
                        row_height = above + row_height.max(max.max(0) as u32);
                        line.top = ui_pixels(top + above, scale);
                        line.height = ui_pixels(top + row_height, scale) - line.top;
                    }
                    top += row_height + self.font.line_gap;
                    return Some(line);
                }
            };
            if glyphs.is_empty() || start > glyphs.len() {
                return None;
            }
            let (mut end, mut advance, mut extent) = (start, 0, 0);
            let mut ink = 0;
            let mut last_break = None;
            let bold = if self.font.bold {
                (scale / 100).max(1)
            } else {
                0
            };
            while let Some(Some((glyph, ch))) = glyphs.get(end) {
                if *ch == ' ' && end > start {
                    last_break = Some((end, extent, advance, ink));
                }
                // TIG fits intermediate characters by advance, and the final one
                // by frame width. It centers the resulting line by pen advance.
                let next_extent = advance + glyph.width;
                let next_advance = advance + glyph.hotspot.0 as u32;
                let fit = if end + 1 == self.glyphs.len() {
                    next_extent
                } else {
                    next_advance
                };
                if wrap && self.pixels(fit, scale) + bold > width && end > start {
                    if let Some(point) = last_break {
                        (end, extent, advance, ink) = point;
                    }
                    break;
                }
                advance = next_advance;
                extent = next_extent;
                if *ch != '\t' {
                    ink = ink.max(extent);
                }
                end += 1;
                if *ch == '-' {
                    last_break = Some((end, extent, advance, ink));
                }
            }
            let height = self.native_height * self.size();
            let to_pixels = |value| self.scale_units(value, scale);
            let line = TextLine {
                inset: 0,
                glyphs: start..end,
                width: self.pixels(extent, scale) + if extent > 0 { bold } else { 0 },
                advance: self.pixels(advance, scale),
                ink_width: self.pixels(ink, scale) + if ink > 0 { bold } else { 0 },
                top: to_pixels(top),
                height: to_pixels(top + height) - to_pixels(top),
            };
            top += height + self.font.line_gap * self.native_height;
            // Consume a break delimiter (or the final line). A trailing hard
            // break leaves one empty line, as in tig_font_measure.
            start = match glyphs.get(end) {
                None | Some(None | Some((_, ' '))) => end + 1,
                _ => end,
            };
            Some(line)
        })
    }

    fn height(&self, width: u32, wrap: bool, scale: u32) -> u32 {
        self.lines(width, wrap, scale)
            .last()
            .map_or(0, |line| line.top + line.height)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct LabelFrame {
    component: usize,
    size: [u32; 2],
}

struct Label {
    outline: Option<Arc<Face>>,
    glyphs: Arc<BTreeMap<char, Arc<SpriteFrame>>>,
    font: Font,
    native_height: u32,
    value: String,
    raster_slice: Option<Rect>,
    available_width: Option<u32>,
    centered_in: Option<LabelFrame>,
}

impl Label {
    fn fits_line(&self, config: &Element) -> bool {
        self.outline.is_some()
            && !config.wrap
            && !self.value.is_empty()
            && (config.sheet_value.is_some()
                || matches!(
                    config.binding,
                    Some(
                        Binding::ItemName
                            | Binding::CombatLine(_)
                            | Binding::MessageTitle
                            | Binding::SkillMinimum
                            | Binding::DegreeMinimum
                            | Binding::MessageWideTitle
                            | Binding::SpellRequirement
                            | Binding::SpellCost
                            | Binding::NpcCombatHint
                            | Binding::NpcChance
                            | Binding::NpcPenaltyChance
                            | Binding::MapWest
                            | Binding::MapSouth
                            | Binding::ItemMagicName
                            | Binding::ItemHexedName
                            | Binding::ItemProperties
                            | Binding::ItemPower
                            | Binding::ItemUses
                            | Binding::ItemWeight
                            | Binding::ItemSpeed
                            | Binding::ItemCondition
                            | Binding::InventoryWeight
                            | Binding::InventoryBurden
                            | Binding::InventorySpeed
                            | Binding::NpcHpText
                            | Binding::NpcFtText
                            | Binding::ActionPointsValue
                            | Binding::WeaponCounter
                    )
                )
                || self
                    .value
                    .trim_start_matches(['-', '+'])
                    .bytes()
                    .all(|b| b.is_ascii_digit()))
    }

    fn fitted_text(&self, config: &Element, typography: &mut Typography, scale: u32) -> Text {
        let width = self
            .available_width
            .unwrap_or(config.size[0])
            .saturating_sub(u32::from(config.text_shadow.is_some()));
        typography.fit_line(self.text(&self.value), width, scale.max(1))
    }

    fn text(&self, value: &str) -> Text {
        if let Some(face) = &self.outline {
            let end = value
                .char_indices()
                .filter(|(_, ch)| *ch != '\r')
                .nth(4096)
                .map_or(value.len(), |(i, _)| i);
            return face.text(&value[..end], self.font.clone());
        }
        Text::new(&self.glyphs, self.font.clone(), self.native_height, value)
    }

    fn dialogue_text(&self, value: &str) -> Text {
        // Dialogue is already bounded by the DLG reader. Unlike a static
        // label the whole passage has to remain available for scrolling.
        if let Some(face) = &self.outline {
            return face.text(value, self.font.clone());
        }
        Text::bitmap(
            &self.glyphs,
            self.font.clone(),
            self.native_height,
            value.chars(),
        )
    }
}

impl Text {
    fn new(
        alphabet: &BTreeMap<char, Arc<SpriteFrame>>,
        font: Font,
        native_height: u32,
        value: &str,
    ) -> Self {
        Self::bitmap(
            alphabet,
            font,
            native_height,
            value.chars().filter(|ch| *ch != '\r').take(4096),
        )
    }

    fn bitmap(
        alphabet: &BTreeMap<char, Arc<SpriteFrame>>,
        font: Font,
        native_height: u32,
        characters: impl Iterator<Item = char>,
    ) -> Self {
        let glyphs = characters
            .filter(|ch| *ch != '\r')
            .map(|ch| {
                if ch == '\n' {
                    None
                } else {
                    Some((Arc::clone(alphabet.get(&ch).unwrap_or(&alphabet[&'?'])), ch))
                }
            })
            .collect();
        Self {
            glyphs: Glyphs::Bitmap(glyphs),
            font,
            native_height,
        }
    }
}

pub(super) struct MenuFont {
    glyphs: BTreeMap<char, Arc<SpriteFrame>>,
    font: Font,
    native_height: u32,
}

pub(super) struct TextField<'a> {
    pub role: &'a str,
    pub heading: bool,
    pub state_color: Option<Color>,
    pub fit_width: bool,
    pub bounds: [u32; 2],
    pub pixels: [u32; 2],
    pub scale: u32,
    pub centered: bool,
    pub right: bool,
    pub wrap: bool,
    pub top: bool,
    pub editor: bool,
}

impl MenuFont {
    pub(super) fn load(
        game: &mut Vfs,
        theme: &ThemeSource,
        source: &str,
        size: u32,
    ) -> Result<Self, Box<dyn Error>> {
        if size != 0 && !(5..=64).contains(&size) {
            return Err("menu font size must be native (0) or 5–64 pixels".into());
        }
        let glyphs = load_glyphs(game, theme, source)?;
        if !glyphs.contains_key(&'?') {
            return Err(format!("{source}: menu font needs a '?' glyph").into());
        }
        let native_height = glyphs.get(&' ').unwrap_or(&glyphs[&'?']).height;
        let glyphs = glyphs
            .into_iter()
            .map(|(ch, glyph)| (ch, Arc::new(glyph)))
            .collect();
        let font = Font {
            source: source.into(),
            role: None,
            size,
            color: [255; 4],
            bold: false,
            blend: FontBlend::SourceAlpha,
            line_gap: 0,
            fallback: None,
        };
        Ok(Self {
            glyphs,
            font,
            native_height,
        })
    }

    pub(super) fn line_height(&self) -> u32 {
        if self.font.size == 0 {
            self.native_height
        } else {
            self.font.size
        }
    }

    pub(super) fn render_field(
        &self,
        typography: &mut Typography,
        face: &Arc<Face>,
        value: &str,
        color: Color,
        field: TextField<'_>,
    ) -> SpriteFrame {
        let bounds = field.bounds;
        let scale = field.scale;
        let [w, h] = field.pixels;
        let mut suffix = value;
        let mut style = self.font.clone();
        style.color = color;
        let style = typography.style(Some(field.role), style);
        let color = field.state_color.unwrap_or(style.color);
        let mut text = face.text(suffix, style.clone());
        // The editable name ends in the cursor. Reshape the visible suffix so
        // kerning and ligatures at its new left edge match what is painted.
        while field.editor
            && matches!(&text.glyphs,Glyphs::Outline(face,run) if face.horizontal_span(run,scale).1 > w)
        {
            let Some(ch) = suffix.chars().next() else {
                break;
            };
            suffix = &suffix[ch.len_utf8()..];
            text = face.text(suffix, style.clone());
        }
        if field.wrap {
            text = typography.fit_wrapped(text, bounds);
        } else if field.fit_width && !field.editor {
            text = typography.fit_pixels(text, w, scale);
        }
        let mut frame = sprite([w, h], [0; 4]);
        let clip = Rect { x: 0, y: 0, w, h };
        let y = if field.heading {
            let (fitted, origin) = typography.fit_heading(text, h, scale);
            text = fitted;
            origin
        } else if field.top {
            0
        } else {
            (h.saturating_sub(ui_pixels(text.height(bounds[0], field.wrap, 100), scale)) / 2) as i32
        };
        let align = if field.right {
            Align::Right
        } else if field.centered {
            Align::Center
        } else {
            Align::Left
        };
        draw_outline(
            &mut frame,
            &text,
            (align, field.wrap, bounds[0]),
            Rect { y, ..clip },
            clip,
            scale,
            (color, 0),
        );
        frame
    }

    pub(super) fn visible_suffix<'a>(&self, value: &'a str, width: u32) -> &'a str {
        let mut suffix = value.len();
        let mut extent = None;
        for (start, ch) in value.char_indices().rev() {
            let glyph = self.glyphs.get(&ch).unwrap_or(&self.glyphs[&'?']);
            let ink = glyph
                .width
                .max(extent.map_or(0, |right| right + glyph.hotspot.0 as u32));
            if (ink * self.line_height() + self.native_height / 2) / self.native_height > width {
                break;
            }
            extent = Some(ink);
            suffix = start;
        }
        &value[suffix..]
    }

    /// The save lens narrows toward the bottom. Use the same glyph advances
    /// and break rules as the renderer, with a different width on each row.
    pub(super) fn lens_lines(
        &self,
        face: Option<&Arc<Face>>,
        value: &str,
        rows: &[[u32; 4]],
    ) -> Vec<String> {
        let text = match face {
            Some(face) => face.text(value, self.font.clone()),
            None => Text::new(&self.glyphs, self.font.clone(), self.native_height, value),
        };
        let mut lines = Vec::new();
        let mut start = 0;
        for &[_x, _y, width, _h] in rows {
            let Some(line) = text.lines_from(start, width, true, 100).next() else {
                break;
            };
            start = line.glyphs.end;
            lines.push(text.slice(line.glyphs).glyphs.value());
            if start >= text.glyphs.len() {
                break;
            }
            if text
                .slice(start..start + 1)
                .glyphs
                .value()
                .trim()
                .is_empty()
            {
                start += 1;
            }
        }
        lines
    }

    pub(super) fn render(
        &self,
        value: &str,
        bounds: [u32; 2],
        color: Color,
        wrap: bool,
    ) -> SpriteFrame {
        self.render_shadowed(value, bounds, color, wrap, None)
    }

    fn render_shadowed(
        &self,
        value: &str,
        bounds: [u32; 2],
        color: Color,
        wrap: bool,
        shadow: Option<Color>,
    ) -> SpriteFrame {
        let text = Text::new(&self.glyphs, self.font.clone(), self.native_height, value);
        let edge = u32::from(shadow.is_some());
        let (mut measured, mut ink) = (0, 0);
        for line in text.lines(bounds[0], wrap, 100) {
            measured = measured.max(line.width);
            ink = ink.max(line.ink_width);
        }
        let width = (ink.max(measured) + edge).clamp(1, bounds[0].max(1));
        let height = (text.height(bounds[0], wrap, 100) + edge).clamp(1, bounds[1].max(1));
        let width = if wrap { bounds[0].max(1) } else { width };
        let rect = Rect {
            x: 0,
            y: 0,
            w: width,
            h: height,
        };
        let mut frame = sprite([width, height], [0; 4]);
        // The text anchor follows TIG's measurement even if an earlier swash
        // extends beyond the last glyph. Keep the extra texels in the sprite.
        frame.hotspot.0 = if wrap {
            width
        } else {
            (measured + edge).min(width)
        } as i32
            / 2;
        let align = if wrap { Align::Center } else { Align::Left };
        draw_text_passes(
            &mut frame,
            &text,
            (align, wrap, shadow),
            rect,
            rect,
            100,
            color,
        );
        frame
    }
}

struct Placement {
    full: Rect,
    scale: u32,
    rect: Rect,
    live_asset: Option<Arc<LoadedFrame>>,
}

#[derive(Clone, Copy, Debug, Deserialize, serde::Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub(super) enum CursorMode {
    Default,
    Spell,
    Skill,
    Technology,
    #[serde(skip_deserializing)]
    Throw(u32),
    Combat,
}
struct CursorClip {
    path: String,
    winner: String,
    hotspots: Vec<[u16; 2]>,
    period: Duration,
    sources: Vec<winit::window::CustomCursorSource>,
    handles: Vec<winit::window::CustomCursor>,
}

pub(crate) struct Hud {
    pub(super) typography: Typography,
    messages: Option<messages::Window>,
    combat_text: Option<combat_text::TextFloats>,
    components: Vec<Component>,
    font_profiles: BTreeMap<String, serde_json::Value>,
    placed: Vec<Option<Placement>>,
    size: (u32, u32),
    scale: u16,
    fit_viewport: Option<[u32; 2]>,
    hover: Option<usize>,
    pressed: Option<usize>,
    route_color: Option<Color>,
    selected_route_color: Option<Color>,
    selected_action: Option<Action>,
    active_action: Option<Action>,
    unavailable_action: Option<Action>,
    focus: Option<usize>,
    map_view: Option<MapView>,
    map_labels: BTreeMap<String, (Text, [u32; 2])>,
    travel_available: bool,
    combat: Option<CombatHud>,
    player_speed: Option<i32>,
    npc_gauges: Option<([u32; 2], bool)>,
    party: Vec<arcanum_rs::content::world::PartyPortrait>,
    party_top: usize,
    party_slots: usize,
    party_hidden: bool,
    party_selection: Option<String>,
    party_messages: Option<arcanum_rs::mes::Mes>,
    party_poison_image: Option<Arc<LoadedFrame>>,
    cursors: BTreeMap<CursorMode, CursorClip>,
    cursor_arrow: Option<SpriteFrame>,
    unavailable_throw_art: Option<u32>,
    cursor_started: Duration,
    cursor_frame: Option<(CursorMode, usize)>,
    cursor_hidden: bool,
    effective_scale: u32,
    panel_band: Rect,
    external_panel: Option<[u32; 2]>,
    shared_band: Option<(Rect, u32)>,
    sheet: sheet::Sheet,
    sheet_style: Option<sheet::Style>,
    health_percent: u32,
    poisoned: bool,
    fatigue_percent: u32,
    fatigue_revision: Option<u64>,
    rest_mode: Option<arcanum_rs::content::world::RestMode>,
    pub(super) fate_open: bool,
    fate_flags: u16,
    rest_messages: Option<arcanum_rs::mes::Mes>,
    selector: Option<controls::Selector>,
    selector_hidden: bool,
    hover_deadline: Option<Instant>,
    clock_date_label: Option<String>,
    clock_seconds: u64,
    clock_start_year: u64,
    counter_kind: WeaponResource,
    hotkeys: hotkeys::Bank,
    college_levels: [u32; 16],
    maintained: Vec<usize>,
    spell_college: usize,
    loaded_college: Option<usize>,
    inventory: InventoryPanel,
    pub(super) inventory_rebuilds: u64,
    pub(super) layout_rebuilds: u64,
    journal: journal::Journal,
    journal_style: Option<journal::Style>,
    written: Option<written::Panel>,
    written_styles: BTreeMap<String, written::Style>,
    dialogue_open: bool,
    dialogue_layout: dialogue::DialogueLayout,
    dialogue_available: [bool; 5],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hit {
    World,
    Panel,
    Button(Action),
}

impl Hud {
    pub fn load_user(
        source: &ThemeSource,
        game: &mut Vfs,
        scale: Option<u16>,
    ) -> Result<Self, Box<dyn Error>> {
        let user = crate::app_config::ConfigFile::directory().map(|p| p.join("typography.toml"));
        Self::load_with_override(source, game, scale, user.as_deref())
    }

    #[cfg(test)]
    pub fn load(
        source: &ThemeSource,
        game: &mut Vfs,
        scale: Option<u16>,
    ) -> Result<Self, Box<dyn Error>> {
        Self::load_with_override(source, game, scale, None)
    }

    fn load_with_override(
        source: &ThemeSource,
        game: &mut Vfs,
        scale: Option<u16>,
        user: Option<&std::path::Path>,
    ) -> Result<Self, Box<dyn Error>> {
        let theme = parse(&source.read(128 * 1024 + 1)?)?;
        let mut typography = Typography::load(source, theme.typography.as_deref(), user)?;
        let mut files = Vfs::new(Policy::Ordered);
        if let Some(directory) = source.directory() {
            files.mount_directory(directory)?;
        }
        let scale = scale.unwrap_or(theme.scale);
        if !(50..=300).contains(&scale) {
            return Err("UI scale must be 50–300 percent".into());
        }
        let font_profiles = theme.fonts.iter().map(|(name,font)|
            (name.clone(), serde_json::json!({"source":font.source,"size":font.size,"fallback":font.fallback}))).collect();
        let mut components: Vec<Component> = Vec::new();
        let mut indices = BTreeMap::new();
        let mut glyphs = BTreeMap::new();
        let mut font_files = FontFiles::default();
        let mut alphabets = BTreeMap::new();
        let fate_messages = theme
            .fate
            .as_ref()
            .map(|panel| arcanum_rs::content::load_mes(game, &panel.messages))
            .transpose()?;
        let help = theme
            .help_messages
            .as_deref()
            .map(|path| arcanum_rs::content::load_mes(game, path))
            .transpose()?;
        for mut config in theme.hud {
            if let Some(entry) = config.help_entry {
                config.hover_message = Some(
                    help.as_ref()
                        .and_then(|t| t.mes.get(entry))
                        .ok_or_else(|| format!("{}: missing HUD help entry {entry}", config.id))?
                        .to_owned(),
                );
            }
            if let Some(i) = config.fate_label {
                config.text = Some(
                    fate_messages
                        .as_ref()
                        .and_then(|t| t.mes.get(i as i32))
                        .ok_or("Missing Fate Point label")?
                        .to_owned(),
                );
            }
            let index = components.len();
            let parent = config
                .parent
                .as_deref()
                .map(|id| {
                    indices
                        .get(id)
                        .copied()
                        .ok_or_else(|| format!("{}: unknown or forward parent {id}", config.id))
                })
                .transpose()?;
            if indices.insert(config.id.clone(), index).is_some() {
                return Err(format!("duplicate UI component {}", config.id).into());
            }
            let mut base = sprite(
                if config.binding == Some(Binding::GameClock)
                    || config.fill.is_some()
                    || config.text.is_some()
                    || (config.hover_fill.is_some() && config.cell.is_none())
                    || config.binding.is_some_and(Binding::is_label)
                    || (config.rest_label.is_some() || config.party_label.is_some())
                {
                    config.size
                } else {
                    [1, 1]
                },
                config.fill.unwrap_or([0; 4]),
            );
            let mut state_frames = [None, None, None];
            let mut notice_art = None;
            let mut prepared_text = None;
            let mut label = None;
            let mut clock = None;
            if !config.hidden {
                if config.binding == Some(Binding::GameClock) {
                    let asset = config
                        .image
                        .as_ref()
                        .ok_or("game-clock is missing its day strip")?;
                    let phases = config
                        .clock_phases
                        .as_ref()
                        .ok_or("game-clock requires eight moon strips")?;
                    let day = resource(game, &mut files, asset, config.frame)?;
                    let moon = phases
                        .iter()
                        .map(|path| resource(game, &mut files, path, 0))
                        .collect::<Result<_, _>>()?;
                    let mut art = ClockArt {
                        day,
                        moon,
                        sample: None,
                    };
                    art.paint(&mut base, 0, config.fill.unwrap_or([0; 4]));
                    clock = Some(art);
                } else if let Some(asset) = &config.image {
                    if let Some(path) = &config.notice_image {
                        let normal = Arc::new(resource(game, &mut files, path, config.frame)?);
                        let mut variant = |frame: Option<usize>| {
                            // TIG wraps an unavailable hover frame to frame zero (log_on.art has two).
                            let frame = frame.unwrap_or(config.frame);
                            let index = if frame < normal.decoded.frame_count {
                                frame
                            } else {
                                0
                            };
                            if index == config.frame {
                                Ok(normal.clone())
                            } else {
                                resource(game, &mut files, path, index).map(Arc::new)
                            }
                        };
                        notice_art = Some([
                            normal.clone(),
                            variant(config.pressed_frame)?,
                            variant(config.hover_frame)?,
                        ]);
                    }
                    let mut load = |frame| -> Result<SpriteFrame, Box<dyn Error>> {
                        let art = resource(game, &mut files, asset, frame)
                            .map_err(|error| format!("{}: {error}", config.id))?;
                        let size = [
                            config.size[0],
                            config.thumb_height.unwrap_or(config.size[1]),
                        ];
                        let mut raster = sprite(size, config.fill.unwrap_or([0; 4]));
                        scale_into(&art.decoded.frame, &mut raster, config.source_rect)
                            .map_err(|error| format!("{}: {error}", config.id))?;
                        Ok(raster)
                    };
                    base = load(config.frame)?;
                    for (out, frame) in state_frames.iter_mut().zip([
                        config.hover_frame,
                        config.pressed_frame,
                        config.selected_frame,
                    ]) {
                        *out = frame.map(&mut load).transpose()?;
                    }
                }
                if let (Some(middle), Some(bottom)) = (&config.thumb_middle, &config.thumb_bottom) {
                    let middle = resource(game, &mut files, middle, 0)?.decoded.frame;
                    let bottom = resource(game, &mut files, bottom, 0)?.decoded.frame;
                    let width = base.width;
                    let top_height = base.height;
                    if top_height + middle.height + bottom.height > config.size[1] {
                        return Err(
                            format!("{}: thumb artwork exceeds its track", config.id).into()
                        );
                    }
                    let mut thumb =
                        sprite([width, top_height + middle.height + bottom.height], [0; 4]);
                    for (frame, y) in [
                        (&base, 0),
                        (&middle, top_height),
                        (&bottom, top_height + middle.height),
                    ] {
                        let mut rows = sprite([width, frame.height], [0; 4]);
                        scale_into(frame, &mut rows, None)?;
                        let begin = (y * width) as usize;
                        thumb.pixels[begin..begin + rows.pixels.len()]
                            .copy_from_slice(&rows.pixels);
                    }
                    base = thumb;
                }
                let dynamic = config.binding.is_some_and(Binding::is_label)
                    || (matches!(config.action, Some(Action::Hotkey(_))) && config.font.is_some())
                    || (config.rest_label.is_some() || config.party_label.is_some());
                if let Some(text) = config.text.as_deref().or(dynamic.then_some("")) {
                    let id = config
                        .font
                        .as_deref()
                        .ok_or_else(|| format!("{}: text requires a font", config.id))?;
                    let font = theme
                        .fonts
                        .get(id)
                        .ok_or_else(|| format!("{}: unknown font {id}", config.id))?;
                    let role = if config.preserve_art_font {
                        None
                    } else {
                        config.role.as_deref().or(font.role.as_deref())
                    };
                    let font = typography.style(role, font.clone());
                    let fallback = font.fallback.as_ref().map(|id| &theme.fonts[id].source);
                    // A counter's black backing can be smaller than its type.
                    let line_height = config
                        .counter
                        .map_or(config.size[1], |c| u32::from(c.outline_height));
                    let outline = typography.label_face(
                        role,
                        (!config.wrap).then_some(
                            line_height
                                .saturating_sub(u32::from(config.text_shadow.is_some()))
                                .max(1),
                        ),
                    );
                    let mut glyph = |ch| {
                        let key = (font.source.clone(), fallback.cloned(), ch);
                        if let std::collections::btree_map::Entry::Vacant(entry) =
                            glyphs.entry(key.clone())
                        {
                            let mask = font_files
                                .glyph(game, &mut files, &font.source, ch, fallback.is_none())
                                .or_else(|error| {
                                    let Some(fallback) = fallback else {
                                        return Err(error);
                                    };
                                    font_files.glyph(game, &mut files, fallback, ch, true)
                                })
                                .map_err(|error| format!("{}: {error}", config.id))?;
                            entry.insert(Arc::new(mask));
                        }
                        Ok::<_, Box<dyn Error>>(Arc::clone(&glyphs[&key]))
                    };
                    let glyphs: Vec<_> = text
                        .chars()
                        .filter(|&ch| ch != '\r')
                        .map(|ch| {
                            if ch == '\n' {
                                Ok(None)
                            } else {
                                glyph(if font_byte(ch).is_some() { ch } else { '?' })
                                    .map(|frame| Some((frame, ch)))
                            }
                        })
                        .collect::<Result<_, _>>()?;
                    let native_height = glyph(' ').map_or_else(
                        |_| {
                            glyphs
                                .iter()
                                .flatten()
                                .next()
                                .map_or(font.size.max(1), |(g, _)| g.height)
                        },
                        |space| space.height,
                    );
                    if dynamic {
                        let alphabet = match alphabets.entry(id.to_owned()) {
                            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                            std::collections::btree_map::Entry::Vacant(entry) => {
                                let mut alphabet = BTreeMap::new();
                                for ch in font_characters() {
                                    match glyph(ch) {
                                        Ok(frame) => {
                                            alphabet.insert(ch, frame);
                                        }
                                        Err(_) if fallback.unwrap_or(&font.source) == "bitmap" => {}
                                        Err(error) => return Err(error),
                                    }
                                }
                                entry.insert(Arc::new(alphabet))
                            }
                        };
                        if !alphabet.contains_key(&'?') {
                            return Err(format!(
                                "{}: dynamic label font needs a '?' glyph",
                                config.id
                            )
                            .into());
                        }
                        label = Some(Label {
                            outline: outline.clone(),
                            glyphs: Arc::clone(alphabet),
                            font: font.clone(),
                            native_height,
                            value: String::new(),
                            raster_slice: None,
                            available_width: None,
                            centered_in: None,
                        });
                    }
                    prepared_text = Some(if let Some(face) = outline {
                        face.text(text, font.clone())
                    } else {
                        Text {
                            glyphs: Glyphs::Bitmap(glyphs),
                            font: font.clone(),
                            native_height,
                        }
                    });
                }
            }
            let mut component = Component {
                msr_tint: config
                    .msr_tint
                    .map(|color| generated_frame("weapon-msr-tint", sprite([1, 1], color))),
                quantity_layer: config.binding == Some(Binding::QuantityPanel)
                    || parent.is_some_and(|i| components[i].quantity_layer),
                config,
                parent,
                base,
                text: prepared_text,
                label,
                clock,
                art: generated_frame("empty", sprite([1, 1], [0; 4])),
                state_art: [None, None, None],
                notice_art,
            };
            component.art = native_art(&component, &component.base, None);
            if !component.config.disabled
                && (component.config.action.is_some() || component.config.rating.is_some())
            {
                component.state_art = std::array::from_fn(|i| {
                    if let Some(frame) = &state_frames[i] {
                        return Some(native_art(&component, frame, None));
                    }
                    (i == 0)
                        .then_some(component.config.hover_fill)
                        .flatten()
                        .map(|color| native_art(&component, &component.base, Some(color)))
                });
            }
            if component.config.cell.is_some()
                && let Some(color) = component.config.hover_fill
            {
                component.state_art[0] = Some(generated_frame("grid-hover", sprite([1, 1], color)));
            }
            if component.config.cell.is_some()
                || component.config.binding == Some(Binding::InventoryDrop)
            {
                for (index, color) in [
                    component
                        .config
                        .valid_drop_fill
                        .unwrap_or([40, 110, 40, 145]),
                    component
                        .config
                        .invalid_drop_fill
                        .unwrap_or([145, 28, 28, 170]),
                ]
                .into_iter()
                .enumerate()
                {
                    component.state_art[index + 1] = Some(generated_frame(
                        "inventory-placement",
                        sprite([1, 1], color),
                    ));
                }
            }
            components.push(component);
        }
        if let Some(author) = &theme.author {
            eprintln!("HUD author: {author}");
        }
        eprintln!(
            "HUD {} from {} at {}%",
            theme.name,
            source.path().display(),
            scale
        );
        let mut paths = theme.cursors;
        if let Some(path) = theme.spell_cursor {
            paths.insert(CursorMode::Spell, path);
        }
        let mut cursors = BTreeMap::new();
        let mut cursor_arrow = None;
        for (mode, path) in paths {
            let first = resource(game, &mut files, &path, 0)?;
            let count = first.decoded.frame_count;
            if mode == CursorMode::Default {
                cursor_arrow = Some(first.decoded.frame.clone());
            }
            let mut clip = CursorClip::new(&path, &first);
            clip.push(first.decoded.frame)?;
            for i in 1..count {
                clip.push(resource(game, &mut files, &path, i)?.decoded.frame)?;
            }
            cursors.insert(mode, clip);
        }
        Ok(Self {
            cursors,
            cursor_arrow,
            unavailable_throw_art: None,
            cursor_started: Duration::ZERO,
            combat_text: theme
                .combat_text
                .map(|style| combat_text::TextFloats::load(style, source, game, &typography))
                .transpose()?,
            typography,
            messages: theme
                .messages
                .map(|s| messages::Window::load(s, game, help.as_ref().map(|t| &t.mes)))
                .transpose()?,
            cursor_frame: None,
            cursor_hidden: false,
            npc_gauges: None,
            party: Vec::new(),
            party_top: 0,
            party_slots: components
                .iter()
                .filter_map(|c| c.config.party_slot)
                .max()
                .map_or(0, |n| n + 1),
            party_hidden: false,
            party_selection: None,
            party_poison_image: theme
                .party_poison_image
                .map(|path| load_frame(game, &path, 0).map(Arc::new))
                .transpose()?,
            party_messages: theme
                .party_messages
                .map(|path| arcanum_rs::content::load_mes(game, &path).map(|m| m.mes))
                .transpose()?,
            components,
            font_profiles,
            placed: Vec::new(),
            size: (0, 0),
            scale,
            fit_viewport: theme.fit_viewport,
            hover: None,
            pressed: None,
            route_color: theme.route_color,
            selected_route_color: theme.selected_route_color,
            selected_action: None,
            active_action: None,
            unavailable_action: None,
            focus: None,
            map_view: None,
            map_labels: BTreeMap::new(),
            travel_available: false,
            combat: None,
            player_speed: None,
            effective_scale: 0,
            panel_band: Rect {
                x: 0,
                y: 0,
                w: 0,
                h: 0,
            },
            external_panel: None,
            shared_band: None,
            sheet: sheet::Sheet::default(),
            sheet_style: theme.sheet,
            health_percent: 100,
            poisoned: false,
            fatigue_percent: 100,
            fatigue_revision: None,
            rest_mode: None,
            fate_open: false,
            fate_flags: 0,
            rest_messages: theme
                .rest_messages
                .map(|path| arcanum_rs::content::load_mes(game, &path).map(|t| t.mes))
                .transpose()?,
            selector: None,
            selector_hidden: false,
            hover_deadline: None,
            clock_date_label: help.as_ref().and_then(|t| t.mes.get(23)).map(str::to_owned),
            clock_seconds: 0,
            clock_start_year: 1885,
            counter_kind: WeaponResource::Gold,
            hotkeys: Default::default(),
            college_levels: [0; 16],
            maintained: Vec::new(),
            spell_college: 0,
            loaded_college: None,
            inventory: InventoryPanel::default(),
            inventory_rebuilds: 0,
            layout_rebuilds: 0,
            journal: journal::Journal::default(),
            journal_style: theme.journal,
            written: None,
            written_styles: theme.written,
            dialogue_open: false,
            dialogue_layout: dialogue::DialogueLayout::default(),
            dialogue_available: [false; 5],
        })
    }

    pub fn reset_character(&mut self) {
        self.fate_open = false;
        self.hotkeys = Default::default();
        self.close_sheet();
        self.fatigue_revision = None;
        self.close_spells();
    }
    pub fn refresh_player_hud(&mut self, world: &InteractiveWorld) {
        self.sheet.level_up_notice = world.level_up_notice();
        self.journal.notice = world.logbook_notice();
        self.update_vitals(world);
        self.set_combat(world.combat_hud(self.player_speed));
    }

    fn update_vitals(&mut self, world: &InteractiveWorld) {
        if self.fatigue_revision == Some(world.inventory_revision()) {
            return;
        }
        self.fatigue_revision = Some(world.inventory_revision());
        let (kind, quantity) = world.weapon_counter();
        self.counter_kind = kind;
        self.set_label(Binding::WeaponCounter, &format!("{quantity:06}"));
        let stats = world.character_statistics();
        self.fate_flags = world.fate_flags();
        if stats.current_health <= 0 {
            self.show_fate(false);
        }
        self.set_label(Binding::FateValue, &format!("{:02}", stats.base[20]));
        self.player_speed = stats.speed;
        self.poisoned = stats.poison_level > 0;
        let poison = if self.poisoned {
            format!("{:03}", stats.poison_level)
        } else {
            String::new()
        };
        self.set_label(Binding::PoisonValue, &poison);
        let (current, maximum) = (stats.current_fatigue, stats.max_fatigue);
        self.health_percent = (stats.current_health.saturating_mul(100) / stats.max_health.max(1))
            .clamp(0, 100) as u32;
        self.set_label(
            Binding::HealthValue,
            &format!("{:03}", stats.current_health),
        );
        self.fatigue_percent = if maximum <= 0 {
            0
        } else {
            (current.saturating_mul(100) / maximum).clamp(0, 100) as u32
        };
        self.set_label(Binding::FatigueValue, &format!("{current:03}"));
    }
    pub fn choose_college(&mut self, i: usize) {
        if self.college_levels.get(i).is_some_and(|&n| n > 0) {
            self.spell_college = i;
            self.clear_layout();
        }
    }
    pub(super) fn refresh_party(
        &mut self,
        reader: &mut arcanum_rs::content::world::InventoryReader,
        world: &InteractiveWorld,
    ) {
        if self.party_messages.is_none() && !self.sheet.open {
            return;
        }
        let next = reader.party_portraits(world);
        let old_top = self.party_top;
        self.party_top = self
            .party_top
            .min(next.len().saturating_sub(self.party_slots));
        if next == self.party && old_top == self.party_top {
            return;
        }
        let changed = self.party.len() != next.len()
            || self.party.iter().zip(&next).any(|(a, b)| a.id != b.id);
        for c in &mut self.components {
            if c.config.party_portrait
                && let Some(slot) = c.config.party_slot
                && let Some(f) = next.get(self.party_top + slot)
                && self.party.get(old_top + slot).is_none_or(|old| {
                    (old.portrait, old.interface_icon) != (f.portrait, f.interface_icon)
                })
                && let Ok(frame) = reader.party_portrait_frame(world, f)
            {
                c.art = frame;
            }
        }
        self.party = next;
        if changed {
            self.party_selection = None;
            self.clear_layout();
        }
    }
    pub(super) fn party_actor(&self, index: usize) -> Option<&str> {
        Some(&self.party.get(self.party_top + index)?.id)
    }
    pub(super) fn navigate_party(&mut self, action: Action) {
        match action {
            Action::PartyShow => self.party_hidden = false,
            Action::PartyHide => self.party_hidden = true,
            Action::PartyPrevious => self.party_top = self.party_top.saturating_sub(1),
            Action::PartyNext => {
                self.party_top =
                    (self.party_top + 1).min(self.party.len().saturating_sub(self.party_slots))
            }
            _ => return,
        }
        // The following presentation pass reloads the visible portrait bindings from the frame cache.
        self.party.clear();
        self.party_selection = None;
        self.clear_layout();
    }
    pub(super) fn party_slot_menu(&mut self, index: usize) {
        let Some(member) = self.party.get(self.party_top + index) else {
            return;
        };
        self.party_selection = Some(member.id.clone());
        let origin = self
            .components
            .iter()
            .find(|c| c.config.action == Some(Action::PartySlot(index)))
            .map(|c| (c.config.offset, c.config.size));
        for i in 0..self.components.len() {
            let c = &mut self.components[i];
            if c.config.party_menu
                && let Some((offset, size)) = origin
            {
                c.config.offset = [offset[0] + size[0] as i32, offset[1]];
            }
            if let Some(row) = c.config.party_label {
                let label = self
                    .party_messages
                    .as_ref()
                    .and_then(|m| m.get(row as i32))
                    .unwrap_or("")
                    .to_owned();
                self.write_label(i, &label);
            }
        }
        self.clear_layout();
    }
    pub(super) fn close_party_menu(&mut self) -> Option<String> {
        let prev = self.party_selection.take();
        if prev.is_some() {
            self.clear_layout();
        }
        prev
    }

    pub fn refresh_spellbook(
        &mut self,
        reader: &mut arcanum_rs::content::world::InventoryReader,
        world: &InteractiveWorld,
    ) {
        if !self
            .maintained
            .iter()
            .copied()
            .eq(world.maintained_spells())
        {
            self.maintained = world.maintained_spells().collect();
            if let Some(style) = &self.sheet_style {
                let rules = world.progression_rules();
                for component in &mut self.components {
                    let Some((slot, id)) = component
                        .config
                        .maintained_slot
                        .and_then(|n| Some((n, *self.maintained.get(n)?)))
                    else {
                        continue;
                    };
                    let art = style.spell_icon_bases[id / 5] + 1 + (id % 5) as i32;
                    component.config.action = Some(Action::DismissSpell(slot));
                    component.config.hover_message = Some(format!("End {}", rules.spells[id].name));
                    if let Some(path) = rules.interface.get(&art)
                        && let Ok(frame) = reader.sheet_art(path, 0)
                    {
                        component.art = frame
                    }
                }
            }
            self.clear_layout();
        }
        let levels = world.college_levels();
        if levels != self.college_levels {
            self.college_levels = levels;
            if levels[self.spell_college] == 0 {
                self.spell_college = levels.iter().position(|&n| n > 0).unwrap_or(0);
            }
            self.loaded_college = None;
            self.clear_layout();
        }
        if self.selector != Some(controls::Selector::Spells)
            || self.loaded_college == Some(self.spell_college)
        {
            return;
        }
        let Some(style) = &self.sheet_style else {
            return;
        };
        let rules = world.progression_rules();
        for c in &mut self.components {
            if let Some(Action::SpellCollege(index)) = c.config.action {
                c.config.hover_message = rules.colleges.get(index).cloned();
            }
            let Some(row) = c
                .config
                .spell_slot
                .filter(|&r| r < levels[self.spell_college] as usize)
            else {
                continue;
            };
            let id = self.spell_college * 5 + row;
            c.config.action = Some(Action::CastSpell(id));
            c.config.hover_message = rules.spells.get(id).map(|s| s.name.clone());
            let art = style.spell_icon_bases[self.spell_college] + 1 + row as i32;
            if let Some(path) = rules.interface.get(&art) {
                c.art = reader
                    .sheet_art(path, 0)
                    .unwrap_or_else(|_| generated_frame("empty", sprite([1, 1], [0; 4])));
            }
        }
        self.loaded_college = Some(self.spell_college);
    }
    pub fn layout(&mut self, size: (u32, u32)) {
        self.layout_group(size, None, None);
    }

    pub(super) fn panel_size(&self) -> [u32; 2] {
        let mut size = [1, 1];
        for c in self
            .components
            .iter()
            .filter(|c| c.parent.is_none() && !c.config.hidden)
        {
            for (axis, side) in size.iter_mut().enumerate() {
                *side = (*side).max(c.config.size[axis] + 2 * c.config.offset[axis].unsigned_abs());
            }
        }
        if let Some(fit) = self.fit_viewport {
            size[0] = size[0].max(fit[0]);
        }
        size
    }

    pub(super) fn layout_with_panel(&mut self, size: (u32, u32), panel: [u32; 2]) -> (Rect, u32) {
        if self.external_panel.is_none() {
            // The modal panel takes over the Classic message window. The next
            // gameplay redraw derives these transient fields from the world again.
            self.cancel_press();
            self.hover(None);
            self.item_examination(None);
            self.npc_examination(None);
            self.clear_message();
            self.object_context(None);
            self.set_label(Binding::NpcContext, "");
        }
        self.layout_group(size, Some(panel), None);
        (self.panel_band, self.effective_scale)
    }

    pub(super) fn layout_group(
        &mut self,
        size: (u32, u32),
        external_panel: Option<[u32; 2]>,
        shared_band: Option<(Rect, u32)>,
    ) {
        if size == self.size
            && self.external_panel == external_panel
            && self.shared_band == shared_band
        {
            return;
        }
        self.size = size;
        self.layout_rebuilds += 1;
        self.external_panel = external_panel;
        self.shared_band = shared_band;
        self.placed.clear();
        let viewport = shared_band.map(|(rect, _)| rect).unwrap_or(Rect {
            x: 0,
            y: 0,
            w: size.0,
            h: size.1,
        });
        let panel = self.inventory.view();
        let mut top = 0;
        let mut bottom = 0;
        let mut turn_bottom = 0;
        let show_turn = self.combat.is_some()
            && self.visible_selector() != Some(controls::Selector::Spells)
            && panel.is_none()
            && !self.sheet.open
            && !self.journal_open()
            && self.written.is_none()
            && !self.dialogue_open
            && external_panel.is_none();
        let [mut widest, mut middle] = external_panel.unwrap_or([1, 0]);
        if self.dialogue_open {
            let dialogue_height = self
                .components
                .iter()
                .filter(|c| c.parent.is_none() && c.config.dialogue_only && !c.config.hidden)
                .map(|c| {
                    widest = widest.max(c.config.size[0]);
                    c.config.size[1]
                })
                .sum();
            middle = middle.max(dialogue_height);
        }
        for c in self
            .components
            .iter()
            .filter(|c| c.parent.is_none() && !c.config.hidden && !c.config.dialogue_only)
        {
            let e = &c.config;
            if e.party_slot.is_some()
                || e.party_menu
                || matches!(
                    e.action,
                    Some(
                        Action::PartyShow
                            | Action::PartyHide
                            | Action::PartyPrevious
                            | Action::PartyNext
                    )
                )
            {
                continue;
            }
            if e.fate_panel {
                if self.fate_open {
                    middle = middle.max(e.size[1]);
                }
                continue;
            }
            if e.rest_panel {
                if self.rest_mode.is_some() {
                    middle = middle.max(e.size[1]);
                }
                continue;
            }
            if e.turn_panel {
                if show_turn {
                    widest = widest.max(e.size[0]);
                    turn_bottom = turn_bottom.max(e.size[1].saturating_add_signed(-e.offset[1]));
                }
                continue;
            }
            if e.inventory_panel {
                // Reserve the full gameplay layout even while inventory is closed.
                middle = middle.max(e.size[1]);
                widest = widest.max(e.size[0]);
                continue;
            }
            if e.sheet_panel {
                if self.sheet.open {
                    middle = middle.max(e.size[1]);
                    widest = widest.max(e.size[0]);
                }
                continue;
            }
            if e.journal_panel || e.written_panel {
                if (e.journal_panel && self.journal_open())
                    || (e.written_panel && self.written.is_some())
                {
                    middle = middle.max(e.size[1]);
                    widest = widest.max(e.size[0]);
                }
                continue;
            }
            widest = widest.max(e.size[0]);
            match e.anchor {
                Anchor::Top | Anchor::TopLeft | Anchor::TopRight => {
                    top = top.max(e.size[1].saturating_add_signed(e.offset[1]));
                }
                Anchor::Bottom | Anchor::BottomLeft | Anchor::BottomRight => {
                    bottom = bottom.max(e.size[1].saturating_add_signed(-e.offset[1]));
                }
                _ => {}
            }
        }
        let fit = self.fit_viewport.map_or(u32::MAX, |[width, height]| {
            (size.0.saturating_mul(100) / width).min(size.1.saturating_mul(100) / height)
        });
        let scale = shared_band.map(|(_, scale)| scale).unwrap_or_else(|| {
            u32::from(self.scale)
                .min(size.0.saturating_mul(100) / widest)
                .min(size.1.saturating_mul(100) / (top + (bottom + middle).max(turn_bottom)).max(1))
                .min(fit)
        });
        if self.effective_scale != scale && scale > 0 {
            self.effective_scale = scale;
            for component in &mut self.components {
                if component.text.as_ref().is_some_and(Text::scalable) {
                    if let Some(label) = &mut component.label {
                        label.raster_slice = None;
                        if label.fits_line(&component.config) {
                            let mut text =
                                label.fitted_text(&component.config, &mut self.typography, scale);
                            text.font.color = component.text.as_ref().unwrap().font.color;
                            component.text = Some(text);
                        }
                    }
                    if component.text.as_ref().is_some_and(|t| t.glyphs.len() != 0) {
                        component.repaint_label(scale);
                    }
                }
            }
            self.rescale_written(scale);
            self.hotkeys
                .rescale_badges(&self.components, &mut self.typography, scale);
        }
        self.effective_scale = scale;
        self.panel_band = Rect {
            w: 0,
            h: 0,
            ..viewport
        };
        if scale == 0 {
            return;
        }
        self.rescale_journal();
        let top = top * scale / 100;
        let bottom = bottom.max(turn_bottom) * scale / 100;
        let band = Rect {
            y: viewport.y + top as i32,
            h: viewport.h.saturating_sub(top + bottom),
            ..viewport
        };
        self.panel_band = band;
        let mut bounds = Vec::with_capacity(self.components.len());
        for component in &self.components {
            let parent = component.parent.map_or_else(
                || {
                    let area = if component.config.fate_panel
                        || component.config.rest_panel
                        || component.config.sheet_panel
                        || component.config.inventory_panel
                        || component.config.dialogue_only
                        || component.config.journal_panel
                        || component.config.written_panel
                    {
                        band
                    } else {
                        viewport
                    };
                    Some((area, area))
                },
                |id| bounds[id],
            );
            let placement = parent.and_then(|(parent, clip)| {
                let nav=matches!(component.config.action,Some(Action::PartyShow|Action::PartyHide|Action::PartyPrevious|Action::PartyNext));
                if (component.config.party_slot.is_some() || component.config.party_menu || nav)
                    && (self.dialogue_open || panel.is_some() || self.sheet.open || self.journal_open() || self.written.is_some() || self.rest_mode.is_some() || external_panel.is_some()
                        || self.party.is_empty()
                        || match component.config.action {
                            Some(Action::PartyHide)=>self.party_hidden,
                            Some(Action::PartyShow)=>!self.party_hidden,
                            Some(Action::PartyPrevious)=>self.party_hidden || self.party_top==0,
                            Some(Action::PartyNext)=>self.party_hidden || self.party_top+self.party_slots>=self.party.len(),
                            _=>self.party_hidden,
                        }
                        || component.config.party_slot.is_some_and(|i|i+self.party_top>=self.party.len()) || component.config.party_menu && self.party_selection.is_none())
                    || (component.config.fate_panel && (!self.fate_open || self.dialogue_open || panel.is_some() || self.sheet.open || self.journal_open() || self.written.is_some()))
                    || (component.config.rest_panel && self.rest_mode.is_none())
                    || (self.rest_mode.is_some_and(|m|m.waiting()) && (component.config.rest_label==Some(7) || component.config.action==Some(Action::Rest(7))))
                    || component.config.turn_panel && !show_turn
                    || !self.sheet.visible(&component.config)
                    || self.map_view.is_some_and(|mode| {
                        !component.config.map_views.is_empty()
                            && !component.config.map_views.contains(&mode)
                    })
                    || (component.config.spell_panel && self.visible_selector() != Some(controls::Selector::Spells))
                    || (component.config.skill_panel && self.visible_selector() != Some(controls::Selector::Skills))
                    || component
                        .config
                        .required_conveyance
                        .is_some_and(|n| n > self.college_levels[0])
                    || matches!(component.config.action,Some(Action::SpellCollege(i)) if self.college_levels.get(i).copied().unwrap_or(0)==0)
                    || component.config.spell_slot.is_some_and(|r|r>=self.college_levels[self.spell_college] as usize)
                    || component.config.maintained_slot.is_some_and(|i|i>=self.maintained.len())
                    || component.config.hidden
                    || !self.inventory_component_visible(&component.config)
                    || (component.config.dialogue_only && !self.dialogue_open)
                    || (component.config.journal_panel && !self.journal_open())
                    || (component.config.written_panel && self.written.is_none())
                    || !self.written_action_visible(component.config.action)
                    || (matches!(component.config.binding, Some(Binding::NpcContext | Binding::NpcName | Binding::NpcDetail | Binding::NpcDead | Binding::NpcLevel | Binding::NpcCombatHint | Binding::NpcTarget | Binding::NpcChance | Binding::NpcPenaltyChance | Binding::ObjectPortrait | Binding::ObjectContext | Binding::ObjectLock | Binding::ObjectHp))
                        && (panel.is_some() || self.visible_selector().is_some()))
                    || (self.dialogue_open
                        && component.config.binding == Some(Binding::InventoryHover))
                    || (component.config.inventory_panel && panel.is_none())
                    || (component.config.binding == Some(Binding::QuantityPanel) && !self.barter_quantity())
                    || (!component.config.inventory_views.is_empty()
                        && panel
                            .is_none_or(|view| !component.config.inventory_views.contains(&view)))
                    || component
                        .config
                        .travel_available
                        .is_some_and(|available| available != self.travel_available)
                    || component.config.binding.is_some_and(Binding::is_marker)
                {
                    return None;
                }
                let mut rect = if let Some(part) = component.config.scheme_thumb {
                    self.sheet.thumb_part(part, parent, scale)?
                } else {
                    layout_rect(&component.config, parent, scale)
                };
                if let Some(travel) = component.config.aptitude_travel {
                    rect.y -=
                        (i64::from(self.sheet.aptitude) * i64::from(travel) * i64::from(scale)
                            / 10000) as i32;
                }
                Some((rect, rect.intersect(clip)?))
            });
            bounds.push(placement);
            self.placed.push(placement.map(|(rect, clip)| Placement {
                full: rect,
                scale,
                rect: clip,
                live_asset: None,
            }));
        }
    }

    pub(super) fn diagnostics(&self) -> serde_json::Value {
        let control = |index: Option<usize>| {
            index.and_then(|index| {
                self.components
                    .get(index)
                    .map(|component| component.config.id.as_str())
            })
        };
        let images: std::collections::BTreeSet<_> = self
            .components
            .iter()
            .filter_map(|component| component.config.image.as_deref())
            .collect();
        let label = |binding| {
            self.bound(binding)
                .and_then(|index| self.components[index].label.as_ref())
                .map(|label| label.value.as_str())
        };
        let responses: Vec<_> = self.components.iter().zip(&self.placed).filter_map(|(c,p)| {
            let index = c.config.response?;
            let p = p.as_ref()?.rect;
            Some(serde_json::json!({"index":index,"bounds":[p.x,p.y,p.w,p.h],"available":self.dialogue_available[index]}))
        }).collect();
        let spell_controls: BTreeMap<_, _> = self
            .components
            .iter()
            .zip(&self.placed)
            .filter(|(c, _)| {
                matches!(
                    c.config.action,
                    Some(
                        Action::ToggleSpells
                            | Action::CastCantrip
                            | Action::CastSpell(_)
                            | Action::SpellCollege(_)
                            | Action::DismissSpell(_)
                    )
                )
            })
            .filter_map(|(c, p)| {
                let r = p.as_ref()?.rect;
                Some((&c.config.id, [r.x, r.y, r.w as i32, r.h as i32]))
            })
            .collect();
        let party_controls: BTreeMap<_, _> = self
            .components
            .iter()
            .zip(&self.placed)
            .filter(|(c, _)| {
                matches!(
                    c.config.action,
                    Some(
                        Action::PartyHide
                            | Action::PartyShow
                            | Action::PartyPrevious
                            | Action::PartyNext
                            | Action::PartySlot(_)
                            | Action::PartyCommand(_)
                    )
                )
            })
            .filter_map(|(c, p)| {
                let r = p.as_ref()?.rect;
                Some((&c.config.id, [r.x, r.y, r.w as i32, r.h as i32]))
            })
            .collect();
        let rest: BTreeMap<_, _> = self
            .components
            .iter()
            .zip(&self.placed)
            .filter(|(c, _)| {
                matches!(c.config.action, Some(Action::Rest(_) | Action::ToggleRest))
                    || c.config.binding == Some(Binding::GameClock)
            })
            .filter_map(|(c, p)| {
                let r = p.as_ref()?.rect;
                Some((&c.config.id, [r.x, r.y, r.w as i32, r.h as i32]))
            })
            .collect();
        let clock_sample = self
            .bound(Binding::GameClock)
            .and_then(|i| self.components[i].clock.as_ref()?.sample)
            .map(|(x, phase)| serde_json::json!({"strip_x":x,"moon_phase":phase}));
        serde_json::json!({"clock_sample":clock_sample,"rest_controls":rest,"rest_mode":self.rest_mode,"character_sheet":self.sheet_diagnostic(),"spell_controls":spell_controls,"spell_panel":self.visible_selector()==Some(controls::Selector::Spells),"skill_panel":self.visible_selector()==Some(controls::Selector::Skills),"hud_help":self.help_visible().then(||label(Binding::FeedbackText)),"weapon_counter":label(Binding::WeaponCounter),"journal":self.journal_diagnostic(),"written":self.written.as_ref().map(written::Panel::diagnostic),"context_message":label(Binding::InventoryHover),
            "party":self.party,"party_controls":party_controls,"party_first":self.party_top,"party_hidden":self.party_hidden,"party_menu":self.party_selection,"npc_context":label(Binding::NpcContext),"npc_gauges":self.npc_gauges,"cursor":self.cursor_diagnostic(),"spell_cursor_frame":self.cursor_frame.filter(|(mode,_)| *mode==CursorMode::Spell).map(|(_,i)| i),"dialogue_responses":responses,"dialogue_scroll":self.dialogue_layout.diagnostics(),
            "npc_name":label(Binding::NpcName),"npc_detail":label(Binding::NpcDetail),"npc_dead":label(Binding::NpcDead),"npc_level":label(Binding::NpcLevel),
            "map_status":label(Binding::MapStatus),"scale_percent":self.scale,"effective_scale_percent":self.effective_scale,"inventory":self.inventory_diagnostics(),"fonts":self.font_profiles,"typography":self.typography.diagnostic(),"image_references":images,
            "focused":control(self.focus),"hovered":control(self.hover),"pressed":control(self.pressed)})
    }

    pub(super) fn scale(&self) -> u16 {
        self.scale
    }

    pub(super) fn set_scale(&mut self, scale: u16) {
        if self.scale != scale {
            self.scale = scale.clamp(50, 300);
            self.clear_layout();
        }
    }

    pub(super) fn play_cursor_mode(
        &self,
        world: &InteractiveWorld,
        point: Option<(u32, u32)>,
        modal: bool,
    ) -> CursorMode {
        if modal
            || (self.inventory_open()
                && !(world.selected_spell().is_some() && world.selecting_spell_item()))
            || self.sheet_open()
            || self.journal_open()
            || self.written_open()
            || world.conversation().is_some()
        {
            CursorMode::Default
        } else if world.selected_spell().is_some() {
            CursorMode::Spell
        } else if let Some(item) = world.targeted_item() {
            if let Some(art) = item.throw_art {
                CursorMode::Throw(art)
            } else if item.use_target && point.is_some_and(|p| self.hit(p) == Hit::World) {
                CursorMode::Skill
            } else if item.complexity > 0 {
                CursorMode::Spell
            } else {
                // The installed executable also uses ART 620 for neutral
                // targeted items (0x571BE7). CE tests strictly negative.
                CursorMode::Technology
            }
        } else if world.selecting_skill() {
            CursorMode::Skill
        } else if point.is_some_and(|p| self.hit(p) == Hit::World) && world.hover_attack_cursor() {
            CursorMode::Combat
        } else {
            CursorMode::Default
        }
    }

    pub(super) fn update_cursor(
        &mut self,
        window: &Window,
        event_loop: &ActiveEventLoop,
        mode: CursorMode,
        now: Duration,
    ) {
        let dragging = self.inventory_cursor().is_some() || self.hotkeys.drag.is_some();
        if self.cursor_hidden != dragging {
            window.set_cursor_visible(!dragging);
            self.cursor_hidden = dragging;
        }
        if let Some(clip) = self.cursors.get_mut(&mode) {
            clip.handles.extend(
                clip.sources
                    .drain(..)
                    .map(|s| event_loop.create_custom_cursor(s)),
            );
            if self.cursor_frame.is_none_or(|(last, _)| last != mode) {
                self.cursor_started = now;
            }
            let i = clip.frame_at(now.saturating_sub(self.cursor_started));
            if self.cursor_frame != Some((mode, i)) {
                window.set_cursor(clip.handles[i].clone());
                self.cursor_frame = Some((mode, i));
            }
        } else if self.cursor_frame.take().is_some() {
            window.set_cursor(winit::window::CursorIcon::Default);
        }
    }
    pub(super) fn cursor_delay(&self) -> Option<Duration> {
        let clip = self.cursors.get(&self.cursor_frame?.0)?;
        (clip.handles.len() > 1).then_some(clip.period)
    }
    fn cursor_diagnostic(&self) -> Option<serde_json::Value> {
        if let Some((asset, grab)) = self.inventory_cursor() {
            return Some(
                serde_json::json!({"mode":"inventory_item","asset":asset,"grab_pixels":grab}),
            );
        }
        let (mode, frame) = self.cursor_frame?;
        let clip = &self.cursors[&mode];
        if let CursorMode::Throw(art) = mode {
            return Some(
                serde_json::json!({"mode":"throw","inventory_art":art,"frame":frame,
                "asset":clip.path,"winner":clip.winner,"hotspot":clip.hotspots[frame]}),
            );
        }
        Some(
            serde_json::json!({"mode":mode,"frame":frame,"asset":clip.path,"winner":clip.winner,"hotspot":clip.hotspots[frame]}),
        )
    }
    pub(super) fn npc_examination(&mut self, npc: Option<&NpcExamination>) -> Option<String> {
        self.set_npc_gauges(npc.and_then(|n| n.vitals));
        self.set_label(Binding::NpcName, npc.map_or("", |n| &n.name));
        self.set_label(
            Binding::NpcDetail,
            npc.filter(|n| !n.dead).map_or("", |n| &n.detail),
        );
        self.set_label(
            Binding::NpcDead,
            npc.filter(|n| n.dead).map_or("", |n| &n.detail),
        );
        self.set_label(Binding::NpcLevel, npc.map_or("", |n| &n.level));
        let hint = self.target_message(npc.and_then(|n| n.combat_hint));
        let npc = npc?;
        if let Some(icon) = &npc.icon {
            self.set_lens_asset(Binding::ObjectPortrait, icon.clone());
        }
        // Packages with only the original context binding still receive the complete message.
        Some(if self.bound(Binding::NpcName).is_some() {
            String::new()
        } else {
            [&npc.name, &npc.detail, &npc.level, hint.as_str()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
        })
    }

    fn set_npc_gauges(&mut self, gauges: Option<arcanum_rs::content::world::HoveredVitals>) {
        self.npc_gauges = gauges.map(|g| (g.percent, g.poisoned));
        if let Some(g) = gauges {
            for (i, binding) in [Binding::NpcHpText, Binding::NpcFtText]
                .into_iter()
                .enumerate()
            {
                let label = if g.allied {
                    format!("{}/{}", g.values[2 * i], g.values[2 * i + 1])
                } else {
                    format!("{}%", g.percent[i])
                };
                self.set_label(binding, &label);
            }
        }
    }
    fn set_combat(&mut self, combat: Option<CombatHud>) {
        if self.combat == combat {
            return;
        }
        if self.combat.is_some() != combat.is_some() {
            self.clear_layout();
        }
        self.combat = combat;
        let label = match combat {
            None => String::new(),
            Some(CombatHud::Waiting) => "0 AP (waiting)".into(),
            Some(state) => format!("{} AP", state.player_ap()),
        };
        self.set_label(Binding::ActionPointsValue, &label);
    }
    pub(super) fn set_travel_available(&mut self, available: bool) -> bool {
        if self.travel_available == available {
            return false;
        }
        self.travel_available = available;
        self.clear_layout();
        true
    }

    pub(super) fn set_map_view(&mut self, mode: MapView) {
        if self.map_view != Some(mode) {
            self.map_view = Some(mode);
            self.clear_layout();
        }
    }

    pub(super) fn lens_size(&self) -> Option<[u32; 2]> {
        Some(
            self.components[self.bound(Binding::PlayerLens)?]
                .config
                .size,
        )
    }

    pub(super) fn set_lens_asset(&mut self, binding: Binding, frame: Arc<LoadedFrame>) {
        if let Some(index) = self.placed_bound(binding)
            && let Some(Some(place)) = self.placed.get_mut(index)
        {
            place.live_asset = Some(frame);
        }
    }

    pub(super) fn object_context(&mut self, object: Option<&Examination>) -> Option<String> {
        self.set_label(Binding::ObjectContext, object.map_or("", |o| &o.name));
        self.set_label(Binding::ObjectLock, object.map_or("", |o| &o.lock));
        self.set_label(Binding::ObjectHp, object.map_or("", |o| &o.hp));
        if let Some(i) = self.placed_bound(Binding::ObjectPortrait)
            && let Some(place) = &mut self.placed[i]
        {
            place.live_asset = object.and_then(|o| o.icon.clone());
        }
        let object = object?;
        if self.bound(Binding::ObjectContext).is_some() {
            return Some(String::new());
        }
        Some(
            [&object.name, &object.lock, &object.hp]
                .into_iter()
                .map(String::as_str)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    pub(super) fn item_examination(
        &mut self,
        item: Option<&arcanum_rs::content::world::ItemExamination>,
    ) {
        use Binding::*;
        let name = item.map(|i| {
            if i.hexed {
                ItemHexedName
            } else if i.magickal {
                ItemMagicName
            } else {
                ItemName
            }
        });
        let active = name.unwrap_or(ItemName);
        for binding in [ItemName, ItemMagicName, ItemHexedName] {
            if binding != active {
                self.set_label(binding, "");
            }
        }
        self.set_label(ItemProperties, item.map_or("", |i| &i.properties));
        for (left, right, values) in [
            (active, ItemSpeed, item.map(|i| (&i.name, &i.speed))),
            (ItemPower, ItemUses, item.map(|i| (&i.power, &i.uses))),
            (
                ItemWeight,
                ItemCondition,
                item.map(|i| (&i.weight, &i.condition)),
            ),
        ] {
            let (a, b) = values.map_or(("", ""), |(a, b)| (a.as_str(), b.as_str()));
            self.examination_row([(left, a), (right, b)]);
        }
        if let Some(index) = self.placed_bound(ItemPortrait)
            && let Some(place) = &mut self.placed[index]
        {
            place.live_asset = item.and_then(|i| i.icon.clone());
        }
    }

    fn examination_row(&mut self, fields: [(Binding, &str); 2]) {
        let [(left, a), (right, b)] = fields;
        let mut limits = [None, None];
        if let (Some(i), Some(j)) = (self.bound(left), self.bound(right)) {
            let (left, right) = (&self.components[i], &self.components[j]);
            if let (Some(l), Some(r)) = (&left.label, &right.label) {
                if l.value == a && r.value == b {
                    return;
                }
                // Classic prints two opposing labels in the same authored rectangle.
                // External themes may place them independently.
                if !a.is_empty()
                    && !b.is_empty()
                    && (l.outline.is_some() || r.outline.is_some())
                    && left.config.parent == right.config.parent
                    && left.config.anchor == right.config.anchor
                    && left.config.offset == right.config.offset
                    && left.config.size == right.config.size
                    && matches!(
                        (left.config.align, right.config.align),
                        (Align::Left, Align::Right)
                    )
                {
                    let width = left.config.size[0].saturating_sub(1);
                    let extent = |label: &Label, value| {
                        label
                            .text(value)
                            .lines(u32::MAX, false, 100)
                            .next()
                            .map_or(0, |line| line.width)
                    };
                    let (lw, rw) = (extent(l, a), extent(r, b));
                    if lw + rw > width {
                        let reserve = if r.outline.is_none() {
                            rw.min(width)
                        } else if l.outline.is_none() {
                            width.saturating_sub(lw)
                        } else {
                            width * rw / (lw + rw)
                        };
                        limits = [Some(width - reserve), Some(reserve)];
                    }
                }
            }
        }
        for ((binding, value), limit) in fields.into_iter().zip(limits) {
            if let Some(i) = self.bound(binding) {
                self.write_label_layout(i, value, None, limit, None);
            }
        }
    }

    pub(super) fn item_context_text(
        &self,
        item: &arcanum_rs::content::world::ItemExamination,
    ) -> String {
        if self.bound(Binding::ItemName).is_some() {
            String::new()
        } else {
            format!("{}\n{}", item.name, item.detail())
        }
    }

    pub(super) fn has_canvas(&self) -> bool {
        self.bound(Binding::MapCanvas)
            .is_some_and(|index| !self.components[index].config.hidden)
    }

    pub(super) fn clear_layout(&mut self) {
        self.placed.clear();
        self.size = (0, 0);
    }

    fn bound(&self, binding: Binding) -> Option<usize> {
        self.components
            .iter()
            .position(|c| c.config.binding == Some(binding))
    }

    fn placed_bound(&self, binding: Binding) -> Option<usize> {
        self.components.iter().enumerate().position(|(index, c)| {
            c.config.binding == Some(binding) && self.placed.get(index).is_some_and(Option::is_some)
        })
    }

    pub(super) fn native_size(&self, binding: Binding) -> Option<[u32; 2]> {
        Some(self.components[self.placed_bound(binding)?].config.size)
    }

    pub(super) fn bounds(&self, binding: Binding) -> Option<(Rect, u32)> {
        let place = self.placed.get(self.placed_bound(binding)?)?.as_ref()?;
        Some((place.rect, place.scale))
    }

    pub(super) fn route_color(&self, selected: bool) -> Option<[u8; 4]> {
        if selected {
            self.selected_route_color.or(self.route_color)
        } else {
            self.route_color
        }
    }

    pub(super) fn marker(&self, binding: Binding) -> Option<&SpriteFrame> {
        Some(&self.components[self.bound(binding)?].base)
    }

    pub(super) fn set_canvas(&mut self, frame: SpriteFrame) {
        if let Some(index) = self.bound(Binding::MapCanvas) {
            self.components[index].art = generated_frame(&self.components[index].config.id, frame);
        }
    }

    pub(super) fn has_rest(&self) -> bool {
        self.components.iter().any(|c| c.config.rest_panel)
    }
    pub(super) fn show_fate(&mut self, open: bool) {
        let open = open && self.components.iter().any(|c| c.config.fate_panel);
        if self.fate_open != open {
            self.fate_open = open;
            self.clear_layout();
            self.cancel_press();
            self.focus = None;
        }
    }
    pub(super) fn rest_mode(&self) -> Option<arcanum_rs::content::world::RestMode> {
        self.rest_mode
    }
    pub(super) fn rest_open(&self) -> bool {
        self.rest_mode.is_some()
    }

    pub(super) fn show_rest(&mut self, mode: Option<arcanum_rs::content::world::RestMode>) {
        self.rest_mode = mode;
        if let Some(mode) = mode {
            for i in 0..self.components.len() {
                if let Some(row) = self.components[i].config.rest_label {
                    let key = row as i32 + if mode.waiting() { 12 } else { 0 };
                    let label = self
                        .rest_messages
                        .as_ref()
                        .and_then(|m| m.get(key))
                        .unwrap_or("")
                        .to_owned();
                    self.write_label(i, &label);
                }
            }
        }
        self.focus = None;
        self.cancel_press();
        self.clear_layout();
    }

    pub(super) fn set_game_time(&mut self, seconds: u64) -> bool {
        if self.clock_seconds == seconds {
            return false;
        }
        self.clock_seconds = seconds;
        let Some(index) = self.bound(Binding::GameClock) else {
            return false;
        };
        let feedback = self
            .visible_clock_label()
            .map(|label| self.clock_feedback(label));
        if let Some(text) = &feedback {
            self.set_label(Binding::FeedbackText, text);
        }
        let component = &mut self.components[index];
        let Some(clock) = &mut component.clock else {
            return feedback.is_some();
        };
        if !clock.paint(
            &mut component.base,
            seconds,
            component.config.fill.unwrap_or([0; 4]),
        ) {
            return feedback.is_some();
        }
        component.art = native_art(component, &component.base, None);
        true
    }

    pub(super) fn set_label(&mut self, binding: Binding, value: &str) {
        if let Some(index) = self.bound(binding) {
            self.write_label(index, value);
        }
    }

    pub(super) fn set_map_feedback(&mut self, value: &str, location_description: bool) -> bool {
        let Some(index) = self.placed_bound(Binding::InventoryHover) else {
            return false;
        };
        // Use the package's black message frame if it has one. The same label
        // still owns the message during hover, rejection and dismissal.
        let centered_in = (location_description
            && self.components[index].config.center_map_descriptions)
            .then(|| {
                let component = self.placed_bound(Binding::FeedbackPanel).unwrap_or(index);
                LabelFrame {
                    component,
                    size: self.components[component].config.size,
                }
            });
        self.write_label_layout(index, value, None, None, centered_in);
        true
    }

    fn write_label(&mut self, index: usize, value: &str) {
        self.write_label_colored(index, value, None);
    }

    fn write_label_colored(&mut self, index: usize, value: &str, color: Option<Color>) {
        self.write_label_layout(index, value, color, None, None);
    }

    fn write_label_layout(
        &mut self,
        index: usize,
        value: &str,
        color: Option<Color>,
        width: Option<u32>,
        centered_in: Option<LabelFrame>,
    ) {
        let component = &mut self.components[index];
        if let Some(label) = &mut component.label
            && (label.value != value
                || label.available_width != width
                || label.centered_in != centered_in
                || component
                    .text
                    .as_ref()
                    .is_some_and(|t| t.font.color != color.unwrap_or(label.font.color)))
        {
            label.value = value.into();
            label.available_width = width;
            label.centered_in = centered_in;
            label.raster_slice = None;
            let mut text = if component.config.binding == Some(Binding::DialogueText)
                || component.config.response.is_some()
            {
                label.dialogue_text(value)
            } else if label.fits_line(&component.config) {
                label.fitted_text(
                    &component.config,
                    &mut self.typography,
                    self.effective_scale,
                )
            } else if component.config.wrap
                && label.outline.is_some()
                && (matches!(
                    component.config.binding,
                    Some(Binding::MessageDetail | Binding::SpellDescription)
                ) || matches!(
                    component.config.sheet_value,
                    Some(sheet::Value::Description)
                ))
            {
                // Fit the whole description inside the original panel bounds
                // when a replacement face wraps onto additional lines.
                self.typography
                    .fit_wrapped(label.text(value), component.config.size)
            } else {
                label.text(value)
            };
            text.font.color = color.unwrap_or(label.font.color);
            component.text = Some(text);
            component.repaint_label(self.effective_scale);
        }
    }

    pub(super) fn supports_dialogue(&self) -> bool {
        self.bound(Binding::DialogueText).is_some_and(|i| {
            !self.components[i].config.hidden && self.components[i].label.is_some()
        }) && (0..5).all(|row| {
            self.components
                .iter()
                .any(|c| c.config.response == Some(row) && !c.config.hidden && c.label.is_some())
        })
    }

    pub(super) fn clear_dialogue_choices(&mut self) {
        self.dialogue_available.fill(false);
    }

    pub(super) fn choose_dialogue_response(
        &mut self,
        reader: &mut InventoryReader,
        world: &mut InteractiveWorld,
        index: usize,
    ) -> Result<bool, String> {
        if !reader.choose_dialogue_response(world, index) {
            return Ok(false);
        }
        self.clear_dialogue_choices();
        if world.in_dialogue_inventory() {
            self.open_inventory(reader, world, world.trade_target().map(str::to_owned))
                .inspect_err(|error| world.close_dialogue(error))?;
        }
        Ok(true)
    }

    pub(super) fn dialogue_choice(&self, point: (u32, u32)) -> Option<usize> {
        let row = self.components[self.select(point)?].config.response?;
        self.dialogue_available[row].then_some(row)
    }

    pub(super) fn draw_map_label(
        &mut self,
        canvas: &mut SpriteFrame,
        point: (i32, i32),
        scale: u32,
        value: &str,
    ) {
        let Some(component) = self
            .bound(Binding::PlaceLabel)
            .map(|index| &self.components[index])
        else {
            return;
        };
        let Some(label) = component.label.as_ref() else {
            return;
        };
        let config = &component.config;
        let scaled = |value: i32| value * scale as i32 / 100;
        let independent = label.outline.is_some()
            && config.role.as_deref().or(label.font.role.as_deref()) == Some("worldmap");
        let text_scale = if independent { 100 } else { scale };
        let mut full = Rect {
            x: point.0 + scaled(config.offset[0]),
            y: point.1 + scaled(config.offset[1]),
            w: (config.size[0] * text_scale / 100).max(1),
            h: (config.size[1] * text_scale / 100).max(1),
        };
        let canvas_bounds = Rect {
            x: 0,
            y: 0,
            w: canvas.width,
            h: canvas.height,
        };
        if full.x >= canvas.width as i32
            || full.y >= canvas.height as i32
            || (!independent && full.intersect(canvas_bounds).is_none())
        {
            return;
        }
        let ordinary;
        let text = if independent {
            // Authored names, their shaped runs and pixel bounds survive pan and zoom.
            if !self.map_labels.contains_key(value) {
                let text = label.text(value);
                let mut size = config.size;
                if let Glyphs::Outline(face, letters) = &text.glyphs {
                    for line in text.lines(size[0], config.wrap, text_scale) {
                        size[0] =
                            size[0].max(face.horizontal_span(&letters[line.glyphs], text_scale).1);
                        size[1] = size[1].max(line.top + line.height);
                    }
                }
                self.map_labels.insert(value.to_owned(), (text, size));
            }
            let (text, size) = &self.map_labels[value];
            [full.w, full.h] = *size;
            text
        } else {
            ordinary = label.text(value);
            &ordinary
        };
        let Some(clip) = full.intersect(canvas_bounds) else {
            return;
        };
        let mut layer = sprite([clip.w, clip.h], [0; 4]);
        draw_text(&mut layer, text, config, full, clip, text_scale);
        for (index, color) in layer.pixels.into_iter().enumerate() {
            let x = index as u32 % clip.w + clip.x as u32;
            let y = index as u32 / clip.w + clip.y as u32;
            blend_glyph(
                &mut canvas.pixels[(y * canvas.width + x) as usize],
                color,
                255,
            );
        }
    }

    pub fn adjust_scale(&mut self, step: i16) {
        self.scale = (self.scale as i16 + step).clamp(50, 300) as u16;
        let size = std::mem::take(&mut self.size);
        self.layout_group(size, self.external_panel, self.shared_band);
    }

    fn select(&self, point: (u32, u32)) -> Option<usize> {
        let quantity = self.barter_quantity();
        self.placed
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, placement)| {
                let config = &self.components[index].config;
                (placement.as_ref()?.rect.contains(point)
                    && (!quantity || self.components[index].quantity_layer)
                    && (config.capture
                        || config.binding == Some(Binding::MapCanvas)
                        || config.action.is_some()
                        || config.response.is_some()
                        || config.help_entry.is_some()))
                .then_some(index)
            })
    }
    pub(super) fn hit(&self, point: (u32, u32)) -> Hit {
        self.select(point).map_or(Hit::World, |index| {
            self.available_action(index).map_or(Hit::Panel, Hit::Button)
        })
    }

    pub(super) fn on_canvas(&self, point: (u32, u32)) -> bool {
        self.select(point)
            .is_some_and(|i| self.components[i].config.binding == Some(Binding::MapCanvas))
    }

    pub(super) fn control_description(&self, point: (u32, u32)) -> Option<&str> {
        self.components[self.select(point)?]
            .config
            .hover_message
            .as_deref()
    }

    /// The pad's neutral rectangle is relative to the authored button, so
    /// moving the component or scaling the panel moves all eight zones.
    pub(super) fn navigation_direction(&self, point: (u32, u32)) -> Option<(i32, i32)> {
        let index = self.select(point)?;
        if self.available_action(index)? != Action::MapRecenter {
            return None;
        }
        let config = &self.components[index].config;
        let [x, y, w, h] = config.navigation_center?;
        let rect = self.placed[index].as_ref()?.full;
        let axis = |p: u32, start: i32, size: u32, authored: u32, low: u32, span: u32| {
            let value = (i64::from(p) - i64::from(start)) * i64::from(authored) / i64::from(size);
            i32::from(value > i64::from(low) + i64::from(span)) - i32::from(value < i64::from(low))
        };
        Some((
            axis(point.0, rect.x, rect.w, config.size[0], x, w),
            axis(point.1, rect.y, rect.h, config.size[1], y, h),
        ))
    }

    pub(super) fn primary_shortcut(
        &self,
        key: &winit::keyboard::Key,
        shift: bool,
    ) -> Option<Action> {
        let winit::keyboard::Key::Character(ch) = key else {
            return None;
        };
        let action = match ch.to_ascii_lowercase().as_str() {
            "m" => Action::OpenMap,
            "i" if self.has_inventory() => Action::ToggleInventory,
            "c" if self.has_sheet() => Action::ToggleCharacter,
            "f" => Action::ToggleFate,
            "s" if shift && self.has_rest() => Action::ToggleRest,
            _ => self.journal_shortcut(key)?,
        };
        let mut controls = self
            .components
            .iter()
            .enumerate()
            .filter(|(_, c)| c.config.action == Some(action))
            .peekable();
        (controls.peek().is_none() || controls.any(|(i, _)| self.available_action(i).is_some()))
            .then_some(action)
    }

    pub(super) fn reset_panel_input(&mut self) {
        self.cancel_press();
        self.cancel_hotkey_drag();
        self.hover(None);
        self.focus = None;
    }

    pub(super) fn leave_other_panels(&mut self, action: Action, world: &mut InteractiveWorld) {
        self.reset_panel_input();
        if action != Action::ToggleCharacter {
            self.close_sheet();
        }
        if action != Action::ToggleJournal {
            self.close_journal();
        }
        if action != Action::ToggleInventory {
            self.dismiss_inventory(world);
        }
    }
    pub fn hover(&mut self, point: Option<(u32, u32)>) -> bool {
        let moved = std::mem::replace(&mut self.hotkeys.pointer, point) != point;
        if moved && point.is_some_and(|p| self.drag_scheme_thumb(p)) {
            return true;
        }
        let hover = point.and_then(|point| self.select(point)).filter(|&index| {
            self.available_action(index).is_some()
                || self.components[index].config.action.is_none()
                    && self.components[index].config.help_entry.is_some()
                || matches!(
                    self.components[index].config.action,
                    Some(Action::UseSkill(_))
                )
                || self.components[index]
                    .config
                    .response
                    .is_some_and(|row| self.dialogue_available[row])
        });
        let hint_changed = self.track_sheet_hint(point, moved);
        let controls_changed = std::mem::replace(&mut self.hover, hover) != hover || hint_changed;
        let was_waiting = self.hover_deadline.is_some();
        if moved || controls_changed {
            self.track_control_hover(point, controls_changed);
        }
        self.inventory_hover(point)
            || controls_changed
            || self.hover_deadline.is_some() != was_waiting
            || moved && self.hotkeys.drag.is_some()
    }

    pub(super) fn press(&mut self, point: (u32, u32)) -> bool {
        self.hover(Some(point));
        self.pressed = self.hover.filter(|&i| {
            self.available_action(i).is_some() || self.components[i].config.response.is_some()
        });
        self.pressed.is_some()
    }

    /// CE handles schematic navigation and logbook tabs on button-down.
    /// Other modal controls stay armed until a matching release.
    pub(super) fn press_book_button(&mut self, point: (u32, u32)) -> Option<Action> {
        self.press(point);
        if let Some(index) = self.pressed
            && self.available_action(index) == Some(Action::Sheet(sheet::Control::SchemeTrack))
        {
            self.press_scheme_track(point, index);
            return None;
        }
        self.available_action(self.pressed?)
            .filter(|&a| self.book_action_on_press(a))
    }

    pub(super) fn release_book_button(&mut self, point: (u32, u32)) -> Option<Action> {
        self.release(point)
            .filter(|&a| !self.book_action_on_press(a))
    }

    fn book_action_on_press(&self, action: Action) -> bool {
        use sheet::Control;
        match action {
            Action::Sheet(
                Control::Page(sheet::Page::Schemes)
                | Control::Scheme(_)
                | Control::SchemeUp
                | Control::SchemeDown
                | Control::SchemeTrack,
            ) => true,
            Action::Sheet(
                Control::Previous
                | Control::Next
                | Control::Discipline(_)
                | Control::Found
                | Control::Learned,
            ) => self.schematics_open(),
            Action::JournalQuests
            | Action::JournalRumors
            | Action::JournalReputations
            | Action::JournalBlessings
            | Action::JournalBackground
            | Action::JournalKeys => self.journal_open(),
            _ => false,
        }
    }

    pub(super) fn release(&mut self, point: (u32, u32)) -> Option<Action> {
        self.sheet.cancel_scheme_drag();
        let action = self.armed_action(point);
        self.pressed = None;
        action
    }

    pub(super) fn armed_action(&self, point: (u32, u32)) -> Option<Action> {
        let index = self.pressed?;
        (self.select(point) == Some(index))
            .then(|| self.available_action(index))
            .flatten()
    }

    pub(super) fn cancel_press(&mut self) -> bool {
        self.sheet.cancel_scheme_drag();
        self.pressed.take().is_some()
    }

    pub(super) fn is_pressed(&self) -> bool {
        self.pressed.is_some()
    }

    pub(super) fn set_selected_action(&mut self, action: Action) {
        self.selected_action = Some(action);
    }

    pub(super) fn set_active_action(&mut self, action: Option<Action>) {
        self.active_action = action;
    }

    pub(super) fn set_unavailable_action(&mut self, action: Option<Action>) {
        self.unavailable_action = action;
    }

    pub fn advance_focus(&mut self, backwards: bool) {
        let len = self.components.len();
        if len == 0 {
            return;
        }
        let start = self.focus.unwrap_or(if backwards { 0 } else { len - 1 });
        self.focus = (1..=len)
            .map(|step| {
                if backwards {
                    (start + len - step) % len
                } else {
                    (start + step) % len
                }
            })
            .find(|&index| self.available_action(index).is_some());
    }

    pub(super) fn focused_action(&self) -> Option<Action> {
        self.available_action(self.focus?)
    }

    fn available_action(&self, index: usize) -> Option<Action> {
        self.placed.get(index)?.as_ref()?;
        let config = &self.components[index].config;
        config.action.filter(|action| {
            !config.disabled
                && self.sheet.scheme_enabled(*action)
                && (self.external_panel.is_none() || action.over_map())
                && (*action != Action::EndTurn
                    || matches!(self.combat, Some(CombatHud::PlayerTurn(_))))
                && (!self.choosing_quantity() || matches!(action, Action::Quantity(_)))
                && (self.written.is_none()
                    || matches!(
                        action,
                        Action::WrittenClose | Action::WrittenPrevious | Action::WrittenNext
                    ))
                && (self.rest_mode.is_none()
                    || matches!(action, Action::ToggleRest | Action::Rest(_)))
                && (config.spell_slot.is_none()
                    || config
                        .spell_slot
                        .is_some_and(|r| r < self.college_levels[self.spell_college] as usize))
                && Some(*action) != self.unavailable_action
                && (!matches!(action, Action::Hotkey(_))
                    || !self.dialogue_open
                        && !matches!(
                            self.inventory.view(),
                            Some(InventoryView::Trade | InventoryView::ItemService)
                        ))
                && (!matches!(
                    action,
                    Action::ToggleSpells
                        | Action::ToggleFate
                        | Action::Fate(_)
                        | Action::CastCantrip
                        | Action::CastSpell(_)
                        | Action::ToggleSkills
                        | Action::UseSkill(_)
                ) || !self.inventory_open() && !self.dialogue_open)
                && (!self.sheet.open
                    || action.primary()
                    || matches!(
                        action,
                        Action::ToggleCharacter | Action::ToggleSchematics | Action::Sheet(_)
                    ))
                && (!matches!(action, Action::ToggleCharacter | Action::ToggleSchematics)
                    || self.has_sheet() && !self.dialogue_open)
                && (*action != Action::ToggleInventory || self.has_inventory())
                && (!self.journal_open()
                    || action.primary()
                    || matches!(
                        action,
                        Action::ToggleJournal
                            | Action::JournalQuests
                            | Action::JournalRumors
                            | Action::JournalReputations
                            | Action::JournalBlessings
                            | Action::JournalBackground
                            | Action::JournalKeys
                            | Action::JournalPrevious
                            | Action::JournalNext
                    ))
                && (*action != Action::ToggleJournal || self.has_journal())
                && self.journal_action_visible(*action)
        })
    }

    pub fn draws(&self, running: bool) -> impl Iterator<Item = OverlayDraw<'_>> {
        self.base_draws(running, true).chain(self.quantity_draws())
    }

    pub(super) fn quantity_draws(&self) -> impl Iterator<Item = OverlayDraw<'_>> {
        self.barter_quantity()
            .then(|| self.component_draws(false, true, false))
            .into_iter()
            .flatten()
    }

    fn component_draws(
        &self,
        running: bool,
        quantity_layer: bool,
        include_feedback: bool,
    ) -> impl Iterator<Item = OverlayDraw<'_>> {
        self.placed
            .iter()
            .enumerate()
            .filter_map(move |(index, placement)| {
                let p = placement.as_ref()?;
                let component = &self.components[index];
                let feedback = component.config.binding == Some(Binding::FeedbackPanel)
                    || component.parent.is_some_and(|i| {
                        self.components[i].config.binding == Some(Binding::FeedbackPanel)
                    });
                if component
                    .config
                    .resource_icon
                    .is_some_and(|kind| kind != self.counter_kind)
                    || feedback
                        && (!include_feedback || !self.message_visible(component.config.binding))
                    || component.config.binding == Some(Binding::InventoryHover)
                        && self.message_visible(Some(Binding::FeedbackPanel))
                {
                    return None;
                }
                if quantity_layer != component.quantity_layer {
                    return None;
                }
                if component.config.binding == Some(Binding::InventoryPortrait)
                    && let Some(asset) = self.inventory.target_portrait()
                {
                    let rect = inventory::equipment_icon(p, asset);
                    return Some(overlay(asset, rect, rect.intersect(p.rect)?));
                }
                // Slot captions are drawn with the equipment, above its paper-doll ART.
                if component.config.binding == Some(Binding::InventoryWeaponMsr)
                    && component.parent.is_some_and(|parent| {
                        self.components[parent].config.equipment_slot == Some(EquipmentSlot::Weapon)
                    })
                {
                    return None;
                }
                if component.config.binding == Some(Binding::QuantityItem) {
                    let asset = self.quantity_item()?.icon.as_ref().ok()?;
                    let rect = inventory::equipment_icon(p, asset);
                    return Some(overlay(asset, rect, rect.intersect(p.rect)?));
                }
                if component
                    .config
                    .equipment_slot
                    .is_some_and(|slot| self.equipped(slot).is_some())
                {
                    return None;
                }
                if component
                    .config
                    .action
                    .is_some_and(|action| !self.journal_action_visible(action))
                {
                    return None;
                }
                if component.config.binding == Some(Binding::NpcTarget) {
                    let window = self.messages.as_ref()?;
                    window.target?;
                    return Some(overlay(window.target_art(), p.full, p.rect));
                }
                if !component.config.ap_offsets.is_empty()
                    || component.config.binding == Some(Binding::ContainerThumb)
                    || (p.live_asset.is_none()
                        && component.config.sheet_image.is_none()
                        && component.config.spell_slot.is_none()
                        && !component.config.party_portrait
                        && component.config.maintained_slot.is_none()
                        && component.config.image.is_none()
                        && component.config.fill.is_none()
                        && component.config.hover_fill.is_none()
                        && component
                            .text
                            .as_ref()
                            .is_none_or(|text| text.glyphs.len() == 0)
                        && !matches!(
                            component.config.binding,
                            Some(
                                Binding::MapCanvas
                                    | Binding::JournalLeft
                                    | Binding::JournalRight
                                    | Binding::WrittenPaper
                                    | Binding::WrittenText
                            )
                        ))
                    || component.config.cell.is_some()
                {
                    return None;
                }
                let action = component.config.action;
                let hot = self.hover == Some(index)
                    || component.config.rating.is_some()
                        && component.config.rating == self.inventory.rating;
                let state = if hot && self.pressed == Some(index) {
                    component.state_art[1].as_ref()
                } else {
                    None
                };
                let selected = (action.is_some()
                    && (self.sheet.selected(action)
                        || self.inventory.selected_tab(action)
                        || matches!(action, Some(Action::Fate(f)) if f.active(self.fate_flags))
                        || action == Some(Action::ToggleFate) && self.fate_open
                        || action == Some(Action::ToggleSpells)
                            && self.selector == Some(controls::Selector::Spells)
                        || action == Some(Action::ToggleSkills)
                            && self.selector == Some(controls::Selector::Skills)
                        || action == Some(Action::SpellCollege(self.spell_college))
                        || action == self.selected_action
                        || action == self.active_action
                        || (action == Some(Action::ToggleInventory) && self.inventory_open())
                        || ((action == Some(Action::ToggleJournal)
                            || action == Some(self.journal.tab()))
                            && self.journal_open())))
                .then_some(component.state_art[2].as_ref())
                .flatten();
                let highlighted = (hot
                    || self.focus == Some(index)
                    || (running && action == Some(Action::ToggleRun)))
                .then_some(component.state_art[0].as_ref())
                .flatten();
                let disabled_choice = component
                    .config
                    .response
                    .filter(|&row| !self.dialogue_available[row])
                    .and(component.state_art[2].as_ref());
                let notice = component
                    .notice_art
                    .as_ref()
                    .filter(|_| match action {
                        Some(Action::ToggleCharacter) => self.sheet.level_up_notice,
                        Some(Action::ToggleJournal) => self.journal.notice,
                        _ => false,
                    })
                    .map(|frames| {
                        &frames[if hot && self.pressed == Some(index) {
                            1
                        } else if hot || self.focus == Some(index) {
                            2
                        } else {
                            0
                        }]
                    });
                let asset = notice
                    .or(disabled_choice)
                    .or(state)
                    .or(selected)
                    .or(highlighted)
                    .or(p.live_asset.as_ref())
                    .unwrap_or(&component.art);
                if component.config.binding == Some(Binding::ObjectPortrait)
                    && p.live_asset.is_none()
                {
                    return None;
                }
                if matches!(
                    component.config.sheet_image,
                    Some(sheet::Image::Component(_))
                ) {
                    return Some(overlay(asset, inventory::equipment_icon(p, asset), p.rect));
                }
                if let Some(
                    b @ (Binding::NpcHealth
                    | Binding::NpcFatigue
                    | Binding::NpcPoison
                    | Binding::NpcHealthEmpty
                    | Binding::NpcFatigueEmpty
                    | Binding::NpcPoisonEmpty
                    | Binding::NpcHpText
                    | Binding::NpcFtText),
                ) = component.config.binding
                {
                    let (pct, poison) = self.npc_gauges?;
                    if self.visible_selector().is_some()
                        || self.inventory_open()
                        || self.sheet.open
                        || self.journal_open()
                        || self.written.is_some()
                    {
                        return None;
                    }
                    if matches!(b, Binding::NpcHealth | Binding::NpcHealthEmpty) && poison
                        || matches!(b, Binding::NpcPoison | Binding::NpcPoisonEmpty) && !poison
                    {
                        return None;
                    }
                    if matches!(
                        b,
                        Binding::NpcHealth | Binding::NpcPoison | Binding::NpcFatigue
                    ) {
                        let value = pct[usize::from(b == Binding::NpcFatigue)];
                        let mut clip = p.full;
                        clip.w = (clip.w * value).div_ceil(100);
                        return Some(overlay(asset, p.full, clip.intersect(p.rect)?));
                    }
                }
                if let (Some(slot), Some(gauge)) =
                    (component.config.party_slot, component.config.party_gauge)
                {
                    let mut clip = p.full;
                    let actor = self.party.get(self.party_top + slot)?;
                    let asset = if gauge == 0 && actor.poison_level > 20 {
                        self.party_poison_image.as_ref().unwrap_or(asset)
                    } else {
                        asset
                    };
                    clip.w = (clip.w * *actor.percent.get(gauge)?).div_ceil(100);
                    return Some(overlay(asset, p.full, clip.intersect(p.rect)?));
                }
                if let Some(row) = component.config.skill_gauge {
                    let mut clip = p.rect;
                    clip.w = clip.w * self.sheet.levels.get(row).copied().unwrap_or(0) / 20;
                    return (clip.w > 0).then(|| overlay(asset, p.full, clip));
                }
                if matches!(
                    component.config.binding,
                    Some(Binding::FatigueFill | Binding::HealthFill | Binding::PoisonFill)
                ) {
                    let percent = if component.config.binding != Some(Binding::FatigueFill) {
                        let use_poison = self.poisoned && self.bound(Binding::PoisonFill).is_some();
                        if use_poison != (component.config.binding == Some(Binding::PoisonFill)) {
                            return None;
                        }
                        self.health_percent
                    } else {
                        self.fatigue_percent
                    };
                    if percent == 0 {
                        return None;
                    }
                    // CE draws the liquid surface eight original pixels above the fill line.
                    let track = component
                        .parent
                        .and_then(|i| self.placed[i].as_ref())
                        .map_or(p.full.h, |parent| parent.full.h);
                    let empty = track - track * percent / 100;
                    let extra = p.full.h.saturating_sub(track);
                    let rect = Rect {
                        y: p.full.y + empty as i32 - extra as i32,
                        ..p.full
                    };
                    return Some(overlay(asset, rect, p.rect.intersect(rect)?));
                }
                let target = component
                    .label
                    .as_ref()
                    .and_then(|label| label.centered_in)
                    .and_then(|panel| self.placed[panel.component].as_ref())
                    .unwrap_or(p);
                let mut asset = asset;
                if feedback
                    && !self.help_visible()
                    && component.config.binding == Some(Binding::FeedbackIcon)
                {
                    asset = self.messages.as_ref()?.icon()?;
                }
                if (feedback || component.config.binding == Some(Binding::MessageBackground))
                    && let Some(lift) = self.message_lift()
                {
                    let rect = Rect {
                        y: target.full.y - lift,
                        ..target.full
                    };
                    let screen = Rect {
                        x: 0,
                        y: 0,
                        w: self.size.0,
                        h: self.size.1,
                    };
                    return Some(overlay(asset, rect, rect.intersect(screen)?));
                }
                Some(overlay(asset, target.full, target.rect))
            })
    }

    pub(super) fn base_draws(
        &self,
        running: bool,
        include_feedback: bool,
    ) -> impl Iterator<Item = OverlayDraw<'_>> {
        self.component_draws(running, false, include_feedback)
            .chain(self.penalty_draws())
            .chain(
                self.components
                    .iter()
                    .enumerate()
                    .filter_map(|(i, component)| {
                        if component.config.ap_offsets.is_empty() {
                            return None;
                        }
                        let place = self.placed.get(i)?.as_ref()?;
                        let parent = self.placed.get(component.parent?)?.as_ref()?;
                        Some(
                            component
                                .config
                                .ap_offsets
                                .iter()
                                .take(self.combat.map_or(0, CombatHud::player_ap) as usize)
                                .filter_map(move |offset| {
                                    let rect = Rect {
                                        x: place.full.x + offset * place.scale as i32 / 100,
                                        ..place.full
                                    };
                                    Some(overlay(
                                        &component.art,
                                        rect,
                                        rect.intersect(parent.rect)?,
                                    ))
                                }),
                        )
                    })
                    .flatten(),
            )
            .chain(self.inventory_draws())
            .chain(self.hotkey_draws())
            .chain(self.dialogue_layout.indicator())
    }
}

fn parse(source: &str) -> Result<Theme, Box<dyn Error>> {
    if source.len() > 128 * 1024 {
        return Err("theme exceeds 128 KiB".into());
    }
    let mut theme: Theme = toml::from_str(source)?;
    // Bound authored elements before expanding the fixed list rows.
    if theme.hud.len() > 544 {
        return Err("theme exceeds 544 components".into());
    }
    sheet::Sheet::expand_schemes(&mut theme);
    if let Some(cell) = theme.messages.as_ref().and_then(|m| m.rating_cell.as_ref()) {
        for i in 0..6 {
            let mut field = cell.clone();
            field.id.push_str(&i.to_string());
            field.binding = Some(Binding::CombatLine(i));
            for (axis, n) in [i % 2, i / 2].into_iter().enumerate() {
                field.offset[axis] = field.offset[axis]
                    .saturating_add((n as u32).saturating_mul(cell.size[axis]) as i32);
            }
            theme.hud.push(field);
        }
    }
    if let Some(panel) = &theme.fate {
        if !(1..=256).contains(&panel.row_height) {
            return Err("Invalid Fate Point row height".into());
        }
        for (row, fate) in arcanum_rs::content::fate::Fate::ALL.into_iter().enumerate() {
            let mut label = panel.label.clone();
            let mut button = panel.button.clone();
            label.fate_label = Some(row);
            button.action = Some(Action::Fate(fate));
            for mut element in [label, button] {
                element.id.push_str(&row.to_string());
                element.offset[1] = element.offset[1].saturating_add(row as i32 * panel.row_height);
                theme.hud.push(element);
            }
        }
    }
    if theme.name.trim().is_empty()
        || theme.fonts.len() > 32
        || theme
            .fit_viewport
            .is_some_and(|size| size.into_iter().any(|value| !(1..=4096).contains(&value)))
        || !(50..=300).contains(&theme.scale)
    {
        return Err("invalid theme name, scale, font or component count".into());
    }
    let mut pixels = 0;
    for e in &theme.hud {
        if e.ap_offsets.iter().any(|n| !(0..=4096).contains(n))
            || matches!(e.action, Some(Action::Hotkey(n)) if n >= arcanum_rs::content::world::HOTKEY_COUNT)
            || matches!(e.action, Some(Action::UseSkill(n)) if !arcanum_rs::content::world::ACTIVE_SKILLS.contains(&n))
            || (!e.ap_offsets.is_empty() && e.parent.is_none())
            || e.id.is_empty()
            || e.size.iter().any(|&v| !(1..=1024).contains(&v))
            || e.offset.iter().any(|v| v.unsigned_abs() > 4096)
            || (e.image.is_none()
                && (e.source_rect.is_some()
                    || [e.hover_frame, e.pressed_frame, e.selected_frame]
                        .into_iter()
                        .any(|frame| frame.is_some())))
            || e.thumb_height.is_some_and(|height| {
                height == 0 || height > e.size[1] || e.binding != Some(Binding::ContainerThumb)
            })
            || (e.thumb_middle.is_some() != e.thumb_bottom.is_some())
            || (e.thumb_middle.is_some() && (e.thumb_height.is_none() || e.image.is_none()))
            || e.cell.is_some_and(|cell| {
                !(1..=128).contains(&cell) || e.size.iter().any(|&side| side % cell != 0)
            })
            || e.cell.is_some()
                != matches!(e.binding, Some(Binding::Backpack | Binding::ContainerGrid))
            || (e.inventory_panel && e.journal_panel)
            || e.sheet_value.is_some() != (e.binding == Some(Binding::SheetValue))
            || ((e.inventory_panel || e.journal_panel || e.sheet_panel || e.written_panel)
                && (e.parent.is_some()
                    || !matches!(e.anchor, Anchor::Center)
                    || e.offset != [0, 0]
                    || !e.inventory_views.is_empty()))
            || e.response.is_some_and(|index| index >= 5)
            || e.response.is_some() != (e.binding == Some(Binding::DialogueResponse))
            || e.text.as_ref().is_some_and(|s| s.len() > 256)
        {
            return Err(format!("invalid size, offset or text in component {}", e.id).into());
        }
        let variants = [e.hover_frame, e.pressed_frame, e.selected_frame]
            .into_iter()
            .flatten()
            .count() as u32;
        let hover_fill = e.hover_fill.is_some() && e.cell.is_none();
        if e.image.is_some()
            || e.text.is_some()
            || e.fill.is_some()
            || e.binding.is_some_and(Binding::is_label)
            || e.rest_label.is_some()
            || e.fate_label.is_some()
            || e.party_label.is_some()
            || hover_fill
        {
            pixels += e.size[0]
                * e.size[1]
                * (1 + variants + u32::from(hover_fill && e.hover_frame.is_none()));
        }
    }
    // Include a bounded allowance for the alternate message faces.
    let budget = 4 * 1024 * 1024 + u32::from(theme.messages.is_some()) * 256 * 1024;
    if pixels > budget
        || theme.hud.iter().filter(|e| e.inventory_panel).count() > 1
        || theme.hud.iter().filter(|e| e.journal_panel).count() > 1
        || theme.fonts.values().any(|font| {
            (font.size != 0 && !(5..=64).contains(&font.size))
                || font.line_gap > 32
                || font
                    .fallback
                    .as_ref()
                    .is_some_and(|f| !theme.fonts.contains_key(f))
        })
    {
        return Err("theme exceeds image bounds or has an invalid font profile".into());
    }
    Ok(theme)
}

pub(super) fn resource(
    game: &mut Vfs,
    files: &mut Vfs,
    asset: &str,
    frame: usize,
) -> Result<LoadedFrame, Box<dyn Error>> {
    let (vfs, path) = asset_path(game, files, asset)?;
    Ok(load_frame(vfs, path, frame)?)
}

fn asset_path<'v, 'p>(
    game: &'v mut Vfs,
    files: &'v mut Vfs,
    asset: &'p str,
) -> Result<(&'v mut Vfs, &'p str), Box<dyn Error>> {
    let (scope, path) = asset
        .split_once(':')
        .ok_or("asset must start with vfs: or file:")?;
    let vfs = match scope {
        "vfs" => game,
        "file" => files,
        _ => return Err("unknown asset scope".into()),
    };
    Ok((vfs, path))
}

fn layout_rect(e: &Element, parent: Rect, s: u32) -> Rect {
    let w = (e.size[0] * s / 100).max(1);
    let h = (e.size[1] * s / 100).max(1);
    let horizontal = match e.anchor {
        Anchor::TopLeft | Anchor::Left | Anchor::BottomLeft => 0,
        Anchor::Top | Anchor::Center | Anchor::Bottom => 1,
        _ => 2,
    };
    let vertical = match e.anchor {
        Anchor::TopLeft | Anchor::Top | Anchor::TopRight => 0,
        Anchor::Left | Anchor::Center | Anchor::Right => 1,
        _ => 2,
    };
    Rect {
        x: parent.x + (parent.w as i32 - w as i32) * horizontal / 2 + e.offset[0] * s as i32 / 100,
        y: parent.y + (parent.h as i32 - h as i32) * vertical / 2 + e.offset[1] * s as i32 / 100,
        w,
        h,
    }
}
fn sprite([width, height]: [u32; 2], color: Color) -> SpriteFrame {
    SpriteFrame {
        width,
        height,
        hotspot: (0, 0),
        offset: (0, 0),
        pixels: vec![color; (width * height) as usize],
    }
}
fn scale_into(
    src: &SpriteFrame,
    dst: &mut SpriteFrame,
    crop: Option<[u32; 4]>,
) -> Result<(), &'static str> {
    let [left, top, width, height] = crop.unwrap_or([0, 0, src.width, src.height]);
    if width == 0
        || height == 0
        || left.saturating_add(width) > src.width
        || top.saturating_add(height) > src.height
    {
        return Err("image source_rect exceeds ART frame bounds");
    }
    for y in 0..dst.height {
        for x in 0..dst.width {
            let sx = left + x * width / dst.width;
            let sy = top + y * height / dst.height;
            let px = src.pixels[(sy * src.width + sx) as usize];
            if px[3] != 0 {
                dst.pixels[(y * dst.width + x) as usize] = px;
            }
        }
    }
    Ok(())
}

fn overlay(asset: &Arc<LoadedFrame>, rect: Rect, clip: Rect) -> OverlayDraw<'_> {
    let pixels = |r: Rect| [r.x as f32, r.y as f32, r.w as f32, r.h as f32];
    OverlayDraw {
        asset,
        rect: pixels(rect),
        additive: false,
        opacity: 255,
        clip: pixels(clip),
    }
}

fn native_art(c: &Component, src: &SpriteFrame, hover: Option<Color>) -> Arc<LoadedFrame> {
    if c.text.is_none() && hover.is_none() {
        return generated_frame(&c.config.id, src.clone());
    }
    let rect = Rect {
        x: 0,
        y: 0,
        w: src.width,
        h: src.height,
    };
    raster(c, src, rect, rect, 100, hover)
}

fn raster(
    c: &Component,
    src: &SpriteFrame,
    full: Rect,
    clip: Rect,
    scale: u32,
    hover: Option<Color>,
) -> Arc<LoadedFrame> {
    let mut frame = sprite([clip.w, clip.h], [0; 4]);
    for y in 0..clip.h {
        for x in 0..clip.w {
            let sx = ((clip.x - full.x) as u32 + x) * src.width / full.w;
            let sy = ((clip.y - full.y) as u32 + y) * src.height / full.h;
            let mut color = src.pixels[(sy * src.width + sx) as usize];
            if let Some(highlight) = hover
                && (color == c.config.fill.unwrap_or([0; 4])
                    || sx == 0
                    || sy == 0
                    || sx + 1 == src.width
                    || sy + 1 == src.height)
            {
                color = highlight;
            }
            frame.pixels[(y * clip.w + x) as usize] = color;
        }
    }
    if let Some(text) = &c.text {
        if let Some(counter) = c.config.counter {
            // CE intgame_draw_counter centers the measured line in the
            // original rectangle, excluding the extra row of black fill.
            // TIG includes the one-pixel shadow in both dimensions when
            // measuring the bitmap line. Outline profiles keep their face.
            let shadow = (!text.scalable()).then_some(counter.bitmap_shadow);
            let line = text.height(c.config.size[0], false, 100) + u32::from(shadow.is_some());
            let above = line.saturating_sub(u32::from(counter.text_height)) / 2;
            let mut field = full;
            field.y -= ui_pixels(above, scale) as i32;
            if shadow.is_some() {
                field.w = field.w.saturating_sub(ui_pixels(1, scale).max(1));
                draw_text_passes(
                    &mut frame,
                    text,
                    (c.config.align, false, shadow),
                    field,
                    clip,
                    scale,
                    text.font.color,
                );
            } else {
                draw_text(&mut frame, text, &c.config, field, clip, scale);
            }
        } else if let Some(panel) = c.label.as_ref().and_then(|label| label.centered_in) {
            draw_centered_description(
                &mut frame,
                text,
                &c.config,
                panel.size[0],
                full,
                clip,
                scale,
            );
        } else if let Some(slice) = c.label.as_ref().and_then(|l| l.raster_slice)
            && slice.w != c.config.size[0]
        {
            let mut config = c.config.clone();
            config.size[0] = slice.w;
            draw_text(&mut frame, text, &config, full, clip, scale);
        } else {
            draw_text(&mut frame, text, &c.config, full, clip, scale);
        }
    }
    generated_frame(&c.config.id, frame)
}

pub(super) fn generated_frame(id: &str, frame: SpriteFrame) -> Arc<LoadedFrame> {
    Arc::new(LoadedFrame {
        source: Source {
            virtual_path: format!("ui/{id}"),
            mount_id: MountId::GENERATED,
            mount_path: Default::default(),
            loose_path: None,
            storage: Storage::Loose,
            mod_id: None,
        },
        decoded: DecodedFrame {
            frame,
            frame_count: 1,
            rotation_count: 1,
            stored_rotation: 0,
            stored_palette: 0,
            palette_key: [0; 3],
            frames_per_second: 0,
            action_frame: 0,
            ignored_trailing_bytes: 0,
        },
        input_bytes: 0,
    })
}

fn font_characters() -> impl Iterator<Item = char> {
    std::iter::once('\t')
        .chain(' '..='~')
        .chain((0xa0..=0xff).map(char::from))
        .chain((0x80..0xa0).filter_map(arcanum_rs::mes::windows_1252))
}

/// Keep each archive member inflated once while preparing the package's fonts.
#[derive(Default)]
struct FontFiles(BTreeMap<String, (ArtResource, usize)>);

fn font_byte(ch: char) -> Option<u8> {
    (0x80..0xa0)
        .find(|&byte| arcanum_rs::mes::windows_1252(byte) == Some(ch))
        .or_else(|| u8::try_from(ch).ok().filter(|b| !(0x80..0xa0).contains(b)))
}

fn font_index(byte: u8, count: usize) -> Option<usize> {
    // tig_art_id_frame_set selects the final frame for a negative index (tab).
    let index = byte.checked_sub(31).map_or(count - 1, usize::from);
    (index < count).then_some(index)
}

impl FontFiles {
    fn glyph(
        &mut self,
        game: &mut Vfs,
        files: &mut Vfs,
        source: &str,
        ch: char,
        default_frame: bool,
    ) -> Result<SpriteFrame, Box<dyn Error>> {
        let mut glyph = if source == "bitmap" {
            bitmap_glyph(if ch == '\t' { ' ' } else { ch })?
        } else {
            let byte = font_byte(ch).ok_or("character is outside the ART font code page")?;
            if !self.0.contains_key(source) {
                let (vfs, path) = asset_path(game, files, source)?;
                let art = read_art(vfs, path)?;
                let count = art.decode(0)?.decoded.frame_count;
                self.0.insert(source.into(), (art, count));
            }
            let (art, count) = &self.0[source];
            let index = font_index(byte, *count)
                .or(default_frame.then_some(0))
                .ok_or("missing font frame")?;
            checked_glyph(art.decode(index)?.decoded.frame)?
        };
        if ch == '\t' {
            glyph.hotspot.0 += 20;
        }
        Ok(glyph)
    }
}

fn bitmap_glyph(ch: char) -> Result<SpriteFrame, Box<dyn Error>> {
    let ch =
        u8::try_from(ch.to_ascii_uppercase() as u32).map_err(|_| "bitmap font supports ASCII")?;
    let rows = super::menu::glyph_rows(ch);
    if ch != b' ' && rows == [0; 7] {
        return Err(format!("bitmap font has no glyph for {}", char::from(ch)).into());
    }
    let mut frame = sprite([6, 7], [0; 4]);
    for (y, row) in rows.into_iter().enumerate() {
        for x in 0..5 {
            if row & (16 >> x) != 0 {
                frame.pixels[y * 6 + x] = [255; 4];
            }
        }
    }
    frame.hotspot.0 = 7;
    Ok(frame)
}

fn checked_glyph(glyph: SpriteFrame) -> Result<SpriteFrame, &'static str> {
    // Newspaper clip art is stored as large glyphs in NewsIconsFont.
    if glyph.width > 256 || glyph.height > 256 || !(0..=256).contains(&glyph.hotspot.0) {
        return Err("ART font glyph dimensions or advance exceed bounds");
    }
    Ok(glyph)
}

fn ink_bounds(frame: &SpriteFrame) -> Option<Rect> {
    let (mut left, mut right, mut top, mut bottom) = (frame.width, 0, frame.height, 0);
    for (y, row) in frame.pixels.chunks_exact(frame.width as usize).enumerate() {
        if let Some(x) = row.iter().position(|p| p[3] != 0) {
            left = left.min(x as u32);
            right = right.max(row.iter().rposition(|p| p[3] != 0).unwrap() as u32 + 1);
            top = top.min(y as u32);
            bottom = y as u32 + 1;
        }
    }
    (right > left).then(|| Rect {
        x: left as i32,
        y: top as i32,
        w: right - left,
        h: bottom - top,
    })
}

/// The Classic message frame centers the visible letters, including descenders.
/// Rasterize on label changes with the selected font, retaining its line spacing.
fn draw_centered_description(
    frame: &mut SpriteFrame,
    text: &Text,
    element: &Element,
    width: u32,
    full: Rect,
    clip: Rect,
    scale: u32,
) {
    let mut rows = Vec::new();
    let mut first_y = None;
    let mut last_y = i32::MIN;
    let mut row_style = element.clone();
    row_style.wrap = false;
    row_style.align = Align::Left;
    for line in text.lines(width, element.wrap, 100) {
        let run = text.slice(line.glyphs);
        let (top, bottom, row_top) = match &run.glyphs {
            Glyphs::Outline(face, letters) => {
                let (top, bottom) = face.vertical_span(letters, scale);
                // A shaped row can reserve space above its baseline for outlined
                // glyphs. Account for the same offset when drawing it in isolation.
                let row_top = run
                    .lines(width, false, 100)
                    .next()
                    .map_or(0, |row| ui_pixels(row.top, scale));
                (top.min(0), bottom.max(1), row_top as i32)
            }
            Glyphs::Bitmap(glyphs) => {
                let height = glyphs
                    .iter()
                    .flatten()
                    .map(|(glyph, _)| run.pixels(glyph.height, scale))
                    .max()
                    .unwrap_or(0);
                (0, height as i32, 0)
            }
        };
        let shadow = if element.text_shadow.is_some() {
            ui_pixels(1, scale).max(1)
        } else {
            0
        };
        let h = ((bottom - top) as u32 + shadow).clamp(1, full.h);
        let mut strip = sprite([full.w, h], [0; 4]);
        let rect = Rect {
            x: 0,
            y: 0,
            w: full.w,
            h,
        };
        draw_text(
            &mut strip,
            &run,
            &row_style,
            Rect {
                y: -top - row_top,
                ..rect
            },
            rect,
            scale,
        );
        let Some(ink) = ink_bounds(&strip) else {
            continue;
        };
        let y = ui_pixels(line.top, scale) as i32 + top + ink.y;
        let top = *first_y.get_or_insert(y);
        if y >= top + full.h as i32 {
            break;
        }
        first_y = Some(top.min(y));
        last_y = last_y.max(y + ink.h as i32);
        rows.push((strip, ink, y));
    }
    let Some(top) = first_y else { return };
    let y_offset = full.y + full.h.saturating_sub((last_y - top) as u32) as i32 / 2 - top;
    for (strip, ink, y) in rows {
        let dest = Rect {
            x: full.x + (full.w - ink.w) as i32 / 2,
            y: y_offset + y,
            ..ink
        };
        let Some(visible) = dest.intersect(clip) else {
            continue;
        };
        for dy in visible.y..visible.y + visible.h as i32 {
            let src = ((ink.y + dy - dest.y) as u32 * strip.width) as usize
                + (ink.x + visible.x - dest.x) as usize;
            let dst = ((dy - clip.y) as u32 * frame.width) as usize + (visible.x - clip.x) as usize;
            for (pixel, &color) in frame.pixels[dst..dst + visible.w as usize]
                .iter_mut()
                .zip(&strip.pixels[src..])
            {
                blend_glyph(pixel, color, 255);
            }
        }
    }
}

fn draw_text(
    frame: &mut SpriteFrame,
    text: &Text,
    element: &Element,
    full: Rect,
    clip: Rect,
    scale: u32,
) {
    if text.scalable() {
        if let Some(color) = element.text_shadow
            && !matches!(&text.glyphs, Glyphs::Outline(face, _) if face.has_stroke_style())
        {
            draw_outline(
                frame,
                text,
                (element.align, element.wrap, element.size[0]),
                full,
                clip,
                scale,
                (color, ui_pixels(1, scale).max(1)),
            );
        }
        draw_outline(
            frame,
            text,
            (element.align, element.wrap, element.size[0]),
            full,
            clip,
            scale,
            (text.font.color, 0),
        );
        return;
    }
    draw_text_passes(
        frame,
        text,
        (element.align, element.wrap, element.text_shadow),
        full,
        clip,
        scale,
        text.font.color,
    );
}

fn draw_text_passes(
    frame: &mut SpriteFrame,
    text: &Text,
    (align, wrap, shadow): (Align, bool, Option<Color>),
    full: Rect,
    clip: Rect,
    scale: u32,
    color: Color,
) {
    let style = (align, wrap);
    // tc_set_option composes both passes on black, then keys black on blit.
    let mut scratch = (text.font.blend == FontBlend::BlackKey)
        .then(|| sprite([frame.width, frame.height], [0, 0, 0, 255]));
    let target = scratch.as_mut().unwrap_or(frame);
    if let Some(shadow) = shadow {
        draw_text_colored(
            target,
            text,
            style,
            full,
            clip,
            scale,
            (shadow, ((scale + 50) / 100).max(1)),
        );
    }
    draw_text_colored(target, text, style, full, clip, scale, (color, 0));
    if let Some(scratch) = scratch {
        for (dst, ink) in frame.pixels.iter_mut().zip(scratch.pixels) {
            if ink[..3] != [0; 3] {
                *dst = ink;
            }
        }
    }
}

fn draw_text_colored(
    frame: &mut SpriteFrame,
    text: &Text,
    (align, wrap): (Align, bool),
    full: Rect,
    clip: Rect,
    scale: u32,
    (color, offset): (Color, u32),
) {
    let Glyphs::Bitmap(glyphs) = &text.glyphs else {
        draw_outline(
            frame,
            text,
            (align, wrap, (full.w * 100).div_ceil(scale)),
            full,
            clip,
            scale,
            (color, offset),
        );
        return;
    };
    let font = &text.font;
    let scale_glyph = |units| text.pixels(units, scale);
    let visible_x = (clip.x - full.x) as u32;
    let visible_y = (clip.y - full.y) as u32;
    for line in text.lines(full.w, wrap, scale) {
        let y = offset + line.top;
        if y >= visible_y + frame.height {
            break;
        }
        let bold = if font.bold { (scale / 100).max(1) } else { 0 };
        let space_left = full
            .w
            .saturating_sub(if wrap { line.advance } else { line.width });
        let origin = match align {
            Align::Left => 0,
            Align::Center => space_left / 2,
            Align::Right => space_left,
        };
        let mut pen = 0;
        for (glyph, ch) in glyphs[line.glyphs].iter().flatten() {
            if *ch == '\t' {
                pen += glyph.hotspot.0 as u32;
                continue;
            }
            let x = offset + origin + scale_glyph(pen);
            let w = (offset + origin + scale_glyph(pen + glyph.width) - x).max(1);
            let h = scale_glyph(glyph.height).max(1);
            for py in y.max(visible_y)..(y + h).min(visible_y + frame.height) {
                for px in x.max(visible_x)..(x + w + bold).min(visible_x + frame.width) {
                    let u = px - x;
                    let sample = |ix| {
                        if offset != 0 || font.blend == FontBlend::PaletteTint {
                            let texel = glyph_texel(glyph, ix, py - y, w, h);
                            std::array::from_fn(|i| {
                                (u16::from(color[i]) * u16::from(texel[i]) / 255) as u8
                            })
                        } else {
                            let a = glyph_coverage(glyph, ix, py - y, w, h);
                            [
                                color[0],
                                color[1],
                                color[2],
                                ((u16::from(color[3]) * u16::from(a) + 127) / 255) as u8,
                            ]
                        }
                    };
                    let mut ink = if u < w { sample(u) } else { [0; 4] };
                    if bold > 0 && u >= bold && u - bold < w {
                        let stroke = sample(u - bold);
                        if stroke[3] > ink[3] {
                            ink = stroke;
                        }
                    }
                    let at = ((py - visible_y) * frame.width + px - visible_x) as usize;
                    blend_glyph(&mut frame.pixels[at], ink, 255);
                }
            }
            pen += glyph.hotspot.0 as u32;
        }
    }
}

// Break in logical HUD coordinates. Pixel rounding at the edge of a scaled
// panel must not move a word away from the hit/scroll region that measured it.
fn draw_outline(
    frame: &mut SpriteFrame,
    text: &Text,
    (align, wrap, width): (Align, bool, u32),
    full: Rect,
    clip: Rect,
    scale: u32,
    (color, offset): (Color, u32),
) {
    let Glyphs::Outline(face, letters) = &text.glyphs else {
        return;
    };
    for line in text.lines(width, wrap, 100) {
        let y = full.y - clip.y + (ui_pixels(line.top, scale) + offset) as i32;
        let run = &letters[line.glyphs];
        let (top, bottom) = if face.has_stroke_style() {
            face.vertical_span(run, scale)
        } else {
            if y >= frame.height as i32 {
                break;
            }
            (0, ui_pixels(line.height, scale) as i32)
        };
        if y + top >= frame.height as i32 || y + bottom <= 0 {
            continue;
        }
        let (inset, extent) = if wrap && !face.has_stroke_style() {
            (ui_pixels(line.inset, scale), ui_pixels(line.width, scale))
        } else {
            face.horizontal_span(run, scale)
        };
        let extra = full.w.saturating_sub(extent);
        let dx = match align {
            Align::Left => 0,
            Align::Center => extra / 2,
            Align::Right => extra,
        };
        let x = full.x - clip.x + (offset + dx + inset) as i32;
        face.draw_line(frame, run, [x, y], scale, color);
    }
}

pub(super) fn glyph_coverage(glyph: &SpriteFrame, x: u32, y: u32, w: u32, h: u32) -> u8 {
    if w >= glyph.width && h >= glyph.height {
        palette_coverage(glyph_texel(glyph, x, y, w, h))
    } else {
        reduced_coverage(glyph, x, y, w, h)
    }
}

fn glyph_texel(glyph: &SpriteFrame, x: u32, y: u32, w: u32, h: u32) -> Color {
    let sx = (2 * x + 1) * glyph.width / (2 * w);
    let sy = (2 * y + 1) * glyph.height / (2 * h);
    glyph.pixels[(sy * glyph.width + sx) as usize]
}

fn palette_coverage([red, _, _, alpha]: Color) -> u8 {
    (u16::from(red) * u16::from(alpha) / 255) as u8
}

fn reduced_coverage(glyph: &SpriteFrame, x: u32, y: u32, w: u32, h: u32) -> u8 {
    let (left, right) = (x * glyph.width, (x + 1) * glyph.width);
    let (top, bottom) = (y * glyph.height, (y + 1) * glyph.height);
    let mut sum = 0;
    for sy in top / h..bottom.div_ceil(h) {
        let dy = bottom.min((sy + 1) * h) - top.max(sy * h);
        for sx in left / w..right.div_ceil(w) {
            let dx = right.min((sx + 1) * w) - left.max(sx * w);
            sum += dx
                * dy
                * u32::from(palette_coverage(
                    glyph.pixels[(sy * glyph.width + sx) as usize],
                ));
        }
    }
    let area = glyph.width * glyph.height;
    ((sum + area / 2) / area) as u8
}

/// TIG's additive ART blit adds palette intensity times the font tint.
/// The Vulkan additive pipeline sums RGB directly, independent of alpha.
pub(super) fn additive_glyph_coverage(frame: &mut SpriteFrame) {
    for pixel in &mut frame.pixels {
        let coverage = u16::from(pixel[3]);
        for component in &mut pixel[..3] {
            *component = ((u16::from(*component) * coverage + 127) / 255) as u8;
        }
    }
}

pub(super) fn blend_glyph(dst: &mut Color, color: Color, coverage: u8) {
    let alpha = (u32::from(color[3]) * u32::from(coverage) + 127) / 255;
    if alpha == 0 {
        return;
    }
    let background = u32::from(dst[3]) * (255 - alpha);
    let total = alpha * 255 + background;
    for i in 0..3 {
        let sum = u32::from(color[i]) * alpha * 255 + u32::from(dst[i]) * background;
        dst[i] = ((sum + total / 2) / total) as u8;
    }
    dst[3] = ((total + 127) / 255) as u8;
}

pub(super) fn load_glyphs(
    game: &mut Vfs,
    theme: &ThemeSource,
    source: &str,
) -> Result<BTreeMap<char, SpriteFrame>, Box<dyn Error>> {
    let mut files = Vfs::new(Policy::Ordered);
    if let Some(directory) = theme.directory() {
        files.mount_directory(directory)?;
    }
    let mut font_files = FontFiles::default();
    let mut glyphs = BTreeMap::new();
    for ch in font_characters() {
        match font_files.glyph(game, &mut files, source, ch, true) {
            Ok(glyph) => {
                glyphs.insert(ch, glyph);
            }
            Err(error) if source != "bitmap" => return Err(error),
            Err(_) => {}
        }
    }
    Ok(glyphs)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    struct Package(PathBuf);

    impl Package {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "arcanum-hud-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn theme(&self, source: &str) -> Result<Hud, Box<dyn Error>> {
            let path = self.0.join("theme.toml");
            fs::write(&path, source)?;
            Hud::load(
                &ThemeSource::external(path),
                &mut Vfs::new(Policy::Ordered),
                None,
            )
        }
    }

    impl Drop for Package {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const EXAMPLE: &str = include_str!("../../ui/field-notes/theme.toml");

    pub(in crate::viewer) fn readable_hud(game: &mut Vfs) -> Hud {
        readable_hud_with(game, "")
    }

    pub(in crate::viewer) fn preset_hud(source: &ThemeSource, game: &mut Vfs, preset: &str) -> Hud {
        let package = Package::new();
        let path = package.0.join("typography.toml");
        fs::write(&path, format!("preset = '{preset}'")).unwrap();
        Hud::load_with_override(source, game, Some(100), Some(&path)).unwrap()
    }

    pub(in crate::viewer) fn control_rect(hud: &Hud, id: &str) -> Rect {
        hud.components
            .iter()
            .zip(&hud.placed)
            .find_map(|(c, p)| (c.config.id == id).then_some(p.as_ref()?.rect))
            .unwrap_or_else(|| panic!("missing visible control {id}"))
    }

    pub(super) fn readable_hud_with(game: &mut Vfs, roles: &str) -> Hud {
        let package = Package::new();
        let path = package.0.join("typography.toml");
        fs::write(&path, format!("preset = 'readable-classic'\n{roles}")).unwrap();
        Hud::load_with_override(&ThemeSource::hud(), game, Some(175), Some(&path)).unwrap()
    }

    #[test]
    #[ignore = "requires installed Classic atlas and hardware Vulkan"]
    fn installed_m164_coordinate_wells_preserve_mapmain() {
        let mut game =
            Vfs::from_game(std::env::var_os("ARCANUM_GAME_DIR").unwrap(), Policy::Ce).unwrap();
        let package = Package::new();
        let preset = package.0.join("typography.toml");
        fs::write(&preset, "preset = 'readable-classic'").unwrap();
        for user in [None, Some(preset.as_path())] {
            let mut hud =
                Hud::load_with_override(&ThemeSource::map(), &mut game, None, user).unwrap();
            hud.set_map_view(MapView::World);
            for (size, scale) in [
                ((800, 600), 100),
                ((1280, 720), 125),
                ((1365, 813), 150),
                ((1920, 1080), 175),
                ((1027, 711), 75),
            ] {
                hud.set_scale(scale);
                hud.layout(size);
                let frame = hud
                    .components
                    .iter()
                    .position(|c| c.config.id == "frame")
                    .unwrap();
                let base = hud.placed[frame].as_ref().unwrap();
                let (bounds, scale) = (base.full, base.scale);
                let wells = [Binding::MapWest, Binding::MapSouth];
                for (binding, top) in wells.into_iter().zip([159, 191]) {
                    let (r, _) = hud.bounds(binding).unwrap();
                    assert_eq!(
                        r,
                        Rect {
                            x: bounds.x + (707 * scale / 100) as i32,
                            y: bounds.y + (top * scale / 100) as i32,
                            w: 60 * scale / 100,
                            h: 18 * scale / 100,
                        }
                    );
                    assert!(
                        hud.components[hud.bound(binding).unwrap()]
                            .config
                            .fill
                            .is_none()
                    );
                }
                let mut short = None;
                for values in [["7 W", "1 S"], ["1078 W", "1000 S"], ["7 W", "1 S"]] {
                    for (binding, value) in wells.into_iter().zip(values) {
                        hud.set_label(binding, value);
                    }
                    let pixels = wells.map(|b| {
                        &hud.components[hud.bound(b).unwrap()]
                            .art
                            .decoded
                            .frame
                            .pixels
                    });
                    for field in pixels {
                        assert!(field.iter().any(|c| c[3] != 0));
                        assert!(field.iter().any(|c| c[3] == 0));
                    }
                    if values[0] == "7 W" {
                        if let Some(first) = &short {
                            assert_eq!(pixels.map(Clone::clone), *first);
                        } else {
                            short = Some(pixels.map(Clone::clone));
                        }
                    } else if size == (1280, 720) {
                        let with = render_hud(&hud, size);
                        let (without, stride) = render_overlays(
                            size,
                            1,
                            [],
                            hud.draws(false).filter(|d| {
                                !matches!(
                                    d.asset.source.virtual_path.as_str(),
                                    "ui/west" | "ui/south"
                                )
                            }),
                        );
                        let px = |x: i32, y: i32| (y as u32 * stride + x as u32 * 4) as usize;
                        for binding in wells {
                            let (r, _) = hud.bounds(binding).unwrap();
                            let mut changed = 0;
                            for y in r.y - 5..r.y + r.h as i32 + 6 {
                                for x in r.x - 30..r.x + r.w as i32 + 10 {
                                    let i = px(x, y);
                                    if with.0[i..i + 4] != without[i..i + 4] {
                                        assert!(r.contains((x as u32, y as u32)));
                                        assert!(
                                            without[i..i + 3].iter().all(|&c| c <= 1),
                                            "overwrote ornament at {x},{y}: {:?}",
                                            &without[i..i + 3]
                                        );
                                        changed += 1;
                                    }
                                }
                            }
                            assert!(changed > 30);
                        }
                        capture_panel(
                            if user.is_some() {
                                "coordinates-readable"
                            } else {
                                "coordinates-original"
                            },
                            size,
                            with,
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn atlas_descriptions_respect_the_packages_message_layout() {
        let package = Package::new();
        let field = r#"
name = "Atlas message fixture"
[fonts.body]
source = "bitmap"
color = [255, 255, 255, 255]
[[hud]]
id = "message"
size = [128, 40]
binding = "inventory-hover"
font = "body"
"#;
        for (setting, centered) in [("", false), ("center_map_descriptions = true", true)] {
            let mut hud = package.theme(&format!("{field}{setting}")).unwrap();
            hud.layout((800, 600));
            assert!(hud.set_map_feedback("Tarant", true));
            let bounds = ink_bounds(&hud.draws(false).next().unwrap().asset.decoded.frame).unwrap();
            if centered {
                assert!(bounds.x.abs_diff(128 - bounds.x - bounds.w as i32) <= 1);
                assert!(bounds.y.abs_diff(40 - bounds.y - bounds.h as i32) <= 1);
            } else {
                assert!(bounds.x < 5 && bounds.y < 5);
            }
            hud.set_label(Binding::InventoryHover, "");
            assert!(hud.draws(false).next().is_none());
        }
        let mut hidden = package.theme(&format!("{field}hidden = true")).unwrap();
        hidden.layout((800, 600));
        assert!(!hidden.set_map_feedback("Tarant", true));
    }

    #[test]
    #[ignore = "requires installed Classic HUD, Tarant and the housesign save"]
    fn installed_m173_address_hud() {
        use crate::viewer::interaction_tests::{resources, scene};
        use arcanum_rs::content::{maps::Catalog, save, travel::Clock};

        let saved = save::Store::user()
            .unwrap()
            .load("000000000000000018f385bf7afac7c90001f96c00000002")
            .unwrap();
        let mut world = scene(saved.tile, Some(&saved));
        world.set_game_hour(Clock::from_save(saved.clock).hour(Duration::ZERO));
        let mut reader = InventoryReader::new(resources());
        let maps = Catalog::load(reader.resources()).unwrap();
        let files = maps
            .find(&saved.map)
            .unwrap()
            .files(reader.resources())
            .unwrap();
        let mut camera = files.bounds().camera(saved.tile).unwrap();
        camera.follow(saved.camera_offset.unwrap());
        let size = (1280, 720);
        // Exposed pixel of the plaque beside the player at the saved camera offset.
        world.update_hover(
            Some((730, 287)),
            size,
            &camera,
            Duration::ZERO,
            Some(&mut reader),
        );
        let exam = reader.examined_object(&mut world).unwrap();
        assert_eq!(exam.townmark.unwrap().1, (61995, 65605));
        for mut hud in [
            Hud::load(&ThemeSource::hud(), reader.resources(), Some(100)).unwrap(),
            readable_hud(reader.resources()),
        ] {
            hud.layout(size);
            assert_eq!(hud.object_context(Some(&exam)).as_deref(), Some(""));
            let i = hud.placed_bound(Binding::ObjectContext).unwrap();
            let component = &hud.components[i];
            assert_eq!(component.label.as_ref().unwrap().value, exam.name);
            let [width, height] = component.config.size;
            assert!((1..=height).contains(&component.text_height(width)));
            assert!(ink_bounds(&component.art.decoded.frame).is_some());
            hud.object_context(None);
            assert!(hud.components[i].label.as_ref().unwrap().value.is_empty());
        }
    }

    #[test]
    #[ignore = "requires installed Classic HUD and Flare12 ART"]
    fn installed_map_description_centers_ink_in_classic_message_frame() {
        let mut game =
            Vfs::from_game(std::env::var_os("ARCANUM_GAME_DIR").unwrap(), Policy::Ce).unwrap();
        for readable in [false, true] {
            let mut hud = if readable {
                readable_hud(&mut game)
            } else {
                Hud::load(&ThemeSource::hud(), &mut game, None).unwrap()
            };
            for (size, scale) in [((1280, 720), 125), ((1920, 1080), 175)] {
                hud.set_scale(scale);
                hud.layout_with_panel(size, [800, 400]);
                let (panel, _) = hud.bounds(Binding::FeedbackPanel).unwrap();
                for (description, expect_rows) in [
                    ("Tarant   ", 1),
                    ("A great city\nby the river.  ", 2),
                    (
                        "A road follows the river through the old city and into the hills outside the western gates.",
                        0,
                    ),
                ] {
                    assert!(hud.set_map_feedback(description, true));
                    let draw = hud
                        .draws(false)
                        .find(|d| d.asset.source.virtual_path == "ui/inventory-hover")
                        .unwrap();
                    assert_eq!(
                        draw.rect,
                        [
                            panel.x as f32,
                            panel.y as f32,
                            panel.w as f32,
                            panel.h as f32
                        ]
                    );
                    let image = &draw.asset.decoded.frame;
                    let bounds = ink_bounds(image).unwrap();
                    assert!(
                        (bounds.y - (image.height as i32 - bounds.y - bounds.h as i32)).abs() <= 1
                    );
                    // Measure the actual painted rows independently of the layout metrics.
                    let mut row_extents: Vec<(usize, usize)> = Vec::new();
                    let mut new_line = true;
                    for row in image.pixels.chunks_exact(image.width as usize) {
                        if let Some(left) = row.iter().position(|p| p[3] != 0) {
                            let right = row.iter().rposition(|p| p[3] != 0).unwrap();
                            if new_line {
                                row_extents.push((left, right));
                            } else {
                                let extent = row_extents.last_mut().unwrap();
                                extent.0 = extent.0.min(left);
                                extent.1 = extent.1.max(right);
                            }
                            new_line = false;
                        } else {
                            new_line = true;
                        }
                    }
                    if expect_rows == 0 {
                        assert!(row_extents.len() > 1);
                    } else {
                        assert_eq!(row_extents.len(), expect_rows);
                    }
                    for (left, right) in row_extents {
                        assert!(left.abs_diff(image.width as usize - 1 - right) <= 1);
                    }
                }
                hud.set_map_feedback("Tarant   ", true);
                hud.set_label(Binding::InventoryHover, "Tarant   ");
                let ordinary = hud
                    .draws(false)
                    .find(|d| d.asset.source.virtual_path == "ui/inventory-hover")
                    .unwrap();
                let bounds = ink_bounds(&ordinary.asset.decoded.frame).unwrap();
                assert!(bounds.x < 10 && bounds.y < 20);
            }
        }
    }

    #[test]
    fn narrow_classic_counters_fit_complete_values_at_widescreen_scales() {
        let theme = parse(include_str!("../../ui/classic/theme.toml")).unwrap();
        let package = Package::new();
        let path = package.0.join("typography.toml");
        fs::write(
            &path,
            "preset = 'readable-classic'\n[roles.inventory]\nsize = 32",
        )
        .unwrap();
        let mut typography =
            Typography::load(&ThemeSource::hud(), Some("typography.toml"), Some(&path)).unwrap();
        for id in [
            "inventory-gold",
            "inventory-arrows",
            "inventory-bullets",
            "inventory-charges",
            "inventory-fuel",
            "merchant-gold",
            "inventory-defense",
        ] {
            let field = theme.hud.iter().find(|c| c.id == id).unwrap();
            let [w, h] = field.size;
            let style = &theme.fonts[field.font.as_ref().unwrap()];
            let role = field.role.as_deref().or(style.role.as_deref());
            assert_eq!(role, Some("inventory"));
            let face = typography.label_face(role, Some(h)).unwrap();
            for value in ["0", "999", "1234567890", "18446744073709551615"] {
                for scale in [100, 120, 175] {
                    let text = typography.fit_line(face.text(value, style.clone()), w, scale);
                    let line = text.lines(w, false, 100).next().unwrap();
                    assert_eq!(line.glyphs.len(), value.len());
                    assert!(line.height <= h, "{id} {value}");
                    let rect = Rect {
                        x: 0,
                        y: 0,
                        w: w * scale / 100,
                        h: h * scale / 100,
                    };
                    let mut frame = sprite([rect.w, rect.h], [0; 4]);
                    draw_text(&mut frame, &text, field, rect, rect, scale);
                    assert!(frame.pixels.iter().any(|p| p[3] > 0));
                    // Repaint in a larger target with the same alignment. Any
                    // lost end-digit ink would now appear outside the field.
                    let mut padded = sprite([rect.w + 8, rect.h + 8], [0; 4]);
                    draw_text(
                        &mut padded,
                        &text,
                        field,
                        Rect { x: 4, y: 4, ..rect },
                        rect,
                        scale,
                    );
                    assert_eq!(
                        frame.pixels.iter().filter(|p| p[3] > 0).count(),
                        padded.pixels.iter().filter(|p| p[3] > 0).count(),
                        "{id} {value} at {scale}%"
                    );
                }
            }
        }
    }

    pub(super) fn render_hud(hud: &Hud, size: (u32, u32)) -> (Vec<u8>, u32) {
        render_hud_zoom(hud, size, 1)
    }

    #[test]
    fn typography_override_resolves_paths_sizes_missing_files_and_original_art() {
        let package = Package::new();
        let user = Package::new();
        let source = ThemeSource::external(package.0.join("theme.toml"));
        let path = user.0.join("typography.toml");
        fs::copy(
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/ui/classic/fonts/ebgaramond.ttf"
            ),
            package.0.join("package.ttf"),
        )
        .unwrap();
        fs::copy(package.0.join("package.ttf"), user.0.join("personal.ttf")).unwrap();
        fs::write(
            package.0.join("typography.toml"),
            r#"
preset = "original-classic"
[roles.book]
file = "package.ttf"
size = 18
[roles.dialogue]
file = "unused.ttf"
size = 15
"#,
        )
        .unwrap();
        fs::write(
            &path,
            r#"
preset = "readable-classic"
[roles.book]
size = 24
[roles.dialogue]
file = "personal.ttf"
[roles.hud]
file = "missing.ttf"
"#,
        )
        .unwrap();
        let load = || Typography::load(&source, Some("typography.toml"), Some(&path)).unwrap();
        let mut typefaces = load();
        let diag = typefaces.diagnostic();
        assert_eq!(
            diag["outlines"]["book"]["file"],
            package.0.join("package.ttf").to_str().unwrap()
        );
        assert_eq!(diag["outlines"]["book"]["size"], 24);
        assert_eq!(
            diag["outlines"]["dialogue"]["file"],
            user.0.join("personal.ttf").to_str().unwrap()
        );
        assert_eq!(diag["outlines"]["dialogue"]["size"], 15);
        assert!(typefaces.face(Some("hud")).is_none());
        let fitted = typefaces.label_face(Some("book"), Some(17)).unwrap();
        assert!(fitted.pitch <= 17 && fitted.pitch < typefaces.face(Some("book")).unwrap().pitch);
        assert!(Arc::ptr_eq(
            typefaces.face(Some("book.title")).unwrap(),
            typefaces.face(Some("book")).unwrap()
        ));
        fs::write(&path, "preset='original-classic'\n[roles.telegram]\nfile='bundled:fonts/pinyonscript.ttf'\nsize=48\n[roles.handwritten]\nfile='personal.ttf'").unwrap();
        let original = load();
        for role in ["book", "telegram", "handwritten"] {
            assert!(original.face(Some(role)).is_none());
        }
    }

    #[test]
    fn semantic_typography_keeps_the_selected_family_and_inherits_each_style() {
        let package = Package::new();
        let path = package.0.join("personal.toml");
        let load = |config| {
            fs::write(&path, format!("preset='readable-classic'\n{config}")).unwrap();
            Typography::load(&ThemeSource::hud(), Some("typography.toml"), Some(&path))
        };
        let defaults = load("").unwrap();
        let diag = defaults.diagnostic();
        for (role, size) in [
            ("inventory.title", 15),
            ("inventory.body", 13),
            ("inventory.meta", 12),
            ("book.title", 17),
            ("book.body", 15),
            ("telegram", 15),
            ("character.heading", 16),
            ("character.body", 14),
            ("character.stats", 13),
            ("worldmap", 15),
            ("dialogue.speech", 15),
            ("dialogue.responses", 15),
        ] {
            let face = &diag["outlines"][role];
            assert!(
                face["file"]
                    .as_str()
                    .unwrap()
                    .ends_with("fonts/imfellenglish.ttf"),
                "{role}"
            );
            assert_eq!(face["size"], size);
            assert_eq!(face["weight"], 400);
        }
        for (role, file, size) in [
            ("handwritten", "fonts/pinyonscript.ttf", 18),
            ("newspaper", "fonts/ebgaramond.ttf", 15),
        ] {
            assert!(
                diag["outlines"][role]["file"]
                    .as_str()
                    .unwrap()
                    .ends_with(file)
            );
            assert_eq!(diag["outlines"][role]["size"], size);
        }
        let styled = load(
            r#"
[roles.inventory]
size = 19
weight = 'bold'
bold_file = 'missing-bold.otf'
color = [33,44,55,255]
line_gap = 3
[roles.inventory.title]
size = 22
[roles.inventory.meta]
file = ''
[roles.responses]
size = 21
[roles.hud]
size = 12
[roles.character.stats]
size = 14
[roles.telegram]
file = 'bundled:fonts/pinyonscript.ttf'
size = 23
weight = 'bold'
bold_file = 'bundled:fonts/ebgaramond.ttf'
line_gap = 4
color = [30,40,50,255]
"#,
        )
        .unwrap();
        let diag = styled.diagnostic();
        assert_eq!(diag["outlines"]["inventory.title"]["size"], 22);
        assert_eq!(diag["outlines"]["inventory.body"]["size"], 19);
        assert_eq!(diag["outlines"]["dialogue.responses"]["size"], 21);
        assert_eq!(diag["outlines"]["character.body"]["size"], 12);
        assert_eq!(diag["outlines"]["character.stats"]["size"], 14);
        assert_eq!(diag["outlines"]["inventory.title"]["weight"], 400);
        assert!(styled.face(Some("inventory.meta")).is_none());
        let font = parse(EXAMPLE).unwrap().fonts.remove("controls").unwrap();
        let wire = styled.style(Some("telegram"), font.clone());
        assert_eq!((wire.color, wire.line_gap), ([30, 40, 50, 255], 4));
        assert_eq!(diag["outlines"]["telegram"]["size"], 23);
        assert_eq!(
            diag["outlines"]["telegram"]["file"],
            "bundled:fonts/ebgaramond.ttf"
        );
        assert_eq!(diag["outlines"]["handwritten"]["size"], 18);
        let style = styled.style(Some("inventory.title"), font);
        assert_eq!(style.color, [33, 44, 55, 255]);
        let text = styled
            .face(Some("inventory.title"))
            .unwrap()
            .text("one\ntwo", style);
        assert_eq!(text.height(200, true, 100), 2 * text.native_height + 3);
        assert!(load("[roles.book.title]\nweight='heavy'").is_err());
    }

    #[test]
    fn creation_description_fits_all_lines_and_keeps_heading_swashes() {
        let package = Package::new();
        let path = package.0.join("personal.toml");
        fs::write(
            &path,
            "preset='readable-classic'\n[roles.character]\nsize=40\nline_gap=3",
        )
        .unwrap();
        let mut t =
            Typography::load(&ThemeSource::hud(), Some("typography.toml"), Some(&path)).unwrap();
        let font = parse(EXAMPLE).unwrap().fonts.remove("controls").unwrap();
        let face = t.face(Some("character.body")).unwrap().clone();
        let text = face.text(
            &"Background description with long words and modifiers. ".repeat(9),
            t.style(Some("character.body"), font.clone()),
        );
        assert!(text.height(395, true, 100) > 182);
        let value = text.glyphs.value();
        let fitted = t.fit_wrapped(text, [395, 182]);
        assert_eq!(fitted.glyphs.value(), value);
        assert!(fitted.height(395, true, 100) <= 182);
        let lines: Vec<_> = fitted.lines(395, true, 100).collect();
        assert!(lines.len() > 1 && lines.iter().all(|l| l.width <= 395));
        for scale in [120, 175] {
            let h = ui_pixels(19, scale);
            let (heading, y) = t.fit_heading(face.text("Jig", font.clone()), h, scale);
            let full = Rect { x: 0, y, w: 180, h };
            let clip = Rect { y: 0, ..full };
            let mut field = sprite([180, h], [0; 4]);
            draw_outline(
                &mut field,
                &heading,
                (Align::Center, false, 100),
                full,
                clip,
                scale,
                ([255; 4], 0),
            );
            let mut padded = sprite([180, h + 16], [0; 4]);
            draw_outline(
                &mut padded,
                &heading,
                (Align::Center, false, 100),
                Rect { y: y + 8, ..full },
                clip,
                scale,
                ([255; 4], 0),
            );
            let count = |s: &SpriteFrame| s.pixels.iter().filter(|p| p[3] > 0).count();
            assert!(count(&field) > 0 && count(&field) == count(&padded));
        }
    }

    #[test]
    fn explicit_bold_and_variable_weights_shape_measure_and_rasterize_the_selected_face() {
        let package = Package::new();
        let path = package.0.join("personal.toml");
        fs::copy(
            "ui/classic/fonts/librebaskerville.ttf",
            package.0.join("my-bold.ttf"),
        )
        .unwrap();
        fs::write(
            &path,
            r#"
preset='readable-classic'
[roles.book]
file='bundled:fonts/librebaskerville.ttf'
size=24
[roles.book.title]
weight='bold'
[roles.inventory]
file='bundled:fonts/librebaskerville.ttf'
bold_file='my-bold.ttf'
weight='bold'
[roles.inventory.body]
file='bundled:fonts/imfellenglish.ttf'
[roles.hud]
file='bundled:fonts/imfellenglish.ttf'
size=13
"#,
        )
        .unwrap();
        let mut typography =
            Typography::load(&ThemeSource::hud(), Some("typography.toml"), Some(&path)).unwrap();
        let diag = typography.diagnostic();
        assert_eq!(diag["outlines"]["book.title"]["weight"], 700);
        assert_eq!(diag["outlines"]["book.body"]["weight"], 400);
        assert_eq!(
            diag["outlines"]["inventory.title"]["file"],
            package.0.join("my-bold.ttf").to_str().unwrap()
        );
        assert_eq!(diag["outlines"]["inventory.body"]["weight"], 400);
        let regular = typography.face(Some("book.body")).unwrap().clone();
        let bold = typography.face(Some("book.title")).unwrap().clone();
        assert!(!Arc::ptr_eq(&regular, &bold));
        let font = parse(EXAMPLE).unwrap().fonts.remove("controls").unwrap();
        let shape = |face: &Arc<Face>| {
            let width = |s| {
                face.text(s, font.clone())
                    .lines(200, false, 100)
                    .next()
                    .unwrap()
                    .advance
            };
            assert!(width("AV") < width("A") + width("V"));
            let t = face.text("AVATAR", font.clone());
            let mut image = sprite([200, 40], [0; 4]);
            let r = Rect {
                x: 0,
                y: 0,
                w: 200,
                h: 40,
            };
            draw_text_colored(
                &mut image,
                &t,
                (Align::Left, false),
                r,
                r,
                100,
                ([255; 4], 0),
            );
            (width("AVATAR"), image.pixels)
        };
        let (w1, ink1) = shape(&regular);
        let (w2, ink2) = shape(&bold);
        assert_ne!(w1, w2);
        assert_ne!(ink1, ink2);
        for role in ["book.title", "book.body"] {
            let fitted = typography.label_face(Some(role), Some(18)).unwrap();
            assert!(Arc::ptr_eq(
                &fitted,
                &typography.label_face(Some(role), Some(18)).unwrap()
            ));
        }
        assert!(!Arc::ptr_eq(
            &typography.label_face(Some("book.title"), Some(18)).unwrap(),
            &typography.label_face(Some("book.body"), Some(18)).unwrap()
        ));
    }

    #[test]
    fn outline_layout_shapes_kerned_pairs_overhangs_ligatures_and_missing_glyphs() {
        let user = Package::new();
        let path = user.0.join("typography.toml");
        fs::write(
            &path,
            "preset = 'readable-classic'\n[roles.dialogue]\nfile = 'bundled:fonts/librebaskerville.ttf'\nsize = 20\n[roles.book]\nsize = 18",
        )
        .unwrap();
        let typography =
            Typography::load(&ThemeSource::hud(), Some("typography.toml"), Some(&path)).unwrap();
        let font = parse(EXAMPLE).unwrap().fonts.remove("controls").unwrap();
        let face = typography.face(Some("dialogue")).unwrap();
        let measure = |s: &str| {
            face.text(s, font.clone())
                .lines(200, false, 100)
                .next()
                .unwrap()
        };
        assert_eq!(measure("AVATAR").advance, 88); // OpenType GPOS, 87.86 px at 20 ppem
        let office = face.text("office work\n", font.clone());
        let mut lines = office.lines(measure("office").width, true, 100);
        let first = lines.next().unwrap();
        assert_eq!(office.slice(first.glyphs).glyphs.value(), "office");
        assert_eq!(lines.last().unwrap().width, 0);
        let raster = |s: &str, scale| {
            let face = typography.face(Some("book")).unwrap();
            let text = face.text(s, font.clone());
            let line = text.lines(100, false, 100).next().unwrap();
            let rect = Rect {
                x: 0,
                y: 0,
                w: ui_pixels(line.width, scale),
                h: ui_pixels(line.height, scale),
            };
            let mut ink = sprite([rect.w, rect.h], [0; 4]);
            draw_text_colored(
                &mut ink,
                &text,
                (Align::Center, false),
                rect,
                rect,
                scale,
                ([255; 4], 0),
            );
            (line, ink)
        };
        let (line, one) = raster("J", 100);
        assert!(line.inset > 0);
        assert!(
            one.pixels
                .chunks_exact(one.width as usize)
                .any(|row| row[0][3] != 0)
        );
        let (_, two) = raster("J", 200);
        assert_eq!(two.height, one.height * 2);
        assert!(
            two.pixels
                .as_chunks::<2>()
                .0
                .iter()
                .any(|p| p[0][3] != p[1][3])
        );
        let (_, missing) = raster("\u{10ffff}", 100);
        assert!(missing.pixels.iter().any(|p| p[3] > 0));
    }

    pub(super) fn render_hud_zoom(hud: &Hud, size: (u32, u32), zoom: u8) -> (Vec<u8>, u32) {
        render_scene(hud, size, zoom, [])
    }

    #[test]
    #[ignore = "requires installed Classic HUD data"]
    fn installed_replacement_combat_font_rasterizes_at_world_zoom_and_reuses_fading_captions() {
        use arcanum_rs::content::world::{CombatCaption, CombatLabel};
        let package = Package::new();
        let personal = std::env::var_os("ARCANUM_TEST_OUTLINE_FONT")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ui/classic/fonts/ebgaramond.ttf")
            });
        fs::copy(personal, package.0.join("caption-font")).unwrap();
        let override_path = package.0.join("typography.toml");
        fs::write(
            &override_path,
            "preset = 'readable-classic'\n[roles.combat]\nfile = 'caption-font'\nsize = 18",
        )
        .unwrap();
        let mut game =
            Vfs::from_game(std::env::var_os("ARCANUM_GAME_DIR").unwrap(), Policy::Ce).unwrap();
        let mut hud = Hud::load_with_override(
            &ThemeSource::hud(),
            &mut game,
            Some(175),
            Some(&override_path),
        )
        .unwrap();
        let line = |opacity| {
            vec![CombatLabel {
                caption: CombatCaption::Damage {
                    health: 17,
                    fatigue: 0,
                },
                color: [255; 3],
                anchor: (30, 40),
                opacity,
            }]
        };
        use crate::viewer::Zoom;
        let one = hud.combat_captions(line(255), Zoom::One).pop().unwrap().0;
        let two = hud.combat_captions(line(255), Zoom::Two).pop().unwrap().0;
        assert_eq!(two.decoded.frame.height, 2 * one.decoded.frame.height);
        assert!(
            two.decoded
                .frame
                .pixels
                .iter()
                .any(|p| p[0] == 255 && p[3] > 0)
        );
        let (faded, _, opacity) = hud.combat_captions(line(128), Zoom::Two).pop().unwrap();
        assert!(Arc::ptr_eq(&two, &faded));
        assert_eq!(opacity, 128);
    }

    pub(super) fn render_scene<'a>(
        hud: &'a Hud,
        size: (u32, u32),
        zoom: u8,
        draws: impl IntoIterator<Item = arcanum_rs::content::world::WorldDraw<'a>>,
    ) -> (Vec<u8>, u32) {
        render_overlays(size, zoom, draws, hud.draws(false))
    }

    pub(in crate::viewer) fn render_overlays<'a>(
        size: (u32, u32),
        zoom: u8,
        draws: impl IntoIterator<Item = arcanum_rs::content::world::WorldDraw<'a>>,
        overlays: impl IntoIterator<Item = OverlayDraw<'a>>,
    ) -> (Vec<u8>, u32) {
        use arcanum_rs::gpu::{Compositor, hardware_adapter, instance, read_buffer};
        use wgpu::{TextureFormat, TextureUsages};

        // Each offscreen frame owns a fresh device. Keep its entire lifetime
        // serial even when the test runner overlaps different HUD fixtures.
        static OFFSCREEN: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _frame = OFFSCREEN.lock().unwrap();
        let adapter = hardware_adapter(&instance(), None).unwrap();
        let format = TextureFormat::Rgba8Unorm;
        let mut gpu = Compositor::new(&adapter, format, false).unwrap();
        gpu.prepare_with_overlay(
            size,
            crate::viewer::Zoom::try_from(f64::from(zoom)).unwrap(),
            draws,
            overlays,
        )
        .unwrap();
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Classic HUD regression"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        gpu.encode(
            &mut encoder,
            &target.create_view(&Default::default()),
            [255, 0, 255],
        )
        .unwrap();
        let (buffer, stride) =
            crate::viewer::gpu::copy_pixels(&gpu.device, &mut encoder, &target, size);
        (
            read_buffer(&gpu.device, &buffer, gpu.queue.submit([encoder.finish()])).unwrap(),
            stride,
        )
    }

    pub(in crate::viewer) fn capture_panel(
        name: &str,
        size: (u32, u32),
        (pixels, stride): (Vec<u8>, u32),
    ) {
        if let Some(dir) = std::env::var_os("ARCANUM_TYPOGRAPHY_CAPTURES") {
            let path = PathBuf::from(dir).join(format!("{name}-{}.png", size.0));
            crate::viewer::gpu::write_png(
                fs::File::create(path).unwrap(),
                &pixels,
                stride,
                size,
                wgpu::TextureFormat::Rgba8Unorm,
            )
            .unwrap();
        }
    }

    #[test]
    #[ignore = "requires installed Classic data and hardware Vulkan"]
    fn installed_typography_presets_at_widescreen_reading_sizes() {
        use arcanum_rs::content::{
            maps,
            world::{InventoryReader, WorldStream},
            written::{Kind, Request},
        };
        let dir = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let game = || Vfs::from_game(&dir, Policy::Ce).unwrap();
        let mut vfs = game();
        let maps = maps::Catalog::load(&mut vfs).unwrap();
        let map = maps.find("5000").unwrap();
        let region = map.files(&mut vfs).unwrap().bounds();
        let tile = (92960, 82595);
        let mut camera = region.camera(tile).unwrap();
        let mut stream = WorldStream::new(vfs, map.directory.clone(), region, tile)
            .unwrap()
            .with_player()
            .unwrap()
            .with_lighting(12)
            .unwrap();
        stream.prepare(&camera, (1280, 720)).unwrap();
        let mut world = stream.into_interactive(|| {}, false).unwrap();
        world.start_player().unwrap();
        let mut reader = InventoryReader::new(game());
        // Virgil's opening conversation also adds the first quest to the journal.
        reader
            .talk_to_actor(&mut world, "2:a09dcd637a15d4118f1d00e02920220c")
            .unwrap();
        assert_eq!(world.conversation().unwrap().turn.line, 1);
        // A populated logbook fixture exercises wrapping and the completed strike.
        // Reuse the installed entry's save format and the catalog's actual descriptions.
        let mut state = world.script_state().clone();
        let mut ledger = serde_json::to_value(&state.quests).unwrap();
        for (i, id) in [1004, 1005, 1013].into_iter().enumerate() {
            let mut quest = ledger["player"]["1010"].clone();
            quest["minute"] = serde_json::json!(1440 + 300 * i);
            if i == 1 {
                quest["state"] = serde_json::json!("completed");
            }
            ledger["player"][id.to_string()] = quest;
        }
        state.quests = serde_json::from_value(ledger).unwrap();
        world.restore_script_state(state);
        let package = Package::new();
        let user = package.0.join("typography.toml");
        let mut evidence = BTreeMap::new();
        for preset in ["original-classic", "readable-classic"] {
            fs::write(&user, format!("preset = \"{preset}\"")).unwrap();
            let mut hud = Hud::load_with_override(
                &ThemeSource::hud(),
                reader.resources(),
                Some(125),
                Some(&user),
            )
            .unwrap();
            let readable = preset == "readable-classic";
            for (size, requested, zoom) in [((1280, 720), 125, 1_u8), ((1920, 1080), 175, 2)] {
                hud.set_scale(requested);
                let viewport = (size.0 / u32::from(zoom), size.1 / u32::from(zoom));
                camera.resize(viewport);
                hud.refresh_player_hud(&world);
                hud.layout(size);
                let at = world.dialogue_anchor().map(|(x, y)| {
                    let (cx, cy) = camera.position();
                    (
                        (x - cx) * i32::from(zoom) + size.0 as i32 / 2,
                        (y - cy) * i32::from(zoom) + size.1 as i32 / 2,
                    )
                });
                hud.set_dialogue(world.conversation(), None, at, size);
                let capture = |world: &InteractiveWorld, hud: &Hud, panel: &str| {
                    let (pixels, stride) = render_scene(
                        hud,
                        size,
                        zoom,
                        world.visible_assets_at(&camera, viewport, Duration::ZERO),
                    );
                    if let Some(dir) = std::env::var_os("ARCANUM_TYPOGRAPHY_CAPTURES") {
                        let path =
                            PathBuf::from(dir).join(format!("{panel}-{}-{preset}.png", size.0));
                        crate::viewer::gpu::write_png(
                            fs::File::create(path).unwrap(),
                            &pixels,
                            stride,
                            size,
                            wgpu::TextureFormat::Rgba8Unorm,
                        )
                        .unwrap();
                    }
                    use std::hash::{Hash, Hasher};
                    let mut hasher = std::collections::hash_map::DefaultHasher::new();
                    pixels.hash(&mut hasher);
                    hasher.finish()
                };
                let mut compare = |panel, pixels| {
                    if readable {
                        assert_ne!(evidence.get(&(size, panel)), Some(&pixels), "{panel}");
                    } else {
                        evidence.insert((size, panel), pixels);
                    }
                };
                compare("virgil", capture(&world, &hud, "virgil"));
                let index = hud
                    .components
                    .iter()
                    .position(|c| c.config.response == Some(1))
                    .unwrap();
                let p = hud.placed[index].as_ref().unwrap();
                assert_eq!(
                    hud.dialogue_choice((p.rect.x as u32 + 1, (p.rect.y as u32 + p.rect.h) - 1)),
                    Some(1)
                );
                if readable {
                    assert_eq!(hud.components[index].art.decoded.frame.height, p.full.h);
                    assert!(hud.components[index].text_height(388) > 16);
                }
                let cached = hud.components[index].art.clone();
                hud.set_dialogue(world.conversation(), None, at, size);
                assert!(Arc::ptr_eq(&cached, &hud.components[index].art));
                hud.set_dialogue(None, None, None, size);
                hud.toggle_journal(&mut world);
                hud.refresh_journal(&reader.quest_catalog, &world);
                hud.layout(size);
                assert!(
                    hud.journal_diagnostic()["entries"][0]
                        .as_str()
                        .is_some_and(|s| s.len() > 40)
                );
                let journal = hud.bound(Binding::JournalLeft).unwrap();
                let page = hud.placed[journal].as_ref().unwrap();
                if readable {
                    assert_eq!(hud.components[journal].art.decoded.frame.width, page.full.w);
                }
                compare("journal", capture(&world, &hud, "journal"));
                hud.close_journal();
                let request = Request {
                    kind: Kind::Book,
                    start: 1410,
                    vendigroth: false,
                };
                hud.open_written(&mut reader, &world.progression_rules().interface, request)
                    .unwrap();
                hud.layout(size);
                let ink = hud.bound(Binding::WrittenText).unwrap();
                if readable {
                    assert_eq!(
                        hud.components[ink].art.decoded.frame.width,
                        hud.placed[ink].as_ref().unwrap().full.w
                    );
                }
                compare("book", capture(&world, &hud, "book"));
                let mut words = String::new();
                loop {
                    let spread = hud.written.as_ref().unwrap().diagnostic();
                    for line in spread["lines"].as_array().unwrap() {
                        words.extend(line.as_str().unwrap().split_whitespace());
                    }
                    if !hud.written_action_visible(Some(Action::WrittenNext)) {
                        break;
                    }
                    hud.turn_written(Action::WrittenNext);
                }
                assert_eq!(
                    words,
                    reader
                        .written_document(request)
                        .unwrap()
                        .body
                        .iter()
                        .flat_map(|p| p.text.split_whitespace())
                        .collect::<String>()
                );
                for (panel, kind, start, vendigroth) in [
                    ("joachim-note", Kind::Note, 1080, false),
                    ("mingorad-note", Kind::Note, 1180, false),
                    ("tarantian", Kind::Newspaper, 1090, false),
                    ("franklin-payne", Kind::Newspaper, 5150, false),
                    ("vendigroth-times", Kind::Newspaper, 1300, true),
                    ("eakins-telegram", Kind::Telegram, 1050, false),
                    ("schuyler-telegram", Kind::Telegram, 1030, false),
                ] {
                    hud.open_written(
                        &mut reader,
                        &world.progression_rules().interface,
                        Request {
                            kind,
                            start,
                            vendigroth,
                        },
                    )
                    .unwrap();
                    hud.layout(size);
                    compare(panel, capture(&world, &hud, panel));
                }
                hud.close_written();
            }
        }
    }

    #[test]
    #[ignore = "requires installed Classic data and hardware Vulkan"]
    fn installed_schematic_intro_pages_at_widescreen_viewports() {
        use arcanum_rs::content::{maps, world::WorldStream};
        use std::time::Duration;

        let root = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let game = || Vfs::from_game(&root, Policy::Ce).unwrap();
        let mut vfs = game();
        let maps = maps::Catalog::load(&mut vfs).unwrap();
        let map = maps.find("5000").unwrap();
        let region = map.files(&mut vfs).unwrap().bounds();
        let tile = (92960, 82595);
        let mut camera = region.camera(tile).unwrap();
        let mut stream = WorldStream::new(vfs, map.directory.clone(), region, tile)
            .unwrap()
            .with_player()
            .unwrap()
            .with_lighting(12)
            .unwrap();
        stream.prepare(&camera, (1280, 720)).unwrap();
        let mut world = stream.into_interactive(|| {}, false).unwrap();
        world.start_player().unwrap();
        let mut reader = arcanum_rs::content::world::InventoryReader::new(game());
        let package = Package::new();
        let user = package.0.join("typography.toml");
        let mut images = BTreeMap::new();

        for preset in ["original-classic", "readable-classic"] {
            fs::write(&user, format!("preset = \"{preset}\"")).unwrap();
            let mut hud = Hud::load_with_override(
                &ThemeSource::hud(),
                reader.resources(),
                Some(125),
                Some(&user),
            )
            .unwrap();
            for (size, requested, zoom) in [((1280, 720), 125, 1_u8), ((1920, 1080), 175, 2)] {
                hud.set_scale(requested);
                let viewport = (size.0 / u32::from(zoom), size.1 / u32::from(zoom));
                camera.resize(viewport);
                hud.sheet_action(Action::ToggleSchematics, &mut world, &mut reader);

                for (discipline, name) in [
                    "herbology",
                    "chemistry",
                    "electric",
                    "explosives",
                    "gunsmithy",
                    "mechanical",
                    "smithy",
                    "therapeutics",
                ]
                .into_iter()
                .enumerate()
                {
                    hud.sheet_action(
                        Action::Sheet(sheet::Control::Discipline(discipline)),
                        &mut world,
                        &mut reader,
                    );
                    hud.refresh_sheet(&mut reader, &world);
                    hud.layout(size);
                    let state = hud.sheet_diagnostic();
                    assert_eq!(state["open"], true);
                    assert_eq!(state["discipline"], discipline);
                    assert_eq!(state["schematic_rank"], 0);
                    assert_eq!(state["schematic_intro"], true);
                    let feedback = state["feedback"].clone();
                    hud.sheet_action(
                        Action::Sheet(sheet::Control::Combine),
                        &mut world,
                        &mut reader,
                    );
                    assert_eq!(hud.sheet_diagnostic()["feedback"], feedback);

                    let (pixels, stride) = render_scene(
                        &hud,
                        size,
                        zoom,
                        world.visible_assets_at(&camera, viewport, Duration::ZERO),
                    );
                    if let Some(dir) = std::env::var_os("ARCANUM_TYPOGRAPHY_CAPTURES") {
                        let path = PathBuf::from(dir)
                            .join(format!("schematic-{name}-{}-{preset}.png", size.0));
                        crate::viewer::gpu::write_png(
                            fs::File::create(path).unwrap(),
                            &pixels,
                            stride,
                            size,
                            wgpu::TextureFormat::Rgba8Unorm,
                        )
                        .unwrap();
                    }
                    use std::hash::{Hash, Hasher};
                    let mut hasher = std::collections::hash_map::DefaultHasher::new();
                    pixels.hash(&mut hasher);
                    let key = (size, discipline);
                    if preset == "readable-classic" {
                        assert_ne!(images.get(&key), Some(&hasher.finish()), "{name}");
                    } else {
                        images.insert(key, hasher.finish());
                    }
                }

                let current = hud.sheet_diagnostic();
                hud.sheet_action(Action::ToggleSchematics, &mut world, &mut reader);
                hud.sheet_action(Action::ToggleSchematics, &mut world, &mut reader);
                let reopened = hud.sheet_diagnostic();
                assert_eq!(reopened["open"], true);
                assert_eq!(reopened["discipline"], current["discipline"]);
                assert_eq!(reopened["schematic_rank"], current["schematic_rank"]);
                hud.sheet_action(Action::ToggleSchematics, &mut world, &mut reader);

                if preset == "readable-classic" && size.0 == 1920 {
                    world
                        .player_command(
                            reader.resources(),
                            arcanum_rs::developer::PlayerCommand::LearnTech("2000".into()),
                        )
                        .unwrap();
                    world
                        .player_command(
                            reader.resources(),
                            arcanum_rs::developer::PlayerCommand::LearnTech("2010".into()),
                        )
                        .unwrap();
                    hud.sheet_action(Action::ToggleSchematics, &mut world, &mut reader);
                    hud.sheet_action(
                        Action::Sheet(sheet::Control::Discipline(0)),
                        &mut world,
                        &mut reader,
                    );
                    hud.refresh_sheet(&mut reader, &world);
                    hud.layout(size);
                    let state = hud.sheet_diagnostic();
                    assert_eq!(world.character_statistics().degrees[0], 2);
                    assert_eq!(state["schematic_rank"], 0);
                    assert_eq!(state["schematic_intro"], false);
                    world
                        .player_command(
                            reader.resources(),
                            arcanum_rs::developer::PlayerCommand::AddItem(
                                arcanum_rs::prototype::SerializedPrototypeId(10081),
                                1,
                            ),
                        )
                        .unwrap();
                    world
                        .player_command(
                            reader.resources(),
                            arcanum_rs::developer::PlayerCommand::AddItem(
                                arcanum_rs::prototype::SerializedPrototypeId(10082),
                                1,
                            ),
                        )
                        .unwrap();
                    // Neither item was in the displayed selection. The first
                    // click publishes the new sources without consuming them.
                    let revision = world.inventory_revision();
                    assert_eq!(
                        hud.sheet_action(
                            Action::Sheet(sheet::Control::Combine),
                            &mut world,
                            &mut reader,
                        ),
                        Some(UiSound::Button)
                    );
                    assert_eq!(world.inventory_revision(), revision);
                    assert_eq!(hud.sheet_diagnostic()["feedback"], "");
                    hud.layout(size);
                    hud.sheet_action(
                        Action::Sheet(sheet::Control::Combine),
                        &mut world,
                        &mut reader,
                    );
                    assert_eq!(
                        hud.sheet_diagnostic()["feedback"],
                        "Created 5 × Healing Salve"
                    );
                    hud.sheet_action(Action::Sheet(sheet::Control::Next), &mut world, &mut reader);
                    assert_eq!(hud.sheet_diagnostic()["schematic_rank"], 1);
                    hud.sheet_action(
                        Action::Sheet(sheet::Control::Combine),
                        &mut world,
                        &mut reader,
                    );
                    assert_eq!(
                        hud.sheet_diagnostic()["feedback"],
                        "Required components are missing from the backpack"
                    );
                    hud.layout(size);
                    let (pixels, stride) = render_scene(
                        &hud,
                        size,
                        zoom,
                        world.visible_assets_at(&camera, viewport, Duration::ZERO),
                    );
                    if let Some(dir) = std::env::var_os("ARCANUM_TYPOGRAPHY_CAPTURES") {
                        let path = PathBuf::from(dir)
                            .join("schematic-herbology-learned-1920-readable-classic.png");
                        crate::viewer::gpu::write_png(
                            fs::File::create(path).unwrap(),
                            &pixels,
                            stride,
                            size,
                            wgpu::TextureFormat::Rgba8Unorm,
                        )
                        .unwrap();
                    }
                    hud.sheet_action(Action::ToggleSchematics, &mut world, &mut reader);
                    hud.sheet_action(Action::ToggleSchematics, &mut world, &mut reader);
                    assert_eq!(hud.sheet_diagnostic()["schematic_rank"], 1);
                    hud.sheet_action(
                        Action::Sheet(sheet::Control::Previous),
                        &mut world,
                        &mut reader,
                    );
                    assert_eq!(hud.sheet_diagnostic()["schematic_rank"], 0);
                    hud.sheet_action(Action::ToggleSchematics, &mut world, &mut reader);
                }
            }
        }
    }

    #[test]
    #[ignore = "requires installed Classic fonts and hardware Vulkan"]
    fn classic_npc_disposition_matches_the_original_message_window() {
        let root = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut game = Vfs::from_game(root, Policy::Ce).unwrap();
        let mut hud = Hud::load(&ThemeSource::hud(), &mut game, Some(100)).unwrap();
        // Text and values visible in the player's 800x600 original-game reference.
        let npc = NpcExamination {
            name: "Virgil".into(),
            detail: "Reaction: 197 (Love)".into(),
            dead: false,
            level: "Level: 100".into(),
            icon: None,
            combat_hint: None,
            vitals: None,
        };
        for (size, requested) in [
            ((640, 480), 50),
            ((800, 600), 100),
            ((1280, 720), 125),
            ((1920, 1080), 200),
            ((3840, 2160), 300),
        ] {
            hud.set_scale(requested);
            hud.layout(size);
            hud.npc_examination(Some(&npc));
            let (detail, scale) = hud.bounds(Binding::NpcDetail).unwrap();
            let bottom = hud
                .components
                .iter()
                .position(|c| c.config.id == "bottom")
                .unwrap();
            let panel = hud.placed[bottom].as_ref().unwrap().rect;
            assert_eq!(
                detail,
                Rect {
                    x: panel.x + (290 * scale / 100) as i32,
                    y: panel.y + (87 * scale / 100) as i32,
                    w: 291 * scale / 100,
                    h: 18 * scale / 100
                }
            );
            assert_eq!(hud.bounds(Binding::NpcLevel).unwrap().0, detail);
            assert!(hud.bounds(Binding::NpcName).unwrap().0.y < detail.y);
            assert!(
                hud.draws(false)
                    .any(|draw| draw.asset.source.virtual_path == "ui/npc-detail")
            );
            if size == (800, 600) {
                let (pixels, stride) = render_hud(&hud, size);
                for binding in [Binding::NpcDetail, Binding::NpcLevel] {
                    let frame = &hud.components[hud.bound(binding).unwrap()]
                        .art
                        .decoded
                        .frame;
                    let mut strokes = 0;
                    for (i, glyph) in frame.pixels.iter().enumerate().filter(|(_, p)| p[3] == 255) {
                        assert_eq!(*glyph, [255; 4]);
                        let x = detail.x as u32 + i as u32 % frame.width;
                        let y = detail.y as u32 + i as u32 / frame.width;
                        let at = (y * stride + x * 4) as usize;
                        assert_eq!(pixels[at..at + 4], *glyph);
                        strokes += 1;
                    }
                    assert!(strokes > 0);
                }
            }
            hud.npc_examination(None);
            assert!(
                !hud.draws(false)
                    .any(|draw| draw.asset.source.virtual_path == "ui/npc-detail")
            );
        }
    }

    #[test]
    #[ignore = "requires installed Classic HUD art and hardware Vulkan"]
    fn classic_combat_hud_draws_opening_ap_on_the_first_frame() {
        use arcanum_rs::content::world::{CombatMode, SectorRegion, WorldStream};
        use arcanum_rs::sector::Coordinates;

        let root = std::env::var_os("ARCANUM_GAME_DIR").expect("set ARCANUM_GAME_DIR");
        let mut game = Vfs::from_game(root, Policy::Ce).unwrap();
        let mut hud = Hud::load(&ThemeSource::hud(), &mut game, Some(100)).unwrap();
        let sector = Coordinates { x: 0, y: 0 };
        let region = SectorRegion {
            first: sector,
            last: sector,
        };
        let mut world = WorldStream::new(game, "fixture".into(), region, (0, 0))
            .unwrap()
            .into_interactive(|| {}, false)
            .unwrap();
        let size = (800, 600);
        let ap = world.character_statistics().speed.unwrap().max(5);
        for fast_turn_based in [false, true] {
            world.set_combat_mode(CombatMode {
                turn_based: true,
                fast_turn_based,
            });
            for armed in [true, false, true, false] {
                world.toggle_combat();
                hud.refresh_player_hud(&world);
                hud.layout(size);
                let count = |id| {
                    hud.draws(false)
                        .filter(|d| d.asset.source.virtual_path == id)
                        .count()
                };
                assert_eq!(count("ui/action-points"), usize::from(armed));
                assert_eq!(
                    count("ui/available-ap"),
                    if armed { ap as usize } else { 0 }
                );
                assert_eq!(count("ui/ap-count"), usize::from(armed));
                if armed {
                    let label =
                        &hud.components[hud.bound(Binding::ActionPointsValue).unwrap()].label;
                    assert_eq!(label.as_ref().unwrap().value, format!("{ap} AP"));
                }
            }
        }

        world.toggle_combat();
        hud.refresh_player_hud(&world);
        hud.layout(size);
        let (pixels, stride) = render_hud(&hud, size);
        // Match opaque artwork and glyphs at their actual destinations on the entry frame.
        for id in ["ui/available-ap", "ui/ap-count"] {
            let draw = hud
                .draws(false)
                .find(|d| d.asset.source.virtual_path == id)
                .unwrap();
            let frame = &draw.asset.decoded.frame;
            let i = frame
                .pixels
                .iter()
                .position(|p| p[3] == 255 && p[..3] != [0; 3])
                .unwrap();
            let x = draw.rect[0] as u32 + i as u32 % frame.width;
            let y = draw.rect[1] as u32 + i as u32 / frame.width;
            let at = (y * stride + x * 4) as usize;
            assert_eq!(pixels[at..at + 4], frame.pixels[i], "{id}");
        }

        let end = hud
            .components
            .iter()
            .position(|c| c.config.action == Some(Action::EndTurn))
            .unwrap();
        let count = hud.bound(Binding::ActionPointsValue).unwrap();
        for (state, text, can_end) in [
            (CombatHud::Waiting, "0 AP (waiting)", false),
            (CombatHud::PlayerTurn(0), "0 AP", true),
        ] {
            hud.set_combat(Some(state));
            hud.layout(size);
            assert!(hud.bounds(Binding::ActionPointsValue).is_some());
            assert_eq!(hud.components[count].label.as_ref().unwrap().value, text);
            assert_eq!(hud.available_action(end).is_some(), can_end);
            assert!(
                !hud.draws(false)
                    .any(|d| d.asset.source.virtual_path == "ui/available-ap")
            );
        }
    }

    #[test]
    fn component_can_use_original_art_subrect_without_stretching_other_pixels() {
        let source = SpriteFrame {
            pixels: vec![[1, 2, 3, 255], [2, 3, 4, 255], [3, 4, 5, 255]],
            ..sprite([3, 1], [0; 4])
        };
        let mut frame = sprite([2, 1], [0; 4]);
        scale_into(&source, &mut frame, Some([1, 0, 2, 1])).unwrap();
        assert_eq!(frame.pixels, source.pixels[1..]);
        assert!(scale_into(&source, &mut frame, Some([2, 0, 2, 1])).is_err());
    }

    #[test]
    fn additive_font_pass_weights_the_highlight_by_palette_coverage() {
        let mut frame = sprite([3, 1], [100, 60, 40, 255]);
        frame.pixels[0][3] = 0;
        frame.pixels[1][3] = 64;
        additive_glyph_coverage(&mut frame);
        assert_eq!(frame.pixels, [[0; 4], [25, 15, 10, 64], [100, 60, 40, 255]]);
    }

    #[test]
    fn text_preserves_coverage_and_cumulative_advance_at_fractional_scales() {
        let mut glyph = sprite([2, 2], [255, 255, 255, 64]);
        glyph.hotspot.0 = 3;
        let glyph = Arc::new(glyph);
        let text = Text {
            glyphs: Glyphs::Bitmap(vec![Some((Arc::clone(&glyph), 'A')), Some((glyph, 'A'))]),
            font: Font {
                source: "bitmap".into(),
                role: None,
                size: 2,
                color: [255; 4],
                bold: false,
                blend: FontBlend::SourceAlpha,
                line_gap: 0,
                fallback: None,
            },
            native_height: 2,
        };
        let theme = parse(EXAMPLE).unwrap();
        for (scale, second_x) in [(100, 3), (125, 4), (150, 5), (200, 6)] {
            let full = Rect {
                x: 0,
                y: 0,
                w: 20,
                h: 5,
            };
            let mut frame = sprite([full.w, full.h], [0, 0, 0, 255]);
            draw_text(&mut frame, &text, &theme.hud[0], full, full, scale);
            assert_eq!(frame.pixels[0], [64, 64, 64, 255]);
            assert_eq!(frame.pixels[second_x - 1], [0, 0, 0, 255]);
            assert_eq!(frame.pixels[second_x], [64, 64, 64, 255]);
        }
    }

    #[test]
    fn native_text_wraps_using_drawable_bounds_and_preserves_line_spacing() {
        let mut a = sprite([5, 7], [255; 4]);
        a.hotspot.0 = 3;
        let mut space = sprite([2, 7], [0; 4]);
        space.hotspot.0 = 2;
        let face = BTreeMap::from([
            ('?', Arc::new(a.clone())),
            ('A', Arc::new(a)),
            (' ', Arc::new(space)),
        ]);
        let mut font = parse(EXAMPLE).unwrap().fonts.remove("controls").unwrap();
        font.size = 0;
        font.bold = false;
        font.line_gap = 2;
        let text = Text::new(&face, font, 7, "AA A");
        assert_eq!(
            text.lines(8, true, 100).collect::<Vec<_>>(),
            [
                TextLine {
                    inset: 0,
                    glyphs: 0..2,
                    width: 8,
                    advance: 6,
                    ink_width: 8,
                    top: 0,
                    height: 7
                },
                TextLine {
                    inset: 0,
                    glyphs: 3..4,
                    width: 5,
                    advance: 3,
                    ink_width: 5,
                    top: 9,
                    height: 7
                },
            ]
        );
        assert_eq!(text.height(8, true, 100), 16);
        let frame_bounds = Rect {
            x: 0,
            y: 0,
            w: 8,
            h: 16,
        };
        let mut frame = sprite([8, 16], [0; 4]);
        draw_text_colored(
            &mut frame,
            &text,
            (Align::Left, true),
            frame_bounds,
            frame_bounds,
            100,
            ([255; 4], 0),
        );
        assert_eq!(frame.pixels[7][3], 255);
        assert_eq!(frame.pixels[8 * 7][3], 0);
        assert_eq!(frame.pixels[8 * 9][3], 255);
    }

    #[test]
    fn palette_tint_shadow_and_black_key_preserve_original_nonkey_pixels() {
        let mut glyph = sprite([3, 1], [0; 4]);
        glyph.hotspot.0 = 3;
        glyph.pixels[..2].copy_from_slice(&[[100, 150, 200, 255], [0, 0, 0, 255]]);
        let face = BTreeMap::from([('?', Arc::new(glyph))]);
        let mut font = parse(EXAMPLE).unwrap().fonts.remove("controls").unwrap();
        font.bold = false;
        font.size = 0;
        font.blend = FontBlend::PaletteTint;
        let mut text = Text::new(&face, font, 1, "🜁");
        let rect = Rect {
            x: 0,
            y: 0,
            w: 4,
            h: 2,
        };
        let mut frame = sprite([4, 2], [0; 4]);
        let paint = |frame: &mut SpriteFrame, text: &Text| {
            draw_text_passes(
                frame,
                text,
                (Align::Left, false, Some([10, 10, 10, 255])),
                rect,
                rect,
                100,
                [255, 0, 255, 255],
            )
        };
        paint(&mut frame, &text);
        assert_eq!(
            &frame.pixels[..3],
            &[[100, 0, 200, 255], [0, 0, 0, 255], [0; 4]]
        );
        assert_eq!(&frame.pixels[5..7], &[[3, 5, 7, 255], [0, 0, 0, 255]]);
        let background = [200, 180, 160, 255];
        frame.pixels.fill(background);
        text.font.blend = FontBlend::BlackKey;
        paint(&mut frame, &text);
        assert_eq!(
            &frame.pixels[..3],
            &[[100, 0, 100, 255], background, background]
        );
        assert_eq!(&frame.pixels[5..7], &[[3, 5, 7, 255], background]);
    }

    #[test]
    fn native_wrapping_keeps_hyphens_blank_lines_and_overhanging_ink() {
        let mut swash = sprite([6, 2], [255; 4]);
        swash.hotspot.0 = 2;
        let mut period = sprite([1, 2], [255; 4]);
        period.hotspot.0 = 1;
        let mut tab = period.clone();
        tab.hotspot.0 += 20;
        let face = BTreeMap::from([
            ('?', Arc::new(swash)),
            ('.', Arc::new(period)),
            ('\t', Arc::new(tab)),
        ]);
        let mut font = parse(EXAMPLE).unwrap().fonts.remove("controls").unwrap();
        font.bold = false;
        font.size = 0;
        font.line_gap = 0;
        let text = Text::new(&face, font, 2, "R.-R.\n\n.\t.\n");
        let lines: Vec<_> = text.lines(6, true, 100).collect();
        assert_eq!(lines[0].glyphs, 0..3);
        assert_eq!(
            (lines[1].width, lines[1].advance, lines[1].ink_width),
            (3, 3, 6)
        );
        assert_eq!(lines[2].width, 0);
        assert_eq!(lines.last().unwrap().width, 0);
        let menu = MenuFont {
            glyphs: face,
            font: text.font,
            native_height: 2,
        };
        let ink = menu.render("R.", [20, 10], [255; 4], false);
        assert_eq!((ink.width, ink.hotspot.0, ink.pixels[5]), (6, 1, [255; 4]));
        let tab = menu.render(".\t.", [40, 2], [255; 4], false);
        assert_eq!(tab.pixels[22], [255; 4]);
        assert!(tab.pixels[1..22].iter().all(|p| p[3] == 0));
    }

    #[test]
    #[ignore = "requires installed Classic glyphs"]
    fn installed_classic_fonts_match_interface_ids_and_dialogue_reference_metrics() {
        let mut game =
            Vfs::from_game(std::env::var_os("ARCANUM_GAME_DIR").unwrap(), Policy::Ce).unwrap();
        let hud = Hud::load(&ThemeSource::hud(), &mut game, Some(100)).unwrap();
        let interface =
            arcanum_rs::content::load_mes(&mut game, "art/interface/interface.mes").unwrap();
        for (binding, id) in [
            (Binding::DialogueText, 229),
            (Binding::DialogueResponse, 229),
            (Binding::InventoryGold, 171),
            (Binding::InventoryAttack, 486),
            (Binding::NpcInventoryAttack, 229),
            (Binding::ItemName, 27),
            (Binding::JournalLeftHeader, 27),
            (Binding::JournalLeft, 229),
        ] {
            let component = &hud.components[hud.bound(binding).unwrap()];
            let source = &component.label.as_ref().unwrap().font.source;
            assert!(source.eq_ignore_ascii_case(&format!(
                "vfs:art/interface/{}",
                interface.mes.get(id).unwrap()
            )));
        }
        let c = &hud.components[hud.bound(Binding::DialogueText).unwrap()];
        let label = c.label.as_ref().unwrap();
        let text = label.text("What can I answer for you?");
        let line = text.lines(c.config.size[0], true, 100).next().unwrap();
        assert_eq!((line.advance, line.height), (139, 15));
        let text = label.text("Of course...it's one of the largest cities in Arcanum.  Here, let me show you...[He marks your map.]");
        let lines: Vec<_> = text
            .lines(c.config.size[0], true, 100)
            .map(|line| (line.advance, line.top))
            .collect();
        assert_eq!(lines, [(196, 0), (157, 15), (136, 30)]);
        for (row, value, width) in [
            (0, "I'd like to know a few things about you, Virgil...", 244),
            (1, "What should we be doing now?", 157),
            (2, "What do you know about this place?", 185),
            (3, "Good day to you.", 91),
        ] {
            let c = hud
                .components
                .iter()
                .find(|c| c.config.response == Some(row))
                .unwrap();
            let text = c.label.as_ref().unwrap().text(value);
            assert_eq!(
                text.lines(c.config.size[0], true, 100)
                    .next()
                    .unwrap()
                    .advance,
                width
            );
            assert_eq!(c.config.offset[1], 3 + 19 * row as i32);
        }
    }

    #[test]
    fn downscaling_retains_coverage_of_a_stroke_between_sample_centers() {
        let mut glyph = sprite([1, 3], [0; 4]);
        glyph.pixels[1] = [255; 4];
        assert_eq!(reduced_coverage(&glyph, 0, 0, 1, 2), 85);
        assert_eq!(reduced_coverage(&glyph, 0, 1, 1, 2), 85);
    }

    #[test]
    #[ignore = "requires installed Arcanum data"]
    fn classic_uses_native_button_bounds_and_installed_font_metrics() {
        let root = std::env::var_os("ARCANUM_GAME_DIR").expect("set ARCANUM_GAME_DIR");
        let mut game = Vfs::from_game(root, Policy::Ce).unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/classic/theme.toml");
        let mut files = Vfs::new(Policy::Ordered);
        let glyph = FontFiles::default()
            .glyph(
                &mut game,
                &mut files,
                "vfs:art/interface/morph15font.art",
                'A',
                false,
            )
            .unwrap();
        assert_eq!(
            (glyph.width, glyph.height, glyph.hotspot),
            (11, 19, (11, 16))
        );
        assert!(
            glyph
                .pixels
                .iter()
                .any(|&color| (1..255).contains(&palette_coverage(color)))
        );

        let source = ThemeSource::external(path);
        let (mut world, _, _) = inventory::tests::installed_inventory_hud();
        for scale in [100, 125, 150, 200] {
            let mut hud = Hud::load(&source, &mut game, Some(scale)).unwrap();
            hud.layout((1920, 1080));
            let draw_ids: Vec<_> = hud
                .draws(false)
                .map(|draw| draw.asset.source.virtual_path.as_str())
                .collect();
            let idle_draw_count = draw_ids.len();
            // M165 gives both vial number wells an opaque backing, even
            // before the first player refresh. Keep the 38 other layers.
            let wells = ["ui/fatigue-value", "ui/health-value"];
            assert_eq!(
                draw_ids
                    .iter()
                    .copied()
                    .filter(|id| wells.contains(id))
                    .collect::<Vec<_>>(),
                wells
            );
            assert_eq!(idle_draw_count, 38 + wells.len(), "{draw_ids:?}");
            assert!(draw_ids.contains(&"ui/local-map"));
            assert!(!draw_ids.contains(&"ui/world-map"));
            assert!(draw_ids.contains(&"ui/counter-gold"));
            assert!(draw_ids.contains(&"ui/weapon-counter"));
            // CE intgame_clock_refresh paints the time strip before interface ART 216.
            let clock_layers: Vec<_> = draw_ids
                .into_iter()
                .filter(|id| id.starts_with("ui/clock-"))
                .collect();
            assert_eq!(
                clock_layers,
                ["ui/clock-face", "ui/clock-daylight", "ui/clock-pointer"]
            );
            assert_eq!(hud.scale(), scale);
            let effective = u32::from(scale).min(180);
            assert_eq!(hud.effective_scale, effective);
            let left = (1920 - 8 * effective) / 2;
            for (slot, x) in [198, 237, 276, 315, 354, 418, 456, 495, 534, 573]
                .into_iter()
                .enumerate()
            {
                let i = hud
                    .components
                    .iter()
                    .position(|c| c.config.action == Some(Action::Hotkey(slot)))
                    .unwrap();
                let rect = hud.placed[i].as_ref().unwrap().rect;
                assert_eq!(rect.x as u32, left + x * effective / 100);
                assert_eq!(
                    hud.hit((rect.x as u32 + rect.w / 2, rect.y as u32 + rect.h / 2)),
                    Hit::Button(Action::Hotkey(slot))
                );
            }
            let button = hud.placed[2].as_ref().unwrap().rect;
            assert_eq!(button.x as u32, left + 4 * effective / 100);
            assert_eq!(button.y as u32, 2 * effective / 100);
            assert_eq!(button.w, 34 * effective / 100);
            assert_eq!(
                hud.hit((button.x as u32, button.y as u32)),
                Hit::Button(Action::ToggleCharacter)
            );
            let map = hud.placed[4].as_ref().unwrap().rect;
            assert_eq!(
                hud.hit((map.x as u32, map.y as u32)),
                Hit::Button(Action::OpenMap)
            );
            for id in [
                "maintained-spell-slot-1",
                "maintained-spell-slot-5",
                "clock-face",
            ] {
                let part = hud
                    .components
                    .iter()
                    .find(|part| part.config.id == id)
                    .unwrap();
                let center =
                    (part.base.height / 2 * part.base.width + part.base.width / 2) as usize;
                assert_eq!(part.base.pixels[center][3], 255, "{id}");
            }
            assert_eq!(hud.hit((left - 1, 5)), Hit::World);
            hud.advance_focus(false);
            assert_eq!(hud.focused_action(), Some(Action::ToggleCharacter));
            hud.advance_focus(false);
            assert_eq!(hud.focused_action(), Some(Action::ToggleJournal));
            hud.advance_focus(false);
            assert_eq!(hud.focused_action(), Some(Action::OpenMap));
            assert!(hud.bounds(Binding::JournalLeft).is_none());
            hud.journal.notice = true;
            assert!(
                hud.draws(false)
                    .any(|draw| draw.asset.source.virtual_path == "art/interface/log_on.art")
            );
            hud.toggle_journal(&mut world);
            hud.layout((1920, 1080));
            let (page, _) = hud.bounds(Binding::JournalLeft).unwrap();
            assert_eq!(hud.hit((page.x as u32, page.y as u32)), Hit::Panel);
            let tab = hud
                .components
                .iter()
                .position(|c| c.config.id == "journal-reputations")
                .unwrap();
            let tab = hud.placed[tab].as_ref().unwrap().rect;
            assert_eq!(
                hud.hit((tab.x as u32 + tab.w / 2, tab.y as u32 + tab.h / 2)),
                Hit::Button(Action::JournalReputations)
            );
            hud.select_journal(Action::JournalReputations);
            assert_eq!(hud.journal_diagnostic()["tab"], "reputations");
            assert!(hud.draws(false).count() > idle_draw_count);
        }
    }

    #[test]
    #[ignore = "requires installed keyring, original journal and both Classic typography presets"]
    fn installed_keyring_journal_at_widescreen_scales() {
        use arcanum_rs::{
            content::{
                maps,
                world::{InventoryReader, WorldStream},
            },
            developer::PlayerCommand,
            prototype::SerializedPrototypeId,
        };
        let dir = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut vfs = Vfs::from_game(&dir, Policy::Ce).unwrap();
        let maps = maps::Catalog::load(&mut vfs).unwrap();
        let map = maps.find("5011").unwrap();
        let region = map.files(&mut vfs).unwrap().bounds();
        let tile = (80, 102);
        let camera = region.camera(tile).unwrap();
        let mut stream = WorldStream::new(vfs, map.directory.clone(), region, tile)
            .unwrap()
            .with_player()
            .unwrap();
        stream.prepare(&camera, (800, 600)).unwrap();
        let mut world = stream.into_interactive(|| {}, false).unwrap();
        world.start_player().unwrap();
        let mut reader = InventoryReader::new(Vfs::from_game(&dir, Policy::Ce).unwrap());
        for proto in [13081, 12081, 12080] {
            world
                .player_command(
                    reader.resources(),
                    PlayerCommand::AddItem(SerializedPrototypeId(proto), 1),
                )
                .unwrap();
        }
        let package = Package::new();
        let user = package.0.join("typography.toml");
        for preset in ["original-classic", "readable-classic"] {
            fs::write(&user, format!("preset = \"{preset}\"")).unwrap();
            let mut hud = Hud::load_with_override(
                &ThemeSource::hud(),
                reader.resources(),
                Some(100),
                Some(&user),
            )
            .unwrap();
            hud.toggle_journal(&mut world);
            hud.select_journal(Action::JournalKeys);
            hud.refresh_journal(&reader.quest_catalog, &world);
            for (size, scale) in [((800, 600), 100), ((1280, 720), 125), ((1920, 1080), 175)] {
                hud.set_scale(scale);
                hud.layout(size);
                let state = hud.journal_diagnostic();
                assert_eq!(state["entries"][0], "Key to the Iron Clan Chest");
                assert_eq!(state["entries"].as_array().unwrap().len(), 2);
                let rect = &state["controls"]["journal-keys"];
                let center = |axis| {
                    rect[axis].as_u64().unwrap() as u32
                        + rect[axis + 2].as_u64().unwrap() as u32 / 2
                };
                assert_eq!(
                    hud.hit((center(0usize), center(1))),
                    Hit::Button(Action::JournalKeys)
                );
            }
        }
    }

    #[test]
    #[ignore = "requires installed Fate Point artwork and labels"]
    fn installed_fate_hud_bindings_art_and_toggle_frames() {
        use arcanum_rs::content::fate::Fate;
        let root = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut game = Vfs::from_game(root, Policy::Ce).unwrap();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/classic/theme.toml");
        let mut hud = Hud::load(&ThemeSource::external(path), &mut game, Some(100)).unwrap();
        let size = (800, 600);
        hud.layout(size);
        hud.set_label(Binding::FateValue, "03");
        assert!(
            hud.draws(false)
                .any(|draw| draw.asset.source.virtual_path == "ui/fate-value")
        );
        assert_eq!(hud.hit((165, 15)), Hit::Button(Action::ToggleFate));
        hud.show_fate(true);
        hud.layout(size);
        let panel = hud
            .components
            .iter()
            .position(|c| c.config.fate_panel)
            .unwrap();
        let rect = hud.placed[panel].as_ref().unwrap().rect;
        assert_eq!((rect.x, rect.y, rect.w, rect.h), (0, 41, 250, 224));
        let labels = arcanum_rs::content::load_mes(&mut game, "mes/fate_ui.mes").unwrap();
        for (i, fate) in Fate::ALL.into_iter().enumerate() {
            let point = (230, 50 + i as u32 * 18);
            assert!(hud.press(point));
            assert_eq!(hud.release(point), Some(Action::Fate(fate)));
            let button = hud
                .components
                .iter()
                .find(|c| c.config.action == Some(Action::Fate(fate)))
                .unwrap();
            assert_ne!(
                button.base.pixels,
                button.state_art[2].as_ref().unwrap().decoded.frame.pixels
            );
            let label = hud
                .components
                .iter()
                .find(|c| c.config.fate_label == Some(i))
                .unwrap();
            assert_eq!(label.config.text.as_deref(), labels.mes.get(i as i32));
        }
        hud.show_fate(false);
        hud.layout(size);
        assert!(hud.placed[panel].is_none());
    }

    #[test]
    #[ignore = "requires installed Arcanum data"]
    fn installed_worldmap_role_preserves_anchors_and_clips_outlined_overhangs() {
        let package = Package::new();
        let personal = package.0.join("personal.toml");
        let mut game =
            Vfs::from_game(std::env::var_os("ARCANUM_GAME_DIR").unwrap(), Policy::Ce).unwrap();
        let source = ThemeSource::map();
        let mut original = Hud::load(&source, &mut game, None).unwrap();
        let i = original.bound(Binding::PlaceLabel).unwrap();
        assert!(
            original.components[i]
                .label
                .as_ref()
                .unwrap()
                .outline
                .is_none()
        );
        assert!(original.components[i].config.text_shadow.is_some());
        // Override only the family and size. White ink and the one-pixel black
        // outline are inherited from the package, independently of the HUD face.
        fs::write(&personal, "preset='readable-classic'\n[roles.worldmap]\nfile='bundled:fonts/pinyonscript.ttf'\nsize=32\nline_gap=3").unwrap();
        let mut readable =
            Hud::load_with_override(&source, &mut game, None, Some(&personal)).unwrap();
        let label = readable.components[i].label.as_ref().unwrap();
        assert_eq!(label.outline.as_ref().unwrap().em, 32);
        assert_eq!(label.font.line_gap, 3);
        let offset = readable.components[i].config.offset;
        let paint = |hud: &mut Hud, point, scale| {
            let mut canvas = sprite([160, 100], [0; 4]);
            hud.draw_map_label(&mut canvas, point, scale, "JǺ gy");
            canvas
        };
        let origin = (20, 20);
        let anchor = |(x, y), scale| (x - offset[0] * scale / 100, y - offset[1] * scale / 100);
        let full = paint(&mut readable, anchor(origin, 100), 100);
        assert!(full.pixels.iter().any(|p| p[..3] == [0; 3] && p[3] > 0));
        assert!(full.pixels.iter().any(|p| p[..3] == [255; 3] && p[3] > 0));
        for scale in [125, 175] {
            let actual = paint(&mut readable, anchor(origin, scale), scale as u32);
            assert_eq!(actual.pixels, full.pixels);
        }
        assert_eq!(readable.map_labels.len(), 1);
        assert_ne!(
            paint(&mut original, anchor(origin, 100), 100).pixels,
            full.pixels
        );
        // Compare both clipped edges to the corresponding pixels in the complete run.
        for (dx, dy) in [(-34, -37), (111, 77)] {
            let clipped = paint(
                &mut readable,
                anchor((origin.0 + dx, origin.1 + dy), 100),
                100,
            );
            for y in 0..100_i32 {
                for x in 0..160_i32 {
                    let (sx, sy) = (x - dx, y - dy);
                    let expected = if (0..160).contains(&sx) && (0..100).contains(&sy) {
                        full.pixels[(sy * 160 + sx) as usize]
                    } else {
                        [0; 4]
                    };
                    assert_eq!(clipped.pixels[(y * 160 + x) as usize], expected);
                }
            }
        }
        fs::write(
            &personal,
            "preset='readable-classic'\n[roles.worldmap]\noutline_width=0\ncolor='#FF8080'",
        )
        .unwrap();
        let mut plain = Hud::load_with_override(&source, &mut game, None, Some(&personal)).unwrap();
        let frame = paint(&mut plain, anchor(origin, 100), 100);
        assert!(
            frame
                .pixels
                .iter()
                .filter(|p| p[3] > 0)
                .all(|p| p[..3] == [255, 128, 128])
        );
    }

    #[test]
    #[ignore = "requires installed Arcanum data"]
    fn atlas_controls_use_authored_frames_and_cancel_press_outside() {
        let root = std::env::var_os("ARCANUM_GAME_DIR").expect("set ARCANUM_GAME_DIR");
        let mut game = Vfs::from_game(root, Policy::Ce).unwrap();
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/classic-map/theme.toml");
        let mut hud = Hud::load(&ThemeSource::external(path), &mut game, Some(125)).unwrap();
        hud.set_map_view(MapView::Local);
        hud.layout((1920, 1080));
        let index = hud
            .components
            .iter()
            .position(|c| c.config.id == "zoom")
            .unwrap();
        let bounds = hud.placed[index].as_ref().unwrap().rect;
        let point = (bounds.x as u32 + 4, bounds.y as u32 + 4);
        let current = |hud: &Hud| {
            Arc::clone(
                hud.draws(false)
                    .find(|draw| draw.asset.source.virtual_path == "ui/zoom")
                    .unwrap()
                    .asset,
            )
        };
        let idle = current(&hud);
        hud.hover(Some(point));
        assert!(Arc::ptr_eq(&idle, &current(&hud)));
        assert!(hud.press(point));
        let pressed = current(&hud);
        assert_ne!(idle.decoded.frame.pixels, pressed.decoded.frame.pixels);
        assert_eq!(hud.release((0, 0)), None);
        assert!(Arc::ptr_eq(&idle, &current(&hud)));
        hud.set_selected_action(Action::MapLocal);
        assert_eq!(
            current(&hud).decoded.frame.pixels,
            pressed.decoded.frame.pixels
        );
        assert!(hud.press(point));
        assert_eq!(hud.release(point), Some(Action::MapLocal));
    }

    #[test]
    fn packaged_theme_replaces_layout_font_and_hit_regions() {
        let package = Package::new();
        let mut first = package.theme(EXAMPLE).unwrap();
        first.layout((1920, 1080));
        assert_eq!(first.hit((40, 65)), Hit::Button(Action::Pause));
        assert_eq!(first.hit((21, 22)), Hit::Panel);
        first.advance_focus(false);
        assert_eq!(first.focused_action(), Some(Action::Pause));
        first.advance_focus(true);
        assert_eq!(first.focused_action(), Some(Action::ResetZoom));
        let original_text = first.components[1].art.decoded.frame.pixels.clone();
        first.adjust_scale(25);
        assert_eq!(first.placed[0].as_ref().unwrap().rect.x, 21);

        let replaced = EXAMPLE
            .replace("top-left", "top-right")
            .replace("offset = [12, 12]", "offset = [-12, 12]")
            .replace("size = 10", "size = 12");
        let mut replacement = package.theme(&replaced).unwrap();
        replacement.layout((800, 600));
        assert_ne!(
            replacement.components[1].art.decoded.frame.pixels,
            original_text
        );
        assert_eq!(replacement.placed[0].as_ref().unwrap().rect.x, 578);
        assert_eq!(replacement.hit((40, 65)), Hit::World);
        assert_eq!(replacement.hit((640, 65)), Hit::Button(Action::Pause));
    }

    #[test]
    fn theme_reports_bad_references_and_clips_children_and_input() {
        let package = Package::new();
        assert!(parse("name = 'bad'\nsacle = 100").is_err());
        assert!(
            package
                .theme(&EXAMPLE.replace("parent = \"toolbar\"", "parent = \"missing\""))
                .is_err()
        );
        assert!(
            package
                .theme(&EXAMPLE.replace("source = \"bitmap\"", "source = \"file:missing.art\""))
                .is_err()
        );
        let mut clipped = package
            .theme(&EXAMPLE.replace("size = [136, 97]", "size = [40, 30]"))
            .unwrap();
        clipped.layout((800, 600));
        assert_eq!(clipped.hit((40, 61)), Hit::Button(Action::Pause));
        assert_eq!(clipped.hit((40, 65)), Hit::World);
        assert_eq!(clipped.hit((79, 61)), Hit::World);
        let mut hidden = package
            .theme(&EXAMPLE.replace("capture = true", "capture = true\nhidden = true"))
            .unwrap();
        hidden.layout((800, 600));
        assert_eq!(hidden.draws(false).count(), 0);
        assert_eq!(hidden.hit((40, 61)), Hit::World);
        hidden.advance_focus(false);
        assert_eq!(hidden.focused_action(), None);
    }

    #[test]
    fn package_art_is_explicit_and_installed_art_uses_vfs_precedence() {
        fn pixel_art(red: u8) -> Vec<u8> {
            let mut bytes = vec![0; 132 + 1024 + 28];
            let frame = 132 + 1024;
            for (offset, value) in [
                (0, 5_i32),
                (8, 8),
                (12, 10),
                (28, 1),
                (32, 1),
                (frame, 1),
                (frame + 4, 1),
                (frame + 8, 1),
            ] {
                bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            }
            bytes[138] = red;
            bytes.push(1);
            bytes
        }
        let source = Package::new();
        let overlay = Package::new();
        let package = Package::new();
        for (dir, red) in [(&source, 10), (&overlay, 20), (&package, 30)] {
            fs::write(dir.0.join("image.art"), pixel_art(red)).unwrap();
        }
        let mut game = Vfs::new(Policy::Ordered);
        game.mount_directory(&source.0).unwrap();
        game.mount_directory(&overlay.0).unwrap();
        let mut files = Vfs::new(Policy::Ordered);
        files.mount_directory(&package.0).unwrap();
        for (path, red) in [("vfs:image.art", 20), ("file:image.art", 30)] {
            let asset = resource(&mut game, &mut files, path, 0).unwrap();
            assert_eq!(asset.decoded.frame.pixels, [[red, 0, 0, 255]]);
        }
        assert!(resource(&mut game, &mut files, "file:../image.art", 0).is_err());
        let mut fonts = FontFiles::default();
        assert!(
            fonts
                .glyph(&mut game, &mut files, "file:image.art", '\u{1f}', false)
                .is_ok()
        );
        assert!(
            fonts
                .glyph(&mut game, &mut files, "file:image.art", 'A', false)
                .is_err()
        );
        let substituted = fonts
            .glyph(&mut game, &mut files, "file:image.art", 'A', true)
            .unwrap();
        assert_eq!(substituted.pixels, [[30, 0, 0, 255]]);
    }
}
