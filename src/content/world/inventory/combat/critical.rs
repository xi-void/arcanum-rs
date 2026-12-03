//! CE combat_random_hit_loc, combat_process_crit_miss and combat_process_crit_hit.
use super::{resolution::Weapon, *};
use crate::random::Random;

pub(super) const BONUS_50: u32 = 0x8;
const BONUS_100: u32 = 0x10;
const BONUS_200: u32 = 0x20;
const STUN: u32 = 0x40;
const KNOCKDOWN: u32 = 0x80;
pub(super) const KNOCKOUT: u32 = 0x100;
const BLIND: u32 = 0x200;
pub(super) const CRIPPLE_ARM: u32 = 0x400;
const LEG: u32 = 0x800;
const SCAR: u32 = 0x1000;
pub(super) const DROP_WEAPON: u32 = 0x2000;
pub(super) const DAMAGE_WEAPON: u32 = 0x4000;
pub(super) const DESTROY_WEAPON: u32 = 0x8000;
pub(super) const EXPLODE_WEAPON: u32 = 0x10000;
pub(super) const LOST_AMMO: u32 = 0x20000;
pub(super) const DESTROY_AMMO: u32 = 0x40000;
pub(super) const DROP_HELMET: u32 = 0x80000;
pub(super) const DAMAGE_ARMOR: u32 = 0x100000;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Location {
    Torso,
    Head,
    Arm,
    Leg,
}

impl Location {
    pub(super) fn roll(random: &mut Random) -> Self {
        match random.below(100) {
            0..70 => Self::Torso,
            70..85 => Self::Leg,
            85..95 => Self::Arm,
            _ => Self::Head,
        }
    }
    pub(super) fn armor(self) -> EquipmentSlot {
        match self {
            Self::Head => EquipmentSlot::Helmet,
            Self::Arm => EquipmentSlot::Gauntlet,
            Self::Leg => EquipmentSlot::Boots,
            Self::Torso => EquipmentSlot::Armor,
        }
    }
}

fn percent(random: &mut Random, chance: i32) -> bool {
    random.below(100) < chance.clamp(0, 100) as u64
}

#[derive(Default)]
pub(super) struct Effects {
    pub(super) flags: u32,
}

impl Effects {
    pub(super) fn bonus(&self) -> i64 {
        if self.flags & BONUS_200 != 0 {
            200
        } else if self.flags & BONUS_100 != 0 {
            100
        } else if self.flags & BONUS_50 != 0 {
            50
        } else {
            0
        }
    }

    fn miss(&mut self, random: &mut Random, w: &Weapon, chance: i32) {
        let chart = w.charts()[1];
        if chart != 5 && percent(random, chance.saturating_add(1)) {
            self.flags |= DESTROY_WEAPON;
        }
        if matches!(chart, 6..=8) && percent(random, chance.saturating_add(1)) {
            self.flags |= EXPLODE_WEAPON;
        }
        if w.ammo.is_some() {
            if percent(random, chance.saturating_add(1)) {
                self.flags |= DESTROY_AMMO;
            } else if percent(random, chance.saturating_add(11)) {
                self.flags |= LOST_AMMO;
            }
        }
    }
}

impl Session {
    pub(super) fn critical_effects(
        &mut self,
        attacker: &Target,
        target: &Target,
        weapon: &Weapon,
        location: Location,
        fumble: bool,
    ) -> Effects {
        let mut effects = Effects::default();
        let stats = attacker.stats.as_ref().unwrap();
        let chance = stats.critical_severity[0].saturating_add(weapon.severity[0]);
        if fumble {
            if !percent(&mut self.skill_random, 50) {
                return effects;
            }
            effects.miss(
                &mut self.skill_random,
                weapon,
                stats.critical_severity[1].saturating_add(weapon.severity[1]),
            );
        }
        let pc = target.subject == Subject::Player;
        let npc_attacks_pc = pc && attacker.subject != Subject::Player;
        let wearer = target.mobile();
        let helmet = self.worn(wearer, EquipmentSlot::Helmet).is_some();
        let armed = self.worn(wearer, EquipmentSlot::Weapon).is_some();
        let armored = self.worn(wearer, location.armor()).is_some();
        let crushing = weapon.charts()[0] == 1;
        let roll = |r: &mut Random, base| percent(r, chance.saturating_add(base));
        let victim = target.stats.as_ref().unwrap();
        let fails_save = |r: &mut Random, modifier| {
            let max = Character::racial_attribute_max(victim.race, 2);
            r.below(max as u64) as i32 + 1 > victim.attributes[2] + modifier
        };
        let r = &mut self.skill_random;
        // A severe fumble runs the hit chart once in crit_miss and again in combat_dmg.
        for _ in 0..(1 + usize::from(fumble)) {
            let flags = &mut effects.flags;
            if !npc_attacks_pc {
                *flags |= if roll(r, 10) {
                    BONUS_200
                } else if roll(r, 30) {
                    BONUS_100
                } else if roll(r, 60) {
                    BONUS_50
                } else {
                    0
                };
            }
            if target.critical_body != 2 && target.critter & 4 == 0 {
                let stun = 5
                    + 10 * i32::from(matches!(weapon.charts()[0], 1 | 3))
                    + 10 * i32::from(location == Location::Head && !helmet);
                if roll(r, stun) && fails_save(r, -5) {
                    *flags |= STUN;
                    if !pc
                        && target.critter & 0x04000000 == 0
                        && roll(r, stun - 1)
                        && fails_save(r, -5)
                    {
                        *flags |= KNOCKOUT;
                    }
                }
                match location {
                    Location::Arm
                        if !matches!(target.critical_body, 4 | 5)
                            && roll(r, 1)
                            && fails_save(r, -5) =>
                    {
                        *flags |= CRIPPLE_ARM
                    }
                    Location::Leg
                        if target.critical_body != 4 && roll(r, 1) && fails_save(r, -5) =>
                    {
                        *flags |= LEG
                    }
                    Location::Head if crushing && helmet && roll(r, 5) => *flags |= DROP_HELMET,
                    Location::Head
                        if !npc_attacks_pc && roll(r, i32::from(!helmet)) && fails_save(r, 0) =>
                    {
                        *flags |= BLIND
                    }
                    _ => {}
                }
                if pc && (!fumble || self.character.scars == 0) && roll(r, 5) {
                    *flags |= SCAR;
                }
            }
            if target.critical_body == 0
                && roll(
                    r,
                    5 + 5 * i32::from(crushing) + 10 * i32::from(location == Location::Leg),
                )
            {
                *flags |= KNOCKDOWN;
            }
            if armed && roll(r, 10) {
                *flags |= DAMAGE_WEAPON;
            }
            if armed && !npc_attacks_pc && roll(r, 10) {
                *flags |= DROP_WEAPON;
            }
            if armored && roll(r, 10) {
                *flags |= DAMAGE_ARMOR;
            }
            if *flags == 0 {
                *flags = BONUS_50;
            }
        }
        effects
    }

    pub(super) fn apply_injuries(
        &mut self,
        target: &mut Target,
        effects: &Effects,
        messages: &mut Vec<i32>,
    ) {
        let flags = effects.flags;
        if flags & SCAR != 0 && target.subject == Subject::Player {
            self.character.scars = self.character.scars.saturating_add(1);
            self.refresh_magick();
            messages.push(3);
        }
        let mut injuries = 0;
        if flags & BLIND != 0 && target.critter & 0x80 == 0 {
            injuries |= 0x80;
            messages.push(4);
        }
        if flags & CRIPPLE_ARM != 0 {
            if target.critter & 0x100 == 0 {
                injuries |= 0x100;
                messages.push(5);
            } else if target.critter & 0x200 == 0 && percent(&mut self.skill_random, 50) {
                injuries |= 0x200;
                messages.push(5);
            }
        }
        if flags & LEG != 0 && target.critter & 0x400 == 0 {
            injuries |= 0x400;
            messages.push(6);
        }
        if injuries != 0 {
            self.permanent_flags(
                &target.subject,
                crate::content::magick::Field::Critter,
                injuries,
                true,
            );
            target.critter |= injuries;
        }
        if flags & KNOCKOUT != 0 {
            let fatigue = target.stats.as_ref().unwrap().current_fatigue;
            if fatigue > 0 {
                let extra = 10 + self.skill_random.below(11) as i64;
                self.change_vitals(
                    target,
                    Channel::Fatigue,
                    (fatigue + extra).min(i32::MAX.into()) as i32,
                );
                messages.push(17);
            }
        }
    }
}
