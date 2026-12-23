//! One sector loader with a replaceable, prioritized request list.
use super::*;
use std::{
    collections::VecDeque,
    io,
    sync::{Condvar, Mutex},
    thread::{self, JoinHandle},
};

const LOOKAHEAD_PIXELS: i32 = 320;

fn walk_sector_span(a: Tile, b: Tile) -> impl Iterator<Item = u64> {
    let range = |a: u32, b: u32| (a.min(b) >> 6)..=(a.max(b) >> 6);
    range(a.0, b.0)
        .flat_map(move |x| range(a.1, b.1).map(move |y| tile_sector_id((x << 6, y << 6))))
}

fn pointer_pixel(screen: (u32, u32), size: (u32, u32), camera: &Camera) -> Option<(i64, i64)> {
    let (x, y) = camera.position();
    (screen.0 < size.0 && screen.1 < size.1).then(|| {
        (
            i64::from(x) + i64::from(screen.0) - i64::from(size.0 / 2),
            i64::from(y) + i64::from(screen.1) - i64::from(size.1 / 2),
        )
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Priority {
    Required,
    Prefetch,
}

fn predict(
    region: SectorRegion,
    reference: (u32, u32),
    position: (i32, i32),
    viewport: (u32, u32),
    direction: (i32, i32),
    required: &[u64],
) -> Vec<u64> {
    if direction == (0, 0) {
        return Vec::new();
    }
    let distance = i64::from(direction.0)
        .abs()
        .max(i64::from(direction.1).abs());
    let axis = |delta| (i64::from(delta) * i64::from(LOOKAHEAD_PIXELS) / distance) as i32;
    let ahead = (axis(direction.0), axis(direction.1));
    let mut next = Vec::new();
    for factor in [2, 1] {
        let future = (
            position.0.saturating_add(ahead.0 / factor),
            position.1.saturating_add(ahead.1 / factor),
        );
        if let Ok(ids) = region.needed(reference, future, viewport) {
            for &id in ids.as_slice() {
                if next.len() == SPECULATIVE_LIMIT {
                    return next;
                }
                if !required.contains(&id) && !next.contains(&id) {
                    next.push(id);
                }
            }
        }
    }
    next
}

#[derive(Clone, Copy)]
struct Request {
    id: u64,
    priority: Priority,
    enqueued: Instant,
}

struct Completion {
    sector: CachedSector,
    request: Request,
    elapsed: Duration,
    queued: Duration,
    stages: LoadStages,
    resources: (u64, FrameCacheStats),
}

#[derive(Default)]
struct Mailbox {
    queue: VecDeque<Request>,
    loading: Option<(u64, Priority)>,
    ready: Option<Completion>,
    stop: bool,
}

#[derive(Default)]
struct Exchange {
    mailbox: Mutex<Mailbox>,
    changed: Condvar,
}

struct Worker {
    exchange: Arc<Exchange>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    fn start(
        mut load: impl FnMut(u64) -> (CachedSector, LoadStages, (u64, FrameCacheStats)) + Send + 'static,
        wake: impl Fn() + Send + 'static,
    ) -> io::Result<Self> {
        let exchange = Arc::new(Exchange::default());
        let worker = Arc::clone(&exchange);
        let thread = thread::Builder::new()
            .name("sector-loader".into())
            .spawn(move || {
                loop {
                    let request = {
                        let mut mail = worker.mailbox.lock().unwrap();
                        while !mail.stop && (mail.queue.is_empty() || mail.ready.is_some()) {
                            mail = worker.changed.wait(mail).unwrap();
                        }
                        if mail.stop {
                            return;
                        }
                        let request = mail.queue.pop_front().unwrap();
                        mail.loading = Some((request.id, request.priority));
                        request
                    };
                    let start = Instant::now();
                    let (sector, stages, resources) = load(request.id);
                    let completion = Completion {
                        sector,
                        request,
                        elapsed: start.elapsed(),
                        queued: start - request.enqueued,
                        stages,
                        resources,
                    };
                    {
                        let mut mail = worker.mailbox.lock().unwrap();
                        if mail.stop {
                            return;
                        }
                        mail.loading = None;
                        mail.ready = Some(completion);
                    }
                    wake();
                }
            })?;
        Ok(Self {
            exchange,
            thread: Some(thread),
        })
    }

    fn plan(&self, jobs: &[(u64, Priority)], trace: bool) {
        let mut mail = self.exchange.mailbox.lock().unwrap();
        let time = Instant::now();
        let mut next = VecDeque::new();
        for &(id, priority) in jobs {
            if mail.loading.is_some_and(|loading| loading.0 == id)
                || mail
                    .ready
                    .as_ref()
                    .is_some_and(|done| done.request.id == id)
                || next.iter().any(|request: &Request| request.id == id)
            {
                continue;
            }
            let enqueued = mail
                .queue
                .iter()
                .find(|request| request.id == id)
                .map_or(time, |request| request.enqueued);
            next.push_back(Request {
                id,
                priority,
                enqueued,
            });
        }
        let changed = trace
            && !next
                .iter()
                .map(|r| (r.id, r.priority))
                .eq(mail.queue.iter().map(|r| (r.id, r.priority)));
        let trace_queue =
            changed.then(|| next.iter().map(|r| (r.id, r.priority)).collect::<Vec<_>>());
        let loading = mail.loading;
        mail.queue = next;
        drop(mail);
        self.exchange.changed.notify_one();
        if let Some(queue) = trace_queue {
            eprintln!("Sector requests {queue:?}; loading {loading:?}");
        }
    }

    fn take(&self) -> Option<Completion> {
        let ready = self.exchange.mailbox.lock().unwrap().ready.take();
        if ready.is_some() {
            self.exchange.changed.notify_one();
        }
        ready
    }

    fn pending(&self) -> usize {
        let mail = self.exchange.mailbox.lock().unwrap();
        mail.queue.len() + usize::from(mail.loading.is_some() || mail.ready.is_some())
    }

    fn request_stop(&self) {
        self.exchange.mailbox.lock().unwrap().stop = true;
        self.exchange.changed.notify_one();
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.request_stop();
        // The caller drops the worker after leaving the presentation loop.
        // The only work left is at most the single in-flight import.
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct PrefetchStats {
    pub cache: StreamStats,
    pub prefetch_hits: u64,
    pub prefetch_misses: u64,
    pub required_misses: u64,
    pub obsolete: u64,
    pub pending: usize,
    /// Time a requested view was held waiting for its complete scene. No event-thread wait.
    pub view_hold: Duration,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ViewPreparation {
    pub ready: bool,
    /// Effective scale for rendering and picking this view.
    pub zoom: Zoom,
    pub ordering: Duration,
    pub shading: Duration,
    pub scheduling: Duration,
}

#[derive(PartialEq, Eq)]
struct ViewPlan {
    actor_sectors: Vec<u64>,
    position: (i32, i32),
    viewport: (u32, u32),
    simulation: (u32, u32),
    direction: (i32, i32),
}

/// Runtime actions exposed only through developer-enabled input.
pub enum DeveloperAction {
    ToggleCollision,
}

/// Sound cues emitted by committed gameplay actions.
pub enum SoundEvent {
    Dialogue(Option<String>),
    LevelsGained(usize),
    Inventory(i32),
    Effect(i32),
    EffectVariant { preferred: i32, fallback: i32 },
    Footstep { surface: u8, armor: u8 },
}

/// Owns prepared raster resources on the presentation thread.
pub struct InteractiveWorld {
    pub(super) map: String,
    pub(super) mobile_index: Arc<std::sync::OnceLock<mobile::population::Index>>,
    pub(super) region: SectorRegion,
    pub(super) reference: (u32, u32),
    pub(super) cache: SectorCache,
    worker: Worker,
    resources: (u64, FrameCacheStats),
    pub(super) required: Vec<u64>,
    pub(super) speculative: Vec<u64>,
    ready_plan: Option<ViewPlan>,
    pub(super) view_center: (i32, i32),
    pub(super) viewport: (u32, u32),
    prefetch_hits: u64,
    prefetch_misses: u64,
    required_misses: u64,
    obsolete: u64,
    hold_started: Option<Instant>,
    view_hold: Duration,
    trace: bool,
    pub(super) force_attack: bool,
    cycled_actor: Option<crate::sector::objects::OriginalId>,
    player_started: bool,
    gait_frame: Option<usize>,
    pub(super) sounds: std::collections::VecDeque<SoundEvent>,
    pub(super) transition: Option<(Destination, u8, Option<i32>)>,
    pub(super) pending_use: Option<WorldOrder>,
    pub(super) ability: abilities::UseState,
    pub(super) rest: Option<super::inventory::rest::Rest>,
    pub(super) last_rest: Option<serde_json::Value>,
    bed: Option<WorldOrder>,
    bed_request: bool,
    pub(super) scenery_use: Option<WorldOrder>,
    pub(super) examined: Option<(WorldOrder, bool)>,
    pub(super) examined_item: Option<(String, bool, Option<Arc<Feedback>>)>,
    pub(super) game_second: u64,
    pub(super) npc_request: Option<WorldOrder>,
    pub(super) trade: Option<super::inventory::trade::Merchant>,
    pub(super) identification: Option<super::inventory::trade::Identification>,
    pub(super) dialogue: Option<super::super::dialogue::Conversation>,
    pub(super) farewell: Option<super::npc::Farewell>,
    pub(super) world_map_request: bool,
    pub(super) follower_sheet_request: Option<String>,
    pub(super) schematic_request: Option<String>,
    pub(super) heartbeats: super::heartbeat::Scheduler,
    pub(super) dialogue_status: Option<serde_json::Value>,
    pub(super) follower_aim: Option<(crate::sector::objects::OriginalId, bool)>,
    pub(super) container_request: Option<crate::sector::objects::OriginalId>,
    pub(super) theft: Option<inventory::Theft>,
    pub(super) open_scripted_container: Option<crate::sector::objects::OriginalId>,
    pickup_request: Option<crate::sector::objects::OriginalId>,
    pub(super) route_goal: Option<((u32, u32), bool)>,
    // Front is the *required* endpoint of the current ordinary move. An
    // empty step queue alone can also mean a door, collision or interruption.
    walking: VecDeque<Tile>,
    walk_runs: bool,
    wait_for_door: Option<Duration>,
    pub(super) notice: Option<String>,
    diagnostic_completion: Option<(u64, bool, Duration)>,
}

impl InteractiveWorld {
    pub(super) fn retarget_actor_step(&mut self, old: WorldOrder, new: Option<WorldOrder>) {
        for request in [&mut self.pending_use, &mut self.npc_request] {
            if *request == Some(old) {
                *request = new;
            }
        }
        if let Some(new) = new {
            for aim in self
                .ability
                .request
                .iter_mut()
                .map(|r| &mut r.0)
                .chain(self.ability.casting.iter_mut().map(|c| &mut c.0))
            {
                if let abilities::Aim::Object(key) = aim
                    && *key == old
                {
                    *key = new;
                }
            }
        }
    }

    pub(super) fn new(
        world: WorldStream,
        wake: impl Fn() + Send + 'static,
        trace: bool,
    ) -> io::Result<Self> {
        let WorldStream {
            region,
            viewport,
            mut loader,
            cache,
        } = world;
        let reference = loader.reference;
        let map = loader.map.clone();
        let mobile_index = loader.mobile_index.clone();
        let resources = loader.stats();
        let worker = Worker::start(
            move |id| {
                let (sector, stages) = loader.load(id);
                (sector, stages, loader.stats())
            },
            wake,
        )?;
        Ok(Self {
            map,
            mobile_index,
            region,
            reference,
            cache,
            worker,
            resources,
            required: Vec::new(),
            speculative: Vec::new(),
            ready_plan: None,
            view_center: (0, 0),
            viewport,
            prefetch_hits: 0,
            prefetch_misses: 0,
            required_misses: 0,
            obsolete: 0,
            hold_started: None,
            view_hold: Duration::ZERO,
            trace,
            force_attack: false,
            cycled_actor: None,
            player_started: false,
            gait_frame: None,
            sounds: Default::default(),
            transition: None,
            pending_use: None,
            ability: Default::default(),
            rest: None,
            last_rest: None,
            bed: None,
            bed_request: false,
            scenery_use: None,
            examined: None,
            examined_item: None,
            game_second: 0,
            npc_request: None,
            trade: None,
            identification: None,
            dialogue: None,
            farewell: None,
            world_map_request: false,
            follower_sheet_request: None,
            schematic_request: None,
            heartbeats: Default::default(),
            dialogue_status: None,
            follower_aim: None,
            container_request: None,
            theft: None,
            open_scripted_container: None,
            pickup_request: None,
            route_goal: None,
            walking: VecDeque::new(),
            walk_runs: false,
            wait_for_door: None,
            notice: None,
            diagnostic_completion: None,
        })
    }

    /// Consume one complete import. Only an import needed by the requested view wakes rendering.
    pub fn take_diagnostic_completion(&mut self) -> Option<(u64, bool, Duration)> {
        self.diagnostic_completion.take()
    }

    pub fn receive(&mut self) -> bool {
        let Some(done) = self.worker.take() else {
            return false;
        };
        // A completion can change available entries and speculative eviction.
        self.ready_plan = None;
        let id = done.request.id;
        let required = self.required.contains(&id);
        let wanted = required || self.speculative.contains(&id);
        let start = Instant::now();
        let evictions = self.cache.evictions;
        let accepted = wanted
            && self
                .cache
                .evict(self.cache_capacity(), &self.required, true);
        let (reads, art) = done.resources;
        self.diagnostic_completion = Some((id, accepted, done.elapsed));
        if accepted {
            self.cache
                .entries
                .insert(id, (done.sector, required.then_some(self.cache.step)));
        } else {
            self.obsolete += 1;
        }
        let insertion = start.elapsed();
        if self.trace && self.cache.evictions != evictions {
            eprintln!(
                "Sector cache evictions {}; {} resident",
                self.cache.evictions,
                self.cache.entries.len()
            );
        }
        let report = self
            .cache
            .entries
            .get(&id)
            .map(|(sector, _)| &sector.report);
        if self.trace || report.is_some_and(|r| r.object_list_failed) {
            eprintln!(
                "Sector {id} {:?} complete: accepted {accepted}, queue {:?}, worker {:?}, stages {:?}, VFS +{}, ART reads +{}, decodes +{}, ART resolve {:?}, ART read {:?}, ART decode {:?}, insertion {insertion:?}, {} surfaces, {} diagnostics {}",
                done.request.priority,
                done.queued,
                done.elapsed,
                done.stages,
                reads - self.resources.0,
                art.reads - self.resources.1.reads,
                art.decodes - self.resources.1.decodes,
                art.resolution_time - self.resources.1.resolution_time,
                art.read_time - self.resources.1.read_time,
                art.decode_time - self.resources.1.decode_time,
                report.map_or(0, |r| r.surfaces),
                report.map_or(0, |r| r.diagnostics.len()),
                report
                    .and_then(|r| r.diagnostics.first())
                    .map_or("", String::as_str)
            );
        }
        self.resources = done.resources;
        self.cache.loads += 1;
        accepted && required
    }

    fn cache_capacity(&self) -> usize {
        // Never evict the last presented scene before its replacement is complete.
        let held = self
            .cache
            .active
            .iter()
            .filter(|id| !self.required.contains(id))
            .count();
        CACHE_FLOOR.max(self.required.len() + held + self.speculative.len())
    }
    pub fn prepare(
        &mut self,
        camera: &Camera,
        viewport: (u32, u32),
        direction: (i32, i32),
    ) -> Result<ViewPreparation, String> {
        self.prepare_view(camera, viewport, crate::camera::Zoom::One, direction)
    }

    /// Camera magnification affects visibility, never the size of the
    /// gameplay viewport used by scripts, NPC schedules and generators.
    pub fn prepare_view(
        &mut self,
        camera: &Camera,
        surface: (u32, u32),
        zoom: Zoom,
        direction: (i32, i32),
    ) -> Result<ViewPreparation, String> {
        let Some(minimum) = minimum_zoom(surface) else {
            // A minimized or unrenderable surface cannot replace the last scene.
            return Ok(ViewPreparation::default());
        };
        let zoom = zoom.max(minimum);
        let logical = zoom.logical(surface);
        let viewport = (logical.0.max(surface.0), logical.1.max(surface.1));
        let begin = Instant::now();
        if self
            .worker
            .thread
            .as_ref()
            .is_some_and(JoinHandle::is_finished)
        {
            return Err("sector preparation worker stopped".into());
        }
        let position = camera.position();
        // A detached camera may leave the moving actor and its next step off-screen.
        let mut actor_sectors = Vec::new();
        for (x, y) in self
            .cache
            .player
            .iter()
            .map(|p| p.tile())
            .chain(self.party_navigation_tiles())
        {
            for id in [
                (x.saturating_sub(1), y.saturating_sub(1)),
                (x.saturating_sub(1), y.saturating_add(1)),
                (x.saturating_add(1), y.saturating_sub(1)),
                (x.saturating_add(1), y.saturating_add(1)),
            ]
            .map(tile_sector_id)
            {
                if !actor_sectors.contains(&id) {
                    actor_sectors.push(id);
                }
            }
        }
        let plan = ViewPlan {
            actor_sectors,
            position,
            viewport,
            simulation: surface,
            direction,
        };
        if self.ready_plan.as_ref() == Some(&plan) {
            return Ok(ViewPreparation {
                ready: true,
                zoom,
                scheduling: begin.elapsed(),
                ..ViewPreparation::default()
            });
        }
        let baseline = self.region.needed(self.reference, position, surface)?;
        let mut simulation = baseline.as_slice().to_vec();
        for &id in &plan.actor_sectors {
            if !simulation.contains(&id)
                && let Some(c) = Coordinates::from_id(id)
                && (self.region.first.x..=self.region.last.x).contains(&c.x)
                && (self.region.first.y..=self.region.last.y).contains(&c.y)
            {
                simulation.push(id);
            }
        }
        let mut sectors = simulation.clone();
        if viewport != surface {
            let needed = self.region.needed(self.reference, position, viewport)?;
            sectors.extend(
                needed
                    .as_slice()
                    .iter()
                    .filter(|id| !simulation.contains(id)),
            );
        }
        let next = sectors.as_slice();
        for id in next.iter().filter(|id| !self.required.contains(id)) {
            if let Some((_, touched)) = self.cache.entries.get(id) {
                self.cache.hits += 1;
                self.prefetch_hits += u64::from(touched.is_none());
                if self.trace && touched.is_none() {
                    eprintln!("Sector {id} prefetch hit at camera {position:?}");
                }
            } else {
                self.required_misses += 1;
                self.prefetch_misses += u64::from(self.speculative.contains(id));
            }
        }
        self.required.clear();
        self.required.extend_from_slice(next);
        let ready = next.iter().all(|id| self.cache.entries.contains_key(id));
        let active_elsewhere = self
            .cache
            .active
            .iter()
            .filter(|id| !next.contains(id))
            .count();
        if next.len() + active_elsewhere + WALK_SECTORS + SPECULATIVE_LIMIT > MAX_RESIDENT_SECTORS {
            return Err("view and party exceed the sector residency budget".into());
        }
        let start = Instant::now();
        // The baseline can cross a sector edge inside an unchanged overview.
        // A change in worker priority alone does not require re-sorting and
        // re-lighting the entire scene.
        let same_scene = active_elsewhere == 0 && self.cache.active.len() == next.len();
        if ready {
            self.viewport = surface;
            self.view_center = position;
            if same_scene && self.cache.simulation_sectors() != simulation {
                self.cache.step += 1;
            }
            let active = if same_scene {
                &self.cache.active[..]
            } else {
                next
            };
            self.cache.simulation = (simulation != active).then_some(simulation);
        }
        let shading = if ready && !same_scene {
            self.cache.activate(next)
        } else {
            Duration::ZERO
        };
        let ordering = start.elapsed().saturating_sub(shading);
        if ready {
            if let Some(start) = self.hold_started.take() {
                let hold = start.elapsed();
                self.view_hold += hold;
                if self.trace {
                    eprintln!(
                        "World view became ready after {hold:?}; event-thread loading wait 0ns"
                    );
                }
            }
        } else if self.hold_started.is_none() {
            self.hold_started = Some(Instant::now());
        }
        let mut free = WALK_SECTORS;
        // Keep already validated legs ahead of speculative camera loads.
        // Never activate their actors or displace the current view for them.
        if !self.walking.is_empty()
            && let Some(player) = &self.cache.player
        {
            let mut from = player.tile();
            for &to in &self.walking {
                for id in walk_sector_span(from, to) {
                    if free > 0
                        && self.cache.entries.contains_key(&id)
                        && !self.cache.active.contains(&id)
                        && !self.required.contains(&id)
                    {
                        self.required.push(id);
                        free -= 1;
                    }
                }
                from = to;
            }
        }
        self.speculative = predict(
            self.region,
            self.reference,
            position,
            viewport,
            direction,
            next,
        );
        self.speculative
            .retain(|id| !self.cache.active.contains(id));
        self.speculative.retain(|id| !self.required.contains(id));
        let mut jobs = Vec::with_capacity(next.len() + SPECULATIVE_LIMIT);
        jobs.extend(
            next.iter()
                .filter(|id| !self.cache.entries.contains_key(id))
                .map(|&id| (id, Priority::Required)),
        );
        jobs.extend(
            self.speculative
                .iter()
                .filter(|id| !self.cache.entries.contains_key(id))
                .map(|&id| (id, Priority::Prefetch)),
        );
        self.worker.plan(&jobs, self.trace);
        self.ready_plan = ready.then_some(plan);
        Ok(ViewPreparation {
            ready,
            zoom,
            ordering,
            shading,
            scheduling: begin.elapsed().saturating_sub(ordering + shading),
        })
    }

    pub fn stats(&self) -> PrefetchStats {
        PrefetchStats {
            cache: self.cache.stats(self.resources),
            prefetch_hits: self.prefetch_hits,
            prefetch_misses: self.prefetch_misses,
            required_misses: self.required_misses,
            obsolete: self.obsolete,
            pending: self.worker.pending(),
            view_hold: self.view_hold,
        }
    }

    pub fn visible(
        &self,
        camera: &Camera,
        viewport: (u32, u32),
    ) -> impl Iterator<Item = SpriteDraw<'_>> {
        self.cache.visible(camera, viewport)
    }

    pub fn dynamic_light(&self, slot: usize) -> Option<DynamicLightState> {
        self.cache.dynamic.get(slot).map(|light| light.state)
    }

    pub fn set_dynamic_light(
        &mut self,
        slot: usize,
        state: DynamicLightState,
    ) -> Result<LightUpdate, &'static str> {
        if self.region.camera(state.tile).is_none() {
            return Err("light position is outside the world region");
        }
        self.cache.set_dynamic(slot, state)
    }

    pub fn playing(&self) -> bool {
        self.cache.player.is_some()
    }

    /// Compose the camera and player raster at the same simulation timestamp.
    pub fn game_clock(&self) -> Option<crate::content::travel::Clock> {
        self.playing()
            .then(|| crate::content::travel::Clock::new(self.cache.hour))
    }

    pub fn player_facing(&self) -> Option<u8> {
        self.cache.player.as_ref().map(Player::facing)
    }

    pub fn set_game_hour(&mut self, hour: u8) -> bool {
        self.cache.set_game_hour(hour)
    }

    pub fn camera_offset(&self, camera: &Camera, tile: (u32, u32)) -> Option<(i32, i32)> {
        let (x, y) = project_world_tile(tile, self.reference)?;
        let (cx, cy) = camera.position();
        Some((cx.checked_sub(x)?, cy.checked_sub(y)?))
    }

    pub fn follow_player(&self, elapsed: Duration, camera: &mut Camera) {
        if let Some(player) = &self.cache.player {
            camera.follow(player.sample(elapsed).anchor);
        }
    }

    pub fn focus_actor(&self, key: &str, camera: &mut Camera) {
        if let Ok(order) = self.active_npc(key)
            && let Some((_, tile)) = self.cache.npc(order)
            && let Some(anchor) = project_world_tile(tile, self.reference)
        {
            camera.follow(anchor);
        }
    }

    /// Player's committed world tile and its authored sector town-map ID.
    pub fn player_map_position(&self) -> Option<((u32, u32), u32)> {
        let tile = self.cache.player.as_ref()?.tile();
        let (sector, _) = self.cache.entries.get(&tile_sector_id(tile))?;
        Some((tile, sector.townmap))
    }

    pub fn sound_location(&self) -> Option<(&str, Option<[i32; 2]>, u8)> {
        let player = self.cache.player.as_ref()?;
        let id = tile_sector_id(player.tile());
        let (sector, _) = self.cache.entries.get(&id)?;
        let defaults = (sector.sound_schemes != [0; 2]).then_some(sector.sound_schemes);
        let scripts = &self.cache.scripts;
        let schemes = scripts
            .sound_scheme
            .filter(|_| {
                scripts.last_sector.as_ref().is_some_and(|(map, old)| {
                    map == &self.map && (*old == id || defaults.is_none())
                })
            })
            .or(defaults);
        Some((&self.map, schemes, self.cache.hour))
    }

    pub(super) fn queue_sound(&mut self, sound: SoundEvent) {
        if self.sounds.len() < 64 {
            self.sounds.push_back(sound);
        }
    }

    pub fn take_sounds(&mut self) -> impl Iterator<Item = SoundEvent> + '_ {
        let levels = std::mem::take(&mut self.cache.inventory.pending_level_sounds);
        self.sounds
            .drain(..)
            .chain((levels > 0).then_some(SoundEvent::LevelsGained(levels)))
    }

    pub fn player_wait(&self, now: Duration) -> Option<Duration> {
        self.ability
            .finish_at
            .or(self.ability.casting.map(|(_, _, due)| due))
            .map(|due| due.saturating_sub(now))
    }

    pub fn player_moving(&self) -> bool {
        !self.walking.is_empty()
            || self.pending_use.is_some()
            || self.ability.request.is_some()
            || self.ability.casting.is_some()
            || self.wait_for_door.is_some()
            || self.cache.player.as_ref().is_some_and(Player::moving)
    }

    pub fn start_player(&mut self) -> Result<(), String> {
        self.start_player_with(SectorCache::validate_arrival)
    }

    /// CE places teleported objects at the scripted location, including on an
    /// object. Loading a saved player restores the same occupied location.
    pub fn start_placed_player(&mut self) -> Result<(), String> {
        self.start_player_with(SectorCache::validate_placed_position)
    }

    fn start_player_with(
        &mut self,
        validate: fn(&SectorCache, Tile) -> Result<(), String>,
    ) -> Result<(), String> {
        if self.player_started {
            return Ok(());
        }
        if let Some(player) = &self.cache.player {
            validate(&self.cache, player.tile()).map_err(|error| {
                format!("{error}; choose another starting tile with --center X Y")
            })?;
        }
        self.cache.update_character_sector();
        self.player_started = true;
        Ok(())
    }

    pub(super) fn in_script_vicinity(&self, at: (u32, u32), tile: (u32, u32)) -> bool {
        self.cache.simulates(tile) && super::heartbeat::in_vicinity(self.viewport, at, tile)
    }
    pub fn set_force_attack(&mut self, held: bool) {
        self.force_attack = held;
    }

    // Keep CE's frontmost opaque hit as the default. Within an unoccluded
    // stack of actors the player can select another identity before acting.
    fn pointer_target(
        &self,
        point: (i64, i64),
        elapsed: Duration,
        cycle: bool,
    ) -> Option<WorldOrder> {
        let mut hits = self
            .cache
            .raster_hits(point, self.reference, elapsed, false);
        let front = hits.next()?;
        let actors = &self.cache.active_actors;
        let Some(front_id) = actors.get(&front) else {
            return Some(front);
        };
        if !cycle && self.cycled_actor.is_none() {
            return Some(front);
        }
        let mut stack = std::iter::once(front).chain(hits.take_while(|k| actors.contains_key(k)));
        let selected = self.cycled_actor.as_ref().unwrap_or(front_id);
        let current = stack
            .find(|k| actors.get(k) == Some(selected))
            .unwrap_or(front);
        Some(if cycle {
            stack.next().unwrap_or(front)
        } else {
            current
        })
    }

    pub fn cycle_hovered_actor(
        &mut self,
        screen: (u32, u32),
        size: (u32, u32),
        camera: &Camera,
        elapsed: Duration,
    ) {
        if self.ability.selected.is_some() || self.follower_aim.is_some() {
            return;
        }
        let Some(point) = pointer_pixel(screen, size, camera) else {
            return;
        };
        let target = self.pointer_target(point, elapsed, true);
        self.cycled_actor = target.and_then(|k| self.cache.active_actors.get(&k).copied());
        if self.cycled_actor.is_some() {
            self.cache.hover = target;
        }
    }

    // As in CE target.c, an opaque pixel supplies a candidate, not an
    // accepted descriptor. Merge the separately drawn PC at its draw depth.
    fn ability_pick(
        &self,
        reader: &mut InventoryReader,
        method: abilities::Method,
        point: (i64, i64),
        elapsed: Duration,
    ) -> Option<(abilities::Aim, Option<WorldOrder>)> {
        use abilities::{Aim, Method};
        if self.ability.casting.is_some()
            || self.ability.request.is_some()
            || self.cache.roof_hit(point, self.reference)
        {
            return None;
        }
        let ground = |reader: &mut InventoryReader| {
            crate::isometric::world_tile_at_pixel(point, self.reference)
                .filter(|&tile| {
                    self.cache
                        .simulation_sectors()
                        .contains(&tile_sector_id(tile))
                })
                .map(Aim::Tile)
                .filter(|&a| reader.accepts_aim(self, method, a))
                .map(|a| (a, None))
        };
        if matches!(method, Method::Spell(id) | Method::Scroll(_, id) if self.aims_at_ground(id)) {
            return ground(reader);
        }
        let pixel = Viewport::new((point.0.try_into().ok()?, point.1.try_into().ok()?), (1, 1));
        let mut player = self
            .cache
            .player_draw(pixel, elapsed)
            .filter(|(_, draw)| interaction::hits_scaled(draw.sprite, (0, 0), draw.scale))
            .map(|(key, _)| key);
        for key in self
            .cache
            .raster_hits(point, self.reference, elapsed, false)
        {
            if let Some(pc) = player.filter(|&pc| pc > key) {
                if reader.accepts_aim(self, method, Aim::Player) {
                    return Some((Aim::Player, Some(pc)));
                }
                player = None;
            }
            if self.cache.simulates((key.1.2, key.1.1))
                && reader.accepts_aim(self, method, Aim::Object(key))
            {
                return Some((Aim::Object(key), Some(key)));
            }
        }
        if let Some(pc) = player
            && reader.accepts_aim(self, method, Aim::Player)
        {
            return Some((Aim::Player, Some(pc)));
        }
        if matches!(method, Method::Explosive(_) | Method::Skill(15)) {
            return ground(reader);
        }
        None
    }

    pub fn set_player_destination(
        &mut self,
        screen: (u32, u32),
        size: (u32, u32),
        presented: &Camera,
        run: bool,
        elapsed: Duration,
        reader: Option<&mut InventoryReader>,
    ) {
        if !self.player_started {
            return;
        }
        let Some(point) = pointer_pixel(screen, size, presented) else {
            return;
        };
        if let Some((id, attack)) = self.follower_aim.take() {
            let picked = self
                .cache
                .pick_raster(point, self.reference, elapsed, false)
                .and_then(|k| self.cache.npc(k))
                .map(|(r, _)| r.id);
            let tile = crate::isometric::world_tile_at_pixel(point, self.reference);
            if let Err(e) = self.complete_follower_order(id, attack, picked, tile) {
                self.notice = Some(e);
            }
            return;
        }
        if let Some(method) = self.ability.selected {
            if self.ability.casting.is_some() || self.ability.request.is_some() {
                return;
            }
            if let Some(reason) = self.incapacity() {
                self.ability.reject(method, reason);
                return;
            }
            let Some((aim, _)) = reader.and_then(|r| self.ability_pick(r, method, point, elapsed))
            else {
                self.cache.hover = None;
                self.ability.pointer_valid = false;
                self.ability.reject(
                    method,
                    match method {
                        abilities::Method::PickLocks(_) => "Select a portal or container",
                        abilities::Method::Consumable(_) => {
                            "Select a living recipient within reach"
                        }
                        abilities::Method::Explosive(_) => "Device target is out of reach",
                        _ => "Invalid target or outside reach",
                    },
                );
                return;
            };
            self.cancel_route_keep_spell();
            let (abilities::Method::PickLocks(_), abilities::Aim::Object(key)) = (method, aim)
            else {
                self.ability.request = Some((aim, method));
                return;
            };
            if self.cache.approach(key, run).is_none() {
                self.ability.reject(method, "Cannot reach the lock");
            } else {
                self.pending_use = Some(key);
                self.ability.pending = Some(method);
            }
            return;
        }
        self.cancel_player_route();
        if let Some(reason) = self.incapacity() {
            self.notice = Some(reason.into());
            return;
        }
        self.ability.clear_feedback();
        let picked = self.pointer_target(point, elapsed, false);
        if let Some(key) = picked
            && self.combat_click(key)
        {
            return;
        }
        if self.force_attack && self.combat_ready() {
            self.notice = Some("Select an eligible target to attack".into());
            return;
        }
        if let Err(reason) =
            self.cache
                .inventory
                .combat
                .check(None, 1, self.character_statistics().current_fatigue)
        {
            self.notice = Some(reason);
            return;
        }

        if !self.cache.collision_disabled
            && let Some(key) = picked.filter(|&k| self.cache.interactable(k))
        {
            self.approach_interaction(key, run);
            return;
        }
        let tile = crate::isometric::world_tile_at_pixel(point, self.reference);
        if let Some(tile) = tile {
            self.route_to(tile, run);
        }
    }

    pub(in crate::content::world) fn approach_interaction(&mut self, key: WorldOrder, run: bool) {
        if matches!(
            self.cache.target(key).map(|target| &target.action),
            Some(interaction::Action::Npc(_))
        ) {
            self.dialogue_status = None;
            self.follower_sheet_request = None;
            self.schematic_request = None;
        }
        let steps = self.cache.approach(key, run);
        self.pending_use = steps.map(|_| key);
        if steps.is_none() {
            self.notice = Some("cannot reach the object".into());
        }
        if self.trace {
            eprintln!("Use target {key:?}: {steps:?} steps");
        }
    }

    pub fn update_hover(
        &mut self,
        cursor: Option<(u32, u32)>,
        viewport: (u32, u32),
        camera: &Camera,
        elapsed: Duration,
        reader: Option<&mut InventoryReader>,
    ) -> bool {
        let mut valid = false;
        let target = cursor
            .and_then(|screen| pointer_pixel(screen, viewport, camera))
            .and_then(|point| {
                if let Some(method) = self.ability.selected {
                    let (_, key) = self.ability_pick(reader?, method, point, elapsed)?;
                    valid = true;
                    return key;
                }
                let key = self.pointer_target(point, elapsed, false)?;
                if self.force_attack && self.combat_ready() {
                    return self.can_attack(key).then_some(key);
                }
                if self.cache.structure(key).is_some_and(|s| {
                    s.category == 3 && s.fields.description.is_some_and(|id| id != 0)
                }) {
                    return Some(key);
                }
                (self.cache.interactable(key)
                    && !matches!(
                        self.cache.target(key)?.action,
                        interaction::Action::Unsupported(_)
                    ))
                .then_some(key)
            });
        if self.cycled_actor != target.and_then(|k| self.cache.active_actors.get(&k).copied()) {
            self.cycled_actor = None;
        }
        let changed = std::mem::replace(&mut self.cache.hover, target) != target;
        let cursor_changed = std::mem::replace(&mut self.ability.pointer_valid, valid) != valid;
        if changed {
            self.ability.end_examination();
            self.examined = None;
        }
        changed || cursor_changed
    }

    fn route_to(&mut self, tile: (u32, u32), run: bool) {
        let result = self.cache.plan_route(tile, run);
        if self.trace {
            eprintln!("Player target {tile:?}: {result:?}, running {run}");
        }
        match result {
            Ok((_, key)) => {
                self.pending_use = key;
                self.route_goal = key.map(|_| (tile, run));
            }
            Err(reason) => {
                self.cancel_route_goal();
                self.notice = Some(reason);
            }
        }
    }

    pub fn walk_to_tile(&mut self, tile: (u32, u32), run: bool) -> Result<(), String> {
        if self.unconscious() || self.dialogue.is_some() {
            return Err("Player cannot walk now".into());
        }
        self.cancel_player_route();
        let (_, door) = self.cache.plan_route(tile, run)?;
        self.pending_use = door;
        self.route_goal = door.map(|_| (tile, run));
        Ok(())
    }

    pub const WALKING_LIMIT: usize = 6;

    /// Ask the ordinary sector worker for the collision data between two
    /// atlas points, without activating a remote scene or revealing the map.
    /// A pending request is retried on sector completion. The next camera
    /// prepare replaces these reservations, including after a cancelled plot.
    pub fn preview_walk_segment(&mut self, route: &[Tile]) -> Option<bool> {
        let [.., from, to] = *route else {
            return Some(false);
        };
        // Rebuild the footprint from the retained points. A rejected or
        // removed leg must not exhaust the cache budget for the next click.
        if route.len() > Self::WALKING_LIMIT + 1 {
            return Some(false);
        }
        let mut sectors = self.cache.active.clone();
        for (&a, &b) in route.iter().zip(&route[1..]) {
            if a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)) > 200 || self.region.camera(b).is_none() {
                return Some(false);
            }
            for id in walk_sector_span(a, b) {
                if !sectors.contains(&id) {
                    sectors.push(id);
                }
            }
        }
        let jobs: Vec<_> = sectors
            .iter()
            .filter(|id| !self.cache.entries.contains_key(id))
            .map(|&id| (id, Priority::Required))
            .collect();
        if !jobs.is_empty()
            && (sectors.len() > self.cache.active.len() + WALK_SECTORS
                || self
                    .worker
                    .thread
                    .as_ref()
                    .is_none_or(JoinHandle::is_finished))
        {
            return Some(false);
        }
        self.ready_plan = None;
        self.speculative.clear();
        self.required = sectors;
        self.worker.plan(&jobs, self.trace);
        jobs.is_empty().then(|| self.can_walk_segment(from, to))
    }

    /// Validate the complete leg, including the edges beyond an openable
    /// door. CE sub_44EB40 supplies a 200-rotation animation path.
    pub fn can_walk_segment(&self, from: Tile, to: Tile) -> bool {
        from != to
            && self
                .cache
                .player_path(from, to, true)
                .is_ok_and(|steps| steps.len() <= 200)
    }

    pub fn walk_waypoints(&mut self, points: &[Tile], run: bool) -> Result<(), String> {
        if !(1..=Self::WALKING_LIMIT).contains(&points.len())
            || self.walk_interrupted()
            || self.selecting_spell_destination()
        {
            return Err("Cannot start a walking route now".into());
        }
        let mut from = self
            .cache
            .player
            .as_ref()
            .ok_or("no active player")?
            .route_origin();
        for &to in points {
            if !self.can_walk_segment(from, to) {
                return Err("Walking route is blocked".into());
            }
            from = to;
        }
        self.walk_to_tile(points[0], run)?;
        self.walking.extend(points);
        self.walk_runs = run;
        Ok(())
    }

    fn walk_interrupted(&self) -> bool {
        self.combat_blocks_travel()
            || self.dialogue.is_some()
            || self.transition.is_some()
            || self.rest_deadline().is_some()
            || self.script_fade_pending()
    }

    pub(super) fn cancel_route_keep_spell(&mut self) -> Option<abilities::Method> {
        let selected = self.ability.selected.take();
        self.cancel_player_route();
        self.ability.selected = selected.filter(|m| !m.is_skill());
        selected
    }

    pub fn cancel_player_route(&mut self) {
        self.cache.remove_cast_overlay();
        self.ability.cancel();
        self.npc_request = None;
        self.cancel_movement_order();
    }

    pub(super) fn cancel_route_goal(&mut self) {
        self.route_goal = None;
        self.walking.clear();
    }

    fn cancel_movement_order(&mut self) {
        self.cancel_route_goal();
        if let Some(theft) = &mut self.theft {
            theft.cancel_approach();
        }
        self.cache.inventory.combat.object_request = None;
        self.cache.inventory.combat.repeat_structure = None;
        self.cache.inventory.combat.request = None;
        self.pending_use = None;
        self.wait_for_door = None;
        if let Some(player) = &mut self.cache.player {
            player.cancel_route();
        }
    }

    pub(in crate::content::world) fn interrupt_player_movement(&mut self) {
        self.cancel_player_route();
        self.stop_stride();
    }

    fn stop_stride(&mut self) {
        if let Some(player) = &mut self.cache.player {
            // A stride commits its destination and tile-entry scripts only at its end.
            player.relocate(player.tile());
        }
    }

    pub(super) fn interrupt_entangled_movement(&mut self) -> bool {
        // player_moving() also includes stationary Use and casting. Only interrupt
        // a physical path (including a wait to cross an opening door).
        if (self.route_goal.is_some() || self.cache.player.as_ref().is_some_and(Player::moving))
            && prevents_movement(self.cache.player_spell_flags())
        {
            if self.ability.pending.is_some() {
                self.ability.cancel();
            }
            self.cancel_movement_order();
            self.stop_stride();
            return true;
        }
        false
    }

    pub fn take_bed_request(&mut self) -> bool {
        std::mem::take(&mut self.bed_request)
    }
    pub(super) fn validate_bed(&mut self, vfs: &mut Vfs, commit: bool) -> Result<(), String> {
        let target = self
            .bed
            .and_then(|key| self.cache.target(key))
            .ok_or("Bed is unavailable")?;
        let interaction::Action::Bed { handler, occupied } = &target.action else {
            return Err("Bed is unavailable".into());
        };
        let tile = self
            .cache
            .player
            .as_ref()
            .ok_or("Player unavailable")?
            .tile();
        if tile.0.abs_diff(target.tile.0) + tile.1.abs_diff(target.tile.1) > 1 {
            return Err("Cannot reach the bed".into());
        }
        let staged = interaction::bed_access(
            handler,
            self.cache.hour,
            &self.cache.scripts,
            target.tile,
            tile,
            vfs,
            self.character_statistics().gender == 0,
        )?;
        if *occupied {
            return Err("That bed is occupied.".into());
        }
        if commit {
            self.cache
                .inventory
                .apply_quest_rewards(&staged.quests, &self.cache.scripts.quests)?;
            self.cache.replace_scripts(staged);
        }
        Ok(())
    }
    pub fn take_container_request(&mut self) -> Option<String> {
        self.container_request.take().map(|id| id.key())
    }

    pub fn close_container_access(&mut self) {
        self.open_scripted_container = None;
    }

    pub fn take_pickup_request(&mut self) -> Option<String> {
        self.pickup_request.take().map(|id| id.key())
    }

    pub fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    pub fn door_states(&self) -> &DoorStates {
        &self.cache.door_states
    }

    pub fn take_door_states(&mut self) -> DoorStates {
        std::mem::take(&mut self.cache.door_states)
    }

    pub fn restore_door_states(&mut self, states: DoorStates) {
        self.cache.door_states = states;
        if !self.cache.active.is_empty() {
            self.cache.activate(&self.cache.active.clone());
        }
    }

    pub(super) fn queue_transition(&mut self, dest: Destination, arrival_eye: Option<i32>) {
        self.transition = Some((dest, self.player_facing().unwrap_or(4), arrival_eye))
    }
    pub fn take_transition(&mut self) -> Option<(Destination, u8)> {
        self.take_transition_with_effect().map(|(d, f, _)| (d, f))
    }

    /// CE dispatches tile entry after moving the PC or loading the teleported PC on a new map.
    pub fn enter_teleport_tile(&mut self, previous: &Self) {
        if let (Some(from), Some(to)) = (&previous.cache.player, &self.cache.player)
            && (self.map != previous.map || from.tile() != to.tile())
        {
            self.cache.queue_tile_entry(
                to.tile(),
                super::super::script::Actor::Player,
                self.map == previous.map,
            );
        }
    }

    pub fn finish_script_journey(
        &mut self,
        clock: &mut crate::content::travel::Clock,
        dest: Destination,
    ) {
        if let Some(journey) = self.cache.scripts.journey.filter(|j| j.destination == dest) {
            clock.advance_seconds(journey.seconds);
            if journey.sound > 0 {
                self.queue_sound(SoundEvent::Effect(journey.sound));
            }
            self.cache.scripts.journey = None;
        }
    }
    pub fn take_transition_with_effect(&mut self) -> Option<(Destination, u8, Option<i32>)> {
        self.transition.take()
    }

    pub fn debug_navigation(&self) -> serde_json::Value {
        let hovered_item = self
            .cache
            .hover
            .and_then(|key| match self.cache.target(key)?.action {
                interaction::Action::Pickup(id) => Some(id.key()),
                _ => None,
            });
        serde_json::json!({
            "combat":self.combat_report(),"ability": self.ability.diagnostic(), "magick":self.cache.inventory.magick.report(),
            "spell_effects":self.cache.effect_report(), "spell_models":self.cache.spell_models(),
            "hovered_lock":self.cache.hover.and_then(|k| self.lock_id(k)).map(|id|id.label()),
            "hovered_item":hovered_item,
            "hovered_npc":self.hovered_npc(),
            "moving":self.player_moving(),
            "destination":self.route_goal.map(|goal|goal.0).or_else(||self.cache.player.as_ref()?.route_destination()),
            "pending_interaction":self.pending_use.map(|key|key.1.6.unwrap_or(key.1.5)),
            "pending_transition":self.transition.map(|(dst,facing,_)| (dst,facing)),
        })
    }

    pub fn collision_bypassed(&self) -> bool {
        self.cache.collision_disabled
    }

    /// Returns whether collision is disabled after the action.
    pub fn developer_action(&mut self, action: DeveloperAction) -> Result<bool, String> {
        match action {
            DeveloperAction::ToggleCollision => {
                let player = self.cache.player.as_ref().ok_or("player is unavailable")?;
                if self.cache.collision_disabled
                    && !collision::can_stand(SectorCache::player_cell(
                        &self.cache.entries,
                        &self.cache.door_states,
                        player.route_origin(),
                    ))
                {
                    return Err(
                        "Collision disabled: move onto a traversable tile before restoring it"
                            .into(),
                    );
                }
                self.cancel_player_route();
                self.cache.hover = None;
                self.cache.collision_disabled = !self.cache.collision_disabled;
                Ok(self.cache.collision_disabled)
            }
        }
    }

    pub fn advance_player<'a>(
        &mut self,
        now: Duration,
        camera: impl Into<Option<&'a mut Camera>>,
    ) -> bool {
        let camera = camera.into();
        let stationary_camera = camera.is_none();
        if !self.player_started {
            return false;
        }
        if !self.walking.is_empty() && self.walk_interrupted() {
            self.interrupt_player_movement();
            return true;
        }
        if self.interrupt_entangled_movement() {
            return true;
        }
        if self.cache.inventory.character.fatigue_damage > 0
            && self.player_moving()
            && self.unconscious()
        {
            self.interrupt_player_movement();
            return true;
        }
        if self.cache.inventory.combat.blocks_gait(None, now) {
            return false;
        }
        if self.wait_for_door.is_some_and(|deadline| now >= deadline) {
            self.wait_for_door = None;
            if let Some((tile, run)) = self.route_goal.take() {
                self.route_to(tile, run);
            }
        }
        let before = self.cache.player.as_ref().map(|p| {
            let pose = p.sample(now);
            (pose.anchor, Arc::as_ptr(pose.asset), p.tile(), p.facing())
        });
        if !self.cache.collision_disabled
            && let Some(p) = self.cache.player.as_ref()
        {
            if p.in_stride()
                && self.cache.player_spell_flags() & 6 == 0
                && self.cache.floor_trap(p.route_origin()).is_some()
            {
                self.cancel_player_route();
            } else if let Some(trap) = p
                .next_step(now)
                .and_then(|(_, tile, _)| self.cache.floor_trap(tile))
                .cloned()
                && self.cache.spot_player_trap(&trap)
            {
                self.cancel_player_route();
                self.ability.message = "You have spotted a trap!".into();
                self.cache.activate(&self.cache.active.clone());
                return true;
            }
        }
        let Some(anchor) = self.cache.update_player(now, self.route_goal.is_some()) else {
            return false;
        };
        if self.combat_ap() == Some(0)
            && self
                .cache
                .player
                .as_ref()
                .is_some_and(Player::has_planned_steps)
        {
            // Only the paid step belongs to this turn. Drop its unreachable
            // continuation (including an interaction at the end of the path).
            self.cancel_route_keep_spell();
        }
        let pose = self.cache.player.as_ref().unwrap().sample(now);
        let camera_changed = camera.is_some_and(|camera| {
            let previous = camera.position();
            camera.follow(anchor);
            previous != anchor
        });
        let changed = camera_changed
            || before.is_some_and(|(previous, asset, tile, _)| {
                previous != anchor || asset != Arc::as_ptr(pose.asset) || tile != pose.tile
            });
        let player = self.cache.player.as_ref().unwrap();
        let facing_now = player.facing();
        let moving = player.moving();
        let gait_frame = pose.gait_frame;
        let (x, y) = pose.tile;
        let footstep = if self.gait_frame != gait_frame && matches!(gait_frame, Some(3 | 8)) {
            let surface = self
                .cache
                .entries
                .get(&tile_sector_id(pose.tile))
                .and_then(|(sector, _)| sector.sound_surfaces.as_ref())
                .map_or(0, |tiles| tiles[((y & 63) * 64 + (x & 63)) as usize]);
            Some(SoundEvent::Footstep {
                surface,
                armor: ((player.appearance.art >> 20) & 15) as u8,
            })
        } else {
            None
        };
        self.gait_frame = gait_frame;
        if let Some((_, _, tile, facing)) = before
            && tile != player.tile()
        {
            if !self.cache.collision_disabled {
                self.transition = self
                    .cache
                    .jumps
                    .get(&player.tile())
                    .copied()
                    .map(|dst| (dst, facing, None));
            }
            if self.trace {
                eprintln!(
                    "Player entered tile {:?}, camera {anchor:?}, ART {}",
                    player.tile(),
                    pose.asset.source.virtual_path
                );
            }
            self.cache.refresh_roofs();
        }
        if let Some(footstep) = footstep {
            self.queue_sound(footstep);
        }
        if let Some(&goal) = self.walking.front() {
            if self.transition.is_some() {
                self.cancel_movement_order();
            } else if !moving && self.route_goal.is_none() {
                if self.cache.player.as_ref().unwrap().tile() != goal {
                    self.cancel_movement_order();
                    self.notice = Some("Walking route is blocked".into());
                } else {
                    self.walking.pop_front();
                    if let Some(&next) = self.walking.front() {
                        if self.can_walk_segment(goal, next) {
                            self.route_to(next, self.walk_runs);
                        } else {
                            self.cancel_movement_order();
                            self.notice = Some("Walking route is blocked".into());
                        }
                    }
                }
                // A new leg may have armed a door use. Its approach hasn't
                // run yet, so the previous leg's idle state cannot fire it.
                return true;
            }
        }
        if self.transition.is_none()
            && !moving
            && let Some(key) = self.pending_use.take()
        {
            if self.ability.pending.is_some_and(|m| m.is_skill()) {
                let training = (self.cache.inventory.character.tech_skills[2] >> 6) & 3;
                let started = self.ability.finish_at.is_none();
                let due = self.ability.finish_at.get_or_insert_with(|| {
                    now + Duration::from_secs(if training > 0 { 5 } else { 10 })
                });
                if now < *due {
                    self.ability.message = "Picking lock…".into();
                    self.pending_use = Some(key);
                    return started || changed;
                }
            }
            self.ability.finish_at = None;
            if let Some(method) = self.ability.pending.take() {
                self.ability.request = Some((abilities::Aim::Object(key), method));
                return true;
            }
            match self.cache.target(key).map(|target| &target.action) {
                Some(interaction::Action::SceneryUse(_)) => {
                    self.scenery_use = Some(key);
                    return true;
                }
                Some(interaction::Action::Npc(_) | interaction::Action::Summon(_)) => {
                    self.npc_request = Some(key);
                    return true;
                }
                Some(interaction::Action::Bed { .. }) => {
                    self.bed = Some(key);
                    self.bed_request = true;
                    return true;
                }
                Some(interaction::Action::Container(_)) => {
                    self.scenery_use = Some(key);
                    return true;
                }
                Some(interaction::Action::Door(d))
                    if d.on_use
                        .as_ref()
                        .and_then(|h| h.as_ref().ok())
                        .is_some_and(|h| {
                            if h.1.code().trap_flags().is_none() {
                                return !d.has_destination();
                            }
                            self.cache
                                .scripts
                                .traps
                                .get(&h.0.owner)
                                .is_none_or(|s| s.armed())
                        }) =>
                {
                    self.scenery_use = Some(key);
                    return true;
                }
                Some(interaction::Action::Pickup(id)) => {
                    self.pickup_request = Some(*id);
                    return true;
                }
                _ => {}
            }
            let facing = facing_now;
            let mut sound = None;
            let result = self.cache.use_target(key, now, &mut sound);
            if let Some(id) = sound {
                self.queue_sound(SoundEvent::Effect(id));
            }
            match result {
                Some(Ok(Some(dst))) => self.transition = Some((dst, facing, None)),
                Some(Err(error)) => {
                    self.notice = Some(error);
                    self.cancel_route_goal();
                }
                None => {
                    self.notice = Some("object is unavailable".into());
                    self.cancel_route_goal();
                }
                Some(Ok(None)) => {
                    if let Some(interaction::Action::Door(door)) =
                        self.cache.target(key).map(|target| &target.action)
                    {
                        let state = if self.cache.door_states.is_open(door) {
                            "opened"
                        } else {
                            "closed"
                        };
                        self.notice = Some(format!("{} {state}", door.kind.name()));
                    }
                    self.continue_after_door(key, now);
                }
            }
            return true;
        }
        changed || (stationary_camera && moving)
    }

    pub(super) fn continue_after_door(&mut self, key: WorldOrder, now: Duration) {
        if let Some((tile, run)) = self.route_goal {
            if let Some(delay) = self.cache.door_opening_delay(key, now) {
                self.wait_for_door = Some(now + delay);
            } else {
                self.route_to(tile, run);
            }
        }
    }

    /// Start at the current epoch and report whether the viewport needs redraw.
    pub fn start_walk(&mut self, camera: &Camera, size: (u32, u32), elapsed: Duration) -> bool {
        if !self.cache.start_walk(elapsed) {
            return false;
        }
        let viewport = Viewport::new(camera.position(), size);
        let source = self
            .cache
            .walk_subject
            .as_ref()
            .expect("starting walk subject")
            .0;
        self.cache.ordered[source]
            .visible_at(&viewport, elapsed, self.cache.fidget)
            .is_some()
            || self.cache.walk_delay(&viewport, elapsed).is_some()
    }

    pub fn reset_walk(&mut self) -> bool {
        self.cache.reset_walk()
    }

    pub fn update_walk(&mut self, elapsed: Duration) -> Option<WalkStatus> {
        self.cache.update_walk(elapsed)
    }

    pub fn start_fidget(&mut self, elapsed: Duration) -> bool {
        self.cache.start_fidget(elapsed)
    }

    pub fn turn_fidget(&mut self, step: i8) -> Option<u8> {
        self.cache.turn_fidget(step)
    }

    pub fn toggle_shadows(&mut self) -> Option<bool> {
        self.cache.toggle_shadows()
    }

    pub fn toggle_probe_shadow(&mut self, slot: usize) -> Option<(bool, bool)> {
        self.cache.toggle_probe_shadow(slot)
    }

    pub fn animation_delay(
        &self,
        camera: &Camera,
        size: (u32, u32),
        elapsed: Duration,
    ) -> Option<Duration> {
        self.cache
            .animation_delay(camera, size, elapsed)
            .into_iter()
            .chain(self.combat_text_delay())
            .chain(
                self.farewell
                    .as_ref()
                    .map(|line| line.until.saturating_sub(elapsed)),
            )
            .min()
    }

    pub fn visible_assets_at(
        &self,
        camera: &Camera,
        size: (u32, u32),
        elapsed: Duration,
    ) -> impl Iterator<Item = super::WorldDraw<'_>> {
        self.cache.visible_assets(camera, size, elapsed)
    }

    pub fn visible_modulated_at(
        &self,
        camera: &Camera,
        size: (u32, u32),
        elapsed: Duration,
    ) -> impl Iterator<Item = (SpriteDraw<'_>, crate::compositor::Modulation<'_>)> {
        self.cache.visible_modulated(camera, size, elapsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires the installed original game"]
    fn developer_collision_bypass_crosses_original_tulla_wall_by_mouse() {
        let game = std::env::var_os("ARCANUM_GAME_DIR").expect("set ARCANUM_GAME_DIR");
        let mut vfs = Vfs::from_game(game, crate::vfs::Policy::Ce).unwrap();
        let catalog = crate::content::maps::Catalog::load(&mut vfs).unwrap();
        let map = catalog.find("5000").unwrap();
        let region = map.files(&mut vfs).unwrap().bounds();
        let outside = (28447, 31171);
        let wall = (28446, 31171);
        let inside = (28445, 31171);
        let viewport = (1280, 720);
        let mut camera = region.camera(outside).unwrap();
        let mut stream = WorldStream::new(vfs, map.directory.clone(), region, outside)
            .unwrap()
            .with_player()
            .unwrap();
        stream.prepare(&camera, viewport).unwrap();
        let mut world = stream.into_interactive(|| {}, false).unwrap();
        world.start_player().unwrap();
        let player = |world: &InteractiveWorld| world.player_map_position().unwrap().0;

        assert!(
            world.debug_collision(wall).unwrap().edges[2],
            "original wall edge"
        );
        let click = |world: &mut InteractiveWorld, camera: &Camera, tile, tick| {
            let (x, y) = project_world_tile(tile, outside).unwrap();
            let (cx, cy) = camera.position();
            let point = (
                (x - cx + viewport.0 as i32 / 2) as u32,
                (y - cy + viewport.1 as i32 / 2) as u32,
            );
            world.set_player_destination(point, viewport, camera, false, tick, None);
        };
        assert!(
            world
                .developer_action(DeveloperAction::ToggleCollision)
                .unwrap()
        );
        for (index, target) in [inside, outside].into_iter().enumerate() {
            let start = (index * 4) as u64;
            click(&mut world, &camera, target, Duration::from_secs(start));
            assert!(world.player_moving() && world.pending_use.is_none());
            for t in start..start + 4 {
                world.advance_player(Duration::from_secs(t), &mut camera);
            }
            assert_eq!(player(&world), target);
        }
        assert!(
            !world
                .developer_action(DeveloperAction::ToggleCollision)
                .unwrap()
        );
    }

    #[test]
    #[ignore = "requires the installed original game"]
    fn click_route_opens_original_door_and_waits_before_crossing() {
        let game = std::env::var_os("ARCANUM_GAME_DIR").expect("set ARCANUM_GAME_DIR");
        let from = (103, 98);
        let to = (103, 97);
        let sector = Coordinates { x: 1, y: 1 };
        let region = SectorRegion {
            first: sector,
            last: sector,
        };
        let mut camera = region.camera(from).unwrap();
        let size = (1280, 720);
        let mut world = WorldStream::new(
            Vfs::from_game(game, crate::vfs::Policy::Ce).unwrap(),
            "bates mansion lev 1".into(),
            region,
            from,
        )
        .unwrap()
        .with_player()
        .unwrap();
        world.prepare(&camera, size).unwrap();
        let mut world = world.into_interactive(|| {}, false).unwrap();
        world.start_player().unwrap();

        world.route_to(to, false);
        let door = world.pending_use.unwrap();
        assert_eq!(door.1.6, Some(244));
        world.cancel_player_route();
        assert!(!world.player_moving());
        let now = Duration::ZERO;
        for zoom in crate::camera::Zoom::ALL {
            let viewport = zoom.logical(size);
            let sample = (-42..0)
                .flat_map(|x| (-100..0).map(move |y| (x, y)))
                .map(|(x, y)| {
                    let (u, v) =
                        zoom.anchor((x + (viewport.0 / 2) as i32, y + (viewport.1 / 2) as i32));
                    zoom.pixel((u as u32, v as u32))
                })
                .find(|&p| {
                    world
                        .cache
                        .pick(pointer_pixel(p, viewport, &camera).unwrap(), from, now)
                        == Some(door)
                })
                .expect("the original door has an unobscured opaque texel");
            assert!(world.update_hover(Some(sample), viewport, &camera, now, None));
            assert_eq!(world.cache.hover, Some(door));
            assert_eq!(
                world
                    .visible_assets_at(&camera, viewport, now)
                    .filter(|draw| matches!(
                        draw.modulation,
                        Modulation::AdditiveTint([200, 200, 200])
                    ))
                    .count(),
                1
            );
            assert!(world.update_hover(None, viewport, &camera, now, None));
        }
        world.route_to(to, false);
        world.advance_player(Duration::ZERO, &mut camera);
        let deadline = world
            .wait_for_door
            .expect("opened, waiting for the last frame");
        let early = deadline - Duration::from_millis(1);
        world.advance_player(early, &mut camera);
        assert_eq!(camera.position(), (0, 0));
        world.advance_player(deadline, &mut camera);
        world.advance_player(deadline + Duration::from_secs(1), &mut camera);
        assert_eq!(world.cache.player.as_ref().unwrap().tile(), to);
        assert!(!world.player_moving());
    }
    use std::sync::mpsc;

    const TIMEOUT: Duration = Duration::from_secs(3);
    const VIEWPORT: (u32, u32) = (160, 100);

    fn strip() -> SectorRegion {
        SectorRegion {
            first: Coordinates { x: 0, y: 0 },
            last: Coordinates { x: 3, y: 0 },
        }
    }

    #[test]
    fn prediction_favors_the_direction_of_travel() {
        let region = strip();
        let ref_tile = (34, 32);
        let now = region.needed(ref_tile, (0, 0), VIEWPORT).unwrap();
        assert_eq!(now.as_slice(), [0]);
        assert_eq!(
            predict(
                region,
                ref_tile,
                (0, 0),
                VIEWPORT,
                (-64, 32),
                now.as_slice()
            ),
            [1]
        );
        assert!(
            predict(
                region,
                ref_tile,
                (0, 0),
                VIEWPORT,
                (64, -32),
                now.as_slice()
            )
            .is_empty()
        );
        assert!(predict(region, ref_tile, (0, 0), VIEWPORT, (0, 0), now.as_slice()).is_empty());
    }

    #[test]
    fn worker_deduplicates_reprioritizes_and_replaces_obsolete_work() {
        let (started, starts) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (wake, completed) = mpsc::channel();
        let worker = Worker::start(
            move |id| {
                started.send(id).unwrap();
                gate.recv_timeout(TIMEOUT).unwrap();
                (
                    CachedSector::missing(id, "delayed synthetic failure".into()),
                    LoadStages::default(),
                    (0, FrameCacheStats::default()),
                )
            },
            move || wake.send(()).unwrap(),
        )
        .unwrap();

        worker.plan(&[(0, Priority::Prefetch), (3, Priority::Prefetch)], false);
        assert_eq!(starts.recv_timeout(TIMEOUT).unwrap(), 0);
        worker.plan(
            &[
                (1, Priority::Required),
                (1, Priority::Prefetch),
                (0, Priority::Prefetch),
                (2, Priority::Prefetch),
            ],
            false,
        );
        assert_eq!(worker.pending(), 3);
        assert!(worker.take().is_none());
        worker.plan(&[(1, Priority::Required)], false);
        release.send(()).unwrap();
        completed.recv_timeout(TIMEOUT).unwrap();
        let first = worker.take().unwrap();
        assert_eq!(first.request.id, 0);
        assert!(first.sector.report.source.is_none());
        assert!(first.sector.draws.is_empty());
        assert_eq!(starts.recv_timeout(TIMEOUT).unwrap(), 1);
        release.send(()).unwrap();
        completed.recv_timeout(TIMEOUT).unwrap();
        assert_eq!(worker.take().unwrap().request.priority, Priority::Required);
        assert_eq!(worker.pending(), 0);
        drop(worker);
        assert!(starts.recv_timeout(TIMEOUT).is_err());
    }

    #[test]
    fn obsolete_completion_does_not_enter_the_cache() {
        let (wake, done) = mpsc::channel();
        let region = strip();
        let reference = (32, 32);
        let camera = region.camera(reference).unwrap();
        let world = WorldStream::new(
            Vfs::new(crate::vfs::Policy::Ordered),
            "missing".into(),
            region,
            reference,
        )
        .unwrap();
        let mut world = world
            .into_interactive(
                move || {
                    let _ = wake.send(());
                },
                false,
            )
            .unwrap();
        assert!(!world.prepare(&camera, VIEWPORT, (0, 0)).unwrap().ready);
        // Simulate a target replacement while the worker is busy.
        world.required.clear();
        done.recv_timeout(TIMEOUT).unwrap();
        assert!(!world.receive());
        assert_eq!(world.stats().obsolete, 1);
        assert!(world.cache.entries.is_empty());
        assert!(!world.prepare(&camera, VIEWPORT, (0, 0)).unwrap().ready);
        done.recv_timeout(TIMEOUT).unwrap();
        assert!(world.receive());
        assert!(world.prepare(&camera, VIEWPORT, (0, 0)).unwrap().ready);
        assert_eq!(world.stats().cache.cached_sectors, 1);
        assert!(world.cache.entries[&0].0.report.diagnostics[0].contains("maps/missing/0.sec"));
    }

    #[test]
    fn overview_resize_replaces_pending_plans_without_replacing_the_presented_scene() {
        let (wake, done) = mpsc::channel();
        let region = SectorRegion {
            first: Coordinates { x: 0, y: 0 },
            last: Coordinates { x: 10, y: 10 },
        };
        let reference = (352, 352);
        let mut camera = region.camera(reference).unwrap();
        let mut world = WorldStream::new(
            Vfs::new(crate::vfs::Policy::Ordered),
            "missing".into(),
            region,
            reference,
        )
        .unwrap()
        .into_interactive(
            move || {
                let _ = wake.send(());
            },
            false,
        )
        .unwrap();
        let settle = |world: &mut InteractiveWorld, camera: &Camera, size| {
            let previous = world.cache.active.clone();
            loop {
                let plan = world
                    .prepare_view(camera, size, Zoom::Quarter, (0, 0))
                    .unwrap();
                if plan.ready {
                    let expected = region
                        .needed(reference, camera.position(), plan.zoom.logical(size))
                        .unwrap();
                    assert_eq!(world.cache.active.len(), expected.len);
                    assert!(
                        expected
                            .as_slice()
                            .iter()
                            .all(|id| world.cache.active.contains(id))
                    );
                    let baseline = region.needed(reference, camera.position(), size).unwrap();
                    assert_eq!(world.cache.simulation_sectors(), baseline.as_slice());
                    return plan.zoom;
                }
                assert_eq!(world.cache.active, previous);
                done.recv_timeout(TIMEOUT).unwrap();
                world.receive();
                assert!(world.cache.entries.len() <= MAX_RESIDENT_SECTORS);
            }
        };
        assert_eq!(settle(&mut world, &camera, (1920, 1080)), Zoom::Quarter);
        let presented = world.cache.active.clone();
        for size in [(2560, 1440), (0, 0), (u32::MAX, 1)] {
            assert!(
                !world
                    .prepare_view(&camera, size, Zoom::Quarter, (1, 0))
                    .unwrap()
                    .ready
            );
            assert_eq!(world.cache.active, presented);
        }
        camera.pan((2560, 0), (3840, 2160));
        assert_eq!(settle(&mut world, &camera, (3840, 2160)), Zoom::Half);
        assert_eq!(settle(&mut world, &camera, (2560, 1440)), Zoom::Quarter);
        assert_eq!(world.cache.active.len(), 36);
        camera.pan((-2560, 0), (1920, 1200));
        assert_eq!(settle(&mut world, &camera, (1920, 1200)), Zoom::Quarter);
        assert_eq!(world.cache.active.len(), 25);
        camera.pan((2560, 0), (1920, 1200));
        assert_eq!(settle(&mut world, &camera, (1920, 1200)), Zoom::Quarter);
        assert_eq!(world.cache.active.len(), 36);
    }

    #[test]
    fn ready_plan_is_reused_until_view_changes_or_worker_completes() {
        let (wake, done) = mpsc::channel();
        let region = strip();
        let reference = (34, 32);
        let camera = region.camera(reference).unwrap();
        let mut world = WorldStream::new(
            Vfs::new(crate::vfs::Policy::Ordered),
            "missing".into(),
            region,
            reference,
        )
        .unwrap()
        .into_interactive(
            move || {
                let _ = wake.send(());
            },
            false,
        )
        .unwrap();

        assert!(!world.prepare(&camera, VIEWPORT, (0, 0)).unwrap().ready);
        assert!(world.ready_plan.is_none());
        done.recv_timeout(TIMEOUT).unwrap();
        assert!(world.receive());
        assert!(world.prepare(&camera, VIEWPORT, (0, 0)).unwrap().ready);
        assert!(world.prepare(&camera, VIEWPORT, (0, 0)).unwrap().ready);
        assert_eq!(world.stats().cache.sector_reads, 1);
        assert!(world.speculative.is_empty());

        let direction = (-64, 32);
        assert!(world.prepare(&camera, VIEWPORT, direction).unwrap().ready);
        assert_eq!(world.speculative, [1]);
        assert_eq!(world.ready_plan.as_ref().unwrap().direction, direction);
        done.recv_timeout(TIMEOUT).unwrap();
        assert!(!world.receive()); // Speculative completion does not redraw.
        assert!(world.ready_plan.is_none());
        let resized = (161, 101);
        assert!(world.prepare(&camera, resized, direction).unwrap().ready);
        assert_eq!(world.ready_plan.as_ref().unwrap().viewport, resized);
        assert_eq!(world.stats().cache.sector_reads, 2);
        assert_eq!(world.cache.active, [0]);
    }

    #[test]
    fn worker_shutdown_finishes_one_import_and_discards_queued_work() {
        let (started, starts) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let worker = Worker::start(
            move |id| {
                started.send(id).unwrap();
                gate.recv_timeout(TIMEOUT).unwrap();
                (
                    CachedSector::missing(id, "fixture".into()),
                    LoadStages::default(),
                    (0, FrameCacheStats::default()),
                )
            },
            || panic!("shutdown published a completion"),
        )
        .unwrap();
        worker.plan(&[(0, Priority::Required), (1, Priority::Prefetch)], false);
        assert_eq!(starts.recv_timeout(TIMEOUT).unwrap(), 0);
        worker.request_stop();
        release.send(()).unwrap();
        drop(worker);
        assert!(matches!(
            starts.try_recv(),
            Err(mpsc::TryRecvError::Disconnected)
        ));
    }

    #[test]
    fn speculative_sector_is_evicted_before_visited_sector_and_never_evicts_active() {
        let mut cache = SectorCache::default();
        for (id, stamp) in [(0, Some(1)), (1, Some(2)), (2, None)] {
            cache
                .entries
                .insert(id, (CachedSector::missing(id, "fixture".into()), stamp));
        }
        cache.activate(&[0]);
        assert!(cache.evict(3, &[], true));
        assert_eq!(cache.entries.keys().copied().collect::<Vec<_>>(), [0, 1]);
        assert!(!cache.evict(2, &[1], true));
        assert_eq!(cache.active, [0]);
    }
}
