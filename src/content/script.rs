//! Original SCR framing, execution and persistent attachment state.
use super::{
    Source,
    quest::{self, Ledger, Origin, Status},
    read_bounded,
};
use crate::{random::Random, vfs::Vfs};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    sync::Arc,
};

pub mod awards;
#[cfg(test)]
mod coverage;
use awards::{Award, AwardKind};
pub(super) mod party;
mod timers;
pub(super) use timers::Mobile as TimerMobile;
pub(super) use timers::Portal as TimerPortal;
mod wield;

const STEP_BUDGET: usize = 1000;
const GLOBAL_FLAGS: i32 = 3200;
const GLOBAL_VARIABLES: i32 = 2000;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, Ord, PartialOrd)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Event {
    Standalone,
    Tile,
    Sector,
    NewSector,
    InsertItem,
    RemoveItem,
    Transfer,
    WillKos,
    EnterCombat,
    TakingDamage,
    Hit,
    CriticalHit,
    Bust,
    Destroy,
    Unlock,
    Examine,
    Use,
    BuyObject,
    CaughtThief,
    CatchingThiefPc,
    Dying,
    Resurrect,
    LeaderKilling,
    FirstHeartbeat,
    Heartbeat,
    Dialogue,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Local {
    flags: u32,
    counters: u32,
}

impl Local {
    pub(super) fn counter_bytes(self) -> [u8; 4] {
        self.counters.to_le_bytes()
    }
    pub(crate) fn new(flags: u32, counters: u32) -> Self {
        Self { flags, counters }
    }

    pub(crate) fn from_attachment(bytes: &[u8]) -> Self {
        Self::new(word(bytes, 0), word(bytes, 4))
    }

    fn flag(self, index: i32) -> Option<i32> {
        Some(i32::from(self.flags & 1u32.checked_shl(index as u32)? != 0))
    }

    fn counter(self, index: i32) -> Option<i32> {
        (0..4)
            .contains(&index)
            .then(|| ((self.counters >> (8 * index)) & 255) as i32)
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum TrapState {
    #[default]
    Armed,
    Discovered,
    Triggered,
    Disarmed,
}

impl TrapState {
    pub(super) fn armed(self) -> bool {
        matches!(self, Self::Armed | Self::Discovered)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct State {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) factions: BTreeMap<String, i32>,
    #[serde(skip)]
    pub(super) player_context: Option<PlayerContext>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) spell_requests: Vec<SpellRequest>,
    #[serde(skip)]
    pub(super) spell_eyes: Vec<(EyeTarget, i32)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) journey: Option<Journey>,
    #[serde(skip)]
    pub(super) teleport_pending: bool,
    #[serde(default, skip_serializing_if = "std::collections::VecDeque::is_empty")]
    pub(super) fades: std::collections::VecDeque<Fade>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ending_requested: bool,
    #[serde(skip)]
    pub(super) ending_presented: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_fade_at: Option<u64>,
    #[serde(skip)]
    pub(super) npc_teleport: Option<super::jumps::Destination>,
    #[serde(skip)]
    pub(super) event_mobile: Option<TimerMobile>,
    #[serde(skip)]
    timer_owner_dead: Option<bool>,
    #[serde(skip)]
    pub(super) destroyed_mobile: Option<crate::sector::objects::OriginalId>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(super) disabled_generators: BTreeSet<u8>,
    #[serde(skip)]
    pub written: Option<super::written::Request>,
    #[serde(skip)]
    pub(super) item_written_start: Option<i32>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub marked_areas: BTreeSet<i32>,
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub(super) last_item_event: Option<serde_json::Value>,
    #[serde(skip)]
    pub(super) item_feedback: Option<super::feedback::Feedback>,
    #[serde(skip)]
    pub(super) item_hidden: Option<bool>,
    #[serde(skip)]
    pub(super) item_off: Option<bool>,
    #[serde(skip)]
    pub(super) item_event: Option<ItemEvent>,
    #[serde(skip)]
    pub(super) weapon_hit: Option<WeaponHit>,
    #[serde(default)]
    pub(super) story_state: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) reputations: Vec<super::reputation::Award>,
    #[serde(skip)]
    pub(super) reputation_revision: u64,
    #[serde(default)]
    pub(super) logbook_notice: super::PrimaryButtonNotice,
    #[serde(
        default,
        deserialize_with = "awards::deserialize",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub(super) blessings: Vec<Award>,
    #[serde(
        default,
        deserialize_with = "awards::deserialize",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub(super) curses: Vec<Award>,
    #[serde(skip)]
    pub(super) award_notices: Vec<(AwardKind, i32)>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(super) met_npcs: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) replacements: BTreeMap<String, BTreeMap<Event, i32>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) traps: BTreeMap<String, TrapState>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) speeches: Vec<Speech>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) standpoints: BTreeMap<String, [Option<(u32, u32)>; 2]>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) walk_targets: BTreeMap<String, (u32, u32)>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(super) running_to_tile: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) last_sector: Option<(String, u64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) sound_scheme: Option<[i32; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) pending_newspapers: Vec<i32>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(super) jilted: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) followers: BTreeMap<String, party::Follower>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) sector_toggles: BTreeMap<String, BTreeSet<u64>>,
    // CE's sector history only needs the last three game seconds to decide
    // whether reactivation should settle an NPC's schedule.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) recent_ai_sectors: BTreeMap<String, BTreeMap<u64, u64>>,
    #[serde(skip)]
    pub(super) sector_map: Option<Arc<(String, BTreeSet<u64>)>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) detached: BTreeMap<String, BTreeSet<Event>>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub(super) switched_off: BTreeSet<String>,
    /// SAT_TOGGLE_INVULNERABILITY changes the placed actor's original flag by parity.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    invulnerability_toggles: BTreeSet<String>,
    /// SCR effects belong to a critter, independent of the attachment
    /// which granted them. Keep individual (effect, cause) pairs in order.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) actor_effects: BTreeMap<String, Vec<(i32, i32)>>,
    #[serde(skip)]
    pub(super) heartbeat: Option<HeartbeatContext>,
    #[serde(skip)]
    pub(super) actor_vicinity: Option<(String, Vec<Actor>)>,
    #[serde(skip)]
    pub(super) scenery: Option<SceneryContext>,
    #[serde(skip)]
    pub(super) portals: Option<Vec<PortalTarget>>,
    #[serde(skip)]
    pub(super) tile_worn: Option<BTreeSet<u32>>,
    #[serde(skip)]
    pub(super) player_worn: Option<BTreeSet<u32>>,
    #[serde(skip)]
    pub(super) examiner_items: Option<BTreeSet<u32>>,
    #[serde(skip)]
    pub(super) scenery_object: Option<SceneryInvocation>,
    #[serde(skip)]
    pub(super) lockable_use: Option<LockableUse>,
    flags: BTreeMap<i32, bool>,
    variables: BTreeMap<i32, i32>,
    attachments: BTreeMap<String, BTreeMap<Event, Local>>,
    #[serde(default)]
    pub quests: Ledger,
    #[serde(default)]
    pub rumors: BTreeMap<i32, u64>,
    #[serde(skip)]
    slides: Option<Vec<i32>>,
    #[serde(default)]
    pub quelled_rumors: BTreeSet<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    random: Option<Random>,
    #[serde(skip)]
    pub(in crate::content) print_lines: Option<Vec<(i32, i32)>>,
    #[serde(skip)]
    pub(super) game_minute: u64,
    #[serde(skip)]
    pub(super) game_second: u64,
    #[serde(skip)]
    pub(super) start_hour: u8,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    calls: BTreeMap<u64, std::collections::VecDeque<timers::Call>>,
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    last_call: Option<serde_json::Value>,
    #[serde(skip)]
    pub(super) interaction: Option<Interaction>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct SceneryContext {
    pub structural_attachee: bool,
    pub names: Vec<u32>,
    pub tiles: Vec<(u32, u32)>,
    pub actions: Vec<SceneryAction>,
    pub objects: Vec<SceneryInvocation>,
    pub toggled: Vec<(u64, usize)>,
}

// SAT_SET_LOCK_STATE carries a number. Only 1 locks and only 0 schedules
// a relock when clearing an existing lock (original object_locked_set).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ScriptLock {
    Lock,
    UnlockTemporarily,
    Unlock,
}

impl From<i32> for ScriptLock {
    fn from(value: i32) -> Self {
        match value {
            0 => Self::UnlockTemporarily,
            1 => Self::Lock,
            _ => Self::Unlock,
        }
    }
}

/// Path searches can evaluate an Unlock handler without consuming it.
/// Only a successful door interaction commits its self-removal.
#[derive(Default)]
pub(super) struct PortalUnlock {
    detach: Option<String>,
}

impl PortalUnlock {
    pub(super) fn commit(self, state: &mut State) {
        if let Some(owner) = self.detach {
            state
                .detached
                .entry(owner)
                .or_default()
                .insert(Event::Unlock);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PortalTarget {
    pub object: TimerPortal,
    pub name: Option<u32>,
    pub flags: u32,
    pub lock: Option<ScriptLock>,
    pub open: bool,
    pub toggled: bool,
    pub off: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct LockableUse {
    pub container: bool,
    pub portal: Option<timers::Portal>,
    pub open: bool,
    pub art_numbers: Vec<i32>,
    pub lock: Option<ScriptLock>,
    pub tiles: BTreeMap<String, (u32, u32)>,
    pub dead: BTreeSet<String>,
    pub talking: Option<String>,
    pub attacker: Option<crate::sector::objects::OriginalId>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ItemEvent {
    pub destroy: bool,
    pub container_names: Vec<u32>,
    pub art_numbers: Vec<(usize, i32)>,
    pub quest_experience: Vec<i32>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SceneryAction {
    Damage(usize, usize, i32),
    Eye(i32),
    ScriptEye(i32),
}

/// Immutable target facts retained by a delayed call even after its sector unloads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct SceneryObject {
    pub map: String,
    pub record: (u64, usize),
    pub tile: (u32, u32),
    pub authored_art: u32,
    pub on_use: (i32, Local),
}

impl SceneryObject {
    fn owner(&self) -> String {
        format!("{}/{}:{}", self.map, self.record.0, self.record.1)
    }

    pub(super) fn invocation(self) -> SceneryInvocation {
        SceneryInvocation {
            object: self,
            art_numbers: Vec::new(),
            destination: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SceneryInvocation {
    pub object: SceneryObject,
    pub art_numbers: Vec<i32>,
    pub destination: Option<super::jumps::Destination>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Journey {
    pub destination: super::jumps::Destination,
    pub seconds: u64,
    pub sound: i32,
}

/// CE SAT_FADE. With a movie, sound selects its Bink track. Otherwise it is an SFX ID.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fade {
    pub seconds: u64,
    pub sound: u32,
    pub movie: i32,
    pub delay: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct HeartbeatContext {
    pub object_flags: u32,
    pub scroll_distance: i32,
    pub player_in_dialogue: bool,
    pub create_near: Vec<(u32, (u32, u32))>,
    pub player_tile: Option<(u32, u32)>,
    pub attachee_in_combat: Option<bool>,
    pub player_in_combat: Option<bool>,
    pub vicinity: Vec<Actor>,
    pub action: Option<ActorAction>,
    pub initially_off: bool,
    pub kill_target: Option<crate::sector::objects::OriginalId>,
    pub attack_player: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct PlayerContext {
    pub tile: Option<(u32, u32)>,
    pub vicinity: Vec<Actor>,
    pub dead: BTreeSet<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum SpellRequest {
    Cast {
        spell: usize,
        target: Option<crate::sector::objects::OriginalId>,
        during_damage: bool,
        // Older saved requests were exclusively SAT_CAST_UNRESISTABLE_SPELL.
        #[serde(default)]
        resistible: bool,
    },
    Stop {
        spell: usize,
        target: Option<crate::sector::objects::OriginalId>,
    },
    ScriptEye {
        eye: i32,
        target: Option<crate::sector::objects::OriginalId>,
    },
    Sound(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EyeTarget {
    Player,
    Mobile(crate::sector::objects::OriginalId),
    Scenery((u64, usize)),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ActorAction {
    Kill,
    KnockDown,
    CallDialogue(usize),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Speech {
    pub owner: String,
    /// None dispatches the target's current Dialog attachment at the given statement.
    pub script: Option<i32>,
    pub statement: usize,
    pub line: i32,
    pub dialogue: bool,
}
/// The staged read view for a single SCR/DLG invocation. Operations commit with its state writes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Interaction {
    pub transform: Option<(u32, usize)>,
    pub attachee_vitals: Option<[[i32; 2]; 2]>,
    pub triggerer_follows_pc: Option<bool>,
    pub dialogue_handler: Option<(i32, Local)>,
    pub heartbeat_handler: Option<(i32, Local)>,
    pub player_tile: Option<(u32, u32)>,
    pub kill_owner: bool,
    pub follower_fatigue: BTreeMap<crate::sector::objects::OriginalId, [i32; 2]>,
    pub fatigue_hits: Vec<(Option<crate::sector::objects::OriginalId>, i32)>,
    pub mobile: Option<TimerMobile>,
    pub surrendered: bool,
    pub speaker: Option<Speaker>,
    pub player_armor: Option<u32>,
    pub containers: Vec<(String, u32)>,
    pub attachee_dead: Option<bool>,
    pub sees_player: Option<bool>,
    pub candidate: Option<party::Candidate>,
    pub worn: BTreeSet<(u8, u32)>,
    pub weapon_types: [Option<i32>; 2],
    pub bad_associates: bool,
    pub item_use: Option<ItemUse>,
    pub reaction: Option<i32>,
    pub reputation_context: Option<(
        Arc<super::reputation::Registry>,
        super::reputation::Audience,
    )>,
    pub aptitude: i32,
    pub alignment_base: i32,
    pub alignment_modifier: crate::content::character::ModifierSum,
    pub reaction_modifiers: [crate::content::character::ModifierSum; 2],
    pub quest_rules: Option<Arc<BTreeMap<i32, quest::Rule>>>,
    pub skills: [crate::content::character::SkillRank; 16],
    pub attachee_skills: Option<[crate::content::character::SkillRank; 16]>,
    pub stats: [Option<i32>; 28],
    pub vitals: [[i32; 2]; 2],
    pub spell_flags: Option<u32>,
    pub actor_spell_flags: BTreeMap<crate::sector::objects::OriginalId, u32>,
    pub gold: [i64; 2],
    pub items: Vec<(u8, u32, String)>,
    // Dialogue inventory sides 0/1/2 are PC, speaker and substitute stock.
    // Higher sides are active followers in the same order as this list.
    pub item_followers: Vec<crate::sector::objects::OriginalId>,
    pub substitute: Option<String>,
    pub operations: Vec<Transfer>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Speaker {
    pub owner: String,
    pub vicinity: Vec<Actor>,
    pub health: BTreeMap<crate::sector::objects::OriginalId, i64>,
    pub player_controlled: BTreeSet<String>,
}

/// Staged extra-object context for an item Use attachment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct ItemUse {
    pub extra: Option<(String, Option<u32>)>,
    pub extra_art_number: Option<i32>,
    pub attackers: BTreeSet<crate::sector::objects::OriginalId>,
    pub dead: BTreeSet<String>,
    pub target_stats: [Option<i32>; 28],
    pub power_ratio: i32,
    pub vitals_checked: [bool; 2],
    pub destroy: bool,
    pub poison_heal: i32,
    pub visuals: Vec<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Transfer {
    CreateItem(crate::prototype::SerializedPrototypeId, String),
    Attack,
    AttackPlayer(crate::sector::objects::OriginalId),
    Training(usize, u32),
    QuestExperience(i32),
    Fate,
    Sound(i32),
    StoreItem {
        id: String,
        from: u8,
        container: String,
    },
    Reaction(i32),
    Heal {
        fatigue: bool,
        amount: i32,
    },
    Alignment(crate::content::character::progression::Alignment),
    Gold {
        actor: u8,
        delta: i64,
    },
    Item {
        id: String,
        from: u8,
        to: u8,
        optional: bool,
    },
    DialogueGift {
        id: String,
        from: u8,
    },
}

impl Interaction {
    pub(crate) fn grant_fate(&mut self) {
        self.operations.push(Transfer::Fate);
        if let Some(balance) = &mut self.stats[20] {
            *balance = balance.saturating_add(1).min(100);
        }
    }
    pub fn align(&mut self, change: crate::content::character::progression::Alignment) {
        self.alignment_base = change.apply(self.alignment_base);
        self.stats[19] = Some(
            self.alignment_modifier
                .apply(self.alignment_base)
                .clamp(-1000, 1000),
        );
        self.operations.push(Transfer::Alignment(change));
    }
    pub fn react(
        &mut self,
        change: crate::content::character::progression::Alignment,
    ) -> Result<(), String> {
        let before = self
            .reaction
            .ok_or("Trainer or speaker reaction unavailable")?;
        let delta = change.value(before).saturating_sub(before);
        if delta != 0 {
            let delta = self.reaction_modifiers[usize::from(delta > 0)].apply(delta);
            self.reaction = Some(before.saturating_add(delta));
            self.operations.push(Transfer::Reaction(delta));
        }
        Ok(())
    }
    pub fn train(&mut self, skill: usize, tier: u32) -> Result<(), String> {
        let rank = self.skills.get_mut(skill).ok_or("Unknown training skill")?;
        crate::content::character::progression::validate_training(rank, tier)?;
        rank.training = tier;
        self.operations.push(Transfer::Training(skill, tier));
        Ok(())
    }
    pub fn adjust(&mut self, actor: u8, delta: i64) -> Result<(), String> {
        let balance = self.gold[usize::from(actor)] + delta;
        if !(0..=i64::from(i32::MAX)).contains(&balance) {
            return Err("Insufficient gold or currency limit exceeded".into());
        }
        self.gold[usize::from(actor)] = balance;
        self.operations.push(Transfer::Gold { actor, delta });
        Ok(())
    }
    pub fn dialogue_item_side(&self, name: i32) -> Option<u8> {
        self.items
            .iter()
            .filter_map(|&(side, n, _)| {
                (n == name.unsigned_abs() && matches!(side, 1 | 2) == (name < 0)).then_some(side)
            })
            .min()
    }
    pub fn dialogue_gift(&mut self, name: u32) {
        // DIALOG_ACTION_IN searches the speaker before substitute stock. If
        // neither still owns the item, CE simply continues the dialogue.
        for side in [1, 2] {
            if let Some(entry) = self.items.iter_mut().find(|e| e.0 == side && e.1 == name) {
                self.operations.push(Transfer::DialogueGift {
                    id: entry.2.clone(),
                    from: side,
                });
                entry.0 = 0;
                break;
            }
        }
    }

    pub fn give(&mut self, name: u32, from: u8, to: u8) -> Result<(), String> {
        self.transfer(name, from, to, false)
    }

    // SAT_TRANSFER_ITEM continues on a missing object or failed insertion.
    // Other operations, including DLG hand-ins, require the transfer.
    fn transfer(&mut self, name: u32, from: u8, to: u8, optional: bool) -> Result<(), String> {
        let Some(entry) = self
            .items
            .iter_mut()
            .find(|(side, n, _)| *side == from && *n == name)
        else {
            return if optional {
                Ok(())
            } else {
                Err(format!("Source does not own item named {name}"))
            };
        };
        if optional && from == to {
            return Ok(());
        }
        self.operations.push(Transfer::Item {
            id: entry.2.clone(),
            from: entry.0,
            to,
            optional,
        });
        entry.0 = to;
        Ok(())
    }
}

fn actor(focus: u8) -> Option<u8> {
    match focus {
        0 | 21 => Some(0),
        1 => Some(1),
        _ => None,
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Attachment {
    pub owner: String,
    pub event: Event,
    pub script: i32,
    #[serde(skip)]
    pub initial: Local,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Quest(i32),
    GlobalFlag(i32),
    GlobalVariable(i32),
    LocalFlag(i32),
    Counter(i32),
}

impl Slot {
    pub(crate) fn dlg(code: &str, index: i32) -> Option<Self> {
        Some(match code {
            "qu" if quest::valid_id(index) => Self::Quest(index),
            "gf" if (0..GLOBAL_FLAGS).contains(&index) => Self::GlobalFlag(index),
            "gv" if (0..GLOBAL_VARIABLES).contains(&index) => Self::GlobalVariable(index),
            "lf" if (0..32).contains(&index) => Self::LocalFlag(index),
            // CE shifts the packed 32-bit word by 8 * index. Its x86 shift
            // count wraps at 32; original DLG files also address byte 0 as lc4.
            "lc" if index >= 0 => Self::Counter(index % 4),
            _ => return None,
        })
    }

    pub(crate) fn accepts(self, value: i32) -> bool {
        match self {
            Self::GlobalFlag(_) | Self::LocalFlag(_) => matches!(value, 0 | 1),
            Self::Quest(_) => Status::decode(value).is_some(),
            Self::Counter(_) => (0..=255).contains(&value),
            Self::GlobalVariable(_) => true,
        }
    }
}

impl State {
    // SFO_*_IN_GROUP includes the triggerer and their followers. Dialogue
    // inventories give a speaking follower side 1 instead of a second
    // inventory among sides 3+. Side 2 is substitute shop stock.
    fn player_group_wears(&self, name: u32, any: bool) -> Option<bool> {
        let facts = self.interaction.as_ref()?;
        let speaker = &facts.speaker.as_ref()?.owner;
        let mut sides = std::iter::once(0)
            .chain(self.following(speaker).then_some(1))
            .chain((3..=u8::MAX).take(facts.item_followers.len()));
        let wears = |side| facts.worn.contains(&(side, name));
        Some(if any {
            sides.any(wears)
        } else {
            sides.all(wears)
        })
    }

    pub(super) fn replace_attachment(&mut self, attachment: &Attachment, script: i32) {
        self.replacements
            .entry(attachment.owner.clone())
            .or_default()
            .insert(attachment.event, script);
    }

    fn loop_actor_dead(&self, actor: Actor, owner: &str) -> Option<bool> {
        if let Some(facts) = &self.interaction
            && let Some(speaker) = &facts.speaker
            && speaker.owner == owner
        {
            return match actor {
                Actor::Npc(id, _) => Some(*speaker.health.get(&id)? <= 0),
                Actor::Player => Some(facts.vitals[0][0] <= 0),
                _ => None,
            };
        }
        let dead = self
            .lockable_use
            .as_ref()
            .map(|u| &u.dead)
            .or_else(|| self.player_context.as_ref().map(|p| &p.dead));
        match actor {
            Actor::Npc(id, _) => {
                let dead =
                    dead.or_else(|| Some(&self.interaction.as_ref()?.item_use.as_ref()?.dead))?;
                Some(dead.contains(&id.key()))
            }
            Actor::Player => Some(dead?.contains("player")),
            _ => None,
        }
    }

    fn queue_journey(&mut self, journey: Journey) -> Result<(), String> {
        // CE executes same-map landing tiles while teleport_do still owns the PC.
        if self.teleport_pending {
            return Ok(());
        }
        if self.journey.is_some() {
            return Err("A party teleport is already pending".into());
        }
        self.journey = Some(journey);
        // A subsequent CALL_SCRIPT_IN in this invocation is relative to arrival.
        self.advance_seconds(journey.seconds);
        Ok(())
    }

    fn advance_seconds(&mut self, seconds: u64) {
        self.game_second = self.game_second.saturating_add(seconds);
        self.game_minute = self.game_second / 60;
    }

    pub(super) fn has_reputation(&self, id: i32) -> bool {
        self.reputations.iter().any(|award| award.id == id)
    }

    pub(super) fn set_reputation(&mut self, id: i32, add: bool) {
        match (self.reputations.iter().position(|a| a.id == id), add) {
            (None, true) => self.reputations.push(super::reputation::Award {
                id,
                minute: Some(self.game_minute),
            }),
            (Some(index), false) => {
                self.reputations.remove(index);
            }
            _ => return,
        }
        self.reputation_revision = self.reputation_revision.wrapping_add(1);
        self.logbook_notice.notify();
        if let Some(facts) = &mut self.interaction
            && let Some((rules, npc)) = &facts.reputation_context
            && let Some(value) = &mut facts.reaction
        {
            let adj = rules.adjustment(id, *npc);
            *value = if add {
                value.saturating_add(adj)
            } else {
                value.saturating_sub(adj)
            };
        }
    }

    pub(super) fn greeting_reputation(&mut self, reaction: i32) -> Option<i32> {
        let (rules, npc) = self.interaction.as_ref()?.reputation_context.as_ref()?;
        if self.reputations.is_empty() {
            return None;
        }
        let random = self.random.get_or_insert_with(Random::fresh);
        if random.below(100) >= 20 {
            return None;
        }
        let ids = rules.greeting_ids(&self.reputations, *npc, reaction);
        (!ids.is_empty()).then(|| ids[random.below(ids.len() as u64) as usize])
    }

    pub(super) fn actor_off(&self, id: &str, initially_off: bool) -> bool {
        initially_off ^ self.switched_off.contains(id)
    }

    pub(super) fn actor_object_flags(&self, owner: &str, original: u32) -> u32 {
        if self.invulnerability_toggles.contains(owner) {
            original ^ 0x0040_0000
        } else {
            original
        }
    }

    pub(super) fn set_player_quest(
        &mut self,
        id: i32,
        requested: Status,
        origin: impl FnOnce() -> Origin,
    ) -> Option<()> {
        let old = self.quests.status(id, false)?;
        if self
            .quests
            .set_player(id, requested, self.game_minute, origin)?
        {
            self.logbook_notice.notify();
            // CE quest_state_set_internal adjusts the quest giver only on
            // a new personal state. Resolve global overrides first, and
            // stage the change alongside the other speaker effects.
            if let Some(facts) = self.interaction.as_mut()
                && facts.reaction.is_some()
            {
                use crate::content::character::progression::Alignment;
                match self.quests.status(id, false)? {
                    Status::Accepted => facts.react(Alignment::AtLeast(41)).ok()?,
                    Status::Completed => facts.react(Alignment::Add(10)).ok()?,
                    _ => {}
                }
            }
        }
        if old < Status::Completed
            && requested == Status::Completed
            && let Some(facts) = self.interaction.as_mut()
            && let Some(rules) = &facts.quest_rules
        {
            let rule = rules.get(&id)?;
            facts.operations.push(Transfer::QuestExperience(rule.level));
            if self.quests.status(id, false) == Some(Status::Completed) {
                facts.align(crate::content::character::progression::Alignment::Add(
                    rule.alignment,
                ));
            }
        }
        Some(())
    }
    pub(super) fn learn_rumor(&mut self, id: i32, quell: bool) -> Option<()> {
        if !(1000..3000).contains(&id) {
            return None;
        }
        let changed = if quell {
            self.quelled_rumors.insert(id) && self.rumors.contains_key(&id)
        } else if let std::collections::btree_map::Entry::Vacant(slot) = self.rumors.entry(id) {
            slot.insert(self.game_minute);
            true
        } else {
            false
        };
        if changed {
            self.logbook_notice.notify();
        }
        Some(())
    }
    pub(super) fn choose_rumor(&mut self, mut ids: Vec<i32>) -> Option<i32> {
        ids.retain(|id| !self.rumors.contains_key(id) && !self.quelled_rumors.contains(id));
        if ids.is_empty() {
            return None;
        }
        let index = self
            .random
            .get_or_insert_with(Random::fresh)
            .below(ids.len() as u64);
        Some(ids[index as usize])
    }
    pub(super) fn initialize_random(&mut self) {
        self.random.get_or_insert_with(Random::fresh);
    }

    pub fn validate_maps(&self, catalog: &super::maps::Catalog) -> Result<(), String> {
        let timer_maps = self.calls.values().flatten().filter_map(|call| {
            call.scenery
                .as_ref()
                .map(|s| &s.map)
                .or_else(|| call.portal.as_ref().map(|p| &p.map))
        });
        for map in self.sector_toggles.keys().chain(timer_maps) {
            if !catalog.maps.iter().any(|entry| &entry.directory == map) {
                return Err(format!("Saved script map {map:?} is unavailable"));
            }
        }
        Ok(())
    }

    fn local(&self, attachment: &Attachment) -> Local {
        self.attachments
            .get(&attachment.owner)
            .and_then(|slots| slots.get(&attachment.event))
            .copied()
            .unwrap_or(attachment.initial)
    }

    /// An unconscious self-use may roll potency and update its own attachment,
    /// but a script with other campaign writes is not a pure restorative.
    pub(super) fn only_item_use_changed(&self, before: &Self, attachment: &Attachment) -> bool {
        let mut allowed = before.clone();
        allowed.random = self.random;
        if let Some(local) = self
            .attachments
            .get(&attachment.owner)
            .and_then(|a| a.get(&attachment.event))
        {
            allowed.set_local(attachment, *local);
        }
        *self == allowed
    }

    pub(crate) fn read(&self, attachment: &Attachment, slot: Slot) -> Option<i32> {
        match slot {
            Slot::Quest(id) => self.quests.status(id, false).map(|status| status as i32),
            Slot::GlobalFlag(index) if (0..GLOBAL_FLAGS).contains(&index) => {
                Some(i32::from(self.flags.get(&index).copied().unwrap_or(false)))
            }
            Slot::GlobalVariable(index) if (0..GLOBAL_VARIABLES).contains(&index) => {
                Some(self.variables.get(&index).copied().unwrap_or(0))
            }
            Slot::LocalFlag(index) => self.local(attachment).flag(index),
            Slot::Counter(index) => self.local(attachment).counter(index),
            _ => None,
        }
    }

    pub(crate) fn read_dialogue(&self, attachment: &Attachment, slot: Slot) -> Option<i32> {
        if let Slot::Counter(index) = slot {
            // CE's DLG accessor shifts the packed counters without the SCR byte mask.
            return (0..4)
                .contains(&index)
                .then(|| (self.local(attachment).counters >> (8 * index)) as i32);
        }
        self.read(attachment, slot)
    }

    pub(in crate::content) fn global_flag(&self, index: i32) -> bool {
        self.flags.get(&index).copied().unwrap_or(false)
    }

    pub(crate) fn set_global_flag(&mut self, index: i32) -> Result<(), String> {
        if !(0..GLOBAL_FLAGS).contains(&index) {
            return Err("Invalid starting global flag".into());
        }
        self.flags.insert(index, true);
        Ok(())
    }

    pub(crate) fn write(&mut self, attachment: &Attachment, slot: Slot, value: i32) -> Option<()> {
        self.read(attachment, slot)?;
        if !slot.accepts(value) {
            return None;
        }
        match slot {
            Slot::Quest(_) => return None,
            Slot::GlobalFlag(index) => {
                if value == 0 {
                    self.flags.remove(&index);
                } else {
                    self.flags.insert(index, true);
                }
            }
            Slot::GlobalVariable(index) => {
                if value == 0 {
                    self.variables.remove(&index);
                } else {
                    self.variables.insert(index, value);
                }
            }
            Slot::LocalFlag(index) => {
                let mut local = self.local(attachment);
                local.flags = (local.flags & !(1 << index)) | ((value as u32) << index);
                self.set_local(attachment, local);
            }
            Slot::Counter(index) => {
                let mut local = self.local(attachment);
                let shift = 8 * index;
                local.counters = (local.counters & !(255 << shift)) | ((value as u32) << shift);
                self.set_local(attachment, local);
            }
        }
        Some(())
    }

    fn write_scr(&mut self, attachment: &Attachment, slot: Slot, value: i32) -> Option<()> {
        // CE's SCR setter replaces the addressed field and ORs the shifted,
        // unmasked value into its containing word.
        match slot {
            Slot::Counter(index) if (0..4).contains(&index) => {
                let mut local = self.local(attachment);
                let shift = 8 * index;
                local.counters = (local.counters & !(255 << shift)) | ((value as u32) << shift);
                self.set_local(attachment, local);
                Some(())
            }
            Slot::GlobalFlag(index) if (0..GLOBAL_FLAGS).contains(&index) => {
                let bits = (value as u32) << (index % 32);
                self.write(attachment, slot, value & 1)?;
                // The rest of the word retains old flags and gains any bits
                // set by the value. Bits outside the word are discarded.
                let base = index / 32 * 32;
                let mut extra = bits & !(1u32 << (index % 32));
                while extra != 0 {
                    self.flags
                        .insert(base + extra.trailing_zeros() as i32, true);
                    extra &= extra - 1;
                }
                Some(())
            }
            _ => self.write(attachment, slot, value),
        }
    }

    fn set_local(&mut self, attachment: &Attachment, local: Local) {
        self.attachments
            .entry(attachment.owner.clone())
            .or_default()
            .insert(attachment.event, local);
    }

    pub(super) fn validate(&self) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        if self.reputations.iter().any(|award| !ids.insert(award.id)) {
            return Err("Duplicate saved reputation".into());
        }
        if self.calls.values().any(|batch| {
            batch.is_empty()
                || batch.iter().any(|c| {
                    c.script <= 0
                        || c.portal.as_ref().is_some_and(|p| {
                            format!("{}/{}:{}", p.map, p.record.0, p.record.1) != c.owner
                                || sector_operand(
                                    i32::try_from(p.tile.0).ok(),
                                    i32::try_from(p.tile.1).ok(),
                                ) != Some(p.record.0)
                        })
                        || c.mobile.is_some_and(|m| {
                            m.id.key() != c.owner || m.destroy.is_some_and(|(s, _)| s <= 0)
                        })
                        || c.scenery.as_ref().is_some_and(|s| {
                            s.owner() != c.owner
                                || sector_operand(
                                    i32::try_from(s.tile.0).ok(),
                                    i32::try_from(s.tile.1).ok(),
                                ) != Some(s.record.0)
                                || s.authored_art >> 28 != 4
                        })
                })
        }) {
            return Err("Invalid saved script timer".into());
        }
        if self.followers.iter().any(|(key, f)| {
            crate::sector::objects::OriginalId::parse_key(key).is_none_or(|id| id.kind != 2)
                || f.leader_level < 0
        }) {
            return Err("Invalid saved follower identity or leader level".into());
        }
        if self.flags.keys().any(|&i| !(0..GLOBAL_FLAGS).contains(&i))
            || self
                .variables
                .keys()
                .any(|&i| !(0..GLOBAL_VARIABLES).contains(&i))
        {
            return Err("Invalid saved script global index".into());
        }
        if self.sector_toggles.iter().any(|(map, ids)| {
            map.is_empty()
                || map.contains(['/', '\\'])
                || ids
                    .iter()
                    .any(|&id| crate::sector::Coordinates::from_id(id).is_none())
        }) {
            return Err("Invalid saved sector block identity".into());
        }
        self.quests.validate()
    }
}

pub(crate) struct Invocation<'a> {
    pub attachment: &'a Attachment,
    pub triggerer: Actor,
    pub position: usize,
    pub hour: u8,
    pub follows_player: Option<bool>,
    pub npc_flags: Option<u32>,
    pub locations: [Option<(u32, u32)>; 2],
    pub met: Option<bool>,
}

impl Invocation<'_> {
    fn location(&self, focus: u8) -> Option<(u32, u32)> {
        match focus {
            0 | 21 => self.locations[0],
            1 => self.locations[1],
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Actor {
    Player,
    Item(u32),
    Container,
    Mobile,
    Npc(crate::sector::objects::OriginalId, Option<u32>),
    None,
}

impl Actor {
    fn owner_key(self) -> Option<String> {
        match self {
            Self::Player => Some("player".into()),
            Self::Npc(id, _) => Some(id.key()),
            // A category or item name alone cannot identify a persistent owner.
            _ => None,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Outcome {
    Return { run_default: bool },
    Dialogue { line: i32 },
}

#[derive(Debug, Serialize)]
pub(crate) struct Execution {
    pub statement: usize,
    pub outcome: Outcome,
}

#[derive(Debug, Serialize)]
pub(crate) struct Fault {
    pub statement: Option<usize>,
    pub reason: String,
    #[serde(flatten)]
    operation: Option<OperationFault>,
}

#[derive(Debug, Serialize)]
struct OperationFault {
    opcode: u32,
    operation: &'static str,
    name: Option<&'static str>,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.statement {
            Some(index) => write!(f, "{} at statement {index}", self.reason),
            None => f.write_str(&self.reason),
        }
    }
}

pub(crate) struct Script {
    initial: Local,
    pub source: Source,
    code: Code,
}

pub(super) struct Code {
    flags: u32,
    pub statements: Vec<Statement>,
}

pub(super) struct Statement {
    pub condition: Operation,
    pub action: Operation,
    pub(super) otherwise: Operation,
}

pub(super) struct Operation {
    pub opcode: u32,
    types: [u8; 8],
    values: [i32; 8],
}

impl Operation {
    fn decode(bytes: &[u8]) -> Self {
        Self {
            opcode: word(bytes, 0),
            types: bytes[4..12].try_into().unwrap(),
            values: std::array::from_fn(|i| word(bytes, 12 + i * 4) as i32),
        }
    }

    pub fn literal(&self, index: usize) -> Option<i32> {
        (self.types[index] == 3).then_some(self.values[index])
    }

    pub fn focus(&self, index: usize) -> u8 {
        self.types[index]
    }

    fn operand(&self, index: usize) -> Option<Operand> {
        let value = self.values[index];
        Some(match self.types[index] {
            0 => Operand::State(Slot::Counter(value)),
            1 => Operand::State(Slot::GlobalVariable(value)),
            2 if (0..10).contains(&value) => Operand::Temporary(value as usize),
            3 => Operand::Literal(value),
            4 => Operand::State(Slot::GlobalFlag(value)),
            _ => return None,
        })
    }
}

fn sector_operand(x: Option<i32>, y: Option<i32>) -> Option<u64> {
    crate::sector::Coordinates {
        x: u32::try_from(x?).ok()? / 64,
        y: u32::try_from(y?).ok()? / 64,
    }
    .id()
}

fn script_destination(
    value: impl Fn(usize) -> Option<i32>,
    at: usize,
) -> Option<super::jumps::Destination> {
    Some(super::jumps::Destination {
        map: Some(value(at).filter(|n| *n >= 5000)?),
        tile: (
            value(at + 1)?.try_into().ok()?,
            value(at + 2)?.try_into().ok()?,
        ),
    })
}

enum Operand {
    State(Slot),
    Temporary(usize),
    Literal(i32),
}

fn word(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

impl Code {
    // Require the authored owner-to-PC measure and its matching "distance <= N"
    // gate. A different script revision must keep its own control flow.
    fn apply_heartbeat_range(&mut self, rule: &str) -> Option<u32> {
        let mut fields = rule.split_whitespace();
        let from = fields.next()?.parse::<usize>().ok()?;
        let at = fields.next()?.parse::<usize>().ok()?;
        let old = fields.next()?.parse::<i32>().ok()?;
        let new = fields.next()?.parse::<u32>().ok()?;
        let spread = fields.next()?.parse::<u32>().ok()?;
        let radius = new.checked_add(spread)?;
        let measure = self.statements.get(from)?;
        let Some(Operand::Temporary(distance)) = measure.action.operand(2) else {
            return None;
        };
        if fields.next().is_none()
            && from < at
            && measure.condition.opcode == 0
            && measure.action.opcode == 71
            && measure.action.focus(0) == 1
            && measure.action.focus(1) == 21
            && let Some(gate) = self.statements.get_mut(at)
            && gate.condition.opcode == 5
            && matches!(gate.condition.operand(0), Some(Operand::Temporary(n)) if n == distance)
            && gate.condition.literal(1) == Some(old)
            && gate.action.opcode == 0
            && gate.otherwise.opcode == 2
        {
            gate.condition.values[1] = new.try_into().ok()?;
            return Some(radius);
        }
        None
    }

    /// Only a distance-gated, self-detaching departure may be caught up
    /// at a scripted standpoint. Recognize the control flow, but leave the
    /// distance calculation, writes and actual teleport to the interpreter.
    pub(super) fn departure_to(
        &self,
        state: &State,
        attachment: &Attachment,
        goal: (u32, u32),
    ) -> bool {
        let rows = &self.statements[..];
        let local_set = |s: &Statement| {
            s.condition.opcode == 3
                && s.condition
                    .literal(0)
                    .and_then(|i| state.read(attachment, Slot::LocalFlag(i)))
                    == Some(1)
        };
        // A persistent local flag can skip an initializer. Never run
        // that initializer or the dialogue-only entry points remotely.
        let rows = match rows {
            [start, ..] if local_set(start) && start.action.opcode == 3 => {
                let Some(i) = start
                    .action
                    .literal(0)
                    .and_then(|v| usize::try_from(v).ok())
                else {
                    return false;
                };
                let Some([gate, tail @ ..]) = rows.get(i..) else {
                    return false;
                };
                if !local_set(gate) || gate.action.opcode != 0 || gate.otherwise.opcode != 2 {
                    return false;
                }
                tail
            }
            _ => rows,
        };
        let [measure, rest @ ..] = rows else {
            return false;
        };
        let Some(Operand::Temporary(distance)) = measure.action.operand(2) else {
            return false;
        };
        if measure.condition.opcode != 0
            || measure.action.opcode != 71
            || measure.action.focus(0) != 1
            || measure.action.focus(1) != 21
        {
            return false;
        }
        let temporary = |op: &Operation, i, expected| matches!(op.operand(i), Some(Operand::Temporary(n)) if n == expected);
        let (jump, tail) = match rest {
            [scroll, add, guard, jump, tail @ ..] if scroll.action.opcode == 90 => {
                let Some(Operand::Temporary(limit)) = scroll.action.operand(0) else {
                    return false;
                };
                if scroll.condition.opcode != 0
                    || limit == distance
                    || add.condition.opcode != 0
                    || add.action.opcode != 11
                    || !temporary(&add.action, 0, limit)
                    || !temporary(&add.action, 1, limit)
                    || !matches!(add.action.literal(2), Some(0..))
                    || guard.condition.opcode != 5
                    || !temporary(&guard.condition, 0, limit)
                    || !temporary(&guard.condition, 1, distance)
                    || guard.action.opcode != 0
                    || guard.otherwise.opcode != 2
                    || jump.condition.opcode != 0
                {
                    return false;
                }
                (jump, tail)
            }
            [jump, tail @ ..]
                if jump.condition.opcode == 5
                    && matches!(jump.condition.literal(0), Some(0..))
                    && temporary(&jump.condition, 1, distance)
                    && jump.otherwise.opcode == 2 =>
            {
                (jump, tail)
            }
            _ => return false,
        };
        if jump.action.opcode != 44
            || jump.action.focus(0) != 1
            || script_destination(|i| jump.action.literal(i), 1).is_none_or(|d| d.tile != goal)
        {
            return false;
        }
        let tail = match tail {
            [count, rest @ ..]
                if count.condition.opcode == 0
                    && count.action.opcode == 12
                    && count.action.focus(0) == 1
                    && count.action.focus(1) == 1
                    && count.action.values[0] == count.action.values[1]
                    && count.action.literal(2) == Some(1) =>
            {
                rest
            }
            _ => tail,
        };
        matches!(tail, [detach, end, ..] if detach.condition.opcode == 0 && detach.action.opcode == 5
            && end.condition.opcode == 0 && end.action.opcode == 2)
    }

    /// An initial global choice either hides and detaches the placed
    /// actor or kills it. Neither arm consults the PC or nearby actors.
    pub(super) fn placement_choice(&self) -> bool {
        let [test, hide, detach, stop, kill, end] = self.statements.as_slice() else {
            return false;
        };
        test.condition.opcode == 4
            && matches!(
                test.condition.operand(0),
                Some(Operand::State(Slot::GlobalFlag(_)))
            )
            && test.condition.literal(1) == Some(1)
            && test.action.opcode == 0
            && test.otherwise.opcode == 3
            && test.otherwise.literal(0) == Some(4)
            && [hide, detach, stop, kill, end]
                .iter()
                .all(|r| r.condition.opcode == 0)
            && hide.action.opcode == 56
            && hide.action.focus(0) == 1
            && detach.action.opcode == 5
            && stop.action.opcode == 1
            && kill.action.opcode == 58
            && kill.action.focus(0) == 1
            && end.action.opcode == 2
    }

    /// Some temporary Dialog attachments have a silent re-entry path
    /// consisting solely of a literal script change followed by return.
    pub(super) fn entry_redirect(&self) -> Option<i32> {
        let mut rows = self
            .statements
            .iter()
            .skip_while(|s| s.condition.opcode == 0 && s.action.opcode == 0);
        let change = rows.next()?;
        let end = rows.next()?;
        if self.flags == 0
            && change.condition.opcode == 0
            && change.action.opcode == 6
            && end.condition.opcode == 0
            && end.action.opcode == 1
        {
            change.action.literal(0).filter(|id| *id > 0)
        } else {
            None
        }
    }

    pub(super) fn heals_recipient_fatigue(&self) -> bool {
        self.statements.iter().any(|row| {
            [&row.action, &row.otherwise]
                .iter()
                .any(|op| op.opcode == 76 && op.focus(0) == 12)
        })
    }

    pub(super) fn loops_over_actors(&self) -> bool {
        self.statements
            .iter()
            .flat_map(|r| [&r.action, &r.otherwise])
            .any(|op| op.opcode == 18 && op.focus(0) == 8)
    }

    pub(super) fn loops_over_scenery(&self) -> bool {
        self.statements
            .iter()
            .flat_map(|r| [&r.action, &r.otherwise])
            .any(|op| op.opcode == 18 && op.focus(0) == 15)
    }

    pub(super) fn loops_over_portals(&self) -> bool {
        self.statements
            .iter()
            .flat_map(|r| [&r.action, &r.otherwise])
            .any(|op| op.opcode == 18 && op.focus(0) == 19)
    }

    pub(super) fn trap_flags(&self) -> Option<u32> {
        (self.flags & 3 != 0).then_some(self.flags)
    }

    pub(super) fn opens_document(&self) -> bool {
        self.statements.iter().any(|row| {
            [&row.action, &row.otherwise]
                .iter()
                .any(|op| matches!(op.opcode, 64 | 65 | 114))
        })
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let header = bytes.get(..64).ok_or("truncated script header")?;
        let (rows, tail) = bytes[64..].as_chunks::<132>();
        if !tail.is_empty() || rows.len() != word(header, 52) as usize {
            return Err("invalid script length");
        }
        Ok(Self {
            flags: word(header, 48),
            statements: rows
                .iter()
                .map(|row| Statement {
                    condition: Operation::decode(&row[..44]),
                    action: Operation::decode(&row[44..88]),
                    otherwise: Operation::decode(&row[88..]),
                })
                .collect(),
        })
    }

    pub fn check_flags(&self) -> Result<(), Fault> {
        // Trap, auto-removal, speech eligibility and movement-trigger flags
        // have effects outside this interpreter's supported event lifecycle.
        if self.flags != 0 {
            return Err(Fault {
                statement: None,
                operation: None,
                reason: format!("unsupported script flags {:#x}", self.flags),
            });
        }
        Ok(())
    }
}

pub(super) fn path(vfs: &Vfs, id: i32) -> Result<String, String> {
    let prefix = format!("scr/{id:05}");
    let paths: Vec<_> = vfs
        .paths_with_prefix(&prefix)
        .into_iter()
        .filter(|path| path.ends_with(".scr") && !path[prefix.len()..].contains('/'))
        .collect();
    let [path] = paths.as_slice() else {
        return Err(format!("missing or ambiguous script {id}"));
    };
    Ok((*path).to_owned())
}

impl Script {
    pub(super) fn surrender_speech(&self) -> bool {
        self.code.flags & 0x10 != 0
    }

    pub(super) fn death_speech(&self) -> bool {
        self.code.flags & 8 != 0
    }

    pub(crate) fn load(vfs: &mut Vfs, id: i32) -> Result<Self, String> {
        Self::load_path(vfs, &path(vfs, id)?)
    }

    /// Apply RS encounter ranges only to cached NPC callbacks. A replacement
    /// script owns its own distances. Never change the distance operation.
    pub(super) fn heartbeat_range(&mut self, vfs: &mut Vfs, id: i32) -> Option<u32> {
        if self.source.mod_id.is_some()
            || self.source.loose_path.is_some()
            || !self.code.statements.iter().any(|r| r.action.opcode == 71)
        {
            return None;
        }
        let rules = match super::load_mes(vfs, "rules/rs_heartbeat_ranges.mes") {
            Ok(table) => table.mes,
            Err(super::Error::Resource {
                error: crate::vfs::Error::NotFound(_),
                ..
            }) => crate::mes::Mes::parse(include_bytes!("../../rules/rs_heartbeat_ranges.mes"))
                .expect("invalid embedded heartbeat ranges"),
            Err(error) => {
                eprintln!("Using original heartbeat ranges: {error}");
                return None;
            }
        };
        self.code.apply_heartbeat_range(rules.get(id)?)
    }

    pub(super) fn load_path(vfs: &mut Vfs, path: &str) -> Result<Self, String> {
        let (source, bytes) =
            read_bounded(vfs, path, crate::mes::MAX_INPUT_BYTES).map_err(|e| e.to_string())?;
        let code =
            Code::decode(&bytes).map_err(|error| format!("{path} from {source}: {error}"))?;
        Ok(Self {
            source,
            code,
            initial: Local::from_attachment(&bytes),
        })
    }

    pub(super) fn structure(&self) -> serde_json::Value {
        serde_json::json!({
            "status": "decoded",
            "statements": self.code.statements.len(),
            "flags": self.code.flags,
        })
    }

    pub(super) fn code(&self) -> &Code {
        &self.code
    }

    /// The caller supplies staged state and publishes it after the enclosing
    /// interaction (including any requested dialogue transition) succeeds.
    pub(crate) fn execute(
        &self,
        invocation: &Invocation<'_>,
        state: &mut State,
    ) -> Result<Execution, Fault> {
        self.code
            .run(invocation, View::Writable(state), &self.source)
    }

    pub(crate) fn execute_in(
        &self,
        vfs: &mut Vfs,
        invocation: &Invocation<'_>,
        state: &mut State,
    ) -> Result<Execution, Fault> {
        self.execute_with_stats(vfs, invocation, state, None)
    }

    pub(super) fn execute_with_stats(
        &self,
        vfs: &mut Vfs,
        invocation: &Invocation<'_>,
        state: &mut State,
        player_stats: Option<&[Option<i32>; 28]>,
    ) -> Result<Execution, Fault> {
        self.code.run_with(
            invocation,
            invocation.attachment,
            View::Writable(state),
            &self.source,
            &mut Calls {
                vfs: Some(vfs),
                event: invocation.attachment.event,
                player_stats,
                areas: BTreeMap::new(),
                remaining: STEP_BUDGET,
                depth: 0,
            },
        )
    }
    pub(crate) fn inspect(
        &self,
        invocation: &Invocation<'_>,
        state: &State,
    ) -> Result<Execution, Fault> {
        self.code
            .run(invocation, View::ReadOnly(state), &self.source)
    }

    pub(super) fn inspect_unlock(
        &self,
        invocation: &Invocation<'_>,
        state: &State,
        unlock: &mut PortalUnlock,
    ) -> Result<Execution, Fault> {
        self.code
            .run(invocation, View::Unlock(state, unlock), &self.source)
    }
}

enum View<'a> {
    Writable(&'a mut State),
    ReadOnly(&'a State),
    Unlock(&'a State, &'a mut PortalUnlock),
}

impl View<'_> {
    fn state(&self) -> &State {
        match self {
            Self::Writable(state) => state,
            Self::ReadOnly(state) | Self::Unlock(state, _) => state,
        }
    }

    fn write(&mut self, attachment: &Attachment, slot: Slot, value: i32) -> Option<()> {
        match self {
            Self::Writable(state) => state.write(attachment, slot, value),
            Self::ReadOnly(_) | Self::Unlock(..) => None,
        }
    }
    fn assign(
        &mut self,
        attachment: &Attachment,
        target: Operand,
        value: i32,
        temporaries: &mut [i32; 10],
    ) -> Option<()> {
        match target {
            Operand::State(slot) => match self {
                Self::Writable(state) => state.write_scr(attachment, slot, value),
                Self::ReadOnly(_) | Self::Unlock(..) => None,
            },
            Operand::Temporary(index) => {
                temporaries[index] = value;
                Some(())
            }
            // CE ignores writes to an immediate operand.
            Operand::Literal(_) => Some(()),
        }
    }

    fn draw_below(&mut self, limit: u64) -> Option<u64> {
        match self {
            Self::Writable(state) => Some(state.random.as_mut()?.below(limit)),
            Self::ReadOnly(_) | Self::Unlock(..) => None,
        }
    }
}

fn read(
    operand: Option<Operand>,
    view: &View<'_>,
    attachment: &Attachment,
    temporaries: &[i32; 10],
) -> Option<i32> {
    match operand? {
        Operand::State(slot) => view.state().read(attachment, slot),
        Operand::Temporary(index) => Some(temporaries[index]),
        Operand::Literal(value) => Some(value),
    }
}

struct Calls<'a> {
    vfs: Option<&'a mut Vfs>,
    event: Event,
    player_stats: Option<&'a [Option<i32>; 28]>,
    areas: BTreeMap<(u32, u32), i32>,
    remaining: usize,
    depth: usize,
}

impl Calls<'_> {
    fn execute_attached(
        &mut self,
        invocation: &Invocation<'_>,
        state: &mut State,
    ) -> Result<Execution, String> {
        if self.depth >= 32 {
            return Err("Nested script call depth exhausted".into());
        }
        let script = Script::load(
            self.vfs
                .as_deref_mut()
                .ok_or("Nested script resources unavailable")?,
            invocation.attachment.script,
        )?;
        // CE checks the target's speech permissions even when an SCR calls Dialog.
        if invocation.attachment.event == Event::Dialogue
            && state.interaction.as_ref().is_some_and(|facts| {
                facts.attachee_dead == Some(true) && !script.death_speech()
                    || facts.surrendered && !script.surrender_speech()
            })
        {
            return Ok(Execution {
                statement: invocation.position,
                outcome: Outcome::Return { run_default: true },
            });
        }
        self.depth += 1;
        let result = script.code.run_with(
            invocation,
            invocation.attachment,
            View::Writable(state),
            &script.source,
            self,
        );
        self.depth -= 1;
        result.map_err(|e| format!("{}: {e}", script.source))
    }
}

/// CE snapshots the selected arm's object list when SAT_LOOP_FOR executes.
struct ObjectLoop {
    start: usize,
    index: usize,
    single: bool,
    targets: LoopTargets,
}

enum LoopTargets {
    Actors(Vec<Actor>),
    Scenery(usize),
    Containers(usize),
    Portals(Vec<usize>),
}

impl ObjectLoop {
    fn new(
        start: usize,
        focus: u8,
        owner: Option<&str>,
        triggerer: Actor,
        state: &State,
    ) -> Option<Self> {
        let targets = match focus {
            8 => {
                let nearby: &[Actor] = if owner.is_none() {
                    &[]
                } else if let Some((_, actors)) = state
                    .actor_vicinity
                    .as_ref()
                    .filter(|(origin, _)| Some(origin.as_str()) == owner)
                {
                    actors
                } else if owner == Some("player") {
                    &state.player_context.as_ref()?.vicinity
                } else if let Some(s) = state.interaction.as_ref().and_then(|i| i.speaker.as_ref())
                {
                    (Some(s.owner.as_str()) == owner).then_some(&s.vicinity)?
                } else {
                    &state.heartbeat.as_ref()?.vicinity
                };
                LoopTargets::Actors(nearby.iter().copied().take(100).collect())
            }
            2 | 13 if triggerer == Actor::Player => {
                let mut group = state
                    .followers
                    .iter()
                    .filter(|(_, f)| !f.waiting && !f.dead)
                    .filter_map(|(id, f)| {
                        Some(Actor::Npc(
                            crate::sector::objects::OriginalId::parse_key(id)?,
                            Some(f.name),
                        ))
                    })
                    .take(100)
                    .collect::<Vec<_>>();
                if focus == 13 {
                    group.push(triggerer);
                }
                LoopTargets::Actors(group)
            }
            15 => LoopTargets::Scenery(state.scenery.as_ref()?.names.len().min(100)),
            19 => LoopTargets::Portals(
                state
                    .portals
                    .as_ref()?
                    .iter()
                    .enumerate()
                    .filter_map(|(i, p)| (!p.off).then_some(i))
                    .take(100)
                    .collect(),
            ),
            17 => {
                let count = if let Some(item) = &state.item_event {
                    item.container_names.len()
                } else {
                    state.interaction.as_ref()?.containers.len()
                };
                LoopTargets::Containers(count.min(100))
            }
            _ => return None,
        };
        Some(Self {
            start,
            index: 0,
            single: false,
            targets,
        })
    }

    fn len(&self) -> usize {
        match &self.targets {
            LoopTargets::Actors(actors) => actors.len(),
            LoopTargets::Portals(indices) => indices.len(),
            LoopTargets::Scenery(n) | LoopTargets::Containers(n) => *n,
        }
    }

    fn actor(&self) -> Option<Actor> {
        match &self.targets {
            LoopTargets::Actors(actors) => actors.get(self.index).copied(),
            _ => None,
        }
    }
}

impl Code {
    fn loop_end(&self, start: usize) -> Option<usize> {
        self.statements[start..]
            .iter()
            .position(|row| row.condition.opcode == 0 && row.action.opcode == 19)
            .map(|offset| start + offset)
    }

    fn run(
        &self,
        input: &Invocation<'_>,
        view: View<'_>,
        source: &Source,
    ) -> Result<Execution, Fault> {
        self.run_with(
            input,
            input.attachment,
            view,
            source,
            &mut Calls {
                vfs: None,
                event: input.attachment.event,
                player_stats: None,
                areas: BTreeMap::new(),
                remaining: STEP_BUDGET,
                depth: 0,
            },
        )
    }
    fn run_with(
        &self,
        input: &Invocation<'_>,
        locals: &Attachment,
        mut view: View<'_>,
        source: &Source,
        calls: &mut Calls<'_>,
    ) -> Result<Execution, Fault> {
        // Death/surrender speech flags grant permission to talk to additional
        // actors in CE. Normal talk eligibility is checked before dispatch.
        let allowed_flags = match input.attachment.event {
            Event::Dialogue | Event::Standalone => 8 | 16,
            Event::Tile => 0x100,
            Event::Use if self.trap_flags().is_some() => 0xe7,
            _ => 0,
        };
        if self.flags & !allowed_flags != 0 {
            self.check_flags()?;
        }
        let mut pc = input.position;
        let attachment = input.attachment;
        let heartbeat_event = matches!(attachment.event, Event::FirstHeartbeat | Event::Heartbeat);
        let mut input = Invocation { ..*input };
        let initial_hour = input.hour;
        let initial_game_hour = view.state().game_second / 3600;
        let mut attachee = attachment.owner.clone();
        let mut extra_is_written = false;
        let mut temporaries = [0; 10];
        let mut loop_state: Option<ObjectLoop> = None;
        // CE keeps current_loop_obj after LOOP_BREAK and after the last iteration.
        let mut last_loop: Option<ObjectLoop> = None;
        while calls.remaining > 0 {
            let hours = (view.state().game_second / 3600).saturating_sub(initial_game_hour);
            input.hour = ((u64::from(initial_hour) + hours) % 24) as u8;
            calls.remaining -= 1;
            let fault = |reason| Fault {
                statement: Some(pc),
                operation: None,
                reason,
            };
            let operation_fault = |operation, opcode, name| Fault {
                operation: Some(OperationFault {
                    opcode,
                    operation,
                    name,
                }),
                ..fault(match name {
                    Some(name) => format!("unsupported SCR {operation} {name} (opcode {opcode})"),
                    None => format!("unresolved script {operation} {opcode}"),
                })
            };
            let row = self
                .statements
                .get(pc)
                .ok_or_else(|| fault("script branch outside resource".into()))?;
            let value =
                |op: &Operation, index| read(op.operand(index), &view, locals, &temporaries);
            // Buy-object predicates receive the offered item as triggerer.
            let actor = |focus| {
                if focus == 1 && attachee == "player" {
                    Some(0)
                } else if focus == 0 && attachment.event == Event::CaughtThief {
                    Some(1)
                } else if focus == 0 && !matches!(input.triggerer, Actor::Player) {
                    None
                } else {
                    actor(focus)
                }
            };
            let extra_target = |focus| {
                focus == 12
                    && view
                        .state()
                        .interaction
                        .as_ref()
                        .is_some_and(|i| i.item_use.is_some())
            };
            let cond = &row.condition;
            let current_actor = loop_state.as_ref().and_then(ObjectLoop::actor);
            let player_tile = || {
                (input.triggerer == Actor::Player)
                    .then_some(input.locations[0])
                    .flatten()
                    .or_else(|| view.state().heartbeat.as_ref()?.player_tile)
                    .or_else(|| view.state().player_context.as_ref()?.tile)
            };
            let actor_target = |focus| {
                let subject = match focus {
                    0 => input.triggerer,
                    1 if attachee == "player" => Actor::Player,
                    1 if matches!(input.triggerer, Actor::Npc(id, _) if id.key() == attachee) => {
                        input.triggerer
                    }
                    1 => {
                        let mobile = view.state().interaction.as_ref()?.mobile.as_ref()?;
                        (mobile.id.key() == attachee)
                            .then_some(Actor::Npc(mobile.id, mobile.name))?
                    }
                    10 => current_actor?,
                    21 => Actor::Player,
                    _ => return None,
                };
                match subject {
                    Actor::Player => Some(None),
                    Actor::Npc(id, _) => Some(Some(id)),
                    _ => None,
                }
            };
            let portal_index = loop_state
                .as_ref()
                .and_then(|active| match &active.targets {
                    LoopTargets::Portals(indices) => indices.get(active.index).copied(),
                    _ => None,
                });
            let dialogue_target = |focus| match focus {
                10 => match current_actor? {
                    Actor::Npc(id, _) => Some(Some(id)),
                    Actor::Player => Some(None),
                    _ => None,
                },
                0 | 21 if actor(focus) == Some(0) => Some(None),
                _ => None,
            };
            // NPCs and items can be valid focus objects but cannot hold player awards.
            let local_pc = |focus, condition: bool| match focus {
                21 => Some(true),
                0 | 4 | 5 => Some(matches!(input.triggerer, Actor::Player)),
                1 => Some(attachee == "player"),
                2 | 3 | 15..=20 | 22 | 23 => Some(false),
                6 | 7 | 13 | 14 => Some(
                    matches!(input.triggerer, Actor::Player)
                        && (!condition
                            || matches!(focus, 7 | 14)
                            || !view
                                .state()
                                .followers
                                .values()
                                .any(|f| !f.waiting && !f.dead)),
                ),
                8 | 9 => view.state().heartbeat.as_ref().map(|h| {
                    h.vicinity.contains(&Actor::Player)
                        && (!condition || focus == 9 || h.vicinity.len() == 1)
                }),
                12 if extra_target(focus) => Some(
                    view.state()
                        .interaction
                        .as_ref()?
                        .item_use
                        .as_ref()?
                        .extra
                        .as_ref()
                        .is_some_and(|(key, _)| key == "player"),
                ),
                10 => loop_state
                    .as_ref()
                    .map(|_| current_actor == Some(Actor::Player)),
                _ => None,
            };
            let test = match cond.opcode {
                0 => Some(true), // SCT_TRUE
                1 => Some((6..18).contains(&input.hour)),
                2 => actor(cond.focus(0))
                    .zip(value(cond, 1))
                    .and_then(|(side, n)| {
                        Some(
                            view.state().interaction.as_ref()?.gold[usize::from(side)]
                                >= i64::from(n),
                        )
                    }),
                11 if actor(cond.focus(0)) == Some(0) => {
                    view.state().interaction.as_ref().map(|s| s.bad_associates)
                }
                12..=16 => view
                    .state()
                    .interaction
                    .as_ref()
                    .and_then(|s| match actor_target(cond.focus(0))? {
                        None => s.spell_flags,
                        Some(id) => s.actor_spell_flags.get(&id).copied(),
                    })
                    .map(|flags| {
                        flags
                            & match cond.opcode {
                                12 => 0x20000,
                                13 => 0x80000,
                                14 => 0x3c,
                                15 => 1,
                                _ => 0x40000,
                            }
                            != 0
                    }),
                21 if matches!(cond.focus(0), 0 | 21) && attachment.event == Event::Tile => {
                    value(cond, 1).and_then(|name| {
                        let worn = if cond.focus(0) == 21 {
                            view.state().player_worn.as_ref()?
                        } else {
                            view.state().tile_worn.as_ref()?
                        };
                        Some(worn.contains(&u32::try_from(name).ok()?))
                    })
                }
                21 if matches!(cond.focus(0), 13 | 14) && input.triggerer == Actor::Player => {
                    value(cond, 1).and_then(|name| {
                        view.state().player_group_wears(u32::try_from(name).ok()?, cond.focus(0) == 14)
                    })
                }
                21 => actor(cond.focus(0))
                    .zip(value(cond, 1))
                    .and_then(|(side, name)| {
                        Some(
                            view.state()
                                .interaction
                                .as_ref()?
                                .worn
                                .contains(&(side, u32::try_from(name).ok()?)),
                        )
                    }),
                17 if actor(cond.focus(0)) == Some(0) && view.state().examiner_items.is_some() => {
                    value(cond, 1).and_then(|n| Some(view.state().examiner_items.as_ref()?.contains(&u32::try_from(n).ok()?)))
                }
                17 => {
                    actor(cond.focus(0))
                        .zip(value(cond, 1))
                        .and_then(|(side, n)| {
                            Some(
                                view.state().interaction.as_ref()?.items.iter().any(
                                    |(s, name, _)| *s == side && i64::from(*name) == i64::from(n),
                                ),
                            )
                        })
                }
                3 => value(cond, 0)
                    .and_then(|index| view.state().read(locals, Slot::LocalFlag(index)))
                    .map(|v| v != 0),
                4 | 5 => value(cond, 0)
                    .zip(value(cond, 1))
                    .map(|(a, b)| if cond.opcode == 4 { a == b } else { a <= b }),
                6 if matches!(cond.focus(0), 0 | 1 | 21) => {
                    // CE quest_state_get falls back to global state for a non-PC object.
                    let global = local_pc(cond.focus(0), true) == Some(false);
                    value(cond, 1)
                        .zip(value(cond, 2))
                        .and_then(|(id, expected)| {
                            view.state()
                                .quests
                                .status(id, global)
                                .map(|status| status as i32 == expected)
                        })
                }
                7 => value(cond, 0)
                    .zip(value(cond, 1))
                    .and_then(|(id, expected)| {
                        view.state()
                            .quests
                            .status(id, true)
                            .map(|status| status as i32 == expected)
                    }),
                // reaction_met_before returns true for identical objects, then
                // requires an NPC first and a PC second. The order matters.
                10 if actor(cond.focus(0)) == Some(0) && matches!(cond.focus(1), 0 | 1 | 21) =>
                    Some(actor(cond.focus(1)) == Some(0)),
                10 if cond.focus(0) == 1 && matches!(cond.focus(1), 0 | 21) => input.met,
                22 if cond.focus(0) == 1 && attachment.event == Event::Standalone
                    && attachee == attachment.owner => view.state().timer_owner_dead,
                22 if cond.focus(0) == 1 => view
                    .state()
                    .interaction
                    .as_ref()
                    .and_then(|f| f.attachee_dead),
                8 | 9 => local_pc(cond.focus(0), true)
                    .zip(value(cond, 1))
                    .map(|(pc, id)| {
                        pc && if cond.opcode == 8 {
                            view.state().blessings.iter().any(|a| a.id == id)
                        } else {
                            view.state().curses.iter().any(|a| a.id == id)
                        }
                    }),
                33 => local_pc(cond.focus(0), true)
                    .zip(value(cond, 1))
                    .map(|(pc, id)| pc && view.state().has_reputation(id)),
                27 if cond.focus(0) == 1 => view
                    .state()
                    .heartbeat
                    .as_ref()
                    .map(|h| view.state().actor_off(&attachment.owner, h.initially_off)),
                30 if cond.focus(0) == 1 => view.state().heartbeat.as_ref().map(|h|
                    view.state().actor_object_flags(&attachee,h.object_flags)&0x0040_0000 != 0),
                20 if cond.focus(0) == 1 => actor_target(1).and_then(|id| {
                    let name = match input.triggerer {
                        Actor::Npc(who,name) if Some(who)==id => name,
                        _ => view.state().interaction.as_ref()?.mobile.as_ref()?.name,
                    };
                    Some(name.is_some() && name==u32::try_from(value(cond,1)?).ok())
                }),
                28 if cond.focus(0)==1 && actor(cond.focus(1))==Some(0) => view.state().interaction.as_ref().and_then(|i|i.sees_player),
                31 if cond.focus(0) == 1 => view
                    .state()
                    .heartbeat
                    .as_ref()
                    .and_then(|h| h.attachee_in_combat),
                31 if actor(cond.focus(0)) == Some(0) => view.state().heartbeat.as_ref()
                    .and_then(|h| h.player_in_combat),
                20 if cond.focus(0) == 12
                    && (extra_target(12) || attachment.event == Event::Standalone) =>
                {
                    let name = view
                        .state()
                        .interaction
                        .as_ref()
                        .and_then(|i| i.item_use.as_ref()?.extra.as_ref()?.1);
                    value(cond, 1).map(|n| name.is_some_and(|name| i64::from(name) == i64::from(n)))
                }
                36 if cond.focus(0)==1 && calls.depth==0 => view.state().lockable_use.as_ref().and_then(|u|u.portal.as_ref().map(|_|u.open)),
                36 if cond.focus(0) == 10 => portal_index.and_then(|i| {
                    let p = view.state().portals.as_ref()?.get(i)?;
                    Some(p.open ^ p.toggled)
                }),
                26 if cond.focus(0)==10 && current_actor==Some(Actor::Player) && view.state().heartbeat.is_some() =>
                    view.state().heartbeat.as_ref().map(|h|h.player_in_dialogue || view.state().speeches.iter().any(|s|s.dialogue)),
                26 if view.state().lockable_use.is_some() => {
                    let talking = &view.state().lockable_use.as_ref().unwrap().talking;
                    match dialogue_target(cond.focus(0)) {
                        Some(None) => Some(talking.is_some()),
                        Some(Some(id)) => Some(talking.as_ref() == Some(&id.key())),
                        None => None,
                    }
                }
                22 if cond.focus(0) == 10 => current_actor.and_then(|actor| view.state().loop_actor_dead(actor, &attachee)),
                20 if cond.focus(0) == 10 => loop_state.as_ref().and_then(|active| {
                    let state = view.state();
                    let name = match active.targets {
                        LoopTargets::Actors(_) => match current_actor? {
                            Actor::Npc(_, name) => name,
                            Actor::Player => None,
                            _ => return None,
                        },
                        LoopTargets::Scenery(_) => {
                            state.scenery.as_ref()?.names.get(active.index).copied()
                        }
                        LoopTargets::Portals(_) => state.portals.as_ref()?.get(portal_index?)?.name,
                        LoopTargets::Containers(_) => if let Some(event) = &state.item_event {
                            event.container_names.get(active.index).copied()
                        } else {
                            Some(state.interaction.as_ref()?.containers.get(active.index)?.1)
                        },
                    };
                    Some(name == u32::try_from(value(cond, 1)?).ok() && name.is_some())
                }),
                20 if cond.focus(0) == 0 => match input.triggerer {
                    Actor::Item(name) => value(cond, 1).map(|n| i64::from(n) == i64::from(name)),
                    Actor::Npc(_, name) => value(cond, 1)
                        .map(|n| name.is_some_and(|name| i64::from(name) == i64::from(n))),
                    Actor::Player | Actor::Container | Actor::None => Some(false),
                    Actor::Mobile => None,
                },
                18 if cond.focus(0) == 0 && actor(cond.focus(1)) == Some(0) => match input.triggerer {
                    Actor::Player => Some(false),
                    Actor::Npc(id, _) if view.state().followers.contains_key(&id.key()) => Some(true),
                    Actor::Npc(..) => view.state().interaction.as_ref().and_then(|i| i.triggerer_follows_pc),
                    _ => None,
                },
                18 if cond.focus(0) == 1 && actor(cond.focus(1)) == Some(0) => Some(
                    view.state().followers.contains_key(&attachment.owner)
                        || input.follows_player.unwrap_or(false),
                ),
                18 if cond.focus(0) == 10 && actor(cond.focus(1)) == Some(0) => match current_actor
                {
                    Some(Actor::Npc(id, _)) => {
                        let key = id.key();
                        if view.state().followers.contains_key(&key) {
                            Some(true)
                        } else {
                            view.state().interaction.as_ref()
                                .and_then(|i| i.speaker.as_ref())
                                .map(|s| s.player_controlled.contains(&key))
                        }
                    }
                    Some(Actor::Player) => Some(false),
                    _ => None,
                },
                23 if actor(cond.focus(0)) == Some(0) => view
                    .state()
                    .interaction
                    .as_ref()
                    .and_then(|i| i.stats[15])
                    .map(|limit| view.state().follower_count() >= limit.max(0) as usize),
                25 if cond.focus(0) == 1 => view.state().interaction.as_ref().map(|i| i.surrendered),
                52 if cond.focus(0) == 1 => Some(
                    view.state()
                        .followers
                        .get(&attachment.owner)
                        .is_some_and(|f| f.waiting),
                ),
                52 if cond.focus(0) == 10 => current_actor.map(|object| {
                    matches!(object, Actor::Npc(id, _) if view.state().followers.get(&id.key()).is_some_and(|f| f.waiting))
                }),
                46 => value(cond, 0)
                    .and_then(|n| u8::try_from(n).ok())
                    .map(|id| view.state().disabled_generators.contains(&id)),
                45 => sector_operand(value(cond, 0), value(cond, 1)).and_then(|id| {
                    let (map, base) = view.state().sector_map.as_deref()?;
                    Some(
                        base.contains(&id)
                            ^ view
                                .state()
                                .sector_toggles
                                .get(map)
                                .is_some_and(|set| set.contains(&id)),
                    )
                }),
                34 => input
                    .location(cond.focus(0))
                    .zip(value(cond, 1))
                    .zip(value(cond, 2).zip(value(cond, 3)))
                    .map(|(((obj_x, obj_y), range), (x, y))| {
                        let dx = (i64::from(obj_x) - i64::from(x)).abs();
                        let dy = (i64::from(obj_y) - i64::from(y)).abs();
                        dx.max(dy) <= i64::from(range)
                    }),
                40 if actor(cond.focus(0)) == Some(0) => {
                    value(cond, 1).map(|id| view.state().rumors.contains_key(&id))
                }
                41 => value(cond, 0).map(|id| view.state().quelled_rumors.contains(&id)),
                39 if cond.focus(0) == 1 => Some(
                    view.state().jilted.contains(&attachment.owner)
                        || !view.state().followers.contains_key(&attachment.owner)
                            && input.npc_flags.is_some_and(|flags| flags & 0x20 != 0),
                ),
                43 => value(cond, 0)
                    .and_then(|index| view.state().read(locals, Slot::GlobalFlag(index)))
                    .map(|v| v != 0),
                _ => None,
            }
            .ok_or_else(|| {
                let name = match cond.opcode {
                    10 => Some("SCT_OBJ_MET_PC_BEFORE"),
                    34 => Some("SCT_OBJ_WITHIN_RANGE"),
                    _ => None,
                };
                operation_fault("condition", cond.opcode, name)
            })?;
            let action = if test { &row.action } else { &row.otherwise };
            let unresolved = || {
                let name = match action.opcode {
                    21 => Some("SAT_CRITTER_FOLLOW"),
                    29 => Some("SAT_GET_REACTION"),
                    33 => Some("SAT_GET_STAT"),
                    _ => None,
                };
                operation_fault("action", action.opcode, name)
            };
            let outcome = match action.opcode {
                0 => None,
                32 | 70 => {
                    let side = usize::from(actor(action.focus(0)).ok_or_else(unresolved)?);
                    let facts = view.state().interaction.as_ref().ok_or_else(unresolved)?;
                    let appearance = match action.opcode {
                        32 if side == 0 => facts.player_armor.map(|armor| armor as i32),
                        70 => facts.weapon_types[side],
                        _ => None,
                    }
                    .ok_or_else(unresolved)?;
                    view.assign(
                        locals,
                        action.operand(1).ok_or_else(unresolved)?,
                        appearance,
                        &mut temporaries,
                    )
                    .ok_or_else(unresolved)?;
                    None
                }
                25..=28 => {
                    if local_pc(action.focus(1), false).ok_or_else(unresolved)? {
                        let id = value(action, 0).ok_or_else(unresolved)?;
                        let View::Writable(state) = &mut view else {
                            return Err(unresolved());
                        };
                        let kind = if action.opcode <= 26 {
                            AwardKind::Blessing
                        } else {
                            AwardKind::Curse
                        };
                        state.set_award(kind, id, matches!(action.opcode, 25 | 27));
                    }
                    None
                }
                72 | 73 => {
                    if local_pc(action.focus(0), false).ok_or_else(unresolved)? {
                        let id = value(action, 1).ok_or_else(unresolved)?;
                        let View::Writable(state) = &mut view else {
                            return Err(unresolved());
                        };
                        state.set_reputation(id, action.opcode == 72);
                    }
                    None
                }
                64 | 65 | 114 => {
                    use super::written::{Kind, Request};
                    let start = value(action, 0).ok_or_else(unresolved)?;
                    if actor(action.focus(1)) == Some(0) {
                        let View::Writable(state) = &mut view else {
                            return Err(unresolved());
                        };
                        state.written = Some(Request {
                            kind: match action.opcode {
                                64 => Kind::Book,
                                65 => Kind::Image,
                                _ => Kind::Plaque,
                            },
                            start,
                            vendigroth: false,
                        });
                    }
                    None
                }
                1 | 2 => Some(Outcome::Return {
                    run_default: action.opcode == 2,
                }),
                3 => {
                    pc = usize::try_from(value(action, 0).ok_or_else(unresolved)?)
                        .map_err(|_| fault("negative script branch".into()))?;
                    continue;
                }
                4 if attachment.event == Event::Dialogue
                    && matches!(input.triggerer, Actor::Player) =>
                {
                    let line = value(action, 0).filter(|&n| n > 0).ok_or_else(unresolved)?;
                    Some(Outcome::Dialogue { line })
                }
                4 if calls.vfs.is_some() => {
                    if input.triggerer == Actor::Player {
                        let line = value(action, 0).filter(|n| *n > 0).ok_or_else(unresolved)?;
                        let View::Writable(state) = &mut view else {
                            return Err(unresolved());
                        };
                        state.speeches.push(Speech {
                            owner: attachee.clone(),
                            script: Some(attachment.script),
                            statement: pc,
                            line,
                            dialogue: true,
                        });
                    }
                    Some(Outcome::Return { run_default: false })
                }
                23 if action.focus(1) == 10 => {
                    let line = value(action, 0).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let Some(Actor::Npc(id, _)) = current_actor else {
                        return Err(unresolved());
                    };
                    state.speeches.push(Speech {
                        owner: id.key(),
                        script: Some(attachment.script),
                        statement: pc,
                        line,
                        dialogue: false,
                    });
                    None
                }
                23 if matches!(action.focus(1), 0 | 1 | 21) && calls.vfs.is_some() => {
                    let line = value(action, 0).ok_or_else(unresolved)?;
                    let owner = match (action.focus(1), input.triggerer) {
                        (1, _) => attachee.clone(),
                        (21, _) | (0, Actor::Player) => "player".to_owned(),
                        (0, Actor::Npc(id, _)) => id.key(),
                        _ => return Err(unresolved()),
                    };
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state.speeches.push(Speech {
                        owner,
                        script: Some(attachment.script),
                        statement: pc,
                        line,
                        dialogue: false,
                    });
                    None
                }
                7 => {
                    let script = value(action, 0).ok_or_else(unresolved)?;
                    let position = value(action, 1)
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or_else(unresolved)?;
                    let player_tile = player_tile();
                    let (triggerer, trigger_tile) = match action.focus(2) {
                        0 => (input.triggerer, input.locations[0]),
                        10 if current_actor == Some(Actor::Player) => (Actor::Player, player_tile),
                        21 => (Actor::Player, player_tile),
                        _ => return Err(unresolved()),
                    };
                    let (owner, tile) = match (action.focus(3), input.triggerer) {
                        (10, _) => match current_actor {
                            Some(Actor::Npc(id, _)) => (
                                id.key(),
                                view.state()
                                    .lockable_use
                                    .as_ref()
                                    .and_then(|u| u.tiles.get(&id.key()).copied()),
                            ),
                            Some(Actor::Player) => ("player".into(), player_tile),
                            _ => return Err(unresolved()),
                        },
                        (21, _) | (0, Actor::Player) => ("player".into(), player_tile),
                        (1, _) => (attachee.clone(), input.locations[1]),
                        (0, Actor::Npc(id, _)) => (id.key(), input.locations[0]),
                        _ => return Err(unresolved()),
                    };
                    if calls.depth >= 32 {
                        return Err(fault("Nested script call depth exhausted".into()));
                    }
                    let program =
                        Script::load(calls.vfs.as_deref_mut().ok_or_else(unresolved)?, script)
                            .map_err(fault)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let nested = Attachment {
                        owner,
                        event: attachment.event,
                        script,
                        initial: program.initial,
                    };
                    // CALL_SCRIPT inherits the event but uses a private SCR header.
                    // Its attached calls must still see the object's persistent header.
                    let locals = Attachment {
                        event: Event::Standalone,
                        ..nested.clone()
                    };
                    let old = state
                        .attachments
                        .get_mut(&nested.owner)
                        .and_then(|m| m.remove(&locals.event));
                    let invocation = Invocation {
                        attachment: &nested,
                        position,
                        triggerer,
                        locations: [trigger_tile, tile],
                        ..input
                    };
                    calls.depth += 1;
                    let result = program.code.run_with(
                        &invocation,
                        &locals,
                        View::Writable(state),
                        &program.source,
                        calls,
                    );
                    calls.depth -= 1;
                    if let Some(saved) = old {
                        state.set_local(&locals, saved)
                    } else if let Some(m) = state.attachments.get_mut(&nested.owner) {
                        m.remove(&locals.event);
                        if m.is_empty() {
                            state.attachments.remove(&nested.owner);
                        }
                    }
                    let result = result.map_err(|e| fault(format!("{}: {e}", program.source)))?;
                    if let Outcome::Dialogue { line } = result.outcome {
                        state.speeches.push(Speech {
                            owner: nested.owner,
                            script: Some(script),
                            statement: result.statement,
                            line,
                            dialogue: true,
                        });
                    }
                    None
                }
                6 if matches!(
                    attachment.event,
                    Event::Heartbeat | Event::Dialogue | Event::InsertItem | Event::RemoveItem
                ) && calls.depth == 0 =>
                {
                    let script = value(action, 0)
                        .filter(|id| *id > 0)
                        .ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state.replace_attachment(attachment, script);
                    None
                }
                5 if calls.depth == 0 && attachment.event == Event::Unlock => {
                    let View::Unlock(_, unlock) = &mut view else {
                        return Err(unresolved());
                    };
                    unlock.detach = Some(attachment.owner.clone());
                    None
                }
                5 if calls.depth == 0
                    && (view.state().heartbeat.is_some()
                        || attachment.event == Event::Use
                            && view.state().lockable_use.is_some()
                        || matches!(
                            attachment.event,
                            Event::Tile
                                | Event::Dying
                                | Event::WillKos
                                | Event::TakingDamage
                                | Event::Hit
                                | Event::CriticalHit
                                | Event::NewSector
                                | Event::Sector
                                | Event::InsertItem
                                | Event::RemoveItem
                        )) =>
                {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state
                        .detached
                        .entry(attachment.owner.clone())
                        .or_default()
                        .insert(attachment.event);
                    None
                }
                15 if action.focus(0) == 0 && action.focus(1) == 21 => {
                    input.triggerer = Actor::Player;
                    input.locations[0] = view
                        .state()
                        .heartbeat
                        .as_ref()
                        .and_then(|h| h.player_tile)
                        .or_else(|| view.state().interaction.as_ref()?.player_tile)
                        .or_else(|| view.state().player_context.as_ref()?.tile);
                    None
                }
                15 if action.focus(0) == 1 && action.focus(1) == 0 => {
                    attachee = input.triggerer.owner_key().ok_or_else(unresolved)?;
                    input.locations[1] = input.locations[0];
                    None
                }
                15 if action.focus(0) == 12
                    && action.focus(1) == 1
                    && attachee == attachment.owner
                    && view.state().item_written_start.is_some() =>
                {
                    extra_is_written = true;
                    None
                }
                94 if (action.focus(0) == 1 && attachee == attachment.owner)
                    || (action.focus(0) == 12 && extra_is_written) =>
                {
                    let start = value(action, 1).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    *state.item_written_start.as_mut().ok_or_else(unresolved)? = start;
                    None
                }
                90 if view.state().heartbeat.is_some() => {
                    let distance = view.state().heartbeat.as_ref().unwrap().scroll_distance;
                    view.assign(
                        locals,
                        action.operand(0).ok_or_else(unresolved)?,
                        distance,
                        &mut temporaries,
                    )
                    .ok_or_else(unresolved)?;
                    None
                }
                71 | 95 => {
                    let location = |focus| match focus {
                        0 | 1 => input.location(focus),
                        21 => player_tile(),
                        10 if current_actor == Some(Actor::Player) => player_tile(),
                        10 => {
                            let active = loop_state.as_ref()?;
                            if !matches!(active.targets, LoopTargets::Scenery(_)) {
                                return None;
                            }
                            view.state()
                                .scenery
                                .as_ref()?
                                .tiles
                                .get(active.index)
                                .copied()
                        }
                        _ => None,
                    };
                    let a = location(action.focus(0)).ok_or_else(unresolved)?;
                    // SAT_GET_LOCATION writes X and Y in order. Resolve the
                    // object once, before either destination changes.
                    let (x, last) = if action.opcode == 95 {
                        (Some(a.0), a.1)
                    } else {
                        let b = location(action.focus(1)).ok_or_else(unresolved)?;
                        (None, a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)))
                    };
                    for (index, n) in x.map(|n| (1, n)).into_iter().chain([(2, last)]) {
                        view.assign(
                            locals,
                            action.operand(index).ok_or_else(unresolved)?,
                            i32::try_from(n).map_err(|_| unresolved())?,
                            &mut temporaries,
                        )
                        .ok_or_else(unresolved)?;
                    }
                    None
                }
                18 if loop_state.is_none() && action.focus(0) == 10 => {
                    let mut previous = last_loop.take().ok_or_else(unresolved)?;
                    previous.start = pc + 1;
                    previous.single = true;
                    loop_state = Some(previous);
                    None
                }
                18 if loop_state.is_none() => {
                    let active = ObjectLoop::new(
                        pc + 1,
                        action.focus(0),
                        (attachment.event != Event::Tile || attachee != attachment.owner)
                            .then_some(attachee.as_str()),
                        input.triggerer,
                        view.state(),
                    )
                    .ok_or_else(unresolved)?;
                    // A tile has no vicinity origin until its script assigns an attachee.
                    let no_origin = attachment.event == Event::Tile
                        && attachee == attachment.owner
                        && matches!(
                            active.targets,
                            LoopTargets::Scenery(_) | LoopTargets::Portals(_)
                        );
                    if no_origin || active.len() == 0 {
                        pc = self.loop_end(active.start).ok_or_else(unresolved)?;
                    } else {
                        loop_state = Some(active);
                    }
                    None
                }
                19 => {
                    let active = loop_state.as_mut().ok_or_else(unresolved)?;
                    if !active.single && active.index + 1 < active.len() {
                        active.index += 1;
                        pc = active.start;
                        continue;
                    }
                    last_loop = loop_state.take();
                    None
                }
                20 => {
                    let active = loop_state.take().ok_or_else(unresolved)?;
                    pc = self.loop_end(active.start).ok_or_else(unresolved)?;
                    last_loop = Some(active);
                    None
                }
                58 if action.focus(0) == 10 => {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let heartbeat = state.heartbeat.as_mut().ok_or_else(unresolved)?;
                    let Some(Actor::Npc(id, _)) = current_actor else {
                        return Err(unresolved());
                    };
                    if heartbeat.kill_target.replace(id).is_some() {
                        return Err(unresolved());
                    }
                    None
                }
                // SAT_ATTACK provokes each selected actor against operand 1.
                // The triggerer is equivalent to the local PC only for a PC invocation.
                36 if action.focus(0) == 10 && actor(action.focus(1)) == Some(0) => {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    match current_actor {
                        Some(Actor::Npc(id, _)) => {
                            if let Some(lock) = &mut state.lockable_use {
                                if lock.attacker.replace(id).is_some() {
                                    return Err(unresolved());
                                }
                            } else {
                                let facts = state.interaction.as_mut().ok_or_else(unresolved)?;
                                if let Some(item) = &mut facts.item_use {
                                    item.attackers.insert(id);
                                } else {
                                    facts.operations.push(Transfer::AttackPlayer(id));
                                }
                            }
                        }
                        Some(Actor::Player) => {} // ai_attack ignores self-targets.
                        _ => return Err(unresolved()),
                    }
                    None
                }
                103 => {
                    let fade = Fade {
                        seconds: value(action, 0).ok_or_else(unresolved)?.max(0) as u64,
                        sound: value(action, 1).ok_or_else(unresolved)?.max(0) as u32,
                        movie: value(action, 2).ok_or_else(unresolved)?.max(0),
                        delay: value(action, 3).ok_or_else(unresolved)?.max(0) as u64,
                    };
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if fade.seconds != 0 {
                        state.advance_seconds(fade.seconds);
                    }
                    state.fades.push_back(fade);
                    None
                }
                102 if actor(action.focus(3)) == Some(0) && view.state().interaction.is_some() => {
                    if value(action, 2).ok_or_else(unresolved)? > 0 {
                        return Err(fault("Teleport movie playback unavailable".into()));
                    }
                    let journey = Journey {
                        destination: script_destination(|i| value(action, i), 4)
                            .ok_or_else(unresolved)?,
                        seconds: value(action, 0).ok_or_else(unresolved)?.max(0) as u64,
                        sound: value(action, 1).ok_or_else(unresolved)?,
                    };
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state.queue_journey(journey).map_err(fault)?;
                    None
                }
                44 if (action.focus(0) == 1
                    && matches!(attachment.event, Event::Standalone | Event::Heartbeat)
                    && attachee != "player")
                    || (action.focus(0) == 0
                        && attachment.event == Event::Tile
                        && matches!(input.triggerer, Actor::Npc(..))) =>
                {
                    let dst = script_destination(|i| value(action, i), 1).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if state.npc_teleport.replace(dst).is_some() {
                        return Err(unresolved());
                    }
                    None
                }
                44 if actor(action.focus(0)) == Some(0)
                    && (view.state().scenery_object.is_some()
                        || matches!(
                            attachment.event,
                            Event::Dialogue | Event::Standalone | Event::Tile
                        )) =>
                {
                    let destination =
                        script_destination(|i| value(action, i), 1).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if let Some(scenery) = &mut state.scenery_object {
                        scenery.destination = Some(destination);
                    } else {
                        state
                            .queue_journey(Journey {
                                destination,
                                seconds: 0,
                                sound: 0,
                            })
                            .map_err(fault)?;
                    }
                    None
                }
                59 if action.focus(0) == 10 => {
                    let active = loop_state.as_ref().ok_or_else(unresolved)?;
                    let index = active.index;
                    let number = value(action, 1).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    match active.targets {
                        LoopTargets::Containers(_) => state
                            .item_event
                            .as_mut()
                            .ok_or_else(unresolved)?
                            .art_numbers
                            .push((index, number)),
                        LoopTargets::Scenery(_) => state
                            .scenery
                            .as_mut()
                            .and_then(|s| s.objects.get_mut(index))
                            .ok_or_else(unresolved)?
                            .art_numbers
                            .push(number),
                        _ => return Err(unresolved()),
                    }
                    None
                }
                59 if action.focus(0) == 1 => {
                    let number = value(action, 1).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if let Some(container) = state
                        .lockable_use
                        .as_mut()
                        .filter(|o| o.container && attachee == attachment.owner && calls.depth == 0)
                    {
                        container.art_numbers.push(number);
                    } else {
                        state
                            .scenery_object
                            .as_mut()
                            .filter(|s| s.object.owner() == attachee)
                            .ok_or_else(unresolved)?
                            .art_numbers
                            .push(number);
                    }
                    None
                }
                88 if action.focus(0) == 1 && calls.depth == 0 => {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let portal = state
                        .lockable_use
                        .as_mut()
                        .filter(|u| u.portal.is_some())
                        .ok_or_else(unresolved)?;
                    if !portal.portal.as_ref().unwrap().fixed {
                        portal.open = !portal.open;
                    }
                    None
                }
                53 => {
                    let lock = ScriptLock::from(value(action, 1).ok_or_else(unresolved)?);
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let target = match action.focus(0) {
                        1 if attachee == attachment.owner && calls.depth == 0 => {
                            &mut state.lockable_use.as_mut().ok_or_else(unresolved)?.lock
                        }
                        10 => {
                            let portal = portal_index
                                .and_then(|i| state.portals.as_mut()?.get_mut(i))
                                .ok_or_else(unresolved)?;
                            &mut portal.lock
                        }
                        _ => return Err(unresolved()),
                    };
                    *target = Some(lock);
                    None
                }
                56 | 88 if action.focus(0) == 10 && portal_index.is_some() => {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let portal = portal_index
                        .and_then(|i| state.portals.as_mut()?.get_mut(i))
                        .ok_or_else(unresolved)?;
                    if action.opcode == 56 {
                        portal.off = !portal.off;
                    } else if !portal.object.fixed {
                        portal.toggled = !portal.toggled;
                    }
                    None
                }
                59 if action.focus(0) == 12 => {
                    let n = value(action, 1).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state
                        .interaction
                        .as_mut()
                        .and_then(|i| i.item_use.as_mut())
                        .filter(|u| u.extra.is_some())
                        .ok_or_else(unresolved)?
                        .extra_art_number = Some(n);
                    None
                }
                99 if matches!(action.focus(0), 1 | 10)
                    && matches!(value(action, 1), Some(9 | 19))
                    && value(action, 2) != Some(0) =>
                {
                    let event = if value(action, 1) == Some(19) {
                        Event::Heartbeat
                    } else {
                        Event::Dialogue
                    };
                    let script = value(action, 2).filter(|n| *n > 0).ok_or_else(unresolved)?;
                    let owner = if action.focus(0) == 1 {
                        attachee.clone()
                    } else if let Some(Actor::Npc(id, _)) = current_actor {
                        id.key()
                    } else {
                        return Err(unresolved());
                    };
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state
                        .replacements
                        .entry(owner.clone())
                        .or_default()
                        .insert(event, script);
                    if let Some(events) = state.detached.get_mut(&owner) {
                        events.remove(&event);
                    }
                    None
                }
                99 if action.focus(0) == 1
                    && value(action, 1) == Some(19)
                    && value(action, 2) == Some(0) =>
                {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state
                        .detached
                        .entry(attachee.clone())
                        .or_default()
                        .insert(Event::Heartbeat);
                    None
                }
                99 if action.focus(0) == 12 && value(action, 1) == Some(1) => {
                    let script = value(action, 2).filter(|n| *n > 0).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let owner = &state
                        .interaction
                        .as_ref()
                        .and_then(|i| i.item_use.as_ref()?.extra.as_ref())
                        .ok_or_else(unresolved)?
                        .0;
                    state.traps.remove(owner);
                    state
                        .replacements
                        .entry(owner.clone())
                        .or_default()
                        .insert(Event::Use, script);
                    None
                }
                36 if action.focus(0) == 1 && action.focus(1) == 10 => {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let heartbeat = state.heartbeat.as_mut().ok_or_else(unresolved)?;
                    if current_actor != Some(Actor::Player) {
                        return Err(unresolved());
                    }
                    heartbeat.attack_player = true;
                    None
                }
                60 if action.focus(0) == 10 => {
                    let active = loop_state
                        .as_ref()
                        .filter(|l| matches!(l.targets, LoopTargets::Scenery(_)))
                        .ok_or_else(unresolved)?;
                    let amount = value(action, 1).ok_or_else(unresolved)?;
                    let channel = value(action, 2)
                        .filter(|v| (0..5).contains(v))
                        .ok_or_else(unresolved)? as usize;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state
                        .scenery
                        .as_mut()
                        .ok_or_else(unresolved)?
                        .actions
                        .push(SceneryAction::Damage(active.index, channel, amount));
                    None
                }
                104 | 120
                    if action.focus(1) == 1
                        && view
                            .state()
                            .scenery
                            .as_ref()
                            .is_some_and(|s| s.structural_attachee) =>
                {
                    let fx = value(action, 0).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state
                        .scenery
                        .as_mut()
                        .unwrap()
                        .actions
                        .push(if action.opcode == 120 {
                            SceneryAction::ScriptEye(fx)
                        } else {
                            SceneryAction::Eye(fx)
                        });
                    None
                }
                34 if action.focus(0) == 0 => {
                    let n = match input.triggerer {
                        Actor::Player => 15,
                        Actor::Mobile | Actor::Npc(..) => 16,
                        Actor::Container => 2,
                        _ => return Err(unresolved()),
                    };
                    view.assign(
                        locals,
                        action.operand(1).ok_or_else(unresolved)?,
                        n,
                        &mut temporaries,
                    )
                    .ok_or_else(unresolved)?;
                    None
                }
                34 if action.focus(0) == 10 => {
                    let kind = match loop_state.as_ref().ok_or_else(unresolved)?.targets {
                        LoopTargets::Portals(_) => 1,
                        LoopTargets::Containers(_) => 2,
                        LoopTargets::Scenery(_) => 3,
                        LoopTargets::Actors(_) => match current_actor {
                            Some(Actor::Player) => 15,
                            Some(Actor::Mobile | Actor::Npc(..)) => 16,
                            _ => return Err(unresolved()),
                        },
                    };
                    view.assign(
                        locals,
                        action.operand(1).ok_or_else(unresolved)?,
                        kind,
                        &mut temporaries,
                    )
                    .ok_or_else(unresolved)?;
                    None
                }
                56 if action.focus(0) == 10 => {
                    let index = loop_state
                        .as_ref()
                        .filter(|l| matches!(l.targets, LoopTargets::Scenery(_)))
                        .ok_or_else(unresolved)?
                        .index;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let scenery = state.scenery.as_mut().ok_or_else(unresolved)?;
                    let object = scenery.objects.get(index).ok_or_else(unresolved)?;
                    scenery.toggled.push(object.object.record);
                    None
                }
                77 | 78 => {
                    let owner = actor_target(action.focus(0))
                        .ok_or_else(unresolved)?
                        .map_or_else(|| "player".to_owned(), |id| id.key());
                    let effect = value(action, 1).ok_or_else(unresolved)?;
                    let cause = if action.opcode == 77 {
                        Some(value(action, 2).ok_or_else(unresolved)?)
                    } else {
                        None
                    };
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if let Some(cause) = cause {
                        state
                            .actor_effects
                            .entry(owner)
                            .or_default()
                            .push((effect, cause));
                    } else if let Some(list) = state.actor_effects.get_mut(&owner)
                        && let Some(i) = list.iter().position(|&(id, _)| id == effect)
                    {
                        list.remove(i);
                        if list.is_empty() {
                            state.actor_effects.remove(&owner);
                        }
                    }
                    None
                }
                93 if action.focus(0) == 1 && view.state().heartbeat.is_some() => {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if state
                        .heartbeat
                        .as_mut()
                        .unwrap()
                        .action
                        .replace(ActorAction::KnockDown)
                        .is_some()
                    {
                        return Err(unresolved());
                    }
                    None
                }
                57 => {
                    let owner = actor_target(action.focus(0))
                        .ok_or_else(unresolved)?
                        .map_or_else(|| "player".to_owned(), |id| id.key());
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if !state.invulnerability_toggles.remove(&owner) {
                        state.invulnerability_toggles.insert(owner);
                    }
                    None
                }
                56 if action.focus(0) == 1 && view.state().item_off.is_some() => {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let off = state.item_off.as_mut().ok_or_else(unresolved)?;
                    *off = !*off;
                    None
                }
                56 if action.focus(0) == 1 && view.state().heartbeat.is_some() => {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if !state.switched_off.remove(&attachment.owner) {
                        state.switched_off.insert(attachment.owner.clone());
                    }
                    None
                }
                81 if matches!(attachment.event, Event::Hit | Event::CriticalHit)
                    && action.focus(0) == 1
                    && action.focus(3) == 0
                    && attachee == attachment.owner
                    && value(action, 1) == Some(24) =>
                {
                    let entry = value(action, 2).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let hit = state.weapon_hit.as_mut().ok_or_else(unresolved)?;
                    // Only a validated removal followed by a fresh WieldOn
                    // can replace a live attachment in this transaction.
                    match (hit.removed, hit.reapplied) {
                        (false, false) if Some(entry) == hit.remove_entry => hit.removed = true,
                        (true, false) if entry == 0 => hit.reapplied = true,
                        _ => return Err(unresolved()),
                    }
                    None
                }
                81 if action.focus(0) == 1 && view.state().scenery_object.is_some() => {
                    let object = &view.state().scenery_object.as_ref().unwrap().object;
                    if object.owner() != attachee || value(action, 1) != Some(1) {
                        return Err(unresolved());
                    }
                    let position = value(action, 2)
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or_else(unresolved)?;
                    let triggerer = match action.focus(3) {
                        0 => input.triggerer,
                        21 => Actor::Player,
                        _ => return Err(unresolved()),
                    };
                    let nested = Attachment {
                        owner: attachee.clone(),
                        event: Event::Use,
                        script: object.on_use.0,
                        initial: object.on_use.1,
                    };
                    if nested.script > 0 {
                        if calls.depth >= 32 {
                            return Err(fault("Nested script call depth exhausted".into()));
                        }
                        let program = Script::load(
                            calls.vfs.as_deref_mut().ok_or_else(unresolved)?,
                            nested.script,
                        )
                        .map_err(fault)?;
                        let View::Writable(state) = &mut view else {
                            return Err(unresolved());
                        };
                        let invocation = Invocation {
                            attachment: &nested,
                            position,
                            triggerer,
                            ..input
                        };
                        calls.depth += 1;
                        let result = program.code.run_with(
                            &invocation,
                            &nested,
                            View::Writable(state),
                            &program.source,
                            calls,
                        );
                        calls.depth -= 1;
                        result.map_err(|e| fault(format!("{}: {e}", program.source)))?;
                    }
                    None
                }
                58 if action.focus(0) == 1 && attachment.event == Event::TakingDamage => {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state
                        .interaction
                        .as_mut()
                        .ok_or_else(unresolved)?
                        .kill_owner = true;
                    None
                }
                81 if matches!(attachment.event, Event::Dialogue | Event::Dying)
                    && action.focus(0) == 1
                    && matches!(value(action, 1), Some(9 | 19))
                    && matches!(action.focus(3), 0 | 21) =>
                {
                    // CALL_SCRIPT_EX targets the object's attachment, which can differ
                    // from the running script (e.g. a standalone or replacement SCR).
                    let state = view.state();
                    let facts = state.interaction.as_ref().ok_or_else(unresolved)?;
                    if !facts
                        .mobile
                        .as_ref()
                        .is_some_and(|m| m.id.key() == attachee)
                    {
                        return Err(unresolved());
                    }
                    let (event, handler) = if value(action, 1) == Some(19) {
                        (Event::Heartbeat, facts.heartbeat_handler)
                    } else {
                        (Event::Dialogue, facts.dialogue_handler)
                    };
                    let (original, initial) = handler.ok_or_else(unresolved)?;
                    let (triggerer, location) =
                        if action.focus(3) == 21 && input.triggerer != Actor::Player {
                            (Actor::Player, facts.player_tile)
                        } else {
                            (input.triggerer, input.locations[0])
                        };
                    let number = state
                        .replacements
                        .get(&attachee)
                        .and_then(|m| m.get(&event))
                        .copied()
                        .unwrap_or(original);
                    let position = usize::try_from(value(action, 2).ok_or_else(unresolved)?)
                        .map_err(|_| unresolved())?;
                    if number > 0
                        && !view
                            .state()
                            .detached
                            .get(&attachee)
                            .is_some_and(|events| events.contains(&event))
                    {
                        let View::Writable(state) = &mut view else {
                            return Err(unresolved());
                        };
                        let nested = Attachment {
                            owner: attachee.clone(),
                            event,
                            script: number,
                            initial,
                        };
                        let invocation = Invocation {
                            attachment: &nested,
                            position,
                            triggerer,
                            locations: [location, input.locations[1]],
                            ..input
                        };
                        let result = calls.execute_attached(&invocation, state).map_err(fault)?;
                        if let Outcome::Dialogue { line } = result.outcome {
                            state.speeches.push(Speech {
                                owner: attachee.clone(),
                                script: Some(number),
                                statement: result.statement,
                                line,
                                dialogue: true,
                            });
                        }
                    }
                    None
                }
                81 if (action.focus(0) == 10
                    || action.focus(0) == 0 && attachment.event == Event::Tile)
                    && value(action, 1) == Some(9)
                    && (action.focus(3) == 21
                        || action.focus(3) == 0 && input.triggerer == Actor::Player) =>
                {
                    // A stepping NPC can be the dialogue owner even though
                    // the caller is a tile with no attached mobile of its own.
                    let Some(Some(target)) = actor_target(action.focus(0)) else {
                        return Err(unresolved());
                    };
                    let statement = value(action, 2)
                        .and_then(|v| usize::try_from(v).ok())
                        .ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state.speeches.push(Speech {
                        owner: target.key(),
                        script: None,
                        statement,
                        line: 0,
                        dialogue: true,
                    });
                    None
                }
                58 | 81 if action.focus(0) == 1 && view.state().heartbeat.is_some() => {
                    let effect = if action.opcode == 58 {
                        ActorAction::Kill
                    } else {
                        let trigger = match action.focus(3) {
                            21 => Some(&Actor::Player),
                            10 => current_actor.as_ref(),
                            _ => None,
                        };
                        if value(action, 1) != Some(9) || trigger != Some(&Actor::Player) {
                            return Err(unresolved());
                        }
                        ActorAction::CallDialogue(
                            usize::try_from(value(action, 2).ok_or_else(unresolved)?)
                                .map_err(|_| unresolved())?,
                        )
                    };
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let action = &mut state.heartbeat.as_mut().unwrap().action;
                    if action.replace(effect).is_some() {
                        return Err(fault(
                            "Multiple actor action requests in one heartbeat are unsupported"
                                .into(),
                        ));
                    }
                    None
                }
                8 | 9 | 100 | 101 => {
                    let index = value(action, 0).ok_or_else(unresolved)?;
                    let slot = if action.opcode < 10 {
                        Slot::LocalFlag(index)
                    } else {
                        Slot::GlobalFlag(index)
                    };
                    view.write(locals, slot, i32::from(matches!(action.opcode, 8 | 100)))
                        .ok_or_else(unresolved)?;
                    None
                }
                22 if action.focus(0) == 10 => {
                    let Some(Actor::Npc(id, _)) = current_actor else {
                        return Err(unresolved());
                    };
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state
                        .order(&id.key(), party::Order::Leave, true)
                        .map_err(|_| unresolved())?;
                    None
                }
                21 | 22 | 67
                    if action.focus(0) == 1
                        && (action.opcode != 21 || actor(action.focus(1)) == Some(0)) =>
                {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let order = match action.opcode {
                        21 => party::Order::Join(true),
                        22 => party::Order::Leave,
                        _ => party::Order::Wait,
                    };
                    state
                        .order(&attachment.owner, order, true)
                        .map_err(|_| unresolved())?;
                    None
                }
                66 => {
                    let proto = value(action, 0)
                        .and_then(|n| u32::try_from(n).ok())
                        .and_then(|n| crate::prototype::BasicPrototypeId(n).serialized())
                        .ok_or_else(unresolved)?;
                    let recipient = match (action.focus(1), input.triggerer) {
                        (1, _) => attachee.clone(),
                        (21, _) | (0, Actor::Player) => "player".into(),
                        (0, Actor::Npc(id, _)) => id.key(),
                        (10, _) => match current_actor {
                            Some(Actor::Player) => "player".into(),
                            Some(Actor::Npc(id, _)) => id.key(),
                            _ => return Err(unresolved()),
                        },
                        _ => return Err(unresolved()),
                    };
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state
                        .interaction
                        .as_mut()
                        .ok_or_else(unresolved)?
                        .operations
                        .push(Transfer::CreateItem(proto, recipient));
                    None
                }
                52 if view.state().heartbeat.is_some() => {
                    let at = match action.focus(1) {
                        0 | 1 => input.location(action.focus(1)),
                        21 => player_tile(),
                        10 if current_actor == Some(Actor::Player) => player_tile(),
                        _ => None,
                    }
                    .ok_or_else(unresolved)?;
                    let proto = value(action, 0)
                        .and_then(|n| u32::try_from(n).ok())
                        .and_then(|n| crate::prototype::BasicPrototypeId(n).serialized())
                        .ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let hb = state.heartbeat.as_mut().unwrap();
                    hb.create_near.push((proto.0, at));
                    None
                }
                134 if action.focus(0) == 10 => {
                    let Some(Actor::Npc(id, _)) = current_actor else {
                        return Err(unresolved());
                    };
                    let faction = value(action, 1).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state.factions.insert(id.key(), faction);
                    None
                }
                132 => {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state.ending_requested = true;
                    None
                }
                131 => {
                    let id = value(action, 0).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let slides = state.slides.as_mut().ok_or_else(unresolved)?;
                    if slides.len() < 100 {
                        slides.push(id);
                    }
                    None
                }
                127 if action.focus(0) == 1
                    && matches!(attachment.event, Event::InsertItem | Event::RemoveItem) =>
                {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let hidden = state.item_hidden.as_mut().ok_or_else(unresolved)?;
                    *hidden = !*hidden;
                    None
                }
                49 => {
                    let area = value(action, 0).ok_or_else(unresolved)?;
                    // CE ignores the return from area_set_known. Non-PC
                    // entrants leave the map alone and continue the script.
                    if actor_target(action.focus(1))
                        .ok_or_else(unresolved)?
                        .is_none()
                    {
                        let View::Writable(state) = &mut view else {
                            return Err(unresolved());
                        };
                        state.marked_areas.insert(area);
                    }
                    None
                }
                50 | 51 => {
                    let id = value(action, 0).ok_or_else(unresolved)?;
                    if actor(action.focus(1)) != Some(0) {
                        return Err(unresolved());
                    }
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state
                        .learn_rumor(id, action.opcode == 51)
                        .ok_or_else(unresolved)?;
                    None
                }
                24 if view.state().print_lines.is_some() => {
                    let line = value(action, 0).ok_or_else(unresolved)?;
                    let category = value(action, 1).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state.print_lines.as_mut().unwrap().push((line, category));
                    None
                }
                96..=98 | 105 => {
                    let minutes = view.state().game_minute;
                    let n = match action.opcode {
                        96 => minutes / 1440 + 1,
                        97 => u64::from(input.hour),
                        98 => minutes % 60,
                        _ => minutes / 60,
                    };
                    view.assign(
                        locals,
                        action.operand(0).ok_or_else(unresolved)?,
                        n.min(i32::MAX as u64) as i32,
                        &mut temporaries,
                    )
                    .ok_or_else(unresolved)?;
                    None
                }
                54 | 55 => {
                    let owner = match action.focus(3) {
                        0 => input.triggerer.owner_key().ok_or_else(unresolved)?,
                        1 => attachee.clone(),
                        21 => "player".to_owned(),
                        12 => view
                            .state()
                            .interaction
                            .as_ref()
                            .and_then(|i| i.item_use.as_ref()?.extra.as_ref())
                            .ok_or_else(unresolved)?
                            .0
                            .clone(),
                        10 => match current_actor {
                            Some(Actor::Npc(id, _)) => id.key(),
                            _ => return Err(unresolved()),
                        },
                        _ => return Err(unresolved()),
                    };
                    let script = value(action, 0).filter(|&n| n > 0).ok_or_else(unresolved)?;
                    let line = value(action, 1)
                        .and_then(|n| usize::try_from(n).ok())
                        .ok_or_else(unresolved)?;
                    let seconds = value(action, 4)
                        .and_then(|n| u64::try_from(n).ok())
                        .ok_or_else(unresolved)?;
                    let triggerer = match action.focus(2) {
                        21 => Actor::Player,
                        0 => input.triggerer,
                        1 => view
                            .state()
                            .interaction
                            .as_ref()
                            .and_then(|i| i.mobile)
                            .map(|m| Actor::Npc(m.id, m.name))
                            .ok_or_else(unresolved)?,
                        _ => return Err(unresolved()),
                    };
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let now = state.game_second;
                    let delay = if action.opcode == 54 {
                        seconds.saturating_mul(8)
                    } else {
                        (seconds % 86400 + u64::from(state.start_hour) * 3600 + 86400 - now % 86400)
                            % 86400
                    };
                    let portal = state
                        .lockable_use
                        .as_ref()
                        .and_then(|u| u.portal.as_ref())
                        .filter(|_| owner == attachment.owner)
                        .cloned();
                    let map = portal
                        .as_ref()
                        .map(|p| p.map.clone())
                        .or_else(|| state.sector_map.as_ref().map(|pair| pair.0.clone()));
                    state
                        .calls
                        .entry(now.saturating_add(delay.max(1)))
                        .or_default()
                        .push_back(timers::Call {
                            script,
                            line,
                            portal,
                            surrender: attachment.event == Event::Dialogue
                                && state.interaction.as_ref().is_some_and(|i| i.surrendered),
                            mobile: state
                                .interaction
                                .as_ref()
                                .and_then(|i| i.mobile)
                                .or(state.event_mobile)
                                .filter(|m| m.id.key() == owner),
                            scenery: state
                                .scenery_object
                                .as_ref()
                                .filter(|s| s.object.owner() == owner)
                                .map(|s| s.object.clone()),
                            owner,
                            triggerer,
                            map,
                        });
                    None
                }
                125 if action.focus(1) == 1 => {
                    let id = value(action, 0).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if let Some((due, index)) = state.calls.iter().find_map(|(&due, b)| {
                        b.iter()
                            .position(|c| c.script == id && c.owner == attachment.owner)
                            .map(|i| (due, i))
                    }) {
                        let batch = state.calls.get_mut(&due).unwrap();
                        batch.remove(index);
                        if batch.is_empty() {
                            state.calls.remove(&due);
                        }
                    }
                    None
                }
                10..=13 => {
                    let rhs = value(action, 1).ok_or_else(unresolved)?;
                    let assigned = match action.opcode {
                        11 => rhs.wrapping_add(value(action, 2).ok_or_else(unresolved)?),
                        13 => rhs.wrapping_mul(value(action, 2).ok_or_else(unresolved)?),
                        12 => rhs.wrapping_sub(value(action, 2).ok_or_else(unresolved)?),
                        _ => rhs,
                    };
                    let target = action.operand(0).ok_or_else(unresolved)?;
                    view.assign(locals, target, assigned, &mut temporaries)
                        .ok_or_else(unresolved)?;
                    None
                }
                14 => {
                    // CE adds here, but the original SAT_DIVIDE skips the write on
                    // zero and uses signed IDIV (Arcanum.exe 0x4474f6–0x447501).
                    let dividend = value(action, 1).ok_or_else(unresolved)?;
                    let divisor = value(action, 2).ok_or_else(unresolved)?;
                    if divisor != 0 {
                        let quotient = dividend
                            .checked_div(divisor)
                            .ok_or_else(|| fault("SAT_DIVIDE signed quotient overflow".into()))?;
                        let target = action.operand(0).ok_or_else(unresolved)?;
                        view.assign(locals, target, quotient, &mut temporaries)
                            .ok_or_else(unresolved)?;
                    }
                    None
                }
                16 | 17 => {
                    let pc_quest = action.opcode == 16;
                    if pc_quest && !matches!(action.focus(0), 0 | 1 | 21) {
                        return Err(unresolved());
                    }
                    let i = usize::from(pc_quest);
                    let id = value(action, i)
                        .filter(|&id| quest::valid_id(id))
                        .ok_or_else(unresolved)?;
                    let status = value(action, i + 1)
                        .and_then(Status::decode)
                        .ok_or_else(unresolved)?;
                    let recipient_is_pc = local_pc(action.focus(0), false) == Some(true);
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if pc_quest && recipient_is_pc {
                        state.set_player_quest(id, status, || Origin {
                            resource: source.virtual_path.clone(),
                            mount: source.to_string(),
                            line: pc,
                            object: attachment.owner.clone(),
                        });
                    } else if !pc_quest {
                        state.quests.set_global(id, status);
                    }
                    None
                }
                30 | 31 if action.focus(0) == 1 && actor(action.focus(1)) == Some(0) => {
                    let value = value(action, 2).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let follower = state.followers.contains_key(&attachee)
                        || input.follows_player == Some(true);
                    let facts = state.interaction.as_mut().ok_or_else(unresolved)?;
                    let delta = if action.opcode == 30 {
                        value.saturating_sub(facts.reaction.ok_or_else(unresolved)?)
                    } else {
                        value
                    };
                    let speaker = facts
                        .speaker
                        .as_ref()
                        .filter(|s| s.owner == attachee)
                        .ok_or_else(unresolved)?;
                    if !speaker.player_controlled.contains(&attachee) && delta != 0 {
                        if follower && delta < 0 {
                            // CE suppresses the penalty at extraordinary charisma. Otherwise
                            // the write also requests AI leader and bad-reaction checks.
                            if facts.stats[7].ok_or_else(unresolved)? < 20 {
                                return Err(fault(
                                    "SAT_ADJUST_REACTION requires follower AI reaction checks"
                                        .into(),
                                ));
                            }
                        } else {
                            facts
                                .react(crate::content::character::progression::Alignment::Add(
                                    delta,
                                ))
                                .map_err(fault)?;
                        }
                    }
                    None
                }
                33 if actor(action.focus(1)) == Some(0) && calls.player_stats.is_some() => {
                    let result = value(action, 0)
                        .and_then(|i| calls.player_stats?.get(i as usize).copied().flatten())
                        .ok_or_else(unresolved)?;
                    view.assign(
                        locals,
                        action.operand(2).ok_or_else(unresolved)?,
                        result,
                        &mut temporaries,
                    )
                    .ok_or_else(unresolved)?;
                    None
                }
                29 | 33 | 47 => {
                    let facts = view.state().interaction.as_ref().ok_or_else(unresolved)?;
                    let result = match action.opcode {
                        29 if actor(action.focus(0)) == Some(1)
                            && actor(action.focus(1)) == Some(0) =>
                        {
                            facts.reaction
                        }
                        33 if extra_target(action.focus(1)) => value(action, 0).and_then(|i| {
                            facts
                                .item_use
                                .as_ref()?
                                .target_stats
                                .get(i as usize)
                                .copied()
                                .flatten()
                        }),
                        33 if actor(action.focus(1)) == Some(0) && value(action, 0) == Some(16) => {
                            Some(facts.aptitude)
                        }
                        47 if actor(action.focus(1)) == Some(0) => value(action, 0)
                            .and_then(|i| facts.skills.get(i as usize).map(|s| s.level)),
                        47 if action.focus(1) == 1 && attachee == attachment.owner => {
                            value(action, 0).and_then(|i| {
                                facts
                                    .attachee_skills
                                    .as_ref()?
                                    .get(i as usize)
                                    .map(|s| s.level)
                            })
                        }
                        33 if actor(action.focus(1)) == Some(0) => value(action, 0)
                            .and_then(|i| facts.stats.get(i as usize).copied().flatten()),
                        _ => None,
                    }
                    .ok_or_else(unresolved)?;
                    view.assign(
                        locals,
                        action.operand(2).ok_or_else(unresolved)?,
                        result,
                        &mut temporaries,
                    )
                    .ok_or_else(unresolved)?;
                    None
                }
                80 | 91 if action.focus(1) == 1 => {
                    let hit = view.state().weapon_hit.as_ref().filter(|_| {
                        matches!(attachment.event, Event::Hit | Event::CriticalHit)
                            && attachee == attachment.owner
                    });
                    let (ratio, rounding, out) = match (action.opcode, action.focus(2)) {
                        (91, 12) if extra_target(12) => {
                            let item = view
                                .state()
                                .interaction
                                .as_ref()
                                .unwrap()
                                .item_use
                                .as_ref()
                                .unwrap();
                            (item.power_ratio, 50, 3)
                        }
                        (91, 0) => (hit.ok_or_else(unresolved)?.power_ratio, 50, 3),
                        (80, 0) if action.focus(3) == 12 => {
                            (100 - hit.ok_or_else(unresolved)?.opposition, 0, 4)
                        }
                        _ => return Err(unresolved()),
                    };
                    let amount = value(action, 0).ok_or_else(unresolved)?;
                    view.assign(
                        locals,
                        action.operand(out).ok_or_else(unresolved)?,
                        ((i64::from(amount) * i64::from(ratio) + rounding) / 100) as i32,
                        &mut temporaries,
                    )
                    .ok_or_else(unresolved)?;
                    None
                }
                68 if action.focus(0) == 1 && attachment.event == Event::InsertItem => {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state.item_event.as_mut().ok_or_else(unresolved)?.destroy = true;
                    None
                }
                68 if view.state().event_mobile.is_some()
                    && (action.focus(0) == 1
                        || action.focus(0) == 0 && attachment.event == Event::Tile) =>
                {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let mobile = state
                        .event_mobile
                        .filter(|m| {
                            if action.focus(0) == 0 {
                                matches!(input.triggerer, Actor::Npc(id, _) if id == m.id)
                            } else {
                                m.id.key() == attachee
                            }
                        })
                        .ok_or_else(unresolved)?;
                    if state.destroyed_mobile.is_none()
                        && mobile
                            .run_destroy(input.location(action.focus(0)), &input, state, calls)
                            .map_err(fault)?
                    {
                        state.destroyed_mobile = Some(mobile.id);
                        let owner = mobile.id.key();
                        state.calls.retain(|_, batch| {
                            batch.retain(|c| {
                                c.owner != owner
                                    && !matches!(c.triggerer, Actor::Npc(id, _) if id == mobile.id)
                            });
                            !batch.is_empty()
                        });
                    }
                    None
                }
                40 if attachee == attachment.owner
                    && matches!(
                        attachment.event,
                        Event::EnterCombat
                            | Event::TakingDamage
                            | Event::Dying
                            | Event::FirstHeartbeat
                            | Event::Heartbeat
                    ) =>
                {
                    let proto = value(action, 0)
                        .and_then(|n| u32::try_from(n).ok())
                        .and_then(|n| crate::prototype::BasicPrototypeId(n).serialized())
                        .ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let facts = state.interaction.as_mut().ok_or_else(unresolved)?;
                    if !facts
                        .mobile
                        .as_ref()
                        .is_some_and(|m| m.id.key() == attachee)
                        || facts
                            .transform
                            .replace((proto.0, state.spell_requests.len()))
                            .is_some()
                    {
                        return Err(unresolved());
                    }
                    None
                }
                120 if matches!(action.focus(1), 0 | 1 | 10 | 21) => {
                    let target = actor_target(action.focus(1)).ok_or_else(unresolved)?;
                    let eye = value(action, 0).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state
                        .spell_requests
                        .push(SpellRequest::ScriptEye { eye, target });
                    None
                }
                68 | 120 | 128 => {
                    let amount = match action.opcode {
                        68 if action.focus(0) == 1 => 0,
                        120 if extra_target(action.focus(1)) => {
                            value(action, 0).ok_or_else(unresolved)?
                        }
                        128 if extra_target(action.focus(0)) => {
                            value(action, 1).ok_or_else(unresolved)?
                        }
                        _ => return Err(unresolved()),
                    };
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let item = state
                        .interaction
                        .as_mut()
                        .and_then(|i| i.item_use.as_mut())
                        .ok_or_else(unresolved)?;
                    match action.opcode {
                        68 => item.destroy = true,
                        120 => item.visuals.push(amount),
                        _ => {
                            item.poison_heal = item.poison_heal.saturating_add(amount);
                            if let Some(n) = &mut item.target_stats[24] {
                                *n = n.saturating_sub(amount).max(0);
                            }
                        }
                    }
                    None
                }
                138 if attachment.event == Event::Dialogue && value(action, 2) == Some(4) => {
                    let target = dialogue_target(action.focus(0)).ok_or_else(unresolved)?;
                    let amount = value(action, 1)
                        .filter(|n| *n >= 0)
                        .ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let facts = state.interaction.as_mut().ok_or_else(unresolved)?;
                    let pool = match target {
                        Some(id) => facts.follower_fatigue.get_mut(&id).ok_or_else(unresolved)?,
                        None => &mut facts.vitals[1],
                    };
                    pool[0] = pool[0].saturating_sub(amount);
                    facts.fatigue_hits.push((target, amount));
                    None
                }
                104 if heartbeat_event
                    || matches!(attachment.event, Event::Dialogue | Event::Tile) =>
                {
                    let focus = action.focus(1);
                    let target = if heartbeat_event {
                        actor_target(focus)
                            .ok_or_else(unresolved)?
                            .map_or(EyeTarget::Player, EyeTarget::Mobile)
                    } else if focus == 10
                        && let Some(active) = &loop_state
                        && matches!(active.targets, LoopTargets::Scenery(_))
                    {
                        let object = view
                            .state()
                            .scenery
                            .as_ref()
                            .and_then(|s| s.objects.get(active.index))
                            .ok_or_else(unresolved)?;
                        EyeTarget::Scenery(object.object.record)
                    } else if focus == 0
                        && let Actor::Npc(id, _) = input.triggerer
                    {
                        EyeTarget::Mobile(id)
                    } else {
                        dialogue_target(focus)
                            .ok_or_else(unresolved)?
                            .map_or(EyeTarget::Player, EyeTarget::Mobile)
                    };
                    let eye = value(action, 0).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state.spell_eyes.push((target, eye));
                    None
                }
                107 | 108
                    if (action.opcode == 108 && action.focus(0) == 10)
                        || action.focus(0) == 1
                            && view
                                .state()
                                .interaction
                                .as_ref()
                                .is_some_and(|i| i.attachee_vitals.is_some())
                        || extra_target(action.focus(0))
                        || (actor(action.focus(0)) == Some(0)
                            && view
                                .state()
                                .interaction
                                .as_ref()
                                .is_none_or(|i| i.item_use.is_none())) =>
                {
                    let facts = view.state().interaction.as_ref().ok_or_else(unresolved)?;
                    let pair = if action.focus(0) == 10
                        && let Some(id) = dialogue_target(10).ok_or_else(unresolved)?
                    {
                        *facts.follower_fatigue.get(&id).ok_or_else(unresolved)?
                    } else if action.focus(0) == 1 && attachee != "player" {
                        facts.attachee_vitals.ok_or_else(unresolved)?
                            [usize::from(action.opcode == 108)]
                    } else {
                        facts.vitals[usize::from(action.opcode == 108)]
                    };
                    if action.focus(0) == 12
                        && let View::Writable(state) = &mut view
                        && let Some(item) =
                            state.interaction.as_mut().and_then(|i| i.item_use.as_mut())
                    {
                        item.vitals_checked[usize::from(action.opcode == 108)] = true;
                    }
                    for (i, n) in pair.into_iter().enumerate() {
                        view.assign(
                            locals,
                            action.operand(i + 1).ok_or_else(unresolved)?,
                            n,
                            &mut temporaries,
                        )
                        .ok_or_else(unresolved)?;
                    }
                    None
                }
                75 | 76
                    if extra_target(action.focus(0))
                        || (actor(action.focus(0)) == Some(0)
                            && view
                                .state()
                                .interaction
                                .as_ref()
                                .is_none_or(|i| i.item_use.is_none())) =>
                {
                    let amount = value(action, 1)
                        .filter(|&n| n >= 0)
                        .ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let facts = state.interaction.as_mut().ok_or_else(unresolved)?;
                    let fatigue = action.opcode == 76;
                    let pool = &mut facts.vitals[usize::from(fatigue)];
                    pool[0] = pool[0].saturating_add(amount).min(pool[1]);
                    facts.operations.push(Transfer::Heal { fatigue, amount });
                    None
                }
                137 if actor(action.focus(1)) == Some(0) && value(action, 0) == Some(19) => {
                    let n = value(action, 2).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state
                        .interaction
                        .as_mut()
                        .ok_or_else(unresolved)?
                        .align(crate::content::character::progression::Alignment::Add(n));
                    None
                }
                63 if actor(action.focus(0)) == Some(0) => {
                    let amount = value(action, 1).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if let Some(event) = &mut state.item_event {
                        event.quest_experience.push(amount);
                    } else {
                        state
                            .interaction
                            .as_mut()
                            .ok_or_else(unresolved)?
                            .operations
                            .push(Transfer::QuestExperience(amount));
                    }
                    None
                }
                36 if matches!(
                    (actor(action.focus(0)), actor(action.focus(1))),
                    (Some(0), Some(1)) | (Some(1), Some(0))
                ) =>
                {
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state
                        .interaction
                        .as_mut()
                        .ok_or_else(unresolved)?
                        .operations
                        .push(Transfer::Attack);
                    None
                }
                41 if action.focus(2) == 10
                    && loop_state
                        .as_ref()
                        .is_some_and(|l| matches!(l.targets, LoopTargets::Containers(_))) =>
                {
                    let name = value(action, 0)
                        .and_then(|n| u32::try_from(n).ok())
                        .ok_or_else(unresolved)?;
                    let from = actor(action.focus(1)).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let facts = state.interaction.as_mut().ok_or_else(unresolved)?;
                    if let Some(i) = facts
                        .items
                        .iter()
                        .position(|(s, n, _)| *s == from && *n == name)
                    {
                        let (_, _, id) = facts.items.remove(i);
                        let container = facts.containers[loop_state.as_ref().unwrap().index]
                            .0
                            .clone();
                        facts.operations.push(Transfer::StoreItem {
                            id,
                            from,
                            container,
                        });
                    }
                    None
                }
                42 => {
                    let n = view.state().story_state;
                    view.assign(
                        locals,
                        action.operand(0).ok_or_else(unresolved)?,
                        n,
                        &mut temporaries,
                    )
                    .ok_or_else(unresolved)?;
                    None
                }
                85 => {
                    // newspaper_enqueue reserves four past issues and today's
                    // issue. Priority inserts at the front of the 20 future slots.
                    let number = value(action, 0).ok_or_else(unresolved)?;
                    let priority = value(action, 1).ok_or_else(unresolved)? != 0;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let queue = &mut state.pending_newspapers;
                    if number >= 5000 || !queue.contains(&number) {
                        queue.truncate(19);
                        queue.insert(if priority { 0 } else { queue.len() }, number);
                    }
                    None
                }
                87 => {
                    let schemes = [
                        value(action, 0).ok_or_else(unresolved)?,
                        value(action, 1).ok_or_else(unresolved)?,
                    ];
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state.sound_scheme = Some(schemes);
                    None
                }
                84 => {
                    let tile = input.location(action.focus(0)).ok_or_else(unresolved)?;
                    let map = &view.state().sector_map.as_ref().ok_or_else(unresolved)?.0;
                    let area = match calls.areas.entry(tile) {
                        std::collections::btree_map::Entry::Occupied(entry) => *entry.get(),
                        std::collections::btree_map::Entry::Vacant(entry) => {
                            let vfs = calls.vfs.as_deref_mut().ok_or_else(unresolved)?;
                            *entry.insert(
                                super::map_atlas::Atlas::load(vfs)
                                    .and_then(|atlas| atlas.area_at(vfs, map, tile))
                                    .map_err(|e| {
                                        fault(format!(
                                            "Cannot resolve area at {tile:?} on {map}: {e}"
                                        ))
                                    })?,
                            )
                        }
                    };
                    view.assign(
                        locals,
                        action.operand(1).ok_or_else(unresolved)?,
                        area,
                        &mut temporaries,
                    )
                    .ok_or_else(unresolved)?;
                    None
                }
                43 => {
                    let n = value(action, 0).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state.story_state = state.story_state.max(n);
                    None
                }
                45 | 46 | 69 | 74 => {
                    let tile = value(action, 1)
                        .zip(value(action, 2))
                        .and_then(|(x, y)| Some((u32::try_from(x).ok()?, u32::try_from(y).ok()?)))
                        .ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let owner = match action.focus(0) {
                        1 => Some(attachment.owner.clone()),
                        0 | 10 => {
                            let target = if action.focus(0) == 0 {
                                input.triggerer
                            } else {
                                current_actor.ok_or_else(unresolved)?
                            };
                            match target {
                                Actor::Npc(id, _) => Some(id.key()),
                                // CE only sets standpoints on NPCs, even in a mixed critter loop.
                                _ if matches!(action.opcode, 45 | 46) => None,
                                _ => return Err(unresolved()),
                            }
                        }
                        _ => return Err(unresolved()),
                    };
                    if let Some(owner) = owner {
                        if matches!(action.opcode, 69 | 74) {
                            if action.opcode == 74 {
                                state.running_to_tile.insert(owner.clone());
                            } else {
                                state.running_to_tile.remove(&owner);
                            }
                            state.walk_targets.insert(owner, tile);
                        } else {
                            state.standpoints.entry(owner).or_default()
                                [(action.opcode - 45) as usize] = Some(tile);
                        }
                    }
                    None
                }
                61 | 130 | 136 => {
                    let spell = value(action, 0)
                        .and_then(|s| usize::try_from(s).ok())
                        .ok_or_else(unresolved)?;
                    let target = match action.focus(1) {
                        1 if attachee == "player" => None,
                        1 => Some(
                            view.state()
                                .interaction
                                .as_ref()
                                .and_then(|i| i.mobile)
                                .filter(|m| m.id.key() == attachee)
                                .map(|m| m.id)
                                .or_else(|| {
                                    crate::sector::objects::OriginalId::parse_key(&attachee)
                                })
                                .ok_or_else(unresolved)?,
                        ),
                        0 => match input.triggerer {
                            Actor::Player => None,
                            Actor::Npc(id, _) => Some(id),
                            _ => return Err(unresolved()),
                        },
                        focus => dialogue_target(focus).ok_or_else(unresolved)?,
                    };
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    state.spell_requests.push(if action.opcode == 130 {
                        SpellRequest::Stop { spell, target }
                    } else {
                        SpellRequest::Cast {
                            spell,
                            target,
                            during_damage: calls.event == Event::TakingDamage,
                            resistible: action.opcode == 61,
                        }
                    });
                    None
                }
                82 => {
                    let sound = value(action, 0).ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if let Some(facts) = state.interaction.as_mut() {
                        facts.operations.push(Transfer::Sound(sound));
                    } else {
                        state.spell_requests.push(SpellRequest::Sound(sound));
                    }
                    None
                }
                117 => {
                    let focus = action.focus(0);
                    let player = match focus {
                        0 => matches!(input.triggerer, Actor::Player),
                        1 => attachee == "player",
                        21 => true,
                        _ => return Err(unresolved()),
                    };
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if player {
                        state
                            .interaction
                            .as_mut()
                            .ok_or_else(unresolved)?
                            .grant_fate();
                    }
                    None
                }
                35 | 41 => {
                    let a =
                        value(action, usize::from(action.opcode == 35)).ok_or_else(unresolved)?;
                    let side = actor(action.focus(usize::from(action.opcode == 41)))
                        .ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let facts = state.interaction.as_mut().ok_or_else(unresolved)?;
                    if action.opcode == 35 {
                        facts.adjust(side, i64::from(a))
                    } else {
                        let name = u32::try_from(a).map_err(|_| unresolved())?;
                        let to = actor(action.focus(2)).ok_or_else(unresolved)?;
                        facts.transfer(name, side, to, true)
                    }
                    .map_err(fault)?;
                    None
                }
                110 => {
                    let id = value(action, 0)
                        .and_then(|n| u8::try_from(n).ok())
                        .ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    if !state.disabled_generators.remove(&id) {
                        state.disabled_generators.insert(id);
                    }
                    None
                }
                106 => {
                    let id = sector_operand(value(action, 0), value(action, 1))
                        .ok_or_else(unresolved)?;
                    let View::Writable(state) = &mut view else {
                        return Err(unresolved());
                    };
                    let (map, _) = state.sector_map.as_deref().ok_or_else(unresolved)?;
                    let set = state.sector_toggles.entry(map.clone()).or_default();
                    if !set.remove(&id) {
                        set.insert(id);
                    }
                    if set.is_empty() {
                        state.sector_toggles.remove(map);
                    }
                    None
                }
                37 => {
                    let random_fault = |reason: &str| Fault {
                        reason: format!("SAT_RANDOM (opcode 37): {reason}"),
                        ..operation_fault("action", action.opcode, Some("SAT_RANDOM"))
                    };
                    let a = value(action, 0).ok_or_else(|| random_fault("invalid first bound"))?;
                    let b = value(action, 1).ok_or_else(|| random_fault("invalid second bound"))?;
                    let target = action
                        .operand(2)
                        .ok_or_else(|| random_fault("unsupported destination operand"))?;
                    // CE accepts either order and skips the draw for a singleton.
                    let low = i64::from(a.min(b));
                    let span = i64::from(a.max(b)) - low + 1;
                    let offset = if span == 1 {
                        0
                    } else {
                        view.draw_below(span as u64)
                            .ok_or_else(|| random_fault("no writable script random stream"))?
                    };
                    view.assign(
                        locals,
                        target,
                        (low + offset as i64) as i32,
                        &mut temporaries,
                    )
                    .ok_or_else(|| random_fault("unwritable destination"))?;
                    None
                }
                _ => return Err(unresolved()),
            };
            if let Some(outcome) = outcome {
                return Ok(Execution {
                    statement: pc,
                    outcome,
                });
            }
            if pc + 1 == self.statements.len() {
                return Ok(Execution {
                    statement: pc,
                    outcome: Outcome::Return { run_default: false },
                });
            }
            pc += 1;
        }
        Err(Fault {
            statement: Some(pc),
            operation: None,
            reason: "script execution budget exhausted".into(),
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct WeaponHit {
    pub power_ratio: i32,
    pub opposition: i32,
    pub remove_entry: Option<i32>,
    pub removed: bool,
    pub reapplied: bool,
}

/// A checked pair of WieldOn and WieldOff scripts and their worn effects.
#[derive(Clone)]
pub(super) struct WieldEffect {
    pub modifiers: Vec<WieldModifier>,
    pub sources: [Source; 2],
    pub condition: Option<WieldCondition>,
    pub identified_visual: Option<i32>,
    pub remove_entry: Option<i32>,
    pub applied: std::cell::Cell<Option<AppliedWield>>,
}

// Inputs captured by the WieldOn attachment. Rebuilding rules or loading a
// save must not re-read another item's stat bonus in a different equip order.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct AppliedWield {
    pub aptitude: i32,
    pub branch: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alignment: Option<i32>,
    pub rewield: [i32; 2],
}

#[derive(Clone)]
pub(super) enum WieldCondition {
    AttributeAtMost(usize, i32),
    RaceEquals(i32),
    GlobalFlag { index: i32, value: bool },
}

#[derive(Clone)]
pub(super) struct WieldModifier {
    pub id: i32,
    scaling: WieldScaling,
    pub adjustment: Arc<super::character::Adjustments>,
}
#[derive(Clone)]
enum WieldScaling {
    Fixed(i32),
    PowerRatio(i32),
    PowerRatioWhen(bool, i32),
    NegativeAlignment { divisor: i32 },
    MagicTech(i32),
    When(bool),
}
/// Original paired insert/remove SCRs store the effective stat in local
/// counter zero on insert. Removal divides that stored value again.
#[derive(Clone)]
pub(crate) struct CarryEffect {
    pub stat: usize,
    pub divisor: u8,
    pub adjustment: Arc<crate::content::character::Adjustments>,
}
impl CarryEffect {
    pub(crate) fn load(vfs: &mut Vfs, attachments: [(i32, Local); 2]) -> Result<Self, String> {
        let [(insert, locals), (remove, _)] = attachments;
        let enter = Script::load(vfs, insert)?;
        let exit = Script::load(vfs, remove)?;
        let invalid = || {
            format!(
                "Unsupported carry scripts {} and {}",
                enter.source, exit.source
            )
        };
        let [
            get,
            div,
            stop,
            add,
            dec,
            jump,
            again,
            empty,
            sub,
            decr,
            back,
        ] = enter.code.statements.as_slice()
        else {
            return Err(invalid());
        };
        let [call, ret] = exit.code.statements.as_slice() else {
            return Err(invalid());
        };
        let instruction = |s: &Statement, condition, action| {
            s.condition.opcode == condition && s.action.opcode == action && s.otherwise.opcode == 0
        };
        let arg = |op: &Operation, i: usize, t, v| op.types[i] == t && op.values[i] == v;
        let divide = |s: &Statement| {
            instruction(s, 0, 14)
                && arg(&s.action, 0, 2, 0)
                && arg(&s.action, 1, 0, 0)
                && arg(&s.action, 2, 0, 2)
        };
        let done = |s: &Statement| {
            instruction(s, 4, 2) && arg(&s.condition, 0, 2, 0) && s.condition.literal(1) == Some(0)
        };
        let decrement = |s: &Statement| {
            instruction(s, 0, 12)
                && arg(&s.action, 0, 2, 0)
                && arg(&s.action, 1, 2, 0)
                && s.action.literal(2) == Some(1)
        };
        if enter.code.check_flags().is_err()
            || exit.code.check_flags().is_err()
            || !instruction(get, 0, 33)
            || !arg(&get.action, 0, 0, 3)
            || get.action.focus(1) != 0
            || !arg(&get.action, 2, 0, 0)
            || !divide(div)
            || !divide(again)
            || !done(stop)
            || !done(empty)
            || !decrement(dec)
            || !decrement(decr)
            || !instruction(add, 0, 77)
            || add.action.focus(0) != 0
            || !arg(&add.action, 1, 0, 1)
            || add.action.literal(2) != Some(5)
            || !instruction(sub, 0, 78)
            || sub.action.focus(0) != 0
            || !arg(&sub.action, 1, 0, 1)
            || !instruction(jump, 0, 3)
            || jump.action.literal(0) != Some(2)
            || !instruction(back, 0, 3)
            || back.action.literal(0) != Some(7)
            || !instruction(call, 0, 81)
            || call.action.focus(0) != 1
            || call.action.literal(1) != Some(21)
            || call.action.literal(2) != Some(6)
            || !instruction(ret, 0, 2)
        {
            return Err(invalid());
        }
        let stat = locals.counter(3).unwrap() as usize;
        let divisor = locals.counter(2).unwrap() as u8;
        if stat >= 28 || divisor == 0 {
            return Err(invalid());
        }
        let effects =
            crate::content::load_mes(vfs, "rules/effect.mes").map_err(|e| e.to_string())?;
        let effect = effects
            .mes
            .get(locals.counter(1).unwrap())
            .ok_or_else(invalid)?;
        Ok(Self {
            stat,
            divisor,
            adjustment: Arc::new(crate::content::character::Adjustments::parse(effect)?),
        })
    }
}

/// CE slide_ui_prepare invokes a SAP_USE entry with null objects.
pub fn slide_sequence(vfs: &mut Vfs, script: i32) -> Result<Vec<i32>, String> {
    campaign_slides(vfs, script, State::default())
}

/// CE invokes script 998 with the dying campaign's global flags and variables.
pub fn death_slides(vfs: &mut Vfs, campaign: &State) -> Result<Vec<i32>, String> {
    let mut slides = campaign_slides(vfs, 998, campaign.clone())?;
    if slides.is_empty() {
        slides.push(0);
    }
    Ok(slides)
}

pub fn ending_slides(vfs: &mut Vfs, campaign: &State) -> Result<Vec<i32>, String> {
    campaign_slides(vfs, 997, campaign.clone())
}

fn campaign_slides(vfs: &mut Vfs, script: i32, mut state: State) -> Result<Vec<i32>, String> {
    let program = Script::load(vfs, script)?;
    let attachment = Attachment {
        owner: String::new(),
        event: Event::Use,
        script,
        initial: Local::default(),
    };
    let invocation = Invocation {
        attachment: &attachment,
        triggerer: Actor::None,
        position: 0,
        hour: 0,
        follows_player: None,
        npc_flags: None,
        locations: [None, None],
        met: None,
    };
    state.slides = Some(Vec::new());
    program
        .execute_in(vfs, &invocation, &mut state)
        .map_err(|e| format!("{}: {e}", program.source))?;
    Ok(state.slides.unwrap())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::content) fn restore_random(state: &mut State, checkpoint: &State) {
        state.random = checkpoint.random;
    }

    pub(in crate::content) fn set_random(state: &mut State, random: Random) {
        state.random = Some(random);
    }

    #[test]
    fn scenery_calls_the_named_vicinity_actors_dialogue_without_a_speaker() {
        let code = Code::decode(&original_rows(
            4,
            &[
                (108, 18),
                (112, 8), // For each nearby actor.
                (196, 20),
                (200, 0x030a),
                (212, 4321), // If the current object is named 4321.
                (240, 81),
                (244, 0x1503030a),
                (256, 9), // Call its Dialog with local PC.
                (372, 19),
                (504, 1),
            ],
        ))
        .unwrap();
        let id = |n| crate::sector::objects::OriginalId {
            kind: 2,
            payload: [n; 16],
        };
        let owner = attachment("scenery", Event::Use);
        let actors = vec![
            Actor::Player,
            Actor::Npc(id(1), None),
            Actor::Npc(id(2), Some(4321)),
            Actor::Npc(id(3), Some(1234)),
        ];
        let mut state = State {
            actor_vicinity: Some((owner.owner.clone(), actors)),
            ..Default::default()
        };
        code.run(&invocation(&owner), View::Writable(&mut state), &source())
            .unwrap();
        assert_eq!(state.speeches.len(), 1);
        assert_eq!(state.speeches[0].owner, id(2).key());
        assert!(state.speeches[0].dialogue);
        // A tile starts without an attachee, even if a snapshot exists for its entrant.
        let tile = attachment("tile", Event::Tile);
        code.run(&invocation(&tile), View::Writable(&mut state), &source())
            .unwrap();
        assert_eq!(state.speeches.len(), 1);
    }

    #[test]
    fn portal_loops_read_staged_pose_and_exclude_switched_off_targets() {
        let code = Code::decode(&original_rows(
            6,
            &[
                (108, 18),
                (112, 19), // for every portal
                (240, 88),
                (244, 10), // toggle the current portal
                (328, 36),
                (332, 10),
                (372, 56),
                (376, 10), // if open, switch off
                (504, 19),
                (636, 18),
                (640, 19),
                (768, 19),
            ],
        ))
        .unwrap();
        let portal = |fixed| PortalTarget {
            object: TimerPortal {
                map: "fixture".into(),
                record: (1, usize::from(fixed)),
                tile: (3, 5),
                originally_open: false,
                fixed,
            },
            open: false,
            flags: 0,
            lock: None,
            toggled: false,
            off: false,
            name: None,
        };
        let mut state = State {
            portals: Some(vec![portal(false), portal(true)]),
            ..Default::default()
        };
        // A sector tile without an assigned attachee has an empty vicinity.
        let tile = attachment("tile", Event::Tile);
        code.run(&invocation(&tile), View::Writable(&mut state), &source())
            .unwrap();
        assert!(!state.portals.as_ref().unwrap()[0].toggled);
        let object = attachment("owner", Event::Use);
        code.run(&invocation(&object), View::Writable(&mut state), &source())
            .unwrap();
        let targets = state.portals.as_ref().unwrap();
        assert!(targets[0].toggled && targets[0].off);
        assert!(!targets[1].toggled && !targets[1].off);
        let remaining = ObjectLoop::new(0, 19, Some("owner"), Actor::Player, &state).unwrap();
        assert!(matches!(remaining.targets, LoopTargets::Portals(indices) if indices == [1]));
        // A dialogue continuation can set the lock on the current door.
        let lock = fixture(
            4,
            &[
                (108, 18),
                (112, 19),
                (240, 53),
                (244, 0x030a),
                (256, 2),
                (372, 19),
                (504, 2),
            ],
        );
        let speaker = attachment("captain", Event::Dialogue);
        lock.execute(&invocation(&speaker), &mut state).unwrap();
        let targets = state.portals.as_ref().unwrap();
        assert_eq!(targets[0].lock, None);
        assert_eq!(targets[1].lock, Some(ScriptLock::Unlock));
    }

    #[test]
    fn scenery_use_takes_the_authored_branch_and_resolves_art_and_travel_operands() {
        let object = SceneryObject {
            map: "fixture".into(),
            record: (99, 2),
            tile: (10, 10),
            authored_art: 0x40100000,
            on_use: (10, Local::default()),
        };
        let owner = attachment(&object.owner(), Event::Use);
        let input = invocation(&owner);
        let code = Code::decode(&original_rows(
            6,
            &[
                // If counter 0 == 1, jump to row 4.
                (64, 4),
                (68, 0x0300),
                (80, 1),
                (108, 3),
                (112, 3),
                (120, 4),
                // Counter 0 = 1. Change attachee ART to that counter's value.
                (240, 10),
                (244, 0x0300),
                (256, 1),
                (372, 59),
                (376, 1),
                (504, 1),
                // Teleport the player, taking X from the counter.
                (636, 44),
                (640, 0x03000300),
                (652, 5010),
                (660, 21),
                (768, 2),
            ],
        ))
        .unwrap();
        let mut state = State {
            scenery_object: Some(object.clone().invocation()),
            ..Default::default()
        };
        let first = code
            .run(&input, View::Writable(&mut state), &source())
            .unwrap();
        assert_eq!(first.outcome, Outcome::Return { run_default: false });
        let effects = state.scenery_object.take().unwrap();
        assert_eq!(effects.art_numbers, [1]);
        assert_eq!(effects.destination, None);
        state = serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        state.scenery_object = Some(object.invocation());
        let second = code
            .run(&input, View::Writable(&mut state), &source())
            .unwrap();
        assert_eq!(second.outcome, Outcome::Return { run_default: true });
        let effects = state.scenery_object.unwrap();
        assert!(effects.art_numbers.is_empty());
        assert_eq!(
            effects.destination,
            Some(super::super::jumps::Destination {
                map: Some(5010),
                tile: (1, 21)
            })
        );
    }

    #[test]
    fn dialogue_conditions_use_invocation_locations_and_meeting_history() {
        let bytes = original_rows(
            2,
            &[
                (64, 34),
                (68, 0x03030301),
                (80, 2),
                (84, 102),
                (88, 102),
                (152, 1), // Outside the attachee's range: return immediately.
                (196, 10),
                (200, 0x1501),
                (240, 4),
                (244, 3),
                (252, 205),
                (284, 4),
                (288, 3),
                (296, 1),
            ],
        );
        let code = Code::decode(&bytes).unwrap();
        let attachment = attachment("npc", Event::Dialogue);
        let mut input = invocation(&attachment);
        input.locations = [Some((104, 104)), Some((100, 100))];
        let state = State::default();
        let run = |input: &Invocation<'_>| code.run(input, View::ReadOnly(&state), &source());
        input.met = Some(false);
        assert_eq!(run(&input).unwrap().outcome, Outcome::Dialogue { line: 1 });
        input.met = Some(true);
        assert_eq!(
            run(&input).unwrap().outcome,
            Outcome::Dialogue { line: 205 }
        );
        input.locations[1] = Some((99, 100));
        assert_eq!(
            run(&input).unwrap().outcome,
            Outcome::Return { run_default: false }
        );
        input.locations[1] = None;
        assert_eq!(run(&input).unwrap_err().statement, Some(0));
    }

    #[test]
    fn quest_giver_reaction_follows_new_personal_transitions_only() {
        let origin = || Origin {
            resource: "dlg/fixture.dlg".into(),
            mount: "fixture".into(),
            line: 1,
            object: "npc".into(),
        };
        let mut state = State {
            interaction: Some(Interaction {
                reaction: Some(30),
                ..Default::default()
            }),
            ..Default::default()
        };
        for (next, expected) in [
            (Status::Mentioned, 30),
            (Status::Accepted, 41),
            (Status::Achieved, 41),
            (Status::Completed, 51),
            (Status::Completed, 51),
            (Status::Botched, 51),
        ] {
            state.set_player_quest(1000, next, origin).unwrap();
            assert_eq!(state.interaction.as_ref().unwrap().reaction, Some(expected));
        }
        state
            .set_player_quest(1001, Status::Accepted, origin)
            .unwrap();
        state.quests.set_global(1001, Status::Botched).unwrap();
        state
            .set_player_quest(1001, Status::Completed, origin)
            .unwrap();
        let facts = state.interaction.unwrap();
        assert_eq!(
            facts.operations,
            [Transfer::Reaction(11), Transfer::Reaction(10)]
        );
    }

    #[test]
    fn logbook_quest_and_rumor_changes_survive_acknowledgment_and_reload() {
        let origin = || Origin {
            resource: "dlg/fixture.dlg".into(),
            mount: "fixture".into(),
            line: 1,
            object: "npc".into(),
        };
        let reload = |state: &State| -> State {
            serde_json::from_slice(&serde_json::to_vec(state).unwrap()).unwrap()
        };
        let mut state = State::default();
        state.quests.set_global(1000, Status::Botched).unwrap();
        state
            .set_player_quest(1000, Status::Accepted, origin)
            .unwrap();
        state.learn_rumor(1000, true).unwrap();
        assert!(
            !state.logbook_notice.pending,
            "neither change added a visible entry"
        );
        for status in [
            Status::Mentioned,
            Status::Accepted,
            Status::Achieved,
            Status::Completed,
        ] {
            state.set_player_quest(1001, status, origin).unwrap();
            state = reload(&state);
            assert!(state.logbook_notice.pending);
            drop(state.logbook_notice.open(true));
            state.set_player_quest(1001, status, origin).unwrap();
            assert!(!state.logbook_notice.pending);
        }
        state.game_minute = 18;
        state.learn_rumor(2146, false).unwrap();
        assert!(reload(&state).logbook_notice.pending);
        let book = state.logbook_notice.open(true);
        state.game_minute += 10;
        state.learn_rumor(1002, false).unwrap();
        assert!(!reload(&state).logbook_notice.pending);
        drop(book);
        state.learn_rumor(2146, false).unwrap();
        assert_eq!(state.rumors[&2146], 18);
        assert!(!state.logbook_notice.pending);
        state.learn_rumor(2146, true).unwrap();
        assert!(state.logbook_notice.pending);
        drop(state.logbook_notice.open(true));
        state.learn_rumor(2146, true).unwrap();
        assert!(!state.logbook_notice.pending);
        let mut legacy = serde_json::to_value(state).unwrap();
        legacy.as_object_mut().unwrap().remove("logbook_notice");
        let migrated: State = serde_json::from_value(legacy).unwrap();
        assert_eq!(migrated.rumors[&2146], 18);
        assert!(!migrated.logbook_notice.pending);
    }

    #[test]
    fn logbook_blessing_and_curse_actions_notify_only_on_player_award_changes() {
        let owner = attachment("npc", Event::Dialogue);
        let input = invocation(&owner);
        let mut state = State {
            game_minute: 45,
            ..State::default()
        };
        for (add, remove, predicate) in [(25, 26, 8), (27, 28, 9)] {
            let apply = |state: &mut State, op, focus: u32| {
                Code::decode(&original_rows(
                    2,
                    &[(108, op), (112, 3 | (focus << 8)), (120, 67), (240, 2)],
                ))
                .unwrap()
                .run(&input, View::Writable(state), &source())
                .unwrap();
            };
            let check = Code::decode(&original_rows(
                1,
                &[(64, predicate), (68, 0x300), (80, 67), (108, 2), (152, 1)],
            ))
            .unwrap();
            let has = |s: &State| {
                check
                    .run(&input, View::ReadOnly(s), &source())
                    .unwrap()
                    .outcome
                    == Outcome::Return { run_default: true }
            };
            apply(&mut state, add, 1); // The NPC attachee.
            apply(&mut state, remove, 0);
            assert!(!has(&state) && !state.logbook_notice.pending);
            let award_time = state.game_minute;
            apply(&mut state, add, 0);
            let kind = if add == 25 {
                AwardKind::Blessing
            } else {
                AwardKind::Curse
            };
            assert_eq!(state.award_notices, [(kind, 67)]);
            state = serde_json::from_value(serde_json::to_value(&state).unwrap()).unwrap();
            assert!(has(&state) && state.logbook_notice.pending);
            drop(state.logbook_notice.open(true));
            state.game_minute = award_time + 5;
            apply(&mut state, add, 0);
            assert!(!state.logbook_notice.pending);
            let awards = if add == 25 {
                &state.blessings
            } else {
                &state.curses
            };
            assert_eq!(
                awards.as_slice(),
                [Award {
                    id: 67,
                    second: award_time * 60
                }]
            );
            apply(&mut state, remove, 21);
            assert!(state.award_notices.is_empty());
            assert!(!has(&state) && state.logbook_notice.pending);
            drop(state.logbook_notice.open(true));
            state.game_minute = 45;
        }
    }

    #[test]
    fn reputation_actions_check_the_focused_actor_and_preserve_acquisition_time() {
        let owner = attachment("npc", Event::Dialogue);
        let mut input = invocation(&owner);
        let operation = |op, focus: u32| {
            Code::decode(&original_rows(
                2,
                &[(108, op), (112, 0x300 | focus), (124, 1017), (240, 2)],
            ))
            .unwrap()
        };
        let check = Code::decode(&original_rows(
            1,
            &[(64, 33), (68, 0x300), (80, 1017), (108, 2), (152, 1)],
        ))
        .unwrap();
        let mut state = State {
            game_minute: 132,
            ..State::default()
        };
        let award = operation(72, 0);
        let has = |input: &Invocation<'_>, state: &State| {
            check
                .run(input, View::ReadOnly(state), &source())
                .unwrap()
                .outcome
                == Outcome::Return { run_default: true }
        };
        input.triggerer = Actor::Mobile;
        award
            .run(&input, View::Writable(&mut state), &source())
            .unwrap();
        assert!(state.reputations.is_empty());
        operation(72, 21)
            .run(&input, View::Writable(&mut state), &source())
            .unwrap();
        assert!(!has(&input, &state));
        input.triggerer = Actor::Player;
        assert!(has(&input, &state));
        state.game_minute += 10;
        drop(state.logbook_notice.open(true));
        award
            .run(&input, View::Writable(&mut state), &source())
            .unwrap();
        assert!(!state.logbook_notice.pending);
        assert_eq!(state.reputations.len(), 1);
        assert_eq!(state.reputations[0].minute, Some(132));
        let mut loaded: State =
            serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        assert_eq!(loaded.reputations, state.reputations);
        operation(73, 1)
            .run(&input, View::Writable(&mut loaded), &source())
            .unwrap();
        assert!(has(&input, &loaded));
        operation(73, 0)
            .run(&input, View::Writable(&mut loaded), &source())
            .unwrap();
        assert!(!has(&input, &loaded));
        assert!(loaded.logbook_notice.pending);
        let mut legacy = serde_json::to_value(state).unwrap();
        legacy["reputations"] = serde_json::json!([1017, 1049]);
        let migrated: State = serde_json::from_value(legacy).unwrap();
        assert!(migrated.has_reputation(1049));
        assert_eq!(migrated.reputations[0].minute, None);
        migrated.validate().unwrap();
    }

    #[test]
    fn sector_use_toggles_only_the_target_map_and_survives_serialization() {
        let code = Code::decode(&original_rows(
            2,
            &[
                (64, 45),
                (68, 0x0303),
                (76, 127),
                (80, 64),
                (108, 106),
                (112, 0x0303),
                (120, 65),
                (124, 100),
                (240, 2),
            ],
        ))
        .unwrap();
        let owner = attachment("door", Event::Use);
        let input = invocation(&owner);
        let sector = sector_operand(Some(127), Some(64)).unwrap();
        let mut state = State::default();
        let map = Arc::new(("exterior".to_owned(), BTreeSet::from([sector])));
        state.sector_map = Some(map.clone());
        for _ in 0..2 {
            code.run(&input, View::Writable(&mut state), &source())
                .unwrap();
            assert_eq!(state.sector_toggles["exterior"], BTreeSet::from([sector]));
            state = serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
            state.sector_map = Some(map.clone());
        }
        state.sector_map = Some(Arc::new(("interior".to_owned(), BTreeSet::new())));
        code.run(&input, View::Writable(&mut state), &source())
            .unwrap();
        assert_eq!(state.sector_toggles.len(), 1);
    }

    #[test]
    fn original_quest_opcodes_use_distinct_pc_and_global_state() {
        let attachment = attachment("npc", Event::Dialogue);
        let input = Invocation {
            attachment: &attachment,
            triggerer: Actor::Player,
            position: 0,
            hour: 12,
            follows_player: None,
            npc_flags: None,
            locations: [None; 2],
            met: None,
        };
        let mut state = State::default();
        // Write PC Accepted, then test it on the triggerer and set global
        // Botched. A subsequent write resolves to Botched for the PC.
        let bytes = original_rows(
            3,
            &[
                (108, 16),
                (112, 0x030300),
                (124, 1009),
                (128, 2),
                (196, 6),
                (200, 0x030300),
                (212, 1009),
                (216, 2),
                (240, 17),
                (244, 0x0303),
                (252, 1009),
                (256, 6),
                (328, 7),
                (332, 0x0303),
                (340, 1009),
                (344, 6),
                (372, 16),
                (376, 0x030315),
                (388, 1009),
                (392, 3),
            ],
        );
        Code::decode(&bytes)
            .unwrap()
            .run(&input, View::Writable(&mut state), &source())
            .unwrap();
        assert_eq!(state.quests.status(1009, false), Some(Status::Botched));
        assert_eq!(state.quests.status(1009, true), Some(Status::Botched));
        assert_eq!(state.read(&attachment, Slot::GlobalFlag(1009)), Some(0));

        let mut state = State::default();
        // The global default is Accepted even if the PC has never heard of this
        // quest. An NPC triggerer reads that status and cannot receive the award.
        let complete = fixture(
            2,
            &[
                (64, 6),
                (68, 0x030300),
                (80, 1009),
                (84, 2),
                (108, 16),
                (112, 0x030300),
                (124, 1009),
                (128, 4),
                (152, 1),
                (240, 2),
            ],
        );
        let npc = Invocation {
            triggerer: Actor::Mobile,
            ..input
        };
        let finished = complete
            .code
            .run(&npc, View::Writable(&mut state), &source())
            .unwrap();
        assert_eq!(finished.outcome, Outcome::Return { run_default: true });
        assert_eq!(state.quests.status(1009, false), Some(Status::Unknown));
        assert_eq!(state.quests.status(1009, true), Some(Status::Accepted));
    }

    #[test]
    fn script_item_and_gold_actions_update_the_staged_owners() {
        // Transfer the named item from the attachee to the triggerer, debit the
        // triggerer's purse, then evaluate has-item-named on its new owner.
        let bytes = original_rows(
            3,
            &[
                (108, 41),
                (112, 0x00000103),
                (120, 4402),
                (240, 35),
                (244, 0x0300),
                (256, (-100i32) as u32),
                (328, 17),
                (332, 0x0300),
                (344, 4402),
                (372, 2),
                (416, 1),
            ],
        );
        let owner = attachment("npc", Event::Dialogue);
        let context = invocation(&owner);
        let mut state = State {
            interaction: Some(Interaction {
                gold: [100, 0],
                items: vec![(1, 4402, "key".into())],
                ..Interaction::default()
            }),
            ..State::default()
        };
        let code = Code::decode(&bytes).unwrap();
        let result = code
            .run(&context, View::Writable(&mut state), &source())
            .unwrap();
        assert_eq!(result.outcome, Outcome::Return { run_default: true });
        let facts = state.interaction.unwrap();
        assert_eq!(facts.gold, [0, 0]);
        assert_eq!(facts.items[0].0, 0);
        assert_eq!(
            facts.operations,
            vec![
                Transfer::Item {
                    id: "key".into(),
                    from: 1,
                    to: 0,
                    optional: true
                },
                Transfer::Gold {
                    actor: 0,
                    delta: -100
                }
            ]
        );
    }

    fn source() -> Source {
        Source {
            virtual_path: "scr/fixture.scr".into(),
            mount_id: crate::vfs::MountId::GENERATED,
            mount_path: "test".into(),
            loose_path: None,
            storage: crate::vfs::Storage::Loose,
            mod_id: None,
        }
    }

    pub(in crate::content) fn original_rows(count: usize, fields: &[(usize, u32)]) -> Vec<u8> {
        let mut bytes = vec![0; 64 + count * 132];
        bytes[52..56].copy_from_slice(&(count as u32).to_le_bytes());
        for &(offset, word) in fields {
            bytes[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
        }
        bytes
    }

    pub(in crate::content) fn fixture(count: usize, fields: &[(usize, u32)]) -> Script {
        Script {
            code: Code::decode(&original_rows(count, fields)).unwrap(),
            source: source(),
            initial: Local::default(),
        }
    }

    #[test]
    fn queued_newspapers_respect_priority_capacity_and_saved_story_ids() {
        let queue = |state: &mut State, id, priority| {
            let script = fixture(
                2,
                &[
                    (108, 85),
                    (112, 0x0303),
                    (120, id),
                    (124, priority),
                    (240, 1),
                ],
            );
            let tile = attachment("tile", Event::Tile);
            script.execute(&invocation(&tile), state).unwrap();
        };
        let mut state = State::default();
        for id in 1..=21 {
            queue(&mut state, id, 0);
        }
        assert_eq!(state.pending_newspapers.len(), 20);
        assert_eq!(state.pending_newspapers[19], 21);
        let mut state: State =
            serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        queue(&mut state, 7, 1);
        assert_eq!(state.pending_newspapers[0], 1);
        queue(&mut state, 22, 1);
        assert_eq!(state.pending_newspapers[0..2], [22, 1]);
        assert_eq!(state.pending_newspapers[19], 19);
        queue(&mut state, 5000, 1);
        queue(&mut state, 5000, 1);
        assert_eq!(state.pending_newspapers[0..2], [5000, 5000]);
    }

    #[test]
    fn loop_attack_resolves_the_actual_triggerer_and_skips_self() {
        let script = fixture(
            4,
            &[
                (108, 18),
                (112, 8), // everyone in the vicinity
                (240, 36),
                (244, 10), // current object against triggerer
                (372, 19),
                (504, 1),
            ],
        );
        let id = |n| crate::sector::objects::OriginalId {
            kind: 2,
            payload: [n; 16],
        };
        let owner = attachment("speaker", Event::Dialogue);
        let mut input = invocation(&owner);
        let mut state = State {
            actor_vicinity: Some((owner.owner.clone(), vec![])),
            interaction: Some(Interaction::default()),
            ..Default::default()
        };
        script.execute(&input, &mut state).unwrap();
        assert!(state.interaction.as_ref().unwrap().operations.is_empty());
        state.actor_vicinity.as_mut().unwrap().1 = vec![
            Actor::Npc(id(1), None),
            Actor::Player,
            Actor::Npc(id(2), None),
        ];
        script.execute(&input, &mut state).unwrap();
        let facts = state.interaction.as_mut().unwrap();
        assert_eq!(
            facts.operations,
            [Transfer::AttackPlayer(id(1)), Transfer::AttackPlayer(id(2))]
        );
        facts.operations.clear();
        input.triggerer = Actor::Npc(id(3), None);
        assert!(script.execute(&input, &mut state).is_err());
        assert!(state.interaction.unwrap().operations.is_empty());
    }

    #[test]
    fn group_visibility_reads_each_loop_actor_and_requires_its_flags() {
        let script = fixture(
            4,
            &[
                (108, 18),
                (112, 13), // everyone in the triggerer's group
                (196, 15),
                (200, 10), // current object is invisible
                (284, 11),
                (288, 0x030101),
                (296, 7),
                (300, 7),
                (304, 1), // else gv7 += 1
                (372, 19),
                (504, 1),
            ],
        );
        let id = crate::sector::objects::OriginalId {
            kind: 2,
            payload: [7; 16],
        };
        let owner = attachment("speaker", Event::Dialogue);
        let mut state = State {
            interaction: Some(Interaction::default()),
            ..Default::default()
        };
        state.followers.insert(
            id.key(),
            party::Follower {
                name: 7,
                leader_level: 1,
                scripted: false,
                forced: false,
                waiting: false,
                dead: false,
                orders: Default::default(),
            },
        );
        let input = invocation(&owner);
        let fault = script.execute(&input, &mut state).unwrap_err();
        assert_eq!(fault.statement, Some(1));
        assert_eq!(fault.operation.unwrap().opcode, 15);
        for (pc, follower, count) in [(0, 0x200, 2), (0, 1, 1), (1, 0, 1), (1, 1, 0)] {
            let facts = state.interaction.as_mut().unwrap();
            facts.spell_flags = Some(pc);
            facts.actor_spell_flags.insert(id, follower);
            state.variables.clear();
            assert_eq!(script.execute(&input, &mut state).unwrap().statement, 3);
            assert_eq!(state.read(&owner, Slot::GlobalVariable(7)), Some(count));
        }
    }

    #[test]
    fn dialogue_loop_death_uses_the_selected_actors_current_hp() {
        let id = crate::sector::objects::OriginalId {
            kind: 2,
            payload: [1; 16],
        };
        let actor = Actor::Npc(id, None);
        let mut state = State {
            interaction: Some(Interaction {
                vitals: [[8, 8], [0, 8]],
                speaker: Some(Speaker {
                    owner: "speaker".into(),
                    vicinity: vec![actor, Actor::Player],
                    health: BTreeMap::new(),
                    player_controlled: BTreeSet::new(),
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(state.loop_actor_dead(actor, "speaker"), None);
        assert_eq!(state.loop_actor_dead(Actor::Player, "speaker"), Some(false));
        for hp in [1, 0, -1] {
            state
                .interaction
                .as_mut()
                .unwrap()
                .speaker
                .as_mut()
                .unwrap()
                .health
                .insert(id, hp);
            assert_eq!(state.loop_actor_dead(actor, "speaker"), Some(hp <= 0));
        }
    }

    #[test]
    fn actor_protection_toggles_the_authored_bit_by_identity_across_reload() {
        let actor = crate::sector::objects::OriginalId {
            kind: 2,
            payload: [9; 16],
        };
        let owner = actor.key();
        let a = attachment(&owner, Event::Heartbeat);
        let mut input = invocation(&a);
        input.triggerer = Actor::Npc(actor, None);
        let script = fixture(2, &[(108, 57), (112, 1), (240, 2)]);
        let mut s = State::default();
        let flags = 0x4030;
        let protected = flags | 0x0040_0000;
        for (original, expected) in [(flags, protected), (protected, flags)] {
            script
                .code
                .run(&input, View::Writable(&mut s), &source())
                .unwrap();
            s = serde_json::from_value(serde_json::to_value(s).unwrap()).unwrap();
            assert_eq!(s.actor_object_flags(&owner, flags), expected);
            assert_eq!(s.actor_object_flags(&owner, protected), original);
            assert_eq!(s.actor_object_flags("player", flags), flags);
        }
    }

    #[test]
    fn heartbeat_visual_resolves_the_attached_actor() {
        let npc = crate::sector::objects::OriginalId {
            kind: 2,
            payload: [1; 16],
        };
        let code = fixture(2, &[(108, 104), (112, 0x0103), (120, 42), (240, 2)]);
        for event in [Event::FirstHeartbeat, Event::Heartbeat] {
            let owner = attachment(&npc.key(), event);
            let mut input = invocation(&owner);
            let mut state = State::default();
            assert!(code.execute(&input, &mut state).is_err());
            assert!(state.spell_eyes.is_empty());
            input.triggerer = Actor::Npc(npc, None);
            code.execute(&input, &mut state).unwrap();
            assert_eq!(state.spell_eyes, [(EyeTarget::Mobile(npc), 42)]);
        }
    }

    #[test]
    fn heartbeat_range_only_replaces_the_expected_owner_to_party_gate() {
        let mut script = fixture(
            2,
            &[
                (108, 71),
                (112, 0x021501),
                (128, 7),
                (196, 5),
                (200, 0x0302),
                (208, 7),
                (212, 3),
                (284, 2),
            ],
        );
        let code = &mut script.code;
        for rule in ["0 1 4 30 1", "0 2 3 30 1", "0 1 3 -1 1", "0 1 3 30"] {
            assert_eq!(code.apply_heartbeat_range(rule), None);
            assert_eq!(code.statements[1].condition.literal(1), Some(3));
        }
        code.statements[0].action.values[2] = 6;
        assert_eq!(code.apply_heartbeat_range("0 1 3 30 1"), None);
        code.statements[0].action.values[2] = 7;
        assert_eq!(code.apply_heartbeat_range("0 1 3 30 1"), Some(31));
        assert_eq!(code.statements[1].condition.literal(1), Some(30));
    }

    #[test]
    #[ignore = "requires installed Tarant scripts"]
    fn installed_m172_appleby_quest_suppresses_the_raid() {
        let root = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut vfs = Vfs::from_game(root, crate::vfs::Policy::Ce).unwrap();
        let npc = crate::sector::objects::OriginalId {
            kind: 2,
            payload: [1; 16],
        };
        let mut owner = attachment(&npc.key(), Event::Heartbeat);
        owner.initial = Local::default();
        owner.script = 1169;
        let mut program = Script::load(&mut vfs, owner.script).unwrap();
        assert_eq!(program.heartbeat_range(&mut vfs, owner.script), Some(31));
        let mut input = invocation(&owner);
        input.triggerer = Actor::Npc(npc, None);
        input.locations = [Some((30, 30)); 2];
        input.hour = 0;
        for status in [Status::Accepted, Status::Achieved, Status::Completed] {
            let mut state = State {
                heartbeat: Some(HeartbeatContext {
                    player_tile: Some((31, 30)),
                    initially_off: true,
                    ..Default::default()
                }),
                ..Default::default()
            };
            state
                .set_player_quest(1041, status, || Origin {
                    resource: "fixture".into(),
                    mount: "fixture".into(),
                    line: 0,
                    object: owner.owner.clone(),
                })
                .unwrap();
            assert_eq!(state.quests.status(1041, false), Some(status));
            program.execute(&input, &mut state).unwrap();
            assert!(state.actor_off(&owner.owner, true));
            assert!(!state.global_flag(2459));
            assert!(state.spell_eyes.is_empty());
        }
    }

    #[test]
    fn script_eye_targets_the_stepping_critter_or_local_player() {
        let tile = attachment("tile", Event::Tile);
        let mut input = invocation(&tile);
        let npc = crate::sector::objects::OriginalId {
            kind: 2,
            payload: [1; 16],
        };
        input.triggerer = Actor::Npc(npc, None);
        for (focus, target) in [(0, Some(npc)), (21, None)] {
            let code = Code::decode(&original_rows(
                2,
                &[(108, 120), (112, 3 | (focus << 8)), (120, 27), (240, 1)],
            ))
            .unwrap();
            let mut state = State::default();
            code.run(&input, View::Writable(&mut state), &source())
                .unwrap();
            assert_eq!(
                state.spell_requests,
                [SpellRequest::ScriptEye { eye: 27, target }]
            );
        }
    }

    #[test]
    fn group_equipment_checks_each_wearer_and_ignores_carried_items() {
        let owner = attachment("speaker", Event::Dialogue);
        let input = invocation(&owner);
        let mut state = State {
            interaction: Some(Interaction {
                speaker: Some(Speaker {
                    owner: owner.owner.clone(),
                    vicinity: vec![],
                    health: BTreeMap::new(),
                    player_controlled: BTreeSet::new(),
                }),
                item_followers: [1, 2]
                    .map(|n| crate::sector::objects::OriginalId {
                        kind: 2,
                        payload: [n; 16],
                    })
                    .to_vec(),
                items: vec![(0, 42, "pack".into()), (3, 42, "follower pack".into())],
                ..Default::default()
            }),
            ..Default::default()
        };
        let test = |focus: u32| {
            fixture(
                1,
                &[(64, 21), (68, focus | 0x300), (80, 42), (108, 2), (152, 1)],
            )
        };
        let every = test(13);
        let any = test(14);
        let check = |state: &mut State, sides: &[u8], all, one| {
            state.interaction.as_mut().unwrap().worn =
                sides.iter().map(|&side| (side, 42)).collect();
            for (script, run_default) in [(&every, all), (&any, one)] {
                assert_eq!(
                    script.inspect(&input, state).unwrap().outcome,
                    Outcome::Return { run_default },
                    "worn by {sides:?}"
                );
            }
        };
        check(&mut state, &[1, 2], false, false);
        check(&mut state, &[0], false, true);
        check(&mut state, &[3], false, true);
        check(&mut state, &[4], false, true);
        check(&mut state, &[0, 3], false, true);
        check(&mut state, &[0, 3, 4], true, true);
        state.interaction.as_mut().unwrap().item_followers.clear();
        check(&mut state, &[0], true, true);
        // A speaking follower already has an inventory on side 1.
        state.followers.insert(
            owner.owner.clone(),
            party::Follower {
                name: 7,
                leader_level: 1,
                scripted: false,
                forced: false,
                waiting: false,
                dead: false,
                orders: Default::default(),
            },
        );
        check(&mut state, &[0], false, true);
        check(&mut state, &[0, 1], true, true);
        state.followers.get_mut(&owner.owner).unwrap().waiting = true;
        check(&mut state, &[1], false, false);
    }

    #[test]
    fn tile_equipment_tests_distinguish_the_player_from_the_triggerer() {
        let tile = attachment("tile", Event::Tile);
        let state = State {
            player_worn: Some([2848].into()),
            tile_worn: Some([2100].into()),
            ..Default::default()
        };
        for (focus, item, expected) in [(21, 2848, true), (0, 2848, false), (0, 2100, true)] {
            let code = Code::decode(&original_rows(
                1,
                &[
                    (64, 21),
                    (68, focus | 0x300),
                    (80, item),
                    (108, 2),
                    (152, 1),
                ],
            ))
            .unwrap();
            let result = code
                .run(&invocation(&tile), View::ReadOnly(&state), &source())
                .unwrap();
            assert_eq!(
                result.outcome,
                Outcome::Return {
                    run_default: expected
                }
            );
        }
        let saved = r#"{"Cast":{"spell":56,"target":null,"during_damage":false}}"#;
        assert_eq!(
            serde_json::from_str::<SpellRequest>(saved).unwrap(),
            SpellRequest::Cast {
                spell: 56,
                target: None,
                during_damage: false,
                resistible: false
            }
        );
    }

    fn attachment(owner: &str, event: Event) -> Attachment {
        Attachment {
            owner: owner.into(),
            event,
            script: 10,
            initial: Local::new(1 << 2, 15 << 16),
        }
    }

    fn invocation(attachment: &Attachment) -> Invocation<'_> {
        Invocation {
            attachment,
            triggerer: Actor::Player,
            position: 0,
            hour: 12,
            follows_player: None,
            npc_flags: None,
            locations: [None; 2],
            met: None,
        }
    }

    #[test]
    fn m169_departure_requires_distance_self_teleport_and_detachment() {
        // distance(self, PC) -> temporary 0. If 15 <= distance, move self
        // to the assigned standpoint and detach. Otherwise return.
        let mut p = fixture(
            4,
            &[
                (108, 71),
                (112, 0x021501),
                (196, 5),
                (200, 0x0203),
                (208, 15),
                (240, 44),
                (244, 0x03030301),
                (256, 5000),
                (260, 41),
                (264, 55),
                (284, 2),
                (372, 5),
                (504, 2),
            ],
        );
        let handler = attachment("npc", Event::Heartbeat);
        let eligible = |p: &Script, goal| p.code.departure_to(&State::default(), &handler, goal);
        let home = (41, 55);
        assert!(eligible(&p, home));
        assert!(!eligible(&p, (41, 56)));
        let mut input = invocation(&handler);
        input.locations[1] = Some((10, 20));
        for distance in [14, 15] {
            input.locations[0] = Some((10 + distance, 20));
            let mut state = State {
                heartbeat: Some(HeartbeatContext::default()),
                ..State::default()
            };
            p.execute(&input, &mut state).unwrap();
            assert_eq!(
                state.npc_teleport.map(|d| d.tile),
                (distance == 15).then_some(home)
            );
            assert_eq!(state.detached.contains_key("npc"), distance == 15);
        }
        p.code.statements[1].condition.values[1] = 1;
        assert!(!eligible(&p, home));
        p.code.statements[1].condition.values[1] = 0;
        p.code.statements[1].action.types[0] = 0;
        assert!(!eligible(&p, home));
        p.code.statements[1].action.types[0] = 1;
        for action in [0, 8, 77] {
            p.code.statements[2].action.opcode = action;
            assert!(!eligible(&p, home));
        }
    }

    #[test]
    fn call_script_ex_uses_the_targets_dialog_attachment_and_locals() {
        let files = crate::content::save::Store::temporary();
        let dir = files.directory().join("scr");
        std::fs::create_dir_all(&dir).unwrap();
        // Call my Dialog at row 1 with the local PC, then set a caller flag.
        let caller = original_rows(
            3,
            &[
                (108, 81),
                (112, 0x15030301),
                (124, 9),
                (128, 1),
                (240, 100),
                (244, 3),
                (252, 5),
                (372, 1),
            ],
        );
        // A standalone caller has its own header and inherits an NPC triggerer.
        let wrapper = original_rows(2, &[(108, 7), (112, 0x01000303), (120, 10), (240, 1)]);
        // At entry 1 measure triggerer-to-attachee distance into gv6, set a local
        // flag, then request the DLG line held in the object's saved counter 0.
        let callee = original_rows(
            4,
            &[
                (108, 1),
                (240, 71),
                (244, 0x010100),
                (260, 6),
                (372, 8),
                (376, 3),
                (384, 2),
                (504, 4),
            ],
        );
        std::fs::write(dir.join("00009wrapper.scr"), wrapper).unwrap();
        std::fs::write(dir.join("00010caller.scr"), caller).unwrap();
        std::fs::write(dir.join("00011callee.scr"), callee).unwrap();
        let mut vfs = Vfs::new(crate::vfs::Policy::Ce);
        vfs.mount_directory(files.directory()).unwrap();
        let code = Script::load(&mut vfs, 9).unwrap();
        let id = crate::sector::objects::OriginalId {
            kind: 2,
            payload: [1; 16],
        };
        let a = attachment(&id.key(), Event::Dialogue);
        let input = Invocation {
            triggerer: Actor::Mobile,
            locations: [Some((30, 30)), Some((4, 6))],
            ..invocation(&a)
        };
        let mut state = State {
            interaction: Some(Interaction {
                mobile: Some(TimerMobile {
                    id,
                    name: None,
                    destroy: None,
                }),
                dialogue_handler: Some((0, Local::new(0, 7))),
                player_tile: Some((4, 9)),
                ..Default::default()
            }),
            ..Default::default()
        };
        state
            .replacements
            .entry(a.owner.clone())
            .or_default()
            .insert(Event::Dialogue, 11);
        for line in [7, 12] {
            if line == 12 {
                state.set_local(&a, Local::new(0, 12));
            }
            code.execute_in(&mut vfs, &input, &mut state).unwrap();
            assert_eq!(
                std::mem::take(&mut state.speeches),
                [Speech {
                    owner: a.owner.clone(),
                    script: Some(11),
                    statement: 3,
                    line,
                    dialogue: true,
                }]
            );
            assert!(state.global_flag(5));
            assert_eq!(state.variables[&6], 3);
            assert_eq!(state.local(&a).flag(2), Some(1));
        }
        state
            .detached
            .entry(a.owner.clone())
            .or_default()
            .insert(Event::Dialogue);
        code.execute_in(&mut vfs, &input, &mut state).unwrap();
        assert!(state.speeches.is_empty());
        std::fs::remove_dir_all(files.directory()).unwrap();
    }

    #[test]
    #[ignore = "requires installed Kerghan and companion scripts"]
    fn installed_kerghan_companion_allegiances() {
        let mut vfs = Vfs::from_game(
            std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
            crate::vfs::Policy::Ce,
        )
        .unwrap();
        let script = Script::load(&mut vfs, 1105).unwrap();
        let a = attachment("speaker", Event::Dialogue);
        let companion = |name: u32| {
            let mut payload = [0; 16];
            payload[..4].copy_from_slice(&name.to_le_bytes());
            crate::sector::objects::OriginalId { kind: 2, payload }
        };
        for (row, evil_virgil, rebels) in [
            (72, false, vec![6616]),
            (53, false, vec![6577, 6409]),
            (53, true, vec![6577]),
        ] {
            let mut state = State::default();
            state.initialize_random();
            let mut vicinity = vec![Actor::Player];
            for name in [6409, 6616, 6577] {
                let id = companion(name);
                vicinity.push(Actor::Npc(id, Some(name)));
                state.followers.insert(
                    id.key(),
                    party::Follower {
                        leader_level: 40,
                        name,
                        scripted: false,
                        forced: false,
                        waiting: false,
                        orders: Default::default(),
                        dead: false,
                    },
                );
            }
            if evil_virgil {
                state.set_global_flag(2449).unwrap();
            }
            state.actor_vicinity = Some((a.owner.clone(), vicinity));
            state.interaction = Some(Interaction::default());
            script
                .execute_in(
                    &mut vfs,
                    &Invocation {
                        position: row,
                        ..invocation(&a)
                    },
                    &mut state,
                )
                .unwrap();
            let attackers: Vec<_> = state
                .interaction
                .unwrap()
                .operations
                .into_iter()
                .filter_map(|op| match op {
                    Transfer::AttackPlayer(id) => Some(id),
                    _ => None,
                })
                .collect();
            assert_eq!(
                attackers,
                rebels.iter().copied().map(companion).collect::<Vec<_>>()
            );
            for name in [6409, 6616, 6577] {
                assert_eq!(
                    state.followers.contains_key(&companion(name).key()),
                    !rebels.contains(&name)
                );
            }
        }
    }

    #[test]
    #[ignore = "requires installed original SCR files"]
    fn installed_fade_time_sound_and_track_operands() {
        let mut vfs = Vfs::from_game(
            std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
            crate::vfs::Policy::Ce,
        )
        .unwrap();
        for (number, position, fade) in [
            (
                2015,
                0,
                Fade {
                    seconds: 300,
                    sound: 21010,
                    movie: 0,
                    delay: 60,
                },
            ),
            (
                1098,
                12,
                Fade {
                    seconds: 3000,
                    sound: 0,
                    movie: 0,
                    delay: 5,
                },
            ),
            (
                1093,
                0,
                Fade {
                    seconds: 0,
                    sound: 1,
                    movie: 4,
                    delay: 0,
                },
            ),
        ] {
            let program = Script::load(&mut vfs, number).unwrap();
            let mut a = attachment("speaker", Event::Dialogue);
            a.script = number;
            let mut state = State {
                game_second: 3600,
                game_minute: 60,
                ..State::default()
            };
            program
                .execute_in(
                    &mut vfs,
                    &Invocation {
                        position,
                        ..invocation(&a)
                    },
                    &mut state,
                )
                .unwrap();
            assert_eq!(state.fades.into_iter().collect::<Vec<_>>(), [fade]);
            assert_eq!(state.game_second, 3600 + fade.seconds);
            if number == 1098 {
                assert!(
                    state.calls.keys().all(|due| *due >= state.game_second)
                        && !state.calls.is_empty()
                );
            }
        }
    }

    #[test]
    fn else_arm_vicinity_loop_schedules_calls_on_each_original_owner_in_order() {
        let owner = attachment("speaker", Event::Dialogue);
        let id = |n| crate::sector::objects::OriginalId {
            kind: 2,
            payload: [n; 16],
        };
        let ids = [id(7), id(4)];
        let code = Code::decode(&original_rows(
            4,
            &[
                (64, 43),
                (68, 3),
                (152, 18),
                (156, 8), // If flag 0 is clear, loop.
                (240, 54),
                (244, 0x0a150303),
                (248, 3),
                (252, 1001),
                (268, 2),
                (372, 19),
                (504, 2),
            ],
        ))
        .unwrap();
        let mut state = State::default();
        let input = invocation(&owner);
        assert_eq!(
            code.run(&input, View::Writable(&mut state), &source())
                .unwrap_err()
                .statement,
            Some(0)
        );
        state.interaction = Some(Interaction {
            speaker: Some(Speaker {
                owner: owner.owner.clone(),
                vicinity: ids.map(|id| Actor::Npc(id, None)).to_vec(),
                health: BTreeMap::new(),
                player_controlled: BTreeSet::new(),
            }),
            ..Default::default()
        });
        assert_eq!(
            code.run(&input, View::Writable(&mut state), &source())
                .unwrap()
                .outcome,
            Outcome::Return { run_default: true }
        );
        let restored: State = serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        assert_eq!(
            restored.calls[&16]
                .iter()
                .map(|call| (&call.owner, call.script, call.triggerer))
                .collect::<Vec<_>>(),
            ids.map(|id| id.key())
                .iter()
                .map(|key| (key, 1001, Actor::Player))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn dialogue_reaction_requires_the_correct_speaker_and_focused_pc() {
        let owner = attachment("speaker", Event::Dialogue);
        let mut input = invocation(&owner);
        let code = Code::decode(&original_rows(
            2,
            &[
                (108, 31),
                (112, 0x010001),
                (128, 12), // Delta comes from global variable 12.
                (240, 2),
            ],
        ))
        .unwrap();
        let mut state = State::default();
        state.write(&owner, Slot::GlobalVariable(12), -7).unwrap();
        state.interaction = Some(Interaction {
            speaker: Some(Speaker {
                owner: "other".into(),
                vicinity: vec![],
                health: BTreeMap::new(),
                player_controlled: BTreeSet::new(),
            }),
            reaction: Some(53),
            ..Default::default()
        });
        let run = |input: &Invocation, state: &mut State| {
            code.run(input, View::Writable(state), &source())
        };
        assert!(run(&input, &mut state).is_err());
        state
            .interaction
            .as_mut()
            .unwrap()
            .speaker
            .as_mut()
            .unwrap()
            .owner = owner.owner.clone();
        input.triggerer = Actor::Container;
        assert!(run(&input, &mut state).is_err());
        assert!(state.interaction.as_ref().unwrap().operations.is_empty());
        input.triggerer = Actor::Player;
        run(&input, &mut state).unwrap();
        let facts = state.interaction.unwrap();
        assert_eq!(facts.operations, [Transfer::Reaction(-7)]);
        assert_eq!(facts.reaction, Some(46));
    }

    #[test]
    #[ignore = "requires installed Bates and Stillwater Will KOS scripts"]
    fn installed_will_kos_visibility_and_reaction() {
        let mut vfs = Vfs::from_game(
            std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
            crate::vfs::Policy::Ce,
        )
        .unwrap();
        let mut guard = attachment("guard", Event::WillKos);
        guard.script = 1157;
        let bates = Script::load(&mut vfs, guard.script).unwrap();
        let mut state = State {
            interaction: Some(Interaction {
                speaker: Some(Speaker {
                    owner: guard.owner.clone(),
                    vicinity: vec![],
                    health: BTreeMap::new(),
                    player_controlled: BTreeSet::new(),
                }),
                reaction: Some(55),
                ..Default::default()
            }),
            ..Default::default()
        };
        // The visibility check precedes the guard's estate permission checks.
        let mut input = invocation(&guard);
        input.position = 3;
        for (visible, stop) in [(false, 3), (true, 5)] {
            state.interaction.as_mut().unwrap().sees_player = Some(visible);
            let run = bates.execute_in(&mut vfs, &input, &mut state).unwrap();
            assert_eq!(run.statement, stop);
            assert_eq!(run.outcome, Outcome::Return { run_default: false });
        }
        guard.script = 2714;
        state.write(&guard, Slot::GlobalVariable(1008), 6).unwrap();
        Script::load(&mut vfs, guard.script)
            .unwrap()
            .execute_in(&mut vfs, &invocation(&guard), &mut state)
            .unwrap();
        let facts = state.interaction.unwrap();
        assert_eq!(facts.reaction, Some(0));
        assert_eq!(
            facts.operations,
            [Transfer::Reaction(-55), Transfer::Attack]
        );
        assert!(state.detached[&guard.owner].contains(&Event::WillKos));
    }

    #[test]
    #[ignore = "requires installed Bates mansion guard scripts"]
    fn installed_m172_guard_disguise_and_permission() {
        let mut vfs = Vfs::from_game(
            std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
            crate::vfs::Policy::Ce,
        )
        .unwrap();
        let mut guard = attachment("guard", Event::Dialogue);
        guard.script = 1160;
        let greeting = Script::load(&mut vfs, guard.script).unwrap();
        let mut sight = attachment("guard", Event::WillKos);
        sight.script = 2833;
        let kos = Script::load(&mut vfs, sight.script).unwrap();
        let follower = crate::sector::objects::OriginalId {
            kind: 2,
            payload: [7; 16],
        };
        // The greeting checks the entire group. The upstairs Will KOS
        // script checks only the triggerer's disguise after checking sight.
        for (wearers, line, admitted_stop, uninvited_stop) in [
            (&[][..], 2, 13, 15),
            (&[0][..], 2, 11, 11),
            (&[3][..], 2, 13, 15),
            (&[0, 3][..], 1, 11, 11),
        ] {
            let mut state = State {
                interaction: Some(Interaction {
                    speaker: Some(Speaker {
                        owner: guard.owner.clone(),
                        vicinity: vec![],
                        health: BTreeMap::new(),
                        player_controlled: BTreeSet::new(),
                    }),
                    item_followers: vec![follower],
                    worn: wearers.iter().map(|&side| (side, 2805)).collect(),
                    items: vec![(0, 2805, "shirt".into()), (3, 2805, "uniform".into())],
                    ..Default::default()
                }),
                ..Default::default()
            };
            state.write(&guard, Slot::GlobalFlag(2117), 1).unwrap();
            greeting
                .execute_in(&mut vfs, &invocation(&guard), &mut state)
                .unwrap();
            assert_eq!(state.speeches.pop().unwrap().line, line);
            for (sees, admitted, statement) in [
                (false, false, 3),
                (true, true, admitted_stop),
                (true, false, uninvited_stop),
            ] {
                let mut check = state.clone();
                check
                    .write(&guard, Slot::GlobalFlag(1024), i32::from(admitted))
                    .unwrap();
                check.interaction.as_mut().unwrap().sees_player = Some(sees);
                let run = kos
                    .execute_in(&mut vfs, &invocation(&sight), &mut check)
                    .unwrap();
                assert_eq!(run.statement, statement);
                let facts = check.interaction.unwrap();
                assert_eq!(
                    facts.operations.contains(&Transfer::Attack),
                    statement == 15
                );
            }
        }
    }

    #[test]
    #[ignore = "requires installed Praetor and Gilbert Bates entry scripts"]
    fn installed_praetor_follower_and_bates_quest_greetings() {
        let mut vfs = Vfs::from_game(
            std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
            crate::vfs::Policy::Ce,
        )
        .unwrap();
        let id = crate::sector::objects::OriginalId {
            kind: 2,
            payload: [7; 16],
        };
        let mut owner = attachment("king", Event::Dialogue);
        owner.script = 1000;
        let mut state = State {
            interaction: Some(Interaction {
                speaker: Some(Speaker {
                    owner: owner.owner.clone(),
                    player_controlled: BTreeSet::new(),
                    vicinity: vec![Actor::Player, Actor::Npc(id, Some(6408))],
                    health: BTreeMap::new(),
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        let king = Script::load(&mut vfs, owner.script).unwrap();
        // An identically named non-follower must pass through to the PC checks.
        assert_eq!(
            king.execute_in(&mut vfs, &invocation(&owner), &mut state)
                .unwrap_err()
                .statement,
            Some(6)
        );
        state.followers.insert(
            id.key(),
            party::Follower {
                leader_level: 1,
                name: 6408,
                forced: false,
                scripted: false,
                waiting: false,
                orders: Default::default(),
                dead: false,
            },
        );
        assert_eq!(
            king.execute_in(&mut vfs, &invocation(&owner), &mut state)
                .unwrap()
                .outcome,
            Outcome::Dialogue { line: 350 }
        );

        owner.script = 1047;
        owner.owner = "bates".into();
        let mut input = invocation(&owner);
        input.met = Some(false);
        let bates = Script::load(&mut vfs, owner.script).unwrap();
        state.interaction = Some(Interaction {
            attachee_dead: Some(false),
            spell_flags: Some(0),
            ..Default::default()
        });
        assert_eq!(
            bates
                .execute_in(&mut vfs, &input, &mut state)
                .unwrap_err()
                .statement,
            Some(12)
        );
        state.interaction.as_mut().unwrap().player_armor = Some(0);
        bates.execute_in(&mut vfs, &input, &mut state).unwrap();
        assert_eq!(state.speeches.last().unwrap().line, 1051);
        let facts = state.interaction.as_mut().unwrap();
        facts.player_armor = Some(1);
        facts.stats[4] = Some(8);
        state
            .set_player_quest(1040, Status::Completed, || Origin {
                resource: "fixture".into(),
                mount: "fixture".into(),
                line: 0,
                object: owner.owner.clone(),
            })
            .unwrap();
        assert_eq!(
            bates
                .execute_in(&mut vfs, &input, &mut state)
                .unwrap()
                .outcome,
            Outcome::Dialogue { line: 1 }
        );
    }

    #[test]
    #[ignore = "requires installed Shrouded Hills scripts"]
    fn installed_campaign_callbacks_use_authored_conditions_and_targets() {
        let root = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut vfs = Vfs::from_game(root, crate::vfs::Policy::Ce).unwrap();
        let mut owner = attachment("shopkeeper", Event::Dialogue);
        owner.script = 1040;
        owner.initial = Local::default();
        let mut state = State::default();
        let mut facts = Interaction {
            attachee_dead: Some(false),
            ..Default::default()
        };
        facts.stats[4] = Some(8);
        facts.containers.push(("other".into(), 1111));
        facts.containers.push(("shop chest".into(), 1207));
        facts.items.push((1, 5607, "camera".into()));
        state.interaction = Some(facts);
        let ristezze = Script::load(&mut vfs, 1040).unwrap();
        let mut input = invocation(&owner);
        assert_eq!(
            ristezze
                .execute_in(&mut vfs, &input, &mut state)
                .unwrap()
                .outcome,
            Outcome::Dialogue { line: 1 }
        );
        input.position = 8;
        assert_eq!(
            ristezze
                .execute_in(&mut vfs, &input, &mut state)
                .unwrap()
                .outcome,
            Outcome::Dialogue { line: 370 }
        );
        assert_eq!(
            state.interaction.as_ref().unwrap().operations,
            [Transfer::StoreItem {
                id: "camera".into(),
                from: 1,
                container: "shop chest".into()
            }]
        );

        owner.script = 1280;
        owner.owner = "doctor".into();
        let mut input = invocation(&owner);
        input.position = 30;
        let doc = Script::load(&mut vfs, 1280).unwrap();
        assert!(matches!(
            doc.execute_in(&mut vfs, &input, &mut state)
                .unwrap()
                .outcome,
            Outcome::Return { .. }
        ));
        assert_eq!(state.walk_targets["doctor"], (90218, 84155));
        assert_eq!(state.standpoints["doctor"][0], Some((90218, 84155)));

        let death = Script::load(&mut vfs, 1043).unwrap();
        owner.event = Event::Dying;
        owner.script = 1043;
        for n in 1..=3 {
            owner.owner = format!("crew {n}");
            death.execute(&invocation(&owner), &mut state).unwrap();
            assert_eq!(state.read(&owner, Slot::GlobalVariable(1005)), Some(n));
            assert_eq!(
                state.read(&owner, Slot::GlobalFlag(1016)),
                Some(i32::from(n == 3))
            );
        }
        assert!(
            state
                .interaction
                .as_ref()
                .unwrap()
                .operations
                .contains(&Transfer::Fate)
        );
        let mut paid = State::default();
        paid.set_global_flag(1015).unwrap();
        paid.interaction = Some(Interaction::default());
        for _ in 0..3 {
            death.execute(&invocation(&owner), &mut paid).unwrap();
        }
        assert!(paid.global_flag(1016));
        assert!(
            !paid
                .interaction
                .unwrap()
                .operations
                .contains(&Transfer::Fate)
        );
    }

    #[test]
    #[ignore = "requires the original third Clue Master's note Use script"]
    fn installed_written_clue_note_uses_the_named_stone_and_distance() {
        let root = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut vfs = Vfs::from_game(root, crate::vfs::Policy::Ce).unwrap();
        let mut note = attachment("clue note", Event::Use);
        note.script = 1614;
        let program = Script::load(&mut vfs, note.script).unwrap();
        let mut input = invocation(&note);
        input.locations = [Some((10, 10)); 2];
        for (name, tile, revealed) in [
            (1623, (12, 12), true),
            (1623, (13, 10), false),
            (1624, (10, 10), false),
        ] {
            let mut state = State {
                item_written_start: Some(0),
                scenery: Some(SceneryContext {
                    names: vec![name],
                    tiles: vec![tile],
                    ..Default::default()
                }),
                ..Default::default()
            };
            program.execute_in(&mut vfs, &input, &mut state).unwrap();
            assert_eq!(
                state.item_written_start,
                Some(if revealed { 1130 } else { 1120 })
            );
            assert_eq!(state.global_flag(2267), revealed);
        }
    }

    #[test]
    #[ignore = "requires installed Joachim and Virgil scripts"]
    fn installed_room_entry_and_note_resume_from_saved_state() {
        let root = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut vfs = Vfs::from_game(root, crate::vfs::Policy::Ce).unwrap();
        let room = Script::load(&mut vfs, 1688).unwrap();
        let mut state = State::default();
        let mut tile = attachment("room tile", Event::Tile);
        tile.script = 1688;
        let mut input = invocation(&tile);
        room.execute_in(&mut vfs, &input, &mut state).unwrap();
        assert!(state.speeches.is_empty());
        let id =
            crate::sector::objects::OriginalId::parse_key("2:a09dcd637a15d4118f1d00e02920220c")
                .unwrap();
        input.triggerer = Actor::Npc(id, Some(6409));
        room.execute_in(&mut vfs, &input, &mut state).unwrap();
        assert_eq!(state.speeches.pop().unwrap().line, 24);
        room.execute_in(&mut vfs, &input, &mut state).unwrap();
        assert_eq!(state.speeches.pop().unwrap().line, 25);
        let mut note = attachment("note", Event::InsertItem);
        note.script = 1691;
        Script::load(&mut vfs, 1691)
            .unwrap()
            .execute(&invocation(&note), &mut state)
            .unwrap();
        let mut loaded: State =
            serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        room.execute_in(&mut vfs, &input, &mut loaded).unwrap();
        let speech = loaded.speeches.pop().unwrap();
        assert_eq!(
            (speech.script, speech.line, speech.owner.as_str()),
            (Some(1687), 1, id.key().as_str())
        );
        assert!(speech.dialogue);
        loaded.write(&tile, Slot::GlobalFlag(2301), 1).unwrap();
        room.execute_in(&mut vfs, &input, &mut loaded).unwrap();
        assert!(loaded.speeches.is_empty());
    }

    #[test]
    #[ignore = "requires ARCANUM_GAME_DIR with the original Lloyd Gurloes dialogue and delayed script"]
    fn installed_delayed_dialogue_call_survives_save_and_executes_once() {
        let mut vfs = Vfs::from_game(
            std::env::var_os("ARCANUM_GAME_DIR").unwrap(),
            crate::vfs::Policy::Ce,
        )
        .unwrap();
        let script = Script::load(&mut vfs, 1140).unwrap();
        let mut a = attachment("timer-test", Event::Dialogue);
        a.script = 1140;
        let mut input = invocation(&a);
        input.position = 2;
        let mut state = State {
            game_second: 6000,
            ..State::default()
        };
        assert!(matches!(
            script.execute(&input, &mut state).unwrap().outcome,
            Outcome::Dialogue { .. }
        ));
        assert_eq!(state.next_call(), Some(7200));
        let mut state: State =
            serde_json::from_value(serde_json::to_value(state).unwrap()).unwrap();
        assert!(!state.tick_calls(
            &mut vfs,
            7199,
            &mut (),
            |_, _, _| unreachable!(),
            |_, _, _| unreachable!(),
            |_, _, _, _, _| Ok(())
        ));
        assert!(!state.global_flag(2069));
        assert!(state.tick_calls(
            &mut vfs,
            10000,
            &mut (),
            |_, _, _| unreachable!(),
            |_, _, _| unreachable!(),
            |_, _, _, _, _| Ok(())
        ));
        assert!(state.global_flag(2069));
        assert_eq!(state.next_call(), None);
        assert!(!state.tick_calls(
            &mut vfs,
            11000,
            &mut (),
            |_, _, _| unreachable!(),
            |_, _, _| unreachable!(),
            |_, _, _, _, _| Ok(())
        ));
    }

    #[test]
    #[ignore = "requires installed Crash Site scripts"]
    fn installed_heartbeat_vicinity_and_starting_flags_drive_original_actor_actions() {
        let root = std::env::var_os("ARCANUM_GAME_DIR").expect("set ARCANUM_GAME_DIR");
        let mut vfs = Vfs::from_game(root, crate::vfs::Policy::Ce).unwrap();
        let mut owner = attachment("placed NPC", Event::Heartbeat);
        owner.initial = Local::default();
        owner.script = 1100;
        let program = Script::load(&mut vfs, owner.script).unwrap();
        let invoke = |program: &Script, owner: &Attachment, state: &mut State, nearby| {
            state.heartbeat = Some(HeartbeatContext {
                vicinity: nearby,
                ..Default::default()
            });
            let mut input = invocation(owner);
            input.triggerer = Actor::Mobile;
            program.execute(&input, state).unwrap();
            state.heartbeat.take().unwrap().action
        };
        let mut state = State::default();
        assert_eq!(invoke(&program, &owner, &mut state, vec![]), None);
        assert_eq!(
            invoke(&program, &owner, &mut state, vec![Actor::Mobile]),
            None
        );
        assert!(state.detached.is_empty());
        assert_eq!(
            invoke(
                &program,
                &owner,
                &mut state,
                vec![Actor::Mobile, Actor::Player]
            ),
            Some(ActorAction::CallDialogue(4))
        );
        assert!(state.detached[&owner.owner].contains(&owner.event));

        owner.script = 1781;
        let program = Script::load(&mut vfs, owner.script).unwrap();
        let mut state = State::default();
        assert_eq!(
            invoke(&program, &owner, &mut state, vec![]),
            Some(ActorAction::Kill)
        );
        assert!(state.switched_off.is_empty());
        state.set_global_flag(2350).unwrap();
        assert_eq!(invoke(&program, &owner, &mut state, vec![]), None);
        let loaded: State = serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
        assert!(loaded.switched_off.contains(&owner.owner));
        assert!(loaded.detached[&owner.owner].contains(&owner.event));
    }

    #[test]
    fn portal_unlock_removal_is_staged_and_other_writes_stay_rejected() {
        let owner = attachment("door", Event::Unlock);
        let input = invocation(&owner);
        let mut state = State::default();
        let script = fixture(2, &[(108, 5), (240, 2)]);
        let mut preview = PortalUnlock::default();
        let result = script.inspect_unlock(&input, &state, &mut preview).unwrap();
        assert_eq!(result.outcome, Outcome::Return { run_default: true });
        assert!(state.detached.is_empty());
        assert!(script.inspect(&input, &state).is_err());
        let write = fixture(2, &[(108, 8), (112, 3), (120, 1), (240, 2)]);
        assert!(
            write
                .inspect_unlock(&input, &state, &mut PortalUnlock::default())
                .is_err()
        );
        preview.commit(&mut state);
        assert_eq!(state.detached["door"], [Event::Unlock].into());
    }

    #[test]
    fn unlock_uses_live_global_conditions_and_returns() {
        let bytes = original_rows(
            3,
            &[
                (64, 4),      // SCT_EQ
                (68, 0x0304), // global flag, literal
                (76, 7),
                (80, 1),
                (64 + 88, 3), // false: GOTO literal row 2
                (64 + 92, 3),
                (64 + 100, 2),
                (64 + 132 + 44, 1),
                (64 + 264 + 44, 2),
            ],
        );
        let script = Code::decode(&bytes).unwrap();
        let attachment = attachment("fixture", Event::Unlock);
        let input = invocation(&attachment);
        let mut live = State::default();
        let run = |state: &State| {
            script
                .run(&input, View::ReadOnly(state), &source())
                .unwrap()
        };
        let before = run(&live);
        assert_eq!(before.statement, 2);
        assert_eq!(before.outcome, Outcome::Return { run_default: true });
        live.write(&attachment, Slot::GlobalFlag(7), 1).unwrap();
        let after = run(&live);
        assert_eq!(after.statement, 1);
        assert_eq!(after.outcome, Outcome::Return { run_default: false });
    }

    #[test]
    fn attachment_writes_and_temporary_reads_feed_dialogue_branches() {
        let bytes = original_rows(
            5,
            &[
                (64 + 44, 8),
                (64 + 48, 3),
                (64 + 56, 3), // set local flag 3
                (196 + 44, 10),
                (196 + 48, 0x0102),
                (196 + 60, 9), // temp 0 = gv9
                (328 + 44, 11),
                (328 + 48, 0x030201),
                (328 + 56, 9),
                (328 + 64, 1), // gv9 = temp 0 + 1
                (460, 4),
                (460 + 4, 0x0301),
                (460 + 12, 9),
                (460 + 16, 1), // gv9 == 1
                (460 + 44, 3),
                (460 + 48, 3),
                (460 + 56, 4),
                (460 + 88, 1),
                (592, 3),
                (592 + 4, 3),
                (592 + 12, 3), // local flag 3
                (592 + 44, 4),
                (592 + 48, 3),
                (592 + 56, 42),
            ],
        );
        let script = Code::decode(&bytes).unwrap();
        let first = attachment("first", Event::Dialogue);
        let second = attachment("second", Event::Dialogue);
        let other_slot = attachment("first", Event::Unlock);
        let mut state = State::default();
        let execution = script
            .run(&invocation(&first), View::Writable(&mut state), &source())
            .unwrap();
        assert_eq!(execution.statement, 4);
        assert_eq!(execution.outcome, Outcome::Dialogue { line: 42 });
        assert_eq!(state.read(&first, Slot::LocalFlag(2)), Some(1));
        assert_eq!(state.read(&first, Slot::LocalFlag(3)), Some(1));
        assert_eq!(state.read(&second, Slot::LocalFlag(3)), Some(0));
        assert_eq!(state.read(&other_slot, Slot::LocalFlag(3)), Some(0));
        assert_eq!(state.read(&first, Slot::Counter(2)), Some(15));
        assert_eq!(state.read(&second, Slot::GlobalVariable(9)), Some(1));
    }

    #[test]
    fn divide_reads_both_sources_before_writing_and_skips_zero() {
        let owner = attachment("item", Event::InsertItem);
        for (lhs, rhs, expected) in [
            (17, 4, 4),
            (-17, 4, -4),
            (17, -4, -4),
            (-17, -4, 4),
            (0, 3, 0),
            (17, 0, 17),
        ] {
            let mut state = State::default();
            state.write(&owner, Slot::GlobalVariable(7), lhs).unwrap();
            let code = fixture(
                2,
                &[
                    (108, 14),
                    (112, 0x030101),
                    (120, 7),
                    (124, 7),
                    (128, rhs as u32),
                    (240, 2),
                ],
            );
            let result = code.execute(&invocation(&owner), &mut state).unwrap();
            assert_eq!(result.statement, 1);
            assert_eq!(state.read(&owner, Slot::GlobalVariable(7)), Some(expected));
        }
    }

    #[test]
    fn divide_rejects_bad_operands_and_signed_overflow_without_writing() {
        let owner = attachment("fixture", Event::Dialogue);
        for (types, lhs, rhs) in [
            (0x030201, 10, 1), // invalid temporary
            (0x010301, 1, -1), // invalid global
            (0x0303ff, 1, 1),  // unknown destination
            (0x030301, i32::MIN, -1),
        ] {
            let code = fixture(
                1,
                &[
                    (108, 14),
                    (112, types),
                    (120, 7),
                    (124, lhs as u32),
                    (128, rhs as u32),
                ],
            );
            let mut state = State::default();
            let fault = code.execute(&invocation(&owner), &mut state).unwrap_err();
            assert_eq!(fault.statement, Some(0));
            assert_eq!(state, State::default());
        }
    }

    #[test]
    fn delayed_owner_resolves_the_invocation_triggerer_independently() {
        let item = attachment("item", Event::InsertItem);
        let id = crate::sector::objects::OriginalId {
            kind: 2,
            payload: [7; 16],
        };
        // Explicit PC triggerer, original recipient as attachee.
        let code = fixture(
            1,
            &[(108, 54), (112, 0x00150303), (116, 3), (120, 101), (136, 2)],
        );
        let mut state = State::default();
        let mut input = invocation(&item);
        input.triggerer = Actor::Container;
        assert!(code.execute(&input, &mut state).is_err());
        assert!(state.calls.is_empty());
        input.triggerer = Actor::Npc(id, None);
        code.execute(&input, &mut state).unwrap();
        let call = &state.calls[&16][0];
        assert_eq!(call.owner, id.key());
        assert_eq!(call.triggerer, Actor::Player);
    }

    #[test]
    fn random_reads_operands_and_assigns_through_temporary_and_persistent_slots() {
        let attachment = attachment("fixture", Event::Dialogue);
        let input = invocation(&attachment);
        let bytes = original_rows(
            2,
            &[
                (108, 37),
                (112, 0x020301),
                (120, 7),
                (124, 2), // roll gv7, 2 into temp 0
                (240, 10),
                (244, 0x0201),
                (252, 8), // copy temp 0 into gv8
            ],
        );
        let code = Code::decode(&bytes).unwrap();
        let mut state = State {
            random: serde_json::from_value(1.into()).unwrap(),
            ..State::default()
        };
        state
            .write(&attachment, Slot::GlobalVariable(7), -2)
            .unwrap();
        let mut restored: State =
            serde_json::from_value(serde_json::to_value(&state).unwrap()).unwrap();
        for expected in [-1, -2, 0, -2, 1, 2] {
            code.run(&input, View::Writable(&mut state), &source())
                .unwrap();
            code.run(&input, View::Writable(&mut restored), &source())
                .unwrap();
            assert_eq!(state, restored);
            let result = state.read(&attachment, Slot::GlobalVariable(8)).unwrap();
            assert_eq!(result, expected);
        }
        let error = code
            .run(&input, View::ReadOnly(&state), &source())
            .unwrap_err();
        assert!(error.reason.contains("no writable script random stream"));
    }

    #[test]
    fn random_handles_reversed_singleton_and_full_signed_ranges() {
        let owner = attachment("fixture", Event::Dialogue);
        let input = invocation(&owner);
        let mut initial = State::default();
        initial.initialize_random();
        let roll = |a: i32, b: i32| {
            let bytes = original_rows(
                1,
                &[
                    (108, 37),
                    (112, 0x010303),
                    (120, a as u32),
                    (124, b as u32),
                    (128, 10),
                ],
            );
            let mut state = initial.clone();
            Code::decode(&bytes)
                .unwrap()
                .run(&input, View::Writable(&mut state), &source())
                .unwrap();
            state
        };
        assert_eq!(roll(5, -9), roll(-9, 5));
        let equal = roll(i32::MIN, i32::MIN);
        assert_eq!(equal.read(&owner, Slot::GlobalVariable(10)), Some(i32::MIN));
        assert_eq!(equal.random, initial.random);
        assert_eq!(roll(i32::MIN, i32::MAX), roll(i32::MAX, i32::MIN));
        assert_ne!(roll(i32::MIN, i32::MAX).random, initial.random);
    }

    #[test]
    fn random_assigns_counter_and_flag_words_and_ignores_immediate_destination() {
        let attachment = attachment("fixture", Event::Dialogue);
        let input = invocation(&attachment);
        let bytes = original_rows(
            3,
            &[
                (108, 37),
                (112, 0x000303),
                (120, 0x1002),
                (124, 0x1002),
                (128, 1),
                (240, 37),
                (244, 0x040303),
                (252, 6),
                (256, 6),
                (260, 3),
                (372, 37),
                (376, 0x030303),
                (384, 1),
                (388, 1),
                (392, 50),
            ],
        );
        let mut state = State::default();
        state.write(&attachment, Slot::GlobalFlag(3), 1).unwrap();
        Code::decode(&bytes)
            .unwrap()
            .run(&input, View::Writable(&mut state), &source())
            .unwrap();
        assert_eq!(state.read(&attachment, Slot::Counter(1)), Some(2));
        assert_eq!(state.read(&attachment, Slot::Counter(2)), Some(31));
        assert_eq!(state.read(&attachment, Slot::GlobalFlag(3)), Some(0));
        assert_eq!(state.read(&attachment, Slot::GlobalFlag(4)), Some(1));
        assert_eq!(state.read(&attachment, Slot::GlobalFlag(5)), Some(1));
        assert_eq!(state.random, None);
    }

    #[test]
    fn malformed_scripts_report_flags_branches_and_budget() {
        let attachment = attachment("fixture", Event::Dialogue);
        let input = invocation(&attachment);
        let state = State::default();
        let run = |bytes: &[u8]| {
            Code::decode(bytes)
                .unwrap()
                .run(&input, View::ReadOnly(&state), &source())
                .unwrap_err()
        };
        let branch = [(108, 3), (112, 3)];
        let mut bytes = original_rows(1, &branch);
        let error = run(&bytes);
        assert_eq!(error.statement, Some(0));
        assert!(error.reason.contains("budget exhausted"));
        bytes[120] = 2;
        assert_eq!(run(&bytes).statement, Some(2));
        bytes[48] = 4; // SF_AUTO_REMOVING is a resource flag.
        assert_eq!(run(&bytes).statement, None);
        bytes.pop();
        assert!(Code::decode(&bytes).is_err());
    }

    #[test]
    fn dialogue_item_checks_follow_staged_party_ownership() {
        let mut facts = Interaction {
            items: vec![
                (3, 42, "follower".into()),
                (2, 42, "stock".into()),
                (0, 42, "pc".into()),
            ],
            ..Interaction::default()
        };
        assert_eq!(facts.dialogue_item_side(42), Some(0));
        assert_eq!(facts.dialogue_item_side(-42), Some(2));
        facts.give(42, 0, 1).unwrap();
        assert_eq!(facts.dialogue_item_side(-42), Some(1));
        assert_eq!(facts.dialogue_item_side(42), Some(3));
        facts.give(42, 3, 1).unwrap();
        assert_eq!(facts.dialogue_item_side(42), None);
        assert_eq!(
            facts.operations[1],
            Transfer::Item {
                id: "follower".into(),
                from: 3,
                to: 1,
                optional: false
            }
        );
    }

    #[test]
    fn dialogue_gift_prefers_the_speaker_then_stock_and_skips_missing_items() {
        let mut facts = Interaction {
            items: vec![(2, 42, "stock".into()), (1, 42, "speaker".into())],
            ..Interaction::default()
        };
        for _ in 0..3 {
            facts.dialogue_gift(42);
        }
        assert_eq!(
            facts.operations,
            [
                Transfer::DialogueGift {
                    id: "speaker".into(),
                    from: 1
                },
                Transfer::DialogueGift {
                    id: "stock".into(),
                    from: 2
                },
            ]
        );
        assert!(facts.give(42, 1, 0).is_err());
    }
}
