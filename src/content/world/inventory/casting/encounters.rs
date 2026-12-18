//! CE wmap_rnd uses regional frequency, power and table overrides on the starting map.
use super::*;
use crate::content::maps::Catalog;
use crate::random::Random;

#[derive(Clone, Default, Serialize, Deserialize)]
pub(in crate::content::world::inventory) struct Schedule {
    pub(in crate::content::world::inventory) due: Option<u64>,
    random: Random,
    #[serde(default)]
    counts: BTreeMap<i32, u32>,
    #[serde(default, skip_deserializing)]
    last: Option<Value>,
}
impl Schedule {
    fn tick(&mut self, now: u64) -> bool {
        if self.due.is_some_and(|due| now < due) {
            return false;
        }
        let delay = 60 * (300 + self.random.below(401));
        self.due.replace(now.saturating_add(delay)).is_some()
    }

    fn count(&mut self, key: i32) {
        let count = self.counts.entry(key).or_default();
        *count = count.saturating_add(1);
    }
}

pub struct Encounter {
    pub tile: Tile,
    entry: i32,
    source: String,
    second: u64,
    groups: Vec<(u32, u16)>,
}

pub(in crate::content::world::inventory) struct Member {
    resident: mobile::population::Resident,
    facing: u8,
    frame: Arc<LoadedFrame>,
    gear: loadout::Loadout,
}

pub struct PreparedEncounter {
    members: Vec<Member>,
    random: Random,
}
pub(in crate::content::world::inventory) struct Ruleset {
    start_map: String,
    source: String,
    charts: [Vec<(Tile, u32, i32)>; 3],
    tables: BTreeMap<i32, Vec<Entry>>,
}
struct Entry {
    key: i32,
    weight: u32,
    groups: Vec<(u32, u16, u16)>,
    min: i32,
    max: i32,
    flag: Option<i32>,
    limit: Option<u32>,
}
fn number<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.trim()
        .trim_end_matches('%')
        .parse()
        .map_err(|_| format!("Invalid encounter number {s:?}"))
}
impl Entry {
    fn parse(key: i32, line: &str) -> Result<Self, String> {
        let mut fields = line.split(',').map(str::trim);
        let mut e = Self {
            key,
            weight: number(fields.next().unwrap_or(""))?,
            groups: vec![],
            min: 0,
            max: 32000,
            flag: None,
            limit: None,
        };
        while let Some(f) = fields.next().filter(|s| !s.is_empty()) {
            let (label, v) = f
                .split_once(':')
                .ok_or_else(|| format!("Invalid encounter clause {f}"))?;
            match label.trim().to_ascii_lowercase().as_str() {
                "first" | "second" | "third" | "fourth" | "fifth" => {
                    let proto = number(v)?;
                    let range = fields.next().ok_or("Missing encounter count")?;
                    let (a, b) = range.split_once('-').unwrap_or((range, range));
                    // TIG reads comma-delimited numeric ranges with atoi. In shipped tables
                    // an omitted comma can leave the next keyword inside the upper bound.
                    let digits = b
                        .trim_start()
                        .bytes()
                        .take_while(u8::is_ascii_digit)
                        .count();
                    let (lo, hi) = (number(a)?, number(&b.trim_start()[..digits])?);
                    if lo > hi {
                        return Err("Reversed encounter range".into());
                    }
                    e.groups.push((proto, lo, hi));
                    if digits < b.trim().len() {
                        break;
                    }
                }
                "minlevel" => e.min = number(v)?,
                "maxlevel" => e.max = number(v)?,
                "globalflag" => e.flag = Some(number(v)?).filter(|&n| n != -1),
                "triggercount" => e.limit = u32::try_from(number::<i32>(v)?).ok(),
                _ => return Err(format!("Unknown encounter field {label}")),
            }
        }
        if e.groups.is_empty() {
            return Err("No encounter prototypes".into());
        }
        Ok(e)
    }
}
impl Ruleset {
    fn load(vfs: &mut Vfs) -> Result<Self, String> {
        let catalog = Catalog::load(vfs).map_err(|e| e.to_string())?;
        let start_map = catalog.new_game()?.directory.clone();
        let table = load_mes(vfs, "rules/wmap_rnd.mes").map_err(|e| e.to_string())?;
        let tables_end = 54 + i64::from(number::<u32>(table.mes.get(49999).unwrap_or("0"))?);
        let mut charts: [Vec<(Tile, u32, i32)>; 3] = Default::default();
        let mut tables: BTreeMap<i32, Vec<Entry>> = BTreeMap::new();
        for (key, row) in table.mes.entries() {
            match key {
                10000..40000 => {
                    let fields = row.split(',').map(str::trim).collect::<Vec<_>>();
                    let [x, y, r, v] = fields.as_slice() else {
                        return Err(format!("Invalid region {key}"));
                    };
                    let i = (key / 10000 - 1) as usize;
                    let value = if i == 1 {
                        ["none", "easy", "average", "powerful"]
                            .iter()
                            .position(|s| v.eq_ignore_ascii_case(s))
                            .ok_or_else(|| format!("Unknown encounter power {v}"))?
                            as i32
                    } else {
                        number(v)?
                    };
                    charts[i].push(((number(x)?, number(y)?), number(r)?, value));
                }
                50000.. if i64::from((key - 50000) / 100) < tables_end => {
                    let entries = tables.entry((key - 50000) / 100).or_default();
                    if entries.len() != ((key - 50000) % 100) as usize {
                        return Err(format!("Discontinuous encounter table at {key}"));
                    }
                    entries.push(Entry::parse(key, row).map_err(|e| format!("{key}: {e}"))?);
                }
                _ => (),
            }
        }
        for chart in &mut charts {
            chart.sort_by_key(|v| v.1)
        }
        Ok(Self {
            start_map,
            source: table.source.to_string(),
            charts,
            tables,
        })
    }
    fn roll_table(
        &self,
        resting: bool,
        at: Tile,
        word: u16,
        now: u64,
        rng: &mut Random,
    ) -> Option<i32> {
        let region = |i: usize| {
            self.charts[i]
                .iter()
                .find(|(o, r, _)| at.0.abs_diff(o.0).max(at.1.abs_diff(o.1)) <= *r)
                .map(|v| v.2)
        };
        let frequency = region(0)
            .unwrap_or(5)
            .saturating_mul(if resting { 5 } else { 1 });
        if rng.below(100) as i32 >= frequency {
            return None;
        }
        let power = region(1).unwrap_or(2);
        if power == 0 {
            return None;
        }
        // Indexed by original TDF terrain type. Zero prohibits encounters.
        let kind = |n: u16| {
            [1, 3, 0, 2, 7, 6, 9, 2, 6, 0, 4, 2, 8, 5]
                .get(n as usize)
                .copied()
                .unwrap_or(0)
        };
        let terrain = kind(word >> 11);
        if terrain == 0 || kind((word >> 6) & 31) == 0 {
            return None;
        }
        let night = !(6..18).contains(&((now / 3600) % 24));
        Some(
            region(2)
                .filter(|v| *v != -1)
                .unwrap_or(i32::from(night) + 2 * power + 6 * terrain - 8),
        )
    }

    fn draw(
        &self,
        table: i32,
        level: i32,
        scripts: &crate::content::script::State,
        counts: &BTreeMap<i32, u32>,
        rng: &mut Random,
    ) -> Option<&Entry> {
        let eligible = self.tables.get(&table)?.iter().filter(|e| {
            (e.min..=e.max).contains(&level)
                && e.flag.is_none_or(|f| scripts.global_flag(f))
                && e.limit
                    .is_none_or(|max| counts.get(&e.key).copied().unwrap_or(0) < max)
        });
        let total = eligible.clone().map(|e| u64::from(e.weight)).sum::<u64>();
        if total == 0 {
            return None;
        }
        let mut roll = rng.below(total) + 1;
        let mut last = None;
        for entry in eligible {
            last = Some(entry);
            if roll < u64::from(entry.weight) {
                break;
            }
            roll -= u64::from(entry.weight);
        }
        last
    }
}

impl InventoryReader {
    pub fn travel_encounter(
        &mut self,
        w: &mut InteractiveWorld,
        map: &crate::content::travel::TravelMap,
        at: Tile,
        now: u64,
    ) -> Result<Option<Encounter>, String> {
        if !w.cache.inventory.encounter.tick(now) {
            return Ok(None);
        }
        let Some(word) = map
            .encounter_terrain(&mut self.vfs, at)
            .map_err(|e| e.to_string())?
        else {
            return Ok(None);
        };
        self.select_encounter(w, at, word, now)
    }

    fn select_encounter(
        &mut self,
        w: &mut InteractiveWorld,
        at: Tile,
        word: u16,
        now: u64,
    ) -> Result<Option<Encounter>, String> {
        let rules = self
            .encounter_rules
            .get_or_insert_with(|| Ruleset::load(&mut self.vfs))
            .as_ref()
            .map_err(Clone::clone)?;
        if rules.start_map != w.map {
            return Ok(None);
        }
        let mut rng = w.cache.inventory.encounter.random;
        let selected = rules
            .roll_table(w.rest.is_some(), at, word, now, &mut rng)
            .and_then(|table| {
                rules.draw(
                    table,
                    w.character_statistics().level,
                    &w.cache.scripts,
                    &w.cache.inventory.encounter.counts,
                    &mut rng,
                )
            });
        let schedule = &mut w.cache.inventory.encounter;
        schedule.random = rng;
        let Some(e) = selected else { return Ok(None) };
        let groups: Vec<_> = e
            .groups
            .iter()
            .map(|&(proto, lo, hi)| {
                (
                    proto,
                    if lo == hi {
                        lo
                    } else {
                        lo + schedule.random.below(u64::from(hi - lo) + 1) as u16
                    },
                )
            })
            .collect();
        if groups.iter().all(|&(_, count)| count == 0) {
            schedule.count(e.key);
            return Ok(None);
        }
        Ok(Some(Encounter {
            tile: at,
            entry: e.key,
            source: rules.source.clone(),
            second: now,
            groups,
        }))
    }

    pub fn tick_wilderness_encounter(&mut self, w: &mut InteractiveWorld, now: u64) -> bool {
        if !w.cache.inventory.encounter.tick(now) {
            return false;
        }
        let Some((at, 0)) = w.player_map_position() else {
            return false;
        };
        let Some(word) = w.cache.entries[&tile_sector_id(at)].0.terrain_word else {
            return false;
        };
        let result = self
            .select_encounter(w, at, word, now)
            .and_then(|selected| {
                let Some(encounter) = selected else {
                    return Ok(false);
                };
                let group = self.prepare_encounter(w, w, &encounter)?;
                group.enter(w, &encounter);
                Ok(true)
            });
        result.unwrap_or_else(|e| {
            w.cache.inventory.encounter.last = Some(json!({"error":e,"second":now}));
            false
        })
    }

    /// Validate the complete group against the destination before transferring the party.
    pub fn prepare_encounter(
        &mut self,
        w: &InteractiveWorld,
        previous: &InteractiveWorld,
        encounter: &Encounter,
    ) -> Result<PreparedEncounter, String> {
        let at = encounter.tile;
        if w.player_map_position() != Some((at, 0)) {
            return Err("Encounter requires a loaded wilderness sector".into());
        }
        let mut slots = Vec::new();
        let mut prototypes = Prototypes::default();
        let inv = &previous.cache.inventory;
        let mut occupied: BTreeSet<_> = inv
            .magick
            .offsets
            .values()
            .filter(|p| p.map == w.map)
            .map(|p| p.tile)
            .collect();
        let mut seq = inv.state.next_generated;
        let mut rng = inv.encounter.random;
        let origin = if rng.below(100) < 50 {
            (at.0.saturating_sub(6), at.1)
        } else {
            (at.0, at.1.saturating_sub(6))
        };
        for &(proto, count) in &encounter.groups {
            let serial = crate::prototype::BasicPrototypeId(proto)
                .serialized()
                .ok_or("Invalid encounter prototype")?;
            for k in 0..u32::from(count) {
                let ideal = (
                    origin.0.saturating_add(u32::from(k != 0)),
                    origin.1.saturating_add(if k == 0 { 1 } else { k / 3 }),
                );
                let cell = |t| SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, t);
                let Some(tile) = spawn_tile(at, ideal, cell, &occupied, &mut rng) else {
                    continue;
                };
                let mut id = OriginalId {
                    kind: u16::MAX,
                    payload: [0; 16],
                };
                id.payload[..8].copy_from_slice(&seq.to_le_bytes());
                let facing = npc::facing(tile, at).unwrap_or(0);
                let member =
                    self.prepare_npc(id, serial.0, tile, facing, &mut prototypes, &mut rng)?;
                seq = seq
                    .checked_add(1 + member.gear.count() as u64)
                    .filter(|n| *n < (usize::MAX / 2 - 2) as u64)
                    .ok_or("Runtime identity overflow")?;
                occupied.insert(tile);
                slots.push(member);
            }
        }
        Ok(PreparedEncounter {
            members: slots,
            random: rng,
        })
    }

    fn prepare_npc(
        &mut self,
        id: OriginalId,
        prototype: u32,
        tile: Tile,
        facing: u8,
        prototypes: &mut Prototypes,
        rng: &mut Random,
    ) -> Result<Member, String> {
        let resident = mobile::population::Resident::generated_npc(
            id,
            prototype,
            tile,
            &mut self.vfs,
            prototypes,
        )?;
        let art = resident
            .current_art
            .value()
            .ok_or("Generated actor has no original ART")?;
        let frame = standing(
            &mut self.vfs,
            &mut self.frames,
            (art & !(7 << 11)) | u32::from(facing) << 11,
        )?;
        let gear = loadout::Loadout::prepare(
            &mut self.vfs,
            &mut self.frames,
            &resident.prototype.as_ref().unwrap().defaults,
            rng,
        )?;
        Ok(Member {
            resident,
            facing,
            frame,
            gear,
        })
    }

    pub(in crate::content::world) fn prepare_script_spawns(
        &mut self,
        w: &InteractiveWorld,
        requests: &[(u32, Tile)],
    ) -> Result<impl FnOnce(&mut InteractiveWorld) + use<>, String> {
        enum Spawn {
            Npc(Box<Member>),
            Ground(Box<Item>, GroundArt),
        }
        let mut rng = w.cache.inventory.loot_random;
        let mut spawns = Vec::new();
        let mut count = 0u64;
        for &(prototype, at) in requests {
            // CE SAT_CREATE_OBJECT uses the same displacement search for
            // ground items and actors. Validate the entire batch before
            // committing the script, including its OFF and detach writes.
            let tile = Self::script_spawn_tile(w, at, &mut rng);
            let proto = crate::prototype::SerializedPrototypeId(prototype);
            let (source, bytes) =
                crate::content::sector::read_static_prototype(&mut self.vfs, proto)
                    .map_err(|e| e.to_string())?;
            let category = crate::prototype::decode_header(&bytes)
                .map_err(|e| format!("{source}: {e}"))?
                .object_type;
            let id = w.cache.inventory.state.generated_id();
            let spawn = match category {
                16 => {
                    let member = self.prepare_npc(
                        id,
                        prototype,
                        tile,
                        npc::facing(tile, at).unwrap_or(0),
                        &mut Prototypes::default(),
                        &mut rng,
                    )?;
                    count += member.gear.count() as u64;
                    Spawn::Npc(Box::new(member))
                }
                5..=14 => {
                    let mut item =
                        Session::load_item_prototype(&mut self.vfs, &mut self.frames, id, proto)?;
                    item.original = Place::Ground(w.map.clone(), tile);
                    let art = w
                        .records(&mut self.vfs)
                        .ground_art(&item, tile, w.reference)?;
                    Spawn::Ground(Box::new(item), art)
                }
                _ => {
                    return Err(format!(
                        "{source}: unsupported CreateObject category {category}"
                    ));
                }
            };
            count += 1;
            spawns.push(spawn);
        }
        w.cache
            .inventory
            .state
            .next_generated
            .checked_add(count)
            .filter(|n| *n <= (usize::MAX / 2 - 2) as u64)
            .ok_or("Runtime identity overflow")?;
        Ok(move |w: &mut InteractiveWorld| {
            if spawns.is_empty() {
                return;
            }
            for spawn in spawns {
                match spawn {
                    Spawn::Npc(member) => {
                        let id = member.place(w);
                        w.cache.inventory.permanent_flags(
                            &Subject::Mobile(id),
                            Field::Critter,
                            0x20000,
                            true,
                        );
                    }
                    Spawn::Ground(mut item, art) => {
                        let inv = &mut w.cache.inventory;
                        item.id = inv.state.generated_id();
                        inv.state.next_generated += 1;
                        inv.ground.insert(item.id, art);
                        let place = item.original.clone();
                        inv.state.put(*item, place, None);
                        inv.revision += 1;
                    }
                }
            }
            w.cache.inventory.loot_random = rng;
            w.refresh_spell_state();
        })
    }

    fn script_spawn_tile(w: &InteractiveWorld, at: Tile, rng: &mut Random) -> Tile {
        let cell = |tile| SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, tile);
        let occupied = |tile| {
            w.cache
                .active_actors
                .keys()
                .any(|key| (key.1.2, key.1.1) == tile)
        };
        (0..10)
            .find_map(|_| {
                let distance = 1 + rng.below(3) as i32;
                displacement(
                    at,
                    distance,
                    cell,
                    |t| !occupied(t) && collision::can_stand(cell(t)),
                    rng,
                )
            })
            .unwrap_or(at)
    }

    pub(in crate::content::world::inventory) fn prepare_transformation(
        &mut self,
        w: &InteractiveWorld,
        old: OriginalId,
        prototype: u32,
    ) -> Result<(Member, Random, [i64; 2]), String> {
        let (r, tile) = w
            .actor_order(old)
            .and_then(|key| w.cache.npc(key))
            .ok_or("Missing transform subject")?;
        let inv = &w.cache.inventory;
        let facing = inv
            .magick
            .facing(old)
            .unwrap_or(((r.current_art.value().unwrap_or(0) >> 11) & 7) as u8);
        let (_, stats) = inv.npc_vitals(
            old,
            &r.prototype
                .as_ref()
                .ok_or("Missing transform prototype")?
                .defaults,
            &r.instance(),
        );
        let mut rng = inv.loot_random;
        let member = self.prepare_npc(
            inv.state.generated_id(),
            prototype,
            tile,
            facing,
            &mut Prototypes::default(),
            &mut rng,
        )?;
        inv.state
            .next_generated
            .checked_add(1 + member.gear.count() as u64)
            .filter(|n| *n < (usize::MAX / 2 - 2) as u64)
            .ok_or("Runtime identity overflow")?;
        Ok((
            member,
            rng,
            [
                100 * stats.current_health / stats.max_health.max(1),
                100 * stats.current_fatigue / stats.max_fatigue.max(1),
            ],
        ))
    }
}

fn spawn_tile(
    at: Tile,
    ideal: Tile,
    cell: impl Fn(Tile) -> Option<collision::Cell>,
    occupied: &BTreeSet<Tile>,
    rng: &mut Random,
) -> Option<Tile> {
    let free = |tile| tile != at && !occupied.contains(&tile) && collision::can_stand(cell(tile));
    if !cell(ideal)?.terrain_blocked {
        return free(ideal).then_some(ideal);
    }
    displacement(at, 6, &cell, free, rng)
}

// CE target_find_displacement_loc follows a short path in a random direction.
pub(in crate::content::world::inventory) fn displacement(
    at: Tile,
    distance: i32,
    cell: impl Fn(Tile) -> Option<collision::Cell>,
    free: impl Fn(Tile) -> bool,
    rng: &mut Random,
) -> Option<Tile> {
    let &(dx, dy) = collision::DIRECTIONS.get(rng.below(9) as usize)?;
    let goal = (
        at.0.checked_add_signed(distance * dx)?,
        at.1.checked_add_signed(distance * dy)?,
    );
    let path = crate::content::player::path::find(at, goal, &cell)?;
    if path.len() > distance as usize + 1 {
        return None;
    }
    let mut tile = at;
    for direction in path {
        tile = interaction::neighbor(tile, direction)?;
        if free(tile) {
            return Some(tile);
        }
    }
    None
}

impl Member {
    fn place(self, w: &mut InteractiveWorld) -> OriginalId {
        let inv = &mut w.cache.inventory;
        let Member {
            resident: r,
            facing,
            frame,
            gear,
        } = self;
        let tile = r.tile.expect("prepared encounter placement");
        let sequence = inv.state.next_generated;
        // Follower transfer can allocate runtime identities before entry.
        let mut r = r;
        r.id = inv.state.generated_id();
        let id = r.id;
        inv.state.next_generated += 1;
        gear.commit(inv, &w.map, id);
        inv.magick.offsets.insert(
            id.key(),
            Placement {
                generator: None,
                prototype: Some(r.prototype_id),
                origin_map: None,
                map: w.map.clone(),
                source: tile,
                tile,
                sequence,
            },
        );
        inv.magick.moved.insert(id, (Arc::new(r), frame));
        inv.magick.face(id, facing);
        id
    }

    pub(in crate::content::world::inventory) fn transform(
        self,
        w: &mut InteractiveWorld,
        old: OriginalId,
        rng: Random,
        ratios: [i64; 2],
    ) -> OriginalId {
        let id = self.place(w);
        let inv = &mut w.cache.inventory;
        inv.loot_random = rng;
        let r = &inv.magick.moved[&id].0;
        let (_, stats) = inv.npc_vitals(id, &r.prototype.as_ref().unwrap().defaults, &r.instance());
        let delta = inv.magick.actors.entry(id.key()).or_default();
        delta.health = Some(
            (stats.max_health * (100 - ratios[0]) / 100)
                .clamp(0, stats.max_health.saturating_sub(1).max(0)) as i32,
        );
        delta.fatigue = Some((stats.max_fatigue * (100 - ratios[1]) / 100) as i32);
        for change in inv.state.changes.values_mut() {
            if matches!(change.place, Place::Owned(Owner::OriginalObject(_, owner)) | Place::WornBy(_, owner, _) if owner == old)
            {
                change.place = Place::Retired;
                change.slot = None;
            }
        }
        inv.magick.active.retain_mut(|run| {
            let before = run.bindings.len();
            run.bindings.retain(|b| b.target != Subject::Mobile(old));
            before == 0 || !run.bindings.is_empty() || !run.summons.is_empty()
        });
        inv.remove_mobile(old);
        w.refresh_spell_state();
        id
    }
}

impl PreparedEncounter {
    pub fn enter(self, w: &mut InteractiveWorld, encounter: &Encounter) {
        let mut report = Vec::new();
        for member in self.members {
            let tile = member.resident.tile;
            let prototype = member.resident.prototype_id;
            let id = member.place(w);
            report.push(json!({"id":id.key(),"prototype":prototype,"tile":tile}));
        }
        let inv = &mut w.cache.inventory;
        inv.encounter.random = self.random;
        inv.encounter.count(encounter.entry);
        inv.encounter.last = Some(
            json!({"entry":encounter.entry,"source":encounter.source,"actors":report,"tile":encounter.tile,"second":encounter.second}),
        );
        w.finish_rest("wilderness_encounter");
        w.refresh_spell_state();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{
        map_atlas::{Area, Atlas},
        save,
        travel::{InterruptedTravel, TravelMap},
    };

    fn write_scenario(w: &InteractiveWorld, destination: &Area, name: &str) {
        if std::env::var_os("ARCANUM_WRITE_ENCOUNTER_SCENARIOS").is_none() {
            return;
        }
        let state = save::State {
            map: w.map.clone(),
            tile: w.player_map_position().unwrap().0,
            facing: w.player_facing().unwrap(),
            camera_offset: None,
            clock: (11, 0),
            objects: w.save_objects(),
            scripts: w.script_state().clone(),
            doors: Default::default(),
            discovered: [destination.id].into(),
            explored: Default::default(),
            town_notes: Default::default(),
            interrupted_travel: Some(InterruptedTravel {
                remaining: vec![(destination.tile, Some(destination.id))],
                map_lock: Duration::ZERO,
            }),
        };
        save::Store::user()
            .unwrap()
            .write(
                None,
                save::Metadata {
                    name: format!("M104-R – {name}"),
                    location: format!("Road to {}", destination.name),
                    hours: 11,
                    saved_at_ms: 0,
                },
                &state,
                &[],
            )
            .unwrap();
    }

    #[test]
    #[ignore = "requires installed Arcanum encounter tables, prototypes, SCR and DLG"]
    fn installed_travel_encounter_dialogue_and_restart() {
        let open = || {
            Vfs::from_game(
                std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
                crate::vfs::Policy::Ce,
            )
            .unwrap()
        };
        let mut vfs = open();
        let atlas = Atlas::load(&mut vfs).unwrap();
        let map = atlas.catalog.new_game().unwrap();
        let terrain = TravelMap::load(&mut vfs, &map.directory).unwrap();
        let tarant = atlas.areas.values().find(|a| a.name == "Tarant").unwrap();
        let origin = (62624, 66080);
        let at = terrain.route(origin, tarant.tile).unwrap()[0];
        let second = 12 * 3600;
        for (flag, expected) in [(2626, 50608), (2627, 50604)] {
            let (mut w, mut reader) = npc::tests::campaign_at(origin, None);
            w.cache.scripts.set_global_flag(flag).unwrap();
            if flag == 2626 {
                w.cache.inventory.character.base[7] = 15;
                w.cache.inventory.character.basic_skills[11] = 3;
            }
            w.adjust_player_gold(&mut vfs, 1000).unwrap();
            let schedule = &mut w.cache.inventory.encounter;
            schedule.random = serde_json::from_value(json!(119)).unwrap();
            schedule.due = Some(second);
            write_scenario(
                &w,
                tarant,
                if flag == 2626 {
                    "Molochean Hand"
                } else {
                    "Roadside robbers"
                },
            );
            let rolled = reader
                .travel_encounter(&mut w, &terrain, at, second)
                .unwrap()
                .unwrap();
            assert_eq!(rolled.entry, expected);
            let (mut destination, _, _) = npc::tests::prepared_scene("5000", Some(at), None);
            destination.start_placed_player().unwrap();
            let group = reader.prepare_encounter(&destination, &w, &rolled).unwrap();
            destination.inherit_object_state(&mut w);
            group.enter(&mut destination, &rolled);
            let schedule = &destination.cache.inventory.encounter;
            assert_eq!(schedule.counts[&rolled.entry], 1);
            let members = schedule.last.as_ref().unwrap()["actors"]
                .as_array()
                .unwrap()
                .clone();
            // CE restarts formation offsets for each prototype slot and discards overlaps.
            assert_eq!(members.len(), usize::from(rolled.groups.last().unwrap().1));
            reader.tick_heartbeats(&mut destination, Duration::ZERO, (800, 600));
            reader.present_script_speech(&mut destination);
            assert!(
                destination.conversation().is_some(),
                "members {members:?} heartbeats {} dialogue {}",
                destination.heartbeat_report(),
                destination.dialogue_diagnostic()
            );
            let answer = |reader: &mut InventoryReader, w: &mut InteractiveWorld, line| {
                let i = w
                    .conversation()
                    .unwrap()
                    .turn
                    .responses
                    .iter()
                    .position(|r| r.id == Some(line) && r.available)
                    .unwrap_or_else(|| {
                        panic!("missing response {line}: {}", w.dialogue_diagnostic())
                    });
                assert!(
                    reader.choose_dialogue_response(w, i),
                    "{}",
                    w.dialogue_diagnostic()
                );
            };
            if flag == 2626 {
                for line in [2, 32, 51] {
                    answer(&mut reader, &mut destination, line);
                }
            } else {
                let gold = destination.inventory_counters()[0];
                answer(&mut reader, &mut destination, 62);
                assert_eq!(destination.inventory_counters()[0], gold - 200);
            }
            assert!(destination.conversation().is_none());
            let gold = destination.inventory_counters()[0];
            let (mut restored, mut reader) = npc::tests::campaign_at(at, Some(&destination));
            for actor in members {
                let id = parse_id(actor["id"].as_str().unwrap()).unwrap();
                assert!(restored.actor_order(id).is_some());
            }
            assert_eq!(restored.cache.inventory.encounter.counts[&rolled.entry], 1);
            assert_eq!(
                restored.cache.inventory.encounter.random,
                destination.cache.inventory.encounter.random
            );
            assert_eq!(
                restored.cache.inventory.encounter.due,
                destination.cache.inventory.encounter.due
            );
            for second in [0, 5] {
                reader.tick_heartbeats(&mut restored, Duration::from_secs(second), (800, 600));
                reader.present_script_speech(&mut restored);
                reader.tick_combat(&mut restored, Duration::from_secs(second));
                assert!(restored.conversation().is_none());
                assert!(!restored.combat_blocks_travel());
                assert_eq!(restored.inventory_counters()[0], gold);
            }
        }
    }

    fn seed(value: u64) -> Random {
        serde_json::from_value(json!(value)).unwrap()
    }

    #[test]
    #[ignore = "requires installed Arcanum terrain, encounter prototypes and combat data"]
    fn installed_travel_encounter_vendigroth_spiders() {
        let mut vfs = Vfs::from_game(
            std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
            crate::vfs::Policy::Ce,
        )
        .unwrap();
        let atlas = Atlas::load(&mut vfs).unwrap();
        let terrain =
            TravelMap::load(&mut vfs, &atlas.catalog.new_game().unwrap().directory).unwrap();
        let tulla = atlas.areas.values().find(|a| a.name == "Tulla").unwrap();
        let origin = (23520, 36256);
        let at = terrain.route(origin, tulla.tile).unwrap()[0];
        let (mut w, mut reader) = npc::tests::campaign_at(origin, None);
        let noon = 12 * 3600;
        w.cache.inventory.encounter.random = seed(203);
        w.cache.inventory.encounter.due = Some(noon);
        write_scenario(&w, tulla, "Vendigroth spiders");
        let rolled = reader
            .travel_encounter(&mut w, &terrain, at, noon)
            .unwrap()
            .unwrap();
        assert_eq!(rolled.entry, 53402);
        let (mut next, camera, _) = npc::tests::prepared_scene("5000", Some(at), None);
        next.start_placed_player().unwrap();
        let group = reader.prepare_encounter(&next, &w, &rolled).unwrap();
        next.inherit_object_state(&mut w);
        group.enter(&mut next, &rolled);
        next.prepare(&camera, (1280, 720), (0, 0)).unwrap();
        reader.tick_heartbeats(&mut next, Duration::ZERO, (800, 600));
        reader.tick_combat(&mut next, Duration::ZERO);
        assert!(next.conversation().is_none());
        assert!(next.combat_blocks_travel(), "{}", next.combat_status());
    }

    #[test]
    fn encounter_table_depends_on_both_terrain_types_region_frequency_and_hour() {
        let at = (500, 500);
        let mut rules = Ruleset {
            start_map: String::new(),
            source: String::new(),
            charts: [
                vec![(at, 10, 100)],
                vec![(at, 2, 1)],
                vec![(at, 0, 55), (at, 10, -1)],
            ],
            tables: BTreeMap::new(),
        };
        let plains = 3 << 11;
        let lookup = |rules: &Ruleset, pos, word, hour: u64, resting| {
            rules.roll_table(resting, pos, word, hour * 3600, &mut seed(1))
        };
        assert_eq!(lookup(&rules, at, plains, 12, false), Some(55));
        assert_eq!(lookup(&rules, (501, 501), plains, 6, false), Some(6));
        assert_eq!(lookup(&rules, (502, 502), plains, 18, false), Some(7));
        assert_eq!(lookup(&rules, (503, 503), plains, 17, false), Some(8));
        for word in [2 << 11, plains | (9 << 6)] {
            assert_eq!(lookup(&rules, at, word, 12, false), None);
        }
        rules.charts[1][0].2 = 0;
        assert_eq!(lookup(&rules, at, plains, 12, false), None);
        rules.charts[1].clear();
        let roll = seed(1).below(100) as i32 + 1;
        rules.charts[0][0].2 = roll - 1;
        assert_eq!(lookup(&rules, at, plains, 12, false), None);
        assert_eq!(lookup(&rules, at, plains, 12, true), Some(55));
        rules.charts[0][0].2 = roll;
        assert_eq!(lookup(&rules, at, plains, 12, false), Some(55));
    }

    #[test]
    fn encounter_weights_only_include_eligible_rows_and_preserve_ce_boundary() {
        let rows = [
            "2%, First: 11001, 1, MinLevel: 3, MaxLevel: 4, GlobalFlag: 300, TriggerCount: 1",
            "1%, First: 11002, 1, MinLevel: 4, MaxLevel: 4",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, row)| Entry::parse(50000 + i as i32, row).unwrap())
        .collect();
        let rules = Ruleset {
            start_map: String::new(),
            source: String::new(),
            charts: Default::default(),
            tables: [(0, rows)].into(),
        };
        let mut scripts = crate::content::script::State::default();
        let mut counts = BTreeMap::new();
        let draw = |level, state: &_, counts: &_, s| {
            rules
                .draw(0, level, state, counts, &mut seed(s))
                .map(|e| e.key)
        };
        assert_eq!(draw(3, &scripts, &counts, 1), None);
        scripts.set_global_flag(300).unwrap();
        for l in [2, 5] {
            assert_eq!(draw(l, &scripts, &counts, 1), None);
        }
        assert_eq!(draw(3, &scripts, &counts, 1), Some(50000));
        let mut seen = BTreeSet::new();
        for s in 1..=34 {
            let roll = seed(s).below(3) + 1;
            seen.insert(roll);
            assert_eq!(
                draw(4, &scripts, &counts, s),
                Some(if roll < 2 { 50000 } else { 50001 })
            );
        }
        assert_eq!(seen.len(), 3);
        counts.insert(50000, 1);
        assert_eq!(draw(4, &scripts, &counts, 1), Some(50001));
        assert_eq!(draw(3, &scripts, &counts, 1), None);
    }

    #[test]
    fn encounter_groups_preserve_counts_and_eligibility() {
        let row = Entry::parse(50001,"30%, First: 11001, 1, Second: 11002, 2-4, MinLevel: 3, MaxLevel: 12, GlobalFlag: 300, TriggerCount: 1").unwrap();
        assert_eq!(row.groups, [(11001, 1, 1), (11002, 2, 4)]);
        assert_eq!(
            (row.weight, row.min, row.max, row.flag, row.limit),
            (30, 3, 12, Some(300), Some(1))
        );
        assert!(Entry::parse(50001, "30%, First: 11001, 4-2").is_err());
    }

    #[test]
    #[ignore = "requires ARCANUM_GAME_DIR with the original encounter and item tables"]
    fn installed_recovery_programs_and_wilderness_groups() {
        let root = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut vfs = Vfs::from_game(root, crate::vfs::Policy::Ce).unwrap();
        let rules = Ruleset::load(&mut vfs).unwrap();
        assert!(rules.charts.iter().all(|c| !c.is_empty()));
        assert!(!rules.tables[&0].is_empty());
        let list = load_mes(&mut vfs, "rules/spelllist.mes").unwrap();
        for (id, expected, amount) in [
            (150, Channel::Normal, 20),
            (151, Channel::Fatigue, 20),
            (152, Channel::Poison, 80),
        ] {
            let p = Program::decode(&list.mes, id).unwrap();
            assert!(p.components.iter().any(|c|matches!(c.operation,Operation::Vital{heal:true,channel,min,max,..} if channel==expected && min==amount && max==amount)));
        }
    }
}
