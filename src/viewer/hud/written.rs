use super::*;
use arcanum_rs::content::{
    world::InventoryReader,
    written::{Document, Kind, Paragraph, Request},
};

type Area = [u32; 4];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Style {
    role: Option<String>,
    title_role: Option<String>,
    #[serde(default)]
    font_roles: Vec<(i32, String)>,
    #[serde(default)]
    entry_roles: BTreeMap<String, Vec<i32>>,
    #[serde(default)]
    illustration_fonts: Vec<i32>,
    background: Option<i32>,
    font: Option<i32>,
    color: Color,
    #[serde(default)]
    areas: Vec<Area>,
    // Zero width denotes an unwrapped element anchored at x according to alignment.
    #[serde(default)]
    labels: Vec<(i32, i32, Area, Align)>,
}

struct Row {
    at: [u32; 2],
    width: u32,
    height: u32,
    above: u32,
    text: Text,
}

pub(super) struct Panel {
    document: Arc<Document>,
    spreads: Vec<Vec<Row>>,
    spread: usize,
    paper: Arc<LoadedFrame>,
    scalable: bool,
}

impl Panel {
    pub(super) fn diagnostic(&self) -> serde_json::Value {
        serde_json::json!({"document": self.document.request, "path": self.document.source.virtual_path,
            "source":self.document.source.to_string(), "paper":self.paper.source.virtual_path,
            "spread":self.spread, "spreads":self.spreads.len(),
            "lines":self.spreads[self.spread].iter().map(|r| r.text.glyphs.value()).collect::<Vec<_>>()})
    }

    fn ink(&self, size: [u32; 2], scale: u32, typography: &mut Typography) -> Arc<LoadedFrame> {
        let scale = if self.scalable { scale.max(1) } else { 100 };
        let mut canvas = sprite(size.map(|n| (n * scale / 100).max(1)), [0; 4]);
        for row in &self.spreads[self.spread] {
            let [x, y] = row.at.map(|n| ui_pixels(n, scale));
            let w =
                (ui_pixels(row.at[0] + row.width, scale) - x).min(canvas.width.saturating_sub(x));
            let h =
                (ui_pixels(row.at[1] + row.height, scale) - y).min(canvas.height.saturating_sub(y));
            if w == 0 || h == 0 {
                continue;
            }
            let mut strip = sprite([w, h], [0; 4]);
            let rect = Rect { x: 0, y: 0, w, h };
            if row.text.scalable() {
                row.draw_outline(&mut strip, scale, typography);
            } else {
                draw_text_colored(
                    &mut strip,
                    &row.text,
                    (Align::Left, false),
                    rect,
                    rect,
                    scale,
                    (row.text.font.color, 0),
                );
            }
            for (dy, pixels) in strip.pixels.chunks_exact(w as usize).enumerate() {
                let offset = (y as usize + dy) * canvas.width as usize + x as usize;
                for (dest, &ink) in canvas.pixels[offset..offset + pixels.len()]
                    .iter_mut()
                    .zip(pixels)
                {
                    blend_glyph(dest, ink, 255);
                }
            }
        }
        generated_frame("written-text", canvas)
    }
}

impl Row {
    fn draw_outline(&self, strip: &mut SpriteFrame, scale: u32, typography: &mut Typography) {
        let mut fitted;
        let mut text = &self.text;
        while let Glyphs::Outline(face, run) = &text.glyphs {
            let (inset, width) = face.horizontal_span(run, scale);
            let (top, bottom) = face.vertical_span(run, scale);
            let spare = strip.height as i32 - bottom;
            if width <= strip.width && spare >= -top {
                let dy = ui_pixels(self.at[1] + self.above, scale) - ui_pixels(self.at[1], scale);
                face.draw_line(
                    strip,
                    run,
                    [inset as i32, (dy as i32).clamp(-top, spare)],
                    scale,
                    text.font.color,
                );
                break;
            }
            // Independent rounding of mask bounds and pen positions can cost
            // a pixel at fractional scale. Fit the whole line in its final box.
            if face.em == 1 {
                eprintln!(
                    "Written line cannot fit {}×{} display pixels at {scale}% HUD scale",
                    strip.width, strip.height
                );
                face.draw_line(strip, run, [inset as i32, -top], scale, text.font.color);
                break;
            }
            fitted = typography
                .sized(face, face.em - 1)
                .text(&self.text.glyphs.value(), self.text.font.clone());
            text = &fitted;
        }
    }
}

struct Fonts<'a> {
    reader: &'a mut InventoryReader,
    interface: &'a BTreeMap<i32, String>,
    glyphs: BTreeMap<(i32, char), Arc<SpriteFrame>>,
}

impl Fonts<'_> {
    fn glyph(&mut self, font: i32, ch: char) -> Result<Arc<SpriteFrame>, String> {
        let entry = self.glyphs.entry((font, ch));
        if let std::collections::btree_map::Entry::Occupied(glyph) = entry {
            return Ok(Arc::clone(glyph.get()));
        }
        let path = self
            .interface
            .get(&font)
            .ok_or_else(|| format!("Missing interface font {font}"))?;
        let count = self.reader.sheet_art(path, 0)?.decoded.frame_count;
        let index = font_index(font_byte(ch).unwrap_or(b'?'), count).unwrap_or(0);
        let art = self.reader.sheet_art(path, index)?;
        let mut mask = checked_glyph(art.decoded.frame.clone())?;
        if ch == '\t' {
            mask.hotspot.0 += 20;
        }
        Ok(Arc::clone(entry.or_insert(Arc::new(mask))))
    }

    fn text(&mut self, value: &str, id: i32, color: Color) -> Result<Text, String> {
        let native_height = self.glyph(id, ' ')?.height;
        let glyphs = value
            .chars()
            .filter(|ch| *ch != '\r')
            .map(|ch| {
                if ch == '\n' {
                    Ok(None)
                } else {
                    self.glyph(id, ch).map(|g| Some((g, ch)))
                }
            })
            .collect::<Result<_, String>>()?;
        Ok(Text {
            glyphs: Glyphs::Bitmap(glyphs),
            native_height,
            font: Font {
                source: self.interface[&id].clone(),
                role: None,
                size: 0,
                color,
                bold: false,
                blend: FontBlend::SourceAlpha,
                line_gap: 0,
                fallback: None,
            },
        })
    }
}

struct Flow<'a> {
    areas: &'a [Area],
    repeat: bool,
    column: usize,
    used: u32,
}

impl<'a> Flow<'a> {
    fn new(areas: &'a [Area], repeat: bool) -> Self {
        Self {
            areas,
            repeat,
            column: 0,
            used: 0,
        }
    }

    fn paragraph(
        &mut self,
        spreads: &mut Vec<Vec<Row>>,
        text: Text,
        align: Align,
    ) -> Result<bool, String> {
        let mut offset = 0;
        while offset <= text.glyphs.len() && text.glyphs.len() != 0 {
            if !self.repeat && self.column >= self.areas.len() {
                return Ok(false);
            }
            let page = self.column / self.areas.len();
            let [x, y, w, h] = self.areas[self.column % self.areas.len()];
            let mut remaining = None;
            for line in text.lines_from(offset, w, true, 100) {
                let (above, height) = if let Glyphs::Outline(face, letters) = &text.glyphs {
                    if line.width > w {
                        if self.repeat {
                            return Err(format!(
                                "Written glyph requires {} px in a {w} px column",
                                line.width
                            ));
                        }
                        return Ok(false);
                    }
                    face.row_metrics(&letters[line.glyphs.clone()])
                } else {
                    (0, line.height)
                };
                if self.used + height > h {
                    if self.repeat && self.used == 0 && self.areas.iter().all(|a| a[3] < height) {
                        return Err("Written font is taller than the book page".into());
                    }
                    remaining = Some(line.glyphs.start);
                    break;
                }
                if spreads.len() <= page {
                    spreads.resize_with(page + 1, Vec::new);
                }
                let dx = match align {
                    Align::Left => 0,
                    Align::Center => {
                        w.saturating_sub(if text.scalable() {
                            line.width
                        } else {
                            line.advance
                        }) / 2
                    }
                    Align::Right => w.saturating_sub(line.width),
                };
                spreads[page].push(Row {
                    at: [x + dx, y + self.used],
                    width: if text.scalable() {
                        w - dx
                    } else {
                        line.ink_width.min(w - dx)
                    },
                    height,
                    above,
                    text: text.slice(line.glyphs),
                });
                self.used += height + text.font.line_gap;
            }
            let Some(index) = remaining else { break };
            offset = index;
            self.column += 1;
            self.used = 0;
        }
        Ok(true)
    }
}

impl Style {
    fn mapped_role(&self, start: i32, font: Option<i32>) -> Option<&str> {
        self.font_roles
            .iter()
            .find(|(id, _)| Some(*id) == font)
            .map(|(_, role)| role.as_str())
            .or_else(|| {
                self.entry_roles
                    .iter()
                    .find(|(_, starts)| starts.contains(&start))
                    .map(|(role, _)| role.as_str())
            })
    }

    fn paragraph_role<'a>(
        &'a self,
        start: i32,
        p: &Paragraph,
        default: Option<&'a str>,
    ) -> Option<&'a str> {
        self.mapped_role(start, p.font).or(default).filter(|_| {
            !p.font
                .or(self.font)
                .is_some_and(|id| self.illustration_fonts.contains(&id))
        })
    }

    fn layout(
        &self,
        doc: &Document,
        fonts: &mut Fonts<'_>,
        size: [u32; 2],
        typography: &mut Typography,
    ) -> Result<Vec<Vec<Row>>, String> {
        // The wire form and newspaper have one fixed surface. Use M111's
        // whole-em fitting policy on the main text; keep the original furniture.
        let mut ceiling = None;
        if matches!(doc.request.kind, Kind::Telegram | Kind::Newspaper) {
            ceiling = doc
                .body
                .iter()
                .filter_map(|p| self.paragraph_role(doc.request.start, p, self.role.as_deref()))
                .chain(self.title_role.as_deref())
                .filter_map(|role| typography.face(Some(role)))
                .map(|face| face.em)
                .max();
        }
        loop {
            if let Some(spreads) = self.layout_at(doc, fonts, size, typography, ceiling)? {
                return Ok(spreads);
            }
            match ceiling {
                Some(em) if em > 1 => ceiling = Some(em - 1),
                _ => {
                    return Err(format!(
                        "{} entry {} cannot fit the written surface; check font size, line_gap and column dimensions",
                        doc.source.virtual_path, doc.request.start
                    ));
                }
            }
        }
    }

    fn layout_at(
        &self,
        doc: &Document,
        fonts: &mut Fonts<'_>,
        size: [u32; 2],
        typography: &mut Typography,
        ceiling: Option<u16>,
    ) -> Result<Option<Vec<Vec<Row>>>, String> {
        let mut spreads = vec![vec![]];
        let check = |[x, y, w, h]: Area| {
            if w == 0 || h == 0 || x.saturating_add(w) > size[0] || y.saturating_add(h) > size[1] {
                Err("Written layout outside its text component".to_owned())
            } else {
                Ok(())
            }
        };
        for &area in &self.areas {
            check(area)?;
        }
        for &(id, font, [x, y, w, h], align) in &self.labels {
            let value = doc
                .furniture
                .get(&id)
                .ok_or_else(|| format!("{} lacks label {id}", doc.source.virtual_path))?;
            let text = fonts.text(value, font, self.color)?;
            let area = if w == 0 {
                let Some(line) = text.lines(size[0], false, 100).next() else {
                    continue;
                };
                let offset = match align {
                    Align::Left => 0,
                    Align::Center => line.width / 2,
                    Align::Right => line.width,
                };
                [x.saturating_sub(offset), y, line.width, line.height]
            } else {
                [x, y, w, h]
            };
            check(area)?;
            Flow::new(&[area], false).paragraph(&mut spreads, text, align)?;
        }
        if doc.body.is_empty() {
            return Ok(Some(spreads));
        }
        let areas = &self.areas;
        if areas.is_empty() {
            return Err("Written theme has no text area".into());
        }
        let body_role = self
            .mapped_role(doc.request.start, None)
            .or(self.role.as_deref());
        let has_face = |role| typography.face(role).is_some();
        let book_titles = has_face(self.title_role.as_deref()) || has_face(body_role);
        let repeat =
            doc.request.kind == Kind::Book || doc.request.kind == Kind::Note && has_face(body_role);
        let mut prepare = |p: &Paragraph,
                           value: &str,
                           role: Option<&str>,
                           fonts: &mut Fonts<'_>,
                           headline_box: Option<Area>|
         -> Result<_, String> {
            let id = p.font.or(self.font).ok_or("Missing document font")?;
            let role = self.paragraph_role(doc.request.start, p, role);
            let text = if let Some(mut face) = typography.face(role).cloned() {
                if let Some(limit) =
                    ceiling.filter(|limit| headline_box.is_none() && face.em > *limit)
                {
                    face = typography.sized(&face, limit);
                }
                let text = face.text(
                    value,
                    typography.style(
                        role,
                        Font {
                            source: String::new(),
                            role: role.map(str::to_owned),
                            color: self.color,
                            size: 0,
                            bold: false,
                            blend: FontBlend::SourceAlpha,
                            line_gap: 0,
                            fallback: None,
                        },
                    ),
                );
                if let Some([_, _, w, h]) = headline_box {
                    // This box is physically separate from the article columns.
                    typography.fit_wrapped(text, [w, h])
                } else {
                    text
                }
            } else {
                fonts.text(value, id, self.color)?
            };
            Ok((
                text,
                if p.centered {
                    Align::Center
                } else {
                    Align::Left
                },
            ))
        };
        let mut body = doc.body.iter();
        let mut areas = areas.as_slice();
        if doc.request.kind == Kind::Newspaper {
            let (headline, columns) = areas.split_at(1);
            if columns.is_empty() {
                return Err("Written newspaper layout needs at least one article column".into());
            }
            let p = body.next().unwrap();
            let (text, align) = prepare(p, &p.text, body_role, fonts, Some(headline[0]))?;
            let outline = text.scalable();
            if !Flow::new(headline, false).paragraph(&mut spreads, text, align)? && outline {
                return Err(format!(
                    "{} entry {} headline exceeds its {}×{} px box; check font size and line_gap",
                    doc.source.virtual_path, doc.request.start, headline[0][2], headline[0][3]
                ));
            }
            areas = columns;
        }
        let mut flow = Flow::new(areas, repeat);
        for p in body {
            if p.centered
                && self.mapped_role(doc.request.start, p.font).is_none()
                && self.title_role.is_some()
                && book_titles
                && !p
                    .font
                    .is_some_and(|id| self.illustration_fonts.contains(&id))
            {
                // MES encodes hard breaks and alignment, without a heading tag.
                // Treat the opening line, standalone captions and uppercase
                // section headings as titles. Keep verse and bylines in body type.
                let standalone = p
                    .text
                    .lines()
                    .filter(|s| !s.trim().is_empty())
                    .take(2)
                    .count()
                    == 1;
                let opening = std::ptr::eq(p, &doc.body[0]);
                let mut seen = false;
                for line in p.text.split('\n') {
                    let blank = line.trim().is_empty();
                    let caps = line.chars().any(char::is_uppercase)
                        && !line.chars().any(char::is_lowercase);
                    let byline = line
                        .split_whitespace()
                        .next()
                        .is_some_and(|word| word.eq_ignore_ascii_case("by"));
                    let title = !blank && !byline && ((!seen && (opening || standalone)) || caps);
                    seen |= !blank;
                    let role = if title {
                        self.title_role.as_deref()
                    } else {
                        body_role
                    };
                    let (text, align) = prepare(
                        p,
                        if line.is_empty() { " " } else { line },
                        role,
                        fonts,
                        None,
                    )?;
                    if !flow.paragraph(&mut spreads, text, align)? {
                        return Ok(ceiling.is_none().then_some(spreads));
                    }
                }
                continue;
            }
            let (text, align) = prepare(p, &p.text, body_role, fonts, None)?;
            if !flow.paragraph(&mut spreads, text, align)? {
                return Ok(ceiling.is_none().then_some(spreads));
            }
        }
        // CE cycles filler stories in a stable order until the last column fills.
        for p in doc.filler.iter().cycle() {
            let (text, align) = prepare(p, &p.text, body_role, fonts, None)?;
            let pos = (flow.column, flow.used);
            if !flow.paragraph(&mut spreads, text, align)? || pos == (flow.column, flow.used) {
                break;
            }
        }
        // The note reader appends a newline after every MES entry, including
        // its last. Keep authored spacing, but don't offer a page turn just
        // for the empty row after a signature at the bottom of the sheet.
        if doc.request.kind == Kind::Note && repeat {
            while spreads.len() > 1
                && spreads
                    .last()
                    .unwrap()
                    .iter()
                    .all(|r| r.text.glyphs.value().trim().is_empty())
            {
                spreads.pop();
            }
        }
        Ok(Some(spreads))
    }
}

impl Hud {
    pub(in crate::viewer) fn written_open(&self) -> bool {
        self.written.is_some()
    }
    pub(in crate::viewer) fn close_written(&mut self) -> Option<UiSound> {
        if self.written.take().is_some() {
            self.cancel_press();
            self.focus = None;
            self.clear_layout();
            return Some(UiSound::BookClose);
        }
        None
    }
    pub(in crate::viewer) fn written_action_visible(&self, action: Option<Action>) -> bool {
        match action {
            Some(Action::WrittenPrevious) => self.written.as_ref().is_some_and(|p| p.spread > 0),
            Some(Action::WrittenNext) => self
                .written
                .as_ref()
                .is_some_and(|p| p.spread + 1 < p.spreads.len()),
            _ => true,
        }
    }
    pub(in crate::viewer) fn turn_written(&mut self, action: Action) -> Option<UiSound> {
        if !self.written_action_visible(Some(action)) {
            return None;
        }
        if let Some(index) = self.bound(Binding::WrittenText)
            && let Some(panel) = &mut self.written
        {
            if action == Action::WrittenPrevious {
                panel.spread -= 1;
            } else {
                panel.spread += 1;
            }
            self.components[index].art = panel.ink(
                self.components[index].config.size,
                self.effective_scale,
                &mut self.typography,
            );
            self.clear_layout();
            return Some(UiSound::PageTurn);
        }
        None
    }
    pub(in crate::viewer) fn open_written(
        &mut self,
        reader: &mut InventoryReader,
        interface: &BTreeMap<i32, String>,
        request: Request,
    ) -> Result<Option<UiSound>, String> {
        if self
            .written
            .as_ref()
            .is_some_and(|p| p.document.request == request)
        {
            return Ok(None);
        }
        let doc = reader.written_document(request)?;
        let key = match request.kind {
            Kind::Book => "book",
            Kind::Note => "note",
            Kind::Telegram => "telegram",
            Kind::Newspaper if request.vendigroth => "vendigroth",
            Kind::Newspaper => "newspaper",
            Kind::Image => "image",
            Kind::Plaque => "plaque",
        };
        let style = self
            .written_styles
            .get(key)
            .ok_or_else(|| format!("UI package has no {key} reading layout"))?;
        let paper_index = self
            .bound(Binding::WrittenPaper)
            .ok_or("Missing written-paper binding")?;
        let ink = self
            .bound(Binding::WrittenText)
            .ok_or("Missing written-text binding")?;
        let path = if request.kind == Kind::Image {
            &doc.source.virtual_path
        } else {
            interface
                .get(&style.background.ok_or("Missing written background")?)
                .ok_or("Missing written background ART reference")?
        };
        let paper = reader.sheet_art(path, 0)?;
        let size = self.components[ink].config.size;
        let spreads = style.layout(
            &doc,
            &mut Fonts {
                reader,
                interface,
                glyphs: BTreeMap::new(),
            },
            size,
            &mut self.typography,
        )?;
        let scalable = spreads.iter().flatten().any(|row| row.text.scalable());
        let panel = Panel {
            document: doc,
            spread: 0,
            spreads,
            paper,
            scalable,
        };
        self.components[paper_index].art = Arc::clone(&panel.paper);
        self.components[ink].art =
            panel.ink(size, self.effective_scale.max(1), &mut self.typography);
        self.close_journal();
        self.close_sheet();
        self.close_inventory();
        self.close_spells();
        self.show_rest(None);
        self.cancel_press();
        self.focus = None;
        self.written = Some(panel);
        self.clear_layout();
        Ok(Some(UiSound::BookOpen))
    }

    pub(super) fn rescale_written(&mut self, scale: u32) {
        if let Some(panel) = &self.written
            && panel.scalable
            && let Some(index) = self.bound(Binding::WrittenText)
        {
            self.components[index].art = panel.ink(
                self.components[index].config.size,
                scale,
                &mut self.typography,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classic(scale: u16) -> (Hud, InventoryReader, BTreeMap<i32, String>) {
        let mut game =
            Vfs::from_game(std::env::var_os("ARCANUM_GAME_DIR").unwrap(), Policy::Ce).unwrap();
        let hud = Hud::load(&ThemeSource::hud(), &mut game, Some(scale)).unwrap();
        let table =
            arcanum_rs::content::load_mes(&mut game, "art/interface/interface.mes").unwrap();
        let interface = table
            .mes
            .entries()
            .map(|(id, name)| (id, format!("art/interface/{}", name.trim())))
            .collect();
        (hud, InventoryReader::new(game), interface)
    }

    fn click(hud: &mut Hud, action: Action) {
        let index = hud
            .components
            .iter()
            .position(|c| c.config.action == Some(action))
            .unwrap();
        let rect = hud.placed[index].as_ref().unwrap().rect;
        let point = (rect.x as u32 + rect.w / 2, rect.y as u32 + rect.h / 2);
        assert_eq!(hud.hit(point), Hit::Button(action));
        assert!(hud.press(point));
        assert_eq!(hud.release(point), Some(action));
    }

    #[test]
    fn document_roles_use_scoped_entries_and_authored_fonts() {
        let package = parse(include_str!("../../../ui/classic/theme.toml")).unwrap();
        let styles = package.written;
        for (layout, start, font, expected) in [
            ("note", 1080, None, "handwritten"),
            ("note", 1180, None, "handwritten"),
            ("note", 1170, None, "book.body"),
            ("note", 9999, None, "book.body"),
            ("book", 1010, Some(497), "handwritten"),
            ("book", 1010, Some(37), "book.body"),
            ("newspaper", 1080, Some(483), "newspaper"),
            ("vendigroth", 1300, Some(483), "newspaper"),
            ("telegram", 1030, None, "telegram"),
        ] {
            let style = &styles[layout];
            assert_eq!(
                style.mapped_role(start, font).or(style.role.as_deref()),
                Some(expected)
            );
        }
    }

    #[test]
    #[ignore = "requires installed note, manuscript, telegram and newspaper resources"]
    fn installed_written_roles_fit_complete_messages_and_preserve_illustrations() {
        let (_, mut reader, interface) = classic(125);
        let mut hud = super::super::tests::readable_hud(reader.resources());
        for (kind, start, role) in [
            (Kind::Note, 1080, "handwritten"),
            (Kind::Note, 1160, "handwritten"),
            (Kind::Note, 1180, "handwritten"),
            (Kind::Note, 1170, "book.body"),
            (Kind::Book, 1010, "handwritten"),
            (Kind::Telegram, 1020, "telegram"),
            (Kind::Telegram, 1030, "telegram"),
            (Kind::Telegram, 1040, "telegram"),
            (Kind::Telegram, 1050, "telegram"),
            (Kind::Newspaper, 1030, "newspaper"),
            (Kind::Newspaper, 5150, "newspaper"),
            (Kind::Newspaper, 1300, "newspaper"),
        ] {
            let request = Request {
                kind,
                start,
                vendigroth: kind == Kind::Newspaper && start == 1300,
            };
            hud.open_written(&mut reader, &interface, request).unwrap();
            hud.layout((1280, 720));
            let panel = hud.written.as_ref().unwrap();
            let rows: Vec<_> = panel.spreads.iter().flatten().collect();
            assert!(
                rows.iter()
                    .any(|r| r.text.font.role.as_deref() == Some(role)),
                "{request:?}"
            );
            let source: String = panel
                .document
                .body
                .iter()
                .flat_map(|p| p.text.split_whitespace())
                .collect();
            let actual: String = rows
                .iter()
                .map(|r| r.text.glyphs.value().split_whitespace().collect::<String>())
                .collect();
            assert!(
                actual.contains(&source),
                "Incomplete authored content in {request:?}"
            );
            if kind == Kind::Note && start == 1180 {
                assert!(rows.last().unwrap().text.glyphs.value().contains("Gorad"));
                assert!(!hud.written_action_visible(Some(Action::WrittenNext)));
            }
            if matches!(kind, Kind::Newspaper | Kind::Telegram) {
                assert_eq!(panel.spreads.len(), 1);
                assert!(!rows[0].text.scalable(), "printed furniture");
            }
            if kind == Kind::Newspaper && start == 1030 {
                assert!(
                    rows.iter()
                        .any(|r| !r.text.scalable() && r.text.glyphs.value() == "6")
                );
            }
            if kind == Kind::Newspaper && start == 5150 {
                let header = rows.iter().find(|r| r.text.scalable()).unwrap();
                let Glyphs::Outline(face, _) = &header.text.glyphs else {
                    unreachable!()
                };
                assert_eq!(
                    face.em, 15,
                    "article overflow must not shrink a fitting headline"
                );
            }
            if kind == Kind::Book || kind == Kind::Note && start == 1080 {
                assert!(panel.spreads.len() > 1);
                let first = panel.diagnostic();
                click(&mut hud, Action::WrittenNext);
                hud.turn_written(Action::WrittenNext);
                hud.layout((1280, 720));
                assert_eq!(hud.written.as_ref().unwrap().spread, 1);
                click(&mut hud, Action::WrittenPrevious);
                hud.turn_written(Action::WrittenPrevious);
                assert_eq!(hud.written.as_ref().unwrap().diagnostic(), first);
            }
        }
    }

    #[test]
    #[ignore = "requires installed telegram form and message"]
    fn installed_written_telegram_fits_personal_script_and_fractional_ink_bounds() {
        let (_, mut reader, interface) = classic(125);
        let mut hud = super::super::tests::readable_hud_with(
            reader.resources(),
            "[roles.telegram]\nfile='bundled:fonts/pinyonscript.ttf'\nsize=48\nline_gap=1\ncolor=[60,28,8,255]",
        );
        hud.open_written(
            &mut reader,
            &interface,
            Request {
                kind: Kind::Telegram,
                start: 1030,
                vendigroth: false,
            },
        )
        .unwrap();
        let panel = hud.written.as_ref().unwrap();
        let message = panel.document.body[0]
            .text
            .split_whitespace()
            .collect::<String>();
        let rows: Vec<_> = panel.spreads[0]
            .iter()
            .filter(|r| r.text.scalable())
            .collect();
        assert_eq!(
            rows.iter()
                .map(|r| r.text.glyphs.value().split_whitespace().collect::<String>())
                .collect::<String>(),
            message
        );
        assert!(rows.len() > 2);
        for row in rows {
            let Glyphs::Outline(face, run) = &row.text.glyphs else {
                unreachable!()
            };
            assert!(face.em < 48);
            assert_eq!(row.text.font.color, [60, 28, 8, 255]);
            assert_eq!(row.text.font.line_gap, 1);
            for scale in [100, 125, 175] {
                let width = ui_pixels(row.at[0] + row.width, scale) - ui_pixels(row.at[0], scale);
                let height = ui_pixels(row.at[1] + row.height, scale) - ui_pixels(row.at[1], scale);
                let mut strip = sprite([width, height], [0; 4]);
                row.draw_outline(&mut strip, scale, &mut hud.typography);
                let (inset, extent) = face.horizontal_span(run, scale);
                let (top, bottom) = face.vertical_span(run, scale);
                // Where the nominal face fits, compare every ink pixel with
                // a freely positioned raster on an oversized surface.
                if extent <= width && bottom - top <= height as i32 {
                    let mut padded = sprite([width + 16, height + 16], [0; 4]);
                    face.draw_line(
                        &mut padded,
                        run,
                        [8 + inset as i32, 8 - top],
                        scale,
                        row.text.font.color,
                    );
                    let alpha =
                        |s: &SpriteFrame| s.pixels.iter().map(|p| u64::from(p[3])).sum::<u64>();
                    assert_eq!(alpha(&strip), alpha(&padded), "lost ink at {scale}%");
                }
            }
        }
        assert!(!hud.written_action_visible(Some(Action::WrittenNext)));
    }

    #[test]
    #[ignore = "requires installed books, illustrations and original font assets"]
    fn installed_readable_books_preserve_illustrations_and_centered_verse() {
        let (_, mut reader, interface) = classic(125);
        let mut hud = super::super::tests::readable_hud(reader.resources());
        for start in [1410, 1270, 1390] {
            hud.open_written(
                &mut reader,
                &interface,
                Request {
                    kind: Kind::Book,
                    start,
                    vendigroth: false,
                },
            )
            .unwrap();
            let rows = hud
                .written
                .as_ref()
                .unwrap()
                .spreads
                .iter()
                .flatten()
                .collect::<Vec<_>>();
            if start == 1410 {
                assert_eq!(rows[0].text.font.role.as_deref(), Some("book.title"));
                let byline = rows
                    .iter()
                    .find(|r| r.text.glyphs.value().contains("Hamilton"))
                    .unwrap();
                assert_eq!(byline.text.font.role.as_deref(), Some("book.body"));
                assert!(rows[0].height > byline.height);
            } else if start == 1270 {
                assert_eq!(rows[0].text.glyphs.value(), "D");
                assert!(!rows[0].text.scalable());
                assert!(
                    rows.iter()
                        .skip(1)
                        .all(|r| r.text.font.role.as_deref() == Some("book.body"))
                );
            } else {
                let byline = rows
                    .iter()
                    .find(|r| r.text.glyphs.value().contains("Elias Thorne"))
                    .unwrap();
                assert_eq!(byline.text.font.role.as_deref(), Some("book.body"));
            }
        }
    }

    #[test]
    #[ignore = "requires installed original written MES, fonts and interface ART"]
    fn installed_written_classic_layout_content_and_page_turns() {
        let (mut hud, mut reader, interface) = classic(125);
        let viewport = (1000, 700);
        hud.layout(viewport);
        let idle_draws = hud.draws(false).count();
        for (kind, start, vendigroth, expected, paper) in [
            (Kind::Book, 1010, false, "May 11, 1823", "bookbackground"),
            (Kind::Note, 1080, false, "Joachim", "notebackground"),
            (Kind::Newspaper, 1090, false, "CALADON!", "newsbackground"),
            (
                Kind::Newspaper,
                1280,
                true,
                "VENDIGROTH TIMES",
                "vendnewsback",
            ),
            (Kind::Telegram, 1050, false, "STOP", "telebackground"),
            (Kind::Plaque, 1000, false, "Who cannot see", "stone_plaque"),
            (Kind::Image, 803, false, "", "mazzerinsmystery"),
        ] {
            let request = Request {
                kind,
                start,
                vendigroth,
            };
            assert_eq!(
                hud.open_written(&mut reader, &interface, request).unwrap(),
                Some(UiSound::BookOpen)
            );
            hud.layout(viewport);
            let panel = hud.written.as_ref().unwrap();
            let first = panel.diagnostic();
            assert!(first["lines"].to_string().contains(expected), "{first}");
            assert!(panel.paper.source.virtual_path.contains(paper));
            let ink = hud.bound(Binding::WrittenText).unwrap();
            let paper_layer = hud
                .draws(false)
                .position(|d| Arc::ptr_eq(d.asset, &panel.paper))
                .unwrap();
            let ink_layer = hud
                .draws(false)
                .position(|d| Arc::ptr_eq(d.asset, &hud.components[ink].art))
                .unwrap();
            assert!(paper_layer < ink_layer);
            let text_area = hud.bounds(Binding::WrittenText).unwrap().0;
            assert_eq!(text_area.intersect(hud.panel_band), Some(text_area));
            let center = (
                text_area.x as u32 + text_area.w / 2,
                text_area.y as u32 + text_area.h / 2,
            );
            assert_eq!(hud.hit(center), Hit::Panel);
            assert_eq!(
                hud.components[ink]
                    .art
                    .decoded
                    .frame
                    .pixels
                    .iter()
                    .any(|p| p[3] > 0),
                kind != Kind::Image
            );
            if kind == Kind::Book {
                let expected_words = panel
                    .document
                    .body
                    .iter()
                    .flat_map(|p| p.text.split_whitespace())
                    .collect::<String>();
                let actual = panel
                    .spreads
                    .iter()
                    .flatten()
                    .map(|row| {
                        row.text
                            .glyphs
                            .value()
                            .split_whitespace()
                            .collect::<String>()
                    })
                    .collect::<String>();
                assert_eq!(actual, expected_words);
                assert!(panel.spreads.len() > 2);
                let first_ink = Arc::clone(&hud.components[ink].art);
                for _ in 1..panel.spreads.len() {
                    click(&mut hud, Action::WrittenNext);
                    assert_eq!(
                        hud.turn_written(Action::WrittenNext),
                        Some(UiSound::PageTurn)
                    );
                    assert_eq!(
                        hud.open_written(&mut reader, &interface, request).unwrap(),
                        None
                    );
                    hud.layout(viewport);
                    assert!(
                        hud.draws(false)
                            .any(|d| Arc::ptr_eq(d.asset, &hud.components[ink].art))
                    );
                    assert!(
                        first_ink.decoded.frame.pixels
                            != hud.components[ink].art.decoded.frame.pixels
                    );
                }
                assert!(!hud.written_action_visible(Some(Action::WrittenNext)));
                assert_eq!(hud.turn_written(Action::WrittenNext), None);
                while hud.written_action_visible(Some(Action::WrittenPrevious)) {
                    click(&mut hud, Action::WrittenPrevious);
                    assert_eq!(
                        hud.turn_written(Action::WrittenPrevious),
                        Some(UiSound::PageTurn)
                    );
                    hud.layout(viewport);
                }
                assert_eq!(hud.written.as_ref().unwrap().diagnostic(), first);
            }
            click(&mut hud, Action::WrittenClose);
            assert_eq!(hud.close_written(), Some(UiSound::BookClose));
            hud.layout(viewport);
            assert_eq!(hud.hit(center), Hit::World);
            assert!(hud.bounds(Binding::WrittenPaper).is_none());
            assert_eq!(hud.draws(false).count(), idle_draws);
        }
    }

    #[test]
    #[ignore = "requires installed original book and hardware Vulkan"]
    fn installed_orcish_question_matches_vanilla_title_and_widescreen_sampling() {
        let (mut hud, mut reader, interface) = classic(100);
        hud.open_written(
            &mut reader,
            &interface,
            Request {
                kind: Kind::Book,
                start: 1410,
                vendigroth: false,
            },
        )
        .unwrap();
        let ink = hud.bound(Binding::WrittenText).unwrap();
        let cached = Arc::clone(&hud.components[ink].art);
        let mut baseline = Vec::new();
        for (size, scale, zoom) in [
            ((800, 600), 100, 1),
            ((1280, 720), 125, 2),
            ((1920, 1080), 175, 3),
        ] {
            hud.adjust_scale(scale - hud.scale() as i16);
            hud.layout(size);
            let (page, _) = hud.bounds(Binding::WrittenText).unwrap();
            let (pixels, stride) = super::super::tests::render_hud_zoom(&hud, size, zoom);
            if baseline.is_empty() {
                if let Some(path) = std::env::var_os("ARCANUM_BOOK_CAPTURE") {
                    let file = std::fs::File::create_new(path).unwrap();
                    crate::viewer::gpu::write_png(
                        file,
                        &pixels,
                        stride,
                        size,
                        wgpu::TextureFormat::Rgba8Unorm,
                    )
                    .unwrap();
                }
                // Window decoration removed from the player's first-page capture.
                // Bound the dark strokes on the first two lines against the paper.
                for (y, expected) in [(57, (244, 408)), (72, (293, 362))] {
                    let xs = (227..427)
                        .filter(|&x| {
                            (y..y + 15).any(|dy| {
                                let at = ((page.y as u32 + dy) * stride + x * 4) as usize;
                                pixels[at..at + 3].iter().all(|&c| c < 50)
                            })
                        })
                        .collect::<Vec<_>>();
                    assert_eq!((*xs.first().unwrap(), *xs.last().unwrap()), expected);
                }
                for y in 0..400 {
                    let at = ((page.y as u32 + y) * stride) as usize;
                    baseline.extend_from_slice(&pixels[at..at + 800 * 4]);
                }
            } else {
                // The GPU samples each prepared source pixel at its destination
                // center. The same book texture survives both HUD and zoom changes.
                for y in page.h * 57 / 400..page.h * 87 / 400 {
                    for x in page.w * 227 / 800..page.w * 427 / 800 {
                        let sx = (2 * x + 1) * 800 / (2 * page.w);
                        let sy = (2 * y + 1) * 400 / (2 * page.h);
                        let src = ((sy * 800 + sx) * 4) as usize;
                        let dst = ((page.y as u32 + y) * stride + (page.x as u32 + x) * 4) as usize;
                        // Paper and ink have separately rounded destination bounds.
                        // Fully black strokes are independent of the paper sample.
                        if baseline[src..src + 3] == [0, 0, 0] {
                            assert_eq!(
                                &pixels[dst..dst + 3],
                                &[0, 0, 0],
                                "title pixel {x},{y} at {size:?}"
                            );
                        }
                    }
                }
            }
            assert!(Arc::ptr_eq(&cached, &hud.components[ink].art));
        }
    }

    #[test]
    #[ignore = "requires installed original note and a hardware Vulkan adapter"]
    fn installed_written_note_composites_original_paper_and_ink_in_gameplay_area() {
        let (mut hud, mut reader, interface) = classic(100);
        let note = Request {
            kind: Kind::Note,
            start: 1080,
            vendigroth: false,
        };
        hud.open_written(&mut reader, &interface, note).unwrap();
        let size = (800, 600);
        hud.layout(size);
        let (page, scale) = hud.bounds(Binding::WrittenText).unwrap();
        let paper_rect = hud.bounds(Binding::WrittenPaper).unwrap().0;
        assert_eq!((page.w, page.h, scale), (800, 400, 100));
        assert_eq!((paper_rect.x - page.x, paper_rect.y), (132, page.y));
        let paper = &hud.written.as_ref().unwrap().paper.decoded.frame;
        let ink = &hud.components[hud.bound(Binding::WrittenText).unwrap()]
            .art
            .decoded
            .frame;

        let (pixels, stride) = super::super::tests::render_hud(&hud, size);

        // Check both the visible stationery and the opaque strokes of the original
        // note, inside its text column and at its actual position over the world.
        let [left, top, width, height] = hud.written_styles["note"].areas[0];
        let (mut paper_pixels, mut ink_pixels) = (0, 0);
        for y in top..top + height {
            for x in left..left + width {
                let px = (page.x as u32 + x - paper_rect.x as u32) * paper.width / paper_rect.w;
                let py = y * paper.height / paper_rect.h;
                let background = paper.pixels[(py * paper.width + px) as usize];
                let glyph = ink.pixels[(y * ink.width + x) as usize];
                let expected = match glyph[3] {
                    0 if background[3] == 255 => {
                        paper_pixels += 1;
                        background
                    }
                    255 if glyph != background => {
                        ink_pixels += 1;
                        glyph
                    }
                    _ => continue,
                };
                let offset = ((page.y as u32 + y) * stride + (page.x as u32 + x) * 4) as usize;
                assert_eq!(
                    pixels[offset..offset + 4],
                    expected,
                    "note pixel ({x}, {y})"
                );
            }
        }
        assert!(paper_pixels > 0 && ink_pixels > 0);
    }
}
