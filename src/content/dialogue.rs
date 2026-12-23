//! Original DLG conditions, effects and dialogue lifecycle.

mod training;
use super::{
    Source,
    character::CharacterStatistics,
    load_mes, read_bounded,
    script::{Actor, Attachment, Fault, Invocation, Outcome, Script, Slot, State},
};
use crate::{mes, resource_path, vfs::Vfs};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
struct Line {
    id: i32,
    text: String,
    alternate: String,
    iq: i32,
    test: String,
    next: i32,
    effect: String,
}

pub(super) struct Dialogue {
    source: Source,
    lines: BTreeMap<i32, Line>,
    voice_map: Option<Result<mes::Mes, String>>,
}

// Keep the recording with the DLG row which supplied the words. A G:
// greeting can use a different file without changing the response script.
#[derive(Default)]
struct SpokenLine {
    text: String,
    script: Option<i32>,
    speech: Option<u16>,
    voice: Option<String>,
    dependencies: Vec<Dependency>,
}

fn number(field: &str) -> Result<i32, String> {
    if field.is_empty() {
        return Ok(0);
    }
    field
        .parse()
        .map_err(|_| format!("invalid number {field:?}"))
}

impl Dialogue {
    // CE sub_416C10 substitutes the entire PC row, including its link and
    // actions. Only the original row participates in the eligibility pass.
    fn quest_reply<'a>(
        &'a self,
        mut line: &'a Line,
        scripts: &State,
        intelligence: i32,
        reaction: Option<i32>,
    ) -> Result<Option<&'a Line>, &'a Line> {
        let mut visited = Vec::new();
        while directive(&line.text) == Some('q') {
            if visited.contains(&line.id) {
                return Err(line);
            }
            visited.push(line.id);
            let id = line.text[2..].trim().parse().map_err(|_| line)?;
            let status = scripts.quests.status(id, false).ok_or(line)?;
            let target = scripts
                .interaction
                .as_ref()
                .and_then(|facts| facts.quest_rules.as_ref())
                .and_then(|rules| rules.get(&id))
                .and_then(|rule| rule.reply(status, intelligence, reaction))
                .ok_or(line)?;
            if target == -1 {
                return Ok(None);
            }
            line = self.lines.get(&target).filter(|l| l.iq != 0).ok_or(line)?;
        }
        Ok(Some(line))
    }

    fn responses(&self, id: i32) -> impl Iterator<Item = &Line> {
        self.lines
            .range((std::ops::Bound::Excluded(id), std::ops::Bound::Unbounded))
            .map(|(_, line)| line)
            .take_while(|line| line.iq != 0)
    }

    // A choice can set a quantity before asking for payment. Recognize a
    // confirmation only if every authored alternative pays or clears it.
    // Include replies hidden by the current balance, gender or intelligence.
    fn confirms_payment(&self, id: i32, slot: Slot) -> bool {
        let mut debit = false;
        let mut cancel = false;
        for line in self.responses(id) {
            let Some(actions) = effects(&line.effect) else {
                return false;
            };
            if actions
                .iter()
                .any(|a| matches!(a, Effect::Gold(n) if *n < 0))
            {
                debit = true;
            } else if actions
                .iter()
                .any(|a| matches!(a, Effect::Write(s, 0) if *s == slot))
            {
                cancel = true;
            } else {
                return false;
            }
        }
        debit && cancel
    }

    pub(super) fn load(vfs: &mut Vfs, path: &str) -> Result<Self, String> {
        let (source, bytes) =
            read_bounded(vfs, path, mes::MAX_INPUT_BYTES).map_err(|e| e.to_string())?;
        let mut table = Self::decode(source, &bytes).map_err(|error| format!("{path}: {error}"))?;
        if let Some(stem) = path.strip_suffix(".dlg") {
            let map = format!("{stem}.voice.mes");
            if exists(vfs, &map) {
                table.voice_map = Some(
                    load_mes(vfs, &map)
                        .map(|m| m.mes)
                        .map_err(|e| e.to_string()),
                );
            }
        }
        Ok(table)
    }

    pub(super) fn printed_line(&self, id: i32, female: bool) -> Option<&str> {
        let row = self.lines.get(&id)?;
        Some(if female && !row.alternate.is_empty() {
            &row.alternate
        } else {
            &row.text
        })
    }

    pub(super) fn structure(&self) -> serde_json::Value {
        let speaker_lines = self.lines.values().filter(|line| line.iq == 0).count();
        serde_json::json!({"status":"decoded","records":self.lines.len(),"speaker_lines":speaker_lines,
            "response_lines":self.lines.len()-speaker_lines})
    }

    fn decode(source: Source, bytes: &[u8]) -> Result<Self, String> {
        let mut fields = mes::fields(bytes).map_err(|e| e.to_string())?;
        let mut lines = BTreeMap::new();
        while let Some(id) = fields.next() {
            let id = number(id.map_err(|e| e.to_string())?.trim())?;
            let mut field = || {
                fields
                    .next()
                    .ok_or_else(|| format!("incomplete line {id}"))?
                    .map(|s| s.trim().to_owned())
                    .map_err(|e| e.to_string())
            };
            let text = field()?;
            let alternate = field()?;
            let iq = number(&field()?)?;
            let test = field()?;
            let next = number(&field()?)?;
            let effect = field()?;
            if id <= 0
                || lines
                    .insert(
                        id,
                        Line {
                            id,
                            text,
                            alternate,
                            iq,
                            test,
                            next,
                            effect,
                        },
                    )
                    .is_some()
            {
                return Err(format!("invalid or duplicate line {id}"));
            }
        }
        if lines.is_empty() {
            return Err("empty dialogue resource".into());
        }
        Ok(Self {
            source,
            lines,
            voice_map: None,
        })
    }
}

#[derive(Clone)]
pub(crate) struct EntryContext {
    pub attachment: Attachment,
    pub follows_player: Option<bool>,
    pub npc_flags: Option<u32>,
    pub locations: [(u32, u32); 2],
    pub met: bool,
    pub hour: u8,
}

impl EntryContext {
    pub(crate) fn invocation(&self, position: usize) -> Invocation<'_> {
        Invocation {
            attachment: &self.attachment,
            triggerer: Actor::Player,
            position,
            hour: self.hour,
            follows_player: self.follows_player,
            npc_flags: self.npc_flags,
            locations: self.locations.map(Some),
            met: Some(self.met),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Response {
    #[serde(skip_serializing_if = "Option::is_none")]
    service: Option<training::Service>,
    pub id: Option<i32>,
    pub text: String,
    pub next: i32,
    pub condition: String,
    pub effect: String,
    pub available: bool,
    pub barter: bool,
    pub(crate) world_map: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemService {
    Identify,
    Repair,
}

impl ItemService {
    fn parse(op: &str) -> Option<Self> {
        let op = op.trim();
        if op.eq_ignore_ascii_case("ii") {
            Some(Self::Identify)
        } else if op.eq_ignore_ascii_case("ri") {
            Some(Self::Repair)
        } else {
            None
        }
    }
}

impl Response {
    pub(crate) fn opens_sheet(&self) -> bool {
        self.effect
            .split(',')
            .any(|op| op.trim().eq_ignore_ascii_case("ce"))
    }

    pub(crate) fn opens_schematics(&self) -> bool {
        self.effect
            .split(',')
            .any(|op| op.trim().eq_ignore_ascii_case("su"))
    }

    pub(crate) fn item_service(&self) -> Option<ItemService> {
        self.effect.split(',').find_map(ItemService::parse)
    }
}

#[derive(Debug, Serialize)]
pub struct Dependency {
    pub line: i32,
    pub kind: &'static str,
    pub value: String,
}

#[derive(Serialize)]
pub struct Turn {
    #[serde(skip)]
    pub(super) floating: bool,
    pub line: i32,
    pub text: String,
    pub responses: Vec<Response>,
    pub dependencies: Vec<Dependency>,
    pub voice: Option<String>,
    pub speech_script: Option<i32>,
    pub speech_id: Option<u16>,
    #[serde(skip)]
    conditions: Conditions,
}

pub struct Conversation {
    /// Once the PC has paid, an authored reply must settle or defer the deal.
    pub(super) paid: bool,
    pub speaker: String,
    pub target: String,
    pub tile: (u32, u32),
    pub facing: u8,
    pub turn: Turn,
    pub response_feedback: Option<String>,
    dialogue: Dialogue,
    pub(super) script: Script,
    context: EntryContext,
    entry_statement: usize,
    entry_line: i32,
    continuation: Option<super::script::Execution>,
    pub(super) after_fade: Option<Box<PreparedReply>>,
    npc_gender: Option<i32>,
    npc_intelligence: Option<i32>,
    npc_race: Option<i32>,
    social_class: Option<i32>,
    player_armor: Option<u32>,
    state: Conditions,

    override_script: i32,
    generic: Option<mes::Mes>,
}

/// One validated response transaction. During a blocking movie the original
/// turn stays on screen and the world receives only its presentation requests.
pub(super) struct PreparedReply {
    turn: Option<Turn>,
    scripts: State,
    previous: Conditions,
    continuation: Option<super::script::Execution>,
}

#[derive(Debug)]
pub(crate) enum ResponseRejection {
    Refusal(super::script::party::Refusal),
    Selection,
    Condition,
    Effect(String),
    InvalidContinuation,
    Script(Fault),
    Destination(String),
}

impl ResponseRejection {
    fn stage(&self) -> &'static str {
        match self {
            Self::Selection => "selection",
            Self::Condition => "condition",
            Self::Effect(_) | Self::Refusal(_) => "effect",
            Self::InvalidContinuation | Self::Script(_) => "script_continuation",
            Self::Destination(_) => "destination",
        }
    }

    pub(super) fn reason(&self) -> String {
        match self {
            Self::Selection => "response unavailable".into(),
            Self::Refusal(reason) => reason.message().1.into(),
            Self::Condition => "response conditions no longer pass".into(),
            Self::InvalidContinuation => "invalid script continuation".into(),
            Self::Script(fault) => fault.to_string(),
            Self::Effect(error) | Self::Destination(error) => error.clone(),
        }
    }
}

pub(crate) struct Context {
    pub target: String,
    pub speaker: String,
    pub tile: (u32, u32),
    pub facing: u8,
    pub npc_gender: Option<i32>,
    pub npc_intelligence: Option<i32>,
    pub npc_race: Option<i32>,
    pub social_class: Option<i32>,
    pub player_armor: Option<u32>,
    pub met: bool,
    pub stats: CharacterStatistics,
    pub gold: u64,
    pub reaction: Option<i32>,
    pub override_script: i32,
    pub entry: EntryContext,
}

pub(crate) enum Selection {
    Response(usize),
    AfterBarter(i32),
}

impl Conversation {
    pub(crate) fn open(
        vfs: &mut Vfs,
        context: &Context,
        script: Script,
        entry_statement: usize,
        entry_line: i32,
        scripts: &mut State,
    ) -> Result<Self, String> {
        let path = &script.source.virtual_path;
        let stem = path
            .strip_prefix("scr/")
            .unwrap()
            .strip_suffix(".scr")
            .unwrap();
        let path = format!("dlg/{stem}.dlg");
        let dialogue = Dialogue::load(vfs, &path)?;
        let generic = context.npc_gender.and_then(|gender| {
            let gender = if gender == 1 { 'm' } else { 'f' };
            let dumb = if context.stats.speech_intelligence <= 4 {
                "dumb_"
            } else {
                ""
            };
            load_mes(vfs, &format!("mes/gd_{dumb}pc2{gender}.mes"))
                .ok()
                .map(|table| table.mes)
        });
        let mut session = Self {
            paid: false,
            speaker: context.speaker.clone(),
            target: context.target.clone(),
            tile: context.tile,
            facing: context.facing,
            turn: Turn {
                floating: false,
                line: 0,
                text: String::new(),
                responses: Vec::new(),
                dependencies: Vec::new(),
                voice: None,
                speech_script: None,
                speech_id: None,
                conditions: Conditions::default(),
            },
            response_feedback: None,
            dialogue,
            script,
            context: context.entry.clone(),
            entry_statement,
            entry_line,
            continuation: None,
            after_fade: None,
            npc_gender: context.npc_gender,
            npc_intelligence: context.npc_intelligence,
            npc_race: context.npc_race,
            social_class: context.social_class,
            player_armor: context.player_armor,
            state: Conditions {
                reaction: context.reaction,
                met: context.met,
                ..Conditions::default()
            },
            override_script: context.override_script,
            generic,
        };
        session.turn =
            session.build_turn(vfs, entry_line, &context.stats, context.gold, scripts)?;
        session.state = session.turn.conditions.clone();
        Ok(session)
    }

    pub fn script_id(&self) -> i32 {
        self.context.attachment.script
    }

    // FL already executed its effects in the staged transaction. Resolve
    // only the speaker's words and recording when publishing the result.
    pub(super) fn farewell(
        &self,
        vfs: &Vfs,
        id: i32,
        stats: &CharacterStatistics,
    ) -> Option<(String, Option<String>)> {
        self.dialogue
            .floating_line(vfs, self.script_id(), id, stats, &self.speaker)
    }

    pub(crate) fn reaction(&self) -> Option<i32> {
        self.state.reaction
    }

    pub(crate) fn set_reaction(&mut self, value: i32) {
        self.state.reaction = Some(value);
    }

    /// Escape bypasses authored replies. A replacement whose ordinary
    /// entry only changes the attachment back and returns can safely run
    /// that cleanup now, without consuming the next conversation.
    pub(super) fn cancel(&self, scripts: &mut State) {
        let a = &self.context.attachment;
        if scripts
            .replacements
            .get(&a.owner)
            .and_then(|m| m.get(&a.event))
            == Some(&a.script)
            && let Some(next) = self.script.code().entry_redirect()
        {
            scripts.replace_attachment(a, next);
        }
    }

    pub(crate) fn select(
        &mut self,
        index: usize,
        stats: &CharacterStatistics,
        scripts: &mut State,
    ) -> Result<i32, ResponseRejection> {
        let response = self
            .turn
            .responses
            .get(index)
            .filter(|r| r.available)
            .ok_or(ResponseRejection::Selection)?;
        let attachment = &self.context.attachment;
        if !conditions(
            &response.condition,
            stats,
            0,
            &self.state,
            scripts,
            attachment,
        )
        .0
        {
            return Err(ResponseRejection::Condition);
        }
        if matches!(response.service, Some(training::Service::Expert { .. })) {
            return Ok(response.next);
        }
        let mut next = response.next;
        match effects(&response.effect) {
            Some(effects) => {
                if let Some(reason) = self
                    .apply_effects(&effects, scripts, response.id.unwrap_or(self.turn.line))
                    .map_err(ResponseRejection::Effect)?
                {
                    return Err(ResponseRejection::Refusal(reason));
                }
                for effect in &effects {
                    if let Effect::Order(_, Some(success)) = effect {
                        next = *success;
                    }
                }
                self.state.unresolved.retain(|slot| {
                    !effects
                        .iter()
                        .any(|e| matches!(e, Effect::Write(written,_) if written==slot))
                });
            }
            None if legacy_reaction(&response.effect) && response.next >= 0 => {
                self.state.reaction = None
            }
            None => {
                return Err(ResponseRejection::Effect(
                    "unresolved response effect".into(),
                ));
            }
        }
        Ok(next)
    }

    pub(crate) fn choose(
        &mut self,
        vfs: &mut Vfs,
        selection: Selection,
        stats: &CharacterStatistics,
        scripts: &mut State,
        finish: impl FnOnce(&mut Vfs, &mut State) -> Result<(), String>,
        hour: u8,
    ) -> Result<bool, ResponseRejection> {
        if self.after_fade.is_some() {
            return Err(ResponseRejection::Selection);
        }
        let mut staged = scripts.clone();
        let previous = self.state.clone();
        if let Some((slot, value)) = previous.quote {
            let a = &self.context.attachment;
            if staged.read(a, slot) != Some(0) {
                return Err(ResponseRejection::Condition);
            }
            staged
                .write(a, slot, value)
                .ok_or(ResponseRejection::Condition)?;
        }
        let service = match selection {
            Selection::Response(index) => self
                .turn
                .responses
                .get(index)
                .and_then(|r| r.service.clone()),
            _ => None,
        };
        let mut destination = match selection {
            Selection::Response(index) => match self.select(index, stats, &mut staged) {
                Err(ResponseRejection::Refusal(reason)) => {
                    // JO/UW keep the original *failure* link on the single
                    // acknowledgement. Discard the attempted transaction.
                    let row = &self.turn.responses[index];
                    let (start, diagnostic) = reason.message();
                    let spoken = self
                        .generic_speech(vfs, stats, start)
                        .ok_or_else(|| ResponseRejection::Effect(diagnostic.into()))?;
                    let ack = self.generic(600).ok_or_else(|| {
                        ResponseRejection::Effect("Missing recruitment acknowledgement".into())
                    })?;
                    let mut dependencies = spoken.dependencies;
                    let id = row.id.unwrap_or(self.turn.line);
                    let turn = Turn {
                        line: start / 100 + 11999,
                        floating: false,
                        text: substitute(
                            &spoken.text,
                            &stats.name,
                            &self.speaker,
                            id,
                            &mut dependencies,
                        ),
                        voice: spoken.voice,
                        speech_script: spoken.script,
                        speech_id: spoken.speech,
                        responses: vec![Response {
                            text: substitute(
                                ack,
                                &stats.name,
                                &self.speaker,
                                id,
                                &mut dependencies,
                            ),
                            id: None,
                            service: None,
                            next: row.next,
                            condition: String::new(),
                            effect: String::new(),
                            available: true,
                            barter: false,
                            world_map: false,
                        }],
                        dependencies,
                        conditions: previous.clone(),
                    };
                    let reply = PreparedReply {
                        turn: Some(turn),
                        scripts: scripts.clone(),
                        previous,
                        continuation: None,
                    };
                    return self.commit_reply(reply, scripts, |s| finish(vfs, s));
                }
                other => other?,
            },
            Selection::AfterBarter(line) => line,
        };
        let result = (|| {
            if let Some(service) = service {
                if let training::Service::Expert {
                    skill,
                    destination: success,
                } = service
                    && stats.skills[skill].level >= 9
                    && stats.skills[skill].training >= 1
                {
                    destination = success;
                } else {
                    let turn = self
                        .service_turn(vfs, service, destination, stats, &mut staged)
                        .map_err(ResponseRejection::Effect)?;
                    return Ok((Some(turn), None));
                }
            }
            let mut continuation = None;
            let next = match destination {
                ..0 => {
                    let mut context = self.context.invocation(
                        continuation_position(destination)
                            .ok_or(ResponseRejection::InvalidContinuation)?,
                    );
                    context.hour = hour;
                    let execution = self
                        .script
                        .execute_in(vfs, &context, &mut staged)
                        .map_err(ResponseRejection::Script)?;
                    // A nested SAT_DIALOG targeting this same attachment can
                    // continue the current conversation after its movie.
                    let speech = scripts.speeches.len();
                    let line = match execution.outcome {
                        Outcome::Return { .. }
                            if staged.fades.len() > scripts.fades.len()
                                && staged.speeches.get(speech).is_some_and(|s| {
                                    s.dialogue
                                        && s.owner == self.target
                                        && s.script == Some(self.context.attachment.script)
                                }) =>
                        {
                            staged.speeches.remove(speech).line
                        }
                        Outcome::Return { .. } => 0,
                        Outcome::Dialogue { line } => line,
                    };
                    continuation = Some(execution);
                    line
                }
                next => next,
            };
            let turn = if next == 0 {
                None
            } else {
                Some(
                    self.build_turn(vfs, next, stats, 0, &mut staged)
                        .map_err(ResponseRejection::Destination)?,
                )
            };
            Ok((turn, continuation))
        })();
        let (mut turn, continuation) = result.inspect_err(|_| self.state = previous.clone())?;
        // The confirmation sees the write, but Escape, a save or a failed
        // debit must never turn an unpaid quote into a refundable purchase.
        if let Selection::Response(index) = selection
            && let Some(turn) = &mut turn
            && let Some((slot @ Slot::GlobalVariable(_), value)) =
                state_slot(&self.turn.responses[index].effect)
            && value > 0
            && turn.line == destination
            && scripts.read(&self.context.attachment, slot) == Some(0)
            && staged.read(&self.context.attachment, slot) == Some(value)
            && self.dialogue.confirms_payment(turn.line, slot)
        {
            staged.write(&self.context.attachment, slot, 0);
            turn.conditions.quote = Some((slot, value));
        }
        let defer = staged.fades.len() > scripts.fades.len();
        if defer {
            scripts.fades = std::mem::take(&mut staged.fades);
            scripts.interaction = None;
        }
        let reply = PreparedReply {
            turn,
            scripts: staged,
            previous,
            continuation,
        };
        if defer {
            self.after_fade = Some(Box::new(reply));
            return Ok(true);
        }
        self.commit_reply(reply, scripts, |s| finish(vfs, s))
    }

    pub(super) fn commit_reply(
        &mut self,
        mut reply: PreparedReply,
        scripts: &mut State,
        finish: impl FnOnce(&mut State) -> Result<(), String>,
    ) -> Result<bool, ResponseRejection> {
        if let Err(error) = finish(&mut reply.scripts) {
            self.state = reply.previous;
            return Err(ResponseRejection::Effect(error));
        }
        *scripts = reply.scripts;
        self.continuation = reply.continuation;
        let Some(turn) = reply.turn else {
            return Ok(false);
        };
        self.response_feedback = None;
        self.state = turn.conditions.clone();
        self.turn = turn;
        Ok(true)
    }

    pub(crate) fn record_rejection(
        &mut self,
        index: usize,
        reject: ResponseRejection,
    ) -> serde_json::Value {
        let response = self.turn.responses.get(index);
        let fault = match &reject {
            ResponseRejection::Script(fault) => Some(fault),
            _ => None,
        };
        let reason = reject.reason();
        self.response_feedback = Some(format!("Dialogue blocked: {reason}."));
        let error = if fault.is_some() {
            format!(
                "{} from {}: {reason}",
                self.script.source.virtual_path, self.script.source
            )
        } else {
            reason
        };
        serde_json::json!({
            "status": "response_rejected", "stage": reject.stage(), "error": error,
            "target": self.target, "turn": self.turn.line, "response_index": index,
            "response": response.and_then(|response| response.id),
            "destination": response.map(|response| response.next),
            "effect": response.map(|response| &response.effect), "writes_committed": false,
            "script_fault": fault, "resource": self.dialogue.source.virtual_path,
            "script": self.script.source.virtual_path, "script_mount": self.script.source.to_string()
        })
    }

    pub fn diagnostic(&self) -> serde_json::Value {
        serde_json::json!({"target":self.target,"speaker":self.speaker,"tile":self.tile,"facing":self.facing,
            "npc_gender":self.npc_gender,"reaction":self.state.reaction,"met_before":self.state.met,"override_script":self.override_script,"turn":self.turn,"script_id":self.context.attachment.script,
            "attachment":self.context.attachment,"triggerer":Actor::Player,"continuation":self.continuation,
            "script":self.script.source.virtual_path,"script_mount":self.script.source.to_string(),"entry_statement":self.entry_statement,
            "entry_line":self.entry_line,"exit_script":"unsupported","resource":self.dialogue.source.virtual_path,
            "mount":self.dialogue.source.to_string()})
    }

    fn apply_effects(
        &self,
        writes: &[Effect],
        scripts: &mut State,
        line: i32,
    ) -> Result<Option<super::script::party::Refusal>, String> {
        self.apply_line_effects(writes, scripts, line, &mut Vec::new())
    }

    fn apply_line_effects(
        &self,
        writes: &[Effect],
        scripts: &mut State,
        line: i32,
        path: &mut Vec<i32>,
    ) -> Result<Option<super::script::party::Refusal>, String> {
        if path.contains(&line) || path.len() >= 32 {
            return Err(format!(
                "Floating dialogue cycle or nesting limit at line {line}"
            ));
        }
        path.push(line);
        let attachment = &self.context.attachment;
        let source = &self.dialogue.source;
        for &effect in writes {
            let (slot, value) = match effect {
                Effect::ItemService | Effect::Sheet | Effect::Schematics => continue,
                Effect::Write(slot, value) => (slot, value),
                Effect::Story(n) => {
                    scripts.story_state = scripts.story_state.max(n);
                    continue;
                }
                Effect::Float(id) => {
                    // DIALOG_ACTION_FL visits the speaker line synchronously in CE.
                    // CE sub_416840 leaves a blank, unvoiced reply when
                    // dialog_search misses. The outer action list continues.
                    let Some(target) = self.dialogue.lines.get(&id) else {
                        continue;
                    };
                    if target.iq != 0 {
                        return Err(format!("Floating dialogue line {id} is a response"));
                    }
                    let actions = effects(&target.effect).ok_or_else(|| {
                        format!("Unsupported effect on floating dialogue line {id}")
                    })?;
                    if let Some(reason) = self.apply_line_effects(&actions, scripts, id, path)? {
                        return Err(reason.message().1.into());
                    }
                    scripts.speeches.push(super::script::Speech {
                        owner: attachment.owner.clone(),
                        script: Some(attachment.script),
                        statement: self.entry_statement,
                        line: id,
                        dialogue: false,
                    });
                    continue;
                }
                Effect::Reputation(n) => {
                    scripts.set_reputation(n.checked_abs().ok_or("Invalid reputation ID")?, n > 0);
                    continue;
                }
                Effect::MarkArea(id) => {
                    scripts.marked_areas.insert(id);
                    continue;
                }
                Effect::Rumor(id, quell) => {
                    scripts
                        .learn_rumor(id, quell)
                        .ok_or("Invalid rumor number")?;
                    continue;
                }
                Effect::Order(order, _) => {
                    if let Some(reason) = scripts.try_order(&attachment.owner, order, false)? {
                        return Ok(Some(reason));
                    }
                    continue;
                }
                Effect::Attack => {
                    scripts
                        .interaction
                        .as_mut()
                        .ok_or("Missing combat actor")?
                        .operations
                        .push(super::script::Transfer::Attack);
                    continue;
                }
                Effect::Gold(n) => {
                    let facts = scripts
                        .interaction
                        .as_mut()
                        .ok_or("Gold transfer context unavailable")?;
                    facts.adjust(0, i64::from(n))?;
                    if n < 0 {
                        facts.adjust(1, -i64::from(n))?;
                    }
                    continue;
                }
                Effect::Training(i, t) => {
                    scripts
                        .interaction
                        .as_mut()
                        .ok_or("Training context unavailable")?
                        .train(i, t)?;
                    continue;
                }
                Effect::Reaction(change) => {
                    scripts
                        .interaction
                        .as_mut()
                        .ok_or("Reaction context unavailable")?
                        .react(change)?;
                    continue;
                }
                Effect::Alignment(change) => {
                    scripts
                        .interaction
                        .as_mut()
                        .ok_or("Alignment context unavailable")?
                        .align(change);
                    continue;
                }
                Effect::Experience(level) => {
                    scripts
                        .interaction
                        .as_mut()
                        .ok_or("Experience context unavailable")?
                        .operations
                        .push(super::script::Transfer::QuestExperience(level));
                    continue;
                }
                Effect::Fate => {
                    scripts
                        .interaction
                        .as_mut()
                        .ok_or("Missing Fate Point recipient")?
                        .grant_fate();
                    continue;
                }
                Effect::Item(n) => {
                    let facts = scripts
                        .interaction
                        .as_mut()
                        .ok_or("Item transfer context unavailable")?;
                    if n < 0 {
                        facts.dialogue_gift(n.unsigned_abs());
                    } else if let Some(side) = facts.dialogue_item_side(n) {
                        facts.give(n as u32, side, 1)?;
                    }
                    continue;
                }
            };
            let applied = if let Slot::Quest(id) = slot {
                super::quest::Status::decode(value).and_then(|status| {
                    scripts.set_player_quest(id, status, || super::quest::Origin {
                        resource: source.virtual_path.clone(),
                        mount: source.to_string(),
                        line: line as usize,
                        object: attachment.owner.clone(),
                    })
                })
            } else {
                scripts.write(attachment, slot, value)
            };
            applied.ok_or("invalid dialogue state write")?;
        }
        path.pop();
        Ok(None)
    }

    fn build_turn(
        &self,
        vfs: &mut Vfs,
        id: i32,
        stats: &CharacterStatistics,
        gold: u64,
        scripts: &mut State,
    ) -> Result<Turn, String> {
        self.build_greeting_turn(vfs, id, stats, gold, scripts, &mut Vec::new())
    }

    fn build_greeting_turn(
        &self,
        vfs: &mut Vfs,
        id: i32,
        stats: &CharacterStatistics,
        gold: u64,
        scripts: &mut State,
        visited: &mut Vec<i32>,
    ) -> Result<Turn, String> {
        if visited.contains(&id) || visited.len() >= 32 {
            return Err(format!(
                "Dialogue greeting cycle or nesting limit at line {id}"
            ));
        }
        visited.push(id);
        let line = self
            .dialogue
            .lines
            .get(&id)
            .filter(|l| l.iq == 0)
            .ok_or_else(|| format!("missing NPC dialogue line {id}"))?;
        let mut condition_state = self.state.clone();
        condition_state.quote = None;
        let attachment = &self.context.attachment;
        let mut block_progression = false;
        let speaker_effects = effects(&line.effect);
        if let Some(effects) = &speaker_effects {
            if let Some(reason) = self.apply_effects(effects, scripts, id)? {
                return Err(reason.message().1.into());
            }
            if let Some(f) = &scripts.interaction {
                condition_state.reaction = f.reaction;
            }
            condition_state.unresolved.retain(|slot| {
                !effects
                    .iter()
                    .any(|e| matches!(e, Effect::Write(written,_) if written==slot))
            });
        } else {
            // Preserve visibility for the existing text-only fallback. Conditions
            // affected by a skipped write stay unresolved until a supported write.
            for effect in line
                .effect
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                match effect.get(..2).map(str::to_ascii_lowercase).as_deref() {
                    Some("gf" | "gv" | "lf" | "lc" | "qu") => {
                        if let Some(slot) = state_slot(effect).map(|(slot, _)| slot) {
                            condition_state.unresolved.push(slot);
                        }
                    }
                    Some("re") => condition_state.reaction = None,
                    Some("ru" | "rq" | "in" | "mm") => {}
                    _ => block_progression = true,
                }
            }
        }
        let raw = if stats.gender == 1 {
            &line.text
        } else {
            &line.alternate
        };
        if directive(raw) == Some('r') {
            let service = training::Service::offer(raw).ok_or("Malformed rumor directive")?;
            let mut turn = self.service_turn(vfs, service, line.next, stats, scripts)?;
            turn.line = id;
            turn.conditions = condition_state;
            return Ok(turn);
        }
        // CE sub_416840 dispatches directives from entry.str even when the
        // eventual spoken text uses the alternate gender column.
        let generated = directive(&line.text) == Some('g');
        let spoken = if generated {
            let branches = greeting_branches(&line.text[2..])?;
            let case = {
                let facts = scripts.interaction.as_ref();
                let spell = facts.and_then(|f| f.spell_flags).unwrap_or_default();
                let armor = self.player_armor;
                let checks = [
                    (0, facts.is_some_and(|f| f.attachee_dead == Some(true))),
                    (1, facts.is_some_and(|f| f.bad_associates)),
                    (2, spell & 1 != 0),
                    (3, spell & 0x3c != 0),
                    (4, spell & 0x20000 != 0),
                    (6, spell & 0x80000 != 0),
                    (7, armor == Some(0)),
                    (8, armor == Some(7)),
                    (9, true),
                ];
                checks
                    .into_iter()
                    .find(|&(i, yes)| yes && branches[i] != GreetingBranch::Disabled)
                    .ok_or_else(|| format!("No enabled greeting at dialogue line {id}"))?
                    .0
            };
            if let GreetingBranch::Line(next, floating) = branches[case] {
                let mut turn =
                    self.build_greeting_turn(vfs, next, stats, gold, scripts, visited)?;
                turn.floating |= floating;
                return Ok(turn);
            }
            let mut greeting = self
                .greeting(vfs, stats, scripts, condition_state.reaction, case)
                .ok_or_else(|| {
                    format!(
                        "NPC dialogue line {id} needs an unresolved greeting resource or condition"
                    )
                })?;
            // Generic MES greetings have no original recording. Preserve an
            // explicit mod mapping for the base row if no override supplied it.
            if greeting.script.is_none()
                && let Some(Ok(map)) = &self.dialogue.voice_map
                && map.get(id).is_some()
            {
                greeting.voice = self.dialogue.voice(
                    vfs,
                    attachment.script,
                    line,
                    stats.gender,
                    &mut greeting.dependencies,
                );
            }
            greeting
        } else if raw.is_empty() || matches!(directive(raw), Some('g' | 'i' | 'm' | 'r')) {
            return Err(format!(
                "NPC dialogue line {id} requires an unsupported text directive or has no speaker text"
            ));
        } else {
            self.dialogue
                .spoken(vfs, attachment.script, id, stats.gender)
                .unwrap()
        };
        let mut turn = Turn {
            floating: false,
            line: id,
            text: String::new(),
            responses: vec![],
            dependencies: spoken.dependencies,
            voice: spoken.voice,
            speech_script: spoken.script,
            speech_id: spoken.speech,
            conditions: condition_state,
        };
        turn.text = substitute(
            &spoken.text,
            &stats.name,
            &self.speaker,
            line.id,
            &mut turn.dependencies,
        );
        if speaker_effects.is_none() {
            turn.dependencies.push(Dependency {
                line: id,
                kind: if block_progression {
                    "speaker_flow"
                } else {
                    "speaker_effect"
                },
                value: line.effect.clone(),
            });
        }
        for response in self.dialogue.responses(id) {
            let iq = i64::from(stats.speech_intelligence);
            let gender_matches = match response.alternate.as_str() {
                "" => true,
                "0" => stats.gender == 0,
                "1" => stats.gender == 1,
                _ => {
                    turn.dependencies.push(Dependency {
                        line: response.id,
                        kind: "gender",
                        value: response.alternate.clone(),
                    });
                    false
                }
            };
            let (passes, unknown) = conditions(
                &response.test,
                stats,
                gold,
                &turn.conditions,
                scripts,
                attachment,
            );
            for value in unknown {
                turn.dependencies.push(Dependency {
                    line: response.id,
                    kind: "condition",
                    value,
                });
            }
            if !gender_matches || !threshold(iq, response.iq) || !passes {
                continue;
            }
            let condition = &response.test;
            let response = match self.dialogue.quest_reply(
                response,
                scripts,
                stats.attributes[4],
                turn.conditions.reaction,
            ) {
                Ok(Some(row)) => row,
                Ok(None) => continue,
                Err(row) => {
                    turn.dependencies.push(Dependency {
                        line: row.id,
                        kind: "response_directive",
                        value: row.text.clone(),
                    });
                    continue;
                }
            };
            let class_text;
            let text = match directive(&response.text) {
                Some('r') if training::Service::offer(&response.text).is_some() => {
                    class_text = self.pc_class(vfs, stats, 2000)?;
                    &class_text
                }
                Some('a') => {
                    class_text = self.pc_class(vfs, stats, 1000)?;
                    &class_text
                }
                Some(code) => {
                    let start = match code {
                        't' if training::Service::offer(&response.text).is_some() => 500,
                        'b' => 300,
                        'y' => 1,
                        'n' => 100,
                        's' => 200,
                        'e' => 400,
                        'f' => 800,
                        'k' => 1500,
                        'w' => 1800,
                        'l' => 2300,
                        _ => 0,
                    };
                    let Some(text) = (start > 0).then(|| self.generic(start)).flatten() else {
                        turn.dependencies.push(Dependency {
                            line: response.id,
                            kind: "response_directive",
                            value: response.text.clone(),
                        });
                        continue;
                    };
                    text
                }
                None => &response.text,
            };
            if turn.responses.len() == 5 {
                continue;
            }
            let expert = training::Service::expert(&response.effect);
            let supported_effect = expert.is_some() || effects(&response.effect).is_some();
            let supported_link = response.next >= 0
                || continuation_position(response.next)
                    .is_some_and(|pc| pc < self.script.code().statements.len());
            let available = !block_progression
                && supported_link
                && (supported_effect || response.next >= 0 && legacy_reaction(&response.effect));
            if !supported_effect {
                turn.dependencies.push(Dependency {
                    line: response.id,
                    kind: "response_effect",
                    value: response.effect.clone(),
                });
            }
            if !supported_link {
                turn.dependencies.push(Dependency {
                    line: response.id,
                    kind: "script_continuation",
                    value: response.next.to_string(),
                });
            }
            turn.responses.push(Response {
                service: expert.or_else(|| training::Service::offer(&response.text)),
                barter: response.text.eq_ignore_ascii_case("b:"),
                world_map: directive(&response.text) == Some('l'),
                id: Some(response.id),
                text: substitute(
                    text,
                    &stats.name,
                    &self.speaker,
                    response.id,
                    &mut turn.dependencies,
                ),
                next: response.next,
                condition: condition.clone(),
                effect: response.effect.clone(),
                available,
            });
        }
        if !block_progression
            && turn.responses.is_empty()
            && let Some(text) = self.generic(400)
        {
            turn.responses.push(Response {
                service: None,
                barter: false,
                world_map: false,
                id: None,
                text: text.to_owned(),
                next: 0,
                condition: String::new(),
                effect: String::new(),
                available: true,
            });
        }
        Ok(turn)
    }

    fn greeting(
        &self,
        vfs: &mut Vfs,
        stats: &CharacterStatistics,
        scripts: &mut State,
        reaction: Option<i32>,
        case: usize,
    ) -> Option<SpokenLine> {
        // CE sub_419260 generic greetings.
        let reaction = reaction?;
        let genders = |gender| if gender == 1 { 'm' } else { 'f' };
        let dumb = self.npc_intelligence? <= 4;
        let mut start = match case {
            0 => 1500,
            1 => 18000,
            2 => 22000,
            3 => 19000,
            4 => 20000,
            6 => 6000,
            7 => 16000,
            8 => 17000,
            9 => match (self.state.met, reaction) {
                (false, 101..) => 8000,
                (false, 61..=100) => 9000,
                (false, 41..=60) => 10000,
                (true, 101..) => 11000,
                (true, 61..=100) => 12000,
                (true, 41..=60) => 13000,
                (false, 1..=40) => 2000,
                (false, ..=0) => 3000,
                (true, 1..=40) => 4000,
                (true, ..=0) => 5000,
            },
            _ => return None,
        };
        // CE checks the NPC's SAP_DIALOG_OVERRIDE line before its generic table.
        if case == 0 {
            return self.generic_speech(vfs, stats, start);
        }
        let override_line = start / 1000 + if start >= 8000 { 9999 } else { 10999 };
        if let Some(message) = self.override_message(vfs, stats, override_line) {
            return Some(message);
        }
        if case == 9
            && let Some(id) = scripts.greeting_reputation(reaction)
            && let Ok(table) = load_mes(
                vfs,
                &format!(
                    "mes/game_rp_npc_{}2{}.mes",
                    genders(self.npc_gender?),
                    genders(stats.gender)
                ),
            )
            && let Some(text) = table.mes.get(id).filter(|s| !s.trim().is_empty())
        {
            return Some(SpokenLine {
                text: text.to_owned(),
                ..Default::default()
            });
        }
        let family = if start >= 8000 {
            if !dumb {
                start += 50 * self.social_class?.clamp(0, 18);
            }
            "cls"
        } else {
            if !dumb && stats.race != self.npc_race? {
                start += 50 * (stats.race + 1);
            }
            "rce"
        };
        let path = format!(
            "mes/gd_{family}_{}{}2{}.mes",
            if dumb { "dumb_" } else { "" },
            genders(self.npc_gender?),
            genders(stats.gender)
        );
        let table = load_mes(vfs, &path).ok()?.mes;
        table
            .entries()
            .find(|(id, text)| (start..start + 50).contains(id) && !text.trim().is_empty())
            .map(|(_, text)| SpokenLine {
                text: text.to_owned(),
                ..Default::default()
            })
    }

    fn override_message(
        &self,
        vfs: &mut Vfs,
        stats: &CharacterStatistics,
        line: i32,
    ) -> Option<SpokenLine> {
        if self.override_script <= 0 {
            return None;
        }
        let path = super::script::path(vfs, self.override_script).ok()?;
        let stem = path.strip_prefix("scr/")?.strip_suffix(".scr")?;
        Dialogue::load(vfs, &format!("dlg/{stem}.dlg"))
            .ok()?
            .spoken(vfs, self.override_script, line, stats.gender)
    }

    fn generic_speech(
        &self,
        vfs: &mut Vfs,
        stats: &CharacterStatistics,
        start: i32,
    ) -> Option<SpokenLine> {
        if let Some(message) = self.override_message(vfs, stats, start / 100 + 11999) {
            return Some(message);
        }
        let text = Self::npc_generic_message(vfs, 0, self.npc_gender, stats.gender, start).ok()?;
        Some(SpokenLine {
            text,
            ..Default::default()
        })
    }

    pub(super) fn order_acknowledgement(
        &self,
        vfs: &mut Vfs,
        stats: &CharacterStatistics,
    ) -> Option<(String, Option<String>)> {
        let mut line = self.generic_speech(vfs, stats, 2100)?;
        Some((
            substitute(
                &line.text,
                &stats.name,
                &self.speaker,
                12020,
                &mut line.dependencies,
            ),
            line.voice,
        ))
    }

    fn generic(&self, start: i32) -> Option<&str> {
        self.generic
            .as_ref()?
            .entries()
            .find(|(id, text)| (start..start + 100).contains(id) && !text.trim().is_empty())
            .map(|(_, text)| text)
    }
}

impl Dialogue {
    pub(super) fn floating_line(
        &self,
        vfs: &Vfs,
        script: i32,
        id: i32,
        stats: &CharacterStatistics,
        speaker: &str,
    ) -> Option<(String, Option<String>)> {
        let mut line = self.spoken(vfs, script, id, stats.gender)?;
        let text = substitute(&line.text, &stats.name, speaker, id, &mut line.dependencies);
        Some((text, line.voice))
    }

    fn spoken(&self, vfs: &Vfs, script: i32, id: i32, gender: i32) -> Option<SpokenLine> {
        let line = self.lines.get(&id)?;
        let mut dependencies = Vec::new();
        if let Some(Err(error)) = &self.voice_map {
            dependencies.push(Dependency {
                line: id,
                kind: "voice_map",
                value: error.clone(),
            });
        }
        Some(SpokenLine {
            text: self.printed_line(id, gender == 0)?.to_owned(),
            script: Some(script),
            speech: line.test.parse().ok(),
            voice: self.voice(vfs, script, line, gender, &mut dependencies),
            dependencies,
        })
    }

    fn voice(
        &self,
        vfs: &Vfs,
        script: i32,
        line: &Line,
        gender: i32,
        dependencies: &mut Vec<Dependency>,
    ) -> Option<String> {
        if let Some(Ok(map)) = &self.voice_map
            && let Some(path) = map.get(line.id)
        {
            let path = path.trim();
            if path.is_empty() {
                return None;
            }
            if let Ok(path) = resource_path::normalize(path)
                && (path.ends_with(".mp3") || path.ends_with(".wav"))
                && exists(vfs, &path)
            {
                return Some(path);
            }
            dependencies.push(Dependency {
                line: line.id,
                kind: "voice_resource",
                value: path.to_owned(),
            });
            return None;
        }
        let speech = line.test.parse::<u16>().ok()?;
        let original =
            |gender| format!("sound/speech/{:05}/v{speech}_{gender}.mp3", script & 0x7fff);
        [if gender == 1 { 'm' } else { 'f' }, 'm']
            .into_iter()
            .map(original)
            .find(|path| exists(vfs, path))
    }
}

fn exists(vfs: &Vfs, path: &str) -> bool {
    vfs.resolve(path).is_ok_and(|res| res.winner().is_some())
}

fn substitute(
    raw: &str,
    player: &str,
    speaker: &str,
    line: i32,
    dependencies: &mut Vec<Dependency>,
) -> String {
    let mut chunks = raw.split('@');
    let mut text = chunks.next().unwrap_or_default().to_owned();
    while let Some(token) = chunks.next() {
        let Some(tail) = chunks.next() else {
            text.push('@');
            text.push_str(token);
            break;
        };
        if token.eq_ignore_ascii_case("pcname") {
            text.push_str(player);
        } else if token.eq_ignore_ascii_case("npcname") {
            text.push_str(speaker);
        } else {
            dependencies.push(Dependency {
                line,
                kind: "text_token",
                value: token.to_owned(),
            });
        }
        text.push_str(tail);
    }
    text
}

fn directive(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let code = chars.next()?.to_ascii_lowercase();
    (code.is_ascii_alphabetic() && chars.next() == Some(':')).then_some(code)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GreetingBranch {
    Generic,
    Disabled,
    Line(i32, bool),
}

fn greeting_branches(args: &str) -> Result<[GreetingBranch; 10], String> {
    let mut branches = [GreetingBranch::Generic; 10];
    for pair in args.split(',').filter(|p| !p.trim().is_empty()) {
        let invalid = || format!("Invalid greeting branch {pair:?}");
        let mut words = pair.split_ascii_whitespace();
        let index: usize = words
            .next()
            .and_then(|v| v.parse().ok())
            .ok_or_else(invalid)?;
        let value = words.next().ok_or_else(invalid)?;
        let float = value.strip_prefix("fl");
        let value = match float {
            Some("") => words.next().ok_or_else(invalid)?,
            Some(number) => number,
            None => value,
        };
        let line: i32 = value.parse().map_err(|_| invalid())?;
        if line < 0 || words.next().is_some() {
            return Err(invalid());
        }
        *branches.get_mut(index).ok_or_else(invalid)? = if line == 0 && float.is_none() {
            GreetingBranch::Disabled
        } else {
            GreetingBranch::Line(line, float.is_some())
        };
    }
    Ok(branches)
}

fn threshold(value: i64, limit: i32) -> bool {
    if limit < 0 {
        value <= -i64::from(limit)
    } else {
        value >= i64::from(limit)
    }
}

#[derive(Clone, Default)]
struct Conditions {
    quote: Option<(Slot, i32)>,
    reaction: Option<i32>,
    met: bool,
    unresolved: Vec<Slot>,
}

fn continuation_position(next: i32) -> Option<usize> {
    usize::try_from(next.checked_neg()?).ok()
}

fn state_slot(raw: &str) -> Option<(Slot, i32)> {
    let code = raw.get(..2)?.to_ascii_lowercase();
    state_operands(&code, &raw[2..])
}

fn state_operands(code: &str, raw: &str) -> Option<(Slot, i32)> {
    let mut args = raw.split_ascii_whitespace();
    let slot = Slot::dlg(code, args.next()?.parse().ok()?)?;
    let value = args.next()?.parse().ok()?;
    args.next().is_none().then_some((slot, value))
}

#[derive(Clone, Copy)]
enum Effect {
    Sheet,
    Schematics,
    ItemService,
    Fate,
    Story(i32),
    Float(i32),
    Reputation(i32),
    MarkArea(i32),
    Rumor(i32, bool),
    Attack,
    Order(super::script::party::Order, Option<i32>),
    Training(usize, u32),
    Experience(i32),
    Alignment(super::character::progression::Alignment),
    Reaction(super::character::progression::Alignment),
    Write(Slot, i32),
    Gold(i32),
    Item(i32),
}
fn effects(raw: &str) -> Option<Vec<Effect>> {
    if raw.is_empty() {
        return Some(vec![]);
    }
    raw.split(',')
        .map(|effect| {
            let effect = effect.trim();
            match effect.get(..2)?.to_ascii_lowercase().as_str() {
                "ii" | "ri" if effect.len() == 2 => Some(Effect::ItemService),
                "ce" if effect.len() == 2 => Some(Effect::Sheet),
                "su" if effect.len() == 2 => Some(Effect::Schematics),
                "ss" => Some(Effect::Story(effect[2..].trim().parse().ok()?)),
                "fl" => Some(Effect::Float(effect[2..].trim().parse().ok()?)),
                "rp" => Some(Effect::Reputation(effect[2..].trim().parse().ok()?)),
                "mm" => effect[2..]
                    .trim()
                    .parse()
                    .ok()
                    .filter(|n| *n >= 0)
                    .map(Effect::MarkArea),
                op @ ("ru" | "rq") => {
                    Some(Effect::Rumor(effect[2..].trim().parse().ok()?, op == "rq"))
                }
                op @ ("jo" | "uw") => {
                    let mut args = effect[2..].split_ascii_whitespace();
                    let force = args.next()?.parse::<i32>().ok()? != 0;
                    let dest = args.next()?.parse().ok()?;
                    args.next().is_none().then_some(Effect::Order(
                        if op == "jo" {
                            super::script::party::Order::Join(force)
                        } else {
                            super::script::party::Order::Resume(force)
                        },
                        Some(dest),
                    ))
                }
                "wa" => Some(Effect::Order(super::script::party::Order::Wait, None)),
                "lv" => Some(Effect::Order(super::script::party::Order::Leave, None)),
                op @ ("sc" | "so") => Some(Effect::Order(
                    super::script::party::Order::Spread(op == "so"),
                    None,
                )),
                "co" => Some(Effect::Attack),
                "tr" => {
                    let (id, tier) = skill_operands(&effect[2..])?;
                    Some(Effect::Training(id, tier.try_into().ok()?))
                }
                "re" => super::character::progression::Alignment::parse(&effect[2..])
                    .map(Effect::Reaction),
                "al" => super::character::progression::Alignment::parse(&effect[2..])
                    .map(Effect::Alignment),
                "xp" => Some(Effect::Experience(effect[2..].trim().parse().ok()?)),
                "fp" => Some(Effect::Fate),
                "$$" => Some(Effect::Gold(effect[2..].trim().parse().ok()?)),
                "in" => Some(Effect::Item(effect[2..].trim().parse().ok()?)),
                _ => {
                    let (slot, value) = state_slot(effect)?;
                    slot.accepts(value).then_some(Effect::Write(slot, value))
                }
            }
        })
        .collect()
}

fn legacy_reaction(raw: &str) -> bool {
    raw.get(..2).is_some_and(|op| op.eq_ignore_ascii_case("re"))
        && raw[2..].trim().parse::<i32>().is_ok()
}

fn skill_operands(args: &str) -> Option<(usize, i32)> {
    // CE sub_4167C0 skips the first run of digits, then reads a signed
    // integer. In particular the second operand can abut the skill index.
    let args = args.trim();
    let end = args.find(|c: char| !c.is_ascii_digit())?;
    let skill = args[..end].parse::<usize>().ok().filter(|&i| i < 16)?;
    Some((skill, args[end..].trim_start().parse().ok()?))
}

fn conditions(
    test: &str,
    stats: &CharacterStatistics,
    gold: u64,
    state: &Conditions,
    scripts: &State,
    attachment: &Attachment,
) -> (bool, Vec<String>) {
    let mut passes = true;
    let mut unknown = Vec::new();
    let mut rest = test.trim();
    // Each condition begins with a two-character opcode. The following operands
    // extend to the next opcode. GF and similar tests retain both operands.
    while !rest.is_empty() {
        let Some(code) = rest
            .get(..2)
            .filter(|code| code.bytes().all(|c| c.is_ascii_alphabetic() || c == b'$'))
        else {
            unknown.push(rest.to_owned());
            break;
        };
        let end = rest[2..]
            .find(|ch: char| ch.is_ascii_alphabetic() || ch == '$')
            .map_or(rest.len(), |i| i + 2);
        let raw = rest[..end].trim_end_matches(|ch: char| ch == ',' || ch.is_ascii_whitespace());
        let code = code.to_ascii_lowercase();
        let args = raw[2..].trim();
        let result = if matches!(code.as_str(), "tr" | "sk") {
            skill_operands(args).map(|(i, n)| {
                let s = scripts
                    .interaction
                    .as_ref()
                    .map_or(stats.skills[i], |f| f.skills[i]);
                threshold(
                    i64::from(if code == "tr" {
                        s.training as i32
                    } else {
                        s.level
                    }),
                    n,
                )
            })
        } else if matches!(
            code.as_str(),
            "gf" | "gv" | "lf" | "lc" | "qu" | "qa" | "qb"
        ) {
            let quest_test = matches!(code.as_str(), "qa" | "qb");
            let operands = if quest_test {
                state_operands("qu", args)
            } else {
                state_operands(&code, args)
            };
            operands
                .filter(|(slot, expected)| {
                    (!matches!(
                        slot,
                        Slot::GlobalFlag(_) | Slot::LocalFlag(_) | Slot::Quest(_)
                    ) || slot.accepts(*expected))
                        && !state.unresolved.contains(slot)
                })
                .and_then(|(slot, expected)| {
                    scripts
                        .read_dialogue(attachment, slot)
                        .map(|actual| match code.as_str() {
                            "qa" => actual >= expected,
                            "qb" => actual <= expected,
                            _ => actual == expected,
                        })
                })
        } else {
            // CE reads one integer here and advances to the next opcode.
            // A stray numeric argument after a comma is not another test.
            let mut numbers = args.split(',').map(|s| s.trim().parse::<i32>().ok());
            let operand = numbers
                .next()
                .flatten()
                .filter(|_| numbers.all(|n| n.is_some()));
            operand.and_then(|n| {
                let stat = match code.as_str() {
                    "ru" | "rq" => {
                        let id = n.checked_abs()?;
                        let set = if code == "ru" {
                            scripts.rumors.contains_key(&id)
                        } else {
                            scripts.quelled_rumors.contains(&id)
                        };
                        return Some(set == (n >= 0));
                    }
                    "wa" => {
                        return Some(
                            scripts
                                .followers
                                .get(&attachment.owner)
                                .is_some_and(|f| f.waiting)
                                == (n == 1),
                        );
                    }
                    "fo" => {
                        return Some(scripts.followers.contains_key(&attachment.owner) == (n == 0));
                    }
                    "pa" => {
                        return Some(
                            scripts
                                .followers
                                .values()
                                .any(|f| !f.waiting && f.name == n.unsigned_abs())
                                == (n >= 0),
                        );
                    }
                    "ss" => scripts.story_state,
                    "ar" => {
                        return Some(scripts.marked_areas.contains(&n.checked_abs()?) == (n > 0));
                    }
                    "rp" => {
                        return Some(scripts.has_reputation(n.checked_abs()?) == (n > 0));
                    }
                    "ch" => stats.attributes[7],
                    "ha" | "ps" => {
                        let skill = if code == "ha" { 9 } else { 11 };
                        scripts
                            .interaction
                            .as_ref()
                            .map_or(stats.skills[skill], |f| f.skills[skill])
                            .level
                    }
                    "re" => state.reaction?,
                    "me" if matches!(n, 0 | 1) => return Some(state.met == (n == 1)),
                    "pe" => stats.attributes[5],
                    "al" | "na" => {
                        let alignment = scripts
                            .interaction
                            .as_ref()
                            .and_then(|f| f.stats[19])
                            .unwrap_or(stats.alignment);
                        if code == "na" {
                            return Some(if n < 0 {
                                alignment <= n
                            } else {
                                i64::from(alignment) >= -i64::from(n)
                            });
                        }
                        alignment
                    }
                    "ma" => stats.aptitude,
                    "ta" => -stats.aptitude,
                    "le" => -stats.level,
                    "ra" => {
                        return Some((i64::from(stats.race) + 1 == i64::from(n).abs()) == (n > 0));
                    }
                    "$$" => {
                        return Some(threshold(
                            scripts
                                .interaction
                                .as_ref()
                                .map_or(gold as i64, |s| s.gold[0]),
                            n,
                        ));
                    }
                    "in" | "ni" => {
                        let has = scripts
                            .interaction
                            .as_ref()?
                            .dialogue_item_side(n)
                            .is_some();
                        return Some(if code == "in" { has } else { !has });
                    }
                    _ => return None,
                };
                Some(threshold(i64::from(stat), n))
            })
        };
        match result {
            Some(value) => passes &= value,
            None => unknown.push(raw.to_owned()),
        }
        rest = &rest[end..];
    }
    (passes && unknown.is_empty(), unknown)
}

#[cfg(test)]
mod tests {
    #[test]
    fn item_service_effects_require_complete_operations() {
        for (raw, kind) in [
            (" ri ", ItemService::Repair),
            ("RI", ItemService::Repair),
            ("ii", ItemService::Identify),
        ] {
            assert_eq!(ItemService::parse(raw), Some(kind));
            assert!(matches!(
                effects(raw).as_deref(),
                Some([Effect::ItemService])
            ));
        }
        assert!(effects("ri1").is_none());
        assert!(effects("ri, invalid").is_none());
    }

    #[test]
    fn m169_signed_skill_operands() {
        assert_eq!(super::skill_operands("14-1"), Some((14, -1)));
        assert_eq!(super::skill_operands(" 2 -2 "), Some((2, -2)));
        assert_eq!(super::skill_operands("1 18"), Some((1, 18)));
        for bad in ["12", "16-1", "2 -1 4", "-5"] {
            assert_eq!(super::skill_operands(bad), None);
        }
    }
    use super::*;
    use crate::{
        content::character::{Character, Rules},
        vfs::{MountId, Storage},
    };

    fn source() -> Source {
        Source {
            virtual_path: "dlg/00001fixture.dlg".into(),
            mount_id: MountId::GENERATED,
            mount_path: "test".into(),
            loose_path: None,
            storage: Storage::Loose,
            mod_id: None,
        }
    }

    #[test]
    fn spaced_reaction_sign_retains_the_choice_and_applies_zero() {
        use super::super::character::progression::Alignment::Add;
        assert!(matches!(
            effects("re - 5, al + 10, re -5").as_deref(),
            Some([
                Effect::Reaction(Add(0)),
                Effect::Alignment(Add(0)),
                Effect::Reaction(Add(-5))
            ])
        ));
        assert!(effects("re - bad").is_none());
    }

    #[test]
    fn quest_replies_resolve_nested_rows_and_reject_cycles() {
        use crate::content::{quest::Rule, script::Interaction};
        let dlg = Dialogue::decode(
            source(),
            b"\
{1}{Q:1001}{}{5}{}{}{}
{2}{Q:1002}{}{5}{}{}{}
{3}{Work?}{}{5}{}{45}{re+5}
{4}{Please}{}{5}{}{-12}{}
{5}{Q:1003}{}{1}{}{}{}",
        )
        .unwrap();
        let rules = [
            (1001, "1 0 2 -1 -1 -1 -1 -1 -1 4 -1 -1 -1 -1 -1 -1 3"),
            (1002, "1 0 3"),
            (1003, "1 0 5"),
        ]
        .map(|(id, row)| (id, Rule::parse(row).unwrap()));
        let mut scripts = State::default();
        scripts.interaction = Some(Interaction {
            quest_rules: Some(BTreeMap::from(rules).into()),
            ..Default::default()
        });
        let line = &dlg.lines[&1];
        let normal = dlg
            .quest_reply(line, &scripts, 5, Some(20))
            .unwrap()
            .unwrap();
        assert_eq!(
            (normal.id, normal.next, normal.effect.as_str()),
            (3, 45, "re+5")
        );
        assert_eq!(
            dlg.quest_reply(line, &scripts, 5, Some(19))
                .unwrap()
                .unwrap()
                .next,
            -12
        );
        assert_eq!(
            dlg.quest_reply(line, &scripts, 4, Some(19))
                .unwrap()
                .unwrap()
                .id,
            3
        );
        assert!(
            dlg.quest_reply(&dlg.lines[&5], &scripts, 5, Some(50))
                .is_err()
        );
        scripts
            .quests
            .set_player(1001, super::super::quest::Status::Mentioned, 0, || {
                super::super::quest::Origin {
                    resource: String::new(),
                    mount: String::new(),
                    line: 1,
                    object: String::new(),
                }
            })
            .unwrap();
        assert!(
            dlg.quest_reply(line, &scripts, 5, Some(50))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn follower_services_are_distinct_complete_operands() {
        assert!(matches!(
            effects("SU").unwrap().as_slice(),
            [Effect::Schematics]
        ));
        assert!(matches!(effects("ce").unwrap().as_slice(), [Effect::Sheet]));
        assert!(effects("su 1").is_none());
    }

    #[test]
    fn original_field_order_distinguishes_speaker_and_responses() {
        let dialogue = Dialogue::decode(
            source(),
            b"// fixture\r\n{10}{Ca\xe9}{Hello ma'am}{}{7}{}{gf4 1}\r\n{11}{Hello}{1}{5}{ch6}{22}{}\n{22}{Bye}{Bye}{}{}{}{}",
        ).unwrap();
        let speaker = &dialogue.lines[&10];
        assert_eq!(
            (&*speaker.text, &*speaker.alternate, &*speaker.effect),
            ("Caé", "Hello ma'am", "gf4 1")
        );
        assert_eq!(
            (&*dialogue.lines[&11].test, dialogue.lines[&11].next),
            ("ch6", 22)
        );
        assert!(Dialogue::decode(source(), b"{1}{Incomplete}").is_err());
        assert!(Dialogue::decode(source(), b"{1}{}{}{}{}{}{}{1}{}{}{}{}{}{}").is_err());
    }

    #[test]
    fn response_writes_precede_script_and_speaker_effects_precede_conditions() {
        use crate::vfs::Policy;
        use std::{
            fs,
            time::{SystemTime, UNIX_EPOCH},
        };

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("arcanum-dialogue-{}-{unique}", std::process::id()));
        for directory in ["scr", "dlg"] {
            fs::create_dir_all(root.join(directory)).unwrap();
        }
        let mut bytes = vec![0; 64 + 4 * 132];
        for (at, value) in [
            (52, 4u32),
            (108, 4),
            (112, 3),
            (120, 10), // entry: DLG 10
            (196, 4),
            (200, 0x0304),
            (208, 7),
            (212, 1), // when gf7 == 1
            (240, 4),
            (244, 3),
            (252, 20), // DLG 20
            (284, 2),  // otherwise return with default enabled
            (372, 37), // roll 1..=5 into global variable 8
            (376, 0x010303),
            (384, 1),
            (388, 5),
            (392, 8),
            (504, 23), // SAT_FLOAT_LINE after the draw, addressed to the absent extra object.
            (508, 0x0c03),
        ] {
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        fs::write(root.join("scr/00001fixture.scr"), bytes).unwrap();
        fs::write(
            root.join("dlg/00001fixture.dlg"),
            concat!(
                "{10}{Hello}{Hello}{}{999}{}{lf2 1, qu1010 1}
",
                "{11}{Invalid continuation}{}{1}{lf2 1}{-2}{gv3 90, qu1010 2, fp}
",
                "{12}{Continue}{}{1}{qu1010 1}{-1}{gf7 1, qu1010 2, fp}
",
                "{20}{Continue again}{Continue again}{}{}{}{gv3 10}
",
                "{21}{Done}{}{1}{gv3 10, gf7 1, qu1010 2, qa1010 2, qb1010 2}{}{lf2 0, fl 29, fl 30}
",
                "{30}{Farewell}{Farewell}{}{}{}{lc1 1, gf9 1}
"
            ),
        )
        .unwrap();
        let mut vfs = Vfs::new(Policy::Ordered);
        vfs.mount_directory(&root).unwrap();
        let mut scripts = State::default();
        scripts.interaction = Some(super::super::script::Interaction::default());
        let context = Context {
            target: "fixture".into(),
            speaker: "NPC".into(),
            tile: (0, 0),
            facing: 0,
            npc_gender: None,
            npc_intelligence: None,
            npc_race: None,
            social_class: None,
            player_armor: None,
            met: false,
            stats: Character::default().statistics(&Rules::default(), None, 0, [0; 5], false),
            gold: 0,
            reaction: None,
            override_script: 0,
            entry: EntryContext {
                attachment: Attachment {
                    owner: "fixture".into(),
                    event: super::super::script::Event::Dialogue,
                    script: 1,
                    initial: Default::default(),
                },
                follows_player: None,
                npc_flags: None,
                locations: [(0, 0); 2],
                met: false,
                hour: 12,
            },
        };
        let script = Script::load(&mut vfs, 1).unwrap();
        let entry = script
            .execute(&context.entry.invocation(0), &mut scripts)
            .unwrap();
        assert_eq!(entry.outcome, Outcome::Dialogue { line: 10 });
        let mut conversation = Conversation::open(
            &mut vfs,
            &context,
            script,
            entry.statement,
            10,
            &mut scripts,
        )
        .unwrap();
        let local = &context.entry.attachment;
        assert_eq!(conversation.turn.speech_id, Some(999));
        assert!(conversation.turn.voice.is_none());
        assert_eq!(scripts.read(local, Slot::LocalFlag(2)), Some(1));
        assert_eq!(scripts.read(local, Slot::Quest(1010)), Some(1));
        assert_eq!(conversation.turn.responses[0].id, Some(11));
        scripts.initialize_random();
        let before = scripts.clone();
        let reject = conversation
            .choose(
                &mut vfs,
                Selection::Response(0),
                &context.stats,
                &mut scripts,
                |_, _| Ok(()),
                12,
            )
            .unwrap_err();
        let diagnostic = conversation.record_rejection(0, reject);
        assert_eq!(diagnostic["stage"], "script_continuation");
        assert_eq!(diagnostic["response"], 11);
        assert_eq!(diagnostic["destination"], -2);
        assert_eq!(diagnostic["effect"], "gv3 90, qu1010 2, fp");
        assert_eq!(diagnostic["script_fault"]["statement"], 3);
        assert_eq!(diagnostic["script_fault"]["opcode"], 23);
        assert_eq!(scripts, before); // Includes the RNG stream and staged global 8.
        assert_eq!(diagnostic["writes_committed"], false);
        assert!(
            conversation
                .response_feedback
                .as_ref()
                .unwrap()
                .contains("unresolved script action 23")
        );
        assert_eq!(conversation.turn.line, 10);
        assert_eq!(scripts.read(local, Slot::GlobalVariable(3)), Some(0));
        assert_eq!(scripts.read(local, Slot::Quest(1010)), Some(1));
        assert!(
            conversation
                .choose(
                    &mut vfs,
                    Selection::Response(1),
                    &context.stats,
                    &mut scripts,
                    |_, _| Ok(()),
                    12
                )
                .unwrap()
        );
        assert_eq!(conversation.turn.line, 20);
        assert!(conversation.turn.speech_id.is_none() && conversation.turn.voice.is_none());
        assert_eq!(
            scripts
                .interaction
                .as_ref()
                .unwrap()
                .operations
                .iter()
                .filter(|op| **op == super::super::script::Transfer::Fate)
                .count(),
            1
        );
        assert!(conversation.response_feedback.is_none());
        assert_eq!(scripts.read(local, Slot::Quest(1010)), Some(2));
        assert_eq!(conversation.turn.responses[0].id, Some(21));
        assert!(
            !conversation
                .choose(
                    &mut vfs,
                    Selection::Response(0),
                    &context.stats,
                    &mut scripts,
                    |_, _| Ok(()),
                    12
                )
                .unwrap()
        );
        assert_eq!(scripts.read(local, Slot::LocalFlag(2)), Some(0));
        assert_eq!(scripts.read(local, Slot::Counter(1)), Some(1));
        assert!(scripts.global_flag(9));
        assert_eq!(scripts.speeches.len(), 1); // No speech for the absent line 29.
        assert_eq!(scripts.speeches.last().unwrap().line, 30);
        drop(vfs);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn supported_conditions_combine_and_unknowns_fail_closed() {
        let stats = Character::default().statistics(&Rules::default(), None, 0, [0; 5], false);
        let attachment = Attachment {
            owner: "fixture".into(),
            event: super::super::script::Event::Dialogue,
            script: 1,
            initial: Default::default(),
        };
        let mut scripts = State::default();
        let state = Conditions {
            reaction: Some(60),
            ..Conditions::default()
        };
        let check =
            |text, scripts: &State| conditions(text, &stats, 5, &state, scripts, &attachment);
        assert_eq!(check("ch8, pe -9 ra1 $$5 re-61", &scripts), (true, vec![]));
        assert_eq!(check("ch9, pe -9, $$5", &scripts), (false, vec![]));
        assert_eq!(check("ar-5", &scripts), (true, vec![]));
        scripts.marked_areas.insert(5);
        assert_eq!(check("ar5, ar-6", &scripts), (true, vec![]));
        assert_eq!(check("ar-5", &scripts), (false, vec![]));
        assert_eq!(check("ch8, -4, $$5", &scripts), (true, vec![]));
        assert_eq!(check("rp-1049", &scripts), (true, vec![]));
        scripts.set_reputation(1049, true);
        assert_eq!(check("rp1049, rp-1050", &scripts), (true, vec![]));
        assert_eq!(check("rp-1049", &scripts), (false, vec![]));
        assert_eq!(check("ch8gf2010 0, qu1020 2", &scripts), (false, vec![]));
        let writes = effects("GF2010 1, lf3 0, lf3 1, gv4 -5, lc2 3").unwrap();
        for effect in writes {
            let Effect::Write(slot, value) = effect else {
                panic!()
            };
            scripts.write(&attachment, slot, value).unwrap();
        }
        assert_eq!(
            check("gf2010 1 lf3 1 gv4 -5 lc2 3", &scripts),
            (true, vec![])
        );
        assert!(effects("gf2010 0, qu1020 2, lf3 0").is_some());
        assert!(effects("gf2010 0, qu1020 7, lf3 0").is_none());
        assert_eq!(
            check("qa1020 7", &scripts),
            (false, vec!["qa1020 7".into()])
        );
        assert!(effects("gv2000 -5").is_none());
    }
}
