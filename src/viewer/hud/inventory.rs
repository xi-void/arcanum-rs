use super::*;
use arcanum_rs::content::world::{
    InteractiveWorld, InventoryContents, InventoryEntry, InventoryReader,
};
use serde_json::{Value, json};
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::keyboard::{Key, NamedKey};

#[cfg(test)]
mod shop;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum InventoryView {
    Inventory,
    Container,
    Trade,
    // Both NPC services use the same paper doll and offer area. Keep
    // the existing inventory view name for installed interface packages.
    #[serde(rename = "identify")]
    ItemService,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Rating {
    Attack,
    Defense,
    NpcAttack,
    NpcDefense,
}

#[derive(Default)]
pub(super) struct InventoryPanel {
    pub(super) rating: Option<Rating>,
    view: Option<InventoryView>,
    target: Option<String>,
    revision: u64,
    backpack: Option<InventoryContents>,
    container: Option<InventoryContents>,
    scroll: [usize; 2],
    hovered: Option<String>,
    hovered_script: bool,
    suppress_examination: bool,
    service_press: Option<String>,
    error: Option<String>,
    script_message: Option<Arc<Feedback>>,
    vertical: bool,
    npc_paperdoll: bool,
    theft: bool,
    drag: Option<Drag>,
    pointer: Option<(u32, u32)>,
    quantity: Option<Quantity>,
}

impl InventoryPanel {
    pub(super) fn combat_info(&self) -> Option<(bool, arcanum_rs::content::world::CombatRatings)> {
        let rating = self.rating?;
        let npc = matches!(rating, Rating::NpcAttack | Rating::NpcDefense);
        Some((
            matches!(rating, Rating::Defense | Rating::NpcDefense),
            self.contents(usize::from(npc))?.ratings?,
        ))
    }

    pub(super) fn target_portrait(&self) -> Option<&Arc<LoadedFrame>> {
        self.container.as_ref()?.portrait.as_ref()
    }

    pub(super) fn selected_tab(&self, action: Option<Action>) -> bool {
        action
            == Some(if self.npc_paperdoll {
                Action::NpcEquipment
            } else {
                Action::NpcInventory
            })
    }
    pub(super) fn view(&self) -> Option<InventoryView> {
        self.view
    }

    fn owner(&self, index: usize) -> Option<&str> {
        if index == 0 {
            Some("player")
        } else {
            self.target.as_deref()
        }
    }

    fn contents(&self, index: usize) -> Option<&InventoryContents> {
        if index == 0 {
            self.backpack.as_ref()
        } else {
            self.container.as_ref()
        }
    }
}

struct Quantity {
    id: String,
    from: String,
    to: String,
    slot: Option<usize>,
    max: u32,
    input: String,
    replace: bool,
    unit_price: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(in crate::viewer) enum QuantityAction {
    Plus,
    Minus,
    All,
    Confirm,
    Cancel,
}

impl Quantity {
    fn for_transfer(
        item: &InventoryEntry,
        from: &str,
        to: &str,
        slot: Option<usize>,
        barter: bool,
    ) -> Option<Self> {
        let max = item.quantity?;
        if from == to || (barter && item.category != 6) || (!barter && max <= 1) {
            return None;
        }
        Some(Self {
            id: item.id.clone(),
            from: from.into(),
            to: to.into(),
            slot,
            max,
            input: if barter { "0".into() } else { max.to_string() },
            replace: true,
            unit_price: item.price.filter(|_| barter),
        })
    }

    fn amount(&self) -> Option<u32> {
        self.input.parse().ok().filter(|&n| n <= self.max)
    }

    fn total(&self) -> Option<u64> {
        Some(u64::from(self.unit_price?) * u64::from(self.amount()?))
    }

    fn edit(&mut self, key: &Key) -> Option<QuantityAction> {
        match key {
            Key::Named(NamedKey::Enter) => return Some(QuantityAction::Confirm),
            Key::Named(NamedKey::Escape) => return Some(QuantityAction::Cancel),
            Key::Named(NamedKey::Backspace | NamedKey::Delete) => {
                self.input.pop();
                self.replace = false;
            }
            Key::Character(key) if key.len() == 1 && key.as_bytes()[0].is_ascii_digit() => {
                if self.replace {
                    self.input.clear();
                    self.replace = false;
                }
                if self.input.len() < 10 {
                    self.input.push_str(key);
                }
            }
            _ => return None,
        }
        if self.unit_price.is_some() {
            let amount = self.input.parse::<u64>().unwrap_or(0);
            self.input = amount.min(u64::from(self.max)).to_string();
        }
        None
    }
}

struct Drag {
    id: String,
    source: usize,
    equipped: Option<EquipmentSlot>,
    grab_cell: [i32; 2],
    grab_pixels: [i32; 2],
    scale: u32,
}

struct PlacementPreview {
    component: usize,
    rect: Rect,
    clip: Rect,
    valid: bool,
    slot: Option<(usize, usize)>,
}

const GRIDS: [Binding; 2] = [Binding::Backpack, Binding::ContainerGrid];

struct GridView {
    clip: Rect,
    full: Rect,
    scale: u32,
    cell: u32,
    rows: usize,
    offset: usize,
}

impl GridView {
    fn area(&self, col: i32, row: i32, cells: [usize; 2]) -> Rect {
        let edge = |at: i32| (at * self.cell as i32 * self.scale as i32).div_euclid(100);
        // Euclidean rounding keeps a partially scrolled multi-cell item aligned
        // with the same cell boundaries as the visible rows.
        let y = |at: i32| (at * self.cell as i32 * self.scale as i32).div_euclid(100);
        Rect {
            x: self.full.x + edge(col),
            y: self.full.y + y(row),
            w: (edge(col + cells[0] as i32) - edge(col)) as u32,
            h: (y(row + cells[1] as i32) - y(row)) as u32,
        }
    }

    fn cell_at(&self, point: (u32, u32)) -> Option<[i32; 2]> {
        self.clip.contains(point).then(|| {
            let axis = |pixel: u32, origin: i32| {
                ((i64::from(pixel) - i64::from(origin) + 1) * 100 - 1)
                    .div_euclid(i64::from(self.cell * self.scale)) as i32
            };
            [axis(point.0, self.full.x), axis(point.1, self.full.y)]
        })
    }

    fn item_area(&self, slot: usize, columns: usize, cells: [usize; 2]) -> Rect {
        self.area(
            (slot % columns) as i32,
            (slot / columns) as i32 - self.offset as i32,
            cells,
        )
    }

    fn icon_area(
        &self,
        slot: usize,
        columns: usize,
        cells: [usize; 2],
        frame: &SpriteFrame,
    ) -> Rect {
        let col = (slot % columns) as i32 * self.cell as i32;
        let row = ((slot / columns) as i32 - self.offset as i32) * self.cell as i32;
        let edge = |unit: i32| (unit * self.scale as i32).div_euclid(100);
        let width = frame.width;
        let height = frame.height;
        let x = col + (cells[0] as i32 * self.cell as i32 - width as i32) / 2;
        let y = row + (cells[1] as i32 * self.cell as i32 - height as i32) / 2;
        Rect {
            x: self.full.x + edge(x),
            y: self.full.y + edge(y),
            w: (edge(x + width as i32) - edge(x)).max(1) as u32,
            h: (edge(y + height as i32) - edge(y)).max(1) as u32,
        }
    }
}

impl Hud {
    pub(in crate::viewer) fn has_inventory(&self) -> bool {
        self.components
            .iter()
            .any(|part| part.config.inventory_panel && !part.config.hidden)
    }

    pub(in crate::viewer) fn inventory_open(&self) -> bool {
        self.inventory.view.is_some()
    }

    pub(in crate::viewer) fn hovered_inventory_item(&self) -> Option<&str> {
        self.inventory
            .hovered
            .as_deref()
            .filter(|_| self.inventory.hovered_script)
    }

    pub(in crate::viewer) fn inventory_notice(&self) -> Option<Arc<Feedback>> {
        if self.inventory.error.is_some()
            || self.choosing_quantity()
            || self.inventory.view == Some(InventoryView::ItemService)
        {
            return None;
        }
        self.inventory.script_message.clone()
    }

    pub(in crate::viewer) fn show_default_examination(&mut self, allow: bool) {
        if self.inventory.suppress_examination == allow {
            self.inventory.suppress_examination = !allow;
            if !allow {
                self.item_examination(None);
            }
        }
    }

    pub(in crate::viewer) fn container_sound(&self) -> Option<(&str, i32)> {
        Some((
            self.inventory.target.as_deref()?,
            self.inventory.container.as_ref()?.container_sound?,
        ))
    }

    pub(in crate::viewer) fn close_inventory(&mut self) -> bool {
        let was_open = self.inventory_open();
        if was_open {
            self.inventory = InventoryPanel::default();
            self.clear_message();
            self.set_label(Binding::InventoryHover, "");
            self.set_label(Binding::IdentificationOffer, "");
            self.item_examination(None);
            self.clear_layout();
        }
        was_open
    }

    pub(in crate::viewer) fn dismiss_inventory(&mut self, world: &mut InteractiveWorld) -> bool {
        world.close_theft_inventory();
        self.close_inventory()
    }

    pub(in crate::viewer) fn prepare_ability_inventory(
        &mut self,
        reader: &mut InventoryReader,
        world: &mut InteractiveWorld,
    ) -> Result<(), String> {
        if world.selecting_spell_item() {
            if self.inventory.view != Some(InventoryView::Inventory) {
                self.dismiss_inventory(world);
                self.open_inventory(reader, world, None)?;
            }
        } else if world.selecting_skill() || world.selected_spell().is_some() {
            self.dismiss_inventory(world);
        }
        Ok(())
    }

    pub(in crate::viewer) fn open_inventory(
        &mut self,
        reader: &mut InventoryReader,
        world: &InteractiveWorld,
        target: Option<String>,
    ) -> Result<(), String> {
        if !self.has_inventory() {
            return Err("The active UI package has no inventory panel".into());
        }
        let next = (|| -> Result<_, String> {
            let container = target
                .as_deref()
                .map(|id| reader.contents(world, Some(id)))
                .transpose()?;
            let backpack = reader.contents(world, None)?;
            Ok((backpack, container))
        })();
        let (backpack, container) = next.inspect_err(|error| {
            self.inventory.error = Some(error.clone());
        })?;
        self.close_inventory();
        self.inventory_rebuilds += 1;
        self.inventory = InventoryPanel {
            view: Some(if world.item_service().is_some() {
                InventoryView::ItemService
            } else if world.trading() {
                InventoryView::Trade
            } else if target.is_some() {
                InventoryView::Container
            } else {
                InventoryView::Inventory
            }),
            target,
            backpack: Some(backpack),
            container,
            theft: world.pick_pocket_open(),
            revision: world.inventory_revision(),
            ..InventoryPanel::default()
        };
        self.update_inventory_labels(world);
        self.clear_layout();
        Ok(())
    }

    pub(in crate::viewer) fn refresh_inventory(
        &mut self,
        reader: &mut InventoryReader,
        world: &mut InteractiveWorld,
    ) {
        if let Some(message) = world.take_inventory_feedback() {
            if self.inventory_open() {
                self.inventory.script_message = Some(Arc::new(message));
            } else {
                world.set_feedback(message);
            }
        }
        let revision = world.inventory_revision();
        if (world.item_service().is_some()
            && self.inventory.view != Some(InventoryView::ItemService))
            || (world.trading()
                && (self.inventory.view != Some(InventoryView::Trade)
                    || self.inventory.target.as_deref() != world.trade_target()))
        {
            if let Err(error) =
                self.open_inventory(reader, world, world.trade_target().map(str::to_owned))
            {
                world.close_dialogue(&error);
            }
            return;
        }
        if self.inventory.theft && !world.pick_pocket_open() {
            self.close_inventory();
            return;
        }
        if !self.inventory_open() || self.inventory.revision == revision {
            return;
        }
        let scroll = self.inventory.scroll;
        let vertical = self.inventory.vertical;
        let paperdoll = self.inventory.npc_paperdoll;
        let error = self.inventory.error.take();
        let script_message = self.inventory.script_message.take();
        let quantity = self.inventory.quantity.take();
        let target = self.inventory.target.clone();
        let pointer = self.inventory.pointer;
        match self.open_inventory(reader, world, target) {
            Ok(()) => {
                self.inventory.scroll = scroll;
                self.inventory.vertical = vertical;
                self.inventory.pointer = pointer;
                self.inventory.npc_paperdoll = paperdoll && self.npc_equipment_available();
                self.inventory.error = error;
                self.inventory.script_message = script_message;
                self.inventory.quantity = quantity.filter(|q| {
                    q.unit_price.is_some()
                        && self.quantity_source(q).is_some_and(|item| {
                            item.quantity == Some(q.max) && item.price == q.unit_price
                        })
                });
            }
            Err(error) => {
                if world.trading() {
                    self.inventory.revision = revision;
                } else {
                    self.dismiss_inventory(world);
                }
                self.inventory.error = Some(error);
            }
        }
    }

    fn update_inventory_labels(&mut self, world: &InteractiveWorld) {
        if let Some(trade) = world.trade_diagnostic() {
            self.set_label(Binding::MerchantName, trade["name"].as_str().unwrap_or(""));
            self.set_label(Binding::MerchantGold, &trade["gold"].to_string());
        }
        let counts = world.inventory_counters();
        for (binding, value) in [
            Binding::InventoryGold,
            Binding::InventoryArrows,
            Binding::InventoryBullets,
            Binding::InventoryCharges,
            Binding::InventoryFuel,
        ]
        .into_iter()
        .zip(counts)
        {
            self.set_label(binding, &value.to_string());
        }
        let stats = world.character_statistics();
        self.set_label(
            Binding::InventoryWeight,
            &format!("Weight: {} st", stats.weight.unwrap_or_default()),
        );
        self.set_label(
            Binding::InventoryBurden,
            &format!(
                "Encumbrance: {} ({})",
                stats.encumbrance.map_or("", |tier| tier.name()),
                stats
                    .encumbrance
                    .map_or(0, |tier| tier.threshold(stats.carry_capacity))
            ),
        );
        self.set_label(
            Binding::InventorySpeed,
            &stats
                .speed
                .map_or_else(String::new, |speed| format!("Speed: {speed}")),
        );
        if let Some(info) = self.inventory.backpack.as_ref().and_then(|b| b.ratings) {
            self.set_label(Binding::InventoryAttack, &info.attack.to_string());
            self.set_label(Binding::InventoryDefense, &info.defense.to_string());
        }
        if let Some(info) = self.inventory.container.as_ref().and_then(|c| c.ratings) {
            self.set_label(Binding::NpcInventoryAttack, &info.attack.to_string());
            self.set_label(Binding::NpcInventoryDefense, &info.defense.to_string());
        }
        let msr = self
            .equipped(EquipmentSlot::Weapon)
            .and_then(|i| i.msr_warning.clone());
        self.set_label(Binding::InventoryWeaponMsr, msr.as_deref().unwrap_or(""));
    }

    fn equipment_at(&self, point: (u32, u32)) -> Option<(EquipmentSlot, &Placement)> {
        self.placed
            .iter()
            .enumerate()
            .find_map(|(index, placement)| {
                let placement = placement.as_ref()?;
                let slot = self.components[index].config.equipment_slot?;
                placement.rect.contains(point).then_some((slot, placement))
            })
    }

    fn npc_equipment_available(&self) -> bool {
        self.inventory
            .container
            .as_ref()
            .is_some_and(|c| c.paperdoll_available)
    }

    pub(super) fn inventory_component_visible(&self, c: &Element) -> bool {
        match c.action {
            Some(Action::NpcInventory | Action::NpcEquipment) => {
                return self.npc_equipment_available();
            }
            Some(Action::InventoryTakeAll) if self.inventory.theft => return false,
            Some(Action::InventoryScrollUp | Action::InventoryScrollDown)
                if self.inventory.npc_paperdoll =>
            {
                return false;
            }
            _ => {}
        }
        if matches!(
            c.binding,
            Some(Binding::ContainerGrid | Binding::ContainerThumb)
        ) && self.inventory.npc_paperdoll
        {
            return false;
        }
        !c.npc_paperdoll || self.inventory.npc_paperdoll
    }

    pub(super) fn equipped(&self, slot: EquipmentSlot) -> Option<&InventoryEntry> {
        self.inventory
            .contents(usize::from(self.inventory.npc_paperdoll))?
            .equipment
            .iter()
            .find(|item| item.equipment == Some(slot))
    }

    fn grid(&self, index: usize) -> Option<(GridView, &InventoryContents)> {
        let component = self.placed_bound(GRIDS[index])?;
        let placement = self.placed.get(component)?.as_ref()?;
        let contents = self.inventory.contents(index)?;
        let config = &self.components[component].config;
        let cell = config.cell?;
        let rows = (config.size[1] / cell) as usize;
        // A package can change the visual cell size and visible height. Slot
        // numbering always uses the authoritative column count.
        if (config.size[0] / cell) as usize != contents.columns {
            return None;
        }
        Some((
            GridView {
                clip: placement.rect,
                full: placement.full,
                scale: placement.scale,
                cell,
                rows,
                offset: self.inventory.scroll[index].min(contents.rows.saturating_sub(rows)),
            },
            contents,
        ))
    }

    pub(in crate::viewer) fn scroll_inventory(
        &mut self,
        point: Option<(u32, u32)>,
        delta: i32,
    ) -> bool {
        let index = if let Some(point) = point {
            if self
                .grid(0)
                .is_some_and(|(grid, _)| grid.clip.contains(point))
            {
                0
            } else if self
                .grid(1)
                .is_some_and(|(grid, _)| grid.clip.contains(point))
                || self
                    .bounds(Binding::ContainerThumb)
                    .is_some_and(|(rect, _)| rect.contains(point))
            {
                1
            } else {
                return false;
            }
        } else {
            1
        };
        let Some((grid, contents)) = self.grid(index) else {
            return false;
        };
        let offset = grid
            .offset
            .saturating_add_signed(delta as isize)
            .min(contents.rows.saturating_sub(grid.rows));
        if offset == grid.offset {
            return false;
        }
        self.inventory.scroll[index] = offset;
        true
    }

    fn grid_item(&self, point: (u32, u32)) -> Option<(usize, GridView, &InventoryEntry)> {
        (0..GRIDS.len()).find_map(|index| {
            let (grid, contents) = self.grid(index)?;
            if !grid.clip.contains(point) {
                return None;
            }
            let item = contents.entries.iter().find(|item| {
                grid.item_area(item.slot, contents.columns, item.cells)
                    .contains(point)
            })?;
            Some((index, grid, item))
        })
    }

    pub(in crate::viewer) fn carried_item_at(&self, point: (u32, u32)) -> Option<&str> {
        let item = self
            .grid_item(point)
            .filter(|(index, _, _)| *index == 0)
            .map(|(_, _, i)| i)
            .or_else(|| {
                self.equipment_at(point)
                    .filter(|_| !self.inventory.npc_paperdoll)
                    .and_then(|(slot, _)| self.equipped(slot))
            })?;
        Some(&item.id)
    }

    pub(in crate::viewer) fn select_inventory_target(
        &mut self,
        world: &mut InteractiveWorld,
        point: Option<(u32, u32)>,
        button: MouseButton,
        state: ElementState,
    ) -> bool {
        if state == ElementState::Released && crate::viewer::release_target_button(world, button) {
            self.dismiss_inventory(world);
            return false;
        }
        let Some(point) = point else { return false };
        // CE's inventory picker targets on button-down. The release can belong
        // to the click that opened the picker from the spellbook.
        if (button, state) != (MouseButton::Left, ElementState::Pressed) {
            return false;
        }
        let item = match self.hit(point) {
            Hit::Button(Action::Hotkey(n)) => match &world.hotkeys()[n] {
                Some(arcanum_rs::content::world::Hotkey::Item { id, .. }) => Some(id.clone()),
                _ => None,
            },
            Hit::Button(_) => None,
            _ => self.carried_item_at(point).map(str::to_owned),
        };
        if item.is_some_and(|id| world.select_spell_item(&id)) {
            if world.selecting_skill() || world.selected_scroll_hotkey().is_some() {
                self.dismiss_inventory(world);
            }
            return true;
        }
        false
    }

    pub(in crate::viewer) fn item_service_click(
        &mut self,
        reader: &mut InventoryReader,
        world: &mut InteractiveWorld,
        point: Option<(u32, u32)>,
        button: MouseButton,
        pressed: bool,
    ) -> bool {
        if self.inventory.view != Some(InventoryView::ItemService) {
            return false;
        }
        let item = point
            .and_then(|p| self.carried_item_at(p))
            .map(str::to_owned);
        if button == MouseButton::Left && pressed {
            self.inventory.service_press = item.clone();
        } else if button == MouseButton::Left {
            let down = self.inventory.service_press.take();
            if let Some(key) = &item
                && down.as_ref() == Some(key)
                && let Some(kind) = world.item_service()
            {
                self.inventory.error = reader.pay_for_item_service(world, key, kind).err();
                self.refresh_inventory(reader, world);
                self.inventory_hover(point);
            }
        }
        item.is_some() || button == MouseButton::Right
    }

    pub(in crate::viewer) fn begin_inventory_drag(&mut self, point: (u32, u32)) -> Option<i32> {
        if let Some((slot, placement)) = self.equipment_at(point)
            && let Some(item) = self.equipped(slot)
        {
            let sound = item.pickup_sound;
            self.inventory.drag = Some(Drag {
                id: item.id.clone(),
                source: usize::from(self.inventory.npc_paperdoll),
                equipped: Some(slot),
                grab_cell: [0, 0],
                grab_pixels: [
                    point.0 as i32 - placement.full.x,
                    point.1 as i32 - placement.full.y,
                ],
                scale: placement.scale,
            });
            self.inventory.pointer = Some(point);
            self.inventory.error = None;
            return Some(sound);
        }
        let (source, grid, item) = self.grid_item(point)?;
        let sound = item.pickup_sound;
        let columns = self
            .inventory
            .contents(source)
            .expect("visible grid")
            .columns;
        let [col, row] = grid.cell_at(point).expect("point over grid");
        let rect = grid.item_area(item.slot, columns, item.cells);
        self.inventory.drag = Some(Drag {
            id: item.id.clone(),
            source,
            equipped: None,
            grab_cell: [
                col - (item.slot % columns) as i32,
                row + grid.offset as i32 - (item.slot / columns) as i32,
            ],
            grab_pixels: [point.0 as i32 - rect.x, point.1 as i32 - rect.y],
            scale: grid.scale,
        });
        self.inventory.pointer = Some(point);
        self.inventory.error = None;
        Some(sound)
    }

    pub(super) fn inventory_cursor(&self) -> Option<(&str, [i32; 2])> {
        let drag = self.inventory.drag.as_ref()?;
        let item = self.dragged_item(drag)?;
        Some((
            &item.icon.as_ref().ok()?.source.virtual_path,
            drag.grab_pixels,
        ))
    }
    pub(in crate::viewer) fn dragging_inventory(&self) -> bool {
        self.inventory.drag.is_some()
    }

    pub(in crate::viewer) fn cancel_inventory_drag(&mut self) -> bool {
        let dragging = self.inventory.drag.take().is_some();
        if self.inventory.quantity.take().is_some() {
            self.cancel_press();
            self.clear_layout();
            self.inventory_hover(self.inventory.pointer);
            return true;
        }
        dragging
    }

    pub(super) fn choosing_quantity(&self) -> bool {
        self.inventory.quantity.is_some()
    }

    pub(super) fn barter_quantity(&self) -> bool {
        self.inventory
            .quantity
            .as_ref()
            .is_some_and(|q| q.unit_price.is_some())
    }

    fn quantity_source(&self, q: &Quantity) -> Option<&InventoryEntry> {
        self.inventory
            .contents(usize::from(q.from != "player"))?
            .entries
            .iter()
            .find(|i| i.id == q.id)
    }

    pub(super) fn quantity_item(&self) -> Option<&InventoryEntry> {
        self.quantity_source(self.inventory.quantity.as_ref()?)
    }

    pub(in crate::viewer) fn quantity_event(
        &mut self,
        reader: &mut InventoryReader,
        world: &mut InteractiveWorld,
        event: &WindowEvent,
        point: Option<(u32, u32)>,
    ) -> bool {
        let Some(q) = &mut self.inventory.quantity else {
            return false;
        };
        let action = match event {
            WindowEvent::KeyboardInput {
                event: key,
                is_synthetic: false,
                ..
            } if key.state.is_pressed() => q.edit(&key.logical_key),
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => point.and_then(|p| {
                if state.is_pressed() {
                    self.press(p);
                } else if let Some(Action::Quantity(action)) = self.release(p) {
                    return Some(action);
                }
                None
            }),
            WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. }
            | WindowEvent::KeyboardInput { .. } => None,
            _ => return false,
        };
        if let Some(action) = action {
            self.quantity_action(reader, world, action);
        }
        self.inventory_hover(point);
        true
    }

    fn quantity_action(
        &mut self,
        reader: &mut InventoryReader,
        world: &mut InteractiveWorld,
        action: QuantityAction,
    ) {
        if action == QuantityAction::Confirm && self.barter_quantity() {
            if world.trade_target() != self.inventory.target.as_deref() {
                self.cancel_inventory_drag();
                return;
            }
            self.refresh_inventory(reader, world);
        }
        let Some(q) = &mut self.inventory.quantity else {
            return;
        };
        let amount = q.amount();
        let next = match action {
            QuantityAction::Plus => amount.unwrap_or(0).saturating_add(1).min(q.max),
            QuantityAction::Minus => amount.unwrap_or(0).saturating_sub(1),
            QuantityAction::All => q.max,
            QuantityAction::Confirm | QuantityAction::Cancel => {
                if action == QuantityAction::Confirm {
                    let Some(n) = amount else { return };
                    if n > 0 {
                        self.inventory.error = reader
                            .transfer_quantity(world, &q.id, (&q.from, &q.to), q.slot, n)
                            .err();
                    } else if q.unit_price.is_none() {
                        return;
                    }
                }
                self.cancel_inventory_drag();
                return;
            }
        };
        q.input = next.to_string();
        q.replace = false;
        self.inventory_hover(self.inventory.pointer);
    }

    fn dragged_item(&self, drag: &Drag) -> Option<&InventoryEntry> {
        if let Some(slot) = drag.equipped {
            return self.equipped(slot);
        }
        self.inventory
            .contents(drag.source)?
            .entries
            .iter()
            .find(|item| item.id == drag.id)
    }

    fn preview(&self, drag: &Drag, point: (u32, u32)) -> Option<PlacementPreview> {
        let item = self.dragged_item(drag)?;
        for (index, binding) in GRIDS.into_iter().enumerate() {
            let Some((grid, contents)) = self.grid(index) else {
                continue;
            };
            let Some([col, row]) = grid.cell_at(point) else {
                continue;
            };
            let x = col - drag.grab_cell[0];
            let y = row - drag.grab_cell[1];
            let absolute_row = y + grid.offset as i32;
            let slot = (x >= 0 && absolute_row >= 0)
                .then(|| absolute_row as usize * contents.columns + x as usize);
            return Some(PlacementPreview {
                component: self.placed_bound(binding)?,
                rect: grid.area(x, y, item.cells),
                clip: grid.clip,
                valid: item.movable
                    && (drag.equipped.is_none() || index == 0 && item.removable)
                    && !(self.inventory.theft && drag.source == 1 && index == 1)
                    && (drag.source == index || item.removable)
                    && slot.is_some_and(|slot| contents.fits(item, slot, drag.source == index)),
                slot: slot.map(|slot| (index, slot)),
            });
        }
        let component = self.placed_bound(Binding::InventoryDrop)?;
        let placement = self.placed[component].as_ref()?;
        placement.rect.contains(point).then_some(PlacementPreview {
            component,
            rect: placement.full,
            clip: placement.rect,
            valid: drag.source == 0 && drag.equipped.is_none() && item.movable && item.removable,
            slot: None,
        })
    }

    pub(in crate::viewer) fn finish_inventory_drag(
        &mut self,
        reader: &mut InventoryReader,
        world: &mut InteractiveWorld,
        point: Option<(u32, u32)>,
        self_target: bool,
    ) {
        let Some(drag) = self.inventory.drag.take() else {
            return;
        };
        if let Some(Hit::Button(Action::Hotkey(n))) = point.map(|p| self.hit(p)) {
            if drag.source == 0 && drag.equipped.is_none() {
                self.inventory.error = reader.assign_hotkey(world, n, None, Some(&drag.id)).err();
            }
            return;
        }
        if let Some((rect, _)) = self.bounds(Binding::InventoryGamble)
            && point.is_some_and(|p| rect.contains(p))
        {
            if drag.source == 1 && self.inventory.view == Some(InventoryView::Trade) {
                self.inventory.error = Some(match reader.gamble(world, &drag.id) {
                    Ok(r) if r["success"] == true => "You won the item".into(),
                    Ok(r) => format!("You lost {} gold", r["stake"]),
                    Err(e) => e,
                });
            }
            return;
        }
        if let Some((rect, _)) = self.bounds(Binding::InventoryUse)
            && point.is_some_and(|p| rect.contains(p))
        {
            if drag.source == 0
                && drag.equipped.is_none()
                && self.inventory.view != Some(InventoryView::Trade)
            {
                match reader.use_backpack_item(world, &drag.id, self_target) {
                    Ok(()) => {
                        self.dismiss_inventory(world);
                    }
                    Err(e) => self.inventory.error = Some(e),
                }
            }
            return;
        }
        if let Some((slot, _)) = point.and_then(|point| self.equipment_at(point)) {
            if !self.inventory.npc_paperdoll && drag.source == 0 && drag.equipped.is_none() {
                self.inventory.error = reader
                    .change_equipment(world, slot, Some(&drag.id), None)
                    .err();
            }
            return;
        }
        let Some(preview) = point.and_then(|point| self.preview(&drag, point)) else {
            return;
        };
        if !preview.valid {
            self.inventory.error = Some("Item cannot be placed at this destination".into());
            return;
        }
        if let Some(slot) = drag.equipped
            && drag.source == 0
        {
            if let Some((0, cell)) = preview.slot {
                self.inventory.error = reader.change_equipment(world, slot, None, Some(cell)).err();
            }
            return;
        }
        let from = self.inventory.owner(drag.source).expect("drag source");
        let to = preview
            .slot
            .and_then(|(index, _)| self.inventory.owner(index))
            .unwrap_or("ground");
        if !self.inventory.theft
            && let Some(q) = self.dragged_item(&drag).and_then(|item| {
                Quantity::for_transfer(
                    item,
                    from,
                    to,
                    preview.slot.map(|(_, cell)| cell),
                    self.inventory.view == Some(InventoryView::Trade) && preview.slot.is_some(),
                )
            })
        {
            self.request_quantity(reader, world, q, point);
            return;
        }
        let result = if let Some((index, slot)) = preview.slot {
            if index == drag.source
                && self
                    .dragged_item(&drag)
                    .is_some_and(|item| item.slot == slot)
            {
                return;
            }
            reader.transfer(
                world,
                &drag.id,
                self.inventory.owner(drag.source).expect("drag source"),
                self.inventory.owner(index).expect("drag destination"),
                Some(slot),
            )
        } else {
            reader.drop_item(world, &drag.id)
        };
        self.inventory.error = transfer_feedback(result);
    }

    pub(in crate::viewer) fn quick_inventory_transfer(
        &mut self,
        reader: &mut InventoryReader,
        world: &mut InteractiveWorld,
        point: (u32, u32),
    ) {
        if let Some((slot, _)) = self.equipment_at(point) {
            if let Some(item) = self.equipped(slot) {
                self.inventory.error = if self.inventory.npc_paperdoll {
                    transfer_feedback(reader.transfer(
                        world,
                        &item.id,
                        self.inventory.owner(1).expect("NPC paperdoll"),
                        "player",
                        None,
                    ))
                } else {
                    reader.change_equipment(world, slot, None, None).err()
                };
            }
        } else if self.inventory.view == Some(InventoryView::Inventory) {
            if let Some((0, _, item)) = self.grid_item(point) {
                let scroll = world.can_quick_use_scroll(&item.id);
                let written = world.is_readable(&item.id);
                if !scroll
                    && !written
                    && !world.is_food(&item.id)
                    && !world.can_quick_use_script_item(&item.id)
                {
                    return;
                }
                self.inventory.error = reader.use_backpack_item(world, &item.id, !scroll).err();
                if self.inventory.error.is_none()
                    && (written || scroll && !world.selecting_spell_item())
                {
                    self.close_inventory();
                }
            }
        } else if let Some((index, _, item)) = self.grid_item(point)
            && let (Some(from), Some(to)) =
                (self.inventory.owner(index), self.inventory.owner(1 - index))
        {
            if self.inventory.view == Some(InventoryView::Trade)
                && let Some(q) = Quantity::for_transfer(item, from, to, None, true)
            {
                self.request_quantity(reader, world, q, Some(point));
            } else {
                self.inventory.error =
                    transfer_feedback(reader.transfer(world, &item.id, from, to, None));
            }
        }
    }

    pub(super) fn remove_hotkey_at(
        &mut self,
        reader: &mut InventoryReader,
        world: &mut InteractiveWorld,
        index: usize,
        point: (u32, u32),
    ) -> Result<(), String> {
        if let Some(arcanum_rs::content::world::Hotkey::Item { id, .. }) = &world.hotkeys()[index] {
            for side in 0..GRIDS.len() {
                if let Some((grid, contents)) = self.grid(side)
                    && let Some([x, y]) = grid.cell_at(point)
                    && let Some(owner) = self.inventory.owner(side)
                {
                    let cell = (y as usize + grid.offset) * contents.columns + x as usize;
                    reader.transfer(world, id, "player", owner, Some(cell))?;
                    return Ok(());
                }
            }
            if !self.inventory.npc_paperdoll
                && let Some((slot, _)) = self.equipment_at(point)
            {
                reader.change_equipment(world, slot, Some(id), None)?;
                return Ok(());
            }
        }
        reader.assign_hotkey(world, index, None, None)
    }

    fn request_quantity(
        &mut self,
        reader: &mut InventoryReader,
        world: &mut InteractiveWorld,
        quantity: Quantity,
        point: Option<(u32, u32)>,
    ) {
        // Even a stale or refused ammunition quote must never fall back to a whole-stack trade.
        if self.inventory.view == Some(InventoryView::Trade) && quantity.to != "ground" {
            if quantity.unit_price.is_none() {
                self.inventory.error = self.quantity_source(&quantity).map(|i| i.detail.clone());
                return;
            }
            if quantity.max <= 1 {
                self.inventory.error = reader
                    .transfer_quantity(
                        world,
                        &quantity.id,
                        (&quantity.from, &quantity.to),
                        quantity.slot,
                        quantity.max,
                    )
                    .err();
                return;
            }
        }
        self.inventory.quantity = Some(quantity);
        self.inventory.error = None;
        self.cancel_press();
        self.clear_layout();
        self.inventory_hover(point);
    }

    pub(in crate::viewer) fn inventory_action(
        &mut self,
        reader: &mut InventoryReader,
        world: &mut InteractiveWorld,
        action: Action,
    ) {
        self.inventory.error = match action {
            Action::Quantity(action) => return self.quantity_action(reader, world, action),
            Action::NpcEquipment | Action::NpcInventory
                if self.npc_equipment_available() && !self.dragging_inventory() =>
            {
                self.inventory.npc_paperdoll = action == Action::NpcEquipment;
                self.inventory.hovered = None;
                self.clear_layout();
                None
            }
            Action::InventoryTakeAll => self
                .inventory
                .target
                .as_deref()
                .and_then(|target| reader.take_all(world, target).err()),
            Action::InventoryArrange => {
                let result = reader.arrange(
                    world,
                    self.inventory.target.as_deref(),
                    self.inventory.vertical,
                );
                if result.is_ok() {
                    self.inventory.vertical = !self.inventory.vertical;
                    self.inventory.scroll = [0; 2];
                }
                result.err()
            }
            _ => return,
        };
    }

    pub(super) fn inventory_hover(&mut self, point: Option<(u32, u32)>) -> bool {
        if !self.inventory_open() {
            return false;
        }
        let moved = std::mem::replace(&mut self.inventory.pointer, point) != point;
        if moved {
            self.inventory.script_message = None;
        }
        let rating = point
            .filter(|_| {
                self.inventory.drag.is_none()
                    && self.inventory.quantity.is_none()
                    && self.inventory.error.is_none()
                    && self.inventory.script_message.is_none()
            })
            .and_then(|point| {
                self.placed
                    .iter()
                    .zip(&self.components)
                    .rev()
                    .find_map(|(p, c)| {
                        let rating = c.config.rating?;
                        p.as_ref()?.rect.contains(point).then_some(rating)
                    })
            });
        let rating_changed = std::mem::replace(&mut self.inventory.rating, rating) != rating;
        let item = if let Some(drag) = &self.inventory.drag {
            self.dragged_item(drag)
        } else {
            point.and_then(|point| {
                self.grid_item(point).map(|(_, _, item)| item).or_else(|| {
                    self.equipment_at(point)
                        .and_then(|(slot, _)| self.equipped(slot))
                })
            })
        };
        let id = item.map(|item| item.id.clone());
        let feedback = self
            .inventory
            .error
            .as_deref()
            .or_else(|| self.inventory.script_message.as_deref().map(Feedback::text));
        let scripted = item.is_some_and(|i| i.has_examine_script)
            && self.inventory.quantity.is_none()
            && feedback.is_none();
        let detailed = self.bound(Binding::ItemName).is_some();
        let examination = item
            .filter(|_| {
                !(scripted && self.inventory.hovered == id && self.inventory.suppress_examination)
                    && self.inventory.quantity.is_none()
                    && (feedback.is_none()
                        || self.inventory.view == Some(InventoryView::ItemService))
            })
            .map(|i| i.examination.clone());
        let message = if rating.is_some() {
            String::new()
        } else if let Some(quantity) = &self.inventory.quantity {
            format!(
                "Quantity (1–{}): {}   Enter to move, Esc to cancel",
                quantity.max, quantity.input
            )
        } else if let Some(message) = feedback
            && self.inventory.view != Some(InventoryView::ItemService)
        {
            message.to_owned()
        } else if let Some(item) = item {
            if detailed {
                String::new()
            } else {
                format!("{}\n{}", item.name, item.detail)
            }
        } else {
            point
                .and_then(|point| {
                    self.placed
                        .iter()
                        .enumerate()
                        .rev()
                        .find_map(|(index, placement)| {
                            placement
                                .as_ref()?
                                .rect
                                .contains(point)
                                .then(|| &self.components[index].config)
                                .filter(|c| c.help_entry.is_none())
                                .and_then(|c| c.hover_message.clone())
                        })
                })
                .unwrap_or_default()
        };
        if self.inventory.view == Some(InventoryView::ItemService) {
            let offer = self
                .inventory
                .error
                .as_ref()
                .filter(|_| self.inventory.hovered == id)
                .or_else(|| item.and_then(|i| i.service_offer.as_ref()))
                .cloned()
                .unwrap_or_default();
            if self.inventory.hovered != id {
                self.inventory.error = None;
            }
            self.set_label(Binding::IdentificationOffer, &offer);
        } else if self.inventory.view == Some(InventoryView::Trade) {
            let quote = self.inventory.quantity.as_ref().and_then(|q| {
                Some(format!(
                    "{} of {} at {} gold = {}",
                    q.input,
                    q.max,
                    q.unit_price?,
                    q.total()?
                ))
            });
            let offer = quote
                .or_else(|| self.inventory.error.clone())
                .unwrap_or_else(|| {
                    item.map_or_else(String::new, |i| {
                        i.price
                            .map_or_else(|| "No offer".into(), |n| format!("{n} gold each"))
                    })
                });
            self.set_label(Binding::MerchantOffer, &offer);
            if let Some(q) = &self.inventory.quantity {
                let amount = q.input.clone();
                self.set_label(Binding::QuantityAmount, &amount);
            }
        }
        let item_changed = self.inventory.hovered != id;
        if item_changed || !scripted {
            self.inventory.suppress_examination = false;
        }
        self.inventory.hovered = id;
        self.inventory.hovered_script = scripted;
        self.item_examination(examination.as_ref());
        let changed = self
            .bound(Binding::InventoryHover)
            .and_then(|index| self.components[index].label.as_ref())
            .is_some_and(|label| label.value != message);
        if changed {
            self.set_label(Binding::InventoryHover, &message);
        }
        rating_changed || changed || item_changed || (moved && self.inventory.drag.is_some())
    }

    pub(super) fn inventory_draws(&self) -> impl Iterator<Item = OverlayDraw<'_>> {
        let icons = (0..GRIDS.len())
            .filter_map(|index| self.grid(index))
            .flat_map(move |(grid, contents)| {
                contents.entries.iter().filter_map(move |item| {
                    if self
                        .inventory
                        .drag
                        .as_ref()
                        .is_some_and(|drag| drag.id == item.id)
                    {
                        return None;
                    }
                    let footprint = grid.item_area(item.slot, contents.columns, item.cells);
                    let asset = item.icon.as_ref().ok()?;
                    let rect = grid.icon_area(
                        item.slot,
                        contents.columns,
                        item.cells,
                        &asset.decoded.frame,
                    );
                    Some(overlay(
                        asset,
                        rect,
                        rect.intersect(footprint)?.intersect(grid.clip)?,
                    ))
                })
            });
        let equipped = self
            .placed
            .iter()
            .enumerate()
            .filter_map(|(index, placement)| {
                let p = placement.as_ref()?;
                let slot = self.components[index].config.equipment_slot?;
                let item = self.equipped(slot)?;
                if self
                    .inventory
                    .drag
                    .as_ref()
                    .is_some_and(|drag| drag.id == item.id)
                {
                    return None;
                }
                let asset = item.icon.as_ref().ok();
                let rect = asset.map_or(p.full, |art| self.worn_icon(p, art));
                let icon = asset.and_then(|art| Some(overlay(art, rect, rect.intersect(p.rect)?)));
                let mut tint = None;
                let mut caption = None;
                if slot == EquipmentSlot::Weapon && item.msr_warning.is_some() {
                    // CE redraw_inven adds red to the slot before blitting the weapon.
                    tint = self.components[index]
                        .msr_tint
                        .as_ref()
                        .map(|asset| OverlayDraw {
                            additive: true,
                            ..overlay(asset, p.full, p.rect)
                        });
                    if icon.is_some()
                        && let Some(label) = self.bound(Binding::InventoryWeaponMsr)
                        && self.components[label].parent == Some(index)
                        && let Some(text) = &self.placed[label]
                    {
                        caption = Some(overlay(&self.components[label].art, text.full, text.rect));
                    }
                }
                Some(tint.into_iter().chain(icon).chain(caption))
            })
            .flatten();
        let highlight = (0..GRIDS.len()).find_map(|index| {
            if self.inventory.drag.is_some() {
                return None;
            }
            let hot = self.inventory.hovered.as_ref()?;
            let asset = self.components[self.placed_bound(GRIDS[index])?].state_art[0].as_ref()?;
            let (grid, contents) = self.grid(index)?;
            let item = contents.entries.iter().find(|item| &item.id == hot)?;
            let rect = grid.item_area(item.slot, contents.columns, item.cells);
            Some(overlay(asset, rect, rect.intersect(grid.clip)?))
        });
        let thumb = self.grid(1).and_then(|(grid, contents)| {
            let index = self.placed_bound(Binding::ContainerThumb)?;
            let placement = self.placed[index].as_ref()?;
            let track = placement.full;
            let max = contents.rows.saturating_sub(grid.rows);
            let asset = &self.components[index].art;
            let native_height = asset.decoded.frame.height * placement.scale / 100;
            let height = native_height.max(1).min(track.h);
            let y = grid.offset * (track.h - height) as usize / max.max(1);
            let rect = Rect {
                y: track.y + y as i32,
                h: height,
                ..track
            };
            Some(overlay(asset, rect, rect.intersect(placement.rect)?))
        });
        let placement = self.inventory.drag.as_ref().and_then(|drag| {
            let preview = self.preview(drag, self.inventory.pointer?)?;
            let asset = self.components[preview.component].state_art
                [if preview.valid { 1 } else { 2 }]
            .as_ref()?;
            Some(overlay(
                asset,
                preview.rect,
                preview.rect.intersect(preview.clip)?,
            ))
        });
        let ghost = self.inventory.drag.as_ref().and_then(|drag| {
            let point = self.inventory.pointer?;
            let item = self.dragged_item(drag)?;
            let asset = item.icon.as_ref().ok()?;
            let (mut rect, origin, scale) = if let Some(slot) = drag.equipped {
                let component = self
                    .components
                    .iter()
                    .enumerate()
                    .find(|(i, component)| {
                        component.config.equipment_slot == Some(slot) && self.placed[*i].is_some()
                    })?
                    .0;
                let p = self.placed[component].as_ref()?;
                (self.worn_icon(p, asset), p.full, p.scale)
            } else {
                let (grid, contents) = self.grid(drag.source)?;
                (
                    grid.icon_area(
                        item.slot,
                        contents.columns,
                        item.cells,
                        &asset.decoded.frame,
                    ),
                    grid.item_area(item.slot, contents.columns, item.cells),
                    grid.scale,
                )
            };
            rect.x +=
                point.0 as i32 - origin.x - drag.grab_pixels[0] * scale as i32 / drag.scale as i32;
            rect.y +=
                point.1 as i32 - origin.y - drag.grab_pixels[1] * scale as i32 / drag.scale as i32;
            let viewport = Rect {
                x: 0,
                y: 0,
                w: self.size.0,
                h: self.size.1,
            };
            Some(overlay(asset, rect, rect.intersect(viewport)?))
        });
        highlight
            .into_iter()
            .chain(icons)
            .chain(equipped)
            .chain(thumb)
            .chain(placement)
            .chain(ghost)
    }

    pub(super) fn inventory_diagnostics(&self) -> Value {
        let rect = |r: Rect| [r.x, r.y, r.w as i32, r.h as i32];
        let component_bounds = |binding| self.bounds(binding).map(|(r, _)| rect(r));
        let owner = |index| {
            self.grid(index).map(|(grid, contents)| {
                json!({"bounds":rect(grid.clip),"visible_rows":grid.rows,"scroll_row":grid.offset,
                "columns":contents.columns,"rows":contents.rows,
                "items":contents.entries.iter().map(|item| {
                    let footprint = grid.item_area(item.slot, contents.columns, item.cells);
                    json!({"id":item.id,"name":item.name,"slot":item.slot,"cells":item.cells,
                        "visible_bounds":footprint.intersect(grid.clip).map(rect),"quantity":item.quantity,"unit_price":item.price,
                        "art":item.icon.as_ref().ok().map(|a|&a.source.virtual_path),
                        "art_error":item.icon.as_ref().err()})
                }).collect::<Vec<_>>()})
            })
        };
        let panel_bounds = self
            .components
            .iter()
            .position(|c| c.config.inventory_panel)
            .and_then(|index| self.placed.get(index)?.as_ref().map(|p| rect(p.rect)));
        let drag = self.inventory.drag.as_ref().map(|drag| {
            let preview = self.inventory.pointer.and_then(|point| self.preview(drag, point));
            json!({"id":drag.id,"source":self.inventory.owner(drag.source),"preview":preview.map(|preview| {
                json!({"bounds":rect(preview.rect),"valid":preview.valid,
                    "owner":preview.slot.and_then(|(index, _)| self.inventory.owner(index)),
                    "slot":preview.slot.map(|(_, slot)| slot)})
            })})
        });
        let controls = self
            .placed
            .iter()
            .enumerate()
            .filter_map(|(index, placement)| {
                let component = &self.components[index].config;
                (matches!(
                    component.action,
                    Some(
                        Action::InventoryTakeAll
                            | Action::InventoryArrange
                            | Action::InventoryScrollUp
                            | Action::InventoryScrollDown
                    )
                ) || matches!(
                    component.binding,
                    Some(Binding::InventoryDrop | Binding::InventoryUse)
                ))
                .then_some((component.id.as_str(), rect(placement.as_ref()?.rect)))
            })
            .collect::<BTreeMap<_, _>>();
        let equipment: BTreeMap<_, _> = self.placed.iter().enumerate().filter_map(|(index, placement)| {
            let slot = self.components[index].config.equipment_slot?;
            let item = self.equipped(slot);
            Some((slot.name(), json!({"bounds":rect(placement.as_ref()?.rect),
                "item":item.map(|item| &item.id), "name":item.map(|item| &item.name),
                "art":item.and_then(|item| item.icon.as_ref().ok()).map(|art|&art.source.virtual_path)})))
        }).collect();
        json!({"mode":self.inventory.view,"theft":self.inventory.theft,"npc_paperdoll":self.inventory.npc_paperdoll,"equipment":equipment,"quantity":self.inventory.quantity.as_ref()
            .map(|q| json!({"max":q.max,"input":q.input,"item":q.id,"from":q.from,"to":q.to,
                "unit_price":q.unit_price,"total":q.total()})),"container_id":self.inventory.target,
            "panel_bounds":panel_bounds,"lens_bounds":component_bounds(Binding::InventoryLens),
            "backpack":owner(0),"container":owner(1),"hovered_item":self.inventory.hovered,
            "error":self.inventory.error,"drag":drag,"controls":controls})
    }
}

fn transfer_feedback(result: Result<Value, String>) -> Option<String> {
    match result {
        Err(reason) => Some(reason),
        Ok(r) if r["detected"] == true => Some("Caught!".into()),
        Ok(r) if r["success"] == false => Some("You fail.".into()),
        Ok(r) if r["critical"] == true => Some("Critical success!".into()),
        Ok(r) if r["success"] == true => Some("You succeed.".into()),
        _ => None,
    }
}

pub(super) fn equipment_icon(placement: &Placement, asset: &LoadedFrame) -> Rect {
    let frame = &asset.decoded.frame;
    let scale = placement
        .scale
        .min(placement.full.w * 100 / frame.width)
        .min(placement.full.h * 100 / frame.height);
    let (w, h) = (
        (frame.width * scale / 100).max(1),
        (frame.height * scale / 100).max(1),
    );
    Rect {
        x: placement.full.x + ((placement.full.w - w) / 2) as i32,
        y: placement.full.y + ((placement.full.h - h) / 2) as i32,
        w,
        h,
    }
}

impl Hud {
    fn worn_icon(&self, p: &Placement, asset: &LoadedFrame) -> Rect {
        if !self.inventory.npc_paperdoll {
            return equipment_icon(p, asset);
        }
        let frame = &asset.decoded.frame;
        let w = (frame.width * 2 / 3 * p.scale / 100).max(1);
        let h = (frame.height * 2 / 3 * p.scale / 100).max(1);
        Rect {
            x: p.full.x + (p.full.w as i32 - w as i32) / 2,
            y: p.full.y + (p.full.h as i32 - h as i32) / 2,
            w,
            h,
        }
    }

    pub(in crate::viewer) fn inventory_message(&self) -> &str {
        self.inventory
            .error
            .as_deref()
            .or_else(|| {
                self.components
                    .get(self.bound(Binding::InventoryHover)?)?
                    .label
                    .as_ref()
                    .map(|label| label.value.as_str())
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use arcanum_rs::{developer::PlayerCommand, prototype::SerializedPrototypeId};

    pub(in crate::viewer::hud) fn installed_inventory_hud()
    -> (InteractiveWorld, InventoryReader, Hud) {
        use arcanum_rs::content::{maps::Catalog, world::WorldStream};
        let game = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut data = Vfs::from_game(&game, Policy::Ce).unwrap();
        let catalog = Catalog::load(&mut data).unwrap();
        let map = catalog.find("5011").unwrap();
        let region = map.files(&mut data).unwrap().bounds();
        let tile = (80, 102);
        let size = (800, 600);
        let mut stream = WorldStream::new(data, map.directory.clone(), region, tile)
            .unwrap()
            .with_player()
            .unwrap();
        stream.prepare(&region.camera(tile).unwrap(), size).unwrap();
        let mut world = stream.into_interactive(|| {}, false).unwrap();
        world.start_player().unwrap();
        let mut reader = InventoryReader::new(Vfs::from_game(&game, Policy::Ce).unwrap());
        let hud = Hud::load(&ThemeSource::hud(), reader.resources(), Some(100)).unwrap();
        (world, reader, hud)
    }

    fn backpack_point(hud: &Hud, id: &str) -> (u32, u32) {
        let (grid, contents) = hud.grid(0).unwrap();
        let item = contents.entries.iter().find(|i| i.id == id).unwrap();
        let rect = grid.item_area(item.slot, contents.columns, item.cells);
        (rect.x as u32 + 1, rect.y as u32 + 1)
    }

    pub(in crate::viewer::hud) fn saved_hud(
        slot: &str,
    ) -> (
        InteractiveWorld,
        InventoryReader,
        Hud,
        arcanum_rs::camera::Camera,
    ) {
        use crate::viewer::interaction_tests::{resources, scene};
        use arcanum_rs::content::{maps::Catalog, save};
        let s = save::Store::user().unwrap().load(slot).unwrap();
        let world = scene(s.tile, Some(&s));
        let mut r = InventoryReader::new(resources());
        let catalog = Catalog::load(r.resources()).unwrap();
        s.validate_maps(r.resources(), &catalog).unwrap();
        let camera = catalog
            .find(&s.map)
            .unwrap()
            .files(r.resources())
            .unwrap()
            .bounds()
            .camera(s.tile)
            .unwrap();
        let mut hud = Hud::load(&ThemeSource::hud(), r.resources(), Some(150)).unwrap();
        hud.refresh_hotkeys(&mut r, &world);
        hud.layout((1280, 720));
        (world, r, hud, camera)
    }

    #[test]
    #[ignore = "requires installed Classic UI and the isolated M152 walltest save"]
    fn installed_m152_ability_cursor() {
        let (mut world, mut r, mut hud, camera) =
            saved_hud("000000000000000018f1ac51575e9ac2000a14d600000000");
        let size = (1280, 720);
        let wall = (540, 240);
        let floor = (560, 360);
        let edge = (520, 425);
        let player = (640, 335);
        let before = json!(world.save_objects());
        for slot in [0, 1, 3, 5] {
            r.activate_hotkey(&mut world, slot, false).unwrap();
            let base = hud.play_cursor_mode(&world, Some(wall), false);
            if slot == 3 {
                assert!(matches!(base, CursorMode::Throw(_)));
                assert_eq!(hud.prepare_cursor(base, Some(&mut r)), base);
                assert_eq!(hud.cursors[&base].hotspots, [[2, 2]]);
            } else {
                assert_eq!(base, CursorMode::Spell);
            }
            for p in [wall, floor, edge, player, wall] {
                assert!(hud.hit(p) == Hit::World);
                world.update_hover(Some(p), size, &camera, Duration::ZERO, Some(&mut r));
                let valid = match slot {
                    1 | 3 => p != wall,
                    5 => p == player,
                    _ => false,
                };
                assert_eq!(world.ability_pointer_valid(), valid, "slot {slot} at {p:?}");
                let mode = if slot == 5 && valid {
                    CursorMode::Skill
                } else {
                    base
                };
                assert_eq!(hud.play_cursor_mode(&world, Some(p), false), mode);
            }
            world.set_player_destination(wall, size, &camera, false, Duration::ZERO, Some(&mut r));
            assert!(!r.resolve_targeted_action(&mut world, Duration::ZERO));
            assert_eq!(hud.play_cursor_mode(&world, Some(wall), false), base);
            assert!(!crate::viewer::release_target_button(
                &mut world,
                MouseButton::Left
            ));
            assert!(crate::viewer::release_target_button(
                &mut world,
                MouseButton::Right
            ));
            assert_eq!(
                hud.play_cursor_mode(&world, Some(wall), false),
                CursorMode::Default
            );
        }
        assert!(before == json!(world.save_objects()));
        r.activate_hotkey(&mut world, 5, false).unwrap();
        world.toggle_combat();
        assert!(world.combat_ready() && world.targeted_item().is_none());
        world.set_force_attack(true);
        let virgil = Some((640, 415));
        world.update_hover(virgil, size, &camera, Duration::ZERO, Some(&mut r));
        assert_eq!(
            hud.play_cursor_mode(&world, virgil, false),
            CursorMode::Combat
        );
        r.activate_hotkey(&mut world, 0, false).unwrap();
        world.update_hover(virgil, size, &camera, Duration::ZERO, Some(&mut r));
        assert!(world.ability_pointer_valid());
        assert_eq!(
            hud.play_cursor_mode(&world, virgil, false),
            CursorMode::Spell
        );
        assert!(world.cancel_ability());
        world.update_hover(virgil, size, &camera, Duration::ZERO, Some(&mut r));
        assert_eq!(
            hud.play_cursor_mode(&world, virgil, false),
            CursorMode::Combat
        );
        world.set_force_attack(false);
        world.toggle_combat();
        assert_eq!(
            hud.play_cursor_mode(&world, virgil, false),
            CursorMode::Default
        );

        r.activate_hotkey(&mut world, 3, false).unwrap();
        world.set_player_destination(edge, size, &camera, false, Duration::ZERO, Some(&mut r));
        assert!(r.resolve_targeted_action(&mut world, Duration::ZERO));
        assert_eq!(
            hud.play_cursor_mode(&world, Some(edge), false),
            CursorMode::Default
        );
    }

    #[test]
    #[ignore = "requires installed Classic UI and the exported M153 Cave items checkpoint"]
    fn installed_m153_cave_cursors() {
        use CursorMode::{Default, Skill, Spell, Technology};
        use arcanum_rs::content::save::Store;
        let slot = Store::user()
            .unwrap()
            .slots()
            .unwrap()
            .into_iter()
            .find(|s| {
                s.metadata
                    .as_ref()
                    .is_ok_and(|m| m.name == "M153 Cave items")
            })
            .unwrap();
        let (mut world, mut r, mut hud, camera) = saved_hud(&slot.id);
        let size = (1280, 720);
        let before = json!(world.save_objects());
        for (slot, icon) in [(3, "i_molitov.art"), (8, "i_stun_grenade.art")] {
            let index = hud
                .components
                .iter()
                .position(|c| c.config.action == Some(Action::Hotkey(slot)))
                .unwrap();
            let rect = hud.placed[index].as_ref().unwrap().rect;
            let p = (rect.x as u32 + rect.w / 2, rect.y as u32 + rect.h / 2);
            assert!(hud.press(p));
            let Some(Action::Hotkey(n)) = hud.release(p) else {
                panic!("hotkey release")
            };
            r.activate_hotkey(&mut world, n, false).unwrap();
            let mode = hud.play_cursor_mode(&world, Some(p), false);
            assert!(matches!(mode, CursorMode::Throw(_)));
            assert_eq!(hud.prepare_cursor(mode, Some(&mut r)), mode);
            assert!(hud.cursors[&mode].path.ends_with(icon));
        }
        // Change abilities without a pointer event. A previous recipient
        // must not leak Use into the initial cursor of the next action.
        let player = (640, 335);
        for (slot, mode) in [(5, Spell), (7, Technology), (9, Spell), (6, Technology)] {
            r.activate_hotkey(&mut world, slot, false).unwrap();
            assert_eq!(hud.play_cursor_mode(&world, Some(player), false), mode);
            world.update_hover(Some(player), size, &camera, Duration::ZERO, Some(&mut r));
            assert_eq!(hud.play_cursor_mode(&world, Some(player), false), Skill);
            assert_eq!(hud.play_cursor_mode(&world, None, false), mode);
        }
        assert!(before == json!(world.save_objects()));
        world.set_player_destination(player, size, &camera, false, Duration::ZERO, Some(&mut r));
        assert!(r.resolve_targeted_action(&mut world, Duration::ZERO));
        assert!(world.hotkeys()[6].is_none());
        assert_eq!(hud.play_cursor_mode(&world, Some(player), false), Default);
    }

    #[test]
    #[ignore = "requires installed Classic cursor ART, potions and technological items"]
    fn installed_m153_inventory_cursors() {
        use CursorMode::{Default, Skill, Spell, Technology};
        let (mut world, mut r, mut hud) = installed_inventory_hud();
        let size = (800, 600);
        for (mode, id, hotspot, frames) in [
            (Default, 0, [0, 3], 1),
            (Spell, 21, [1, 3], 7),
            (Skill, 352, [2, 3], 1),
            (CursorMode::Combat, 353, [0, 3], 1),
            (Technology, 620, [0, 0], 1),
        ] {
            let clip = &hud.cursors[&mode];
            assert!(clip.path[4..].eq_ignore_ascii_case(&world.progression_rules().interface[&id]));
            assert_eq!(clip.hotspots, vec![hotspot; frames]);
            assert_eq!(clip.sources.len(), frames);
        }
        let spell = &hud.cursors[&Spell];
        for (ms, frame) in [(0, 0), (99, 0), (100, 1), (699, 6), (700, 0)] {
            assert_eq!(spell.frame_at(Duration::from_millis(ms)), frame);
        }

        for (proto, expected) in [
            (10094, Spell),
            (10154, Spell),
            (10079, Technology),
            (10155, Spell),
            (10080, Technology),
            (10156, Spell),
            (10158, Spell),
            (10089, Technology), // Potion of Persuasion, complexity -56
            (10078, Technology), // Neutral Water, executable cursor 620
            (15104, Technology),
        ] {
            let grant = world
                .player_command(
                    r.resources(),
                    PlayerCommand::AddItem(SerializedPrototypeId(proto), 1),
                )
                .unwrap();
            let id = grant["items"][0].as_str().unwrap();
            hud.open_inventory(&mut r, &world, None).unwrap();
            hud.layout(size);
            let p = backpack_point(&hud, id);
            assert_eq!(hud.play_cursor_mode(&world, Some(p), false), Default);
            let before = json!(world.save_objects());
            hud.begin_inventory_drag(p).unwrap();
            assert!(hud.inventory_cursor().is_some());
            let (rect, _) = hud.bounds(Binding::InventoryUse).unwrap();
            let point = Some((rect.x as u32 + 1, rect.y as u32 + 1));
            hud.finish_inventory_drag(&mut r, &mut world, point, false);
            assert!(!hud.inventory_open() && hud.inventory_cursor().is_none());
            assert_eq!(
                hud.play_cursor_mode(&world, point, false),
                expected,
                "{proto}"
            );
            assert_eq!(hud.play_cursor_mode(&world, point, true), Default);
            assert!(before == json!(world.save_objects()));
            assert!(world.cancel_ability());
            assert_eq!(hud.play_cursor_mode(&world, point, false), Default);
        }
    }

    #[test]
    #[ignore = "requires installed Classic UI and the crashshiteogre slot"]
    fn installed_m145_take_all_hud_feedback() {
        use crate::viewer::interaction_tests::{resources, scene};
        let s = arcanum_rs::content::save::Store::user()
            .unwrap()
            .load("000000000000000018f13cb39a7904270007c92400000001")
            .unwrap();
        let mut world = scene(s.tile, Some(&s));
        let mut r = InventoryReader::new(resources());
        let mut hud = Hud::load(&ThemeSource::hud(), r.resources(), Some(100)).unwrap();
        hud.open_inventory(
            &mut r,
            &world,
            Some("2:06775d283bbf764da47e36bbdbb06ba2".into()),
        )
        .unwrap();
        hud.inventory_action(&mut r, &mut world, Action::InventoryTakeAll);
        hud.refresh_inventory(&mut r, &mut world);
        hud.layout((1280, 720));
        hud.hover(None);
        assert!(hud.inventory.container.as_ref().unwrap().entries.is_empty());
        assert!(hud.inventory.error.is_none());
        assert!(hud.inventory_message().contains("eye in a hexagram"));
        // Updating the panel's hover model must resume ordinary item inspection.
        hud.inventory_hover(Some((0, 0)));
        assert!(hud.inventory.script_message.is_none());
        assert!(!hud.inventory_message().contains("eye in a hexagram"));
    }

    #[test]
    #[ignore = "requires the installed Classic inventory and the M138 Void Ring task save"]
    fn installed_void_ring_drawn_in_saved_backpack_cell() {
        use crate::viewer::interaction_tests::{resources, scene};
        let saved = arcanum_rs::content::save::Store::user()
            .unwrap()
            .load("000000000000000018f03a26e8bd5988000497e300000003")
            .unwrap();
        let world = scene(saved.tile, Some(&saved));
        let mut reader = InventoryReader::new(resources());
        let mut hud = Hud::load(&ThemeSource::hud(), reader.resources(), Some(175)).unwrap();
        hud.open_inventory(&mut reader, &world, None).unwrap();
        hud.layout((1280, 720));
        let id = "65535:63050000000000000000000000000000";
        let point = backpack_point(&hud, id);
        let (side, _, ring) = hud
            .grid_item(point)
            .expect("saved ring in visible backpack");
        assert_eq!((side, ring.slot, ring.id.as_str()), (0, 63, id));
        assert_eq!(ring.name, "Void Ring");
        let icon = ring.icon.as_ref().unwrap();
        assert_eq!(icon.source.virtual_path, "art/item/void_ring.art");
        assert!(icon.decoded.frame.pixels.iter().any(|pixel| pixel[3] != 0));
        assert!(
            hud.inventory_draws()
                .any(|draw| Arc::ptr_eq(draw.asset, icon))
        );
    }

    #[test]
    #[ignore = "requires installed helmet, Classic panels and hardware Vulkan"]
    fn installed_readable_item_examination_has_a_larger_name_and_separate_metadata() {
        let (mut world, mut reader, original) = installed_inventory_hud();
        let grant = world
            .player_command(
                reader.resources(),
                PlayerCommand::AddItem(SerializedPrototypeId(8287), 1),
            )
            .unwrap();
        let id = grant["items"][0].as_str().unwrap();
        let readable = super::super::tests::readable_hud(reader.resources());
        let maps = arcanum_rs::content::maps::Catalog::load(reader.resources()).unwrap();
        let region = maps
            .find("5011")
            .unwrap()
            .files(reader.resources())
            .unwrap()
            .bounds();
        let mut camera = region.camera((80, 102)).unwrap();
        for (preset, mut hud) in [("original", original), ("readable", readable)] {
            hud.open_inventory(&mut reader, &world, None).unwrap();
            for (size, scale) in [((1280, 720), 125), ((1920, 1080), 175)] {
                hud.set_scale(scale);
                hud.layout(size);
                hud.inventory_hover(Some(backpack_point(&hud, id)));
                let name = [
                    Binding::ItemMagicName,
                    Binding::ItemName,
                    Binding::ItemHexedName,
                ]
                .into_iter()
                .find_map(|b| {
                    hud.components[hud.bound(b)?]
                        .text
                        .as_ref()
                        .filter(|t| t.glyphs.len() > 0)
                })
                .unwrap();
                let body = hud.components[hud.bound(Binding::ItemProperties).unwrap()]
                    .text
                    .as_ref()
                    .unwrap();
                let meta = hud.components[hud.bound(Binding::ItemWeight).unwrap()]
                    .text
                    .as_ref()
                    .unwrap();
                assert!(
                    name.glyphs.value().contains("Helm"),
                    "{}",
                    name.glyphs.value()
                );
                assert!(!body.glyphs.value().is_empty() && !meta.glyphs.value().is_empty());
                if preset == "readable" {
                    assert!(
                        name.native_height > body.native_height
                            && body.native_height >= meta.native_height
                    );
                }
                camera.resize(size);
                super::super::tests::capture_panel(
                    &format!("item-description-{preset}"),
                    size,
                    super::super::tests::render_scene(
                        &hud,
                        size,
                        1,
                        world.visible_assets_at(&camera, size, std::time::Duration::ZERO),
                    ),
                );
                if preset == "readable" {
                    let row = [
                        (
                            Binding::ItemMagicName,
                            "Arcane Helmet with a very long enchanted name",
                        ),
                        (Binding::ItemSpeed, "Speed: +123456"),
                    ];
                    hud.examination_row(row);
                    let ink_columns = |b| {
                        let f = &hud.components[hud.bound(b).unwrap()].art.decoded.frame;
                        let cols = f
                            .pixels
                            .iter()
                            .enumerate()
                            .filter(|(_, p)| p[3] > 0)
                            .map(|(i, _)| i % f.width as usize);
                        (cols.clone().min().unwrap(), cols.max().unwrap())
                    };
                    assert!(ink_columns(row[0].0).1 < ink_columns(row[1].0).0);
                }
            }
        }
    }

    #[test]
    #[ignore = "requires installed Classic panels and hardware Vulkan"]
    fn installed_readable_inventory_and_sheet_use_cached_scaled_fields() {
        let (mut world, mut reader, original) = installed_inventory_hud();
        let mut hud = super::super::tests::readable_hud(reader.resources());
        for (size, scale) in [((1280, 720), 125), ((1920, 1080), 175)] {
            hud.set_scale(scale);
            hud.open_inventory(&mut reader, &world, None).unwrap();
            hud.layout(size);
            for binding in [
                Binding::InventoryGold,
                Binding::InventoryArrows,
                Binding::InventoryBullets,
                Binding::InventoryFuel,
                Binding::InventoryCharges,
                Binding::InventoryWeight,
                Binding::InventoryBurden,
            ] {
                let i = hud.bound(binding).unwrap();
                let c = &hud.components[i];
                assert!(c.text.as_ref().unwrap().scalable());
                assert!(
                    !original.components[original.bound(binding).unwrap()]
                        .text
                        .as_ref()
                        .unwrap()
                        .scalable()
                );
                let p = hud.placed[i].as_ref().unwrap();
                assert_eq!(
                    (c.art.decoded.frame.width, c.art.decoded.frame.height),
                    (p.full.w, p.full.h)
                );
                assert!(c.art.decoded.frame.pixels.iter().any(|p| p[3] > 0));
            }
            for (binding, value) in [
                (Binding::InventoryGold, "1234567890"),
                (Binding::InventoryArrows, "1234567"),
                (Binding::NpcHpText, "200/200"),
                (Binding::NpcFtText, "200/200"),
            ] {
                hud.set_label(binding, value);
                let i = hud.bound(binding).unwrap();
                let c = &hud.components[i];
                let width = c.config.size[0];
                let text = c.text.as_ref().unwrap();
                assert!(text.lines(width, false, 100).next().unwrap().width <= width);
                let cached = c.art.clone();
                hud.set_label(binding, value);
                assert!(Arc::ptr_eq(&cached, &hud.components[i].art));
            }
            super::super::tests::capture_panel(
                "inventory-counters-readable",
                size,
                super::super::tests::render_hud(&hud, size),
            );
            hud.sheet_action(Action::ToggleCharacter, &mut world, &mut reader);
            hud.refresh_sheet(&mut reader, &world);
            hud.layout(size);
            for c in hud.components.iter().filter(|c| {
                c.config.sheet_value.is_some() && c.config.parent.as_deref() == Some("sheet")
            }) {
                assert!(c.text.as_ref().unwrap().scalable(), "{}", c.config.id);
            }
            super::super::tests::capture_panel(
                "character-sheet-readable",
                size,
                super::super::tests::render_hud(&hud, size),
            );
            hud.close_sheet();
        }
        hud.set_label(Binding::InventoryGold, &"1".repeat(4097));
        assert_eq!(
            hud.components[hud.bound(Binding::InventoryGold).unwrap()]
                .text
                .as_ref()
                .unwrap()
                .glyphs
                .len(),
            4096
        );
    }

    #[test]
    #[ignore = "requires installed Classic UI and the M156 learning schematic slot"]
    fn installed_m156_schematic_quick_use_and_found_pages() {
        use super::super::sheet::{Control, Value::Recipe};
        let (mut world, mut reader, mut hud, _) =
            saved_hud("000000000000000018f1ce568e748920000b220d00000003");
        for (prototype, discipline, id, title) in
            [(14099, 1, 4220, "Fortifier"), (14100, 3, 4230, "Fuel")]
        {
            assert!(reader.found_recipes(&world, discipline).unwrap().is_empty());
            hud.open_inventory(&mut reader, &world, None).unwrap();
            hud.layout((1280, 720));
            let item = reader
                .contents(&world, None)
                .unwrap()
                .entries
                .into_iter()
                .find(|i| i.prototype == prototype)
                .unwrap();
            let point = backpack_point(&hud, &item.id);
            hud.quick_inventory_transfer(&mut reader, &mut world, point);
            // UI-027 is tracked separately. Observe the panel without requiring closure.
            eprintln!(
                "{title} inventory open after use = {}",
                hud.inventory_open()
            );
            hud.close_inventory();
            assert_eq!(reader.found_recipes(&world, discipline).unwrap(), [id]);
            hud.sheet_action(Action::ToggleSchematics, &mut world, &mut reader);
            for control in [Control::Found, Control::Discipline(discipline)] {
                hud.sheet_action(Action::Sheet(control), &mut world, &mut reader);
            }
            let label = hud
                .components
                .iter()
                .find(|c| matches!(c.config.sheet_value, Some(Recipe)))
                .unwrap();
            assert_eq!(label.label.as_ref().unwrap().value, title);
            hud.sheet_action(Action::ToggleSchematics, &mut world, &mut reader);
        }
    }

    #[test]
    #[ignore = "requires installed XRiddlers and the isolated M175 prize checkpoint"]
    fn installed_m175_gem_right_click() {
        let slot = arcanum_rs::content::save::Store::user()
            .unwrap()
            .slots()
            .unwrap()
            .into_iter()
            .find(|slot| {
                slot.metadata
                    .as_ref()
                    .is_ok_and(|m| m.name == "M175 - Riddlers prize")
            })
            .expect("export the Riddlers prize checkpoint first");
        let (mut w, mut r, mut hud, _) = saved_hud(&slot.id);
        let gem = "2:c2bd8db50d073d45a9e3fa0705bd7f65";
        hud.open_inventory(&mut r, &w, None).unwrap();
        hud.layout((1280, 720));
        let point = backpack_point(&hud, gem);
        hud.quick_inventory_transfer(&mut r, &mut w, point);
        assert!(hud.inventory.error.is_none(), "{}", hud.inventory_message());
        assert!(!w.can_quick_use_script_item(gem));
        assert!(
            !r.contents(&w, None)
                .unwrap()
                .entries
                .iter()
                .any(|i| i.id == gem)
        );
    }

    #[test]
    #[ignore = "requires installed UAP scrolls and Classic inventory"]
    fn installed_scroll_right_click_routes_the_original_backpack_instance() {
        let (mut world, mut reader, mut hud) = installed_inventory_hud();
        for (prototype, spell, immediate, item_target) in [
            (11088, 9, false, true),
            (11087, 8, true, false),
            (11161, 218, true, false),
            (11083, 4, true, false),
            (11134, 55, false, false),
            (11106, 27, false, false),
        ] {
            let grant = world
                .player_command(
                    reader.resources(),
                    PlayerCommand::AddItem(SerializedPrototypeId(prototype), 1),
                )
                .unwrap();
            let id = grant["items"][0].as_str().unwrap();
            hud.open_inventory(&mut reader, &world, None).unwrap();
            hud.layout((800, 600));
            let point = backpack_point(&hud, id);
            hud.quick_inventory_transfer(&mut reader, &mut world, point);
            assert_eq!(
                world.selected_spell(),
                Some(spell),
                "{prototype}: {}",
                hud.inventory_message()
            );
            assert_eq!(hud.inventory_open(), item_target);
            assert_eq!(world.selecting_spell_item(), item_target);
            assert_eq!(world.player_moving(), immediate);
            assert!(world.cancel_ability());
            assert!(!world.player_moving());
            assert!(
                reader
                    .contents(&world, None)
                    .unwrap()
                    .entries
                    .iter()
                    .any(|i| i.id == id)
            );
        }
    }

    #[test]
    #[ignore = "requires installed Divine Magick scrolls, Ring of Protection and Classic cursor"]
    fn installed_divine_magick_inventory_cursor_and_target_click() {
        use ElementState::{Pressed, Released};
        use MouseButton::{Left, Right};

        let (mut world, mut reader, mut hud) = installed_inventory_hud();
        let mut grant = |prototype, quantity| {
            world
                .player_command(
                    reader.resources(),
                    PlayerCommand::AddItem(SerializedPrototypeId(prototype), quantity),
                )
                .unwrap()["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let scrolls = grant(11088, 2);
        let ring = grant(8184, 1).remove(0);
        hud.open_inventory(&mut reader, &world, None).unwrap();
        hud.layout((800, 600));
        let scroll = backpack_point(&hud, &scrolls[0]);
        let ring_point = backpack_point(&hud, &ring);
        let item = Some(ring_point);
        hud.quick_inventory_transfer(&mut reader, &mut world, scroll);
        hud.select_inventory_target(&mut world, item, Left, Released);
        reader.resolve_targeted_action(&mut world, Duration::ZERO);
        reader.resolve_targeted_action(&mut world, Duration::from_secs(30));
        let backpack = reader.contents(&world, None).unwrap();
        assert!(
            backpack.entries.iter().any(|entry| entry.id == scrolls[0]),
            "releasing over the ring spent the scroll without a target press"
        );
        assert!(hud.inventory_open() && world.selecting_spell_item());
        assert_eq!(hud.play_cursor_mode(&world, item, false), CursorMode::Spell);
        assert_eq!(
            hud.play_cursor_mode(&world, item, true),
            CursorMode::Default
        );
        assert!(
            hud.cursors[&CursorMode::Spell]
                .path
                .ends_with("spellcur.art")
        );
        assert!(!hud.select_inventory_target(&mut world, Some((0, 0)), Left, Pressed));
        assert!(!hud.select_inventory_target(&mut world, item, Right, Released));
        assert!(!world.selecting_spell_item());
        hud.open_inventory(&mut reader, &world, None).unwrap();
        hud.layout((800, 600));
        assert_eq!(
            hud.play_cursor_mode(&world, item, false),
            CursorMode::Default
        );
        hud.quick_inventory_transfer(&mut reader, &mut world, scroll);
        assert!(hud.select_inventory_target(&mut world, item, Left, Pressed));
        assert!(
            hud.inventory_open(),
            "choosing a scroll target closed the backpack"
        );
        assert!(reader.resolve_targeted_action(&mut world, Duration::ZERO));
        assert!(reader.resolve_targeted_action(&mut world, Duration::from_secs(30)));
        assert!(world.ability_message().contains("Ring of Protection"));
        hud.refresh_inventory(&mut reader, &mut world);
        hud.layout((800, 600));
        assert!(hud.inventory_open());
        assert_eq!(
            hud.play_cursor_mode(&world, item, false),
            CursorMode::Default
        );
        let (_, _, revealed) = hud.grid_item(ring_point).unwrap();
        assert_eq!(revealed.id, ring);
        assert_eq!(revealed.name, "Ring of Protection");
        let (_, backpack) = hud.grid(0).unwrap();
        assert!(!backpack.entries.iter().any(|entry| entry.id == scrolls[0]));
        assert!(backpack.entries.iter().any(|entry| entry.id == scrolls[1]));

        reader
            .assign_hotkey(&mut world, 0, None, Some(&scrolls[1]))
            .unwrap();
        reader.activate_hotkey(&mut world, 0, false).unwrap();
        hud.prepare_ability_inventory(&mut reader, &mut world)
            .unwrap();
        hud.layout((800, 600));
        assert!(hud.select_inventory_target(&mut world, item, Left, Pressed));
        assert!(
            !hud.inventory_open(),
            "the hotbar scroll returns to the world"
        );
    }

    #[test]
    #[ignore = "requires installed learned Divine Magick and Classic inventory"]
    fn installed_divine_magick_learned_spell_waits_in_the_backpack() {
        let (mut world, mut reader, mut hud) = installed_inventory_hud();
        for command in [
            PlayerCommand::LearnSpell("Divine Magick".into()),
            PlayerCommand::SetStat("WP".into(), 18),
        ] {
            world.player_command(reader.resources(), command).unwrap();
        }
        let grant = world
            .player_command(
                reader.resources(),
                PlayerCommand::AddItem(SerializedPrototypeId(8184), 1),
            )
            .unwrap();
        let ring = grant["items"][0].as_str().unwrap();
        assert!(!hud.inventory_open());
        world.select_spell(9);
        hud.prepare_ability_inventory(&mut reader, &mut world)
            .unwrap();
        hud.layout((800, 600));
        let item = Some(backpack_point(&hud, ring));
        assert!(hud.inventory_open() && world.selecting_spell_item());
        assert!(!reader.resolve_targeted_action(&mut world, Duration::ZERO));
        let (_, contents) = hud.grid(0).unwrap();
        let target = contents
            .entries
            .iter()
            .find(|entry| entry.id == ring)
            .unwrap();
        assert_ne!(target.name, "Ring of Protection");
        assert!(!hud.select_inventory_target(
            &mut world,
            item,
            MouseButton::Left,
            ElementState::Released
        ));
        assert!(!reader.resolve_targeted_action(&mut world, Duration::ZERO));
        assert!(world.cancel_ability());
        assert!(hud.inventory_open());
        world.select_spell(9);
        hud.prepare_ability_inventory(&mut reader, &mut world)
            .unwrap();
        assert_eq!(hud.play_cursor_mode(&world, item, false), CursorMode::Spell);
        assert!(hud.select_inventory_target(
            &mut world,
            item,
            MouseButton::Left,
            ElementState::Pressed
        ));
        assert!(hud.inventory_open());
        assert!(!hud.select_inventory_target(
            &mut world,
            item,
            MouseButton::Left,
            ElementState::Pressed
        ));
        assert!(reader.resolve_targeted_action(&mut world, Duration::ZERO));
        assert!(!hud.select_inventory_target(
            &mut world,
            item,
            MouseButton::Left,
            ElementState::Pressed
        ));
        assert!(reader.resolve_targeted_action(&mut world, Duration::from_secs(30)));
        assert!(
            world.ability_message().contains("Ring of Protection"),
            "{}",
            world.ability_message()
        );
        hud.refresh_inventory(&mut reader, &mut world);
        assert!(hud.inventory_open() && world.selecting_spell_item());
        assert!(
            hud.inventory
                .backpack
                .as_ref()
                .unwrap()
                .entries
                .iter()
                .any(|entry| entry.id == ring && entry.name == "Ring of Protection")
        );
        assert!(!reader.resolve_targeted_action(&mut world, Duration::from_secs(31)));
    }

    #[test]
    #[ignore = "requires installed Shrouded Hills guard and Classic UI"]
    fn installed_classic_npc_paperdoll_switches_views_and_preserves_equipment_identity() {
        use arcanum_rs::{
            content::{maps::Catalog, world::WorldStream},
            developer::ObjectFilter,
        };
        let game = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut vfs = Vfs::from_game(&game, Policy::Ce).unwrap();
        let catalog = Catalog::load(&mut vfs).unwrap();
        let map = catalog.find("5000").unwrap();
        let bounds = map.files(&mut vfs).unwrap().bounds();
        let tile = (90219, 84158);
        let size = (800, 600);
        let camera = bounds.camera(tile).unwrap();
        let mut stream = WorldStream::new(vfs, map.directory.clone(), bounds, tile)
            .unwrap()
            .with_player()
            .unwrap();
        stream.prepare(&camera, size).unwrap();
        let mut world = stream.into_interactive(|| {}, false).unwrap();
        world.start_player().unwrap();
        let objects = world.debug_objects(
            &ObjectFilter {
                tile: Some(tile),
                radius: 4,
                category: Some("npc".into()),
                ..Default::default()
            },
            &camera,
            size,
            Duration::ZERO,
        );
        let guard = objects["objects"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["effective"]["appearance"]["dialog_script"] == 1934)
            .expect("trainer");
        let npc = guard["original_id"].as_str().unwrap();
        // Establish a consenting follower, then open its inventory through the party order.
        let mut scripts = serde_json::to_value(world.script_state()).unwrap();
        scripts["followers"][npc] = json!({"name":0,"forced":false,"waiting":false,"spread":false});
        world.restore_script_state(serde_json::from_value(scripts).unwrap());
        let mut reader = InventoryReader::new(Vfs::from_game(&game, Policy::Ce).unwrap());
        reader.issue_follower_order(&mut world, npc, 6).unwrap();
        let target = world.take_container_request();
        assert_eq!(target.as_deref(), Some(npc));
        let mut hud = Hud::load(&ThemeSource::hud(), reader.resources(), Some(125)).unwrap();
        hud.open_inventory(&mut reader, &world, target).unwrap();
        let weapon = hud
            .inventory
            .container
            .as_ref()
            .unwrap()
            .equipment
            .iter()
            .find(|i| i.equipment == Some(EquipmentSlot::Weapon))
            .unwrap()
            .id
            .clone();
        for size in [(800, 600), (1280, 800)] {
            hud.layout(size);
            assert!(hud.grid(1).is_some());
            assert!(!hud.inventory.theft);
            assert!(
                !hud.grid(1)
                    .unwrap()
                    .1
                    .entries
                    .iter()
                    .any(|i| i.id == weapon)
            );
            hud.inventory_action(&mut reader, &mut world, Action::NpcEquipment);
            hud.layout(size);
            assert!(hud.grid(1).is_none());
            assert_eq!(hud.equipped(EquipmentSlot::Weapon).unwrap().id, weapon);
            let ratings = reader.contents(&world, Some(npc)).unwrap().ratings.unwrap();
            for (id, defense) in [
                ("npc-attack-area", false),
                ("npc-inventory-attack", false),
                ("npc-defense-area", true),
                ("npc-inventory-defense", true),
            ] {
                let i = hud
                    .components
                    .iter()
                    .position(|c| c.config.id == id)
                    .unwrap();
                let rect = hud.placed[i].as_ref().unwrap().rect;
                hud.hover(Some((
                    rect.x as u32 + rect.w / 2,
                    rect.y as u32 + rect.h / 2,
                )));
                assert_eq!(hud.inventory.combat_info(), Some((defense, ratings)));
                assert!(hud.present_message(&world, hud.inventory_notice().as_deref()));
            }
            hud.hover(None);
            let report = hud.inventory_diagnostics();
            assert_eq!(report["equipment"].as_object().unwrap().len(), 9);
            assert_eq!(report["equipment"]["weapon"]["item"], weapon);
            assert!(hud.inventory_draws().count() > 0);
            hud.inventory_action(&mut reader, &mut world, Action::NpcInventory);
        }
        hud.dismiss_inventory(&mut world);
        reader.activate_skill(&mut world, 5).unwrap();
        world.select_party_actor(npc, false);
        assert!(reader.resolve_targeted_action(&mut world, Duration::ZERO));
        let target = world.take_container_request();
        assert_eq!(target.as_deref(), Some(npc));
        hud.open_inventory(&mut reader, &world, target).unwrap();
        assert!(hud.inventory.theft);
        assert!(!hud.npc_equipment_available());
        let balance = world.character_statistics().base[20];
        world
            .player_command(
                reader.resources(),
                arcanum_rs::developer::PlayerCommand::AddFatePoints(1),
            )
            .unwrap();
        hud.refresh_player_hud(&world);
        let counter = hud.bound(Binding::FateValue).unwrap();
        assert_eq!(
            hud.components[counter].label.as_ref().unwrap().value,
            format!("{:02}", balance + 1)
        );
        world
            .set_fate(arcanum_rs::content::fate::Fate::PickPocket, true)
            .unwrap();
        hud.refresh_inventory(&mut reader, &mut world);
        hud.inventory_action(&mut reader, &mut world, Action::NpcEquipment);
        hud.layout(size);
        assert_eq!(hud.equipped(EquipmentSlot::Weapon).unwrap().id, weapon);
        hud.dismiss_inventory(&mut world);
        assert!(!world.pick_pocket_open());
    }

    #[test]
    #[ignore = "requires installed weapon, paper-doll ART and Classic HUD resources"]
    fn installed_classic_weapon_msr_draws_slot_tint_icon_then_caption() {
        use arcanum_rs::{
            content::{maps::Catalog, world::WorldStream},
            developer::PlayerCommand,
            prototype::SerializedPrototypeId,
        };

        let game = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut data = Vfs::from_game(&game, Policy::Ce).unwrap();
        let catalog = Catalog::load(&mut data).unwrap();
        let map = catalog.find("5011").unwrap();
        let region = map.files(&mut data).unwrap().bounds();
        let tile = (80, 102);
        let mut stream = WorldStream::new(data, map.directory.clone(), region, tile)
            .unwrap()
            .with_player()
            .unwrap();
        stream
            .prepare(&region.camera(tile).unwrap(), (800, 600))
            .unwrap();
        let mut world = stream.into_interactive(|| {}, false).unwrap();
        world.start_player().unwrap();
        let mut reader = InventoryReader::new(Vfs::from_game(game, Policy::Ce).unwrap());
        let grant = world
            .player_command(
                reader.resources(),
                PlayerCommand::AddItem(SerializedPrototypeId(6054), 1),
            )
            .unwrap();
        let id = grant["items"][0].as_str().unwrap();
        let weapon = EquipmentSlot::Weapon;
        reader
            .change_equipment(&mut world, weapon, Some(id), None)
            .unwrap();
        let mut hud = Hud::load(&ThemeSource::hud(), reader.resources(), Some(125)).unwrap();
        hud.open_inventory(&mut reader, &world, None).unwrap();
        let slot = hud
            .components
            .iter()
            .position(|c| {
                c.config.equipment_slot == Some(weapon)
                    && c.config.inventory_views.contains(&InventoryView::Inventory)
            })
            .unwrap();
        let label = hud.bound(Binding::InventoryWeaponMsr).unwrap();
        for strength in [13, 14] {
            world
                .player_command(
                    reader.resources(),
                    PlayerCommand::SetStat("ST".into(), strength),
                )
                .unwrap();
            hud.refresh_inventory(&mut reader, &mut world);
            for size in [(800, 600), (1280, 800)] {
                hud.layout(size);
                let placement = hud.placed[slot].as_ref().unwrap();
                let item = hud.equipped(weapon).unwrap();
                let asset = item.icon.as_ref().unwrap();
                let draws: Vec<_> = hud.draws(false).collect();
                let icon = draws
                    .iter()
                    .position(|d| Arc::ptr_eq(d.asset, asset))
                    .unwrap();
                let tint_art = hud.components[slot].msr_tint.as_ref().unwrap();
                let tint = draws.iter().position(|d| Arc::ptr_eq(d.asset, tint_art));
                let caption = draws
                    .iter()
                    .position(|d| Arc::ptr_eq(d.asset, &hud.components[label].art));
                if strength == 13 {
                    let tint = tint.unwrap();
                    assert_eq!(tint + 1, icon);
                    assert_eq!(caption, Some(icon + 1));
                    let tint = &draws[tint];
                    assert!(tint.additive);
                    assert_eq!(tint.asset.decoded.frame.pixels[0], [64, 0, 0, 255]);
                    assert_eq!(
                        tint.rect,
                        overlay(asset, placement.full, placement.rect).rect
                    );
                    let caption = &draws[icon + 1];
                    let [x, y, w, h] = caption.rect;
                    assert_eq!((x, w), (tint.rect[0], tint.rect[2]));
                    assert_eq!(y + h, tint.rect[1] + tint.rect[3]);
                    let frame = &caption.asset.decoded.frame;
                    let width = frame.width as usize;
                    let mut ink = (0..width)
                        .filter(|&x| frame.pixels.chunks_exact(width).any(|row| row[x][3] != 0));
                    let left_margin = ink.next().expect("visible MSR text");
                    let right_margin = width - 1 - ink.next_back().unwrap();
                    assert!(
                        left_margin.abs_diff(right_margin) <= 2,
                        "MSR text margins: {left_margin} and {right_margin}"
                    );
                    assert_eq!(
                        hud.components[label].label.as_ref().unwrap().value,
                        "MSR: 14"
                    );
                    assert!(item.detail.contains("MSR: 14"));
                } else {
                    assert_eq!((tint, caption), (None, None));
                }
            }
        }
    }

    #[test]
    fn barter_quantity_editing_clamps_to_stock_and_quotes_exact_units() {
        let mut q = Quantity {
            id: "arrows".into(),
            from: "merchant".into(),
            to: "player".into(),
            slot: None,
            max: 100,
            input: "0".into(),
            replace: true,
            unit_price: Some(3),
        };
        for (digit, expected) in [("2", 2), ("7", 27), ("8", 100)] {
            assert_eq!(q.edit(&Key::Character(digit.into())), None);
            assert_eq!(q.total(), Some(3 * expected));
        }
        q.edit(&Key::Named(NamedKey::Backspace));
        assert_eq!(q.amount(), Some(10));
        assert_eq!(
            q.edit(&Key::Named(NamedKey::Escape)),
            Some(QuantityAction::Cancel)
        );
        assert_eq!(
            q.edit(&Key::Named(NamedKey::Enter)),
            Some(QuantityAction::Confirm)
        );
    }

    #[test]
    #[ignore = "requires installed starting merchant, ammunition and Classic HUD resources"]
    fn installed_barter_right_click_arrows_waits_for_quantity_in_starting_shop() {
        use arcanum_rs::content::{
            maps::Catalog,
            world::{CreationCatalog, WorldStream},
        };

        let game = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut data = Vfs::from_game(&game, Policy::Ce).unwrap();
        let catalog = Catalog::load(&mut data).unwrap();
        let creation = CreationCatalog::load(&mut data).unwrap();
        let mut reader = InventoryReader::new(Vfs::from_game(&game, Policy::Ce).unwrap());
        let portrait = creation.choices(0, 1).0[0];
        let (build, _) = reader
            .creation_preview(&creation, None, 0, 1, 0, portrait)
            .unwrap();
        let shop = catalog.shopping().unwrap().unwrap();
        let region = shop.files(&mut data).unwrap().bounds();
        let size = (800, 600);
        let mut stream =
            WorldStream::new(data, shop.directory.clone(), region, shop.map_list_center)
                .unwrap()
                .with_creation(&build)
                .unwrap();
        stream
            .prepare(&region.camera(shop.map_list_center).unwrap(), size)
            .unwrap();
        let mut world = stream.into_interactive(|| {}, false).unwrap();
        world.start_player().unwrap();
        let npc = reader.open_starting_shop(&mut world).unwrap().unwrap();
        let mut hud = Hud::load(&ThemeSource::hud(), reader.resources(), Some(100)).unwrap();
        hud.refresh_inventory(&mut reader, &mut world);
        hud.layout(size);
        assert_eq!(hud.inventory.target.as_deref(), Some(npc.as_str()));
        let stock = hud.inventory.contents(1).unwrap();
        assert!(stock.entries.len() > 10);
        let entries = stock.entries.as_ptr();
        let rebuilds = (hud.inventory_rebuilds, hud.layout_rebuilds);
        for _ in 0..60 {
            hud.refresh_inventory(&mut reader, &mut world);
            hud.layout(size);
        }
        assert_eq!(hud.inventory.contents(1).unwrap().entries.as_ptr(), entries);
        assert_eq!((hud.inventory_rebuilds, hud.layout_rebuilds), rebuilds);
        // Call the right-click handler directly on the in-memory grid.
        let arrows = |hud: &mut Hud, side| {
            let contents = hud.inventory.contents(side).unwrap();
            let stack = contents
                .entries
                .iter()
                .find(|i| i.ammo_type == Some(0) && i.category == 6)
                .unwrap();
            let (slot, columns, cells) = (stack.slot, contents.columns, stack.cells);
            let price = stack.price.expect("merchant quotes arrows");
            let icon = stack.icon.as_ref().unwrap().clone();
            hud.inventory.scroll[side] = slot / columns;
            let (grid, _) = hud.grid(side).unwrap();
            let rect = grid.item_area(slot, columns, cells);
            ((rect.x as u32 + 1, rect.y as u32 + 1), price, icon)
        };
        let before = serde_json::to_value(world.save_objects()).unwrap();
        let counts = world.inventory_counters();
        let (point, buy, stock_icon) = arrows(&mut hud, 1);
        hud.quick_inventory_transfer(&mut reader, &mut world, point);
        assert!(hud.barter_quantity());
        assert_eq!(hud.inventory.quantity.as_ref().unwrap().amount(), Some(0));
        hud.layout(size);
        assert_eq!(hud.quantity_draws().count(), 8);
        for (index, c) in hud.components.iter().enumerate() {
            if let Some(action @ Action::Quantity(_)) = c.config.action {
                let area = hud.placed[index].as_ref().unwrap().rect;
                let center = (area.x as u32 + area.w / 2, area.y as u32 + area.h / 2);
                assert_eq!(hud.hit(center), Hit::Button(action));
            }
        }
        hud.quantity_action(&mut reader, &mut world, QuantityAction::All);
        hud.quantity_action(&mut reader, &mut world, QuantityAction::Cancel);
        assert!(!hud.choosing_quantity());
        assert_eq!(serde_json::to_value(world.save_objects()).unwrap(), before);
        hud.layout(size);
        hud.quick_inventory_transfer(&mut reader, &mut world, point);
        for _ in 0..3 {
            hud.quantity_action(&mut reader, &mut world, QuantityAction::Plus);
        }
        hud.quantity_action(&mut reader, &mut world, QuantityAction::Confirm);
        assert_eq!(world.inventory_counters()[1], counts[1] + 3);
        assert_eq!(
            world.inventory_counters()[0],
            counts[0] - u64::from(3 * buy)
        );
        hud.refresh_inventory(&mut reader, &mut world);
        hud.layout(size);
        assert_eq!(hud.inventory_rebuilds, rebuilds.0 + 1);
        let (point, sell, bought_icon) = arrows(&mut hud, 0);
        assert!(Arc::ptr_eq(&bought_icon, &stock_icon));
        hud.quick_inventory_transfer(&mut reader, &mut world, point);
        hud.quantity_action(&mut reader, &mut world, QuantityAction::All);
        hud.quantity_action(&mut reader, &mut world, QuantityAction::Minus);
        hud.quantity_action(&mut reader, &mut world, QuantityAction::Confirm);
        assert_eq!(world.inventory_counters()[1], 1);
        assert_eq!(
            world.inventory_counters()[0],
            counts[0] - u64::from(3 * buy) + u64::from(sell) * (counts[1] + 2)
        );
        reader.equip_starting_possessions(&mut world).unwrap();
        let start = catalog.new_game().unwrap();
        let region = start.files(reader.resources()).unwrap().bounds();
        let tile = start.map_list_center;
        let mut stream = WorldStream::new(
            Vfs::from_game(game, Policy::Ce).unwrap(),
            start.directory.clone(),
            region,
            tile,
        )
        .unwrap()
        .with_saved_player(Default::default(), &world.starting_possessions(), &catalog)
        .unwrap();
        stream.prepare(&region.camera(tile).unwrap(), size).unwrap();
        let started = stream.into_interactive(|| {}, false).unwrap();
        assert_eq!(started.inventory_counters(), world.inventory_counters());

        hud.refresh_inventory(&mut reader, &mut world);
        hud.layout(size);
        assert_eq!(hud.inventory_rebuilds, rebuilds.0 + 2);
        let (point, sell, remaining_icon) = arrows(&mut hud, 0);
        assert!(Arc::ptr_eq(&remaining_icon, &stock_icon));
        hud.quick_inventory_transfer(&mut reader, &mut world, point);
        assert!(!hud.choosing_quantity());
        assert_eq!(world.inventory_counters()[1], 0);
        assert_eq!(
            world.inventory_counters()[0],
            started.inventory_counters()[0] + u64::from(sell)
        );
    }

    #[test]
    fn scrolled_footprints_and_icons_share_fractional_grid_edges() {
        for scale in [83, 125, 180] {
            let full = Rect {
                x: 40,
                y: 50,
                w: 320 * scale / 100,
                h: 256 * scale / 100,
            };
            let grid = GridView {
                clip: full,
                full,
                scale,
                cell: 32,
                rows: 8,
                offset: 1,
            };
            let first = grid.item_area(0, 10, [2, 2]);
            let below = grid.item_area(20, 10, [2, 1]);
            let visible = first.intersect(full).unwrap();
            assert_eq!(visible.y, full.y);
            assert_eq!(visible.y + visible.h as i32, below.y);
            assert!(visible.contains((full.x as u32, full.y as u32)));
            assert!(!visible.contains((full.x as u32, below.y as u32)));
            let icon = grid.icon_area(0, 10, [2, 2], &sprite([64, 64], [255; 4]));
            assert_eq!(icon.intersect(full), Some(visible));
            for col in 0..10 {
                let area = grid.area(col, 0, [1, 1]);
                assert_eq!(grid.cell_at((area.x as u32, area.y as u32)), Some([col, 0]));
                assert_eq!(
                    grid.cell_at(((area.x + area.w as i32 - 1) as u32, area.y as u32)),
                    Some([col, 0])
                );
            }
        }
    }

    #[test]
    fn inventory_group_fits_both_windows_and_preserves_the_requested_scale() {
        let mut game = Vfs::new(Policy::Ordered);
        let package =
            std::env::temp_dir().join(format!("arcanum-inventory-layout-{}", std::process::id()));
        std::fs::create_dir(&package).unwrap();
        let manifest = package.join("theme.toml");
        std::fs::write(
            &manifest,
            r#"
name = "Inventory layout test"
[[hud]]
id = "top"
anchor = "top"
size = [800, 41]
capture = true
[[hud]]
id = "bottom"
anchor = "bottom"
size = [800, 159]
capture = true
[[hud]]
id = "inventory"
anchor = "center"
size = [800, 400]
capture = true
inventory_panel = true
"#,
        )
        .unwrap();
        let mut hud = Hud::load(
            &ThemeSource::external(manifest.clone()),
            &mut game,
            Some(300),
        )
        .unwrap();
        std::fs::remove_file(manifest).unwrap();
        std::fs::remove_dir(package).unwrap();
        hud.inventory.view = Some(InventoryView::Inventory);
        for (size, effective) in [((936, 500), 83), ((1920, 1080), 180)] {
            hud.layout(size);
            assert_eq!(hud.effective_scale, effective);
            let [top, bottom, panel] =
                std::array::from_fn(|i| hud.placed[i].as_ref().unwrap().rect);
            assert!(top.y + top.h as i32 <= panel.y);
            assert!(panel.y + panel.h as i32 <= bottom.y);
            assert_eq!(top.w, panel.w);
            assert_eq!(bottom.w, panel.w);
            assert_eq!(hud.hit((panel.x as u32, panel.y as u32)), Hit::Panel);
            assert_eq!(hud.scale(), 300);
        }
        hud.close_inventory();
        hud.layout((936, 500));
        assert!(hud.placed[2].is_none());
        assert_eq!(hud.effective_scale, 83);
    }
}
