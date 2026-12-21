//! Original generic grenade and timed device fields select installed damage programs.
use super::*;
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Fuse {
    item: OriginalId,
    map: String,
    tile: Tile,
    spell: usize,
    due: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ground_prototype: Option<u32>,
    #[serde(skip)]
    art: Option<GroundArt>,
}
impl Fuse {
    fn load_art(&mut self, vfs: &mut Vfs) -> Result<(), String> {
        let Some(basic) = self.ground_prototype else {
            return Ok(());
        };
        let proto = crate::prototype::BasicPrototypeId(basic)
            .serialized()
            .ok_or("Invalid armed device prototype")?;
        let obj = objects::Instance::from_prototype(self.item, proto.0, 3);
        let proto = Prototypes::default()
            .get(vfs, &obj)
            .map_err(|e| e.to_string())?;
        let effective = Effective::new(&obj, Some(&proto));
        let frame = mobile::load_prop(
            vfs,
            &mut FrameCache::default(),
            &mut BTreeMap::new(),
            &effective,
            (3, self.tile),
            self.tile,
        )
        .map_err(|e| e.to_string())?;
        self.art = Some(GroundArt {
            asset: frame.asset,
            flat: frame.flat,
        });
        Ok(())
    }
}
impl Session {
    pub(in crate::content::world::inventory) fn restore_fuses(
        &mut self,
        vfs: &mut Vfs,
        catalog: &crate::content::maps::Catalog,
    ) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        for fuse in &mut self.magick.fuses {
            let item = self
                .state
                .changes
                .get(&fuse.item)
                .ok_or("Missing saved device")?;
            let valid = explosive(&item.item) == Some((fuse.spell, false))
                && item.place == Place::Consumed
                && seen.insert(fuse.item);
            if !valid
                || fuse
                    .ground_prototype
                    .is_some_and(|p| p != 4047 || fuse.spell != 176)
            {
                return Err("Invalid armed device".into());
            }
            let region = catalog
                .find(&fuse.map)?
                .files(vfs)
                .map_err(|e| e.to_string())?
                .bounds();
            if region.camera(fuse.tile).is_none() {
                return Err("Armed device outside map".into());
            }
            fuse.load_art(vfs)?;
        }
        Ok(())
    }
}
impl SectorCache {
    pub(in crate::content::world) fn project_fuses(&mut self) {
        let Some((map, reference)) = &self.inventory_context else {
            return;
        };
        for f in &self.inventory.magick.fuses {
            if &f.map == map
                && self.active.contains(&tile_sector_id(f.tile))
                && let Some(art) = &f.art
                && let Some(change) = self.inventory.state.changes.get(&f.item)
                && let Some(raster) = art.raster(f.tile, *reference, change.order)
            {
                self.ordered.push(raster);
            }
        }
    }
}
impl InteractiveWorld {
    pub(in crate::content::world::inventory) fn fuse_deadline(&self) -> Option<u64> {
        self.cache
            .inventory
            .magick
            .fuses
            .iter()
            .filter(|f| {
                f.map == self.map
                    && self
                        .cache
                        .simulation_sectors()
                        .contains(&tile_sector_id(f.tile))
            })
            .map(|f| f.due)
            .min()
    }
}

fn explosive(item: &Item) -> Option<(usize, bool)> {
    if item.category != 14 || item.flags & 0x80 == 0 {
        return None;
    }
    let flags = item.stats.equipment_flags?;
    // intgame dispatches OIF_USE_IS_THROW even on items without OGF_IS_GRENADE.
    let thrown = item.use_is_throw();
    if !thrown && flags & 4 == 0 {
        return None;
    }
    let index = usize::from(!thrown);
    item.stats.spells[index]
        .filter(|&n| n != 10000)
        .map(|n| (n as usize, thrown))
}
impl InventoryReader {
    pub(super) fn select_explosive(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
    ) -> Result<bool, String> {
        let Some(c) = w.cache.inventory.state.changes.get(&id) else {
            return Ok(false);
        };
        let Some((spell, thrown)) = explosive(&c.item) else {
            return Ok(false);
        };
        if w.ability.casting.is_some() || w.cache.inventory.magick.animation_callback_pending() {
            return Err("An action is still in progress".into());
        }
        if c.place != Place::Owned(Owner::Player) {
            return Err("Device must be in the backpack".into());
        }
        let program = w.cache.inventory.program(spell)?;
        if !has(&program.targets, "tgt_obj_radius")
            || !program
                .components
                .iter()
                .any(|c| matches!(c.operation, Operation::Vital { heal: false, .. }))
        {
            return Err("Unsupported device program".into());
        }
        if let Some(reason) = w.incapacity() {
            return Err(reason.into());
        }
        w.cancel_player_route();
        w.ability.selected = Some(Method::Explosive(id));
        w.ability.message = if thrown {
            "Select a location to throw at"
        } else {
            "Select a location for the device"
        }
        .into();
        Ok(true)
    }

    pub(super) fn device_target(
        &mut self,
        w: &InteractiveWorld,
        id: OriginalId,
        aim: Aim,
    ) -> Result<(Tile, usize, bool), String> {
        let inv = &w.cache.inventory;
        let item = &inv
            .state
            .changes
            .get(&id)
            .filter(|c| c.place == Place::Owned(Owner::Player))
            .ok_or("Device is no longer carried")?
            .item;
        let (spell, thrown) = explosive(item).ok_or("Invalid explosive device")?;
        if let Some(reason) = w.incapacity() {
            return Err(reason.into());
        }
        let from = w.cache.player.as_ref().ok_or("Missing player")?.tile();
        let tile = match aim {
            Aim::Tile(tile) => tile,
            // Resolve the original object before converting to coordinates.
            // The blast radius and component filters run only after scatter.
            Aim::Object(_) => {
                let target = self.target(w, aim)?;
                if !target.selectable(spell)
                    || thrown
                        && !target
                            .matches_rules(inv.program(spell)?.object_rules(), &Subject::Player)?
                {
                    return Err("Invalid device target".into());
                }
                target.tile
            }
            Aim::Player => from,
            _ => return Err("Select a location in the world".into()),
        };
        let stats = w.character_statistics();
        let range = if thrown {
            let strength = 50 * i64::from(stats.attributes[0]);
            let reach = if stats.skills[3].training >= 2 {
                strength + strength / 2
            } else {
                strength
            };
            (reach / (item.weight(stats.aptitude) / 10).max(1) / 5).max(1) as u32
        } else {
            1
        };
        if from.0.abs_diff(tile.0).max(from.1.abs_diff(tile.1)) > range
            || !targeting::sees(w, from, tile, false)
        {
            return Err("Device target is out of reach".into());
        }
        inv.combat.check(None, 4, stats.current_fatigue)?;
        Ok((tile, spell, thrown))
    }

    pub(in crate::content::world::inventory) fn use_explosive(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        aim: Aim,
        now: Duration,
    ) -> Result<(String, Value), String> {
        let (tile, spell, thrown) = self.device_target(w, id, aim)?;
        let inv = &w.cache.inventory;
        let item = inv.state.changes[&id].item.clone();
        let from = w.cache.player.as_ref().unwrap().tile();
        let stats = w.character_statistics();
        let program = inv.program(spell)?;
        let mut result = json!({"method":Method::Explosive(id),"spell":spell,"source":item.prototype_source.to_string(),"tile":tile,"radius":program.radius,"item":id.key()});
        if thrown {
            let skill = &stats.skills[3];
            let distance = from.0.abs_diff(tile.0).max(from.1.abs_diff(tile.1));
            let penalty = if skill.training >= 3 {
                0
            } else {
                5 * (i64::from(distance) - i64::from(stats.attributes[5] / 2)).max(0)
            };
            let effectiveness = w
                .cache
                .inventory
                .difficulty
                .adjust(25 + 7 * skill.level + if stats.attributes[4] >= 20 { 10 } else { 0 });
            let rng = &mut w.cache.inventory.skill_random;
            let roll = 1 + rng.below(100) as i64;
            let chance = (i64::from(effectiveness) - penalty).clamp(0, 100);
            let destination = if roll > chance && distance > 0 {
                let radius = ((20 - skill.level) / 5 + 1).max(0).min(distance as i32);
                let (dx, dy) = collision::DIRECTIONS[rng.below(8) as usize];
                (
                    tile.0.saturating_add_signed(dx * radius),
                    tile.1.saturating_add_signed(dy * radius),
                )
            } else {
                tile
            };
            result["throw"] = json!({"roll":roll,"chance":chance,"destination":destination});
            self.throw_device(w, id, spell, [from, destination], now);
        } else {
            // CE trap_use_on_obj and trap_use_at_loc schedule 88 seconds on the game clock.
            let due = w.game_second.saturating_add(88);
            let mut fuse = Fuse {
                item: id,
                map: w.map.clone(),
                tile,
                spell,
                due,
                ground_prototype: (matches!(aim, Aim::Tile(_)) && spell == 176).then_some(4047),
                art: None,
            };
            fuse.load_art(&mut self.vfs)?;
            w.cache.inventory.magick.fuses.push(fuse);
            result["due"] = json!(due);
        }
        let inv = &mut w.cache.inventory;
        inv.state.put(item, Place::Consumed, None);
        result["ap_spent"] = json!(inv.pay_combat_ap(None, 4));
        inv.revision += 1;
        inv.combat
            .log(json!({"event":if thrown{"grenade_thrown"}else{"device_armed"},"result":result}));
        if !thrown {
            w.cache.activate(&w.cache.active.clone());
        }
        Ok((
            if thrown {
                "Grenade thrown"
            } else {
                "Device armed"
            }
            .into(),
            result,
        ))
    }
    pub fn tick_fuses(&mut self, w: &mut InteractiveWorld, second: u64, elapsed: Duration) -> bool {
        if w.fuse_deadline().is_none_or(|due| due > second) {
            return false;
        }
        let mut fired = false;
        for fuse in std::mem::take(&mut w.cache.inventory.magick.fuses) {
            if fuse.map != w.map
                || fuse.due > second
                || !w
                    .cache
                    .simulation_sectors()
                    .contains(&tile_sector_id(fuse.tile))
            {
                w.cache.inventory.magick.fuses.push(fuse);
                continue;
            }
            let result = self.run_program(
                w,
                fuse.spell,
                Aim::Tile(fuse.tile),
                elapsed,
                true,
                Method::Explosive(fuse.item),
            );
            w.cache.inventory.combat.log(json!({"event":"device_detonated","item":fuse.item.key(),"due":fuse.due,"tile":fuse.tile,"result":result}));
            fired = true;
        }
        if fired {
            w.cache.activate(&w.cache.active.clone());
        }
        fired
    }
}
