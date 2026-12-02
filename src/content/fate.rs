//! CE fate.c stores the eleven deferred choices independently on the PC.
use super::character::Character;

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
#[repr(u8)]
pub enum Fate {
    FullHeal,
    GoodReaction,
    CriticalHit,
    CriticalMiss,
    SaveAgainstMagick,
    MaximumSpell,
    Gambling,
    Heal,
    PickPocket,
    Repair,
    PickLocks,
    DisarmTraps,
}

impl Fate {
    pub const ALL: [Self; 12] = [
        Self::FullHeal,
        Self::GoodReaction,
        Self::CriticalHit,
        Self::CriticalMiss,
        Self::SaveAgainstMagick,
        Self::MaximumSpell,
        Self::Gambling,
        Self::Heal,
        Self::PickPocket,
        Self::Repair,
        Self::PickLocks,
        Self::DisarmTraps,
    ];

    fn mask(self) -> u16 {
        (1 << self as u8) >> 1
    }

    pub fn active(self, flags: u16) -> bool {
        flags & self.mask() != 0
    }
}

impl Character {
    pub(crate) fn resolve_fate(&mut self, fate: Fate) -> bool {
        let active = fate.active(self.fate_flags);
        self.fate_flags &= !fate.mask();
        active
    }

    pub(crate) fn set_fate(&mut self, fate: Fate, enable: bool) -> Result<(), &'static str> {
        if !enable {
            if !self.resolve_fate(fate) {
                return Err("Fate is not active");
            }
            self.base[20] = (self.base[20] + 1).min(100);
        } else {
            if fate.active(self.fate_flags) {
                return Err("Fate is already active");
            }
            if self.base[20] <= 0 {
                return Err("No Fate Points available");
            }
            self.base[20] -= 1;
            self.fate_flags |= fate.mask();
            if fate == Fate::FullHeal {
                self.health_damage = 0;
                self.base[24] = 0;
                self.poison_timer = None;
                self.fatigue_damage = 0;
                self.recover_at = None;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fate_reservations_refunds_resolution_and_legacy_save() {
        let mut pc = Character::default();
        let mut legacy = serde_json::to_value(&pc).unwrap();
        legacy.as_object_mut().unwrap().remove("fate_flags");
        pc = serde_json::from_value(legacy).unwrap();
        assert_eq!(pc.fate_flags, 0);
        assert!(pc.set_fate(Fate::FullHeal, true).is_err());
        pc.base[20] = 11;
        for fate in &Fate::ALL[1..] {
            assert!(pc.set_fate(*fate, false).is_err());
            pc.set_fate(*fate, true).unwrap();
            assert!(pc.set_fate(*fate, true).is_err());
        }
        assert_eq!((pc.base[20], pc.fate_flags), (0, 0x7ff));
        let mut pc: Character = serde_json::from_slice(&serde_json::to_vec(&pc).unwrap()).unwrap();
        for (i, &fate) in Fate::ALL[1..].iter().enumerate() {
            assert!(fate.active(pc.fate_flags));
            if i % 2 == 0 {
                pc.set_fate(fate, false).unwrap();
            } else {
                assert!(pc.resolve_fate(fate));
            }
            assert!(!pc.resolve_fate(fate));
            assert!(pc.set_fate(fate, false).is_err());
        }
        assert_eq!((pc.base[20], pc.fate_flags), (6, 0));
        pc.health_damage = 3;
        pc.fatigue_damage = 10;
        pc.recover_at = Some(89);
        pc.base[24] = 12;
        pc.set_fate(Fate::FullHeal, true).unwrap();
        assert_eq!(
            (
                pc.health_damage,
                pc.fatigue_damage,
                pc.base[24],
                pc.recover_at
            ),
            (0, 0, 0, None)
        );
        assert_eq!(pc.base[20], 5);
        assert!(pc.set_fate(Fate::FullHeal, false).is_err());
    }
}
