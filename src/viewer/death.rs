//! Single-player AG_DYING completion, death slides and Classic menu handoff.
use super::*;
use cinematic::Slide;
use std::collections::VecDeque;

const CORPSE_HOLD: Duration = Duration::from_secs(5);
const FADE: Duration = Duration::from_secs(2);
const STEPS: u32 = 48;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Corpse(Instant), // time of the final ART frame
    WorldOut(Instant),
    SlideIn(Instant),
    Speech(Instant),
    SlideOut(Instant),
    MenuIn(Instant),
}

impl Phase {
    fn opacity(self, now: Instant) -> u8 {
        let (start, fade_in) = match self {
            Self::WorldOut(t) | Self::SlideOut(t) => (t, false),
            Self::SlideIn(t) | Self::MenuIn(t) => (t, true),
            _ => return 0,
        };
        let step = (now.saturating_duration_since(start).as_millis() * u128::from(STEPS)
            / FADE.as_millis())
        .min(u128::from(STEPS));
        let alpha = (255 * step / u128::from(STEPS)) as u8;
        if fade_in { 255 - alpha } else { alpha }
    }
}

pub(super) struct Presentation {
    ending: bool,
    phase: Phase,
    pending: VecDeque<i32>,
    slide: Option<Slide>,
}

#[derive(Debug, PartialEq, Eq)]
enum Tick {
    Redraw,
    Wait,
    BeginSlides,
    NextSlide,
    Finished,
}

impl Presentation {
    pub(super) fn world_active(&self) -> bool {
        matches!(self.phase, Phase::Corpse(_))
    }
    fn corpse(final_frame: Instant) -> Self {
        Self {
            ending: false,
            phase: Phase::Corpse(final_frame),
            pending: VecDeque::new(),
            slide: None,
        }
    }

    fn ending(now: Instant) -> Self {
        Self {
            ending: true,
            phase: Phase::WorldOut(now),
            pending: VecDeque::new(),
            slide: None,
        }
    }

    pub(super) fn next_tick(&self, now: Instant) -> Instant {
        match self.phase {
            Phase::Corpse(end) if now < end => end.min(now + Duration::from_millis(40)),
            Phase::Corpse(end) => end + CORPSE_HOLD,
            Phase::Speech(_) => now + Duration::from_millis(100),
            Phase::WorldOut(start)
            | Phase::SlideIn(start)
            | Phase::SlideOut(start)
            | Phase::MenuIn(start) => (start + FADE).min(now + FADE / STEPS),
        }
    }

    fn dismiss(&mut self, now: Instant, escape: bool) {
        if matches!(self.phase, Phase::Speech(_)) {
            if escape {
                self.pending.clear();
            }
            if let Some(slide) = &mut self.slide {
                slide.speech = None;
            }
            self.phase = Phase::SlideOut(now);
        }
    }

    fn advance(&mut self, now: Instant) -> Tick {
        match self.phase {
            Phase::Corpse(end) if now >= end + CORPSE_HOLD => self.phase = Phase::WorldOut(now),
            Phase::WorldOut(start) if now >= start + FADE => return Tick::BeginSlides,
            Phase::SlideIn(start) if now >= start + FADE => {
                if let Some(speech) = self.slide.as_ref().and_then(|s| s.speech.as_ref()) {
                    speech.play();
                }
                self.phase = Phase::Speech(now);
            }
            Phase::Speech(start) => {
                if self.slide.as_mut().unwrap().finished(start, now) {
                    self.dismiss(now, false);
                } else {
                    return Tick::Wait;
                }
            }
            Phase::SlideOut(start) if now >= start + FADE => return Tick::NextSlide,
            Phase::MenuIn(start) if now >= start + FADE => return Tick::Finished,
            _ => {}
        }
        Tick::Redraw
    }

    fn next_slide(&mut self, vfs: &mut arcanum_rs::vfs::Vfs, audio: Option<&Audio>) -> bool {
        self.slide = None;
        while let Some(id) = self.pending.pop_front() {
            match Slide::load(vfs, id, audio) {
                Ok(slide) => {
                    self.slide = Some(slide);
                    self.phase = Phase::SlideIn(Instant::now());
                    return true;
                }
                Err(error) => eprintln!("Death slide {id}: {error}"),
            }
        }
        false
    }
}

// CE centers the original 800x600 slide window on larger displays. Scale
// down uniformly only when the physical drawable cannot contain the image.
fn slide_rect(size: (u32, u32), image: (u32, u32)) -> [f32; 4] {
    let scale = (size.0 as f32 / image.0 as f32)
        .min(size.1 as f32 / image.1 as f32)
        .min(1.);
    let (w, h) = (image.0 as f32 * scale, image.1 as f32 * scale);
    [
        ((size.0 as f32 - w) / 2.).floor(),
        ((size.1 as f32 - h) / 2.).floor(),
        w,
        h,
    ]
}

impl Viewer<'_> {
    pub(super) fn observe_player_death(&mut self, events: &ActiveEventLoop) {
        if self.pause.as_ref().is_some_and(|(m, _)| m.front.is_some()) {
            return;
        }
        let now = Instant::now();
        let elapsed = self.play_elapsed(now);
        let ViewContent::Stream {
            world,
            inventory_reader: Some(reader),
            hud,
            ..
        } = &mut self.content
        else {
            return;
        };
        let ending = world.take_ending();
        let final_frame = if ending {
            elapsed
        } else {
            match reader.player_death_frame(world, elapsed) {
                Ok(Some(end)) => end,
                Ok(None) => return,
                Err(error) => return self.fail(events, error),
            }
        };
        world.close_dialogue(if ending {
            "campaign ended"
        } else {
            "player died"
        });
        world.close_written();
        if let Some(hud) = hud {
            hud.dismiss_inventory(world);
            hud.show_rest(None);
            hud.cancel_press();
            hud.close_written();
            hud.close_journal();
            hud.reset_character();
        }
        if self.map_since.is_some() {
            self.close_map(events);
        }
        if let Some((_, paused)) = self.pause.take() {
            let delay = now.saturating_duration_since(paused);
            self.paused_for += delay;
            self.clock_paused_for += delay;
        }
        self.navigation = Navigation::default();
        self.player_deadline = None;
        if let Some(audio) = &self.audio {
            audio.pause(false);
            audio.voice(None);
        }
        self.death = Some(if ending {
            Presentation::ending(now)
        } else {
            Presentation::corpse(now + final_frame.saturating_sub(elapsed))
        });
        self.update_world_audio();
        self.redraw_death(events, now);
    }

    fn redraw_death(&mut self, events: &ActiveEventLoop, now: Instant) {
        if let Some(view) = &mut self.view {
            view.renderer
                .set_fade(self.death.as_ref().map_or(0, |d| d.phase.opacity(now)));
            view.window.request_redraw();
        }
        self.update_control_flow(events);
    }

    pub(super) fn tick_death(&mut self, events: &ActiveEventLoop, now: Instant) {
        let death = self.death.as_mut().unwrap();
        // END_DEATH is a real-time background event. World timers and actor
        // goals continue through the corpse hold; CE rechecks HP on delivery.
        if death.world_active()
            && matches!(&self.content, ViewContent::Stream { world, .. } if !world.player_is_dead())
        {
            self.death = None;
            return self.redraw_death(events, now);
        }
        match death.advance(now) {
            Tick::BeginSlides => {
                let ViewContent::Stream {
                    world,
                    inventory_reader: Some(reader),
                    ..
                } = &mut self.content
                else {
                    unreachable!()
                };
                use arcanum_rs::content::script::{death_slides, ending_slides};
                let select = if death.ending {
                    ending_slides
                } else {
                    death_slides
                };
                match select(reader.resources(), world.script_state()) {
                    Ok(ids) => death.pending = ids.into(),
                    Err(error) => {
                        // slide_ui_start uses slide zero if the script queued nothing.
                        if death.ending {
                            return self.fail(events, error);
                        }
                        eprintln!("Death slide script: {error}");
                        death.pending.push_back(0);
                    }
                }
                if let Some(audio) = &mut self.audio {
                    audio.death_slides();
                }
                self.next_death_slide(events);
            }
            Tick::NextSlide => self.next_death_slide(events),
            Tick::Finished => self.death = None,
            Tick::Redraw => {}
            Tick::Wait => return self.update_control_flow(events),
        }
        self.redraw_death(events, Instant::now());
    }

    fn next_death_slide(&mut self, events: &ActiveEventLoop) {
        let death = self.death.as_mut().unwrap();
        let ViewContent::Stream {
            inventory_reader: Some(reader),
            ..
        } = &mut self.content
        else {
            unreachable!()
        };
        if death.next_slide(reader.resources(), self.audio.as_ref()) {
            self.view.as_ref().unwrap().window.set_cursor_visible(false);
            return;
        }
        if let Err(error) = self.enter_location(
            Destination {
                map: None,
                tile: (0, 0),
            },
            0,
            LocationMode::MainMenu,
        ) {
            return self.fail(events, error);
        }
        if let ViewContent::Stream {
            map_ui: Some(map), ..
        } = &mut self.content
        {
            map.reset_discovery();
        }
        self.epoch = Instant::now();
        self.turn_clock = None;
        self.paused_for = Duration::ZERO;
        self.clock_paused_for = Duration::ZERO;
        if let Err(error) = self.creation_action(MenuCommand::ReturnMain, events) {
            return self.fail(events, error);
        }
        let view = self.view.as_mut().unwrap();
        view.window.set_cursor_visible(true);
        view.window.set_title("Arcanum-RS");
        view.map_inset = None;
        view.inventory_inset = None;
        self.death.as_mut().unwrap().phase = Phase::MenuIn(Instant::now());
    }

    pub(super) fn death_event(
        &mut self,
        events: &ActiveEventLoop,
        id: WindowId,
        event: WindowEvent,
    ) {
        let death = self.death.as_mut().unwrap();
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Released => {
                death.dismiss(
                    Instant::now(),
                    event.logical_key == Key::Named(NamedKey::Escape),
                );
                self.update_control_flow(events);
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left | MouseButton::Middle | MouseButton::Right,
                ..
            } => {
                death.dismiss(Instant::now(), false);
                self.update_control_flow(events);
            }
            WindowEvent::RedrawRequested => {
                let view = self.view.as_mut().unwrap();
                let size = view.window.inner_size();
                if size.width == 0 || size.height == 0 {
                    return;
                }
                if let Some(slide) = &death.slide {
                    let frame = &slide.asset.decoded.frame;
                    let rect = slide_rect((size.width, size.height), (frame.width, frame.height));
                    let draw = OverlayDraw {
                        asset: &slide.asset,
                        rect,
                        clip: rect,
                        additive: false,
                        opacity: 255,
                    };
                    if let Err(error) = view.renderer.redraw(
                        ((size.width, size.height), super::Zoom::One),
                        [0; 3],
                        std::iter::empty(),
                        [draw],
                        &view.window,
                        false,
                    ) {
                        self.fail(events, error);
                    }
                } else if matches!(death.phase, Phase::MenuIn(_)) {
                    self.front_event(events, id, event);
                } else {
                    self.render_event(events, id, event, self.play_elapsed(Instant::now()));
                }
            }
            WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. }
            | WindowEvent::Occluded(_) => {
                self.render_event(events, id, event, self.play_elapsed(Instant::now()));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_death_input_applies_only_during_speech_and_menu_waits_for_fade() {
        let now = Instant::now();
        let end = now + Duration::from_secs(1);
        let mut d = Presentation::corpse(end);
        d.pending = [2, 0].into();
        d.dismiss(now, true);
        assert_eq!(d.pending.len(), 2);
        assert_eq!(
            d.advance(end + CORPSE_HOLD - Duration::from_millis(1)),
            Tick::Redraw
        );
        assert_eq!(d.phase, Phase::Corpse(end));
        let fade = end + CORPSE_HOLD;
        assert_eq!(d.advance(fade), Tick::Redraw);
        assert_eq!(d.phase.opacity(fade), 0);
        assert_eq!(d.phase.opacity(fade + FADE / 2), 127);
        assert_eq!(d.advance(fade + FADE), Tick::BeginSlides);
        d.phase = Phase::SlideIn(now);
        d.dismiss(now, false);
        assert_eq!(d.phase, Phase::SlideIn(now));
        assert_eq!(d.phase.opacity(now), 255);
        d.advance(now + FADE);
        d.dismiss(now + FADE, false);
        assert_eq!(d.phase, Phase::SlideOut(now + FADE));
        assert_eq!(d.pending.len(), 2);
        assert_eq!(d.advance(now + FADE * 2), Tick::NextSlide);
        d.phase = Phase::Speech(now);
        d.dismiss(now, true);
        assert!(d.pending.is_empty());
        d.phase = Phase::MenuIn(now);
        assert_eq!(d.advance(now), Tick::Redraw);
        assert_eq!(d.advance(now + FADE), Tick::Finished);
    }

    #[test]
    fn player_death_slide_composition_is_independent_of_hud_scale() {
        assert_eq!(slide_rect((800, 600), (800, 600)), [0., 0., 800., 600.]);
        assert_eq!(slide_rect((1280, 720), (800, 600)), [240., 60., 800., 600.]);
        assert_eq!(slide_rect((640, 400), (800, 600))[3], 400.);
    }

    #[test]
    #[ignore = "requires installed slides and the M138 Device handoff checkpoint"]
    fn installed_campaign_ending_slide_lifecycle() {
        check_ending_slides("M138 - Device ending", &[10, 12, 20, 33, 39, 44]);
    }

    #[test]
    #[ignore = "requires installed slides and the native completed-assassination save"]
    fn installed_kerghan_assignment_slide_lifecycle() {
        check_ending_slides("kherganafterkillingthebanished", &[1]);
    }

    fn check_ending_slides(name: &str, expected: &[i32]) {
        let store = save::Store::user().unwrap();
        let slot = store
            .slots()
            .unwrap()
            .into_iter()
            .find(|s| s.metadata.as_ref().is_ok_and(|m| m.name == name))
            .unwrap();
        let state = store.load(&slot.id).unwrap();
        let mut vfs = super::super::interaction_tests::resources();
        let slides = arcanum_rs::content::script::ending_slides(&mut vfs, &state.scripts).unwrap();
        assert_eq!(slides, expected);
        let now = Instant::now();
        let mut presentation = Presentation::ending(now);
        assert!(!presentation.world_active());
        assert_eq!(presentation.advance(now + FADE), Tick::BeginSlides);
        presentation.pending = slides.clone().into();
        for id in slides {
            assert_eq!(presentation.pending.front(), Some(&id));
            assert!(presentation.next_slide(&mut vfs, None));
            let Phase::SlideIn(start) = presentation.phase else {
                panic!("Missing slide fade")
            };
            let duration = presentation.slide.as_ref().unwrap().duration;
            assert!(
                duration > Duration::from_secs(3),
                "missing narration for slide {id}"
            );
            presentation.advance(start + FADE);
            assert_eq!(
                presentation.advance(start + FADE + duration / 2),
                Tick::Wait
            );
            assert_eq!(presentation.advance(start + FADE + duration), Tick::Redraw);
            assert_eq!(
                presentation.advance(start + FADE * 2 + duration),
                Tick::NextSlide
            );
        }
        assert!(!presentation.next_slide(&mut vfs, None));
    }

    #[test]
    #[ignore = "requires installed death slides and sound resources"]
    fn installed_player_death_slides_advance_after_their_own_recording() {
        use arcanum_rs::vfs::{Policy, Vfs};
        let root = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut vfs = Vfs::from_game(root, Policy::Ce).unwrap();
        let (_, music) = arcanum_rs::content::read_bounded(
            &mut vfs,
            "sound/music/DwarvenMusic.mp3",
            64 * 1024 * 1024,
        )
        .unwrap();
        assert!(
            rodio::Decoder::try_from(std::io::Cursor::new(music))
                .unwrap()
                .take(44100)
                .any(|v| v.abs() > 0.001)
        );
        let mut d = Presentation::corpse(Instant::now());
        d.pending = [0, 2].into();
        for path in ["death.bmp", "deadworld.bmp"] {
            assert!(d.next_slide(&mut vfs, None));
            let slide = d.slide.as_ref().unwrap();
            let image = &slide.asset.decoded.frame;
            assert_eq!((image.width, image.height), (800, 600));
            assert!(
                slide
                    .asset
                    .source
                    .virtual_path
                    .to_ascii_lowercase()
                    .ends_with(path)
            );
            let duration = slide.duration;
            assert!(duration > Duration::from_secs(3));
            let Phase::SlideIn(start) = d.phase else {
                panic!("missing slide fade")
            };
            d.advance(start + FADE);
            assert_eq!(d.advance(start + FADE + duration / 2), Tick::Wait);
            assert_eq!(d.advance(start + FADE + duration), Tick::Redraw);
            assert_eq!(d.advance(start + FADE * 2 + duration), Tick::NextSlide);
        }
        assert!(!d.next_slide(&mut vfs, None));
        assert!(d.slide.is_none());
    }
}
