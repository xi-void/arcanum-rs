//! Encounter scheduling, weapon attacks and corpse access over session actor and inventory state.
use super::casting::{HealthTransition, Kind, Subject, Target};
use super::*;
use crate::content::world::abilities::Aim;
use crate::content::{player::path, vitals::Channel};
use serde::{Deserialize, Serialize};
mod critical;
#[cfg(test)]
mod entry;
mod floaters;
mod gear;
pub use floaters::{CombatCaption, CombatLabel};
mod missile;
mod movement;
mod objects;
mod presentation;
mod resolution;
pub use resolution::TargetInfo;
mod scripts;

type Actor = Option<OriginalId>;

pub(super) enum GuardNotice {
    Damage { busted: bool },
    PickLocks { success: bool },
    LockSpell,
}

impl SectorCache {
    fn combat_light(&self, tile: Tile) -> Option<[u8; 3]> {
        let (ambient, reference) = self.ambient?;
        let base = if self.outdoor(tile) {
            ambient.outdoor
        } else {
            ambient.indoor
        };
        Some(lighting::point(
            self.light_emitters(),
            project_world_tile(tile, reference)?,
            base,
        ))
    }
}

fn starting_ap(speed: i32) -> i32 {
    speed.max(5)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CombatHud {
    Ready(i32),
    PlayerTurn(i32),
    Waiting,
}

impl CombatHud {
    pub fn player_ap(self) -> i32 {
        match self {
            Self::Ready(ap) | Self::PlayerTurn(ap) => ap,
            Self::Waiting => 0,
        }
    }
}

/// CE stores these switches independently. Space changes only the first one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CombatMode {
    pub turn_based: bool,
    pub fast_turn_based: bool,
}

impl CombatMode {
    pub fn choice(self) -> usize {
        if self.turn_based {
            1 + usize::from(self.fast_turn_based)
        } else {
            0
        }
    }

    fn name(self) -> &'static str {
        ["real_time", "turn_based", "fast_turn_based"][self.choice()]
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Participant {
    #[serde(default)]
    entered: bool,
    #[serde(default)]
    withdrawing: bool,
    actor: Actor,
    ally: bool,
    #[serde(default)]
    faction: i32,
    speed: i32,
    wait_ms: u64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(in crate::content::world) struct Combat {
    #[serde(skip)]
    pub(super) god_mode: bool,
    pub(in crate::content::world) armed: bool,
    #[serde(flatten)]
    mode: CombatMode,
    party: Vec<Participant>,
    turn: usize,
    round: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    heartbeat_done: bool,
    #[serde(skip)]
    elapsed_rounds: u64,
    #[serde(default)]
    deaths: Vec<(OriginalId, Actor)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) device_deaths: Vec<(OriginalId, Option<Subject>)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    leader_kills: Vec<OriginalId>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pending_kill_rewards: BTreeMap<String, (i32, i32)>,
    ap: i32,
    focus: Actor,
    #[serde(
        default,
        deserialize_with = "read_provoked",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub(super) provoked: Vec<OriginalId>,
    #[serde(skip)]
    pub(in crate::content::world) request: Actor,
    #[serde(skip)]
    pub(in crate::content::world) object_request: Option<WorldOrder>,
    #[serde(skip)]
    pub(in crate::content::world) repeat_structure: Option<WorldOrder>,
    #[serde(skip)]
    object_ready: Duration,
    #[serde(default)]
    shots: Vec<missile::Shot>,
    pools: BTreeMap<String, [i32; 2]>,
    pub(super) prepared: BTreeSet<OriginalId>,
    #[serde(skip)]
    last_tick: Option<Duration>,
    #[serde(skip)]
    next_scan: Duration,
    #[serde(skip)]
    movement_due: bool,
    #[serde(skip)]
    message: String,
    #[serde(skip)]
    history: std::collections::VecDeque<Value>,
    #[serde(skip)]
    poses: BTreeMap<Actor, presentation::Motion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) casts: Vec<casting::follower::Cast>,
    #[serde(skip)]
    pub(super) player_death_anim: Option<u8>,
    #[serde(skip)]
    pub(super) falls: BTreeSet<OriginalId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    fall_progress: Vec<(OriginalId, u64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    fatigue_progress: Vec<(Actor, presentation::FatigueMotion)>,
    #[serde(skip)]
    fatigue_checked: Option<(u64, u64, i32)>,
    #[serde(skip)]
    pub(super) restoring_fatigue: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    unconceal_progress: Vec<(OriginalId, u64)>,
    #[serde(skip)]
    settled_bodies: Vec<OriginalId>,
    #[serde(skip)]
    next_ordinary: Duration,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    departing: BTreeSet<(OriginalId, Tile)>,
    #[serde(skip)]
    blocked_routes: BTreeMap<OriginalId, (Tile, Tile, Duration)>,
    #[serde(skip)]
    next_loyalty: Duration,
    #[serde(skip)]
    sounds: Vec<(Duration, i32, i32)>,
    #[serde(skip)]
    floaters: floaters::Floaters,
    #[serde(skip)]
    ordinary_due: Option<Duration>,
    #[serde(skip)]
    indicator: Option<Result<Arc<presentation::Indicator>, String>>,
    #[serde(skip)]
    scan_context: Option<(Tile, usize, usize, u64)>,
}

fn distance(a: Tile, b: Tile) -> u32 {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}
fn subject(actor: Actor) -> Subject {
    actor.map_or(Subject::Player, Subject::Mobile)
}
fn read_provoked<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Vec<OriginalId>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Queue(Vec<OriginalId>),
        Single(Actor),
    }
    Ok(match Saved::deserialize(input)? {
        Saved::Queue(ids) => ids,
        Saved::Single(id) => id.into_iter().collect(),
    })
}
fn actor_at(cache: &SectorCache, key: WorldOrder) -> Actor {
    match cache.target(key)?.action {
        interaction::Action::Npc(id) | interaction::Action::Summon(id) => Some(id),
        _ => None,
    }
}
pub(super) fn reachable(w: &InteractiveWorld, from: Tile, to: Tile, range: u32) -> bool {
    let cell = |tile| SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, tile);
    distance(from, to) <= range
        && if range <= 1 {
            collision::can_reach_container(from, to, cell)
        } else {
            collision::sight(from, to, false, cell)
        }
}
fn attack_reachable(w: &InteractiveWorld, from: Tile, t: &Target, range: u32) -> bool {
    if t.kind == Kind::Portal {
        distance(from, t.tile) <= range
            && collision::sight(from, t.tile, true, |tile| {
                SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, tile)
            })
    } else {
        reachable(w, from, t.tile, range)
    }
}
impl SectorCache {
    // Sector activation also runs when loading a saved player turn. A resting corpse
    // must obtain its final ART frame even if the encounter clock is waiting for input.
    pub(in crate::content::world) fn restore_visible_corpses(&mut self) {
        if !self.inventory.magick.has_corpses() {
            self.inventory.combat.settled_bodies.clear();
            return;
        }
        let combat = &self.inventory.combat;
        self.inventory.combat.settled_bodies = self
            .active_actors
            .values()
            .filter_map(|&id| {
                (self.inventory.magick.down(id)
                    && !self.inventory.magick.destroying(id)
                    && !combat.poses.get(&Some(id)).is_some_and(|p| p.dead()))
                .then_some(id)
            })
            .collect();
    }
}

impl Session {
    // CE starts the local player's subturn on drawing a weapon in TB
    // mode, even before anyone else has joined the fight. This also
    // normalizes older armed saves with an empty initiative list.
    pub(super) fn start_manual_turn(&mut self) {
        if self.combat.armed && self.combat.mode.turn_based && self.combat.party.is_empty() {
            let speed = self.statistics().speed.unwrap_or(5);
            self.combat.add_player(speed);
            self.combat.begin_subturn();
        }
    }

    pub(in crate::content::world) fn flat_corpse(&self, id: OriginalId, elapsed: Duration) -> bool {
        self.magick.down(id) && !self.combat.falling(id, elapsed)
    }
}

impl Combat {
    pub(super) fn invalidate_fatigue(&mut self) {
        self.fatigue_checked = None;
    }
    pub(in crate::content::world) fn provoke(&mut self, id: OriginalId) {
        if !self.provoked.contains(&id) {
            self.provoked.push(id);
        }
    }
    pub(super) fn casting(&self, actor: Actor) -> bool {
        self.casts.iter().any(|cast| Some(cast.caster) == actor)
    }

    pub(super) fn actor_busy_for_spell(&self, id: OriginalId, now: Duration) -> bool {
        self.casting(Some(id)) || self.poses.get(&Some(id)).is_some_and(|p| p.animating(now))
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        let ids: BTreeSet<_> = self.party.iter().map(|p| p.actor).collect();
        if self
            .fall_progress
            .iter()
            .chain(&self.unconceal_progress)
            .any(|(_, ms)| *ms > u64::from(u32::MAX))
            || self.shots.iter().any(|s| !s.valid())
            || self.ap < 0
            || ids.len() != self.party.len()
            || (!self.party.is_empty()
                && (!ids.contains(&None) || self.turn >= self.party.len() || !self.armed))
            || self.pools.values().any(|pair| pair.iter().any(|n| *n < 0))
        {
            return Err("Invalid saved combat encounter".into());
        }
        Ok(())
    }
    pub(super) fn clear_actor_pose(&mut self, id: OriginalId) {
        self.poses.remove(&Some(id));
    }
    pub(super) fn interrupt_for_stun(&mut self, t: &Target) {
        let actor = t.mobile();
        // A released shot is independent of the interrupted actor's motion.
        self.poses.remove(&actor);
        if let Some(i) = self
            .casts
            .iter()
            .position(|cast| Some(cast.caster) == actor)
        {
            let cast = self.casts.remove(i);
            self.log(cast.interruption("Stunned"));
        }
        if let Some(p) = self.party.iter_mut().find(|p| p.actor == actor) {
            p.wait_ms = 0;
        }
        if self.timed() && self.party[self.turn].actor == actor {
            self.next_turn();
        }
        self.caption(t, CombatCaption::Message(16));
    }
    pub(super) fn log(&mut self, event: Value) {
        if self.history.len() == 32 {
            self.history.pop_front();
        }
        self.history.push_back(event);
    }
    pub(super) fn log_spell_rejection(&mut self, event: Value) {
        if !self.history.contains(&event) {
            self.log(event);
        }
    }
    pub(in crate::content::world) fn leave(&mut self) {
        self.heartbeat_done = false;
        self.movement_due = false;
        self.armed = false;
        self.provoked.clear();
        self.focus = None;
        self.request = None;
        self.object_request = None;
        self.repeat_structure = None;
        self.party.clear();
        self.turn = 0;
        self.ap = 0;
        self.round = 0;
    }
    pub(super) fn rescan(&mut self) {
        self.scan_context = None;
        self.next_scan = Duration::ZERO;
    }
    pub(in crate::content::world) fn schedule_hour_changed(&mut self) {
        self.blocked_routes.clear();
        self.departing.clear();
    }
    pub(super) fn new_map(&mut self) {
        self.leave();
        for cast in std::mem::take(&mut self.casts) {
            self.log(cast.interruption("Caster changed maps"));
        }
        self.object_ready = Duration::ZERO;
        self.poses.clear();
        self.settled_bodies.clear();
        self.sounds.clear();
        self.falls.clear();
        self.fall_progress.clear();
        self.fatigue_progress.clear();
        self.fatigue_checked = None;
        self.unconceal_progress.clear();
        self.next_ordinary = Duration::ZERO;
        self.departing.clear();
        self.blocked_routes.clear();
        self.ordinary_due = None;
        self.shots.clear();
        self.deaths.clear();
        self.device_deaths.clear();
        self.pending_kill_rewards.clear();
        self.leader_kills.clear();
        self.scan_context = None;
        self.next_scan = Duration::ZERO;
        self.message.clear();
    }
    pub(in crate::content::world) fn timed(&self) -> bool {
        self.mode.turn_based && !self.party.is_empty()
    }
    // CE sub_4B8040 permits the current actor to skip turning and gait.
    // Attacks, spell action frames and projectile flights use their own clocks.
    pub(in crate::content::world) fn instant_movement(&self, actor: Actor) -> bool {
        self.timed() && self.mode.fast_turn_based && self.party[self.turn].actor == actor
    }

    pub(in crate::content::world) fn check(
        &self,
        actor: Actor,
        cost: i32,
        fatigue: i64,
    ) -> Result<(), String> {
        if self.timed() {
            if self.party[self.turn].actor != actor {
                return Err("Wait for your turn".into());
            }
            if !(self.god_mode && actor.is_none())
                && self.ap < cost
                && !(actor.is_none() && self.ap > 0 && fatigue > 1)
            {
                return Err(format!("Requires {cost} AP ({} available)", self.ap));
            }
        }
        Ok(())
    }
    pub(in crate::content::world) fn spend(&mut self, cost: i32) {
        if self.timed() {
            if cost > 0 && self.party[self.turn].actor.is_some() {
                self.heartbeat_done = false;
            }
            self.ap = self.ap.saturating_sub(cost).max(0)
        }
    }
    pub(in crate::content::world) fn active(&self) -> bool {
        !self.party.is_empty()
    }
    pub(in crate::content::world) fn contains_actor(&self, id: OriginalId) -> bool {
        self.party.iter().any(|p| p.actor == Some(id))
    }
    pub(in crate::content::world) fn opposing_player(&self, id: OriginalId) -> bool {
        self.provoked.contains(&id) || self.party.iter().any(|p| p.actor == Some(id) && !p.ally)
    }
    fn next_turn(&mut self) {
        if !self.timed() {
            return;
        }
        self.turn = (self.turn + 1) % self.party.len();
        if self.turn == 0 {
            self.elapsed_rounds = self.elapsed_rounds.saturating_add(1);
            self.round = self.round.saturating_add(1)
        }
        self.begin_subturn();
    }
    fn begin_subturn(&mut self) {
        self.heartbeat_done = false;
        self.request = None;
        self.object_request = None;
        self.repeat_structure = None;
        self.ap = starting_ap(self.party[self.turn].speed);
        self.log(json!({"event":"turn_started","actor":subject(self.party[self.turn].actor),"round":self.round,"ap":self.ap}));
    }
    fn player_only(&self) -> bool {
        matches!(self.party.as_slice(), [Participant { actor: None, .. }])
    }
    fn add_player(&mut self, speed: i32) {
        self.armed = true;
        self.party.push(Participant {
            entered: true,
            withdrawing: false,
            actor: None,
            ally: true,
            faction: 0,
            speed,
            wait_ms: 0,
        });
        self.turn = 0;
        self.round = 1;
    }
    fn join(
        &mut self,
        id: OriginalId,
        speed: i32,
        ally: bool,
        faction: i32,
        pc_speed: i32,
        initiator: Actor,
    ) {
        let fresh = self.party.is_empty();
        if fresh {
            self.add_player(pc_speed);
        }
        if !self.party.iter().any(|p| p.actor == Some(id)) {
            // Stock sort_combat_list places all NPCs before the player. Insertion
            // must preserve the current actor, including midway through a round.
            let index = self
                .party
                .iter()
                .position(|p| p.actor.is_none())
                .unwrap_or(self.party.len());
            if !fresh && index <= self.turn {
                self.turn += 1;
            }
            self.party.insert(
                index,
                Participant {
                    entered: false,
                    withdrawing: false,
                    actor: Some(id),
                    ally,
                    faction,
                    speed,
                    wait_ms: 350,
                },
            );
        }
        if fresh {
            // CE puts NPCs before the local player in its turn list and gives an
            // opening attacker the active subturn when entering combat.
            self.turn = self
                .party
                .iter()
                .position(|p| p.actor == initiator)
                .unwrap_or(0);
            self.ap = starting_ap(self.party[self.turn].speed);
            self.log(json!({"event":"engaged","initiator":initiator,"target":id}));
        }
    }
}

impl InteractiveWorld {
    /// CE ai_attack filters the selected actor without removing it from
    /// the script's vicinity or affecting other targets in the loop.
    pub(super) fn provoke_actor(&mut self, id: OriginalId) -> Result<(), String> {
        if let Some(key) = self.actor_order(id)
            && let Some((r, tile)) = self.cache.npc(key)
        {
            let t = self.npc_target(key, r, tile)?;
            // Destroyed, off, don't draw, invulnerable, or nigh invulnerable.
            if t.hp < t.maximum && t.object_flags & 0x0040_0103 == 0 && t.critter2 & 0x200 == 0 {
                self.cache.inventory.combat.provoke(id);
            }
        }
        Ok(())
    }

    // CE ai_should_flee, for an independent NPC facing the player's party.
    fn should_flee_player(
        &self,
        packet: u32,
        critter: u32,
        spell: u32,
        npc: &CharacterStatistics,
        player: &CharacterStatistics,
    ) -> bool {
        const NO_FLEE: u32 = 0x0800_0000;
        if critter & NO_FLEE != 0 || spell & 0x0800_0000 != 0 || npc.max_health <= 0 {
            return false;
        }
        let Some(ai) = self.progression_rules().ai_packets.get(&packet) else {
            return false;
        };
        if player.current_health * 100 < i64::from(ai[3]) * player.max_health {
            return false;
        }
        if npc.current_health * 100 / npc.max_health <= i64::from(ai[0]) {
            return true;
        }
        let mut advantage = i64::from(player.level) - i64::from(npc.level);
        let mut followers = 0;
        for id in self
            .cache
            .scripts
            .followers
            .keys()
            .filter(|id| self.cache.scripts.following(id))
        {
            followers += 1;
            // Arcanum.exe 0x4ae0e9 reads the follower handle from the list node.
            if let Ok(key) = self.active_npc(id)
                && let Some((r, _)) = self.cache.npc(key)
                && let Some(proto) = &r.prototype
            {
                let (_, stats) =
                    self.cache
                        .inventory
                        .npc_vitals(r.id, &proto.defaults, &r.instance());
                advantage += i64::from(stats.level);
            }
        }
        followers >= ai[1] || advantage >= i64::from(ai[2])
    }

    pub fn set_difficulty(&mut self, value: crate::content::Difficulty) {
        self.cache.inventory.difficulty = value;
    }
    pub fn combat_mode(&self) -> CombatMode {
        self.cache.inventory.combat.mode
    }

    pub fn set_combat_mode(&mut self, mode: CombatMode) -> bool {
        let previous = self.combat_mode();
        if mode == previous {
            return true;
        }
        if previous.turn_based != mode.turn_based {
            // CE cannot interrupt a priority-four casting goal on the player.
            // Released weapon missiles already own their AP and ammunition.
            if self.ability.casting.is_some()
                || self.cache.inventory.combat.active()
                    && !self.cache.inventory.combat.casts.is_empty()
            {
                self.cache.inventory.combat.message =
                    "Finish the current action before switching combat mode".into();
                return false;
            }
            self.cancel_route_keep_spell();
        }
        let c = &mut self.cache.inventory.combat;
        c.mode = mode;
        if !previous.turn_based && c.timed() {
            // CE combat_turn_based_start begins round one at the head of the
            // initiative list, even when the encounter began in real time.
            c.round = 1;
            c.turn = 0;
            c.begin_subturn();
        } else if !mode.turn_based && c.player_only() {
            c.party.clear();
            c.round = 0;
            c.ap = 0;
            c.movement_due = false;
        }
        c.message = [
            "Real-time combat",
            "Turn-based combat",
            "Fast turn-based combat",
        ][mode.choice()]
        .into();
        if self.cache.player.is_some() {
            self.cache.inventory.start_manual_turn();
        }
        true
    }
    pub fn set_turn_based(&mut self, enabled: bool) {
        self.set_combat_mode(CombatMode {
            turn_based: enabled,
            ..self.combat_mode()
        });
    }

    pub fn toggle_turn_based(&mut self) {
        let mode = self.combat_mode();
        if mode.turn_based || !self.unconscious() {
            self.set_turn_based(!mode.turn_based);
        }
    }

    pub fn combat_report(&self) -> Value {
        let c = &self.cache.inventory.combat;
        json!({"god_mode":c.god_mode,"difficulty":self.cache.inventory.difficulty,"armed":c.armed,"mode":c.mode.name(),"fast_turn_based":c.mode.fast_turn_based,"participants":c.party,"round":c.round,"turn":c.party.get(c.turn).map(|p|subject(p.actor)), "ap":c.ap,"target":c.focus.map(OriginalId::key),"message":c.message,"history":c.history,"casts":c.casts,"poses":c.pose_report(self.cache.effect_time),"projectiles":c.shots,"experience_pools":c.pools})
    }
    pub fn take_elapsed_combat_rounds(&mut self) -> u64 {
        std::mem::take(&mut self.cache.inventory.combat.elapsed_rounds)
    }
    pub fn combat_ap(&self) -> Option<i32> {
        let c = &self.cache.inventory.combat;
        c.timed().then(|| {
            if c.party[c.turn].actor.is_none() {
                c.ap
            } else {
                0
            }
        })
    }
    /// Before initiative starts, the HUD previews the player's opening turn.
    pub fn combat_hud(&self, player_speed: Option<i32>) -> Option<CombatHud> {
        let c = &self.cache.inventory.combat;
        (c.armed && c.mode.turn_based).then(|| match c.party.get(c.turn) {
            None => CombatHud::Ready(starting_ap(player_speed.unwrap_or(5))),
            Some(p) if p.actor.is_none() => CombatHud::PlayerTurn(c.ap),
            Some(_) => CombatHud::Waiting,
        })
    }
    pub fn combat_blocks_travel(&self) -> bool {
        !self.cache.inventory.combat.party.is_empty() || self.unconscious()
    }
    pub fn combat_status(&self) -> String {
        let c = &self.cache.inventory.combat;
        if c.timed() {
            format!(
                "{}  {} AP  {}",
                if c.party[c.turn].actor.is_none() {
                    "Your turn"
                } else {
                    "Enemy turn"
                },
                c.ap,
                c.message
            )
        } else {
            c.message.clone()
        }
    }
    pub fn toggle_combat(&mut self) {
        if self.unconscious() {
            return;
        }
        self.cancel_route_keep_spell();
        let c = &mut self.cache.inventory.combat;
        if c.party.is_empty() || c.player_only() {
            if c.armed {
                c.leave();
            } else {
                c.armed = true;
            }
            self.cache.hover = None;
            c.message = if c.armed {
                "Combat ready"
            } else {
                "Combat ended"
            }
            .into();
            if self.cache.player.is_some() {
                self.cache.inventory.start_manual_turn();
            }
        } else {
            c.message = "You cannot exit combat-mode when under attack".into();
        }
    }
    fn turn_action_pending(&self, actor: Actor) -> bool {
        self.cache
            .inventory
            .combat
            .shots
            .iter()
            .any(|s| s.from == actor)
            || self.cache.inventory.magick.animation_callback_pending()
            || (actor.is_none()
                && (self.ability.casting.is_some()
                    || self.cache.player.as_ref().is_some_and(Player::in_stride)))
    }

    pub fn end_combat_turn(&mut self) -> bool {
        let c = &self.cache.inventory.combat;
        if !c.timed() || c.party[c.turn].actor.is_some() || self.ability.casting.is_some() {
            return false;
        }
        if self.turn_action_pending(None) {
            // Yield the remaining points now. The scheduler hands off after the
            // paid stride, missile impact or spell callback completes.
            self.cache.inventory.combat.ap = 0;
        } else {
            self.cache.inventory.combat.next_turn();
        }
        self.cancel_route_keep_spell();
        true
    }
    pub fn combat_wait(&self, now: Duration) -> Option<Duration> {
        let c = &self.cache.inventory.combat;
        if c.movement_due
            || self.playing()
                && !self.script_state().ending_requested
                && c.fatigue_checked != Some(self.fatigue_stamp())
        {
            return Some(Duration::ZERO);
        }
        let tick = c
            .last_tick
            .map_or(Duration::ZERO, |last| last + Duration::from_millis(80));
        if !c.settled_bodies.is_empty()
            || !c.sounds.is_empty()
            || !c.deaths.is_empty()
            || !c.shots.is_empty()
            || c.request.is_some()
            || c.object_request.is_some()
            || !c.provoked.is_empty()
        {
            return Some(tick.saturating_sub(now));
        }
        if !c.casts.is_empty()
            || self.cache.inventory.magick.animation_callback_pending()
            || !c.falls.is_empty()
            || c.poses.values().any(|p| p.awaiting_frame(now))
        {
            return Some((self.cache.effect_time + Duration::from_millis(40)).saturating_sub(now));
        }
        if self.dialogue.is_some() || self.trade.is_some() {
            return None;
        }
        if !c.party.is_empty() && (!c.timed() || c.party[c.turn].actor.is_some() || c.ap == 0) {
            return Some(tick.saturating_sub(now));
        }
        let repeat_due = c.repeat_structure.map(|_| c.object_ready.max(tick));
        repeat_due
            .into_iter()
            .chain(c.ordinary_due.filter(|_| !c.active()))
            .min()
            .map(|due| due.saturating_sub(now))
    }
    pub fn hover_attack_cursor(&self) -> bool {
        self.cache.hover.is_some_and(|key| self.can_attack(key))
    }

    pub(in crate::content::world) fn can_attack(&self, key: WorldOrder) -> bool {
        self.combat_ready() && self.attack_allowed(key, self.force_attack)
    }

    fn friendly_actor(&self, id: OriginalId) -> bool {
        let inv = &self.cache.inventory;
        self.follower_orders(id).is_some()
            || inv
                .combat
                .party
                .iter()
                .any(|p| p.actor == Some(id) && p.ally)
            || inv.magick.summoned_critter(id, &inv.state)
    }

    fn attack_allowed(&self, key: WorldOrder, forced: bool) -> bool {
        if !self.cache.simulates((key.1.2, key.1.1)) {
            return false;
        }
        let Some(row) = self.cache.raster_index(key).map(|i| &self.cache.ordered[i]) else {
            return false;
        };
        if row.hidden || row.click_through {
            return false;
        }
        if let Some(id) = actor_at(&self.cache, key) {
            let inv = &self.cache.inventory;
            if inv.magick.down(id)
                || inv.magick.destroying(id)
                || (!forced && self.friendly_actor(id))
            {
                return false;
            }
            if let Some((resident, tile)) = self.cache.npc(key) {
                return self.npc_target(key, resident, tile).is_ok_and(|target| {
                    target.object_flags & 0x0040_0003 == 0 && target.hp < target.maximum
                });
            }
            return inv.magick.summoned_critter(id, &inv.state);
        }
        if !forced {
            return false;
        }
        if let Some(s) = self.cache.structure(key) {
            return s.attackable(&self.cache);
        }
        let Some(interaction::Action::Pickup(id)) = self.cache.target(key).map(|t| &t.action)
        else {
            return false;
        };
        let inv = &self.cache.inventory;
        let flags = if let Some(change) = inv.state.changes.get(id) {
            change.item.effective.flags.value()
        } else {
            self.cache.original_mobile(key, *id).and_then(|r| {
                Effective::new(&r.instance(), r.prototype.as_deref())
                    .flags
                    .value()
            })
        };
        flags.is_some_and(|f| f & 0x00c00303 == 0)
    }

    pub(in crate::content::world) fn combat_click(&mut self, key: WorldOrder) -> bool {
        if !self.combat_ready() {
            return false;
        }
        if !self.force_attack
            && self.cache.npc(key).is_some_and(|(r, _)| {
                r.prototype.as_ref().is_some_and(|p| {
                    self.cache
                        .inventory
                        .npc_vitals(r.id, &p.defaults, &r.instance())
                        .0
                        .critter_flags
                        & mobile::SURRENDERED
                        != 0
                })
            })
        {
            return false;
        }
        if !self.force_attack
            && let Some(id) = actor_at(&self.cache, key)
            && self.friendly_actor(id)
            && self.corpse_tile(id).is_none()
        {
            // CE consumes the click on a party member while in combat stance.
            return true;
        }
        self.request_attack(key, self.force_attack)
    }

    pub(in crate::content::world) fn request_attack(
        &mut self,
        key: WorldOrder,
        forced: bool,
    ) -> bool {
        if !self.attack_allowed(key, forced) {
            return false;
        }
        if !self.combat_ready() {
            self.toggle_combat();
        }
        let actor = actor_at(&self.cache, key);
        let c = &mut self.cache.inventory.combat;
        c.request = actor;
        c.object_request = actor.is_none().then_some(key);
        c.repeat_structure = None;
        true
    }
    fn attackable_structure(&self, key: WorldOrder) -> bool {
        self.cache.raster_index(key).is_some()
            && self
                .cache
                .structure(key)
                .is_some_and(|s| s.attackable(&self.cache))
    }
    pub(in crate::content::world) fn corpse_tile(&self, id: OriginalId) -> Option<Tile> {
        let Aim::Object(key) = InventoryReader::subject_aim(self, &Subject::Mobile(id))? else {
            return None;
        };
        if self.cache.inventory.magick.destroying(id)
            || self.cache.inventory.magick.vanish_after_fall(id)
            || self.cache.inventory.magick.has_spawn(id)
        {
            return None;
        }
        if let Some((r, tile)) = self.cache.npc(key) {
            let (_, s) =
                self.cache
                    .inventory
                    .npc_vitals(id, &r.prototype.as_ref()?.defaults, &r.instance());
            return (s.current_health <= 0).then_some(tile);
        }
        self.cache
            .inventory
            .magick
            .down(id)
            .then(|| self.cache.target(key).map(|t| t.tile))
            .flatten()
    }
    pub(in crate::content::world) fn check_actor_inventory(
        &self,
        id: OriginalId,
    ) -> Result<(), String> {
        if self.stealing_from(id) {
            return Err("Use Pick Pocket to transfer an item from this character".into());
        }
        if self.follower_orders(id).is_some() && !self.cache.inventory.magick.down(id) {
            let Some(Aim::Object(key)) = InventoryReader::subject_aim(self, &Subject::Mobile(id))
            else {
                return Err("Follower is outside the active map".into());
            };
            let Some((resident, _)) = self.cache.npc(key) else {
                return Err("Summoned creature cannot exchange equipment".into());
            };
            let defaults = resident
                .prototype
                .as_ref()
                .ok_or("Follower prototype unavailable")?;
            let (actor, _) =
                self.cache
                    .inventory
                    .npc_vitals(id, &defaults.defaults, &resident.instance());
            if actor.critter_flags & (8 | 0x20000000) != 0 || actor.spell_flags & 0x4000 != 0 {
                return Err("Creature cannot exchange equipment".into());
            }
            let tile = self.cache.target(key).ok_or("Missing follower")?.tile;
            let pc = self.cache.player.as_ref().ok_or("Player unavailable")?;
            if !self.unconscious() && reachable(self, pc.tile(), tile, 4) {
                return Ok(());
            }
            return Err("Follower inventory is out of reach".into());
        }
        self.check_corpse(id)
    }
    pub(super) fn check_corpse(&self, id: OriginalId) -> Result<(), String> {
        if self
            .cache
            .inventory
            .combat
            .falling(id, self.cache.effect_time)
        {
            return Err("The creature is still falling".into());
        }
        let tile = self
            .corpse_tile(id)
            .ok_or("Only a dead actor can be looted")?;
        let pc = self
            .cache
            .player
            .as_ref()
            .filter(|p| !p.moving())
            .ok_or("Stand beside the corpse")?;
        if !reachable(self, pc.tile(), tile, 1) || self.unconscious() {
            return Err("Corpse is out of reach".into());
        }
        Ok(())
    }
}

impl InventoryReader {
    pub(in crate::content::world) fn script_knock_down(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        now: Duration,
    ) {
        self.start_fall(w, Some(id), now, false, presentation::FallStart::New);
    }

    pub(in crate::content::world) fn script_kill(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        now: Duration,
    ) -> Result<(), String> {
        let mut target = self.fighter(w, Some(id))?;
        let before = target.hp;
        if before >= target.maximum {
            return Ok(());
        }
        w.cache
            .inventory
            .change_vitals(&mut target, Channel::Normal, 32000 - before);
        w.cache.inventory.magick.set_death_animation(id, 7);
        // SAT_KILL invokes the dying attachment with a null killer.
        if self.dispatch_dying_script(w, id, None) {
            self.downed_pose(w, Some(id), now, true);
        }
        w.cache.inventory.revision += 1;
        Ok(())
    }

    fn fighter(&mut self, w: &InteractiveWorld, id: Actor) -> Result<Target, String> {
        let aim = Self::subject_aim(w, &subject(id)).ok_or("Actor is outside the active map")?;
        let t = self.target(w, aim)?;
        if t.kind != Kind::Actor {
            return Err("Select a living actor".into());
        }
        Ok(t)
    }
    #[cfg(test)]
    pub(in crate::content::world) fn ground_item_impact(
        &mut self,
        w: &mut InteractiveWorld,
        key: WorldOrder,
        amount: i32,
    ) {
        let mut target = self.target(w, Aim::Object(key)).unwrap();
        self.damage_ground_item(w, &mut target, amount, script::Actor::Player)
            .unwrap();
    }

    #[cfg(test)]
    pub(in crate::content::world) fn equipped_weapon_impact(
        &mut self,
        w: &mut InteractiveWorld,
        actor: OriginalId,
    ) -> Value {
        let mut pc = self.fighter(w, None).unwrap();
        let mut target = self.fighter(w, Some(actor)).unwrap();
        let mut weapon = w.cache.inventory.weapon(None, &pc);
        assert!(
            weapon.ammo.is_none(),
            "This fixture requires a melee weapon"
        );
        w.cache
            .inventory
            .commit_attack_fate(&mut weapon, &pc.subject, &target.subject);
        self.resolve_strike(w, &mut pc, &mut target, &weapon, 0)
            .unwrap()
    }
    pub(in crate::content::world) fn engage(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        ally: bool,
        initiator: Actor,
    ) -> Result<OriginalId, String> {
        self.prepare_gear(w, id)?;
        let t = self.fighter(w, Some(id))?;
        if t.hp >= t.maximum {
            return Err("Target is dead".into());
        }
        let speed = t.stats.as_ref().and_then(|s| s.speed).unwrap_or(5);
        let original_faction = t
            .key
            .and_then(|k| w.cache.npc(k))
            .and_then(|(r, _)| {
                r.instance()
                    .field(140)
                    .and_then(FieldValue::scalar)
                    .map(|v| v as i32)
                    .or_else(|| r.prototype.as_ref().map(|p| p.defaults.faction))
            })
            .unwrap_or(0);
        let faction = w
            .cache
            .scripts
            .factions
            .get(&id.key())
            .copied()
            .unwrap_or(original_faction);
        let pc = w.character_statistics().speed.unwrap_or(5);
        w.cache
            .inventory
            .combat
            .join(id, speed, ally, faction, pc, initiator);
        // A hostile entering on its own initiative has acquired the PC.
        // An attacking companion supplies its own identity as the threat.
        Ok(if ally {
            id
        } else {
            self.enter_combat_with(w, id, initiator.filter(|&actor| actor != id))
        })
    }
    fn scan_combat(&mut self, w: &mut InteractiveWorld, now: Duration, at: Tile) {
        let c = &mut w.cache.inventory.combat;
        let context = (
            at,
            w.cache.ordered.len(),
            c.party.len(),
            w.cache.scripts.reputation_revision,
        );
        if now < c.next_scan && !(c.timed() && c.scan_context != Some(context)) {
            return;
        }
        c.next_scan = now + Duration::from_millis(300);
        if c.party.is_empty() && c.scan_context == Some(context) {
            return;
        }
        c.scan_context = Some(context);
        let pc = w.character_statistics();
        if pc.current_health <= 0 {
            return;
        }
        let player_spell = w.player_flags().0;
        let invisible = player_spell & 1 != 0;
        let perception_range = (pc.attributes[5] / 2 + 5).max(10) as u32;
        let mut candidates = Vec::new();
        let actors: Vec<_> = w
            .cache
            .active_actors
            .keys()
            .filter(|key| w.cache.simulates((key.1.2, key.1.1)))
            .copied()
            .collect();
        for key in actors {
            let Some((r, tile)) = w.cache.npc(key) else {
                continue;
            };
            let id = r.id;
            if distance(at, tile) > perception_range && !w.cache.scripts.following(&id.key())
                || w.cache
                    .inventory
                    .combat
                    .party
                    .iter()
                    .any(|p| p.actor == Some(id))
            {
                continue;
            }
            let Some(d) = r.prototype.as_ref().map(|p| &p.defaults) else {
                continue;
            };
            let o = r.instance();
            let (character, s) = w.cache.inventory.npc_vitals(id, d, &o);
            let spell = character.spell_flags;
            if character.critter_flags & mobile::SURRENDERED != 0 && s.current_health > 0 {
                continue;
            }
            let ally = spell & 0x08000000 != 0 || w.cache.scripts.following(&id.key());
            if s.current_health <= 0 {
                // A placed flat corpse already supplies its exact ART pose and frame.
                if o.appearance().flags.or(d.appearance.flags).unwrap_or(0) & 4 == 0 {
                    candidates.push((id, false, true));
                }
                continue;
            }
            // CE skips a stoned actor's AI update and excludes stoned critters as KOS targets.
            if spell & mobile::OSF_STONED != 0 || !ally && player_spell & mobile::OSF_STONED != 0 {
                continue;
            }
            let faction = o
                .field(140)
                .and_then(FieldValue::scalar)
                .map_or(d.faction, |n| n as i32);
            let faction = w
                .cache
                .scripts
                .factions
                .get(&id.key())
                .copied()
                .unwrap_or(faction);
            let social = npc::NpcReaction::new(&o, d, character.critter_flags, spell, &s);
            let protects = faction != 0
                && !social.same_faction(w)
                && w.cache
                    .inventory
                    .combat
                    .party
                    .iter()
                    .any(|p| !p.ally && p.faction == faction);
            let check_kos = !ally && !protects && o.will_kos(Some(d)).is_some();
            let hostile = |w: &InteractiveWorld| {
                !ally
                    && (protects
                        || social.hostile(
                            w,
                            &w.cache.scripts,
                            &pc,
                            social.score(w, &pc, &id.key()),
                        ))
            };
            if !ally
                && ((!check_kos && !hostile(w))
                    || spell & 0x00800000 != 0
                    || invisible && spell & 0x200 == 0
                    || distance(at, tile) > s.attributes[5].max(1) as u32
                    || !reachable(w, at, tile, perception_range))
            {
                continue;
            }
            // Seeing a faction member in danger does not always recruit an
            // attacker. A fleeing bystander keeps any authored escape order.
            if protects
                && !ally
                && w.should_flee_player(
                    o.field(130)
                        .and_then(FieldValue::scalar)
                        .unwrap_or(d.ai_packet),
                    character.critter_flags,
                    spell,
                    &s,
                    &pc,
                )
            {
                continue;
            }
            if check_kos
                && !self.dispatch_actor_event(
                    w,
                    id,
                    Some(Subject::Player),
                    crate::content::script::Event::WillKos,
                )
            {
                continue;
            }
            let combat = &w.cache.inventory.combat;
            if hostile(w) || ally && combat.active() && !combat.player_only() {
                candidates.push((id, ally, false))
            }
        }
        for (id, ally, dead) in candidates {
            if dead {
                self.downed_pose(w, Some(id), now, true);
                continue;
            }
            if let Err(e) = self.engage(w, id, ally, Some(id)) {
                w.cache.inventory.combat.message = e
            }
        }
        if w.cache.inventory.combat.active() && !w.cache.inventory.combat.player_only() {
            for id in w
                .cache
                .inventory
                .magick
                .combat_summons(&w.cache.inventory.state, &w.map, at)
            {
                if !w
                    .cache
                    .inventory
                    .combat
                    .party
                    .iter()
                    .any(|p| p.actor == Some(id))
                {
                    let _ = self.engage(w, id, true, None);
                }
            }
        }
    }
    pub fn tick_combat(&mut self, w: &mut InteractiveWorld, now: Duration) -> bool {
        if w.script_state().ending_requested {
            return false;
        }
        for (key, f) in &mut w.cache.scripts.followers {
            if let Ok(id) = parse_id(key) {
                f.dead = w.cache.inventory.magick.down(id);
            }
        }
        self.advance_followers(w);
        let mut changed = self.advance_follower_casts(w, now);
        changed |= self.sync_fatigue_poses(w, now);
        changed |= self.tick_combat_once(w, now);
        // CE's AGbeginAnimMove finishes the affordable path before presentation.
        // Re-enter the ordinary scheduler at the same instant after each paid NPC
        // step, so occupancy, target selection and AP are checked at every tile.
        while !w.script_state().ending_requested
            && w.cache.inventory.combat.movement_due
            && !w.cache.inventory.combat.instant_movement(None)
            && w.cache.inventory.combat.ap > 0
        {
            changed |= self.tick_combat_once(w, now);
        }
        changed | self.sync_fatigue_poses(w, now)
    }

    pub fn continue_fast_player_route(&mut self, w: &mut InteractiveWorld, now: Duration) -> bool {
        let c = &w.cache.inventory.combat;
        if w.transition.is_some() || !c.movement_due || !c.instant_movement(None) || c.ap == 0 {
            return false;
        }
        self.tick_combat(w, now);
        w.cache.inventory.combat.instant_movement(None)
            && w.cache
                .player
                .as_ref()
                .is_some_and(Player::has_planned_steps)
    }

    /// Resolve poses queued by sector activation before drawing or picking. The
    /// stream can become ready between combat ticks, including on a paused turn.
    /// Leave new lethal hits to combat and never restart a saved fall.
    pub fn restore_corpse_poses(&mut self, w: &mut InteractiveWorld, now: Duration) -> bool {
        let mut restored = false;
        for (id, progress) in std::mem::take(&mut w.cache.inventory.combat.fall_progress) {
            if Self::subject_aim(w, &Subject::Mobile(id)).is_some() {
                self.start_fall(
                    w,
                    Some(id),
                    now,
                    true,
                    presentation::FallStart::Resume(Duration::from_millis(progress)),
                );
                restored = true;
            } else {
                w.cache.inventory.combat.fall_progress.push((id, progress))
            }
        }
        for id in std::mem::take(&mut w.cache.inventory.combat.settled_bodies) {
            if w.cache.inventory.flat_corpse(id, now) {
                self.downed_pose(w, Some(id), now, true);
                restored = true;
            }
        }
        restored
    }

    fn tick_combat_once(&mut self, w: &mut InteractiveWorld, now: Duration) -> bool {
        let mut ready = Vec::new();
        w.cache.inventory.combat.sounds.retain(|(due, s, f)| {
            if *due <= now {
                ready.push((*s, *f));
                false
            } else {
                true
            }
        });
        for (s, f) in ready {
            w.queue_sound(SoundEvent::EffectVariant {
                preferred: s,
                fallback: f,
            });
        }
        let redraw_motion = w
            .cache
            .inventory
            .combat
            .poses
            .values()
            .any(|p| p.needs_redraw(w.cache.inventory.combat.last_tick, now));
        let previous = w.cache.inventory.combat.last_tick;
        let movement_due = std::mem::take(&mut w.cache.inventory.combat.movement_due);
        if !movement_due
            && previous.is_some_and(|n| now.saturating_sub(n) < Duration::from_millis(60))
            && w.cache.inventory.combat.object_request.is_none()
            && w.cache.inventory.combat.request.is_none()
            && w.cache.inventory.combat.provoked.is_empty()
        {
            return redraw_motion;
        }
        let Some(pc) = w.cache.player.as_ref() else {
            return false;
        };
        let at = pc.tile();
        w.restore_unconcealment(now);
        for id in std::mem::take(&mut w.cache.inventory.combat.provoked) {
            if w.conversation().is_some_and(|c| c.target == id.key()) {
                w.close_dialogue("combat");
            }
            match self.engage(w, id, false, Some(id)) {
                Ok(actor) => {
                    if let Some(p) = w
                        .cache
                        .inventory
                        .combat
                        .party
                        .iter_mut()
                        .find(|p| p.actor == Some(actor))
                    {
                        p.ally = false;
                    }
                }
                Err(e) => w.cache.inventory.combat.message = e,
            }
        }
        self.run_dying_scripts(w);
        if w.script_state().ending_requested {
            return true;
        }
        let mut settled = false;
        for p in w.cache.inventory.combat.poses.values_mut() {
            settled |= p.settle(now)
        }
        if settled {
            w.cache.activate(&w.cache.active.clone());
        }
        let restored = self.restore_corpse_poses(w, now);
        let falls = std::mem::take(&mut w.cache.inventory.combat.falls);
        for id in falls {
            self.start_fall(w, Some(id), now, true, presentation::FallStart::New);
        }
        let cleanup = self.finish_bodies(w, now) || settled || restored;
        if w.dialogue.is_some() || w.trade.is_some() {
            w.cache.inventory.combat.last_tick = Some(now);
            return redraw_motion || cleanup;
        }
        let orders: Vec<_> = w
            .cache
            .scripts
            .followers
            .iter()
            .filter(|(_, f)| !f.waiting && !f.dead)
            .filter_map(|(key, f)| Some((parse_id(key).ok()?, f.orders.attack?)))
            .chain(
                w.cache
                    .inventory
                    .magick
                    .controlled_orders()
                    .filter_map(|(id, o)| Some((id, o.attack?))),
            )
            .collect();
        for (actor, foe) in orders {
            if w.cache.inventory.magick.down(foe)
                || Self::subject_aim(w, &Subject::Mobile(foe)).is_none()
            {
                w.follower_orders_mut(actor).unwrap().attack = None;
            } else if !w
                .cache
                .inventory
                .combat
                .party
                .iter()
                .any(|p| p.actor == Some(foe))
            {
                let _ = self.engage(w, foe, false, Some(actor));
                let _ = self.engage(w, actor, true, Some(actor));
            }
        }
        self.scan_combat(w, now, at);
        let c = &mut w.cache.inventory.combat;
        let dt = c.last_tick.replace(now).map_or(0, |last| {
            now.saturating_sub(last).as_millis().min(u64::MAX as u128) as u64
        });
        for p in &mut c.party {
            p.wait_ms = p.wait_ms.saturating_sub(dt)
        }
        c.poses.retain(|actor, p| {
            if p.dead() {
                return actor.is_none_or(|id| {
                    !w.cache.inventory.magick.revived_or_decayed(id)
                        && (id.kind != u16::MAX || w.cache.inventory.magick.owns_spawn(&w.map, id))
                });
            }
            p.hold() || p.animating(now) || p.adjoining_step(now)
        });
        let request = c.request.take();
        let impact = self.advance_shots(w, dt, now);
        if w.script_state().ending_requested {
            return true;
        }
        let c = &mut w.cache.inventory.combat;
        let mut object_request = c.object_request.take();
        // CE sub_429760 only repeats in real time. Recheck after missile
        // impact, which may have busted the object or removed it entirely.
        if c.timed() || !c.armed {
            c.repeat_structure = None;
        } else if now >= c.object_ready
            && let Some(key) = c.repeat_structure.take()
        {
            object_request = Some(key).filter(|&k| w.attackable_structure(k));
        }
        // CE keeps the active attack goal through the swing. Consume repeat
        // orders here so they neither restart the pose nor fire on a later tick.
        let c = &w.cache.inventory.combat;
        let attempted = if c.timed() && c.player_striking(now) {
            Ok(())
        } else if let Some(key) = object_request {
            self.act_target(w, None, None, Some(key), now)
        } else if let Some(id) = request {
            self.order_attack(w, id, now)
        } else {
            Ok(())
        };
        if let Err(e) = attempted {
            let c = &mut w.cache.inventory.combat;
            c.focus = None;
            c.message = e.clone();
            c.log(json!({"event":"rejected","reason":e}));
        }
        if w.script_state().ending_requested {
            return true;
        }
        if w.combat_ap().is_some() && w.cache.inventory.combat.indicator.is_none() {
            let loaded = presentation::Indicator::load(&mut self.vfs, &mut self.frames);
            if let Err(reason) = &loaded {
                w.cache
                    .inventory
                    .combat
                    .log(json!({"event":"combat_indicator_unavailable","reason":reason}));
            }
            w.cache.inventory.combat.indicator = Some(loaded);
        }
        let c = &w.cache.inventory.combat;
        if c.party.is_empty() {
            if w.character_statistics().current_health <= 0 {
                self.downed_pose(w, None, now, true)
            }
            let moved = self.ordinary_movement(w, now, at);
            return redraw_motion
                || cleanup
                || moved
                || impact
                || request.is_some()
                || object_request.is_some();
        }
        // Turn-based combat suspends ordinary animation goals. In real time
        // a scripted noncombatant can still move while others fight.
        let moved = !c.timed()
            && !w.cache.scripts.walk_targets.is_empty()
            && self.ordinary_movement(w, now, at);
        let c = &w.cache.inventory.combat;
        let was_turn = (c.round, c.turn, c.party.len());
        let manual_turn = c.player_only();
        let old_revision = w.cache.inventory.revision;
        let mut acted = false;
        let order = c.party.iter().map(|p| p.actor).collect::<Vec<_>>();
        for actor in order {
            let Ok(t) = self.fighter(w, actor) else {
                self.remove_fighter(w, actor);
                continue;
            };
            if t.hp >= t.maximum {
                self.downed_pose(w, actor, now, true);
                if actor.is_none() {
                    w.cancel_player_route();
                    w.cache.inventory.combat.leave();
                    w.cache.inventory.combat.message = "You have died".into();
                    return true;
                }
                w.cache.activate(&w.cache.active.clone());
                self.remove_fighter(w, actor);
                continue;
            }
            if let Some(p) = w
                .cache
                .inventory
                .combat
                .party
                .iter_mut()
                .find(|p| p.actor == actor)
            {
                p.speed = t.stats.as_ref().and_then(|s| s.speed).unwrap_or(5);
                if let Some(faction) = actor.and_then(|id| w.cache.scripts.factions.get(&id.key()))
                {
                    p.faction = *faction;
                }
                if p.ally
                    && actor.is_some_and(|id| id.kind == 2 && !w.cache.scripts.following(&id.key()))
                    && t.spell & 0x08000000 == 0
                {
                    self.remove_fighter(w, actor);
                    continue;
                }
            }
            let c = &mut w.cache.inventory.combat;
            if c.timed() && c.party[c.turn].actor == actor && t.stunned() {
                // The turn is lost even if its decrement finishes the goal.
                c.next_turn();
                w.skip_stunned_turn(&t.subject);
                continue;
            }
            if let Some(id) = actor
                && c.timed()
                && c.party[c.turn].actor == actor
                && !c.heartbeat_done
            {
                if !t.unable()
                    && (c.party[c.turn].wait_ms > 0
                        || c.unconcealing(actor, now)
                        || c.casting(actor)
                        || w.turn_action_pending(actor))
                {
                    continue;
                }
                let c = &mut w.cache.inventory.combat;
                c.heartbeat_done = true;
                if !self.turn_heartbeat(w, id, now) {
                    let c = &mut w.cache.inventory.combat;
                    if c.timed() && c.party[c.turn].actor == actor {
                        c.next_turn();
                    }
                    continue;
                }
                if w.actor_order(id).is_none()
                    || w.cache.inventory.magick.down(id)
                    || w.script_state().ending_requested
                {
                    return true;
                }
            }
            let unable = t.unable();
            let c = &w.cache.inventory.combat;
            if c.timed() && c.party[c.turn].actor != actor {
                continue;
            }
            if c.getting_up(actor, now) || c.unconcealing(actor, now) || c.casting(actor) && !unable
            {
                continue;
            }
            if (c.timed() && w.turn_action_pending(actor)
                || actor.is_none() && w.ability.casting.is_some())
                && !unable
            {
                continue;
            }
            if c.timed() && (c.ap <= 0 || unable) {
                w.cache.inventory.combat.next_turn();
                continue;
            }
            let Some(id) = actor else { continue };
            if distance(at, t.tile) > 24 && !w.cache.scripts.following(&id.key()) {
                self.remove_fighter(w, actor);
                continue;
            }
            let member = c.party.iter().find(|p| p.actor == actor).unwrap();
            if member.wait_ms > 0 || unable {
                continue;
            }
            let ally = member.ally || t.spell & 0x08000000 != 0;
            let entered = member.entered;
            let command = w.follower_orders(id);
            if let Some(goal) = command.and_then(|f| f.destination) {
                if goal != t.tile
                    && !prevents_movement(t.spell)
                    && let Some((dir, to)) = combat_step(w, &t, goal, false)
                {
                    let result = w
                        .cache
                        .inventory
                        .combat
                        .check(actor, 2, t.stats.as_ref().map_or(0, |s| s.current_fatigue))
                        .and_then(|()| self.walk_combat_step(w, &t, id, (dir, to), now, 2));
                    if result.is_err() && w.cache.inventory.combat.timed() {
                        w.cache.inventory.combat.next_turn();
                    }
                    acted = true;
                    continue;
                }
                w.follower_orders_mut(id).unwrap().destination = None;
            }
            let command = w.follower_orders(id);
            let c = &w.cache.inventory.combat;
            let preferred = command.and_then(|f| f.attack);
            if command.is_some_and(|f| f.back_off) {
                if c.timed() {
                    w.cache.inventory.combat.next_turn();
                }
                continue;
            }
            let target = c
                .party
                .iter()
                .filter(|p| {
                    let other_ally = p.ally
                        || w.cache.inventory.magick.flags(&subject(p.actor)).0 & 0x08000000 != 0;
                    other_ally != ally && p.actor != actor
                })
                .filter_map(|p| {
                    let tile = match p.actor {
                        None => at,
                        Some(id) => match Self::subject_aim(w, &Subject::Mobile(id))? {
                            Aim::Object(k) => w.cache.target(k)?.tile,
                            _ => return None,
                        },
                    };
                    Some((distance(t.tile, tile), p.actor))
                })
                .min_by_key(|v| (preferred.is_some() && preferred != v.1, v.0))
                .map(|v| v.1);
            if !entered
                && let Some(victim) = target
                && self.enter_combat_with(w, id, victim) != id
            {
                return true;
            }
            acted = true;
            if !ally && target == Some(None) && self.surrender_to_player(w, id, &t) {
                continue;
            }
            let result = target
                .ok_or_else(|| "No hostile target".to_owned())
                .and_then(|victim| self.act(w, actor, victim, now));
            if w.script_state().ending_requested {
                return true;
            }
            if let Err(e) = result {
                let c = &mut w.cache.inventory.combat;
                if c.timed() {
                    c.next_turn()
                }
                if let Some(p) = c.party.iter_mut().find(|p| p.actor == actor) {
                    p.wait_ms = 800
                }
                if target.is_some() {
                    c.log(json!({"event":"ai_wait","actor":id,"reason":e}));
                }
            }
        }
        let c = &mut w.cache.inventory.combat;
        if !manual_turn
            && !c.party.iter().any(|p| {
                p.actor.is_some()
                    && !p.ally
                    && w.cache.inventory.magick.flags(&subject(p.actor)).0 & 0x08000000 == 0
            })
        {
            c.leave();
            c.message = "Combat ended".into();
        }
        redraw_motion
            || cleanup
            || moved
            || impact
            || request.is_some()
            || acted
            || old_revision != w.cache.inventory.revision
            || (c.round, c.turn, c.party.len()) != was_turn
    }
    fn remove_fighter(&self, w: &mut InteractiveWorld, id: Actor) {
        let c = &mut w.cache.inventory.combat;
        if let Some(i) = c.party.iter().position(|p| p.actor == id) {
            c.party.remove(i);
            if c.focus == id {
                c.focus = None;
                c.request = None
            }
            if i < c.turn {
                c.turn -= 1
            } else if i == c.turn && !c.party.is_empty() {
                c.turn %= c.party.len();
                c.heartbeat_done = false;
                c.ap = starting_ap(c.party[c.turn].speed)
            }
        }
    }

    fn enter_combat_with(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        threat: Actor,
    ) -> OriginalId {
        let party = &mut w.cache.inventory.combat.party;
        let Some(slot) = party.iter().position(|p| p.actor == Some(id)) else {
            return id;
        };
        if std::mem::replace(&mut party[slot].entered, true) {
            return id;
        }
        if w.actor_order(id).and_then(|key| w.cache.npc(key)).is_some() {
            self.dispatch_actor_event(
                w,
                id,
                Some(subject(threat)),
                crate::content::script::Event::EnterCombat,
            );
        }
        // A prototype replacement takes over the same initiative slot.
        w.cache.inventory.combat.party[slot].actor.unwrap_or(id)
    }
    fn order_attack(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        now: Duration,
    ) -> Result<(), String> {
        let t = self.fighter(w, Some(id))?;
        if t.hp >= t.maximum {
            return Err("Target is dead".into());
        }
        self.act(w, None, Some(id), now)
    }
    fn act(
        &mut self,
        w: &mut InteractiveWorld,
        source: Actor,
        victim: Actor,
        now: Duration,
    ) -> Result<(), String> {
        self.act_target(w, source, victim, None, now)
    }

    fn act_target(
        &mut self,
        w: &mut InteractiveWorld,
        source: Actor,
        victim: Actor,
        object: Option<WorldOrder>,
        now: Duration,
    ) -> Result<(), String> {
        let mut attacker = self.fighter(w, source)?;
        let mut target = if let Some(key) = object {
            let t = self.target(w, Aim::Object(key))?;
            if !w.attackable_structure(key) && t.kind != Kind::Item {
                return Err("Invalid structural target".into());
            }
            t
        } else {
            self.fighter(w, victim)?
        };
        if (target.kind == Kind::Actor && target.hp >= target.maximum)
            || target.object_flags & 0x00400003 != 0
        {
            return Err("Target is unavailable".into());
        }
        if attacker.unable() {
            return Err("Attacker is incapacitated".into());
        }
        if w.unconceal_for_action(&attacker, now)? {
            return Ok(());
        }
        if let Some(id) = source
            && object.is_none()
            && self.npc_cast(
                w,
                id,
                Some(victim.map_or(Subject::Player, Subject::Mobile)),
                w.follower_orders(id).is_some(),
                now,
            )
        {
            self.delay(w, source, 800);
            return Ok(());
        }
        let mut weapon = w.cache.inventory.weapon(source, &attacker);
        if source.is_some_and(|id| w.cache.scripts.following(&id.key()))
            && weapon.ammo.is_some()
            && self.ammo_plan(w, source, &weapon).is_err()
        {
            weapon = w.cache.inventory.weapon_stats(source, &attacker, None);
        }
        let c = &w.cache.inventory.combat;
        let fatigue = attacker.stats.as_ref().unwrap().current_fatigue;
        c.check(source, 1, fatigue)?;
        if (c.party.iter().any(|p| p.actor == source && p.wait_ms > 0)
            || object.is_some() && now < c.object_ready)
            && !c.timed()
        {
            if source.is_none() {
                w.cache.inventory.combat.object_request = object;
                w.cache.inventory.combat.request = victim;
            }
            return Ok(());
        }
        if let Some(id) = source
            && w.cache.scripts.following(&id.key())
            && let Some(step) = self.follower_withdrawal(w, id, &attacker, target.tile)
        {
            w.cache.inventory.combat.check(source, 2, fatigue)?;
            self.walk_combat_step(w, &attacker, id, step, now, 2)?;
            return Ok(());
        }
        let c = &w.cache.inventory.combat;
        let flee = source.is_some() && attacker.critter & 0x10 != 0;
        let approach = flee || !attack_reachable(w, attacker.tile, &target, weapon.range);
        let cost = if approach {
            if source.is_some() { 2 } else { 1 }
        } else {
            weapon.cost
        };
        c.check(source, cost, fatigue)?;
        let ammo = self.ammo_plan(w, source, &weapon)?;
        let direction = if approach {
            if prevents_movement(attacker.spell) {
                return Err("Entangle prevents movement".into());
            }
            Some(
                combat_step(w, &attacker, target.tile, flee)
                    .ok_or("No reachable attack position")?,
            )
        } else {
            None
        };
        if source.is_none() && object.is_none() {
            let id = victim.ok_or("Select an opponent")?;
            let member = w
                .cache
                .inventory
                .combat
                .party
                .iter()
                .find(|p| p.actor == victim);
            if member.is_none_or(|p| !p.entered) {
                let active = if member.is_some() {
                    self.enter_combat_with(w, id, None)
                } else {
                    self.engage(w, id, false, None)?
                };
                if active != id {
                    // This attack targeted the now-destroyed original object.
                    w.cache.inventory.combat.focus = Some(active);
                    return Ok(());
                }
                target = self.fighter(w, victim)?;
            }
            w.cache.inventory.combat.focus = victim;
            w.cache.inventory.combat.check(source, cost, fatigue)?;
        }
        if let Some((dir, to)) = direction {
            if let Some(id) = source {
                self.walk_combat_step(w, &attacker, id, (dir, to), now, cost)?;
            } else {
                let p = w.cache.player.as_mut().unwrap();
                if !p.moving() {
                    p.follow_route([dir].into(), true);
                }
                w.cache.inventory.combat.object_request = object;
                w.cache.inventory.combat.request = victim;
            }
            if source.is_none() {
                self.delay(w, source, 220);
            }
            return Ok(());
        }
        if source.is_none() && w.cache.player.as_ref().is_some_and(Player::moving) {
            w.cache.inventory.combat.object_request = object;
            w.cache.inventory.combat.request = victim;
            return Ok(());
        }
        let facing = npc::facing(attacker.tile, target.tile).unwrap_or(4);
        if source.is_none() {
            w.cache.player.as_mut().unwrap().set_facing(facing)
        }
        self.strike_pose(w, source, weapon.art, facing, now);
        let wait = 3000 * cost as u64
            / attacker
                .stats
                .as_ref()
                .and_then(|s| s.speed)
                .unwrap_or(8)
                .max(1) as u64;
        let inv = &mut w.cache.inventory;
        inv.pay_combat_ap(source, cost);
        let ammo_used = inv.consume_ammo(ammo);
        inv.commit_attack_fate(&mut weapon, &attacker.subject, &target.subject);
        if weapon.missile.is_some() && weapon.range > 1 {
            self.release(w, &attacker, &target, weapon, ammo_used, now);
        } else {
            let event = self.resolve_strike(w, &mut attacker, &mut target, &weapon, ammo_used)?;
            self.attack_feedback(w, &attacker, &target, &weapon, event, now);
        }
        if object.is_some() {
            w.cache.inventory.combat.object_ready = now + Duration::from_millis(wait);
            if !w.cache.inventory.combat.timed()
                && attacker.critter & 0x10000000 == 0
                && attacker.critter2 & 0x4 == 0
            {
                w.cache.inventory.combat.repeat_structure =
                    object.filter(|&k| w.attackable_structure(k));
            }
        }
        self.delay(w, source, wait);
        Ok(())
    }
    fn walk_combat_step(
        &mut self,
        w: &mut InteractiveWorld,
        attacker: &Target,
        id: OriginalId,
        (dir, to): (u8, Tile),
        now: Duration,
        cost: i32,
    ) -> Result<(), String> {
        if w.unconceal_for_action(attacker, now)? {
            return Ok(());
        }
        let duration = self.walk_actor(w, attacker, id, dir, to, now)?;
        if let Some(p) = w
            .cache
            .inventory
            .combat
            .party
            .iter_mut()
            .find(|p| p.actor == Some(id))
        {
            p.wait_ms = duration.as_millis().min(u128::from(u64::MAX)) as u64;
        }
        w.cache
            .inventory
            .pay_movement_ap(Some(id), attacker.tile, to, cost);
        Ok(())
    }
    fn delay(&self, w: &mut InteractiveWorld, actor: Actor, ms: u64) {
        let c = &mut w.cache.inventory.combat;
        let turn = c.timed();
        if let Some(p) = c.party.iter_mut().find(|p| p.actor == actor) {
            p.wait_ms = if turn { 240 } else { ms }
        }
    }
}

fn actor_can_jump_window(w: &InteractiveWorld, actor: &Target) -> bool {
    let Some(key) = actor.key else {
        return w.cache.player_can_jump_window();
    };
    let art = w
        .cache
        .raster_index(key)
        .and_then(|i| w.cache.ordered[i].actor_art)
        .or_else(|| w.cache.npc(key)?.0.current_art.value());
    art.is_some_and(|art| collision::can_jump_window(art, actor.spell))
}

fn combat_step(w: &InteractiveWorld, actor: &Target, dest: Tile, flee: bool) -> Option<(u8, Tile)> {
    let from = actor.tile;
    let can_jump = actor_can_jump_window(w, actor);
    let mover = match actor.subject {
        Subject::Player => None,
        Subject::Mobile(id) => Some(id),
        _ => return None,
    };
    let movement = w.cache.movement_cells(mover, can_jump);
    let cell = |tile| movement.cell(tile, Some(dest));
    if flee {
        return (0..8)
            .filter_map(|d| Some((d, collision::step(from, d, cell)?)))
            .filter(|(_, t)| collision::can_stand(movement.cell(*t, Some(*t))))
            .filter(|(_, t)| distance(*t, dest) > distance(from, dest))
            .max_by_key(|(_, t)| distance(*t, dest));
    }
    approach_step(from, dest, cell)
}

fn approach_step(
    from: Tile,
    dest: Tile,
    cell: impl Fn(Tile) -> Option<collision::Cell> + Copy,
) -> Option<(u8, Tile)> {
    // A separated follower's intermediate goal can lie beyond the loaded sectors.
    // No legal final edge exists until collision data for that tile arrives.
    cell(dest)?;
    // Plan up to the actor using interaction reach on the final edge. The actor
    // still occupies its tile during movement and diagonal corner checks.
    let route = path::find_with(from, dest, |tile, dir| {
        let (dx, dy) = collision::DIRECTIONS[usize::from(dir)];
        let next = (
            tile.0.checked_add_signed(dx)?,
            tile.1.checked_add_signed(dy)?,
        );
        if next == dest && collision::can_reach_container(tile, dest, cell) {
            return Some((dest, 0));
        }
        collision::step(tile, dir, cell).map(|t| (t, 0))
    })?;
    let dir = *route.front()?;
    Some((dir, collision::step(from, dir, cell)?))
}
impl Target {
    fn exhausted(&self) -> bool {
        self.critter & 4 == 0 && self.stats.as_ref().is_some_and(|s| s.current_fatigue <= 0)
    }

    pub(super) fn unable(&self) -> bool {
        self.hp >= self.maximum
            || self.critter & 0x60 != 0
            || self.spell & mobile::OSF_STONED != 0
            || self.exhausted()
    }
}

impl Session {
    pub(in crate::content::world) fn pay_movement_ap(
        &mut self,
        actor: Actor,
        from: Tile,
        to: Tile,
        cost: i32,
    ) {
        if self.combat.timed() {
            let spent = self.pay_combat_ap(actor, cost);
            let instant = self.combat.instant_movement(actor);
            self.combat.movement_due = instant;
            self.combat.log(json!({"event":"move","actor":subject(actor),"from":from,"to":to,"cost":cost,"ap_spent":spent,"ap":self.combat.ap,"instant":instant}));
        }
    }

    pub(in crate::content::world) fn pay_combat_ap(&mut self, actor: Actor, cost: i32) -> i32 {
        if self.combat.god_mode && actor.is_none() {
            return 0;
        }
        if self.combat.timed() && actor.is_none() && self.combat.ap < cost {
            self.character.fatigue_damage = self.character.fatigue_damage.saturating_add(2);
            self.character
                .recover_at
                .get_or_insert(self.game_second.saturating_add(80));
        }
        let before = self.combat.ap;
        self.combat.spend(cost);
        before - self.combat.ap
    }
    pub(super) fn note_death(&mut self, target: &Target, change: HealthTransition, source: Actor) {
        if change.died()
            && let Subject::Mobile(id) = target.subject
            && (id.kind == 2 || id.kind == u16::MAX && !self.magick.has_spawn(id))
        {
            self.combat.deaths.push((id, source));
        }
    }
    fn record_attack(&mut self, event: Value) {
        self.combat.message = format!(
            "{} · {} HP damage",
            event["outcome"].as_str().unwrap_or("Attack"),
            if event["outcome"] == "Critical failure" {
                &event["attacker_health_damage"]
            } else {
                &event["health_damage"]
            }
        );
        self.combat.log(event);
        self.revision += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entangle_blocks_movement_without_incapacitating_the_attacker() {
        let mut pc = Target::new(Subject::Player, (10, 10), None, Kind::Actor);
        pc.maximum = 10;
        let (_, flag) = crate::content::magick::flag("osf_entangled").unwrap();
        pc.spell |= flag;
        assert!(prevents_movement(pc.spell));
        assert!(!pc.unable());
        pc.spell &= !flag;
        assert!(!prevents_movement(pc.spell));
    }

    #[test]
    #[ignore = "requires installed campaign actors, directional ART and fatigue potions"]
    fn installed_m143_turn_owner_route_and_insufficient_potion() {
        let tile = (90226, 84154);
        let (mut w, mut r) = npc::tests::campaign_at(tile, None);
        let foe = npc::tests::actors(&w, crate::content::script::Event::Dialogue, 1040)[0];
        let grant = w
            .grant_items(
                &mut r.vfs,
                crate::prototype::SerializedPrototypeId(10155),
                3,
            )
            .unwrap();
        let potion = grant["items"][0].as_str().unwrap();
        let other = grant["items"][1].as_str().unwrap();
        w.walk_to_tile((tile.0 + 2, tile.1), false).unwrap();
        w.advance_player(Duration::ZERO, None);
        let player = w.cache.player.as_ref().unwrap();
        assert!(player.in_stride() && player.has_planned_steps());
        let mut pc = r.fighter(&w, None).unwrap();
        let deficit = pc.stats.as_ref().unwrap().current_fatigue as i32 + 200;
        w.cache
            .inventory
            .change_vitals(&mut pc, Channel::Fatigue, deficit);
        // Even a movement update arriving before the scheduler cannot finish the stride.
        w.advance_player(Duration::from_secs(2), None);
        assert_eq!(w.player_map_position().unwrap().0, tile);
        assert!(!w.player_moving());
        r.tick_combat(&mut w, Duration::ZERO);
        r.use_backpack_item(&mut w, potion, true).unwrap();
        assert!((-199..=0).contains(&w.fatigue().0));
        assert!(w.unconscious());
        assert!(r.use_backpack_item(&mut w, potion, true).is_err());
        assert!(w.cache.inventory.combat.poses[&None].hold());

        // The original potion can fizzle on a highly technological character.
        // Its own Use script spends the dose without changing either vital.
        let fizzled = grant["items"][2].as_str().unwrap();
        let original_aptitude = w.cache.inventory.character.sector_aptitude;
        w.cache.inventory.character.sector_aptitude = -100;
        let before = w.fatigue();
        assert!(w.character_statistics().aptitude <= -50);
        r.use_backpack_item(&mut w, fizzled, true).unwrap();
        assert_eq!(w.fatigue(), before);
        assert!(w.unconscious());
        assert!(r.use_backpack_item(&mut w, fizzled, true).is_err());
        w.cache.inventory.character.sector_aptitude = original_aptitude;

        let mut pc = r.fighter(&w, None).unwrap();
        w.cache
            .inventory
            .change_vitals(&mut pc, Channel::Fatigue, -i32::MAX);
        r.tick_combat(&mut w, Duration::from_secs(3));
        r.tick_combat(&mut w, Duration::from_secs(5));
        assert!(!w.unconscious());
        w.set_turn_based(true);
        r.engage(&mut w, foe, false, None).unwrap();
        let owner = |w: &InteractiveWorld| {
            let c = &w.cache.inventory.combat;
            c.party[c.turn].actor
        };
        assert_eq!(owner(&w), None);
        let mut pc = r.fighter(&w, None).unwrap();
        let fatigue = pc.stats.as_ref().unwrap().current_fatigue as i32;
        w.cache
            .inventory
            .change_vitals(&mut pc, Channel::Fatigue, fatigue);
        assert_eq!(w.fatigue().0, 0);
        assert!(r.use_backpack_item(&mut w, other, true).is_err());
        assert_eq!(
            w.cache.inventory.state.changes[&parse_id(other).unwrap()].place,
            Place::Owned(Owner::Player)
        );
        r.tick_combat(&mut w, Duration::from_millis(5100));
        assert_eq!(owner(&w), Some(foe));
        let mut npc = r.fighter(&w, Some(foe)).unwrap();
        let fatigue = npc.stats.as_ref().unwrap().current_fatigue as i32;
        w.cache
            .inventory
            .change_vitals(&mut npc, Channel::Fatigue, fatigue);
        let mut pc = r.fighter(&w, None).unwrap();
        w.cache
            .inventory
            .change_vitals(&mut pc, Channel::Fatigue, -i32::MAX);
        r.tick_combat(&mut w, Duration::from_millis(5200));
        assert_eq!(owner(&w), None);
        assert!(
            w.cache
                .inventory
                .combat
                .getting_up(None, Duration::from_millis(5200))
        );
        assert!(w.cache.inventory.combat.prone(foe));
        let position = r.fighter(&w, Some(foe)).unwrap().tile;
        w.update_ability_time(80);
        r.tick_combat(&mut w, Duration::from_millis(5300));
        assert!(
            w.cache
                .inventory
                .combat
                .getting_up(Some(foe), Duration::from_millis(5300))
        );
        assert_eq!(r.fighter(&w, Some(foe)).unwrap().tile, position);
        assert_eq!(owner(&w), None);
    }

    #[test]
    #[ignore = "requires installed Schuyler levels 1 and 2 and lesser zombie ART"]
    fn installed_schuyler_buried_encounters() {
        let entry = (96, 126);
        for (map, tile, count) in [("5002", (93, 92), 8), ("5003", (97, 115), 16)] {
            let (mut w, camera, mut reader) = npc::tests::prepared_scene(map, Some(entry), None);
            w.start_placed_player().unwrap();
            w.prepare(&camera, (1280, 720), (0, 0)).unwrap();
            let actors: Vec<_> = w
                .cache
                .active_actors
                .keys()
                .filter_map(|&key| w.cache.npc(key))
                .filter(|(r, _)| r.prototype_id == 28342)
                .collect();
            assert_eq!(actors.len(), count, "placed actors on map {map}");
            for (r, _) in &actors {
                let f = Effective::new(&r.instance(), r.prototype.as_deref()).appearance;
                assert_eq!(f.flags, Some(0x4030));
                assert_eq!(f.critter_flags, Some(0x0400a007));
                assert!(
                    f.heartbeat
                        .is_none_or(|slots| slots.iter().all(|(id, _)| *id == 0))
                );
                let clip = r.concealment.as_ref().unwrap();
                assert_eq!(
                    clip.frames[0].source.virtual_path,
                    "art/monster/lz1/lz1uwxaf.art"
                );
                assert_eq!(
                    (clip.frames.len(), clip.period()),
                    (13, Duration::from_millis(100))
                );
                let key = w.actor_order(r.id).unwrap();
                let raster = &w.cache.ordered[w.cache.raster_index(key).unwrap()];
                assert!(Arc::ptr_eq(&raster.frame, &clip.frames[0]));
                assert!(raster.animation.is_none() && raster.shadow.is_none());
            }
            let id = actors.iter().find(|(_, at)| *at == tile).unwrap().0.id;
            reader.tick_combat(&mut w, Duration::ZERO);
            assert!(
                !w.cache
                    .inventory
                    .combat
                    .party
                    .iter()
                    .any(|p| p.actor == Some(id))
            );

            (w, reader) = npc::tests::scene_at(map, Some(entry), Some(&w));
            let near = (tile.0, tile.1 + 1);
            w.cache.player.as_mut().unwrap().relocate(near);
            let t = reader.fighter(&w, Some(id)).unwrap();
            assert_eq!(t.critter & 7, 7);
            let key = w.actor_order(id).unwrap();
            let resident = w.cache.npc(key).unwrap().0;
            let clip = resident.concealment.clone().unwrap();
            let art = resident.current_art.value().unwrap();
            let pose = mobile::Pose::new(art, clip.frames[0].source.virtual_path.clone());
            for (step, frame) in clip.frames.iter().enumerate() {
                let original = pose
                    .load(&mut reader.vfs, &mut reader.frames, 12 - step)
                    .unwrap();
                assert_eq!(frame.decoded, original.decoded);
            }
            reader.tick_combat(&mut w, Duration::ZERO);
            assert!(
                w.cache
                    .inventory
                    .combat
                    .party
                    .iter()
                    .any(|p| p.actor == Some(id) && !p.ally),
                "proximity acquisition on map {map}: {}",
                w.combat_report()
            );
            let start = Duration::from_millis(400);
            reader.tick_combat(&mut w, start);
            let midpoint = start + Duration::from_millis(600);
            let frame = w.cache.inventory.combat.pose(Some(id), midpoint).unwrap();
            assert!(Arc::ptr_eq(frame, &clip.frames[6]));
            assert_eq!(reader.fighter(&w, Some(id)).unwrap().tile, tile);
            w.cache.effect_time = midpoint;
            (w, reader) = npc::tests::scene_at(map, Some(near), Some(&w));
            reader.tick_combat(&mut w, Duration::ZERO);
            let key = w.actor_order(id).unwrap();
            let clip = w.cache.npc(key).unwrap().0.concealment.clone().unwrap();
            assert!(Arc::ptr_eq(
                w.cache
                    .inventory
                    .combat
                    .pose(Some(id), Duration::ZERO)
                    .unwrap(),
                &clip.frames[6]
            ));
            let emerged = Duration::from_secs(1);
            reader.tick_combat(&mut w, emerged);
            let t = reader.fighter(&w, Some(id)).unwrap();
            assert_eq!(t.critter & 7, 4);
            assert!(
                w.cache
                    .inventory
                    .combat
                    .history
                    .iter()
                    .any(|e| e["attacker"] == json!(subject(Some(id)))),
                "expected attack from the original actor: {}",
                w.combat_report()
            );
            w.cache.effect_time = emerged;
            (w, reader) = npc::tests::scene_at(map, Some(near), Some(&w));
            w.cache.activate(&[]);
            w.cache.activate(&[tile_sector_id(tile)]);
            assert_eq!(reader.fighter(&w, Some(id)).unwrap().critter & 7, 4);
            let key = w.actor_order(id).unwrap();
            assert!(
                w.cache.ordered[w.cache.raster_index(key).unwrap()]
                    .frame
                    .source
                    .virtual_path
                    .ends_with("xaa.art")
            );

            reader.script_kill(&mut w, id, emerged).unwrap();
            (w, reader) = npc::tests::scene_at(map, Some(near), Some(&w));
            w.cache.activate(&[]);
            w.cache.activate(&[tile_sector_id(tile)]);
            reader.tick_combat(&mut w, Duration::ZERO);
            assert_eq!(w.corpse_tile(id), Some(tile));
            assert!(
                !w.cache
                    .inventory
                    .combat
                    .party
                    .iter()
                    .any(|p| p.actor == Some(id))
            );
        }
    }

    fn opponent() -> OriginalId {
        OriginalId {
            kind: 2,
            payload: [3; 16],
        }
    }
    #[test]
    fn approach_reaches_an_occupied_enemy_without_stepping_on_it() {
        let dest = (3, 1);
        let cell = |tile: (u32, u32)| {
            (tile.0 < 5 && tile.1 < 3).then(|| collision::test_cell(tile == dest))
        };
        assert_eq!(approach_step((1, 1), dest, cell), Some((5, (2, 1))));
        assert!(collision::can_reach_container((2, 1), dest, cell));
        assert!(approach_step((2, 1), dest, cell).is_none());
    }

    #[test]
    fn absent_goal_does_not_search_loaded_sectors() {
        let missing = (80, 55);
        assert!(
            approach_step((62, 54), missing, |at| {
                assert_eq!(at, missing);
                None
            })
            .is_none()
        );
    }

    fn kitchen_actor_step() -> (InteractiveWorld, OriginalId, Duration) {
        let source = (80, 81);
        let (mut w, mut reader) =
            crate::content::world::npc::tests::scene_at("5011", Some((80, 102)), None);
        let id = w
            .cache
            .active_actors
            .iter()
            .find_map(|(&k, &id)| {
                ((k.1.2, k.1.1) == source && w.cache.shadows.contains_key(&k)).then_some(id)
            })
            .expect("upright kitchen NPC");
        let t = reader.fighter(&w, Some(id)).unwrap();
        let before = w.debug_actor_shadow(id, Duration::ZERO).unwrap();
        let effect = spell_fx::Definition::load(&mut reader.vfs, 322)
            .unwrap()
            .unwrap();
        w.play_spell_effect(
            &mut reader.vfs,
            &mut reader.frames,
            &effect,
            t.key,
            Duration::ZERO,
            spell_fx::Cue::Silent,
        )
        .unwrap();
        assert_eq!(w.debug_actor_shadow(id, Duration::ZERO).unwrap(), before);
        assert!(
            before["masks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|m| m["direction"] == 31 && m["frame"] == 2)
        );
        let (dir, to) = (0..8)
            .find_map(|dir| {
                let to = collision::step(source, dir, |at| {
                    SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, at)
                })?;
                Some((dir, to))
            })
            .unwrap();
        let step = w.cache.step;
        let duration = reader
            .walk_actor(&mut w, &t, id, dir, to, Duration::ZERO)
            .unwrap();
        assert_eq!(w.cache.step, step);
        let start = w.debug_actor_shadow(id, Duration::ZERO).unwrap();
        // The attached light still has its original playback key during this step.
        assert!(
            w.cache
                .shadow_candidates(w.actor_order(id))
                .any(|light| light.owned_by_caster)
        );
        assert_eq!(start["anchor"], before["anchor"]);
        assert_eq!(start["masks"], before["masks"]);
        (w, id, duration)
    }

    #[test]
    #[ignore = "requires installed Bates kitchen actor, light list and shadow ART"]
    fn actor_shadow_reselects_directional_masks_during_a_stride() {
        let (w, id, duration) = kitchen_actor_step();
        let start = w.debug_actor_shadow(id, Duration::ZERO).unwrap();
        let middle = w.debug_actor_shadow(id, duration / 2).unwrap();
        let end = w.debug_actor_shadow(id, duration).unwrap();
        assert_ne!(middle["anchor"], start["anchor"]);
        assert_ne!(middle["anchor"], end["anchor"]);
        assert_ne!(start["masks"], end["masks"]);
    }

    #[cfg(feature = "windowed")]
    #[test]
    #[ignore = "requires the installed Bates kitchen and a hardware Vulkan adapter"]
    fn warm_actor_shadow_stride_reuses_gpu_textures() {
        let (w, id, duration) = kitchen_actor_step();
        let key = w.actor_order(id).unwrap();
        let shadow = &w.cache.shadows[&key];
        let sample = |t| w.cache.actor_shadow_sample(key, shadow, t).unwrap();
        let size = (320, 220);
        let view = Viewport::new(sample(Duration::ZERO).anchor, size);
        let adapter = crate::gpu::hardware_adapter(&crate::gpu::instance(), None).unwrap();
        let mut gpu =
            crate::gpu::Compositor::new(&adapter, wgpu::TextureFormat::Rgba8Unorm, false).unwrap();
        for warm in [false, true] {
            for time in [Duration::ZERO, duration / 2, duration] {
                let prepared = gpu.prepare(size, sample(time).draws(view)).unwrap();
                assert!(prepared.draws > 0);
                if warm {
                    assert_eq!(prepared.uploaded, 0);
                }
            }
        }
    }

    #[test]
    #[ignore = "requires installed Tarant actors and sectors"]
    fn walking_actor_matches_reactivation_and_survives_sector_exit_and_reload() {
        use crate::content::world::npc::tests::campaign_at;
        let player = (62136, 65665);
        let (mut w, mut reader) = campaign_at(player, None);
        let active = w.cache.active.clone();
        let camera = w.region.camera(player).unwrap();
        let now = Duration::from_secs(1);
        let cell = |w: &InteractiveWorld, at| {
            SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, at)
        };
        let (id, from, dir, to) = w
            .cache
            .mobile_rasters()
            .filter_map(|r| {
                let (npc, at) = w.cache.npc(r.key)?;
                if !npc.blocks || w.debug_actor_shadow(npc.id, now).is_none() {
                    return None;
                }
                (0..8).find_map(|dir| {
                    let to = collision::step(at, dir, |t| cell(&w, t))?;
                    (active.contains(&tile_sector_id(to)) && to != player)
                        .then_some((npc.id, at, dir, to))
                })
            })
            .min_by_key(|(_, at, _, _)| distance(*at, player))
            .unwrap();
        let t = reader.fighter(&w, Some(id)).unwrap();
        let old_key = t.key.unwrap();
        let bank = Arc::clone(w.cache.player_shadows.as_ref().unwrap());
        let original_shadow = w.debug_actor_shadow(id, now).unwrap();
        assert_eq!(original_shadow["tile"], json!(from));
        w.cache.hover = t.key;
        w.ability.request = Some((Aim::Object(t.key.unwrap()), abilities::Method::Spell(0)));
        let step = w.cache.step;
        reader.walk_actor(&mut w, &t, id, dir, to, now).unwrap();
        assert_eq!(w.cache.step, step);
        assert!(w.cache.target(t.key.unwrap()).is_none());
        let key = w.actor_order(id).unwrap();
        assert!(!w.cache.shadows.contains_key(&old_key));
        assert_eq!(w.cache.hover, Some(key));
        assert!(matches!(w.ability.request.take(), Some((Aim::Object(k), _)) if k == key));
        assert_eq!(w.cache.npc(key).unwrap().1, to);
        assert!(!collision::can_stand(cell(&w, to)));
        let cells = [from, to].map(|at| cell(&w, at));
        let ordered = |w: &InteractiveWorld| {
            w.cache
                .ordered
                .iter()
                .map(|r| {
                    (
                        r.key,
                        r.anchor,
                        r.scale,
                        r.frame.source.virtual_path.clone(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let pixels = |w: &InteractiveWorld| {
            let size = (800, 600);
            let mut out = vec![[0; 3]; (size.0 * size.1) as usize];
            crate::compositor::blit_modulated(
                &mut out,
                size,
                size.0 as usize,
                w.visible_modulated_at(&camera, size, now + Duration::from_millis(50)),
            )
            .unwrap();
            out
        };
        let scene = ordered(&w);
        let image = pixels(&w);
        let animated = w.cache.animated.clone();
        let mid_step = now + Duration::from_millis(50);
        let mover = &w.cache.ordered[w.cache.raster_index(key).unwrap()];
        let (_, sprite) = w.cache.interaction_frame(mover, mid_step).unwrap();
        let shadow = w.debug_actor_shadow(id, mid_step).unwrap();
        assert_eq!(shadow["anchor"], json!(sprite.anchor));
        assert_ne!(sprite.anchor, mover.anchor, "sample an in-progress gait");
        assert_eq!(shadow["tile"], json!(to));
        assert!(!shadow["masks"].as_array().unwrap().is_empty());
        assert!(Arc::ptr_eq(&bank, w.cache.player_shadows.as_ref().unwrap()));
        let bounds = RasterBounds::scaled(sprite, mover.scale);
        let hit = (bounds.min.1..bounds.max.1)
            .flat_map(|y| (bounds.min.0..bounds.max.0).map(move |x| (x, y)))
            .filter(|&p| interaction::hits_scaled(sprite, p, mover.scale))
            .find(|&p| w.cache.pick(p, player, mid_step) == Some(key))
            .expect("walking actor has a selectable texel");
        w.cache.activate(&active);
        assert_eq!(w.debug_actor_shadow(id, mid_step).unwrap(), shadow);
        assert_eq!(w.cache.pick(hit, player, mid_step), Some(key));
        let rebuilt = ordered(&w);
        assert_eq!(scene.len(), rebuilt.len());
        for (incremental, full) in scene.iter().zip(&rebuilt) {
            assert_eq!(incremental, full);
        }
        assert!(image == pixels(&w));
        assert_eq!(w.cache.animated, animated);
        assert_eq!(cells, [from, to].map(|at| cell(&w, at)));

        // Stage the same saved identity on a passable sector edge, then take an actual
        // gait step into a loaded but inactive neighbor. Activating it must restore it once.
        let (edge, dir, next) = (player.0 - 40..=player.0 + 40)
            .flat_map(|x| (player.1 - 40..=player.1 + 40).map(move |y| (x, y)))
            .find_map(|at| {
                if !active.contains(&tile_sector_id(at)) || !collision::can_stand(cell(&w, at)) {
                    return None;
                }
                (0..8).find_map(|d| {
                    let next = collision::step(at, d, |t| cell(&w, t))?;
                    (tile_sector_id(at) != tile_sector_id(next)
                        && active.contains(&tile_sector_id(next)))
                    .then_some((at, d, next))
                })
            })
            .unwrap();
        w.relocate_actor(id, Some(key), to, edge);
        w.cache.activate(&[tile_sector_id(edge)]);
        let step = w.cache.step;
        let t = reader.fighter(&w, Some(id)).unwrap();
        reader
            .walk_actor(&mut w, &t, id, dir, next, now + Duration::from_secs(2))
            .unwrap();
        assert_eq!(w.cache.step, step);
        assert!(w.actor_order(id).is_none());
        assert!(w.cache.shadows.values().all(|s| s.actor != Some(id)));
        assert!(collision::can_stand(cell(&w, edge)));
        assert!(!collision::can_stand(cell(&w, next)));
        w.cache.activate(&active);
        let at = |w: &InteractiveWorld| w.cache.npc(w.actor_order(id).unwrap()).unwrap().1;
        assert_eq!(at(&w), next);
        assert_eq!(
            w.cache
                .mobile_rasters()
                .filter(|r| actor_at(&w.cache, r.key) == Some(id))
                .count(),
            1
        );
        let (restored, _) = campaign_at(next, Some(&w));
        assert_eq!(at(&restored), next);
        assert_eq!(cell(&w, next), cell(&restored, next));
        for world in [&w, &restored] {
            assert_eq!(
                world
                    .cache
                    .shadows
                    .values()
                    .filter(|s| s.actor == Some(id))
                    .count(),
                1
            );
            assert!(
                world
                    .cache
                    .shadows
                    .contains_key(&world.actor_order(id).unwrap())
            );
        }
    }
    #[test]
    fn fast_gait_belongs_only_to_the_active_actor_and_survives_reload() {
        let mut combat = Combat::default();
        let mut legacy = serde_json::to_value(&combat).unwrap();
        legacy["turn_based"] = json!(true);
        legacy.as_object_mut().unwrap().remove("fast_turn_based");
        combat = serde_json::from_value(legacy).unwrap();
        assert_eq!(combat.mode.name(), "turn_based");

        let foe = Some(opponent());
        combat.mode.fast_turn_based = true;
        assert!(!combat.instant_movement(None));
        combat.join(opponent(), 7, false, 0, 9, None);
        combat.spend(2);
        assert!(combat.instant_movement(None));
        assert!(!combat.instant_movement(foe));
        combat.mode.turn_based = false;
        let mut restored: Combat =
            serde_json::from_value(serde_json::to_value(&combat).unwrap()).unwrap();
        assert_eq!(restored.mode.name(), "real_time");
        assert!(!restored.instant_movement(None));
        restored.mode.turn_based = true;
        assert_eq!((restored.mode.name(), restored.ap), ("fast_turn_based", 7));
        restored.next_turn();
        assert!(restored.instant_movement(foe));
        assert!(!restored.instant_movement(None));
        restored.leave();
        assert!(!restored.instant_movement(foe));
    }

    fn empty_combat_world() -> InteractiveWorld {
        let sector = Coordinates { x: 0, y: 0 };
        let region = SectorRegion {
            first: sector,
            last: sector,
        };
        WorldStream::new(
            Vfs::new(crate::vfs::Policy::Ordered),
            "fixture".into(),
            region,
            (0, 0),
        )
        .unwrap()
        .into_interactive(|| {}, false)
        .unwrap()
    }

    #[test]
    fn rejected_exchange_restores_pending_attackers() {
        let mut world = empty_combat_world();
        let prior = opponent();
        let mut attacker = prior;
        attacker.payload[0] ^= 1;
        world.cache.inventory.combat.provoke(prior);
        let result: Result<(), String> = world.exchange(|outer| {
            outer.exchange(|inner| {
                inner.cache.inventory.combat.provoke(attacker);
                Ok(())
            })?;
            Err("rejected after item callback".into())
        });
        assert!(result.is_err());
        assert_eq!(world.cache.inventory.combat.provoked, [prior]);
    }

    #[test]
    fn combat_hud_ap_follows_stance_before_and_during_initiative() {
        let mut world = empty_combat_world();
        for fast_turn_based in [false, true] {
            world.set_combat_mode(CombatMode {
                turn_based: true,
                fast_turn_based,
            });
            assert_eq!(world.combat_hud(Some(8)), None);
            world.toggle_combat();
            assert_eq!(world.combat_hud(Some(8)), Some(CombatHud::Ready(8)));
            assert_eq!(world.combat_ap(), None);
            assert!(!world.end_combat_turn());
            world.toggle_combat();
            assert_eq!(world.combat_hud(Some(8)), None);
            world.toggle_combat();
            assert_eq!(world.combat_hud(Some(3)), Some(CombatHud::Ready(5)));

            world
                .cache
                .inventory
                .combat
                .join(opponent(), 7, false, 0, 3, Some(opponent()));
            assert_eq!(world.combat_hud(Some(3)), Some(CombatHud::Waiting));
            assert!(!world.end_combat_turn());
            world.cache.inventory.combat.next_turn();
            assert_eq!(world.combat_hud(Some(3)), Some(CombatHud::PlayerTurn(5)));
            world.cache.inventory.pay_combat_ap(None, 2);
            assert_eq!(world.combat_hud(Some(3)), Some(CombatHud::PlayerTurn(3)));
            world.cache.inventory.pay_combat_ap(None, 3);
            assert_eq!(world.combat_hud(Some(3)), Some(CombatHud::PlayerTurn(0)));
            assert!(world.end_combat_turn());
            assert_eq!(world.combat_hud(Some(3)), Some(CombatHud::Waiting));
            world.cache.inventory.combat.leave();
        }
        world.set_turn_based(false);
        world.toggle_combat();
        assert_eq!(world.combat_hud(Some(8)), None);
    }

    #[test]
    fn pending_attackers_read_older_saves_and_preserve_script_order() {
        let first = opponent();
        let mut second = first;
        second.payload[0] ^= 1;
        let mut saved = serde_json::to_value(Combat::default()).unwrap();
        saved["provoked"] = json!(first);
        let mut combat: Combat = serde_json::from_value(saved.clone()).unwrap();
        combat.provoke(second);
        combat.provoke(first);
        let resumed: Combat =
            serde_json::from_value(serde_json::to_value(combat).unwrap()).unwrap();
        assert_eq!(resumed.provoked, [first, second]);
        saved["provoked"] = Value::Null;
        assert!(
            serde_json::from_value::<Combat>(saved)
                .unwrap()
                .provoked
                .is_empty()
        );
    }

    #[test]
    fn opening_actor_turn_reload_and_fatigue_overspend() {
        let mut inv = Session::default();
        let c = &mut inv.combat;
        let id = opponent();
        let foe = Some(id);
        c.mode.turn_based = true;
        c.join(id, 7, false, 0, 9, None);
        assert_eq!(c.party[c.turn].actor, None);
        assert!(c.check(foe, 1, 50).is_err());
        inv.pay_combat_ap(None, 8);
        assert!(inv.combat.check(None, 5, 1).is_err());
        inv.combat.check(None, 5, 2).unwrap();
        inv.pay_combat_ap(None, 5);
        assert_eq!((inv.combat.ap, inv.character.fatigue_damage), (0, 2));
        assert!(inv.combat.check(None, 1, 50).is_err());
        let mut restored: Combat =
            serde_json::from_value(serde_json::to_value(&inv.combat).unwrap()).unwrap();
        restored.validate().unwrap();
        restored.next_turn();
        assert_eq!(restored.party[restored.turn].actor, foe);
        assert_eq!(restored.ap, 7);
        assert!(restored.check(foe, 8, 50).is_err());
        restored.heartbeat_done = true;
        let mut restored: Combat =
            serde_json::from_value(serde_json::to_value(restored).unwrap()).unwrap();
        assert!(restored.heartbeat_done);
        restored.spend(2);
        assert!(!restored.heartbeat_done);
        restored.leave();
        assert!(!restored.armed && !restored.timed() && restored.ap == 0);
    }

    fn damaged_weapon() -> (Session, OriginalId) {
        let mut inv = Session::default();
        inv.character.tech_skills[0] = 1;
        let id = inv.state.generated_id();
        let mut item = crate::content::inventory::tests::fixture_item(id, 6053, 5);
        item.stats.hp = [100, 0, 50];
        inv.state.put(item, Place::Owned(Owner::Player), Some(0));
        (inv, id)
    }

    #[test]
    fn repair_rejected_by_turn_or_ap_preserves_item_and_rng() {
        let (mut inv, id) = damaged_weapon();
        inv.character.base[20] = 1;
        inv.character.set_fate(Fate::Repair, true).unwrap();
        inv.combat.mode.turn_based = true;
        inv.combat
            .join(opponent(), 7, false, 0, 8, Some(opponent()));
        let assert_rejected = |inv: &mut Session, reason| {
            let snapshot = |s: &Session| {
                let item = &s.state.changes[&id].item;
                (
                    item.stats.hp,
                    item.broken(),
                    s.skill_random,
                    s.combat.ap,
                    s.character.fatigue_damage,
                    s.revision,
                    s.character.fate_flags,
                )
            };
            let before = snapshot(inv);
            assert_eq!(inv.repair_item(id).unwrap_err(), reason);
            assert_eq!(snapshot(inv), before);
        };
        assert_rejected(&mut inv, "Wait for your turn");
        inv.combat.next_turn();
        inv.combat.spend(6);
        inv.character.fatigue_damage = i32::try_from(inv.statistics().max_fatigue - 1).unwrap();
        assert_rejected(&mut inv, "Requires 4 AP (2 available)");
        inv.combat.spend(2);
        inv.character.fatigue_damage = 0;
        assert_rejected(&mut inv, "Requires 4 AP (0 available)");
    }

    #[test]
    fn fate_repair_restores_full_damage_and_pays_normal_ap() {
        let (mut inv, id) = damaged_weapon();
        inv.character.base[20] = 1;
        inv.character.set_fate(Fate::Repair, true).unwrap();
        inv.combat.mode.turn_based = true;
        inv.combat.join(opponent(), 7, false, 0, 8, None);
        let report = inv.repair_item(id).unwrap();
        assert_eq!(report["hp"], json!([100, -10, 0]));
        assert_eq!(report["ap_spent"], 4);
        assert_eq!(inv.character.fate_flags, 0);
    }

    #[test]
    fn carried_and_equipped_repair_pay_four_ap_even_on_a_failed_roll() {
        let (mut inv, id) = damaged_weapon();
        inv.combat.mode.turn_based = true;
        inv.combat.join(opponent(), 7, false, 0, 8, None);
        for (place, slot, seed, success, remaining) in [
            (Place::Owned(Owner::Player), Some(0), 5, true, 4),
            (Place::Equipped(EquipmentSlot::Weapon), None, 1, false, 0),
        ] {
            let item = inv.state.changes[&id].item.clone();
            let damage = item.stats.hp[2];
            inv.state.put(item, place.clone(), slot);
            inv.skill_random = serde_json::from_value(json!(seed)).unwrap();
            let report = inv.repair_item(id).unwrap();
            assert_eq!(
                report["roll"].as_i64().unwrap() <= report["effectiveness"].as_i64().unwrap(),
                success
            );
            assert_eq!(report["ap_spent"], 4);
            assert_eq!(inv.combat.ap, remaining);
            assert_eq!(inv.character.fatigue_damage, 0);
            let change = &inv.state.changes[&id];
            assert_eq!(change.place, place);
            assert!(change.item.stats.hp[2] < damage);
        }
    }

    #[test]
    fn repair_outside_combat_keeps_the_skill_roll_and_costs_no_ap() {
        let (mut inv, id) = damaged_weapon();
        inv.skill_random = serde_json::from_value(json!(5)).unwrap();
        let report = inv.repair_item(id).unwrap();
        assert_eq!(report["roll"], 6);
        assert_eq!(inv.state.changes[&id].item.stats.hp, [100, -10, 34]);
        assert_eq!(report["ap_spent"], 0);
        assert_eq!(inv.character.fatigue_damage, 0);
        assert!(!inv.combat.active());
    }
    #[test]
    fn reinforcements_preserve_the_current_subturn_and_act_before_the_next_player_turn() {
        let mut c = Combat {
            mode: CombatMode {
                turn_based: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let first = opponent();
        let second = OriginalId {
            payload: [4; 16],
            ..first
        };
        c.join(first, 8, false, 0, 12, None);
        c.spend(5);
        c.join(second, 9, false, 0, 12, Some(second));
        assert_eq!((c.party[c.turn].actor, c.ap), (None, 7));
        for (actor, ap) in [(Some(first), 8), (Some(second), 9), (None, 12)] {
            c.next_turn();
            assert_eq!((c.party[c.turn].actor, c.ap), (actor, ap));
        }
        assert_eq!(c.round, 2);
    }

    #[test]
    fn invalid_saved_turn_or_duplicate_actor_is_rejected() {
        let mut c = Combat::default();
        c.join(opponent(), 8, false, 0, 8, Some(opponent()));
        assert_eq!(c.party[c.turn].actor, Some(opponent()));
        c.turn = c.party.len();
        assert!(c.validate().is_err());
        c.turn = 0;
        c.party.push(c.party[0].clone());
        assert!(c.validate().is_err());
    }
}
