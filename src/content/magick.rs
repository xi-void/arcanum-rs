//! Original college spell programs. A malformed or unsupported component disables that
//! program alone and retains its MES entry number for runtime diagnostics.
pub(crate) use crate::content::vitals::Channel;
use crate::mes::Mes;
use serde::Serialize;

const OSF_ENTANGLED: u32 = 0x0100_0000;

/// CE anim.c sub_425BF0 gates path creation, independently of action eligibility.
pub(super) fn prevents_movement(spell_flags: u32) -> bool {
    spell_flags & OSF_ENTANGLED != 0
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) enum Phase {
    Begin,
    Maintain,
    End,
    Callback,
    EndCallback,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Component {
    pub phase: Phase,
    pub targets: Vec<String>,
    pub apply: Vec<String>,
    pub palette: Option<u8>,
    pub spell_flags: u32,
    pub operation: Operation,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) enum Operation {
    Eye {
        index: i32,
        add: bool,
        play: Vec<String>,
    },
    Effect {
        id: i32,
        add: bool,
        count: i32,
        scaled: i32,
    },
    Flag {
        field: Field,
        mask: u32,
        on: bool,
    },
    Vital {
        heal: bool,
        channel: Channel,
        min: i32,
        max: i32,
        flags: Vec<String>,
    },
    Form(i32),
    Summon {
        prototype: u32,
        list: Option<usize>,
    },
    Destroy,
    Dispel,
    Identify,
    Move(String),
    Goal(String),
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub(crate) enum Field {
    Object,
    Spell,
    Critter,
    Npc,
    Portal,
    Container,
    Item,
}

/// The UI can describe a learned spell even when an effect opcode is unsupported.
/// Keep the authored interval in seconds here. The simulation runs at 8 ticks/s.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Costs {
    pub cast: i32,
    pub maintain: Option<(i32, u64)>,
}

impl Costs {
    pub fn decode(mes: &Mes, base: i32) -> Result<Self, String> {
        let mut costs = Self::default();
        for line in (1..5).filter_map(|offset| mes.get(base + offset)) {
            for (key, value) in clauses(&line.to_ascii_lowercase()) {
                match key {
                    "cost" => {
                        costs.cast = num::<u32>(value)?.try_into().map_err(|_| "cost overflow")?
                    }
                    "maintain" => {
                        let (cost, period) = pair(value)?;
                        let cost = num(cost)?;
                        let period = num::<u64>(period)?;
                        if cost < 0 || period == 0 || period > u64::MAX / 8 {
                            return Err("invalid upkeep".into());
                        }
                        costs.maintain = Some((cost, period));
                    }
                    _ => {}
                }
            }
        }
        Ok(costs)
    }

    // CE spell_cast_cost and spell_maintain_cost. The UI shows the preflight
    // cost, before Begin rounding, mana stores and target-dependent resistance.
    pub fn for_caster(self, race: i32, mastered: bool) -> Self {
        let factor = if mastered { 2 } else { 1 };
        Self {
            cast: racial_cost(self.cast, race) / factor,
            maintain: self
                .maintain
                .map(|(cost, seconds)| (racial_cost(cost, race), seconds * factor as u64)),
        }
    }
}

pub(crate) fn racial_cost(cost: i32, race: i32) -> i32 {
    if race == 1 {
        cost.saturating_mul(2)
    } else {
        cost
    }
}

#[derive(Default, Clone, Debug, Serialize)]
pub(crate) struct Program {
    pub technological: bool,
    pub aggressive: bool,
    pub ai: std::collections::BTreeMap<String, i32>,
    pub cost: i32,
    pub skip_begin_cost: bool,
    pub range: u32,
    pub targets: Vec<String>,
    pub radius: u32,
    pub maintain: Option<(i32, u64)>,
    pub duration: Option<u64>,
    pub triggers: Option<u32>,
    pub save: Option<(usize, i32)>,
    pub no_stack: bool,
    pub no_reflect: bool,
    pub no_resist: bool,
    pub item_used: bool,
    pub maintain_targets: Vec<String>,
    pub disallowed_caster: u32,
    pub disallowed_target: u32,
    pub disallowed_critter: u32,
    pub cancels: u32,
    pub missile: Option<i32>,
    pub components: Vec<Component>,
}

fn words(s: &str) -> Vec<String> {
    s.split('|').map(|s| s.trim().to_owned()).collect()
}
fn clauses(s: &str) -> impl Iterator<Item = (&str, &str)> {
    s.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.split_once(':')
                .map(|(k, v)| (k.trim(), v.trim()))
                .unwrap_or((s, ""))
        })
}
fn num<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| format!("invalid number {s:?}"))
}
fn pair(s: &str) -> Result<(&str, &str), String> {
    s.strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .and_then(|s| s.split_once('@'))
        .map(|(a, b)| (a.trim(), b.trim()))
        .ok_or_else(|| format!("invalid pair {s}"))
}

pub(crate) fn flag(s: &str) -> Result<(Field, u32), String> {
    use Field::*;
    Ok(match s {
        "of_dontdraw" => (Object, 0x00000100),
        "osf_invisible" => (Spell, 0x00000001),
        "osf_body_of_air" => (Spell, 0x00000004),
        "osf_body_of_earth" => (Spell, 0x00000008),
        "osf_body_of_fire" => (Spell, 0x00000010),
        "osf_body_of_water" => (Spell, 0x00000020),
        "osf_detecting_alignment" => (Spell, 0x00000080),
        "osf_detecting_traps" => (Spell, 0x00000100),
        "osf_detecting_invisible" => (Spell, 0x00000200),
        "osf_shielded" => (Spell, 0x00000400),
        "osf_anti_magic_shell" => (Spell, 0x00000800),
        "osf_bonds_of_magic" => (Spell, 0x00001000),
        "osf_full_reflection" => (Spell, 0x00002000),
        "osf_illusion" => (Spell, 0x00008000),
        "osf_stoned" => (Spell, 0x00010000),
        "osf_polymorphed" => (Spell, 0x00020000),
        "osf_shrunk" => (Spell, 0x00080000),
        "osf_water_walking" => (Spell, 0x00200000),
        "osf_charmed" => (Spell, 0x00800000),
        "osf_entangled" => (Spell, OSF_ENTANGLED),
        "osf_spoken_with_dead" => (Spell, 0x02000000),
        "osf_tempus_fugit" => (Spell, 0x04000000),
        "osf_mind_controlled" => (Spell, 0x08000000),
        "osf_drunk" => (Spell, 0x10000000),
        "osf_enshrouded" => (Spell, 0x20000000),
        "osf_familiar" => (Spell, 0x40000000),
        "osf_hardened_hands" => (Spell, 0x80000000),
        "opf_locked" => (Portal, 0x0001),
        "opf_magically_held" => (Portal, 0x0004),
        "ocof_locked" => (Container, 0x0001),
        "oif_identified" => (Item, 0x00000001),
        "ocf_fatigue_limiting" => (Critter, 0x80000000),
        "ocf_undead" => (Critter, 0x00000004),
        "ocf_fleeing" => (Critter, 0x00000010),
        "ocf_paralyzed" => (Critter, 0x00000040),
        "ocf_blinded" => (Critter, 0x00000080),
        "ocf_monster" => (Critter, 0x00008000),
        "onf_kos_override" => (Npc, 0x00000800),
        "onf_familiar" => (Npc, 0x00008000),
        _ => return Err(format!("unknown object flag {s}")),
    })
}
fn mask(s: &str, field: Field) -> Result<u32, String> {
    s.split('|').try_fold(0, |m, s| {
        let (f, b) = flag(s.trim())?;
        if f != field {
            return Err(format!("unexpected {s} field"));
        }
        Ok(m | b)
    })
}
impl Program {
    pub(crate) fn only_restores_fatigue(&self) -> bool {
        let restores = |c: &Component| {
            matches!(&c.operation,
            Operation::Vital { heal: true, channel: Channel::Fatigue, min, flags, .. }
                if *min > 0 && flags.iter().all(|f| f == "scaled"))
        };
        self.duration.is_none()
            && self.components.iter().any(restores)
            && self
                .components
                .iter()
                .all(|c| restores(c) || matches!(c.operation, Operation::Eye { .. }))
    }

    pub(crate) fn remaining_dependencies(&self) -> std::collections::BTreeSet<&'static str> {
        let mut dependencies = std::collections::BTreeSet::new();
        for c in &self.components {
            if let Operation::Flag {
                field: Field::Critter,
                mask: 0x80,
                on: true,
            } = c.operation
            {
                dependencies.insert("sleep_and_noise");
            }
        }
        dependencies
    }
    pub(crate) fn restores_summoned_art(&self) -> bool {
        self.components.iter().any(|c| {
            c.phase == Phase::Begin
                && c.apply.iter().any(|a| a == "tgt_summoned")
                && matches!(c.operation, Operation::Form(-1))
        })
    }
    pub fn decode(mes: &Mes, id: i32) -> Result<Self, String> {
        let base = (if id < 140 { 1000 } else { 3000 }) + 50 * id;
        Self::decode_with_costs(mes, id, Costs::decode(mes, base)?)
    }

    pub fn decode_with_costs(mes: &Mes, id: i32, costs: Costs) -> Result<Self, String> {
        let base = (if id < 140 { 1000 } else { 3000 }) + 50 * id;
        let mut p = Self {
            cost: costs.cast,
            maintain: costs.maintain.map(|(cost, seconds)| (cost, seconds * 8)),
            range: 99,
            technological: id >= 140,
            ..Self::default()
        };
        let header = mes
            .get(base)
            .ok_or_else(|| format!("missing spell entry {base}"))?
            .to_ascii_lowercase();
        for (k, v) in clauses(&header) {
            match k {
                "aoe" => p.targets = words(v),
                "[begin]aoe" => p.targets = words(v),
                "radius" | "[begin]radius" => p.radius = num(v)?,
                "[end]aoe" | "[callback]aoe" | "[endcallback]aoe" => (),
                "[maintain]aoe" => p.maintain_targets = words(v),
                _ => return Err(format!("entry {base}: unsupported targeting {k}")),
            }
        }
        for offset in 1..50 {
            let Some(line) = mes.get(base + offset) else {
                continue;
            };
            let line = line.to_ascii_lowercase();
            if offset >= 5 {
                p.components.push(
                    Component::decode(&line)
                        .map_err(|e| format!("entry {}: {e}", base + offset))?,
                );
                continue;
            }
            for (k, v) in clauses(&line) {
                match k {
                    "itemtriggers" if matches!(v, "item_used" | "parent_atks_location") => {
                        p.item_used = v == "item_used";
                    }
                    "cost" | "maintain" => (),
                    "is_tech" => p.technological |= num::<i32>(v)? != 0,
                    "range" => p.range = num(v)?,
                    "duration" => {
                        let (period, stat) = pair(v)?;
                        if stat != "-1" {
                            return Err("stat-dependent duration".into());
                        }
                        p.duration = Some(
                            num::<u64>(period)?
                                .checked_mul(8)
                                .ok_or("duration overflow")?,
                        )
                    }
                    "durationtriggercount" => p.triggers = Some(num(v)?),
                    "resist" => {
                        let (s, n) = pair(v)?;
                        p.save = Some((
                            match s {
                                "stat_strength" => 0,
                                "stat_dexterity" => 1,
                                "stat_constitution" => 2,
                                "stat_willpower" => 6,
                                _ => return Err(format!("unknown resistance {s}")),
                            },
                            num(n)?,
                        ))
                    }
                    "missile" => p.missile = Some(num(v)?),
                    "no_stack" => p.no_stack = num::<u32>(v)? != 0,
                    "disallowed_sf" => p.disallowed_caster = mask(v, Field::Spell)?,
                    "disallowed_tsf" => p.disallowed_target = mask(v, Field::Spell)?,
                    "disallowed_tcf" => p.disallowed_critter = mask(v, Field::Critter)?,
                    "cancels_sf" => p.cancels = mask(v, Field::Spell)?,
                    "info" => p.aggressive = v == "aggressive",
                    "iq" => (),
                    "chargebegincost" => p.skip_begin_cost = num::<i32>(v)? == 0,
                    "no_reflect" => p.no_reflect = num::<u32>(v)? != 0,
                    "no_resist" => p.no_resist = num::<u32>(v)? != 0,
                    k if k.starts_with("ai_") => {
                        let priority = v.parse().or_else(|_| pair(v).and_then(|(n, _)| num(n)))?;
                        p.ai.insert(k.to_owned(), priority);
                    }
                    _ => {
                        return Err(format!(
                            "entry {}: unsupported parameter {k}",
                            base + offset
                        ));
                    }
                }
            }
        }
        if p.components.is_empty() || p.targets.is_empty() {
            return Err(format!("incomplete spell at {base}"));
        }
        Ok(p)
    }
}

impl Component {
    fn decode(line: &str) -> Result<Self, String> {
        let (prefix, opcode) = line.split_once("type:").ok_or("missing component type")?;
        let mut input = clauses(prefix);
        let phase = match input.next().map(|c| c.0) {
            Some("[begin]") => Phase::Begin,
            Some("[end]") => Phase::End,
            Some("[maintain]") => Phase::Maintain,
            Some("[callback]") => Phase::Callback,
            Some("[endcallback]") => Phase::EndCallback,
            _ => return Err("unknown phase".into()),
        };
        let mut targets = vec![];
        let mut apply = vec![];
        let mut spell_flags = 0;
        for (k, v) in input {
            match k {
                "itemtriggers" if matches!(v, "item_used" | "parent_atks_location") => (),
                "aoe" => targets = words(v),
                "apply_aoe" => apply = words(v),
                "aoe_sf" => spell_flags = mask(v, Field::Spell)?,
                _ => return Err(format!("unknown component filter {k}")),
            }
        }
        let mut input = clauses(opcode);
        let (kind, _) = input.next().ok_or("missing opcode")?;
        let args: Vec<_> = input.collect();
        let at = |i| {
            args.get(i)
                .map(|&(s, _)| s)
                .ok_or_else(|| format!("missing {kind} operand"))
        };
        let get = |k| args.iter().find(|(key, _)| *key == k).map(|a| a.1);
        let integer = |k, default| get(k).map(num::<i32>).unwrap_or(Ok(default));
        let add = |i| match at(i)? {
            "add" => Ok(true),
            "remove" => Ok(false),
            s => Err(format!("invalid {kind} operand {s}")),
        };
        let palette = get("palette").map(num::<u8>).transpose()?;
        if palette.is_some_and(|p| p > 3) {
            return Err("invalid actor palette".into());
        }
        let operation = match kind {
            "effect" => Operation::Effect {
                id: num(at(0)?)?,
                add: add(1)?,
                count: integer("count", 1)?,
                scaled: integer("scaled", 0)?,
            },
            "eyecandy" => Operation::Eye {
                index: num(at(0)?)?,
                add: add(1)?,
                play: get("play").map(words).unwrap_or_default(),
            },
            "objflag" => {
                let (field, mask) = flag(at(1)?)?;
                let expected = match field {
                    Field::Spell => "spell_flags",
                    Field::Critter => "critter_flags",
                    Field::Npc => "npc_flags",
                    Field::Container => "container_flags",
                    Field::Portal => "portal_flags",
                    Field::Object => "flags",
                    Field::Item => "item_flags",
                };
                if at(0)?.strip_prefix("obj_f_") != Some(expected) {
                    return Err("incompatible flag field".into());
                }
                Operation::Flag {
                    field,
                    mask,
                    on: match at(2)? {
                        "flag_on" => true,
                        "flag_off" => false,
                        s => return Err(format!("invalid flag action {s}")),
                    },
                }
            }
            "damage" | "heal" => {
                let dmg = get("dmg").unwrap_or("0");
                let (a, b) = dmg.split_once('-').unwrap_or((dmg, dmg));
                let (min, max) = (num(a)?, num(b)?);
                if min < 0 || max < min {
                    return Err("invalid damage range".into());
                }
                Operation::Vital {
                    heal: kind == "heal",
                    channel: match get("dmgtype").unwrap_or("dmg_normal") {
                        "dmg_normal" => Channel::Normal,
                        "dmg_magic" if kind == "heal" => Channel::Fatigue,
                        "dmg_magic" => Channel::Magic,
                        "dmg_fire" => Channel::Fire,
                        "dmg_electrical" => Channel::Electrical,
                        "dmg_poison" => Channel::Poison,
                        "dmg_fatigue" => Channel::Fatigue,
                        s => return Err(format!("unknown damage type {s}")),
                    },
                    min,
                    max,
                    flags: get("dmg_flags").map(words).unwrap_or_default(),
                }
            }
            "trait" if at(0)? == "art_num" => Operation::Form(num(at(1)?)?),
            "summon" => Operation::Summon {
                prototype: num(get("proto").ok_or("missing summon prototype")?)?,
                list: get("list").map(num).transpose()?,
            },
            "destroy" if apply.iter().any(|v| v == "tgt_self") || at(0)? == "summoned object" => {
                Operation::Destroy
            }
            "dispel" => Operation::Dispel,
            "identify" if at(0)? == "if_display_all" => Operation::Identify,
            "movement" => {
                Operation::Move(get("move_location").ok_or("missing destination")?.into())
            }
            "agoal" => Operation::Goal(at(0)?.into()),
            _ => return Err(format!("unsupported component {kind}")),
        };
        Ok(Self {
            phase,
            targets,
            apply,
            palette,
            spell_flags,
            operation,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spell_display_uses_preflight_rounding_and_authored_seconds() {
        let rules = Mes::parse_text("{1000}{AoE: Tgt_Self}\n{1001}{Cost: 5, Maintain: (1 @ 10)}\n{1005}{[Begin], Type: Summon, Proto: 55}").unwrap();
        let costs = Costs::decode(&rules, 1000).unwrap();
        assert_eq!(costs.cast, 5);
        assert_eq!(costs.for_caster(0, true).cast, 2);
        assert_eq!(costs.for_caster(1, false).cast, 10);
        let mastered = costs.for_caster(1, true);
        assert_eq!(mastered.cast, 5);
        assert_eq!(mastered.maintain, Some((2, 20)));
        assert_eq!(Program::decode(&rules, 0).unwrap().maintain, Some((1, 80)));
    }

    #[test]
    fn devices_keep_the_table_range_and_explicit_technology_flag() {
        for (id, flag, expected) in [(0, 0, false), (0, 1, true), (219, 0, true)] {
            let base = if id < 140 { 1000 } else { 3000 + id * 50 };
            let table = Mes::parse_text(&format!(
                "{{{base}}}{{AoE: Tgt_Obj_Radius}}\n{{{}}}{{Is_Tech: {flag}}}\n{{{}}}{{[Begin], Type: Damage, DmgType: Dmg_Fire, Dmg: 3-15}}",
                base + 2, base + 5
            ))
            .unwrap();
            assert_eq!(Program::decode(&table, id).unwrap().technological, expected);
        }
    }

    #[test]
    fn callbacks_and_owner_are_independent_of_spell_number() {
        let table = Mes::parse_text(concat!(
            "{1000}{AoE: Tgt_None, [Begin]AoE: Tgt_Tile_Empty}\n",
            "{1001}{Cost: 7, Maintain: (2 @ 3)}\n",
            "{1005}{[Begin], Type: Summon, Proto: 55}\n",
            "{1006}{[Begin], Apply_AoE: Tgt_Summoned, Type: EyeCandy, 4, Add, Play: Callback}\n",
            "{1007}{[Begin], Apply_AoE: Tgt_Summoned, Type: Trait, art_num, -1}\n",
            "{1008}{[End], Type: EyeCandy, 4, Add, Play: Reverse | End_Callback}\n",
            "{1009}{[EndCallback], AoE: Tgt_Summoned, Type: Destroy, Summoned Object}"
        ))
        .unwrap();
        let p = Program::decode(&table, 0).unwrap();
        assert_eq!(p.targets, ["tgt_tile_empty"]);
        assert_eq!(p.maintain, Some((2, 24)));
        assert!(p.restores_summoned_art());
        assert_eq!(p.components[1].apply, ["tgt_summoned"]);
        assert!(
            matches!(&p.components[3].operation, Operation::Eye { index:4, play, .. } if play == &["reverse", "end_callback"])
        );
        assert_eq!(p.components[4].phase, Phase::EndCallback);
        assert!(matches!(p.components[4].operation, Operation::Destroy));
    }
}
