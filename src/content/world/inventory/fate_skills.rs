use super::*;
use crate::content::{magick::Field, vitals::Channel};
use abilities::Aim;

pub(in crate::content::world) struct Theft {
    target: OriginalId,
    critical: bool,
    pending: Option<Attempt>,
}

struct Attempt {
    item: String,
    stealing: bool,
    slot: Option<usize>,
    quantity: Option<u32>,
}

impl Theft {
    pub(in crate::content::world) fn cancel_approach(&mut self) {
        self.pending = None;
    }

    pub(super) fn new(target: OriginalId) -> Self {
        Self {
            target,
            critical: false,
            pending: None,
        }
    }
}

// A purse is a view of the existing NPC gold account. It has no saved item record.
fn purse_id(target: OriginalId) -> OriginalId {
    OriginalId {
        kind: u16::MAX - 1,
        ..target
    }
}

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
    fn roll_basic(
        &mut self,
        fate: Fate,
        base: i32,
        penalty: i32,
        item: Option<&Item>,
    ) -> (bool, bool) {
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
        let mut modifiers = self.rules.pick_modifiers();
        if let Some(item) = item {
            let [base, adjustment, damage] = item.stats.hp;
            let maximum = i64::from(base) + i64::from(adjustment);
            if maximum > 0 {
                modifiers[2] += 50 * i64::from(damage.max(0)) / maximum;
            }
            if item.category == 5 {
                for (modifier, adjustment) in
                    modifiers[1..].iter_mut().zip(item.stats.magic_critical)
                {
                    *modifier += item.stats.adjust_magic(Some(adjustment), self.aptitude());
                }
            }
        }
        let roll = traps::skill_roll(
            &mut self.skill_random,
            effectiveness,
            penalty,
            0,
            modifiers,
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
    assert!(!inv.roll_basic(Fate::PickPocket, 0, 100, None).0);
    assert_eq!(
        inv.roll_basic(Fate::Gambling, opposed(0, 20), 0, None),
        (true, true)
    );
    assert!(!inv.roll_basic(Fate::Gambling, opposed(0, 20), 0, None).0);
    assert_eq!(inv.character.fate_flags, 0);
}

impl InteractiveWorld {
    pub fn close_theft_inventory(&mut self) {
        if self.theft.take().is_some_and(|t| t.pending.is_some())
            && let Some(pc) = &mut self.cache.player
        {
            pc.cancel_route();
        }
    }

    pub fn pick_pocket_open(&self) -> bool {
        self.theft.is_some()
    }

    pub(super) fn stealing_from(&self, id: OriginalId) -> bool {
        self.theft.as_ref().is_some_and(|t| t.target == id)
    }

    pub(super) fn theft_equipment_access(&self, id: OriginalId) -> bool {
        self.theft.as_ref().is_some_and(|t| {
            t.target == id && (t.critical || Fate::PickPocket.active(self.fate_flags()))
        })
    }

    pub(super) fn purse_item(&self, vfs: &mut Vfs, id: OriginalId) -> Result<Option<Item>, String> {
        let balance = self.npc_gold(vfs, &id.key())?;
        if balance == 0 {
            return Ok(None);
        }
        let mut coins =
            Session::prototype_item(vfs, &mut FrameCache::default(), purse_id(id), 9076, 8)?;
        coins.stats.quantity = Some(balance);
        coins.flags &= !ITEM_NO_DISPLAY;
        Ok(Some(coins))
    }

    pub(super) fn npc_sheet(
        &self,
        id: OriginalId,
    ) -> Result<(Character, CharacterStatistics), String> {
        let key = self.actor_order(id).ok_or("Character has left the map")?;
        let (npc, _) = self.cache.npc(key).ok_or("Select a character")?;
        Ok(self.cache.inventory.npc_vitals(
            id,
            &npc.prototype
                .as_ref()
                .ok_or("Missing character prototype")?
                .defaults,
            &npc.instance(),
        ))
    }

    pub(super) fn check_theft_target(&self, id: OriginalId, opening: bool) -> Result<(), String> {
        let (npc, target) = self.npc_sheet(id)?;
        if npc.critter_flags2 & 0x80 != 0
            || npc.critter_flags & (0x20000000 | 8) != 0
            || npc.spell_flags & 0x10000 != 0
        {
            return Err("You cannot pickpocket this creature".into());
        }
        if opening && self.corpse_tile(id).is_some() {
            return Ok(());
        }
        let key = self.actor_order(id).ok_or("Character has left the map")?;
        let (record, tile) = self.cache.npc(key).ok_or("Select a character")?;
        let pc = self.cache.player.as_ref().ok_or("Missing player")?;
        let (spell, flags) = self.player_flags();
        let object_flags = Effective::new(&record.instance(), record.prototype.as_deref())
            .flags
            .value()
            .unwrap_or_default();
        let perception = self.character_statistics().attributes[5];
        if self.incapacity().is_some()
            || target.current_health <= 0
            || self
                .cache
                .scripts
                .actor_off(&id.key(), record.initially_off)
            || opening
                && (flags & (0x80 | 0x1000) != 0
                    || (npc.spell_flags & 1 != 0 || object_flags & 0x200 != 0)
                        && perception < 20
                        && spell & 0x200 == 0
                    || !combat::reachable(self, pc.tile(), tile, perception.clamp(1, 10) as u32))
        {
            return Err("Select a living character in sight".into());
        }
        Ok(())
    }

    pub(super) fn theft_participants(&self, from: &str, to: &str) -> bool {
        self.theft.as_ref().is_some_and(|t| {
            (from == "player" && parse_id(to) == Ok(t.target))
                || (parse_id(from) == Ok(t.target) && to == "player")
        })
    }

    fn caught_thief(&mut self, vfs: &mut Vfs, id: OriginalId, item: &Item) {
        use crate::content::script::{
            Actor, Attachment, Event, Invocation, ItemUse, Outcome, Script,
        };
        let Some((npc, tile)) = self.actor_order(id).and_then(|k| self.cache.npc(k)) else {
            return;
        };
        let instance = npc.instance();
        let fields = Effective::new(&instance, npc.prototype.as_deref()).appearance;
        let npc_flags = instance
            .field(128)
            .and_then(FieldValue::scalar)
            .or_else(|| npc.prototype.as_ref()?.defaults.npc_flags);
        let npc_name = instance
            .field(21)
            .and_then(FieldValue::scalar)
            .or_else(|| Some(npc.prototype.as_ref()?.defaults.object_name));
        let victim = id.key();
        let pc = self.cache.player.as_ref().map(Player::tile);
        let follower = self.follower_orders(id).is_some();
        let mut attack = !follower;
        for (event, owner, triggerer, handler, locations) in [
            (
                Event::CaughtThief,
                "player",
                Actor::Npc(id, npc_name),
                self.cache.inventory.character.caught_thief_script,
                [Some(tile), pc],
            ),
            (
                Event::CatchingThiefPc,
                victim.as_str(),
                Actor::Player,
                fields.theft_events.map(|events| events[0]),
                [pc, Some(tile)],
            ),
        ] {
            let (mut script, initial) = handler.unwrap_or_default();
            let state = &self.cache.scripts;
            if let Some(replacement) = state
                .replacements
                .get(owner)
                .and_then(|events| events.get(&event))
            {
                script = *replacement;
            }
            if script <= 0
                || state
                    .detached
                    .get(owner)
                    .is_some_and(|events| events.contains(&event))
            {
                continue;
            }
            let result = (|| -> Result<bool, String> {
                let mut staged = self.cache.scripts.clone();
                let mut facts = self.script_inventory(vfs, &victim, None)?;
                facts.item_use = Some(ItemUse {
                    extra: Some((item.id.key(), Some(item.stats.name))),
                    ..Default::default()
                });
                staged.interaction = Some(facts);
                let attachment = Attachment {
                    owner: owner.into(),
                    event,
                    script,
                    initial,
                };
                let program = Script::load(vfs, script)?;
                let outcome = program
                    .execute_in(
                        vfs,
                        &Invocation {
                            attachment: &attachment,
                            triggerer,
                            position: 0,
                            hour: self.cache.hour,
                            follows_player: Some(follower),
                            npc_flags,
                            locations,
                            met: Some(staged.met_npcs.contains(&victim)),
                        },
                        &mut staged,
                    )
                    .map_err(|e| format!("{}: {e}", program.source))?
                    .outcome;
                self.commit_script_inventory(vfs, &victim, &mut staged)?;
                self.cache.replace_scripts(staged);
                Ok(matches!(outcome, Outcome::Return { run_default: true }))
            })();
            self.cache.inventory.combat.log(json!({"event":event,"owner":owner,"script":script,"extra":item.id,"default":result.as_ref().ok(),"fault":result.as_ref().err()}));
            if event == Event::CatchingThiefPc {
                attack &= result.unwrap_or(false);
            }
        }
        if attack {
            self.cache.inventory.combat.provoke(id);
        }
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
        let theft = self.theft.as_ref().ok_or("Pick Pocket is closed")?;
        if theft.pending.is_some() {
            return Err("A Pick Pocket attempt is in progress".into());
        }
        let id = theft.target;
        self.check_theft_target(id, false)?;
        let (_, tile) = self
            .cache
            .npc(self.actor_order(id).ok_or("Character has left the map")?)
            .ok_or("Select a character")?;
        let from = self.inventory_owner(from)?;
        let to = self.inventory_owner(to)?;
        let purse = key == purse_id(id).key() && from == self.actor_owner(id);
        let item = if purse {
            self.purse_item(vfs, id)?.ok_or("The purse is empty")?
        } else {
            self.records(vfs)
                .item(parse_id(key)?, &self.cache.inventory.state)?
        };
        let current = self.cache.inventory.state.place(&item);
        let worn = match current {
            Place::WornBy(_, who, slot) if *who == id && from == self.actor_owner(id) => {
                Some(*slot)
            }
            _ => None,
        };
        if worn.is_some() && !self.theft_equipment_access(id) {
            return Err(
                "A Pick Pocket critical success is required to reach worn equipment".into(),
            );
        }
        if !purse && current != &Place::Owned(from.clone()) && worn.is_none() {
            return Err("Item is not held by the selected owner".into());
        }
        check_move(&item, &self.cache.inventory.state)?;
        check_removal(&item)?;
        let stats = self.character_statistics();
        let rank = stats.skills[5];
        let (npc, target) = self.npc_sheet(id)?;
        let flags = self.player_flags().1 | self.cache.inventory.rules.temporary_critter;
        let injury = if flags & 0x200 != 0 {
            50
        } else if flags & 0x100 != 0 {
            20
        } else {
            0
        };
        let awareness = if npc.critter_flags & 0x40 != 0 || target.current_fatigue <= 0 {
            50
        } else if npc.critter_flags & 0x20 != 0 || self.cache.inventory.combat.prone(id) {
            30
        } else if npc.critter_flags & 0x1000 != 0 {
            50
        } else {
            0
        };
        let cells = item.footprint.cells;
        let penalty = injury + 30 * i32::from(flags & 0x80 != 0) - awareness
            + (5 * cells[0] * cells[1]) as i32 / if rank.training >= 2 { 2 } else { 1 }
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
        if !combat::reachable(
            self,
            self.cache.player.as_ref().ok_or("Missing player")?.tile(),
            tile,
            1,
        ) {
            let actor = self.actor_order(id).ok_or("Character has left the map")?;
            self.cache
                .approach_adjacent(actor, false)
                .filter(|n| *n > 0)
                .ok_or("Cannot reach the target")?;
            self.theft.as_mut().expect("active theft").pending = Some(Attempt {
                item: key.into(),
                stealing,
                slot,
                quantity,
            });
            return Ok(json!({"approaching":true,"target":id.key()}));
        }
        self.exchange(|w| {
            let (success, critical) = w.cache.inventory.roll_basic(
                Fate::PickPocket,
                opposed(rank.level, target.attributes[5]),
                penalty,
                Some(&item),
            );
            let mut result = if success {
                if purse {
                    let mut coins = item.clone();
                    let qty = quantity.ok_or("Missing purse quantity")?;
                    coins.id = w.cache.inventory.state.generated_id();
                    coins.stats.quantity = Some(qty);
                    let next = w.cache.inventory.state.next_item_counter()?;
                    w.adjust_npc_gold(vfs, &id.key(), -i64::from(qty))?;
                    w.cache.inventory.state.next_generated = next;
                    w.place_item(vfs, coins, Move::Grant(slot), w.cache.hour, None)?
                } else if !stealing && item.category == 8 {
                    let qty = quantity.ok_or("Missing coin quantity")?;
                    let remaining = item.stats.quantity.unwrap_or(0) - qty;
                    let mut coins = item.clone();
                    coins.stats.quantity = Some(remaining);
                    let cell = w
                        .cache
                        .inventory
                        .state
                        .changes
                        .get(&coins.id)
                        .and_then(|c| c.slot);
                    w.adjust_npc_gold(vfs, &id.key(), i64::from(qty))?;
                    w.cache.inventory.state.put(
                        coins,
                        if remaining == 0 {
                            Place::Spent
                        } else {
                            Place::Owned(from)
                        },
                        cell.filter(|_| remaining != 0),
                    );
                    json!({"id":key,"quantity":qty,"remaining_quantity":remaining})
                } else {
                    w.move_item(
                        vfs,
                        key,
                        Move::Transfer(from, to, slot, Access::Theft),
                        w.cache.hour,
                        quantity,
                    )?
                }
            } else {
                json!({})
            };
            if success && stealing {
                w.cache.inventory.record_theft(id, target.alignment);
            }
            if success && critical {
                w.theft.as_mut().expect("active theft").critical = true;
            }
            let detected = !success
                && (stealing || rank.training < 3)
                && (critical
                    || rank.training == 0
                        && w.cache.inventory.skill_random.below(20)
                            < target.attributes[5].max(0) as u64);
            if detected {
                w.close_theft_inventory();
                w.caught_thief(vfs, id, &item);
            }
            w.ability.message = if detected {
                "Caught!"
            } else if !success {
                "You fail."
            } else if critical {
                "Critical success!"
            } else {
                "You succeed."
            }
            .into();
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
    pub(super) fn open_pick_pocket(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
    ) -> Result<(), String> {
        self.prepare_gear(w, id)?;
        let owner = w.actor_owner(id);
        let layout = w
            .records(&mut self.vfs)
            .layout(&w.cache.inventory.state, &owner, None)?;
        // CE redraw_inven(true) reveals gold and ammunition on initial display.
        for (id, mut item) in layout.items {
            if matches!(item.category, 6 | 8)
                && item.flags & ITEM_NO_DISPLAY != 0
                && let Some(&(slot, _)) = layout.grid.items.get(&id)
            {
                item.flags &= !ITEM_NO_DISPLAY;
                w.cache
                    .inventory
                    .state
                    .put(item, Place::Owned(owner.clone()), Some(slot));
            }
        }
        if let Some((_, tile)) = w.actor_order(id).and_then(|key| w.cache.npc(key))
            && let Some(pc) = &mut w.cache.player
            && let Some(dir) = npc::facing(pc.tile(), tile)
        {
            pc.set_facing(dir);
        }
        w.theft = Some(Theft::new(id));
        w.container_request = Some(id);
        Ok(())
    }

    pub(super) fn finish_theft_approach(&mut self, w: &mut InteractiveWorld) -> bool {
        if w.player_moving() {
            return false;
        }
        let Some((id, attempt)) = w
            .theft
            .as_mut()
            .and_then(|t| t.pending.take().map(|a| (t.target, a)))
        else {
            return false;
        };
        let adjacent = w
            .actor_order(id)
            .and_then(|key| w.cache.npc(key))
            .is_some_and(|(_, tile)| {
                w.cache
                    .player
                    .as_ref()
                    .is_some_and(|pc| combat::reachable(w, pc.tile(), tile, 1))
            });
        if !adjacent {
            w.ability_feedback("Cannot reach the target".into());
            return true;
        }
        let target = id.key();
        let (from, to) = if attempt.stealing {
            (target.as_str(), "player")
        } else {
            ("player", target.as_str())
        };
        let result = w.pick_pocket(
            &mut self.vfs,
            &attempt.item,
            from,
            to,
            attempt.slot,
            attempt.quantity,
        );
        match result {
            Ok(report) => w.ability.last = Some(report),
            Err(reason) => w.ability_feedback(reason),
        }
        true
    }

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
            let (success, critical) = w.cache.inventory.roll_basic(
                Fate::Gambling,
                opposed(pc.level, merchant.level),
                0,
                None,
            );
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

    pub(super) fn healing_target(
        &mut self,
        w: &InteractiveWorld,
        aim: Aim,
    ) -> Result<casting::Target, String> {
        if let Some(reason) = w.incapacity() {
            return Err(reason.into());
        }
        let target = self.target(w, aim)?;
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
        Ok(target)
    }

    pub(super) fn use_healing_kit(
        &mut self,
        w: &mut InteractiveWorld,
        id: OriginalId,
        aim: Aim,
    ) -> Result<(String, Value), String> {
        let mut target = self.healing_target(w, aim)?;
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
        let (success, mut critical) = inv.roll_basic(Fate::Heal, 5 * rank.level, -bonus, None);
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
            if critical && target.subject == casting::Subject::Player && inv.character.scars > 0 {
                inv.character.scars -= 1;
                inv.refresh_magick();
            }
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
