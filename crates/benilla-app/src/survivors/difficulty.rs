//! Difficulty gates and combat multipliers. A missing record differs from a Normal
//! clear (record 0). Cleared heroic ranks travel to every unlocked region.
use super::{
    gear::loot_table::{self, ZONES},
    i18n::Locale,
    menu::{DifficultyPick, LobbyDifficulty},
    profile::AccountSave,
    zones, Run, Selection,
};
use bevy::prelude::*;

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Difficulty(u8);
const KEYS: [&str; 7] = [
    "normal", "heroic_1", "heroic_2", "heroic_3", "heroic_4", "heroic_5", "turbo",
];
const EN: [&str; 7] = [
    "Normal",
    "Heroic I",
    "Heroic II",
    "Heroic III",
    "Heroic IV",
    "Heroic V",
    "Turbo",
];
const ZH: [&str; 7] = [
    "普通",
    "英雄 I",
    "英雄 II",
    "英雄 III",
    "英雄 IV",
    "英雄 V",
    "超速模式",
];
impl Difficulty {
    pub fn all() -> impl Iterator<Item = Self> {
        (0..=6).map(Self)
    }
    pub fn from_key(key: &str) -> Self {
        Self::all().find(|d| d.key() == key).unwrap_or_default()
    }
    pub fn key(self) -> &'static str {
        KEYS[self.0 as usize]
    }
    pub fn label(self, l: Locale) -> &'static str {
        l.text(EN[self.0 as usize], ZH[self.0 as usize])
    }
    pub fn description(self, l: Locale) -> &'static str {
        let rules = self.rules(0);
        if self.speed() > 1. {
            l.text(
                "Heroic V at 1.5x speed   ·   Clear Heroic V in Naxxramas",
                "英雄 V 战斗加速至 1.5 倍   ·   通关纳克萨玛斯英雄 V 解锁",
            )
        } else if rules.explosive {
            l.text(
                "Bolstering, Explosive, multi-hit casts and elite guards",
                "激励、易爆、多段技能与精英护卫",
            )
        } else if rules.bolstering {
            l.text(
                "Bolstering, larger attacks and 25% shorter cooldowns",
                "激励、范围扩大、首领技能冷却缩短 25%",
            )
        } else if rules.advanced {
            l.text(
                "Two signature attacks per boss. Final boss enrages at 50% HP.",
                "各首领交替使用两项机制，关底首领半血狂暴",
            )
        } else {
            l.text(
                "All bosses enrage at 35% HP, the final boss at 40% with two attacks.",
                "过程首领 35% 血狂暴，关底双技能首领 40% 血狂暴",
            )
        }
    }
    pub fn multipliers(self, l: Locale) -> String {
        let rules = self.rules(0);
        let (hp, damage, marks, loot) = (rules.hp, rules.damage, self.marks(), self.drops());
        if l.zh() {
            format!("生命 ×{hp:.2}     伤害 ×{damage:.2}     印记 ×{marks:.2}     掉落与天赋经验 ×{loot:.1}")
        } else {
            format!("HP ×{hp:.2}     Damage ×{damage:.2}     Marks ×{marks:.2}     Loot & talent XP ×{loot:.1}")
        }
    }

    pub fn rank(self) -> u8 {
        self.0.min(5)
    }
    pub fn speed(self) -> f32 {
        if self.0 == 6 {
            1.5
        } else {
            1.
        }
    }
    /// A maximum also represents every lower badge. A shared unlock is
    /// permission to enter, not a local clear or a free gear upgrade.
    pub fn cleared(self, a: &AccountSave, z: usize) -> bool {
        self.0 <= 5
            && a.max_heroic_by_zone
                .get(ZONES[z].key)
                .is_some_and(|&n| n >= self.0)
    }
    pub fn playable(self, a: &AccountSave, z: usize) -> bool {
        zones::unlocked(a, z)
            && match self.0 {
                0 => true,
                6 => a
                    .max_heroic_by_zone
                    .get("naxxramas")
                    .is_some_and(|v| *v >= 5),
                k => Self(k - 1).cleared(a, z) || zones::highest_heroic(a) >= k,
            }
    }
    pub fn row(self, a: &AccountSave, z: usize) -> LobbyDifficulty {
        LobbyDifficulty {
            key: self.key().into(),
            en: self.label(Locale::En).into(),
            zh: self.label(Locale::Zh).into(),
            unlocked: self.playable(a, z),
            cleared: self.cleared(a, z),
        }
    }
    pub fn marks(self) -> f32 {
        [1., 1.25, 1.50, 1.80, 2.15, 2.5][self.rank() as usize]
    }
    pub fn drops(self) -> f32 {
        loot_table::multiplier(self.key())
    }
    pub fn rules(self, floor: u32) -> Rules {
        let rank = self.rank() as usize;
        let pressure = rank == 5 || floor >= 3;
        let quick = rank >= 3 || floor > 0;
        let floor_f = floor as f32;
        Rules {
            // Limit the exponent only far beyond the last representable health pool.
            hp: [1., 1.79, 1.97, 2.18, 2.44, 2.72][rank] * 1.35_f32.powi(floor.min(175) as i32),
            damage: [1., 1.65, 1.76, 1.89, 2.02, 2.16][rank] * (1. + 0.22 * floor_f),
            speed: 1. + (floor_f * 0.04).min(0.60),
            advanced: rank > 0 || floor > 0,
            frenzy: if floor > 0 {
                0.70
            } else if rank > 0 {
                0.50
            } else {
                0.40
            },
            cd: if floor >= 5 {
                0.56
            } else if quick {
                0.75
            } else {
                1.
            },
            area: if quick { 1.22 } else { 1. },
            bolstering: quick,
            explosive: if floor > 0 { floor >= 3 } else { rank == 5 },
            pressure,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Rules {
    pub hp: f32,
    pub damage: f32,
    pub speed: f32,
    pub advanced: bool,
    pub frenzy: f32,
    pub cd: f32,
    pub area: f32,
    pub bolstering: bool,
    pub explosive: bool,
    pub pressure: bool,
}

pub(super) fn setup(
    mut r: ResMut<Run>,
    mut a: ResMut<AccountSave>,
    pick: Res<DifficultyPick>,
    sel: Res<Selection>,
    mut time: ResMut<Time<Virtual>>,
) {
    r.avatar = Some(Box::new(super::resume::Avatar::new(&a)));
    if r.training {
        r.difficulty = Difficulty::default();
        time.set_relative_speed(1.);
        return;
    }
    let z = zones::progress_zone(sel.map).unwrap_or_default();
    let d = Difficulty::from_key(&pick.0);
    let d = if r.daily.is_none() && d.playable(&a, z) {
        d
    } else {
        Difficulty::default()
    };
    r.journey.zone = z;
    r.difficulty = d;
    if zones::hall(sel.map) && zones::hall_open(&a, sel.map) {
        r.journey.hall = Some(sel.map);
        r.journey.cleared = true;
        super::endgame::next_floor(&mut r, &mut a);
    }
    time.set_relative_speed(d.speed());
    for k in ["gear_drop", "talent_xp"] {
        r.bonuses.nums.insert(k.into(), d.drops());
    }
}
pub(super) fn reset_speed(mut time: ResMut<Time<Virtual>>) {
    time.set_relative_speed(1.);
}
