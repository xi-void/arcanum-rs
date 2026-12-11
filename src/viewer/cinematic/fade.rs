use super::*;
use arcanum_rs::content::script::Fade;

const DURATION: Duration = Duration::from_secs(2);
const STEPS: u32 = 48;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    Out,
    Media,
    In,
}

pub(in crate::viewer) struct CampaignFade {
    request: Fade,
    phase: Phase,
    since: Instant,
    pub(in crate::viewer) paused_at: Instant,
}

impl CampaignFade {
    fn new(request: Fade, phase: Phase, now: Instant) -> Self {
        Self {
            request,
            phase,
            paused_at: now,
            since: now,
        }
    }

    fn opacity(&self, now: Instant) -> u8 {
        let step = (now.saturating_duration_since(self.since).as_nanos() * u128::from(STEPS)
            / DURATION.as_nanos())
        .min(u128::from(STEPS));
        let alpha = (255 * step / u128::from(STEPS)) as u8;
        match self.phase {
            Phase::Out => alpha,
            Phase::Media => 0,
            Phase::In => 255 - alpha,
        }
    }

    pub(in crate::viewer) fn next_tick(&self, now: Instant) -> Instant {
        (self.since + DURATION).min(now + DURATION / STEPS)
    }

    pub(in crate::viewer) fn diagnostic(&self) -> serde_json::Value {
        serde_json::json!({"request": self.request, "phase": format!("{:?}", self.phase)})
    }

    fn restore(&mut self, now: Instant, game_second: Option<u64>) -> Option<u64> {
        debug_assert_eq!(self.phase, Phase::Media);
        if self.request.delay > 0
            && let Some(second) = game_second
        {
            return Some(second.saturating_add(self.request.delay));
        }
        self.phase = Phase::In;
        self.since = now;
        None
    }
}

impl Viewer<'_> {
    pub(in crate::viewer) fn fade_restore(&self) -> Option<u64> {
        match &self.content {
            ViewContent::Stream { world, .. } => world.script_state().restore_fade_at,
            _ => None,
        }
    }

    pub(in crate::viewer) fn observe_script_fade(
        &mut self,
        events: &ActiveEventLoop,
        now: Instant,
    ) {
        if self.fade.is_some()
            || self.death.is_some()
            || self.movie.is_some()
            || self.pause.is_some()
            || self.map_since.is_some()
            || self.view.is_none()
        {
            return;
        }
        let elapsed = self.game_elapsed(now);
        let play_elapsed = self.play_elapsed(now);
        let ViewContent::Stream {
            world,
            hud,
            shift,
            inventory_reader,
            ..
        } = &mut self.content
        else {
            return;
        };
        let request = match inventory_reader {
            Some(reader) => reader.begin_script_fade(world, play_elapsed),
            None => world.take_script_fade(),
        };
        let fade = if let Some(request) = request {
            CampaignFade::new(request, Phase::Out, now)
        } else if world.script_state().restore_fade_at.is_some_and(|due| {
            self.clock
                .as_ref()
                .is_some_and(|c| c.game_second(elapsed) >= due)
        }) {
            world.set_fade_restore(None);
            CampaignFade::new(Fade::default(), Phase::In, now)
        } else {
            return;
        };
        if let Some(hud) = hud {
            hud.cancel_press();
            hud.clear_dialogue_choices();
        }
        *shift = false;
        world.set_force_attack(false);
        self.navigation = Navigation::default();
        self.modifiers = Default::default();
        let view = self.view.as_mut().unwrap();
        view.window.set_cursor_visible(false);
        view.renderer.set_fade(fade.opacity(now));
        view.window.request_redraw();
        self.fade = Some(fade);
        self.update_control_flow(events);
    }

    pub(in crate::viewer) fn tick_script_fade(&mut self, events: &ActiveEventLoop, now: Instant) {
        let fade = self.fade.as_mut().unwrap();
        let view = self.view.as_mut().unwrap();
        view.renderer.set_fade(fade.opacity(now));
        view.window.request_redraw();
        if now < fade.since + DURATION {
            self.update_control_flow(events);
            return;
        }
        if fade.phase == Phase::In {
            self.release_script_fade(events, now, None);
            return;
        }
        debug_assert_eq!(fade.phase, Phase::Out);
        let request = fade.request;
        fade.phase = Phase::Media;
        if let Some(clock) = &mut self.clock {
            clock.advance_seconds(request.seconds);
        }
        if request.movie > 0 {
            view.renderer.set_fade(0);
            self.play_sequence(
                [Clip::Number(request.movie)].into(),
                Destination::Campaign {
                    track: request.sound,
                },
                events,
            );
        } else {
            if request.sound > 0
                && let Some(audio) = &self.audio
            {
                audio.effect(request.sound as i32, false);
            }
            self.end_script_media(events);
        }
    }

    pub(super) fn end_script_media(&mut self, events: &ActiveEventLoop) {
        let now = Instant::now();
        let elapsed = self.game_elapsed(now);
        let fade = self.fade.as_mut().unwrap();
        self.view.as_mut().unwrap().renderer.set_fade(255);
        if fade.request.movie > 0
            && let Some(audio) = &self.audio
        {
            audio.pause(false);
        }
        let second = self.clock.as_ref().map(|clock| clock.game_second(elapsed));
        if let Some(due) = fade.restore(now, second) {
            // CE schedules TIMEEVENT_TYPE_FADE on the game clock and returns
            // to the script. Its timers and simulation can run under black.
            self.release_script_fade(events, now, Some(due));
        } else {
            self.view.as_ref().unwrap().window.request_redraw();
            self.update_control_flow(events);
        }
    }

    fn release_script_fade(
        &mut self,
        events: &ActiveEventLoop,
        now: Instant,
        restore_at: Option<u64>,
    ) {
        let fade = self.fade.take().unwrap();
        let paused = now.saturating_duration_since(fade.paused_at);
        self.paused_for += paused;
        self.clock_paused_for += paused;
        let mut resumed = false;
        if let ViewContent::Stream {
            world,
            inventory_reader: Some(reader),
            ..
        } = &mut self.content
        {
            match reader.finish_script_fade(world) {
                Ok(changed) => resumed = changed,
                Err(error) => eprintln!("{error}"),
            }
            world.set_fade_restore(restore_at);
        }
        let view = self.view.as_mut().unwrap();
        view.window.set_cursor_visible(true);
        view.window.request_redraw();
        self.update_world_audio();
        if resumed
            && let Some(audio) = &self.audio
            && let ViewContent::Stream { world, .. } = &self.content
        {
            audio.voice(world.conversation().and_then(|s| s.turn.voice.as_deref()));
        }
        self.update_control_flow(events);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn campaign_fades_take_two_seconds_in_each_direction() {
        let now = Instant::now();
        for (phase, expected) in [(Phase::Out, [0, 127, 255]), (Phase::In, [255, 128, 0])] {
            let fade = CampaignFade::new(Fade::default(), phase, now);
            assert_eq!(
                [0, 1, 2].map(|s| fade.opacity(now + Duration::from_secs(s))),
                expected
            );
            assert_eq!(fade.next_tick(now), now + DURATION / STEPS);
        }
    }

    #[test]
    fn media_restores_immediately_or_on_the_game_clock() {
        let now = Instant::now();
        let mut fade = CampaignFade::new(Fade::default(), Phase::Media, now);
        let end = now + Duration::from_secs(140);
        assert_eq!(fade.restore(end, Some(3600)), None);
        assert_eq!(fade.phase, Phase::In);
        assert_eq!(fade.opacity(end), 255);
        assert_eq!(fade.paused_at, now);
        let request = Fade {
            delay: 60,
            ..Fade::default()
        };
        let mut delayed = CampaignFade::new(request, Phase::Media, now);
        assert_eq!(delayed.restore(end, Some(3600)), Some(3660));
    }
}
