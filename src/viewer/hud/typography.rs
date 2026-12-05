//! Package and user typography settings. Relative font paths belong to the
//! file that declared them, including when a user overrides only a role's size.
use super::*;
use ab_glyph::{Font as _, FontArc, FontVec, GlyphId, ScaleFont, VariableFont};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Clone, Copy, Default, PartialEq, Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
enum Preset {
    #[default]
    OriginalClassic,
    ReadableClassic,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Settings {
    preset: Option<Preset>,
    roles: BTreeMap<String, Role>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Weight {
    #[default]
    Regular,
    Bold,
}

impl Weight {
    fn coordinate(self) -> u16 {
        match self {
            Self::Regular => 400,
            Self::Bold => 700,
        }
    }
}

#[derive(Clone, Default, Deserialize)]
struct Role {
    file: Option<PathBuf>,
    bold_file: Option<PathBuf>,
    size: Option<u16>,
    weight: Option<Weight>,
    #[serde(default, deserialize_with = "role_color")]
    color: Option<Color>,
    #[serde(default, deserialize_with = "role_color")]
    outline_color: Option<Color>,
    outline_width: Option<u8>,
    line_gap: Option<u32>,
    #[serde(flatten)]
    children: BTreeMap<String, Role>,
}

fn role_color<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Color>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Value {
        Channels(Color),
        Hex(String),
    }
    match Value::deserialize(d)? {
        Value::Channels(rgba) => Ok(Some(rgba)),
        Value::Hex(value) => {
            let digits = value
                .strip_prefix('#')
                .filter(|s| matches!(s.len(), 6 | 8) && s.bytes().all(|b| b.is_ascii_hexdigit()))
                .ok_or_else(|| serde::de::Error::custom("expected #RRGGBB or #RRGGBBAA"))?;
            let mut color = [255; 4];
            for (i, channel) in color.iter_mut().take(digits.len() / 2).enumerate() {
                *channel = u8::from_str_radix(&digits[2 * i..2 * i + 2], 16)
                    .map_err(serde::de::Error::custom)?;
            }
            Ok(Some(color))
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Stroke {
    width: u8,
    color: Color,
}

impl Role {
    fn apply(&mut self, other: &Self) {
        if other.file.is_some() && self.file != other.file {
            self.file.clone_from(&other.file);
            self.bold_file = None;
        }
        if other.bold_file.is_some() {
            self.bold_file.clone_from(&other.bold_file);
        }
        self.size = other.size.or(self.size);
        self.weight = other.weight.or(self.weight);
        self.color = other.color.or(self.color);
        self.outline_color = other.outline_color.or(self.outline_color);
        self.outline_width = other.outline_width.or(self.outline_width);
        self.line_gap = other.line_gap.or(self.line_gap);
    }

    fn flatten(
        mut self,
        name: String,
        directory: &Path,
        embedded: bool,
        out: &mut BTreeMap<String, Role>,
    ) {
        for path in [&mut self.file, &mut self.bold_file].into_iter().flatten() {
            if !path.as_os_str().is_empty()
                && path.to_str().is_none_or(|p| !p.starts_with("bundled:"))
            {
                *path = if embedded && path.is_relative() {
                    PathBuf::from(format!("bundled:{}", path.display()))
                } else {
                    directory.join(&*path)
                };
            }
        }
        for (child, spec) in std::mem::take(&mut self.children) {
            spec.flatten(format!("{name}.{child}"), directory, embedded, out);
        }
        out.insert(name, self);
    }
}

impl Settings {
    fn flatten(self, path: &Path, embedded: bool) -> BTreeMap<String, Role> {
        let mut out = BTreeMap::new();
        for (name, spec) in self.roles {
            spec.flatten(
                name,
                path.parent().unwrap_or(Path::new(".")),
                embedded,
                &mut out,
            );
        }
        out
    }
}

#[derive(Clone, Default)]
pub(in crate::viewer) struct Typography {
    preset: Preset,
    faces: BTreeMap<String, Arc<Face>>,
    fitted: BTreeMap<(PathBuf, u16, u16, Option<Stroke>), Arc<Face>>,
    styles: BTreeMap<String, Role>,
}

impl Typography {
    pub fn load(
        source: &ThemeSource,
        package: Option<&str>,
        user: Option<&Path>,
    ) -> Result<Self, Box<dyn Error>> {
        let Some(package) = package else {
            return Ok(Self::default());
        };
        let path = source.path().with_file_name(package);
        let embedded = source.directory().is_none();
        let source_text = if embedded {
            include_str!("../../../ui/classic/typography.toml").to_owned()
        } else {
            match fs::read_to_string(&path) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    eprintln!(
                        "Typography {}: {e}. Using theme font defaults.",
                        path.display()
                    );
                    String::new()
                }
                Err(e) => return Err(format!("{}: {e}", path.display()).into()),
            }
        };
        let settings: Settings =
            toml::from_str(&source_text).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut preset = settings.preset.unwrap_or_default();
        let defaults = settings.flatten(&path, embedded);
        let mut overrides = BTreeMap::new();
        if let Some(path) = user {
            match fs::read_to_string(path) {
                Ok(text) => {
                    let patch: Settings =
                        toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
                    preset = patch.preset.unwrap_or(preset);
                    overrides = patch.flatten(path, false);
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{}: {e}", path.display()).into()),
            }
        }
        let mut typography = Self {
            preset,
            ..Default::default()
        };
        if typography.preset == Preset::OriginalClassic {
            return Ok(typography);
        }
        let mut fonts = BTreeMap::new();
        let mut names: std::collections::BTreeSet<_> = defaults
            .keys()
            .chain(overrides.keys())
            .map(String::as_str)
            .collect();
        if names.contains("responses") {
            names.insert("dialogue.responses");
        }
        for name in names {
            let mut role = Role::default();
            for (layer, personal) in [(&defaults, false), (&overrides, true)] {
                if personal {
                    let legacy = match name {
                        "character.heading" => Some("heading"),
                        "character.body" | "character.stats" => Some("hud"),
                        _ => None,
                    };
                    if let Some(old) = legacy.and_then(|key| layer.get(key)) {
                        role.apply(old);
                    }
                }
                for (idx, _) in name.match_indices('.') {
                    if let Some(parent) = layer.get(&name[..idx]) {
                        role.apply(parent);
                    }
                }
                if name == "dialogue.responses"
                    && let Some(old) = layer.get("responses")
                {
                    role.apply(old);
                }
                if let Some(spec) = layer.get(name) {
                    role.apply(spec);
                }
            }
            let role = typography.styles.entry(name.to_owned()).or_insert(role);
            let Some(regular) = role.file.as_ref().filter(|p| !p.as_os_str().is_empty()) else {
                continue;
            };
            let size = role.size.unwrap_or(16);
            if !(6..=64).contains(&size) || role.line_gap.unwrap_or_default() > 32 {
                return Err(
                    format!("Typography role {name} requires size 6–64 and line_gap 0–32").into(),
                );
            }
            let weight = role.weight.unwrap_or_default();
            if role.outline_width.is_some_and(|width| width > 4) {
                return Err(format!("Typography role {name} requires outline_width 0–4").into());
            }
            let stroke = role.outline_width.map(|width| Stroke {
                width,
                color: role.outline_color.unwrap_or([0, 0, 0, 255]),
            });
            let bold = role
                .bold_file
                .as_ref()
                .filter(|p| weight == Weight::Bold && !p.as_os_str().is_empty());
            for path in bold.into_iter().chain(std::iter::once(regular)) {
                let font = fonts.entry((path.clone(), weight)).or_insert_with(|| {
                    load_font(path, weight)
                        .map_err(|e| eprintln!("Typography {}: {e}", path.display()))
                        .ok()
                });
                if let Some((font, coordinate)) = font {
                    let face = typography
                        .fitted
                        .entry((path.clone(), *coordinate, size, stroke))
                        .or_insert_with(|| {
                            Arc::new(Face::new(
                                font.clone(),
                                size,
                                path.clone(),
                                *coordinate,
                                stroke,
                            ))
                        });
                    typography.faces.insert(name.to_owned(), face.clone());
                    break;
                }
            }
        }
        Ok(typography)
    }

    fn declared_role<'a>(&self, mut name: &'a str) -> Option<&'a str> {
        if name == "responses" && self.styles.contains_key("dialogue.responses") {
            return Some("dialogue.responses");
        }
        while !self.styles.contains_key(name) {
            name = name.rsplit_once('.')?.0;
        }
        Some(name)
    }

    pub fn face(&self, role: Option<&str>) -> Option<&Arc<Face>> {
        self.faces.get(self.declared_role(role?)?)
    }

    pub(super) fn style(&self, role: Option<&str>, mut font: Font) -> Font {
        if let Some(name) = role.and_then(|r| self.declared_role(r))
            && self.faces.contains_key(name)
        {
            let spec = &self.styles[name];
            font.color = spec.color.unwrap_or(font.color);
            font.line_gap = spec.line_gap.unwrap_or(font.line_gap);
        }
        font
    }

    pub fn label_face(&mut self, role: Option<&str>, height: Option<u32>) -> Option<Arc<Face>> {
        let face = self.face(role)?.clone();
        let Some(height) = height.filter(|&h| h < face.pitch) else {
            return Some(face);
        };
        let mut em = (u32::from(face.em) * height / face.pitch).max(1) as u16;
        loop {
            let smaller = self.sized(&face, em);
            if smaller.pitch <= height || em == 1 {
                return Some(smaller);
            }
            em -= 1;
        }
    }

    pub(super) fn sized(&mut self, face: &Face, em: u16) -> Arc<Face> {
        self.fitted
            .entry((face.path.clone(), face.weight, em, face.stroke))
            .or_insert_with(|| {
                Arc::new(Face::new(
                    face.font.clone(),
                    em,
                    face.path.clone(),
                    face.weight,
                    face.stroke,
                ))
            })
            .clone()
    }

    // Fit the complete value, including overhangs, without compressing glyphs.
    // Short values start again at the configured size on the next update.
    pub(super) fn fit_line(&mut self, text: Text, width: u32, scale: u32) -> Text {
        self.fit_pixels(text, (width * scale / 100).max(1), scale)
    }

    pub(super) fn fit_pixels(&mut self, mut text: Text, pixels: u32, scale: u32) -> Text {
        while let Glyphs::Outline(face, letters) = &text.glyphs {
            let (_, extent) = face.horizontal_span(letters, scale);
            if extent <= pixels || face.em == 1 {
                break;
            }
            let em = (u32::from(face.em) * pixels / extent).clamp(1, u32::from(face.em - 1));
            text = self
                .sized(face, em as u16)
                .text(&text.glyphs.value(), text.font);
        }
        text
    }

    pub(super) fn fit_wrapped(&mut self, mut text: Text, [w, h]: [u32; 2]) -> Text {
        while let Glyphs::Outline(face, _) = &text.glyphs {
            if text.height(w, true, 100) <= h {
                break;
            }
            if face.em == 1 {
                text.font.line_gap = 0;
                break;
            }
            text = self
                .sized(face, face.em - 1)
                .text(&text.glyphs.value(), text.font);
        }
        text
    }

    // Isolated headings can use their actual ink bounds. Reserving a full
    // ascender/descender line here unnecessarily shrinks short titles.
    pub(super) fn fit_heading(&mut self, mut text: Text, height: u32, scale: u32) -> (Text, i32) {
        while let Glyphs::Outline(face, letters) = &text.glyphs {
            let (top, bottom) = face.vertical_span(letters, scale);
            let extra = height as i32 - (bottom - top);
            if extra >= 0 || face.em == 1 {
                return (text, extra / 2 - top);
            }
            text = self
                .sized(face, face.em - 1)
                .text(&text.glyphs.value(), text.font);
        }
        (text, 0)
    }

    pub fn diagnostic(&self) -> serde_json::Value {
        serde_json::json!({"preset": self.preset, "outlines": self.faces.iter().map(|(role, f)|
            (role, serde_json::json!({"file":f.path,"size":f.em,"weight":f.weight}))).collect::<BTreeMap<_,_>>()})
    }
}

fn bundled_font(path: &str) -> Result<&'static [u8], String> {
    Ok(match path {
        "fonts/imfellenglish.ttf" => {
            include_bytes!("../../../ui/classic/fonts/imfellenglish.ttf")
        }
        "fonts/librebaskerville.ttf" => {
            include_bytes!("../../../ui/classic/fonts/librebaskerville.ttf")
        }
        "fonts/ebgaramond.ttf" => include_bytes!("../../../ui/classic/fonts/ebgaramond.ttf"),
        "fonts/pinyonscript.ttf" => include_bytes!("../../../ui/classic/fonts/pinyonscript.ttf"),
        _ => return Err("missing bundled font".into()),
    })
}

fn file_bytes(path: &Path) -> Result<Vec<u8>, String> {
    use std::io::Read;
    const LIMIT: u64 = 32 * 1024 * 1024;
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > LIMIT {
        return Err("outline font exceeds 32 MiB".into());
    }
    Ok(bytes)
}

fn load_font(path: &Path, weight: Weight) -> Result<(FontArc, u16), String> {
    let bytes = match path.to_str().and_then(|s| s.strip_prefix("bundled:")) {
        Some(name) => bundled_font(name)?.to_vec(),
        None => file_bytes(path)?,
    };
    let mut font = FontVec::try_from_vec(bytes).map_err(|e| e.to_string())?;
    let raw = rustybuzz::Face::from_slice(font.font_data(), 0).ok_or("invalid OpenType face")?;
    let mut coordinate = raw.weight().to_number();
    if let Some(axis) = font.variations().iter().find(|a| a.tag == *b"wght") {
        let requested = f32::from(weight.coordinate()).clamp(axis.min_value, axis.max_value);
        font.set_variation(b"wght", requested);
        coordinate = requested.round() as u16;
    }
    if !font.units_per_em().is_some_and(|em| {
        font.height_unscaled() > 0.
            && font.height_unscaled() <= 4. * em
            && font.line_gap_unscaled() <= 4. * em
    }) {
        return Err("invalid font metrics".into());
    }
    Ok((font.into(), coordinate))
}

#[derive(Clone, Default)]
pub(super) struct Letter {
    pub ch: char,
    glyphs: Vec<Positioned>,
    advance: f32,
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}

#[derive(Clone)]
struct Positioned {
    id: GlyphId,
    x: f32,
    y: f32,
}

struct Mask {
    left: i32,
    top: i32,
    width: usize,
    coverage: Vec<u8>,
    border: Vec<u8>,
}

#[derive(Default)]
struct Cache {
    scale: u32,
    masks: BTreeMap<u16, Mask>,
}

pub(in crate::viewer) struct Face {
    font: FontArc,
    pub(super) em: u16,
    path: PathBuf,
    weight: u16,
    stroke: Option<Stroke>,
    height: f32,
    pub baseline: u32,
    pub pitch: u32,
    cache: Mutex<Cache>,
}

impl Face {
    fn new(font: FontArc, em: u16, path: PathBuf, weight: u16, stroke: Option<Stroke>) -> Self {
        let height = f32::from(em) * font.height_unscaled() / font.units_per_em().unwrap();
        let scaled = font.as_scaled(height);
        let radius = u32::from(stroke.map_or(0, |s| s.width));
        let baseline = scaled.ascent().ceil() as u32 + radius;
        let pitch =
            (baseline + (-scaled.descent() + scaled.line_gap().max(0.0)).ceil() as u32 + radius)
                .max(1);
        Self {
            font,
            em,
            path,
            weight,
            stroke,
            height,
            baseline,
            pitch,
            cache: Default::default(),
        }
    }

    pub(super) fn has_stroke_style(&self) -> bool {
        self.stroke.is_some()
    }

    pub(super) fn text(self: &Arc<Self>, value: &str, mut style: Font) -> Text {
        let scaled = self.font.as_scaled(self.height);
        let mut letters: Vec<_> = value
            .chars()
            .filter(|ch| *ch != '\r')
            .map(|ch| Letter {
                ch,
                advance: if ch == '\t' {
                    4.0 * scaled.h_advance(self.font.glyph_id(' '))
                } else {
                    0.0
                },
                ..Default::default()
            })
            .collect();
        let mut face = rustybuzz::Face::from_slice(self.font.font_data(), 0).unwrap();
        face.set_variations(&[rustybuzz::Variation {
            tag: rustybuzz::ttf_parser::Tag::from_bytes(b"wght"),
            value: self.weight.into(),
        }]);
        let units = f32::from(self.em) / face.units_per_em() as f32;
        // Keep source character indices across substitutions such as "ffi".
        // A tab or hard break terminates its shaping run.
        for run in letters
            .split_mut(|l| matches!(l.ch, '\n' | '\t'))
            .filter(|r| !r.is_empty())
        {
            let mut input = rustybuzz::UnicodeBuffer::new();
            for (i, l) in run.iter().enumerate() {
                let ch = if self.font.glyph_id(l.ch).0 != 0 {
                    l.ch
                } else if self.font.glyph_id('\u{fffd}').0 != 0 {
                    '\u{fffd}'
                } else {
                    '?'
                };
                input.add(ch, i as u32);
            }
            input.set_direction(rustybuzz::Direction::LeftToRight);
            input.guess_segment_properties();
            let output = rustybuzz::shape(&face, &[], input);
            for (g, pos) in output.glyph_infos().iter().zip(output.glyph_positions()) {
                let letter = &mut run[g.cluster as usize];
                let id = GlyphId(g.glyph_id as u16);
                let x = letter.advance + pos.x_offset as f32 * units;
                let y = -(pos.y_offset as f32) * units;
                if let Some(b) = face.glyph_bounding_box(rustybuzz::ttf_parser::GlyphId(id.0)) {
                    let r = f32::from(self.stroke.map_or(0, |s| s.width));
                    letter.left = letter.left.min(x + f32::from(b.x_min) * units - r);
                    letter.right = letter.right.max(x + f32::from(b.x_max) * units + r);
                    letter.top = letter.top.min(y - f32::from(b.y_max) * units - r);
                    letter.bottom = letter.bottom.max(y - f32::from(b.y_min) * units + r);
                }
                letter.glyphs.push(Positioned { id, x, y });
                letter.advance += pos.x_advance as f32 * units;
            }
        }
        style.size = 0;
        style.blend = FontBlend::SourceAlpha;
        Text {
            glyphs: Glyphs::Outline(self.clone(), letters),
            font: style,
            native_height: self.pitch,
        }
    }

    // Reserve any ink beyond normal font metrics before paginating. A tall
    // accent or descending flourish on one line need not grow every line.
    pub(super) fn row_metrics(&self, letters: &[Letter]) -> (u32, u32) {
        let (top, bottom) = letters.iter().fold((0.0_f32, 0.0_f32), |(top, bottom), l| {
            (top.min(l.top), bottom.max(l.bottom))
        });
        let above = ((-top).ceil() as u32).saturating_sub(self.baseline);
        (
            above,
            above + self.pitch.max(self.baseline + bottom.ceil() as u32),
        )
    }

    pub(super) fn line(
        &self,
        letters: &[Letter],
        start: &mut usize,
        width: u32,
        wrap: bool,
        scale: u32,
        top: u32,
    ) -> Option<TextLine> {
        if letters.is_empty() || *start > letters.len() {
            return None;
        }
        let begin = *start;
        let mut end = begin;
        let (mut advance, mut ink, mut left) = (0.0_f32, 0.0_f32, 0.0_f32);
        let mut last_break = None;
        let px = |n: f32| (n * scale as f32 / 100.0).ceil() as u32;
        while let Some(letter) = letters.get(end) {
            if letter.ch == '\n' {
                break;
            }
            if letter.ch == ' ' && end > begin {
                last_break = Some((end, advance, ink, left));
            }
            let pen = advance;
            let right = ink.max(pen + letter.right);
            let min = left.min(pen + letter.left);
            let next = pen + letter.advance;
            if wrap
                && end > begin
                && (!letter.glyphs.is_empty() || letter.ch == '\t')
                && px(next.max(right)) + px(-min) > width
            {
                if let Some(split) = last_break {
                    (end, advance, ink, left) = split;
                }
                break;
            }
            advance = next;
            ink = right;
            left = min;
            end += 1;
            if letter.ch == '-' {
                last_break = Some((end, advance, ink, left));
            }
        }
        *start = if letters.get(end).is_none_or(|g| matches!(g.ch, ' ' | '\n')) {
            end + 1
        } else {
            end
        };
        Some(TextLine {
            inset: px(-left),
            glyphs: begin..end,
            width: px(advance.max(ink)) + px(-left),
            advance: px(advance),
            ink_width: px(ink) + px(-left),
            top: ui_pixels(top, scale),
            height: ui_pixels(top + self.pitch, scale) - ui_pixels(top, scale),
        })
    }

    fn mask(&self, id: GlyphId, scale: u32) -> Mask {
        let height = self.height * scale as f32 / 100.0;
        let mut mask = Mask {
            left: 0,
            top: 0,
            width: 0,
            coverage: Vec::new(),
            border: Vec::new(),
        };
        if let Some(outline) = self.font.outline_glyph(id.with_scale(height)) {
            let bounds = outline.px_bounds();
            let (w, h) = (bounds.width() as usize, bounds.height() as usize);
            // Corrupt/custom outlines must not cause unbounded allocations.
            if w > 0 && h > 0 && w <= 1024 && h <= 1024 {
                let r = ui_pixels(u32::from(self.stroke.map_or(0, |s| s.width)), scale) as usize;
                let width = w + 2 * r;
                let len = width * (h + 2 * r);
                mask = Mask {
                    left: bounds.min.x as i32 - r as i32,
                    top: bounds.min.y as i32 - r as i32,
                    width,
                    coverage: vec![0; len],
                    border: if r > 0 { vec![0; len] } else { Vec::new() },
                };
                outline.draw(|x, y, a| {
                    let alpha = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
                    let base = y as usize * width + x as usize;
                    mask.coverage[base + r * width + r] = alpha;
                    if r != 0 && alpha != 0 {
                        // Dilate coverage once per cached glyph using a circular brush.
                        for dy in 0..=2 * r {
                            let span = (r * r - dy.abs_diff(r).pow(2)).isqrt();
                            let center = base + dy * width + r;
                            for pixel in &mut mask.border[center - span..=center + span] {
                                *pixel = (*pixel).max(alpha);
                            }
                        }
                    }
                });
            }
        }
        mask
    }

    fn masks(&self, scale: u32) -> std::sync::MutexGuard<'_, Cache> {
        let mut cache = self.cache.lock().unwrap();
        if cache.scale != scale {
            cache.scale = scale;
            cache.masks.clear();
        }
        cache
    }

    // The pen and the outline bitmap round independently at fractional HUD scales.
    // Measure the same cached masks and integer origins that draw_line uses.
    pub(super) fn horizontal_span(&self, letters: &[Letter], scale: u32) -> (u32, u32) {
        let mut cache = self.masks(scale);
        let (mut left, mut right, mut pen) = (0, 0, 0.);
        for letter in letters {
            for glyph in &letter.glyphs {
                let mask = cache
                    .masks
                    .entry(glyph.id.0)
                    .or_insert_with(|| self.mask(glyph.id, scale));
                if mask.width != 0 {
                    let x = ((pen + glyph.x) * scale as f32 / 100.).round() as i32 + mask.left;
                    left = left.min(x);
                    right = right.max(x + mask.width as i32);
                }
            }
            pen += letter.advance;
        }
        right = right.max((pen * scale as f32 / 100.).ceil() as i32);
        ((-left) as u32, (right - left) as u32)
    }

    pub(super) fn vertical_span(&self, letters: &[Letter], scale: u32) -> (i32, i32) {
        let mut cache = self.masks(scale);
        let mut bounds: Option<(i32, i32)> = None;
        for glyph in letters.iter().flat_map(|letter| &letter.glyphs) {
            let mask = cache
                .masks
                .entry(glyph.id.0)
                .or_insert_with(|| self.mask(glyph.id, scale));
            if let Some(height) = mask.coverage.len().checked_div(mask.width) {
                let top = ((self.baseline as f32 + glyph.y) * scale as f32 / 100.).round() as i32
                    + mask.top;
                let bottom = top + height as i32;
                bounds = Some(bounds.map_or((top, bottom), |(a, b)| (a.min(top), b.max(bottom))));
            }
        }
        bounds.unwrap_or_default()
    }

    pub(super) fn draw_line(
        &self,
        frame: &mut SpriteFrame,
        letters: &[Letter],
        origin: [i32; 2],
        scale: u32,
        color: Color,
    ) {
        let mut cache = self.masks(scale);
        let stroke = self.stroke.filter(|s| s.width != 0).map(|s| s.color);
        for (color, border) in stroke
            .into_iter()
            .map(|c| (c, true))
            .chain([(color, false)])
        {
            let mut pen = 0.0;
            for g in letters {
                for glyph in &g.glyphs {
                    let mask = cache
                        .masks
                        .entry(glyph.id.0)
                        .or_insert_with(|| self.mask(glyph.id, scale));
                    let left = origin[0]
                        + ((pen + glyph.x) * scale as f32 / 100.0).round() as i32
                        + mask.left;
                    let top = origin[1]
                        + ((self.baseline as f32 + glyph.y) * scale as f32 / 100.0).round() as i32
                        + mask.top;
                    let coverage = if border { &mask.border } else { &mask.coverage };
                    for (y, row) in coverage.chunks(mask.width.max(1)).enumerate() {
                        let y = top + y as i32;
                        if !(0..frame.height as i32).contains(&y) {
                            continue;
                        }
                        for (x, &alpha) in row.iter().enumerate() {
                            let x = left + x as i32;
                            if (0..frame.width as i32).contains(&x) && alpha != 0 {
                                blend_glyph(
                                    &mut frame.pixels
                                        [y as usize * frame.width as usize + x as usize],
                                    color,
                                    alpha,
                                );
                            }
                        }
                    }
                }
                pen += g.advance;
            }
        }
    }
}

pub(super) fn ui_pixels(n: u32, scale: u32) -> u32 {
    (n * scale + 50) / 100
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinyon_shapes_clusters_and_replaces_masks_at_display_scale() {
        let path = PathBuf::from("bundled:fonts/pinyonscript.ttf");
        let (font, weight) = load_font(&path, Weight::Regular).unwrap();
        let face = Arc::new(Face::new(font, 18, path, weight, None));
        let style = parse(include_str!("../../../ui/field-notes/theme.toml"))
            .unwrap()
            .fonts
            .remove("controls")
            .unwrap();
        let value = "J office Ǻ gy";
        let advance = |value| {
            let text = face.text(value, style.clone());
            text.lines(200, false, 100).next().unwrap().advance
        };
        assert!(advance("AV") > advance("A") + advance("V")); // positive pair kerning
        let text = face.text(value, style);
        let Glyphs::Outline(_, letters) = &text.glyphs else {
            unreachable!()
        };
        assert_eq!(text.glyphs.value(), value);
        // Pinyon's default OpenType features substitute the ff cluster.
        assert!(letters.iter().map(|l| l.glyphs.len()).sum::<usize>() < value.chars().count());
        assert!(
            face.row_metrics(letters).0 > 0,
            "ring and acute exceed the normal ascender"
        );
        let measure = |scale| {
            let (left, width) = face.horizontal_span(letters, scale);
            assert!(left > 0, "J extends left of the pen");
            let cache = face.cache.lock().unwrap();
            assert_eq!(cache.scale, scale);
            (
                width,
                cache.masks[&letters[0].glyphs[0].id.0].coverage.clone(),
            )
        };
        let logical = measure(100);
        let scaled = measure(175);
        assert!(scaled.0 > logical.0 && scaled.1.len() > logical.1.len());
        assert_eq!(measure(100), logical);
    }
}
