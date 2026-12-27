//! The first five spells define a play style. The last three are flexible picks.
//! Entry zero is always an attack so every specialty can earn its first level.
use super::talents::Spec::{self, *};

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
        Arcane => &["arcane_missiles","arcane_explosion","frost_nova","fire_blast","ice_barrier","frostbolt","fireball","blizzard"],
        Fire => &["fireball","flamestrike","fire_blast","blast_wave","pyroblast","frost_nova","arcane_explosion","arcane_missiles"],
        Frost => &["frostbolt","frost_nova","blizzard","cone_of_cold","ice_barrier","arcane_missiles","arcane_explosion","fire_blast"],
        Arms => &["mortal_strike","heroic_strike","sweeping_strikes","whirlwind","execute","cleave","thunder_clap","shield_slam"],
        Fury => &["cleave","whirlwind","bloodthirst","execute","sweeping_strikes","heroic_strike","mortal_strike","thunder_clap"],
        Guard => &["thunder_clap","shield_slam","demoralizing_shout","retaliation","heroic_strike","cleave","whirlwind","bloodthirst"],
        Light => &["holy_shock","exorcism","holy_wrath","holy_light","hammer_of_wrath","consecration","judgement","divine_shield"],
        Bulwark => &["consecration","hammer_of_justice","holy_shield","divine_shield","retribution_aura","holy_shock","judgement","hammer_of_wrath"],
        Retribution => &["hammer_of_wrath","judgement","retribution_aura","consecration","exorcism","holy_shock","hammer_of_justice","holy_wrath"],
        Beast => &["arcane_shot","multi_shot","raptor_strike","serpent_sting","concussive_shot","explosive_trap","wyvern_sting","volley"],
        Marksman => &["aimed_shot","volley","wyvern_sting","multi_shot","arcane_shot","serpent_sting","concussive_shot","explosive_trap"],
        Survival => &["explosive_trap","serpent_sting","immolation_trap","frost_trap","concussive_shot","arcane_shot","multi_shot","raptor_strike"],
        Assassin => &["eviscerate","rupture","garrote","hemorrhage","backstab","sinister_strike","blade_flurry","kidney_shot"],
        Combat => &["sinister_strike","blade_flurry","backstab","kick","eviscerate","ambush","kidney_shot","gouge"],
        Subtlety => &["ambush","gouge","hemorrhage","kidney_shot","eviscerate","sinister_strike","rupture","garrote"],
        Discipline => &["smite","power_word_shield","psychic_scream","flash_heal","holy_nova","holy_fire","mind_blast","shadow_word_pain"],
        Holy => &["smite","holy_fire","holy_nova","renew","mind_blast","power_word_shield","shadow_word_pain","flash_heal"],
        Shadow => &["shadow_word_pain","devouring_plague","mind_blast","mind_flay","psychic_scream","holy_fire","power_word_shield","holy_nova"],
        Elemental => &["lightning_bolt","chain_lightning","flame_shock","fire_nova_totem","earth_shock","frost_shock","magma_totem","searing_totem"],
        Enhance => &["stormstrike","earth_shock","frost_shock","lightning_shield","magma_totem","lightning_bolt","chain_lightning","fire_nova_totem"],
        Tides => &["searing_totem","magma_totem","chain_heal","fire_nova_totem","lightning_shield","lightning_bolt","chain_lightning","flame_shock"],
        Affliction => &["corruption","curse_of_agony","death_coil","drain_life","rain_of_fire","shadow_bolt","immolate","fear"],
        Demon => &["shadow_bolt","hellfire","fear","drain_life","death_coil","corruption","rain_of_fire","immolate"],
        Destruction => &["immolate","rain_of_fire","searing_pain","shadowburn","conflagrate","shadow_bolt","death_coil","corruption"],
        Balance => &["wrath","moonfire","starfire","hurricane","insect_swarm","entangling_roots","rejuvenation","thorns"],
        Feral => &["swipe","ferocious_bite","rake","entangling_roots","thorns","moonfire","hurricane","rejuvenation"],
        Life => &["moonfire","insect_swarm","rejuvenation","regrowth","entangling_roots","hurricane","wrath","thorns"],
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
        [1., 1.25, 1.5, 2., 3.][self as usize]
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Luck {
    pub time: f32,
    pub danger: f32,
    pub bonus: f32,
    pub chest: bool,
}

impl Luck {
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
        let luck = 1. + self.time + self.danger + self.bonus;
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
        assert_eq!(total, 102);
    }
}
