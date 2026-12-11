//! Module reputation rules and the PC's acquisition-ordered logbook.
use super::{Error, load_mes};
use crate::{
    mes::Mes,
    sector::objects::{FieldValue, Instance, PrototypeDefaults},
    vfs::{self, Vfs},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SavedAward")]
pub(super) struct Award {
    pub id: i32,
    pub minute: Option<u64>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SavedAward {
    Legacy(i32),
    Timed { id: i32, minute: Option<u64> },
}

impl From<SavedAward> for Award {
    fn from(value: SavedAward) -> Self {
        match value {
            SavedAward::Legacy(id) => Self { id, minute: None },
            SavedAward::Timed { id, minute } => Self { id, minute },
        }
    }
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub(super) struct Audience {
    origin: i32,
    faction: i32,
}

impl Audience {
    pub(super) fn with_faction(mut self, faction: Option<&i32>) -> Self {
        if let Some(faction) = faction {
            self.faction = *faction;
        }
        self
    }

    pub fn npc(obj: &Instance<'_>, defaults: &PrototypeDefaults) -> Self {
        let field = |key, fallback| {
            obj.field(key)
                .and_then(FieldValue::scalar)
                .map_or(fallback, |n| n as i32)
        };
        Self {
            origin: field(139, defaults.origin),
            faction: field(140, defaults.faction),
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Definition {
    factions: [i32; 3],
    effects: Vec<[i32; 3]>,
}

impl Definition {
    fn parse(row: &str) -> Option<Self> {
        fn triple(s: &str) -> Option<[i32; 3]> {
            let mut fields = s.split_ascii_whitespace();
            let mut values = [0; 3];
            for value in &mut values {
                *value = fields.next()?.parse().ok()?;
            }
            fields.next().is_none().then_some(values)
        }
        let mut parts = row.split(',');
        Some(Self {
            factions: triple(parts.next()?)?,
            effects: parts.take(5).map(triple).collect::<Option<_>>()?,
        })
    }

    fn adjustments(&self, npc: Audience) -> impl Iterator<Item = i32> + '_ {
        self.effects
            .iter()
            .filter_map(move |&[adj, origin, faction]| {
                ((origin == 0 || origin == npc.origin) && (faction == 0 || faction == npc.faction))
                    .then_some(adj)
            })
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Registry {
    definitions: BTreeMap<i32, Definition>,
    descriptions: Option<Mes>,
}

impl Registry {
    pub fn load(
        vfs: &mut Vfs,
        sources: &mut BTreeMap<String, String>,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut optional = |path: &str| match load_mes(vfs, path) {
            Ok(table) => {
                sources.insert(path.to_owned(), table.source.to_string());
                Ok(Some(table.mes))
            }
            Err(Error::Resource {
                error: vfs::Error::NotFound(_),
                ..
            }) => Ok(None),
            Err(e) => Err(e),
        };
        let mut definitions = BTreeMap::new();
        if let Some(table) = optional("rules/gamerep.mes")? {
            for (id, row) in table.entries().filter(|(id, _)| (1000..2000).contains(id)) {
                let rule = Definition::parse(row).ok_or_else(|| {
                    format!("Invalid faction or effect triple in rules/gamerep.mes entry {id}")
                })?;
                definitions.insert(id, rule);
            }
        }
        Ok(Self {
            definitions,
            descriptions: optional("mes/gamereplog.mes")?,
        })
    }

    pub fn description(&self, id: i32) -> Option<&str> {
        self.descriptions.as_ref()?.get(id)
    }

    pub fn adjustment(&self, id: i32, npc: Audience) -> i32 {
        self.definitions
            .get(&id)
            .map_or(0, |rule| rule.adjustments(npc).fold(0, i32::saturating_add))
    }

    pub fn total(&self, awards: &[Award], npc: Audience) -> i32 {
        awards
            .iter()
            .map(|award| self.adjustment(award.id, npc))
            .fold(0, i32::saturating_add)
    }

    pub fn same_faction(&self, awards: &[Award], npc: Audience) -> bool {
        npc.faction != 0
            && awards.iter().any(|award| {
                self.definitions
                    .get(&award.id)
                    .is_some_and(|rule| rule.factions.contains(&npc.faction))
            })
    }

    pub fn greeting_ids(&self, awards: &[Award], npc: Audience, reaction: i32) -> Vec<i32> {
        awards
            .iter()
            .filter_map(|award| {
                self.definitions
                    .get(&award.id)?
                    .adjustments(npc)
                    .any(|adj| adj < 0 && reaction <= 40 || adj > 0 && reaction > 60)
                    .then_some(award.id)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reputation_effects_match_both_filters_and_factions_independently() {
        let registry = Registry {
            definitions: BTreeMap::from([
                (1010, Definition::parse("7 0 0, +10 0 0, -25 4 14").unwrap()),
                (1011, Definition::parse("0 0 0, -8 0 14").unwrap()),
            ]),
            ..Registry::default()
        };
        let held = [1010, 1011].map(|id| Award {
            id,
            minute: Some(5),
        });
        let both = Audience {
            origin: 4,
            faction: 14,
        };
        assert_eq!(registry.total(&held, both), -23);
        assert_eq!(registry.total(&held, Audience { origin: 1, ..both }), 2);
        assert_eq!(registry.total(&held, Audience { faction: 7, ..both }), 10);
        assert!(!registry.same_faction(&held, both));
        assert!(registry.same_faction(&held, Audience { faction: 7, ..both }));
        assert!(!registry.same_faction(&held, Audience::default()));
        assert_eq!(registry.greeting_ids(&held, both, 40), [1010, 1011]);
        assert_eq!(registry.greeting_ids(&held, both, 61), [1010]);
        assert!(registry.greeting_ids(&held, both, 60).is_empty());
        assert!(Definition::parse("1 0, -50 4 0").is_none());
    }
}
