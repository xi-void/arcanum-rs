//! The modal atlas uses the same layout, typography and compositor as the HUD.
use super::hud::{Action, Binding, Hit, Hud, MapView as Mode, Rect};
use super::{Navigation, Settings, ThemeSource};
use arcanum_rs::{
    art::SpriteFrame,
    content::map_atlas::{Atlas, Bitmap, Point, Sheet, Town, TownNote, world_pixel},
    content::travel::{self, InterruptedTravel, Journey, TravelMap},
    content::world::Encounter,
    vfs::Vfs,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
struct Transform {
    rect: Rect,
    center: (f64, f64),
    scale: f64,
    ui_scale: u32,
}

impl Transform {
    fn origin(self) -> (f64, f64) {
        (
            self.center.0 - f64::from(self.rect.w) / (2. * self.scale),
            self.center.1 - f64::from(self.rect.h) / (2. * self.scale),
        )
    }

    fn at(self, point: Point) -> Option<Point> {
        if !self.rect.contains(point) {
            return None;
        }
        let origin = self.origin();
        let x = origin.0 + (f64::from(point.0) + 0.5 - f64::from(self.rect.x)) / self.scale;
        let y = origin.1 + (f64::from(point.1) + 0.5 - f64::from(self.rect.y)) / self.scale;
        (x >= 0. && y >= 0.).then_some((x as u32, y as u32))
    }

    fn screen(self, point: Point) -> (i32, i32) {
        let origin = self.origin();
        (
            (f64::from(point.0) + 0.5 - origin.0)
                .mul_add(self.scale, f64::from(self.rect.x))
                .floor() as i32,
            (f64::from(point.1) + 0.5 - origin.1)
                .mul_add(self.scale, f64::from(self.rect.y))
                .floor() as i32,
        )
    }
}

struct Waypoint {
    tile: Point,
    area: Option<i32>,
    steps: Vec<Point>,
}

pub(super) enum Arrival {
    Encounter(i32, Encounter),
    Destination(i32, Point),
    Spell(i32, Point),
    Cancelled(i32, Option<Point>, Option<InterruptedTravel>),
}

pub(crate) struct MapUi {
    hud: Hud,
    atlas: Atlas,
    vfs: Vfs,
    town: Option<Town>,
    town_id: u32,
    town_note_radius: Point,
    explored: BTreeMap<u32, BTreeSet<u32>>,
    world: Sheet,
    continent: Option<Bitmap>,
    world_id: i32,
    world_available: bool,
    travel_map: Result<TravelMap, String>,
    combat_blocked: bool,
    can_travel: bool,
    spell_selection: bool,
    waypoints: Vec<Waypoint>,
    active_waypoint: Option<usize>,
    journey: Option<Journey>,
    interrupted: Option<InterruptedTravel>,
    travel_message: Option<String>,
    // A picker rejection belongs to the marker (or blank parchment) that was clicked.
    rejected_destination: Option<(Option<i32>, String)>,
    tile: Option<Point>,
    world_tile: Option<Point>,
    location: String,
    town_error: Option<String>,
    world_error: Option<String>,
    mode: Mode,
    inspect_all: bool,
    open: bool,
    origin_map: Option<(String, Point, u32)>,
    center: (f64, f64),
    readout: Option<Point>,
    zoom: usize,
    bounds: Option<(Rect, u32)>,
    dirty: bool,
    drag: Option<(Point, Point)>,
    suppress_click: bool,
    bitmaps: BTreeMap<u32, Option<Bitmap>>,
    bitmap_bytes: usize,
}

const ZOOMS: [f64; 4] = [0.25, 0.5, 1., 2.];
const BITMAP_BUDGET: usize = 24 * 1024 * 1024;
const MAX_VISIBLE_CHUNKS: u32 = 4096;

impl MapUi {
    pub(crate) fn load(
        path: &ThemeSource,
        mut vfs: Vfs,
        scale: Option<u16>,
        inspect_all: bool,
        discover_all: bool,
    ) -> Result<Self, Box<dyn Error>> {
        let mut atlas = Atlas::load(&mut vfs)?;
        if discover_all {
            atlas.discover_all();
        }
        let travel_map = TravelMap::load(&mut vfs, &atlas.catalog.new_game()?.directory)
            .map_err(|err| err.to_string());
        let world = atlas.world(&mut vfs, 0)?;
        let hud = Hud::load_user(path, &mut vfs, scale)?;
        let town_note_radius = TownNote::hit_radius(&mut vfs).unwrap_or_else(|error| {
            eprintln!("Town-map note hit bounds: {error}");
            hud.marker(Binding::TownNoteMarker)
                .map_or((0, 0), |m| (m.width / 2, m.height / 2))
        });
        if !hud.has_canvas() {
            return Err("map theme needs a visible map-canvas binding".into());
        }
        Ok(Self {
            hud,
            atlas,
            vfs,
            world,
            continent: None,
            world_id: 0,
            world_available: false,
            travel_map,
            combat_blocked: false,
            can_travel: false,
            spell_selection: false,
            waypoints: Vec::new(),
            active_waypoint: None,
            journey: None,
            interrupted: None,
            travel_message: None,
            rejected_destination: None,
            town: None,
            town_id: 0,
            town_note_radius,
            explored: BTreeMap::new(),
            tile: None,
            world_tile: None,
            location: String::new(),
            town_error: None,
            world_error: None,
            mode: Mode::Local,
            inspect_all,
            open: false,
            origin_map: None,
            center: (0., 0.),
            readout: None,
            zoom: 2,
            bounds: None,
            dirty: true,
            drag: None,
            suppress_click: false,
            bitmaps: BTreeMap::new(),
            bitmap_bytes: 0,
        })
    }

    pub(super) fn diagnostic(&self) -> serde_json::Value {
        serde_json::json!({"open":self.open,"mode":match self.mode { Mode::Local=>"local",Mode::World=>"world",Mode::Continent=>"continent" },"travel_eligible":self.can_travel,
            "sector_blocked":self.origin_map.as_ref().and_then(|(name,tile,_)|self.travel_map.as_ref().ok()?.sector_blocked(name,*tile)),
            "journey":self.journey.as_ref().map(Journey::diagnostic),
            "waypoints":self.waypoints.iter().map(|point|point.tile).collect::<Vec<_>>(),
            "hud":self.hud.diagnostics()})
    }

    pub(super) fn world_width(&self) -> u32 {
        self.world.size().0
    }

    pub(super) fn saved_area(&self, directory: &str, tile: (u32, u32)) -> Option<&str> {
        self.atlas.saved_area(directory, tile)
    }

    pub(super) fn location_name(&self, directory: &str) -> Option<&str> {
        let map = self
            .atlas
            .catalog
            .maps
            .iter()
            .find(|map| map.directory == directory)?;
        Some(
            map.area
                .and_then(|id| self.atlas.areas.get(&id))
                .map_or(&map.name, |area| &area.name),
        )
    }

    pub(super) fn save_discovery(
        &self,
        state: &mut arcanum_rs::content::save::State,
        elapsed: Duration,
    ) {
        state.interrupted_travel = self.interrupted.clone().map(|mut ride| {
            ride.map_lock = ride.map_lock.saturating_sub(elapsed);
            ride
        });
        state.discovered.clone_from(&self.atlas.discovered);
        state.explored.clone_from(&self.explored);
        state.town_notes.clone_from(&self.atlas.town_notes);
    }

    pub(super) fn reset_discovery(&mut self) {
        self.close();
        self.atlas.discovered.clear();
        if let Ok(start) = self.atlas.catalog.new_game() {
            self.atlas.discover_near(start.map_list_center);
        }
        self.atlas.destination = None;
        self.explored.clear();
        self.atlas.town_notes.clear();
        self.waypoints.clear();
        self.journey = None;
        self.interrupted = None;
        self.origin_map = None;
        self.tile = None;
        self.invalidate_sheet();
    }

    pub(super) fn restore_discovery(
        &mut self,
        state: arcanum_rs::content::save::State,
        elapsed: Duration,
    ) {
        self.close();
        self.interrupted = state.interrupted_travel.map(|mut ride| {
            ride.map_lock += elapsed;
            ride
        });
        self.atlas.discovered = state.discovered;
        self.atlas.destination = None;
        self.explored = state.explored;
        self.atlas.town_notes = state.town_notes;
        self.origin_map = None;
        self.tile = None;
        self.invalidate_sheet();
    }

    pub(super) fn validate_discovery(
        &self,
        state: &arcanum_rs::content::save::State,
    ) -> Result<(), String> {
        if let Some(ride) = &state.interrupted_travel
            && (ride.map_lock > Duration::from_secs(4)
                || ride.remaining.len() > 30
                || ride.remaining.iter().any(|(tile, area)| {
                    area.is_some_and(|id| self.atlas.areas.get(&id).is_none_or(|a| a.tile != *tile))
                }))
        {
            return Err("Invalid interrupted world-map journey".into());
        }
        if state
            .discovered
            .iter()
            .any(|id| !self.atlas.areas.contains_key(id))
        {
            return Err("Save refers to unavailable world map discoveries".into());
        }
        Ok(())
    }

    pub(super) fn discover_all(&mut self) -> usize {
        self.atlas.discover_all();
        self.dirty = true;
        self.atlas.discovered.len()
    }

    pub(super) fn prepare_theme(&mut self, path: &ThemeSource, scale: u16) -> Result<Hud, String> {
        let hud = Hud::load_user(path, &mut self.vfs, Some(scale)).map_err(|e| e.to_string())?;
        if !hud.has_canvas() {
            return Err("map theme needs a visible map-canvas binding".into());
        }
        Ok(hud)
    }

    pub(super) fn replace_theme(&mut self, mut hud: Hud) {
        hud.set_map_view(self.mode);
        self.hud = hud;
        if let Some(point) = self.readout.take() {
            self.set_readout(point);
        }
        self.invalidate_sheet();
    }

    fn set_readout(&mut self, point: Point) {
        if self.readout == Some(point) {
            return;
        }
        let (x, y) = format_world_readout(self.world.size().0, point, self.atlas.offset);
        self.hud.set_label(Binding::MapWest, &x);
        self.hud.set_label(Binding::MapSouth, &y);
        self.readout = Some(point);
    }

    pub(super) fn set_scale(&mut self, scale: u16) {
        self.hud.set_scale(scale);
        self.dirty = true;
    }

    pub(super) fn mark_scenery(&mut self, object_town: u32, tile: Point, text: &str) {
        if let Some(town) = &self.town {
            self.dirty |= self.atlas.mark_scenery(
                town,
                self.town_id,
                object_town,
                tile,
                text,
                self.town_note_radius,
            );
        }
    }

    pub(super) fn observe_world(
        &mut self,
        map: &str,
        tile: Point,
        town_id: u32,
        world: &mut arcanum_rs::content::world::InteractiveWorld,
    ) {
        self.observe(
            map,
            tile,
            town_id,
            world.script_state(),
            world.combat_blocks_travel(),
        );
        if !self
            .atlas
            .discovered
            .is_subset(&world.script_state().marked_areas)
        {
            world.learn_areas(&self.atlas.discovered);
        }
    }

    pub(super) fn observe(
        &mut self,
        map: &str,
        tile: Point,
        town_id: u32,
        scripts: &crate::content::script::State,
        combat_blocked: bool,
    ) {
        self.dirty |= self.atlas.observe_markers(scripts);
        let blocks_changed = self
            .travel_map
            .as_mut()
            .is_ok_and(|map| map.observe_blocks(scripts));
        let status_changed = self.combat_blocked != combat_blocked;
        self.combat_blocked = combat_blocked;
        if !blocks_changed
            && !status_changed
            && self
                .origin_map
                .as_ref()
                .is_some_and(|(name, pos, id)| name == map && *pos == tile && *id == town_id)
        {
            return;
        }
        let new_area = self
            .origin_map
            .as_ref()
            .is_none_or(|(name, _, id)| name != map || *id != town_id);
        let new_sector = self
            .origin_map
            .as_ref()
            .is_none_or(|(_, old, _)| (old.0 / 64, old.1 / 64) != (tile.0 / 64, tile.1 / 64));
        self.origin_map = Some((map.to_owned(), tile, town_id));
        self.tile = Some(tile);
        let current = self.atlas.catalog.find(map).ok();
        self.location = current.map_or(map, |meta| &meta.name).into();
        self.world_tile = current.and_then(|meta| self.atlas.world_tile(meta, tile));
        if new_area && let Some(meta) = current {
            let world_id = meta.worldmap.unwrap_or(0).max(0);
            if world_id != self.world_id {
                self.world_id = world_id;
                self.continent = None;
                match self.atlas.world(&mut self.vfs, world_id) {
                    Ok(world) => {
                        self.world = world;
                        self.world_error = None;
                    }
                    Err(error) => {
                        eprintln!("World map: {error}");
                        self.world_error = Some(error.to_string());
                    }
                }
            }
            self.world_available = self.world_error.is_none();
        }
        if new_area && town_id != self.town_id {
            self.town_id = town_id;
            self.town = match self.atlas.local(&mut self.vfs, town_id) {
                Ok(town) => {
                    self.town_error = None;
                    town
                }
                Err(error) => {
                    eprintln!("Local map: {error}");
                    self.town_error = Some(error.to_string());
                    None
                }
            };
        }
        let overworld = current.is_some_and(|map| map.id == self.atlas.start_map);
        self.can_travel = !combat_blocked
            && current.is_some_and(|map| {
                self.atlas
                    .travel_available_from(self.world_id, map.id, town_id)
            })
            && self
                .travel_map
                .as_ref()
                .is_ok_and(|data| data.can_depart(tile));
        if (new_area || new_sector) && overworld && self.town.is_some() {
            // The overworld sector origin is in the same coordinates as GameArea.
            self.atlas.discover_near((tile.0 & !63, tile.1 & !63));
        }
        if let Some(town) = &self.town
            && let Some(index) = town.pixel(tile).and_then(|p| town.sheet.index(p))
        {
            self.explored.entry(town_id).or_default().insert(index);
        }
        if new_area {
            self.invalidate_sheet();
        }
        self.dirty = true;
    }

    fn invalidate_sheet(&mut self) {
        self.bitmaps.clear();
        self.bitmap_bytes = 0;
        self.dirty = true;
    }

    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    pub(super) fn select_teleport(&mut self) -> Result<(), String> {
        self.check_teleport(None)?;
        self.spell_selection = true;
        self.switch(Mode::World);
        Ok(())
    }
    fn check_teleport(&mut self, tile: Option<Point>) -> Result<(), String> {
        let name = &self.origin_map.as_ref().ok_or("Missing source map")?.0;
        let id = self.atlas.catalog.find(name).map_err(|e| e.to_string())?.id;
        self.atlas
            .check_teleport(&mut self.vfs, id, self.world_tile, tile)
            .map_err(|e| e.to_string())
    }
    pub(super) fn open(&mut self, scale: Option<u16>, world_page: bool) {
        if let Some(scale) = scale {
            self.hud.set_scale(scale);
        }
        self.open = true;
        self.waypoints.clear();
        self.active_waypoint = None;
        self.atlas.destination = None;
        self.travel_message = None;
        let mode = if (self.town.is_some() && !world_page) || !self.world_available {
            Mode::Local
        } else {
            Mode::World
        };
        self.switch(mode);
        if self.can_travel
            && let Some(ride) = &self.interrupted
        {
            let stops = ride
                .remaining
                .iter()
                .copied()
                .skip_while(|(tile, _)| {
                    self.world_tile
                        .is_some_and(|p| p.0 / 64 == tile.0 / 64 && p.1 / 64 == tile.1 / 64)
                })
                .collect();
            if let Err(error) = self.replace_waypoints(Vec::new(), stops) {
                self.travel_notice(&error);
            }
        }
    }

    pub(super) fn encounter_feedback(&mut self, elapsed: Duration, combat: bool) -> Option<String> {
        let ride = self.interrupted.as_ref()?;
        let key = if elapsed < ride.map_lock {
            602
        } else if combat {
            600
        } else {
            return None;
        };
        Some(
            arcanum_rs::content::load_mes(&mut self.vfs, "mes/worldmap.mes")
                .ok()
                .and_then(|m| m.mes.get(key).map(str::to_owned))
                .unwrap_or_else(|| "The world map is unavailable during this encounter.".into()),
        )
    }

    pub(super) fn forget_interruption(&mut self) {
        self.interrupted = None;
    }

    pub(super) fn interrupt_journey(&mut self, lock_until: Duration) {
        let Some(journey) = self.journey.take() else {
            return;
        };
        self.interrupted = Some(InterruptedTravel {
            remaining: self.remaining_stops(journey.traversed().len()),
            map_lock: lock_until,
        });
    }

    fn remaining_stops(&self, steps: usize) -> Vec<(Point, Option<i32>)> {
        let mut end = 0;
        self.waypoints
            .iter()
            .filter_map(|p| {
                end += p.steps.len();
                (end > steps).then_some((p.tile, p.area))
            })
            .collect()
    }

    fn remember_edits(&mut self) {
        if let Some(ride) = &mut self.interrupted {
            ride.remaining = self.waypoints.iter().map(|p| (p.tile, p.area)).collect();
        }
    }

    pub(super) fn toggle_overview(&mut self, detail: bool) {
        if self.travelling() {
            return;
        }
        if detail {
            self.switch(Mode::World);
        } else if self.mode == Mode::Continent {
            self.switch(if self.town.is_some() {
                Mode::Local
            } else {
                Mode::World
            });
        } else {
            self.switch(Mode::Continent);
        }
    }

    pub(super) fn close(&mut self) {
        self.open = false;
        self.spell_selection = false;
        self.rejected_destination = None;
        self.travel_message = None;
        self.journey = None;
        self.cancel_drag();
        self.hud.clear_layout();
    }

    fn sheet(&self) -> Option<&Sheet> {
        match self.mode {
            Mode::Local => Some(&self.town.as_ref()?.sheet),
            Mode::World | Mode::Continent => self.world_available.then_some(&self.world),
        }
    }

    fn player_pixel(&self) -> Option<Point> {
        match self.mode {
            Mode::Local => self.town.as_ref()?.pixel(self.tile?),
            Mode::World | Mode::Continent => {
                let tile = self
                    .journey
                    .as_ref()
                    .and_then(|ride| ride.traversed().last().copied())
                    .or(self.world_tile)?;
                world_pixel(tile, self.world.size().0)
            }
        }
    }

    fn switch(&mut self, mode: Mode) {
        self.rejected_destination = None;
        if self.mode != mode {
            self.invalidate_sheet();
        }
        if mode == Mode::Continent && self.continent.is_none() && self.world_available {
            match self.atlas.overview(&mut self.vfs, self.world_id) {
                Ok(overview) => self.continent = Some(overview),
                Err(error) => eprintln!("Continent overview: {error}"),
            }
        }
        self.mode = mode;
        self.hud.set_map_view(mode);
        self.hud.set_selected_action(if mode == Mode::Continent {
            Action::MapOverview
        } else {
            Action::MapLocal
        });
        self.zoom = 2;
        self.recenter();
    }

    fn recenter(&mut self) {
        let extent = self.sheet().map_or((0, 0), Sheet::size);
        let center = (self.mode != Mode::Continent)
            .then(|| self.player_pixel())
            .flatten()
            .unwrap_or((extent.0 / 2, extent.1 / 2));
        self.center = (f64::from(center.0), f64::from(center.1));
        self.dirty = true;
    }

    fn transform(&self) -> Option<Transform> {
        let (rect, percent) = self.bounds?;
        let scale = if self.mode == Mode::Continent {
            let (w, h) = self.world.size();
            (f64::from(rect.w) / f64::from(w)).min(f64::from(rect.h) / f64::from(h))
        } else {
            f64::from(percent) / 100. * ZOOMS[self.zoom]
        };
        Some(Transform {
            rect,
            center: self.center,
            scale,
            ui_scale: percent,
        })
    }

    fn pan(&mut self, dx: f64, dy: f64) -> bool {
        if self.mode == Mode::Continent {
            return false;
        }
        if let Some(transform) = self.transform()
            && let Some(sheet) = self.sheet()
        {
            let (w, h) = sheet.size();
            let clamp = |value: f64, extent: u32, view: u32| {
                let half = (f64::from(view) / (2. * transform.scale)).min(f64::from(extent) / 2.);
                value.clamp(half, f64::from(extent) - half)
            };
            let center = (
                clamp(self.center.0 + dx / transform.scale, w, transform.rect.w),
                clamp(self.center.1 + dy / transform.scale, h, transform.rect.h),
            );
            if center != self.center {
                self.center = center;
                self.dirty = true;
                return true;
            }
        }
        false
    }

    pub(super) fn pan_keyboard(
        &mut self,
        navigation: &mut Navigation,
        now: Instant,
        settings: Settings,
        fast: bool,
    ) -> bool {
        if self.mode == Mode::Continent || self.travelling() {
            *navigation = Navigation::default();
            return false;
        }
        // Pan in display pixels. The atlas transform handles its own zoom.
        let velocity = navigation.pan_velocity(
            0,
            Settings {
                zoom: 1,
                ..settings
            },
            fast,
        );
        let (dx, dy) = navigation.advance(now, velocity, false);
        (dx, dy) != (0, 0) && self.pan(f64::from(dx), f64::from(dy))
    }
    pub(super) fn home(&mut self) {
        self.recenter();
    }

    pub(super) fn zoom(&mut self, step: i32) {
        if self.mode == Mode::Continent {
            if step > 0 {
                self.switch(Mode::World);
            }
            return;
        }

        let zoom = (self.zoom as i32 + step).clamp(0, (ZOOMS.len() - 1) as i32) as usize;
        if self.zoom != zoom {
            self.zoom = zoom;
            self.dirty = true;
            self.pan(0., 0.);
        }
    }

    pub(super) fn scale(&self) -> u16 {
        self.hud.scale()
    }

    pub(super) fn adjust_scale(&mut self, step: i16) -> u16 {
        self.hud.adjust_scale(step);
        self.hud.scale()
    }

    fn action(&mut self, action: Action, now: Duration) -> Option<Arrival> {
        if self.journey.is_some() && action != Action::MapTravel {
            return None;
        }
        match action {
            Action::MapLocal if self.town.is_some() => self.switch(Mode::Local),
            Action::MapLocal | Action::MapWorld => self.switch(Mode::World),
            Action::MapZoomIn => self.zoom(1),
            Action::MapOverview => self.switch(Mode::Continent),
            Action::MapRecenter => self.recenter(),
            Action::MapTravel if self.spell_selection => {}
            Action::MapTravel => {
                if self.journey.is_some() {
                    return self.stop_journey(false);
                }
                self.start_journey(now);
            }
            _ => {}
        }
        None
    }

    pub(super) fn can_travel(&self) -> bool {
        self.can_travel
    }

    pub(super) fn travelling(&self) -> bool {
        self.journey.is_some()
    }

    pub(super) fn travel_deadline(&self) -> Option<Duration> {
        self.journey.as_ref().map(Journey::deadline)
    }

    fn arrival_waypoint(&self) -> Option<&Waypoint> {
        let map = self.travel_map.as_ref().ok()?;
        self.waypoints
            .last()
            .filter(|point| map.has_sector(point.tile))
    }

    fn start_journey(&mut self, now: Duration) {
        if !self.can_travel || self.mode != Mode::World {
            return;
        }
        let Some(last) = self.arrival_waypoint() else {
            return;
        };
        let steps: Vec<_> = self
            .waypoints
            .iter()
            .flat_map(|point| point.steps.iter().copied())
            .collect();
        eprintln!(
            "World travel: {} waypoint(s), {} sector steps, arrival {:?}",
            self.waypoints.len(),
            steps.len(),
            last.tile
        );
        self.journey = Journey::new(steps, now);
        self.interrupted = None;
        self.travel_message = None;
        self.dirty = true;
    }

    pub(super) fn advance_travel(
        &mut self,
        now: Duration,
        mut check: impl FnMut(&TravelMap, Point, bool) -> Result<Option<Encounter>, String>,
    ) -> (usize, Option<Arrival>) {
        let Some(journey) = &mut self.journey else {
            return (0, None);
        };
        let mut steps = 0;
        while let Some(tile) = journey.next_step(now) {
            steps += 1;
            self.atlas.discover_near(tile);
            match check(
                self.travel_map.as_ref().expect("route terrain"),
                tile,
                journey.finished(),
            ) {
                Ok(Some(encounter)) => {
                    return (
                        steps,
                        Some(Arrival::Encounter(self.atlas.start_map, encounter)),
                    );
                }
                Ok(None) => (),
                Err(error) => {
                    self.travel_message = Some(error.clone());
                    eprintln!("World-map encounter at {tile:?}: {error}");
                }
            }
        }
        let finished = journey.finished();
        if steps > 0 {
            self.recenter();
        }
        let arrival = finished.then(|| {
            self.journey = None;
            Arrival::Destination(self.atlas.start_map, self.waypoints.last().unwrap().tile)
        });
        (steps, arrival)
    }

    pub(super) fn stop_journey(&mut self, preserve_route: bool) -> Option<Arrival> {
        let journey = self.journey.take()?;
        let stop = journey.traversed().last().copied();
        self.dirty = true;
        eprintln!(
            "World travel cancelled after {} sector steps",
            journey.traversed().len()
        );
        let checkpoint = preserve_route.then(|| InterruptedTravel {
            remaining: self.remaining_stops(journey.traversed().len()),
            map_lock: Duration::ZERO,
        });
        Some(Arrival::Cancelled(self.atlas.start_map, stop, checkpoint))
    }

    pub(super) fn restore_checkpoint(&mut self, checkpoint: InterruptedTravel) {
        self.interrupted = Some(checkpoint);
    }

    pub(super) fn travel_notice(&mut self, message: &str) {
        eprintln!("{message}");
        self.travel_message = Some(message.into());
    }

    fn append_waypoint(&mut self, tile: Point, area: Option<i32>) -> Result<(), String> {
        if !self.can_travel {
            return Err(self
                .travel_map
                .as_ref()
                .err()
                .cloned()
                .unwrap_or_else(|| "World travel is unavailable from this location.".into()));
        }
        if self.waypoints.len() == 30 {
            return Err("The route already has 30 waypoints.".into());
        }
        let from = self
            .waypoints
            .last()
            .map(|point| point.tile)
            .or(self.world_tile)
            .ok_or("Player has no world-map position.")?;
        let steps = self
            .travel_map
            .as_ref()
            .map_err(String::as_str)?
            .route(from, tile)?;
        if steps.is_empty() {
            return Err("That waypoint is in the current route sector.".into());
        }
        if self
            .waypoints
            .iter()
            .map(|point| point.steps.len())
            .sum::<usize>()
            + steps.len()
            > 5000
        {
            return Err("The route exceeds 5000 sector steps.".into());
        }
        self.waypoints.push(Waypoint { tile, area, steps });
        self.active_waypoint = None;
        self.travel_message = None;
        self.dirty = true;
        Ok(())
    }

    fn replace_waypoints(
        &mut self,
        old: Vec<Waypoint>,
        changed: Vec<(Point, Option<i32>)>,
    ) -> Result<(), String> {
        let previous_selection = self.atlas.destination.clone();
        let result = changed
            .into_iter()
            .try_for_each(|(tile, area)| self.append_waypoint(tile, area));
        if let Err(error) = result {
            self.waypoints = old;
            self.atlas.destination = previous_selection;
            Err(error)
        } else {
            self.remember_edits();
            self.atlas.destination = None;
            if let Some(id) = self.waypoints.last().and_then(|point| point.area) {
                let _ = self.atlas.select(id, &self.vfs);
            }
            self.travel_message = None;
            self.dirty = true;
            Ok(())
        }
    }

    pub(super) fn remove_waypoint(&mut self, point: Option<Point>) -> Option<Arrival> {
        if self.travelling() {
            return self.stop_journey(false);
        }
        if let Some(index) = point
            .and_then(|p| self.pick_waypoint(p))
            .or(self.active_waypoint.take())
            .or_else(|| self.waypoints.len().checked_sub(1))
        {
            let old = std::mem::take(&mut self.waypoints);
            let changed = old
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != index)
                .map(|(_, point)| (point.tile, point.area))
                .collect();
            self.rejected_destination = self
                .replace_waypoints(old, changed)
                .err()
                .map(|error| (point.and_then(|p| self.pick(p)), error));
        }
        None
    }

    fn pick_waypoint(&self, point: Point) -> Option<usize> {
        let transform = self.transform()?;
        if self.mode != Mode::World || !transform.rect.contains(point) {
            return None;
        }
        let radius = i64::from((6 * transform.ui_scale / 100).max(4));
        self.waypoints
            .iter()
            .enumerate()
            .filter_map(|(i, waypoint)| {
                let (x, y) = transform.screen(world_pixel(waypoint.tile, self.world.size().0)?);
                let d = (i64::from(x) - i64::from(point.0))
                    .abs()
                    .max((i64::from(y) - i64::from(point.1)).abs());
                (d <= radius).then_some((d, i))
            })
            .min()
            .map(|(_, i)| i)
    }

    fn place_waypoint(&mut self, point: Point, area: Option<i32>) -> Result<(), String> {
        if self.active_waypoint.is_none()
            && let Some(i) = self.pick_waypoint(point)
        {
            self.active_waypoint = Some(i);
            self.dirty = true;
            return Ok(());
        }
        let previous_selection = self.atlas.destination.clone();
        let tile = if let Some(id) = area {
            self.atlas
                .select(id, &self.vfs)
                .map_err(|e| e.to_string())?;
            self.atlas.areas[&id].tile
        } else {
            let Some(tile) = self
                .transform()
                .and_then(|t| t.at(point))
                .filter(|&p| self.world.index(p).is_some())
                .and_then(|p| travel::sector_center(p, self.world.size().0))
            else {
                return Ok(());
            };
            tile
        };
        if let Some(index) = self.active_waypoint.take() {
            self.atlas.destination = previous_selection;
            let old = std::mem::take(&mut self.waypoints);
            let changed = old
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    if i == index {
                        (tile, area)
                    } else {
                        (p.tile, p.area)
                    }
                })
                .collect();
            self.replace_waypoints(old, changed)?;
        } else if let Err(error) = self.append_waypoint(tile, area) {
            self.atlas.destination = previous_selection;
            return Err(error);
        } else {
            self.remember_edits();
            if let Some(id) = area {
                eprintln!("Map destination {:?}", self.atlas.areas[&id]);
            } else {
                self.atlas.destination = None;
            }
        }
        Ok(())
    }

    pub(super) fn focus(&mut self, backwards: bool) {
        self.hud.advance_focus(backwards);
    }
    pub(super) fn activate_focus(&mut self, now: Duration) -> Option<Arrival> {
        self.action(self.hud.focused_action()?, now)
    }

    pub(super) fn mouse_down(&mut self, point: Point) {
        self.suppress_click = false;
        if self.hud.press(point) {
            return;
        }
        self.drag = self
            .bounds
            .filter(|(rect, _)| rect.contains(point))
            .map(|_| (point, point));
    }

    pub(super) fn mouse_up(&mut self, point: Point, now: Duration) -> Option<Arrival> {
        let on_canvas = self.drag.take().is_some();
        let action = self.hud.release(point);
        if self.suppress_click {
            return None;
        }
        if let Some(action) = action {
            return self.action(action, now);
        }
        if on_canvas && !matches!(self.hud.hit(point), Hit::Button(_)) && !self.travelling() {
            self.rejected_destination = None;
            if self.spell_selection && matches!(self.mode, Mode::World | Mode::Continent) {
                let area = self.pick(point);
                return match self.spell_arrival(area) {
                    Ok(arrival) => Some(arrival),
                    Err(error) => {
                        self.rejected_destination = Some((area, error));
                        None
                    }
                };
            } else if self.mode == Mode::World {
                let area = self.pick(point);
                if let Err(error) = self.place_waypoint(point, area) {
                    self.rejected_destination = Some((area, error));
                }
            } else if self.mode == Mode::Continent
                && let Some(pixel) = self
                    .transform()
                    .and_then(|t| t.at(point))
                    .filter(|&p| self.world.index(p).is_some())
            {
                self.switch(Mode::World);
                self.center = (f64::from(pixel.0), f64::from(pixel.1));
            }
        }
        None
    }

    fn spell_arrival(&mut self, area: Option<i32>) -> Result<Arrival, String> {
        let area = area.ok_or("Select a discovered destination")?;
        let previous = self.atlas.destination.clone();
        self.atlas
            .select(area, &self.vfs)
            .map_err(|e| e.to_string())?;
        let dest = self
            .atlas
            .destination
            .as_ref()
            .expect("selected atlas destination")
            .clone();
        if let Err(reason) = self.check_teleport(Some(dest.tile)) {
            self.atlas.destination = previous;
            return Err(reason);
        }
        Ok(Arrival::Spell(dest.map, dest.tile))
    }

    pub(super) fn cursor(&mut self, point: Option<Point>) {
        if let Some(point) = point
            && let Some((start, last)) = self.drag
            && (self.suppress_click || start.0.abs_diff(point.0).max(start.1.abs_diff(point.1)) > 4)
        {
            self.pan(
                f64::from(last.0) - f64::from(point.0),
                f64::from(last.1) - f64::from(point.1),
            );
            self.suppress_click = true;
            self.drag = Some((start, point));
        }
        self.hud.hover(point);
    }

    pub(super) fn cancel_drag(&mut self) {
        self.drag = None;
        self.hud.cancel_press();
    }

    fn pick(&self, point: Point) -> Option<i32> {
        let transform = self.transform()?;
        if self.mode == Mode::Local || !self.world_available || !transform.rect.contains(point) {
            return None;
        }
        let marker = if self.mode == Mode::Continent {
            Binding::ContinentPlaceMarker
        } else {
            Binding::PlaceMarker
        };
        let marker = self.hud.marker(marker)?;
        let radius = u64::from((marker.width.max(marker.height) * transform.ui_scale / 200).max(4));
        self.atlas
            .areas
            .values()
            .filter_map(|area| {
                if !self.inspect_all && !self.atlas.discovered.contains(&area.id) {
                    return None;
                }
                let pixel = area.pixel(self.world.size().0)?;
                self.world.index(pixel)?;
                let (x, y) = transform.screen(pixel);
                let pos = (i64::from(x), i64::from(y));
                let distance = pos
                    .0
                    .abs_diff(point.0.into())
                    .max(pos.1.abs_diff(point.1.into()));
                (distance <= radius).then_some((distance, area.id))
            })
            .min()
            .map(|(_, id)| id)
    }

    pub(super) fn panel_size(&self) -> [u32; 2] {
        self.hud.panel_size()
    }

    pub(super) fn prepare(
        &mut self,
        size: Point,
        cursor: Option<Point>,
        band: Option<(Rect, u32)>,
        gameplay_hud: Option<&mut Hud>,
    ) -> &mut Hud {
        self.hud.set_unavailable_action(
            (!self.travelling() && (!self.can_travel || self.arrival_waypoint().is_none()))
                .then_some(Action::MapTravel),
        );
        self.hud
            .set_active_action(self.travelling().then_some(Action::MapTravel));
        self.hud.layout_group(size, None, band);
        let bounds = self.hud.bounds(Binding::MapCanvas);
        if self.bounds != bounds {
            self.bounds = bounds;
            self.dirty = true;
        }
        if let Some(t) = self.transform()
            && self.dirty
        {
            self.paint(t);
            self.dirty = false;
        }
        let title = match self.mode {
            Mode::World | Mode::Continent => "World map",
            Mode::Local => self.town.as_ref().map_or(&self.location, |town| &town.name),
        };
        self.hud.set_label(Binding::MapTitle, title);
        let cursor_pixel =
            cursor
                .and_then(|point| self.transform()?.at(point))
                .filter(|&(x, y)| {
                    self.sheet()
                        .is_some_and(|s| x < s.size().0 && y < s.size().1)
                });
        // CE leaves the last world readout in place when pointing into a town map.
        self.set_readout(
            cursor_pixel
                .filter(|_| self.mode != Mode::Local)
                .or(self.readout)
                .unwrap_or_default(),
        );
        let hovered_id = cursor.and_then(|point| self.pick(point));
        if self
            .rejected_destination
            .as_ref()
            .is_some_and(|(id, _)| *id != hovered_id || cursor_pixel.is_none())
        {
            self.rejected_destination = None;
        }
        let hovered_area = hovered_id.and_then(|id| self.atlas.areas.get(&id));
        let note = cursor_pixel
            .filter(|_| self.mode == Mode::Local)
            .and_then(|pixel| {
                self.atlas
                    .town_notes
                    .get(&self.town_id)?
                    .iter()
                    .rev()
                    .find(|n| n.covers(pixel, self.town_note_radius))
            });
        let data_error = if hovered_area.is_none() {
            self.town_error.as_deref().or(self.world_error.as_deref())
        } else {
            None
        };
        let arrival_status = (!self.waypoints.is_empty() && self.arrival_waypoint().is_none())
            .then_some("No on-foot terrain is available at the final waypoint.");
        let notice = self
            .rejected_destination
            .as_ref()
            .map(|(_, reason)| reason.as_str())
            .or(arrival_status.filter(|_| hovered_id == self.waypoints.last().and_then(|w| w.area)))
            .or_else(|| note.map(|n| n.text.as_str()));
        let description = hovered_area
            .filter(|_| notice.is_none())
            .map(|a| a.description.as_str());
        let feedback = notice
            .or(description)
            .or(self.travel_message.as_deref())
            .or(arrival_status)
            .or(data_error)
            .unwrap_or("");
        let in_hud =
            gameplay_hud.is_some_and(|hud| hud.set_map_feedback(feedback, description.is_some()));
        self.hud
            .set_label(Binding::MapStatus, if in_hud { "" } else { feedback });
        &mut self.hud
    }

    fn paint(&mut self, t: Transform) {
        let mut canvas = SpriteFrame {
            width: t.rect.w,
            height: t.rect.h,
            hotspot: (0, 0),
            offset: (0, 0),
            pixels: vec![[0, 0, 0, 255]; (t.rect.w * t.rect.h) as usize],
        };
        if let Some(sheet) = self.sheet().cloned() {
            if self.mode == Mode::Continent {
                if let Some(overview) = &self.continent {
                    paint_overview(&mut canvas, t, sheet.size(), overview);
                }
            } else {
                self.paint_sheet(t, &sheet, &mut canvas);
            }
            if self.mode == Mode::Local {
                for note in self
                    .atlas
                    .town_notes
                    .get(&self.town_id)
                    .into_iter()
                    .flatten()
                {
                    draw_marker(
                        &mut canvas,
                        t,
                        note.pixel,
                        self.hud.marker(Binding::TownNoteMarker),
                    );
                }
            } else {
                for area in self
                    .atlas
                    .areas
                    .values()
                    .filter(|a| self.inspect_all || self.atlas.discovered.contains(&a.id))
                {
                    if let Some(pixel) = area.pixel(sheet.size().0)
                        && sheet.index(pixel).is_some()
                    {
                        let selected = self
                            .atlas
                            .destination
                            .as_ref()
                            .is_some_and(|d| d.area == area.id);
                        let marker = match (self.mode, selected) {
                            (Mode::Continent, true) => Binding::ContinentSelectedMarker,
                            (Mode::Continent, false) => Binding::ContinentPlaceMarker,
                            (_, true) => Binding::SelectedMarker,
                            (_, false) => Binding::PlaceMarker,
                        };
                        draw_marker(&mut canvas, t, pixel, self.hud.marker(marker));
                        if self.mode == Mode::World {
                            let (x, y) = t.screen(pixel);
                            let offset = |n: i32| {
                                (i64::from(n) * i64::from(t.ui_scale) / 100)
                                    .clamp(-100_000, 100_000) as i32
                            };
                            self.hud.draw_map_label(
                                &mut canvas,
                                (
                                    x - t.rect.x + offset(area.label_offset.0),
                                    y - t.rect.y + offset(area.label_offset.1),
                                ),
                                t.ui_scale,
                                &area.name,
                            );
                        }
                    }
                }
            }
            if self.mode != Mode::Local {
                self.paint_route(&mut canvas, t);
            }
            if let Some(pixel) = self.player_pixel()
                && sheet.index(pixel).is_some()
            {
                let marker = if self.mode == Mode::Continent {
                    Binding::ContinentPlayerMarker
                } else {
                    Binding::PlayerMarker
                };
                draw_marker(&mut canvas, t, pixel, self.hud.marker(marker));
            }
        }
        self.hud.set_canvas(canvas);
    }

    fn paint_route(&self, canvas: &mut SpriteFrame, t: Transform) {
        let width = self.world.size().0;
        let passed = self
            .journey
            .as_ref()
            .map_or(0, |travel| travel.traversed().len());
        let points = || {
            let mut cumulative = 0;
            self.waypoints
                .iter()
                .enumerate()
                .filter_map(move |(index, waypoint)| {
                    cumulative += waypoint.steps.len();
                    (cumulative > passed)
                        .then(|| world_pixel(waypoint.tile, width))
                        .flatten()
                        .map(|pixel| (index, pixel))
                })
        };
        if let Some(start) = self.player_pixel() {
            let mut previous = t.screen(start);
            for (index, pixel) in points() {
                let next = t.screen(pixel);
                if let Some(color) = self.hud.route_color(self.active_waypoint == Some(index)) {
                    dashed_segment(canvas, t.rect, previous, next, color);
                }
                previous = next;
            }
        }
        for (index, pixel) in points() {
            let binding = if self.active_waypoint == Some(index) {
                Binding::SelectedMarker
            } else {
                Binding::WaypointMarker
            };
            draw_marker(canvas, t, pixel, self.hud.marker(binding));
        }
    }

    fn paint_sheet(&mut self, t: Transform, sheet: &Sheet, canvas: &mut SpriteFrame) {
        let origin = t.origin();
        let size = sheet.size();
        let (tw, th) = sheet.chunk;
        let limits = |start: f64, pixels: u32, extent: u32, chunk: u32| {
            let first = (start.max(0.) as u32).min(extent) / chunk;
            let last =
                (((start + f64::from(pixels) / t.scale).ceil() as u32).min(extent)).div_ceil(chunk);
            first..last
        };
        let columns = limits(origin.0, t.rect.w, size.0, tw);
        let rows = limits(origin.1, t.rect.h, size.1, th);
        if columns.len().saturating_mul(rows.len()) > MAX_VISIBLE_CHUNKS as usize {
            return;
        }
        // A sheet-local bounded cache. Decoded pixels are independent of
        // UI scale, scrolling, world streaming and GPU resources.
        let visited = self.explored.get(&self.town_id);
        let reveal_all =
            self.mode == Mode::World || self.town.as_ref().is_some_and(|town| town.waitable);
        for row in rows {
            for col in columns.clone() {
                let index = row * sheet.grid.0 + col;
                let flags = if reveal_all {
                    15
                } else {
                    visible_corners(visited, sheet.grid, (col, row))
                };
                if flags == 0 {
                    continue;
                }
                if !self.bitmaps.contains_key(&index) {
                    let tile_bytes = (tw * th * 4) as usize;
                    while self.bitmap_bytes + tile_bytes > BITMAP_BUDGET {
                        if let Some((_, Some(tile))) = self.bitmaps.pop_first() {
                            self.bitmap_bytes -= tile.pixels.len() * 4;
                        }
                    }
                }
                let tile = self.bitmaps.entry(index).or_insert_with(|| {
                    match sheet.load(&mut self.vfs, index) {
                        Ok(bitmap) if bitmap.size == sheet.chunk => {
                            self.bitmap_bytes += bitmap.pixels.len() * 4;
                            Some(bitmap)
                        }
                        Ok(_) => {
                            eprintln!("Atlas tile {index} does not match declared dimensions");
                            None
                        }
                        Err(error) => {
                            // Local bitmaps are sparsely authored. Preserve empty
                            // cells and report other format or read failures.
                            if self.mode == Mode::World || !error.to_string().contains("not found")
                            {
                                eprintln!("Atlas tile {index}: {error}");
                            }
                            None
                        }
                    }
                });
                if let Some(tile) = tile {
                    paint_tile(canvas, t, (col * tw, row * th), tile, flags);
                }
            }
        }
    }
}

fn dashed_segment(
    canvas: &mut SpriteFrame,
    rect: Rect,
    a: (i32, i32),
    b: (i32, i32),
    color: [u8; 4],
) {
    // TIG starts at the upper (or leftmost) endpoint and uses one pixel of width.
    let (a, b) = if (a.1, a.0) <= (b.1, b.0) {
        (a, b)
    } else {
        (b, a)
    };
    let (mut x, mut y) = a;
    let (dx, dy) = ((b.0 - a.0).abs(), b.1 - a.1);
    let sx = (b.0 - a.0).signum();
    let (major, minor) = (dx.max(dy), dx.min(dy));
    let mut error = 2 * minor - major;
    for i in 0..=major {
        let (column, row) = (x - rect.x, y - rect.y);
        if (i == 0 || (i - 1) % 6 < 3)
            && column >= 0
            && row >= 0
            && column < rect.w as i32
            && row < rect.h as i32
        {
            canvas.pixels[row as usize * rect.w as usize + column as usize] = color;
        }
        let diagonal = error > 0;
        error += 2 * minor;
        if diagonal {
            error -= 2 * major;
        }
        if dx >= dy || diagonal {
            x += sx;
        }
        if dy > dx || diagonal {
            y += 1;
        }
    }
}

fn format_world_readout(width: u32, (x, y): Point, offset: (i32, i32)) -> (String, String) {
    (
        format!(
            "{} W",
            i64::from(width) - i64::from(x) - i64::from(offset.0)
        ),
        format!("{} S", i64::from(y) + i64::from(offset.1)),
    )
}

fn paint_overview(canvas: &mut SpriteFrame, t: Transform, extent: Point, image: &Bitmap) {
    let (width, height) = extent;
    for y in 0..canvas.height {
        for x in 0..canvas.width {
            let point = (t.rect.x as u32 + x, t.rect.y as u32 + y);
            if let Some((mx, my)) = t.at(point)
                && mx < width
                && my < height
            {
                let (sx, sy) = (mx * image.size.0 / width, my * image.size.1 / height);
                canvas.pixels[(y * canvas.width + x) as usize] =
                    image.pixels[(sy * image.size.0 + sx) as usize];
            }
        }
    }
}

fn visible_corners(visited: Option<&BTreeSet<u32>>, (w, h): Point, (x, y): Point) -> u8 {
    let Some(visited) = visited else {
        return 0;
    };
    if visited.contains(&(y * w + x)) {
        return 15;
    }
    let mut flags = 0;
    for (dy, weights) in [(-1, [8, 12, 4]), (0, [9, 0, 6]), (1, [1, 3, 2])] {
        for (dx, weight) in [-1, 0, 1].into_iter().zip(weights) {
            if let (Some(x), Some(y)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                && x < w
                && y < h
                && visited.contains(&(y * w + x))
            {
                flags |= weight;
            }
        }
    }
    flags
}

fn paint_tile(
    canvas: &mut SpriteFrame,
    transform: Transform,
    pos: Point,
    tile: &Bitmap,
    flags: u8,
) {
    let origin = transform.origin();
    let edge = |coordinate: u32, cam: f64| {
        ((f64::from(coordinate) - cam) * transform.scale - 0.5).ceil() as i32
    };
    let x0 = edge(pos.0, origin.0).clamp(0, canvas.width as i32);
    let y0 = edge(pos.1, origin.1).clamp(0, canvas.height as i32);
    let x1 = edge(pos.0 + tile.size.0, origin.0).clamp(0, canvas.width as i32);
    let y1 = edge(pos.1 + tile.size.1, origin.1).clamp(0, canvas.height as i32);
    let (w, h) = tile.size;
    for y in y0..y1 {
        let py = ((origin.1 + (f64::from(y) + 0.5) / transform.scale).floor() as u32)
            .saturating_sub(pos.1)
            .min(h - 1);
        for x in x0..x1 {
            let px = ((origin.0 + (f64::from(x) + 0.5) / transform.scale).floor() as u32)
                .saturating_sub(pos.0)
                .min(w - 1);
            let mut color = tile.pixels[(py * w + px) as usize];
            if flags != 15 {
                let z = |bit| u32::from(flags & bit != 0);
                let factor = (w - px) * (h - py) * z(8)
                    + px * (h - py) * z(4)
                    + px * py * z(2)
                    + (w - px) * py * z(1);
                for c in &mut color[..3] {
                    *c = (u32::from(*c) * factor / (w * h)) as u8;
                }
            }
            canvas.pixels[(y as u32 * canvas.width + x as u32) as usize] = color;
        }
    }
}

fn draw_marker(canvas: &mut SpriteFrame, t: Transform, pixel: Point, frame: Option<&SpriteFrame>) {
    let Some(frame) = frame else {
        return;
    };
    let w = (frame.width * t.ui_scale / 100).max(1);
    let h = (frame.height * t.ui_scale / 100).max(1);
    let (x, y) = t.screen(pixel);
    let x = x - t.rect.x - w as i32 / 2;
    let y = y - t.rect.y - h as i32 / 2;
    for sy in 0..h {
        for sx in 0..w {
            let px = x + sx as i32;
            let py = y + sy as i32;
            if px >= 0 && py >= 0 && px < canvas.width as i32 && py < canvas.height as i32 {
                let color = frame.pixels
                    [((sy * frame.height / h) * frame.width + sx * frame.width / w) as usize];
                if color[3] != 0 {
                    canvas.pixels[(py as u32 * canvas.width + px as u32) as usize] = color;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed UAP and M160 World map hint"]
    fn installed_m160_classic_map_response() {
        use super::super::{
            InventoryReader,
            interaction_tests::{reply, resources, scene},
            save,
        };
        let store = save::Store::user().unwrap();
        let slot = store
            .slots()
            .unwrap()
            .into_iter()
            .find(|s| {
                s.metadata
                    .as_ref()
                    .is_ok_and(|m| m.name == "M160 - World map hint")
            })
            .unwrap();
        let s = store.load(&slot.id).unwrap();
        let mut world = scene(s.tile, Some(&s));
        let mut reader = InventoryReader::new(resources());
        let mut hud = Hud::load(&ThemeSource::hud(), reader.resources(), Some(100)).unwrap();
        let mut ui =
            MapUi::load(&ThemeSource::map(), resources(), Some(100), false, false).unwrap();
        world.walk_to_tile((92964, 82696), false).unwrap();
        for i in 0..180 {
            let now = Duration::from_millis(i * 250);
            world.advance_effects(now);
            reader.tick_tile_scripts(&mut world);
            reader.present_script_speech(&mut world);
            reader.tick_heartbeats(&mut world, now, (1280, 720));
            reader.tick_combat(&mut world, now);
            if world.conversation().is_some() {
                break;
            }
            world.advance_player(now, None);
        }
        assert_eq!(world.conversation().unwrap().turn.line, 250);
        let update = reply(&mut world, &mut reader, &mut hud, 251);
        assert!(update.world_map && world.conversation().is_none());
        let (at, town) = world.player_map_position().unwrap();
        ui.observe(
            &s.map,
            at,
            town,
            world.script_state(),
            world.combat_blocks_travel(),
        );
        ui.open(Some(100), update.world_map);
        assert!(
            ui.is_open() && ui.mode == Mode::World && ui.can_travel(),
            "{}",
            ui.diagnostic()
        );
        ui.observe(&s.map, at, town, world.script_state(), true);
        assert!(!ui.can_travel());
        ui.observe(&s.map, (92964, 82669), 2, world.script_state(), false);
        assert!(!ui.can_travel());
    }

    #[test]
    #[ignore = "requires installed Classic atlas and hardware Vulkan"]
    fn installed_widescreen_world_map_feedback() {
        use super::super::hud::tests::{capture_panel, render_overlays};
        use arcanum_rs::{content::world::WorldStream, vfs::Policy};

        let dir = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let game = || Vfs::from_game(&dir, Policy::Ce).unwrap();
        let mut ui = MapUi::load(&ThemeSource::map(), game(), None, false, true).unwrap();
        let mut hud = Hud::load_user(&ThemeSource::hud(), &mut game(), None).unwrap();
        let map = ui.atlas.catalog.new_game().unwrap();
        let region = map.files(&mut ui.vfs).unwrap().bounds();
        let tarant = ui
            .atlas
            .areas
            .values()
            .find(|a| a.name == "Tarant")
            .unwrap();
        let tile = tarant.tile;
        let pixel = tarant.pixel(ui.world.size().0).unwrap();
        let description = tarant.description.clone();
        let mut camera = region.camera(tile).unwrap();
        let mut stream = WorldStream::new(game(), map.directory.clone(), region, tile)
            .unwrap()
            .with_player()
            .unwrap()
            .with_lighting(12)
            .unwrap();
        stream.prepare(&camera, (1920, 1080)).unwrap();
        let mut world = stream.into_interactive(|| {}, false).unwrap();
        world.start_player().unwrap();
        ui.observe(&map.directory.clone(), tile, 0, &Default::default(), false);
        ui.open(None, false);
        ui.select_teleport().unwrap();
        hud.refresh_player_hud(&world);
        // The last gameplay redraw before opening the picker.
        hud.set_label(Binding::NpcContext, "Teleportation");
        for (size, scale) in [((1280, 720), 125), ((1920, 1080), 175)] {
            camera.resize(size);
            hud.set_scale(scale);
            ui.set_scale(scale);
            let band = hud.layout_with_panel(size, ui.panel_size());
            ui.prepare(size, None, Some(band), Some(&mut hud));
            let (x, y) = ui.transform().unwrap().screen(pixel);
            let cursor = (x as u32, y as u32);
            assert_eq!(hud.diagnostics()["context_message"], "");
            assert_eq!(hud.diagnostics()["npc_context"], "");
            let map = ui.prepare(size, Some(cursor), Some(band), Some(&mut hud));
            assert_eq!(hud.diagnostics()["context_message"], description);
            assert_eq!(map.diagnostics()["map_status"], "");
            let (panel, _) = hud.bounds(Binding::FeedbackPanel).unwrap();
            let message = hud
                .draws(false)
                .find(|d| d.asset.source.virtual_path == "ui/inventory-hover")
                .unwrap();
            assert_eq!(
                message.rect,
                [
                    panel.x as f32,
                    panel.y as f32,
                    panel.w as f32,
                    panel.h as f32
                ]
            );
            assert!(
                !hud.draws(false)
                    .any(|d| d.asset.source.virtual_path == "ui/npc-context")
            );
            let frame = render_overlays(
                size,
                1,
                world.visible_assets_at(&camera, size, Duration::ZERO),
                hud.draws(false).chain(map.draws(false)),
            );
            capture_panel("worldmap", size, frame);
            assert_eq!(ui.readout, ui.transform().unwrap().at(cursor));
            let last = ui.readout;
            ui.prepare(size, None, Some(band), Some(&mut hud));
            assert_eq!(ui.readout, last);
            ui.switch(Mode::Local);
            ui.prepare(size, Some(cursor), Some(band), Some(&mut hud));
            assert_eq!(ui.readout, last);
            ui.switch(Mode::Continent);
            ui.prepare(size, Some(cursor), Some(band), Some(&mut hud));
            assert_eq!(ui.readout, ui.transform().unwrap().at(cursor));
            ui.switch(Mode::World);
            ui.prepare(size, None, Some(band), Some(&mut hud));
            ui.pan(12., -12.);
            ui.zoom(1);
            let moved = (cursor.0 + 10, cursor.1 + 15);
            ui.prepare(size, Some(moved), Some(band), Some(&mut hud));
            assert_eq!(ui.readout, ui.transform().unwrap().at(moved));
            assert_ne!(ui.readout, last);
            ui.zoom(-1);
            ui.switch(Mode::World);
        }
    }

    #[test]
    #[ignore = "requires installed Classic atlas"]
    fn installed_map_captures_held_keys_and_mouse_drag_in_the_same_bounds() {
        use winit::keyboard::Key;
        let vfs = Vfs::from_game(
            std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
            arcanum_rs::vfs::Policy::Ce,
        )
        .unwrap();
        let mut ui = MapUi::load(&ThemeSource::map(), vfs, Some(100), false, false).unwrap();
        let origin = (62182, 65662);
        let directory = ui.atlas.catalog.new_game().unwrap().directory.clone();
        ui.observe(&directory, origin, 0, &Default::default(), false);
        ui.open(None, false);
        ui.prepare((800, 600), None, None, None);
        let transform = ui.transform().unwrap();
        let initial = ui.center;
        let mut navigation = Navigation::default();
        let settings = Settings {
            keyboard_scroll_speed: 500,
            zoom: 3,
            follow: true,
            ..Default::default()
        };
        assert!(!navigation.capture_pan_key(&Key::Character("m".into()), true));
        for (letter, dx, dy) in [("W", 0., -1.), ("s", 0., 1.), ("a", -1., 0.), ("D", 1., 0.)] {
            let key = Key::Character(letter.into());
            let start = Instant::now();
            assert!(navigation.capture_pan_key(&key, true));
            ui.pan_keyboard(&mut navigation, start, settings, false);
            for tick in 1..=4 {
                assert!(ui.pan_keyboard(
                    &mut navigation,
                    start + Duration::from_millis(20 * tick),
                    settings,
                    false
                ));
                assert_eq!(
                    ui.center,
                    (
                        initial.0 + dx * 10. * tick as f64,
                        initial.1 + dy * 10. * tick as f64
                    )
                );
            }
            assert!(navigation.capture_pan_key(&key, false));
            ui.pan_keyboard(
                &mut navigation,
                start + Duration::from_millis(80),
                settings,
                false,
            );
            assert!(navigation.deadline().is_none());
            ui.home();
        }
        let (x, y) = transform.screen(ui.player_pixel().unwrap());
        let point = (x as u32, y as u32);
        ui.mouse_down(point);
        ui.cursor(Some((point.0 + 25, point.1 + 15)));
        assert_eq!(ui.center, (initial.0 - 25., initial.1 - 15.));
        assert!(ui.mouse_up(point, Duration::ZERO).is_none());
        assert!(ui.waypoints.is_empty());
        let (w, h) = ui.world.size();
        let half = (
            f64::from(transform.rect.w) / 2.,
            f64::from(transform.rect.h) / 2.,
        );
        ui.pan(-1e8, -1e8);
        assert_eq!(ui.center, half);
        assert!(!ui.pan(-1., -1.));
        ui.pan(1e8, 1e8);
        assert_eq!(ui.center, (f64::from(w) - half.0, f64::from(h) - half.1));
        assert!(!ui.pan(1., 1.));
        assert_eq!(ui.tile, Some(origin));
        assert_eq!(
            ui.player_pixel(),
            Some((initial.0 as u32, initial.1 as u32))
        );
    }

    #[test]
    #[ignore = "requires installed UAP atlas and Classic map panel"]
    fn installed_scroll_teleport_picker_returns_the_discovered_marker_on_release() {
        let vfs = Vfs::from_game(
            std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
            arcanum_rs::vfs::Policy::Ce,
        )
        .unwrap();
        let mut ui = MapUi::load(&ThemeSource::map(), vfs, Some(100), false, false).unwrap();
        let overworld = ui.atlas.catalog.new_game().unwrap().directory.clone();
        let site = ui
            .atlas
            .areas
            .values()
            .find(|a| a.name == "Tarant")
            .unwrap();
        let (id, tile, pixel) = (site.id, site.tile, site.pixel(ui.world.size().0).unwrap());
        let description = site.description.clone();
        ui.observe(&overworld, (90219, 84158), 0, &Default::default(), false);
        ui.open(None, false);
        assert!(!ui.spell_selection);
        ui.select_teleport().unwrap();
        ui.center = (f64::from(pixel.0), f64::from(pixel.1));
        ui.prepare((800, 600), None, None, None);
        let (x, y) = ui.transform().unwrap().screen(pixel);
        let point = (x.try_into().unwrap(), y.try_into().unwrap());
        ui.mouse_down(point);
        assert!(ui.mouse_up(point, Duration::ZERO).is_none());
        assert!(ui.atlas.destination.is_none());
        assert_eq!(
            ui.prepare((800, 600), Some(point), None, None)
                .diagnostics()["map_status"],
            "Select a discovered destination"
        );
        assert_eq!(
            ui.prepare((800, 600), None, None, None).diagnostics()["map_status"],
            ""
        );
        ui.atlas.discovered.insert(id);
        assert_eq!(
            ui.prepare((800, 600), Some(point), None, None)
                .diagnostics()["map_status"],
            description
        );
        ui.mouse_down(point);
        assert!(
            matches!(ui.mouse_up(point, Duration::ZERO), Some(Arrival::Spell(map, at))
            if map == ui.atlas.start_map && at == tile)
        );
        assert!(ui.waypoints.is_empty());
        ui.close();
        ui.open(None, false);
        assert!(!ui.spell_selection && ui.atlas.destination.is_none());
        ui.center = (f64::from(pixel.0), f64::from(pixel.1));
        // A normal click now plots a route or reports its actual rejection.
        ui.can_travel = false;
        ui.mouse_down(point);
        assert!(ui.mouse_up(point, Duration::ZERO).is_none());
        assert_eq!(
            ui.prepare((800, 600), Some(point), None, None)
                .diagnostics()["map_status"],
            "World travel is unavailable from this location."
        );
        let other = ui
            .atlas
            .areas
            .values()
            .find(|a| a.name == "Shrouded Hills")
            .unwrap();
        let other_pixel = other.pixel(ui.world.size().0).unwrap();
        let other_description = other.description.clone();
        ui.atlas.discovered.insert(other.id);
        ui.center = (other_pixel.0.into(), other_pixel.1.into());
        ui.travel_notice("Previous route could not be restored.");
        assert_eq!(
            ui.prepare((800, 600), Some(point), None, None)
                .diagnostics()["map_status"],
            other_description
        );
        ui.select_teleport().unwrap();
        ui.close();
        assert!(!ui.spell_selection && !ui.is_open() && ui.journey.is_none());
    }

    #[test]
    #[ignore = "requires installed Arcanum world atlas and terrain"]
    fn installed_encounter_lock_and_remaining_waypoints() {
        let vfs = Vfs::from_game(
            std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
            arcanum_rs::vfs::Policy::Ce,
        )
        .unwrap();
        let mut ui = MapUi::load(&ThemeSource::map(), vfs, None, false, false).unwrap();
        let overworld = ui.atlas.catalog.new_game().unwrap().directory.clone();
        let origin = (62624, 66080);
        let area = ui
            .atlas
            .areas
            .values()
            .find(|a| a.name == "Tarant")
            .unwrap();
        let (id, tarant) = (area.id, area.tile);
        let first = ui
            .travel_map
            .as_ref()
            .unwrap()
            .route(origin, tarant)
            .unwrap()[0];
        let scripts = arcanum_rs::content::script::State::default();
        ui.atlas.discovered.insert(id);
        ui.observe(&overworld, origin, 0, &scripts, false);
        ui.open(None, false);
        ui.append_waypoint(first, None).unwrap();
        ui.append_waypoint(tarant, Some(id)).unwrap();
        ui.start_journey(Duration::ZERO);
        let (steps, arrival) = ui.advance_travel(travel::INITIAL_DELAY, |_, tile, done| {
            assert_eq!(tile, first);
            assert!(!done);
            Ok(None)
        });
        assert_eq!(steps, 1);
        assert!(arrival.is_none());
        ui.interrupt_journey(Duration::from_secs(4));
        ui.close();
        assert_eq!(
            ui.interrupted.as_ref().unwrap().remaining,
            [(tarant, Some(id))]
        );
        assert!(
            ui.encounter_feedback(Duration::from_millis(3999), false)
                .is_some()
        );
        assert!(
            ui.encounter_feedback(Duration::from_secs(4), true)
                .is_some()
        );
        assert!(
            ui.encounter_feedback(Duration::from_secs(4), false)
                .is_none()
        );
        ui.observe(&overworld, first, 0, &scripts, false);
        ui.open(None, false);
        assert_eq!(ui.waypoints[0].tile, tarant);
        assert_eq!(
            ui.waypoints[0].steps,
            ui.travel_map
                .as_ref()
                .unwrap()
                .route(first, tarant)
                .unwrap()
        );
        ui.start_journey(Duration::ZERO);
        let (steps, arrival) = ui.advance_travel(Duration::from_secs(60), |_, _, _| Ok(None));
        assert!(steps > 1);
        assert!(matches!(arrival,Some(Arrival::Destination(_,tile)) if tile == tarant));
        assert!(ui.interrupted.is_none());
    }

    #[test]
    fn coordinate_readouts_use_original_west_and_south_format() {
        assert_eq!(
            format_world_readout(2000, (0, 0), (0, 0)),
            ("2000 W".into(), "0 S".into())
        );
        assert_eq!(
            format_world_readout(2000, (548, 1290), (2, 3)),
            ("1450 W".into(), "1293 S".into())
        );
    }

    #[test]
    fn map_zoom_and_ui_scale_share_the_same_marker_and_mouse_transform() {
        for (ui_scale, scale) in [(100, 1.), (125, 1.25), (150, 1.5), (200, 2.)] {
            let transform = Transform {
                rect: Rect {
                    x: 120,
                    y: 56,
                    w: 500,
                    h: 400,
                },
                center: (548., 1290.),
                scale,
                ui_scale,
            };
            let player = (548, 1290);
            let (x, y) = transform.screen(player);
            let picked = transform.at((x as u32, y as u32)).unwrap();
            assert_eq!(picked, player);
            let tile = travel::sector_center(picked, 2000).unwrap();
            assert_eq!(world_pixel(tile, 2000), Some(player));
            assert_eq!(transform.at((119, y as u32)), None);
        }
    }

    #[test]
    fn route_marks_are_clipped_to_the_scaled_canvas() {
        let rect = Rect {
            x: 20,
            y: 30,
            w: 10,
            h: 3,
        };
        let mut canvas = SpriteFrame {
            width: rect.w,
            height: rect.h,
            hotspot: (0, 0),
            offset: (0, 0),
            pixels: vec![[0; 4]; 30],
        };
        let red = [180, 50, 50, 255];
        dashed_segment(&mut canvas, rect, (14, 31), (36, 31), red);
        assert!(canvas.pixels[10..20].contains(&red));
        assert!(
            canvas.pixels[..10]
                .iter()
                .chain(&canvas.pixels[20..])
                .all(|&p| p == [0; 4])
        );
    }

    #[test]
    fn waypoint_segments_follow_pan_and_zoom_at_fractional_ui_scales() {
        let rect = Rect {
            x: 120,
            y: 70,
            w: 100,
            h: 80,
        };
        let red = [160, 50, 50, 255];
        let blue = [50, 50, 110, 255];
        for (ui_scale, scale, center) in [(100, 1., (50., 50.)), (125, 2.5, (51., 49.))] {
            let transform = Transform {
                rect,
                center,
                scale,
                ui_scale,
            };
            let mut canvas = SpriteFrame {
                width: rect.w,
                height: rect.h,
                hotspot: (0, 0),
                offset: (0, 0),
                pixels: vec![[0; 4]; (rect.w * rect.h) as usize],
            };
            let [a, b, c] = [(40, 45), (58, 45), (58, 55)].map(|p| transform.screen(p));
            dashed_segment(&mut canvas, rect, a, b, red);
            dashed_segment(&mut canvas, rect, b, c, blue);
            let pixel = |(x, y): (i32, i32)| {
                canvas.pixels[((y - rect.y) * rect.w as i32 + x - rect.x) as usize]
            };
            assert_eq!(pixel(a), red);
            assert_eq!(pixel((a.0 + 3, a.1)), red);
            assert_eq!(pixel((a.0 + 4, a.1)), [0; 4]);
            assert_eq!(pixel(b), blue);
            assert_eq!(pixel((b.0, b.1 + 3)), blue);
            assert_eq!(pixel((b.0 - 1, b.1 + 3)), [0; 4]);
        }
    }

    #[test]
    fn visited_tiles_light_only_their_original_neighbor_corners() {
        let visited = BTreeSet::from([0u32]);
        assert_eq!(visible_corners(Some(&visited), (3, 3), (0, 0)), 15);
        assert_eq!(visible_corners(Some(&visited), (3, 3), (1, 0)), 9);
        assert_eq!(visible_corners(Some(&visited), (3, 3), (1, 1)), 8);
        assert_eq!(visible_corners(Some(&visited), (3, 3), (2, 0)), 0);
    }
}
