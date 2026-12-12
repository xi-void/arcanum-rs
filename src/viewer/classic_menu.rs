//! Classic in-play menu and the shared save/load shell.
use super::{
    ThemeSource,
    audio::{Audio, ButtonEvent, ButtonSound},
    hud, menu,
};
mod creation;
mod options;
use arcanum_rs::{
    art::SpriteFrame,
    content::{
        art::LoadedFrame,
        load_mes,
        save::{self, Slot},
    },
    gpu::OverlayDraw,
    mes::Mes,
    vfs::{Policy, Vfs},
};
pub(super) use creation::Screen;
use creation::{CreationTheme, Identity};
use serde::Deserialize;
use std::{collections::BTreeMap, error::Error, sync::Arc};
use winit::keyboard::{Key, NamedKey};

type Point = [u32; 2];
type Rect = [u32; 4];
type Asset = Arc<LoadedFrame>;

#[derive(Deserialize)]
struct Layout {
    canvas: Point,
    pause: String,
    slots: String,
    top: String,
    bottom: String,
    lens: String,
    cover: String,
    dialog: String,
    font: String,
    slot_role: Option<String>,
    menu_font: String,
    #[serde(default)]
    font_size: u32,
    #[serde(default)]
    menu_font_size: u32,
    strings: String,
    text_color: [u8; 4],
    selected_color: [u8; 4],
    menu_color: [u8; 4],
    menu_hover_color: [u8; 4],
    menu_shadow_color: Option<[u8; 4]>,
    menu_highlight_color: Option<[u8; 4]>,
    menu_disabled_color: Option<[u8; 4]>,
    pause_labels: [i32; 5],
    pause_center: u32,
    pause_y: [u32; 5],
    pause_hit_width: u32,
    slots_at: Point,
    bottom_at: Point,
    lens_at: Point,
    list: Rect,
    row_height: u32,
    preview: Rect,
    name: Rect,
    location: Rect,
    time: Rect,
    date: Rect,
    title: Rect,
    message: Rect,
    dialog_at: Point,
    dialog_text: Rect,
    scroll: Rect,
    next: Button,
    back: Button,
    delete: Button,
    info: Button,
    up: Button,
    down: Button,
    thumb_top: Button,
    thumb_middle: Button,
    thumb_bottom: Button,
    yes: Button,
    no: Button,
    options: Option<options::OptionsLayout>,
    creation: Option<creation::Layout>,
}

#[derive(Deserialize)]
struct Button {
    art: String,
    at: Point,
    frames: usize,
}

const BUTTONS: [Control; 11] = [
    Control::Next,
    Control::Back,
    Control::Delete,
    Control::Info,
    Control::Up,
    Control::Down,
    Control::ThumbTop,
    Control::ThumbMiddle,
    Control::ThumbBottom,
    Control::Yes,
    Control::No,
];

impl Layout {
    fn button(&self, control: Control) -> &Button {
        match control {
            Control::Next => &self.next,
            Control::Back => &self.back,
            Control::Delete => &self.delete,
            Control::Info => &self.info,
            Control::Up => &self.up,
            Control::Down => &self.down,
            Control::ThumbTop => &self.thumb_top,
            Control::ThumbMiddle => &self.thumb_middle,
            Control::ThumbBottom => &self.thumb_bottom,
            Control::Yes => &self.yes,
            Control::No => &self.no,
            _ => unreachable!(),
        }
    }
}

pub(crate) struct Classic {
    pub(super) source: ThemeSource,
    layout: Layout,
    options: options::Theme,
    pub(super) creation: CreationTheme,
    strings: Mes,
    art: [Asset; 7],
    buttons: BTreeMap<Control, Vec<Asset>>,
    font: hud::MenuFont,
    menu_font: hud::MenuFont,
    slot_typography: hud::typography::Typography,
    slot_text: BTreeMap<(String, Point, Style, bool), Asset>,
    field_view: Option<(bool, f32)>,
    text: BTreeMap<(String, [u32; 2], Style), Asset>,
    black: Asset,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Style {
    CharacterHeading,
    CharacterStats,
    CharacterEditor,
    Normal,
    Message,
    Wrapped,
    Selected,
    Editor,
    Pause,
    PauseHover,
    PauseDisabled,
    PauseShadow,
    PauseHighlight,
    OptionHeading,
    OptionInactive,
    OptionInactiveValue,
    OptionValue,
    OptionNav,
    OptionNavHover,
    OptionNavShadow,
    OptionNavHighlight,
}

impl Classic {
    pub(crate) fn load(
        source: &ThemeSource,
        vfs: &mut Vfs,
        hud: Option<&hud::Hud>,
    ) -> Result<Self, Box<dyn Error>> {
        let mut layout: Layout = toml::from_str(&source.read(64 * 1024)?)?;
        if layout.canvas.iter().any(|&d| !(1..=4096).contains(&d))
            || !(1..=256).contains(&layout.row_height)
            || layout.list[3] < layout.row_height
            || layout.pause_center < layout.pause_hit_width / 2
            || layout.scroll[3] < 32
        {
            return Err("Invalid pause theme geometry".into());
        }
        for rect in [
            layout.list,
            layout.preview,
            layout.name,
            layout.location,
            layout.time,
            layout.date,
            layout.title,
            layout.message,
            layout.dialog_text,
            layout.scroll,
        ] {
            if rect.iter().any(|&d| d > 4096) || rect[2] == 0 || rect[3] == 0 {
                return Err("Invalid pause theme rectangle".into());
            }
        }
        let mut files = Vfs::new(Policy::Ordered);
        if let Some(directory) = source.directory() {
            files.mount_directory(directory)?;
        }
        let mut load =
            |asset: &str, index| hud::resource(vfs, &mut files, asset, index).map(Arc::new);
        let art = [
            load(&layout.pause, 0)?,
            load(&layout.slots, 0)?,
            load(&layout.top, 0)?,
            load(&layout.bottom, 0)?,
            load(&layout.lens, 0)?,
            load(&layout.cover, 0)?,
            load(&layout.dialog, 0)?,
        ];
        let mut buttons = BTreeMap::new();
        for control in BUTTONS {
            let button = layout.button(control);
            if !(1..=3).contains(&button.frames) || button.at.iter().any(|&d| d > 4096) {
                return Err("Invalid pause theme button".into());
            }
            buttons.insert(
                control,
                (0..button.frames)
                    .map(|i| load(&button.art, i))
                    .collect::<Result<_, _>>()?,
            );
        }
        let strings = load_mes(vfs, &layout.strings)?.mes;
        let font = hud::MenuFont::load(vfs, source, &layout.font, layout.font_size)?;
        let menu_font = hud::MenuFont::load(vfs, source, &layout.menu_font, layout.menu_font_size)?;
        let slot_typography = if let Some(hud) = hud {
            hud.typography.clone()
        } else {
            let user =
                crate::app_config::ConfigFile::directory().map(|p| p.join("typography.toml"));
            hud::typography::Typography::load(
                &ThemeSource::hud(),
                Some("typography.toml"),
                user.as_deref(),
            )?
        };
        let layout_font = &layout.font;
        let options = match layout.options.take() {
            Some(layout) => options::Theme::load(layout, source, vfs, &mut files, layout_font)?,
            None => {
                let classic = ThemeSource::embedded_pause();
                let mut fallback: Layout = toml::from_str(&classic.read(64 * 1024)?)?;
                options::Theme::load(
                    fallback.options.take().expect("built-in Options layout"),
                    &classic,
                    vfs,
                    &mut Vfs::new(Policy::Ordered),
                    &fallback.font,
                )?
            }
        };
        let creation = if let Some(config) = layout.creation.take() {
            CreationTheme::load(config, vfs, &mut files)?
        } else {
            let fallback: Layout = toml::from_str(&ThemeSource::embedded_pause().read(64 * 1024)?)?;
            CreationTheme::load(
                fallback.creation.expect("built-in creation layout"),
                vfs,
                &mut Vfs::new(Policy::Ordered),
            )?
        };
        Ok(Self {
            creation,
            options,
            source: source.clone(),
            layout,
            strings,
            art,
            buttons,
            font,
            menu_font,
            slot_typography,
            slot_text: BTreeMap::new(),
            field_view: None,
            text: BTreeMap::new(),
            black: frame("pause/black", (1, 1), vec![[0, 0, 0, 255]]),
        })
    }

    fn label(&self, id: i32, fallback: &str) -> String {
        self.strings.get(id).unwrap_or(fallback).to_owned()
    }

    fn transform(&self, size: Point, scale: u16) -> Transform {
        Transform::fit(self.layout.canvas, size, scale)
    }

    fn options_transform(&self, size: Point, scale: u16) -> Transform {
        Transform::fit(self.options.canvas(), size, scale)
    }

    fn rect(&self, control: Control) -> Rect {
        match control {
            Control::Arrow(i) => self.creation.arrow_rect(i),
            Control::Name => self.creation.layout.name,
            Control::Pause(index) => [
                self.layout.pause_center - self.layout.pause_hit_width / 2,
                self.layout.pause_y[index],
                self.layout.pause_hit_width,
                self.menu_font.line_height() + 2,
            ],
            Control::Row(row) => {
                let [x, y, w, _] = self.layout.list;
                let height = self.row_height();
                [x, y + row as u32 * height, w, height]
            }
            Control::Track => self.layout.scroll,
            _ => asset_rect(self.layout.button(control).at, &self.buttons[&control][0]),
        }
    }

    fn row_height(&self) -> u32 {
        self.layout
            .row_height
            .max(self.font.line_height())
            .min(self.layout.list[3])
    }

    fn visible_rows(&self) -> usize {
        (self.layout.list[3] / self.row_height()) as usize
    }

    fn draw_text(
        &mut self,
        out: &mut Frame,
        rect: Rect,
        text: String,
        style: Style,
        centered: bool,
    ) {
        if text.is_empty() {
            return;
        }
        let role = if out.slots {
            self.layout.slot_role.as_deref()
        } else if out.character {
            let creation = &self.creation.layout;
            match style {
                Style::CharacterHeading => creation.heading_role.as_deref(),
                Style::CharacterStats => creation.stats_role.as_deref(),
                _ => creation.body_role.as_deref(),
            }
        } else {
            None
        };
        if let Some(role) = role
            && let Some(face) = self.slot_typography.label_face(
                Some(role),
                (style != Style::CharacterHeading).then_some(rect[3]),
            )
        {
            let bounds = [rect[2], rect[3]];
            if self.slot_text.len() >= 256 {
                self.slot_text.clear();
            }
            let asset = self
                .slot_text
                .entry((text, bounds, style, centered))
                .or_insert_with_key(|(text, _, _, _)| {
                    let selected = matches!(style, Style::Selected | Style::Editor);
                    let field = hud::TextField {
                        role,
                        heading: style == Style::CharacterHeading,
                        state_color: selected.then_some(self.layout.selected_color),
                        fit_width: out.character,
                        bounds,
                        pixels: bounds
                            .map(|n| (n as f32 * out.transform.factor).round().max(1.) as u32),
                        scale: (out.transform.factor * 100.).round().max(1.) as u32,
                        centered,
                        wrap: matches!(style, Style::Message | Style::Wrapped),
                        top: style == Style::Message,
                        editor: matches!(style, Style::Editor | Style::CharacterEditor),
                    };
                    hud::generated_frame(
                        "slots/text",
                        self.font.render_field(
                            &mut self.slot_typography,
                            &face,
                            text,
                            self.layout.text_color,
                            field,
                        ),
                    )
                });
            out.push(asset, rect);
            return;
        }
        if self.text.len() >= 256 {
            self.text.clear();
        }
        // mainmenu_ui_refresh_text measures Morph labels independently of
        // their buttons. The configured Y is the top of the ART glyph frame.
        let title = matches!(
            style,
            Style::Pause
                | Style::PauseShadow
                | Style::PauseHighlight
                | Style::PauseDisabled
                | Style::PauseHover
                | Style::OptionNav
                | Style::OptionNavShadow
                | Style::OptionNavHighlight
                | Style::OptionNavHover
        );
        let additive = matches!(style, Style::PauseHighlight | Style::OptionNavHighlight);
        let bounds = if title {
            self.layout.canvas
        } else {
            [rect[2], rect[3]]
        };
        let key = (text, bounds, style);
        let asset = self
            .text
            .entry(key)
            .or_insert_with_key(|(text, bounds, style)| {
                let (font, color) = match style {
                    Style::Normal
                    | Style::CharacterHeading
                    | Style::CharacterStats
                    | Style::CharacterEditor
                    | Style::Message
                    | Style::Wrapped => (&self.font, self.layout.text_color),
                    Style::Selected | Style::Editor => (&self.font, self.layout.selected_color),
                    Style::Pause => (&self.menu_font, self.layout.menu_color),
                    Style::PauseShadow => (
                        &self.menu_font,
                        self.layout
                            .menu_shadow_color
                            .unwrap_or(self.options.layout.nav_shadow_color),
                    ),
                    Style::PauseHighlight => (
                        &self.menu_font,
                        self.layout
                            .menu_highlight_color
                            .unwrap_or(self.options.layout.nav_highlight_color),
                    ),
                    Style::PauseDisabled => (
                        &self.menu_font,
                        self.layout
                            .menu_disabled_color
                            .unwrap_or(self.layout.menu_color),
                    ),
                    Style::PauseHover => (&self.menu_font, self.layout.menu_hover_color),
                    Style::OptionHeading => (
                        &self.options.heading_font,
                        self.options.layout.heading_color,
                    ),
                    Style::OptionInactive => (
                        &self.options.heading_font,
                        self.options.layout.inactive_color,
                    ),
                    Style::OptionInactiveValue => {
                        (&self.options.value_font, self.options.layout.inactive_color)
                    }
                    Style::OptionValue => {
                        (&self.options.value_font, self.options.layout.value_color)
                    }
                    Style::OptionNav => (&self.menu_font, self.options.layout.nav_color),
                    Style::OptionNavHover => (&self.menu_font, self.options.layout.nav_hover_color),
                    Style::OptionNavShadow => {
                        (&self.menu_font, self.options.layout.nav_shadow_color)
                    }
                    Style::OptionNavHighlight => {
                        (&self.menu_font, self.options.layout.nav_highlight_color)
                    }
                };
                let text = if *style == Style::Editor {
                    font.visible_suffix(text, bounds[0])
                } else {
                    text
                };
                let mut frame = font.render(
                    text,
                    *bounds,
                    color,
                    matches!(style, Style::Message | Style::Wrapped),
                );
                if additive {
                    hud::additive_glyph_coverage(&mut frame);
                }
                hud::generated_frame("pause/text", frame)
            });
        let sprite = &asset.decoded.frame;
        let x = if title || centered {
            (rect[0] + rect[2] / 2).saturating_sub(sprite.hotspot.0 as u32)
        } else {
            rect[0]
        };
        let y = if title || matches!(style, Style::Message) {
            rect[1]
        } else {
            rect[1] + rect[3].saturating_sub(sprite.height) / 2
        };
        out.parts.push((
            Arc::clone(asset),
            [x, y, sprite.width, sprite.height],
            if title {
                [0, 0, bounds[0], bounds[1]]
            } else {
                rect
            },
            additive,
        ));
    }

    fn draw_message(&mut self, out: &mut Frame, rect: Rect, message: &str) {
        self.draw_text(out, rect, message.to_owned(), Style::Message, true);
    }

    fn button_frame(&self, out: &mut Frame, menu: &Menu, control: Control) {
        let frames = &self.buttons[&control];
        let index = if menu.down == Some(control) && menu.hover == Some(control) {
            1
        } else if menu.hover == Some(control) || control == Control::Info && !menu.info {
            frames.len().saturating_sub(1)
        } else {
            0
        };
        out.push(&frames[index.min(frames.len() - 1)], self.rect(control));
    }

    fn scrollbar(&self, out: &mut Frame, menu: &Menu) {
        self.button_frame(out, menu, Control::Up);
        self.button_frame(out, menu, Control::Down);
        let max = menu.max_top(self);
        if max == 0 {
            return;
        }
        let [x, y, w, h] = self.layout.scroll;
        let track = h - 24;
        let height =
            ((track as usize * self.visible_rows() / menu.count()) as u32).clamp(14, track);
        let at = y + 12 + ((track - height) as usize * menu.top / max) as u32;
        let top = &self.buttons[&Control::ThumbTop][0];
        let bottom = &self.buttons[&Control::ThumbBottom][0];
        let a = top.decoded.frame.height.min(height / 2);
        let b = bottom.decoded.frame.height.min(height / 2);
        out.push(top, [x, at, w, a]);
        out.push(
            &self.buttons[&Control::ThumbMiddle][0],
            [x, at + a, w, height - a - b],
        );
        out.push(bottom, [x, at + height - b, w, b]);
    }

    pub(super) fn render(
        &mut self,
        menu: &Menu,
        size: Point,
        scale: u16,
        settings: menu::Settings,
    ) -> Frame {
        let mut out = Frame {
            transform: self.transform(size, scale),
            slots: menu.slots_screen.is_some(),
            character: menu.slots_screen.is_none() && menu.front.is_some_and(Screen::character),
            parts: Vec::new(),
            options_lens: None,
            backdrop: None,
        };
        if let Some(options) = &menu.options {
            out.transform = self.options_transform(size, scale);
            out.backdrop = Some((
                Arc::clone(&self.black),
                [0., 0., size[0] as f32, size[1] as f32],
            ));
            self.render_options(&mut out, options, settings);
            return out;
        }
        let field_view = (out.character, out.transform.factor);
        if (out.character || out.slots) && self.field_view != Some(field_view) {
            self.slot_text.clear();
            self.field_view = Some(field_view);
        }
        if let Some(screen) = menu.slots_screen {
            self.render_slots(&mut out, menu, screen);
        } else if menu.front.is_some_and(Screen::character) {
            self.render_creation(&mut out, menu);
        } else {
            let back = if menu.front == Some(Screen::Single) {
                &self.creation.single
            } else {
                &self.art[0]
            };
            out.push(back, asset_rect([0, 0], back));
            for index in 0..menu.labels(&self.layout).len() {
                let id = menu.labels(&self.layout)[index];
                let control = Control::Pause(index);
                let [x, y, w, h] = self.rect(control);
                let text = self.label(id, "");
                self.draw_text(
                    &mut out,
                    [x.saturating_sub(1), y.saturating_sub(1), w, h],
                    text.clone(),
                    Style::PauseShadow,
                    true,
                );
                self.draw_text(
                    &mut out,
                    [x + 1, y + 1, w, h],
                    text.clone(),
                    Style::PauseHighlight,
                    true,
                );
                let style = if menu.confirm.is_some() {
                    Style::PauseDisabled
                } else if menu.hover == Some(control)
                    || (menu.hover.is_none() && menu.focus == Some(index))
                {
                    Style::PauseHover
                } else {
                    Style::Pause
                };
                self.draw_text(&mut out, self.rect(control), text, style, true);
            }
        }
        if menu.front.is_some()
            && !menu.front.is_some_and(Screen::character)
            && let Some(msg) = &menu.message
        {
            self.draw_message(&mut out, self.layout.message, msg);
        }
        if let Some(confirm) = &menu.confirm {
            out.push(
                &self.art[6],
                asset_rect(self.layout.dialog_at, &self.art[6]),
            );
            let text = match confirm {
                Confirm::Start => self.creation.layout.start_prompt.clone(),
                Confirm::Quit => self.label(5100, "Are you sure you want to quit?"),
                Confirm::Delete(_) => self.label(5150, "Delete this saved game?"),
                Confirm::Overwrite(..) => self.label(5064, "Overwrite this saved game?"),
            };
            self.draw_message(&mut out, self.layout.dialog_text, &text);
            self.button_frame(&mut out, menu, Control::Yes);
            self.button_frame(&mut out, menu, Control::No);
        }
        out
    }

    fn render_slots(&mut self, out: &mut Frame, menu: &Menu, screen: SlotScreen) {
        for (asset, at) in [
            (&self.art[1], self.layout.slots_at),
            (&self.art[2], [0, 0]),
            (&self.art[3], self.layout.bottom_at),
            (&self.art[4], self.layout.lens_at),
        ] {
            out.push(asset, asset_rect(at, asset));
        }

        out.push(&self.black, self.layout.list);
        out.push(&self.black, self.layout.preview);
        if let Some(preview) = &menu.preview {
            out.push(preview, self.layout.preview);
        }
        if menu.info
            && let Some(slot) = menu.selected_slot()
        {
            match &slot.metadata {
                Ok(metadata) => {
                    let hour = metadata.hours % 24;
                    self.draw_text(
                        out,
                        self.layout.date,
                        format!("Day {}", metadata.hours / 24 + 1),
                        Style::Normal,
                        false,
                    );
                    self.draw_text(
                        out,
                        self.layout.time,
                        format!("{hour:02}:00"),
                        Style::Normal,
                        false,
                    );
                    self.draw_text(
                        out,
                        self.layout.name,
                        metadata.name.clone(),
                        Style::Wrapped,
                        true,
                    );
                    self.draw_text(
                        out,
                        self.layout.location,
                        metadata.location.clone(),
                        Style::Normal,
                        true,
                    );
                }
                Err(error) => self.draw_message(out, self.layout.name, error),
            }
        }
        if menu.editing() && !menu.name.is_empty() {
            self.draw_text(
                out,
                self.layout.name,
                menu.name.clone(),
                Style::Wrapped,
                true,
            );
        }
        out.push(
            &self.art[5],
            asset_rect(
                [self.layout.preview[0], self.layout.preview[1]],
                &self.art[5],
            ),
        );

        for row in 0..self.visible_rows() {
            let index = row + menu.top;
            if index >= menu.count() {
                break;
            }
            let selected = Some(index) == menu.selected;
            let editing_row =
                screen == SlotScreen::Save && index == 0 && selected && !menu.name.is_empty();
            let style = if editing_row {
                Style::Editor
            } else if selected {
                Style::Selected
            } else {
                Style::Normal
            };
            let name = if screen == SlotScreen::Save && index == 0 {
                if editing_row {
                    format!("{}_", menu.name)
                } else {
                    self.label(5055, "New")
                }
            } else {
                slot_name(&menu.slots[index - usize::from(screen == SlotScreen::Save)])
            };
            self.draw_text(out, self.rect(Control::Row(row)), name, style, false);
        }
        self.scrollbar(out, menu);
        for control in [Control::Next, Control::Back, Control::Delete, Control::Info] {
            self.button_frame(out, menu, control);
        }
        let title = match screen {
            SlotScreen::Save => self.label(30, "Save Game"),
            SlotScreen::Load => self.label(31, "Load Game"),
        };
        let title = match menu.hover {
            Some(Control::Next) => {
                if screen == SlotScreen::Save {
                    self.label(7021, "Save Game")
                } else {
                    self.label(7020, "Load Game")
                }
            }
            Some(Control::Back) => self.label(7002, "Back"),
            Some(Control::Delete) => self.label(7022, "Delete Save Game"),
            Some(Control::Info) => self.label(7025, "Toggle Info Display"),
            _ => title,
        };
        self.draw_text(out, self.layout.title, title, Style::Normal, true);
        if let Some(message) = &menu.message {
            self.draw_message(out, self.layout.message, message);
        }
    }
}

fn slot_name(slot: &Slot) -> String {
    slot.metadata
        .as_ref()
        .map(|m| m.name.clone())
        .unwrap_or_else(|_| "Unreadable save".into())
}

fn frame(name: &str, (width, height): (u32, u32), pixels: Vec<[u8; 4]>) -> Asset {
    hud::generated_frame(
        name,
        SpriteFrame {
            width,
            height,
            hotspot: (0, 0),
            offset: (0, 0),
            pixels,
        },
    )
}

fn asset_rect([x, y]: Point, asset: &Asset) -> Rect {
    [x, y, asset.decoded.frame.width, asset.decoded.frame.height]
}

#[derive(Clone, Copy)]
struct Transform {
    factor: f32,
    anchor: [f32; 2],
}

impl Transform {
    fn fit(canvas: Point, size: Point, scale: u16) -> Self {
        let [w, h] = canvas.map(|n| n as f32);
        let factor = (f32::from(scale) / 100.)
            .min(size[0] as f32 / w)
            .min(size[1] as f32 / h);
        Transform {
            factor,
            anchor: [
                (size[0] as f32 - w * factor) / 2.,
                (size[1] as f32 - h * factor) / 2.,
            ],
        }
    }

    fn rect(self, [x, y, w, h]: Rect) -> [f32; 4] {
        let [left, top] = self.anchor;
        let s = self.factor;
        [
            left + x as f32 * s,
            top + y as f32 * s,
            w as f32 * s,
            h as f32 * s,
        ]
    }

    fn contains(self, rect: Rect, (px, py): (u32, u32)) -> bool {
        let [x, y, w, h] = self.rect(rect);
        (x..x + w).contains(&(px as f32)) && (y..y + h).contains(&(py as f32))
    }
}

pub(super) struct Frame {
    transform: Transform,
    slots: bool,
    character: bool,
    parts: Vec<(Asset, Rect, Rect, bool)>,
    options_lens: Option<(Rect, Asset)>,
    backdrop: Option<(Asset, [f32; 4])>,
}

impl Frame {
    fn push(&mut self, asset: &Asset, rect: Rect) {
        self.push_clipped(asset, rect, rect);
    }

    fn push_clipped(&mut self, asset: &Asset, rect: Rect, clip: Rect) {
        self.parts.push((Arc::clone(asset), rect, clip, false));
    }

    pub(super) fn lens_size(&self) -> Option<(u32, u32)> {
        self.options_lens.as_ref().map(|([_, _, w, h], _)| (*w, *h))
    }

    pub(super) fn lens_draws<'a>(
        &'a self,
        inset: Option<&'a Asset>,
    ) -> impl Iterator<Item = OverlayDraw<'a>> {
        self.options_lens.iter().flat_map(move |(rect, frame)| {
            inset
                .into_iter()
                .chain(std::iter::once(frame))
                .map(move |asset| OverlayDraw {
                    asset,
                    rect: self.transform.rect(*rect),
                    clip: self.transform.rect(*rect),
                    additive: false,
                    opacity: 255,
                })
        })
    }

    pub(super) fn draws(&self) -> impl Iterator<Item = OverlayDraw<'_>> {
        self.backdrop
            .iter()
            .map(|(asset, rect)| OverlayDraw {
                asset,
                rect: *rect,
                clip: *rect,
                additive: false,
                opacity: 255,
            })
            .chain(
                self.parts
                    .iter()
                    .map(|(asset, rect, clip, additive)| OverlayDraw {
                        asset,
                        rect: self.transform.rect(*rect),
                        clip: self.transform.rect(*clip),
                        additive: *additive,
                        opacity: 255,
                    }),
            )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Control {
    Arrow(usize),
    Name,
    Pause(usize),
    Row(usize),
    Next,
    Back,
    Delete,
    Info,
    Up,
    Down,
    Track,
    ThumbTop,
    ThumbMiddle,
    ThumbBottom,
    Yes,
    No,
}

impl Control {
    fn button_sound(self) -> Option<ButtonSound> {
        match self {
            Self::Pause(_) => Some(ButtonSound::Morph),
            Self::Arrow(_)
            | Self::Next
            | Self::Back
            | Self::Delete
            | Self::Info
            | Self::Up
            | Self::Down => Some(ButtonSound::Artwork),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SlotScreen {
    Save,
    Load,
}

enum Confirm {
    Start,
    Quit,
    Delete(String),
    Overwrite(String, String),
}

pub(super) enum Command {
    Stay,
    Intro,
    Credits,
    EnterGame,
    Preview,
    Allocate,
    Shop,
    Start,
    ReturnMain,
    LastSave,
    BackToAllocation,
    BackToIdentity,
    Continue,
    Quit,
    Save { id: Option<String>, name: String },
    Load(String),
    Delete(String),
}

#[derive(Default)]
pub(super) struct Menu {
    pub(super) front: Option<Screen>,
    pub(super) identity: Identity,
    slots_screen: Option<SlotScreen>,
    pub(super) options: Option<options::Options>,
    confirm: Option<Confirm>,
    focus: Option<usize>,
    hover: Option<Control>,
    down: Option<Control>,
    slots: Vec<Slot>,
    selected: Option<usize>,
    top: usize,
    name: String,
    info: bool,
    preview: Option<Asset>,
    pub(super) message: Option<String>,
}

impl Menu {
    fn count(&self) -> usize {
        self.slots.len() + usize::from(self.slots_screen == Some(SlotScreen::Save))
    }

    fn max_top(&self, theme: &Classic) -> usize {
        self.count().saturating_sub(theme.visible_rows())
    }

    fn selected_slot(&self) -> Option<&Slot> {
        let index = self
            .selected?
            .checked_sub(usize::from(self.slots_screen == Some(SlotScreen::Save)))?;
        self.slots.get(index)
    }

    pub(super) fn refresh(&mut self, store: Result<&save::Store, &str>, theme: &Classic) {
        self.message = None;
        self.slots = match store.map_err(str::to_owned).and_then(save::Store::slots) {
            Ok(slots) => slots,
            Err(error) => {
                self.message = Some(error);
                Vec::new()
            }
        };
        self.top = 0;
        let first =
            usize::from(self.slots_screen == Some(SlotScreen::Save) && !self.slots.is_empty());
        self.select((self.count() != 0).then_some(first), theme, store.ok());
    }

    fn select(&mut self, index: Option<usize>, theme: &Classic, store: Option<&save::Store>) {
        self.selected = index;
        if let Some(index) = index {
            self.top = self
                .top
                .min(index)
                .max((index + 1).saturating_sub(theme.visible_rows()));
        }
        self.preview = self
            .selected_slot()
            .and_then(|slot| store?.preview(&slot.id).ok())
            .and_then(|rgb| {
                (!rgb.is_empty()).then(|| {
                    frame(
                        "pause/save-preview",
                        save::PREVIEW_SIZE,
                        rgb.as_chunks::<3>()
                            .0
                            .iter()
                            .map(|&[r, g, b]| [r, g, b, 255])
                            .collect(),
                    )
                })
            });
    }

    pub(super) fn back(&mut self) -> Command {
        self.down = None;
        self.hover = None;
        if self.confirm.take().is_some() || self.slots_screen.take().is_some() {
            return Command::Stay;
        }
        match self.front {
            Some(Screen::Main) => {
                self.confirm = Some(Confirm::Quit);
                Command::Stay
            }
            Some(Screen::Single) => self.goto(Screen::Main),
            Some(Screen::Pick) => self.goto(Screen::Single),
            Some(Screen::Identity | Screen::Pregen) => self.goto(Screen::Pick),
            Some(Screen::Allocate) => Command::BackToIdentity,
            Some(Screen::Shop) => Command::BackToAllocation,
            None => Command::Continue,
        }
    }

    fn finish_confirmation(&mut self) -> Command {
        match self.confirm.take() {
            Some(Confirm::Start) => Command::Start,
            Some(Confirm::Quit) if self.front.is_none() => Command::ReturnMain,
            Some(Confirm::Quit) => Command::Quit,
            Some(Confirm::Delete(id)) => Command::Delete(id),
            Some(Confirm::Overwrite(id, name)) => Command::Save { id: Some(id), name },
            None => Command::Stay,
        }
    }

    fn activate(
        &mut self,
        control: Control,
        theme: &Classic,
        store: Result<&save::Store, &str>,
    ) -> Command {
        if self.front.is_some() && self.slots_screen.is_none() && self.confirm.is_none() {
            return self.activate_front(control, theme, store);
        }
        match control {
            Control::Pause(0 | 1) => {
                self.slots_screen = Some(if control == Control::Pause(0) {
                    SlotScreen::Save
                } else {
                    SlotScreen::Load
                });
                self.name.clear();
                self.info = true;
                self.refresh(store, theme);
                self.hover = None;
            }
            Control::Pause(2) => self.options = Some(options::Options::default()),
            Control::Pause(3) => self.confirm = Some(Confirm::Quit),
            Control::Pause(4) => return Command::Continue,
            Control::Row(row) => self.select(Some(row + self.top), theme, store.ok()),
            Control::Next => {
                if let Some(slot) = self.selected_slot() {
                    if self.slots_screen == Some(SlotScreen::Save) {
                        self.confirm = Some(Confirm::Overwrite(slot.id.clone(), slot_name(slot)));
                    } else {
                        return Command::Load(slot.id.clone());
                    }
                } else if self.slots_screen == Some(SlotScreen::Save) {
                    return Command::Save {
                        id: None,
                        name: self.name.clone(),
                    };
                }
            }
            Control::Back | Control::No => return self.back(),
            Control::Delete => {
                if let Some(slot) = self.selected_slot() {
                    self.confirm = Some(Confirm::Delete(slot.id.clone()));
                }
            }
            Control::Info => self.info = !self.info,
            Control::Up => self.scroll(-1, theme),
            Control::Down => self.scroll(1, theme),
            Control::Yes => return self.finish_confirmation(),
            _ => {}
        }
        Command::Stay
    }

    pub(super) fn scroll(&mut self, delta: isize, theme: &Classic) {
        if self.slots_screen.is_some() && self.confirm.is_none() {
            self.top = self
                .top
                .saturating_add_signed(delta)
                .min(self.max_top(theme));
        }
    }

    fn hit(
        &self,
        point: Option<(u32, u32)>,
        transform: Transform,
        theme: &Classic,
    ) -> Option<Control> {
        let contains =
            |control| point.is_some_and(|point| transform.contains(theme.rect(control), point));
        if self.confirm.is_some() {
            [Control::Yes, Control::No]
                .into_iter()
                .find(|&c| contains(c))
        } else if self.slots_screen.is_some() {
            [
                Control::Next,
                Control::Back,
                Control::Delete,
                Control::Info,
                Control::Up,
                Control::Down,
                Control::Track,
            ]
            .into_iter()
            .chain(
                (0..self
                    .count()
                    .saturating_sub(self.top)
                    .min(theme.visible_rows()))
                    .map(Control::Row),
            )
            .find(|&c| contains(c))
        } else {
            if let Some(screen) = self.front.filter(|s| s.character()) {
                [Control::Next, Control::Back]
                    .into_iter()
                    .chain((0..screen.arrows()).map(Control::Arrow))
                    .chain((screen == Screen::Identity).then_some(Control::Name))
                    .find(|&c| contains(c))
            } else {
                (0..self.labels(&theme.layout).len())
                    .map(Control::Pause)
                    .find(|&c| contains(c))
            }
        }
    }

    pub(super) fn hover(
        &mut self,
        point: Option<(u32, u32)>,
        size: Point,
        scale: u16,
        theme: &Classic,
        audio: Option<&Audio>,
    ) -> bool {
        let transform = theme.transform(size, scale);
        let next = self.hit(point, transform, theme);
        let mut desc_changed = false;
        if self.front == Some(Screen::Identity)
            && let Some(p) = point
        {
            let desc = [
                theme.creation.layout.gender,
                theme.creation.layout.race,
                theme.creation.layout.background,
            ]
            .iter()
            .position(|r| {
                transform.contains([0, r[1].saturating_sub(9), r[0] + r[2] + 40, r[3] + 18], p)
            });
            if let Some(desc) = desc {
                desc_changed = self.identity.description != desc;
                self.identity.description = desc;
            }
        }
        let previous_top = self.top;
        if self.down == Some(Control::Track)
            && let Some((_, y)) = point
        {
            self.move_scroll_thumb(y, transform, theme);
        }
        let changed = next != std::mem::replace(&mut self.hover, next);
        if changed {
            self.pointer_sound(ButtonEvent::Enter, audio);
        }
        changed || self.top != previous_top || desc_changed
    }

    fn move_scroll_thumb(&mut self, y: u32, transform: Transform, theme: &Classic) {
        let [_, top, _, h] = transform.rect(theme.layout.scroll);
        let pad = h * 0.05;
        let fraction = ((y as f32 - top - pad) / (h - 2. * pad)).clamp(0., 1.);
        self.top = (fraction * self.max_top(theme) as f32).round() as usize;
    }

    pub(super) fn mouse(
        &mut self,
        pressed: bool,
        pointer: (Option<(u32, u32)>, Point, u16),
        theme: &Classic,
        store: Result<&save::Store, &str>,
    ) -> Command {
        if pressed {
            self.down = self.hover;
            if self.down == Some(Control::Track)
                && let (Some((_, y)), size, scale) = pointer
            {
                self.move_scroll_thumb(y, theme.transform(size, scale), theme);
            }
        } else if let Some(control) = self.down.take()
            && self.hover == Some(control)
        {
            return self.activate(control, theme, store);
        }
        Command::Stay
    }

    pub(super) fn key(
        &mut self,
        key: &Key,
        audio: Option<&Audio>,
        text: Option<&str>,
        theme: &Classic,
        store: Result<&save::Store, &str>,
    ) -> Command {
        let activate = |menu: &mut Self, control: Control| {
            if let Some(sound) = control.button_sound() {
                sound.play(ButtonEvent::Shortcut, audio);
            }
            menu.activate(control, theme, store)
        };
        if self.front == Some(Screen::Identity) && self.identity.editing {
            match key {
                Key::Named(NamedKey::Escape) => {
                    self.identity.name.clone_from(&self.identity.before_edit);
                    self.identity.editing = false;
                }
                Key::Named(NamedKey::Enter | NamedKey::Tab) => self.identity.editing = false,
                Key::Named(NamedKey::Backspace) => {
                    self.identity.name.pop();
                }
                _ => {
                    if let Some(text) = text {
                        for ch in text.chars().filter(|c| !c.is_control()) {
                            if self.identity.name.chars().count() < 23 {
                                self.identity.name.push(ch);
                            }
                        }
                    }
                }
            }
            self.message = None;
            return Command::Stay;
        }
        if *key == Key::Named(NamedKey::Escape) {
            return self.back();
        }
        if self.confirm.is_some() {
            return match key {
                Key::Named(NamedKey::Enter) => self.finish_confirmation(),
                Key::Character(ch) if ch.eq_ignore_ascii_case("y") => self.finish_confirmation(),
                Key::Character(ch) if ch.eq_ignore_ascii_case("n") => self.back(),
                _ => Command::Stay,
            };
        }
        if let Some(front) = self.front.filter(|_| self.slots_screen.is_none()) {
            if front.character() {
                return if *key == Key::Named(NamedKey::Enter) {
                    activate(self, Control::Next)
                } else {
                    Command::Stay
                };
            }
            let keys = match front {
                Screen::Main => "soce",
                Screen::Single => "nllvx",
                Screen::Pick => "pnx",
                _ => "",
            };
            if let Key::Character(c) = key
                && let Some(i) = keys.find(c.to_ascii_lowercase().as_str())
            {
                return activate(self, Control::Pause(i));
            }
        }
        let step = match key {
            Key::Named(NamedKey::ArrowUp) => -1,
            Key::Named(NamedKey::ArrowDown) => 1,
            _ => 0,
        };
        if self.slots_screen.is_none() {
            if step != 0 {
                let count = self.labels(&theme.layout).len();
                self.focus = Some(
                    self.focus
                        .map_or(if step > 0 { 0 } else { count - 1 }, |i| {
                            (i as isize + step).rem_euclid(count as isize) as usize
                        }),
                );
            } else if *key == Key::Named(NamedKey::Enter)
                && let Some(index) = self.focus
            {
                return activate(self, Control::Pause(index));
            }
        } else {
            match key {
                Key::Named(NamedKey::Enter) => return activate(self, Control::Next),
                Key::Named(NamedKey::Delete) => {
                    return activate(self, Control::Delete);
                }
                Key::Named(NamedKey::ArrowUp | NamedKey::ArrowDown) if self.count() != 0 => {
                    let index = self
                        .selected
                        .unwrap_or(0)
                        .saturating_add_signed(step)
                        .min(self.count() - 1);
                    self.select(Some(index), theme, store.ok());
                }
                Key::Named(NamedKey::Backspace) if self.editing() => {
                    self.name.pop();
                }
                _ if self.editing() => {
                    if let Some(text) = text {
                        let available = 80usize.saturating_sub(self.name.chars().count());
                        self.name
                            .extend(text.chars().filter(|ch| !ch.is_control()).take(available));
                    }
                }
                _ => {}
            }
        }
        Command::Stay
    }

    pub(super) fn pointer_sound(&self, event: ButtonEvent, audio: Option<&Audio>) {
        if let Some(control) = self.hover
            && (!matches!(event, ButtonEvent::Up) || self.down == Some(control))
            && let Some(sound) = control.button_sound()
        {
            sound.play(event, audio);
        }
    }

    pub(super) fn editing(&self) -> bool {
        self.front == Some(Screen::Identity) && self.identity.editing
            || self.slots_screen == Some(SlotScreen::Save)
                && self.selected == Some(0)
                && self.confirm.is_none()
    }

    pub(super) fn diagnostic(&self, theme: &Classic, size: Point, scale: u16) -> serde_json::Value {
        if let Some(options) = &self.options {
            return options.diagnostic(theme, size, scale);
        }
        if self.front.is_some() && self.slots_screen.is_none() {
            return self.front_diagnostic(theme, size, scale);
        }
        let screen = match self.slots_screen {
            Some(SlotScreen::Save) => "save",
            Some(SlotScreen::Load) => "load",
            None => "pause",
        };
        let transform = theme.transform(size, scale);
        let controls: BTreeMap<_, _> = [
            ("save", Control::Pause(0)),
            ("load", Control::Pause(1)),
            ("options", Control::Pause(2)),
            ("quit", Control::Pause(3)),
            ("continue", Control::Pause(4)),
            ("next", Control::Next),
            ("back", Control::Back),
            ("delete", Control::Delete),
            ("info", Control::Info),
            ("yes", Control::Yes),
            ("no", Control::No),
        ]
        .into_iter()
        .filter(|(_, control)| {
            if self.confirm.is_some() {
                matches!(control, Control::Yes | Control::No)
            } else if self.slots_screen.is_some() {
                matches!(
                    control,
                    Control::Next | Control::Back | Control::Delete | Control::Info
                )
            } else {
                matches!(control, Control::Pause(_))
            }
        })
        .map(|(label, control)| (label, transform.rect(theme.rect(control))))
        .collect();
        let rows: Vec<_> = (0..self
            .count()
            .saturating_sub(self.top)
            .min(theme.visible_rows()))
            .map(|row| transform.rect(theme.rect(Control::Row(row))))
            .collect();
        serde_json::json!({
            "screen":screen,"bounds":transform.rect([0,0,theme.layout.canvas[0],theme.layout.canvas[1]]),
            "controls":controls,"rows":rows,"selected":self.selected,"preview":self.preview.is_some(),
            "confirmation":self.confirm.is_some(),"message":self.message,
        })
    }
}

impl Frame {
    pub(super) fn front_lens(&mut self) {
        if let Some((rect, frame)) = self.options_lens.take() {
            self.push(&frame, rect);
        }
    }
}
impl Classic {
    pub(super) fn creation_message(&mut self, frame: &mut Frame, message: &str) {
        self.draw_message(frame, self.layout.message, message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed game data and the three M138 Falchion saves"]
    fn installed_falchion_slots_dispatch_and_validate_all_maps() {
        let store = save::Store::user().unwrap();
        let mut game = crate::viewer::interaction_tests::resources();
        let catalog = arcanum_rs::content::maps::Catalog::load(&mut game).unwrap();
        let theme = Classic::load(&ThemeSource::embedded_pause(), &mut game, None).unwrap();
        let mut menu = Menu::default();
        menu.goto(Screen::Single);
        menu.activate(Control::Pause(1), &theme, Ok(&store));

        for (name, id) in [
            (
                "M138 - Falchion from the altar",
                "000000000000000018f03a958989e3bc0004a14e00000001",
            ),
            (
                "M138 - Shell with Kryggird's Falchion",
                "000000000000000018f03ac12fb842000004a14e00000003",
            ),
            (
                "M138 - Falchion ending",
                "000000000000000018f03ac1480928de0004a14e00000005",
            ),
        ] {
            let index = menu
                .slots
                .iter()
                .position(|slot| slot_name(slot) == name)
                .unwrap();
            menu.scroll(index as isize - menu.top as isize, &theme);
            menu.activate(Control::Row(index - menu.top), &theme, Ok(&store));
            let Command::Load(selected) = menu.activate(Control::Next, &theme, Ok(&store)) else {
                panic!("Load Game did not dispatch {name}");
            };
            assert_eq!(selected, id);
            let state = store.load(&selected).unwrap();
            assert_eq!(
                menu.selected_slot()
                    .unwrap()
                    .metadata
                    .as_ref()
                    .unwrap()
                    .location,
                state.map
            );
            state.validate_maps(&mut game, &catalog).unwrap();
        }
    }

    #[test]
    #[ignore = "requires installed Classic panels and hardware Vulkan"]
    fn installed_readable_creation_uses_semantic_fields_and_keeps_morph_navigation() {
        let dir = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut game = Vfs::from_game(&dir, Policy::Ce).unwrap();
        let mut reader = arcanum_rs::content::world::InventoryReader::new(
            Vfs::from_game(&dir, Policy::Ce).unwrap(),
        );
        let mut baseline_menu = None;
        for readable in [false, true] {
            let hud = if readable {
                hud::tests::readable_hud(&mut game)
            } else {
                hud::Hud::load(&ThemeSource::hud(), &mut game, Some(175)).unwrap()
            };
            let mut theme =
                Classic::load(&ThemeSource::embedded_pause(), &mut game, Some(&hud)).unwrap();
            let mut menu = Menu::main();
            let front = theme.render(&menu, [1280, 720], 125, Default::default());
            let (pixels, _) = hud::tests::render_overlays((1280, 720), 1, [], front.draws());
            if let Some(original) = &baseline_menu {
                assert!(original == &pixels);
            } else {
                baseline_menu = Some(pixels);
            }
            assert!(theme.slot_text.is_empty());
            menu.goto(Screen::Identity);
            menu.activate_front(Control::Arrow(5), &theme, Err("no save store"));
            menu.identity.name = "Alexandria".into();
            menu.prepare_preview(&theme, &mut reader).unwrap();
            for (size, scale) in [([1280, 720], 125), ([1920, 1080], 175)] {
                let mut frame = theme.render(&menu, size, scale, Default::default());
                let [x, y, w, h] = frame.transform.rect(theme.creation.layout.name);
                assert_eq!(
                    menu.hit(
                        Some(((x + w / 2.) as u32, (y + h / 2.) as u32)),
                        frame.transform,
                        &theme
                    ),
                    Some(Control::Name)
                );
                frame.backdrop = Some((
                    theme.black.clone(),
                    [0., 0., size[0] as f32, size[1] as f32],
                ));
                let viewport = (size[0], size[1]);
                let preset = if readable { "readable" } else { "original" };
                hud::tests::capture_panel(
                    &format!("character-creation-{preset}"),
                    viewport,
                    hud::tests::render_overlays(viewport, 1, [], frame.draws()),
                );
                if readable {
                    for (style, minimum) in [
                        (Style::CharacterStats, 15),
                        (Style::CharacterHeading, 2),
                        (Style::Wrapped, 1),
                        (Style::Normal, 3),
                    ] {
                        assert!(
                            theme
                                .slot_text
                                .iter()
                                .filter(|((_, _, s, _), art)| *s == style
                                    && art.decoded.frame.pixels.iter().any(|p| p[3] > 0))
                                .count()
                                >= minimum
                        );
                    }
                    let description = theme
                        .slot_text
                        .iter()
                        .find(|((_, _, s, _), _)| *s == Style::Wrapped)
                        .unwrap();
                    assert!(description.0.0.len() > 80);
                    let cached = description.1.clone();
                    assert!(
                        theme
                            .render(&menu, size, scale, Default::default())
                            .draws()
                            .any(|d| Arc::ptr_eq(d.asset, &cached))
                    );
                    // Same letters and rectangle isolate the configured hierarchy from content.
                    let rect = theme.creation.layout.stats_title;
                    let value = "Initial Stats".to_owned();
                    let mut probe = frame;
                    for style in [Style::CharacterHeading, Style::Normal] {
                        theme.draw_text(&mut probe, rect, value.clone(), style, true);
                    }
                    let width = |style| {
                        let f = &theme.slot_text[&(value.clone(), [rect[2], rect[3]], style, true)]
                            .decoded
                            .frame;
                        let xs = f
                            .pixels
                            .iter()
                            .enumerate()
                            .filter(|(_, p)| p[3] > 0)
                            .map(|(i, _)| i % f.width as usize);
                        xs.clone().max().unwrap() - xs.min().unwrap()
                    };
                    assert!(width(Style::CharacterHeading) > width(Style::Normal));
                } else {
                    assert!(theme.slot_text.is_empty());
                }
            }
        }
    }

    #[test]
    #[ignore = "requires installed Classic panels and hardware Vulkan"]
    fn installed_readable_slots_keep_row_hits_and_render_metadata_at_target_scale() {
        let mut game =
            Vfs::from_game(std::env::var_os("ARCANUM_GAME_DIR").unwrap(), Policy::Ce).unwrap();
        let hud = hud::tests::readable_hud(&mut game);
        let mut theme =
            Classic::load(&ThemeSource::embedded_pause(), &mut game, Some(&hud)).unwrap();
        let mut menu = Menu {
            slots_screen: Some(SlotScreen::Load),
            selected: Some(0),
            info: true,
            slots: vec![Slot {
                id: "fixture".into(),
                metadata: Ok(save::Metadata {
                    name: "Virgil at the crash site".into(),
                    location: "Crash Site".into(),
                    hours: 49,
                    saved_at_ms: 0,
                }),
            }],
            ..Default::default()
        };
        assert_eq!(theme.row_height(), 20);
        for (size, scale) in [([1280, 720], 125), ([1920, 1080], 175)] {
            let frame = theme.render(&menu, size, scale, Default::default());
            let row = theme.rect(Control::Row(0));
            let [x, y, w, h] = frame.transform.rect(row);
            assert_eq!(
                menu.hit(
                    Some(((x + w / 2.) as u32, (y + h - 1.) as u32)),
                    frame.transform,
                    &theme
                ),
                Some(Control::Row(0))
            );
            let field = |value: &str| {
                theme
                    .slot_text
                    .iter()
                    .find(|((v, _, _, _), _)| v == value)
                    .unwrap()
                    .1
            };
            for value in ["Day 3", "01:00", "Crash Site", "Virgil at the crash site"] {
                assert!(
                    field(value).decoded.frame.pixels.iter().any(|p| p[3] > 0),
                    "{value}"
                );
            }
            let label = theme.slot_text[&(
                "Virgil at the crash site".to_owned(),
                [row[2], row[3]],
                Style::Selected,
                false,
            )]
                .clone();
            assert_eq!(
                (label.decoded.frame.width, label.decoded.frame.height),
                (w.round() as u32, h.round() as u32)
            );
            assert!(
                label
                    .decoded
                    .frame
                    .pixels
                    .iter()
                    .any(|p| p[..3] == theme.layout.selected_color[..3] && p[3] > 0)
            );
            hud::tests::capture_panel(
                "load-readable",
                (size[0], size[1]),
                hud::tests::render_overlays((size[0], size[1]), 1, [], frame.draws()),
            );
            let next = theme.render(&menu, size, scale, Default::default());
            assert!(next.draws().any(|d| Arc::ptr_eq(d.asset, &label)));
        }
        menu.slots_screen = Some(SlotScreen::Save);
        menu.name = "W".repeat(79);
        let mut editor = |tail| {
            menu.name.truncate(79);
            menu.name.push(tail);
            let frame = theme.render(&menu, [1280, 741], 125, Default::default());
            let [_, _, w, h] = theme.layout.name;
            let preview = &theme.slot_text[&(menu.name.clone(), [w, h], Style::Wrapped, true)];
            let pixels = &preview.decoded.frame;
            let dims = frame.transform.rect(theme.layout.name);
            assert_eq!(
                (pixels.width, pixels.height),
                (dims[2].round() as u32, dims[3].round() as u32)
            );
            let row = &theme.slot_text[&(
                format!("{}_", menu.name),
                [theme.layout.list[2], theme.row_height()],
                Style::Editor,
                false,
            )];
            (row.clone(), preview.clone())
        };
        let (row_i, preview_i) = editor('i');
        let (row_w, preview_w) = editor('W');
        assert_ne!(row_i.decoded.frame.pixels, row_w.decoded.frame.pixels);
        fn end(asset: &Asset) -> &[[u8; 4]] {
            let f = &asset.decoded.frame;
            &f.pixels[(f.height / 2 * f.width) as usize..]
        }
        assert_ne!(end(&preview_i), end(&preview_w));
        let main = theme.render(&Menu::main(), [1280, 720], 125, Default::default());
        assert!(main.draws().all(|d| {
            !theme
                .slot_text
                .values()
                .any(|asset| Arc::ptr_eq(d.asset, asset))
        }));
    }

    #[test]
    #[ignore = "requires installed Arcanum data"]
    fn morph_label_keeps_its_final_glyph_outside_a_narrow_button() {
        let mut game = Vfs::from_game(
            std::env::var_os("ARCANUM_GAME_DIR").expect("set ARCANUM_GAME_DIR"),
            Policy::Ce,
        )
        .unwrap();
        let mut theme = Classic::load(&ThemeSource::embedded_pause(), &mut game, None).unwrap();
        theme.layout.pause_hit_width = 100;
        let menu = Menu::main();
        let hit = theme.rect(Control::Pause(0));
        let title = theme.label(menu.labels(&theme.layout)[0], "");
        let reference =
            theme
                .menu_font
                .render(&title, theme.layout.canvas, theme.layout.menu_color, false);
        assert!(reference.width > hit[2]);
        let frame = theme.render(&menu, theme.layout.canvas, 100, Default::default());
        let (face, rect, clip, _) = &frame.parts[3]; // Background, shadow, relief, face.
        assert_eq!(face.decoded.frame.pixels, reference.pixels);
        assert_eq!(rect[0] + rect[2] / 2, theme.layout.pause_center);
        assert_eq!(rect[1], hit[1]);
        assert!(clip[0] <= rect[0] && clip[0] + clip[2] >= rect[0] + reference.width);
        assert_eq!(theme.rect(Control::Pause(0)), hit);
    }
}
