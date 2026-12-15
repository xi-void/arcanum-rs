//! The PC's two acquisition-ordered lists (CE bless.c and curse.c).
use super::State;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AwardKind {
    Blessing,
    Curse,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Award {
    pub id: i32,
    pub second: u64,
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Award>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Ordered(Vec<Award>),
        Legacy(BTreeMap<String, u64>),
    }
    let awards = match Saved::deserialize(d)? {
        Saved::Ordered(list) => list,
        Saved::Legacy(map) => {
            let mut list = Vec::with_capacity(map.len());
            for (key, minute) in map {
                let id = key.parse().map_err(serde::de::Error::custom)?;
                list.push(Award {
                    id,
                    second: minute.saturating_mul(60),
                });
            }
            // Older saves retained only the minute. Break old ties by numeric ID.
            list.sort_by_key(|a| (a.second, a.id));
            list
        }
    };
    let mut ids = BTreeSet::new();
    if awards.iter().any(|a| !ids.insert(a.id)) {
        return Err(serde::de::Error::custom("duplicate blessing or curse ID"));
    }
    Ok(awards)
}

impl State {
    pub(super) fn set_award(&mut self, kind: AwardKind, id: i32, add: bool) {
        let list = match kind {
            AwardKind::Blessing => &mut self.blessings,
            AwardKind::Curse => &mut self.curses,
        };
        match (list.iter().position(|a| a.id == id), add) {
            (None, true) => {
                let second = if self.game_second / 60 == self.game_minute {
                    self.game_second
                } else {
                    self.game_minute.saturating_mul(60)
                };
                list.push(Award { id, second });
                self.award_notices.push((kind, id));
            }
            (Some(index), false) => {
                list.remove(index);
            }
            _ => return,
        }
        self.logbook_notice.notify();
    }

    pub fn logbook_awards(&self) -> impl Iterator<Item = (AwardKind, Award)> + '_ {
        let mut blessings = self.blessings.iter().peekable();
        let mut curses = self.curses.iter().peekable();
        std::iter::from_fn(move || {
            // logbook_ui tests the three-way datetime_compare for nonzero.
            // A curse takes precedence only when the two head timestamps tie.
            if let Some(bless) = blessings.peek()
                && curses
                    .peek()
                    .is_none_or(|curse| curse.second != bless.second)
            {
                return blessings.next().map(|&a| (AwardKind::Blessing, a));
            }
            curses.next().map(|&a| (AwardKind::Curse, a))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use AwardKind::{Blessing, Curse};

    #[test]
    fn logbook_preserves_acquisition_order_ties_removal_and_legacy_dates() {
        let mut s = State {
            game_minute: 3,
            game_second: 184,
            ..State::default()
        };
        s.set_award(Blessing, 67, true);
        s.set_award(Curse, 58, true);
        s.set_award(Blessing, 54, true);
        s.set_award(Blessing, 67, false);
        s.game_second += 1;
        s.set_award(Blessing, 67, true);
        let rows = |s: &State| {
            s.logbook_awards()
                .map(|(kind, a)| (kind, a.id, a.second))
                .collect::<Vec<_>>()
        };
        let saved = serde_json::to_value(&s).unwrap();
        let loaded: State = serde_json::from_value(saved.clone()).unwrap();
        assert_eq!(
            rows(&loaded),
            [(Curse, 58, 184), (Blessing, 54, 184), (Blessing, 67, 185)]
        );
        assert!(loaded.award_notices.is_empty());
        let mut legacy = saved;
        legacy["blessings"] = serde_json::json!({"66":3,"67":1,"54":3});
        legacy["curses"] = serde_json::json!({"58":0});
        assert_eq!(
            rows(&serde_json::from_value(legacy).unwrap()),
            [
                (Blessing, 67, 60),
                (Blessing, 54, 180),
                (Blessing, 66, 180),
                (Curse, 58, 0)
            ]
        );
    }
}
