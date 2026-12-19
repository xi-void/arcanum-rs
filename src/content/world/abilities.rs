//! Targeted player actions. Lock flags are deltas over the original record.
use super::*;
use crate::sector::objects::OriginalId;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum LockId {
    Door((u64, usize)),
    Container(OriginalId),
}

impl LockId {
    pub(super) fn label(self) -> String {
        match self {
            Self::Door((sector, record)) => format!("{sector}:{record}"),
            Self::Container(id) => id.key(),
        }
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub(super) struct LockChange {
    #[serde(default)]
    pub held: Option<bool>,
    pub locked: Option<bool>,
    pub jammed: Option<bool>,
    // CE TIMEEVENT_TYPE_LOCK runs even if another method has since touched the lock.
    pub relock_at: BTreeSet<u64>,
}

impl LockChange {
    pub fn flags(&self, mut flags: u32) -> u32 {
        for (bit, value) in [(1, self.locked), (2, self.jammed), (4, self.held)] {
            if let Some(on) = value {
                flags = (flags & !bit) | if on { bit } else { 0 };
            }
        }
        flags
    }

    pub fn expire(&mut self, now: u64) -> bool {
        if self.relock_at.first().is_none_or(|due| *due > now) {
            return false;
        }
        self.relock_at.retain(|due| *due > now);
        self.locked = Some(true);
        self.jammed = Some(false);
        true
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Method {
    PickLocks(OriginalId),
    HealingKit(OriginalId),
    Consumable(OriginalId),
    Explosive(OriginalId),
    Trap(Tile),
    ScriptSpell { tile: Tile, resistible: bool },
    ScriptItem(OriginalId),
    Skill(usize),
    Scroll(OriginalId, usize),
    Spell(usize),
}
impl Method {
    pub fn is_skill(self) -> bool {
        matches!(
            self,
            Self::PickLocks(_)
                | Self::HealingKit(_)
                | Self::Consumable(_)
                | Self::Explosive(_)
                | Self::ScriptItem(_)
                | Self::Skill(_)
        )
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Aim {
    Player,
    Object(WorldOrder),
    Tile((u32, u32)),
    Item(OriginalId),
}

#[derive(Default)]
pub(super) struct UseState {
    pub selected: Option<Method>,
    pub pointer_valid: bool,
    pub pending: Option<Method>,
    pub request: Option<(Aim, Method)>,
    pub finish_at: Option<Duration>,
    pub casting_actor: Option<OriginalId>,
    pub casting: Option<(Aim, Method, Duration)>,
    pub destination_picker: Option<Method>,
    pub last: Option<Value>,
    pub message: Feedback,
    // An Examine script temporarily owns the message while its target is hot.
    covered_prompt: Option<Feedback>,
}
impl UseState {
    fn set_feedback(&mut self, message: Feedback) {
        let previous = std::mem::replace(&mut self.message, message);
        if !matches!(self.message.kind, FeedbackKind::Examine(_)) {
            self.covered_prompt = None;
        } else if matches!(previous.kind, FeedbackKind::TargetSpell(_)) {
            self.covered_prompt = Some(previous);
        }
    }

    pub fn end_examination(&mut self) {
        let prompt = self.covered_prompt.take();
        if matches!(self.message.kind, FeedbackKind::Examine(_)) {
            self.message = prompt.filter(|p| matches!(
                (p.kind,self.selected),
                (FeedbackKind::TargetSpell(id),Some(Method::Spell(current))) if id == current
            )).unwrap_or_default();
        }
    }

    pub fn select(&mut self, method: Method) {
        self.message = "Pick Locks — select a portal or container".into();
        self.selected = Some(method);
    }
    pub fn cancel(&mut self) -> bool {
        self.pointer_valid = false;
        let method = self
            .selected
            .take()
            .or(self.pending.take())
            .or(self.request.take().map(|r| r.1))
            .or(self.casting.take().map(|(_, m, _)| m))
            .or(self.destination_picker.take());
        self.finish_at = None;
        self.casting_actor = None;
        if let Some(method) = method {
            self.last = Some(json!({"method":method,"outcome":"cancelled","fatigue_cost":0}));
            self.message = "Cancelled".into();
        }
        method.is_some()
    }
    pub fn reject(&mut self, method: Method, reason: &str) {
        self.message = reason.into();
        self.last =
            Some(json!({"method":method,"outcome":"rejected","reason":reason,"fatigue_cost":0}));
    }
    pub fn clear_feedback(&mut self) {
        self.message = Feedback::default();
        self.covered_prompt = None;
    }
    pub fn diagnostic(&self) -> Value {
        json!({"selected":self.selected,"pending":self.pending.or(self.casting.map(|(_,m,_)|m)),"message":self.message,"last":self.last})
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpellInfo<'a> {
    pub id: usize,
    pub name: &'a str,
    pub description: &'a str,
    pub minimum_wp: i32,
    pub fatigue: i32,
    pub upkeep: Option<(i32, u64)>,
}

impl InteractiveWorld {
    pub fn learned_spell_info(&self, id: usize) -> Option<SpellInfo<'_>> {
        let pc = &self.cache.inventory.character;
        let college = id / 5;
        if *pc.colleges.get(college)? as usize <= id % 5 {
            return None;
        }
        self.spell_info_for(id, pc.race(), pc.mastery)
    }

    /// The character sheet also describes spells the displayed actor cannot learn yet.
    pub fn spell_info_for(
        &self,
        id: usize,
        race: i32,
        mastery: Option<u32>,
    ) -> Option<SpellInfo<'_>> {
        let study = self.progression_rules().spells.get(id)?;
        let costs = study
            .costs
            .as_ref()
            .ok()?
            .for_caster(race, mastery == Some((id / 5) as u32));
        Some(SpellInfo {
            id,
            name: &study.name,
            description: &study.description,
            minimum_wp: *study.willpower.as_ref().ok()?,
            fatigue: costs.cast,
            upkeep: costs.maintain,
        })
    }

    pub fn interface_message(&self, id: i32) -> &str {
        self.progression_rules()
            .examine_messages
            .as_ref()
            .and_then(|m| m.get(id))
            .unwrap_or_default()
    }

    pub fn fate_flags(&self) -> u16 {
        self.cache.inventory.character.fate_flags
    }

    pub fn set_fate(
        &mut self,
        fate: crate::content::fate::Fate,
        enabled: bool,
    ) -> Result<(), &'static str> {
        if self.cache.player.is_none() {
            return Err("Player is unavailable");
        }
        if self.character_statistics().current_health <= 0 {
            return Err("You have died");
        }
        self.cache.inventory.character.set_fate(fate, enabled)?;
        self.cache.inventory.revision += 1;
        Ok(())
    }

    pub(super) fn lock_id(&self, key: WorldOrder) -> Option<LockId> {
        match &self.cache.target(key)?.action {
            interaction::Action::Door(door) => Some(LockId::Door(door.id)),
            interaction::Action::Container(id) => Some(LockId::Container(*id)),
            _ => None,
        }
    }
    pub fn selecting_skill(&self) -> bool {
        self.ability.selected.is_some_and(Method::is_skill)
    }
    pub fn ability_pointer_valid(&self) -> bool {
        self.ability.pointer_valid
    }
    pub fn combat_ready(&self) -> bool {
        self.cache.inventory.combat.armed
    }
    pub fn selected_spell(&self) -> Option<usize> {
        if let Some(Method::Spell(id) | Method::Scroll(_, id)) = self.ability.selected {
            Some(id)
        } else {
            None
        }
    }
    pub fn reject_selected_spell(&mut self, reason: &str) {
        if let Some(m) = self
            .ability
            .destination_picker
            .take()
            .or(self.ability.selected)
        {
            self.ability.reject(m, reason)
        }
    }
    pub fn ability_message(&self) -> &str {
        &self.ability.message
    }
    pub fn feedback(&self) -> &Feedback {
        &self.ability.message
    }
    pub fn set_feedback(&mut self, message: Feedback) {
        self.ability.set_feedback(message);
    }
    pub fn ability_feedback(&mut self, message: String) {
        self.set_feedback(message.into());
    }
    pub fn cancel_ability(&mut self) -> bool {
        if self.follower_aim.take().is_some() || self.ability.cancel() {
            self.cache.hover = None;
            self.cancel_player_route();
            true
        } else {
            false
        }
    }
    pub fn college_levels(&self) -> [u32; 16] {
        self.cache.inventory.character.colleges
    }
    pub fn select_spell(&mut self, id: usize) {
        self.cancel_player_route();
        let method = Method::Spell(id);
        let Some(study) = self.progression_rules().spells.get(id) else {
            self.ability.reject(method, "Unknown spell");
            return;
        };
        if self.college_levels()[id / 5] as usize <= id % 5 {
            self.ability.reject(method, "Spell has not been learned");
            return;
        }
        self.select_magic(method, id, study.name.clone());
    }

    pub(super) fn select_magic(&mut self, method: Method, id: usize, name: String) {
        let program = match self.cache.inventory.program(id) {
            Ok(p) => p,
            Err(e) => {
                self.ability.reject(method, &e);
                return;
            }
        };
        let auto = program.targets.iter().any(|s| s == "tgt_self") && !self.aims_at_ground(id);
        self.ability_feedback(format!("{name} — select a target"));
        self.ability.selected = Some(method);
        if auto || program.targets == ["tgt_none"] || program.targets == ["tgt_obj_radius"] {
            self.ability.request = Some((Aim::Player, method))
        } else if matches!(method, Method::Spell(_)) {
            self.ability.message.kind = FeedbackKind::TargetSpell(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examination_only_restores_a_still_active_spell_prompt() {
        let mut state = UseState {
            selected: Some(Method::Spell(1)),
            ..Default::default()
        };
        let prompt = || {
            let mut p: Feedback = "target".into();
            p.kind = FeedbackKind::TargetSpell(1);
            p
        };
        let examine =
            || Feedback::printed(6, "detail").for_event(crate::content::script::Event::Examine);
        state.set_feedback(prompt());
        state.set_feedback(examine());
        state.end_examination();
        assert_eq!(state.message, prompt());
        state.set_feedback(examine());
        state.reject(Method::Spell(1), "invalid");
        state.end_examination();
        assert_eq!(state.message.text(), "invalid");
        state.set_feedback(prompt());
        state.set_feedback(examine());
        assert!(state.cancel());
        state.end_examination();
        assert_eq!(state.message.kind, FeedbackKind::Plain);
    }

    #[test]
    fn lock_expiry_preserves_authored_restrictions_and_other_deadlines() {
        let mut change = LockChange {
            held: None,
            locked: Some(false),
            jammed: Some(true),
            relock_at: [3600, 86400].into(),
        };
        assert_eq!(change.flags(0x25), 0x26);
        assert!(!change.expire(3599));
        assert!(change.expire(3600));
        assert_eq!(change.flags(0x25), 0x25);
        assert_eq!(change.relock_at.first(), Some(&86400));
    }
}
