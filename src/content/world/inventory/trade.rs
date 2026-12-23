//! Merchant terms and inventory operations used by dialogue and barter.
use super::*;
use crate::content::dialogue::ItemService;
use crate::content::script::{Actor, Attachment, Event, Invocation, Local, Outcome, Script};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod repair;

pub(in crate::content::world) type Accounts = BTreeMap<String, BTreeMap<String, Account>>;

// CE spell_money(SPELL_DIVINE_MAGICK). Haggle and reaction do not affect spell services.
const IDENTIFICATION_COST: u32 = 100;

pub(in crate::content::world) struct Service {
    pub(in crate::content::world) npc: String,
    pub(in crate::content::world) response: usize,
    pub(in crate::content::world) destination: i32,
    quote: String,
    refusal: String,
    insufficient: String,
    repair: Option<Repair>,
    pub(in crate::content::world) portrait: Option<Arc<LoadedFrame>>,
}

struct Repair {
    retail: i32,
    haggle: i32,
    training: u32,
    effectiveness: i32,
    broken: String,
}

impl Service {
    pub(in crate::content::world) fn kind(&self) -> ItemService {
        if self.repair.is_some() {
            ItemService::Repair
        } else {
            ItemService::Identify
        }
    }

    pub(super) fn price(&self, item: &Item) -> Result<u32, &str> {
        let Some(repair) = &self.repair else {
            return (!item.identified())
                .then_some(IDENTIFICATION_COST)
                .ok_or(&self.refusal);
        };
        // CE sub_578760 uses full damage for broken items, which store zero
        // damage. Halve the resale value before scaling by the damage ratio.
        let maximum = item.maximum_hp();
        let damage = if item.broken() {
            if repair.training != 3 {
                return Err(&repair.broken);
            }
            maximum
        } else {
            item.stats.hp[2]
        };
        if maximum == 0 || damage <= 0 {
            return Err(&self.refusal);
        }
        let value = resale_value(item.worth(), repair.retail, repair.haggle, item.stats.hp);
        let price = i128::from(damage) * (value / 2) / i128::from(maximum);
        u32::try_from(price.max(2)).map_err(|_| "Repair price exceeds currency limit")
    }

    pub(super) fn offer(&self, item: &Item) -> String {
        match self.price(item) {
            Ok(price) => self.quote.replace("%d", &price.to_string()),
            Err(reason) => reason.to_owned(),
        }
    }
}

impl InventoryReader {
    pub(in crate::content::world) fn prepare_item_service(
        &mut self,
        world: &InteractiveWorld,
        session: &crate::content::dialogue::Conversation,
        response: usize,
        destination: i32,
        kind: ItemService,
    ) -> Result<Service, String> {
        let provider = parse_id(&session.target)?;
        let terms = world
            .actor_records(&mut self.vfs, provider)
            .npc_inventory(provider)?;
        let portrait = terms.portrait.and_then(|n| {
            self.sheet_art(world.progression_rules().interface.get(&n)?, 0)
                .ok()
        });
        let player = world.character_statistics();
        let mut message = |start| session.item_service_message(&mut self.vfs, &player, start);
        let (quote, refusal, repair) = match kind {
            ItemService::Identify => (message(5800)?, message(5700)?, None),
            ItemService::Repair => {
                let key = world.active_npc(&session.target)?;
                let (npc, _) = world.cache.npc(key).ok_or("Repair provider unavailable")?;
                let proto = npc
                    .prototype
                    .as_ref()
                    .ok_or("Missing repair provider prototype")?;
                let inv = &world.cache.inventory;
                let (_, stats) = inv.npc_vitals(provider, &proto.defaults, &npc.instance());
                let rank = stats.skills[12];
                // Difficulty modifies player Haggle, never the NPC's Repair skill.
                let haggle = 4 * player.skills[9].level
                    + 10
                    + if player.attributes[4] >= 20 { 10 } else { 0 };
                let repair = Repair {
                    retail: terms.retail,
                    haggle: inv.difficulty.adjust(haggle).clamp(0, 95),
                    training: rank.training,
                    effectiveness: (4 * rank.level
                        + if stats.attributes[4] >= 20 { 10 } else { 0 })
                    .clamp(0, 95),
                    broken: message(5900)?,
                };
                (message(6100)?, message(6000)?, Some(repair))
            }
        };
        Ok(Service {
            npc: session.target.clone(),
            response,
            destination,
            quote,
            refusal,
            repair,
            insufficient: message(2000)?,
            portrait,
        })
    }

    pub fn identify_item(&mut self, world: &mut InteractiveWorld, key: &str) -> Result<(), String> {
        self.pay_for_item_service(world, key, ItemService::Identify)
    }

    pub fn pay_for_item_service(
        &mut self,
        world: &mut InteractiveWorld,
        key: &str,
        kind: ItemService,
    ) -> Result<(), String> {
        let service = world
            .item_service
            .as_ref()
            .filter(|s| s.kind() == kind)
            .ok_or(match kind {
                ItemService::Identify => "Identification service is closed",
                ItemService::Repair => "Repair service is closed",
            })?;
        world.active_npc(&service.npc)?;
        let id = parse_id(key)?;
        let change = world
            .cache
            .inventory
            .state
            .changes
            .get(&id)
            .filter(|c| {
                matches!(c.place, Place::Owned(Owner::Player) | Place::Equipped(_))
                    && item_visible(&c.item)
            })
            .ok_or("Select a carried item")?;
        let price = service.price(&change.item)?;
        if world.inventory_counters()[0] < u64::from(price) {
            return Err(service.insufficient.clone());
        }
        let repair = service
            .repair
            .as_ref()
            .map(|r| (r.training, r.effectiveness));
        let npc = service.npc.clone();
        world.exchange(|w| {
            w.adjust_player_gold(&mut self.vfs, -i64::from(price))?;
            w.adjust_npc_gold(&mut self.vfs, &npc, i64::from(price))?;
            let item = &mut w
                .cache
                .inventory
                .state
                .changes
                .get_mut(&id)
                .ok_or("Selected item unavailable")?
                .item;
            if let Some((training, effectiveness)) = repair {
                // CE skill_perform_repair_service forces success, not full HP.
                let points = item.repair_points(effectiveness).max(1);
                item.apply_repair(points, training, false);
            } else {
                item.identify();
            }
            Ok(())
        })
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(in crate::content::world) struct Account {
    pub(super) gold: u32,
    pub(super) reaction_delta: i32,
}

pub(in crate::content::world) struct Merchant {
    pub(in crate::content::world) npc: String,
    pub(super) stock: Owner,
    pub(in crate::content::world) response: usize,
    pub(in crate::content::world) destination: i32,
    name: String,
    retail: i32,
    pub(in crate::content::world) reaction: i32,
    predicate: Option<(Script, Attachment)>,
    portrait: Option<Arc<LoadedFrame>>,
    fence: bool,
    buy_all: bool,
    buys: BTreeSet<u32>,
    sources: Vec<u32>,
    buy_list: Option<String>,
}

pub(super) struct NpcInventory {
    predicate: (i32, Local),
    pub(super) portrait: Option<i32>,
    gold: u32,
    retail: i32,
    flags: u32,
    pub(super) substitute: Option<OriginalId>,
    pub(super) source: u32,
    stock_source: u32,
    audience: crate::content::reputation::Audience,
}

impl NpcInventory {
    pub(super) fn restock_owner(&self, merchant: OriginalId) -> Option<OriginalId> {
        // A generator is a template. Only its live copy can open barter.
        (self.stock_source != 0 && self.flags & 0x80000 == 0)
            .then_some(self.substitute.unwrap_or(merchant))
    }
}

impl InventoryReader {
    pub fn open_starting_shop(
        &mut self,
        world: &mut InteractiveWorld,
    ) -> Result<Option<String>, String> {
        let Some(npc) = world
            .cache
            .entries
            .values()
            .flat_map(|(sector, _)| &sector.mobiles)
            .find(|m| m.category == 16 && !m.conflict)
        else {
            return Ok(None);
        };
        let name = self.npc_name(npc, true);
        let id = npc.id;
        let key = id.key();
        let reaction = world.resident_reaction(npc).unwrap_or(50);
        let terms = world.records(&mut self.vfs).npc_inventory(id)?;
        let table = load_mes(&mut self.vfs, "rules/invensource.mes").map_err(|e| e.to_string())?;
        world.exchange(|world| {
            let mut random = crate::random::Random::fresh();
            if terms.source > 0 {
                world.generate_inventory(
                    &mut self.vfs,
                    &table,
                    Owner::OriginalObject(world.map.clone(), id),
                    terms.source,
                    &mut random,
                )?;
            }
            if let Some(chest) = terms.substitute {
                let source = world
                    .records(&mut self.vfs)
                    .container(chest)?
                    .inventory_source
                    .unwrap_or_default();
                if source > 0 {
                    world.generate_inventory(
                        &mut self.vfs,
                        &table,
                        Owner::Container(world.map.clone(), chest),
                        source,
                        &mut random,
                    )?;
                }
            }
            world.open_trade(&mut self.vfs, &key, name, reaction, (0, 0))
        })?;
        Ok(Some(key))
    }
}

impl Records<'_> {
    pub(super) fn npc_inventory(&mut self, id: OriginalId) -> Result<NpcInventory, String> {
        let bytes;
        let obj = if id.kind == u16::MAX {
            self.actors
                .and_then(|inv| inv.displaced_actor(id))
                .ok_or("Generated NPC unavailable")?
                .instance()
        } else {
            (_, bytes) = self.read(id)?;
            objects::decode_instance(&bytes).map_err(|e| e.to_string())?
        };
        if obj.id != id || obj.category != 16 {
            return Err("Expected a merchant NPC".into());
        }
        let defaults = &self
            .prototypes
            .get(self.vfs, &obj)
            .map_err(|e| e.to_string())?
            .defaults;
        let field = |n| obj.field(n).and_then(FieldValue::scalar);
        let candidate = obj
            .field(142)
            .map_or(defaults.substitute, FieldValue::reference);
        let leader = obj
            .field(129)
            .map_or(defaults.npc_leader, FieldValue::reference);
        let race = obj.field(66).map_or_else(
            || defaults.character.as_ref().and_then(|s| s[27]),
            |v| {
                v.array_entry(27)
                    .map(|b| i32::from_le_bytes(b.try_into().unwrap()))
            },
        );
        let flags = obj
            .appearance()
            .critter_flags
            .or(defaults.appearance.critter_flags)
            .unwrap_or_default();
        let portrait = [(4, 384), (0x8000, 383), (8, 385), (0x20000000, 434)]
            .into_iter()
            .find_map(|(flag, art)| (flags & flag != 0).then_some(art))
            .or_else(|| {
                [375, 378, 376, 377, 379, 380, 381, 382, 376, 382, 381]
                    .get(usize::try_from(race?).ok()?)
                    .copied()
            });
        let source = field(85).or(defaults.inventory_source).unwrap_or_default();
        let mut result = NpcInventory {
            audience: crate::content::reputation::Audience::npc(&obj, defaults),
            portrait,
            predicate: obj
                .field(31)
                .map_or(defaults.buy_script, objects::purchase_attachment),
            gold: field(78).unwrap_or(defaults.merchant_gold),
            retail: field(141).map_or(defaults.retail, |v| v as i32),
            flags: field(128).or(defaults.npc_flags).unwrap_or_default(),
            source,
            stock_source: source,
            substitute: None,
        };
        if leader.is_none()
            && let Some(candidate) = candidate
            && self.index()?.category(candidate) == Some(2)
        {
            let tile = obj.tile().ok_or("Missing merchant tile")?;
            let stock = self.container(candidate)?;
            if tile
                .0
                .abs_diff(stock.tile.0)
                .max(tile.1.abs_diff(stock.tile.1))
                <= 20
            {
                result.substitute = Some(candidate);
                result.stock_source = stock.inventory_source.unwrap_or_default();
            }
        }
        Ok(result)
    }

    pub(super) fn owner_layout(&mut self, state: &State, owner: &Owner) -> Result<Layout, String> {
        let container = if let Owner::Container(_, id) = owner {
            Some(self.container(*id)?)
        } else {
            None
        };
        self.layout(state, owner, container.as_ref())
    }
}

impl InteractiveWorld {
    pub(in crate::content::world) fn reaction_delta(&self, npc: &str) -> i32 {
        self.account(npc).map_or(0, |a| a.reaction_delta)
    }

    pub(super) fn commit_reaction(
        &mut self,
        vfs: &mut Vfs,
        npc: &str,
        delta: i32,
    ) -> Result<(), String> {
        // First contact must preserve the NPC's original purse.
        self.adjust_npc_gold(vfs, npc, 0)?;
        self.adjust_npc_reaction(npc, delta)
    }

    fn adjust_npc_reaction(&mut self, npc: &str, delta: i32) -> Result<(), String> {
        let origin = self.actor_origin(parse_id(npc)?).to_owned();
        let account = self
            .cache
            .inventory
            .accounts
            .get_mut(&origin)
            .and_then(|records| records.get_mut(npc))
            .ok_or("Unresolved NPC reaction")?;
        let after = account.reaction_delta.saturating_add(delta);
        if after != account.reaction_delta {
            account.reaction_delta = after;
            self.cache.inventory.combat.rescan();
        }
        Ok(())
    }

    pub fn merchant_portrait(&self) -> Option<&Arc<LoadedFrame>> {
        self.trade.as_ref()?.portrait.as_ref()
    }
    pub fn trading(&self) -> bool {
        self.trade.is_some()
    }
    pub(super) fn merchant_owns(&self, key: &str) -> bool {
        self.trade.as_ref().is_some_and(|t| {
            t.npc == key
                || match t.stock {
                    Owner::Container(_, id) => OriginalId::parse_key(key) == Some(id),
                    _ => false,
                }
        })
    }

    pub fn trade_target(&self) -> Option<&str> {
        self.trade.as_ref().map(|t| t.npc.as_str())
    }
    pub fn trade_diagnostic(&self) -> Option<Value> {
        let trade = self.trade.as_ref()?;
        Some(
            json!({"npc":trade.npc,"name":trade.name,"stock":Place::Owned(trade.stock.clone()).report(),"gold":self.account(&trade.npc)?.gold,
            "reaction":trade.reaction.saturating_add(self.reaction_delta(&trade.npc)),"retail_multiplier":trade.retail,"inventory_sources":trade.sources,"buy_list":trade.buy_list,"restock":self.cache.inventory.restocks.get(&self.map).and_then(|events|events.get(&trade.stock.key()))}),
        )
    }
    pub(super) fn npc_gold(&self, vfs: &mut Vfs, npc: &str) -> Result<u32, String> {
        match self.account(npc) {
            Some(account) => Ok(account.gold),
            None => {
                let id = parse_id(npc)?;
                Ok(self.actor_records(vfs, id).npc_inventory(id)?.gold)
            }
        }
    }
    fn account(&self, npc: &str) -> Option<&Account> {
        self.cache
            .inventory
            .accounts
            .get(self.actor_origin(parse_id(npc).ok()?))?
            .get(npc)
    }

    pub(in crate::content::world) fn open_trade(
        &mut self,
        vfs: &mut Vfs,
        npc: &str,
        name: String,
        reaction: i32,
        (response, destination): (usize, i32),
    ) -> Result<(), String> {
        let id = parse_id(npc)?;
        let mut records = self.actor_records(vfs, id);
        let terms = records.npc_inventory(id)?;
        let actor = self.actor_owner(id);
        let mut sources = vec![terms.source];
        let stock = if let Some(chest) = terms.substitute {
            sources.push(terms.stock_source);
            Owner::Container(self.map.clone(), chest)
        } else {
            actor.clone()
        };
        sources.retain(|&id| id != 0);
        let restock = terms.restock_owner(id);
        let layout = records.owner_layout(&self.cache.inventory.state, &stock)?;
        let mut unidentified = BTreeSet::new();
        if self.follower_orders(id).is_none() {
            let state = &self.cache.inventory.state;
            unidentified.extend(
                layout
                    .items
                    .values()
                    .filter(|i| !i.identified())
                    .map(|i| i.id),
            );
            if stock != actor {
                let personal = records.owner_layout(state, &actor)?;
                unidentified.extend(
                    personal
                        .items
                        .values()
                        .filter(|i| !i.identified())
                        .map(|i| i.id),
                );
            }
            unidentified.extend(
                state
                    .changes
                    .values()
                    .filter(|c| {
                        matches!(c.place, Place::WornBy(_, wearer, _) if wearer == id)
                            && !c.item.identified()
                    })
                    .map(|c| c.item.id),
            );
        }
        let portrait = terms.portrait.and_then(|id| {
            let table = load_mes(vfs, "art/interface/interface.mes").ok()?;
            let path = format!("art/interface/{}", table.mes.get(id)?.trim());
            FrameCache::default().load(vfs, &path, 0, 0, false).ok()
        });
        let (script, initial) = terms.predicate;
        let predicate = if script > 0 {
            Some((
                Script::load(vfs, script)?,
                Attachment {
                    owner: npc.into(),
                    event: Event::BuyObject,
                    script,
                    initial,
                },
            ))
        } else {
            None
        };
        let mut merchant = Merchant {
            predicate,
            portrait,
            npc: npc.into(),
            stock: stock.clone(),
            name,
            retail: terms.retail,
            reaction: reaction.saturating_sub(self.reaction_delta(npc)),
            response,
            destination,
            fence: terms.flags & 0x4000 != 0,
            buy_all: false,
            buys: BTreeSet::new(),
            sources,
            buy_list: None,
        };
        let path = "rules/invensourcebuy.mes";
        if !vfs
            .resolve(path)
            .map_err(|e| e.to_string())?
            .candidates()
            .is_empty()
        {
            let table = load_mes(vfs, path).map_err(|e| e.to_string())?;
            merchant.buy_list = Some(table.source.to_string());
            for &id in &merchant.sources {
                if let Some(entry) = table.mes.get(id as i32) {
                    for token in entry.split_ascii_whitespace() {
                        if token.eq_ignore_ascii_case("all") {
                            merchant.buy_all = true;
                            break;
                        }
                        merchant.buys.insert(
                            token
                                .parse()
                                .map_err(|_| format!("Invalid buy list for source {id}"))?,
                        );
                    }
                }
            }
        }
        let mut gold = self.account(npc).map_or(terms.gold, |a| a.gold);
        let mut changes = Vec::new();
        for id in layout.grid.items.keys() {
            let mut item = layout.items[id].clone();
            if item.category == 8 {
                gold = gold
                    .checked_add(item.stats.quantity.ok_or("Invalid original gold stack")?)
                    .filter(|&v| v <= i32::MAX as u32)
                    .ok_or("Merchant gold overflow")?;
                item.stats.quantity = Some(0);
                changes.push((item, Place::Spent, None));
            }
        }
        let origin = self.actor_origin(id).to_owned();
        let session = &mut self.cache.inventory;
        for item in unidentified {
            if let Some(change) = session.state.changes.get_mut(&item) {
                change.item.identify();
            } else {
                session
                    .state
                    .identified_originals
                    .entry(origin.clone())
                    .or_default()
                    .insert(item);
            }
        }
        for (item, place, slot) in changes {
            session.state.put(item, place, slot);
        }
        session
            .accounts
            .entry(self.map.clone())
            .or_default()
            .entry(npc.into())
            .or_default()
            .gold = gold;
        session.revision += 1;
        if let Some(owner) = restock {
            session
                .restocks
                .entry(self.map.clone())
                .or_default()
                .entry(owner.key())
                .or_insert_with(|| super::stock::Restock::new(npc))
                .schedule(self.cache.scripts.game_minute, npc);
        }
        self.trade = Some(merchant);
        Ok(())
    }

    pub(super) fn quote(&self, item: &Item, buying: bool) -> Result<(u32, i32), String> {
        self.quote_with_stats(item, buying, &self.character_statistics())
    }

    // Price all entries of a single immutable inventory view with the same
    // player statistics. A transfer always takes a fresh snapshot via quote.
    pub(super) fn quote_with_stats(
        &self,
        item: &Item,
        buying: bool,
        stats: &CharacterStatistics,
    ) -> Result<(u32, i32), String> {
        let t = self.trade.as_ref().ok_or("Trading is closed")?;
        check_item(item, &self.cache.inventory.state)?;
        check_removal(item)?;
        if item.category == 8 {
            return Err("Gold is the currency".into());
        }
        let character = &self.cache.inventory.character;
        let training = (character.basic_skills[9] >> 6) & 3;
        if buying {
            if training < 3 && item.flags & 2 != 0 {
                return Err("Merchant will not sell this item".into());
            }
        } else {
            if item.stats.worth == 0
                || item
                    .effective
                    .current_art
                    .value()
                    .is_some_and(|a| a >> 28 == 6 && a & 0x400 != 0)
            {
                return Err("Item has no resale value".into());
            }
            if !t.fence && item.flags & 0x8000 != 0 {
                return Err("Merchant refuses stolen goods".into());
            }
            if training < 2
                && let Some((script, attachment)) = &t.predicate
            {
                let invocation = Invocation {
                    attachment,
                    triggerer: Actor::Item(item.stats.name),
                    position: 0,
                    hour: self.cache.hour,
                    follows_player: None,
                    npc_flags: None,
                    locations: [None, None],
                    met: None,
                };
                if !matches!(
                    script
                        .inspect(&invocation, &self.cache.scripts)
                        .map_err(|e| format!(
                            "Merchant purchase script {}: {e}",
                            script.source.virtual_path
                        ))?
                        .outcome,
                    Outcome::Return { run_default: true }
                ) {
                    return Err("Merchant refuses this item".into());
                }
            }
            if training < 2
                && !t.buy_all
                && !item
                    .prototype
                    .checked_sub(20)
                    .is_some_and(|bp| t.buys.contains(&bp))
            {
                return Err("Merchant does not buy this item".into());
            }
        }
        let level = crate::content::character::SkillValue::level(
            character.basic_skills[9],
            self.cache.inventory.rules.skill_modifier(9),
            stats.attributes[6],
        );
        let haggle = (4 * level + 10 + if stats.attributes[4] >= 20 { 10 } else { 0 }).min(95);
        let worth = item.worth();
        let reaction = t.reaction.saturating_add(self.reaction_delta(&t.npc));
        let cost = unit_price(buying, worth, t.retail, haggle, reaction, item.stats.hp)?;
        let offer = if buying {
            cost
        } else {
            cost.min(self.account(&t.npc).ok_or("Missing merchant purse")?.gold)
        };
        if offer == 0 {
            return Err("Merchant has no gold".into());
        }
        Ok((offer, worth))
    }

    pub(in crate::content::world) fn adjust_player_gold(
        &mut self,
        vfs: &mut Vfs,
        amount: i64,
    ) -> Result<(), String> {
        if amount == 0 {
            return Ok(());
        }
        let state = &mut self.cache.inventory.state;
        let mut records = Records {
            actors: None,
            scripts: None,
            vfs,
            map: &self.map,
            index: self.mobile_index.get(),
            piles: None,
            spent_sources: None,
            foreign: None,
            frames: FrameCache::default(),
            prototypes: Prototypes::default(),
        };
        let layout = records.layout(state, &Owner::Player, None)?;
        let mut stacks: Vec<_> = layout
            .items
            .into_values()
            .filter(|item| item.category == 8)
            .collect();
        stacks.sort_by_key(|item| layout.grid.items[&item.id].0);
        let balance: i64 = stacks
            .iter()
            .map(|i| i64::from(i.stats.quantity.unwrap_or_default()))
            .sum();
        if !(0..=i64::from(i32::MAX)).contains(&(balance + amount)) {
            return Err("Insufficient gold or currency limit exceeded".into());
        }
        if amount > 0 && stacks.is_empty() {
            let next = state.next_item_counter()?;
            let mut gold = Session::prototype_item(
                records.vfs,
                &mut records.frames,
                state.generated_id(),
                9076,
                8,
            )?;
            gold.stats.quantity = Some(amount as u32);
            state.relocate(
                gold,
                Place::Owned(Owner::Player),
                Some((&layout.grid, None)),
            )?;
            state.next_generated = next;
        } else {
            let mut delta = amount;
            for mut stack in stacks {
                let before = i64::from(stack.stats.quantity.unwrap_or_default());
                let change = delta.max(-before);
                let after = (before + change) as u32;
                stack.stats.quantity = Some(after);
                let slot = layout.grid.items[&stack.id].0;
                let (place, slot) = if after == 0 {
                    (Place::Spent, None)
                } else {
                    (Place::Owned(Owner::Player), Some(slot))
                };
                state.put(stack, place, slot);
                delta -= change;
                if delta == 0 {
                    break;
                }
            }
        }
        self.cache.inventory.revision += 1;
        Ok(())
    }

    pub(super) fn adjust_npc_gold(
        &mut self,
        vfs: &mut Vfs,
        npc: &str,
        amount: i64,
    ) -> Result<(), String> {
        let before = self.npc_gold(vfs, npc)?;
        let after = i64::from(before) + amount;
        if !(0..=i64::from(i32::MAX)).contains(&after) {
            return Err("Merchant has insufficient gold or currency limit exceeded".into());
        }
        let origin = self.actor_origin(parse_id(npc)?).to_owned();
        self.cache
            .inventory
            .accounts
            .entry(origin)
            .or_default()
            .entry(npc.into())
            .or_default()
            .gold = after as u32;
        self.cache.inventory.revision += 1;
        Ok(())
    }

    // Include item callback effects in the same rollback as payment and ownership.
    pub(in crate::content::world) fn exchange<T>(
        &mut self,
        apply: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        let state = self.cache.inventory.state.clone();
        let scripts = self.cache.scripts.clone();
        let wielded = self.cache.inventory.wielded.clone();
        let character = self.cache.inventory.character.clone();
        let level_up_notice = self.cache.inventory.level_up_notice.clone();
        let pending_level_sounds = self.cache.inventory.pending_level_sounds;
        let skill_random = self.cache.inventory.skill_random;
        let accounts = self.cache.inventory.accounts.clone();
        let provoked = self.cache.inventory.combat.provoked.clone();
        let container_art = self.cache.inventory.container_art.clone();
        let ground = self.cache.inventory.ground.clone();
        let piles = self.cache.inventory.piles.clone();
        let decay = self.cache.inventory.decay.clone();
        let structures = self.cache.door_states.structures.clone();
        let switched_off = self.cache.door_states.switched_off.clone();
        let revision = self.cache.inventory.revision;
        let sounds = self.sounds.len();
        let result = apply(self);
        if result.is_err() {
            self.cache.inventory.state = state;
            self.cache.inventory.wielded = wielded;
            self.cache.inventory.restore_awards(&scripts);
            self.cache.scripts = scripts;
            self.cache.inventory.character = character;
            self.cache.inventory.refresh_worn();
            self.cache.inventory.level_up_notice = level_up_notice;
            self.cache.inventory.pending_level_sounds = pending_level_sounds;
            self.cache.inventory.skill_random = skill_random;
            self.cache.inventory.accounts = accounts;
            self.cache.inventory.combat.provoked = provoked;
            let redraw = self.cache.inventory.revision != revision
                || self.cache.inventory.ground.keys().ne(ground.keys())
                || self.cache.door_states.switched_off != switched_off;
            self.cache.inventory.ground = ground;
            self.cache.inventory.piles = piles;
            self.cache.inventory.decay = decay;
            self.cache.door_states.structures = structures;
            self.cache.door_states.switched_off = switched_off;
            if redraw
                || self
                    .cache
                    .inventory
                    .container_art
                    .iter()
                    .map(|(id, art)| (id, art.0))
                    .ne(container_art.iter().map(|(id, art)| (id, art.0)))
            {
                self.cache.inventory.container_art = container_art;
                self.cache.activate(&self.cache.active.clone());
            }
            self.cache.inventory.revision = revision;
            self.sounds.truncate(sounds);
            self.cache.update_character_movement();
        }
        result
    }

    pub(super) fn trade_item(
        &mut self,
        vfs: &mut Vfs,
        key: &str,
        from: &str,
        to: &str,
        slot: Option<usize>,
        quantity: Option<u32>,
    ) -> Result<Value, String> {
        let t = self.trade.as_ref().ok_or("Trading is closed")?;
        let buying = self.merchant_owns(from) && to == "player";
        if !buying && !(from == "player" && self.merchant_owns(to)) {
            return Err("Invalid trade participants".into());
        }
        let npc = t.npc.clone();
        let stock = t.stock.clone();
        let item = self
            .records(vfs)
            .item(parse_id(key)?, &self.cache.inventory.state)?;
        let (price, worth) = self.quote(&item, buying)?;
        let units = quantity.or(item.stats.quantity).unwrap_or(1);
        let total = i64::from(units) * i64::from(price);
        if units == 0 || total > i64::from(i32::MAX) {
            return Err("Invalid trade quantity or total".into());
        }
        let (source, dest, payment) = if buying {
            (stock, Owner::Player, total)
        } else {
            (Owner::Player, stock, -total)
        };
        self.exchange(|world| {
            if payment > 0 {
                world.adjust_player_gold(vfs, -payment)?;
            }
            world.adjust_npc_gold(vfs, &npc, payment)?;
            let mut result = world.move_item(
                vfs,
                key,
                Move::Transfer(
                    source,
                    dest,
                    slot,
                    if buying {
                        Access::Purchase
                    } else {
                        Access::Trade
                    },
                ),
                world.cache.hour,
                quantity,
            )?;
            if payment < 0 {
                world.adjust_player_gold(vfs, -payment)?;
            }
            let profit = if buying {
                total - i64::from(worth) * i64::from(units)
            } else {
                i64::from(worth) * i64::from(units) - total
            };
            if profit < 0 && total > 0 {
                world.queue_sound(super::super::SoundEvent::Inventory(8158));
            }
            if profit > 50
                && world
                    .trade
                    .as_ref()
                    .unwrap()
                    .reaction
                    .saturating_add(world.reaction_delta(&npc))
                    <= 80
            {
                let gain = match profit {
                    ..200 => profit / 40,
                    200..1000 => (profit - 200) / 100 + 5,
                    _ => 15,
                };
                world.adjust_npc_reaction(&npc, gain as i32)?;
            }
            result["unit_price"] = json!(price);
            result["total"] = json!(total);
            Ok(result)
        })
    }
}

// CE item_cost when the player supplies the item. Repair uses this
// valuation even when the merchant wouldn't buy it or it has zero value.
fn resale_value(worth: i32, retail: i32, haggle: i32, hp: [i32; 3]) -> i128 {
    let mut w = i128::from(worth);
    let m = i128::from(retail);
    if m > 100 {
        w = w * (3 * (100 - m) / 8 + 100) / 100;
    }
    let mut cost = w * (i128::from(haggle) / 2 + 50) / 100;
    let max = i128::from(hp[0]) + i128::from(hp[1]);
    if hp[2] > 0 && max > 0 {
        cost = cost * (max - i128::from(hp[2])) / max;
    }
    if cost == 1 { 2 } else { cost.max(0) }
}

fn unit_price(
    buying: bool,
    worth: i32,
    retail: i32,
    haggle: i32,
    reaction: i32,
    hp: [i32; 3],
) -> Result<u32, String> {
    let w = i128::from(worth);
    let m = i128::from(retail);
    let h = i128::from(haggle);
    let cost = if buying {
        let factor = crate::content::character::service_price_percent(reaction);
        ((w + w * m * (100 - h) / 10000) * i128::from(factor) / 100)
            .max(w + 1)
            .max(3)
    } else {
        resale_value(worth, retail, haggle, hp)
    };
    u32::try_from(cost)
        .ok()
        .filter(|&c| c > 0 && c <= i32::MAX as u32)
        .ok_or_else(|| "Item has no valid trade price".into())
}

impl InteractiveWorld {
    pub(in crate::content::world) fn dialogue_inventory(
        &self,
        vfs: &mut Vfs,
        npc: &str,
        reaction: Option<i32>,
    ) -> Result<crate::content::script::Interaction, String> {
        let mut facts = self.inventory_facts(vfs, npc, reaction, true)?;
        let id = parse_id(npc)?;
        let (_, tile) = self
            .actor_order(id)
            .and_then(|key| self.cache.npc(key))
            .ok_or("Dialogue speaker is unavailable")?;
        for (follower, state) in &self.cache.scripts.followers {
            if !state.dead
                && !state.waiting
                && let Some(id) = OriginalId::parse_key(follower)
                && let Some((r, _)) = self.actor_order(id).and_then(|k| self.cache.npc(k))
                && let Some(proto) = &r.prototype
            {
                let (actor, s) =
                    self.cache
                        .inventory
                        .npc_vitals(id, &proto.defaults, &r.instance());
                facts.actor_spell_flags.insert(id, actor.spell_flags);
                facts
                    .follower_fatigue
                    .insert(id, [s.current_fatigue as i32, s.max_fatigue as i32]);
            }
        }
        let vicinity = self.script_actor_vicinity(|at| self.in_script_vicinity(tile, at));
        let health = vicinity
            .iter()
            .filter_map(|actor| {
                let Actor::Npc(id, _) = actor else {
                    return None;
                };
                let (r, _) = self.cache.npc(self.actor_order(*id)?)?;
                let (actor, stats) = self.cache.inventory.npc_vitals(
                    *id,
                    &r.prototype.as_ref()?.defaults,
                    &r.instance(),
                );
                facts.actor_spell_flags.insert(*id, actor.spell_flags);
                Some((*id, stats.current_health))
            })
            .collect();
        facts.speaker = Some(crate::content::script::Speaker {
            owner: npc.to_owned(),
            health,
            vicinity,
            player_controlled: self
                .cache
                .inventory
                .magick
                .controlled_orders()
                .map(|(actor, _)| actor.key())
                .collect(),
        });
        Ok(facts)
    }

    pub(in crate::content::world) fn script_inventory(
        &self,
        vfs: &mut Vfs,
        npc: &str,
        reaction: Option<i32>,
    ) -> Result<crate::content::script::Interaction, String> {
        self.inventory_facts(vfs, npc, reaction, false)
    }

    fn inventory_facts(
        &self,
        vfs: &mut Vfs,
        npc: &str,
        reaction: Option<i32>,
        dialogue: bool,
    ) -> Result<crate::content::script::Interaction, String> {
        use crate::content::script::Interaction;
        let id = parse_id(npc)?;
        let mut records = self.actor_records(vfs, id);
        let terms = records.npc_inventory(id)?;
        let state = &self.cache.inventory.state;
        let stats = self.character_statistics();
        let values = stats.script_values();
        let resident = self.actor_order(id).and_then(|key| self.cache.npc(key));
        let appearance = resident.map(|(r, _)| {
            mobile::population::Effective::new(&r.instance(), r.prototype.as_deref()).appearance
        });
        let actor_tile = resident.map(|(_, tile)| tile);
        let containers = actor_tile
            .into_iter()
            .flat_map(|at| self.script_containers(at))
            .map(|(id, name, _)| (id.key(), name))
            .collect();
        let vitals = resident.and_then(|(r, _)| {
            Some(self.cache.inventory.npc_vitals(
                id,
                &r.prototype.as_ref()?.defaults,
                &r.instance(),
            ))
        });
        let mut facts = Interaction {
            attachee_vitals: vitals.as_ref().map(|(_, s)| {
                [
                    [s.current_health, s.max_health],
                    [s.current_fatigue, s.max_fatigue],
                ]
                .map(|p| p.map(|n| n.clamp(i32::MIN.into(), i32::MAX.into()) as i32))
            }),
            player_tile: self.cache.player.as_ref().map(Player::tile),
            sees_player: resident
                .zip(vitals.as_ref())
                .and_then(|((r, from), (actor, npc))| {
                    let player = self.cache.player.as_ref()?.tile();
                    let rotation = self
                        .cache
                        .inventory
                        .magick
                        .facing(id)
                        .or_else(|| r.current_art.value().map(|a| ((a >> 11) & 7) as u8))?;
                    let facing = npc::facing(from, player)
                        .is_none_or(|toward| matches!((toward + 8 - rotation) % 8, 0..=2 | 6..=7));
                    Some(
                        facing
                            && actor.critter_flags & 0x10a0 == 0
                            && npc.current_health > 0
                            && (npc.current_fatigue > 0 || actor.critter_flags & 4 != 0)
                            && (self.player_flags().0 & 1 == 0
                                || npc.attributes[5] >= 20
                                || actor.spell_flags & 0x200 != 0)
                            && combat::reachable(
                                self,
                                from,
                                player,
                                npc.attributes[5].clamp(1, 10) as u32,
                            ),
                    )
                }),
            heartbeat_handler: appearance.and_then(|a| a.heartbeat.map(|h| h[1])),
            dialogue_handler: appearance.map(|a| {
                (
                    a.dialog_script.unwrap_or_default(),
                    Local::new(
                        a.dialog_local_flags.unwrap_or_default(),
                        a.dialog_local_counters.unwrap_or_default(),
                    ),
                )
            }),
            mobile: resident.zip(appearance).map(|((r, _), a)| {
                crate::content::script::TimerMobile::from_actor(id, r.script_name(), &a)
            }),
            surrendered: vitals
                .as_ref()
                .is_some_and(|(actor, _)| actor.critter_flags & mobile::SURRENDERED != 0),
            containers,
            player_armor: self.player_armor(),
            weapon_types: [Some(1); 2], // TIG_ART_WEAPON_TYPE_UNARMED.
            attachee_dead: actor_tile.map(|_| self.corpse_tile(id).is_some()),
            bad_associates: self.cache.inventory.magick.bad_associates(),
            candidate: resident.and_then(|(resident, _)| {
                let obj = resident.instance();
                let d = &resident.prototype.as_ref()?.defaults;
                let field = |i| obj.field(i).and_then(FieldValue::scalar);
                let (_, npc) = vitals.as_ref()?;
                Some(crate::content::script::party::Candidate {
                    name: field(21).unwrap_or(d.object_name),
                    level: npc.level,
                    alignment: npc.alignment,
                    flags: terms.flags,
                    packet: self
                        .progression_rules()
                        .ai_packets
                        .get(&field(130).unwrap_or(d.ai_packet))
                        .copied(),
                    other_leader: obj
                        .field(129)
                        .map_or(d.npc_leader, FieldValue::reference)
                        .is_some_and(|leader| {
                            // ai_check_follow allows a more charismatic PC to
                            // displace the current leader. Keep an unresolved
                            // relationship intact outside the loaded sectors.
                            self.actor_order(leader)
                                .and_then(|key| self.cache.npc(key))
                                .and_then(|(r, _)| {
                                    let d = &r.prototype.as_ref()?.defaults;
                                    let (_, old) =
                                        self.cache.inventory.npc_vitals(leader, d, &r.instance());
                                    Some(old.attributes[7])
                                })
                                .is_none_or(|ch| stats.attributes[7] <= ch)
                        }),
                })
            }),
            alignment_base: stats.base[19],
            alignment_modifier: self.cache.inventory.rules.social(0),
            reaction_modifiers: [
                self.cache.inventory.rules.social(1),
                self.cache.inventory.rules.social(2),
            ],
            quest_rules: Some(self.progression_rules().quests.clone()),
            vitals: [
                [stats.current_health, stats.max_health],
                [stats.current_fatigue, stats.max_fatigue],
            ]
            .map(|p| p.map(|n| n.clamp(i32::MIN.into(), i32::MAX.into()) as i32)),
            stats: values,
            skills: stats.skills,
            attachee_skills: vitals.as_ref().map(|(_, stats)| stats.skills),
            reaction,
            reputation_context: Some((
                self.progression_rules().reputations.clone(),
                terms
                    .audience
                    .with_faction(self.cache.scripts.factions.get(npc)),
            )),
            aptitude: self.character_statistics().aptitude,
            gold: [
                self.inventory_counters()[0] as i64,
                i64::from(self.account(npc).map_or(terms.gold, |a| a.gold)),
            ],
            substitute: terms.substitute.map(|id| id.key()),
            spell_flags: Some(self.player_flags().0),
            ..Interaction::default()
        };
        let mut owners = vec![
            Some(Owner::Player),
            Some(self.actor_owner(id)),
            terms
                .substitute
                .map(|id| Owner::Container(self.map.clone(), id)),
        ];
        if dialogue {
            for key in self.cache.scripts.followers.keys() {
                if key != npc && self.cache.scripts.following(key) {
                    let follower = parse_id(key)?;
                    facts.item_followers.push(follower);
                    owners.push(Some(self.actor_owner(follower)));
                }
            }
        }
        for (side, owner) in owners.into_iter().enumerate() {
            let Some(owner) = owner else {
                continue;
            };
            let mut records = self.actor_records(
                vfs,
                match owner {
                    Owner::OriginalObject(_, actor) => actor,
                    _ => id,
                },
            );
            let mut entries = Vec::new();
            let members = match &owner {
                Owner::OriginalObject(_, id) if id.kind == u16::MAX => BTreeSet::new(),
                Owner::Player => BTreeSet::new(),
                Owner::OriginalObject(_, id) | Owner::Container(_, id) => {
                    records.index()?.members(*id)
                }
            };
            for id in members {
                if state.changes.contains_key(&id) {
                    continue;
                }
                let (_, bytes) = records.read(id)?;
                let object = objects::decode_instance(&bytes).map_err(|e| e.to_string())?;
                let proto = records
                    .prototypes
                    .get(records.vfs, &object)
                    .map_err(|e| e.to_string())?;
                let name = object
                    .field(21)
                    .and_then(FieldValue::scalar)
                    .or_else(|| proto.defaults.item.as_ref().map(|stats| stats.name))
                    .ok_or("Missing inventory item name")?;
                let slot = object.field(71).and_then(FieldValue::scalar);
                if slot.is_some_and(|v| (1000..1009).contains(&v)) {
                    facts.worn.insert((side as u8, name));
                    if side < 2 && slot == Some(1000 + EquipmentSlot::Weapon as u32) {
                        facts.weapon_types[side] = object
                            .field(72)
                            .and_then(FieldValue::scalar)
                            .or_else(|| proto.defaults.item.as_ref()?.use_art)
                            .map(|art| ((art >> 6) & 15) as i32);
                    }
                }
                entries.push((slot.unwrap_or(u32::MAX) as usize, id, name));
            }
            for change in state.changes.values() {
                if matches!(&change.place,Place::Owned(current) if current==&owner)
                    || owner == Owner::Player && matches!(change.place, Place::Equipped(_))
                    || matches!((&owner, &change.place), (Owner::OriginalObject(_, actor), Place::WornBy(_, wearer, _)) if actor == wearer)
                {
                    if matches!(change.place, Place::Equipped(_) | Place::WornBy(..)) {
                        facts.worn.insert((side as u8, change.item.stats.name));
                        if side < 2
                            && matches!(
                                change.place,
                                Place::Equipped(EquipmentSlot::Weapon)
                                    | Place::WornBy(_, _, EquipmentSlot::Weapon)
                            )
                        {
                            facts.weapon_types[side] = change
                                .item
                                .stats
                                .use_art
                                .map(|art| ((art >> 6) & 15) as i32);
                        }
                    }
                    entries.push((
                        change.slot.unwrap_or(usize::MAX),
                        change.item.id,
                        change.item.stats.name,
                    ));
                }
            }
            entries.sort_unstable();
            let side = u8::try_from(side).map_err(|_| "Too many dialogue inventory owners")?;
            facts.items.extend(
                entries
                    .into_iter()
                    .map(|(_, id, name)| (side, name, id.key())),
            );
        }
        Ok(facts)
    }
    pub(in crate::content::world) fn commit_script_inventory(
        &mut self,
        vfs: &mut Vfs,
        npc: &str,
        scripts: &mut crate::content::script::State,
    ) -> Result<(), String> {
        use crate::content::script::Transfer;
        let Some(facts) = scripts.interaction.take() else {
            return Ok(());
        };
        if let Some(journey) = scripts.journey {
            journey.destination.resolve_map(vfs)?;
        }
        if facts.operations.is_empty() && facts.fatigue_hits.is_empty() {
            return Ok(());
        }
        // Resolve recipients before committing any of the response's operations.
        let mut targets = BTreeMap::new();
        for &(id, _) in &facts.fatigue_hits {
            let target = if let Some(id) = id {
                let key = self.actor_order(id).ok_or("Missing fatigue recipient")?;
                let (r, tile) = self.cache.npc(key).ok_or("Missing fatigue recipient")?;
                self.npc_target(key, r, tile)?
            } else {
                self.player_target()?
            };
            targets.insert(id, target);
        }
        let speaker = parse_id(npc)?;
        let actor = self.actor_owner(speaker);
        let substitute = facts
            .substitute
            .as_deref()
            .map(parse_id)
            .transpose()?
            .map(|id| Owner::Container(self.map.clone(), id));
        let followers: Vec<_> = facts
            .item_followers
            .into_iter()
            .map(|id| self.actor_owner(id))
            .collect();
        let owner = |side| match side {
            0 => Ok(Owner::Player),
            1 => Ok(actor.clone()),
            2 => substitute.clone().ok_or("Missing substitute inventory"),
            _ => followers
                .get(usize::from(side - 3))
                .cloned()
                .ok_or("Invalid script actor"),
        };
        // A named transfer can invoke InsertItem/RemoveItem. Nested writes must
        // see and return the same staged globals as the enclosing dialogue.
        let result = self.exchange(|world| {
            world.cache.replace_scripts(std::mem::take(scripts));
            for operation in facts.operations {
                match operation {
                    Transfer::CreateItem(proto, recipient) => {
                        world.create_script_item(vfs, proto, &recipient)?;
                    }
                    Transfer::Attack => world.provoke_actor(speaker)?,
                    Transfer::AttackPlayer(id) => world.provoke_actor(id)?,
                    Transfer::Heal { fatigue, amount } => {
                        let inv = &mut world.cache.inventory;
                        let damage = if fatigue {
                            &mut inv.character.fatigue_damage
                        } else {
                            &mut inv.character.health_damage
                        };
                        *damage = damage.saturating_sub(amount).max(0);
                        if fatigue && *damage == 0 {
                            inv.character.recover_at = None;
                        }
                        inv.revision += 1;
                    }
                    Transfer::Reaction(n) => world.commit_reaction(vfs, npc, n)?,
                    Transfer::Training(skill, tier) => {
                        let stats = world.character_statistics();
                        world.cache.inventory.character.train(skill, tier, &stats)?;
                        world.cache.inventory.revision += 1;
                    }
                    Transfer::Alignment(change) => {
                        let inv = &mut world.cache.inventory;
                        inv.character.base[19] = change.apply(inv.character.base[19]);
                        inv.revision += 1;
                    }
                    Transfer::Fate => {
                        let inv = &mut world.cache.inventory;
                        inv.character.base[20] = (inv.character.base[20] + 1).min(100);
                        inv.revision += 1;
                    }
                    Transfer::Sound(sound) => {
                        world.queue_sound(super::super::SoundEvent::Effect(sound))
                    }
                    Transfer::StoreItem {
                        id,
                        from,
                        container,
                    } => {
                        let to = Owner::Container(world.map.clone(), parse_id(&container)?);
                        world.move_item(
                            vfs,
                            &id,
                            Move::Transfer(owner(from)?, to, None, Access::Script),
                            world.cache.hour,
                            None,
                        )?;
                    }
                    Transfer::QuestExperience(level) => {
                        let inv = &mut world.cache.inventory;
                        let xp = inv.rules.progression.reward(level)?;
                        inv.gain_experience(xp);
                        inv.revision += 1;
                    }
                    Transfer::Gold { actor: 0, delta } => world.adjust_player_gold(vfs, delta)?,
                    Transfer::Gold { actor: 1, delta } => world.adjust_npc_gold(vfs, npc, delta)?,
                    Transfer::Gold { .. } => return Err("Invalid currency owner".into()),
                    Transfer::DialogueGift { id, from } => {
                        world.deliver_dialogue_gift(vfs, &id, owner(from)?)?;
                    }
                    Transfer::Item {
                        id,
                        from,
                        to,
                        optional,
                    } => {
                        // SAT_TRANSFER_ITEM ignores item_transfer's false return.
                        // A full pack leaves the original item on its owner and
                        // the rest of the script (including Dying) still runs.
                        let item = world.movable_item(vfs, &id)?;
                        let movement =
                            Move::Transfer(owner(from)?, owner(to)?, None, Access::Script);
                        match world.place_item(vfs, item, movement, world.cache.hour, None) {
                            Ok(_) => {}
                            Err(PlacementError::CannotInsert(_)) if optional => {}
                            Err(error) => return Err(error.into()),
                        }
                    }
                }
            }
            for (id, amount) in facts.fatigue_hits {
                world.cache.inventory.damage_vital(
                    targets.get_mut(&id).expect("validated recipient"),
                    crate::content::vitals::Channel::Fatigue,
                    amount,
                );
                world.cache.inventory.revision += 1;
            }
            world.cache.update_character_movement();
            Ok(())
        });
        scripts.clone_from(&self.cache.scripts);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_preserves_original_integer_rounding_and_damage() {
        assert_eq!(unit_price(true, 3, 110, 10, 43, [0; 3]), Ok(5));
        assert_eq!(unit_price(false, 3, 110, 10, 43, [0; 3]), Ok(2));
        assert!(unit_price(false, 2, 110, 10, 43, [0; 3]).is_err());
        assert_eq!(unit_price(false, 100, 100, 10, 43, [100, 0, 50]), Ok(27));
        assert_eq!(unit_price(true, 20, 0, 10, 100, [0; 3]), Ok(21));
    }

    #[test]
    #[ignore = "requires installed Shrouded Hills merchant, stock and ammo prototypes"]
    fn installed_barter_ammunition_balances_rejections_and_reload() {
        use crate::content::world::npc::tests::campaign_at;
        use crate::developer::PlayerCommand;
        use crate::prototype::SerializedPrototypeId;

        let tile = (90243, 84157);
        let (mut world, mut reader) = campaign_at(tile, None);
        // Expert Haggle permits ammunition sales to the blacksmith outside his buy list.
        world.cache.inventory.character.basic_skills[9] |= 2 << 6;
        let npc = "2:b134117462fad3118f1d00e02920220c";
        world
            .open_trade(reader.resources(), npc, "Lloyd Gurloes".into(), 50, (0, 0))
            .unwrap();
        let stock = world.trade.as_ref().unwrap().stock.key();
        let snapshot = |w: &InteractiveWorld| serde_json::to_value(w.save_objects()).unwrap();

        for (kind, prototype) in [7058, 7059, 7060, 7061].into_iter().enumerate() {
            let grant = world
                .player_command(
                    reader.resources(),
                    PlayerCommand::AddItem(SerializedPrototypeId(prototype), 8),
                )
                .unwrap();
            let id = grant["items"][0].as_str().unwrap();
            let carried = reader.contents(&world, None).unwrap();
            let item = carried.entries.iter().find(|i| i.id == id).unwrap();
            if kind == 0 {
                // With Lloyd's 110% retail multiplier a low-value arrow rounds to zero.
                let before = snapshot(&world);
                assert!(
                    reader
                        .transfer_quantity(&mut world, id, ("player", npc), None, 2)
                        .unwrap_err()
                        .contains("no valid trade price")
                );
                assert_eq!(snapshot(&world), before);
                continue;
            }
            let sell = item
                .price
                .unwrap_or_else(|| panic!("{}: {}", item.name, item.detail));
            let player_units = item.quantity.unwrap();
            let seller = ("player", npc);
            let purse = world.npc_gold(reader.resources(), npc).unwrap();
            world
                .adjust_npc_gold(
                    reader.resources(),
                    npc,
                    i64::from(sell) * 4 - i64::from(purse),
                )
                .unwrap();
            let before = snapshot(&world);
            assert!(
                reader
                    .transfer_quantity(&mut world, id, seller, None, 5)
                    .unwrap_err()
                    .contains("Merchant has insufficient gold")
            );
            assert_eq!(snapshot(&world), before);
            let counts = world.inventory_counters();
            let sale = reader
                .transfer_quantity(&mut world, id, seller, None, 4)
                .unwrap();
            assert_eq!(sale["unit_price"], sell);
            assert_eq!(sale["total"], 4 * sell);
            assert_eq!(sale["remaining_quantity"], player_units - 4);
            assert_eq!(world.npc_gold(reader.resources(), npc).unwrap(), 0);
            assert_eq!(
                world.inventory_counters()[0],
                counts[0] + u64::from(4 * sell)
            );
            assert_eq!(world.inventory_counters()[kind + 1], counts[kind + 1] - 4);

            let stock_id = sale["merged_into"]
                .as_str()
                .or(sale["id"].as_str())
                .unwrap();
            let contents = reader.contents(&world, Some(npc)).unwrap();
            let item = contents.entries.iter().find(|i| i.id == stock_id).unwrap();
            let buy = item.price.unwrap();
            let units = item.quantity.unwrap();
            world
                .adjust_player_gold(
                    reader.resources(),
                    i64::from(units + 1) * i64::from(buy) - world.inventory_counters()[0] as i64,
                )
                .unwrap();
            let before = snapshot(&world);
            assert!(
                reader
                    .transfer_quantity(&mut world, stock_id, (npc, "player"), None, units + 1)
                    .unwrap_err()
                    .contains("current stack size")
            );
            assert_eq!(snapshot(&world), before);
            // Enough gold for exactly two units, even if an original stack was already in stock.
            world
                .adjust_player_gold(
                    reader.resources(),
                    i64::from(2 * buy) - world.inventory_counters()[0] as i64,
                )
                .unwrap();
            let before = snapshot(&world);
            // These have enough gold to reach the item ownership check or a zero total.
            assert!(
                reader
                    .transfer_quantity(&mut world, id, (npc, "player"), None, 1)
                    .unwrap_err()
                    .contains("does not belong")
            );
            assert_eq!(snapshot(&world), before);
            assert!(
                reader
                    .transfer_quantity(&mut world, stock_id, (npc, "player"), None, 0)
                    .is_err()
            );
            assert_eq!(snapshot(&world), before);
            assert!(
                reader
                    .transfer_quantity(&mut world, stock_id, (npc, "player"), None, 3)
                    .unwrap_err()
                    .contains("Insufficient gold")
            );
            assert_eq!(snapshot(&world), before);
            let purchase = reader
                .transfer_quantity(&mut world, stock_id, (npc, "player"), None, 2)
                .unwrap();
            assert_eq!(purchase["merged_into"], id);
            assert_eq!(purchase["remaining_quantity"], units - 2);
            assert_eq!(purchase["unit_price"], buy);
            assert_eq!(purchase["total"], 2 * buy);
            assert_eq!(world.npc_gold(reader.resources(), npc).unwrap(), 2 * buy);
            assert_eq!(world.inventory_counters()[0], 0);
            assert_eq!(world.inventory_counters()[kind + 1], counts[kind + 1] - 2);
        }
        let before = snapshot(&world);
        let (mut loaded, mut reader) = campaign_at(tile, Some(&world));
        assert_eq!(loaded.inventory_counters(), world.inventory_counters());
        assert_eq!(snapshot(&loaded)["items"], before["items"]);
        assert_eq!(snapshot(&loaded)["accounts"], before["accounts"]);
        assert_eq!(
            loaded
                .inspect_inventory(reader.resources(), &stock)
                .unwrap()["items"],
            world.inspect_inventory(reader.resources(), &stock).unwrap()["items"]
        );
        // The substitute shop chest still replaces stock offscreen when its timer expires.
        let due = loaded.next_stock_minute().unwrap();
        loaded.cache.scripts.game_minute = due;
        assert!(reader.update_merchant_stock(&mut loaded, (i32::MAX / 2, 0), (1, 1)));
        assert!(loaded.next_stock_minute().is_none());
        loaded
            .open_trade(reader.resources(), npc, "Lloyd Gurloes".into(), 50, (0, 0))
            .unwrap();
        assert!(loaded.next_stock_minute().is_some_and(|next| next > due));
        // A sale uses the unknown item's value. Rebuying it or reopening a
        // non-party merchant's stock reveals it.
        let granted = loaded
            .player_command(
                reader.resources(),
                PlayerCommand::AddItem(SerializedPrototypeId(6162), 1),
            )
            .unwrap();
        let sword = granted["items"][0].as_str().unwrap();
        let name = |reader: &mut InventoryReader, w: &InteractiveWorld, owner| {
            reader
                .contents(w, owner)
                .unwrap()
                .entries
                .into_iter()
                .find(|i| i.id == sword)
                .unwrap()
                .name
        };
        loaded
            .adjust_npc_gold(reader.resources(), npc, 5000)
            .unwrap();
        loaded.adjust_player_gold(reader.resources(), 5000).unwrap();
        reader
            .transfer(&mut loaded, sword, "player", npc, None)
            .unwrap();
        assert_eq!(name(&mut reader, &loaded, Some(npc)), "Unidentified Sword");
        reader
            .transfer(&mut loaded, sword, npc, "player", None)
            .unwrap();
        assert_eq!(name(&mut reader, &loaded, None), "Charmed Great Sword");
        reader
            .transfer(&mut loaded, sword, "player", npc, None)
            .unwrap();
        assert_eq!(name(&mut reader, &loaded, Some(npc)), "Charmed Great Sword");
        let granted = loaded
            .player_command(
                reader.resources(),
                PlayerCommand::AddItem(SerializedPrototypeId(6162), 1),
            )
            .unwrap();
        let other = granted["items"][0].as_str().unwrap();
        reader
            .transfer(&mut loaded, other, "player", npc, None)
            .unwrap();
        loaded
            .open_trade(reader.resources(), npc, "Lloyd Gurloes".into(), 50, (0, 0))
            .unwrap();
        let contents = reader.contents(&loaded, Some(npc)).unwrap();
        assert_eq!(
            contents
                .entries
                .iter()
                .find(|i| i.id == other)
                .unwrap()
                .name,
            "Charmed Great Sword"
        );
    }
}
