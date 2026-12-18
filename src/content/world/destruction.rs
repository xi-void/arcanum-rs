//! Persistent structural damage is keyed by the original map record or mobile GUID.
//! CE object_bust leaves ordinary busted scenery in place and removes doors and containers.
use super::*;
use crate::sector::objects::{OriginalId, StructureFields};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ObjectId {
    Record((u64, usize)),
    Container(OriginalId),
}
impl ObjectId {
    pub(super) fn script_owner(self, map: &str) -> String {
        match self {
            Self::Container(id) => id.key(),
            Self::Record(_) => format!("{map}/{}", self.label()),
        }
    }

    pub(super) fn label(self) -> String {
        match self {
            Self::Record((sector, record)) => format!("{sector}:{record}"),
            Self::Container(id) => id.key(),
        }
    }
}

#[derive(Default, Copy, Clone, Serialize, Deserialize)]
pub(super) struct Damage {
    pub damage: i32,
    pub busted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub respawn: Option<u64>,
}

#[derive(Clone)]
pub(super) struct Structure {
    pub id: ObjectId,
    pub category: u32,
    pub closed_edge: Option<u8>,
    pub proto: u32,
    pub flags: u32,
    pub subtype: u32,
    pub notify: i32,
    pub material: Option<u32>,
    pub fields: StructureFields,
    pub tile: (u32, u32),
    pub scenery_script: Option<(u32, i32, crate::content::script::Local)>,
    pub ruin: Option<Result<Arc<LoadedFrame>, String>>,
}

impl Structure {
    pub(super) fn switched_off(&self, states: &DoorStates) -> bool {
        matches!(self.id, ObjectId::Record(record) if states.switched_off.contains(&record))
    }

    pub(super) fn script_object(&self, map: &str) -> Option<crate::content::script::SceneryObject> {
        let (authored_art, script, local) = self.scenery_script?;
        let ObjectId::Record(record) = self.id else {
            return None;
        };
        Some(crate::content::script::SceneryObject {
            map: map.to_owned(),
            record,
            tile: self.tile,
            authored_art,
            on_use: (script, local),
        })
    }

    pub(super) fn marks_townmap(&self) -> bool {
        self.category == 3 && self.subtype & 8 != 0
    }

    pub(super) fn removed_on_bust(&self) -> bool {
        match self.category {
            1 => self.ruin.is_none(),
            2 => true,
            3 => self.subtype & 2 != 0,
            _ => false,
        }
    }
    pub(super) fn maximum(&self) -> i32 {
        self.fields.hp[0]
            .unwrap_or(0)
            .saturating_add(self.fields.hp[1].unwrap_or(0))
    }
    pub(super) fn state(&self, states: &interaction::DoorStates) -> Damage {
        states.structures.get(&self.id).copied().unwrap_or(Damage {
            damage: self.fields.hp[2].unwrap_or(0),
            ..Damage::default()
        })
    }
    pub(super) fn effective_flags(&self, cache: &SectorCache) -> u32 {
        use super::super::scenery::{NOCTURNAL, OFF};
        if self.switched_off(&cache.door_states) {
            self.flags | OFF
        } else if self.category == 3 && self.subtype & NOCTURNAL != 0 {
            let active =
                lighting::nocturnal_active(cache.hour, cache.outdoor_at(self.tile) == Some(true))
                    && self.state(&cache.door_states).respawn.is_none();
            if active {
                self.flags & !OFF
            } else {
                self.flags | OFF
            }
        } else {
            self.flags
        }
    }

    pub(super) fn eligible(&self, cache: &SectorCache) -> bool {
        self.effective_flags(cache) & 0x00c00303 == 0 && !self.state(&cache.door_states).busted
    }
    pub(super) fn attackable(&self, cache: &SectorCache) -> bool {
        let busted_flag = if self.category == 3 { 2 } else { 0x80 };
        self.eligible(cache)
            && self.flags & 0x800 == 0
            && self.subtype & busted_flag == 0
            && self.maximum() > self.state(&cache.door_states).damage
    }
    pub(super) fn reduction(&self) -> i32 {
        if matches!(self.category, 1 | 2) {
            match self.material {
                Some(0 | 1 | 5 | 11) => 10,
                Some(2) => 5,
                _ => 0,
            }
        } else {
            0
        }
    }
    pub(super) fn report(&self, cache: &SectorCache) -> serde_json::Value {
        let state = self.state(&cache.door_states);
        serde_json::json!({"id":self.id.label(),"maximum_hp":self.maximum(),"damage":state.damage,
            "hp":self.maximum().saturating_sub(state.damage).max(0),"busted":state.busted,"respawn":state.respawn,
            "eligible":self.eligible(cache),"attackable":self.attackable(cache),"material":self.material,"armor_class":self.fields.armor_class,
            "resistances":self.fields.resistance,"material_reduction":self.reduction(),"callbacks":self.fields.scripts.map(|a|a.map(|s|s.0)),
            "description_id":self.fields.description,"marks_townmap":self.marks_townmap(),
            "examine_script":self.fields.examine.map(|(id,_)|id).filter(|id|*id>0),
            "destroyed_art":self.fields.destroyed_art,"art_error":self.ruin.as_ref().and_then(|r|r.as_ref().err())})
    }
}

pub(super) fn prepare(
    room: &super::super::scenery::Room,
    sector: u64,
    vfs: &mut Vfs,
    frames: &mut FrameCache,
) -> BTreeMap<WorldOrder, Structure> {
    let mut result = BTreeMap::new();
    let mut names = None;
    for s in &room.scenery {
        let fields = s.structure;
        let ruin = fields
            .destroyed_art
            .filter(|&raw| {
                s.appearance.flags & 0x00400000 == 0 && raw != u32::MAX && raw != s.record.art_id
            })
            .map(|raw| {
                let mut load = || -> Result<_, Box<dyn std::error::Error>> {
                    let art = super::super::scenery::SceneryArt::decode(raw)?;
                    if names.is_none() {
                        names = Some(super::super::load_mes(vfs, "art/scenery/scenery.mes")?);
                    }
                    let path = art.resource_path(&names.as_ref().unwrap().mes)?;
                    frames.load_rotated(
                        vfs,
                        &path,
                        usize::from(art.frame),
                        art.palette,
                        false,
                        art.rotation,
                    )
                };
                load().map_err(|e| e.to_string())
            });
        result.insert(
            (true, s.order()),
            Structure {
                id: ObjectId::Record((sector, s.record.index)),
                category: 3,
                closed_edge: None,
                proto: s.record.prototype.0,
                flags: s.appearance.flags,
                subtype: s.appearance.scenery_flags,
                // ai_notify_portal_container_guards checks the guard class
                // for scenery, with no designated NPC name.
                notify: -1,
                fields,
                material: s.material,
                tile: s.tile,
                scenery_script: Some((s.record.art_id, s.use_script, s.use_local)),
                ruin,
            },
        );
    }
    let mut portal_names = None;
    for p in &room.portals {
        let ruin = (p.art.kind == super::super::portal::Kind::Window).then(|| {
            let mut load = || -> Result<_, Box<dyn std::error::Error>> {
                if portal_names.is_none() {
                    portal_names = Some(super::super::load_mes(vfs, "art/portal/portal.mes")?);
                }
                let art = super::super::portal::PortalArt {
                    damaged: true,
                    frame: 0,
                    ..p.art
                };
                let path = art.resource_path(&portal_names.as_ref().unwrap().mes)?;
                frames.load(vfs, &path, 0, art.palette, art.mirror_x)
            };
            load().map_err(|e| e.to_string())
        });
        result.insert(
            (true, p.order()),
            Structure {
                id: ObjectId::Record((sector, p.record.index)),
                category: 1,
                closed_edge: (p.art.frame == 0 && !p.art.damaged).then_some(p.art.rotation | 1),
                proto: p.record.prototype.0,
                flags: p.appearance.flags,
                subtype: p.appearance.portal_flags,
                notify: p.notify,
                fields: p.structure,
                material: p.material,
                tile: p.placement.tile,
                scenery_script: None,
                ruin,
            },
        );
    }
    result
}

impl SectorCache {
    pub(super) fn structure(&self, key: WorldOrder) -> Option<&Structure> {
        self.entries
            .get(&tile_sector_id((key.1.2, key.1.1)))?
            .0
            .structures
            .get(&key)
    }
    pub(super) fn project_structures(&mut self) {
        let changed_art = self
            .inventory_context
            .as_ref()
            .and_then(|(map, _)| self.inventory.scenery_art.get(map));
        if self.door_states.structures.is_empty()
            && self.door_states.switched_off.is_empty()
            && changed_art.is_none_or(BTreeMap::is_empty)
        {
            return;
        }
        let entries = &self.entries;
        self.ordered.retain_mut(|r| {
            let Some(s) = entries
                .get(&tile_sector_id((r.key.1.2, r.key.1.1)))
                .and_then(|e| e.0.structures.get(&r.key))
            else {
                return true;
            };
            if s.switched_off(&self.door_states) {
                return false;
            }
            let state = s.state(&self.door_states);
            if !state.busted {
                if let ObjectId::Record(record) = s.id
                    && let Some((_, frame)) = changed_art.and_then(|m| m.get(&record))
                {
                    r.frame = frame.clone();
                    r.animation = None;
                    r.bounds = r.frame_bounds(frame);
                }
                return true;
            }
            if s.category == 2 && s.flags & 0x400 == 0 {
                self.door_states.vacated.entry(s.tile).or_default().mobiles += 1;
            }
            if let Some(edge) = s.closed_edge {
                self.door_states
                    .vacated
                    .entry(s.tile)
                    .or_default()
                    .edges
                    .push(edge);
            }
            if s.removed_on_bust() || state.respawn.is_some() {
                if s.category == 3 && s.flags & 0x400 == 0 {
                    self.door_states.vacated.entry(s.tile).or_default().scenery += 1;
                }
                return false;
            }
            if let Some(Ok(frame)) = &s.ruin {
                r.frame = frame.clone();
                r.animation = None;
                r.bounds = r.frame_bounds(frame);
            }
            true
        });
    }
}
