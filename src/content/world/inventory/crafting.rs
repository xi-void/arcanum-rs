//! Only ingredients are shared. The selected crafter supplies knowledge and expertise.
use super::*;
use crate::content::{
    character::progression::recipe_id,
    schematics::{self, LegacyRecipeId, SchematicReport},
};

type BasicId = schematics::BasicPrototypeId;
struct Component {
    reference: BasicId,
    selected: Option<Ingredient>,
}
struct Ingredient {
    item: Item,
    owner: Owner,
    slot: usize,
    priority: usize,
}
impl Component {
    // Both draw_component and Combine consult the selected variant's
    // prototype. Instance bonuses cannot change an ingredient requirement.
    fn properties(
        &self,
        vfs: &mut Vfs,
        report: &SchematicReport,
    ) -> Result<(Box<ItemStats>, Option<u32>), String> {
        let proto = report
            .items
            .get(&self.reference)
            .and_then(|i| i.prototype.as_ref())
            .ok_or("Missing component prototype")?;
        let (_, bytes) = read_bounded(vfs, &proto.source.virtual_path, MAX_PROTOTYPE_BYTES)
            .map_err(|e| e.to_string())?;
        let defaults =
            objects::prototype_defaults(&bytes, proto.header.id, proto.header.object_type)
                .map_err(|e| e.to_string())?;
        Ok((
            defaults.item.ok_or("Missing component properties")?,
            defaults.inventory_art,
        ))
    }
}
// CE consumes ammunition per round and other components per object.
fn ingredient_units(category: u32, quantity: Option<u32>) -> u32 {
    if category == 6 {
        quantity.unwrap_or(0)
    } else {
        1
    }
}

// Each decoded variant has two exact prototype requirements. They compete
// only for identical ingredients, where the first reserves precisely one unit.
fn ingredient(
    state: &State,
    packs: &[(Owner, Layout)],
    report: &SchematicReport,
    reference: BasicId,
    reserved: Option<OriginalId>,
) -> Option<Ingredient> {
    let proto = report.items.get(&reference)?.prototype.as_ref()?;
    packs
        .iter()
        .enumerate()
        .find_map(|(priority, (owner, layout))| {
            // CE sub_462540(7) matches description as well as prototype, skips
            // worn and destroyed items and prefers ordinary slots to hotkeys.
            let (slot, item) = layout
                .items
                .values()
                .filter_map(|item| {
                    if item.prototype != proto.header.id.0
                        || ingredient_units(item.category, item.stats.quantity)
                            <= u32::from(reserved == Some(item.id))
                        || proto
                            .description
                            .is_some_and(|d| Some(d.0 as u32) != item.description)
                        || item.broken()
                        || item
                            .effective
                            .current_art
                            .value()
                            .is_some_and(|art| art >> 28 == 6 && art & 0x400 != 0)
                        || check_item(item, state).is_err()
                        || check_removal(item).is_err()
                    {
                        return None;
                    }
                    let slot = layout
                        .grid
                        .items
                        .get(&item.id)
                        .map(|p| p.0)
                        .or_else(|| state.changes.get(&item.id)?.slot)?;
                    Some((slot, item))
                })
                .min_by_key(|(slot, _)| *slot)?;
            Some(Ingredient {
                item: item.clone(),
                owner: owner.clone(),
                slot,
                priority,
            })
        })
}

fn input_rank(mut priorities: [usize; 2]) -> (usize, [usize; 2]) {
    priorities.sort_unstable();
    (
        priorities.iter().filter(|&&n| n == usize::MAX).count(),
        priorities,
    )
}

#[test]
fn party_recipe_counts_only_ammunition_as_multiple_units() {
    assert_eq!(ingredient_units(6, None), 0);
    assert_eq!(ingredient_units(6, Some(0)), 0);
    assert_eq!(ingredient_units(6, Some(2)), 2);
    assert_eq!(ingredient_units(8, Some(2)), 1);
    assert_eq!(ingredient_units(8, None), 1);
}

#[test]
fn party_recipe_prefers_complete_pairs_then_crafter_player_and_party_order() {
    let rank = input_rank;
    assert!(rank([2, 3]) < rank([0, usize::MAX]));
    assert!(rank([0, 3]) < rank([1, 1]));
    assert!(rank([1, 2]) < rank([3, 1]));
    assert_eq!(rank([0, 2]), rank([2, 0]));
}

fn components(
    state: &State,
    packs: &[(Owner, Layout)],
    report: &SchematicReport,
) -> Option<([Component; 2], BasicId)> {
    // Complete variants win, then carrier priority, then original recipe order.
    report
        .legacy
        .variants
        .iter()
        .map(|variant| {
            let mut reserved = None;
            let inputs = variant.ingredients.map(|reference| {
                let selected = ingredient(state, packs, report, reference, reserved);
                reserved = selected.as_ref().map(|s| s.item.id);
                Component {
                    reference,
                    selected,
                }
            });
            (inputs, variant.product)
        })
        .min_by_key(|(inputs, _)| {
            input_rank(
                inputs
                    .each_ref()
                    .map(|input| input.selected.as_ref().map_or(usize::MAX, |s| s.priority)),
            )
        })
}
fn adequate(stats: &ItemStats, expertise: &[i32; 8]) -> bool {
    let required = -i64::from(stats.complexity.unwrap_or(0));
    required <= 0
        || expertise
            .get(stats.discipline as usize)
            .is_some_and(|&n| i64::from(n) >= required)
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchematicSource {
    owner: Owner,
    id: OriginalId,
    pub name: String,
}

pub struct SchematicComponent {
    pub icon: Option<Arc<LoadedFrame>>,
    pub present: bool,
    pub source: Option<SchematicSource>,
    pub expertise: bool,
    pub name: String,
    pub discipline: i32,
    pub required: i32,
}

impl InteractiveWorld {
    fn component_owners(&self, crafter: &Owner) -> Vec<Owner> {
        let mut owners = vec![crafter.clone()];
        if *crafter != Owner::Player {
            owners.push(Owner::Player);
        }
        // Match the stable ID ordering of party_portraits, but start from
        // actual follower relationships, without summons or mind control.
        let followers = self
            .cache
            .scripts
            .followers
            .keys()
            .filter(|k| self.cache.scripts.following(k) && !self.merchant_owns(k))
            .filter_map(|k| parse_id(k).ok())
            .collect::<BTreeSet<_>>();
        for id in followers {
            let owner = self.actor_owner(id);
            if owner != *crafter
                && !self.cache.inventory.magick.down(id)
                && self.check_actor_inventory(id).is_ok()
            {
                owners.push(owner);
            }
        }
        owners
    }

    fn crafter(&self, follower: Option<&str>) -> Result<(Owner, CharacterStatistics), String> {
        let Some(key) = follower else {
            return Ok((Owner::Player, self.character_statistics()));
        };
        let order = self.active_npc(key)?;
        let (npc, tile) = self.cache.npc(order).ok_or("Crafter unavailable")?;
        let actor = self.npc_target(order, npc, tile)?;
        if !self.cache.scripts.following(key)
            || self.merchant_owns(key)
            || self.cache.inventory.magick.down(npc.id)
            || actor.unable()
            || actor.object_flags & 3 != 0
        {
            return Err("Crafter unavailable".into());
        }
        self.check_actor_inventory(npc.id)?;
        Ok((
            self.actor_owner(npc.id),
            actor.stats.ok_or("Crafter statistics unavailable")?,
        ))
    }

    pub fn can_manufacture(&self, key: &str) -> bool {
        self.crafter(Some(key)).is_ok()
    }
}

impl InventoryReader {
    pub fn learned_recipe(
        &mut self,
        world: &InteractiveWorld,
        follower: Option<&str>,
        discipline: usize,
        rank: u32,
    ) -> Result<Arc<SchematicReport>, String> {
        let id = recipe_id(discipline, rank).ok_or("Invalid schematic degree")?;
        if world.crafter(follower)?.1.degrees[discipline] < rank {
            return Err("This degree has not been learned".into());
        }
        self.recipe_report(id.0)
    }

    fn recipe_report(&mut self, id: i32) -> Result<Arc<SchematicReport>, String> {
        self.schematic_reports
            .entry(id)
            .or_insert_with(|| {
                schematics::load_schematic(&mut self.vfs, LegacyRecipeId(id))
                    .map(Arc::new)
                    .map_err(|e| e.to_string())
            })
            .clone()
    }

    pub fn schematic_page_components(
        &mut self,
        world: &InteractiveWorld,
        follower: Option<&str>,
        discipline: usize,
    ) -> Result<Vec<SchematicComponent>, String> {
        let id = 6000 + 10 * discipline as i32;
        let report = self
            .schematic_reports
            .entry(id)
            .or_insert_with(|| {
                schematics::load_schematic_title_page(&mut self.vfs, discipline)
                    .map(Arc::new)
                    .map_err(|e| e.to_string())
            })
            .clone()?;
        self.schematic_components(world, follower, &report)
    }

    pub(super) fn found_discipline(&mut self, id: i32) -> Result<i32, String> {
        let recipe = self.recipe_report(id)?;
        if id < 4000 {
            return Ok(id.saturating_sub(2000).max(0) / 200);
        }
        let product = recipe.legacy.variants[0].product;
        let proto = recipe.items[&product]
            .prototype
            .as_ref()
            .ok_or_else(|| format!("Missing product prototype for schematic {id}"))?;
        let (_, bytes) = read_bounded(
            &mut self.vfs,
            &proto.source.virtual_path,
            MAX_PROTOTYPE_BYTES,
        )
        .map_err(|e| e.to_string())?;
        let item = objects::prototype_defaults(&bytes, proto.header.id, proto.header.object_type)
            .map_err(|e| e.to_string())?
            .item
            .ok_or_else(|| format!("Missing product fields for schematic {id}"))?;
        Ok(item.discipline)
    }

    pub fn found_recipes(
        &mut self,
        world: &InteractiveWorld,
        discipline: usize,
    ) -> Result<Vec<i32>, String> {
        let mut ids = Vec::new();
        for &id in &world.cache.inventory.character.found_schematics {
            let group = self.found_discipline(id)?;
            if usize::try_from(group) == Ok(discipline) {
                ids.push(id);
            }
        }
        Ok(ids)
    }

    pub fn found_recipe(
        &mut self,
        world: &InteractiveWorld,
        id: i32,
    ) -> Result<Arc<SchematicReport>, String> {
        if !world
            .cache
            .inventory
            .character
            .found_schematics
            .contains(&id)
        {
            return Err("Schematic has not been found".into());
        }
        self.recipe_report(id)
    }

    pub fn portrait(&mut self, id: i32) -> Result<Arc<LoadedFrame>, String> {
        self.portrait_size(id, false)
    }
    pub fn portrait_size(&mut self, id: i32, large: bool) -> Result<Arc<LoadedFrame>, String> {
        self.portraits
            .entry((id, large))
            .or_insert_with(|| {
                let table = if (1..1000).contains(&id) {
                    "portrait/userport.mes"
                } else {
                    "portrait/gameport.mes"
                };
                let names = load_mes(&mut self.vfs, table).map_err(|e| e.to_string())?;
                let key = if id <= 0 { 1000 } else { id };
                let name = names
                    .mes
                    .get(key)
                    .ok_or_else(|| format!("Portrait {key} absent in {table}"))?;
                let path = format!(
                    "portrait/{}{}.bmp",
                    name.trim(),
                    if large { "_b" } else { "" }
                );
                let (source, bytes) = read_bounded(&mut self.vfs, &path, 4 * 1024 * 1024)
                    .map_err(|e| e.to_string())?;
                let bmp = crate::content::map_atlas::decode_bmp(&bytes)
                    .map_err(|e| format!("{source}: {e}"))?;
                let frame = crate::art::SpriteFrame {
                    width: bmp.size.0,
                    height: bmp.size.1,
                    pixels: bmp.pixels,
                    hotspot: (0, 0),
                    offset: (0, 0),
                };
                Ok(Arc::new(LoadedFrame {
                    source,
                    input_bytes: bytes.len(),
                    decoded: crate::art::DecodedFrame {
                        frame,
                        frame_count: 1,
                        rotation_count: 1,
                        stored_rotation: 0,
                        stored_palette: 0,
                        palette_key: [0; 3],
                        frames_per_second: 0,
                        action_frame: 0,
                        ignored_trailing_bytes: 0,
                    },
                }))
            })
            .clone()
    }

    pub fn sheet_art(&mut self, path: &str, frame: usize) -> Result<Arc<LoadedFrame>, String> {
        self.frames
            .load(&mut self.vfs, path, frame, 0, false)
            .map_err(|e| e.to_string())
    }

    pub fn schematic_components(
        &mut self,
        world: &InteractiveWorld,
        follower: Option<&str>,
        report: &SchematicReport,
    ) -> Result<Vec<SchematicComponent>, String> {
        let (owner, stats) = world.crafter(follower)?;
        let (inputs, _) = self.ingredients(world, &owner, report)?;
        inputs
            .into_iter()
            .map(|input| {
                let resolved = report
                    .items
                    .get(&input.reference)
                    .ok_or("Missing component definition")?;
                let (properties, inventory_art) = input.properties(&mut self.vfs, report)?;
                let mut icon = |id| {
                    super::super::super::inventory::inventory_frame(
                        &mut self.vfs,
                        &mut self.frames,
                        id,
                    )
                    .ok()
                };
                let art = properties
                    .paper_doll_art
                    .filter(|n| n >> 28 == 6)
                    .and_then(|n| icon(Some(n | 0x3000)))
                    .or_else(|| icon(inventory_art));
                Ok(SchematicComponent {
                    icon: art,
                    present: input.selected.is_some(),
                    source: input.selected.map(|s| {
                        let name = match &s.owner {
                            Owner::Player => world.cache.inventory.character.name.clone(),
                            Owner::OriginalObject(_, id) => world
                                .actor_order(*id)
                                .and_then(|k| world.cache.npc(k))
                                .map_or_else(String::new, |(npc, _)| self.npc_name(npc, true)),
                            Owner::Container(..) => unreachable!(),
                        };
                        SchematicSource {
                            owner: s.owner,
                            id: s.item.id,
                            name,
                        }
                    }),
                    expertise: adequate(&properties, &stats.expertise),
                    discipline: properties.discipline,
                    required: properties
                        .complexity
                        .unwrap_or_default()
                        .saturating_neg()
                        .max(0),
                    name: resolved
                        .name
                        .as_ref()
                        .map_or_else(String::new, |n| n.text.clone()),
                })
            })
            .collect()
    }

    fn ingredients(
        &mut self,
        world: &InteractiveWorld,
        owner: &Owner,
        report: &SchematicReport,
    ) -> Result<([Component; 2], BasicId), String> {
        let state = &world.cache.inventory.state;
        let mut records = world.records(&mut self.vfs);
        let packs = world
            .component_owners(owner)
            .into_iter()
            .map(|who| {
                let layout = records.layout(state, &who, None)?;
                Ok((who, layout))
            })
            .collect::<Result<Vec<_>, String>>()?;
        components(state, &packs, report).ok_or_else(|| "No supported recipe variant".into())
    }

    pub fn craft(
        &mut self,
        world: &mut InteractiveWorld,
        follower: Option<&str>,
        discipline: usize,
        rank: u32,
    ) -> Result<String, String> {
        let report = self.learned_recipe(world, follower, discipline, rank)?;
        self.craft_report(world, follower, &report)
    }

    pub fn craft_found(&mut self, world: &mut InteractiveWorld, id: i32) -> Result<String, String> {
        let report = self.found_recipe(world, id)?;
        self.craft_report(world, None, &report)
    }

    fn craft_report(
        &mut self,
        world: &mut InteractiveWorld,
        follower: Option<&str>,
        report: &SchematicReport,
    ) -> Result<String, String> {
        let definition = report.definition.as_ref().ok_or_else(|| {
            format!(
                "Incomplete schematic {}: {:?}",
                report.legacy.id.0, report.diagnostics
            )
        })?;
        let (owner, stats) = world.crafter(follower)?;
        let (inputs, product) = self.ingredients(world, &owner, report)?;
        let feedback = |index: usize, fallback: &str| {
            let message = &world.progression_rules().schematic_messages[index];
            if follower.is_some() && !message.is_empty() {
                message.clone()
            } else {
                fallback.to_owned()
            }
        };
        let missing = || feedback(0, "Required components are missing from the backpack");
        for component in &inputs {
            // Keep the existing player Combine feedback in ingredient order.
            // The NPC book reports CE's expertise indicator before absence.
            if follower.is_none() && component.selected.is_none() {
                return Err(missing());
            }
            let (properties, _) = component.properties(&mut self.vfs, report)?;
            if !adequate(&properties, &stats.expertise) {
                return Err(feedback(1, "Insufficient expertise for this component"));
            }
        }
        if inputs.iter().any(|c| c.selected.is_none()) {
            return Err(missing());
        }
        let header = report.items[&product]
            .prototype
            .as_ref()
            .ok_or("Unresolved product prototype")?
            .header;
        let message = feedback(
            2,
            &format!("Created {} × {}", definition.quantity, definition.title),
        );
        world.exchange(|world| {
            for input in inputs {
                let state = &mut world.cache.inventory.state;
                let Ingredient {
                    mut item,
                    owner,
                    slot,
                    ..
                } = input.selected.unwrap();
                let place = Place::Owned(owner);
                if *state.place(&item) != place {
                    return Err("Ingredient is no longer available".into());
                }
                // A second unit may come from the same ammunition stack.
                if let Some(change) = state.changes.get(&item.id) {
                    item = change.item.clone();
                }
                let units = ingredient_units(item.category, item.stats.quantity);
                if units > 1 {
                    item.stats.quantity = Some(units - 1);
                    state.put(item, place, Some(slot));
                } else {
                    state.put(item, Place::Consumed, None);
                }
            }
            // As in CE schematic_ui_process, create at the primary actor's
            // feet, then attempt normal insertion, stacking and auto-equip.
            for _ in 0..definition.quantity.get() {
                world.create_script_item(&mut self.vfs, header.id, follower.unwrap_or("player"))?;
            }
            world.cache.update_character_movement();
            Ok(message)
        })
    }
}
