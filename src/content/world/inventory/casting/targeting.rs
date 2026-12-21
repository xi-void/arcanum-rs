//! Select loaded tiles, objects and actors using the original spell filters.
use super::*;

impl Target {
    // CE magictech_build_aoe_info adds NO_INVULNERABLE except for
    // Unlocking Cantrip, Unseen Force and Divine Magick.
    pub(super) fn selectable(&self, spell: usize) -> bool {
        self.object_flags & 3 == 0
            && (matches!(spell, 1 | 2 | 9) || self.object_flags & 0x0040_0000 == 0)
    }

    fn structure(&mut self, s: &destruction::Structure, cache: &SectorCache) {
        let states = &cache.door_states;
        self.object_flags = s.effective_flags(cache)
            | if s.state(states).busted {
                0x00400000
            } else {
                0
            };
        self.material = s.material;
        self.maximum = s.maximum();
        self.hp = s.state(states).damage;
        self.resistance = s
            .fields
            .resistance
            .unwrap_or_default()
            .map(|v| v.clamp(0, 95));
    }
}

impl InteractiveWorld {
    pub(in crate::content::world::inventory) fn player_target(&self) -> Result<Target, String> {
        let tile = self
            .cache
            .player
            .as_ref()
            .ok_or("Player unavailable")?
            .tile();
        let inv = &self.cache.inventory;
        let mut t = Target::new(Subject::Player, tile, None, Kind::Actor);
        t.actor(&inv.character, &inv.statistics());
        t.object_flags = self
            .cache
            .scripts
            .actor_object_flags("player", t.object_flags);
        // CE object_set_gender_and_race initializes the player voice bank.
        t.sound = inv.character.sound_effect.or_else(|| {
            let stats = t.stats.as_ref()?;
            Some(10 * (stats.gender + 2 * stats.race + 1))
        });
        let (s, c) = inv.magick.flags(&t.subject);
        t.spell |= s;
        t.critter |= c;
        Ok(t)
    }

    pub(in crate::content::world::inventory) fn npc_target(
        &self,
        key: WorldOrder,
        r: &mobile::population::Resident,
        tile: Tile,
    ) -> Result<Target, String> {
        let d = &r
            .prototype
            .as_ref()
            .ok_or("Missing NPC prototype")?
            .defaults;
        let instance = r.instance();
        let (pc, stats) = self.cache.inventory.npc_vitals(r.id, d, &instance);
        let mut t = Target::new(Subject::Mobile(r.id), tile, Some(key), Kind::Actor);
        t.actor(&pc, &stats);
        t.worth = std::array::from_fn(|i| {
            instance
                .field(133 + i)
                .and_then(FieldValue::scalar)
                .map_or(d.xp[i], |n| n as i32)
        });
        t.natural = instance.field(151).map_or(d.natural_damage, |v| {
            std::array::from_fn(|i| {
                v.array_entry(i)
                    .map_or(0, |b| i32::from_le_bytes(b.try_into().unwrap()))
            })
        });
        t.party = self.cache.scripts.following(&r.id.key());
        let f = instance.appearance();
        t.has_dying_script = f
            .dying
            .or(d.appearance.dying)
            .is_some_and(|(script, _)| script > 0);
        t.sound = f.sound_effect.or(d.appearance.sound_effect);
        t.material = f.material.or(d.appearance.material);
        let owner = r.id.key();
        t.object_flags = self
            .cache
            .scripts
            .actor_object_flags(&owner, f.flags.or(d.appearance.flags).unwrap_or(0));
        let off = self.cache.scripts.actor_off(&owner, r.initially_off);
        t.object_flags = (t.object_flags & !0x02) | (u32::from(off) << 1);
        Ok(t)
    }
}

impl InventoryReader {
    /// Validate one pointer candidate without running a cast, scanning an
    /// impact area, preparing gear or advancing any random stream.
    pub(in crate::content::world) fn accepts_aim(
        &mut self,
        w: &InteractiveWorld,
        method: Method,
        aim: Aim,
    ) -> bool {
        match method {
            Method::Spell(id) | Method::Scroll(_, id) => {
                let Ok(p) = w.cache.inventory.program(id) else {
                    return false;
                };
                let Some(player) = &w.cache.player else {
                    return false;
                };
                let from = player.tile();
                if let Aim::Tile(tile) = aim {
                    return w.aims_at_ground(id)
                        && p.check_reach(w, from, tile, false).is_ok()
                        && (!has(&p.targets, "tgt_tile_empty")
                            || has(&p.targets, "tgt_tile_radius_wall")
                            || has(&p.targets, "tgt_tile_radius")
                            || empty(w, from, tile));
                }
                let Ok(t) = self.target(w, aim) else {
                    return false;
                };
                t.selectable(id)
                    && t.matches(&p.targets).unwrap_or(false)
                    && !(p.aggressive && !w.force_attack && (t.party || t.spell & 0x0800_4000 != 0))
                    && !t.incompatible(&w.cache.inventory, id, &p)
                    && p.check_reach(w, from, t.tile, t.kind == Kind::Portal)
                        .is_ok()
            }
            Method::Explosive(id) => self.device_target(w, id, aim).is_ok(),
            Method::Consumable(id) => self.consumable_target(w, id, aim).is_ok(),
            Method::HealingKit(_) => self.healing_target(w, aim).is_ok(),
            Method::Skill(15) => self.discovered_trap(w, aim).is_ok(),
            Method::Skill(5) => matches!(aim, Aim::Object(k) if w.cache.npc(k)
                .is_some_and(|(r, _)| w.check_theft_target(r.id, true).is_ok())),
            Method::PickLocks(_) => matches!(aim, Aim::Object(k) if w.lock_id(k).is_some()),
            Method::ScriptItem(id) => Self::script_item_target(w, id, aim).is_ok(),
            Method::Skill(_) | Method::Trap(_) | Method::ScriptSpell { .. } => false,
        }
    }

    pub(in crate::content::world::inventory) fn target(
        &mut self,
        w: &InteractiveWorld,
        aim: Aim,
    ) -> Result<Target, String> {
        let at = w.cache.player.as_ref().ok_or("Caster unavailable")?.tile();
        let inv = &w.cache.inventory;
        match aim {
            Aim::Player => w.player_target(),
            Aim::Tile(tile) => Ok(Target::new(
                Subject::Tile(w.map.clone(), tile),
                tile,
                None,
                Kind::Tile,
            )),
            Aim::Item(id) => {
                let change = inv
                    .state
                    .changes
                    .get(&id)
                    .filter(|c| matches!(c.place, Place::Owned(Owner::Player) | Place::Equipped(_)))
                    .ok_or("Item is no longer carried")?;
                Ok(Target::new(Subject::Item(id), at, None, Kind::Item)
                    .with_item(change.item.clone()))
            }
            Aim::Object(key) => {
                if let Some((r, tile)) = w.cache.npc(key) {
                    let mut target = w.npc_target(key, r, tile)?;
                    // The RS rule opts in a prototype and verifies its effective
                    // monster ART family. Other occupants of that family keep
                    // their own death behavior.
                    if let Some(art) = r.current_art.value()
                        && art >> 28 == 12
                    {
                        target.vanish_after_fall = self
                            .vanish_rules
                            .as_ref()
                            .and_then(|rules| rules.get(r.prototype_id as i32))
                            .and_then(|species| species.parse::<u32>().ok())
                            == Some((art >> 23) & 31);
                    }
                    return Ok(target);
                }
                if let Some(s) = w.cache.structure(key)
                    && s.category == 3
                    && let destruction::ObjectId::Record(id) = s.id
                {
                    let mut t = Target::new(
                        Subject::Scenery(w.map.clone(), id),
                        s.tile,
                        Some(key),
                        Kind::Scenery,
                    );
                    t.structure(s, &w.cache);
                    return Ok(t);
                }
                let selected = w
                    .cache
                    .target(key)
                    .ok_or("Select an actor, item or portal")?;
                let tile = selected.tile;
                if let interaction::Action::Summon(id) = selected.action {
                    let s = inv.magick.spawn(id).ok_or("Summon expired")?;
                    let (cat, d) = match self.summon_defaults.entry(s.prototype) {
                        std::collections::btree_map::Entry::Occupied(e) => e.get().clone(),
                        std::collections::btree_map::Entry::Vacant(e) => {
                            let (cat, defaults) = spawn_defaults(&mut self.vfs, s.prototype)?;
                            e.insert((cat, Arc::new(defaults))).clone()
                        }
                    };
                    let mut t = Target::new(
                        Subject::Mobile(id),
                        tile,
                        Some(key),
                        if cat == 16 { Kind::Actor } else { Kind::Item },
                    );
                    t.sound = d.appearance.sound_effect;
                    t.material = d.appearance.material;
                    t.object_flags = w
                        .cache
                        .scripts
                        .actor_object_flags(&id.key(), d.appearance.flags.unwrap_or(0));
                    let mut pc = npc_character(&d, None);
                    inv.apply_actor_changes(id, &mut pc);
                    let rules = Rules {
                        temporary: inv.magick.effects(&t.subject, &inv.rules),
                        ..Rules::default()
                    };
                    t.natural = d.natural_damage;
                    t.actor(&pc, &inv.npc_statistics(id, &pc, rules));
                    t.spell |= s.spell_flags | 0x4000;
                    t.critter |= s.critter_flags;
                    return Ok(t);
                }
                if let interaction::Action::Pickup(id) = selected.action {
                    let item = w.records(&mut self.vfs).item(id, &inv.state)?;
                    return Ok(
                        Target::new(Subject::Item(id), tile, Some(key), Kind::Item).with_item(item)
                    );
                }
                let id = w
                    .lock_id(key)
                    .ok_or("The selected object cannot receive this spell")?;
                let (kind, flags, diff, notify) = match &selected.action {
                    interaction::Action::Door(d) => (Kind::Portal, d.flags, d.difficulty, d.notify),
                    interaction::Action::Container(id) => {
                        let c = w.records(&mut self.vfs).container(*id)?;
                        if c.flags & (UNAVAILABLE | CLICK_THROUGH | 0x1000) != 0 {
                            return Err("Unavailable container".into());
                        }
                        (Kind::Container, c.subtype_flags, c.difficulty, c.notify)
                    }
                    _ => return Err("Unsupported object".into()),
                };
                let mut t = Target::new(Subject::Lock(w.map.clone(), id), tile, Some(key), kind);
                t.flags = w.cache.door_states.flags(id, flags);
                t.difficulty = diff;
                t.notify = notify;
                if let Some(s) = w.cache.structure(key) {
                    t.structure(s, &w.cache);
                    if let interaction::Action::Door(door) = &selected.action {
                        t.object_flags = door.object_flags(&w.cache.door_states, t.object_flags);
                    }
                }
                Ok(t)
            }
        }
    }
}
fn distance(a: Tile, b: Tile) -> u32 {
    a.0.abs_diff(b.0).max(a.1.abs_diff(b.1))
}
pub(super) fn sees(w: &InteractiveWorld, from: Tile, to: Tile, portal: bool) -> bool {
    let cell = |t| SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, t);
    collision::sight(from, to, portal, cell)
}
impl Program {
    pub(super) fn object_rules(&self) -> impl Iterator<Item = &str> + Clone {
        self.targets
            .iter()
            .map(String::as_str)
            .filter(|s| !s.starts_with("tgt_tile") && !matches!(*s, "tgt_self" | "tgt_cone"))
    }

    fn check_reach(
        &self,
        w: &InteractiveWorld,
        from: Tile,
        to: Tile,
        portal: bool,
    ) -> Result<(), String> {
        if distance(from, to) > self.range {
            return Err("Target outside spell range".into());
        }
        if !sees(w, from, to, portal) {
            return Err("Target is outside line of sight".into());
        }
        let cell = |t| SectorCache::player_cell(&w.cache.entries, &w.cache.door_states, t);
        if has(&self.targets, "tgt_tile_pathable_to")
            && crate::content::player::path::find(from, to, cell).is_none()
        {
            return Err("Destination is unreachable".into());
        }
        Ok(())
    }
}

fn empty(w: &InteractiveWorld, from: Tile, tile: Tile) -> bool {
    tile != from
        && collision::can_stand(SectorCache::player_cell(
            &w.cache.entries,
            &w.cache.door_states,
            tile,
        ))
        && !w.cache.ordered.iter().any(|r| {
            r.key.1.2 == tile.0
                && r.key.1.1 == tile.1
                && matches!(
                    w.cache.target(r.key).map(|t| &t.action),
                    Some(interaction::Action::Npc(_) | interaction::Action::Summon(_))
                )
        })
}

impl InventoryReader {
    pub(super) fn program_targets(
        &mut self,
        w: &InteractiveWorld,
        spell: usize,
        p: &Program,
        aim: Aim,
        source: &Subject,
    ) -> Result<Vec<Target>, String> {
        let main = self.target(w, aim)?;
        let player_tile = w.cache.player.as_ref().ok_or("Caster unavailable")?.tile();
        let from = match source {
            Subject::Item(_) => main.tile,
            Subject::Tile(_, tile) => *tile,
            _ => player_tile,
        };
        p.check_reach(w, from, main.tile, main.kind == Kind::Portal)?;
        let area = has(&p.targets, "tgt_obj_radius") || has(&p.targets, "tgt_cone");
        let tile_area =
            has(&p.targets, "tgt_tile_radius") || has(&p.targets, "tgt_tile_radius_wall");
        let tile_aim = p.targets.iter().any(|s| s.starts_with("tgt_tile"));
        if tile_aim && main.kind != Kind::Tile && !area {
            return Err("Select a ground tile".into());
        }
        let empty = |tile| empty(w, from, tile);
        let mut targets = vec![];
        if area {
            // target_context_build_list adds the impact location separately,
            // then enumerates objects in the inclusive location_dist square.
            // Device use checked sight on the throw, not again from the blast.
            let device = matches!(source, Subject::Item(_));
            if device && has(&p.targets, "tgt_tile") {
                targets.push(self.target(w, Aim::Tile(main.tile))?);
            }
            let center = if has(&p.targets, "tgt_self") {
                from
            } else {
                main.tile
            };
            if distance(center, player_tile) <= p.radius
                && (device || sees(w, center, player_tile, false))
            {
                let player = self.target(w, Aim::Player)?;
                // target_context_build_list evaluates the inherited target
                // flags for every object, even when aimed at bare ground.
                if player.selectable(spell) && player.matches_rules(p.object_rules(), source)? {
                    targets.push(player)
                }
            }
            for r in &w.cache.ordered {
                let tile = (r.key.1.2, r.key.1.1);
                let structural = w
                    .cache
                    .structure(r.key)
                    .is_some_and(|s| s.eligible(&w.cache));
                if !w.cache.simulates(tile)
                    || distance(center, tile) > p.radius
                    || !structural
                        && !matches!(
                            w.cache.target(r.key).map(|t| &t.action),
                            Some(
                                interaction::Action::Npc(_)
                                    | interaction::Action::Summon(_)
                                    | interaction::Action::Pickup(_)
                            )
                        )
                {
                    continue;
                }
                // CE target.c enumerates the radius square for self-centered TGT_CONE.
                let t = self.target(w, Aim::Object(r.key))?;
                if t.selectable(spell)
                    && t.matches_rules(p.object_rules(), source)?
                    && (device || sees(w, center, tile, t.kind == Kind::Portal))
                {
                    targets.push(t)
                }
            }
        }
        if tile_area {
            let r = i32::try_from(p.radius).map_err(|_| "Area outside loaded world")?;
            // Intersect with loaded sector extents before enumerating possible tiles.
            for id in w.cache.simulation_sectors() {
                let Some(c) = Coordinates::from_id(*id) else {
                    continue;
                };
                let (x, y) = main.tile;
                let (left, top) = (c.x * 64, c.y * 64);
                for ty in
                    top.max(y.saturating_sub(p.radius))..=(top + 63).min(y.saturating_add(p.radius))
                {
                    for tx in left.max(x.saturating_sub(p.radius))
                        ..=(left + 63).min(x.saturating_add(p.radius))
                    {
                        let tile = (tx, ty);
                        if has(&p.targets, "tgt_tile_radius_wall") {
                            let (dx, dy) = match npc::facing(from, main.tile).unwrap_or(0) {
                                1 | 2 => (0, -1),
                                3 => (-1, 0),
                                4 => (-1, 1),
                                5 => (0, 1),
                                6 => (1, 1),
                                7 => (1, 0),
                                _ => (1, -1),
                            };
                            let ax = i64::from(tx) - i64::from(x);
                            let ay = i64::from(ty) - i64::from(y);
                            if ax * dy != ay * dx || ax.abs().max(ay.abs()) > r.into() {
                                continue;
                            }
                        }
                        if !has(&p.targets, "tgt_tile_empty") || empty(tile) {
                            targets.push(self.target(w, Aim::Tile(tile))?)
                        }
                    }
                }
            }
        } else if area
            && !matches!(source, Subject::Item(_))
            && has(&p.targets, "tgt_tile")
            && p.components
                .iter()
                .any(|c| matches!(c.operation, Operation::Summon { .. }))
            && (empty(main.tile)
                || p.components.iter().any(|c| {
                    has(&c.targets, "tgt_tile") && matches!(c.operation, Operation::Summon { .. })
                }))
        {
            targets.push(self.target(w, Aim::Tile(main.tile))?);
        } else if !area {
            if has(&p.targets, "tgt_tile_empty") && !empty(main.tile) {
                return Err("The target tile is occupied".into());
            }
            if !main.matches_from(&p.targets, source)? {
                return Err("Invalid spell target".into());
            }
            targets.push(main);
            // target.c uses object_list_team for TGT_ALL_PARTY_CRITTERS.
            // Controlled actors on the loaded map share the caster's team.
            if has(&p.targets, "tgt_all_party_critters") {
                for raster in &w.cache.ordered {
                    if !matches!(
                        w.cache.target(raster.key).map(|t| &t.action),
                        Some(interaction::Action::Npc(_) | interaction::Action::Summon(_))
                    ) {
                        continue;
                    }
                    let member = self.target(w, Aim::Object(raster.key))?;
                    if (member.spell & 0x08000000 != 0
                        || matches!(member.subject, Subject::Mobile(id) if w.cache.scripts.following(&id.key())))
                        && member.matches_from(&p.targets, source)?
                    {
                        targets.push(member);
                    }
                }
            }
        }
        if targets.is_empty() {
            return Err("No eligible target in the area".into());
        }
        Ok(targets)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn location_and_portal_masks_respect_object_flags() {
        let at = (1, 1);
        let ground = Target::new(Subject::Tile("map".into(), at), at, None, Kind::Tile);
        let mut door = Target::new(
            Subject::Lock("map".into(), LockId::Door((0, 0))),
            at,
            None,
            Kind::Portal,
        );
        let no_wall = ["tgt_obj_no_t_wall".into()];
        assert!(!ground.matches(&no_wall).unwrap());
        assert!(door.matches(&no_wall).unwrap());
        assert!(!door.matches(&["tgt_obj_t_critter".into()]).unwrap());
        assert!(door.selectable(34));
        door.object_flags = 0x0040_0000;
        assert!(!door.selectable(34));
        assert!(door.selectable(1));
        door.object_flags |= 1;
        assert!(!door.selectable(1));
    }
}
