//! The first five spells define a play style. The last three are flexible picks.
//! Entry zero is always an attack so every specialty can earn its first level.
use super::talents::Spec::{self, *};
use super::{
    data::{AbilityDef, Kind},
    Rng,
};

pub(super) fn branches(class: u8) -> [Spec; 3] {
    match class {
        8 => [Arcane, Fire, Frost],
        1 => [Arms, Fury, Guard],
        2 => [Light, Bulwark, Retribution],
        3 => [Beast, Marksman, Survival],
        4 => [Assassin, Combat, Subtlety],
        5 => [Discipline, Holy, Shadow],
        7 => [Elemental, Enhance, Tides],
        9 => [Affliction, Demon, Destruction],
        11 => [Balance, Feral, Life],
        _ => [Arms, Fury, Guard],
    }
}

pub(super) fn main_spec(class: u8, start: &str, points: &[u8; 27]) -> Spec {
    let group = branches(class);
    let mut best = group
        .into_iter()
        .find(|&s| pool(s)[0] == start)
        .unwrap_or(group[0]);
    for branch in group {
        if points[branch as usize] > points[best as usize] {
            best = branch;
        }
    }
    best
}

#[rustfmt::skip]
pub(super) fn pool(spec:Spec)->&'static [&'static str;8] {
    match spec {
        Arcane => &["arcane_missiles","arcane_explosion","polymorph","frost_nova","fire_blast","ice_barrier","fireball","frostbolt"],
        Fire => &["fireball","flamestrike","fire_blast","blast_wave","pyroblast","arcane_explosion","arcane_missiles","frost_nova"],
        Frost => &["frostbolt","frost_nova","blizzard","cone_of_cold","ice_barrier","arcane_missiles","arcane_explosion","polymorph"],
        Arms => &["mortal_strike","rend","execute","whirlwind","cleave","battle_shout","thunder_clap","shield_slam"],
        Fury => &["cleave","whirlwind","bloodthirst","execute","battle_shout","bloodrage","mortal_strike","thunder_clap"],
        Guard => &["shield_slam","thunder_clap","demoralizing_shout","bloodrage","cleave","whirlwind","battle_shout","bloodthirst"],
        Light => &["holy_shock","exorcism","holy_wrath","holy_light","redemption","consecration","judgement","divine_shield"],
        Bulwark => &["consecration","hammer_of_justice","holy_shield","divine_shield","holy_wrath","holy_shock","judgement","hammer_of_wrath"],
        Retribution => &["judgement","exorcism","hammer_of_wrath","redemption","consecration","holy_shock","hammer_of_justice","holy_wrath"],
        Beast => &["auto_shot","multi_shot","kill_command","arcane_shot","serpent_sting","hunters_mark","concussive_shot","volley"],
        Marksman => &["aimed_shot","auto_shot","multi_shot","arcane_shot","hunters_mark","volley","serpent_sting","concussive_shot"],
        Survival => &["frost_trap","immolation_trap","serpent_sting","concussive_shot","auto_shot","multi_shot","hunters_mark","volley"],
        Assassin => &["eviscerate","rupture","seal_fate","backstab","sinister_strike","blade_flurry","slice_and_dice","kidney_shot"],
        Combat => &["sinister_strike","blade_flurry","adrenaline_rush","slice_and_dice","eviscerate","ghostly_strike","backstab","gouge"],
        Subtlety => &["backstab","gouge","kidney_shot","ghostly_strike","eviscerate","sinister_strike","rupture","seal_fate"],
        Discipline => &["smite","power_word_shield","psychic_scream","lightwell","devouring_plague","holy_fire","mind_blast","holy_nova"],
        Holy => &["smite","holy_fire","holy_nova","renew","lightwell","power_word_shield","mind_blast","shadow_word_pain"],
        Shadow => &["shadow_word_pain","mind_blast","mind_flay","devouring_plague","psychic_scream","power_word_shield","smite","holy_nova"],
        Elemental => &["lightning_bolt","chain_lightning","flame_shock","fire_nova_totem","earth_shock","frost_shock","magma_totem","searing_totem"],
        Enhance => &["rockbiter_weapon","stormstrike","earth_shock","frost_shock","lightning_shield","fire_nova_totem","flame_shock","healing_wave"],
        Tides => &["searing_totem","magma_totem","healing_wave","fire_nova_totem","lightning_shield","lightning_bolt","chain_lightning","flame_shock"],
        Affliction => &["corruption","curse_of_agony","death_coil","drain_life","shadow_bolt","fear","immolate","rain_of_fire"],
        Demon => &["shadow_bolt","demonic_empowerment","hellfire","death_coil","drain_life","fear","corruption","immolate"],
        Destruction => &["immolate","rain_of_fire","searing_pain","soul_fire","hellfire","shadow_bolt","death_coil","corruption"],
        Balance => &["wrath","moonfire","starfire","hurricane","insect_swarm","faerie_fire","entangling_roots","rejuvenation"],
        Feral => &["shred","swipe","faerie_fire","thorns","entangling_roots","rejuvenation","moonfire","hurricane"],
        Life => &["wrath","moonfire","insect_swarm","rejuvenation","regrowth","entangling_roots","thorns","hurricane"],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(super) enum Rarity {
    #[default]
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
}

impl Rarity {
    pub fn factor(self) -> f32 {
        [1., 1.15, 1.30, 1.50, 1.80][self as usize]
    }
}

/// Percent points except for targets. Integer rolls have identical values
/// on the card, in the checkpoint and when a skill is actually cast.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct Affixes {
    pub power: u16,
    pub targets: u16,
    pub haste: u16,
    pub area: u16,
    pub crit: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stat {
    Power,
    Targets,
    Haste,
    Area,
    Crit,
}

impl Affixes {
    pub fn entries(self) -> impl Iterator<Item = (Stat, u16)> {
        use Stat::*;
        [
            (Power, self.power),
            (Targets, self.targets),
            (Haste, self.haste),
            (Area, self.area),
            (Crit, self.crit),
        ]
        .into_iter()
        .filter(|&(_, n)| n > 0)
    }
    pub fn plus(self, other: Self) -> Self {
        Self {
            power: self.power + other.power,
            targets: self.targets + other.targets,
            haste: self.haste + other.haste,
            area: self.area + other.area,
            crit: self.crit + other.crit,
        }
    }
    pub fn valid(self, rank: u8) -> bool {
        let n = u16::from(rank);
        self.power <= n * 26
            && self.targets <= n * 2
            && self.haste <= n * 11
            && self.area <= n * 20
            && self.crit <= n * 9
    }
    pub fn percent(n: u16) -> f32 {
        f32::from(n) * 0.01
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Roll {
    pub grade: Rarity,
    pub affixes: Affixes,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Luck {
    pub time: f32,
    pub danger: f32,
    pub bonus: f32,
    pub chest: bool,
}

impl Luck {
    pub fn total(self) -> f32 {
        self.time + self.danger + self.bonus
    }

    /// Choose only effects this cast actually consumes. Support spells can
    /// roll a critical heal/absorb/extension, never extra enemies or area.
    pub fn affixes(self, def: &AbilityDef, grade: Rarity, rng: &mut Rng) -> Affixes {
        use Rarity::*;
        use Stat::*;
        let luck = self.total().clamp(0., 2.);
        let (count, tier) = match grade {
            Common => (1, 0),
            Uncommon if rng.f32() < 0.30 + 0.30 * luck => (2, 1),
            Uncommon => (1, 1),
            Rare => (2, 2),
            Epic => (2 + usize::from(rng.f32() < 0.40 + 0.25 * luck), 3),
            Legendary => (3, 4),
        };
        let mut eligible = vec![Power, Haste, Crit];
        if matches!(
            def.kind,
            Kind::Bolt | Kind::Melee | Kind::Strike | Kind::Chain | Kind::Dot | Kind::Orbit
        ) {
            eligible.push(Targets);
        }
        if def.radius > 0. && !matches!(def.kind, Kind::Melee | Kind::Dot) {
            eligible.push(Area);
        }
        let mut result = Affixes::default();
        for _ in 0..count {
            let stat = eligible.swap_remove(rng.index(eligible.len()));
            let high = rng.f32() < 0.15 + 0.30 * luck;
            let premium = u16::from(high || grade == Legendary);
            match stat {
                Power => result.power = [5, 8, 12, 17, 24][tier] + 2 * premium,
                Haste => result.haste = [2, 3, 5, 7, 10][tier] + premium,
                Crit => result.crit = [2, 3, 4, 6, 8][tier] + premium,
                Area => result.area = [4, 6, 9, 13, 18][tier] + 2 * premium,
                Targets => result.targets = 1 + u16::from(tier >= 3 && (tier == 4 || premium == 1)),
            }
        }
        result
    }
    pub fn new(elapsed: f32, rank: u8, floor: u32, bonus: f32, chest: bool) -> Self {
        Self {
            time: (elapsed / 120.).floor().clamp(0., 5.) * 0.05,
            danger: f32::from(rank) * 0.04 + (floor as f32 * 0.025).min(0.5),
            bonus,
            chest,
        }
    }

    // Count individual fresh cards. A retained card never consumes another roll.
    pub fn draw(self, failures: &mut u8, sample: f32) -> Rarity {
        use Rarity::*;
        let luck = 1. + self.total();
        let high = (0.06 * luck * (1. + f32::from(*failures) * 0.18)).min(0.3)
            * if self.chest { 3. } else { 1. };
        let tier = if sample < high * 0.2 {
            Legendary
        } else if sample < high || *failures >= 5 {
            Epic
        } else if sample < high + 0.16 * luck {
            Rare
        } else if sample < high + 0.16 * luck + 0.31 {
            Uncommon
        } else {
            Common
        };
        *failures = if tier >= Rare { 0 } else { *failures + 1 };
        tier
    }
}

pub(super) fn price(paid: u8) -> u64 {
    100 << paid.min(2)
}

#[cfg(test)]
mod tests {
    use super::super::{
        data, difficulty::Difficulty, gear, i18n::Locale, perks, profile::AccountSave,
        units::GearCatalog, Phase, Run,
    };
    use super::*;
    use bevy::prelude::*;

    #[test]
    fn all_skills_roll_distinct_usable_affixes_and_luck_improves_count_and_power() {
        use Rarity::*;
        let ordinary = Luck::new(0., 0, 0, 0., false);
        let lucky = Luck::new(600., 5, 10, 0.7, false);
        let mut rng = Rng(0x514A832);
        for d in data::ABILITIES {
            for (grade, min, max) in [
                (Common, 1, 1),
                (Uncommon, 1, 2),
                (Rare, 2, 2),
                (Epic, 2, 3),
                (Legendary, 3, 3),
            ] {
                for _ in 0..32 {
                    let a = ordinary.affixes(d, grade, &mut rng);
                    assert!((min..=max).contains(&a.entries().count()), "{}", d.key);
                    assert!(a.valid(1));
                    if d.radius == 0. {
                        assert_eq!(a.area, 0);
                    }
                    if matches!(
                        d.kind,
                        Kind::Heal | Kind::Immune | Kind::Thorns | Kind::Shield | Kind::Buff
                    ) {
                        assert_eq!((a.targets, a.area), (0, 0));
                    }
                }
            }
        }
        let samples = |luck: Luck, grade| {
            let mut rng = Rng(0x100bc);
            let mut stats = (0, 0);
            for _ in 0..2000 {
                let a = luck.affixes(data::ability("fireball"), grade, &mut rng);
                stats.0 += a.entries().count();
                stats.1 += a.entries().map(|(_, v)| u32::from(v)).sum::<u32>();
            }
            stats
        };
        for grade in [Uncommon, Epic] {
            assert!(samples(lucky, grade).0 > samples(ordinary, grade).0 + 400);
        }
        assert!(samples(lucky, Rare).1 > samples(ordinary, Rare).1);
    }

    #[test]
    fn live_luck_combines_time_rank_floor_sharp_eye_dwarf_charm_and_chest() {
        let mut a = AccountSave::default();
        a.perks.insert("sharp_eye".into(), 5);
        let mut app = App::new();
        app.init_resource::<GearCatalog>()
            .insert_resource(a)
            .insert_resource(Run {
                race: 3,
                ..default()
            });
        perks::plugin(&mut app);
        app.world_mut().run_schedule(OnEnter(Phase::Playing));
        let mut r = app.world_mut().remove_resource::<Run>().unwrap();
        assert!((r.luck(false).bonus - 0.35).abs() < 1e-6);
        let charm = gear::practice_pool(0)
            .into_iter()
            .find(|c| c.name(Locale::En) == "Orb of Plenty")
            .unwrap();
        assert!(charm.apply(&mut r));
        r.elapsed = 119.9;
        assert_eq!(r.luck(false).time, 0.);
        r.elapsed = 120.;
        assert_eq!(r.luck(false).time, 0.05);
        r.elapsed = 600.;
        r.difficulty = Difficulty::from_key("heroic_5");
        r.journey.floor = 4;
        let regular = r.luck(false);
        assert!((regular.danger - 0.3).abs() < 1e-6);
        assert_eq!(regular.time, 0.25);
        assert!((regular.bonus - 0.55).abs() < 1e-6);
        // Sample halfway between bins, so no float equality decides a boundary.
        let counts = |luck: Luck| {
            let mut n = [0; 5];
            for i in 0..100_000 {
                n[luck.draw(&mut 0, (i as f32 + 0.5) / 100_000.) as usize] += 1;
            }
            n
        };
        let [white, green, blue, purple, orange] = counts(regular);
        assert_eq!(
            [white, green, blue, purple, orange],
            [22_800, 31_000, 33_600, 10_080, 2_520]
        );
        assert_eq!(counts(r.luck(true))[3..], [3 * purple, 3 * orange]);
    }

    #[test]
    fn five_misses_force_a_purple_or_better_and_chests_triple_high_rolls() {
        let normal = Luck::new(0., 0, 0, 0., false);
        let mut misses = 0;
        for _ in 0..5 {
            assert_eq!(normal.draw(&mut misses, 0.99), Rarity::Common);
        }
        assert_eq!(normal.draw(&mut misses, 0.99), Rarity::Epic);
        assert_eq!(misses, 0);
        let mut misses = 4;
        assert_eq!(normal.draw(&mut misses, 0.11), Rarity::Rare);
        assert_eq!(misses, 0);
        assert_eq!(normal.draw(&mut misses, 0.065), Rarity::Rare);
        assert_eq!(normal.draw(&mut 1, 0.065), Rarity::Epic);
        let chest = Luck {
            chest: true,
            ..normal
        };
        let count = |luck: Luck| {
            (0..10000)
                .filter(|n| luck.draw(&mut 0, (*n as f32 + 0.5) / 10000.) >= Rarity::Epic)
                .count()
        };
        assert_eq!(count(chest), 3 * count(normal));
        assert!(count(Luck::new(600., 5, 4, 0.20, false)) > count(normal));
        assert_eq!([0, 1, 2, 3, 255].map(price), [100, 200, 400, 400, 400]);
    }
    #[test]
    fn every_pool_is_legal_class_complete_and_tracks_the_lead() {
        let mut total = 0;
        for c in data::CLASSES {
            let mut found = std::collections::HashSet::new();
            assert_eq!(pool(main_spec(c.id, c.start, &[0; 27]))[0], c.start);
            for spec in branches(c.id) {
                let mut points = [0; 27];
                points[spec as usize] = 1;
                assert_eq!(main_spec(c.id, c.start, &points), spec);
                let keys = pool(spec);
                assert_eq!(
                    keys.iter().collect::<std::collections::HashSet<_>>().len(),
                    8
                );
                let attack = data::ability(keys[0]);
                assert!(attack.damage > 0. || attack.dot > 0., "{}", attack.key);
                for &key in keys {
                    assert!(c.pool.contains(&key));
                    found.insert(key);
                }
            }
            assert_eq!(found.len(), c.pool.len());
            total += found.len();
        }
        assert_eq!(total, 104);
    }
}
