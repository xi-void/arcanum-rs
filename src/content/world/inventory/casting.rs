//! Resolve college programs against the same PC, original mobiles and object transactions
//! used by movement, dialogue and inventory. Only durable deltas go into a save.
use super::super::abilities::{Aim, LockId, Method};
use super::super::spell_fx::Cue;
use super::*;
use crate::content::magick::{Channel, Component, Field, Operation, Phase, Program};
use crate::content::script::party::FollowerOrders;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::content::world) enum Subject {
    Player,
    Mobile(OriginalId),
    Lock(String, LockId),
    Scenery(String, (u64, usize)),
    Tile(String, Tile),
    Item(OriginalId),
}
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
struct VitalChanges {
    // Original undressed body and palette, captured when a humanoid changes armor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    clothing_base: Option<u32>,
    #[serde(default)]
    item_stolen: bool,
    #[serde(default)]
    cast_again: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    advancement: Option<crate::content::character::progression::NpcAdvancement>,
    #[serde(
        default,
        alias = "manual_advancement",
        deserialize_with = "follower::load_scheme",
        skip_serializing_if = "Option::is_none"
    )]
    level_scheme: Option<i32>,
    #[serde(default)]
    dead: bool,
    #[serde(default)]
    facing: Option<u8>,
    #[serde(default)]
    death_anim: Option<u8>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    death_handled_by_script: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    vanish_after_fall: bool,
    #[serde(default)]
    decay_at: Option<u64>,
    #[serde(default)]
    decayed: bool,
    #[serde(default)]
    waypoint: Option<usize>,
    #[serde(default)]
    heal_rate: i32,
    #[serde(default)]
    recover_at: Option<u64>,
    health: Option<i32>,
    fatigue: Option<i32>,
    poison: Option<i32>,
    #[serde(default)]
    poison_timer: Option<crate::content::character::PoisonTimer>,
    #[serde(default)]
    poison_stats: Option<(i32, i32, u32)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    poison_vitals: Option<crate::content::character::PoisonVitals>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    poison_dr: Option<i32>,
    critter_on: u32,
    critter_off: u32,
    spell_on: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Binding {
    #[serde(default, skip_serializing_if = "FollowerOrders::idle")]
    orders: FollowerOrders,
    target: Subject,
    effects: Vec<(i32, i32)>,
    spell: u32,
    critter: u32,
    portal: u32,
    form: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    equipment: Vec<(EquipmentSlot, OriginalId)>,
    #[serde(default)]
    form_palette: u8,
    resistance: i32,
    #[serde(default)]
    maximum: i32,
    #[serde(default)]
    stun: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stun_left: Option<Duration>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    overlays: Vec<i32>,
    #[serde(default)]
    destroy: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    visuals: Vec<Attachment>,
}
impl Binding {
    fn add_effect(&mut self, id: i32, count: i32, scaled: i32, aptitude: i32) {
        self.effects.push((
            id,
            count
                .saturating_add(scaled.saturating_mul(aptitude) / 100)
                .max(0),
        ));
    }

    fn new(target: Subject) -> Self {
        Self {
            orders: Default::default(),
            target,
            effects: vec![],
            spell: 0,
            critter: 0,
            portal: 0,
            form: None,
            equipment: Vec::new(),
            form_palette: 0,
            resistance: 0,
            maximum: 0,
            stun: None,
            stun_left: None,
            overlays: vec![],
            destroy: false,
            visuals: vec![],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Spawn {
    #[serde(default, skip_serializing_if = "FollowerOrders::idle")]
    orders: FollowerOrders,
    #[serde(default)]
    leader_level: i32,
    id: OriginalId,
    map: String,
    tile: Tile,
    #[serde(default)]
    blocks: bool,
    prototype: u32,
    #[serde(default)]
    palette: Option<u8>,
    #[serde(default)]
    restore_art: bool,
    #[serde(default)]
    facing: u8,
    #[serde(default)]
    hidden: bool,
    #[serde(default)]
    visuals: Vec<Attachment>,
    spell_flags: u32,
    critter_flags: u32,
    npc_flags: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Active {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scroll: Option<OriginalId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    caster: Option<OriginalId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trap_origin: Option<(String, Tile)>,
    spell: usize,
    bindings: Vec<Binding>,
    summons: Vec<Spawn>,
    due: Option<u64>,
    ticks: Option<u32>,
    aptitude: i32,
    #[serde(default)]
    callback: Option<u64>,
    #[serde(default)]
    callback_left: Option<Duration>,
    #[serde(default)]
    ending: bool,
    #[serde(default)]
    center: Option<(String, Tile)>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(in crate::content::world) struct State {
    // Rebuilt alongside player awards from the committed SCR state.
    #[serde(skip)]
    pub(super) script_effects: BTreeMap<OriginalId, Vec<i32>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    generators: BTreeMap<String, generators::Progress>,
    #[serde(default)]
    offsets: BTreeMap<String, Placement>,
    #[serde(skip)]
    moved: BTreeMap<OriginalId, (Arc<mobile::population::Resident>, Arc<LoadedFrame>)>,
    actors: BTreeMap<String, VitalChanges>,
    active: Vec<Active>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    fuses: Vec<explosives::Fuse>,
    #[serde(skip)]
    animation_tick: Option<Duration>,
    #[serde(skip)]
    art: BTreeMap<ModelKey, Model>,
    #[serde(skip)]
    stun: BTreeMap<u32, Arc<FrameLoop>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Attachment {
    entry: i32,
    start: u64,
    until: Option<u64>,
    reverse: bool,
    initial: usize,
    #[serde(default)]
    hazard: Option<Hazard>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Hazard {
    fire: bool,
    next: u64,
    frame: usize,
    count: usize,
    period_ms: u64,
}
#[derive(Clone, Serialize, Deserialize)]
struct Placement {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generator: Option<OriginalId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    origin_map: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prototype: Option<u32>,
    map: String,
    source: Tile,
    tile: Tile,
    sequence: u64,
}
pub(super) struct Target {
    vanish_after_fall: bool,
    pub(super) has_dying_script: bool,
    pub(super) stats: Option<CharacterStatistics>,
    pub(super) party: bool,
    pub(super) worth: [i32; 2],
    pub(super) critter2: u32,
    pub(super) natural: [i32; 10],
    pub(super) critical_body: u32,
    pub(super) subject: Subject,
    pub(super) tile: Tile,
    pub(super) key: Option<WorldOrder>,
    pub(super) kind: Kind,
    pub(super) critter: u32,
    pub(super) spell: u32,
    pub(super) hp: i32,
    pub(super) fatigue: i32,
    pub(super) poison: i32,
    pub(super) maximum: i32,
    attributes: [i32; 8],
    pub(super) resistance: [i32; 5],
    stored_magic_resistance: i32,
    mastery: Option<u32>,
    aptitude: i32,
    weight: Option<i32>,
    pub(super) material: Option<u32>,
    pub(super) item: Option<Item>,
    pub(super) object_flags: u32,
    flags: u32,
    difficulty: i32,
    notify: i32,
    pub(super) alignment: i32,
    pub(super) sound: Option<i32>,
}

// Target::hp is accumulated damage. Poison can move the maximum in either
// direction without changing that damage, so compare each value at its own time.
#[derive(Clone, Copy)]
pub(super) struct Health {
    damage: i32,
    pub(super) maximum: i32,
}

impl Target {
    pub(super) fn health(&self) -> Health {
        Health {
            damage: self.hp,
            maximum: self.maximum,
        }
    }
}

impl Health {
    pub(super) fn alive(self) -> bool {
        self.damage < self.maximum
    }

    fn transition_to(self, target: &Target) -> HealthTransition {
        HealthTransition {
            before: self,
            after: target.health(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct HealthTransition {
    pub(super) before: Health,
    pub(super) after: Health,
}

impl HealthTransition {
    pub(super) fn damage(self) -> i32 {
        self.after.damage - self.before.damage
    }

    pub(super) fn died(self) -> bool {
        self.before.alive() && !self.after.alive()
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Scenery,
    Actor,
    Portal,
    Container,
    Tile,
    Item,
}
impl Placement {
    fn origin(&self) -> &str {
        self.origin_map.as_deref().unwrap_or(&self.map)
    }
}
impl State {
    pub(super) fn generated_inventory_source(&self, item: &Item) -> bool {
        matches!(&item.original, Place::Owned(Owner::OriginalObject(_, source))
            if self.generators.contains_key(&source.key()))
    }
}
impl Target {
    fn magick_resistance(&self, program: &Program, maximized: bool) -> i32 {
        // Vanilla healing reads OBJ_F_RESISTANCE_IDX. Equipped armour can
        // raise the displayed resistance without making a patient unhealable.
        let healing = !program.aggressive
            && program
                .components
                .iter()
                .any(|c| matches!(c.operation, Operation::Vital { heal: true, .. }));
        let resistance = if healing {
            self.stored_magic_resistance
        } else {
            self.resistance[4]
        }
        .clamp(0, 100);
        if !maximized && self.aptitude < 0 {
            100 - (100 - resistance) * (100 + self.aptitude) / 100
        } else {
            resistance
        }
    }

    // Both the follower estimate and the rolled cast resolve one component
    // at a time, including the integer rounding of difficulty adjustments.
    fn vital_damage(
        &self,
        channel: Channel,
        amount: i32,
        resisted: i32,
        flags: &[String],
        source: Option<&Subject>,
        difficulty: crate::content::Difficulty,
    ) -> i32 {
        if has(flags, "full") || has(flags, "death") {
            return self.maximum.saturating_sub(self.hp).max(0);
        }
        // CE MTComponentDamage_ProcFunc deducts at least one per resisted
        // component before combat_dmg applies that component's damage channel.
        let amount = if resisted > 0 {
            amount
                .saturating_sub((amount.saturating_mul(resisted) / 100).max(1))
                .max(0)
        } else {
            amount
        };
        let amount = channel.after_resistance(amount, &self.resistance);
        if matches!(source, Some(Subject::Player | Subject::Mobile(_)))
            && !matches!(channel, Channel::Fatigue | Channel::Poison)
        {
            difficulty.adjust(amount)
        } else {
            amount
        }
    }

    pub(super) fn mobile(&self) -> Option<OriginalId> {
        if let Subject::Mobile(id) = self.subject {
            Some(id)
        } else {
            None
        }
    }
    pub(super) fn new(subject: Subject, tile: Tile, key: Option<WorldOrder>, kind: Kind) -> Self {
        Self {
            vanish_after_fall: false,
            has_dying_script: false,
            party: false,
            critter2: 0,
            stats: None,
            worth: [0; 2],
            natural: [0; 10],
            critical_body: 0,
            subject,
            tile,
            key,
            kind,
            critter: 0,
            spell: 0,
            hp: 0,
            fatigue: 0,
            poison: 0,
            maximum: 0,
            attributes: [0; 8],
            resistance: [0; 5],
            stored_magic_resistance: 0,
            mastery: None,
            aptitude: 0,
            weight: None,
            material: None,
            item: None,
            object_flags: 0,
            flags: 0,
            difficulty: -1,
            notify: 0,
            alignment: 0,
            sound: None,
        }
    }
    pub(in crate::content::world::inventory) fn protected_from_damage(
        &self,
        uber_weapon: bool,
    ) -> bool {
        self.object_flags & 0x0040_0000 != 0 || self.critter2 & 0x200 != 0 && !uber_weapon
    }

    pub(super) fn actor(&mut self, pc: &Character, stats: &CharacterStatistics) {
        self.critical_body = pc.critical_body;
        self.critter2 = pc.critter_flags2;
        self.stats = Some(stats.clone());
        self.hp = pc.health_damage;
        self.fatigue = pc.fatigue_damage;
        self.poison = pc.base[24];
        self.maximum = stats.max_health.clamp(0, i32::MAX.into()) as i32;
        self.attributes = stats.attributes;
        self.resistance = stats.resistance;
        self.stored_magic_resistance = pc.base_resistance[4];
        self.mastery = pc.mastery;
        self.aptitude = stats.aptitude;
        self.critter = pc.critter_flags;
        self.spell = pc.spell_flags;
        self.alignment = stats.alignment;
    }
    fn with_item(mut self, item: Item) -> Self {
        self.maximum = item.stats.hp[0].saturating_add(item.stats.hp[1]);
        self.hp = item.stats.hp[2];
        self.weight = item.stats.weight;
        self.material = item.effective.appearance.material;
        self.object_flags = item.effective.flags.value().unwrap_or(0);
        if let Some(r) = item.stats.resistance {
            self.resistance = r.map(|n| n.unwrap_or(0));
        }
        self.item = Some(item);
        self
    }
    fn matches(&self, flags: &[String]) -> Result<bool, String> {
        self.matches_from(flags, &Subject::Player)
    }
    // The phase enumerates candidates. CE evaluates the component's own AoE
    // against each candidate before invoking its operation.
    fn accepts_component(&self, c: &Component, source: &Subject) -> Result<bool, String> {
        Ok(self.spell & c.spell_flags == c.spell_flags && self.matches_from(&c.targets, source)?)
    }
    fn shielded(&self) -> bool {
        self.spell & 0x800 != 0
    }
    fn reflects(&self, program: &Program, source: &Subject) -> bool {
        &self.subject != source
            && !self.shielded()
            && self.spell & 0x2000 != 0
            && !program.no_reflect
    }
    fn matches_from(&self, flags: &[String], caster: &Subject) -> Result<bool, String> {
        self.matches_rules(flags.iter().map(String::as_str), caster)
    }

    fn matches_rules<'a>(
        &self,
        flags: impl Iterator<Item = &'a str> + Clone,
        caster: &Subject,
    ) -> Result<bool, String> {
        let mut categories = false;
        let mut matched = false;
        for flag in flags.clone() {
            let allowed = match flag {
                "tgt_obj_t_critter" | "tgt_obj_t_portal" | "tgt_obj_t_container" => {
                    categories = true;
                    matched |= matches!(
                        (self.kind, flag),
                        (Kind::Actor, "tgt_obj_t_critter")
                            | (Kind::Portal, "tgt_obj_t_portal")
                            | (Kind::Container, "tgt_obj_t_container")
                    );
                    true
                }
                "tgt_obj_t_pc" => self.subject == Subject::Player,
                "tgt_party_critter" => self.party || self.subject == Subject::Player,
                "tgt_non_party_critters" => {
                    !self.party && self.subject != Subject::Player && self.spell & 0x08004000 == 0
                }
                "tgt_obj_weight_below_5" => {
                    self.kind == Kind::Item && self.weight.is_some_and(|n| n < 5)
                }
                "tgt_obj_no_m_stone" => self.material != Some(0),
                "tgt_obj_m_stone" => {
                    self.material == Some(0)
                        || self.kind == Kind::Actor
                            && flags.clone().any(|s| s == "tgt_obj_t_critter")
                }
                "tgt_obj_no_self" => &self.subject != caster,
                "tgt_obj_no_t_pc" => self.subject != Subject::Player,
                "tgt_obj_no_st_critter_dead" => self.kind != Kind::Actor || self.hp < self.maximum,
                "tgt_obj_st_critter_dead" => self.kind == Kind::Actor && self.hp >= self.maximum,
                "tgt_obj_st_critter_animal" => self.critter & 8 != 0,
                "tgt_obj_no_st_critter_animal" => self.critter & 8 == 0,
                "tgt_obj_no_st_critter_mechanical" => self.critter & 0x20000000 == 0,
                "tgt_obj_no_st_critter_undead" => self.critter & 4 == 0,
                "tgt_obj_no_st_critter_unrevivifiable" => self.critter & 0x800000 == 0,
                "tgt_obj_no_st_magically_held" => self.flags & 4 == 0,
                "tgt_obj_damaged" => self.hp > 0 || self.critter & 0x780 != 0,
                "tgt_obj_damaged_poisoned" => {
                    self.hp > 0 || self.kind == Kind::Actor && self.poison > 0
                }
                "tgt_obj_poisoned" => self.poison > 0,
                "tgt_obj_inven" => self.kind == Kind::Item && self.key.is_none(),
                "tgt_object" | "tgt_obj_radius" => self.kind != Kind::Tile,
                "tgt_tile_empty"
                | "tgt_tile"
                | "tgt_tile_radius"
                | "tgt_tile_empty_immobiles"
                | "tgt_tile_radius_wall"
                | "tgt_tile_pathable_to" => self.kind == Kind::Tile,
                "tgt_none" | "tgt_self" | "tgt_all_party_critters" => true,
                "tgt_obj_no_inven" => {
                    self.kind != Kind::Tile && (self.kind != Kind::Item || self.key.is_some())
                }
                "tgt_obj_no_invulnerable" => self.object_flags & 0x00400000 == 0,
                // Structural wall records have no castable Subject. Only
                // resolved object types can satisfy this object filter.
                "tgt_obj_no_t_wall" => matches!(
                    self.kind,
                    Kind::Actor | Kind::Item | Kind::Portal | Kind::Container | Kind::Scenery
                ),
                s => {
                    return Err(format!(
                        "Target rule {s} requires additional world properties"
                    ));
                }
            };
            if !allowed {
                return Ok(false);
            }
        }
        Ok(!categories || matched)
    }

    fn incompatible(&self, inv: &Session, id: usize, program: &Program) -> bool {
        self.spell & program.disallowed_target != 0
            || self.critter & program.disallowed_critter != 0
            || program.no_stack
                && inv
                    .magick
                    .active
                    .iter()
                    .any(|r| r.spell == id && r.bindings.iter().any(|b| b.target == self.subject))
    }
}

impl State {
    fn bindings<'a>(&'a self, target: &'a Subject) -> impl Iterator<Item = &'a Binding> {
        self.active
            .iter()
            .flat_map(|r| &r.bindings)
            .filter(move |b| b.target == *target)
    }
    pub(in crate::content::world) fn flags(&self, target: &Subject) -> (u32, u32) {
        self.bindings(target)
            .fold((0, 0), |(s, c), b| (s | b.spell, c | b.critter))
    }
    pub(in crate::content::world) fn actor_spell_flags(&self, id: OriginalId) -> u32 {
        self.actors.get(&id.key()).map_or(0, |d| d.spell_on) | self.flags(&Subject::Mobile(id)).0
    }
    fn effects(
        &self,
        target: &Subject,
        rules: &Rules,
    ) -> Vec<(Arc<crate::content::character::Adjustments>, i32)> {
        self.bindings(target)
            .flat_map(|b| &b.effects)
            .filter_map(|(id, count)| {
                Some((rules.progression.spell_effects.get(id)?.clone(), *count))
            })
            .collect()
    }
    pub(super) fn revived_or_decayed(&self, id: OriginalId) -> bool {
        self.actors
            .get(&id.key())
            .is_some_and(|d| d.decayed || !d.dead && d.health.is_some())
    }
    pub(super) fn has_spawn(&self, id: OriginalId) -> bool {
        self.spawn(id).is_some()
    }
    pub(super) fn summoned_critter(
        &self,
        id: OriginalId,
        items: &crate::content::inventory::State,
    ) -> bool {
        self.spawn(id)
            .and_then(|s| self.art.get(&s.model_key(items)))
            .is_some_and(|model| model.actor)
    }
    pub(super) fn spawn_prototype(&self, id: OriginalId) -> Option<u32> {
        Some(self.spawn(id)?.prototype)
    }

    fn spawn(&self, id: OriginalId) -> Option<&Spawn> {
        self.active
            .iter()
            .flat_map(|a| &a.summons)
            .find(|s| s.id == id)
    }
    pub(super) fn owns_spawn(&self, map: &str, id: OriginalId) -> bool {
        self.spawn(id).is_some_and(|s| s.map == map)
            || self.offsets.get(&id.key()).is_some_and(|p| {
                (p.prototype.is_some() || p.generator.is_some()) && p.origin() == map
            })
    }
    fn form(&self, target: &Subject) -> Option<u32> {
        self.bindings(target).find_map(|b| b.form)
    }
    pub(in crate::content::world) fn report(&self) -> Value {
        json!({"active":self.active,"actors":self.actors,"positions":self.offsets,"fuses":self.fuses})
    }
}

fn spawn_defaults(vfs: &mut Vfs, n: u32) -> Result<(u32, objects::PrototypeDefaults), String> {
    let id = crate::prototype::BasicPrototypeId(n)
        .serialized()
        .ok_or("invalid basic summon prototype")?;
    let (_, bytes) =
        crate::content::sector::read_static_prototype(vfs, id).map_err(|e| e.to_string())?;
    let category = crate::prototype::decode_header(&bytes)
        .map_err(|e| e.to_string())?
        .object_type;
    Ok((
        category,
        objects::prototype_defaults(&bytes, id, category).map_err(|e| e.to_string())?,
    ))
}
pub(super) fn motion_clip(
    vfs: &mut Vfs,
    frames: &mut FrameCache,
    pose: &mobile::Pose,
) -> Result<Arc<FrameLoop>, String> {
    appearance::clip(vfs, frames, pose, true)
}
impl State {
    pub(super) fn facing(&self, id: OriginalId) -> Option<u8> {
        self.actors.get(&id.key())?.facing
    }
    pub(super) fn face(&mut self, id: OriginalId, dir: u8) {
        self.actors.entry(id.key()).or_default().facing = Some(dir);
        if let Some(spawn) = self
            .active
            .iter_mut()
            .flat_map(|r| &mut r.summons)
            .find(|s| s.id == id)
        {
            spawn.facing = dir
        }
    }
    pub(super) fn set_resident_frame(&mut self, id: OriginalId, frame: Arc<LoadedFrame>) {
        if let Some((_, current)) = self.moved.get_mut(&id) {
            *current = frame;
        }
    }
    pub(super) fn waypoint(&self, id: OriginalId) -> Option<usize> {
        self.actors.get(&id.key())?.waypoint
    }
    pub(super) fn set_waypoint(&mut self, id: OriginalId, index: usize) {
        self.actors.entry(id.key()).or_default().waypoint = Some(index)
    }
    pub(super) fn animation_callback_pending(&self) -> bool {
        self.active.iter().any(|r| r.callback_left.is_some())
    }
    pub(in crate::content::world) fn destroying(&self, id: OriginalId) -> bool {
        self.bindings(&Subject::Mobile(id)).any(|b| b.destroy)
    }
    pub(super) fn has_corpses(&self) -> bool {
        self.actors.values().any(|a| a.dead && !a.decayed)
    }
    pub(in crate::content::world) fn decayed(&self, id: &str) -> bool {
        self.actors.get(id).is_some_and(|d| d.decayed)
    }
    pub(super) fn set_death_animation(&mut self, id: OriginalId, animation: u8) {
        if let Some(actor) = self.actors.get_mut(&id.key()) {
            actor.death_anim = Some(animation);
        }
    }
    pub(super) fn skip_default_death(&mut self, id: OriginalId) {
        if let Some(actor) = self.actors.get_mut(&id.key()).filter(|a| a.dead) {
            actor.death_handled_by_script = true;
            actor.vanish_after_fall = false;
            actor.death_anim = None;
            actor.decay_at = None;
        }
    }
    pub(super) fn vanish_after_fall(&self, id: OriginalId) -> bool {
        self.actors
            .get(&id.key())
            .is_some_and(|d| d.vanish_after_fall)
    }

    pub(super) fn death_handled_by_script(&self, id: OriginalId) -> bool {
        self.actors
            .get(&id.key())
            .is_some_and(|a| a.death_handled_by_script)
    }
    pub(super) fn death_anim(&self, id: OriginalId) -> u8 {
        self.actors
            .get(&id.key())
            .and_then(|d| d.death_anim)
            .unwrap_or(7)
    }
    pub(in crate::content::world) fn bad_associates(&self) -> bool {
        self.active
            .iter()
            .filter(|r| !r.ending)
            .flat_map(|r| &r.summons)
            .any(|s| {
                !s.hidden
                    && s.spell_flags & 0x4000 != 0
                    && s.npc_flags & 0x8000 == 0
                    && s.critter_flags & 8 == 0
            })
    }
    pub(in crate::content::world) fn down(&self, id: OriginalId) -> bool {
        self.actors.get(&id.key()).is_some_and(|d| d.dead)
    }
    pub(super) fn actor_fatigue_damage(&self, id: OriginalId) -> Option<i32> {
        self.actors.get(&id.key())?.fatigue
    }
    pub(super) fn next_recovery(&self) -> Option<u64> {
        self.actors
            .values()
            .flat_map(|d| [d.recover_at, d.poison_timer.map(|t| t.due())])
            .flatten()
            .min()
    }
    pub(super) fn recover(&mut self, now: u64) -> bool {
        let mut changed = false;
        for d in self
            .actors
            .values_mut()
            .filter(|d| d.recover_at.is_some_and(|due| due <= now))
        {
            let due = d.recover_at.unwrap();
            let ticks = (now - due) / 80 + 1;
            let heal = ticks
                .saturating_mul(d.heal_rate.max(1) as u64)
                .min(i32::MAX as u64) as i32;
            let left = d.fatigue.unwrap_or(0).saturating_sub(heal).max(0);
            d.fatigue = Some(left);
            d.recover_at =
                (left > 0 && !d.dead).then(|| due.saturating_add(ticks.saturating_mul(80)));
            changed = true;
        }
        changed
    }
    pub(super) fn combat_summons(
        &self,
        inventory: &super::State,
        map: &str,
        at: Tile,
    ) -> Vec<OriginalId> {
        self.active
            .iter()
            .flat_map(|r| &r.summons)
            .filter(|s| {
                s.map == map
                    && !s.hidden
                    && s.tile.0.abs_diff(at.0).max(s.tile.1.abs_diff(at.1)) <= 12
                    && self
                        .art
                        .get(&s.model_key(inventory))
                        .is_some_and(|m| m.actor)
                    && !self.down(s.id)
            })
            .map(|s| s.id)
            .collect()
    }
}
pub(super) fn standing(
    vfs: &mut Vfs,
    frames: &mut FrameCache,
    art: u32,
) -> Result<Arc<LoadedFrame>, String> {
    appearance::standing_pose(vfs, art)?
        .load(vfs, frames, 0)
        .map_err(|e| e.to_string())
}
fn stun_clip(vfs: &mut Vfs, frames: &mut FrameCache, art: u32) -> Result<Arc<FrameLoop>, String> {
    let stand = standing(vfs, frames, art)?;
    let path = &stand.source.virtual_path;
    let stem = path
        .strip_suffix("xaa.art")
        .or_else(|| path.strip_suffix("xba.art"))
        .ok_or("Unrecognized critter ART for stun")?;
    let requested = format!("{stem}xbx.art");
    let path = if vfs
        .resolve(&requested)
        .map_err(|e| e.to_string())?
        .winner()
        .is_some()
    {
        requested
    } else {
        path.clone()
    };
    appearance::clip(vfs, frames, &mobile::Pose::new(art, path), true)
}
mod actors;
mod appearance;
mod consumable;
pub(in crate::content::world::inventory) mod encounters;
pub use encounters::Encounter;
mod explosives;
pub(super) mod follower;
mod generators;
mod lifecycle;
mod loadout;
mod projection;
mod stun;
mod targeting;
mod transformation;
use actors::npc_character;
use appearance::{Model, ModelKey};
// magictech.c summon tables 3–5 choose a basic prototype by caster aptitude.
fn summon_proto(prototype: u32, list: Option<usize>, apt: i32) -> Result<u32, String> {
    if prototype != 0 {
        return Ok(prototype);
    }
    let table: &[(i32, u32)] = match list {
        Some(3) => &[(25, 27371), (50, 27372), (75, 27373), (1000, 27374)],
        Some(4) => &[
            (20, 28319),
            (40, 28332),
            (55, 28334),
            (70, 28330),
            (95, 28329),
            (1000, 28360),
        ],
        Some(5) => &[(20, 28468), (60, 28469), (85, 28470), (1000, 28471)],
        _ => return Err("Unknown summon table".into()),
    };
    Ok(table
        .iter()
        .find(|(max, _)| apt <= *max)
        .ok_or("Aptitude outside summon table")?
        .1)
}

impl InventoryReader {
    pub fn present_spell_arrival(&mut self, w: &mut InteractiveWorld, entry: i32, now: Duration) {
        self.spell_eye(w, entry, None, now, Cue::Silent);
    }
    pub(in crate::content::world) fn present_script_eyes(&mut self, w: &mut InteractiveWorld) {
        use crate::content::script::EyeTarget;
        for (target, eye) in std::mem::take(&mut w.cache.scripts.spell_eyes) {
            let subject = match target {
                EyeTarget::Player => Subject::Player,
                EyeTarget::Mobile(id) => Subject::Mobile(id),
                EyeTarget::Scenery(record) => Subject::Scenery(w.map.clone(), record),
            };
            let key = match Self::subject_aim(w, &subject) {
                Some(Aim::Player) => None,
                Some(Aim::Object(key)) => Some(key),
                _ => continue,
            };
            self.spell_eye(w, eye, key, w.cache.effect_time, Cue::Forward);
        }
    }
    pub(super) fn spell_eye(
        &mut self,
        w: &mut InteractiveWorld,
        id: i32,
        key: Option<WorldOrder>,
        now: Duration,
        cue: Cue,
    ) -> (Duration, Value) {
        let def = self.spell_fx.entry(id).or_insert_with(|| {
            spell_fx::Definition::load(&mut self.vfs, id).map_err(|e| format!("EyeCandy {id}: {e}"))
        });
        match def {
            Ok(Some(d)) => w
                .play_spell_effect(&mut self.vfs, &mut self.frames, d, key, now, cue)
                .unwrap_or_else(|e| (Duration::ZERO, json!({"entry":id,"error":e.to_string()}))),
            Ok(None) => (Duration::ZERO, Value::Null),
            Err(e) => (Duration::ZERO, json!({"entry":id,"error":e})),
        }
    }
}

impl InteractiveWorld {
    pub fn selecting_spell_destination(&self) -> bool {
        self.ability.destination_picker.is_some()
    }
    pub fn select_spell_destination(&mut self, dest: crate::content::jumps::Destination) {
        let Some(method) = self.ability.destination_picker.take() else {
            return;
        };
        // wmap_ui charges the player spell on a valid destination release.
        // The map still teleports if the additional fatigue is unavailable.
        if let Method::Spell(id) = method
            && let Ok(program) = self.cache.inventory.program(id)
        {
            let current = self.character_statistics().current_fatigue;
            let charge = self.cache.inventory.charge_spell(
                (id / 5) as u32,
                program.cost,
                current,
                self.game_second,
                true,
            );
            if let Some(report) = &mut self.ability.last {
                match charge {
                    Ok((fatigue, mana)) => {
                        report["destination_fatigue_cost"] = json!(fatigue);
                        report["destination_item_mana_cost"] = json!(mana);
                    }
                    Err(reason) => report["destination_charge_error"] = json!(reason),
                }
            }
            self.cache.inventory.revision += 1;
        }
        self.queue_transition(dest, None);
    }
    pub(in crate::content::world) fn aims_at_ground(&self, id: usize) -> bool {
        self.cache.inventory.program(id).is_ok_and(|p| {
            p.targets
                .iter()
                .any(|s| s.starts_with("tgt_tile") || s == "tgt_cone")
        })
    }
    pub fn selecting_spell_item(&self) -> bool {
        matches!(self.ability.selected, Some(Method::Skill(12)))
            || self.selected_spell().is_some_and(|id| {
                self.cache
                    .inventory
                    .program(id)
                    .is_ok_and(|p| has(&p.targets, "tgt_obj_inven"))
            })
    }
    pub fn select_spell_item(&mut self, item: &str) -> bool {
        if self.ability.request.is_some()
            || self.ability.casting.is_some()
            || !self.selecting_spell_item()
        {
            return false;
        }
        let Ok(id) = parse_id(item) else { return false };
        self.ability.request = self.ability.selected.map(|m| (Aim::Item(id), m));
        true
    }
    pub(in crate::content::world) fn player_flags(&self) -> (u32, u32) {
        let inv = &self.cache.inventory;
        let (s, c) = inv.magick.flags(&Subject::Player);
        (
            s | inv.character.spell_flags,
            c | inv.character.critter_flags,
        )
    }
}
fn has(flags: &[String], name: &str) -> bool {
    flags.iter().any(|s| s == name)
}
fn saving_throw(
    spell: usize,
    p: &Program,
    t: &Target,
    self_cast: bool,
    maximized: bool,
    inv: &mut Session,
) -> (bool, i32) {
    if p.technological || p.no_resist || t.kind != Kind::Actor {
        return (true, 0);
    }
    // CE magictech's begin phase checks OCF2_NO_DISINTEGRATE before rolling.
    if spell == 34 && t.critter2 & 0x2000 != 0 {
        return (false, 0);
    }
    if self_cast {
        return (true, 0);
    }
    let resistance = t.magick_resistance(p, maximized);
    let fated = t.subject == Subject::Player && inv.character.resolve_fate(Fate::SaveAgainstMagick);
    // magictech.c sub_4537B0 sets the run's component resistance to ten,
    // then still performs the spell's normal attribute save if present.
    let mut resisted = if fated {
        10
    } else {
        let roll = 1 + inv.skill_random.below(100) as i32;
        (resistance - roll).max(0)
    };
    let damage = p
        .components
        .iter()
        .any(|c| matches!(c.operation, Operation::Vital { heal: false, .. }));
    let Some((stat, modifier)) = p.save else {
        return (
            fated || damage || p.maintain.is_some() || resisted == 0,
            resisted,
        );
    };
    if stat == 6 && t.attributes[6] >= 20 {
        return (false, 100);
    }
    let adjustment = if fated || damage || p.maintain.is_some() {
        0
    } else {
        resisted / 10
    };
    let difficulty = t.attributes[stat]
        .saturating_add(modifier)
        .saturating_sub(adjustment);
    if difficulty > 0 {
        let roll = 1 + inv.skill_random.below(20) as i32;
        if roll <= difficulty {
            resisted = resisted.saturating_add(difficulty - roll);
            if damage {
                resisted = resisted.max(50)
            } else if p.maintain.is_none() {
                return (false, 100);
            }
        }
    }
    (true, resisted.clamp(0, 100))
}

#[cfg(test)]
#[test]
fn fate_magick_save_eligibility_and_maximum_aptitude() {
    let mut inv = Session::default();
    inv.character.base[20] = 1;
    inv.character
        .set_fate(Fate::SaveAgainstMagick, true)
        .unwrap();
    let mut t = Target::new(Subject::Player, (0, 0), None, Kind::Actor);
    t.aptitude = -100;
    let mut p = Program {
        technological: true,
        ..Default::default()
    };
    assert_eq!(saving_throw(0, &p, &t, false, false, &mut inv), (true, 0));
    p.technological = false;
    assert_eq!(saving_throw(0, &p, &t, true, false, &mut inv), (true, 0));
    assert_eq!(saving_throw(0, &p, &t, false, false, &mut inv), (true, 10));
    assert_eq!(inv.character.fate_flags, 0);
    assert_eq!(saving_throw(0, &p, &t, false, true, &mut inv), (true, 0));
}

impl InventoryReader {
    pub(in crate::content::world::inventory) fn run_program(
        &mut self,
        w: &mut InteractiveWorld,
        id: usize,
        aim: Aim,
        now: Duration,
        impact: bool,
        method: Method,
    ) -> Result<(String, Value), String> {
        let program = w.cache.inventory.program(id)?;
        let device = if let Method::Explosive(item) = method {
            Some(item)
        } else {
            None
        };
        let scroll = if let Method::Scroll(item, _) = method {
            if w.scroll_spell(item)? != id {
                return Err("The scroll's spell has changed".into());
            }
            Some(item)
        } else {
            None
        };
        let mut stats = w.character_statistics();
        let caster_aptitude = stats.aptitude;
        let scripted = matches!(method, Method::ScriptSpell { .. });
        // Both have a location for targeting, with no critter as caster.
        let trap = if let Method::Trap(tile) | Method::ScriptSpell { tile, .. } = method {
            Some(tile)
        } else {
            None
        };
        let environmental = device.is_some() || trap.is_some();
        if trap.is_some() {
            stats.aptitude = 0;
        }
        let (caster_flags, critter) = w.player_flags();
        let source = trap
            .map(|tile| Subject::Tile(w.map.clone(), tile))
            .unwrap_or_else(|| device.map_or(Subject::Player, Subject::Item));
        let device_source = device
            .filter(|id| {
                w.cache
                    .inventory
                    .state
                    .changes
                    .get(id)
                    .is_some_and(|c| c.item.use_is_throw())
            })
            .map(Subject::Item);
        let trigger = match (&device_source, device) {
            (Some(Subject::Item(id)), _) => crate::content::script::Actor::Item(
                w.cache.inventory.state.changes[id].item.stats.name,
            ),
            _ if environmental => crate::content::script::Actor::None,
            _ => crate::content::script::Actor::Player,
        };
        let name = if scripted {
            format!("Script spell ({id})")
        } else if trap.is_some() {
            format!("Trap spell ({id})")
        } else if device.is_some() {
            format!("Explosion ({id})")
        } else {
            let name = if let Some(item) = scroll {
                self.scroll_name(w, item, id)
            } else {
                let study = w
                    .progression_rules()
                    .spells
                    .get(id)
                    .ok_or("Unknown spell")?;
                if stats.colleges[id / 5] as usize <= id % 5 {
                    return Err("Spell has not been learned".into());
                }
                if stats.attributes[6] < study.willpower.clone()? {
                    return Err("You lose your concentration".into());
                }
                study.name.clone()
            };
            if w.unconscious() {
                return Err("Caster is incapacitated".into());
            }
            if stats.attributes[4] < 5
                || caster_flags & (0x1800 | program.disallowed_caster) != 0
                || (critter | w.cache.inventory.character.critter_flags) & 0x60 != 0
            {
                return Err("You lose your concentration".into());
            }
            name
        };
        let mut targets = self.program_targets(w, id, &program, aim, &source)?;
        // Resolve authored armor before taking spell damage/resistance snapshots.
        let mut prepared_actor = false;
        for target in &targets {
            if let Subject::Mobile(id) = target.subject
                && target.kind == Kind::Actor
                && id.kind == 2
                && !w.cache.inventory.combat.prepared.contains(&id)
            {
                self.prepare_gear(w, id)?;
                prepared_actor = true;
            }
        }
        if prepared_actor {
            targets = self.program_targets(w, id, &program, aim, &source)?;
        }
        let maximized = !environmental
            && program.components.iter().any(|c| c.phase == Phase::Begin)
            && Fate::MaximumSpell.active(w.fate_flags());
        if maximized {
            stats.aptitude = 100;
        }
        let mut run = Active {
            scroll,
            caster: None,
            trap_origin: trap.map(|tile| (w.map.clone(), tile)),
            spell: id,
            bindings: vec![],
            summons: vec![],
            aptitude: stats.aptitude,
            callback: None,
            callback_left: None,
            ending: false,
            center: Some((w.map.clone(), self.target(w, aim)?.tile)),
            due: program
                .maintain
                .map(|(_, n)| n)
                .or(program.duration.map(|n| {
                    if trap.is_none()
                        && w.cache.inventory.character.mastery == Some((id / 5) as u32)
                    {
                        n.saturating_mul(2)
                    } else {
                        n
                    }
                }))
                .map(|n| w.game_second.saturating_add(n)),
            // Vanilla Sense Hidden expires after twelve ten-second upkeeps.
            // An authored trigger count takes precedence for other scrolls.
            ticks: if scroll.is_some() && program.maintain.is_some() {
                Some(program.triggers.filter(|&n| n > 0).unwrap_or(12))
            } else {
                program.triggers
            },
        };
        let active = &w.cache.inventory.magick.active;
        if trap.is_none()
            && program.maintain.is_some()
            && active
                .iter()
                .filter(|r| {
                    !r.ending
                        && r.trap_origin.is_none()
                        && r.caster.is_none()
                        && w.cache
                            .inventory
                            .program(r.spell)
                            .is_ok_and(|p| p.maintain.is_some())
                })
                .count()
                >= (stats.attributes[4] / 4) as usize
        {
            return Err("All maintained spell slots are in use".into());
        }
        let mut preparations = BTreeMap::new();
        let mut blocking = BTreeMap::new();
        let mut stuns = BTreeMap::new();
        let mut moves = BTreeMap::new();
        let mut drops = BTreeMap::new();
        let mut weapons = BTreeMap::new();
        let mut information = None;
        let mut area_exit = None;
        let mut travel_blocker = None;
        let mut loadouts = BTreeMap::new();
        let mut source_random = w.cache.inventory.skill_random;
        for t in &targets {
            if t.incompatible(&w.cache.inventory, id, &program) {
                return Err("Target already has an incompatible spell".into());
            }
            for c in &program.components {
                if c.apply.is_empty()
                    && (c.phase == Phase::Begin || c.stuns())
                    && !t.accepts_component(c, &source)?
                {
                    continue;
                }
                match &c.operation {
                    Operation::Form(n) if *n >= 0 => {
                        let key = ModelKey::Form(*n as u32, c.palette.unwrap_or(0));
                        if !w.cache.inventory.magick.art.contains_key(&key)
                            && !preparations.contains_key(&key)
                        {
                            preparations.insert(key, key.load(&mut self.vfs, &mut self.frames)?);
                        }
                    }
                    Operation::Summon { prototype, list } => {
                        let n = summon_proto(*prototype, *list, stats.aptitude)?;
                        let (category, d) = spawn_defaults(&mut self.vfs, n)?;
                        blocking
                            .entry(n)
                            .or_insert(d.appearance.flags.unwrap_or(0) & 0x403 == 0);
                        let gear = if category == 16 {
                            loadout::Loadout::prepare(
                                &mut self.vfs,
                                &mut self.frames,
                                &d,
                                &mut source_random,
                            )?
                        } else {
                            loadout::Loadout::default()
                        };
                        let key = ModelKey::summon(
                            n,
                            c.palette,
                            program.restores_summoned_art(),
                            gear.armor(),
                        );
                        loadouts.insert((t.tile, n), gear);
                        if !w.cache.inventory.magick.art.contains_key(&key)
                            && !preparations.contains_key(&key)
                        {
                            preparations.insert(key, key.load(&mut self.vfs, &mut self.frames)?);
                        }
                    }
                    Operation::Effect { id, .. } => {
                        if !w
                            .cache
                            .inventory
                            .rules
                            .progression
                            .spell_effects
                            .contains_key(id)
                        {
                            return Err(format!("Missing effect {id}"));
                        }
                    }
                    Operation::Identify if !matches!(t.subject, Subject::Item(_)) => {
                        information = Some(match t.subject {
                            Subject::Lock(_, LockId::Container(n)) => {
                                let v = w.inspect_inventory(&mut self.vfs, &n.key())?;
                                let list = v["items"]
                                    .as_array()
                                    .ok_or("Missing container inventory")?
                                    .iter()
                                    .map(|i| i["name"].as_str().unwrap_or("Item"))
                                    .collect::<Vec<_>>();
                                if list.is_empty() {
                                    "Empty container".into()
                                } else {
                                    list.join(", ")
                                }
                            }
                            Subject::Mobile(_) => format!(
                                "HP {}/{}  Alignment {}  Aptitude {}",
                                t.maximum - t.hp,
                                t.maximum,
                                t.alignment,
                                t.aptitude
                            ),
                            _ => return Err("Select a container, item or NPC".into()),
                        })
                    }
                    Operation::Vital { .. } if c.stuns() && t.kind == Kind::Actor => {
                        let reflected;
                        let recipient = if t.reflects(&program, &source) {
                            if environmental || caster_flags & 0x2000 != 0 {
                                continue;
                            }
                            reflected = self.target(w, Aim::Player)?;
                            &reflected
                        } else {
                            t
                        };
                        if recipient.can_stun() {
                            stuns.insert(recipient.mobile(), self.prepare_stun(w, recipient)?);
                        }
                    }
                    Operation::Goal(goal) if goal == "anim_goal_knockback" => {
                        let from = w.cache.player.as_ref().unwrap().tile();
                        let direction = npc::facing(from, t.tile).unwrap_or(4);
                        let mut to = t.tile;
                        for _ in 0..4 {
                            let Some(next) = collision::step(to, direction, |tile| {
                                SectorCache::player_cell(
                                    &w.cache.entries,
                                    &w.cache.door_states,
                                    tile,
                                )
                            }) else {
                                break;
                            };
                            to = next
                        }
                        if to != t.tile {
                            moves.insert(t.key, to);
                            if let Subject::Item(id) = t.subject {
                                let mut records = w.records(&mut self.vfs);
                                let item = records.item(id, &w.cache.inventory.state)?;
                                check_item(&item, &w.cache.inventory.state)?;
                                let art = records.ground_art(&item, to, w.reference)?;
                                drops.insert(id, (item, art));
                            }
                        }
                    }
                    Operation::Goal(goal) if goal != "anim_goal_knockback" => {
                        return Err(format!("Unknown movement goal {goal}"));
                    }
                    Operation::Move(s) if s == "teleport_area_portal" || s == "teleport_tile" => {
                        if t.subject != Subject::Player {
                            return Err(
                                "This movement spell requires the player as its target".into()
                            );
                        }
                        if !impact && s == "teleport_area_portal" {
                            continue;
                        }
                        let atlas = crate::content::map_atlas::Atlas::load(&mut self.vfs)
                            .map_err(|e| e.to_string())?;
                        let map = atlas.catalog.find(&w.map)?;
                        travel_blocker = atlas
                            .teleport_blocker(
                                &mut self.vfs,
                                map.id,
                                atlas.world_tile(map, t.tile),
                                None,
                            )
                            .map_err(|e| e.to_string())?;
                        if s == "teleport_area_portal" {
                            area_exit = atlas.exit_destination(map, t.tile);
                            if area_exit.is_none() {
                                travel_blocker
                                    .get_or_insert("There is no area exit at this location");
                            }
                        }
                    }
                    Operation::Vital { flags, .. } if has(flags, "weap_dropped") => {
                        if let Subject::Mobile(id) = t.subject {
                            let inv = &w.cache.inventory;
                            let mut records = w.records(&mut self.vfs);
                            let item = if inv.magick.spawn(id).is_some() {
                                inv.state.changes.values().find(|c|matches!(c.place, Place::WornBy(_,actor,EquipmentSlot::Weapon) if actor==id)).map(|c|c.item.clone())
                            } else {
                                let owner = Owner::OriginalObject(w.map.clone(), id);
                                records
                                    .owner_layout(&inv.state, &owner)?
                                    .items
                                    .into_values()
                                    .find(|i| {
                                        i.authored_slot == Some(1004)
                                            && !inv.state.changes.contains_key(&i.id)
                                    })
                            };
                            if let Some(item) = item {
                                check_removal(&item)?;
                                if item.scripted {
                                    return Err("Disarm requires an equipment script".into());
                                }
                                let art = records.ground_art(&item, t.tile, w.reference)?;
                                weapons.insert(id, (item, art));
                            }
                        }
                    }
                    _ => (),
                }
            }
        }
        let potential = targets
            .len()
            .checked_mul(
                program
                    .components
                    .iter()
                    .filter(|c| {
                        matches!(c.operation, Operation::Summon { .. } | Operation::Goal(_))
                    })
                    .count(),
            )
            .and_then(|n| {
                loadouts
                    .values()
                    .try_fold(n, |n, g| n.checked_add(g.count()))
            })
            .ok_or("Summon count overflow")?;
        if w.cache
            .inventory
            .state
            .next_generated
            .checked_add(potential as u64)
            .is_none_or(|n| n > usize::MAX as u64 / 2 - 2)
        {
            return Err("Generated object identities exhausted".into());
        }
        let reflects = !program.no_reflect && targets.iter().any(|t| t.spell & 0x2000 != 0);
        let mut equipment = if impact
            && (reflects || targets.iter().any(|t| t.subject == Subject::Player))
            && program.components.iter().any(|c| {
                c.phase == Phase::Begin && matches!(c.operation, Operation::Form(n) if n >= 0)
            }) {
            Some(transformation::FormEquipment::prepare(w, &mut self.vfs)?)
        } else {
            None
        };
        if !environmental {
            w.cache
                .inventory
                .combat
                .check(None, 4, stats.current_fatigue)?;
        }
        if let Some(item) = scroll
            && !program.technological
            && caster_aptitude < 0
            && w.cache.inventory.state.changes[&item]
                .item
                .stats
                .effective_power(caster_aptitude)
                <= 0
        {
            // CE item_use_on_obj/loc destroys the used scroll even if
            // magictech_invocation_check rejects the source item's power.
            w.consume_scroll(item);
            return Ok((
                format!("{name} failed: insufficient magickal power"),
                json!({"method":method,"spell":id,"outcome":"failed","reason":"item-power","aptitude":caster_aptitude,"fatigue_cost":0}),
            ));
        }
        // CE also checks Teleportation's origin at invocation, before the
        // caster animation and Begin cost. Item Use still destroys the scroll.
        if !impact && let Some(reason) = travel_blocker {
            if let Some(item) = scroll {
                w.consume_scroll(item);
            }
            return Ok((
                reason.to_owned(),
                json!({"method":method,"spell":id,"outcome":"failed","movement_error":reason,"fatigue_cost":0}),
            ));
        }
        let cost = program.cost;
        // The thrower is the attacker even when the device is the source.
        // Release has already paid for the device and AP.
        let thrown_stun =
            device_source.is_some() && program.components.iter().any(Component::stuns);
        if impact && (!environmental || thrown_stun) {
            if !environmental && scroll.is_none() && !program.skip_begin_cost {
                w.cache.inventory.charge_spell(
                    (id / 5) as u32,
                    cost,
                    stats.current_fatigue,
                    w.game_second,
                    false,
                )?;
            }
            if program.aggressive
                || program
                    .components
                    .iter()
                    .any(|c| matches!(c.operation, Operation::Vital { heal: false, .. }))
            {
                for t in &targets {
                    if let Subject::Mobile(actor) = t.subject
                        && t.kind == Kind::Actor
                        && t.hp < t.maximum
                        && (!thrown_stun || !t.shielded() && !t.reflects(&program, &source))
                    {
                        self.engage(w, actor, false, None)?;
                    }
                }
            }
        }
        let ap_spent = if impact && !environmental {
            w.cache.inventory.pay_combat_ap(None, 4)
        } else {
            0
        };
        let xp_before = w.cache.inventory.character.base[18];
        let (fatigue, mana) = if environmental || scroll.is_some() || program.skip_begin_cost {
            (0, 0)
        } else {
            w.cache.inventory.charge_spell(
                (id / 5) as u32,
                cost,
                stats.current_fatigue,
                w.game_second,
                impact,
            )?
        };
        let mut result = json!({"method":method,"spell":id,"name":name,"aptitude":stats.aptitude,
            "remaining_dependencies":program.remaining_dependencies(),"spell_source":w.progression_rules().spell_source.as_ref().map(crate::content::diagnostics::source),"fatigue_cost":0,"target":targets.first().map(|t|&t.subject)});
        if !impact {
            let tile = targets[0].tile;
            if let Some(p) = w.cache.player.as_mut()
                && let Some(f) = npc::facing(p.tile(), tile)
            {
                p.set_facing(f)
            }
            let (mut delay, fx) = self.spell_eye(w, id as i32 * 10, None, now, Cue::Forward);
            if program.missile.is_some()
                && let Some(anchor) = project_world_tile(self.target(w, aim)?.tile, w.reference)
            {
                let entry = id as i32 * 10 + 1;
                let (_, mut projectile) = self.spell_eye(w, entry, None, now + delay, Cue::Forward);
                if let Some(Ok(Some(def))) = self.spell_fx.get(&entry) {
                    let travel = w.cache.launch_missile(entry, anchor, def.projectile_speed);
                    projectile["travel_ms"] = json!(travel.as_millis());
                    delay += travel;
                }
                projectile["impact_delay_ms"] = json!(delay.as_millis());
                result["projectile"] = projectile;
            }
            w.ability.casting_actor = if let Aim::Object(key) = aim {
                match &w.cache.target(key).map(|t| &t.action) {
                    Some(interaction::Action::Npc(id) | interaction::Action::Summon(id)) => {
                        Some(*id)
                    }
                    _ => None,
                }
            } else {
                None
            };
            w.ability.casting = Some((aim, method, now + delay));
            result["casting_effect"] = fx;
            result["outcome"] = json!("casting");
            return Ok((format!("Casting {name}"), result));
        }
        if let Some(last) = &w.ability.last
            && let Some(projectile) = last.get("projectile")
        {
            result["projectile"] = projectile.clone();
        }
        result["casting_effect"] = w
            .ability
            .last
            .as_ref()
            .map(|v| v["casting_effect"].clone())
            .unwrap_or_default();
        result["fatigue_cost"] = json!(fatigue);
        result["item_mana_cost"] = json!(mana);
        w.cache.inventory.revision += 1;
        if !environmental && stats.current_fatigue < i64::from(fatigue) {
            result["outcome"] = json!("exhausted");
            return Ok(("Not enough energy — exhausted".into(), result));
        }
        w.cache.inventory.skill_random = source_random;
        if maximized {
            w.cache.inventory.character.resolve_fate(Fate::MaximumSpell);
        }
        w.cache.inventory.magick.art.extend(preparations);
        let mut applied = vec![];
        let mut effects = vec![];
        let mut attachments = vec![];
        let mut failed = false;
        let mut vanished = 0;
        for t in &mut targets {
            // Enter Combat can destroy the selected object and replace it with
            // a new NPC. Its precomputed spell effects belong to the old ID.
            if let Subject::Mobile(actor) = t.subject
                && w.actor_order(actor).is_none()
            {
                vanished += 1;
                applied.push(json!({"target":t.subject,"outcome":"target_gone"}));
                continue;
            }
            if t.reflects(&program, &source) {
                // sub_455550 reflects onto the source object. A thrown device
                // or trap is not its owner and cannot receive a critter goal.
                if environmental {
                    applied.push(json!({"target":t.subject,"outcome":"reflected"}));
                    continue;
                }
                if caster_flags & 0x2000 != 0 {
                    applied.push(json!({"target":t.subject,"outcome":"reflected_twice"}));
                    continue;
                }
                result["reflected_by"] = json!(t.subject);
                *t = self.target(w, Aim::Player)?;
            }
            let (passed, resistance) = if t.shielded() {
                (false, 0)
            } else if matches!(
                method,
                Method::ScriptSpell {
                    resistible: false,
                    ..
                }
            ) {
                (true, 0)
            } else {
                saving_throw(
                    id,
                    &program,
                    t,
                    trap.is_none() && t.subject == Subject::Player,
                    maximized,
                    &mut w.cache.inventory,
                )
            };
            if !passed {
                applied
                    .push(json!({"target":t.subject,"outcome":"resisted","resistance":resistance}));
                continue;
            }
            let mut binding = Binding::new(t.subject.clone());
            binding.resistance = resistance;
            binding.maximum = t.maximum;
            let hp_before = t.hp;
            let start_summons = run.summons.len();
            for c in program
                .components
                .iter()
                // Instant spells such as Stun reach End at impact. The combat
                // goal outlives the spell, without replaying damage on recovery.
                .filter(|c| {
                    c.phase == Phase::Begin
                        || c.phase == Phase::End && c.stuns() && run.due.is_none()
                })
            {
                if !c.apply.is_empty() {
                    if has(&c.apply, "tgt_summoned") {
                        if let Some(last) = run.summons[start_summons..].last_mut() {
                            match &c.operation {
                                Operation::Flag { field, mask, on } => {
                                    let f = match field {
                                        Field::Critter => Some(&mut last.critter_flags),
                                        Field::Spell => Some(&mut last.spell_flags),
                                        Field::Npc => Some(&mut last.npc_flags),
                                        _ => None,
                                    };
                                    if let Some(f) = f {
                                        if *on { *f |= *mask } else { *f &= !mask }
                                    }
                                }
                                Operation::Eye {
                                    index,
                                    add: true,
                                    play,
                                } => attachments.push((
                                    last.id,
                                    id as i32 * 10 + index,
                                    play.clone(),
                                )),
                                _ => (),
                            }
                        }
                        continue;
                    }
                    if has(&c.apply, "tgt_self")
                        && let Operation::Flag { field, mask, on } = c.operation
                    {
                        if trap.is_some() {
                            continue;
                        }
                        if field == Field::Spell && on && !run.summons.is_empty() {
                            let mut caster = Binding::new(Subject::Player);
                            caster.spell = mask;
                            run.bindings.push(caster);
                        } else {
                            w.cache
                                .inventory
                                .permanent_flags(&Subject::Player, field, mask, on);
                        }
                        continue;
                    }
                }
                if (c.targets.iter().any(|s| s == "tgt_self") || has(&c.apply, "tgt_self"))
                    && (trap.is_some() || t.subject != Subject::Player)
                {
                    continue;
                }
                if !t.accepts_component(c, &source)? {
                    continue;
                }
                match &c.operation {
                    Operation::Eye {
                        index,
                        add: true,
                        play,
                    } if t.kind != Kind::Tile => {
                        let entry = id as i32 * 10 + index;
                        let (attachment, fx) = self.start_attachment(
                            w,
                            t.key,
                            entry,
                            play,
                            now,
                            binding.visuals.last(),
                        );
                        let until = attachment.as_ref().and_then(|v| v.until);
                        if let Some(v) = attachment {
                            binding.visuals.push(v);
                        }
                        binding.destroy |= has(play, "destroy")
                            && matches!(t.subject, Subject::Mobile(_))
                            && t.hp >= t.maximum;
                        if has(play, "callback")
                            && (binding.destroy
                                || program
                                    .components
                                    .iter()
                                    .any(|c| c.phase == Phase::Callback))
                        {
                            let due = until.unwrap_or(w.game_second);
                            run.callback = Some(due);
                            run.callback_left = Some(Duration::from_millis(
                                fx["duration_ms"].as_u64().unwrap_or(0),
                            ));
                        }
                        if !fx.is_null() {
                            effects.push(fx)
                        }
                    }
                    Operation::Flag {
                        field: Field::Container | Field::Portal,
                        mask,
                        on,
                    } => {
                        if let Subject::Lock(_, lock) = t.subject {
                            result["flags_before"] = json!(t.flags);
                            result["difficulty"] = json!(t.difficulty);
                            if *mask == 1 {
                                if t.notify != 0 {
                                    result["guard_notice"] =
                                        json!({"loudness":"loud","failed":false});
                                    if let Some(s) =
                                        t.key.and_then(|key| w.cache.structure(key)).cloned()
                                    {
                                        self.notify_structure_guards(
                                            w,
                                            &s,
                                            trigger,
                                            combat::GuardNotice::LockSpell,
                                        );
                                    }
                                }
                                if maximized || t.difficulty < 0 || stats.aptitude >= t.difficulty {
                                    w.cache.door_states.locks.entry(lock).or_default().locked =
                                        Some(*on)
                                } else {
                                    failed = true
                                }
                            } else if *mask == 4 && *on {
                                binding.portal |= 4
                            }
                        }
                    }
                    Operation::Flag {
                        field: Field::Item,
                        mask,
                        on: true,
                    } => {
                        if let Subject::Item(item) = t.subject
                            && let Some(change) = w.cache.inventory.state.changes.get_mut(&item)
                        {
                            change.item.flags |= mask
                        }
                    }
                    Operation::Identify => {
                        if let Subject::Item(id) = t.subject
                            && let Some(change) = w.cache.inventory.state.changes.get(&id)
                        {
                            let view = self.examine_item(w, &change.item, &stats);
                            information = Some(format!("{}\n{}", view.name, view.detail()));
                        }
                    }
                    Operation::Flag { field, mask, on } => {
                        if run.due.is_some() || run.callback.is_some() {
                            match (field, on) {
                                (Field::Spell, true) => binding.spell |= mask,
                                (Field::Critter, true) => binding.critter |= mask,
                                _ => (),
                            }
                        } else {
                            w.cache
                                .inventory
                                .permanent_flags(&t.subject, *field, *mask, *on)
                        }
                    }
                    Operation::Effect {
                        id,
                        count,
                        scaled,
                        add: true,
                    } => binding.add_effect(*id, *count, *scaled, stats.aptitude),
                    Operation::Form(n) if *n >= 0 => {
                        if t.subject == Subject::Player
                            && let Some(items) = equipment.take()
                        {
                            items.apply(w, t.tile, &mut binding);
                        }
                        binding.form = Some(*n as u32);
                        binding.form_palette = c.palette.unwrap_or(0);
                    }
                    Operation::Vital { flags, .. } if has(flags, "weap_dropped") => {
                        if let Subject::Mobile(id) = t.subject
                            && let Some((item, art)) = weapons.remove(&id)
                        {
                            let owned = item.id;
                            let inv = &mut w.cache.inventory;
                            result["disarm"] = inv.state.relocate(
                                item,
                                Place::Ground(w.map.clone(), t.tile),
                                None,
                            )?;
                            inv.ground.insert(owned, art);
                        } else {
                            result["disarm"] = json!({"outcome":"unarmed"})
                        }
                    }
                    Operation::Vital { .. } => {
                        if let Some(key) = t.key.filter(|&k| w.cache.structure(k).is_some()) {
                            if let Operation::Vital {
                                heal: false,
                                channel,
                                min,
                                max,
                                flags,
                            } = &c.operation
                                && !matches!(channel, Channel::Fatigue | Channel::Poison)
                            {
                                let inv = &mut w.cache.inventory;
                                let amount = vital_roll(
                                    &mut inv.skill_random,
                                    *min,
                                    *max,
                                    flags,
                                    stats.aptitude,
                                    t.maximum,
                                    false,
                                );
                                let amount = channel.after_resistance(amount, &t.resistance);
                                let amount = if environmental {
                                    amount
                                } else {
                                    inv.difficulty.adjust(amount)
                                };
                                self.damage_structure(w, key, amount, trigger)?;
                                t.hp = w
                                    .cache
                                    .structure(key)
                                    .unwrap()
                                    .state(&w.cache.door_states)
                                    .damage;
                            }
                        } else if t.kind == Kind::Item
                            && t.key.is_some()
                            && let Operation::Vital {
                                heal: false,
                                channel,
                                min,
                                max,
                                flags,
                            } = &c.operation
                            && !matches!(channel, Channel::Fatigue | Channel::Poison)
                        {
                            let inv = &mut w.cache.inventory;
                            let raw = vital_roll(
                                &mut inv.skill_random,
                                *min,
                                *max,
                                flags,
                                stats.aptitude,
                                t.maximum,
                                false,
                            );
                            let amount = channel.after_resistance(raw, &t.resistance);
                            let amount = if environmental {
                                amount
                            } else {
                                inv.difficulty.adjust(amount)
                            };
                            self.damage_ground_item(w, t, amount, trigger)?;
                        } else {
                            let applied = self.apply_actor_vital(
                                w,
                                t,
                                c,
                                stats.aptitude,
                                resistance,
                                if environmental && !thrown_stun {
                                    device_source.as_ref()
                                } else {
                                    Some(&Subject::Player)
                                },
                            );
                            if applied
                                && c.stuns()
                                && t.can_stun()
                                && let Some((art, clip)) = stuns.remove(&t.mobile())
                            {
                                w.begin_stun(t, &mut binding, art, clip);
                            }
                        }
                    }
                    Operation::Dispel => {
                        while let Some(i) = w.cache.inventory.magick.active.iter().position(|r| {
                            !r.ending
                                && (r.bindings.iter().any(|b| b.target == t.subject)
                                    || r.summons.iter().any(|s| Subject::Mobile(s.id) == t.subject))
                        }) {
                            self.end_spell(w, i, now)
                        }
                        if let Subject::Lock(_, lock) = t.subject {
                            w.cache.door_states.locks.entry(lock).or_default().held = Some(false)
                        }
                    }
                    Operation::Goal(_) => {
                        if let Some(to) = moves.remove(&t.key) {
                            match t.subject {
                                Subject::Mobile(id) => {
                                    w.relocate_actor(id, t.key, t.tile, to);
                                }
                                Subject::Item(id) => {
                                    if let Some((item, art)) = drops.remove(&id) {
                                        let inv = &mut w.cache.inventory;
                                        inv.state.relocate(
                                            item,
                                            Place::Ground(w.map.clone(), to),
                                            None,
                                        )?;
                                        inv.ground.insert(id, art);
                                    }
                                }
                                Subject::Player => {
                                    if let Some(p) = w.cache.player.as_mut() {
                                        p.relocate(to)
                                    }
                                }
                                _ => (),
                            }
                            result["displacement"] = json!({"from":t.tile,"to":to});
                            t.tile = to;
                        }
                    }
                    Operation::Move(s)
                        if (s == "teleport_tile" || s == "teleport_area_portal")
                            && travel_blocker.is_some() =>
                    {
                        failed = true;
                        result["movement_error"] = json!(travel_blocker);
                    }
                    Operation::Move(s) if s == "teleport_tile" => {
                        w.ability.destination_picker = Some(method);
                        w.ability.selected = None;
                    }
                    Operation::Move(s) if s == "teleport_area_portal" => {
                        w.queue_transition(
                            area_exit.expect("area exit validated before impact"),
                            binding.visuals.last().map(|v| v.entry),
                        );
                    }
                    Operation::Move(s) if s == "target_tile" => {
                        if let Some(p) = w.cache.player.as_mut() {
                            p.relocate(t.tile)
                        }
                        w.cache.refresh_roofs();
                        w.cache.update_character_sector()
                    }
                    Operation::Summon { prototype, list } => {
                        let cell = SectorCache::player_cell(
                            &w.cache.entries,
                            &w.cache.door_states,
                            t.tile,
                        );
                        if has(&c.targets, "tgt_tile_empty_immobiles")
                            && !collision::can_stand(cell.map(|c| c.vacate(u32::MAX)))
                        {
                            continue;
                        }
                        if has(&c.targets, "tgt_tile_empty")
                            && (!collision::can_stand(cell)
                                || Some(t.tile) == w.cache.player.as_ref().map(|p| p.tile()))
                        {
                            continue;
                        }
                        let prototype = summon_proto(*prototype, *list, stats.aptitude)?;
                        let inv = &mut w.cache.inventory;
                        let restore_art = program.restores_summoned_art();
                        let gear = loadouts.remove(&(t.tile, prototype)).unwrap_or_default();
                        let key = ModelKey::summon(prototype, c.palette, restore_art, gear.armor());
                        let sid = inv.state.generated_id();
                        inv.state.next_generated += 1;
                        gear.commit(inv, &w.map, sid);
                        run.summons.push(Spawn {
                            orders: Default::default(),
                            leader_level: stats.level,
                            id: sid,
                            map: w.map.clone(),
                            tile: t.tile,
                            blocks: blocking[&prototype],
                            prototype,
                            palette: c.palette,
                            restore_art,
                            facing: if inv.magick.art[&key].actor {
                                npc::facing(t.tile, w.cache.player.as_ref().unwrap().tile())
                                    .unwrap_or(0)
                            } else {
                                inv.magick.art[&key].facing()
                            },
                            visuals: vec![],
                            hidden: inv.magick.art[&key].actor || inv.magick.art[&key].hidden,
                            spell_flags: 0,
                            critter_flags: 0,
                            npc_flags: 0,
                        })
                    }
                    _ => (),
                }
            }
            // Destroying EyeCandy owns the animation and callback. Consume just
            // the fresh fall's sound here, before a save can suspend the effect.
            if binding.destroy
                && let Subject::Mobile(actor) = t.subject
                && w.cache.inventory.combat.falls.remove(&actor)
            {
                if let Some(d) = w.cache.inventory.magick.actors.get_mut(&actor.key()) {
                    d.vanish_after_fall = false;
                    d.decay_at = None;
                }
                let anim = w.cache.inventory.magick.death_anim(actor);
                w.death_sound(Some(actor), t.sound, anim);
            }
            applied.push(json!({"target":t.subject,"tile":t.tile,"health_damage_before":hp_before,"health_damage":t.hp,"max_hp":t.maximum,"remaining_hp":t.maximum.saturating_sub(t.hp).max(0),"poison":t.poison,"resistance":resistance}));
            if program.cancels != 0 {
                while let Some(i) = w.cache.inventory.magick.active.iter().position(|r| {
                    !r.ending
                        && r.bindings
                            .iter()
                            .any(|b| b.target == t.subject && b.spell & program.cancels != 0)
                }) {
                    self.end_spell(w, i, now);
                }
            }
            run.bindings.push(binding);
        }
        let all_resisted = run.bindings.is_empty();
        if !all_resisted
            && (run.due.is_some()
                || run.callback.is_some()
                || !run.summons.is_empty()
                || run.has_stuns())
        {
            w.cache.inventory.magick.active.push(run)
        }
        if !all_resisted {
            w.refresh_spell_state();
            for (owner, entry, play) in attachments {
                let fx = self.attach_eye(w, owner, entry, &play, now);
                if !fx.is_null() {
                    effects.push(fx)
                }
            }
        }
        result["targets"] = json!(applied);
        if let Some(fx) = effects.first() {
            result["target_effect"] = fx.clone()
        }
        result["effects"] = json!(effects);
        let (outcome, message) = if vanished > 0 && vanished == targets.len() {
            ("target_gone", format!("{name} lost its target"))
        } else if all_resisted {
            ("resisted", format!("{name} resisted"))
        } else if failed {
            (
                "failed",
                travel_blocker.map_or_else(|| format!("{name} failed"), str::to_owned),
            )
        } else {
            (
                "success",
                information.unwrap_or_else(|| format!("{name} succeeded")),
            )
        };
        result["outcome"] = json!(outcome);
        if let Some(Subject::Lock(_, lock)) = targets.first().map(|t| &t.subject) {
            result["flags_after"] = json!(w.cache.door_states.flags(*lock, targets[0].flags));
            result["target"] = json!(lock.label())
        }
        if w.cache.inventory.combat.active() {
            let xp = w.cache.inventory.character.base[18].saturating_sub(xp_before);
            w.cache.inventory.combat.log(
                json!({"event":"spell", "caster":source, "spell":id, "outcome":result["outcome"],
                "targets":applied, "cost":4, "ap_spent":ap_spent, "fatigue":fatigue, "item_mana":mana, "xp":xp}),
            );
        }
        if let Some(item) = scroll {
            w.consume_scroll(item);
        }
        Ok((message, result))
    }
}

impl InventoryReader {
    fn apply_actor_vital(
        &mut self,
        w: &mut InteractiveWorld,
        t: &mut Target,
        c: &Component,
        apt: i32,
        resistance: i32,
        source: Option<&Subject>,
    ) -> bool {
        if matches!(c.operation, Operation::Vital { heal: false, .. })
            && !self.allow_actor_damage(w, t, source)
        {
            return false;
        }
        if let Operation::Vital {
            heal: true, flags, ..
        } = &c.operation
            && t.hp >= t.maximum
            && t.maximum > 0
            && (has(flags, "resurrect") || has(flags, "reanimate"))
            && let Subject::Mobile(id) = t.subject
            && id.kind == 2
            && !self.dispatch_actor_event(
                w,
                id,
                source.cloned(),
                crate::content::script::Event::Resurrect,
            )
        {
            return false;
        }
        if apply_vital_from(&mut w.cache.inventory, t, c, apt, resistance, source) {
            self.run_dying_scripts(w);
        }
        true
    }
}
fn scaled_vital(min: i32, max: i32, apt: i32) -> i32 {
    min.saturating_add((i64::from(apt.max(0)) * (i64::from(max) - i64::from(min)) / 100) as i32)
}

fn vital_roll(
    rng: &mut crate::random::Random,
    min: i32,
    max: i32,
    flags: &[String],
    apt: i32,
    maximum: i32,
    heal: bool,
) -> i32 {
    if has(flags, "full") {
        if heal { i32::MAX } else { maximum }
    } else if has(flags, "scaled") {
        scaled_vital(min, max, apt)
    } else {
        min.saturating_add(rng.below((i64::from(max) - i64::from(min) + 1) as u64) as i32)
    }
}
fn apply_vital(inv: &mut Session, t: &mut Target, c: &Component, apt: i32, resisted: i32) {
    apply_vital_from(inv, t, c, apt, resisted, Some(&Subject::Player));
}
fn apply_vital_from(
    inv: &mut Session,
    t: &mut Target,
    c: &Component,
    apt: i32,
    resisted: i32,
    source: Option<&Subject>,
) -> bool {
    let Operation::Vital {
        heal,
        channel,
        min,
        max,
        flags,
    } = &c.operation
    else {
        return false;
    };
    if t.kind != Kind::Actor
        && (t.item.is_none()
            || t.maximum <= 0
            || matches!(channel, Channel::Poison | Channel::Fatigue))
    {
        return false;
    }
    if !heal && t.protected_from_damage(false) {
        return false;
    }
    if *heal && t.kind == Kind::Actor && t.hp >= t.maximum && t.maximum > 0 {
        let reanimate = has(flags, "reanimate");
        if !(reanimate || has(flags, "resurrect"))
            || t.critter & if reanimate { 0x800000 } else { 0x1000000 } != 0
        {
            return false;
        }
    }
    let amount = vital_roll(
        &mut inv.skill_random,
        *min,
        *max,
        flags,
        apt,
        t.maximum,
        *heal,
    );
    if *heal {
        inv.change_vitals(t, *channel, -amount);
    } else {
        let amount = t.vital_damage(*channel, amount, resisted, flags, source, inv.difficulty);
        let change = inv.damage_vital(t, *channel, amount);
        match source {
            Some(Subject::Player) => {
                inv.note_death(t, change, None);
                inv.combat_reward(t, change, true);
            }
            Some(Subject::Mobile(id)) => {
                inv.note_death(t, change, Some(*id));
                inv.combat_reward(t, change, false);
            }
            _ => {
                if change.died()
                    && let Subject::Mobile(id) = t.subject
                {
                    inv.combat.device_deaths.push((id, source.cloned()));
                }
            }
        }
        return change.died();
    }
    if has(flags, "full") {
        if t.subject == Subject::Player {
            inv.character.scars = inv.character.scars.saturating_sub(5);
            inv.refresh_magick();
        }
        inv.change_vitals(t, Channel::Fatigue, -i32::MAX);
        inv.permanent_flags(&t.subject, Field::Critter, 0x780, false)
    }
    if has(flags, "crippling") {
        inv.permanent_flags(&t.subject, Field::Critter, 0x700, false)
    }
    false
}

impl InteractiveWorld {
    // A heartbeat can transfer items or replace its actor, then invoke a
    // fallible action such as opening a dialogue. Commit them together.
    pub(in crate::content::world) fn actor_exchange<T>(
        &mut self,
        apply: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        let combat = self.cache.inventory.combat.clone();
        let magick = self.cache.inventory.magick.clone();
        let loot_random = self.cache.inventory.loot_random;
        let result = self.exchange(apply);
        if result.is_err() {
            self.cache.inventory.combat = combat;
            self.cache.inventory.magick = magick;
            self.cache.inventory.loot_random = loot_random;
            self.refresh_spell_state();
        }
        result
    }

    fn refresh_spell_state(&mut self) {
        self.cache.inventory.combat.rescan();
        self.cache.inventory.refresh_magick();
        self.cache.update_character_movement();
        self.interrupt_entangled_movement();
        self.cache.activate(&self.cache.active.clone());
    }
    fn maintained_effects(&self) -> impl Iterator<Item = &Active> {
        self.cache.inventory.magick.active.iter().filter(|r| {
            !r.ending
                && r.trap_origin.is_none()
                && r.caster.is_none()
                && self
                    .cache
                    .inventory
                    .program(r.spell)
                    .is_ok_and(|p| p.maintain.is_some())
        })
    }

    pub fn maintained_spells(&self) -> impl Iterator<Item = usize> + '_ {
        self.maintained_effects().map(|r| r.spell)
    }

    pub fn maintained_player_spell(&self, slot: usize) -> Option<usize> {
        let effect = self.maintained_effects().nth(slot)?;
        (effect.scroll.is_none() && effect.caster.is_none()).then_some(effect.spell)
    }
}

impl InteractiveWorld {
    pub(in crate::content::world) fn relocate_actor(
        &mut self,
        id: OriginalId,
        key: Option<WorldOrder>,
        tile: Tile,
        to: Tile,
    ) {
        if let Some(s) = self
            .cache
            .inventory
            .magick
            .active
            .iter_mut()
            .flat_map(|r| &mut r.summons)
            .find(|s| s.id == id)
        {
            s.tile = to
        } else if let Some(key) = key {
            if !self.cache.inventory.magick.moved.contains_key(&id) {
                let (r, _) = self.cache.npc(key).expect("validated mobile target");
                let index = self
                    .cache
                    .raster_index(key)
                    .expect("validated mobile raster");
                let frame = self.cache.ordered[index].frame.clone();
                let r = Arc::new(r.clone());
                self.cache.inventory.magick.moved.insert(id, (r, frame));
            }
            let inv = &mut self.cache.inventory;
            if let Some(p) = inv.magick.offsets.get_mut(&id.key()) {
                p.tile = to
            } else {
                let sequence = inv.state.next_generated;
                inv.state.next_generated += 1;
                inv.magick.offsets.insert(
                    id.key(),
                    Placement {
                        generator: None,
                        prototype: None,
                        origin_map: None,
                        map: self.map.clone(),
                        source: tile,
                        tile: to,
                        sequence,
                    },
                );
            }
        }
    }
}
