//! Read and persist health, fatigue, conditions and spell-derived character statistics.
use super::*;
use crate::content::character::PoisonTimer;

impl VitalChanges {
    fn remember_poison_stats(&mut self, s: &CharacterStatistics, maximum: i32, flags: u32) {
        self.poison_stats = Some((s.poison_recovery, maximum, flags));
        self.poison_dr = Some(s.resistance[0]);
        self.poison_vitals = Some(s.poison_vitals);
    }

    pub(super) fn restore_poison_stats(&self, t: &mut Target) {
        t.hp = self.health.unwrap_or(0);
        t.poison = self.poison.unwrap_or(0);
        if t.poison > 0
            && let Some((_, maximum, flags)) = self.poison_stats
        {
            t.maximum = maximum;
            t.critter2 = flags;
            t.resistance[0] = self.poison_dr.unwrap_or(0);
        }
        if let Some(vitals) = self.poison_vitals {
            t.attributes[2] = vitals.constitution;
        }
    }
}

impl Session {
    // Handle events in order even when resting or travelling. Death stops the
    // sequence and an extraordinary CN acquired since the dose can clear it
    // on the first write. Do not apply DR to a sum of several small hits.
    pub(in crate::content::world::inventory) fn advance_poison(
        &mut self,
        t: &mut Target,
        mut timer: PoisonTimer,
        rate: i32,
        now: u64,
    ) -> Option<PoisonTimer> {
        while t.poison > 0 && t.hp < t.maximum {
            let due = timer.due();
            if due > now {
                return Some(timer);
            }
            let mut level = t.poison;
            let damage = timer.advance(&mut level, rate, t.resistance[0], due);
            if level != t.poison {
                self.change_vitals(t, Channel::Poison, level - t.poison);
            }
            if damage > 0 && t.poison > 0 && t.spell & 0x10000 == 0 {
                let change = self.damage_vital(t, Channel::Normal, damage);
                self.note_death(t, change, None);
            }
        }
        None
    }
}

impl InteractiveWorld {
    pub(in crate::content::world::inventory) fn tick_actor_poison(&mut self, now: u64) -> bool {
        let due: Vec<_> = self
            .cache
            .inventory
            .magick
            .actors
            .iter()
            .filter(|(_, d)| d.poison_timer.is_some_and(|t| t.due() <= now))
            .filter_map(|(key, _)| parse_id(key).ok())
            .collect();
        for &id in &due {
            // Re-read equipment and active effects when resident. Keep the
            // saved recovery rate and vitals usable across sector eviction.
            let resident = self.actor_order(id).and_then(|key| {
                let (r, tile) = self.cache.npc(key)?;
                self.npc_target(key, r, tile).ok()
            });
            let inv = &mut self.cache.inventory;
            let d = inv.magick.actors.get_mut(&id.key()).unwrap();
            if let Some(t) = &resident
                && let Some(s) = &t.stats
            {
                d.remember_poison_stats(s, t.maximum, t.critter2);
            }
            let (Some((rate, _, _)), Some(_)) = (d.poison_stats, d.poison) else {
                d.poison_timer = None;
                continue;
            };
            let mut t = resident.unwrap_or_else(|| {
                let mut t = Target::new(Subject::Mobile(id), (0, 0), None, Kind::Actor);
                d.restore_poison_stats(&mut t);
                t
            });
            let timer = d.poison_timer.take().unwrap();
            if !d.dead {
                let next = inv.advance_poison(&mut t, timer, rate, now);
                inv.magick.actors.get_mut(&id.key()).unwrap().poison_timer = next;
            }
        }
        !due.is_empty()
    }
}

fn placed_original(
    vfs: &mut Vfs,
    frames: &mut FrameCache,
    prototypes: &mut Prototypes,
    index: &Index,
    id: OriginalId,
    source: Tile,
) -> Result<mobile::population::Resident, String> {
    if index.category(id) != Some(16) {
        return Err("Displaced mobile missing from original map".into());
    }
    mobile::prepare(
        vfs,
        frames,
        mobile::Prepare {
            index,
            prototypes,
            excluded: &BTreeSet::new(),
            sector: tile_sector_id(source),
            reference: source,
            lighting: false,
            fidget: false,
            walking: false,
        },
    )
    .objects
    .into_iter()
    .find(|r| r.id == id && !r.conflict && r.tile == Some(source))
    .ok_or_else(|| "Displaced mobile original record mismatch".into())
}

pub(super) fn npc_character(
    defaults: &objects::PrototypeDefaults,
    instance: Option<&objects::Instance<'_>>,
) -> Character {
    let mut pc = Character::default();
    let scalar = |i, base| {
        instance
            .and_then(|o| o.field(i))
            .and_then(FieldValue::scalar)
            .map_or(base, |n| n as i32)
    };
    let array = |field, index, base| {
        instance.and_then(|o| o.field(field)).map_or(base, |a| {
            a.array_entry(index)
                .map(|bytes| i32::from_le_bytes(bytes.try_into().unwrap()))
                .unwrap_or(0)
        })
    };
    for (i, base) in pc.base.iter_mut().enumerate() {
        *base = array(
            66,
            i,
            defaults
                .character
                .as_ref()
                .and_then(|a| a[i])
                .unwrap_or(*base),
        )
    }
    pc.basic_skills = std::array::from_fn(|i| array(67, i, defaults.basic_skills[i] as i32) as u32);
    pc.tech_skills = std::array::from_fn(|i| array(68, i, defaults.tech_skills[i] as i32) as u32);
    pc.colleges = std::array::from_fn(|i| array(69, i, defaults.colleges[i] as i32) as u32);
    pc.degrees = std::array::from_fn(|i| array(69, 17 + i, defaults.degrees[i] as i32) as u32);
    pc.mastery = instance
        .and_then(|o| o.field(69))
        .map_or(defaults.mastery, |field| {
            field
                .array_entry(16)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                .filter(|n| *n < 16)
        });
    pc.portrait = scalar(77, defaults.portrait);
    pc.critical_body = scalar(73, defaults.critical_body as i32) as u32;
    pc.base_ac = scalar(25, defaults.armor_class.unwrap_or(0));
    pc.critter_flags2 = scalar(65, defaults.appearance.critter_flags2.unwrap_or(0) as i32) as u32;
    pc.hp = std::array::from_fn(|i| scalar(26 + i, defaults.hp[i]));
    pc.fatigue = std::array::from_fn(|i| scalar(70 + i, defaults.fatigue[i]));
    pc.health_damage = scalar(28, defaults.npc_damage[0]);
    pc.fatigue_damage = scalar(72, defaults.npc_damage[1]);
    pc.base_resistance =
        std::array::from_fn(|i| array(30, i, defaults.resistance.and_then(|a| a[i]).unwrap_or(0)));
    let f = instance.map(|o| o.appearance()).unwrap_or_default();
    pc.critter_flags = f
        .critter_flags
        .or(defaults.appearance.critter_flags)
        .unwrap_or_default();
    pc.spell_flags = f
        .spell_flags
        .or(defaults.appearance.spell_flags)
        .unwrap_or_default();
    pc
}
impl Session {
    pub(in crate::content::world) fn displaced_actor(
        &self,
        id: OriginalId,
    ) -> Option<&mobile::population::Resident> {
        self.magick.moved.get(&id).map(|(r, _)| r.as_ref())
    }

    pub(in crate::content::world::inventory) fn spell_deadline(&self) -> Option<u64> {
        self.magick
            .active
            .iter()
            .flat_map(|r| [r.due, r.callback.filter(|_| r.callback_left.is_none())])
            .flatten()
            .chain(
                self.magick
                    .actors
                    .values()
                    .map(|d| d.cast_again)
                    .filter(|&due| due > self.game_second),
            )
            .min()
    }
    pub(in crate::content::world) fn program(&self, id: usize) -> Result<Arc<Program>, String> {
        if id >= self.rules.progression.spells.len()
            && let Some(item) = self.rules.progression.item_programs.get(&id)
        {
            return item.clone();
        }
        self.rules
            .progression
            .spells
            .get(id)
            .ok_or("Unknown spell")?
            .program
            .clone()
    }
    pub(in crate::content::world::inventory) fn refresh_magick(&mut self) {
        // Also retire completed one-shots carried by earlier saves.
        for run in &mut self.magick.active {
            run.retire_stun_impacts();
        }
        self.rules.temporary = self.magick.effects(&Subject::Player, &self.rules);
        if self.character.scars > 0
            && let Some(scar) = self.rules.progression.spell_effects.get(&50)
        {
            self.rules.temporary.push((
                Arc::clone(scar),
                self.character.scars.min(i32::MAX as u32) as i32,
            ));
        }
        let (spell, critter) = self.magick.flags(&Subject::Player);
        self.rules.temporary_critter = critter;
        self.rules.tempo = if spell & 0x04000000 != 0 { 10 } else { 0 };
    }
    pub(in crate::content::world::inventory) fn restore_magick(
        &mut self,
        vfs: &mut Vfs,
    ) -> Result<(), String> {
        for delta in self.magick.actors.values() {
            if let Some(profile) = &delta.advancement {
                let mut pc = Character::default();
                profile.apply(&mut pc);
                pc.validate_progression()?;
            }
        }
        let mut frames = FrameCache::default();
        let mut art = BTreeMap::new();
        let mut ids = BTreeSet::new();
        let mut stuns = BTreeMap::new();
        for (actor, delta) in &self.magick.actors {
            if let Some(base) = delta.clothing_base {
                let id = parse_id(actor)?;
                let fragment = self
                    .equipment_change(Some(id), EquipmentSlot::Armor)
                    .and_then(|c| c.item.stats.use_art);
                let key = appearance::clothing_key(base, fragment)?;
                if let std::collections::btree_map::Entry::Vacant(e) = art.entry(key) {
                    e.insert(key.load(vfs, &mut frames)?);
                }
            }
        }
        for run in &self.magick.active {
            let program = self.program(run.spell)?;
            if program.maintain.is_some() && run.due.is_none() && !run.ending {
                return Err("Missing saved spell deadline".into());
            }
            for b in &run.bindings {
                for (id, n) in &b.effects {
                    if *n < 0 || !self.rules.progression.spell_effects.contains_key(id) {
                        return Err("Invalid saved spell effect".into());
                    }
                }
                if let Some(art) = b.stun {
                    stuns.insert(art, stun_clip(vfs, &mut frames, art)?);
                }
                if let Some(form) = b.form {
                    let key = ModelKey::Form(form, b.form_palette);
                    if let std::collections::btree_map::Entry::Vacant(e) = art.entry(key) {
                        e.insert(key.load(vfs, &mut frames)?);
                    }
                }
            }
            for s in &run.summons {
                if s.facing >= 8 || s.visuals.iter().any(|v| {
                    !program.components.iter().any(|c|matches!(c.operation,Operation::Eye{index,..} if run.spell as i32*10+index==v.entry))
                    || v.until.is_some_and(|end|end<v.start)
                    || v.hazard.as_ref().is_some_and(|h| h.count==0 || h.count>u16::MAX as usize || h.frame>=h.count || h.period_ms==0 || h.period_ms>1000)
                }){
                    return Err("invalid saved summon animation".into())
                }
                if s.id.kind != u16::MAX
                    || s.id.payload[8..] != [0; 8]
                    || !ids.insert(s.id)
                    || self.state.changes.contains_key(&s.id)
                    || u64::from_le_bytes(s.id.payload[..8].try_into().unwrap())
                        >= self.state.next_generated
                {
                    return Err("Invalid saved summon identity".into());
                }
                let key = s.model_key(&self.state);
                if let std::collections::btree_map::Entry::Vacant(e) = art.entry(key) {
                    e.insert(key.load(vfs, &mut frames)?);
                }
            }
        }
        let mut indices = BTreeMap::new();
        let mut prototypes = Prototypes::default();
        let mut moved = BTreeMap::new();
        self.magick
            .offsets
            .retain(|id, _| !self.magick.actors.get(id).is_some_and(|d| d.decayed));
        for (id, placement) in &self.magick.offsets {
            let id = parse_id(id)?;
            if placement.sequence >= self.state.next_generated
                || placement.sequence >= (usize::MAX / 2 - 2) as u64
            {
                return Err("Invalid displaced mobile sequence".into());
            }
            let mut payload = [0; 16];
            payload[..8].copy_from_slice(&placement.sequence.to_le_bytes());
            let sequence = OriginalId {
                kind: u16::MAX,
                payload,
            };
            if !ids.insert(sequence) || self.state.changes.contains_key(&sequence) {
                return Err("Duplicate runtime object sequence".into());
            }
            if let Some(prototype) = placement.prototype {
                if id != sequence {
                    return Err("Invalid generated actor identity".into());
                }
                let r = mobile::population::Resident::generated_npc(
                    id,
                    prototype,
                    placement.source,
                    vfs,
                    &mut prototypes,
                )?;
                let art = r.current_art.value().ok_or("Generated actor has no ART")?;
                let dir = self.magick.facing(id).unwrap_or(((art >> 11) & 7) as u8);
                let frame = standing(vfs, &mut frames, (art & !(7 << 11)) | u32::from(dir) << 11)?;
                moved.insert(id, (Arc::new(r), frame));
                continue;
            }
            let original = placement.generator.unwrap_or(id);
            if original.kind != 2 || placement.generator.is_some() && id != sequence {
                return Err("Invalid original mobile identity".into());
            }
            let index = indices
                .entry(placement.origin().to_owned())
                .or_insert_with(|| Index::load(vfs, placement.origin()));
            let mut r = placed_original(
                vfs,
                &mut frames,
                &mut prototypes,
                index,
                original,
                placement.source,
            )?;
            if placement.generator.is_some() {
                r.single_generator()
                    .ok_or("Saved generator configuration mismatch")?;
                r.duplicate_generator(id);
            }
            let frame = standing(vfs, &mut frames, {
                let art = r
                    .current_art
                    .value()
                    .ok_or("Displaced mobile ART unavailable")?;
                self.magick
                    .facing(id)
                    .map_or(art, |dir| (art & !(7 << 11)) | u32::from(dir) << 11)
            })?;
            moved.insert(id, (Arc::new(r), frame));
        }
        self.origin_indices.extend(
            indices
                .into_iter()
                .filter(|(map, _)| {
                    self.magick
                        .offsets
                        .values()
                        .any(|p| p.origin_map.as_deref() == Some(map))
                })
                .map(|(m, i)| (m, Arc::new(std::sync::OnceLock::from(i)))),
        );
        self.magick.moved = moved;
        self.magick.stun = stuns;
        self.magick.art = art;
        self.refresh_magick();
        Ok(())
    }

    pub(in crate::content::world) fn prepare_actor_teleport(
        &self,
        vfs: &mut Vfs,
        frames: &mut FrameCache,
        origin: &str,
        index: Option<&Arc<std::sync::OnceLock<Index>>>,
        owner: &str,
        dst: Destination,
    ) -> Result<impl FnOnce(&mut Self) + use<>, String> {
        let id = parse_id(owner)?;
        let map = dst.resolve_map(vfs)?;
        let placed = self.magick.offsets.get(owner);
        let source_map = placed.map_or(origin, Placement::origin);
        let index = self
            .origin_indices
            .get(source_map)
            .or(index.filter(|_| source_map == origin))
            .cloned()
            .unwrap_or_default();
        let origin_index = (source_map != map).then(|| (source_map.to_owned(), Arc::clone(&index)));
        let index = index.get_or_init(|| Index::load(vfs, source_map));
        let (placement, mobile) = if let Some(mut p) = placed.cloned() {
            if p.origin_map.is_none() && p.map != map {
                p.origin_map = Some(p.map.clone());
            }
            p.map = map;
            p.tile = dst.tile;
            (p, None)
        } else {
            let source = index
                .tile(id)
                .ok_or("Teleport actor has no original placement")?;
            let r = placed_original(vfs, frames, &mut Prototypes::default(), index, id, source)?;
            let art = r
                .current_art
                .value()
                .ok_or("Teleport actor ART unavailable")?;
            let frame = standing(vfs, frames, art)?;
            self.state.next_item_counter()?;
            (
                Placement {
                    prototype: None,
                    generator: None,
                    origin_map: (map != origin).then(|| origin.into()),
                    map,
                    tile: dst.tile,
                    source,
                    sequence: self.state.next_generated,
                },
                Some((Arc::new(r), frame)),
            )
        };
        Ok(move |session: &mut Self| {
            if let Some((map, index)) = origin_index {
                session.origin_indices.insert(map, index);
            }
            if let Some(mobile) = mobile {
                session.state.next_generated += 1;
                session.magick.moved.insert(id, mobile);
            }
            session.magick.offsets.insert(id.key(), placement);
        })
    }
    pub(super) fn apply_actor_changes(&self, id: OriginalId, pc: &mut Character) {
        if let Some(d) = self.magick.actors.get(&id.key()) {
            if let Some(advancement) = &d.advancement {
                advancement.apply(pc);
            }
            pc.health_damage = d.health.unwrap_or(pc.health_damage);
            pc.fatigue_damage = d.fatigue.unwrap_or(pc.fatigue_damage);
            pc.base[24] = d.poison.unwrap_or(pc.base[24]);
            pc.critter_flags = (pc.critter_flags | d.critter_on) & !d.critter_off;
            if d.item_stolen {
                pc.critter_flags2 |= 1;
            }
            pc.spell_flags |= d.spell_on;
        }
        let (s, c) = self.magick.flags(&Subject::Mobile(id));
        pc.spell_flags |= s;
        pc.critter_flags |= c;
    }

    pub(in crate::content::world::inventory) fn record_theft(
        &mut self,
        id: OriginalId,
        alignment: i32,
    ) {
        self.magick.actors.entry(id.key()).or_default().item_stolen = true;
        self.adjust_alignment(alignment, false);
    }
    pub(in crate::content::world) fn npc_vitals(
        &self,
        id: OriginalId,
        defaults: &objects::PrototypeDefaults,
        instance: &objects::Instance<'_>,
    ) -> (Character, CharacterStatistics) {
        let mut pc = npc_character(defaults, Some(instance));
        self.apply_actor_changes(id, &mut pc);
        let rules = Rules {
            tempo: if self.rules.tempo == 0 {
                0
            } else if pc.spell_flags & 0x04000000 != 0 {
                10
            } else {
                -10
            },
            temporary: self.magick.effects(&Subject::Mobile(id), &self.rules),
            ..Rules::default()
        };
        let stats = self.npc_statistics(id, &pc, rules);
        (pc, stats)
    }
    pub(in crate::content::world::inventory) fn npc_statistics(
        &self,
        id: OriginalId,
        pc: &Character,
        mut rules: Rules,
    ) -> CharacterStatistics {
        if let Some(effects) = self.magick.script_effects.get(&id) {
            rules.awards.extend(
                effects
                    .iter()
                    .filter_map(|id| self.rules.progression.spell_effects.get(id))
                    .cloned(),
            );
        }
        for c in self.state.changes.values() {
            let worn = matches!(c.place,Place::WornBy(_,who,_) if who==id);
            if worn && pc.spell_flags & 0x2003c == 0 {
                rules.worn.extend(
                    c.item
                        .stats
                        .spells
                        .iter()
                        .map(|s| s.unwrap_or(10000))
                        .take_while(|&s| s != 10000)
                        .filter_map(|s| self.rules.progression.worn_spells.get(&(s & 255)))
                        .flatten()
                        .cloned(),
                );
            }
            if (worn || matches!(c.place,Place::Owned(Owner::OriginalObject(_,who)) if who==id))
                && let (Some(carry), Some(value)) = (&c.item.carry, c.item.insert_stat)
            {
                rules.worn.extend(std::iter::repeat_n(
                    carry.adjustment.clone(),
                    usize::from(value / carry.divisor),
                ));
            }
        }
        if pc.spell_flags & 0x2003c == 0 {
            Self::apply_wielded(&self.wielded, &self.state, Some(id), pc, &mut rules);
        }
        let mut stats = self.equipment_statistics(pc, &rules, Some(id), 0);
        stats.next_level_xp = self.rules.progression.next_threshold(stats.level);
        stats
    }
    pub(in crate::content::world::inventory) fn damage_vital(
        &mut self,
        t: &mut Target,
        channel: Channel,
        amount: i32,
    ) -> HealthTransition {
        if t.kind == Kind::Actor && !t.health().alive()
            || amount > 0 && t.protected_from_damage(false)
        {
            return t.health().transition_to(t);
        }
        let (fatigue, poison) = (t.fatigue, t.poison);
        let change = self.change_vitals(t, channel, amount);
        self.combat.caption(
            t,
            combat::CombatCaption::Damage {
                health: change.damage(),
                fatigue: t.fatigue - fatigue,
            },
        );
        if t.poison > poison {
            self.combat
                .caption(t, combat::CombatCaption::Poison(t.poison - poison));
        }
        change
    }

    // CE effect_add and effect_remove adjust damage by the change in
    // maximum. A stat bonus must not heal the wearer on every equip.
    pub(in crate::content::world::inventory) fn preserve_effect_vitals(
        &mut self,
        actor: Option<OriginalId>,
        before: &CharacterStatistics,
        after: &CharacterStatistics,
    ) {
        let damage = |max: i64, current: i64| (max - current).clamp(0, i64::from(i32::MAX)) as i32;
        if let Some(id) = actor
            && let Some(d) = self.magick.actors.get_mut(&id.key())
            && d.poison_timer.is_some()
            && let Some((_, _, flags)) = d.poison_stats
        {
            // Equipment can change CN or effective ST before the next tick.
            // Refresh the off-map snapshot without writing the dose.
            d.remember_poison_stats(
                after,
                after.max_health.clamp(0, i32::MAX.into()) as i32,
                flags,
            );
        }
        if before.max_health != after.max_health {
            let hp = damage(after.max_health, before.current_health);
            if let Some(id) = actor {
                self.magick.actors.entry(id.key()).or_default().health = Some(hp);
            } else {
                self.character.health_damage = hp;
            }
        }
        if before.max_fatigue != after.max_fatigue {
            let fatigue = damage(after.max_fatigue, before.current_fatigue);
            if let Some(id) = actor {
                self.magick.actors.entry(id.key()).or_default().fatigue = Some(fatigue);
            } else {
                self.character.fatigue_damage = fatigue;
            }
            self.combat.invalidate_fatigue();
        }
    }

    pub(in crate::content::world::inventory) fn change_vitals(
        &mut self,
        t: &mut Target,
        channel: Channel,
        delta: i32,
    ) -> HealthTransition {
        let before = t.health();
        self.write_vital(t, channel, delta);
        // CE uses the torso animation for untargeted hits over 20 HP.
        self.finish_health_change(t, before, 18)
    }

    // A strike writes multiple channels. Leave all death effects until
    // finish_health_change has the final damage and effective maximum.
    pub(in crate::content::world::inventory) fn write_vital(
        &mut self,
        t: &mut Target,
        channel: Channel,
        delta: i32,
    ) {
        if self.combat.god_mode && t.subject == Subject::Player && delta > 0 {
            return;
        }
        if channel == Channel::Poison
            && delta > 0
            && (t.critter & 0x20000004 != 0 || t.spell & 0x10000 != 0)
        {
            return;
        }
        // CE combat_dmg writes poison before checking for death. A CN bonus
        // alone leaves the dose intact until the next write. Resolve that
        // write before any death, fall or familiar side effects.
        if delta > 0
            && !matches!(channel, Channel::Poison | Channel::Fatigue)
            && t.poison > 0
            && t.attributes[2] >= 20
        {
            self.write_vital(t, Channel::Poison, 0);
        }
        let previous_hp = t.hp;
        let previous_poison = t.poison;
        if channel == Channel::Fatigue {
            self.combat.invalidate_fatigue();
        }
        let v = match channel {
            Channel::Poison => &mut t.poison,
            Channel::Fatigue => &mut t.fatigue,
            _ => &mut t.hp,
        };
        *v = v.saturating_add(delta).max(0);
        if channel == Channel::Poison {
            *v = if t.attributes[2] >= 20 {
                0
            } else {
                (*v).min(1000)
            };
            // Poison changes maximum HP, not accumulated damage. Use the
            // resident actor's equipment/effects or its last saved results.
            let vitals = t.stats.as_ref().map(|s| s.poison_vitals).or_else(|| {
                if let Subject::Mobile(id) = t.subject {
                    self.magick.actors.get(&id.key())?.poison_vitals
                } else {
                    None
                }
            });
            if let Some(vitals) = vitals {
                let [st, dx, maximum] = vitals.at(*v);
                t.attributes[0] = st;
                t.attributes[1] = dx;
                t.maximum = maximum.max(0);
            }
        }
        match &t.subject {
            Subject::Player => match channel {
                Channel::Poison => {
                    self.pending_poison = self
                        .pending_poison
                        .saturating_add((*v - previous_poison).max(0));
                    if *v == 0 {
                        self.pending_poison = 0;
                    }
                    self.character.base[24] = *v;
                    PoisonTimer::synchronize(
                        &mut self.character.poison_timer,
                        *v,
                        self.game_second,
                    );
                }
                Channel::Fatigue => {
                    self.character.fatigue_damage = *v;
                    if *v > 0 {
                        self.character
                            .recover_at
                            .get_or_insert(self.game_second.saturating_add(80));
                    } else {
                        self.character.recover_at = None;
                    }
                }
                _ => self.character.health_damage = *v,
            },
            Subject::Mobile(id) => {
                let d = self.magick.actors.entry(id.key()).or_default();
                match channel {
                    Channel::Poison => {
                        d.poison = Some(*v);
                        d.health.get_or_insert(previous_hp);
                        PoisonTimer::synchronize(&mut d.poison_timer, *v, self.game_second);
                        if let Some(s) = &t.stats {
                            d.remember_poison_stats(s, t.maximum, t.critter2);
                        } else if let Some((_, maximum, _)) = &mut d.poison_stats {
                            *maximum = t.maximum;
                        }
                        if *v == 0 {
                            d.poison_vitals = None;
                        }
                    }
                    Channel::Fatigue => {
                        d.fatigue = Some(*v);
                        if *v > 0 && t.critter & 0x04000004 == 0 {
                            d.heal_rate = t.stats.as_ref().map_or(1, |s| s.heal_rate.max(1));
                            d.recover_at
                                .get_or_insert(self.game_second.saturating_add(80));
                        } else {
                            d.recover_at = None;
                        }
                    }
                    _ => d.health = Some(*v),
                }
            }
            Subject::Item(id)
                if t.item.is_some() && !matches!(channel, Channel::Fatigue | Channel::Poison) =>
            {
                let item = t.item.as_mut().unwrap();
                item.stats.hp[2] = *v;
                let broken = *v >= t.maximum && t.maximum > 0;
                let previous = self.state.changes.get(id);
                let place = if broken {
                    Place::Consumed
                } else {
                    self.state.place(item).clone()
                };
                let slot = if broken {
                    None
                } else {
                    previous.and_then(|c| c.slot)
                };
                self.state.put(item.clone(), place, slot);
                if broken {
                    self.ground.remove(id);
                }
            }
            _ => (),
        }
    }

    pub(in crate::content::world::inventory) fn finish_health_change(
        &mut self,
        t: &Target,
        before: Health,
        heavy_hit_anim: u8,
    ) -> HealthTransition {
        let change = before.transition_to(t);
        if before.alive() == change.after.alive() {
            return change;
        }
        let animation = change.died().then_some(if change.damage() > 20 {
            heavy_hit_anim
        } else {
            7
        });
        match t.subject {
            Subject::Player => {
                self.combat.player_death_anim = animation;
                if change.died() {
                    self.character.poison_timer = None;
                }
            }
            Subject::Mobile(id) => {
                let d = self.magick.actors.entry(id.key()).or_default();
                d.dead = change.died();
                d.death_anim = animation;
                if d.dead {
                    d.poison_timer = None;
                    d.vanish_after_fall = t.vanish_after_fall;
                    d.decay_at = (!d.vanish_after_fall && t.critter2 & 0x40 == 0)
                        .then(|| self.game_second.saturating_add(86400));
                    self.combat.falls.insert(id);
                    // CE sub_459EA0 releases the caster's Familiar restriction on death.
                    for run in &mut self.magick.active {
                        if run
                            .summons
                            .iter()
                            .any(|s| s.id == id && s.npc_flags & 0x8000 != 0)
                        {
                            for b in run
                                .bindings
                                .iter_mut()
                                .filter(|b| b.target == Subject::Player)
                            {
                                b.spell &= !0x40000000;
                            }
                        }
                    }
                } else {
                    d.death_handled_by_script = false;
                    d.vanish_after_fall = false;
                    d.decay_at = None;
                    self.combat.clear_actor_pose(id);
                    self.combat.falls.remove(&id);
                }
            }
            _ => (),
        }
        change
    }

    pub(in crate::content::world::inventory) fn permanent_flags(
        &mut self,
        t: &Subject,
        field: Field,
        mask: u32,
        on: bool,
    ) {
        match t {
            Subject::Player => {
                let bits = match field {
                    Field::Critter => &mut self.character.critter_flags,
                    Field::Spell => &mut self.character.spell_flags,
                    _ => return,
                };
                *bits = if on { *bits | mask } else { *bits & !mask }
            }
            Subject::Mobile(id) => {
                let d = self.magick.actors.entry(id.key()).or_default();
                match field {
                    Field::Critter => {
                        if on {
                            d.critter_on |= mask;
                            d.critter_off &= !mask
                        } else {
                            d.critter_off |= mask;
                            d.critter_on &= !mask
                        }
                    }
                    Field::Spell => {
                        if on {
                            d.spell_on |= mask
                        } else {
                            d.spell_on &= !mask
                        }
                    }
                    _ => (),
                }
            }
            _ => (),
        }
    }
}

impl InteractiveWorld {
    /// Keep the next walking edges available even when the camera or leader leaves a follower's sector.
    pub(in crate::content::world) fn party_navigation_tiles(
        &self,
    ) -> impl Iterator<Item = Tile> + '_ {
        let magick = &self.cache.inventory.magick;
        // A newly recruited original mobile need not have moved yet.
        // Its map index remains authoritative until the first live offset.
        let tile = |key: &str| match magick.offsets.get(key) {
            Some(p) => (p.map == self.map).then_some(p.tile),
            None => self.mobile_index.get()?.tile(parse_id(key).ok()?),
        };
        let recruited = self
            .cache
            .scripts
            .followers
            .iter()
            .filter(|(_, m)| !m.waiting && !m.dead)
            .filter_map(move |(key, _)| tile(key));
        let controlled =
            magick
                .active
                .iter()
                .flat_map(|r| &r.bindings)
                .filter_map(move |b| match b.target {
                    Subject::Mobile(id) if b.spell & 0x08000000 != 0 => tile(&id.key()),
                    _ => None,
                });
        recruited.chain(controlled).chain(
            magick
                .active
                .iter()
                .filter(|r| !r.ending)
                .flat_map(|r| &r.summons)
                .filter(|s| {
                    s.map == self.map
                        && !s.hidden
                        && !magick.down(s.id)
                        && magick
                            .art
                            .get(&s.model_key(&self.cache.inventory.state))
                            .is_some_and(|model| model.actor)
                })
                .map(|s| s.tile),
        )
    }
    /// Resolve only the saved actor, without activating its old sector.
    /// An original which has never moved need not have an offset yet.
    pub(in crate::content::world) fn departure_source(
        &self,
        vfs: &mut Vfs,
        id: OriginalId,
    ) -> Result<Option<(Tile, script::Attachment)>, String> {
        let owner = id.key();
        let inv = &self.cache.inventory;
        if id.kind != 2
            || inv.magick.down(id)
            || inv.magick.decayed(&owner)
            || inv.combat.contains_actor(id)
        {
            return Ok(None);
        }
        let resolve =
            |tile, object: &objects::Instance<'_>, proto: &mobile::population::Prototype| {
                let effective = Effective::new(object, Some(proto));
                let flags = effective.flags.value()?;
                if self.cache.scripts.actor_off(&owner, flags & 2 != 0)
                    || flags & (UNAVAILABLE & !2) != 0
                    || inv.npc_vitals(id, &proto.defaults, object).1.current_health <= 0
                {
                    return None;
                }
                let attachment = self.cache.scripts.heartbeat_attachment(
                    owner.clone(),
                    script::Event::Heartbeat,
                    effective.appearance.heartbeat.unwrap_or_default()[1],
                )?;
                Some((tile, attachment))
            };
        if let Some(p) = inv.magick.offsets.get(&owner) {
            return Ok(inv
                .displaced_actor(id)
                .filter(|_| p.map == self.map)
                .and_then(|r| resolve(p.tile, &r.instance(), r.prototype.as_deref()?)));
        }
        let index = self
            .mobile_index
            .get_or_init(|| Index::load(vfs, &self.map));
        let Some(tile) = index.tile(id).filter(|_| index.category(id) == Some(16)) else {
            return Ok(None);
        };
        let mut records = self.records(vfs);
        let (_, bytes) = records.read(id)?;
        let object = objects::decode_instance(&bytes).map_err(|e| e.to_string())?;
        let proto = records
            .prototypes
            .get(records.vfs, &object)
            .map_err(|e| e.to_string())?;
        Ok(resolve(tile, &object, &proto))
    }

    pub(in crate::content::world::inventory) fn actor_origin(&self, id: OriginalId) -> &str {
        self.cache
            .inventory
            .magick
            .offsets
            .get(&id.key())
            .map_or(&self.map, Placement::origin)
    }

    pub(in crate::content::world::inventory) fn actor_owner(&self, id: OriginalId) -> Owner {
        Owner::OriginalObject(self.actor_origin(id).to_owned(), id)
    }

    pub(in crate::content::world::inventory) fn actor_records<'a>(
        &'a self,
        vfs: &'a mut Vfs,
        id: OriginalId,
    ) -> Records<'a> {
        let map = self.actor_origin(id);
        if map == self.map {
            return self.records(vfs);
        }
        save::records(
            vfs,
            map,
            self.cache
                .inventory
                .origin_indices
                .get(map)
                .and_then(|i| i.get()),
        )
    }

    pub(in crate::content::world::inventory) fn arrive_with_followers(&self, previous: &mut Self) {
        let Some(pc) = self.cache.player.as_ref() else {
            return;
        };
        let tile = pc.tile();
        let inv = &previous.cache.inventory;
        let mut members: BTreeSet<_> = previous
            .cache
            .scripts
            .followers
            .iter()
            .filter(|(_, f)| !f.waiting)
            .filter_map(|(key, _)| parse_id(key).ok())
            .collect();
        members.extend(
            inv.magick
                .active
                .iter()
                .flat_map(|r| &r.bindings)
                .filter_map(|b| match b.target {
                    Subject::Mobile(id) if b.spell & 0x08000000 != 0 => Some(id),
                    _ => None,
                }),
        );
        for id in members {
            if previous.cache.inventory.magick.down(id) {
                continue;
            }
            if let Some(Aim::Object(key)) =
                InventoryReader::subject_aim(previous, &Subject::Mobile(id))
                && let Some((r, at)) = previous.cache.npc(key)
                && let Some(d) = &r.prototype
            {
                let (_, stats) =
                    previous
                        .cache
                        .inventory
                        .npc_vitals(id, &d.defaults, &r.instance());
                if stats.current_fatigue <= 0 || stats.current_health <= 0 {
                    if let Some(f) = previous.cache.scripts.followers.get_mut(&id.key()) {
                        f.waiting = true;
                    }
                    continue;
                }
                previous.relocate_actor(id, Some(key), at, at);
            }
            if let Some(orders) = previous.follower_orders_mut(id) {
                orders.clear_target();
            }
            let inv = &mut previous.cache.inventory;
            if let Some(p) = inv.magick.offsets.get_mut(&id.key())
                && p.map == previous.map
            {
                if p.map != self.map && p.origin_map.is_none() {
                    inv.origin_indices
                        .insert(p.map.clone(), previous.mobile_index.clone());
                    p.origin_map = Some(p.map.clone());
                }
                p.map.clone_from(&self.map);
                p.tile = tile;
            }
        }
        let inv = &mut previous.cache.inventory;
        let summons: BTreeSet<_> = inv
            .magick
            .following_summons(&previous.map, &inv.state)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        for spawn in inv
            .magick
            .active
            .iter_mut()
            .flat_map(|r| &mut r.summons)
            .filter(|s| summons.contains(&s.id))
        {
            spawn.orders.clear_target();
            spawn.tile = tile;
            spawn.map.clone_from(&self.map);
        }
        for c in inv.state.changes.values_mut() {
            if let Place::Owned(Owner::OriginalObject(map, id)) | Place::WornBy(map, id, _) =
                &mut c.place
                && summons.contains(id)
            {
                map.clone_from(&self.map);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::character::Adjustments;

    fn poisoned_npc(hp: i32, immunity: bool) -> (Session, Target, PoisonTimer) {
        let mut inv = Session::default();
        let id = OriginalId {
            kind: 2,
            payload: [1; 16],
        };
        let mut pc = Character::default();
        pc.base[2] = 19;
        let mut t = Target::new(Subject::Mobile(id), (0, 0), None, Kind::Actor);
        t.actor(&pc, &inv.npc_statistics(id, &pc, Rules::default()));
        inv.change_vitals(&mut t, Channel::Poison, 100);
        inv.apply_actor_changes(id, &mut pc);
        t.actor(&pc, &inv.npc_statistics(id, &pc, Rules::default()));
        let injury = t.maximum - hp;
        inv.change_vitals(&mut t, Channel::Normal, injury);
        inv.apply_actor_changes(id, &mut pc);
        let mut rules = Rules::default();
        if immunity {
            rules
                .temporary
                .push((Adjustments::parse("cn +1").unwrap().into(), 1));
        }
        t.actor(&pc, &inv.npc_statistics(id, &pc, rules));
        assert_eq!((t.poison, t.attributes[0], t.resistance[0]), (100, 7, 0));
        assert_eq!(t.attributes[2], if immunity { 20 } else { 19 });
        assert_eq!(t.maximum - t.hp, hp);
        let timer = inv.magick.actors[&id.key()].poison_timer.unwrap();
        (inv, t, timer)
    }

    fn deaths(inv: &Session) -> usize {
        serde_json::to_value(&inv.combat).unwrap()["deaths"]
            .as_array()
            .unwrap()
            .len()
    }

    #[test]
    fn m165_poison_immunity_before_npc_death() {
        let (mut inv, mut t, timer) = poisoned_npc(1, true);
        let id = t.mobile().unwrap();
        let injury = t.hp;
        let next = inv.advance_poison(&mut t, timer, 20, timer.due());
        let d = &inv.magick.actors[&id.key()];
        assert_eq!((d.health, d.poison), (Some(injury + 1), Some(0)));
        assert!(next.is_none() && d.poison_timer.is_none());
        assert!(!d.dead, "maximum {}, actor {d:?}", t.maximum);
        assert_eq!((t.hp, t.maximum, t.maximum - t.hp), (28, 30, 2));
        assert_eq!(t.attributes[..2], [8, 8]);
        assert_eq!(d.poison_stats.unwrap().1, t.maximum);
        assert_eq!(deaths(&inv), 0);
        assert!(!inv.combat.falls.contains(&id));
        assert!(d.death_anim.is_none() && d.decay_at.is_none());
    }

    #[test]
    fn m165_poison_ordinary_hit_and_once_only_death() {
        for (immune, damage, lethal) in [(true, 1, false), (true, 3, true), (false, 1, true)] {
            let (mut inv, mut t, _) = poisoned_npc(1, immune);
            let id = t.mobile().unwrap();
            let injury = t.hp;
            let change = inv.damage_vital(&mut t, Channel::Normal, damage);
            inv.note_death(&t, change, None);
            assert_eq!(change.damage(), damage);
            assert_eq!(change.died(), lethal);
            let d = &inv.magick.actors[&id.key()];
            assert_eq!(d.health, Some(injury + damage));
            assert_eq!(d.poison, Some(if immune { 0 } else { 100 }));
            assert!(d.poison_timer.is_none());
            assert_eq!(d.dead, lethal);
            assert_eq!(d.death_anim, lethal.then_some(7));
            assert_eq!(d.decay_at.is_some(), lethal);
            assert_eq!(inv.combat.falls.contains(&id), lethal);
            assert_eq!(deaths(&inv), usize::from(lethal));
            if lethal {
                let repeat = inv.damage_vital(&mut t, Channel::Normal, 1);
                inv.note_death(&t, repeat, None);
                assert_eq!(deaths(&inv), 1);
            } else {
                assert_eq!(t.maximum - t.hp, 2);
            }
        }
    }

    #[test]
    fn m165_poison_spell_uses_the_final_maximum_for_actor_and_device_deaths() {
        let table = crate::mes::Mes::parse_text(concat!(
            "{1000}{AoE: Tgt_Object}{1001}{Cost: 3}",
            "{1005}{[Begin], Type: Damage, DmgType: Dmg_Poison, Dmg: 1-1}"
        ))
        .unwrap();
        let spell = Program::decode(&table, 0).unwrap();
        for source in [Some(Subject::Player), None] {
            let mut inv = Session::default();
            let id = OriginalId {
                kind: 2,
                payload: [1; 16],
            };
            let mut t = Target::new(Subject::Mobile(id), (0, 0), None, Kind::Actor);
            t.actor(&inv.character, &inv.statistics());
            t.resistance = [0; 5];
            t.worth = [100, 100];
            inv.change_vitals(&mut t, Channel::Poison, 99);
            inv.change_vitals(&mut t, Channel::Normal, 28);
            for first in [true, false] {
                let died = apply_vital_from(
                    &mut inv,
                    &mut t,
                    &spell.components[0],
                    100,
                    0,
                    source.as_ref(),
                );
                assert_eq!(died, first);
                assert_eq!((t.poison, t.maximum, t.hp), (100, 28, 28));
                assert_eq!(inv.magick.actors[&id.key()].death_anim, Some(7));
                assert!(inv.combat.falls.contains(&id));
                assert_eq!(deaths(&inv), usize::from(source.is_some()));
                assert_eq!(
                    inv.combat.device_deaths.len(),
                    usize::from(source.is_none())
                );
                assert_eq!(
                    inv.character.base[18],
                    if source.is_some() { 20 } else { 0 }
                );
            }
        }
    }

    #[test]
    fn m165_poison_surviving_familiar_keeps_caster_restriction() {
        let (mut inv, mut t, _) = poisoned_npc(1, true);
        let id = t.mobile().unwrap();
        let mut caster = Binding::new(Subject::Player);
        caster.spell = 0x40000000;
        inv.magick.active.push(
            serde_json::from_value(json!({
                "spell": 0, "aptitude": 0, "bindings": [caster],
                "summons": [{
                    "id": id, "map": "", "tile": [0, 0], "prototype": 0,
                    "spell_flags": 0, "critter_flags": 0, "npc_flags": 0x8000
                }]
            }))
            .unwrap(),
        );
        inv.damage_vital(&mut t, Channel::Normal, 1);
        assert_eq!(inv.magick.flags(&Subject::Player).0, 0x40000000);
        inv.damage_vital(&mut t, Channel::Normal, 2);
        assert_eq!(inv.magick.flags(&Subject::Player).0, 0);
    }

    #[test]
    fn m165_poison_recovery_precedes_coincident_damage_after_reload() {
        for resident in [true, false] {
            let (mut inv, mut t, timer) = poisoned_npc(8, false);
            let id = t.mobile().unwrap();
            let timer = inv.advance_poison(&mut t, timer, 19, 119).unwrap();
            assert_eq!((t.maximum - t.hp, t.poison, timer.due()), (1, 100, 120));
            inv.magick.actors.get_mut(&id.key()).unwrap().poison_timer = Some(timer);
            inv.magick = serde_json::from_slice(&serde_json::to_vec(&inv.magick).unwrap()).unwrap();
            let d = &inv.magick.actors[&id.key()];
            if !resident {
                t = Target::new(Subject::Mobile(id), (0, 0), None, Kind::Actor);
                d.restore_poison_stats(&mut t);
            }
            let timer = d.poison_timer.unwrap();
            let next = inv.advance_poison(&mut t, timer, 19, 120).unwrap();
            assert_eq!((t.poison, t.hp, t.maximum, next.due()), (81, 28, 30, 135));
            let d = &inv.magick.actors[&id.key()];
            assert_eq!(d.poison_stats.unwrap().1, 30);
            assert_eq!(d.health, Some(28));
            assert!(!d.dead && !inv.combat.falls.contains(&id));
            assert_eq!(deaths(&inv), 0);
            let mut pc = Character::default();
            pc.base[2] = 19;
            inv.apply_actor_changes(id, &mut pc);
            assert_eq!(
                inv.npc_statistics(id, &pc, Rules::default()).current_health,
                2
            );
        }
    }

    #[test]
    fn m165_poison_player_death_animation_uses_restored_maximum() {
        for (immune, hp, now, remaining) in
            [(true, 1, 15, 2), (false, 1, 15, 0), (false, 8, 120, 2)]
        {
            let mut inv = Session::default();
            inv.character.base[2] = 19;
            let mut t = Target::new(Subject::Player, (0, 0), None, Kind::Actor);
            t.actor(&inv.character, &inv.statistics());
            inv.change_vitals(&mut t, Channel::Poison, 100);
            inv.character.health_damage = inv.statistics().max_health as i32 - hp;
            if immune {
                inv.rules
                    .temporary
                    .push((Adjustments::parse("cn +1").unwrap().into(), 1));
            }
            let stats = inv.statistics();
            assert_eq!(stats.poison_level, 100);
            t.actor(&inv.character, &stats);
            let timer = inv.character.poison_timer.unwrap();
            inv.character.poison_timer =
                inv.advance_poison(&mut t, timer, stats.poison_recovery, now);
            assert_eq!(inv.statistics().current_health, remaining);
            assert_eq!(t.maximum, inv.statistics().max_health as i32);
            assert_eq!(inv.combat.player_death_anim, (remaining == 0).then_some(7));
            assert_eq!(inv.character.poison_timer.is_some(), now == 120);
        }
    }

    #[test]
    fn m165_poison_equipment_snapshot_tracks_limits_and_effects_off_map() {
        for (strength, gain) in [(8, 3), (20, 0), (1, 0)] {
            let (mut inv, mut t, timer) = poisoned_npc(1, false);
            let id = t.mobile().unwrap();
            let mut pc = Character::default();
            inv.apply_actor_changes(id, &mut pc);
            pc.base[0] = strength;
            pc.base[2] = 19;
            let stats = |pc: &Character| {
                let mut rules = Rules::default();
                rules
                    .worn
                    .push(Adjustments::parse("cn +1, maxhps +50%").unwrap().into());
                if strength == 20 {
                    rules
                        .temporary
                        .push((Adjustments::parse("st +1").unwrap().into(), 1));
                }
                pc.statistics(&rules, Some(0), 0, [0; 5], false)
            };
            let before = stats(&pc);
            inv.preserve_effect_vitals(Some(id), t.stats.as_ref().unwrap(), &before);
            let saved = serde_json::to_value(&inv.magick).unwrap();
            inv.magick = serde_json::from_value(saved.clone()).unwrap();
            let d = &inv.magick.actors[&id.key()];
            assert_eq!(d.poison, Some(100));
            t = Target::new(Subject::Mobile(id), (0, 0), None, Kind::Actor);
            d.restore_poison_stats(&mut t);
            assert_eq!(t.attributes[2], 20);
            assert!(inv.advance_poison(&mut t, timer, 20, timer.due()).is_none());
            inv.apply_actor_changes(id, &mut pc);
            assert_eq!(pc.base[24], 0);
            assert_eq!(i64::from(pc.health_damage), before.max_health);
            assert_eq!(stats(&pc).current_health, gain);
            assert_eq!(i64::from(t.maximum), stats(&pc).max_health);
            assert_eq!(inv.magick.down(id), gain == 0);

            // Older saves have a single known maximum until the next
            // resident evaluation. Recovery rate alone cannot establish CN.
            let mut legacy = saved["actors"][id.key()].clone();
            legacy.as_object_mut().unwrap().remove("poison_vitals");
            let old: VitalChanges = serde_json::from_value(legacy).unwrap();
            let mut old_target = Target::new(Subject::Mobile(id), (0, 0), None, Kind::Actor);
            old.restore_poison_stats(&mut old_target);
            assert_eq!(i64::from(old_target.maximum), before.max_health);
            assert_eq!(old_target.poison, 100);
        }
    }

    #[test]
    #[ignore = "requires installed merchant, original inventory and pricing rules"]
    fn installed_fate_gambling_wins_one_wager_without_charging_the_stake() {
        let (mut w, mut reader) = npc::tests::campaign_at((90243, 84157), None);
        let npc = "2:b134117462fad3118f1d00e02920220c";
        let id = parse_id(npc).unwrap();
        w.open_trade(&mut reader.vfs, npc, "Lloyd".into(), 50, (0, 0))
            .unwrap();
        // Give the fixture merchant a gambling rank through the same saved profile as a follower.
        let actor = w.cache.npc(w.actor_order(id).unwrap()).unwrap().0;
        let (mut pc, _) = w.cache.inventory.npc_vitals(
            id,
            &actor.prototype.as_ref().unwrap().defaults,
            &actor.instance(),
        );
        pc.basic_skills[8] = 2;
        let inv = &mut w.cache.inventory;
        let level = pc.base[17];
        inv.magick.actors.entry(npc.into()).or_default().advancement = Some(
            pc.advance_as_follower(0, level, level + 1, &inv.rules)
                .unwrap(),
        );
        inv.character.basic_skills[8] = 5;
        inv.character.base[20] = 1;
        w.set_fate(Fate::Gambling, true).unwrap();
        let items = reader.contents(&w, Some(npc)).unwrap();
        let item = items
            .entries
            .iter()
            .find(|i| {
                i.movable && i.quantity.is_none() && i.price.is_some_and(|p| p > 0 && p < 300)
            })
            .unwrap();
        let gold = w.inventory_counters()[0];
        w.player_command(
            &mut reader.vfs,
            crate::developer::PlayerCommand::AddGold(500),
        )
        .unwrap();
        assert!(reader.gamble(&mut w, "invalid").is_err());
        assert!(Fate::Gambling.active(w.fate_flags()));
        let result = reader.gamble(&mut w, &item.id).unwrap();
        assert_eq!(result["critical"], true);
        assert_eq!(result["success"], true);
        assert_eq!(w.fate_flags(), 0);
        assert_eq!(w.inventory_counters()[0], gold + 500);
        assert!(
            reader
                .contents(&w, None)
                .unwrap()
                .entries
                .iter()
                .any(|i| i.id == item.id)
        );
    }

    #[test]
    #[ignore = "requires installed actor, spell, and slide scripts"]
    fn installed_player_death_after_spell_and_poison_preserves_save() {
        use crate::content::{save, script};
        let tile = (90226, 84154);
        let (w, _) = npc::tests::campaign_at(tile, None);
        let store = save::Store::temporary();
        let state = save::State {
            map: w.map.clone(),
            tile,
            facing: w.player_facing().unwrap(),
            camera_offset: None,
            clock: (12, 0),
            doors: [(w.map.clone(), w.door_states().for_save())].into(),
            scripts: w.script_state().clone(),
            objects: w.save_objects(),
            explored: Default::default(),
            discovered: Default::default(),
            town_notes: Default::default(),
            interrupted_travel: None,
        };
        store
            .quicksave(
                save::Metadata {
                    name: "Before death".into(),
                    location: w.map.clone(),
                    hours: 12,
                    saved_at_ms: 0,
                },
                &state,
                &[],
            )
            .unwrap();
        drop(w);
        let path = store.directory().join("auto.ars");
        let original = std::fs::read(&path).unwrap();
        for poison in [false, true] {
            let state = store.load("auto").unwrap();
            let (mut w, camera, mut reader) = npc::tests::prepared_scene(
                &state.map,
                Some(state.tile),
                Some((&state.objects, &state.doors[&state.map], &state.scripts)),
            );
            w.start_placed_player().unwrap();
            w.prepare(&camera, (1280, 720), (0, 0)).unwrap();
            let start = Duration::from_secs(2);
            assert_eq!(reader.player_death_frame(&mut w, start).unwrap(), None);
            let id = npc::tests::actors(&w, script::Event::Dialogue, 1040)[0];
            if poison {
                w.cache.scripts.followers.insert(
                    id.key(),
                    script::party::Follower {
                        scripted: false,
                        leader_level: 1,
                        name: 0,
                        forced: true,
                        waiting: false,
                        dead: false,
                        orders: Default::default(),
                    },
                );
                assert!(w.cache.scripts.following(&id.key()));
            }
            reader.script_kill(&mut w, id, start).unwrap();
            assert!(w.cache.inventory.magick.down(id));
            let mut pc = reader.target(&w, Aim::Player).unwrap();
            let fatigue = pc.stats.as_ref().unwrap().current_fatigue as i32;
            w.cache
                .inventory
                .change_vitals(&mut pc, Channel::Fatigue, fatigue);
            assert!(w.unconscious());
            assert_eq!(reader.player_death_frame(&mut w, start).unwrap(), None);
            w.update_ability_time(80);
            assert!(!w.unconscious());
            let injury = pc.maximum - pc.hp - 1;
            w.cache
                .inventory
                .change_vitals(&mut pc, Channel::Normal, injury);
            if poison {
                w.cache
                    .inventory
                    .change_vitals(&mut pc, Channel::Poison, 50);
                assert_eq!(reader.player_death_frame(&mut w, start).unwrap(), None);
                w.update_ability_time(95);
            } else {
                let harm = w
                    .progression_rules()
                    .spells
                    .iter()
                    .position(|s| s.name == "Harm")
                    .unwrap();
                reader
                    .run_program(&mut w, harm, Aim::Player, start, true, Method::Trap(tile))
                    .unwrap();
            }
            let end = reader.player_death_frame(&mut w, start).unwrap().unwrap();
            assert!(end > start);
            assert!(!w.cache.inventory.combat.player_corpse(start));
            assert!(w.cache.inventory.combat.player_corpse(end));
            assert_eq!(reader.player_death_frame(&mut w, end).unwrap(), Some(end));
            assert_eq!(
                script::death_slides(reader.resources(), w.script_state()).unwrap(),
                [0]
            );
            w.cache.scripts.set_global_flag(2632).unwrap();
            assert_eq!(
                script::death_slides(reader.resources(), w.script_state()).unwrap(),
                [2]
            );
            assert_eq!(original, std::fs::read(&path).unwrap());
        }
        std::fs::remove_dir_all(store.directory()).unwrap();
    }

    #[test]
    fn harm_difficulty_after_resistance_and_once_only_kill_rewards() {
        use crate::content::Difficulty;
        let table = crate::mes::Mes::parse_text(concat!(
            "{1000}{AoE: Tgt_Object}{1001}{Cost: 5}",
            "{1005}{[Begin], Type: Damage, DmgType: Dmg_Normal, Dmg: 3-40, Dmg_Flags: Scaled}"
        ))
        .unwrap();
        let harm = Program::decode(&table, 0).unwrap();
        for (difficulty, strike, casts) in [
            (Difficulty::Easy, 43, 3),
            (Difficulty::Normal, 29, 4),
            (Difficulty::Hard, 22, 6),
        ] {
            let mut inv = Session {
                difficulty,
                ..Default::default()
            };
            let id = OriginalId {
                kind: 2,
                payload: [1; 16],
            };
            let mut t = Target::new(Subject::Mobile(id), (0, 0), None, Kind::Actor);
            t.maximum = 112;
            t.alignment = 50;
            t.resistance[0] = 28;
            t.worth = [160, 160];
            for n in 1..=casts {
                apply_vital(&mut inv, &mut t, &harm.components[0], 100, 0);
                assert_eq!(t.hp, n * strike);
                assert_eq!(inv.magick.down(id), n == casts);
            }
            let xp = inv.character.base[18];
            assert_eq!(xp, 192);
            assert!(inv.character.base[19] < 0);
            assert_eq!(inv.combat_reward(&t, t.health().transition_to(&t), true), 0);
            apply_vital(&mut inv, &mut t, &harm.components[0], 100, 0);
            assert_eq!(inv.character.base[18], xp);
        }
    }

    #[test]
    #[ignore = "requires installed Poison Vapours and character rules"]
    fn installed_m165_poison_vapours_and_immunity() {
        let (mut w, mut r) = npc::tests::scene_at("5011", Some((80, 102)), None);
        let mut pc = r.target(&w, Aim::Player).unwrap();
        let inv = &mut w.cache.inventory;
        // Check the installed Weaken penalty and the curse lookup separately
        // from the numeric stat cap and the character's own starting values.
        let before = inv.statistics();
        inv.rules
            .temporary
            .push((inv.rules.progression.spell_effects[&326].clone(), 5));
        assert_eq!(inv.statistics().attribute_changes[0], -1);
        assert_eq!(inv.statistics().attributes[0], before.attributes[0] - 5);
        inv.rules.temporary.clear();
        let mut awards = crate::content::script::State::default();
        awards
            .curses
            .push(crate::content::script::awards::Award { id: 51, second: 0 });
        inv.restore_awards(&awards);
        assert_eq!(inv.statistics().attribute_changes[..4], [-1; 4]);
        awards.curses.clear();
        inv.restore_awards(&awards);
        assert_eq!(inv.statistics().attribute_changes, before.attribute_changes);
        let vapours = inv.program(11).unwrap();
        for phase in [Phase::Begin, Phase::Maintain] {
            let component = vapours
                .components
                .iter()
                .find(|c| {
                    c.phase == phase
                        && matches!(
                            c.operation,
                            Operation::Vital {
                                heal: false,
                                channel: Channel::Poison,
                                ..
                            }
                        )
                })
                .unwrap();
            let before = pc.poison;
            apply_vital(inv, &mut pc, component, 100, 0);
            assert!(pc.poison > before);
            assert_eq!(pc.poison, inv.statistics().poison_level);
        }
        inv.character.base[2] = 16;
        inv.rules
            .temporary
            .push((inv.rules.progression.spell_effects[&160].clone(), 4));
        assert_eq!(inv.statistics().attributes[2], 20);
        assert_eq!(inv.statistics().poison_level, pc.poison);
        let now = w.game_second;
        w.update_ability_time(now + 120);
        assert_eq!(w.character_statistics().poison_level, 0);
        assert_eq!(w.cache.inventory.character.health_damage, pc.hp + 1);
    }

    #[test]
    fn elemental_damage_survives_reload_and_full_healing_reverses_actor_damage() {
        let mut inv = Session::default();
        let id = inv.state.generated_id();
        let mut target = Target::new(Subject::Mobile(id), (0, 0), None, Kind::Actor);
        target.maximum = 80;
        target.resistance[1] = 50;
        let spell = crate::mes::Mes::parse_text(concat!(
            "{1000}{AoE: Tgt_Object}{1001}{Cost: 3}",
            "{1005}{[Begin], Type: Damage, DmgType: Dmg_Fire, Dmg: 8-32, Dmg_Flags: Scaled}",
            "{1006}{[Begin], Type: Heal, Dmg: 0, Dmg_Flags: Full}"
        ))
        .unwrap();
        let program = Program::decode(&spell, 0).unwrap();
        apply_vital(&mut inv, &mut target, &program.components[0], 100, 25);
        inv.change_vitals(&mut target, Channel::Fatigue, 7);
        inv.change_vitals(&mut target, Channel::Poison, 3);
        inv.magick = serde_json::from_value(serde_json::to_value(&inv.magick).unwrap()).unwrap();
        let mut npc = Character::default();
        inv.apply_actor_changes(id, &mut npc);
        assert_eq!(
            (npc.health_damage, npc.fatigue_damage, npc.base[24]),
            (12, 7, 3)
        );
        apply_vital(&mut inv, &mut target, &program.components[1], 100, 0);
        inv.apply_actor_changes(id, &mut npc);
        assert_eq!(
            (npc.health_damage, npc.fatigue_damage, npc.base[24]),
            (0, 0, 3)
        );
        assert_eq!(inv.character.health_damage, 0);
    }
}
