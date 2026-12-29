//! The mode's tables: classes, abilities, passives, enemies and the wave clock. Spell ids name
//! `Spell.dbc` rows only for their icon, name and visual chain; every number here is the mode's.

/// A weapon on the hero's virtual item slots: `(slot, display, class, subclass, material, inv,
/// sheath)`, the creature form of `UNIT_VIRTUAL_ITEM_SLOT_DISPLAY` and `_INFO`.
pub(crate) type Weapon = (u16, u32, u8, u8, u8, u8, u8);

#[cfg(test)]
mod tests;

pub(crate) struct ClassDef {
    pub id: u8,
    pub name: &'static str,
    /// `RAID_CLASS_COLORS`, 0xRRGGBB.
    pub color: u32,
    /// `UNIT_FIELD_BYTES_0` byte 3.
    pub power: u8,
    pub start: &'static str,
    pub pool: &'static [&'static str],
    pub weapons: &'static [Weapon],
    /// The sheath state the hero fights in: 1 melee, 2 ranged.
    pub sheath: u8,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Kind {
    /// A missile at the nearest enemies (or instant if the spell has no speed).
    Bolt,
    /// An instant hit on the nearest enemies in range.
    Strike,
    /// A close hit on the nearest enemies in melee reach.
    Melee,
    /// Everything in a radius around the hero.
    Nova,
    /// Everything in a cone toward the nearest enemy.
    Cone,
    /// A ground area at the densest nearby enemy, ticking for `duration`.
    Ground,
    /// A ground area under the hero, ticking for `duration`.
    GroundSelf,
    /// Jumps from enemy to enemy.
    Chain,
    /// A damage-over-time on several enemies.
    Dot,
    /// Always on: pulses every `cooldown` around the hero, with the spell's state visual on him.
    Aura,
    /// Always on: zaps one enemy close to the hero every `cooldown`.
    Orbit,
    /// Absorbs `damage` for `duration`.
    Shield,
    /// Immune for `duration`.
    Immune,
    /// Returns `damage` to every attacker for `duration`.
    Thorns,
    /// Heals `damage` over `duration`.
    Heal,
    /// Temporary self-buff (damage, haste, or summon power) for `duration`.
    Buff,
    /// Drops a totem that casts `sub` for `duration`.
    Totem,
}

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) enum Effect {
    None,
    /// Speed multiplier for seconds.
    Slow(f32, f32),
    Root(f32),
    Stun(f32),
    Fear(f32),
    /// Outgoing damage multiplier for seconds.
    Weaken(f32, f32),
    /// Heal the hero by this fraction of damage dealt.
    Drain(f32),
    /// Kill outright below this health fraction.
    Execute(f32),
}

pub(crate) struct AbilityDef {
    pub key: &'static str,
    pub spell: u32,
    pub kind: Kind,
    /// Direct damage; per tick for areas and pulses; absorb, heal or reflect for the self kinds.
    pub damage: f32,
    /// Damage over time, per second, for `duration`.
    pub dot: f32,
    /// Compress flat periodic bonuses along with the original cast budget.
    pub dot_flat: f32,
    pub cooldown: f32,
    pub range: f32,
    /// Splash for single hits, area for the area kinds, the jump for a chain.
    pub radius: f32,
    pub count: u32,
    pub duration: f32,
    pub effect: Effect,
    /// The spell whose state kit marks an affected enemy, 0 for none.
    pub mark: u32,
    /// A totem's display, and the spell it casts.
    pub totem: (u32, u32),
    /// The area's own visual hangs overhead and would hide the field from the camera, so the
    /// area plays the spell's impact on whatever it hits instead.
    pub overhead: bool,
}

const fn ab(key: &'static str, spell: u32, kind: Kind) -> AbilityDef {
    AbilityDef {
        key,
        spell,
        kind,
        damage: 0.0,
        dot: 0.0,
        dot_flat: 1.,
        cooldown: 2.0,
        range: 20.0,
        radius: 0.0,
        count: 1,
        duration: 0.0,
        effect: Effect::None,
        mark: 0,
        totem: (0, 0),
        overhead: false,
    }
}

// Preserve the damage budget of the original long casts (including flat
// bonuses). Zero-duration traps use a separate five-second burn on detonation.
const fn short_dot(mut d: AbilityDef) -> AbilityDef {
    if d.dot > 0. && d.duration > 6. {
        d.dot_flat = d.duration / 5.;
        d.dot *= d.dot_flat;
        d.duration = 5.;
    }
    if d.dot > 0. && d.duration > 0. && d.duration < 4. {
        d.duration = 4.;
    }
    d
}

macro_rules! ability {
    ($key:literal, $spell:literal, $kind:ident { $($f:ident: $v:expr),* $(,)? }) => {
        short_dot(AbilityDef { $($f: $v,)* ..ab($key, $spell, Kind::$kind) })
    };
}

pub(crate) static ABILITIES: &[AbilityDef] = &[
    // --- Mage ---
    ability!(
        "frostbolt",
        116,
        Bolt {
            damage: 12.0,
            cooldown: 1.3,
            range: 24.0,
            effect: Effect::Slow(0.5, 2.5),
            mark: 116
        }
    ),
    ability!(
        "fireball",
        133,
        Bolt {
            damage: 20.0,
            cooldown: 2.4,
            range: 26.0,
            radius: 3.5
        }
    ),
    ability!(
        "arcane_missiles",
        7268,
        Bolt {
            damage: 6.0,
            cooldown: 1.9,
            range: 22.0,
            count: 3
        }
    ),
    ability!(
        "frost_nova",
        122,
        Nova {
            damage: 8.0,
            cooldown: 7.0,
            radius: 9.0,
            effect: Effect::Root(2.5),
            mark: 122
        }
    ),
    ability!(
        "arcane_explosion",
        1449,
        Nova {
            damage: 10.0,
            cooldown: 2.8,
            radius: 7.0
        }
    ),
    ability!(
        "blizzard",
        10,
        Ground {
            damage: 7.0,
            cooldown: 9.0,
            range: 20.0,
            radius: 7.0,
            duration: 6.0,
            effect: Effect::Slow(0.6, 1.5)
        }
    ),
    ability!(
        "flamestrike",
        2120,
        Ground {
            damage: 14.0,
            cooldown: 8.0,
            range: 20.0,
            radius: 5.0,
            duration: 4.0
        }
    ),
    ability!(
        "fire_blast",
        2136,
        Strike {
            damage: 26.0,
            cooldown: 3.5,
            range: 18.0
        }
    ),
    ability!(
        "cone_of_cold",
        120,
        Cone {
            damage: 14.0,
            cooldown: 4.5,
            radius: 11.0,
            effect: Effect::Slow(0.5, 3.0),
            mark: 120
        }
    ),
    ability!(
        "blast_wave",
        11113,
        Nova {
            damage: 18.0,
            cooldown: 6.5,
            radius: 8.0,
            effect: Effect::Slow(0.6, 2.0)
        }
    ),
    ability!(
        "pyroblast",
        11366,
        Bolt {
            damage: 70.0,
            dot: 6.0,
            duration: 6.0,
            cooldown: 6.0,
            range: 30.0
        }
    ),
    ability!(
        "polymorph",
        118,
        Strike {
            damage: 24.0,
            cooldown: 3.5,
            range: 24.0,
            radius: 7.0,
            effect: Effect::Root(2.5),
            mark: 118
        }
    ),
    // --- Warrior ---
    ability!(
        "cleave",
        845,
        Melee {
            damage: 14.0,
            cooldown: 1.5,
            range: 6.5,
            count: 3
        }
    ),
    ability!(
        "whirlwind",
        1680,
        Nova {
            damage: 18.0,
            cooldown: 4.5,
            radius: 8.0
        }
    ),
    ability!(
        "thunder_clap",
        6343,
        Nova {
            damage: 11.0,
            cooldown: 5.5,
            radius: 9.0,
            effect: Effect::Slow(0.5, 3.0),
            mark: 6343
        }
    ),
    ability!(
        "demoralizing_shout",
        1160,
        Nova {
            damage: 5.0,
            cooldown: 10.0,
            radius: 12.0,
            effect: Effect::Weaken(0.65, 6.0)
        }
    ),
    ability!(
        "execute",
        5308,
        Strike {
            damage: 40.0,
            cooldown: 2.8,
            range: 9.0,
            count: 1,
            effect: Effect::Execute(0.3)
        }
    ),
    ability!(
        "mortal_strike",
        12294,
        Melee {
            damage: 48.0,
            cooldown: 3.5,
            range: 7.0
        }
    ),
    ability!(
        "battle_shout",
        6673,
        Buff {
            damage: 0.40,
            cooldown: 22.0,
            duration: 11.0
        }
    ),
    ability!(
        "rend",
        772,
        Dot {
            dot: 10.0,
            cooldown: 4.2,
            range: 8.0,
            count: 3,
            duration: 6.0,
            mark: 772
        }
    ),
    ability!(
        "bloodrage",
        8599,
        Nova {
            damage: 38.0,
            cooldown: 10.0,
            radius: 9.0
        }
    ),
    // --- Rogue ---
    ability!(
        "sinister_strike",
        1752,
        Melee {
            damage: 15.0,
            cooldown: 0.85,
            range: 5.5
        }
    ),
    ability!(
        "eviscerate",
        2098,
        Melee {
            damage: 42.0,
            cooldown: 2.8,
            range: 5.5
        }
    ),
    ability!(
        "blade_flurry",
        13877,
        Nova {
            damage: 11.0,
            cooldown: 3.0,
            radius: 6.0
        }
    ),
    ability!(
        "rupture",
        1943,
        Dot {
            dot: 5.0,
            cooldown: 3.5,
            range: 10.0,
            count: 3,
            duration: 6.0
        }
    ),
    ability!(
        "gouge",
        1776,
        Melee {
            damage: 8.0,
            cooldown: 4.0,
            range: 6.0,
            count: 2,
            effect: Effect::Stun(2.0),
            mark: 1776
        }
    ),
    ability!(
        "kidney_shot",
        408,
        Melee {
            damage: 12.0,
            cooldown: 6.0,
            range: 6.0,
            effect: Effect::Stun(3.5),
            mark: 408
        }
    ),
    // --- Priest ---
    ability!(
        "smite",
        585,
        Strike {
            damage: 14.0,
            cooldown: 1.2,
            range: 20.0
        }
    ),
    ability!(
        "shadow_word_pain",
        589,
        Dot {
            dot: 11.0,
            cooldown: 2.6,
            range: 22.0,
            count: 3,
            duration: 5.0
        }
    ),
    ability!(
        "holy_fire",
        14914,
        Strike {
            damage: 22.0,
            dot: 3.0,
            duration: 6.0,
            cooldown: 3.5,
            range: 20.0
        }
    ),
    ability!(
        "mind_blast",
        8092,
        Strike {
            damage: 32.0,
            cooldown: 3.5,
            range: 22.0
        }
    ),
    ability!(
        "holy_nova",
        15237,
        Nova {
            damage: 11.0,
            cooldown: 3.2,
            radius: 9.0,
            effect: Effect::Drain(0.1)
        }
    ),
    ability!(
        "psychic_scream",
        8122,
        Nova {
            damage: 2.0,
            cooldown: 12.0,
            radius: 8.0,
            effect: Effect::Fear(3.5),
            mark: 8122
        }
    ),
    ability!(
        "power_word_shield",
        17,
        Shield {
            damage: 30.0,
            cooldown: 14.0,
            duration: 10.0
        }
    ),
    // --- Warlock ---
    ability!(
        "shadow_bolt",
        686,
        Bolt {
            damage: 15.0,
            cooldown: 1.4,
            range: 24.0
        }
    ),
    ability!(
        "corruption",
        172,
        Dot {
            dot: 4.0,
            cooldown: 3.0,
            range: 20.0,
            count: 3,
            duration: 10.0,
            mark: 172
        }
    ),
    ability!(
        "curse_of_agony",
        980,
        Dot {
            dot: 3.5,
            cooldown: 2.5,
            range: 20.0,
            count: 4,
            duration: 12.0
        }
    ),
    ability!(
        "immolate",
        348,
        Strike {
            damage: 12.0,
            dot: 4.0,
            duration: 9.0,
            cooldown: 2.4,
            range: 20.0,
            count: 2,
            mark: 348
        }
    ),
    ability!(
        "rain_of_fire",
        5740,
        Ground {
            damage: 8.0,
            cooldown: 9.0,
            range: 20.0,
            radius: 7.0,
            duration: 6.0
        }
    ),
    ability!(
        "hellfire",
        5857,
        Aura {
            damage: 6.0,
            cooldown: 1.0,
            radius: 7.0
        }
    ),
    ability!(
        "death_coil",
        6789,
        Bolt {
            damage: 26.0,
            cooldown: 5.0,
            range: 22.0,
            effect: Effect::Drain(0.5)
        }
    ),
    ability!(
        "searing_pain",
        5676,
        Strike {
            damage: 18.0,
            cooldown: 2.2,
            range: 24.0
        }
    ),
    ability!(
        "soul_fire",
        6353,
        Bolt {
            damage: 78.0,
            cooldown: 6.0,
            range: 34.0
        }
    ),
    ability!(
        "demonic_empowerment",
        18788,
        Buff {
            damage: 0.40,
            cooldown: 22.0,
            duration: 11.0
        }
    ),
    // --- Hunter ---
    ability!(
        "auto_shot",
        20736,
        Bolt {
            damage: 12.0,
            cooldown: 1.5,
            range: 32.0,
            count: 2
        }
    ),
    ability!(
        "arcane_shot",
        3044,
        Bolt {
            damage: 24.0,
            cooldown: 3.5,
            range: 30.0
        }
    ),
    ability!(
        "multi_shot",
        2643,
        Bolt {
            damage: 11.0,
            cooldown: 2.2,
            range: 28.0,
            count: 3
        }
    ),
    ability!(
        "serpent_sting",
        1978,
        Bolt {
            damage: 2.0,
            dot: 4.0,
            duration: 9.0,
            cooldown: 3.5,
            range: 28.0,
            count: 2
        }
    ),
    ability!(
        "volley",
        1510,
        Ground {
            damage: 8.0,
            cooldown: 10.0,
            range: 26.0,
            radius: 8.0,
            duration: 6.0
        }
    ),
    ability!(
        "kill_command",
        19577,
        Strike {
            damage: 44.0,
            cooldown: 10.0,
            range: 28.0,
            count: 2
        }
    ),
    ability!(
        "hunters_mark",
        1130,
        Strike {
            damage: 34.0,
            cooldown: 4.5,
            range: 32.0,
            radius: 8.0,
            mark: 1130
        }
    ),
    ability!(
        "concussive_shot",
        5116,
        Bolt {
            damage: 8.0,
            cooldown: 3.0,
            range: 28.0,
            effect: Effect::Slow(0.5, 4.0),
            mark: 5116
        }
    ),
    ability!(
        "aimed_shot",
        19434,
        Bolt {
            damage: 48.0,
            cooldown: 4.0,
            range: 32.0
        }
    ),
    // --- Shaman ---
    ability!(
        "lightning_bolt",
        403,
        Bolt {
            damage: 15.0,
            cooldown: 1.3,
            range: 24.0
        }
    ),
    ability!(
        "chain_lightning",
        421,
        Chain {
            damage: 18.0,
            cooldown: 3.0,
            range: 20.0,
            radius: 9.0,
            count: 3
        }
    ),
    ability!(
        "earth_shock",
        8042,
        Strike {
            damage: 22.0,
            cooldown: 2.5,
            range: 20.0
        }
    ),
    ability!(
        "flame_shock",
        8050,
        Strike {
            damage: 10.0,
            dot: 4.0,
            duration: 9.0,
            cooldown: 3.0,
            range: 20.0,
            count: 2
        }
    ),
    ability!(
        "frost_shock",
        8056,
        Strike {
            damage: 16.0,
            cooldown: 3.0,
            range: 20.0,
            effect: Effect::Slow(0.5, 4.0)
        }
    ),
    ability!(
        "searing_totem",
        3599,
        Totem {
            damage: 9.0,
            cooldown: 14.0,
            range: 20.0,
            duration: 14.0,
            totem: (4589, 3606)
        }
    ),
    ability!(
        "magma_totem",
        8190,
        Totem {
            damage: 8.0,
            cooldown: 16.0,
            radius: 7.0,
            duration: 14.0,
            totem: (4683, 8349)
        }
    ),
    ability!(
        "lightning_shield",
        324,
        Orbit {
            damage: 12.0,
            cooldown: 0.9,
            radius: 4.0
        }
    ),
    // --- Paladin ---
    ability!(
        "hammer_of_wrath",
        24275,
        Bolt {
            damage: 16.0,
            cooldown: 1.5,
            range: 24.0
        }
    ),
    ability!(
        "consecration",
        26573,
        GroundSelf {
            damage: 7.0,
            cooldown: 9.0,
            radius: 7.0,
            duration: 8.0
        }
    ),
    ability!(
        "holy_shock",
        25912,
        Strike {
            damage: 24.0,
            cooldown: 2.5,
            range: 20.0
        }
    ),
    ability!(
        "exorcism",
        879,
        Strike {
            damage: 36.0,
            cooldown: 5.0,
            range: 22.0
        }
    ),
    ability!(
        "holy_wrath",
        2812,
        Nova {
            damage: 14.0,
            cooldown: 5.0,
            radius: 11.0
        }
    ),
    ability!(
        "hammer_of_justice",
        853,
        Strike {
            damage: 8.0,
            cooldown: 6.0,
            range: 12.0,
            count: 2,
            effect: Effect::Stun(3.0),
            mark: 853
        }
    ),
    ability!(
        "divine_shield",
        642,
        Immune {
            cooldown: 28.0,
            duration: 4.0
        }
    ),
    ability!(
        "judgement",
        20271,
        Strike {
            damage: 26.0,
            cooldown: 4.0,
            range: 14.0,
            count: 2
        }
    ),
    // --- Druid ---
    ability!(
        "wrath",
        5176,
        Bolt {
            damage: 13.0,
            cooldown: 1.2,
            range: 24.0
        }
    ),
    ability!(
        "moonfire",
        8921,
        Strike {
            damage: 10.0,
            dot: 3.0,
            duration: 9.0,
            cooldown: 2.0,
            range: 22.0,
            count: 2
        }
    ),
    ability!(
        "starfire",
        2912,
        Strike {
            damage: 40.0,
            cooldown: 4.0,
            range: 24.0
        }
    ),
    ability!(
        "hurricane",
        16914,
        Ground {
            damage: 7.0,
            cooldown: 10.0,
            range: 20.0,
            radius: 8.0,
            duration: 7.0,
            effect: Effect::Slow(0.6, 1.5),
            overhead: true
        }
    ),
    ability!(
        "insect_swarm",
        5570,
        Dot {
            dot: 4.0,
            cooldown: 3.0,
            range: 20.0,
            count: 3,
            duration: 10.0,
            mark: 5570
        }
    ),
    ability!(
        "entangling_roots",
        339,
        Dot {
            dot: 2.0,
            cooldown: 6.0,
            range: 16.0,
            count: 4,
            duration: 5.0,
            effect: Effect::Root(4.0),
            mark: 339
        }
    ),
    ability!(
        "thorns",
        467,
        Thorns {
            damage: 8.0,
            cooldown: 15.0,
            duration: 15.0
        }
    ),
    ability!(
        "rejuvenation",
        774,
        Heal {
            damage: 30.0,
            cooldown: 15.0,
            duration: 10.0
        }
    ),
    // Additional class techniques. Every skill has a corresponding run-only necklace.
    ability!(
        "shield_slam",
        23922,
        Melee {
            damage: 48.,
            cooldown: 3.5,
            range: 4.,
            effect: Effect::Stun(1.8)
        }
    ),
    ability!(
        "bloodthirst",
        23881,
        Melee {
            damage: 32.,
            cooldown: 3.,
            range: 4.,
            count: 2,
            effect: Effect::Drain(0.075)
        }
    ),
    ability!(
        "holy_light",
        635,
        Heal {
            damage: 44.,
            cooldown: 13.,
            duration: 3.
        }
    ),
    ability!(
        "holy_shield",
        20925,
        Thorns {
            damage: 28.,
            cooldown: 18.,
            duration: 12.
        }
    ),
    ability!(
        "redemption",
        7328,
        Nova {
            damage: 26.,
            cooldown: 6.5,
            radius: 8.0
        }
    ),
    ability!(
        "frost_trap",
        13809,
        GroundSelf {
            damage: 10.,
            cooldown: 12.,
            duration: 6.,
            radius: 9.,
            effect: Effect::Root(1.5),
            mark: 13809
        }
    ),
    ability!(
        "immolation_trap",
        13795,
        GroundSelf {
            damage: 24.,
            dot: 6.,
            cooldown: 11.,
            radius: 7.,
            duration: 8.,
            mark: 13795
        }
    ),
    ability!(
        "backstab",
        53,
        Melee {
            damage: 38.,
            cooldown: 2.5,
            range: 7.,
            count: 2,
            effect: Effect::Execute(0.3)
        }
    ),
    ability!(
        "ghostly_strike",
        14278,
        Melee {
            damage: 28.,
            cooldown: 5.6,
            range: 7.,
            effect: Effect::Drain(0.15)
        }
    ),
    ability!(
        "adrenaline_rush",
        13750,
        Buff {
            damage: 0.60,
            cooldown: 28.,
            duration: 11.
        }
    ),
    ability!(
        "slice_and_dice",
        5171,
        Buff {
            damage: 0.32,
            cooldown: 21.,
            duration: 13.
        }
    ),
    ability!(
        "seal_fate",
        14177,
        Melee {
            damage: 52.,
            cooldown: 3.5,
            range: 8.,
            effect: Effect::Execute(0.3)
        }
    ),
    ability!(
        "mind_flay",
        15407,
        Cone {
            damage: 22.,
            cooldown: 3.5,
            radius: 14.,
            effect: Effect::Slow(0.5, 2.0),
            mark: 15407
        }
    ),
    ability!(
        "renew",
        139,
        Heal {
            damage: 42.,
            cooldown: 14.,
            duration: 12.
        }
    ),
    ability!(
        "lightwell",
        724,
        Totem {
            damage: 26.,
            cooldown: 20.,
            range: 24.,
            duration: 10.,
            totem: (4589, 585)
        }
    ),
    ability!(
        "devouring_plague",
        2944,
        Strike {
            damage: 30.,
            dot: 8.,
            duration: 6.,
            cooldown: 8.0,
            count: 3,
            effect: Effect::Drain(0.25),
            mark: 2944
        }
    ),
    ability!(
        "stormstrike",
        17364,
        Melee {
            damage: 58.,
            cooldown: 6.5,
            count: 1,
            range: 8.,
            effect: Effect::Stun(0.6)
        }
    ),
    ability!(
        "rockbiter_weapon",
        8017,
        Melee {
            damage: 26.,
            cooldown: 2.2,
            count: 2,
            range: 8.
        }
    ),
    ability!(
        "healing_wave",
        331,
        Heal {
            damage: 46.,
            cooldown: 16.,
            duration: 2.
        }
    ),
    ability!(
        "fire_nova_totem",
        1535,
        Nova {
            damage: 24.,
            cooldown: 7.,
            radius: 11.
        }
    ),
    ability!(
        "ice_barrier",
        11426,
        Shield {
            damage: 48.,
            duration: 14.,
            cooldown: 20.
        }
    ),
    ability!(
        "drain_life",
        689,
        Strike {
            damage: 27.,
            cooldown: 5.6,
            count: 1,
            effect: Effect::Drain(0.45)
        }
    ),
    ability!(
        "fear",
        5782,
        Strike {
            damage: 14.,
            count: 3,
            cooldown: 8.4,
            effect: Effect::Fear(3.5),
            mark: 5782
        }
    ),
    ability!(
        "faerie_fire",
        770,
        Chain {
            damage: 28.,
            cooldown: 1.8,
            range: 28.,
            radius: 8.,
            count: 2,
            mark: 770
        }
    ),
    ability!(
        "swipe",
        779,
        Nova {
            damage: 20.,
            cooldown: 4.2,
            radius: 7.
        }
    ),
    ability!(
        "shred",
        5221,
        Melee {
            damage: 48.,
            cooldown: 2.8,
            range: 7.
        }
    ),
    ability!(
        "regrowth",
        8936,
        Heal {
            damage: 48.,
            duration: 3.,
            cooldown: 18.
        }
    ),
];

pub(crate) fn ability(key: &str) -> &'static AbilityDef {
    ABILITIES
        .iter()
        .find(|a| a.key == key)
        .unwrap_or_else(|| panic!("survivors: no ability {key:?}"))
}

pub(crate) const MAX_ABILITY_LEVEL: u8 = 8;
#[allow(dead_code)]
pub(crate) const MAX_PASSIVE_LEVEL: u8 = 5;
pub(crate) const MAX_ABILITIES: usize = 6;
pub(crate) const MAX_PASSIVES: usize = 6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Stat {
    Might,
    MaxHp,
    Speed,
    Regen,
    Haste,
    Area,
    Magnet,
    Growth,
    Armor,
    Crit,
}

pub(crate) struct PassiveDef {
    pub key: &'static str,
    pub name: &'static str,
    /// Item icon from Spell.dbc → SpellIcon.dbc. Only the key is persisted.
    pub spell: u32,
    pub stat: Stat,
    pub per_level: f32,
}

pub(crate) static PASSIVES: &[PassiveDef] = &[
    PassiveDef {
        key: "might",
        name: "War Rune",
        spell: 16666,
        stat: Stat::Might,
        per_level: 0.08,
    },
    PassiveDef {
        key: "fortitude",
        name: "Titan's Seal",
        spell: 28773,
        stat: Stat::MaxHp,
        per_level: 0.20,
    },
    PassiveDef {
        key: "pack",
        name: "Boots of Swiftness",
        spell: 31255,
        stat: Stat::Speed,
        per_level: 0.10,
    },
    PassiveDef {
        key: "renew",
        name: "Font of Vitality",
        spell: 16890,
        stat: Stat::Regen,
        per_level: 0.5,
    },
    PassiveDef {
        key: "intellect",
        name: "Rune of Haste",
        spell: 17181,
        stat: Stat::Haste,
        per_level: 0.04,
    },
    PassiveDef {
        key: "amplify",
        name: "Orb of Reach",
        spell: 5395,
        stat: Stat::Area,
        per_level: 0.10,
    },
    PassiveDef {
        key: "detect",
        name: "Magnet of Greed",
        spell: 15231,
        stat: Stat::Magnet,
        per_level: 0.40,
    },
    PassiveDef {
        key: "wisdom",
        name: "Scroll of Wisdom",
        spell: 6671,
        stat: Stat::Growth,
        per_level: 0.08,
    },
    PassiveDef {
        key: "wild",
        name: "Steel Plating",
        spell: 16320,
        stat: Stat::Armor,
        per_level: 1.0,
    },
    PassiveDef {
        key: "kings",
        name: "Lens of Precision",
        spell: 8532,
        stat: Stat::Crit,
        per_level: 0.05,
    },
];

pub(crate) static CLASSES: &[ClassDef] = &[
    ClassDef {
        id: 1,
        name: "Warrior",
        color: 0xC79C6E,
        power: 1,
        start: "cleave",
        pool: &[
            "cleave",
            "whirlwind",
            "thunder_clap",
            "mortal_strike",
            "execute",
            "demoralizing_shout",
            "battle_shout",
            "bloodthirst",
            "rend",
            "shield_slam",
            "bloodrage",
        ],
        weapons: &[(0, 7483, 2, 7, 1, 13, 3), (1, 1706, 4, 6, 1, 14, 4)],
        sheath: 1,
    },
    ClassDef {
        id: 2,
        name: "Paladin",
        color: 0xF58CBA,
        power: 0,
        start: "consecration",
        pool: &[
            "consecration",
            "exorcism",
            "hammer_of_wrath",
            "holy_shock",
            "holy_wrath",
            "judgement",
            "hammer_of_justice",
            "holy_light",
            "divine_shield",
            "holy_shield",
            "redemption",
        ],
        weapons: &[(0, 8011, 2, 4, 2, 13, 3), (1, 1705, 4, 6, 1, 14, 4)],
        sheath: 1,
    },
    ClassDef {
        id: 3,
        name: "Hunter",
        color: 0xABD473,
        power: 0,
        start: "auto_shot",
        pool: &[
            "auto_shot",
            "arcane_shot",
            "multi_shot",
            "serpent_sting",
            "volley",
            "kill_command",
            "concussive_shot",
            "aimed_shot",
            "immolation_trap",
            "frost_trap",
            "hunters_mark",
        ],
        weapons: &[(0, 7480, 2, 6, 1, 17, 2), (2, 6235, 2, 2, 2, 15, 0)],
        sheath: 2,
    },
    ClassDef {
        id: 4,
        name: "Rogue",
        color: 0xFFF569,
        power: 3,
        start: "sinister_strike",
        pool: &[
            "sinister_strike",
            "eviscerate",
            "blade_flurry",
            "rupture",
            "kidney_shot",
            "gouge",
            "ghostly_strike",
            "adrenaline_rush",
            "backstab",
            "slice_and_dice",
            "seal_fate",
        ],
        weapons: &[(0, 7492, 2, 7, 1, 13, 3), (1, 6443, 2, 15, 1, 13, 3)],
        sheath: 1,
    },
    ClassDef {
        id: 5,
        name: "Priest",
        color: 0xFFFFFF,
        power: 0,
        start: "smite",
        pool: &[
            "smite",
            "shadow_word_pain",
            "mind_blast",
            "holy_nova",
            "power_word_shield",
            "renew",
            "holy_fire",
            "mind_flay",
            "psychic_scream",
            "devouring_plague",
            "lightwell",
        ],
        weapons: &[(0, 1926, 2, 10, 2, 17, 2)],
        sheath: 1,
    },
    ClassDef {
        id: 7,
        name: "Shaman",
        color: 0x0070DE,
        power: 0,
        start: "lightning_bolt",
        pool: &[
            "lightning_bolt",
            "chain_lightning",
            "earth_shock",
            "flame_shock",
            "frost_shock",
            "lightning_shield",
            "magma_totem",
            "searing_totem",
            "fire_nova_totem",
            "healing_wave",
            "stormstrike",
            "rockbiter_weapon",
        ],
        weapons: &[(0, 7477, 2, 4, 2, 13, 3), (1, 1705, 4, 6, 1, 14, 4)],
        sheath: 1,
    },
    ClassDef {
        id: 8,
        name: "Mage",
        color: 0x69CCF0,
        power: 0,
        start: "fireball",
        pool: &[
            "fireball",
            "frostbolt",
            "arcane_missiles",
            "frost_nova",
            "arcane_explosion",
            "blizzard",
            "flamestrike",
            "fire_blast",
            "cone_of_cold",
            "blast_wave",
            "pyroblast",
            "ice_barrier",
            "polymorph",
        ],
        weapons: &[(0, 1927, 2, 10, 2, 17, 2)],
        sheath: 1,
    },
    ClassDef {
        id: 9,
        name: "Warlock",
        color: 0x9482C9,
        power: 0,
        start: "shadow_bolt",
        pool: &[
            "shadow_bolt",
            "corruption",
            "immolate",
            "curse_of_agony",
            "rain_of_fire",
            "hellfire",
            "death_coil",
            "searing_pain",
            "drain_life",
            "fear",
            "soul_fire",
            "demonic_empowerment",
        ],
        weapons: &[(0, 5542, 2, 10, 2, 17, 2)],
        sheath: 1,
    },
    ClassDef {
        id: 11,
        name: "Druid",
        color: 0xFF7D0A,
        power: 0,
        start: "wrath",
        pool: &[
            "wrath",
            "moonfire",
            "starfire",
            "hurricane",
            "insect_swarm",
            "entangling_roots",
            "rejuvenation",
            "regrowth",
            "thorns",
            "swipe",
            "faerie_fire",
            "shred",
        ],
        weapons: &[(0, 22391, 2, 10, 2, 17, 2)],
        sheath: 1,
    },
];

#[derive(Clone, Copy)]
pub(crate) struct EnemyDef {
    pub name: &'static str,
    pub display: u32,
    pub hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub scale: f32,
    pub xp: u32,
    pub level: u32,
    /// A great beast, which takes more room in the crowd.
    pub big: bool,
}

const fn en(
    name: &'static str,
    display: u32,
    hp: f32,
    speed: f32,
    damage: f32,
    xp: u32,
    level: u32,
) -> EnemyDef {
    EnemyDef {
        name,
        display,
        hp,
        speed,
        damage,
        scale: 1.0,
        xp,
        level,
        big: false,
    }
}

/// The Barrens, roughly in the order a character meets them.
pub(crate) static ENEMIES: &[EnemyDef] = &[
    en("Fleeting Plainstrider", 1284, 8.0, 3.6, 2.0, 1, 10),
    en("Zhevra Runner", 6087, 10.0, 4.4, 2.0, 1, 11),
    en("Razormane Quilboar", 1218, 16.0, 3.4, 3.0, 2, 12),
    en("Razormane Hunter", 6094, 18.0, 3.6, 4.0, 2, 12),
    en("Savannah Huntress", 1056, 22.0, 4.8, 8.0, 2, 13),
    en("Sunscale Lashtail", 1744, 26.0, 4.6, 8.0, 3, 13),
    en("Kolkar Wrangler", 9442, 36.0, 4.0, 10.0, 3, 14),
    en("Kolkar Stormer", 9443, 40.0, 4.0, 11.0, 3, 14),
    en("Witchwing Harpy", 3218, 34.0, 5.0, 10.0, 3, 15),
    en("Hecklefang Hyena", 2710, 44.0, 5.2, 12.0, 4, 15),
    en("Razormane Defender", 1253, 70.0, 3.3, 14.0, 5, 16),
    en("Razormane Mystic", 4643, 55.0, 3.8, 12.0, 4, 16),
    en("Sunscale Screecher", 1747, 60.0, 5.0, 13.0, 4, 17),
    en("Kolkar Bloodcharger", 9447, 85.0, 4.6, 16.0, 5, 18),
    en("Savannah Prowler", 1973, 75.0, 5.4, 15.0, 5, 18),
    en("Thunderhawk Hatchling", 1742, 90.0, 4.2, 16.0, 6, 19),
    en("Witchwing Slayer", 2163, 95.0, 5.0, 18.0, 6, 20),
    en("Bristleback Geomancer", 6091, 120.0, 3.6, 20.0, 7, 21),
    huge(en("Stormsnout", 1537, 150.0, 4.0, 22.0, 8, 22)),
    huge(en("Barrens Kodo", 1453, 220.0, 3.2, 28.0, 12, 23)),
    en("Sunscale Scytheclaw", 4442, 160.0, 5.6, 24.0, 8, 24),
    huge(en("Thunderhead", 1538, 180.0, 4.2, 26.0, 10, 25)),
    en("Silithid Swarmer", 2731, 90.0, 6.0, 18.0, 5, 25),
    huge(en("Greater Thunderhawk", 1974, 240.0, 4.4, 30.0, 12, 26)),
    en("Hecklefang Stalker", 2712, 200.0, 6.0, 30.0, 10, 27),
    en("Kolkar Destroyer", 9446, 280.0, 4.6, 34.0, 14, 28),
    en("Kolkar Mauler", 4874, 300.0, 4.6, 36.0, 14, 29),
    huge(en("Greater Barrens Kodo", 1232, 420.0, 3.4, 42.0, 24, 30)),
    huge(en("Elder Thunder Lizard", 2764, 380.0, 4.4, 44.0, 22, 31)),
    huge(en("Silithid Protector", 1307, 360.0, 5.0, 40.0, 20, 32)),
];

/// The great beasts at three quarters size, so a crowd of them still leaves the field readable.
const fn huge(def: EnemyDef) -> EnemyDef {
    EnemyDef {
        scale: 0.75,
        big: true,
        ..def
    }
}

pub(crate) static BOSSES: &[EnemyDef] = &[
    EnemyDef {
        scale: 1.6,
        ..en("Echeyakee", 1934, 700.0, 5.2, 20.0, 60, 16)
    },
    EnemyDef {
        scale: 1.6,
        ..en("Takk the Leaper", 1337, 1800.0, 5.4, 32.0, 120, 19)
    },
    EnemyDef {
        scale: 1.7,
        ..en("Lakota'mani", 1241, 4200.0, 4.0, 45.0, 200, 22)
    },
    EnemyDef {
        scale: 1.7,
        ..en("Humar the Pridelord", 4424, 7000.0, 5.6, 55.0, 300, 26)
    },
    EnemyDef {
        scale: 1.8,
        ..en("Agathelos the Raging", 2450, 12000.0, 5.0, 70.0, 400, 33)
    },
    EnemyDef {
        scale: 1.8,
        ..en("Hezrul Bloodmark", 9448, 20000.0, 4.8, 90.0, 500, 33)
    },
];

/// The final boss arrives on this beat. Victory requires its chest.
pub(crate) const VICTORY_SECS: f32 = super::gear::loot_table::TIMES[4] as f32;
/// Kill XP before the character's experience bonus.
pub(crate) const XP_RATE: f32 = 2.0;

/// How far through the run, 0 at the start and 1 at [`VICTORY_SECS`].
pub(crate) fn progress(elapsed: f32) -> f32 {
    (elapsed / VICTORY_SECS).clamp(0.0, 1.0)
}

/// The pool of roster indices at a point in the run, from a roster `tiers` long.
pub(crate) fn wave_pool(elapsed: f32, tiers: usize) -> [usize; 3] {
    // The roster spread over thirty steps of the run, the last three from step 28: on The
    // Barrens' thirty tiers, one newer every step.
    let step = (progress(elapsed) * 30.0) as usize;
    let span = tiers.saturating_sub(3);
    let lo = (step.saturating_sub(1) * span / 27).min(span);
    [lo, lo + 1, lo + 2]
}

/// How many enemies the spawner keeps alive at a point in the run.
pub(crate) fn target_alive(elapsed: f32) -> usize {
    (36.0 + progress(elapsed) * 204.0) as usize
}

/// Enemy health grows on top of the tiers, so a late kill takes several spells.
pub(crate) fn hp_scale(elapsed: f32) -> f32 {
    1.0 + progress(elapsed) * 0.75
}

/// Enemy damage grows the same way.
pub(crate) fn damage_scale(elapsed: f32) -> f32 {
    1.0 + progress(elapsed) * 0.9
}

/// One average initial pull should not pay for a string of drafts. The slope
/// follows the rising kill rewards, then hands off to the late mastery curve.
pub(crate) fn xp_to_next(level: u32) -> f32 {
    let l = level.max(1) as f32;
    let n = l.min(20.) - 1.;
    let base = 36. + 14. * n + 1.65 * n * n + 60. * (l - 20.).max(0.);
    let late = (l - 25.).max(0.);
    let mastery = (l - 70.).max(0.);
    (base + 0.14 * late.powi(3) + 0.08 * mastery.powi(4)).round()
}

/// A creature on a battleground's roster: who it is, its pace and its size. Its health, damage
/// and experience come from its place on the roster, read off The Barrens' tuned ladder.
pub(crate) struct Foe {
    name: &'static str,
    display: u32,
    level: u32,
    speed: f32,
    /// The drawn scale, chosen against the model's Stand height so the field reads as The
    /// Barrens does: about 2-3.5 yd for the horde, 4-5 for the great beasts, 5-9 for a boss.
    scale: f32,
    big: bool,
}

const fn foe(name: &'static str, display: u32, level: u32, speed: f32, scale: f32) -> Foe {
    Foe {
        name,
        display,
        level,
        speed,
        scale,
        big: false,
    }
}

const fn giant(name: &'static str, display: u32, level: u32, speed: f32, scale: f32) -> Foe {
    Foe {
        big: true,
        ..foe(name, display, level, speed, scale)
    }
}

/// Where a run is fought.
pub(crate) struct MapDef {
    pub name: &'static str,
    /// The zone or continent under the name on the menu.
    pub zone: &'static str,
    /// The `Map.dbc` row.
    pub map: u32,
    /// Where the hero starts (WoW coordinates).
    pub center: [f32; 3],
    /// How far from the centre the hero may walk.
    pub leash: f32,
    /// The results screen's line on a win.
    pub victory: &'static str,
    /// Weakest first; empty for The Barrens, which keeps its hand-tuned [`ENEMIES`].
    foes: &'static [Foe],
    /// Legacy free-play rosters. Campaign bosses come from the shared drop table.
    bosses: &'static [Foe],
}

pub(crate) static MAPS: &[MapDef] = &[
    MapDef {
        name: "The Barrens",
        zone: "Kalimdor",
        map: 1,
        // The plains south of the Crossroads.
        center: [-950.0, -2700.0, 92.0],
        leash: 150.0,
        victory: "The Barrens are yours.",
        foes: &[],
        bosses: &[],
    },
    MapDef {
        name: "The Dark Portal",
        zone: "Blasted Lands",
        map: 0,
        // Clear the Dark Portal WMO steps across the whole 37-yard disk.
        center: [-11815.0, -3174.0, -28.9],
        leash: 37.0,
        victory: "The Dark Portal stands silent.",
        foes: &[
            foe("Starving Snickerfang", 8050, 45, 4.6, 1.0),
            foe("Snickerfang Hyena", 2714, 49, 5.0, 1.15),
            foe("Black Slayer", 10824, 47, 5.0, 0.6),
            foe("Redstone Crystalhide", 798, 51, 3.6, 1.3),
            foe("Shadowsworn Cultist", 7838, 51, 3.8, 1.3),
            foe("Felbeast", 7949, 50, 4.8, 0.85),
            foe("Dreadmaul Mauler", 14401, 53, 3.6, 1.1),
            foe("Felhound", 1913, 54, 5.2, 1.0),
            foe("Felguard Sentry", 9017, 55, 4.2, 0.9),
            foe("Manahound", 6173, 60, 5.6, 1.15),
            giant("Lesser Infernal", 10906, 55, 3.4, 1.0),
            foe("Felguard Elite", 7970, 61, 4.4, 1.0),
            giant("Doomguard Commander", 4426, 61, 4.0, 1.1),
        ],
        bosses: &[
            foe("Akubar the Seer", 10920, 54, 4.4, 2.6),
            foe("Lord Azrethoc", 4426, 55, 4.6, 1.35),
            foe("Lord Hel'nurath", 14556, 62, 4.8, 1.65),
            giant("Teremus the Devourer", 6378, 60, 5.0, 0.55),
            foe("Lord Banehollow", 8611, 62, 4.8, 1.95),
            giant("Lord Kazzak", 12449, 63, 4.6, 0.75),
        ],
    },
    MapDef {
        name: "Gates of Ahn'Qiraj",
        zone: "Silithus",
        map: 1,
        // The sands before the Scarab Wall.
        center: [-8165.0, 1533.0, 4.2],
        leash: 68.0,
        victory: "The Qiraji retreat behind the Scarab Wall.",
        foes: &[
            foe("Sand Skitterer", 8014, 56, 5.0, 1.0),
            foe("Stonelash Scorpid", 15383, 55, 4.6, 1.6),
            foe("Dredge Striker", 15386, 56, 4.4, 1.0),
            foe("Twilight Avenger", 11811, 58, 4.0, 1.1),
            foe("Hive'Ashi Drone", 2303, 58, 5.4, 0.55),
            foe("Stonelash Flayer", 15385, 57, 4.8, 1.75),
            foe("Hive'Ashi Defender", 12153, 59, 4.2, 1.3),
            foe("Dust Stormer", 8715, 57, 4.6, 1.05),
            foe("Twilight Stonecaller", 11815, 59, 3.8, 1.1),
            foe("Hive'Zora Wasp", 11088, 59, 5.6, 0.6),
            foe("Hive'Zora Reaver", 11085, 60, 4.8, 1.0),
            foe("Hive'Regal Ambusher", 11106, 60, 5.2, 1.05),
            foe("Vekniss Wasp", 15335, 60, 5.6, 0.65),
            foe("Qiraji Gladiator", 15741, 61, 4.4, 0.75),
            foe("Vekniss Warrior", 15334, 61, 4.6, 1.15),
            giant("Obsidian Destroyer", 15343, 61, 3.8, 1.2),
            giant("Qiraji Champion", 15340, 63, 4.6, 0.95),
            giant("Anubisath Sentinel", 15347, 61, 4.0, 0.62),
        ],
        bosses: &[],
    },
    MapDef {
        name: "Un'Goro Crater",
        zone: "Kalimdor",
        map: 1,
        // The clearing along the southern edge of Lakkari Tar Pits.
        center: [-6909.0, -1601.0, -272.0],
        leash: 58.0,
        victory: "Even King Mosh has fallen.",
        foes: &[
            foe("Bloodpetal Lasher", 11634, 49, 3.6, 0.9),
            foe("Young Diemetradon", 8510, 48, 4.4, 0.55),
            foe("Ravasaur", 5242, 50, 5.4, 0.75),
            foe("Muculent Ooze", 11140, 50, 3.2, 1.4),
            foe("Ravasaur Hunter", 5292, 51, 5.6, 0.85),
            foe("Tar Beast", 1549, 51, 3.4, 1.0),
            foe("Bloodpetal Flayer", 11635, 52, 3.8, 1.05),
            foe("Primal Ooze", 4754, 52, 3.4, 1.6),
            foe("Gorishi Wasp", 11090, 53, 5.4, 0.55),
            foe("Pterrordax", 8411, 53, 5.2, 0.5),
            foe("Diemetradon", 8511, 52, 4.6, 0.7),
            foe("Glutinous Ooze", 1146, 54, 3.6, 1.8),
            foe("Tar Lurker", 9010, 54, 3.6, 1.15),
            foe("Scorching Elemental", 1070, 54, 4.2, 1.05),
            foe("Frenzied Pterrordax", 8412, 55, 5.6, 0.55),
            foe("Elder Diemetradon", 8512, 55, 4.6, 0.8),
            giant("Stegodon", 5241, 52, 3.8, 0.72),
            giant("Stone Guardian", 8395, 52, 3.6, 1.45),
            giant("Plated Stegodon", 5287, 54, 3.8, 0.78),
            giant("Devilsaur", 5239, 56, 5.0, 0.72),
        ],
        bosses: &[],
    },
    MapDef {
        name: "Gurubashi Arena",
        zone: "Stranglethorn Vale",
        map: 0,
        // The arena floor; the stands ring it.
        center: [-13205.0, 272.0, 21.9],
        leash: 23.0,
        victory: "The arena roars your name.",
        foes: &[
            foe("Shadowmaw Panther", 11452, 37, 5.6, 1.4),
            foe("Cold Eye Basilisk", 8797, 39, 3.8, 1.0),
            foe("Jungle Stalker", 11317, 40, 5.2, 0.8),
            foe("Elder Mistvale Gorilla", 838, 40, 4.0, 1.1),
            foe("Zanzil Zombie", 1065, 43, 3.4, 1.1),
            foe("Thrashtail Basilisk", 8802, 41, 4.0, 1.15),
            foe("Bloodsail Sea Dog", 796, 44, 4.0, 1.05),
            foe("Gurubashi Axe Thrower", 11074, 60, 4.2, 1.1),
            foe("Razzashi Serpent", 15182, 60, 4.8, 0.85),
            foe("Zulian Panther", 633, 60, 5.6, 1.6),
            foe("Gurubashi Headhunter", 11109, 60, 4.4, 1.15),
            foe("Bloodseeker Bat", 14562, 60, 5.6, 0.55),
            foe("Razzashi Raptor", 2571, 60, 5.6, 0.95),
            foe("Gurubashi Blood Drinker", 11080, 60, 4.2, 1.2),
            foe("Zulian Tiger", 11031, 61, 5.4, 1.8),
            foe("Hakkari Shadowcaster", 11229, 61, 4.0, 1.2),
            foe("Gurubashi Champion", 11100, 61, 4.4, 1.3),
            foe("Gurubashi Bat Rider", 15303, 62, 5.0, 0.6),
            giant("Gurubashi Berserker", 14832, 62, 4.0, 1.7),
        ],
        bosses: &[],
    },
    MapDef {
        name: "Elwynn Forest",
        zone: "Eastern Kingdoms",
        map: 0,
        // Open, level ground among Elwynn Forest's own creatures: no building or big prop near.
        center: [-9548.5, 115.0, 59.0],
        leash: 63.0,
        victory: "Elwynn Forest is safe once more.",
        foes: &[
            foe("Young Wolf", 447, 1, 5.4, 1.0),
            foe("Timber Wolf", 604, 2, 5.4, 1.0),
            foe("Defias Thug", 5035, 4, 4.2, 1.15),
            foe("Mangy Wolf", 903, 6, 5.4, 1.0),
            foe("Stonetusk Boar", 503, 6, 4.6, 1.0),
            foe("Kobold Tunneler", 139, 6, 4.2, 1.0),
            foe("Defias Cutpurse", 2361, 6, 4.2, 1.15),
            foe("Forest Spider", 382, 6, 4.2, 1.0),
            foe("Murloc", 617, 7, 4.2, 1.0),
            foe("Kobold Miner", 373, 7, 4.2, 1.0),
            foe("Murloc Streamrunner", 527, 7, 4.2, 1.0),
            foe("Rockhide Boar", 389, 8, 4.6, 1.0),
            foe("Gray Forest Wolf", 380, 8, 5.4, 1.0),
            foe("Defias Bandit", 2357, 9, 4.2, 1.15),
            giant("Young Forest Bear", 1006, 9, 4.6, 1.0),
            foe("Defias Rogue Wizard", 2359, 10, 3.8, 1.1),
        ],
        bosses: &[],
    },
    MapDef {
        name: "Durotar",
        zone: "Kalimdor",
        map: 1,
        // Open, level ground among Durotar's own creatures: no building or big prop near.
        center: [587.5, -4311.4, 19.0],
        leash: 150.0,
        victory: "Durotar is quiet again.",
        foes: &[
            foe("Vile Familiar", 1185, 4, 4.2, 1.0),
            foe("Felstalker", 850, 4, 4.2, 1.0),
            foe("Clattering Scorpid", 2486, 6, 4.6, 1.5),
            foe("Pygmy Surf Crawler", 1307, 6, 4.6, 1.0),
            foe("Dire Mottled Boar", 381, 7, 4.6, 1.0),
            foe("Razormane Quilboar", 1218, 7, 4.6, 1.0),
            foe("Armored Scorpid", 2487, 8, 4.6, 1.5),
            foe("Bloodtalon Taillasher", 1960, 8, 5.4, 0.85),
            foe("Razormane Scout", 1252, 8, 4.6, 1.0),
            foe("Dustwind Harpy", 3012, 8, 4.2, 1.0),
            foe("Dustwind Pillager", 6814, 8, 4.2, 1.0),
            foe("Razormane Dustrunner", 6088, 9, 4.6, 1.0),
            foe("Elder Mottled Boar", 193, 9, 4.6, 1.0),
            foe("Razormane Battleguard", 1964, 10, 4.6, 1.0),
            foe("Burning Blade Neophyte", 4186, 10, 3.8, 1.0),
            foe("Burning Blade Cultist", 4194, 11, 3.8, 1.0),
        ],
        bosses: &[
            foe("Geolord Mottle", 6113, 9, 4.6, 1.9),
            foe("Razormane Dustrunner", 6088, 9, 4.6, 1.9),
            foe("Razormane Battleguard", 1964, 10, 4.6, 1.9),
            foe("Burning Blade Neophyte", 4186, 10, 3.8, 1.9),
            foe("Death Flayer", 2491, 11, 4.6, 2.85),
            foe("Burning Blade Cultist", 4194, 11, 3.8, 1.9),
        ],
    },
    MapDef {
        name: "Teldrassil",
        zone: "Kalimdor",
        map: 1,
        // Open, level ground among Teldrassil's own creatures: no building or big prop near.
        center: [9737.5, 649.8, 1298.5],
        leash: 150.0,
        victory: "Teldrassil blooms again.",
        foes: &[
            foe("Young Nightsaber", 11454, 1, 5.4, 1.5),
            foe("Young Thistle Boar", 8869, 2, 4.6, 1.0),
            foe("Grell", 6806, 3, 4.2, 1.0),
            foe("Grellkin", 3023, 4, 4.2, 1.0),
            foe("Nightsaber", 6805, 6, 5.4, 1.5),
            foe("Strigid Owl", 10832, 6, 5.2, 1.0),
            foe("Webwood Lurker", 760, 6, 4.2, 1.0),
            foe("Timberling", 3033, 6, 4.2, 1.15),
            foe("Gnarlpine Gardener", 6799, 6, 3.8, 1.0),
            foe("Gnarlpine Warrior", 6800, 7, 4.2, 1.0),
            foe("Gnarlpine Ambusher", 3024, 7, 4.2, 1.0),
            foe("Vicious Grell", 6811, 7, 4.2, 1.0),
            foe("Gnarlpine Defender", 6801, 8, 4.2, 1.0),
            foe("Gnarlpine Shaman", 897, 8, 3.8, 1.0),
            foe("Timberling Bark Ripper", 6817, 8, 4.2, 1.15),
            foe("Gnarlpine Augur", 3024, 9, 3.8, 1.0),
        ],
        bosses: &[
            foe("Threggil", 904, 6, 4.2, 1.9),
            foe("Uruson", 6818, 7, 4.2, 1.9),
            foe("Gnarlpine Defender", 6801, 8, 4.2, 1.9),
            foe("Duskstalker", 11453, 9, 5.4, 2.85),
            foe("Oakenscowl", 2567, 9, 4.2, 2.18),
            foe("Gnarlpine Augur", 3024, 9, 3.8, 1.9),
        ],
    },
    MapDef {
        name: "Dun Morogh",
        zone: "Eastern Kingdoms",
        map: 0,
        // Open, level ground among Dun Morogh's own creatures: no building or big prop near.
        center: [-5400.8, -739.9, 396.7],
        leash: 150.0,
        victory: "Dun Morogh thaws in your wake.",
        foes: &[
            foe("Crag Boar", 607, 6, 4.6, 1.0),
            giant("Young Black Bear", 8843, 6, 4.6, 1.0),
            foe("Juvenile Snow Leopard", 748, 6, 5.4, 1.5),
            foe("Young Wendigo", 929, 6, 4.2, 1.0),
            foe("Wendigo", 950, 7, 4.2, 1.0),
            foe("Large Crag Boar", 381, 7, 4.6, 1.0),
            foe("Snow Tracker Wolf", 604, 7, 5.4, 1.0),
            foe("Snow Leopard", 954, 8, 5.4, 1.5),
            foe("Elder Crag Boar", 744, 8, 4.6, 1.0),
            foe("Winter Wolf", 785, 8, 5.4, 1.0),
            giant("Ice Claw Bear", 8840, 8, 4.6, 1.0),
            foe("Frostmane Seer", 5610, 9, 3.8, 1.2),
            foe("Frostmane Snowstrider", 5607, 9, 4.2, 1.2),
        ],
        bosses: &[
            foe("Edan the Howler", 931, 9, 4.2, 1.9),
            foe("Timber", 11422, 10, 5.4, 1.9),
            foe("Great Father Arctikus", 5625, 11, 4.2, 2.28),
            foe("Old Icebeard", 1050, 11, 4.2, 1.9),
            foe("Vagash", 1050, 11, 4.2, 1.9),
            giant("Bjarn", 913, 12, 4.6, 1.9),
        ],
    },
    MapDef {
        name: "Mulgore",
        zone: "Kalimdor",
        map: 1,
        // Open, level ground among Mulgore's own creatures: no building or big prop near.
        center: [-1809.9, -220.6, -8.4],
        leash: 150.0,
        victory: "Mulgore's herds roam free.",
        foes: &[
            foe("Plainstrider", 1219, 2, 5.4, 1.0),
            foe("Battleboar", 8869, 4, 4.6, 1.0),
            foe("Prairie Wolf", 1100, 6, 5.4, 1.0),
            foe("Palemane Tanner", 550, 6, 4.2, 1.0),
            foe("Venture Co. Hireling", 7243, 6, 4.2, 1.3),
            foe("Adult Plainstrider", 1220, 7, 5.4, 1.0),
            foe("Wiry Swoop", 1228, 7, 5.2, 0.8),
            foe("Venture Co. Laborer", 7244, 7, 4.2, 1.3),
            foe("Palemane Skinner", 1216, 7, 4.2, 1.0),
            foe("Prairie Stalker", 643, 8, 5.4, 1.0),
            foe("Flatland Cougar", 1059, 8, 5.4, 1.5),
            foe("Palemane Poacher", 1217, 8, 4.2, 1.0),
            foe("Venture Co. Taskmaster", 7246, 8, 4.2, 1.3),
            foe("Swoop", 1229, 9, 5.2, 0.8),
            foe("Elder Plainstrider", 1221, 9, 5.4, 1.0),
        ],
        bosses: &[
            foe("Prairie Stalker", 643, 8, 5.4, 1.9),
            foe("Mazzranache", 1961, 9, 5.4, 1.9),
            foe("Snagglespear", 275, 9, 4.2, 1.9),
            foe("Swoop", 1229, 9, 5.2, 1.52),
            foe("Elder Plainstrider", 1221, 9, 5.4, 1.9),
            foe("Ghost Howl", 720, 12, 5.4, 1.9),
        ],
    },
    MapDef {
        name: "Tirisfal Glades",
        zone: "Eastern Kingdoms",
        map: 0,
        // Open, level ground among Tirisfal Glades's own creatures: no building or big prop near.
        center: [1993.0, -153.3, 35.4],
        leash: 150.0,
        victory: "Tirisfal is at peace.",
        foes: &[
            foe("Decrepit Darkhound", 9021, 6, 4.2, 1.4),
            foe("Rotting Dead", 1200, 6, 3.6, 1.0),
            foe("Greater Duskbat", 4734, 7, 5.2, 0.8),
            foe("Ravaged Corpse", 1201, 7, 3.6, 1.0),
            foe("Rot Hide Graverobber", 10853, 7, 4.2, 1.0),
            foe("Rot Hide Gnoll", 10852, 7, 4.2, 1.0),
            foe("Rattlecage Soldier", 200, 7, 4.2, 1.2),
            foe("Cursed Darkhound", 9020, 8, 4.2, 1.4),
            foe("Rot Hide Mongrel", 847, 8, 4.2, 1.0),
            foe("Hungering Dead", 1202, 8, 3.6, 1.0),
            foe("Scarlet Missionary", 2468, 8, 3.8, 1.15),
            foe("Darkeye Bonecaster", 11398, 8, 3.8, 1.0),
            foe("Vampiric Duskbat", 8808, 9, 5.2, 0.8),
            foe("Scarlet Zealot", 2483, 9, 4.2, 1.1),
            foe("Shambling Horror", 1197, 9, 3.6, 1.0),
        ],
        bosses: &[
            foe("Farmer Solliden", 3535, 8, 4.2, 2.18),
            foe("Tormented Spirit", 9534, 9, 4.2, 1.52),
            foe("Bayne", 7892, 10, 4.2, 2.66),
            foe("Ressan the Needler", 9750, 11, 5.2, 1.52),
            foe("Fellicent's Shade", 5430, 12, 4.2, 1.9),
            foe("Gorefang", 11413, 13, 5.4, 1.9),
        ],
    },
    MapDef {
        name: "Westfall",
        zone: "Eastern Kingdoms",
        map: 0,
        // Open, level ground among Westfall's own creatures: no building or big prop near.
        center: [-10252.2, 1483.5, 41.6],
        leash: 150.0,
        victory: "Westfall's fields are safe.",
        foes: &[
            foe("Young Fleshripper", 410, 11, 5.2, 0.8),
            foe("Coyote", 643, 11, 5.4, 1.0),
            foe("Defias Smuggler", 4418, 12, 4.2, 1.15),
            giant("Harvest Golem", 367, 12, 3.6, 1.0),
            foe("Young Goretusk", 8871, 13, 4.6, 1.0),
            foe("Defias Trapper", 2331, 13, 4.2, 1.1),
            foe("Fleshripper", 2305, 14, 5.2, 0.8),
            foe("Goretusk", 3027, 15, 4.6, 1.0),
            giant("Harvest Watcher", 378, 15, 3.6, 1.0),
            foe("Riverpaw Brute", 384, 16, 4.2, 1.0),
            foe("Riverpaw Bandit", 383, 17, 4.2, 1.0),
            foe("Great Goretusk", 3035, 17, 4.6, 1.0),
            foe("Riverpaw Taskmaster", 376, 18, 4.2, 1.0),
            foe("Defias Highwayman", 2342, 18, 4.2, 1.15),
            foe("Pygmy Venom Web Spider", 958, 19, 4.6, 1.0),
            foe("Riverpaw Mystic", 502, 19, 3.8, 1.0),
        ],
        bosses: &[
            foe("Brainwashed Noble", 3267, 18, 4.2, 2.18),
            foe("Marisa du'Paige", 2355, 18, 4.2, 2.09),
            foe("Sergeant Brashclaw", 383, 18, 4.2, 1.9),
            foe("Klaven Mortwake", 5805, 23, 4.2, 2.18),
            foe("Lupos", 11412, 23, 5.4, 1.9),
            foe("Vultros", 507, 26, 5.2, 1.52),
        ],
    },
    MapDef {
        name: "Duskwood",
        zone: "Eastern Kingdoms",
        map: 0,
        // Open, level ground among Duskwood's own creatures: no building or big prop near.
        center: [-10051.8, -792.5, 35.5],
        leash: 62.0,
        victory: "Duskwood's curse lifts.",
        foes: &[
            foe("Pygmy Venom Web Spider", 958, 19, 4.6, 1.0),
            foe("Venom Web Spider", 955, 20, 4.6, 1.0),
            foe("Skeletal Warrior", 200, 22, 4.2, 1.2),
            foe("Green Recluse", 2541, 22, 4.6, 1.0),
            foe("Skeletal Mage", 9783, 23, 4.2, 1.0),
            foe("Young Black Ravager", 246, 24, 5.4, 1.0),
            foe("Skeletal Horror", 9786, 24, 3.6, 1.0),
            foe("Black Widow Hatchling", 368, 25, 4.6, 1.0),
            foe("Black Ravager", 741, 25, 5.4, 1.0),
            foe("Black Ravager Mastiff", 9562, 26, 5.4, 1.0),
            foe("Nightbane Worgen", 657, 27, 5.4, 1.0),
            foe("Nightbane Shadow Weaver", 203, 28, 5.4, 1.0),
            foe("Nightbane Dark Runner", 736, 29, 5.4, 1.0),
            foe("Nightbane Vile Fang", 522, 30, 5.4, 1.0),
            foe("Fetid Corpse", 559, 30, 3.6, 1.3),
            foe("Nightbane Tainted One", 1098, 31, 5.4, 1.0),
        ],
        bosses: &[],
    },
    MapDef {
        name: "Redridge Mountains",
        zone: "Eastern Kingdoms",
        map: 0,
        // Open, level ground among Redridge Mountains's own creatures: no building or big prop near.
        center: [-9199.8, -2767.5, 91.0],
        leash: 150.0,
        victory: "Redridge is safe once more.",
        foes: &[
            foe("Redridge Thrasher", 489, 15, 4.2, 1.0),
            foe("Redridge Mongrel", 487, 16, 4.2, 1.0),
            foe("Tarantula", 366, 16, 4.2, 1.0),
            foe("Great Goretusk", 3035, 17, 4.6, 1.0),
            foe("Redridge Poacher", 551, 17, 4.2, 1.0),
            foe("Murloc Shorestriker", 1305, 17, 4.2, 1.0),
            foe("Black Dragon Whelp", 387, 18, 4.2, 1.0),
            foe("Redridge Brute", 500, 18, 4.2, 1.0),
            foe("Redridge Mystic", 10789, 19, 3.8, 1.0),
            foe("Dire Condor", 490, 19, 5.2, 0.8),
            foe("Redridge Basher", 609, 20, 4.2, 1.0),
            foe("Greater Tarantula", 520, 20, 4.2, 1.0),
            foe("Redridge Drudger", 551, 21, 4.2, 1.0),
            foe("Blackrock Summoner", 6030, 23, 3.8, 1.0),
            foe("Blackrock Tracker", 6040, 24, 4.2, 1.0),
            foe("Blackrock Champion", 6044, 25, 4.2, 1.0),
        ],
        bosses: &[
            foe("Blackrock Hunter", 6031, 24, 4.2, 1.9),
            foe("Singe", 497, 24, 4.2, 1.9),
            foe("Tharil'zun", 6043, 24, 4.2, 1.9),
            foe("Blackrock Gladiator", 6042, 25, 4.2, 1.9),
            foe("Rohh the Silent", 10792, 26, 4.2, 1.9),
            foe("Kazon", 6041, 27, 4.2, 1.9),
        ],
    },
    MapDef {
        name: "Mount Hyjal",
        zone: "Kalimdor",
        map: 1,
        // A plateau below the World Tree.
        center: [5508.0, -3696.0, 1594.7],
        leash: 39.0,
        victory: "Nordrassil endures.",
        foes: &[
            foe("Cannibal Ghoul", 10626, 56, 4.6, 1.3),
            foe("Jadefire Rogue", 8575, 52, 5.2, 1.0),
            foe("Putrid Gargoyle", 7854, 56, 5.2, 0.85),
            foe("Death Cultist", 10391, 56, 3.8, 1.1),
            foe("Felbeast", 7949, 50, 4.8, 0.85),
            foe("Torn Screamer", 984, 57, 5.0, 0.7),
            foe("Necromancer", 10427, 57, 3.6, 1.15),
            foe("Jadefire Felsworn", 11334, 54, 4.8, 1.1),
            foe("Felhound", 1913, 54, 5.2, 1.0),
            foe("Nerubian Overseer", 14698, 58, 4.4, 0.95),
            foe("Felguard Sentry", 9017, 55, 4.2, 0.9),
            foe("Hate Shrieker", 10751, 58, 5.0, 0.8),
            foe("Hederine Manastalker", 6172, 58, 5.4, 1.15),
            giant("Lesser Infernal", 10906, 55, 3.4, 1.0),
            foe("Felguard Elite", 7970, 61, 4.4, 1.0),
            giant("Stitched Horror", 1693, 58, 3.6, 1.25),
            giant("Doomguard Commander", 4426, 61, 4.0, 1.1),
        ],
        bosses: &[
            foe("Prince Xavalis", 11335, 57, 5.0, 1.85),
            foe("Lady Hederine", 10925, 61, 4.8, 2.7),
            giant("Taerar", 15363, 63, 4.8, 0.5),
            giant("Lethon", 15365, 63, 4.8, 0.5),
            giant("Emeriss", 15366, 63, 4.8, 0.53),
            giant("Ysondre", 15364, 63, 4.8, 0.58),
        ],
    },
    MapDef {
        name: "Naxxramas",
        zone: "Eastern Plaguelands",
        map: 0,
        // Plaguewood, under the necropolis.
        center: [3113.0, -3786.0, 131.1],
        leash: 48.0,
        victory: "Kel'Thuzad's necropolis falls dark.",
        foes: &[
            foe("Scourge Soldier", 5231, 55, 4.4, 1.15),
            foe("Plagued Swine", 6121, 53, 5.0, 1.0),
            foe("Cannibal Ghoul", 10626, 56, 4.6, 1.3),
            foe("Cursed Mage", 11397, 55, 3.6, 0.95),
            foe("Putrid Gargoyle", 7854, 56, 5.2, 0.85),
            foe("Scourge Warder", 612, 56, 4.4, 1.2),
            foe("Death Cultist", 10391, 56, 3.8, 1.1),
            foe("Frenzied Plaguehound", 9022, 57, 5.6, 1.4),
            foe("Torn Screamer", 984, 57, 5.0, 0.7),
            foe("Necromancer", 10427, 57, 3.6, 1.15),
            foe("Carrion Devourer", 7900, 57, 4.0, 1.25),
            foe("Crypt Walker", 11178, 58, 4.6, 0.85),
            foe("Putrid Shrieker", 7855, 58, 5.4, 1.0),
            foe("Hate Shrieker", 10751, 58, 5.0, 0.8),
            foe("Ziggurat Protector", 10627, 59, 4.4, 1.6),
            foe("Deathknight", 16508, 60, 4.6, 1.75),
            giant("Stitched Horror", 1693, 58, 3.6, 1.25),
            giant("Slaughterhouse Protector", 7864, 60, 3.6, 1.3),
            giant("Death Lord", 10729, 61, 5.0, 1.05),
        ],
        bosses: &[],
    },
    MapDef {
        name: "Warsong Gulch",
        zone: "Ashenvale",
        map: 489,
        // Central meadow north of the Horde ramp.
        center: [1214.0, 1509.0, 306.3],
        leash: 61.0,
        victory: "The invasion of Warsong Gulch is broken.",
        foes: &[
            foe("Vile Familiar", 1185, 20, 4.6, 1.3),
            foe("Felstalker", 850, 21, 5.1, 0.85),
            foe("Doomguard", 1912, 22, 4.2, 0.55),
            foe("Felhound", 6172, 23, 4.4, 0.85),
            foe("Demon Guard", 433, 24, 4.3, 0.55),
            foe("Fel Flame", 9449, 25, 4.8, 0.7),
            foe("Fel Beast", 10193, 26, 4.2, 0.5),
            foe("Legion Guard", 4426, 27, 4.6, 0.55),
            foe("Felguard", 14255, 28, 4.4, 0.8),
            giant("Dreadlord", 8609, 29, 4.3, 0.8),
        ],
        bosses: &[],
    },
    MapDef {
        name: "Arathi Basin",
        zone: "Arathi Highlands",
        map: 529,
        // Dry bank west of the Blacksmith.
        center: [1018.0, 1224.0, -44.8],
        leash: 54.0,
        victory: "The highland farms are free again.",
        foes: &[
            foe("Wolf", 903, 30, 4.6, 1.25),
            foe("Boar", 503, 31, 5.1, 1.15),
            foe("Syndicate Bandit", 2357, 32, 4.2, 1.15),
            foe("Hyena", 2714, 33, 4.4, 1.15),
            foe("Forest Troll", 4575, 34, 4.3, 0.85),
            foe("Witherbark Scout", 4581, 35, 4.8, 0.75),
            foe("Witherbark Hunter", 4584, 36, 4.2, 0.75),
            foe("Boulderfist Brute", 1120, 37, 4.6, 0.8),
            foe("Witherbark Berserker", 4580, 38, 4.4, 1.0),
            giant("Boulderfist Ogre", 655, 39, 4.3, 1.05),
        ],
        bosses: &[],
    },
    MapDef {
        name: "Feralas",
        zone: "Kalimdor",
        map: 1,
        // Clearing outside Dire Maul.
        center: [-4317.0, 1295.0, 125.8],
        leash: 69.0,
        victory: "The paths to Dire Maul are clear.",
        foes: &[
            foe("Huntress", 1056, 35, 4.6, 1.42),
            foe("Feral Bear", 1006, 36, 5.1, 1.25),
            foe("Harpy", 3218, 37, 4.2, 1.15),
            foe("Satyr", 2016, 38, 4.4, 0.85),
            foe("Satyr Shadowcaller", 2017, 39, 4.3, 0.85),
            foe("Bog Beast", 2024, 40, 4.8, 0.75),
            foe("Wandering Ancient", 9592, 41, 4.2, 0.7),
            foe("Satyr Lord", 2020, 42, 4.6, 0.85),
            foe("Gordok Brute", 11570, 43, 4.4, 1.05),
            giant("Gordok Guard", 13132, 44, 4.3, 1.1),
        ],
        bosses: &[],
    },
    MapDef {
        name: "Scarlet Monastery",
        zone: "Tirisfal Glades",
        map: 0,
        // High ground beside the monastery, outside the WMO.
        center: [2894.0, -804.0, 154.0],
        leash: 60.0,
        victory: "The Scarlet bells have fallen silent.",
        foes: &[
            foe("Hound", 903, 35, 4.6, 1.25),
            foe("Hunting Wolf", 380, 36, 5.1, 1.25),
            foe("Scarlet Scout", 1023, 37, 4.2, 1.2),
            foe("Scarlet Sentry", 2044, 38, 4.4, 1.15),
            foe("Scarlet Zealot", 1023, 39, 4.3, 1.2),
            foe("Scarlet Priestess", 2047, 40, 4.8, 1.25),
            foe("Scarlet Knight", 1025, 41, 4.2, 1.1),
            foe("Scarlet Hunter", 2044, 42, 4.6, 1.15),
            foe("Scarlet Cleric", 10490, 43, 4.4, 1.42),
            giant("Scarlet Champion", 10545, 44, 4.3, 1.42),
        ],
        bosses: &[],
    },
    MapDef {
        name: "Alterac Valley",
        zone: "Alterac Mountains",
        map: 30,
        // Field of Strife.
        center: [-194.0, -293.0, 6.7],
        leash: 69.0,
        victory: "The pass lies open under clear skies.",
        foes: &[
            foe("Frostwolf", 11412, 50, 4.6, 1.25),
            foe("Winterax Scout", 742, 51, 5.1, 0.85),
            foe("Winterax Warrior", 636, 52, 4.2, 0.85),
            foe("Winterax Caster", 661, 53, 4.4, 0.85),
            foe("Snow Worgen", 523, 54, 4.3, 1.0),
            foe("Winterax Hunter", 743, 55, 4.8, 0.85),
            foe("Snowhowler", 523, 56, 4.2, 1.0),
            giant("Frost Giant", 12815, 57, 4.6, 0.42),
            foe("Frost Elemental", 10849, 58, 4.4, 1.05),
            giant("Crushridge Warlord", 11561, 59, 4.3, 1.1),
        ],
        bosses: &[],
    },
    MapDef {
        name: "Blackrock Mountain",
        zone: "Burning Steppes",
        map: 0,
        // Foot of the volcano, Burning Steppes side.
        center: [-8076.0, -1231.0, 133.9],
        leash: 65.0,
        victory: "The black dragonflight scatters.",
        foes: &[
            foe("Imp", 1185, 52, 4.6, 1.3),
            foe("Flamekin", 4607, 53, 5.1, 0.7),
            foe("Fel Flame", 9449, 54, 4.2, 0.7),
            foe("Blackrock Grunt", 9696, 55, 4.4, 0.95),
            foe("Dark Iron Dwarf", 7759, 56, 4.3, 1.42),
            foe("Blackrock Raider", 9691, 57, 4.8, 0.95),
            giant("Molten Giant", 9210, 58, 4.2, 0.42),
            foe("Flamewaker", 9944, 59, 4.6, 0.7),
            foe("Blackhand Guard", 9669, 60, 4.4, 1.25),
            giant("Obsidian Elemental", 12162, 61, 4.3, 0.42),
        ],
        bosses: &[],
    },
    MapDef {
        name: "Scholomance",
        zone: "Western Plaguelands",
        map: 0,
        // Caer Darrow island, outside the ruined keep.
        center: [1118.0, -2549.0, 59.2],
        leash: 29.0,
        victory: "The Cult of the Damned abandons Caer Darrow.",
        foes: &[
            foe("Skeleton", 370, 55, 4.6, 1.1),
            foe("Scourge Soldier", 5231, 56, 5.1, 1.1),
            foe("Cannibal Ghoul", 10626, 57, 4.2, 1.1),
            foe("Cursed Mage", 11397, 58, 4.4, 1.05),
            foe("Putrid Gargoyle", 7854, 59, 4.3, 0.75),
            foe("Scourge Warder", 612, 60, 4.8, 1.1),
            foe("Death Cultist", 10391, 61, 4.2, 1.15),
            foe("Plaguehound", 9022, 61, 4.6, 1.4),
            foe("Necromancer", 10427, 61, 4.4, 1.15),
            foe("Ziggurat Protector", 10627, 61, 4.3, 1.1),
            foe("Stitched Horror", 1693, 61, 4.0, 0.9),
            giant("Slaughterhouse Protector", 7864, 61, 4.2, 0.9),
        ],
        bosses: &[],
    },
    MapDef {
        name: "Stormwind Training Grounds",
        zone: "Stormwind City",
        map: 0,
        center: [-8826., 630., 94.09],
        leash: 14.,
        victory: "Practice complete.",
        foes: &[],
        bosses: &[],
    },
    MapDef {
        name: "Orgrimmar Training Grounds",
        zone: "Orgrimmar",
        map: 1,
        center: [1966., -4650., 23.46],
        leash: 17.,
        victory: "Practice complete.",
        foes: &[],
        bosses: &[],
    },
    MapDef {
        name: "Onyxia's Lair",
        zone: "Dustwallow Marsh",
        map: 1,
        // Wyrmbog clearing outside Onyxia's Lair cave.
        center: [-4760.0, -3500.0, 32.66],
        leash: 42.0,
        victory: "The Broodmother's flame goes out.",
        foes: &[
            foe("Onyxian Whelp", 387, 56, 5.2, 0.75),
            foe("Black Broodling", 397, 57, 5.4, 0.80),
            foe("Searing Whelp", 497, 58, 5.2, 0.85),
            foe("Black Wyrmkin", 8249, 59, 4.4, 1.05),
            foe("Wyrmbog Flamecaller", 8309, 59, 4.2, 1.10),
            foe("Black Dragonspawn", 12530, 60, 4.4, 1.15),
            foe("Scalebane Guard", 12889, 60, 4.5, 1.20),
            foe("Onyxian Warder", 10115, 61, 4.3, 1.05),
            foe("Brood Marshal", 14544, 61, 4.4, 1.10),
            giant("Wyrmbog Drake", 6369, 61, 4.8, 0.45),
            giant("Black Drake", 9231, 62, 4.8, 0.48),
            giant("Black Dragon", 8574, 62, 4.6, 0.36),
        ],
        bosses: &[
            foe("Onyxian Warder", 10115, 61, 4.6, 1.55),
            foe("Brood Marshal", 14544, 62, 4.7, 1.65),
            giant("Emberstrife", 6378, 62, 4.8, 0.56),
            giant("Dreadscale Matriarch", 8574, 63, 4.8, 0.40),
            giant("Onyxia", 8570, 63, 5.0, 0.42),
        ],
    },
];

/// A battleground's horde and bosses with their numbers.
pub(crate) struct Roster {
    pub enemies: Vec<EnemyDef>,
    pub bosses: Vec<EnemyDef>,
}

static ROSTERS: std::sync::LazyLock<Vec<Roster>> = std::sync::LazyLock::new(|| {
    MAPS.iter()
        .map(|m| {
            if m.foes.is_empty() {
                Roster {
                    enemies: ENEMIES.to_vec(),
                    bosses: BOSSES.to_vec(),
                }
            } else {
                Roster {
                    enemies: ladder(m.foes, ENEMIES),
                    bosses: super::gear::loot_table::zone(m.name)
                        .map(super::zones::bosses)
                        .unwrap_or_else(|| ladder(m.bosses, BOSSES)),
                }
            }
        })
        .collect()
});

pub(crate) fn roster(map: usize) -> &'static Roster {
    &ROSTERS[map.min(ROSTERS.len() - 1)]
}

/// Number a roster off a tuned ladder: each creature takes the health, damage and experience at
/// its own place along it, from the ladder's running peak so no later tier comes out softer.
fn ladder(foes: &[Foe], tuned: &[EnemyDef]) -> Vec<EnemyDef> {
    let mut peak = (0.0f32, 0.0f32, 0.0f32);
    let rungs: Vec<(f32, f32, f32)> = tuned
        .iter()
        .map(|d| {
            peak = (
                peak.0.max(d.hp),
                peak.1.max(d.damage),
                peak.2.max(d.xp as f32),
            );
            peak
        })
        .collect();
    let top = (rungs.len() - 1) as f32;
    foes.iter()
        .enumerate()
        .map(|(i, f)| {
            let t = if foes.len() > 1 {
                i as f32 / (foes.len() - 1) as f32 * top
            } else {
                0.0
            };
            let (lo, hi) = (rungs[t.floor() as usize], rungs[t.ceil() as usize]);
            let k = t.fract();
            let mix = |a: f32, b: f32| (a + (b - a) * k).round();
            EnemyDef {
                name: f.name,
                display: f.display,
                hp: mix(lo.0, hi.0),
                speed: f.speed,
                damage: mix(lo.1, hi.1),
                scale: f.scale,
                xp: mix(lo.2, hi.2) as u32,
                level: f.level,
                big: f.big,
            }
        })
        .collect()
}
