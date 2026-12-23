//! Optional desktop presentation for the sprite diagnostic.

use arcanum_rs::art::SpriteFrame;
use arcanum_rs::gpu::OverlayDraw;

mod audio;
pub(crate) use audio::Audio;
mod cinematic;
mod classic_menu;
mod creation;
mod death;
pub(crate) use classic_menu::Classic;
mod console;
mod development;
pub(super) use development::Developer;
mod gpu;
mod hud;
#[cfg(test)]
mod interaction_tests;
mod map_ui;
use map_ui::Arrival;
pub(super) use map_ui::MapUi;
mod menu;
mod theme_source;
use crate::app_config::ConfigFile;
use arcanum_rs::camera::{Camera, CameraScene, Zoom};
use arcanum_rs::compositor::{Modulation, SpriteDraw};
use arcanum_rs::content::{
    art::LoadedFrame,
    world::{
        Destination, DoorStates, Encounter, InteractiveWorld, InventoryReader, MAX_SURFACE_PIXELS,
        SoundEvent, WorldDraw, WorldStream, minimum_zoom,
    },
};
use arcanum_rs::content::{feedback::Feedback, save, travel::Clock};
use classic_menu::{Command as MenuCommand, Menu};
pub(super) use hud::Hud;
pub(super) use menu::Settings;
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant},
};
pub(crate) use theme_source::ThemeSource;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize, Size};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Fullscreen, Window, WindowId};

const BACKGROUND: [u8; 3] = [32, 43, 58];

/// Completed gameplay requests that affect the current window or scene.
struct InteractionUpdate {
    inventory: Option<Result<(), String>>,
    transition: Option<(Destination, u8, Option<i32>)>,
    world_map: bool,
}

fn update_interactions(
    world: &mut InteractiveWorld,
    mut hud: Option<&mut Hud>,
    reader: Option<&mut InventoryReader>,
) -> InteractionUpdate {
    if let Some(key) = world.take_follower_sheet_request()
        && let Some(hud) = hud.as_deref_mut()
    {
        hud.open_follower_sheet(world, key);
    }
    if let Some(key) = world.take_schematic_request()
        && let Some(hud) = hud.as_deref_mut()
    {
        hud.open_follower_schematics(world, key);
    }
    let inventory = match (world.take_container_request(), hud, reader) {
        (Some(target), Some(hud), Some(reader)) => {
            Some(hud.open_inventory(reader, world, Some(target)))
        }
        _ => None,
    };
    if matches!(inventory, Some(Err(_))) {
        world.close_theft_inventory();
    }
    let transition = world.take_transition_with_effect();
    if transition.is_some() {
        world.cancel_player_route();
    }
    InteractionUpdate {
        inventory,
        transition,
        world_map: world.take_world_map_request(),
    }
}

fn stream_background(playing: bool) -> [u8; 3] {
    if playing { [0; 3] } else { BACKGROUND }
}

pub struct Layer<'a> {
    pub frame: &'a SpriteFrame,
    /// Physical pixel offset from the center of the drawable area.
    pub relative_anchor: (i16, i16),
}

pub fn synthetic_frame() -> SpriteFrame {
    synthetic_ring([255, 168, 70], (60, 62), (-8, 5))
}

pub fn show_synthetic_overlap() -> Result<(), String> {
    let back = synthetic_frame();
    let front = synthetic_ring([64, 216, 245], (-5, 50), (7, -3));
    show_layers(
        "Arcanum-RS | Synthetic overlap".into(),
        &[
            Layer {
                frame: &back,
                relative_anchor: (-25, 10),
            },
            Layer {
                frame: &front,
                relative_anchor: (-44, -8),
            },
        ],
    )
}

pub fn show_floor(
    title: String,
    floor: &SpriteFrame,
    foreground: &SpriteFrame,
) -> Result<(), String> {
    let draws = arcanum_rs::isometric::fixed_scene(floor, foreground)
        .ok_or("floor scene requires a 78 × 40 tile with hotspot (39, 39)")?;
    let layers: Vec<_> = draws
        .map(|draw| Layer {
            frame: draw.frame,
            // The fixed 3 × 3 patch and foreground are within 80 px of center.
            relative_anchor: (draw.anchor.0 as i16, draw.anchor.1 as i16),
        })
        .collect();
    show_layers(title, &layers)
}

fn synthetic_ring([r, g, b]: [u8; 3], hotspot: (i32, i32), offset: (i32, i32)) -> SpriteFrame {
    let mut pixels = Vec::with_capacity(121 * 101);
    for y in -50i32..=50 {
        for x in -60i32..=60 {
            let distance = x.abs() + y.abs();
            pixels.push(match distance {
                0..=17 | 51.. => [0, 0, 0, 0],
                _ if x < 0 => [r, g, b, 128],
                _ => [r, g, b, 255],
            });
        }
    }
    SpriteFrame {
        width: 121,
        height: 101,
        hotspot,
        offset,
        pixels,
    }
}

pub fn show(title: String, frame: SpriteFrame) -> Result<(), String> {
    show_layers(
        title,
        &[Layer {
            frame: &frame,
            relative_anchor: (0, 0),
        }],
    )
}

pub fn show_layers(title: String, layers: &[Layer<'_>]) -> Result<(), String> {
    show_layers_with_size(title, layers, LogicalSize::new(640, 480).into())
}

pub fn show_layers_at_size(
    title: String,
    layers: &[Layer<'_>],
    size: (u32, u32),
) -> Result<(), String> {
    show_layers_with_size(title, layers, PhysicalSize::<u32>::from(size).into())
}

fn show_layers_with_size(title: String, layers: &[Layer<'_>], size: Size) -> Result<(), String> {
    let sprites = layers
        .iter()
        .map(|layer| {
            (
                hud::generated_frame("diagnostic-sprite", layer.frame.clone()),
                layer.relative_anchor,
            )
        })
        .collect();
    show_content(title, ViewContent::Fixed(sprites), size)
}

pub fn show_camera(
    title: String,
    scene: &CameraScene<'_>,
    camera: Camera,
    size: (u32, u32),
) -> Result<(), String> {
    let mut assets = BTreeMap::new();
    for frame in scene.frames() {
        assets
            .entry(std::ptr::from_ref(frame))
            .or_insert_with(|| hud::generated_frame("diagnostic-sprite", frame.clone()));
    }
    show_content(
        title,
        ViewContent::World {
            scene,
            assets,
            camera,
            shift: false,
        },
        PhysicalSize::<u32>::from(size).into(),
    )
}

pub type TravelLoader<'a> = Box<
    dyn Fn(
            &str,
            &InteractiveWorld,
            Destination,
            u8,
            (u32, u32),
            Option<u8>,
            LocationMode<'_>,
        ) -> Result<(String, WorldStream, Camera), String>
        + 'a,
>;

pub(crate) enum LocationMode<'a> {
    MainMenu,
    Creation(&'a arcanum_rs::content::world::CreationBuild),
    Start(&'a arcanum_rs::content::world::Objects, Option<i32>),
    Teleport,
    Encounter(&'a Encounter),
    Travel {
        bypass: bool,
    },
    Save {
        state: &'a save::State,
        doors: Box<DoorStates>,
    },
}

struct Travel<'a> {
    map: String,
    loader: TravelLoader<'a>,
    wake: EventLoopProxy<()>,
    doors: std::collections::BTreeMap<String, DoorStates>,
}

#[derive(Default)]
pub(crate) struct Startup {
    pub main_menu: bool,
    pub load_slot: Option<String>,
    pub fullscreen: bool,
    pub settings: Settings,
    pub preferences: Option<ConfigFile>,
    pub pause_theme: Option<Box<Classic>>,
    pub ui_scale: u16,
    pub audio: Option<Audio>,
}

pub struct StreamOptions<'a> {
    pub trace: bool,
    pub animation_ms: Option<u64>,
    pub explore: bool,
    pub debug: bool,
    pub developer: Option<Developer>,
    pub travel: Option<(String, TravelLoader<'a>)>,
    pub hud: Option<Box<Hud>>,
    pub inventory_reader: Option<Box<InventoryReader>>,
    pub map_ui: Option<Box<MapUi>>,
    pub startup: Startup,
}

pub fn show_stream(
    title: String,
    world: WorldStream,
    mut camera: Camera,
    size: (u32, u32),
    options: StreamOptions<'_>,
) -> Result<(), String> {
    let StreamOptions {
        trace,
        animation_ms,
        explore,
        debug,
        developer,
        travel,
        hud,
        inventory_reader,
        map_ui,
        startup,
    } = options;
    let event_loop = make_loop()?;
    let proxy = event_loop.create_proxy();
    let travel = travel.map(|(map, loader)| {
        Box::new(Travel {
            map,
            loader,
            wake: proxy.clone(),
            doors: std::collections::BTreeMap::new(),
        })
    });
    let mut world = world
        .into_interactive(
            move || {
                let _ = proxy.send_event(());
            },
            trace,
        )
        .map_err(|error| format!("cannot start sector preparation worker: {error}"))?;
    world.set_difficulty(startup.settings.difficulty);
    world.set_combat_mode(startup.settings.combat_mode);
    world.follow_player(Duration::ZERO, &mut camera);
    run_content(
        title,
        ViewContent::Stream {
            world: Box::new(world),
            camera,
            shift: false,
            direction: (0, 0),
            last_presented: None,
            wait_for_pointer: false,
            waiting: false,
            explore,
            debug,
            trace,
            animation_ms,
            travel,
            hud,
            inventory_reader,
            map_ui,
        },
        PhysicalSize::<u32>::from(size).into(),
        event_loop,
        developer,
        startup,
    )
}

struct PresentedView {
    camera: Camera,
    surface: (u32, u32),
    zoom: Zoom,
    elapsed: Duration,
}

enum ViewContent<'a> {
    Fixed(Vec<(Arc<LoadedFrame>, (i16, i16))>),
    Stream {
        world: Box<InteractiveWorld>,
        camera: Camera,
        shift: bool,
        direction: (i32, i32),
        last_presented: Option<PresentedView>,
        wait_for_pointer: bool,
        waiting: bool,
        explore: bool,
        debug: bool,
        trace: bool,
        animation_ms: Option<u64>,
        travel: Option<Box<Travel<'a>>>,
        hud: Option<Box<Hud>>,
        inventory_reader: Option<Box<InventoryReader>>,
        map_ui: Option<Box<MapUi>>,
    },
    World {
        scene: &'a CameraScene<'a>,
        assets: BTreeMap<*const SpriteFrame, Arc<LoadedFrame>>,
        camera: Camera,
        shift: bool,
    },
}

fn show_content(title: String, content: ViewContent<'_>, size: Size) -> Result<(), String> {
    run_content(title, content, size, make_loop()?, None, Startup::default())
}

fn make_loop() -> Result<EventLoop<()>, String> {
    EventLoop::with_user_event()
        .build()
        .map_err(|error| format!("cannot open display: {error}"))
}

fn run_content(
    title: String,
    content: ViewContent<'_>,
    size: Size,
    event_loop: EventLoop<()>,
    mut developer: Option<Developer>,
    startup: Startup,
) -> Result<(), String> {
    if let Some(dev) = &mut developer {
        dev.start_automation(event_loop.create_proxy())?;
    }
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut app = new_viewer(title, content, size, developer, startup);
    event_loop
        .run_app(&mut app)
        .map_err(|error| format!("window event loop failed: {error}"))?;
    if let ViewContent::Stream { world, .. } = &app.content {
        eprintln!("World cache {:?}", world.stats());
    }
    if let Some(error) = app.failure {
        return Err(error);
    }
    if let Some(preferences) = app.preferences {
        preferences.save().map_err(|error| {
            format!(
                "Cannot save preferences to {}: {error}",
                preferences.path().display()
            )
        })?;
    }
    Ok(())
}

fn new_viewer(
    title: String,
    content: ViewContent<'_>,
    size: Size,
    developer: Option<Developer>,
    startup: Startup,
) -> Viewer<'_> {
    let clock = match &content {
        ViewContent::Stream { world, .. } => world.game_clock(),
        _ => None,
    };
    Viewer {
        title,
        size,
        movie: None,
        fade: None,
        dismiss_key: None,
        death: None,
        startup_movie: startup.main_menu,
        load_slot: startup.load_slot,
        gameplay_hud: None,
        view: None,
        content,
        failure: None,
        epoch: Instant::now(),
        animation_deadline: None,
        navigation: Navigation::default(),
        player_deadline: None,
        cursor: None,
        settings: startup.settings,
        audio: startup.audio,
        sounding_container: None,
        reset_audio: false,
        fullscreen: startup.fullscreen,
        preferences: startup.preferences,
        pause: startup.main_menu.then(|| (Menu::main(), Instant::now())),
        pause_theme: startup.pause_theme,
        pause_scale: startup.ui_scale.max(50),
        saves: save::Store::user(),
        paused_for: Duration::ZERO,
        clock_paused_for: Duration::ZERO,
        turn_clock: None,
        map_since: None,
        clock,
        developer,
        modifiers: Default::default(),
    }
}

struct Viewer<'a> {
    death: Option<death::Presentation>,
    movie: Option<cinematic::Playback>,
    fade: Option<cinematic::CampaignFade>,
    dismiss_key: Option<winit::keyboard::PhysicalKey>,
    startup_movie: bool,
    load_slot: Option<String>,
    gameplay_hud: Option<Option<Box<Hud>>>,
    title: String,
    size: Size,
    view: Option<WindowSurface>,
    content: ViewContent<'a>,
    failure: Option<String>,
    epoch: Instant,
    animation_deadline: Option<Instant>,
    navigation: Navigation,
    player_deadline: Option<Instant>,
    cursor: Option<(u32, u32)>,
    settings: Settings,
    audio: Option<Audio>,
    sounding_container: Option<(String, i32)>,
    reset_audio: bool,
    fullscreen: bool,
    preferences: Option<ConfigFile>,
    pause: Option<(Menu, Instant)>,
    pause_theme: Option<Box<Classic>>,
    pause_scale: u16,
    saves: Result<save::Store, String>,
    paused_for: Duration,
    clock_paused_for: Duration,
    turn_clock: Option<Duration>,
    map_since: Option<Instant>,
    clock: Option<Clock>,
    developer: Option<Developer>,
    modifiers: winit::keyboard::ModifiersState,
}

const CAMERA_TICK: Duration = Duration::from_millis(16);

#[derive(Default)]
struct Navigation {
    held: u8,
    velocity: (f64, f64),
    sampled_at: Option<Instant>,
    remainder: (f64, f64),
}

impl Navigation {
    fn key(key: &Key) -> Option<u8> {
        let index = match key {
            Key::Named(NamedKey::ArrowLeft) => 0,
            Key::Named(NamedKey::ArrowRight) => 1,
            Key::Named(NamedKey::ArrowUp) => 2,
            Key::Named(NamedKey::ArrowDown) => 3,
            Key::Character(c) if c.eq_ignore_ascii_case("a") => 4,
            Key::Character(c) if c.eq_ignore_ascii_case("d") => 5,
            Key::Character(c) if c.eq_ignore_ascii_case("w") => 6,
            Key::Character(c) if c.eq_ignore_ascii_case("s") => 7,
            _ => return None,
        };
        Some(1 << index)
    }

    fn set_key(&mut self, bit: u8, pressed: bool) {
        if pressed {
            self.held |= bit;
        } else {
            self.held &= !bit;
        }
    }

    fn capture_pan_key(&mut self, key: &Key, pressed: bool) -> bool {
        let Some(bit) = Self::key(key) else {
            return false;
        };
        self.set_key(bit, pressed);
        true
    }

    fn edges(point: Option<(u32, u32)>, size: PhysicalSize<u32>) -> u8 {
        point.map_or(0, |(x, y)| {
            u8::from(x < 5)
                | (u8::from(x >= size.width.saturating_sub(5)) << 1)
                | (u8::from(y < 5) << 2)
                | (u8::from(y >= size.height.saturating_sub(5)) << 3)
        })
    }

    fn pan_velocity(&self, edge: u8, settings: Settings, fast: bool) -> (f64, f64) {
        let keys = self.held | (self.held >> 4);
        let speed = |bit| {
            let keyboard = if keys & bit != 0 {
                settings.keyboard_scroll_speed
            } else {
                0
            };
            let edge = if edge & bit != 0 {
                settings.edge_scroll_speed
            } else {
                0
            };
            f64::from(keyboard.max(edge))
        };
        let axis = |negative, positive| match (speed(negative), speed(positive)) {
            (0., pos) => pos,
            (neg, 0.) => -neg,
            _ => 0.,
        };
        let (x, y) = (axis(1, 2), axis(4, 8));
        let length = x.hypot(y);
        if length == 0. {
            return (0., 0.);
        }
        let boost = if fast { 10. / 3. } else { 1. };
        let pixels_per_second = (x.abs().max(y.abs()) * boost).min(4000.);
        let scale = pixels_per_second / (length * f64::from(settings.zoom.factor()));
        (x * scale, y * scale)
    }

    fn deadline(&self) -> Option<Instant> {
        self.sampled_at.map(|last| last + CAMERA_TICK)
    }

    fn advance(&mut self, now: Instant, velocity: (f64, f64), waiting: bool) -> (i32, i32) {
        // Resume from the first ready frame without integrating a sector load.
        if waiting {
            self.velocity = (0., 0.);
            self.sampled_at = None;
            return (0, 0);
        }
        if velocity == self.velocity && self.deadline().is_none_or(|due| now < due) {
            return (0, 0);
        }
        let elapsed = self.sampled_at.map_or(Duration::ZERO, |last| now - last);
        let previous = std::mem::replace(&mut self.velocity, velocity);
        self.sampled_at = (velocity != (0., 0.)).then_some(now);
        // Bound catch-up after a stall, while still allowing a slow frame to pan.
        let seconds = elapsed.min(Duration::from_millis(250)).as_secs_f64();
        let axis = |speed, remainder: &mut f64| {
            let value: f64 = *remainder + speed * seconds;
            let pixels = value.round_ties_even();
            *remainder = value - pixels;
            pixels as i32
        };
        (
            axis(previous.0, &mut self.remainder.0),
            axis(previous.1, &mut self.remainder.1),
        )
    }
}

#[derive(Clone, Copy)]
enum Operation {
    Load,
    Save,
}

struct SaveStatus {
    message: Feedback,
    fallback: Option<Arc<LoadedFrame>>,
    until: Instant,
}

impl SaveStatus {
    fn current(&self, now: Instant) -> Option<&Feedback> {
        (now < self.until).then_some(&self.message)
    }
}

struct WindowSurface {
    renderer: gpu::WindowRenderer,
    map_inset: Option<Arc<LoadedFrame>>,
    inventory_inset: Option<Arc<LoadedFrame>>,
    developer_status: Option<Arc<LoadedFrame>>,
    save_status: Option<SaveStatus>,
    last_frame_time: Duration,
    frame_presented_at: Option<Instant>,
    last_frame_interval: Option<Duration>,
    submitted_frames: u64,
    bench_remaining: u16,
    window: Arc<Window>,
    occluded: bool,
}

impl Viewer<'_> {
    fn update_world_audio(&mut self) {
        let ViewContent::Stream {
            world,
            hud,
            inventory_reader,
            ..
        } = &mut self.content
        else {
            return;
        };
        if let Some(notice) = world.take_poison_notice()
            && !hud.as_ref().is_some_and(|h| h.award_priority(world))
            && !matches!(
                world.feedback().kind,
                arcanum_rs::content::feedback::Kind::TargetSpell(_)
                    | arcanum_rs::content::feedback::Kind::Examine(_)
            )
        {
            world.set_feedback(notice);
        }
        for (kind, id) in world.take_award_notices() {
            if let Some(text) = inventory_reader
                .as_ref()
                .and_then(|r| r.quest_catalog.award_text(kind, id))
            {
                world.set_feedback(arcanum_rs::content::feedback::Feedback::award(
                    kind,
                    text.notice,
                    text.description,
                ));
                if let Some(hud) = hud.as_mut() {
                    hud.award_received(Instant::now());
                }
            }
            if let Some(audio) = &self.audio {
                audio.ui_effect(Some(audio::UiSound::Award(kind)));
            }
        }
        let Some(audio) = &mut self.audio else {
            world.take_sounds().for_each(drop);
            return;
        };
        let front = self.pause.as_ref().and_then(|(m, _)| m.front);
        if front.is_none()
            && let Some((map, sector, hour)) = world.sound_location()
        {
            audio.location(map, sector, hour, std::mem::take(&mut self.reset_audio));
        }
        for sound in world.take_sounds() {
            match sound {
                SoundEvent::Dialogue(path) => audio.voice(path.as_deref()),
                SoundEvent::Inventory(id) => {
                    if front.is_none() || front == Some(classic_menu::Screen::Shop) {
                        audio.effect(id, false);
                    }
                }
                SoundEvent::LevelsGained(levels) => audio.levels_gained(levels),
                _ if front.is_some() => {}
                SoundEvent::Effect(id) => audio.effect(id, true),
                SoundEvent::EffectVariant {
                    preferred,
                    fallback,
                } => audio.variant(preferred, fallback),
                SoundEvent::Footstep { surface, armor } => audio.footstep(surface, armor),
            }
        }
        if front.is_some() {
            return;
        }
        let container = hud.as_ref().and_then(|hud| hud.container_sound());
        let previous = self
            .sounding_container
            .as_ref()
            .map(|(id, sound)| (id.as_str(), *sound));
        if previous != container {
            if let Some((_, sound)) = previous {
                audio.effect(sound + 1, false);
            }
            if let Some((_, sound)) = container {
                audio.effect(sound, false);
            }
            self.sounding_container = container.map(|(id, sound)| (id.to_owned(), sound));
        }
    }

    fn schedule_animation(&mut self, event_loop: &ActiveEventLoop, deadline: Option<Instant>) {
        self.animation_deadline = deadline;
        self.update_control_flow(event_loop);
    }

    fn play_elapsed(&self, now: Instant) -> Duration {
        let now = self.fade.as_ref().map_or(now, |f| f.paused_at);
        self.pause
            .as_ref()
            .map_or(self.map_since.unwrap_or(now), |(_, paused)| *paused)
            .saturating_duration_since(self.epoch)
            .saturating_sub(self.paused_for)
    }

    fn game_elapsed(&self, now: Instant) -> Duration {
        self.turn_clock
            .unwrap_or_else(|| self.wall_game_elapsed(now))
    }

    fn wall_game_elapsed(&self, now: Instant) -> Duration {
        let now = self.fade.as_ref().map_or(now, |f| f.paused_at);
        self.pause
            .as_ref()
            .map_or(now, |(_, paused)| *paused)
            .saturating_duration_since(self.epoch)
            .saturating_sub(self.clock_paused_for)
    }

    fn sync_turn_clock(&mut self, now: Instant) {
        let ViewContent::Stream { world, .. } = &mut self.content else {
            return;
        };
        let rounds = world.take_elapsed_combat_rounds();
        let active = world.combat_ap().is_some();
        if let Some(clock) = self.clock.as_mut() {
            clock.step_combat(rounds);
        }
        let wall = self.wall_game_elapsed(now);
        match (self.turn_clock, active) {
            (None, true) => self.turn_clock = Some(wall),
            (Some(start), false) => {
                self.clock_paused_for += wall.saturating_sub(start);
                self.turn_clock = None;
            }
            _ => {}
        }
    }

    fn change_location(&mut self, target: Destination, facing: u8) -> Result<(), String> {
        self.load_location(target, facing, false)
    }

    fn load_location(
        &mut self,
        target: Destination,
        facing: u8,
        bypass: bool,
    ) -> Result<(), String> {
        self.enter_location(target, facing, LocationMode::Travel { bypass })
    }

    fn enter_location(
        &mut self,
        target: Destination,
        facing: u8,
        mode: LocationMode<'_>,
    ) -> Result<(), String> {
        let fresh = matches!(
            mode,
            LocationMode::MainMenu | LocationMode::Creation(_) | LocationMode::Start(..)
        );
        let (map_hint, hour, bypass) = match &mode {
            LocationMode::MainMenu | LocationMode::Creation(_) | LocationMode::Start(..) => {
                (None, None, false)
            }
            LocationMode::Save { state, .. } => (
                Some(state.map.as_str()),
                Some((state.clock.0 % 24) as u8),
                false,
            ),
            LocationMode::Travel { .. } | LocationMode::Teleport | LocationMode::Encounter(_) => (
                None,
                self.clock
                    .as_ref()
                    .map(|clock| clock.hour(self.game_elapsed(Instant::now()))),
                matches!(mode, LocationMode::Travel { bypass: true }),
            ),
        };
        let restoring = map_hint.is_some();
        let teleporting = matches!(mode, LocationMode::Teleport);
        let placed =
            restoring || matches!(mode, LocationMode::Teleport | LocationMode::Encounter(_));
        let encounter = match &mode {
            LocationMode::Encounter(encounter) => Some(*encounter),
            _ => None,
        };
        let view = self.view.as_mut().ok_or("World window is unavailable")?;
        let ViewContent::Stream {
            world,
            camera,
            travel: Some(travel),
            trace,
            direction,
            waiting,
            last_presented,
            hud,
            inventory_reader,
            map_ui,
            ..
        } = &mut self.content
        else {
            return Err("World transition is unavailable".into());
        };
        let size = view.live_viewport(last_presented.as_ref());
        let offset = match &mode {
            LocationMode::Save { state, .. } if !self.settings.follow => state.camera_offset,
            _ => None,
        };
        let saved_scripts = match &mode {
            LocationMode::Save { state, .. } => Some(&state.scripts),
            _ => None,
        };
        let (map, next, next_camera) = (travel.loader)(
            map_hint.unwrap_or(&travel.map),
            world,
            target,
            facing,
            size,
            hour,
            mode,
        )?;
        let wake = travel.wake.clone();
        let mut next = next
            .into_interactive(
                move || {
                    let _ = wake.send_event(());
                },
                *trace,
            )
            .map_err(|err| err.to_string())?;
        if placed {
            next.start_placed_player()?;
        } else {
            next.start_player()?;
        }
        let group = encounter
            .map(|e| {
                inventory_reader
                    .as_mut()
                    .ok_or("Missing encounter resources")?
                    .prepare_encounter(&next, world, e)
            })
            .transpose()?;
        if let Some(scripts) = saved_scripts {
            next.restore_script_state(scripts.clone());
        } else if fresh {
            travel.doors.clear();
        } else {
            travel
                .doors
                .insert(travel.map.clone(), world.take_door_states());
            if let Some(states) = travel.doors.remove(&map) {
                next.restore_door_states(states);
            }
            next.inherit_object_state(world);
            if teleporting {
                next.enter_teleport_tile(world);
            }
        }
        if let Some((group, encounter)) = group.zip(encounter) {
            group.enter(&mut next, encounter);
            if let Some(hour) = hour {
                next.set_game_hour(hour);
            }
        } else if let Some(map) = map_ui {
            map.forget_interruption();
        }
        eprintln!(
            "Entered {map} at {:?}, game hour {hour:?}",
            next.player_map_position()
                .map(|(tile, _)| tile)
                .unwrap_or(target.tile)
        );
        view.window.set_title(&format!("Arcanum-RS | {map} play"));
        view.developer_status = bypass.then(|| menu::developer_status("COLLISION OFF"));
        travel.map = map;
        if world.conversation().is_some()
            && let Some(audio) = &self.audio
        {
            audio.voice(None);
        }
        next.set_difficulty(self.settings.difficulty);
        if fresh {
            next.set_combat_mode(self.settings.combat_mode);
            self.clock = next.game_clock();
        }
        **world = next;
        world.close_written();
        if let Some(hud) = hud {
            hud.close_written();
            hud.dismiss_inventory(world);
            hud.show_rest(None);
            hud.close_journal();
            hud.close_sheet();
            hud.reset_character();
        }
        self.sounding_container = None;
        self.reset_audio |= restoring || fresh;
        *camera = next_camera;
        world.follow_player(Duration::ZERO, camera);
        if let Some(delta) = offset.filter(|d| *d != (0, 0)) {
            camera.pan(delta, size);
        }
        *last_presented = None;
        *waiting = false;
        *direction = (0, 0);
        self.navigation = Navigation::default();
        self.player_deadline = None;
        self.animation_deadline = None;
        view.window.request_redraw();
        self.reset_developer_location();
        if let Some(dev) = &mut self.developer {
            dev.event("map_loaded", None, serde_json::json!({"target":target}));
        }
        Ok(())
    }

    fn finish_world_interactions(&mut self, event_loop: &ActiveEventLoop) {
        let (
            Some(view),
            ViewContent::Stream {
                world,
                hud,
                inventory_reader,
                ..
            },
        ) = (&self.view, &mut self.content)
        else {
            return;
        };
        if !world.playing() {
            return;
        }
        let update =
            update_interactions(world, hud.as_deref_mut(), inventory_reader.as_deref_mut());
        if let Some(result) = update.inventory {
            if let Err(error) = result {
                eprintln!("Container: {error}");
                view.window.set_title(&format!("Arcanum-RS | {error}"));
            }
            view.window.request_redraw();
        }
        let Some((target, facing, arrival_eye)) = update.transition else {
            if update.world_map {
                self.open_map(event_loop, true);
            }
            return;
        };
        if let Err(error) = self.enter_location(target, facing, LocationMode::Teleport) {
            eprintln!("Cannot travel to {target:?}: {error}");
            if let Some(view) = &self.view {
                view.window
                    .set_title(&format!("Arcanum-RS | Travel unavailable: {error}"));
            }
            return;
        }
        let now = Instant::now();
        let elapsed = self.play_elapsed(now);
        if let ViewContent::Stream {
            world,
            inventory_reader,
            ..
        } = &mut self.content
        {
            if let Some(clock) = &mut self.clock {
                world.finish_script_journey(clock, target);
            }
            if let (Some(entry), Some(reader)) = (arrival_eye, inventory_reader) {
                reader.present_spell_arrival(world, entry, elapsed);
            }
        }
        self.sync_turn_clock(now);
        self.update_control_flow(event_loop);
    }

    fn start_map_walk(&mut self, points: &[(u32, u32)]) {
        let ViewContent::Stream {
            world,
            map_ui: Some(map),
            ..
        } = &mut self.content
        else {
            return;
        };
        if !map.is_open() || !map.allows_hud() {
            return;
        }
        match world.walk_waypoints(points, self.settings.run) {
            Ok(()) => self.dismiss_map(),
            Err(reason) => {
                eprintln!("Walking route: {reason}");
                map.walking_blocked();
                if let Some(view) = &self.view {
                    view.window.request_redraw();
                }
            }
        }
    }

    fn finish_travel(&mut self, event_loop: &ActiveEventLoop, arrival: Arrival) {
        let (map, tile, cancelled, checkpoint) = match arrival {
            Arrival::Hud(action) => return self.hud_action(action, event_loop),
            Arrival::Walk(points) => {
                self.start_map_walk(&points);
                self.update_control_flow(event_loop);
                return;
            }
            Arrival::Encounter(map, encounter) => {
                let facing = match &self.content {
                    ViewContent::Stream { world, .. } => world.player_facing().unwrap_or(4),
                    _ => return,
                };
                let result = self.enter_location(
                    Destination {
                        map: Some(map),
                        tile: encounter.tile,
                    },
                    facing,
                    LocationMode::Encounter(&encounter),
                );
                let elapsed = self.play_elapsed(Instant::now());
                if let ViewContent::Stream {
                    map_ui: Some(ui), ..
                } = &mut self.content
                {
                    if let Err(error) = result {
                        ui.travel_notice(&format!(
                            "Cannot enter encounter at {:?}: {error}",
                            encounter.tile
                        ));
                        return;
                    }
                    ui.interrupt_journey(elapsed + Duration::from_secs(4));
                }
                self.close_map(event_loop);
                return;
            }
            Arrival::Spell(map, tile) => {
                if let ViewContent::Stream { world, .. } = &mut self.content {
                    world.select_spell_destination(Destination {
                        map: Some(map),
                        tile,
                    })
                }
                self.close_map(event_loop);
                self.player_deadline = Some(Instant::now());
                self.update_control_flow(event_loop);
                return;
            }
            Arrival::Destination(map, tile) => (map, Some(tile), false, None),
            Arrival::Cancelled(map, tile, checkpoint) => (map, tile, true, checkpoint),
        };
        let facing = if let ViewContent::Stream { world, .. } = &mut self.content {
            world.cancel_player_route();
            world.player_facing().unwrap_or(4)
        } else {
            return;
        };
        let loaded = tile.map_or(Ok(()), |tile| {
            self.change_location(
                Destination {
                    map: Some(map),
                    tile,
                },
                facing,
            )
        });
        let hour = self
            .clock
            .as_ref()
            .map(|clock| clock.hour(self.game_elapsed(Instant::now())));
        if let ViewContent::Stream { world, .. } = &mut self.content
            && let Some(hour) = hour
        {
            world.set_game_hour(hour);
        }
        if let Err(error) = loaded {
            if let ViewContent::Stream {
                map_ui: Some(ui), ..
            } = &mut self.content
            {
                ui.travel_notice(&format!("Cannot arrive: {error}"));
            }
            if !cancelled {
                if let Some(view) = &self.view {
                    view.window.request_redraw();
                }
                self.update_control_flow(event_loop);
                return;
            }
            eprintln!(
                "Cancellation stopped at the departure location; the current route sector cannot be entered on foot."
            );
        } else if let Some(checkpoint) = checkpoint
            && let ViewContent::Stream {
                map_ui: Some(ui), ..
            } = &mut self.content
        {
            ui.restore_checkpoint(checkpoint);
        }
        self.close_map(event_loop);
    }

    fn pause_game(&mut self, event_loop: &ActiveEventLoop) {
        if let ViewContent::Stream { world, shift, .. } = &mut self.content {
            world.cancel_player_route();
            *shift = false;
        }
        if let ViewContent::Stream { hud: Some(hud), .. } = &mut self.content {
            hud.cancel_inventory_drag();
            hud.show_fate(false);
        }
        self.navigation = Navigation::default();
        self.player_deadline = None;
        self.animation_deadline = None;
        if let Some(audio) = &self.audio {
            audio.pause(true);
        }
        self.pause = Some((Menu::default(), Instant::now()));
        self.menu_action(MenuCommand::Stay, event_loop);
    }

    fn record_combat_mode(&mut self, mode: arcanum_rs::content::world::CombatMode) {
        self.settings.combat_mode = mode;
        if let Some(preferences) = &mut self.preferences {
            preferences.set("gameplay", "turn_based", mode.turn_based);
            preferences.set("gameplay", "fast_turn_based", mode.fast_turn_based);
        }
    }

    fn record_settings(&mut self, previous: Settings) {
        let current = self.settings;
        if current.audio != previous.audio
            && let Some(audio) = &self.audio
        {
            audio.volumes(current.audio);
        }
        if current.difficulty != previous.difficulty
            && let ViewContent::Stream { world, .. } = &mut self.content
        {
            world.set_difficulty(current.difficulty);
        }
        if let Some(preferences) = &mut self.preferences {
            if current.difficulty != previous.difficulty {
                let value = match current.difficulty {
                    arcanum_rs::content::Difficulty::Easy => "easy",
                    arcanum_rs::content::Difficulty::Normal => "normal",
                    arcanum_rs::content::Difficulty::Hard => "hard",
                };
                preferences.set("gameplay", "difficulty", value);
            }

            for (key, value, old) in [
                ("effects", current.audio.effects, previous.audio.effects),
                ("voice", current.audio.voice, previous.audio.voice),
                ("music", current.audio.music, previous.audio.music),
            ] {
                if value != old {
                    preferences.set("audio", key, i64::from(value));
                }
            }
            if current.follow != previous.follow {
                preferences.set("camera", "follow", current.follow);
            }
            if current.zoom != previous.zoom {
                preferences.set(
                    "camera",
                    "zoom",
                    toml::Value::try_from(current.zoom).unwrap(),
                );
            }
            if current.lighting != previous.lighting {
                preferences.set("display", "lighting", current.lighting);
            }
            if current.floating_combat_text != previous.floating_combat_text {
                preferences.set(
                    "display",
                    "floating_combat_text",
                    current.floating_combat_text,
                );
            }
            if current.shadows != previous.shadows {
                preferences.set("display", "shadows", current.shadows);
            }
            if current.run != previous.run {
                preferences.set("input", "run", current.run);
            }
        }
    }

    fn dismiss_inventory(&mut self, cancel_drag: bool) -> bool {
        let ViewContent::Stream {
            world,
            hud: Some(hud),
            inventory_reader: Some(reader),
            ..
        } = &mut self.content
        else {
            return false;
        };
        if cancel_drag && hud.cancel_inventory_drag() {
            return true;
        }
        if !hud.dismiss_inventory(world) {
            return false;
        }
        if world.in_dialogue_inventory() {
            reader.finish_trade(world);
        }
        true
    }

    fn hud_action(&mut self, action: hud::Action, event_loop: &ActiveEventLoop) {
        if action == hud::Action::Pause
            && (self.map_since.is_some()
                || matches!(&self.content, ViewContent::Stream {world,..} if world.in_dialogue_inventory()))
        {
            return;
        }
        self.dispatch_hud_action(action);
        if action == hud::Action::Pause {
            self.pause_game(event_loop);
        }
        self.update_control_flow(event_loop);
    }

    fn dispatch_hud_action(&mut self, action: hud::Action) {
        let closing_map = self.map_since.is_some() && action.primary();
        if self.map_since.is_some()
            && (!action.over_map()
                || !matches!(&self.content, ViewContent::Stream {map_ui: Some(map), ..} if map.allows_hud()))
        {
            return;
        }
        if action.over_map()
            && let ViewContent::Stream {
                world,
                hud: Some(hud),
                ..
            } = &self.content
            && (world.selecting_spell_destination()
                || world.selecting_spell_item()
                || hud.dragging_inventory()
                || hud.written_open()
                || world.in_dialogue_inventory() && action != hud::Action::ToggleInventory)
        {
            return;
        }
        if matches!(&self.content,ViewContent::Stream{world,..} if world.in_dialogue_inventory())
            && matches!(
                action,
                hud::Action::Pause
                    | hud::Action::OpenMap
                    | hud::Action::ToggleCharacter
                    | hud::Action::ToggleSchematics
                    | hud::Action::ToggleJournal
            )
        {
            return;
        }
        let previous = self.settings;
        let mut sound = Some(audio::UiSound::Button);
        if closing_map {
            self.dismiss_map();
        }
        if let ViewContent::Stream {
            world,
            hud: Some(hud),
            ..
        } = &mut self.content
        {
            if action.primary() && action != hud::Action::OpenMap {
                hud.leave_other_panels(action, world);
                self.navigation = Navigation::default();
            }
            if !matches!(
                action,
                hud::Action::ToggleFate
                    | hud::Action::Fate(_)
                    | hud::Action::EndTurn
                    | hud::Action::ToggleCombat
                    | hud::Action::UseSkill(_)
                    | hud::Action::Hotkey(_)
                    | hud::Action::CastSpell(_)
            ) {
                hud.show_fate(false);
            }
            if !matches!(
                action,
                hud::Action::ToggleSpells
                    | hud::Action::ToggleSkills
                    | hud::Action::SpellCollege(_)
                    | hud::Action::CastSpell(_)
                    | hud::Action::CastCantrip
                    | hud::Action::UseSkill(_)
            ) {
                hud.close_spells();
            }
            if !matches!(
                action,
                hud::Action::EndTurn
                    | hud::Action::ToggleFate
                    | hud::Action::Fate(_)
                    | hud::Action::Rest(_)
                    | hud::Action::ToggleRest
                    | hud::Action::ToggleCombat
                    | hud::Action::ToggleRun
                    | hud::Action::ResetZoom
                    | hud::Action::Hotkey(_)
                    | hud::Action::UseSkill(_)
            ) {
                world.cancel_ability();
            }
        }
        match action {
            hud::Action::ToggleFate | hud::Action::Fate(_) => {
                if let ViewContent::Stream {
                    world,
                    hud: Some(hud),
                    ..
                } = &mut self.content
                    && !hud.sheet_open()
                    && !hud.inventory_open()
                    && !hud.journal_open()
                    && !hud.written_open()
                    && !hud.rest_open()
                    && world.conversation().is_none()
                {
                    match action {
                        hud::Action::ToggleFate => hud.show_fate(
                            !hud.fate_open && world.character_statistics().current_health > 0,
                        ),
                        hud::Action::Fate(f) if hud.fate_open => {
                            if let Err(message) = world.set_fate(f, !f.active(world.fate_flags())) {
                                world.ability_feedback(message.into());
                            }
                            hud.refresh_player_hud(world);
                        }
                        _ => (),
                    }
                }
            }
            hud::Action::ToggleRest | hud::Action::Rest(_) => {
                let elapsed = self.play_elapsed(Instant::now());
                if let ViewContent::Stream {
                    hud: Some(hud),
                    world,
                    inventory_reader: Some(reader),
                    ..
                } = &mut self.content
                {
                    if let hud::Action::Rest(option) = action {
                        if let Some(mode) = hud.rest_mode()
                            && let Err(e) = reader.begin_rest(world, mode, option, elapsed)
                        {
                            world.rest_feedback(e)
                        }
                        hud.show_rest(None);
                    } else if hud.rest_open() {
                        hud.show_rest(None);
                    } else if world.rest_deadline().is_none() {
                        match reader.rest_mode(world, false) {
                            Ok(mode) => {
                                hud.dismiss_inventory(world);
                                hud.show_rest(Some(mode));
                                world.cancel_player_route();
                            }
                            Err(e) => world.rest_feedback(e),
                        }
                    }
                    self.navigation = Navigation::default();
                }
            }
            hud::Action::ToggleSpells
            | hud::Action::ToggleSkills
            | hud::Action::UseSkill(_)
            | hud::Action::Hotkey(_)
            | hud::Action::CastCantrip
            | hud::Action::CastSpell(_)
            | hud::Action::SpellCollege(_) => {
                if let ViewContent::Stream {
                    world,
                    hud: Some(hud),
                    inventory_reader,
                    shift,
                    ..
                } = &mut self.content
                {
                    if action == hud::Action::ToggleSpells {
                        hud.toggle_spells();
                    } else if action == hud::Action::ToggleSkills {
                        hud.toggle_skills();
                    } else if let hud::Action::SpellCollege(i) = action {
                        hud.choose_college(i);
                    } else {
                        let Some(reader) = inventory_reader.as_mut() else {
                            return;
                        };
                        let result = match action {
                            hud::Action::Hotkey(n) => reader.activate_hotkey(world, n, *shift),
                            hud::Action::UseSkill(id) => reader.activate_skill(world, id),
                            hud::Action::CastSpell(id) => {
                                world.select_spell(id);
                                Ok(())
                            }
                            _ => {
                                world.select_spell(1);
                                Ok(())
                            }
                        };
                        if let Err(e) = result {
                            world.ability_feedback(e);
                        }
                        if let Err(e) = hud.prepare_ability_inventory(reader, world) {
                            world.cancel_ability();
                            world.ability_feedback(e);
                        }
                        self.player_deadline = Some(Instant::now());
                    }
                }
            }
            act @ (hud::Action::PartyShow
            | hud::Action::PartyHide
            | hud::Action::PartyPrevious
            | hud::Action::PartyNext) => {
                if let ViewContent::Stream { hud: Some(hud), .. } = &mut self.content {
                    hud.navigate_party(act);
                }
            }
            hud::Action::PartySlot(slot) => {
                if let ViewContent::Stream {
                    hud: Some(hud),
                    world,
                    ..
                } = &mut self.content
                    && let Some(id) = hud.party_actor(slot)
                {
                    world.select_party_actor(id, self.settings.run);
                    self.player_deadline = Some(Instant::now());
                }
            }
            hud::Action::PartyCommand(command) => {
                if let ViewContent::Stream {
                    hud: Some(hud),
                    world,
                    inventory_reader: Some(reader),
                    ..
                } = &mut self.content
                    && let Some(key) = hud.close_party_menu()
                {
                    if command == 7 {
                        hud.open_follower_sheet(world, key);
                    } else if let Err(e) = reader.issue_follower_order(world, &key, command) {
                        world.rest_feedback(e);
                    }
                    self.player_deadline = Some(Instant::now());
                }
            }
            hud::Action::DismissSpell(slot) => {
                let elapsed = self.play_elapsed(Instant::now());
                if let ViewContent::Stream {
                    world,
                    inventory_reader: Some(reader),
                    ..
                } = &mut self.content
                {
                    reader.dismiss_spell(world, slot, elapsed);
                }
            }
            hud::Action::ToggleRun => self.settings.run = !self.settings.run,
            hud::Action::ResetZoom => self.settings.zoom = Zoom::One,
            hud::Action::OpenMap if closing_map => {}
            hud::Action::OpenMap => self.show_map(false),
            hud::Action::ToggleCharacter
            | hud::Action::ToggleSchematics
            | hud::Action::Sheet(_) => {
                sound = None;
                if let ViewContent::Stream {
                    world,
                    hud: Some(hud),
                    inventory_reader: Some(reader),
                    ..
                } = &mut self.content
                {
                    sound = hud.sheet_action(action, world, reader);
                    world.cancel_player_route();
                    self.player_deadline = None;
                    self.navigation = Navigation::default();
                }
            }
            hud::Action::ToggleJournal => {
                sound = None;
                if let ViewContent::Stream {
                    world,
                    hud: Some(hud),
                    shift,
                    ..
                } = &mut self.content
                    && hud.has_journal()
                {
                    sound = hud.toggle_journal(world);
                    world.cancel_player_route();
                    self.player_deadline = None;
                    self.navigation = Navigation::default();
                    *shift = false;
                }
            }
            hud::Action::JournalQuests
            | hud::Action::JournalRumors
            | hud::Action::JournalReputations
            | hud::Action::JournalBlessings
            | hud::Action::JournalBackground
            | hud::Action::JournalKeys => {
                sound = None;
                if let ViewContent::Stream { hud: Some(hud), .. } = &mut self.content {
                    sound = hud.select_journal(action);
                }
            }
            hud::Action::JournalPrevious | hud::Action::JournalNext => {
                sound = None;
                if let ViewContent::Stream { hud: Some(hud), .. } = &mut self.content {
                    sound = hud.turn_journal(action == hud::Action::JournalPrevious);
                }
            }
            hud::Action::WrittenPrevious | hud::Action::WrittenNext | hud::Action::WrittenClose => {
                sound = None;
                if let ViewContent::Stream {
                    world,
                    hud: Some(hud),
                    ..
                } = &mut self.content
                {
                    sound = if action == hud::Action::WrittenClose {
                        world.close_written();
                        hud.close_written()
                    } else {
                        hud.turn_written(action)
                    };
                }
            }
            hud::Action::EndTurn => {
                if let ViewContent::Stream { world, .. } = &mut self.content {
                    world.end_combat_turn();
                }
            }
            hud::Action::ToggleCombat => {
                if let ViewContent::Stream { world, .. } = &mut self.content {
                    world.toggle_combat();
                }
            }
            hud::Action::ToggleInventory => {
                if !self.dismiss_inventory(false)
                    && let ViewContent::Stream {
                        world,
                        hud: Some(hud),
                        inventory_reader: Some(reader),
                        ..
                    } = &mut self.content
                    && let Err(error) = hud.open_inventory(reader, world, None)
                {
                    eprintln!("Inventory: {error}");
                }
            }
            hud::Action::InventoryTakeAll
            | hud::Action::NpcInventory
            | hud::Action::NpcEquipment
            | hud::Action::InventoryArrange
            | hud::Action::Quantity(_) => {
                if let ViewContent::Stream {
                    hud: Some(hud),
                    inventory_reader: Some(reader),
                    world,
                    ..
                } = &mut self.content
                {
                    hud.inventory_action(reader, world, action);
                }
            }
            hud::Action::InventoryScrollUp | hud::Action::InventoryScrollDown => {
                if let ViewContent::Stream { hud: Some(hud), .. } = &mut self.content {
                    let step = if action == hud::Action::InventoryScrollUp {
                        -1
                    } else {
                        1
                    };
                    hud.scroll_inventory(None, step);
                    hud.hover(self.cursor);
                }
            }
            _ => {}
        }
        if let Some(audio) = &self.audio {
            audio.ui_effect(sound);
        }
        if let Some(view) = &self.view {
            view.window.request_redraw();
        }
        self.record_settings(previous);
    }

    fn menu_action(&mut self, command: MenuCommand, event_loop: &ActiveEventLoop) {
        match command {
            MenuCommand::BackToIdentity
            | MenuCommand::EnterGame
            | MenuCommand::Credits
            | MenuCommand::Intro
            | MenuCommand::Preview
            | MenuCommand::Allocate
            | MenuCommand::Shop
            | MenuCommand::BackToAllocation
            | MenuCommand::Start
            | MenuCommand::ReturnMain
            | MenuCommand::LastSave => {
                if let Err(error) = self.creation_action(command, event_loop) {
                    eprintln!("New game: {error}");
                    if let Some((m, _)) = &mut self.pause {
                        m.message = Some(error);
                    }
                }
            }
            MenuCommand::Continue => {
                self.restore_gameplay_hud();
                if let Some((_, paused)) = self.pause.take() {
                    let pause = paused.elapsed();
                    self.paused_for += pause;
                    self.clock_paused_for += pause;
                    if let Some(audio) = &self.audio {
                        audio.pause(false);
                    }
                }
                if matches!(&self.content, ViewContent::Stream { world, .. } if world.player_moving())
                {
                    self.player_deadline = Some(Instant::now());
                }
            }
            MenuCommand::Quit => event_loop.exit(),
            MenuCommand::Save { id, name } => {
                let result = self
                    .save_game(id.as_deref(), name, false)
                    .map_err(Into::into);
                self.finish_operation(Operation::Save, result, event_loop);
            }
            MenuCommand::Load(id) => {
                let result = self.restore_game(&id, event_loop);
                self.finish_operation(Operation::Load, result, event_loop);
            }
            MenuCommand::Delete(id) => {
                let store = self.saves.as_ref().map_err(String::as_str);
                match store.and_then(|store| {
                    store.remove(&id).map_err(|error| {
                        eprintln!("Delete save: {error}");
                        "Unable to delete saved game"
                    })
                }) {
                    Ok(()) => {
                        if let Some(((menu, _), theme)) =
                            self.pause.as_mut().zip(self.pause_theme.as_ref())
                        {
                            menu.refresh(store, theme);
                        }
                        self.save_event("save_deleted", Some(&id), None);
                    }
                    Err(error) => self.menu_error(error.into()),
                }
            }
            MenuCommand::Stay => {}
        }
        if let Some(view) = &self.view {
            view.window.request_redraw();
        }
        self.update_control_flow(event_loop);
    }

    fn ui_scale(&self) -> u16 {
        match &self.content {
            ViewContent::Stream { hud: Some(hud), .. } => hud.scale(),
            _ => self.pause_scale,
        }
    }

    fn change_pause_scale(&mut self, delta: i32) {
        let scale = (i32::from(self.ui_scale()) + delta).clamp(50, 300) as u16;
        self.pause_scale = scale;
        if let ViewContent::Stream { hud, map_ui, .. } = &mut self.content {
            if let Some(hud) = hud {
                hud.set_scale(scale);
            }
            if let Some(map) = map_ui {
                map.set_scale(scale);
            }
        }
        if let Some(dev) = &mut self.developer {
            dev.set_configured_ui_scale(scale);
        }
        if let Some(preferences) = &mut self.preferences {
            preferences.set("ui", "scale", i64::from(scale));
        }
    }

    fn save_event(&mut self, kind: &str, slot: Option<&str>, error: Option<&str>) {
        if let Some(dev) = &mut self.developer {
            dev.event(kind, None, serde_json::json!({"slot":slot,"error":error}));
        }
    }

    fn menu_error(&mut self, error: String) {
        self.save_event("save_operation_failed", None, Some(&error));
        if let Some((menu, _)) = &mut self.pause {
            menu.message = Some(error);
        } else {
            self.save_feedback(&error);
        }
    }

    fn finish_operation(
        &mut self,
        operation: Operation,
        result: Result<(), save::ReadError>,
        event_loop: &ActiveEventLoop,
    ) {
        let message = Classic::operation_message(self.pause_theme.as_deref(), operation, &result);
        match result {
            Ok(()) if self.pause.is_some() => self.menu_action(MenuCommand::Continue, event_loop),
            Ok(()) => {}
            Err(error) => {
                let reason = error.reason();
                self.save_event("save_operation_failed", None, Some(&reason));
                eprintln!("Save operation failed: {reason}");
                if let Some((menu, _)) = &mut self.pause {
                    menu.message = None;
                }
            }
        }
        self.save_feedback(&message);
    }

    fn save_feedback(&mut self, message: &str) {
        eprintln!("{message}");
        let rich =
            matches!(&self.content, ViewContent::Stream{hud:Some(hud),..} if hud.has_messages());
        if let Some((menu, _)) = &mut self.pause
            && (!rich || !menu.shows_slots())
        {
            menu.message = Some(message.into());
        }
        if let Some(view) = &mut self.view {
            view.save_status = Some(SaveStatus {
                message: Feedback::operation(message.to_owned()),
                fallback: (!rich).then(|| {
                    menu::developer_status(
                        &message
                            .to_ascii_uppercase()
                            .chars()
                            .take(80)
                            .collect::<String>(),
                    )
                }),
                until: Instant::now() + Duration::from_secs(3),
            });
            view.window.request_redraw();
        }
    }

    fn save_game(&mut self, id: Option<&str>, name: String, quick: bool) -> Result<(), String> {
        if name.trim().is_empty() {
            return Err("Enter a save name".into());
        }
        let store = self.saves.as_ref().map_err(Clone::clone)?;
        let now = Instant::now();
        let elapsed = self.play_elapsed(now);
        let clock = self
            .clock
            .as_ref()
            .ok_or("Game clock is unavailable")?
            .for_save(self.game_elapsed(now));
        let ViewContent::Stream {
            world,
            camera,
            map_ui,
            travel: Some(travel),
            ..
        } = &mut self.content
        else {
            return Err("No active gameplay session".into());
        };
        if world.player_is_dead() {
            return Err("Cannot save after player death".into());
        }
        if world.dialogue_payment_pending() {
            return Err("Finish the paid conversation before saving".into());
        }
        let (tile, _) = world
            .player_map_position()
            .ok_or("Wait for the current location to finish loading")?;
        let facing = world.player_facing().ok_or("Player is unavailable")?;
        let mut doors: BTreeMap<_, _> = travel
            .doors
            .iter()
            .map(|(map, doors)| (map.clone(), doors.for_save()))
            .collect();
        doors.insert(travel.map.clone(), world.door_states().for_save());
        let mut state = save::State {
            map: travel.map.clone(),
            camera_offset: world.camera_offset(camera, tile),
            tile,
            facing,
            clock,
            objects: world.save_objects(),
            scripts: world.script_state().clone(),
            doors,
            discovered: Default::default(),
            explored: Default::default(),
            town_notes: Default::default(),
            interrupted_travel: None,
        };
        let location = map_ui
            .as_ref()
            .and_then(|map| map.location_name(&travel.map))
            .unwrap_or(&travel.map)
            .to_owned();
        if let Some(map) = map_ui {
            map.save_discovery(&mut state, elapsed);
        }
        let view = self.view.as_mut().ok_or("World window is unavailable")?;
        let mut preview_camera = camera.clone();
        if self.settings.follow {
            world.follow_player(elapsed, &mut preview_camera);
        }
        let preview = view.renderer.save_preview(scene_draws(
            world,
            &preview_camera,
            save::PREVIEW_SIZE,
            elapsed,
            self.settings,
        ))?;
        let metadata = save::Metadata {
            name,
            location,
            hours: clock.0,
            saved_at_ms: 0,
        };
        if quick {
            store.quicksave(metadata, &state, &preview)?;
        } else {
            store.write(id, metadata, &state, &preview)?;
        }
        self.save_event("save_written", id.or(quick.then_some("auto")), None);
        Ok(())
    }

    fn restore_game(
        &mut self,
        id: &str,
        event_loop: &ActiveEventLoop,
    ) -> Result<(), save::ReadError> {
        let store = self.saves.as_ref().map_err(Clone::clone)?;
        let state = store.checked_load(id)?;
        if let ViewContent::Stream {
            map_ui: Some(map), ..
        } = &self.content
        {
            map.validate_discovery(&state)?;
        }
        let mut doors: BTreeMap<_, _> = state
            .doors
            .iter()
            .map(|(map, states)| Ok((map.clone(), DoorStates::from_save(states)?)))
            .collect::<Result<_, String>>()?;
        let active_doors = doors.remove(&state.map).unwrap_or_default();
        self.enter_location(
            Destination {
                map: None,
                tile: state.tile,
            },
            state.facing,
            LocationMode::Save {
                state: &state,
                doors: Box::new(active_doors),
            },
        )?;

        let clock_start = self
            .pause
            .as_ref()
            .map_or_else(Instant::now, |(_, paused)| *paused);
        self.clock_paused_for = clock_start.saturating_duration_since(self.epoch);
        self.turn_clock = None;
        self.clock = Some(Clock::from_save(state.clock));
        self.sync_turn_clock(clock_start);
        if self.map_since.is_some() {
            self.close_map(event_loop);
        }
        let elapsed = self.play_elapsed(Instant::now());
        if let ViewContent::Stream {
            travel: Some(travel),
            map_ui,
            ..
        } = &mut self.content
        {
            travel.doors = doors;
            if let Some(map) = map_ui {
                map.restore_discovery(state, elapsed);
            }
        }
        self.save_event("save_loaded", Some(id), None);
        self.update_control_flow(event_loop);
        Ok(())
    }

    fn quick_save_or_load(&mut self, key: &NamedKey, event_loop: &ActiveEventLoop) {
        if *key == NamedKey::F7 {
            if self.map_since.is_some() {
                if let ViewContent::Stream {
                    map_ui: Some(map), ..
                } = &mut self.content
                    && let Some(arrival) = map.stop_journey(true)
                {
                    self.finish_travel(event_loop, arrival);
                } else {
                    self.close_map(event_loop);
                }
            }
            let result = self
                .save_game(None, "Auto-Save".into(), true)
                .map_err(Into::into);
            self.finish_operation(Operation::Save, result, event_loop);
        } else {
            let result = self
                .saves
                .as_ref()
                .map_err(Clone::clone)
                .and_then(save::Store::recent)
                .map_err(Into::into)
                .and_then(|id| self.restore_game(&id, event_loop));
            self.finish_operation(Operation::Load, result, event_loop);
        }
        self.update_control_flow(event_loop);
    }

    fn pause_event(&mut self, event_loop: &ActiveEventLoop, event: &WindowEvent) -> bool {
        let scale = self.ui_scale();
        let Some(((menu, _), theme)) = self.pause.as_mut().zip(self.pause_theme.as_ref()) else {
            return false;
        };
        let view = self
            .view
            .as_ref()
            .expect("pause input has an active window");
        let size = view.window.inner_size();
        let physical = [size.width, size.height];
        let previous = self.settings;
        let mut edited = previous;
        if menu.front.is_none()
            && let ViewContent::Stream { world, .. } = &self.content
        {
            edited.combat_mode = world.combat_mode();
        }
        let displayed_mode = edited.combat_mode;
        let store = self.saves.as_ref().map_err(String::as_str);
        if let WindowEvent::KeyboardInput { event, .. } = event
            && event.state.is_pressed()
            && let Key::Character(key) = &event.logical_key
            && matches!(key.as_str(), "[" | "]")
        {
            self.change_pause_scale(if key == "[" { -25 } else { 25 });
            self.menu_action(MenuCommand::Stay, event_loop);
            return true;
        }
        let mut options_done = false;
        let command = if let Some(options) = &mut menu.options {
            match event {
                WindowEvent::KeyboardInput { event, .. }
                    if event.state.is_pressed() && !event.repeat =>
                {
                    options_done = options.key(&event.logical_key);
                }
                WindowEvent::CursorMoved { .. } | WindowEvent::CursorLeft { .. } => {
                    if !options.hover(self.cursor, physical, scale, theme, &mut edited) {
                        return true;
                    }
                }
                WindowEvent::Focused(false) => {
                    options.cancel_pointer();
                }
                WindowEvent::MouseInput {
                    state,
                    button: MouseButton::Left,
                    ..
                } => {
                    let (done, effect) = options.mouse(
                        state.is_pressed(),
                        self.cursor,
                        physical,
                        scale,
                        theme,
                        &mut edited,
                    );
                    options_done = done;
                    if let Some(id) = effect
                        && let Some(audio) = &self.audio
                    {
                        audio.effect(id, false);
                    }
                }
                WindowEvent::MouseInput { .. }
                | WindowEvent::KeyboardInput { .. }
                | WindowEvent::MouseWheel { .. } => return true,
                _ => return false,
            }
            if options_done {
                menu.options = None;
            }
            MenuCommand::Stay
        } else {
            match event {
                WindowEvent::KeyboardInput { event, .. } if event.state.is_pressed() => {
                    if event.repeat && !menu.editing() {
                        return true;
                    }
                    menu.key(
                        &event.logical_key,
                        self.audio.as_ref(),
                        event.text.as_deref(),
                        theme,
                        store,
                    )
                }
                WindowEvent::CursorMoved { .. } | WindowEvent::CursorLeft { .. } => {
                    if menu.hover(self.cursor, physical, scale, theme, self.audio.as_ref()) {
                        view.window.request_redraw();
                    }
                    return true;
                }
                WindowEvent::MouseInput {
                    state,
                    button: MouseButton::Left,
                    ..
                } => {
                    menu.hover(self.cursor, physical, scale, theme, self.audio.as_ref());
                    menu.pointer_sound(
                        if state.is_pressed() {
                            audio::ButtonEvent::Down
                        } else {
                            audio::ButtonEvent::Up
                        },
                        self.audio.as_ref(),
                    );
                    menu.mouse(
                        state.is_pressed(),
                        (self.cursor, physical, scale),
                        theme,
                        store,
                    )
                }
                WindowEvent::MouseWheel { delta, .. } => {
                    let y = match delta {
                        MouseScrollDelta::LineDelta(_, y) => f64::from(*y),
                        MouseScrollDelta::PixelDelta(point) => point.y,
                    };
                    menu.scroll(
                        if y > 0. {
                            -1
                        } else if y < 0. {
                            1
                        } else {
                            0
                        },
                        theme,
                    );
                    MenuCommand::Stay
                }
                WindowEvent::KeyboardInput { .. }
                | WindowEvent::MouseInput { .. }
                | WindowEvent::ModifiersChanged(_) => return true,
                _ => return false,
            }
        };
        self.settings = Settings {
            combat_mode: previous.combat_mode,
            ..edited
        };
        if edited.combat_mode != displayed_mode
            && let ViewContent::Stream { world, .. } = &mut self.content
            && world.set_combat_mode(edited.combat_mode)
        {
            self.record_combat_mode(edited.combat_mode);
        }
        self.record_settings(previous);
        if options_done
            && let Some(preferences) = &mut self.preferences
            && let Err(error) = preferences.flush()
        {
            let error = format!(
                "Cannot save preferences to {}: {error}",
                preferences.path().display()
            );
            eprintln!("{error}");
            self.menu_error(error);
        }
        self.menu_action(command, event_loop);
        true
    }

    fn open_map(&mut self, event_loop: &ActiveEventLoop, world_page: bool) {
        self.show_map(world_page);
        self.update_control_flow(event_loop);
    }

    fn show_map(&mut self, world_page: bool) {
        if self.map_since.is_some() {
            return;
        }
        let elapsed = self.play_elapsed(Instant::now());
        if let ViewContent::Stream {
            map_ui,
            hud,
            shift,
            world,
            trace,
            travel,
            ..
        } = &mut self.content
        {
            let Some(map) = map_ui else {
                if world.selecting_spell_destination() {
                    world.reject_selected_spell("The world map is unavailable");
                }
                return;
            };
            if let Some(message) = map.encounter_feedback(elapsed, world.combat_blocks_travel()) {
                if world.selecting_spell_destination() {
                    world.reject_selected_spell(&message);
                } else {
                    world.ability_feedback(message);
                }
                if let Some(view) = &self.view {
                    view.window.request_redraw();
                }
                return;
            }
            if let Some((tile, town)) = world.player_map_position() {
                if let Some(travel) = travel {
                    map.observe_world(&travel.map, tile, town, world);
                }
                if *trace {
                    eprintln!("Map player tile {tile:?}, town map {town}");
                }
            }
            if let Some(hud) = hud {
                hud.leave_other_panels(hud::Action::OpenMap, world);
                hud.show_fate(false);
                hud.close_spells();
            }
            map.open(hud.as_ref().map(|hud| hud.scale()), world_page);
            if world.selecting_spell_destination()
                && let Err(e) = map.select_teleport()
            {
                world.reject_selected_spell(&e);
                map.close();
                return;
            }
            *shift = false;
            self.map_since = Some(Instant::now());
            self.navigation = Navigation::default();
            self.player_deadline = None;
            self.animation_deadline = None;
            if let Some(view) = &mut self.view {
                view.map_inset = None;
                view.window.request_redraw();
            }
        }
    }

    fn close_map(&mut self, event_loop: &ActiveEventLoop) {
        self.dismiss_map();
        self.update_control_flow(event_loop);
    }

    fn dismiss_map(&mut self) {
        if let ViewContent::Stream {
            map_ui: Some(map),
            world,
            hud,
            ..
        } = &mut self.content
        {
            map.close();
            self.navigation = Navigation::default();
            if world.selecting_spell_destination() {
                world.cancel_ability();
            }
            if let Some(hud) = hud {
                hud.cancel_press();
                hud.hover(None);
                hud.show_fate(false);
                hud.set_label(hud::Binding::InventoryHover, "");
                hud.clear_layout();
            }
            self.paused_for += self.map_since.take().expect("open map timestamp").elapsed();
            self.player_deadline = world.player_moving().then(Instant::now);
            if let Some(view) = &mut self.view {
                view.map_inset = None;
                view.window.request_redraw();
            }
        }
    }

    fn map_event(&mut self, loop_: &ActiveEventLoop, event: &WindowEvent) -> bool {
        let now = self.epoch.elapsed();
        let elapsed = self.play_elapsed(Instant::now());
        let settings = self.settings;
        let hours = self
            .clock
            .as_ref()
            .map(|clock| clock.game_second(self.game_elapsed(Instant::now())));
        let ViewContent::Stream {
            map_ui: Some(map),
            hud,
            shift,
            world,
            camera,
            last_presented,
            waiting,
            wait_for_pointer,
            ..
        } = &mut self.content
        else {
            return false;
        };
        if !map.is_open() {
            return false;
        }
        if map.allows_hud()
            && let WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } = event
            && event.state.is_pressed()
            && !event.repeat
            && let Some(action) = hud
                .as_ref()
                .and_then(|h| h.primary_shortcut(&event.logical_key, *shift))
        {
            self.hud_action(action, loop_);
            return true;
        }
        let view = self.view.as_mut().unwrap();
        let mut arrival = None;
        let mut button_sound = false;
        match event {
            WindowEvent::RedrawRequested => {
                let size = view.window.inner_size();
                if size.width > 0 && size.height > 0 {
                    let viewport = (size.width, size.height);
                    let camera = last_presented.as_ref().map_or(&*camera, |v| &v.camera);
                    let settings = match last_presented.as_ref() {
                        Some(v) if v.surface == viewport => Settings {
                            zoom: v.zoom,
                            ..settings
                        },
                        _ => settings.for_surface(viewport),
                    };
                    let zoom = settings.zoom;
                    // A resize can change the required background while the
                    // atlas is open. Keep its own pan and scale independent.
                    let changed = last_presented
                        .as_ref()
                        .is_none_or(|v| v.surface != viewport);
                    if changed {
                        // A pending collision preview owns the worker until
                        // resolve_plot requests a redraw.
                        if map.plot_pending() {
                            return true;
                        }
                        match world.prepare_view(camera, viewport, zoom, (0, 0)) {
                            Ok(plan) if plan.ready => *waiting = false,
                            Ok(_) => {
                                *waiting = true;
                                return true;
                            }
                            Err(error) => {
                                self.fail(loop_, error);
                                return true;
                            }
                        }
                    }
                    let band = hud.as_deref_mut().map(|hud| {
                        if let Some(hours) = hours {
                            hud.set_game_time(hours);
                        }
                        hud.layout_with_panel(viewport, map.panel_size())
                    });
                    let map = map.prepare(viewport, self.cursor, band, hud.as_deref_mut());
                    if let Some([w, h]) = map.lens_size()
                        && let Some((rect, _)) = map.bounds(hud::Binding::PlayerLens)
                    {
                        if view.map_inset.as_ref().is_none_or(|asset| {
                            (asset.decoded.frame.width, asset.decoded.frame.height)
                                != (rect.w, rect.h)
                        }) {
                            let asset = hud::generated_frame(
                                "map-player-inset",
                                SpriteFrame {
                                    width: rect.w,
                                    height: rect.h,
                                    hotspot: (0, 0),
                                    offset: (0, 0),
                                    pixels: Vec::new(),
                                },
                            );
                            let source = (w * 2, h * 2);
                            let scale = (rect.w as f32 / source.0 as f32)
                                .min(rect.h as f32 / source.1 as f32);
                            let scene = scene_draws(world, camera, source, elapsed, settings);
                            if let Err(error) = view.renderer.render_inset(
                                &asset,
                                scale,
                                stream_background(true),
                                scene,
                            ) {
                                self.fail(loop_, error);
                                return true;
                            }
                            view.map_inset = Some(asset);
                        }
                        map.set_lens_asset(
                            hud::Binding::PlayerLens,
                            Arc::clone(view.map_inset.as_ref().unwrap()),
                        );
                    }
                    let scene =
                        scene_draws(world, camera, logical_size(size, zoom), elapsed, settings);
                    if let Err(error) = view.redraw_map(size, zoom, scene, map, hud.as_deref()) {
                        self.fail(loop_, error);
                    } else if changed {
                        *wait_for_pointer = true;
                        *last_presented = Some(PresentedView {
                            camera: camera.clone(),
                            surface: viewport,
                            zoom,
                            elapsed,
                        });
                    }
                }
                return true;
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x >= 0. && position.y >= 0.)
                    .then_some((position.x as u32, position.y as u32));
                if let Some(hud) = hud {
                    hud.hover(self.cursor.filter(|_| map.allows_hud()));
                }
                map.cursor(
                    self.cursor
                        .filter(|&p| hud.as_ref().is_none_or(|h| h.hit(p) == hud::Hit::World)),
                );
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                map.cancel_pointer(hud.as_deref_mut());
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                (arrival, button_sound) = map.pointer_button(
                    hud.as_deref_mut(),
                    self.cursor,
                    state.is_pressed(),
                    now,
                    world,
                );
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Right,
                ..
            } => {
                let point = self
                    .cursor
                    .filter(|&p| hud.as_ref().is_none_or(|h| h.hit(p) == hud::Hit::World));
                arrival = map.right_button(point, state.is_pressed());
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let delta = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(*y),
                    MouseScrollDelta::PixelDelta(p) => p.y,
                };
                map.zoom(i32::from(delta > 0.) - i32::from(delta < 0.));
            }
            WindowEvent::ModifiersChanged(modifiers) => *shift = modifiers.state().shift_key(),
            WindowEvent::Focused(false) => {
                self.cursor = None;
                map.cancel_pointer(hud.as_deref_mut());
                self.navigation = Navigation::default();
                *shift = false;
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if self
                .navigation
                .capture_pan_key(&event.logical_key, event.state.is_pressed()) =>
            {
                if map.pan_keyboard(&mut self.navigation, Instant::now(), settings, *shift) {
                    view.window.request_redraw();
                }
                self.update_control_flow(loop_);
                return true;
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state.is_pressed() => match &event.logical_key {
                Key::Named(NamedKey::Escape) if !event.repeat => {
                    if let Some(arrival) = map.stop_journey(false) {
                        self.finish_travel(loop_, arrival);
                    } else {
                        self.close_map(loop_);
                    }
                    return true;
                }
                Key::Character(key) if key.eq_ignore_ascii_case("m") && !event.repeat => {
                    if let Some(arrival) = map.stop_journey(false) {
                        self.finish_travel(loop_, arrival);
                    } else {
                        self.close_map(loop_);
                    }
                    return true;
                }
                Key::Character(key) if key.eq_ignore_ascii_case("z") && !event.repeat => {
                    map.toggle_overview(*shift);
                }
                Key::Named(NamedKey::Home) => {
                    map.home();
                    button_sound = true;
                }
                Key::Named(NamedKey::Tab) => map.focus(*shift),
                Key::Named(NamedKey::Enter | NamedKey::Space) if !event.repeat => {
                    (arrival, button_sound) = map.activate_focus(now);
                }
                Key::Character(key) if key == "[" || key == "]" => {
                    let previous = map.scale();
                    let scale = map.adjust_scale(if key == "[" { -25 } else { 25 });
                    if scale != previous
                        && let Some(preferences) = &mut self.preferences
                    {
                        preferences.set("ui", "scale", i64::from(scale));
                    }
                    if let Some(hud) = hud {
                        hud.set_scale(scale);
                    }
                }
                _ => return true,
            },
            WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. } => return true,
            WindowEvent::CloseRequested | WindowEvent::Destroyed => return false,
            WindowEvent::Occluded(occluded) => {
                view.occluded = *occluded;
                if *occluded {
                    return true;
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {}
            _ => return true,
        }
        if button_sound && let Some(audio) = &self.audio {
            audio.ui_effect(Some(audio::UiSound::Button));
        }
        if let Some(arrival) = arrival {
            self.finish_travel(loop_, arrival);
        } else {
            view.window.request_redraw();
            self.update_control_flow(loop_);
        }
        true
    }

    fn update_control_flow(&self, event_loop: &ActiveEventLoop) {
        if self.view.is_none() {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        let real_now = Instant::now();
        if let Some(death) = &self.death
            && !death.world_active()
        {
            event_loop.set_control_flow(ControlFlow::WaitUntil(death.next_tick(real_now)));
            return;
        }
        if let Some(movie) = &self.movie {
            event_loop.set_control_flow(ControlFlow::WaitUntil(real_now + movie.next_tick()));
            return;
        }
        if let Some(fade) = &self.fade {
            event_loop.set_control_flow(ControlFlow::WaitUntil(fade.next_tick(real_now)));
            return;
        }
        let clock = self
            .clock
            .as_ref()
            .filter(|_| self.pause.is_none() && self.turn_clock.is_none())
            .map(|clock| {
                let elapsed = self.game_elapsed(real_now);
                let second = clock.game_second(elapsed);
                let show_seconds = self.view.as_ref().is_some_and(|view| !view.occluded)
                    && matches!(&self.content, ViewContent::Stream { hud: Some(hud), .. }
                        if hud.visible_clock_label().is_some());
                let interval = if show_seconds {
                    clock.until_second(second.saturating_add(1), elapsed)
                } else {
                    clock.until_minute(second / 60 + 1, elapsed)
                };
                real_now + interval
            });
        let travel = match &self.content {
            ViewContent::Stream {
                map_ui: Some(map), ..
            } if map.is_open() => map
                .travel_deadline()
                .map(|time| self.epoch + time)
                .into_iter()
                .chain(map.pad_deadline())
                .min(),
            _ => None,
        };
        let stock = match (&self.content, &self.clock) {
            (
                ViewContent::Stream {
                    world,
                    inventory_reader: Some(_),
                    ..
                },
                Some(clock),
            ) if self.pause.is_none() && self.map_since.is_none() && self.turn_clock.is_none() => {
                world.next_stock_minute().map(|minute| {
                    real_now + clock.until_minute(minute, self.game_elapsed(real_now))
                })
            }
            _ => None,
        };
        let ability_deadline = match (&self.clock, &self.content) {
            (Some(clock), ViewContent::Stream { world, .. })
                if self.pause.is_none()
                    && self.map_since.is_none()
                    && self.turn_clock.is_none() =>
            {
                world
                    .next_ability_second()
                    .map(|due| real_now + clock.until_second(due, self.game_elapsed(real_now)))
            }
            _ => None,
        };
        let combat_deadline = match &self.content {
            ViewContent::Stream {
                world,
                waiting: false,
                inventory_reader: Some(_),
                ..
            } if self.pause.is_none()
                && self.map_since.is_none()
                && self.view.as_ref().is_some_and(|view| !view.occluded) =>
            {
                world
                    .combat_wait(self.play_elapsed(real_now))
                    .map(|d| real_now + d)
            }
            _ => None,
        };
        let rest = match &self.content {
            ViewContent::Stream { world, .. } if self.pause.is_none() => world
                .rest_deadline()
                .map(|d| real_now + d.saturating_sub(self.play_elapsed(real_now))),
            _ => None,
        };
        let next = self
            .animation_deadline
            .into_iter()
            .chain(self.death.as_ref().map(|d| d.next_tick(real_now)))
            .chain(rest)
            .chain(self.navigation.deadline())
            .chain(self.player_deadline)
            .chain(match &self.content {
                ViewContent::Stream { hud: Some(hud), .. }
                    if self.pause.is_none()
                        || self.creation_panel() == Some(classic_menu::Screen::Allocate) =>
                {
                    hud.hover_deadline()
                }
                _ => None,
            })
            .chain(match &self.content {
                ViewContent::Stream { hud: Some(hud), .. } => {
                    hud.cursor_delay().map(|d| real_now + d)
                }
                _ => None,
            })
            .chain(match &self.content {
                ViewContent::Stream {
                    world,
                    waiting: false,
                    ..
                } if self.pause.is_none()
                    && self.map_since.is_none()
                    && self.view.as_ref().is_some_and(|v| !v.occluded) =>
                {
                    world
                        .heartbeat_wait(self.play_elapsed(real_now))
                        .map(|d| real_now + d)
                }
                _ => None,
            })
            .chain(combat_deadline)
            .chain(clock)
            .chain(stock)
            .chain(ability_deadline)
            .chain(
                self.fade_restore()
                    .zip(self.clock.as_ref())
                    .filter(|_| {
                        self.turn_clock.is_none()
                            && self.pause.is_none()
                            && self.map_since.is_none()
                    })
                    .map(|(due, c)| real_now + c.until_second(due, self.game_elapsed(real_now))),
            )
            .chain(travel)
            .chain(
                self.view
                    .as_ref()
                    .and_then(|view| view.save_status.as_ref().map(|status| status.until)),
            )
            .min();
        event_loop.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn update_light_probe(world: &mut InteractiveWorld, key: &str, trace: bool) -> bool {
        if key == "s" {
            let Some(enabled) = world.toggle_shadows() else {
                return false;
            };
            if trace {
                eprintln!("Mobile shadows enabled: {enabled}");
            }
            return true;
        }
        if key == "3" {
            let start = Instant::now();
            let Some((eligible, changed)) = world.toggle_probe_shadow(0) else {
                return false;
            };
            if trace {
                eprintln!(
                    "Probe 0 directional shadow eligible: {eligible}, changed: {changed}, shadow update {:?}",
                    start.elapsed()
                );
            }
            return changed;
        }
        let (slot, motion) = match key {
            "i" => (0, Some((0, -1))),
            "k" => (0, Some((0, 1))),
            "j" => (0, Some((-1, 0))),
            "l" => (0, Some((1, 0))),
            "1" => (0, None),
            "2" => (1, None),
            _ => return false,
        };
        let Some(mut state) = world.dynamic_light(slot) else {
            return false;
        };
        if let Some((dx, dy)) = motion {
            let (Some(x), Some(y)) = (
                state.tile.0.checked_add_signed(dx),
                state.tile.1.checked_add_signed(dy),
            ) else {
                return false;
            };
            state.tile = (x, y);
        } else {
            state.active = !state.active;
        }
        let resources = trace.then(|| world.stats().cache);
        let start = Instant::now();
        let Ok(update) = world.set_dynamic_light(slot, state) else {
            return false;
        };
        if let Some(before) = resources {
            let after = world.stats().cache;
            eprintln!(
                "Dynamic light {slot} {state:?}: update {update:?}, main {:?}, sectors +{}, VFS +{}, decodes +{}",
                start.elapsed(),
                after.sector_reads - before.sector_reads,
                after.vfs_reads - before.vfs_reads,
                after.art.decodes - before.art.decodes
            );
        }
        update.receivers != 0 || update.shadow_changed
    }

    fn open(&self, event_loop: &ActiveEventLoop) -> Result<WindowSurface, String> {
        let attributes = Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(self.size)
            .with_fullscreen(self.fullscreen.then(|| Fullscreen::Borderless(None)));
        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .map_err(|error| format!("cannot create sprite window: {error}"))?,
        );
        let trace = matches!(&self.content, ViewContent::Stream { trace: true, .. });
        let capture = self
            .developer
            .as_ref()
            .is_some_and(Developer::capture_enabled);
        let renderer = gpu::WindowRenderer::new(Arc::clone(&window), trace, capture)?;
        Ok(WindowSurface {
            renderer,
            map_inset: None,
            inventory_inset: None,
            developer_status: None,
            save_status: None,
            last_frame_time: Duration::ZERO,
            frame_presented_at: None,
            last_frame_interval: None,
            submitted_frames: 0,
            bench_remaining: 0,
            window,
            occluded: false,
        })
    }

    fn fail(&mut self, event_loop: &ActiveEventLoop, error: String) {
        self.failure = Some(error);
        event_loop.exit();
    }
}

impl ApplicationHandler for Viewer<'_> {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if self.view.is_none() || !matches!(cause, StartCause::ResumeTimeReached { .. }) {
            return;
        }
        let now = Instant::now();
        self.observe_script_fade(event_loop, now);
        if self.fade.is_some() && self.movie.is_none() {
            self.tick_script_fade(event_loop, now);
            return;
        }
        if self.death.is_some() {
            self.tick_death(event_loop, now);
            if !self
                .death
                .as_ref()
                .is_some_and(death::Presentation::world_active)
            {
                return;
            }
        }
        if self.movie.is_some() {
            if let Some(view) = &self.view {
                view.window.request_redraw();
            }
            return;
        }
        if let Some(view) = &mut self.view
            && view
                .save_status
                .as_ref()
                .is_some_and(|status| status.current(now).is_none())
        {
            view.save_status = None;
            view.window.request_redraw();
            self.update_control_flow(event_loop);
        }
        if self.pause.is_some() {
            if self.creation_panel() == Some(classic_menu::Screen::Allocate)
                && let ViewContent::Stream { hud: Some(hud), .. } = &mut self.content
                && hud.settle_hover(now)
            {
                self.view.as_ref().unwrap().window.request_redraw();
                self.update_control_flow(event_loop);
            }
            return;
        }
        self.sync_turn_clock(now);
        let game_elapsed = self.game_elapsed(now);
        if self.map_since.is_some() {
            if let ViewContent::Stream {
                map_ui: Some(map),
                world,
                hud,
                inventory_reader,
                ..
            } = &mut self.content
            {
                let (steps, arrival) = map.advance_travel(
                    now.saturating_duration_since(self.epoch),
                    |terrain, tile, finished| {
                        let Some(clock) = self.clock.as_mut() else {
                            return Ok(None);
                        };
                        clock.advance_hours(1);
                        if finished {
                            return Ok(None);
                        }
                        inventory_reader
                            .as_mut()
                            .ok_or("Missing encounter resources")?
                            .travel_encounter(world, terrain, tile, clock.game_second(game_elapsed))
                    },
                );
                let mut redraw = steps > 0 || map.repeat_pad(now);
                if let Some(hud) = hud {
                    redraw |= hud.settle_hover(now);
                }
                if let Some(clock) = &mut self.clock {
                    if !map.travelling() && arrival.is_none() {
                        redraw |= world.set_game_hour(clock.hour(game_elapsed));
                    }
                    if let Some(hud) = hud {
                        redraw |= hud.set_game_time(clock.game_second(game_elapsed));
                    }
                }
                if let Some(arrival) = arrival {
                    self.finish_travel(event_loop, arrival);
                } else if redraw && let Some(view) = &self.view {
                    view.window.request_redraw();
                }
            }
            self.update_control_flow(event_loop);
            return;
        }
        let elapsed = self.play_elapsed(now);
        let mut open_spell_map = false;
        let mut redraw = self
            .animation_deadline
            .is_some_and(|deadline| now >= deadline);
        if redraw {
            self.animation_deadline = None;
        }
        if let Some(view) = &self.view {
            if let ViewContent::Stream {
                world,
                camera,
                direction,
                waiting,
                last_presented,
                hud,
                inventory_reader,
                travel,
                ..
            } = &mut self.content
            {
                if let Some(hud) = hud.as_mut() {
                    redraw |= hud.settle_hover(now);
                }
                if let Some(clock) = &mut self.clock {
                    let mut advance = false;
                    if let Some(due) = world.rest_deadline() {
                        if world.combat_blocks_travel() || world.conversation().is_some() {
                            world.finish_rest("interrupted");
                            redraw = true
                        } else if due <= elapsed {
                            clock.advance_hours(1);
                            advance = true
                        }
                    }
                    redraw |= world.set_game_hour(clock.hour(game_elapsed));
                    let second = clock.game_second(game_elapsed);
                    if let Some(reader) = inventory_reader.as_mut() {
                        redraw |= if let Some(campaign) = travel {
                            reader.tick_script_calls_with_doors(world, second, &mut campaign.doors)
                        } else {
                            reader.tick_script_calls(world, second)
                        };
                        if world.script_fade_pending() {
                            return self.observe_script_fade(event_loop, now);
                        }
                        redraw |= reader.tick_fuses(world, second, elapsed);
                        redraw |= reader.tick_magick(world, second, elapsed);
                    }
                    redraw |= world.update_ability_time(second);
                    world.set_quest_time(clock.hours(game_elapsed), clock.minute(game_elapsed));
                    if let Some(reader) = inventory_reader.as_mut() {
                        redraw |= reader.tick_wilderness_encounter(world, second);
                    }
                    if advance {
                        world.finish_rest_hour(clock.hour(game_elapsed), elapsed);
                        redraw = true;
                    }
                    if let Some(hud) = hud.as_mut() {
                        redraw |= hud.set_game_time(clock.game_second(game_elapsed));
                    }
                }
                if world.playing() {
                    if !hud.as_ref().is_some_and(|h| h.inventory_open()) {
                        world.close_container_access();
                    }
                    redraw |= world.advance_effects(elapsed);
                    if !*waiting
                        && !view.occluded
                        && let Some(reader) = inventory_reader.as_mut()
                    {
                        let talking = world.conversation().is_some();
                        redraw |= reader.tick_tile_scripts(world);
                        if world.script_fade_pending() {
                            return self.observe_script_fade(event_loop, now);
                        }
                        redraw |= reader.present_script_speech(world);
                        redraw |= reader.tick_heartbeats(
                            world,
                            elapsed,
                            view.live_viewport(last_presented.as_ref()),
                        );
                        if world.script_fade_pending() {
                            return self.observe_script_fade(event_loop, now);
                        }
                        if !talking && world.conversation().is_some() {
                            if let Some(hud) = hud.as_mut().filter(|h| h.supports_dialogue()) {
                                hud.show_rest(None);
                                hud.dismiss_inventory(world);
                                hud.cancel_press();
                                self.navigation = Navigation::default();
                                world.update_hover(None, (0, 0), camera, elapsed, None);
                            } else {
                                world.close_dialogue("theme_has_no_dialogue_components");
                            }
                        }
                        redraw |= reader.tick_combat(world, elapsed);
                        if world.script_fade_pending() {
                            return self.observe_script_fade(event_loop, now);
                        }
                        if world.player_moving() && self.player_deadline.is_none() {
                            self.player_deadline = Some(now)
                        }
                    }
                    if self.player_deadline.is_some_and(|deadline| now >= deadline) {
                        if !*waiting && !view.occluded {
                            let before = camera.position();
                            loop {
                                redraw |= world.advance_player(
                                    elapsed,
                                    self.settings.follow.then_some(&mut *camera),
                                );
                                if !inventory_reader.as_mut().is_some_and(|reader| {
                                    redraw |= reader.tick_tile_scripts(world);
                                    reader.continue_fast_player_route(world, elapsed)
                                }) {
                                    break;
                                }
                            }
                            let after = camera.position();
                            if before != after {
                                *direction = (after.0 - before.0, after.1 - before.1);
                            }
                        }
                        if let Some(reader) = inventory_reader.as_mut() {
                            redraw |= reader.resolve_targeted_action(world, elapsed);
                            open_spell_map = world.selecting_spell_destination();
                            redraw |= reader.read_scenery(world);
                        }
                        if let Some(reader) = inventory_reader.as_mut()
                            && let Some(result) = reader.start_npc_interaction(world)
                        {
                            match result {
                                Ok(()) if world.conversation().is_none() => {}
                                Ok(())
                                    if hud.as_ref().is_some_and(|hud| hud.supports_dialogue()) =>
                                {
                                    if let Some(hud) = hud.as_mut() {
                                        hud.dismiss_inventory(world);
                                        hud.cancel_press();
                                    }
                                    self.navigation = Navigation::default();
                                    world.update_hover(None, (0, 0), camera, elapsed, None);
                                }
                                Ok(()) => {
                                    world.close_dialogue("theme_has_no_dialogue_components");
                                    view.window.set_title(
                                        "Arcanum-RS | Selected UI has no dialogue components",
                                    );
                                }
                                Err(error) => {
                                    eprintln!("Dialogue: {error}");
                                    view.window.set_title(&format!("Arcanum-RS | {error}"));
                                }
                            }
                            redraw = true;
                        }
                        if world.take_bed_request()
                            && let (Some(hud), Some(reader)) =
                                (hud.as_mut(), inventory_reader.as_mut())
                        {
                            match reader.rest_mode(world, true) {
                                Ok(mode) => hud.show_rest(Some(mode)),
                                Err(e) => world.rest_feedback(e),
                            }
                            redraw = true;
                        }
                        if let Some(item) = world.take_pickup_request()
                            && let Some(reader) = inventory_reader
                        {
                            if let Err(error) = reader.pickup(world, &item) {
                                eprintln!("Pickup: {error}");
                                view.window.set_title(&format!("Arcanum-RS | {error}"));
                            }
                            redraw = true;
                        }
                        if let Some(message) = world.take_notice() {
                            eprintln!("{message}");
                            view.window.set_title(&format!("Arcanum-RS | {message}"));
                        }
                        self.player_deadline = (!view.occluded && world.player_moving())
                            .then(|| now + world.player_wait(elapsed).unwrap_or(CAMERA_TICK));
                    }
                }
            }
            if redraw {
                view.window.request_redraw();
            }
        }
        if open_spell_map {
            if self.death.is_none() {
                self.observe_player_death(event_loop);
            }
            if self.death.is_some() {
                return;
            }
            self.open_map(event_loop, false);
        }
        self.sync_turn_clock(now);
        self.update_control_flow(event_loop);
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, _: ()) {
        let paste = self.developer_paste();
        if let ViewContent::Stream {
            world,
            map_ui,
            waiting,
            ..
        } = &mut self.content
        {
            let received = world.receive();
            if received
                && let Some(map) = map_ui
                && map.resolve_plot(world)
                && let Some(view) = &self.view
            {
                view.window.request_redraw();
            }
            if let Some((id, accepted, duration)) = world.take_diagnostic_completion()
                && let Some(dev) = &mut self.developer
            {
                dev.event(
                    "sector_completed",
                    None,
                    serde_json::json!({
                        "sector":id,"accepted":accepted,"elapsed":duration,
                    }),
                );
            }
            if (received || paste)
                && (self.map_since.is_none() || *waiting)
                && let Some(view) = &self.view
            {
                view.window.request_redraw();
            }
        }
        self.pump_automation(event_loop);
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.observe_script_fade(event_loop, Instant::now());
        if self.movie.is_some() || self.fade.is_some() {
            return;
        }
        if self.death.is_none() {
            self.observe_player_death(event_loop);
        }
        if let Some(death) = &self.death {
            if death.world_active() {
                self.update_world_audio();
            }
            return;
        }
        // A dialogue reply, RPC command or movement tick can complete an
        // interaction. Consume its results before sleeping, even at rest.
        if self.pause.is_none() && self.map_since.is_none() {
            self.finish_world_interactions(event_loop);
        }
        if let (
            Some(view),
            ViewContent::Stream {
                world,
                hud,
                camera,
                direction,
                waiting,
                shift,
                explore,
                map_ui,
                ..
            },
        ) = (&self.view, &mut self.content)
            && (world.playing() || *explore)
        {
            let before = self.navigation.deadline();
            let size = view.window.inner_size();
            let modal = self.pause.is_some()
                || world.conversation().is_some()
                || view.occluded
                || !view.window.has_focus()
                || !view.supports_viewport(size.into())
                || self.developer.as_ref().is_some_and(Developer::console_open)
                || hud.as_ref().is_some_and(|h| {
                    h.inventory_open()
                        || h.sheet_open()
                        || h.journal_open()
                        || h.written_open()
                        || h.is_pressed()
                });
            if modal {
                self.navigation = Navigation::default();
            } else if let Some(map) = map_ui.as_mut().filter(|map| map.is_open()) {
                if map.pan_keyboard(&mut self.navigation, Instant::now(), self.settings, *shift) {
                    view.window.request_redraw();
                }
            } else if self.settings.follow {
                self.navigation = Navigation::default();
            } else {
                let cursor = self
                    .cursor
                    .filter(|_| world.playing() && self.settings.edge_scroll);
                let velocity = self.navigation.pan_velocity(
                    Navigation::edges(cursor, size),
                    self.settings.for_surface(size.into()),
                    *shift,
                );
                let delta = self.navigation.advance(Instant::now(), velocity, *waiting);
                if delta != (0, 0) && camera.pan(delta, size.into()) {
                    *direction = delta;
                    view.window.request_redraw();
                }
            }
            if before != self.navigation.deadline() {
                self.update_control_flow(event_loop);
            }
        }
        let cursor_time = self.epoch.elapsed();
        if let Some(view) = &self.view
            && let ViewContent::Stream {
                world,
                hud: Some(hud),
                inventory_reader,
                ..
            } = &mut self.content
        {
            let mode = hud.play_cursor_mode(
                world,
                self.cursor,
                self.pause.is_some() || self.map_since.is_some(),
            );
            let mode = hud.prepare_cursor(mode, inventory_reader.as_deref_mut());
            let delay = hud.cursor_delay();
            hud.update_cursor(&view.window, event_loop, mode, cursor_time);
            if delay != hud.cursor_delay() {
                self.update_control_flow(event_loop);
            }
        }
        // Map changes and native loads can make an existing deadline immediately due.
        let play = self.game_elapsed(Instant::now());
        if self.pause.is_none()
            && self.map_since.is_none()
            && let Some(clock) = &self.clock
            && let Some(view) = &self.view
            && let ViewContent::Stream {
                world,
                camera,
                inventory_reader: Some(reader),
                last_presented,
                ..
            } = &mut self.content
            && let Some(due) = world.next_stock_minute()
        {
            if clock.until_minute(due, play).is_zero() {
                world.set_quest_time(clock.hours(play), clock.minute(play));
                if reader.update_merchant_stock(
                    world,
                    camera.position(),
                    view.live_viewport(last_presented.as_ref()),
                ) {
                    view.window.request_redraw();
                }
            }
            self.update_control_flow(event_loop);
        }
        self.update_world_audio();
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.view.is_none() {
            match self.open(event_loop) {
                Ok(view) => {
                    view.window.request_redraw();
                    self.view = Some(view);
                    self.update_control_flow(event_loop);
                    if let Some(id) = self.load_slot.take()
                        && let Err(error) = self.restore_game(&id, event_loop)
                    {
                        self.fail(event_loop, error.reason());
                        return;
                    }
                    if std::mem::take(&mut self.startup_movie) {
                        if let Err(error) = self.prepare_creation_hud() {
                            self.fail(event_loop, error);
                            return;
                        }
                        self.play_sequence(
                            [
                                cinematic::Clip::Path("movies/SierraLogo.bik"),
                                cinematic::Clip::Path("movies/TroikaLogo.bik"),
                                cinematic::Clip::Number(8),
                            ]
                            .into(),
                            cinematic::Destination::Menu,
                            event_loop,
                        );
                    }
                }
                Err(error) => self.fail(event_loop, error),
            }
        }
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        self.navigation = Navigation::default();
        self.player_deadline = None;
        self.view = None;
        self.schedule_animation(event_loop, None);
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        // Destroy EGL/Vulkan presentation resources while winit's display
        // and event loop are still alive.
        self.view = None;
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(view) = self.view.as_ref().filter(|view| view.window.id() == id) else {
            return;
        };
        if matches!(event, WindowEvent::RedrawRequested) {
            let size = view.window.inner_size().into();
            let supported = match self.content {
                ViewContent::Stream { .. } => view.supports_viewport(size),
                _ => view.renderer.supports_size(size),
            };
            if !supported {
                // Keep the last frame until a usable resize or restore.
                return;
            }
        }
        if let WindowEvent::KeyboardInput { event: key, .. } = &event
            && self.dismiss_key == Some(key.physical_key)
        {
            if !key.state.is_pressed() {
                self.dismiss_key = None;
            }
            return;
        }
        if matches!(event, WindowEvent::Focused(false)) {
            self.dismiss_key = None;
        }
        self.observe_script_fade(event_loop, Instant::now());
        if (self.fade.is_some() || self.movie.is_some())
            && matches!(event, WindowEvent::Occluded(_))
        {
            return self.render_event(event_loop, id, event, self.play_elapsed(Instant::now()));
        }
        if self.death.is_some() {
            self.death_event(event_loop, id, event);
            return;
        }
        if self.movie.is_some() {
            self.movie_event(event, event_loop);
            return;
        }
        if self.fade.is_some() {
            match event {
                WindowEvent::CloseRequested => event_loop.exit(),
                WindowEvent::RedrawRequested
                | WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. } => {
                    self.render_event(event_loop, id, event, self.play_elapsed(Instant::now()))
                }
                _ => {}
            }
            return;
        }
        if self.pause.as_ref().is_some_and(|(m, _)| m.front.is_some()) {
            self.front_event(event_loop, id, event);
            if self.creation_panel() == Some(classic_menu::Screen::Allocate) {
                self.update_control_flow(event_loop);
            }
            return;
        }
        if self.pause.is_none()
            && let ViewContent::Stream {
                hud: Some(hud),
                inventory_reader: Some(reader),
                world,
                ..
            } = &mut self.content
            && hud.quantity_event(reader, world, &event, self.cursor)
        {
            self.view.as_ref().unwrap().window.request_redraw();
            return;
        }
        if self.developer_event(event_loop, &event) {
            return;
        }
        let playing = matches!(&self.content, ViewContent::Stream { world, .. } if world.playing());
        if matches!(
            event,
            WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. }
        ) {
            let play = self.game_elapsed(Instant::now());
            if let (Some(clock), ViewContent::Stream { world, .. }) =
                (&self.clock, &mut self.content)
            {
                world.update_ability_time(clock.game_second(play));
                world.set_quest_time(clock.hours(play), clock.minute(play));
            }
        }
        if matches!(&self.content,ViewContent::Stream{world,..} if world.in_dialogue_inventory())
            && matches!(&event,WindowEvent::KeyboardInput{event:key,..} if matches!(&key.logical_key,Key::Named(NamedKey::F7|NamedKey::F8)) || matches!(&key.logical_key,Key::Character(ch) if ch.eq_ignore_ascii_case("m")))
        {
            return;
        }
        if self.pause.is_none()
            && let ViewContent::Stream {
                world,
                hud: Some(hud),
                ..
            } = &mut self.content
        {
            let active = world.rest_deadline().is_some();
            if active || hud.rest_open() {
                let mut action = None;
                match &event {
                    WindowEvent::KeyboardInput { event: k, .. }
                        if k.state.is_pressed() && !k.repeat =>
                    {
                        match &k.logical_key {
                            Key::Named(NamedKey::Escape) => {
                                world.finish_rest("cancelled");
                                hud.show_rest(None);
                            }
                            Key::Named(NamedKey::Tab) if !active => hud.advance_focus(false),
                            Key::Named(NamedKey::Enter | NamedKey::Space) if !active => {
                                action = hud.focused_action()
                            }
                            key => {
                                adjust_hud_scale(hud, &mut self.preferences, key);
                            }
                        }
                    }
                    WindowEvent::CursorMoved { position, .. } => {
                        self.cursor = Some((position.x as u32, position.y as u32));
                        hud.hover(self.cursor);
                    }
                    WindowEvent::MouseInput {
                        button: MouseButton::Left,
                        state,
                        ..
                    } if !active => {
                        if let Some(p) = self.cursor {
                            if state.is_pressed() {
                                hud.press(p);
                            } else {
                                action = hud.release(p);
                            }
                        }
                    }
                    _ => {}
                }
                if matches!(
                    event,
                    WindowEvent::KeyboardInput { .. }
                        | WindowEvent::MouseInput { .. }
                        | WindowEvent::MouseWheel { .. }
                        | WindowEvent::CursorMoved { .. }
                ) {
                    if let Some(a) = action {
                        self.hud_action(a, event_loop)
                    }
                    self.view.as_ref().unwrap().window.request_redraw();
                    return;
                }
            }
        }
        if self.dialogue_event(&event) {
            return;
        }
        if playing
            && self.pause.is_none()
            && let WindowEvent::KeyboardInput {
                event: key,
                is_synthetic: false,
                ..
            } = &event
            && key.state.is_pressed()
            && !key.repeat
            && let Key::Named(named @ (NamedKey::F7 | NamedKey::F8)) = &key.logical_key
        {
            self.quick_save_or_load(named, event_loop);
            return;
        }
        if self.map_event(event_loop, &event) || self.journal_event(event_loop, &event) {
            return;
        }
        let elapsed = self.play_elapsed(Instant::now());
        if playing {
            match &event {
                WindowEvent::CursorMoved { position, .. } => {
                    self.cursor = (position.x >= 0. && position.y >= 0.)
                        .then_some((position.x as u32, position.y as u32));
                }
                WindowEvent::CursorLeft { .. } => self.cursor = None,
                WindowEvent::KeyboardInput {
                    event,
                    is_synthetic: false,
                    ..
                } if event.state.is_pressed()
                    && !event.repeat
                    && event.logical_key == Key::Named(NamedKey::Escape)
                    && self.pause.is_none() =>
                {
                    if let ViewContent::Stream { world, hud, .. } = &mut self.content
                        && (hud.as_mut().is_some_and(|h| h.cancel_hotkey_drag())
                            || world.cancel_ability()
                            || hud.as_mut().is_some_and(|h| h.close_spells()))
                    {
                        self.view.as_ref().unwrap().window.request_redraw();
                    } else if self.dismiss_inventory(true) {
                        self.view.as_ref().unwrap().window.request_redraw();
                    } else {
                        self.pause_game(event_loop);
                    }
                    return;
                }
                _ => {}
            }
            if self.pause.is_some() && self.pause_event(event_loop, &event) {
                return;
            }
            if self.pause.is_some() {
                self.render_event(event_loop, id, event, elapsed);
                return;
            }
        }
        if playing
            && let ViewContent::Stream {
                world, debug: true, ..
            } = &mut self.content
            && let WindowEvent::KeyboardInput {
                event: key,
                is_synthetic: false,
                ..
            } = &event
            && key.state.is_pressed()
            && !key.repeat
            && key.logical_key == Key::Named(NamedKey::F6)
        {
            use arcanum_rs::content::world::DeveloperAction;
            let (label, message) = match world.developer_action(DeveloperAction::ToggleCollision) {
                Ok(true) => ("COLLISION OFF   F6 TO RESTORE", "Collision disabled".into()),
                Ok(false) => ("COLLISION ON", "Collision enabled".into()),
                Err(message) => ("COLLISION OFF   MOVE TO CLEAR GROUND", message),
            };
            let view = self.view.as_mut().unwrap();
            view.developer_status = Some(menu::developer_status(label));
            eprintln!("Developer F6: {message}");
            view.window.set_title(&format!("Arcanum-RS | {message}"));
            view.window.request_redraw();
            return;
        }
        if playing
            && matches!(&self.content, ViewContent::Stream { hud: None, .. })
            && let WindowEvent::KeyboardInput {
                event: key,
                is_synthetic: false,
                ..
            } = &event
            && key.state.is_pressed()
            && !key.repeat
            && matches!(&key.logical_key, Key::Character(ch) if ch.eq_ignore_ascii_case("m"))
        {
            self.open_map(event_loop, false);
            return;
        }
        if let ViewContent::Stream {
            hud: Some(hud),
            shift,
            inventory_reader,
            world,
            ..
        } = &mut self.content
        {
            let view = self.view.as_ref().unwrap();
            let size = view.window.inner_size();
            if let Some(reader) = inventory_reader.as_deref_mut() {
                hud.refresh_inventory(reader, world);
            }
            hud.layout((size.width, size.height));
            if let WindowEvent::KeyboardInput {
                event: key,
                is_synthetic: false,
                ..
            } = &event
                && key.state.is_pressed()
                && !key.repeat
            {
                let hotkeys_available = playing
                    && !hud.dragging_inventory()
                    && !hud.journal_open()
                    && !hud.sheet_open()
                    && !hud.written_open()
                    && !world.in_dialogue_inventory()
                    && world.conversation().is_none();
                if playing && let Some(action) = hud.primary_shortcut(&key.logical_key, *shift) {
                    self.hud_action(action, event_loop);
                    return;
                }
                if hotkeys_available && let Some(n) = hotkey_digit(key.physical_key) {
                    self.hud_action(hud::Action::Hotkey(n), event_loop);
                    return;
                }
                if hotkeys_available
                    && matches!(&key.logical_key, Key::Character(c) if c.eq_ignore_ascii_case("k"))
                {
                    self.hud_action(hud::Action::ToggleSkills, event_loop);
                    return;
                }
                if !hud.inventory_open() && world.conversation().is_none() {
                    if playing && hud.fate_open && key.logical_key == Key::Named(NamedKey::Space) {
                        self.hud_action(hud::Action::ToggleFate, event_loop);
                        return;
                    }
                    let handled = match &key.logical_key {
                        Key::Character(c) if c.eq_ignore_ascii_case("r") => {
                            world.toggle_combat();
                            true
                        }
                        Key::Named(NamedKey::Space) => {
                            let previous = world.combat_mode();
                            world.toggle_turn_based();
                            let mode = world.combat_mode();
                            view.window.request_redraw();
                            if mode != previous {
                                self.record_combat_mode(mode);
                            }
                            self.update_control_flow(event_loop);
                            return;
                        }
                        Key::Character(c) if c.eq_ignore_ascii_case("e") => world.end_combat_turn(),
                        Key::Named(NamedKey::Enter) => world.end_combat_turn(),
                        _ => false,
                    };
                    if handled {
                        view.window.request_redraw();
                        self.update_control_flow(event_loop);
                        return;
                    }
                }
                if key.logical_key == Key::Named(NamedKey::Tab) {
                    hud.advance_focus(*shift);
                    view.window.request_redraw();
                    return;
                }
                if matches!(
                    key.logical_key,
                    Key::Named(NamedKey::Enter | NamedKey::Space)
                ) && let Some(action) = hud.focused_action()
                {
                    self.hud_action(action, event_loop);
                    return;
                }
                if adjust_hud_scale(hud, &mut self.preferences, &key.logical_key) {
                    hud.hover(self.cursor);
                    view.window.request_redraw();
                    return;
                }
            }
            if hud.hover(self.cursor) {
                view.window.request_redraw();
            }
            let hit = self.cursor.map_or(hud::Hit::World, |point| hud.hit(point));
            if matches!(
                event,
                WindowEvent::Focused(false) | WindowEvent::CursorLeft { .. }
            ) {
                let cancelled = hud.cancel_inventory_drag();
                if cancelled | hud.cancel_press() | hud.cancel_hotkey_drag() {
                    view.window.request_redraw();
                }
            }
            if playing
                && !world.in_dialogue_inventory()
                && !world.selecting_spell_item()
                && let WindowEvent::MouseInput {
                    button: MouseButton::Right,
                    state,
                    ..
                } = event
                && let Some(reader) = inventory_reader.as_mut()
            {
                let handled = if state.is_pressed() {
                    self.cursor.is_some_and(|p| hud.begin_hotkey_drag(p))
                } else {
                    hud.finish_hotkey_drag(reader, world, self.cursor)
                };
                if handled {
                    view.window.request_redraw();
                    return;
                }
            }
            if let WindowEvent::MouseInput { button, state, .. } = event
                && let Some(reader) = inventory_reader
                && hud.inventory_open()
            {
                if hud.identification_click(reader, world, self.cursor, button, state.is_pressed())
                {
                    view.window.request_redraw();
                    return;
                }
                if world.selecting_spell_item() {
                    if hud.select_inventory_target(world, self.cursor, button, state) {
                        self.player_deadline = Some(Instant::now());
                    }
                    view.window.request_redraw();
                    return;
                }
                if hud.dragging_inventory() {
                    if !state.is_pressed() {
                        match button {
                            MouseButton::Left => {
                                hud.finish_inventory_drag(reader, world, self.cursor, *shift);
                                if world.selecting_spell_item()
                                    && let Err(e) = hud.open_inventory(reader, world, None)
                                {
                                    world.cancel_ability();
                                    world.ability_feedback(e.to_string());
                                }
                                self.player_deadline = Some(Instant::now());
                            }
                            MouseButton::Right => {
                                hud.cancel_inventory_drag();
                            }
                            _ => {}
                        }
                        view.window.request_redraw();
                    }
                    return;
                }
                if let Some(point) = self.cursor {
                    match (button, state) {
                        (MouseButton::Left, ElementState::Pressed) => {
                            if let Some(id) = hud.begin_inventory_drag(point) {
                                if let Some(audio) = &self.audio {
                                    audio.effect(id, false);
                                }
                                view.window.request_redraw();
                                return;
                            }
                        }
                        (MouseButton::Right, ElementState::Released) => {
                            hud.quick_inventory_transfer(reader, world, point);
                            if world.player_moving() {
                                self.player_deadline = Some(Instant::now());
                            }
                            view.window.request_redraw();
                            return;
                        }
                        _ => {}
                    }
                }
            }
            if matches!(
                event,
                WindowEvent::MouseInput {
                    state: ElementState::Released,
                    button: MouseButton::Left,
                    ..
                }
            ) && hud.is_pressed()
            {
                let action = self.cursor.and_then(|point| hud.release(point));
                hud.cancel_press();
                if let Some(action) = action {
                    self.hud_action(action, event_loop);
                } else {
                    view.window.request_redraw();
                }
                return;
            }
            if let hud::Hit::Button(hud::Action::PartySlot(slot)) = hit
                && matches!(
                    event,
                    WindowEvent::MouseInput {
                        state: ElementState::Released,
                        button: MouseButton::Right,
                        ..
                    }
                )
            {
                hud.party_slot_menu(slot);
                view.window.request_redraw();
                return;
            }
            if matches!(hit, hud::Hit::World)
                && matches!(
                    event,
                    WindowEvent::MouseInput {
                        state: ElementState::Pressed,
                        ..
                    }
                )
                && hud.close_party_menu().is_some()
            {
                view.window.request_redraw();
                return;
            }
            if hit != hud::Hit::World {
                match event {
                    WindowEvent::MouseInput {
                        button: MouseButton::Middle,
                        ..
                    } => return,
                    WindowEvent::MouseInput {
                        state: ElementState::Pressed,
                        button: MouseButton::Left,
                        ..
                    } => {
                        if let hud::Hit::Button(action) = hit {
                            if action.over_map()
                                || matches!(
                                    action,
                                    hud::Action::Hotkey(_)
                                        | hud::Action::UseSkill(_)
                                        | hud::Action::InventoryScrollUp
                                        | hud::Action::InventoryScrollDown
                                        | hud::Action::InventoryArrange
                                        | hud::Action::InventoryTakeAll
                                        | hud::Action::NpcInventory
                                        | hud::Action::NpcEquipment
                                )
                            {
                                hud.press(self.cursor.unwrap());
                                view.window.request_redraw();
                            } else {
                                self.hud_action(action, event_loop);
                            }
                        }
                        return;
                    }
                    WindowEvent::MouseWheel { delta, .. } => {
                        let vertical = match delta {
                            MouseScrollDelta::LineDelta(_, y) => {
                                y.signum() as i32 * y.abs().ceil() as i32
                            }
                            MouseScrollDelta::PixelDelta(p) => {
                                i32::from(p.y > 0.) - i32::from(p.y < 0.)
                            }
                        };
                        if vertical != 0 && hud.scroll_inventory(self.cursor, -vertical) {
                            hud.hover(self.cursor);
                            view.window.request_redraw();
                        }
                        return;
                    }
                    _ => {}
                }
            }
            if hud.inventory_open()
                && matches!(
                    event,
                    WindowEvent::MouseInput { .. } | WindowEvent::MouseWheel { .. }
                )
            {
                return;
            }
        }
        self.render_event(event_loop, id, event, elapsed);
    }
}

impl Viewer<'_> {
    fn journal_event(&mut self, event_loop: &ActiveEventLoop, event: &WindowEvent) -> bool {
        let ViewContent::Stream {
            hud: Some(hud),
            shift,
            ..
        } = &mut self.content
        else {
            return false;
        };
        if !hud.journal_open() && !hud.sheet_open() && !hud.written_open() {
            return false;
        }
        let view = self.view.as_ref().unwrap();
        let size = view.window.inner_size();
        hud.layout((size.width, size.height));
        let mut action = None;
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x >= 0. && position.y >= 0.)
                    .then_some((position.x as u32, position.y as u32));
                if hud.hover(self.cursor) {
                    view.window.request_redraw();
                }
                return true;
            }
            WindowEvent::CursorLeft { .. } | WindowEvent::Focused(false) => {
                self.cursor = None;
                *shift = false;
                hud.cancel_press();
                hud.hover(None);
                view.window.request_redraw();
            }
            WindowEvent::KeyboardInput {
                event: key,
                is_synthetic: false,
                ..
            } => {
                if matches!(key.logical_key, Key::Named(NamedKey::Shift)) {
                    *shift = key.state.is_pressed();
                }
                if !key.state.is_pressed() || key.repeat {
                    return true;
                }
                match &key.logical_key {
                    Key::Named(NamedKey::Escape) if hud.written_open() => {
                        action = Some(hud::Action::WrittenClose)
                    }
                    Key::Named(NamedKey::PageUp | NamedKey::ArrowLeft) if hud.written_open() => {
                        if hud.written_action_visible(Some(hud::Action::WrittenPrevious)) {
                            action = Some(hud::Action::WrittenPrevious);
                        }
                    }
                    Key::Named(NamedKey::PageDown | NamedKey::ArrowRight) if hud.written_open() => {
                        if hud.written_action_visible(Some(hud::Action::WrittenNext)) {
                            action = Some(hud::Action::WrittenNext);
                        }
                    }
                    Key::Named(NamedKey::Escape) if hud.sheet_open() => {
                        action = Some(hud.close_sheet_action())
                    }
                    Key::Named(NamedKey::Escape) => action = Some(hud::Action::ToggleJournal),
                    Key::Named(NamedKey::Tab) => hud.advance_focus(*shift),
                    Key::Named(NamedKey::Enter | NamedKey::Space) => action = hud.focused_action(),
                    Key::Named(NamedKey::PageUp | NamedKey::ArrowLeft) if hud.journal_open() => {
                        action = Some(hud::Action::JournalPrevious)
                    }
                    Key::Named(NamedKey::PageDown | NamedKey::ArrowRight) if hud.journal_open() => {
                        action = Some(hud::Action::JournalNext)
                    }
                    key => {
                        if !hud.written_open() {
                            action = hud.primary_shortcut(key, *shift);
                        }
                        if action.is_none() {
                            adjust_hud_scale(hud, &mut self.preferences, key);
                        }
                    }
                }
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } => {
                if let Some(point) = self.cursor {
                    if state.is_pressed() {
                        action = hud.press_book_button(point);
                    } else {
                        action = hud.release_book_button(point);
                    }
                } else {
                    hud.cancel_press();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let vertical = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(*y),
                    MouseScrollDelta::PixelDelta(point) => point.y,
                };
                if vertical != 0. && hud.journal_open() {
                    action = hud.journal_scroll_action(self.cursor, vertical > 0.);
                } else if vertical != 0. {
                    hud.scroll_schemes(self.cursor, vertical > 0.);
                }
            }
            WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. } => return true,
            _ => return false,
        }
        if let Some(action) = action {
            self.hud_action(action, event_loop);
        } else {
            view.window.request_redraw();
        }
        // Focus loss also needs the base window handler.
        !matches!(event, WindowEvent::Focused(false))
    }

    fn dialogue_event(&mut self, event: &WindowEvent) -> bool {
        if self.pause.is_some() || self.map_since.is_some() {
            return false;
        }
        let ViewContent::Stream {
            world,
            debug,
            hud: Some(hud),
            inventory_reader: Some(reader),
            ..
        } = &mut self.content
        else {
            return false;
        };
        if world.script_state().written.is_some() {
            return false;
        }
        let view = self.view.as_ref().unwrap();
        if let WindowEvent::MouseWheel { delta, .. } = event {
            let y = match delta {
                MouseScrollDelta::LineDelta(_, y) => f64::from(*y),
                MouseScrollDelta::PixelDelta(point) => point.y,
            };
            if y != 0.
                && (world.conversation().is_some() || world.farewell().is_some())
                && hud.scroll_dialogue(self.cursor, y > 0., false)
            {
                view.window.request_redraw();
                return true;
            }
            return world.conversation().is_some() || world.farewell().is_some();
        }
        if world.conversation().is_none() {
            return false;
        }
        let handled = match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x >= 0. && position.y >= 0.)
                    .then_some((position.x as u32, position.y as u32));
                hud.hover(self.cursor);
                true
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                hud.hover(None);
                true
            }
            WindowEvent::KeyboardInput {
                event: key,
                is_synthetic: false,
                ..
            } if key.state.is_pressed() && !key.repeat => {
                match &key.logical_key {
                    Key::Named(NamedKey::Escape) => {
                        world.escape_dialogue(*debug);
                    }
                    Key::Character(ch) if ch == "[" || ch == "]" => {
                        let previous = hud.scale();
                        hud.clear_dialogue_choices();
                        hud.adjust_scale(if ch == "[" { -25 } else { 25 });
                        if hud.scale() != previous
                            && let Some(preferences) = &mut self.preferences
                        {
                            preferences.set("ui", "scale", i64::from(hud.scale()));
                        }
                    }
                    Key::Named(NamedKey::PageUp | NamedKey::PageDown) => {
                        hud.scroll_dialogue(
                            self.cursor,
                            key.logical_key == Key::Named(NamedKey::PageUp),
                            true,
                        );
                    }
                    _ => {}
                }
                true
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state,
                ..
            } if state.is_pressed() => {
                if let Some(index) = self.cursor.and_then(|point| hud.dialogue_choice(point))
                    && let Err(error) = hud.choose_dialogue_response(reader, world, index)
                {
                    view.window.set_title(&format!("Arcanum-RS | {error}"));
                }
                true
            }
            WindowEvent::KeyboardInput { .. } | WindowEvent::MouseInput { .. } => true,
            WindowEvent::Resized { .. } | WindowEvent::ScaleFactorChanged { .. } => {
                hud.clear_dialogue_choices();
                false
            }
            _ => false,
        };
        if handled {
            view.window.request_redraw();
        }
        handled
    }

    fn render_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        id: WindowId,
        event: WindowEvent,
        play_elapsed: Duration,
    ) {
        let game_elapsed = self.game_elapsed(Instant::now());
        let delayed_black = self.fade.is_none()
            && self.death.is_none()
            && self.pause.is_none()
            && self.fade_restore().is_some();
        let Some(view) = self.view.as_mut().filter(|view| view.window.id() == id) else {
            return;
        };
        if let WindowEvent::KeyboardInput {
            event: key,
            is_synthetic: false,
            ..
        } = &event
            && let Some(bit) = Navigation::key(&key.logical_key)
            && let ViewContent::Stream { world, explore, .. } = &self.content
        {
            let pan_enabled = if world.playing() {
                self.settings.keyboard_pan
                    && !self.settings.follow
                    && key.physical_key != self.settings.recenter_key
            } else {
                *explore
            };
            if pan_enabled {
                if !key.repeat {
                    self.navigation.set_key(bit, key.state.is_pressed());
                }
                return;
            }
        }
        match event {
            WindowEvent::CursorMoved { .. } | WindowEvent::CursorLeft { .. } => {
                if let ViewContent::Stream {
                    wait_for_pointer, ..
                } = &mut self.content
                {
                    *wait_for_pointer = false;
                }
                if let ViewContent::Stream {
                    world,
                    last_presented: Some(last),
                    hud,
                    inventory_reader,
                    ..
                } = &mut self.content
                    && world.playing()
                    && self.pause.is_none()
                    && last.surface
                        == (
                            view.window.inner_size().width,
                            view.window.inner_size().height,
                        )
                    && world.update_hover(
                        self.cursor
                            .filter(|&point| {
                                hud.as_ref().is_none_or(|hud| {
                                    !hud.journal_open()
                                        && !hud.sheet_open()
                                        && !hud.written_open()
                                        && hud.hit(point) == hud::Hit::World
                                })
                            })
                            .map(|p| last.zoom.pixel(p)),
                        last.zoom.logical(last.surface),
                        &last.camera,
                        last.elapsed,
                        inventory_reader.as_deref_mut(),
                    )
                {
                    view.window.request_redraw();
                }
            }
            WindowEvent::CloseRequested | WindowEvent::Destroyed => event_loop.exit(),
            WindowEvent::Resized(size) if size.width != 0 && size.height != 0 => {
                view.window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { .. } => view.window.request_redraw(),
            WindowEvent::Occluded(occluded) => {
                view.occluded = occluded;
                if occluded {
                    self.navigation = Navigation::default();
                    self.player_deadline = None;
                    self.schedule_animation(event_loop, None);
                } else {
                    if self.pause.is_none()
                        && matches!(&self.content, ViewContent::Stream { world, .. } if world.player_moving())
                    {
                        self.player_deadline = Some(Instant::now());
                    }
                    view.window.request_redraw();
                }
            }
            WindowEvent::MouseWheel { delta, .. } if matches!(&self.content, ViewContent::Stream { world, .. } if world.playing()) =>
            {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => f64::from(y),
                    MouseScrollDelta::PixelDelta(position) => position.y,
                };
                let previous = self.settings;
                self.settings.step_zoom(
                    view.window.inner_size().into(),
                    i8::from(y > 0.) - i8::from(y < 0.),
                    false,
                );
                view.window.request_redraw();
                self.record_settings(previous);
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button,
                ..
            } => {
                if let ViewContent::Stream { world, .. } = &mut self.content
                    && release_target_button(world, button)
                {
                    view.window.request_redraw();
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: button @ (MouseButton::Left | MouseButton::Middle),
                ..
            } => {
                if let (
                    Some(cursor),
                    ViewContent::Stream {
                        world,
                        shift,
                        last_presented: Some(last),
                        inventory_reader,
                        ..
                    },
                ) = (self.cursor, &mut self.content)
                    && world.playing()
                {
                    let size = view.window.inner_size();
                    if last.surface == (size.width, size.height) {
                        let point = last.zoom.pixel(cursor);
                        let logical = last.zoom.logical(last.surface);
                        if button == MouseButton::Middle {
                            world.cycle_hovered_actor(point, logical, &last.camera, last.elapsed);
                            view.window.request_redraw();
                            return;
                        }
                        world.set_player_destination(
                            point,
                            logical,
                            &last.camera,
                            *shift ^ self.settings.run,
                            last.elapsed,
                            inventory_reader.as_deref_mut(),
                        );
                        self.player_deadline = Some(Instant::now());
                        self.update_control_flow(event_loop);
                    }
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                if let ViewContent::Stream { world, .. } = &mut self.content {
                    world.set_force_attack(modifiers.state().control_key());
                    view.window.request_redraw();
                }
                if let ViewContent::World { shift, .. } | ViewContent::Stream { shift, .. } =
                    &mut self.content
                {
                    *shift = modifiers.state().shift_key();
                }
            }
            WindowEvent::Focused(false) => {
                if let ViewContent::Stream { world, .. } = &mut self.content {
                    world.set_force_attack(false);
                }
                self.navigation = Navigation::default();
                self.update_control_flow(event_loop);
                if let ViewContent::World { shift, .. } | ViewContent::Stream { shift, .. } =
                    &mut self.content
                {
                    *shift = false;
                }
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state.is_pressed() => {
                if let Key::Character(key) = &event.logical_key
                    && let ViewContent::Stream {
                        world,
                        camera,
                        trace,
                        animation_ms,
                        explore,
                        ..
                    } = &mut self.content
                {
                    let handled = match key.as_str() {
                        "w" | "s" if world.playing() => false,
                        "w" if animation_ms.is_none() && !event.repeat => {
                            let size = view.window.inner_size();
                            world.start_walk(
                                camera,
                                (size.width, size.height),
                                self.epoch.elapsed(),
                            )
                        }
                        "r" if animation_ms.is_none() && !event.repeat => world.reset_walk(),
                        "f" if animation_ms.is_none() && !event.repeat => {
                            let sampled = Instant::now();
                            let elapsed = sampled.duration_since(self.epoch);
                            if world.start_fidget(elapsed) {
                                if *trace {
                                    eprintln!("Fidget started at {}ms", elapsed.as_millis());
                                }
                                // Frame zero is already the standing pose. Schedule the
                                // first visible transition without submitting it twice.
                                let size = view.window.inner_size();
                                let deadline = world
                                    .animation_delay(camera, (size.width, size.height), elapsed)
                                    .map(|delay| sampled + delay);
                                self.schedule_animation(event_loop, deadline);
                            }
                            return;
                        }
                        "," | "." => {
                            let step = if key.as_str() == "," { -1 } else { 1 };
                            let turned = world.turn_fidget(step);
                            if let Some(direction) = turned
                                && *trace
                            {
                                eprintln!("Fidget subject direction {direction}");
                            }
                            turned.is_some()
                        }
                        "x" if *explore && !world.playing() => {
                            Self::update_light_probe(world, "s", *trace)
                        }
                        _ => Self::update_light_probe(world, key.as_str(), *trace),
                    };
                    if handled {
                        view.window.request_redraw();
                        return;
                    }
                }
                if matches!(&self.content, ViewContent::Stream { world, .. } if world.playing()) {
                    if event.logical_key == Key::Named(NamedKey::F5) && !event.repeat {
                        let previous = self.settings;
                        self.settings.follow = !self.settings.follow;
                        self.navigation = Navigation::default();
                        view.window.request_redraw();
                        self.record_settings(previous);
                    } else if matches!(&event.logical_key, Key::Character(key) if key == "0") {
                        let previous = self.settings;
                        self.settings.zoom = Zoom::One;
                        view.window.request_redraw();
                        self.record_settings(previous);
                    } else if !self.settings.follow
                        && event.physical_key == self.settings.recenter_key
                        && let ViewContent::Stream { world, camera, .. } = &mut self.content
                    {
                        world.follow_player(play_elapsed, camera);
                        view.window.request_redraw();
                    }
                    return;
                }
                let size = view.window.inner_size();
                let viewport = (size.width, size.height);
                let (camera, shift, navigation) = match &mut self.content {
                    ViewContent::World { camera, shift, .. } => (camera, shift, None),
                    ViewContent::Stream {
                        camera,
                        shift,
                        direction,
                        last_presented,
                        waiting,
                        ..
                    } => (camera, shift, Some((direction, last_presented, *waiting))),
                    ViewContent::Fixed(_) => return,
                };
                let step = if *shift { 64 } else { 16 };
                let delta = match event.logical_key {
                    Key::Named(NamedKey::Escape) => {
                        event_loop.exit();
                        return;
                    }
                    Key::Named(NamedKey::Home) => (0, 0),
                    Key::Named(NamedKey::ArrowLeft) => (-step, 0),
                    Key::Named(NamedKey::ArrowRight) => (step, 0),
                    Key::Named(NamedKey::ArrowUp) => (0, -step),
                    Key::Named(NamedKey::ArrowDown) => (0, step),
                    _ => return,
                };
                let previous = camera.position();
                if let Some((direction, last, waiting)) = navigation {
                    *direction = delta;
                    if waiting && let Some(last) = last {
                        *camera = last.camera.clone();
                    }
                }
                if delta == (0, 0) {
                    camera.reset(viewport);
                } else {
                    camera.pan(delta, viewport);
                }
                if camera.position() != previous {
                    view.window.request_redraw();
                }
            }

            WindowEvent::RedrawRequested if !view.occluded => {
                if self.fade.is_none() && self.death.is_none() {
                    view.renderer.set_fade(if delayed_black { 255 } else { 0 });
                }
                let size = view.window.inner_size();
                let clock_hours = self
                    .clock
                    .as_ref()
                    .map(|clock| clock.game_second(game_elapsed));
                let mut deadline = None;
                let result = match &mut self.content {
                    ViewContent::Fixed(layers) => {
                        let center = ((size.width / 2) as i32, (size.height / 2) as i32);
                        view.redraw(
                            size,
                            layers.iter().map(|(asset, anchor)| {
                                unlit(
                                    asset,
                                    (
                                        center.0 + i32::from(anchor.0),
                                        center.1 + i32::from(anchor.1),
                                    ),
                                )
                            }),
                        )
                    }
                    ViewContent::World {
                        scene,
                        assets,
                        camera,
                        ..
                    } => {
                        let viewport = (size.width, size.height);
                        if size.width != 0 && size.height != 0 {
                            camera.resize(viewport);
                        }
                        view.redraw(
                            size,
                            scene.visible(camera, viewport).map(|draw| {
                                unlit(&assets[&std::ptr::from_ref(draw.frame)], draw.anchor)
                            }),
                        )
                    }
                    ViewContent::Stream {
                        world,
                        camera,
                        direction,
                        last_presented,
                        wait_for_pointer,
                        waiting,
                        trace,
                        animation_ms,
                        hud,
                        inventory_reader,
                        map_ui,
                        travel,
                        ..
                    } => {
                        let sampled = Instant::now();
                        let settings = self.settings.for_surface(size.into());
                        let elapsed = animation_ms.map_or(play_elapsed, Duration::from_millis);
                        if let (Some(hud), Some(hours)) = (hud.as_mut(), clock_hours) {
                            hud.set_game_time(hours);
                        }
                        let scale = hud.as_ref().map_or(self.pause_scale, |hud| hud.scale());
                        let menu = self.pause.as_mut().zip(self.pause_theme.as_mut()).map(
                            |((menu, _), theme)| {
                                menu.prepare_slot(
                                    theme,
                                    inventory_reader.as_deref_mut(),
                                    map_ui.as_deref(),
                                );
                                let mut frame = theme.render(
                                    menu,
                                    [size.width, size.height],
                                    scale,
                                    Settings {
                                        combat_mode: world.combat_mode(),
                                        ..settings
                                    },
                                );
                                if menu.message.is_none()
                                    && let Some(status) = view
                                        .save_status
                                        .as_ref()
                                        .and_then(|s| s.current(Instant::now()))
                                    && let Some(hud) = hud.as_deref_mut()
                                {
                                    theme.show_operation(&mut frame, hud, world, status);
                                }
                                frame
                            },
                        );
                        if let (Some(map_ui), Some(travel), Some((tile, town))) = (
                            map_ui.as_mut(),
                            travel.as_ref(),
                            world.player_map_position(),
                        ) {
                            map_ui.observe_world(&travel.map, tile, town, world);
                            if let Some(hud) = hud {
                                hud.set_travel_available(map_ui.can_travel());
                            }
                        }
                        if let (Some(hud), Some(reader)) = (hud.as_mut(), inventory_reader.as_mut())
                        {
                            hud.refresh_inventory(reader, world);
                        }
                        // A stationary pointer must not run a new Examine SCR or
                        // mark a building just because the scenery scaled under it.
                        if last_presented
                            .as_ref()
                            .is_some_and(|v| v.zoom != settings.zoom)
                        {
                            *wait_for_pointer = true;
                        }
                        view.redraw_stream(
                            size,
                            world,
                            camera,
                            *direction,
                            *trace,
                            FrameOptions {
                                elapsed,
                                settings,
                                menu: menu.as_ref(),
                                audio: self.audio.as_ref(),
                                cursor: self.cursor,
                                wait_for_pointer: *wait_for_pointer,
                                hud: hud.as_deref_mut(),
                                inventory_reader: inventory_reader.as_deref_mut(),
                                map_ui: map_ui.as_deref_mut(),
                                developer: self.developer.as_mut(),
                            },
                        )
                        .map(|ready| {
                            *waiting = !ready;
                            if ready {
                                *last_presented = Some(PresentedView {
                                    camera: camera.clone(), surface: size.into(),
                                    zoom: settings.zoom, elapsed,
                                });
                                if let (Some(map_ui), Some(travel), Some((tile, town))) = (
                                    map_ui.as_mut(),
                                    travel.as_ref(),
                                    world.player_map_position(),
                                ) {
                                    map_ui.observe_world(&travel.map, tile, town, world);
                                    if let Some(hud) = hud
                                        && hud.set_travel_available(map_ui.can_travel())
                                    {
                                        view.window.request_redraw();
                                    }
                                }
                                if animation_ms.is_none() && self.pause.is_none() {
                                    deadline = world
                                        .animation_delay(
                                            camera,
                                            logical_size(size, settings.zoom),
                                            elapsed,
                                        )
                                        .map(|delay| sampled + delay);
                                }
                                if view.bench_remaining > 0 {
                                    view.bench_remaining -= 1;
                                    let interval = view.last_frame_interval.unwrap_or_default();
                                    eprintln!("framebench {}", serde_json::json!({
                                        "remaining":view.bench_remaining,"interval_us":interval.as_micros(),
                                        "redraw_us":sampled.elapsed().as_micros(),"gpu":view.renderer.stats,
                                        "hud_rebuilds":hud.as_ref().map(|h| (h.layout_rebuilds,h.inventory_rebuilds))
                                    }));
                                    if view.bench_remaining > 0 {
                                        let due = sampled + CAMERA_TICK;
                                        deadline = Some(deadline.map_or(due, |d| d.min(due)));
                                    }
                                }
                            }
                        })
                    }
                };
                self.schedule_animation(event_loop, deadline);
                if let Err(error) = result {
                    self.fail(event_loop, error);
                }
            }
            _ => {}
        }
    }
}

fn unlit(asset: &Arc<LoadedFrame>, anchor: (i32, i32)) -> WorldDraw<'_> {
    WorldDraw {
        asset,
        scale: 100,
        sprite: SpriteDraw {
            frame: &asset.decoded.frame,
            anchor,
        },
        modulation: Modulation::Unlit,
    }
}

fn scene_draws<'a>(
    world: &'a InteractiveWorld,
    camera: &Camera,
    viewport: (u32, u32),
    elapsed: Duration,
    settings: Settings,
) -> impl Iterator<Item = arcanum_rs::content::world::WorldDraw<'a>> {
    world
        .visible_assets_at(camera, viewport, elapsed)
        .filter_map(move |mut draw| {
            match draw.modulation {
                Modulation::Shadow(_) if !settings.shadows => return None,
                Modulation::Shadow(_) | Modulation::Additive | Modulation::AdditiveTint(_) => {}
                Modulation::Fade { corners, .. } if !settings.lighting => {
                    draw.modulation = Modulation::Fade {
                        corners,
                        color: [255; 3],
                        columns: &[],
                    };
                }
                _ if !settings.lighting => draw.modulation = Modulation::Unlit,
                _ => {}
            }
            Some(draw)
        })
}

fn logical_size(size: PhysicalSize<u32>, zoom: Zoom) -> (u32, u32) {
    zoom.logical(size.into())
}

fn inventory_inset(width: u32, height: u32) -> Arc<LoadedFrame> {
    hud::generated_frame(
        "inventory-world-inset",
        SpriteFrame {
            width,
            height,
            hotspot: (0, 0),
            offset: (0, 0),
            pixels: Vec::new(),
        },
    )
}

fn release_target_button(world: &mut InteractiveWorld, button: MouseButton) -> bool {
    button == MouseButton::Right && world.cancel_ability()
}

fn hotkey_digit(key: winit::keyboard::PhysicalKey) -> Option<usize> {
    use winit::keyboard::KeyCode::*;
    [
        Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0,
    ]
    .iter()
    .position(|&digit| key == digit)
}

fn adjust_hud_scale(hud: &mut Hud, preferences: &mut Option<ConfigFile>, key: &Key) -> bool {
    let step = match key {
        Key::Character(ch) if ch == "[" => -25,
        Key::Character(ch) if ch == "]" => 25,
        _ => return false,
    };
    let previous = hud.scale();
    hud.adjust_scale(step);
    if hud.scale() != previous
        && let Some(preferences) = preferences
    {
        preferences.set("ui", "scale", i64::from(hud.scale()));
    }
    true
}

struct FrameOptions<'a> {
    wait_for_pointer: bool,
    elapsed: Duration,
    settings: Settings,
    audio: Option<&'a Audio>,
    menu: Option<&'a classic_menu::Frame>,
    hud: Option<&'a mut Hud>,
    map_ui: Option<&'a mut MapUi>,
    inventory_reader: Option<&'a mut InventoryReader>,
    developer: Option<&'a mut Developer>,
    cursor: Option<(u32, u32)>,
}

impl WindowSurface {
    fn supports_viewport(&self, size: (u32, u32)) -> bool {
        self.renderer.supports_size(size) && minimum_zoom(size).is_some()
    }

    // A save or map transition can arrive before a minimized window is
    // restored. Keep the last playable simulation size in that interval.
    fn live_viewport(&self, last: Option<&PresentedView>) -> (u32, u32) {
        let size = self.window.inner_size().into();
        if self.supports_viewport(size) {
            size
        } else {
            last.map_or((1, 1), |v| v.surface)
        }
    }

    fn redraw_stream(
        &mut self,
        size: PhysicalSize<u32>,
        world: &mut InteractiveWorld,
        camera: &mut Camera,
        direction: (i32, i32),
        trace: bool,
        options: FrameOptions<'_>,
    ) -> Result<bool, String> {
        let FrameOptions {
            wait_for_pointer,
            elapsed,
            settings,
            audio,
            menu,
            hud,
            mut inventory_reader,
            map_ui,
            mut developer,
            cursor,
        } = options;
        let zoom = settings.zoom;
        let background = stream_background(world.playing());
        let viewport = logical_size(size, zoom);
        if size.width == 0 || size.height == 0 {
            return Ok(false);
        }
        if settings.follow {
            world.follow_player(elapsed, camera);
        }
        camera.resize(size.into());
        let prepared = world.prepare_view(camera, size.into(), zoom, direction)?;
        if !prepared.ready {
            // Keep the last complete buffer visible while the worker prepares
            // the destination. The completion event drives the next redraw.
            return Ok(false);
        }
        debug_assert_eq!(prepared.zoom, zoom);
        world.start_player()?;
        if let Some(reader) = inventory_reader.as_deref_mut() {
            reader.restore_corpse_poses(world, elapsed);
        }
        let frame_start = Instant::now();
        world.enable_combat_text(
            settings.floating_combat_text
                && hud
                    .as_ref()
                    .is_some_and(|h| h.combat_font_height().is_some()),
        );
        let mut hud = hud.filter(|_| menu.is_none());
        let world_anchor = |(x, y): (i32, i32)| {
            let (cx, cy) = camera.position();
            (
                x - cx + (viewport.0 / 2) as i32,
                y - cy + (viewport.1 / 2) as i32,
            )
        };
        if let Some(hud) = hud.as_deref_mut() {
            let npc_at = world
                .dialogue_anchor()
                .map(|at| zoom.anchor(world_anchor(at)));
            hud.refresh_player_hud(world);

            if let Some(reader) = inventory_reader.as_deref_mut() {
                if let Some(request) = world.script_state().written {
                    match hud.open_written(reader, &world.progression_rules().interface, request) {
                        Ok(sound) => {
                            if let Some(audio) = audio {
                                audio.ui_effect(sound);
                            }
                        }
                        Err(reason) => {
                            self.window.set_title(&format!("Arcanum-RS | {reason}"));
                            world.written_error(reason);
                            hud.close_written();
                        }
                    }
                } else {
                    hud.close_written();
                }
                hud.refresh_journal(&reader.quest_catalog, world);
                hud.refresh_sheet(reader, world);
                hud.refresh_party(reader, world);
                hud.refresh_spellbook(reader, world);
                hud.refresh_hotkeys(reader, world);
            }
            let dialogue = world
                .conversation()
                .filter(|_| world.script_state().written.is_none());
            hud.set_dialogue(
                dialogue,
                world.farewell(),
                npc_at,
                (size.width, size.height),
            );
            hud.hover(cursor);
        }
        let cursor = cursor.filter(|&point| {
            hud.as_ref().is_none_or(|hud| {
                !hud.journal_open()
                    && !hud.sheet_open()
                    && !hud.written_open()
                    && hud.hit(point) == hud::Hit::World
            })
        });
        if world.playing() {
            world.update_hover(
                cursor
                    .filter(|_| {
                        !wait_for_pointer && menu.is_none() && world.conversation().is_none()
                    })
                    .map(|p| zoom.pixel(p)),
                viewport,
                camera,
                elapsed,
                inventory_reader.as_deref_mut(),
            );
        }
        let examination = inventory_reader
            .as_deref_mut()
            .and_then(|r| r.examined_object(world));
        if let Some(object) = &examination
            && let Some((town, tile)) = object.townmark
            && let Some(map) = map_ui
        {
            map.mark_scenery(town, tile, &object.name);
        }
        let object_text = hud
            .as_deref_mut()
            .and_then(|hud| hud.object_context(examination.as_ref()));
        if let Some(hud) = hud.as_deref_mut() {
            let ground_visible = !hud.inventory_open()
                && !hud.sheet_open()
                && !hud.journal_open()
                && !hud.written_open()
                && world.conversation().is_none()
                && menu.is_none();
            let mut allow_item = true;
            let mut item_message = None;
            if let Some(reader) = inventory_reader.as_deref_mut() {
                let ground = ground_visible
                    .then(|| reader.hovered_ground_item(world))
                    .flatten();
                let selected = if hud.inventory_open() && !hud.written_open() && menu.is_none() {
                    hud.hovered_inventory_item()
                } else {
                    ground.as_deref()
                };
                let (allow, message) = reader.hovered_item_script(world, selected);
                allow_item = allow;
                item_message = message;
                if hud.inventory_open() {
                    hud.show_default_examination(allow && item_message.is_none());
                }
            }
            let ground_item = if ground_visible && allow_item && item_message.is_none() {
                inventory_reader
                    .as_deref_mut()
                    .and_then(|r| r.examined_ground_item(world))
            } else {
                None
            };
            if !hud.inventory_open() {
                hud.item_examination(ground_item.as_ref());
            }
            let feedback = world
                .conversation()
                .is_some_and(|s| s.response_feedback.is_some());
            let npc = if object_text.is_none()
                && !feedback
                && !hud.written_open()
                && !hud.inventory_open()
            {
                inventory_reader
                    .as_deref_mut()
                    .and_then(|r| r.examined_npc(world))
            } else {
                None
            };
            let operation = self
                .save_status
                .as_ref()
                .and_then(|s| s.current(Instant::now()))
                .filter(|_| hud.has_messages() && hud.accepts_operation());
            let npc_text = hud.npc_examination(
                npc.as_ref()
                    .filter(|_| operation.is_none() && !hud.award_priority(world)),
            );
            let inventory_notice = hud.inventory_notice();
            let notice = if hud.inventory_open() {
                item_message.as_deref().or(inventory_notice.as_deref())
            } else if item_message.is_some() {
                item_message.as_deref()
            } else if ground_item.is_none()
                && object_text.is_none()
                && npc_text.is_none()
                && hud.hovered_hotkey_label().is_none()
                && !world.hovered_trap_discovered()
            {
                Some(world.feedback())
            } else {
                None
            };
            let structured = hud.present_message(world, operation.or(notice));
            if hud.inventory_open()
                && !structured
                && let Some(message) = &item_message
            {
                hud.set_label(hud::Binding::InventoryHover, message);
            }
            if let Some(session) = world.conversation() {
                if !feedback {
                    hud.set_label(
                        hud::Binding::NpcContext,
                        npc_text.as_deref().unwrap_or(&session.speaker),
                    );
                }
            } else if structured {
                hud.set_label(hud::Binding::NpcContext, "");
            } else {
                let mut context = item_message
                    .map(|message| message.to_string())
                    .or_else(|| ground_item.as_ref().map(|item| hud.item_context_text(item)))
                    .or(object_text)
                    .or(npc_text)
                    .or_else(|| inventory_reader.and_then(|r| r.forced_structure_hint(world)));
                if world.hovered_trap_discovered() {
                    context = Some(
                        context
                            .map_or_else(|| "Trapped".into(), |text| format!("{text} · Trapped")),
                    );
                }
                let combat_message = world.combat_status();
                let sheet_message = hud.sheet_open().then(|| hud.sheet_message().to_owned());
                let hotkey_label = hud.hovered_hotkey_label().map(str::to_owned);
                hud.set_label(
                    hud::Binding::NpcContext,
                    if let Some(message) = sheet_message.as_deref() {
                        message
                    } else if let Some(label) = hotkey_label.as_deref() {
                        label
                    } else if context.is_some() || world.ability_message().is_empty() {
                        context.as_deref().unwrap_or(&combat_message)
                    } else {
                        world.ability_message()
                    },
                );
            }
        }
        let start = trace.then(Instant::now);
        let pose = world.update_walk(elapsed);
        if let (Some(start), Some(pose)) = (start, pose) {
            eprintln!(
                "Walk at {}ms {pose:?}, update {:?}",
                elapsed.as_millis(),
                start.elapsed()
            );
        }
        let options_inset = if let Some((w, h)) = menu.and_then(classic_menu::Frame::lens_size) {
            let inset = self
                .inventory_inset
                .get_or_insert_with(|| inventory_inset(w, h));
            if (inset.decoded.frame.width, inset.decoded.frame.height) != (w, h) {
                *inset = inventory_inset(w, h);
            }
            let mut focused = camera.clone();
            world.follow_player(elapsed, &mut focused);
            self.renderer.render_inset(
                inset,
                0.5,
                background,
                scene_draws(world, &focused, (w * 2, h * 2), elapsed, settings),
            )?;
            Some(Arc::clone(inset))
        } else {
            None
        };
        if let Some(hud) = hud.as_deref_mut()
            && let Some(portrait) = world.merchant_portrait()
        {
            hud.set_lens_asset(hud::Binding::MerchantPortrait, Arc::clone(portrait));
        }
        if let Some(hud) = hud.as_deref_mut()
            && let Some(portrait) = world.identification_portrait()
        {
            hud.set_lens_asset(hud::Binding::IdentificationPortrait, Arc::clone(portrait));
        }
        if let Some(hud) = hud.as_deref_mut()
            && let Some(binding) = [
                hud::Binding::InventoryLens,
                hud::Binding::JournalLens,
                hud::Binding::WrittenLens,
                hud::Binding::SheetLens,
                hud::Binding::SchematicLens,
            ]
            .into_iter()
            .find(|&binding| hud.native_size(binding).is_some())
            && let Some([w, h]) = hud.native_size(binding)
        {
            let inset = self
                .inventory_inset
                .get_or_insert_with(|| inventory_inset(w, h));
            if (inset.decoded.frame.width, inset.decoded.frame.height) != (w, h) {
                *inset = inventory_inset(w, h);
            }
            let source = (w * 2, h * 2);
            let mut focused = camera.clone();
            if binding == hud::Binding::SchematicLens
                && let Some(key) = hud.follower_crafter()
            {
                world.focus_actor(key, &mut focused);
            } else if binding != hud::Binding::InventoryLens {
                world.follow_player(elapsed, &mut focused);
            }
            self.renderer.render_inset(
                inset,
                0.5,
                background,
                scene_draws(world, &focused, source, elapsed, settings),
            )?;
            hud.set_lens_asset(binding, Arc::clone(inset));
        }
        let captions = hud
            .as_deref_mut()
            .and_then(|hud| {
                let labels = world.combat_labels_at_zoom(elapsed, hud.combat_font_height()?, zoom);
                Some(hud.combat_captions(labels, zoom))
            })
            .unwrap_or_default();
        let hud = hud.as_deref();
        let scale = hud.map(|hud| hud.scale());
        let (console, status) = developer.as_deref_mut().map_or((None, None), |dev| {
            let scale = scale.unwrap_or(dev.ui_scale());
            (
                dev.console_frame((size.width, size.height), scale),
                dev.status_frame(
                    self.last_frame_time,
                    self.last_frame_interval,
                    self.submitted_frames,
                    world,
                    scale,
                    size.width.saturating_sub(24),
                ),
            )
        });
        let developer = developer.as_deref();
        let scalable_captions = zoom.factor() < 1. || hud.is_some_and(Hud::scalable_captions);
        let draws = scene_draws(world, camera, viewport, elapsed, settings)
            .chain(
                captions
                    .iter()
                    .filter(|_| !scalable_captions)
                    .map(|(asset, at, alpha)| {
                        let mut draw = unlit(asset, world_anchor(*at));
                        draw.modulation = Modulation::Fade {
                            color: [255; 3],
                            corners: [*alpha; 4],
                            columns: &[],
                        };
                        draw
                    }),
            )
            .chain(
                developer
                    .into_iter()
                    .flat_map(|dev| dev.world_marks(world, camera, viewport)),
            );
        if trace {
            eprintln!(
                "GPU world camera {:?} animation {}ms schedule {:?} order {:?} shading {:?}",
                camera.position(),
                elapsed.as_millis(),
                prepared.scheduling,
                prepared.ordering,
                prepared.shading,
            );
        }
        self.renderer.redraw(
            ((size.width, size.height), zoom),
            background,
            draws,
            captions
                .iter()
                .filter(|_| scalable_captions)
                .map(|(asset, at, alpha)| {
                    let mut draw = OverlayDraw::at(asset, zoom.anchor(world_anchor(*at)));
                    draw.opacity = *alpha;
                    draw
                })
                .chain(hud.into_iter().flat_map(|hud| hud.draws(settings.run)))
                .chain(menu.into_iter().flat_map(classic_menu::Frame::draws))
                .chain(
                    menu.into_iter()
                        .flat_map(|frame| frame.lens_draws(options_inset.as_ref())),
                )
                .chain(
                    self.save_status
                        .iter()
                        .filter(|s| menu.is_none() && s.current(Instant::now()).is_some())
                        .filter_map(|s| s.fallback.as_ref())
                        .map(|asset| OverlayDraw::at(asset, (12, 52))),
                )
                .chain(
                    self.developer_status
                        .iter()
                        .map(|asset| OverlayDraw::at(asset, (12, 52))),
                )
                .chain(status.iter().map(|asset| OverlayDraw::at(asset, (12, 85))))
                .chain(
                    console
                        .iter()
                        .map(|(asset, anchor)| OverlayDraw::at(asset, *anchor)),
                ),
            &self.window,
            trace,
        )?;
        self.last_frame_time = frame_start.elapsed();
        let now = Instant::now();
        self.last_frame_interval = self.frame_presented_at.replace(now).map(|prev| now - prev);
        self.submitted_frames += 1;
        Ok(true)
    }

    fn redraw<'a>(
        &'a mut self,
        size: PhysicalSize<u32>,
        draws: impl IntoIterator<Item = WorldDraw<'a>>,
    ) -> Result<(), String> {
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        self.renderer.redraw(
            ((size.width, size.height), Zoom::One),
            BACKGROUND,
            draws,
            std::iter::empty(),
            &self.window,
            false,
        )
    }

    fn redraw_map<'a>(
        &'a mut self,
        size: PhysicalSize<u32>,
        zoom: Zoom,
        scene: impl IntoIterator<Item = arcanum_rs::content::world::WorldDraw<'a>>,
        map: &'a Hud,
        hud: Option<&'a Hud>,
    ) -> Result<(), String> {
        let layers = map
            .draws(false)
            .chain(hud.into_iter().flat_map(|hud| hud.draws(false)));
        self.renderer.redraw(
            ((size.width, size.height), zoom),
            stream_background(true),
            scene,
            layers,
            &self.window,
            false,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playable_viewport_clears_to_black_and_diagnostics_keep_their_clear_color() {
        assert_eq!(stream_background(true), [0, 0, 0]);
        assert_eq!(stream_background(false), [32, 43, 58]);
    }

    #[test]
    fn overview_zoom_recovers_after_resize_without_overwriting_cli_or_toml() {
        let config: crate::app_config::Config = toml::from_str("[camera]\nzoom = 0.25").unwrap();
        let large = (3840, 2160);
        for requested in [config.camera.zoom, "0.25".parse().unwrap()] {
            let mut settings = Settings {
                zoom: requested,
                ..Settings::default()
            };
            for size in [
                (1920, 1080),
                (2560, 1440),
                large,
                (0, 0),
                large,
                (1920, 1080),
            ] {
                if size != (0, 0) {
                    let effective = settings.for_surface(size);
                    assert_eq!(
                        effective.zoom,
                        if size == large {
                            Zoom::Half
                        } else {
                            Zoom::Quarter
                        }
                    );
                    assert_eq!(
                        effective.zoom.logical(size).0,
                        if size == (2560, 1440) { 10240 } else { 7680 }
                    );
                }
                settings.step_zoom(size, -1, false);
                assert_eq!(settings.zoom, requested);
            }
            settings.step_zoom(large, 1, false);
            assert_eq!(settings.zoom, Zoom::ThreeQuarters);
            settings.step_zoom(large, -1, true);
            assert_eq!(settings.zoom, Zoom::Half);
            settings.step_zoom(large, -1, true);
            assert_eq!(settings.zoom, Zoom::Three);
            settings.step_zoom(large, 1, true);
            assert_eq!(settings.zoom, Zoom::Half);
            assert_eq!(settings.for_surface((1920, 1080)).zoom, Zoom::Half);
        }
    }

    #[test]
    fn zoom_maps_surface_pixels_to_original_tile_under_the_same_camera() {
        let size = PhysicalSize::new(1919, 1079);
        let reference = (104, 92);
        for zoom in Zoom::ALL {
            let logical = logical_size(size, zoom);
            let point = zoom.anchor(((logical.0 / 2) as i32 + 40, (logical.1 / 2) as i32 - 20));
            let point = zoom.pixel((point.0 as u32, point.1 as u32));
            let offset = (
                i64::from(point.0 - logical.0 / 2),
                i64::from(point.1) - i64::from(logical.1 / 2),
            );
            assert_eq!(
                arcanum_rs::isometric::world_tile_at_pixel(offset, reference),
                Some((103, 92))
            );
        }
    }

    #[test]
    fn pan_distance_is_independent_of_tick_spacing_and_zoom() {
        let start = Instant::now();
        for zoom in Zoom::ALL {
            for interval_ms in [16, 40, 200] {
                let mut motion = Navigation::default();
                motion.set_key(Navigation::key(&Key::Character("d".into())).unwrap(), true);
                let settings = Settings {
                    zoom,
                    keyboard_scroll_speed: 631,
                    ..Default::default()
                };
                let velocity = motion.pan_velocity(0, settings, false);
                let mut position = (0, 0);
                for ms in (0..800).step_by(interval_ms).chain([800]) {
                    let delta = motion.advance(start + Duration::from_millis(ms), velocity, false);
                    position = (position.0 + delta.0, position.1 + delta.1);
                }
                assert!(
                    (f64::from(position.0) * f64::from(zoom.factor()) - 631. * 0.8).abs() <= 1.5
                );
                assert_eq!(position.1, 0);
                motion.advance(start + Duration::from_secs(4), velocity, true);
                assert!(motion.deadline().is_none());
                assert_eq!(
                    motion.advance(start + Duration::from_secs(8), velocity, false),
                    (0, 0)
                );
                let late = motion.advance(start + Duration::from_secs(10), velocity, false);
                assert!((f64::from(late.0) * f64::from(zoom.factor()) - 631. * 0.25).abs() <= 3.);
                assert_eq!(late.1, 0);
            }
        }
    }

    #[test]
    fn pan_combines_aliases_and_edges_without_stacking_speed() {
        let mut motion = Navigation::default();
        let settings = Settings {
            edge_scroll_speed: 600,
            ..Default::default()
        };
        let right = Navigation::key(&Key::Named(NamedKey::ArrowRight)).unwrap();
        let d = Navigation::key(&Key::Character("D".into())).unwrap();
        motion.set_key(d, true);
        motion.set_key(right, true);
        motion.set_key(d, false);
        assert_eq!(motion.pan_velocity(0, settings, false), (300., 0.));
        assert_eq!(motion.pan_velocity(0, settings, true), (1000., 0.));
        let edge = |p| Navigation::edges(Some(p), PhysicalSize::new(1280, 720));
        assert_eq!(
            motion.pan_velocity(edge((1279, 300)), settings, false),
            (600., 0.)
        );
        assert_eq!(
            motion.pan_velocity(edge((0, 300)), settings, false),
            (0., 0.)
        );
        let (x, y) = motion.pan_velocity(edge((640, 0)), settings, false);
        assert!((x.hypot(y) - 600.).abs() < 0.001 && y == -2. * x);
        motion.set_key(Navigation::key(&Key::Character("w".into())).unwrap(), true);
        let (x, y) = motion.pan_velocity(0, settings, false);
        assert!((x.hypot(y) - 300.).abs() < 0.001 && y == -x);
    }

    #[test]
    fn sub_tick_release_observes_elapsed_motion_then_goes_idle() {
        let start = Instant::now();
        let mut motion = Navigation::default();
        motion.advance(start, (300., 0.), false);
        assert_eq!(
            motion.advance(start + Duration::from_millis(10), (0., 0.), false),
            (3, 0)
        );
        assert!(motion.deadline().is_none());
    }
}
