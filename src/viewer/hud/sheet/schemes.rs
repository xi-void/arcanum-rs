//! CE charedit_scheme_win and scrollbar_ui_control, in scaled sheet coordinates.
use super::*;

const ROWS: usize = 15;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(in crate::viewer::hud) enum ThumbPart {
    Top,
    Middle,
    Bottom,
}

#[derive(Default)]
pub(super) struct List {
    pub(super) current: i32,
    pub(super) authored: Option<i32>,
    ids: Vec<i32>,
    top: usize,
    drag: Option<(i32, usize, u32)>,
}

impl List {
    pub(super) fn refresh(&mut self, world: &InteractiveWorld, follower: Option<&str>) {
        self.current = world.advancement_scheme(follower);
        self.authored = follower.and_then(|key| world.authored_follower_scheme(key));
        self.ids.clear();
        self.ids
            .extend(world.progression_rules().scheme_names.keys().copied());
        self.top = self.top.min(self.limit());
    }

    fn limit(&self) -> usize {
        self.ids.len().saturating_sub(ROWS)
    }

    pub(super) fn id(&self, row: usize) -> Option<i32> {
        (row < ROWS)
            .then(|| self.ids.get(self.top + row).copied())
            .flatten()
    }

    pub(super) fn name(&self, rules: &ProgressionRules, id: i32) -> String {
        rules
            .scheme_names
            .get(&id)
            .cloned()
            .unwrap_or_else(|| format!("#{id}"))
    }

    pub(super) fn diagnostic(&self) -> serde_json::Value {
        serde_json::json!({"selected":self.current,"authored":self.authored,
            "top":self.top,"visible":self.ids.iter().skip(self.top).take(ROWS).collect::<Vec<_>>()})
    }

    // One ideal thumb length per line. CE clamps to the two end caps
    // and snaps the final position against the lower arrow.
    fn thumb(&self, track: Rect, scale: u32) -> Rect {
        let steps = self.limit() as u32 + 1;
        let h = (track.h / steps).max(12 * scale / 100).min(track.h);
        let offset = if self.top == self.limit() {
            track.h - h
        } else {
            (track.h * self.top as u32 / steps).min(track.h - h)
        };
        Rect {
            y: track.y + offset as i32,
            h,
            ..track
        }
    }
}

impl Sheet {
    pub(in crate::viewer::hud) fn expand_schemes(theme: &mut Theme) {
        if let Some(row) = theme.sheet.as_ref().and_then(|s| s.scheme_row.as_ref()) {
            for index in 0..ROWS {
                let mut field = row.clone();
                field.id.push_str(&index.to_string());
                field.offset[1] = field.offset[1]
                    .saturating_add((index as i32).saturating_mul(row.size[1] as i32));
                field.binding = Some(Binding::SheetValue);
                field.sheet_value = Some(Value::Scheme(index));
                field.sheet_page = Some(Page::Schemes);
                field.action = Some(Action::Sheet(Control::Scheme(index)));
                theme.hud.push(field);
            }
        }
    }

    pub(in crate::viewer::hud) fn thumb_part(
        &self,
        part: ThumbPart,
        parent: Rect,
        scale: u32,
    ) -> Option<Rect> {
        let thumb = self.schemes.thumb(parent, scale);
        let top = 5 * scale / 100;
        let bottom = 7 * scale / 100;
        let (offset, h) = match part {
            ThumbPart::Top => (0, top),
            ThumbPart::Bottom => (thumb.h.saturating_sub(bottom), bottom),
            ThumbPart::Middle => (top, thumb.h.saturating_sub(top + bottom)),
        };
        (h > 0).then_some(Rect {
            y: thumb.y + offset as i32,
            h,
            ..thumb
        })
    }

    pub(in crate::viewer::hud) fn scheme_enabled(&self, action: Action) -> bool {
        match action {
            Action::Sheet(Control::Scheme(_)) => self.follower.is_none() || self.manual.is_some(),
            Action::ToggleSchematics => self.follower.is_none(),
            _ => true,
        }
    }

    pub(in crate::viewer::hud) fn cancel_scheme_drag(&mut self) {
        self.schemes.drag = None;
    }
}

impl Hud {
    pub(super) fn move_schemes(&mut self, delta: isize) -> bool {
        let list = &mut self.sheet.schemes;
        let next = list.top.saturating_add_signed(delta).min(list.limit());
        if next == list.top {
            return false;
        }
        list.top = next;
        self.sheet.hint = None;
        self.sheet.revision = None;
        self.clear_layout();
        true
    }

    pub(in crate::viewer) fn scroll_schemes(
        &mut self,
        point: Option<(u32, u32)>,
        up: bool,
    ) -> bool {
        if !self.sheet.open
            || self.sheet.page != Page::Schemes
            || !point.is_some_and(|p| {
                self.components
                    .iter()
                    .zip(&self.placed)
                    .any(|(c, placement)| {
                        c.config.sheet_page == Some(Page::Schemes)
                            && placement.as_ref().is_some_and(|b| b.rect.contains(p))
                    })
            })
        {
            return false;
        }
        self.move_schemes(if up { -3 } else { 3 });
        true
    }

    pub(in crate::viewer::hud) fn press_scheme_track(&mut self, point: (u32, u32), index: usize) {
        let Some(track) = self.placed[index].as_ref() else {
            return;
        };
        let list = &mut self.sheet.schemes;
        let thumb = list.thumb(track.rect, track.scale);
        if thumb.contains(point) {
            list.drag = Some((point.1 as i32, list.top, track.rect.h));
        } else {
            self.move_schemes(if (point.1 as i32) < thumb.y { -5 } else { 5 });
        }
    }

    pub(in crate::viewer::hud) fn drag_scheme_thumb(&mut self, point: (u32, u32)) -> bool {
        let list = &self.sheet.schemes;
        let Some((y, initial, height)) = list.drag else {
            return false;
        };
        let lines =
            (point.1 as isize - y as isize) * (list.limit() + 1) as isize / height.max(1) as isize;
        self.move_schemes(initial as isize + lines - list.top as isize)
    }
}
