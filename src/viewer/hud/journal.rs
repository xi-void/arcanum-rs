//! The Classic quest spread, using the HUD's native text and layout.
use super::*;
use arcanum_rs::content::{
    quest::{Catalog, Entry, Status},
    script::awards::AwardKind,
    world::InteractiveWorld,
};

const PAGES: [Binding; 2] = [Binding::JournalLeft, Binding::JournalRight];
const HEADERS: [Binding; 2] = [Binding::JournalLeftHeader, Binding::JournalRightHeader];
const FOOTERS: [Binding; 2] = [Binding::JournalLeftFooter, Binding::JournalRightFooter];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Style {
    active: Color,
    completed: Color,
    failed: Color,
}

struct Row {
    text: Text,
    top: u32,
    strike: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ink {
    Normal,
    Active,
    Completed,
    Failed,
    Curse,
}

impl From<Status> for Ink {
    fn from(status: Status) -> Self {
        match status {
            Status::Accepted | Status::Achieved => Self::Active,
            Status::Completed => Self::Completed,
            Status::OtherCompleted | Status::Botched => Self::Failed,
            _ => Self::Normal,
        }
    }
}

#[derive(Default)]
pub(super) struct Journal {
    view: Option<Arc<()>>,
    pub(super) notice: bool,
    tab: Option<Action>,
    spread: usize,
    pages: Vec<Vec<Row>>,
    ink_scale: u32,
    entries: Vec<(Ink, String)>,
}

impl Journal {
    pub(super) fn tab(&self) -> Action {
        self.tab.unwrap_or(Action::JournalQuests)
    }
    fn max_spread(&self) -> usize {
        self.pages.len().saturating_sub(1) / 2
    }

    fn can_turn(&self, backwards: bool) -> bool {
        if backwards {
            self.spread > 0
        } else {
            self.spread < self.max_spread()
        }
    }
}

impl Hud {
    pub(in crate::viewer) fn journal_shortcut(&self, key: &winit::keyboard::Key) -> Option<Action> {
        (matches!(key, winit::keyboard::Key::Character(ch) if ch.eq_ignore_ascii_case("l"))
            && self.has_journal())
        .then_some(Action::ToggleJournal)
    }

    pub(in crate::viewer) fn has_journal(&self) -> bool {
        self.journal_style.is_some()
            && self
                .components
                .iter()
                .any(|c| c.config.journal_panel && !c.config.hidden)
            && PAGES.iter().all(|&binding| {
                self.bound(binding)
                    .is_some_and(|index| self.components[index].label.is_some())
            })
    }

    pub(in crate::viewer) fn select_journal(&mut self, action: Action) -> Option<UiSound> {
        if self.journal.tab() == action {
            return None;
        }
        self.journal.tab = Some(action);
        self.journal.pages.clear();
        self.journal.spread = 0;
        self.journal_open().then_some(UiSound::PageTurn)
    }
    pub(in crate::viewer) fn journal_open(&self) -> bool {
        self.journal.view.is_some()
    }

    pub(in crate::viewer) fn close_journal(&mut self) {
        if self.journal.view.take().is_some() {
            self.close_inventory();
            self.cancel_press();
            self.focus = None;
            self.clear_layout();
        }
    }

    pub(in crate::viewer) fn toggle_journal(
        &mut self,
        world: &mut InteractiveWorld,
    ) -> Option<UiSound> {
        if !self.has_journal() {
            return None;
        }
        if self.journal_open() {
            self.close_journal();
            return Some(UiSound::BookClose);
        }
        self.close_inventory();
        self.cancel_press();
        self.journal.view = Some(world.open_logbook());
        self.journal.notice = false;
        self.focus = None;
        self.clear_layout();
        Some(UiSound::BookOpen)
    }

    pub(in crate::viewer) fn refresh_journal(
        &mut self,
        catalog: &Catalog,
        world: &InteractiveWorld,
    ) {
        self.clock_start_year = catalog.start_year();
        if !self.journal_open() {
            return;
        }
        let stats = world.character_statistics();
        let state = world.script_state();
        let (title, entries) = match self.journal.tab() {
            Action::JournalKeys => (
                catalog.label(6).unwrap_or("Keyring Contents"),
                world
                    .journal_keys()
                    .iter()
                    .map(|&code| {
                        (
                            Ink::Normal,
                            catalog.key_name(code).unwrap_or("?").to_owned(),
                        )
                    })
                    .collect(),
            ),
            Action::JournalReputations => (
                catalog.label(2).unwrap_or("Reputations"),
                world
                    .reputation_entries()
                    .map(|(_, minute, description)| {
                        let text = description.unwrap_or_default();
                        let entry = match minute {
                            Some(minute) => format!("{}\n{text}", timestamp(catalog, minute)),
                            None => text.to_owned(),
                        };
                        (Ink::Normal, entry)
                    })
                    .collect(),
            ),
            Action::JournalBlessings => (
                catalog.label(3).unwrap_or("Blessings and Curses"),
                state
                    .logbook_awards()
                    .filter_map(|(kind, award)| {
                        let text = catalog.award_text(kind, award.id)?;
                        let ink = match kind {
                            AwardKind::Blessing => Ink::Active,
                            AwardKind::Curse => Ink::Curse,
                        };
                        let date = timestamp(catalog, award.second / 60);
                        Some((ink, format!("{date}\n{}", text.name)))
                    })
                    .collect(),
            ),
            Action::JournalRumors => {
                let mut known = state.rumors.iter().collect::<Vec<_>>();
                known.sort_by_key(|&(&id, &minute)| (minute, id));
                let rows = known
                    .into_iter()
                    .filter_map(|(&id, &minute)| {
                        let text = catalog.rumor(id, stats.attributes[4])?;
                        Some((
                            if state.quelled_rumors.contains(&id) {
                                Ink::Completed
                            } else {
                                Ink::Active
                            },
                            format!("{}\n{text}", timestamp(catalog, minute)),
                        ))
                    })
                    .collect();
                (catalog.label(0).unwrap_or("Rumors"), rows)
            }
            Action::JournalBackground => {
                let (title, body) = catalog
                    .background(stats.background, stats.background_text)
                    .unwrap_or(("Background", ""));
                (title.trim(), vec![(Ink::Active, body.trim().to_owned())])
            }
            _ => (
                catalog.label(1).unwrap_or("Quests"),
                catalog
                    .entries(&state.quests, stats.attributes[4])
                    .iter()
                    .map(|e| (e.status.into(), entry_text(catalog, e)))
                    .collect(),
            ),
        };
        if entries == self.journal.entries && !self.journal.pages.is_empty() {
            return;
        }
        let [Some(left), Some(right)] = PAGES.map(|binding| self.bound(binding)) else {
            return;
        };
        let [width, height] = std::array::from_fn(|axis| {
            self.components[left].config.size[axis].min(self.components[right].config.size[axis])
        });
        let label = self.components[left].label.as_ref().unwrap();
        let style = self.journal_style.as_ref().unwrap();
        self.journal.pages = paginate(&entries, label, style, width, height);
        self.journal.entries = entries;
        self.journal.spread = self.journal.spread.min(self.journal.max_spread());
        let title = format!("-{title}-");
        for binding in HEADERS {
            self.set_label(binding, &title);
        }
        self.paint_journal();
    }

    fn journal_scale(&self) -> u32 {
        if self.bound(Binding::JournalLeft).is_some_and(|i| {
            self.components[i]
                .label
                .as_ref()
                .is_some_and(|l| l.outline.is_some())
        }) {
            self.effective_scale.max(1)
        } else {
            100
        }
    }

    pub(super) fn rescale_journal(&mut self) {
        if self.journal_open()
            && !self.journal.pages.is_empty()
            && self.journal.ink_scale != self.journal_scale()
        {
            self.paint_journal();
        }
    }

    fn paint_journal(&mut self) {
        let scale = self.journal_scale();
        self.journal.ink_scale = scale;
        for (side, binding) in PAGES.into_iter().enumerate() {
            let page = self.journal.spread * 2 + side;
            let Some(index) = self.bound(binding) else {
                continue;
            };
            let component = &mut self.components[index];
            let [w, h] = component.config.size.map(|n| (n * scale / 100).max(1));
            let mut frame = sprite([w, h], [0; 4]);
            if let Some(rows) = self.journal.pages.get(page) {
                for row in rows {
                    let Some(line) = row.text.lines(w, false, 100).next() else {
                        continue;
                    };
                    let top = ui_pixels(row.top, scale).min(h);
                    let height = ui_pixels(row.top + line.height, scale).min(h) - top;
                    if height == 0 {
                        continue;
                    }
                    let bounds = Rect {
                        x: 0,
                        y: 0,
                        w,
                        h: height,
                    };
                    let color = row.text.font.color;
                    let mut raster = sprite([w, height], [0; 4]);
                    draw_text_colored(
                        &mut raster,
                        &row.text,
                        (Align::Left, false),
                        bounds,
                        bounds,
                        scale,
                        (color, 0),
                    );
                    if row.strike
                        && let Some(strike) = row.text.strike_height()
                    {
                        let y = ui_pixels(strike, scale);
                        if y < height {
                            let from = (y * w) as usize;
                            raster.pixels
                                [from..from + ui_pixels(line.advance, scale).min(w) as usize]
                                .fill(color);
                        }
                    }
                    let from = (top * w) as usize;
                    frame.pixels[from..from + raster.pixels.len()].copy_from_slice(&raster.pixels);
                }
            }
            component.art = generated_frame(&component.config.id, frame);
            self.set_label(FOOTERS[side], &format!("-{}-", page + 1));
        }
    }

    pub(in crate::viewer) fn turn_journal(&mut self, backwards: bool) -> Option<UiSound> {
        if self.journal_open() && self.journal.can_turn(backwards) {
            if backwards {
                self.journal.spread -= 1;
            } else {
                self.journal.spread += 1;
            }
            self.paint_journal();
            return Some(UiSound::PageTurn);
        }
        None
    }

    pub(super) fn journal_action_visible(&self, action: Action) -> bool {
        match action {
            Action::JournalPrevious => self.journal.can_turn(true),
            Action::JournalNext => self.journal.can_turn(false),
            _ => true,
        }
    }

    pub(in crate::viewer) fn journal_scroll_action(
        &self,
        point: Option<(u32, u32)>,
        backwards: bool,
    ) -> Option<Action> {
        point
            .is_some_and(|point| {
                PAGES.iter().any(|&binding| {
                    self.bounds(binding)
                        .is_some_and(|(rect, _)| rect.contains(point))
                })
            })
            .then_some(if backwards {
                Action::JournalPrevious
            } else {
                Action::JournalNext
            })
    }

    pub(super) fn journal_diagnostic(&self) -> serde_json::Value {
        use serde_json::json;
        let bounds = |binding| {
            self.bounds(binding)
                .map(|(r, _)| [r.x, r.y, r.w as i32, r.h as i32])
        };
        let controls: BTreeMap<_, _> = self
            .components
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                matches!(
                    self.available_action(*index),
                    Some(
                        Action::ToggleJournal
                            | Action::JournalQuests
                            | Action::JournalRumors
                            | Action::JournalReputations
                            | Action::JournalBlessings
                            | Action::JournalBackground
                            | Action::JournalKeys
                            | Action::JournalPrevious
                            | Action::JournalNext
                    )
                )
            })
            .filter_map(|(index, c)| {
                let r = self.placed[index].as_ref()?.rect;
                Some((&c.config.id, [r.x, r.y, r.w as i32, r.h as i32]))
            })
            .collect();
        json!({"open":self.journal_open(),"notice":self.journal.notice,"tab":match self.journal.tab(){Action::JournalRumors=>"rumors",Action::JournalReputations=>"reputations",Action::JournalBlessings=>"blessings",Action::JournalBackground=>"background",Action::JournalKeys=>"keys",_=>"quests"},"entries":self.journal.entries.iter().map(|(_,text)|text).collect::<Vec<_>>(),"spread":self.journal.spread,"spread_count":self.journal.max_spread()+1,
            "pages":PAGES.map(bounds),"controls":controls})
    }
}

fn entry_text(catalog: &Catalog, entry: &Entry<'_>) -> String {
    let status = catalog
        .label(19 + entry.status as i32)
        .unwrap_or(match entry.status {
            Status::Unknown => "Unknown",
            Status::Mentioned => "Mentioned",
            Status::Accepted | Status::Achieved => "Accepted",
            Status::Completed => "Completed",
            Status::OtherCompleted => "Done by rival",
            Status::Botched => "Botched",
        });
    let missing = format!("Quest {} (description unavailable)", entry.id);
    format!(
        "{}    {status}\n{}",
        timestamp(catalog, entry.minute),
        entry.description.unwrap_or(&missing)
    )
}

fn timestamp(catalog: &Catalog, minute: u64) -> String {
    let days = minute / 1440;
    let hour = minute / 60 % 24;
    let month = catalog.label(7 + (days / 30 % 12) as i32).unwrap_or("?");
    format!(
        "{month} {}, {}  {}:{:02}{}m",
        days % 30 + 1,
        catalog.start_year() + days / 360,
        (hour + 11) % 12 + 1,
        minute % 60,
        if hour < 12 { 'a' } else { 'p' }
    )
}

fn paginate(
    entries: &[(Ink, String)],
    label: &Label,
    style: &Style,
    width: u32,
    height: u32,
) -> Vec<Vec<Row>> {
    let mut pages = vec![Vec::new()];
    let mut top = 0;
    for (status, value) in entries {
        let text = label.text(value);
        let (color, strike) = match status {
            Ink::Active => (style.active, false),
            Ink::Completed => (style.completed, true),
            Ink::Failed => (style.failed, true),
            Ink::Curse => (style.failed, false),
            Ink::Normal => (text.font.color, false),
        };
        let lines: Vec<_> = text.lines(width, true, 100).collect();
        if let Some(last) = lines.last()
            && top > 0
            && top + last.top + last.height > height
        {
            pages.push(Vec::new());
            top = 0;
        }
        for line in lines {
            if top > 0 && top + line.height > height {
                pages.push(Vec::new());
                top = 0;
            }
            let mut row_text = text.slice(line.glyphs);
            row_text.font.color = color;
            pages.last_mut().unwrap().push(Row {
                text: row_text,
                top,
                strike,
            });
            top = top.saturating_add(line.height + text.font.line_gap);
        }
        top = top.saturating_add(text.size());
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed Classic logbook and original blessing and curse text"]
    fn installed_award_entries_use_dated_names_and_reserve_descriptions_for_feedback() {
        use super::super::inventory::tests::installed_inventory_hud;
        use arcanum_rs::content::load_mes;

        let (mut world, mut reader, mut hud) = installed_inventory_hud();
        let mut save = serde_json::to_value(world.script_state()).unwrap();
        save["blessings"] = serde_json::json!([{"id": 67, "second": 7380}]);
        save["curses"] = serde_json::json!([{"id": 58, "second": 7560}]);
        world.restore_script_state(serde_json::from_value(save).unwrap());
        hud.toggle_journal(&mut world);
        hud.select_journal(Action::JournalBlessings);
        hud.refresh_journal(&reader.quest_catalog, &world);

        assert_eq!(hud.journal.entries.len(), 2);
        for ((_, entry), (kind, id, path, minute)) in hud.journal.entries.iter().zip([
            (AwardKind::Blessing, 67, "mes/gamebless.mes", 123),
            (AwardKind::Curse, 58, "mes/gamecurse.mes", 126),
        ]) {
            let table = load_mes(reader.resources(), path).unwrap().mes;
            let name = table.get(id * 10).unwrap();
            let description = table.get(id * 10 + 2).unwrap();
            let text = reader.quest_catalog.award_text(kind, id).unwrap();
            assert_eq!(text.description, description);
            assert_eq!(
                entry,
                &format!("{}\n{name}", timestamp(&reader.quest_catalog, minute))
            );
            assert!(!entry.contains(description));
        }
    }

    #[test]
    #[ignore = "requires installed Classic logbook, blessing and curse records and Vulkan"]
    fn installed_blessings_tab_renders_acquired_records_in_both_classic_presets() {
        use super::super::{
            inventory::tests::installed_inventory_hud,
            tests::{readable_hud, render_hud},
        };
        let (mut world, mut reader, original) = installed_inventory_hud();
        let readable = readable_hud(reader.resources());
        let before = serde_json::to_value(world.script_state()).unwrap();
        for (mut hud, size) in [(original, (800, 600)), (readable, (1920, 1080))] {
            world.restore_script_state(serde_json::from_value(before.clone()).unwrap());
            hud.toggle_journal(&mut world);
            hud.layout(size);
            let tab = hud
                .components
                .iter()
                .position(|c| c.config.id == "journal-blessings")
                .unwrap();
            let rect = hud.placed[tab].as_ref().unwrap().rect;
            let point = (rect.x as u32 + rect.w / 2, rect.y as u32 + rect.h / 2);
            let action = hud.press_book_button(point).unwrap();
            assert_eq!(action, Action::JournalBlessings);
            assert_eq!(hud.select_journal(action), Some(UiSound::PageTurn));
            assert_eq!(hud.release_book_button(point), None);
            hud.refresh_journal(&reader.quest_catalog, &world);
            assert!(hud.journal.entries.is_empty());
            let mut save = before.clone();
            let beauty = world.character_statistics().attributes[3];
            save["blessings"] = serde_json::json!({"67":123});
            save["curses"] = serde_json::json!({"58":123});
            world.restore_script_state(serde_json::from_value(save).unwrap());
            assert_eq!(world.character_statistics().attributes[3], beauty - 1);
            hud.refresh_journal(&reader.quest_catalog, &world);
            let diag = hud.journal_diagnostic();
            assert_eq!(diag["tab"], "blessings");
            let entries = diag["entries"].as_array().unwrap();
            assert_eq!(entries.len(), 2);
            for (entry, (kind, id)) in entries
                .iter()
                .zip([(AwardKind::Curse, 58), (AwardKind::Blessing, 67)])
            {
                let text = reader.quest_catalog.award_text(kind, id).unwrap();
                assert_eq!(
                    entry,
                    &format!("{}\n{}", timestamp(&reader.quest_catalog, 123), text.name)
                );
            }
            assert!(hud.journal.pages.iter().flatten().all(|row| !row.strike));
            hud.layout(size);
            let (pixels, stride) = render_hud(&hud, size);
            for channel in [0, 2] {
                assert!(
                    PAGES.iter().any(|&page| {
                        let (r, _) = hud.bounds(page).unwrap();
                        (r.y as usize..r.y as usize + r.h as usize).any(|y| {
                            let start = y * stride as usize + 4 * r.x as usize;
                            pixels[start..start + 4 * r.w as usize]
                                .as_chunks::<4>()
                                .0
                                .iter()
                                .any(|p| p[channel] > 100 && p[1] < 65 && p[2 - channel] < 65)
                        })
                    }),
                    "missing colored award ink at {size:?}"
                );
            }
            hud.close_journal();
        }
    }

    #[test]
    #[ignore = "requires installed Classic panels and Vulkan"]
    fn installed_logbook_notice_uses_original_frames_in_both_classic_presets() {
        use super::super::{
            inventory::tests::installed_inventory_hud,
            tests::{readable_hud, render_hud},
        };
        let (mut world, mut reader, original) = installed_inventory_hud();
        let readable = readable_hud(reader.resources());
        for (mut hud, size) in [(original, (800, 600)), (readable, (1920, 1080))] {
            let mut save = serde_json::to_value(world.script_state()).unwrap();
            save["logbook_notice"] = true.into();
            world.restore_script_state(serde_json::from_value(save).unwrap());
            hud.refresh_player_hud(&world);
            hud.layout(size);
            let index = hud
                .components
                .iter()
                .position(|c| c.config.id == "journal")
                .unwrap();
            let red = hud.components[index].notice_art.as_ref().unwrap();
            let [x, y, w, h] = hud
                .draws(false)
                .find(|d| Arc::ptr_eq(d.asset, &red[0]))
                .unwrap()
                .rect;
            if size == (800, 600) {
                assert_eq!([x, y, w, h], [41., 2., 34., 34.]);
            }
            let point = ((x + w / 2.) as u32, (y + h / 2.) as u32);
            let (pixels, stride) = render_hud(&hud, size);
            assert!((y as usize..(y + h) as usize).any(|row| {
                let offset = row * stride as usize;
                pixels[offset + 4 * x as usize..offset + 4 * (x + w) as usize]
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[0] > 170 && p[1] < 65 && p[2] < 65)
            }));
            assert!(hud.press(point));
            let pressed = &hud.components[index].notice_art.as_ref().unwrap()[1];
            assert!(hud.draws(false).any(|d| Arc::ptr_eq(d.asset, pressed)));
            assert_eq!(hud.release(point), Some(Action::ToggleJournal));
            assert_eq!(hud.toggle_journal(&mut world), Some(UiSound::BookOpen));
            assert!(!world.logbook_notice());
            hud.hover(None);
            hud.refresh_journal(&reader.quest_catalog, &world);
            hud.layout(size);
            assert!(
                hud.draws(false)
                    .any(|d| Arc::ptr_eq(d.asset, &hud.components[index].art))
            );
            assert_eq!(
                hud.select_journal(Action::JournalRumors),
                Some(UiSound::PageTurn)
            );
            assert_eq!(hud.select_journal(Action::JournalRumors), None);
            assert_eq!(hud.toggle_journal(&mut world), Some(UiSound::BookClose));
            hud.refresh_player_hud(&world);
            assert!(!hud.journal.notice);
        }
    }

    #[test]
    #[ignore = "requires installed Classic logbook and reputation tables"]
    fn installed_reputation_spread_displays_timed_and_legacy_awards() {
        use arcanum_rs::content::{
            maps,
            world::{InventoryReader, WorldStream},
        };
        let game = std::env::var_os("ARCANUM_GAME_DIR").unwrap();
        let mut vfs = Vfs::from_game(&game, Policy::Ce).unwrap();
        let maps = maps::Catalog::load(&mut vfs).unwrap();
        let map = maps.find("5000").unwrap();
        let region = map.files(&mut vfs).unwrap().bounds();
        let tile = (90232, 84178);
        let camera = region.camera(tile).unwrap();
        let mut stream = WorldStream::new(vfs, map.directory.clone(), region, tile)
            .unwrap()
            .with_player()
            .unwrap();
        stream.prepare(&camera, (800, 600)).unwrap();
        let mut world = stream.into_interactive(|| {}, false).unwrap();
        world.start_player().unwrap();

        let mut snapshot = serde_json::to_value(world.script_state()).unwrap();
        snapshot["reputations"] = serde_json::json!([1047, {"id": 1049, "minute": 2118}]);
        world.restore_script_state(serde_json::from_value(snapshot).unwrap());
        let mut reader = InventoryReader::new(Vfs::from_game(&game, Policy::Ce).unwrap());
        let mut hud = Hud::load(&ThemeSource::hud(), reader.resources(), Some(100)).unwrap();
        hud.layout((800, 600));
        let button = hud
            .components
            .iter()
            .position(|c| c.config.action == Some(Action::ToggleJournal))
            .unwrap();
        let rect = hud.placed[button].as_ref().unwrap().rect;
        let point = (rect.x as u32 + rect.w / 2, rect.y as u32 + rect.h / 2);
        assert!(hud.press(point));
        assert_eq!(hud.release(point), Some(Action::ToggleJournal));
        assert_eq!(hud.toggle_journal(&mut world), Some(UiSound::BookOpen));
        assert_eq!(hud.release(point), None);
        assert_eq!(hud.toggle_journal(&mut world), Some(UiSound::BookClose));
        hud.layout((800, 600));
        assert!(hud.press(point));
        assert_eq!(
            hud.journal_shortcut(&winit::keyboard::Key::Character("L".into())),
            Some(Action::ToggleJournal)
        );
        assert_eq!(hud.toggle_journal(&mut world), Some(UiSound::BookOpen));
        assert_eq!(
            hud.release(point),
            None,
            "shortcut cancels the pending HUD release"
        );
        assert_eq!(
            hud.select_journal(Action::JournalReputations),
            Some(UiSound::PageTurn)
        );
        assert_eq!(hud.select_journal(Action::JournalReputations), None);
        assert_eq!(hud.turn_journal(true), None);
        hud.refresh_journal(&reader.quest_catalog, &world);
        let state = hud.journal_diagnostic();
        let entries = state["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 2);
        let original = world.reputation_entries().collect::<Vec<_>>();
        assert_eq!(entries[0], original[0].2.unwrap());
        assert_eq!(
            entries[1],
            format!(
                "{}\n{}",
                timestamp(&reader.quest_catalog, 2118),
                original[1].2.unwrap()
            )
        );
        assert!(
            entries[1]
                .as_str()
                .unwrap()
                .contains("Hero of Shrouded Hills.")
        );
        assert!(hud.journal.pages.iter().flatten().all(|row| !row.strike));
    }

    #[test]
    fn journal_paginates_wrapped_entries_and_bounds_spread_turns() {
        let mut glyph = sprite([5, 10], [255; 4]);
        glyph.hotspot.0 = 5;
        let label = Label {
            outline: None,
            glyphs: Arc::new(BTreeMap::from([('?', Arc::new(glyph))])),
            font: Font {
                source: "fixture".into(),
                role: None,
                size: 0,
                color: [0, 0, 0, 255],
                bold: false,
                blend: FontBlend::SourceAlpha,
                line_gap: 0,
                fallback: None,
            },
            native_height: 10,
            value: String::new(),
            raster_slice: None,
            available_width: None,
            centered_in: None,
        };
        let style = Style {
            active: [0, 0, 150, 255],
            completed: [0, 120, 0, 255],
            failed: [150, 0, 0, 255],
        };
        let pages = paginate(
            &[(Ink::Completed, "ABCD EFGH IJKL MNOP QRST".into())],
            &label,
            &style,
            20,
            20,
        );
        assert_eq!(pages.iter().map(Vec::len).collect::<Vec<_>>(), [2, 2, 1]);
        assert!(
            pages
                .iter()
                .flatten()
                .all(|row| row.top < 20 && row.strike && row.text.font.color == style.completed)
        );
        let mut journal = Journal {
            pages,
            ..Journal::default()
        };
        assert!(journal.can_turn(false) && !journal.can_turn(true));
        journal.spread = 1;
        assert!(journal.can_turn(true) && !journal.can_turn(false));
    }
}
