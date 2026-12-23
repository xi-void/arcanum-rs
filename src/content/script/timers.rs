//! CE standalone script calls use a fresh SCR header and the scheduled game time.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::content) struct Mobile {
    pub id: crate::sector::objects::OriginalId,
    pub name: Option<u32>,
    pub destroy: Option<(i32, Local)>,
}

impl Mobile {
    pub(in crate::content) fn from_actor(
        id: crate::sector::objects::OriginalId,
        name: Option<u32>,
        appearance: &crate::sector::objects::AppearanceFields,
    ) -> Self {
        Self {
            id,
            name,
            destroy: appearance
                .structure
                .scripts
                .map(|s| s[2])
                .filter(|(n, _)| *n > 0),
        }
    }

    /// object_destroy dispatches SAP_DESTROY with the object as both participants.
    pub(super) fn run_destroy(
        self,
        tile: Option<(u32, u32)>,
        input: &Invocation,
        state: &mut State,
        calls: &mut Calls,
    ) -> Result<bool, String> {
        let Some((number, initial)) = self.destroy else {
            return Ok(true);
        };
        let attachment = Attachment {
            owner: self.id.key(),
            event: Event::Destroy,
            script: number,
            initial,
        };
        let invocation = Invocation {
            attachment: &attachment,
            position: 0,
            triggerer: Actor::Npc(self.id, self.name),
            locations: [tile; 2],
            ..*input
        };
        Ok(matches!(
            calls.execute_attached(&invocation, state)?.outcome,
            Outcome::Return { run_default: true }
        ))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::content) struct Portal {
    pub map: String,
    pub record: (u64, usize),
    pub tile: (u32, u32),
    pub originally_open: bool,
    #[serde(default)]
    pub fixed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::content) struct Call {
    pub(super) script: i32,
    pub(super) line: usize,
    pub(in crate::content) owner: String,
    pub(super) triggerer: Actor,
    pub(in crate::content) map: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) scenery: Option<SceneryObject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) mobile: Option<Mobile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) portal: Option<Portal>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) surrender: bool,
}

impl State {
    pub(in crate::content) fn resolving_surrender(&self, owner: &str) -> bool {
        self.calls
            .values()
            .flatten()
            .any(|call| call.surrender && call.owner == owner)
    }

    pub(in crate::content) fn next_call(&self) -> Option<u64> {
        self.calls.first_key_value().map(|(&second, _)| second)
    }

    pub(in crate::content) fn tick_calls<C>(
        &mut self,
        vfs: &mut Vfs,
        now: u64,
        context: &mut C,
        mut owner_dead: impl FnMut(&mut C, &mut Vfs, &Call) -> Result<bool, String>,
        mut portal_pose: impl FnMut(&str, &Portal, Option<bool>) -> bool,
        mut commit: impl FnMut(&mut C, &mut Vfs, &mut State, &State, &Call) -> Result<(), String>,
    ) -> bool {
        self.game_second = now;
        let mut changed = false;
        // Limit work per presentation iteration; due calls retain their deadlines and order.
        for _ in 0..64 {
            // CE starts SAT_DIALOG synchronously. Let the queued opening line
            // publish its effects before another due call tests those flags.
            if self.ending_requested
                || !self.fades.is_empty()
                || self.speeches.iter().any(|s| s.dialogue)
            {
                break;
            }
            let Some(mut entry) = self.calls.first_entry().filter(|e| *e.key() <= now) else {
                break;
            };
            let due = *entry.key();
            let call = entry.get_mut().pop_front().expect("validated script queue");
            if entry.get().is_empty() {
                entry.remove();
            }
            let result = Script::load(vfs, call.script).and_then(|script| {
                let mut staged = self.clone();
                let sector = staged.sector_map.take();
                if sector.as_deref().map(|(map, _)| map) == call.map.as_ref() {
                    staged.sector_map = sector.clone();
                }
                staged.game_second = due;
                staged.game_minute = due / 60;
                staged.scenery_object = call.scenery.clone().map(SceneryObject::invocation);
                staged.event_mobile = call.mobile;
                if script
                    .code
                    .statements
                    .iter()
                    .any(|r| r.condition.opcode == 22 && r.condition.focus(0) == 1)
                {
                    staged.timer_owner_dead = Some(owner_dead(context, vfs, &call)?);
                }
                let initial_pose = call.portal.as_ref().map(|p| {
                    let open = portal_pose(&p.map, p, None);
                    staged.lockable_use = Some(LockableUse {
                        portal: Some(p.clone()),
                        open,
                        ..Default::default()
                    });
                    open
                });
                let attachment = Attachment {
                    owner: call.owner.clone(),
                    event: Event::Standalone,
                    script: call.script,
                    initial: script.initial,
                };
                let input = Invocation {
                    attachment: &attachment,
                    triggerer: call.triggerer,
                    position: call.line,
                    hour: ((due / 3600) % 24) as u8,
                    locations: [
                        None,
                        call.scenery
                            .as_ref()
                            .map(|s| s.tile)
                            .or_else(|| call.portal.as_ref().map(|p| p.tile)),
                    ],
                    npc_flags: None,
                    follows_player: None,
                    met: None,
                };
                let execution = script
                    .execute_in(vfs, &input, &mut staged)
                    .map_err(|e| format!("{}: {e}", script.source))?;
                if !matches!(execution.outcome, Outcome::Return { .. }) {
                    return Err("Unsupported timer outcome".into());
                }
                if let Some(events) = staged.attachments.get_mut(&call.owner) {
                    events.remove(&Event::Standalone);
                    if events.is_empty() {
                        staged.attachments.remove(&call.owner);
                    }
                }
                staged.game_second = now;
                staged.game_minute = self.game_minute;
                staged.sector_map = sector;
                staged.timer_owner_dead = None;
                commit(context, vfs, &mut staged, self, &call)?;
                if let Some(context) = staged.lockable_use.take()
                    && Some(context.open) != initial_pose
                    && let Some(p) = &call.portal
                {
                    portal_pose(&p.map, p, Some(context.open));
                }
                staged.event_mobile = None;
                *self = staged;
                Ok(script.source.to_string())
            });
            self.last_call = Some(serde_json::json!({"due":due,"call":call,"result":result}));
            changed = true;
        }
        changed
    }
}
