//! Decode reversible effect operations from original equipment attachments.
use super::*;
use crate::content::{character, load_mes};

fn unconditional(code: &[Statement], pc: usize, opcode: u32) -> Option<&Operation> {
    let row = code.get(pc)?;
    (row.condition.opcode == 0 && row.action.opcode == opcode && row.otherwise.opcode == 0)
        .then_some(&row.action)
}

fn var(op: &Operation, idx: usize, kind: u8, value: i32) -> bool {
    op.types[idx] == kind && op.values[idx] == value
}

impl WieldEffect {
    // Paired jumps select the equip and removal entries. Each saved attachment
    // counter drives one loop, which may change several effects per copy.
    fn counter_loops(
        code: &[Statement],
        start: usize,
        removal: usize,
        visual: &mut Option<i32>,
        flag: &mut Option<i32>,
    ) -> Option<Vec<(i32, WieldScaling)>> {
        let action = |pc, opcode| unconditional(code, pc, opcode);
        let jumps =
            |pc, target: usize| action(pc, 3).and_then(|op| op.literal(0)) == Some(target as i32);
        if removal != start + 1 || action(start, 3)?.literal(0)? != (start + 2) as i32 {
            return None;
        }
        let remove_at = usize::try_from(action(removal, 3)?.literal(0)?).ok()?;
        let mut pc = start + 2;
        let mut strengths = [0; 4];
        for (index, strength) in strengths.iter_mut().enumerate() {
            let set = action(pc, 10)?;
            if !var(set, 0, 2, 6 + index as i32) {
                return None;
            }
            *strength = set.literal(1).filter(|n| (0..=255).contains(n))?;
            pc += 1;
        }
        if let Some(eye) = Self::identified_appearance(code, pc) {
            *visual = Some(eye);
            pc += 2;
        }
        for i in 0..4 {
            let scale = action(pc, 91)?;
            if !var(scale, 0, 2, 6 + i)
                || scale.focus(1) != 1
                || scale.focus(2) != 0
                || !var(scale, 3, 0, i)
            {
                return None;
            }
            pc += 1;
        }
        let mut modifiers = Vec::new();
        let mut read_loops = |mut pc, adding| {
            let mut ids = Vec::new();
            for (counter, strength) in strengths.into_iter().enumerate() {
                let copy = action(pc, 10)?;
                if !var(copy, 0, 2, 0) || !var(copy, 1, 0, counter as i32) {
                    return None;
                }
                let check = pc + 1;
                let test = code.get(check)?;
                if test.condition.opcode != 4
                    || !var(&test.condition, 0, 2, 0)
                    || test.condition.literal(1) != Some(0)
                    || test.otherwise.opcode != 0
                {
                    return None;
                }
                pc += 2;
                // A flag comparison may skip the entire effect group, but must
                // still reach this counter's decrement on both paths.
                let guard = code.get(pc)?;
                let branch = if guard.condition.opcode == 4 {
                    let Operand::State(Slot::GlobalFlag(index)) = guard.condition.operand(0)?
                    else {
                        return None;
                    };
                    if !(0..GLOBAL_FLAGS).contains(&index)
                        || *flag.get_or_insert(index) != index
                        || guard.action.opcode != 0
                        || guard.otherwise.opcode != 3
                    {
                        return None;
                    }
                    pc += 1;
                    Some(match guard.condition.literal(1)? {
                        0 => false,
                        1 => true,
                        _ => return None,
                    })
                } else {
                    None
                };
                while let Some(op) = action(pc, if adding { 77 } else { 78 }) {
                    if op.focus(0) != 0 || (adding && op.literal(2) != Some(5)) {
                        return None;
                    }
                    let id = op.literal(1)?;
                    ids.push((counter, branch, id));
                    if adding {
                        let scaling = branch.map_or(WieldScaling::PowerRatio(strength), |value| {
                            WieldScaling::PowerRatioWhen(value, strength)
                        });
                        modifiers.push((id, scaling));
                    }
                    pc += 1;
                }
                let dec = action(pc, 12)?;
                if branch.is_some() && guard.otherwise.literal(0) != Some(pc as i32)
                    || !var(dec, 0, 2, 0)
                    || !var(dec, 1, 2, 0)
                    || dec.literal(2) != Some(1)
                    || !jumps(pc + 1, check)
                {
                    return None;
                }
                pc += 2;
                if counter + 1 == strengths.len() {
                    if test.action.opcode != 2 {
                        return None;
                    }
                } else if test.action.opcode != 3 || test.action.literal(0) != Some(pc as i32) {
                    return None;
                }
            }
            // CE removes one copy by effect ID. Order within the same
            // counter and branch is immaterial, multiplicity is not.
            ids.sort_unstable();
            Some((pc, ids))
        };
        let (end, added) = read_loops(pc, true)?;
        let (last, removed) = read_loops(remove_at, false)?;
        (end == remove_at && last == code.len() && added == removed).then_some(modifiers)
    }

    // GET_STAT reads the wearer's alignment into temp[1]. Nonnegative
    // alignment returns immediately. Otherwise the script negates it, divides
    // twice into counter 1 and assigns the effect ID to counter 2.
    fn alignment_setup(code: &[Statement]) -> Option<(i32, i32)> {
        let get = unconditional(code, 2, 33)?;
        let test = code.get(3)?;
        let first = unconditional(code, 4, 14)?;
        let second = unconditional(code, 5, 14)?;
        let assign = unconditional(code, 6, 10)?;
        if unconditional(code, 0, 3)?.literal(0)? != 2
            || get.literal(0)? != 19
            || get.focus(1) != 0
            || !var(get, 2, 2, 1)
            || test.condition.opcode != 5
            || test.condition.literal(0)? != 0
            || !var(&test.condition, 1, 2, 1)
            || test.action.opcode != 2
            || test.otherwise.opcode != 12
            || !var(&test.otherwise, 0, 2, 1)
            || test.otherwise.literal(1)? != 0
            || !var(&test.otherwise, 2, 2, 1)
            || !var(first, 0, 0, 1)
            || !var(first, 1, 2, 1)
            || !var(second, 0, 0, 1)
            || !var(second, 1, 0, 1)
            || !var(assign, 0, 0, 2)
        {
            return None;
        }
        // Positive integer divisions compose only if the intermediate
        // quotient fits the attachment's byte counter for every alignment.
        let a = first.literal(2).filter(|&n| n > 0 && 1000 / n <= 255)?;
        let b = second.literal(2).filter(|&n| n > 0)?;
        let id = assign.literal(1).filter(|n| (0..=255).contains(n))?;
        Some((id, a.checked_mul(b)?))
    }

    fn identified_appearance(code: &[Statement], pc: usize) -> Option<i32> {
        let skip = code.get(pc)?;
        let show = code.get(pc + 1)?;
        (skip.condition.opcode == 50
            && skip.action.opcode == 3
            && skip.otherwise.opcode == 0
            && skip.action.literal(0) == Some((pc + 2) as i32)
            && show.condition.opcode == 47
            && show.condition.focus(0) == 1
            && show.action.opcode == 120
            && show.action.focus(1) == 0
            && show.otherwise.opcode == 0)
            .then(|| show.action.literal(0))?
    }

    pub fn load(vfs: &mut Vfs, attachments: [(i32, Local); 2]) -> Result<Self, String> {
        let [(on, initial), (off, off_initial)] = attachments;
        let wear = Script::load(vfs, on)?;
        let unwear = Script::load(vfs, off)?;
        let unsupported = || {
            format!(
                "Unsupported wield behavior: {} ({}) / {} ({})",
                wear.source.virtual_path, wear.source, unwear.source.virtual_path, unwear.source
            )
        };
        let mut identified_visual = None;
        let mut remove_entry = None;
        let mut decode = || {
            wear.code.check_flags().ok()?;
            unwear.code.check_flags().ok()?;
            let op = |s: &Statement, condition: u32, action: u32| {
                s.condition.opcode == condition && s.action.opcode == action
            };
            let local_value = |op: &Operation, idx, locals: Local| match op.operand(idx)? {
                Operand::Literal(v) => Some(v),
                Operand::State(Slot::Counter(i)) => locals.counter(i),
                _ => None,
            };
            let val = |op: &Operation, idx| local_value(op, idx, initial);
            let copy =
                |s: &Statement| op(s, 0, 10) && var(&s.action, 0, 2, 0) && var(&s.action, 1, 0, 0);
            let dec = |s: &Statement| {
                op(s, 0, 12)
                    && var(&s.action, 0, 2, 0)
                    && var(&s.action, 1, 2, 0)
                    && s.action.literal(2) == Some(1)
            };
            let pair = |add: &Operation, remove: &Operation, locals| {
                let id = val(add, 1)?;
                (add.opcode == 77
                    && add.focus(0) == 0
                    && add.literal(2) == Some(5)
                    && remove.opcode == 78
                    && remove.focus(0) == 0
                    && local_value(remove, 1, locals) == Some(id))
                .then_some(id)
            };
            let paired_effect = |add: &Statement, remove: &Statement| {
                (add.condition.opcode == 0 && remove.condition.opcode == 0)
                    .then(|| pair(&add.action, &remove.action, initial))?
            };
            let mut rows = wear.code.statements.as_slice();
            let mut off_rows = unwear.code.statements.as_slice();
            let mut modifiers = Vec::new();
            // Some pairs have an unconditional effect preceding either a return or
            // the usual power-scaled loop. Each attachment has its own counters.
            while let ([add, rest @ ..], [remove, tail @ ..]) = (rows, off_rows) {
                if add.condition.opcode != 0
                    || remove.condition.opcode != 0
                    || add.otherwise.opcode != 0
                    || remove.otherwise.opcode != 0
                {
                    break;
                }
                let Some(id) = pair(&add.action, &remove.action, off_initial) else {
                    break;
                };
                modifiers.push((id, WieldScaling::Fixed(1)));
                rows = rest;
                off_rows = tail;
            }
            let returns =
                |rows: &[Statement]| matches!(rows, [r] if op(r, 0, 2) && r.otherwise.opcode == 0);
            if returns(rows) && returns(off_rows) {
                return Some((modifiers, None));
            }
            if let ([get, test, add, end], [remove, ret]) = (rows, off_rows)
                && modifiers.is_empty()
                && op(get, 0, 33)
                && get.action.literal(0) == Some(27)
                && get.action.focus(1) == 0
                && var(&get.action, 2, 2, 0)
                && op(test, 4, 0)
                && var(&test.condition, 0, 2, 0)
                && test.otherwise.opcode == 3
                && test.otherwise.literal(0) == Some(3)
                && op(add, 0, 77)
                && op(remove, 0, 78)
                && op(end, 0, 2)
                && op(ret, 0, 2)
                && [get, add, end, remove, ret]
                    .iter()
                    .all(|r| r.otherwise.opcode == 0)
            {
                let effect = pair(&add.action, &remove.action, off_initial)?;
                modifiers.push((effect, WieldScaling::When(true)));
                return Some((
                    modifiers,
                    Some(WieldCondition::RaceEquals(test.condition.literal(1)?)),
                ));
            }
            let [call, ret] = off_rows else { return None };
            if !op(call, 0, 81)
                || call.action.focus(0) != 1
                || call.action.focus(3) != 0
                || call.action.literal(1) != Some(24)
                || !op(ret, 0, 2)
                || unwear
                    .code
                    .statements
                    .iter()
                    .any(|s| s.otherwise.opcode != 0)
            {
                return None;
            }
            let start = wear.code.statements.len() - rows.len();
            let mut removal = call.action.literal(2)?;
            let mut alignment = None;
            if start == 0 && rows.len() == 18 && op(&rows[0], 0, 3) && op(&rows[2], 0, 33) {
                if removal != 1 || initial.counter(0)? != 0 {
                    return None;
                }
                alignment = Some(Self::alignment_setup(rows)?);
                remove_entry = Some(removal);
                removal = unconditional(rows, 1, 3)?.literal(0)?;
                rows = &rows[7..];
            } else if rows.first().is_some_and(|s| op(s, 0, 3)) {
                let mut flag = None;
                modifiers.extend(Self::counter_loops(
                    &wear.code.statements,
                    start,
                    usize::try_from(removal).ok()?,
                    &mut identified_visual,
                    &mut flag,
                )?);
                if start == 0 {
                    remove_entry = call.action.literal(2);
                }
                return Some((
                    modifiers,
                    flag.map(|index| WieldCondition::GlobalFlag {
                        index,
                        value: false,
                    }),
                ));
            }
            if let Some(eye) = Self::identified_appearance(&wear.code.statements, start) {
                identified_visual = Some(eye);
                rows = &rows[2..];
            }
            // A stat-dependent pair records its choice in a WieldOn local flag.
            // WieldOff calls back into that attachment to remove the selected effect.
            if let [get, test, stop, add, set, end, remove, clear, done] = rows {
                let stat = get.action.literal(0)?;
                let flag = set.action.literal(0)?;
                if !modifiers.is_empty()
                    || !(0..8).contains(&stat)
                    || !(0..32).contains(&flag)
                    || !op(get, 0, 33)
                    || get.action.focus(1) != 0
                    || !var(&get.action, 2, 2, 0)
                    || !op(test, 5, 3)
                    || !var(&test.condition, 0, 2, 0)
                    || test.action.literal(0) != Some(3)
                    || !op(stop, 0, 2)
                    || !op(add, 0, 77)
                    || !op(set, 0, 8)
                    || !op(end, 0, 2)
                    || !op(remove, 3, 78)
                    || remove.condition.literal(0) != Some(flag)
                    || !op(clear, 0, 9)
                    || clear.action.literal(0) != Some(flag)
                    || !op(done, 0, 2)
                    || [get, stop, add, set, end, clear, done]
                        .iter()
                        .any(|r| r.otherwise.opcode != 0)
                    || call.action.literal(2) != Some(6)
                {
                    return None;
                }
                let yes = pair(&add.action, &remove.action, initial)?;
                let no = pair(&test.otherwise, &remove.otherwise, initial)?;
                modifiers.extend([
                    (yes, WieldScaling::When(true)),
                    (no, WieldScaling::When(false)),
                ]);
                return Some((
                    modifiers,
                    Some(WieldCondition::AttributeAtMost(
                        stat as usize,
                        test.condition.literal(1)?,
                    )),
                ));
            }
            if let [save, add, decrement, stop, restore, remove, reduce, end] = rows {
                // Copy the attachment counter, apply once, then repeat while temp[0] > 0.
                // WieldOff calls the matching remove loop in the WieldOn script.
                let until_zero = |s: &Statement, again| {
                    op(s, 5, 2)
                        && var(&s.condition, 0, 2, 0)
                        && s.condition.literal(1) == Some(0)
                        && s.otherwise.opcode == 3
                        && s.otherwise.literal(0) == Some(again)
                };
                let id = paired_effect(add, remove)?;
                if rows.len() == wear.code.statements.len()
                    && call.action.literal(2) == Some(4)
                    && [save, add, decrement, restore, remove, reduce]
                        .iter()
                        .all(|s| s.otherwise.opcode == 0)
                    && copy(save)
                    && copy(restore)
                    && dec(decrement)
                    && dec(reduce)
                    && until_zero(stop, 1)
                    && until_zero(end, 5)
                {
                    modifiers.push((id, WieldScaling::Fixed(initial.counter(0)?.max(1))));
                    return Some((modifiers, None));
                }
                return None;
            }
            let [
                scale,
                save,
                done,
                body @ ..,
                decrement,
                jump,
                restore,
                empty,
                remove,
                reduce,
                again,
            ] = rows
            else {
                return None;
            };
            // Some scripts put ADD_EFFECT in the nonzero arm of the
            // termination test instead of the next statement.
            let (add, inline) = match body {
                [] => (&done.otherwise, true),
                [add] if add.condition.opcode == 0 => (&add.action, false),
                _ => return None,
            };
            if remove.condition.opcode != 0
                || rows
                    .iter()
                    .enumerate()
                    .any(|(i, s)| !(inline && i == 2) && s.otherwise.opcode != 0)
            {
                return None;
            }
            let stop = |s: &Statement| {
                op(s, 4, 2) && var(&s.condition, 0, 2, 0) && s.condition.literal(1) == Some(0)
            };
            let branch = |s: &Statement, to| op(s, 0, 3) && s.action.literal(0) == Some(to);
            let offset = i32::try_from(wear.code.statements.len() - rows.len()).ok()?;
            let remove_at = offset + 6 - i32::from(inline);
            if !copy(save)
                || !copy(restore)
                || !stop(done)
                || !stop(empty)
                || !dec(decrement)
                || !dec(reduce)
                || !branch(jump, offset + 2)
                || !branch(again, remove_at + 1)
                || removal != remove_at
            {
                return None;
            }
            let power = op(scale, 0, 91)
                && scale.action.focus(1) == 1
                && scale.action.focus(2) == 0
                && var(&scale.action, 3, 0, 0);
            if let Some((id, divisor)) = alignment {
                // The equip path writes counter 2. Removal must use that
                // stored ID and the same scaled copy count in counter 0.
                if !power
                    || !var(&scale.action, 0, 0, 1)
                    || add.opcode != 77
                    || add.focus(0) != 0
                    || !var(add, 1, 0, 2)
                    || add.literal(2) != Some(5)
                    || remove.action.opcode != 78
                    || remove.action.focus(0) != 0
                    || !var(&remove.action, 1, 0, 2)
                {
                    return None;
                }
                modifiers.push((id, WieldScaling::NegativeAlignment { divisor }));
            } else {
                let id = pair(add, &remove.action, initial)?;
                let strength = || val(&scale.action, 0).filter(|n| (0..=255).contains(n));
                let scaling = if power {
                    WieldScaling::PowerRatio(strength()?)
                } else if op(scale, 0, 80)
                    && scale.action.focus(1) == 1
                    && scale.action.focus(2) == 0
                    && scale.action.focus(3) == 0
                    && var(&scale.action, 4, 0, 0)
                {
                    WieldScaling::MagicTech(strength()?)
                } else if op(scale, 0, 0) {
                    WieldScaling::Fixed(initial.counter(0)?)
                } else {
                    return None;
                };
                modifiers.push((id, scaling));
            }
            Some((modifiers, None))
        };
        let (decoded, condition) = decode().ok_or_else(unsupported)?;
        let effects = load_mes(vfs, "rules/effect.mes").map_err(|e| e.to_string())?;
        let mut modifiers = Vec::new();
        for (id, scaling) in decoded {
            let text = effects
                .mes
                .get(id)
                .ok_or_else(|| format!("Missing equipment effect {id}"))?;
            let adjustment = Arc::new(character::Adjustments::parse(text)?);
            modifiers.push(WieldModifier {
                id,
                scaling,
                adjustment,
            });
        }
        Ok(Self {
            modifiers,
            condition,
            identified_visual,
            remove_entry,
            applied: Default::default(),
            sources: [wear.source, unwear.source],
        })
    }

    pub fn uses_alignment(&self) -> bool {
        self.modifiers
            .iter()
            .any(|m| matches!(m.scaling, WieldScaling::NegativeAlignment { .. }))
    }

    pub fn active_modifiers(
        &self,
        item: &crate::sector::objects::ItemStats,
    ) -> impl Iterator<Item = (&WieldModifier, usize)> {
        let applied = self.applied.get();
        self.modifiers.iter().filter_map(move |modifier| {
            let input = applied?;
            let count = modifier.scaling.count(item, input);
            (count > 0).then_some((modifier, count))
        })
    }

    pub fn extend_worn(
        &self,
        item: &crate::sector::objects::ItemStats,
        rules: &mut character::Rules,
    ) {
        for (modifier, count) in self.active_modifiers(item) {
            rules
                .worn
                .extend(std::iter::repeat_n(modifier.adjustment.clone(), count));
        }
    }
}
impl WieldScaling {
    fn count(&self, stats: &crate::sector::objects::ItemStats, input: AppliedWield) -> usize {
        let strength = match *self {
            Self::Fixed(n) => return n as usize,
            Self::When(branch) => return usize::from(Some(branch) == input.branch),
            Self::PowerRatioWhen(branch, _) if Some(branch) != input.branch => return 0,
            Self::PowerRatio(n) | Self::PowerRatioWhen(_, n) => n,
            Self::NegativeAlignment { divisor } => {
                (-input.alignment.unwrap_or_default()).max(0) / divisor
            }
            Self::MagicTech(n) => {
                let ratio = 100 - stats.opposition(input.aptitude, input.aptitude);
                return (n * ratio / 100) as usize;
            }
        };
        ((strength * stats.power_ratio(input.aptitude) + 50) / 100) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::{script::tests::original_rows, tests::Fixture};
    use crate::sector::objects::ItemStats;

    #[test]
    fn alignment_wield_requires_balanced_counters_and_scales_after_division() {
        // Synthetic SCRs use a different effect and divisors from the installed pair.
        let files = Fixture::new();
        let mut wear = original_rows(18, &[]);
        let mut off = original_rows(2, &[]);
        let write = |bytes: &mut [u8], row: usize, arm: usize, opcode: u32, args: &[(u8, i32)]| {
            let at = 64 + row * 132 + arm * 44;
            bytes[at..at + 4].copy_from_slice(&opcode.to_le_bytes());
            for (i, (kind, value)) in args.iter().enumerate() {
                bytes[at + 4 + i] = *kind;
                let offset = at + 12 + i * 4;
                bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            }
        };
        let lit = |n| (3, n);
        let temp = |n| (2, n);
        let counter = |n| (0, n);
        let wearer = (0, 0);
        let item = (1, 0);
        write(&mut off, 0, 1, 81, &[item, lit(24), lit(1), wearer]);
        write(&mut off, 1, 1, 2, &[]);
        write(&mut wear, 0, 1, 3, &[lit(2)]);
        write(&mut wear, 1, 1, 3, &[lit(13)]);
        write(&mut wear, 2, 1, 33, &[lit(19), wearer, temp(1)]);
        write(&mut wear, 3, 0, 5, &[lit(0), temp(1)]);
        write(&mut wear, 3, 1, 2, &[]);
        write(&mut wear, 3, 2, 12, &[temp(1), lit(0), temp(1)]);
        write(&mut wear, 4, 1, 14, &[counter(1), temp(1), lit(10)]);
        write(&mut wear, 5, 1, 14, &[counter(1), counter(1), lit(3)]);
        write(&mut wear, 6, 1, 10, &[counter(2), lit(42)]);
        write(&mut wear, 7, 1, 91, &[counter(1), item, wearer, counter(0)]);
        for pc in [8, 13] {
            write(&mut wear, pc, 1, 10, &[temp(0), counter(0)]);
            write(&mut wear, pc + 1, 0, 4, &[temp(0), lit(0)]);
            write(&mut wear, pc + 1, 1, 2, &[]);
            write(&mut wear, pc + 3, 1, 12, &[temp(0), temp(0), lit(1)]);
            write(&mut wear, pc + 4, 1, 3, &[lit(pc as i32 + 1)]);
        }
        write(&mut wear, 10, 1, 77, &[wearer, counter(2), lit(5)]);
        write(&mut wear, 15, 1, 78, &[wearer, counter(2)]);
        files.write("scr/00002off.scr", &off);
        files.write("rules/effect.mes", b"{42}{ac +1}");
        let decode = |rows: &[u8]| {
            files.write("scr/00001on.scr", rows);
            let mut vfs = Vfs::new(crate::vfs::Policy::Ordered);
            vfs.mount_directory(&files.0).unwrap();
            WieldEffect::load(&mut vfs, [(1, Local::default()), (2, Local::default())])
        };
        let program = decode(&wear).unwrap();
        assert_eq!(program.remove_entry, Some(1));
        let stats = ItemStats {
            complexity: Some(40),
            ..Default::default()
        };
        for (alignment, aptitude, expected) in [
            (0, 100, 0),
            (200, 100, 0),
            (-29, 100, 0),
            (-90, 0, 2),
            (-90, -40, 0),
            (-1000, 100, 33),
        ] {
            program.applied.set(Some(AppliedWield {
                alignment: Some(alignment),
                aptitude,
                branch: None,
                rewield: [0; 2],
            }));
            let count = program
                .active_modifiers(&stats)
                .map(|(_, n)| n)
                .sum::<usize>();
            assert_eq!(count, expected);
        }
        for (pc, opcode, args) in [
            (1, 3, &[lit(14)][..]),
            (4, 14, &[counter(1), temp(1), lit(1)]),
            (5, 14, &[counter(1), counter(1), lit(0)]),
            (15, 78, &[wearer, counter(1)]),
        ] {
            let mut bad = wear.clone();
            write(&mut bad, pc, 1, opcode, args);
            assert!(decode(&bad).is_err(), "accepted invalid statement {pc}");
        }
    }
}
