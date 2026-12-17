//! Fit the dialogue transcript and wrapped responses within the gameplay panel band.
use super::*;
use arcanum_rs::content::dialogue::Conversation;

#[derive(Default)]
pub(super) struct DialogueLayout {
    turn: Option<(String, i32, i32)>,
    responses: Scroll,
    speech: Scroll,
    thumb: Option<Arc<LoadedFrame>>,
}

impl DialogueLayout {
    pub(super) fn indicator(&self) -> Option<OverlayDraw<'_>> {
        let scroll = &self.speech;
        if scroll.limit == 0 {
            return None;
        }
        let area = scroll.viewport?;
        let h = ((u64::from(area.h) * u64::from(scroll.visible)
            / u64::from(scroll.visible + scroll.limit)) as u32)
            .max(10)
            .min(area.h);
        let offset = u64::from(area.h - h) * u64::from(scroll.offset) / u64::from(scroll.limit);
        let rect = Rect {
            x: area.x + area.w as i32 - 4,
            y: area.y + offset as i32,
            w: 4,
            h,
        };
        Some(overlay(self.thumb.as_ref()?, rect, rect.intersect(area)?))
    }

    pub(super) fn diagnostics(&self) -> serde_json::Value {
        let bounds = |scroll: &Scroll| {
            let viewport = scroll.viewport.map(|r| [r.x, r.y, r.w as i32, r.h as i32]);
            serde_json::json!({"offset":scroll.offset,"limit":scroll.limit,"bounds":viewport})
        };
        serde_json::json!({"speech":bounds(&self.speech),"responses":bounds(&self.responses)})
    }
}

#[derive(Default)]
struct Scroll {
    offset: u32,
    limit: u32,
    visible: u32,
    viewport: Option<Rect>,
}

impl Scroll {
    fn fit(&mut self, content: u32, viewport: u32) {
        self.visible = viewport;
        self.limit = content.saturating_sub(viewport);
        self.offset = self.offset.min(self.limit);
    }

    fn contains(&self, point: Option<(u32, u32)>) -> bool {
        self.limit > 0 && point.is_some_and(|p| self.viewport.is_some_and(|r| r.contains(p)))
    }
}

fn scaled(value: u32, scale: u32) -> u32 {
    ((u64::from(value) * u64::from(scale) + 50) / 100) as u32
}

impl Hud {
    pub(in crate::viewer) fn set_dialogue(
        &mut self,
        session: Option<&Conversation>,
        farewell: Option<(&str, i32, &str)>,
        npc_at: Option<(i32, i32)>,
        size: (u32, u32),
    ) {
        if self.dialogue_open != session.is_some() {
            self.dialogue_open = session.is_some();
            self.clear_layout();
        }
        self.layout(size);
        let Some(speaker) = self.bound(Binding::DialogueText) else {
            return;
        };
        if self.effective_scale == 0 {
            self.dialogue_layout = DialogueLayout::default();
            return;
        }
        self.placed[speaker] = None;
        let Some(session) = session else {
            self.clear_dialogue_choices();
            if let Some((actor, line, text)) = farewell
                && npc_at.is_some()
                && !self.inventory_open()
                && !self.sheet_open()
                && !self.journal_open()
                && !self.written_open()
                && !self.rest_open()
            {
                self.begin_turn(actor, 0, line);
                self.write_label(speaker, text);
                let dimensions = self.speech_size(speaker, self.panel_band);
                self.place_speech(speaker, self.panel_band, npc_at, dimensions);
            } else {
                self.dialogue_layout = DialogueLayout::default();
            }
            return;
        };
        self.begin_turn(&session.target, session.script_id(), session.turn.line);
        if let Some(feedback) = &session.response_feedback {
            if self.placed_bound(Binding::NpcContext).is_some() {
                self.set_label(
                    Binding::NpcContext,
                    &format!("{}\n{feedback}", session.speaker),
                );
                self.set_label(Binding::DialogueText, &session.turn.text);
            } else {
                self.set_label(
                    Binding::DialogueText,
                    &format!("{feedback}\n\n{}", session.turn.text),
                );
            }
        } else {
            self.set_label(Binding::DialogueText, &session.turn.text);
        }
        self.dialogue_available =
            std::array::from_fn(|row| session.turn.responses.get(row).is_some_and(|r| r.available));
        let mut rows = Vec::new();
        for index in 0..self.components.len() {
            if let Some(row) = self.components[index].config.response {
                let response = session.turn.responses.get(row);
                self.write_label(index, response.map_or("", |r| &r.text));
                if !self.components[index].config.hidden {
                    rows.push((row, index, response.is_some()));
                }
            }
        }
        let band = self.panel_band;
        let scale = self.effective_scale;
        let native_band = band.h * 100 / scale;
        let dimensions = self.speech_size(speaker, band);
        let speech_reserve = dimensions.1.min(native_band / 2);
        let mut speech_band = band;
        rows.sort_unstable();
        if let Some(parent) = self.response_parent(&rows) {
            let config = &self.components[parent].config;
            let mut panel = layout_rect(config, band, scale);
            let mut height = config.size[1] as i32;
            let mut growth = 0;
            let mut positions = Vec::new();
            for (_, index, present) in rows {
                self.placed[index] = None;
                if !present {
                    continue;
                }
                let c = &self.components[index];
                let [width, minimum] = c.config.size;
                let row_height = c.text_height(width).max(minimum);
                let top = c.config.offset[1] + growth;
                growth += row_height as i32 - minimum as i32;
                height = height.max(top + row_height as i32);
                positions.push((index, top, row_height));
            }
            let height = height as u32;
            let visible = height.min(native_band.saturating_sub(speech_reserve));
            let visible_px = scaled(visible, scale);
            panel.y -= visible_px as i32 - panel.h as i32;
            panel.h = visible_px;
            let clip = panel.intersect(band);
            self.placed[parent] = clip.map(|rect| Placement {
                full: panel,
                rect,
                scale,
                live_asset: None,
            });
            let scroll = &mut self.dialogue_layout.responses;
            scroll.fit(height, visible);
            scroll.viewport = clip;
            let offset = scroll.offset as i32;
            if let Some(clip) = clip {
                speech_band.h = (clip.y - band.y) as u32;
                for (index, top, height) in positions {
                    let config = &self.components[index].config;
                    let x = panel.x + config.offset[0] * scale as i32 / 100;
                    let relative = top - offset;
                    let y =
                        panel.y + scaled(relative.unsigned_abs(), scale) as i32 * relative.signum();
                    self.place_dialogue_text(index, (x, y), (config.size[0], height), clip, scale);
                }
            }
        }

        self.place_speech(speaker, speech_band, npc_at, dimensions);
    }

    fn begin_turn(&mut self, actor: &str, script: i32, line: i32) {
        if !self
            .dialogue_layout
            .turn
            .as_ref()
            .is_some_and(|(target, id, n)| target == actor && *id == script && *n == line)
        {
            self.dialogue_layout = DialogueLayout {
                turn: Some((actor.to_owned(), script, line)),
                ..Default::default()
            };
        }
    }

    fn speech_size(&self, speaker: usize, band: Rect) -> (u32, u32) {
        let c = &self.components[speaker];
        let width = band.w * 100 / self.effective_scale;
        let compact = c.config.size[0].min(width);
        let height = c.text_height(compact);
        if height <= c.config.size[1] / 2 {
            (compact, height)
        } else {
            let reading = compact.max(width * 45 / 100);
            (reading, c.text_height(reading))
        }
    }

    fn place_speech(
        &mut self,
        speaker: usize,
        band: Rect,
        npc_at: Option<(i32, i32)>,
        (mut width, mut speech_height): (u32, u32),
    ) {
        let scale = self.effective_scale;
        let component = &self.components[speaker];
        let config = &component.config;
        let available = band.h * 100 / scale;
        if config.hidden || available == 0 {
            return;
        }
        let authored = layout_rect(config, band, scale);
        // Keep a margin for the scroll thumb and grow past the usual reading
        // width on shallow screens before asking the player to scroll.
        let max_width = (band.w.saturating_sub(12) * 100 / scale).max(1);
        while speech_height > available && width < max_width {
            width = (width + (width / 4).max(1)).min(max_width);
            speech_height = component.text_height(width);
        }
        let visible = available.min(speech_height);
        let height = scaled(visible, scale);
        let width_px = scaled(width, scale);
        let gutter = if visible < speech_height { 6 } else { 0 };
        let (x, y) = npc_at.unwrap_or((
            authored.x + authored.w as i32 / 2,
            authored.y + height as i32,
        ));
        let viewport = Rect {
            x: (x - width_px as i32 / 2).clamp(
                band.x,
                band.x + band.w.saturating_sub(width_px + gutter) as i32,
            ),
            y: (y - height as i32).clamp(band.y, band.y + band.h.saturating_sub(height) as i32),
            w: width_px + gutter,
            h: height,
        };
        let scroll = &mut self.dialogue_layout.speech;
        scroll.fit(speech_height, visible);
        scroll.viewport = viewport.intersect(band);
        if scroll.limit > 0 {
            self.dialogue_layout.thumb.get_or_insert_with(|| {
                let mut thumb = sprite([4, 3], [35, 22, 12, 210]);
                thumb.pixels[5..7].fill([239, 203, 137, 235]);
                generated_frame("dialogue-scroll", thumb)
            });
        }
        // Round the bottom edge once. Independent rounding can leave the
        // last row of pixels outside the clip at fractional scales.
        let offset = if scroll.offset == scroll.limit {
            scaled(speech_height, scale).saturating_sub(height)
        } else {
            scaled(scroll.offset, scale)
        } as i32;
        if let Some(clip) = scroll.viewport {
            self.place_dialogue_text(
                speaker,
                (viewport.x, viewport.y - offset),
                (width, speech_height),
                clip,
                scale,
            );
        }
    }

    // Existing custom themes with independently positioned rows keep their authored bounds.
    fn response_parent(&self, rows: &[(usize, usize, bool)]) -> Option<usize> {
        let parent = self.components[rows.first()?.1].parent?;
        let container = &self.components[parent];
        (container.parent.is_none()
            && matches!(
                container.config.anchor,
                Anchor::Bottom | Anchor::BottomLeft | Anchor::BottomRight
            )
            && container.config.dialogue_only
            && !container.config.hidden
            && rows.iter().all(|&(_, i, _)| {
                let row = &self.components[i];
                row.parent == Some(parent) && matches!(row.config.anchor, Anchor::TopLeft)
            }))
        .then_some(parent)
    }

    fn place_dialogue_text(
        &mut self,
        index: usize,
        (x, y): (i32, i32),
        (width, height): (u32, u32),
        clip: Rect,
        scale: u32,
    ) {
        let c = &mut self.components[index];
        let full = Rect {
            x,
            y,
            w: scaled(width, scale),
            h: scaled(height, scale),
        };
        let Some(rect) = full.intersect(clip) else {
            return;
        };
        // Cache the visible native raster. Scrolling never allocates a texture
        // as tall as the entire text and camera motion can reuse the same slice.
        let skipped = (rect.y - y) as u64;
        let from = (skipped * 100 / u64::from(scale)).saturating_sub(1) as u32;
        let to = (((skipped + u64::from(rect.h)) * 100).div_ceil(u64::from(scale)) as u32 + 1)
            .min(height);
        let native = Rect {
            x: 0,
            y: 0,
            w: width,
            h: height,
        };
        let slice = Rect {
            y: from as i32,
            h: to - from,
            ..native
        };
        let top = scaled(from, scale);
        let drawn = Rect {
            y: y + top as i32,
            h: scaled(to, scale) - top,
            ..full
        };
        if let Some(label) = &mut c.label
            && label.raster_slice != Some(slice)
        {
            label.raster_slice = Some(slice);
            let (native, slice, raster_scale) = if label.outline.is_some() {
                let area = Rect {
                    x: 0,
                    y: 0,
                    w: full.w,
                    h: full.h,
                };
                (
                    area,
                    Rect {
                        y: top as i32,
                        h: drawn.h,
                        ..area
                    },
                    scale,
                )
            } else {
                (native, slice, 100)
            };
            c.art = raster(c, &c.base, native, slice, raster_scale, None);
            c.update_text_states(|c| raster(c, &c.base, native, slice, raster_scale, None));
        }
        self.placed[index] = Some(Placement {
            full: drawn,
            rect,
            scale,
            live_asset: None,
        });
    }

    pub(in crate::viewer) fn scroll_dialogue(
        &mut self,
        point: Option<(u32, u32)>,
        up: bool,
        page: bool,
    ) -> bool {
        let layout = &mut self.dialogue_layout;
        let scroll = if layout.speech.contains(point)
            || (page && layout.speech.limit > 0 && !layout.responses.contains(point))
        {
            &mut layout.speech
        } else if layout.responses.contains(point) || (page && layout.responses.limit > 0) {
            &mut layout.responses
        } else {
            return false;
        };
        let step = if page {
            scroll.visible.saturating_sub(24).max(1)
        } else {
            24.min(scroll.visible.max(1))
        };
        scroll.offset = if up {
            scroll.offset.saturating_sub(step)
        } else {
            scroll.offset.saturating_add(step).min(scroll.limit)
        };
        self.clear_dialogue_choices();
        true
    }
}

#[test]
#[ignore = "requires installed UAP and the isolated M157 playtest store"]
fn installed_m157_rapid_dialogue_input() {
    use crate::viewer::{
        interaction_tests::{reply, resources, scene},
        save,
    };

    // All these inputs arrive before another layout. Use the actual Classic
    // row bounds and the same hit test as Viewer::dialogue_event.
    fn select(hud: &mut Hud, reader: &mut InventoryReader, world: &mut InteractiveWorld, id: i32) {
        let session = world.conversation().unwrap();
        hud.set_dialogue(Some(session), None, Some((640, 360)), (1280, 720));
        let row = session
            .turn
            .responses
            .iter()
            .position(|r| r.id == Some(id))
            .unwrap();
        let index = hud
            .components
            .iter()
            .position(|c| c.config.response == Some(row))
            .unwrap();
        let rect = hud.placed[index].as_ref().unwrap().rect;
        let point = (rect.x as u32 + rect.w / 2, rect.y as u32 + rect.h / 2);
        assert_eq!(hud.dialogue_choice(point), Some(row));
        reply(world, reader, hud, id).assert_idle();
        // The new conversation must capture even non-response presses, while
        // the old row cannot select a choice in the new turn.
        assert!(world.conversation().is_some() && world.script_state().written.is_none());
        for p in [point, (640, 360), point] {
            assert_eq!(hud.dialogue_choice(p), None);
        }
    }

    const AGENT: &str = "2:4ee615482f5cd4118f1d00a0cc6511c6";
    let store = save::Store::user().unwrap();
    for (slot, buy, script, refund) in [
        (
            "000000000000000018f1d386a205a148000b5fe30000000b",
            2,
            1751,
            13,
        ),
        (
            "000000000000000018f1d428ae6e3249000b666300000000",
            3,
            2233,
            14,
        ),
    ] {
        let s = store.load(slot).unwrap();
        let mut world = scene(s.tile, Some(&s));
        let mut reader = InventoryReader::new(resources());
        let mut hud = Hud::load(&ThemeSource::hud(), reader.resources(), Some(100)).unwrap();
        let gold = world.inventory_counters()[0];

        reader.talk_to_actor(&mut world, AGENT).unwrap();
        select(&mut hud, &mut reader, &mut world, buy);
        assert_eq!(world.conversation().unwrap().script_id(), script);
        // Escape at the first possible opportunity, before the next redraw.
        world.escape_dialogue(false);
        assert_eq!(world.conversation().unwrap().script_id(), script);
        world.escape_dialogue(true);
        assert!(world.conversation().is_none());
        assert!(!reader.present_script_speech(&mut world));
        assert_eq!(world.inventory_counters()[0], gold);

        reader.talk_to_actor(&mut world, AGENT).unwrap();
        select(&mut hud, &mut reader, &mut world, buy);
        for id in [3, 68, 87, 95, 143, 18] {
            reply(&mut world, &mut reader, &mut hud, id).assert_idle();
        }
        select(&mut hud, &mut reader, &mut world, 178);
        world.escape_dialogue(true);
        assert_eq!(world.conversation().unwrap().turn.line, 310);
        assert_eq!(world.inventory_counters()[0], gold - 150);
        reply(&mut world, &mut reader, &mut hud, 311).assert_idle();
        reader.talk_to_actor(&mut world, AGENT).unwrap();
        reply(&mut world, &mut reader, &mut hud, 5).assert_idle();
        select(&mut hud, &mut reader, &mut world, refund);
        select(&mut hud, &mut reader, &mut world, 369);
        assert_eq!(world.inventory_counters()[0], gold - 50);
        reply(&mut world, &mut reader, &mut hud, 326).assert_idle();
        assert!(!reader.present_script_speech(&mut world));
    }
}

#[test]
#[ignore = "requires installed UAP and the isolated M158 campaign checkpoints"]
fn installed_m158_dialogue_layout() {
    use crate::viewer::{
        interaction_tests::{reply, resources, scene},
        save,
    };
    use arcanum_rs::content::{maps::Catalog, travel::Clock, world::SoundEvent};
    let store = save::Store::user().unwrap();
    let slots = store.slots().unwrap();
    let mut reader = InventoryReader::new(resources());
    let catalog = Catalog::load(reader.resources()).unwrap();
    let mut original = Hud::load(&ThemeSource::hud(), reader.resources(), Some(175)).unwrap();
    let mut readable = tests::readable_hud(reader.resources());
    let mut large = tests::readable_hud_with(
        reader.resources(),
        "[roles.dialogue.speech]\nsize=40\nline_gap=8",
    );
    const RAVEN: &str = "2:e43093ec2f11f045910726974cf684e2";
    for (name, actor, route, last, ending) in [
        (
            "M158 - Raven - Silver Lady",
            RAVEN,
            &[52, 110, 281, 284, 287, 290][..],
            292,
            "come and find me...",
        ),
        (
            "M158 - Raven - Dark Elves",
            RAVEN,
            &[52, 111, 298, 319, 400, 403, 406, 410, 419],
            422,
            "picked to play...",
        ),
        (
            "M158 - Hall of Records",
            "2:5be00e36033cd4118f1d00e02920220c",
            &[2, 14, 21, 54, 69, 75, 80, 84, 89, 76, 92, 94],
            96,
            "what a dreadful incident.",
        ),
    ] {
        let slot = slots
            .iter()
            .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name))
            .unwrap();
        let s = store.load(&slot.id).unwrap();
        s.validate_maps(reader.resources(), &catalog).unwrap();
        let mut world = scene(if actor == RAVEN { s.tile } else { (100, 84) }, Some(&s));
        let clock = Clock::from_save(s.clock);
        world.set_game_hour(clock.hour(Duration::ZERO));
        world.set_quest_time(clock.hours(Duration::ZERO), clock.minute(Duration::ZERO));
        reader.talk_to_actor(&mut world, actor).unwrap();
        let check_voice = |w: &mut InteractiveWorld| {
            let expected = w.conversation().unwrap().turn.voice.clone();
            let voices = w.take_sounds().filter_map(|s| {
                if let SoundEvent::Dialogue(v) = s {
                    Some(v)
                } else {
                    None
                }
            });
            assert!(voices.eq([expected]));
        };
        check_voice(&mut world);
        for &id in route {
            reply(&mut world, &mut reader, &mut readable, id).assert_idle();
            check_voice(&mut world);
        }
        let session = world.conversation().unwrap();
        assert_eq!(session.turn.line, last);
        assert_eq!(session.turn.voice.is_some(), actor == RAVEN);
        assert!(session.turn.text.ends_with(ending));
        let before = session.diagnostic();
        let scripts = world.script_state().clone();
        for (preset, hud) in [
            ("bitmap", &mut original),
            ("readable", &mut readable),
            ("large", &mut large),
        ] {
            let i = hud.bound(Binding::DialogueText).unwrap();
            for (size, scale) in [
                ((800, 600), 175),
                ((1280, 720), 175),
                ((1920, 1080), 175),
                ((903, 973), 125),
                ((1537, 511), 175),
                ((1280, 720), 125),
            ] {
                hud.set_scale(scale);
                for at in [(0, 0), (size.0 as i32, size.1 as i32)] {
                    hud.set_dialogue(Some(session), None, Some(at), size);
                    let speech = &hud.dialogue_layout.speech;
                    let area = speech.viewport.unwrap();
                    assert_eq!(area.intersect(hud.panel_band), Some(area));
                    assert!(
                        area.intersect(hud.dialogue_layout.responses.viewport.unwrap())
                            .is_none()
                    );
                    let c = &hud.components[i];
                    let text = c.text.as_ref().unwrap();
                    assert_eq!(text.glyphs.value(), session.turn.text);
                    let slice = c.label.as_ref().unwrap().raster_slice.unwrap();
                    assert!(slice.w > c.config.size[0]);
                    let measured = c.text_height(slice.w);
                    assert_eq!(speech.limit + speech.visible, measured);
                    let point = Some((area.x as u32 + 1, area.y as u32 + 1));
                    let limit = speech.limit;
                    if at == (0, 0) && scale == 175 && size == (1280, 720) {
                        eprintln!(
                            "{name} {preset}: old height {} at width 200, new {}x{measured}, overflow {limit}",
                            c.text_height(200),
                            slice.w
                        );
                    }
                    if preset == "large" && size == (800, 600) {
                        assert!(limit > 0);
                    } else if preset != "large" {
                        assert_eq!(limit, 0, "{name} {preset} {size:?}");
                    }
                    assert_eq!(hud.dialogue_layout.indicator().is_some(), limit > 0);
                    assert!(!hud.scroll_dialogue(Some((0, 0)), false, false));
                    assert_eq!(hud.scroll_dialogue(point, false, false), limit > 0);
                    while hud.dialogue_layout.speech.offset < limit {
                        assert!(hud.scroll_dialogue(point, false, true));
                    }
                    hud.set_dialogue(Some(session), None, Some(at), size);
                    let bottom = hud.components[i]
                        .label
                        .as_ref()
                        .unwrap()
                        .raster_slice
                        .unwrap();
                    assert_eq!(bottom.y as u32 + bottom.h, measured);
                    let p = hud.placed[i].as_ref().unwrap();
                    assert_eq!(p.full.y + p.full.h as i32, p.rect.y + p.rect.h as i32);
                    assert!(
                        hud.components[i]
                            .art
                            .decoded
                            .frame
                            .pixels
                            .iter()
                            .any(|p| p[3] != 0)
                    );
                    if limit > 0 {
                        assert!(hud.scroll_dialogue(point, false, false));
                        assert_eq!(hud.dialogue_layout.speech.offset, limit);
                        assert!(hud.scroll_dialogue(point, true, false));
                        assert!(hud.dialogue_layout.speech.offset < limit);
                    }
                }
            }
        }
        assert_eq!(session.diagnostic(), before);
        assert!(world.script_state() == &scripts);
        assert!(
            !world
                .take_sounds()
                .any(|s| matches!(s, SoundEvent::Dialogue(_)))
        );
    }
    for hud in [&mut original, &mut readable] {
        let i = hud.bound(Binding::DialogueText).unwrap();
        let at = Some((500, 340));
        let size = (1280, 720);
        hud.set_dialogue(None, Some((RAVEN, 1, "Farewell.")), at, size);
        let compact = hud.dialogue_layout.speech.viewport.unwrap();
        assert_eq!(
            compact.w,
            scaled(hud.components[i].config.size[0], hud.effective_scale)
        );
        assert!(!hud.dialogue_open && hud.dialogue_layout.responses.viewport.is_none());
        assert!(!hud.scroll_dialogue(Some((500, 335)), false, false));
        hud.set_dialogue(None, Some((RAVEN, 1, "Farewell.")), Some((600, 340)), size);
        assert_eq!(
            hud.dialogue_layout.speech.viewport.unwrap().x,
            compact.x + 100
        );
        // Even the compact bitmap font must overflow the fully widened band.
        let lengthy = "A sufficiently long passage. ".repeat(360) + "The final words.";
        hud.set_dialogue(None, Some((RAVEN, 2, &lengthy)), at, size);
        assert_eq!(
            hud.components[i].text.as_ref().unwrap().glyphs.value(),
            lengthy
        );
        assert!(hud.dialogue_layout.speech.limit > 0);
        while hud.dialogue_layout.speech.offset < hud.dialogue_layout.speech.limit {
            assert!(hud.scroll_dialogue(None, false, true));
        }
        hud.set_dialogue(None, Some((RAVEN, 2, &lengthy)), at, size);
        let c = &hud.components[i];
        let bottom = c.label.as_ref().unwrap().raster_slice.unwrap();
        assert_eq!(bottom.y as u32 + bottom.h, c.text_height(bottom.w));
        assert!(c.art.decoded.frame.pixels.iter().any(|p| p[3] != 0));
        hud.set_dialogue(None, None, None, size);
        assert!(hud.placed[i].is_none() && hud.dialogue_layout.indicator().is_none());
    }
}
