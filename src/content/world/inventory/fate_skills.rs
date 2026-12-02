use super::*;
use crate::content::{magick::Field, vitals::Channel};
use abilities::Aim;

/// CE basic_skill_vs. The two end points are outside the lookup table.
fn opposed(level: i32, opponent: i32) -> i32 {
    const CHANCE: [i32; 19] = [
        13, 16, 19, 22, 26, 30, 34, 38, 42, 47, 52, 56, 61, 65, 68, 72, 75, 78, 81,
    ];
    match level - opponent {
        ..=-10 => 0,
        10.. => 100,
        delta => CHANCE[(delta + 9) as usize],
    }
}

impl Item {
    pub(super) fn healing_kit(&self) -> bool {
        self.category == 14
            && self.stats.equipment_flags.unwrap_or(0) & 8 != 0
            && self.flags & 0x180 == 0x180
            && item_visible(self)
            && self.effective.appearance.use_script.unwrap_or(0) == 0
    }
}

impl Session {
    fn roll_basic(&mut self, fate: Fate, base: i32, penalty: i32) -> (bool, bool) {
        let extraordinary = self.statistics().attributes[4] >= 20;
        let effectiveness = self
            .difficulty
            .adjust(base + i32::from(extraordinary) * 10)
            .clamp(0, 95);
        let reserved = (fate == Fate::Gambling).then(|| {
            let current = self
                .character
                .gambling_roll
                .unwrap_or_else(|| 1 + self.skill_random.below(100) as u8);
            self.character.gambling_roll = Some(1 + self.skill_random.below(100) as u8);
            current
        });
        let roll = traps::skill_roll(
            &mut self.skill_random,
            effectiveness,
            penalty,
            0,
            self.rules.pick_modifiers(),
            reserved,
        );
        if self.character.resolve_fate(fate) {
            (true, true)
        } else {
            roll
        }
    }
}

#[cfg(test)]
#[test]
fn fate_gambling_forces_only_the_committed_competitive_roll() {
    let mut inv = Session::default();
    inv.character.base[20] = 1;
    inv.character.set_fate(Fate::Gambling, true).unwrap();
    assert!(!inv.roll_basic(Fate::PickPocket, 0, 100).0);
    assert_eq!(
        inv.roll_basic(Fate::Gambling, opposed(0, 20), 0),
        (true, true)
    );
    assert!(!inv.roll_basic(Fate::Gambling, opposed(0, 20), 0).0);
    assert_eq!(inv.character.fate_flags, 0);
}

impl InteractiveWorld {
    pub fn close_theft_inventory(&mut self) {
        self.theft_target = None;
    }

    pub(super) fn check_theft_target(&self, id: OriginalId) -> Result<(), String> {
        let key = self.actor_order(id).ok_or("Character has left the map")?;
        let (_, tile) = self.cache.npc(key).ok_or("Select a character")?;
        let pc = self.cache.player.as_ref().ok_or("Missing player")?;
        if self.unconscious()
            || self.corpse_tile(id).is_some()
            || !combat::reachable(self, pc.tile(), tile, 1)
        {
            return Err("Stand beside a living character".into());
        }
        Ok(())
    }

    pub(super) fn theft_participants(&self, from: &str, to: &str) -> bool {
        self.theft_target.is_some_and(|id| {
            (from == "player" && to == id.key()) || (from == id.key() && to == "player")
        })
    }

    pub(super) fn pick_pocket(
        &mut self,
        vfs: &mut Vfs,
        key: &str,
        from: &str,
        to: &str,
        slot: Option<usize>,
        quantity: Option<u32>,
    ) -> Result<Value, String> {
        let id = self.theft_target.ok_or("Pick Pocket is closed")?;
        self.check_theft_target(id)?;
        let from = self.inventory_owner(from)?;
        let to = self.inventory_owner(to)?;
        let item = self
            .records(vfs)
            .item(parse_id(key)?, &self.cache.inventory.state)?;
        let current = self.cache.inventory.state.place(&item);
        let worn = match current {
            Place::WornBy(_, who, slot) if *who == id && from == self.actor_owner(id) => {
                Some(*slot)
            }
            _ => None,
        };
        if current != &Place::Owned(from.clone()) && worn.is_none() {
            return Err("Item is not held by the selected owner".into());
        }
        check_move(&item, &self.cache.inventory.state)?;
        let stats = self.character_statistics();
        let rank = stats.skills[5];
        let (npc, _) = self.cache.npc(self.actor_order(id).unwrap()).unwrap();
        let (_, target) = self.cache.inventory.npc_vitals(
            id,
            &npc.prototype
                .as_ref()
                .ok_or("Missing character prototype")?
                .defaults,
            &npc.instance(),
        );
        let cells = item.footprint.cells;
        let penalty = (5 * cells[0] * cells[1]) as i32 / if rank.training >= 2 { 2 } else { 1 }
            + worn.map_or(0, |s| {
                [50, 30, 30, 30, 70, 70, 1000, 1000, 1000][s as usize]
            });
        let stealing = to == Owner::Player;
        let limit = if item.category == 8 { 100 } else { 20 };
        let quantity = match (item.stats.quantity, quantity) {
            (Some(total), requested) if matches!(item.category, 6 | 8) => {
                Some(requested.unwrap_or(total.min(limit)).min(limit))
            }
            (_, quantity) => quantity,
        };
        if quantity.is_some_and(|n| n == 0 || item.stats.quantity.is_none_or(|total| total < n)) {
            return Err("Invalid quantity".into());
        }
        self.cache
            .inventory
            .combat
            .check(None, 4, stats.current_fatigue)?;
        self.exchange(|w| {
            let (success, critical) = w.cache.inventory.roll_basic(
                Fate::PickPocket,
                opposed(rank.level, target.attributes[5]),
                penalty,
            );
            let mut result = if success {
                w.move_item(
                    vfs,
                    key,
                    Move::Transfer(from, to, slot, Access::Theft),
                    w.cache.hour,
                    quantity,
                )?
            } else {
                json!({})
            };
            if success && stealing {
                w.cache.inventory.record_theft(id, target.alignment);
            }
            let detected = !success
                && (critical
                    || rank.training == 0
                        && w.cache.inventory.skill_random.below(20)
                            < target.attributes[5].max(0) as u64);
            if detected {
                w.theft_target = None;
                w.cache.inventory.combat.provoked = Some(id);
            }
            w.cache.inventory.pay_combat_ap(None, 4);
            w.cache.inventory.revision += 1;
            result["success"] = json!(success);
            result["critical"] = json!(critical);
            result["detected"] = json!(detected);
            Ok(result)
        })
    }
}

impl InventoryReader {
    pub fn gamble(&mut self, w: &mut InteractiveWorld, key: &str) -> Result<Value, String> {
        const LIMIT: [u32; 21] = [
            0, 25, 50, 75, 100, 150, 200, 250, 300, 400, 500, 600, 700, 900, 1100, 1300, 1500,
            2000, 3000, 4000, 5000,
        ];
        let trade = w.trade.as_ref().ok_or("Trading is closed")?;
        let npc = trade.npc.clone();
        let stock = trade.stock.clone();
        let id = parse_id(&npc)?;
        let target = self.target(w, Aim::Object(w.actor_order(id).ok_or("Missing merchant")?))?;
        let merchant = target.stats.ok_or("Missing merchant statistics")?.skills[8];
        if merchant.points == 0 {
            return Err("Merchant does not gamble".into());
        }
        let pc = w.character_statistics().skills[8];
        let item = w
            .records(&mut self.vfs)
            .item(parse_id(key)?, &w.cache.inventory.state)?;
        if w.cache.inventory.state.place(&item) != &Place::Owned(stock.clone()) {
            return Err("Select a merchant item".into());
        }
        let (price, _) = w.quote(&item, true)?;
        if price > LIMIT[pc.level.clamp(0, 20) as usize] * if pc.training > 0 { 2 } else { 1 } {
            return Err("Item is too expensive for your Gambling skill".into());
        }
        if u64::from(price) > w.inventory_counters()[0] {
            return Err("Insufficient gold for the wager".into());
        }
        let quantity = item.stats.quantity.map(|_| 1);
        w.exchange(|w| {
            let (success, critical) =
                w.cache
                    .inventory
                    .roll_basic(Fate::Gambling, opposed(pc.level, merchant.level), 0);
            if success {
                w.move_item(
                    &mut self.vfs,
                    key,
                    Move::Transfer(stock, Owner::Player, None, Access::Trade),
                    w.cache.hour,
                    quantity,
                )?;
            } else {
                w.adjust_player_gold(&mut self.vfs, -i64::from(price))?;
                w.adjust_npc_gold(&mut self.vfs, &npc, i64::from(price))?;
            }
            w.cache.inventory.revision += 1;
            Ok(json!({"success":success,"critical":critical,"stake":price}))
        })
    }

    pub(super) fn use_healing_kit(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        aim: Aim,
    ) -> Result<(String, Value), String> {
        if let Some(reason) = w.incapacity() {
            return Err(reason.into());
        }
        let mut target = self.target(w, aim)?;
        if target.kind != casting::Kind::Actor
            || target.hp >= target.maximum
            || !combat::reachable(
                w,
                w.cache.player.as_ref().ok_or("Missing player")?.tile(),
                target.tile,
                1,
            )
        {
            return Err("Select a living character within reach".into());
        }
        let inv = &mut w.cache.inventory;
        let item = &inv
            .state
            .changes
            .get(&id)
            .filter(|c| c.place == Place::Owned(Owner::Player) && c.item.healing_kit())
            .ok_or("Select a carried healing kit")?
            .item;
        let charges = item.stats.uses_remaining;
        let bonus = item.stats.usage_bonus;
        let stats = inv.statistics();
        inv.combat.check(None, 4, stats.current_fatigue)?;
        let rank = stats.skills[10];
        let (success, mut critical) = inv.roll_basic(Fate::Heal, 5 * rank.level, -bonus);
        let mut healed = 0;
        if success {
            let max = (if rank.training > 0 {
                rank.level * 3 / 2
            } else {
                rank.level
            })
            .max(1);
            critical |= rank.training == 3;
            let heal = if critical {
                max
            } else {
                1 + inv.skill_random.below(max as u64) as i32
            };
            healed = heal.min(target.hp);
            inv.change_vitals(&mut target, Channel::Normal, -heal);
            if critical
                && let Some(mask) = [0x80, 0x200, 0x100, 0x400]
                    .into_iter()
                    .find(|m| target.critter & m != 0)
            {
                inv.permanent_flags(&target.subject, Field::Critter, mask, false);
            }
        } else if rank.training >= 2 {
            critical = false;
        }
        let remaining = charges
            .saturating_sub(if !success && critical { 5 } else { 1 })
            .max(0);
        let kit = inv.state.changes.get_mut(&id).unwrap();
        kit.item.stats.uses_remaining = remaining;
        if remaining == 0 {
            let used = kit.item.clone();
            inv.state.put(used, Place::Consumed, None);
        }
        inv.pay_combat_ap(None, 4);
        inv.revision += 1;
        Ok((
            if success {
                format!("Healed {healed} HP")
            } else {
                "Healing failed".into()
            },
            json!({"success":success,"critical":critical,"charges":remaining,"healed":healed}),
        ))
    }
}
