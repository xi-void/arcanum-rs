use super::*;
use arcanum_rs::content::{
    world::InventoryReader,
    written::{Document, Kind, Paragraph, Request},
};

type Area = [u32; 4];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Style {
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
    text: Text,
}

pub(super) struct Panel {
    document: Arc<Document>,
    spreads: Vec<Vec<Row>>,
    spread: usize,
    paper: Arc<LoadedFrame>,
}

impl Panel {
    pub(super) fn diagnostic(&self) -> serde_json::Value {
        serde_json::json!({"document": self.document.request, "path": self.document.source.virtual_path,
            "source":self.document.source.to_string(), "paper":self.paper.source.virtual_path,
            "spread":self.spread, "spreads":self.spreads.len(),
            "lines":self.spreads[self.spread].iter().map(|r| r.text.glyphs.iter().flatten().map(|(_,ch)|ch).collect::<String>()).collect::<Vec<_>>()})
    }

    fn ink(&self, size: [u32; 2]) -> Arc<LoadedFrame> {
        let mut canvas = sprite(size, [0; 4]);
        for row in &self.spreads[self.spread] {
            let [x, y] = row.at;
            let w = row.width.min(canvas.width.saturating_sub(x));
            let h = row.height.min(canvas.height.saturating_sub(y));
            if w == 0 || h == 0 {
                continue;
            }
            let mut strip = sprite([w, h], [0; 4]);
            let rect = Rect { x: 0, y: 0, w, h };
            draw_text_colored(
                &mut strip,
                &row.text,
                (Align::Left, false, 0),
                rect,
                rect,
                100,
                (row.text.font.color, 0),
            );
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
        let byte = if ch == '\t' {
            b' '
        } else {
            (0x80..0xa0)
                .find(|&b| arcanum_rs::mes::windows_1252(b) == Some(ch))
                .or_else(|| u8::try_from(ch).ok())
                .unwrap_or(b'?')
        };
        let art = self
            .reader
            .sheet_art(path, usize::from(byte.saturating_sub(31)))?;
        let mut mask = font_mask(art.decoded.frame.clone())?;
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
            glyphs,
            native_height,
            font: Font {
                source: self.interface[&id].clone(),
                size: 0,
                color,
                bold: false,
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
        while offset < text.glyphs.len() {
            if !self.repeat && self.column >= self.areas.len() {
                return Ok(false);
            }
            let page = self.column / self.areas.len();
            let [x, y, w, h] = self.areas[self.column % self.areas.len()];
            let mut remaining = None;
            for line in text.lines_from(offset, w, true, 100) {
                if self.used + line.height > h {
                    if self.repeat
                        && self.used == 0
                        && self.areas.iter().all(|a| a[3] < line.height)
                    {
                        return Err("Written font is taller than the book page".into());
                    }
                    remaining = Some(line.glyphs.start);
                    break;
                }
                if spreads.len() <= page {
                    spreads.resize_with(page + 1, Vec::new);
                }
                let width = line.width.min(w);
                let dx = match align {
                    Align::Left => 0,
                    Align::Center => (w - width) / 2,
                    Align::Right => w - width,
                };
                spreads[page].push(Row {
                    at: [x + dx, y + self.used],
                    width,
                    height: line.height,
                    text: Text {
                        glyphs: text.glyphs[line.glyphs].to_vec(),
                        font: text.font.clone(),
                        native_height: text.native_height,
                    },
                });
                self.used += line.height;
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
    fn layout(
        &self,
        doc: &Document,
        fonts: &mut Fonts<'_>,
        size: [u32; 2],
    ) -> Result<Vec<Vec<Row>>, String> {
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
            return Ok(spreads);
        }
        let areas = &self.areas;
        if areas.is_empty() {
            return Err("Written theme has no text area".into());
        }
        let prepare = |p: &Paragraph, fonts: &mut Fonts<'_>| -> Result<_, String> {
            Ok((
                fonts.text(
                    &p.text,
                    p.font.or(self.font).ok_or("Missing document font")?,
                    self.color,
                )?,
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
            let (text, align) = prepare(body.next().unwrap(), fonts)?;
            Flow::new(headline, false).paragraph(&mut spreads, text, align)?;
            areas = columns;
        }
        let mut flow = Flow::new(areas, doc.request.kind == Kind::Book);
        for p in body {
            let (text, align) = prepare(p, fonts)?;
            if !flow.paragraph(&mut spreads, text, align)? {
                return Ok(spreads);
            }
        }
        // CE cycles filler stories in a stable order until the last column fills.
        for p in doc.filler.iter().cycle() {
            let (text, align) = prepare(p, fonts)?;
            let pos = (flow.column, flow.used);
            if !flow.paragraph(&mut spreads, text, align)? || pos == (flow.column, flow.used) {
                break;
            }
        }
        Ok(spreads)
    }
}

impl Hud {
    pub(in crate::viewer) fn written_open(&self) -> bool {
        self.written.is_some()
    }
    pub(in crate::viewer) fn close_written(&mut self) {
        if self.written.take().is_some() {
            self.cancel_press();
            self.focus = None;
            self.clear_layout();
        }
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
    pub(in crate::viewer) fn turn_written(&mut self, action: Action) {
        if !self.written_action_visible(Some(action)) {
            return;
        }
        if let Some(index) = self.bound(Binding::WrittenText)
            && let Some(panel) = &mut self.written
        {
            if action == Action::WrittenPrevious {
                panel.spread -= 1;
            } else {
                panel.spread += 1;
            }
            self.components[index].art = panel.ink(self.components[index].config.size);
            self.clear_layout();
        }
    }
    pub(in crate::viewer) fn open_written(
        &mut self,
        reader: &mut InventoryReader,
        interface: &BTreeMap<i32, String>,
        request: Request,
    ) -> Result<bool, String> {
        if self
            .written
            .as_ref()
            .is_some_and(|p| p.document.request == request)
        {
            return Ok(false);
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
        )?;
        let panel = Panel {
            document: doc,
            spread: 0,
            spreads,
            paper,
        };
        self.components[paper_index].art = Arc::clone(&panel.paper);
        self.components[ink].art = panel.ink(size);
        self.close_journal();
        self.close_sheet();
        self.close_inventory();
        self.close_spells();
        self.show_rest(None);
        self.cancel_press();
        self.focus = None;
        self.written = Some(panel);
        self.clear_layout();
        Ok(true)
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
            assert!(hud.open_written(&mut reader, &interface, request).unwrap());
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
                    .flat_map(|row| row.text.glyphs.iter().flatten().map(|(_, ch)| ch))
                    .filter(|ch| !ch.is_whitespace())
                    .collect::<String>();
                assert_eq!(actual, expected_words);
                assert!(panel.spreads.len() > 2);
                let first_ink = Arc::clone(&hud.components[ink].art);
                for _ in 1..panel.spreads.len() {
                    click(&mut hud, Action::WrittenNext);
                    hud.turn_written(Action::WrittenNext);
                    assert!(!hud.open_written(&mut reader, &interface, request).unwrap());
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
                while hud.written_action_visible(Some(Action::WrittenPrevious)) {
                    click(&mut hud, Action::WrittenPrevious);
                    hud.turn_written(Action::WrittenPrevious);
                    hud.layout(viewport);
                }
                assert_eq!(hud.written.as_ref().unwrap().diagnostic(), first);
            }
            click(&mut hud, Action::WrittenClose);
            hud.close_written();
            hud.layout(viewport);
            assert_eq!(hud.hit(center), Hit::World);
            assert!(hud.bounds(Binding::WrittenPaper).is_none());
            assert_eq!(hud.draws(false).count(), idle_draws);
        }
    }

    #[test]
    #[ignore = "requires installed original note and a hardware Vulkan adapter"]
    fn installed_written_note_composites_original_paper_and_ink_in_gameplay_area() {
        use arcanum_rs::gpu::{Compositor, hardware_adapter, instance, read_buffer};
        use wgpu::{TextureFormat, TextureUsages};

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

        let adapter = hardware_adapter(&instance(), None).unwrap();
        let format = TextureFormat::Rgba8Unorm;
        let mut gpu = Compositor::new(&adapter, format, false).unwrap();
        gpu.prepare_with_overlay(size, 1, [], hud.draws(false))
            .unwrap();
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Classic reader regression"),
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
        let pixels =
            read_buffer(&gpu.device, &buffer, gpu.queue.submit([encoder.finish()])).unwrap();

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
