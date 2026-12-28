//! Auto-cast: every owned ability fires on its own cooldown at the targets its kind picks, with
//! the spell's own visuals; damage lands when its missile would.

use bevy::prelude::*;

use super::data::{self, AbilityDef, Effect, Kind};
use super::draft::Affixes;
use super::enemies::{self, Enemy, Loot};
use super::hero::{self, Hero};
use super::units::{self, flat, Fx, Marks, UnitSpec, COLOR_HEAL, COLOR_MELEE, COLOR_SPELL};
use super::{Rng, Run, RunEntity};
use crate::net::{FieldChanged, Guid, ObjectStore};

/// One blow landing on one enemy.
#[derive(Message, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Hit {
    /// Echoes deal real damage without triggering the next generation of echoes.
    pub secondary: bool,
    pub spell: u32,
    #[serde(with = "super::resume::id")]
    pub target: Entity,
    /// On resume a dead target has no live entity. Its queued blast still
    /// lands at the corpse, e.g. Seed of Corruption or a delayed Fireball.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_center: Option<[f32; 3]>,
    pub damage: f32,
    pub dot: f32,
    pub dot_dur: f32,
    #[serde(default)]
    pub dot_unit: f32,
    pub effect: Effect,
    pub mark: u32,
    pub mark_dur: f32,
    /// Also hits everything this close to the target, for less.
    pub splash: f32,
    pub crit: bool,
    pub color: u32,
}

impl Hit {
    pub fn direct(spell: u32, target: Entity, damage: f32, crit: bool) -> Self {
        Self {
            secondary: false,
            spell,
            target,
            saved_center: None,
            damage,
            dot: 0.0,
            dot_dur: 0.0,
            dot_unit: 0.,
            effect: Effect::None,
            mark: 0,
            mark_dur: 0.0,
            splash: 0.0,
            crit,
            color: COLOR_MELEE,
        }
    }
}

/// Hits in flight, by the run time they land.
#[derive(Resource, Default)]
pub(super) struct PendingHits(pub Vec<(f32, Hit)>);

/// Eviscerate spends the remaining poison stacks and leaves a pool at the victim.
fn poison_pool(cmd: &mut Commands, r: &mut Run, fx: &Fx, pos: Vec3, power: f32) {
    let stats = r.stats();
    let radius = 4. * stats.area;
    let e = if fx.enabled() {
        units::spawn_area_object(cmd, r.guid(), 28158, radius, pos)
    } else {
        cmd.spawn((RunEntity, Transform::from_translation(pos)))
            .id()
    };
    cmd.entity(e).insert(GroundArea {
        spell: 28158,
        damage: power * 0.12,
        dot: 0.,
        dot_dur: 0.,
        radius,
        left: 4. * (1. + stats.combat.duration),
        every: 0.5,
        next_tick: 0.25,
        effect: Effect::Slow(0.7, 1.),
        mark: 0,
        impact: 0,
    });
}

/// A ground spell's area, ticking on whatever stands in it.
#[derive(Component, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct GroundArea {
    spell: u32,
    damage: f32,
    dot: f32,
    dot_dur: f32,
    radius: f32,
    left: f32,
    every: f32,
    next_tick: f32,
    effect: Effect,
    mark: u32,
    /// The spell whose impact plays on each enemy a tick hits, 0 for none.
    impact: u32,
}

/// A triggered ground spell uses the same ticking and cleanup path as a learned one.
pub(super) fn trigger_area(
    commands: &mut Commands,
    run: &mut Run,
    fx: &mut Fx,
    caster: Entity,
    key: &str,
    center: Vec3,
    seconds: f32,
) {
    let d = data::ability(key);
    let stats = run.stats();
    let radius = d.radius * stats.area;
    fx.cast(caster, d.spell, &[], Some(center));
    let entity = if d.overhead || !fx.enabled() {
        commands
            .spawn((Transform::from_translation(center), RunEntity))
            .id()
    } else {
        units::spawn_area_object(commands, run.guid(), d.spell, radius, center)
    };
    commands.entity(entity).insert(GroundArea {
        spell: d.spell,
        damage: stats.skill_damage(d.damage) * 2.,
        dot: 0.,
        dot_dur: 0.,
        radius,
        left: seconds * (1. + stats.combat.duration),
        every: 1.,
        next_tick: 0.1,
        effect: d.effect,
        mark: d.mark,
        impact: if d.overhead { d.spell } else { 0 },
    });
}

#[derive(Component, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Totem {
    spell: u32,
    cast: u32,
    damage: f32,
    range: f32,
    radius: f32,
    left: f32,
    tick: f32,
    pulse: bool,
}

impl GroundArea {
    pub(super) fn restore(self, cmd: &mut Commands, run: &mut Run, at: Vec3, show: bool) {
        let e = if self.impact != 0 || !show {
            cmd.spawn((RunEntity, Transform::from_translation(at))).id()
        } else {
            units::spawn_area_object(cmd, run.guid(), self.spell, self.radius, at)
        };
        cmd.entity(e).insert(self);
    }
}
impl Totem {
    pub(super) fn restore(self, cmd: &mut Commands, run: &mut Run, at: Vec3) {
        let Some(def) = data::ABILITIES
            .iter()
            .find(|d| d.spell == self.spell && d.kind == Kind::Totem)
        else {
            return;
        };
        let e = units::spawn_unit(
            cmd,
            &UnitSpec {
                serial: run.guid(),
                display: def.totem.0,
                scale: 1.,
                level: 60,
                faction: units::FACTION_FRIENDLY,
                bytes0: 0,
                weapons: &[],
                sheath: 0,
            },
            at,
            0.,
        );
        cmd.entity(e).insert(self);
    }
}

#[derive(Clone, Copy)]
struct Foe {
    boss: bool,
    orb: bool,
    e: Entity,
    pos: Vec3,
    hp: f32,
    dist: f32,
    radius: f32,
}

/// The numbers one cast uses, from the ability's level and the hero's stats.
pub(super) struct Params {
    pub dmg: f32,
    pub dot: f32,
    pub count: usize,
    pub radius: f32,
    pub duration: f32,
    pub cooldown: f32,
}

impl Params {
    pub(super) fn for_owned(
        o: &super::Owned,
        stats: &super::Stats,
        bonuses: &super::RunBonuses,
    ) -> Self {
        Self::preview(o, stats, bonuses, 0.)
    }
    pub(super) fn preview(
        o: &super::Owned,
        stats: &super::Stats,
        bonuses: &super::RunBonuses,
        extra: f32,
    ) -> Self {
        let def = o.def;
        let quality = bonuses.extra(def.key) + extra + Affixes::percent(o.affixes.power);
        let mult = (o.damage_mult() + quality) * stats.might;
        let flat = if matches!(
            def.kind,
            Kind::Heal | Kind::Immune | Kind::Shield | Kind::Buff
        ) {
            0.
        } else {
            stats.combat.flat
        };
        let mut p = Params {
            dmg: (def.damage + if def.damage > 0. { flat } else { 0. }) * mult,
            dot: (def.dot
                + if def.dot > 0. {
                    flat * def.dot_flat
                } else {
                    0.
                })
                * mult,
            count: o.count() as usize + stats.combat.extra_targets,
            radius: o.radius(stats),
            duration: o.duration(),
            cooldown: o.base_cooldown(),
        };
        if def.damage == 0. && def.dot == 0. {
            p.duration += def.duration * quality;
        }
        super::talents::modify_cast(bonuses, def, &mut p);
        bonuses.gear.modify(def, &mut p);
        p.duration *= 1. + stats.combat.duration;
        if p.dot > 0. && p.duration > 6. {
            p.dot *= p.duration / 6.;
            p.duration = 6.;
        }
        let (interval, power) = super::math::cadence(
            p.cooldown * (1. - stats.combat.cooldown_cut),
            stats.haste + Affixes::percent(o.affixes.haste),
        );
        p.cooldown = interval;
        p.dmg *= power;
        p.dot *= power;
        p
    }
}

fn mark_secs(def: &AbilityDef, duration: f32) -> f32 {
    match def.effect {
        Effect::Slow(_, t) | Effect::Weaken(_, t) => t,
        Effect::Root(t) | Effect::Stun(t) | Effect::Fear(t) => t,
        _ if duration > 0.0 => duration,
        _ => 3.0,
    }
}

fn hit_for(def: &AbilityDef, p: &Params, target: Entity, damage: f32, crit: bool) -> Hit {
    Hit {
        secondary: false,
        spell: def.spell,
        target,
        saved_center: None,
        damage,
        dot: p.dot,
        dot_dur: p.duration,
        dot_unit: 0.,
        effect: def.effect,
        mark: def.mark,
        mark_dur: mark_secs(def, p.duration),
        splash: if matches!(def.kind, Kind::Bolt | Kind::Strike) {
            p.radius
        } else {
            0.0
        },
        crit,
        color: if def.kind == Kind::Melee {
            COLOR_MELEE
        } else {
            COLOR_SPELL
        },
    }
}

fn schedule(
    pending: &mut PendingHits,
    hits: &mut MessageWriter<Hit>,
    now: f32,
    delay: f32,
    hit: Hit,
) {
    if delay <= 0.0 {
        hits.write(hit);
    } else {
        pending.0.push((now + delay, hit));
    }
}

// Use a copy so a critical roll never changes the next skill in the same frame.
fn with_crit(mut stats: super::Stats, a: Affixes) -> super::Stats {
    if a.crit > 0 {
        stats.crit += Affixes::percent(a.crit);
        stats.combat.periodic_crit = true;
    }
    stats
}

fn roll(rng: &mut Rng, stats: &super::Stats, dmg: f32) -> (f32, bool) {
    stats.combat.roll(rng.f32(), stats.crit, dmg, None)
}

fn periodic(rng: &mut Rng, stats: &super::Stats, spell: u32, dmg: f32) -> (f32, bool) {
    let pain = super::styles::shadow_dot(spell);
    stats.combat.roll(
        rng.f32(),
        stats.crit,
        dmg * (1. + stats.combat.periodic_damage),
        Some(pain),
    )
}

fn nearest(foes: &[Foe], range: f32, n: usize) -> Vec<Foe> {
    foes.iter()
        .filter(|f| f.dist <= range + f.radius)
        .take(n)
        .copied()
        .collect()
}

fn toughest(foes: &[Foe], range: f32, n: usize) -> Vec<Foe> {
    let mut v: Vec<Foe> = foes
        .iter()
        .filter(|f| f.dist <= range + f.radius)
        .copied()
        .collect();
    v.sort_by(|a, b| b.orb.cmp(&a.orb).then_with(|| b.hp.total_cmp(&a.hp)));
    v.truncate(n);
    v
}

fn around(foes: &[Foe], center: Vec3, r: f32) -> Vec<Foe> {
    foes.iter()
        .filter(|f| flat(f.pos - center).length() <= r + f.radius * 0.5)
        .copied()
        .collect()
}

/// The point among the nearest enemies in range with the most others within `r` of it.
fn densest(foes: &[Foe], range: f32, r: f32) -> Option<Vec3> {
    let near: Vec<&Foe> = foes.iter().filter(|f| f.dist <= range).take(40).collect();
    near.iter()
        .map(|f| {
            (
                f.pos,
                near.iter()
                    .filter(|o| flat(o.pos - f.pos).length() <= r)
                    .count(),
            )
        })
        .max_by_key(|&(_, n)| n)
        .map(|(p, _)| p)
}

fn entities(foes: &[Foe]) -> Vec<Entity> {
    foes.iter().map(|f| f.e).collect()
}

pub(super) fn cast_abilities(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<Run>,
    mut rng: ResMut<Rng>,
    spells: Option<Res<crate::ui_action::Spells>>,
    hero: Query<(Entity, &Transform), With<Hero>>,
    enemies: Query<(Entity, &Transform, &Enemy)>,
    mut fx: Fx,
    mut pending: ResMut<PendingHits>,
    mut hits: MessageWriter<Hit>,
) {
    let dt = time.delta_secs();
    if run.dead_t.is_some() || dt <= 0.0 {
        return;
    }
    let Ok((me, htf)) = hero.single() else { return };
    let hpos = htf.translation;
    let stats = run.stats();
    let now = run.elapsed;
    let mut foes: Vec<Foe> = enemies
        .iter()
        .filter(|(_, _, e)| !e.dead)
        .map(|(e, tf, en)| Foe {
            boss: en.boss,
            orb: en.orb(),
            e,
            pos: tf.translation,
            hp: en.hp,
            dist: hero::reach(hpos, tf.translation),
            radius: en.radius,
        })
        .collect();
    foes.sort_by(|a, b| b.orb.cmp(&a.orb).then_with(|| a.dist.total_cmp(&b.dist)));
    let speed_of = |spell: u32| {
        spells
            .as_deref()
            .and_then(|s| s.catalog.get(spell))
            .map_or(0.0, |d| d.speed)
    };

    for i in 0..run.abilities.len() {
        run.abilities[i].cd -= dt;
        let spell = run.abilities[i].def.spell;
        let repeat = run.bonuses.echoes.get(&spell).is_some_and(|&t| now >= t);
        if repeat {
            run.bonuses.echoes.remove(&spell);
        } else if run.abilities[i].cd > 0.0 {
            continue;
        }
        let o = &run.abilities[i];
        let def = o.def;
        let stats = with_crit(stats, o.affixes);
        let support = |rng: &mut Rng| {
            // A support crit boosts this cast by 35%, including immunity's
            // duration. Unmodified support casts preserve the old RNG stream.
            if o.affixes.crit > 0 && rng.f32() < stats.crit {
                1.35
            } else {
                1.
            }
        };
        let p = Params::for_owned(o, &stats, &run.bonuses);
        let speed = speed_of(def.spell);
        let fired = match def.kind {
            Kind::Bolt | Kind::Strike | Kind::Melee => {
                let reach = if def.kind == Kind::Melee {
                    def.range + 0.5
                } else {
                    def.range
                };
                let targets = if matches!(
                    def.key,
                    "pyroblast" | "aimed_shot" | "exorcism" | "starfire"
                ) {
                    toughest(&foes, reach, p.count)
                } else {
                    nearest(&foes, reach, p.count)
                };
                if targets.is_empty() {
                    false
                } else {
                    if def.kind == Kind::Melee {
                        fx.swing(me, targets[0].e, p.dmg);
                        for f in &targets {
                            fx.impact(f.e, def.spell);
                        }
                    } else {
                        fx.cast(me, def.spell, &entities(&targets), None);
                    }
                    for f in &targets {
                        let (dmg, crit) = roll(&mut rng, &stats, p.dmg);
                        let delay = if speed > 0.0 { f.dist / speed } else { 0.0 };
                        schedule(
                            &mut pending,
                            &mut hits,
                            now,
                            delay,
                            hit_for(def, &p, f.e, dmg, crit),
                        );
                        // Mage Arcane 20pt (Presence of Mind): each Arcane Missile bounces to another foe for full damage.
                        if def.key == "arcane_missiles"
                            && run.bonuses.talents.has_node("mag_arc_20")
                        {
                            if let Some(other) = foes
                                .iter()
                                .filter(|o| o.e != f.e && flat(o.pos - f.pos).length() <= 14.)
                                .min_by(|a, b| {
                                    flat(a.pos - f.pos)
                                        .length()
                                        .total_cmp(&flat(b.pos - f.pos).length())
                                })
                            {
                                let mut bounce = Hit::direct(12043, other.e, dmg, crit);
                                bounce.secondary = true;
                                bounce.color = COLOR_SPELL;
                                schedule(&mut pending, &mut hits, now, delay + 0.14, bounce);
                            }
                        }
                    }
                    true
                }
            }
            Kind::Nova | Kind::Cone => {
                let mut targets = around(&foes, hpos, p.radius);
                if def.kind == Kind::Cone {
                    if let Some(first) = targets.first().copied() {
                        let aim = flat(first.pos - hpos).normalize_or_zero();
                        targets.retain(|f| {
                            let d = flat(f.pos - hpos);
                            d.length() < 2.0 || d.normalize_or_zero().dot(aim) >= 0.8
                        });
                    }
                }
                if targets.is_empty() {
                    false
                } else {
                    fx.cast(me, def.spell, &entities(&targets), None);
                    for f in &targets {
                        let (dmg, crit) = roll(&mut rng, &stats, p.dmg);
                        let delay = if speed > 0.0 { f.dist / speed } else { 0.0 };
                        schedule(
                            &mut pending,
                            &mut hits,
                            now,
                            delay,
                            hit_for(def, &p, f.e, dmg, crit),
                        );
                        // Mage Arcane 20pt (Presence of Mind): each Arcane Missile bounces to another foe for full damage.
                        if def.key == "arcane_missiles"
                            && run.bonuses.talents.has_node("mag_arc_20")
                        {
                            if let Some(other) = foes
                                .iter()
                                .filter(|o| o.e != f.e && flat(o.pos - f.pos).length() <= 14.)
                                .min_by(|a, b| {
                                    flat(a.pos - f.pos)
                                        .length()
                                        .total_cmp(&flat(b.pos - f.pos).length())
                                })
                            {
                                let mut bounce = Hit::direct(12043, other.e, dmg, crit);
                                bounce.secondary = true;
                                bounce.color = COLOR_SPELL;
                                schedule(&mut pending, &mut hits, now, delay + 0.14, bounce);
                            }
                        }
                    }
                    true
                }
            }
            Kind::Ground | Kind::GroundSelf => {
                let center = if def.kind == Kind::GroundSelf {
                    foes.first()
                        .filter(|f| f.dist <= p.radius + 4.0)
                        .map(|_| hpos)
                } else {
                    densest(&foes, def.range, p.radius)
                };
                match center {
                    None => false,
                    Some(center) => {
                        fx.cast(me, def.spell, &[], Some(center));
                        let area = if def.overhead || !fx.enabled() {
                            commands
                                .spawn((Transform::from_translation(center), RunEntity))
                                .id()
                        } else {
                            let serial = run.guid();
                            units::spawn_area_object(
                                &mut commands,
                                serial,
                                def.spell,
                                p.radius,
                                center,
                            )
                        };
                        let burst = def.duration <= 0.0;
                        commands.entity(area).insert(GroundArea {
                            spell: def.spell,
                            damage: p.dmg,
                            dot: p.dot,
                            dot_dur: if burst {
                                5.0 * (1. + stats.combat.duration)
                            } else {
                                0.0
                            },
                            radius: p.radius,
                            left: if burst { 1.5 } else { p.duration },
                            every: if burst { 0. } else { 1.0 },
                            next_tick: if burst { 0.0 } else { 0.4 },
                            effect: def.effect,
                            mark: def.mark,
                            impact: if def.overhead { def.spell } else { 0 },
                        });
                        true
                    }
                }
            }
            Kind::Chain => match nearest(&foes, def.range, 1).first().copied() {
                None => false,
                Some(first) => {
                    let mut chain = vec![first];
                    while chain.len() < p.count + 1 {
                        let last = chain[chain.len() - 1].pos;
                        let next = foes
                            .iter()
                            .filter(|f| !chain.iter().any(|c| c.e == f.e))
                            .filter(|f| flat(f.pos - last).length() <= p.radius)
                            .min_by(|a, b| {
                                flat(a.pos - last)
                                    .length()
                                    .total_cmp(&flat(b.pos - last).length())
                            });
                        match next {
                            Some(f) => chain.push(*f),
                            None => break,
                        }
                    }
                    fx.cast(me, def.spell, &entities(&chain), None);
                    let decay = if run.bonuses.talents.has_node("sha_ele_20") {
                        1.0f32
                    } else {
                        0.85f32
                    };
                    for (k, f) in chain.iter().enumerate() {
                        let (dmg, crit) = roll(&mut rng, &stats, p.dmg * decay.powi(k as i32));
                        schedule(
                            &mut pending,
                            &mut hits,
                            now,
                            0.08 * k as f32,
                            hit_for(def, &p, f.e, dmg, crit),
                        );
                    }
                    true
                }
            },
            Kind::Dot => {
                let mut pool: Vec<Foe> = foes
                    .iter()
                    .filter(|f| f.dist <= def.range)
                    .take(p.count * 3)
                    .copied()
                    .collect();
                if pool.is_empty() {
                    false
                } else {
                    let mut targets = Vec::with_capacity(p.count);
                    while targets.len() < p.count && !pool.is_empty() {
                        targets.push(pool.swap_remove(rng.index(pool.len())));
                    }
                    fx.cast(me, def.spell, &entities(&targets), None);
                    for f in &targets {
                        let delay = if speed > 0.0 { f.dist / speed } else { 0.0 };
                        schedule(
                            &mut pending,
                            &mut hits,
                            now,
                            delay,
                            hit_for(def, &p, f.e, 0.0, false),
                        );
                    }
                    true
                }
            }
            Kind::Aura => {
                let targets = around(&foes, hpos, p.radius);
                if targets.is_empty() {
                    false
                } else {
                    for f in targets.iter().take(6) {
                        fx.impact(f.e, def.spell);
                    }
                    for f in &targets {
                        let (dmg, crit) = roll(&mut rng, &stats, p.dmg);
                        hits.write(hit_for(def, &p, f.e, dmg, crit));
                    }
                    true
                }
            }
            Kind::Orbit => {
                let targets = nearest(&foes, p.radius, p.count);
                if targets.is_empty() {
                    false
                } else {
                    for f in &targets {
                        fx.impact(f.e, 403);
                        let (dmg, crit) = roll(&mut rng, &stats, p.dmg);
                        hits.write(hit_for(def, &p, f.e, dmg, crit));
                    }
                    true
                }
            }
            Kind::Shield => {
                run.shield = p.dmg * support(&mut rng);
                run.shield_t = p.duration;
                fx.cast(me, def.spell, &[me], None);
                true
            }
            Kind::Immune => {
                if foes.first().is_some_and(|f| f.dist <= 5.0) {
                    run.immune_t = p.duration * support(&mut rng);
                    fx.cast(me, def.spell, &[me], None);
                    true
                } else {
                    false
                }
            }
            Kind::Thorns => {
                if foes.first().is_some_and(|f| f.dist <= 8.0) {
                    run.thorns = p.dmg * support(&mut rng);
                    run.thorns_t = p.duration;
                    run.thorns_spell = def.spell;
                    fx.cast(me, def.spell, &[me], None);
                    true
                } else {
                    false
                }
            }
            Kind::Heal => {
                if run.hp < stats.max_hp * 0.85 {
                    let mult = support(&mut rng);
                    let heal = p.dmg * mult;
                    run.heals
                        .push((def.spell, heal / p.duration.max(1.), p.duration));
                    fx.cast(me, def.spell, &[me], None);
                    fx.number(me, heal, mult > 1., COLOR_HEAL);
                    true
                } else {
                    false
                }
            }
            Kind::Buff => {
                if foes.first().is_some_and(|f| f.dist <= 30.0) {
                    let mult = support(&mut rng);
                    let until = now + p.duration * mult;
                    let power = (def.damage * (1. + 0.08 * f32::from(o.level.saturating_sub(1)))
                        * (1. + Affixes::percent(o.affixes.power)))
                    .min(1.5);
                    match def.key {
                        "adrenaline_rush" => run.buff_haste = (power, until),
                        "demonic_empowerment" => run.buff_summon = (power, until),
                        _ => run.buff_might = (power, until),
                    }
                    fx.cast(me, def.spell, &[me], None);
                    true
                } else {
                    false
                }
            }
            Kind::Totem => {
                if foes
                    .first()
                    .is_some_and(|f| f.dist <= def.range.max(p.radius) + 6.0)
                {
                    fx.cast(me, def.spell, &[], None);
                    let a = rng.range(0.0, std::f32::consts::TAU);
                    let pos = hpos + Vec3::new(a.cos(), 0.0, a.sin()) * 2.0;
                    let serial = run.guid();
                    let totem = units::spawn_unit(
                        &mut commands,
                        &UnitSpec {
                            serial,
                            display: def.totem.0,
                            scale: 1.0,
                            level: 60,
                            faction: units::FACTION_FRIENDLY,
                            bytes0: 0,
                            weapons: &[],
                            sheath: 0,
                        },
                        pos,
                        0.0,
                    );
                    commands.entity(totem).insert(Totem {
                        spell: def.spell,
                        cast: def.totem.1,
                        damage: p.dmg,
                        range: def.range,
                        radius: p.radius,
                        left: p.duration,
                        tick: 0.3,
                        pulse: matches!(def.key, "magma_totem" | "fire_nova_totem"),
                    });
                    true
                } else {
                    false
                }
            }
        };
        // A free second cast gets its own target selection and effects.
        // Mage Arcane 30pt (Arcane Power) allows echoes to chain up to 3 extra consecutive times!
        if !repeat {
            run.abilities[i].cd = if fired { p.cooldown } else { 0.2 };
            run.bonuses.talents.echo_chain.remove(&spell);
            if fired && stats.combat.repeat > 0. && rng.f32() < stats.combat.repeat {
                run.bonuses.echoes.insert(spell, now + 0.12);
                run.bonuses.talents.echo_chain.insert(spell, 1);
            }
        } else if fired
            && run.bonuses.talents.has_node("mag_arc_30")
            && stats.combat.repeat > 0.
            && rng.f32() < stats.combat.repeat
        {
            let depth = run.bonuses.talents.echo_chain.get(&spell).copied().unwrap_or(1);
            if depth < 3 {
                run.bonuses.echoes.insert(spell, now + 0.12);
                run.bonuses.talents.echo_chain.insert(spell, depth + 1);
            } else {
                run.bonuses.talents.echo_chain.remove(&spell);
            }
        }
        if fired {
            // With the Wilds four-piece, spend otherwise unused missiles on a lone boss.
            if stats.combat.focus
                && matches!(
                    def.kind,
                    Kind::Bolt | Kind::Strike | Kind::Melee | Kind::Dot | Kind::Chain | Kind::Orbit
                )
            {
                let range = match def.kind {
                    Kind::Melee => def.range + 0.5,
                    Kind::Orbit => p.radius,
                    _ => def.range,
                };
                let mut available = foes.iter().filter(|f| f.dist <= range + f.radius);
                if let Some(boss) = available
                    .next()
                    .filter(|b| b.boss && available.next().is_none())
                {
                    let count = p.count + usize::from(def.kind == Kind::Chain);
                    for extra in 1..count {
                        let (amount, crit) = roll(&mut rng, &stats, p.dmg * 0.45);
                        let mut focus = hit_for(def, &p, boss.e, amount, crit);
                        focus.secondary = true;
                        focus.dot *= 0.45;
                        focus.splash = 0.;
                        let delay = if speed > 0. { boss.dist / speed } else { 0. };
                        pending.0.push((now + delay + extra as f32 * 0.045, focus));
                    }
                }
            }
            super::talents::after_cast(&mut run, def);
            super::gear::after_cast(
                &mut run,
                def,
                me,
                hpos,
                foes.iter().map(|f| (f.e, f.pos, f.dist)),
                &mut commands,
                &mut fx,
                &mut hits,
            );
        }
    }
}

/// Ground areas tick, and totems fight, until they run out.
#[allow(clippy::type_complexity)]
pub(super) fn tick_areas(
    mut commands: Commands,
    time: Res<Time>,
    run: Res<Run>,
    mut rng: ResMut<Rng>,
    spells: Option<Res<crate::ui_action::Spells>>,
    mut areas: Query<(Entity, &Transform, &mut GroundArea)>,
    mut totems: Query<(Entity, &Transform, &mut Totem), Without<GroundArea>>,
    enemies: Query<(Entity, &Transform, &Enemy), (Without<GroundArea>, Without<Totem>)>,
    mut fx: Fx,
    mut pending: ResMut<PendingHits>,
    mut hits: MessageWriter<Hit>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let stats = run.stats();
    let now = run.elapsed;
    let live: Vec<Foe> = enemies
        .iter()
        .filter(|(_, _, e)| !e.dead)
        .map(|(e, tf, en)| Foe {
            boss: en.boss,
            orb: en.orb(),
            e,
            pos: tf.translation,
            hp: en.hp,
            dist: 0.0,
            radius: en.radius,
        })
        .collect();

    for (e, tf, mut area) in &mut areas {
        area.left -= dt;
        area.next_tick -= dt;
        if area.next_tick <= 0.0 {
            let stats = with_crit(stats, run.affixes(area.spell));
            // Zero is a single burst. Keep the timer finite for suspended runs.
            if area.every == 0. {
                area.next_tick = area.left + 1.;
            } else {
                area.next_tick += area.every * stats.combat.period();
            }
            for (i, f) in around(&live, tf.translation, area.radius)
                .into_iter()
                .enumerate()
            {
                if area.impact != 0 && i < 4 {
                    fx.impact(f.e, area.impact);
                }
                let (dmg, crit) = if area.every == 0. {
                    roll(&mut rng, &stats, area.damage)
                } else {
                    periodic(&mut rng, &stats, area.spell, area.damage)
                };
                hits.write(Hit {
                    // The Eviscerate pool is a proc. It cannot feed fresh poison stacks.
                    secondary: area.spell == 28158,
                    spell: area.spell,
                    target: f.e,
                    saved_center: None,
                    damage: dmg,
                    dot: area.dot,
                    dot_dur: area.dot_dur,
                    dot_unit: 0.,
                    effect: area.effect,
                    mark: area.mark,
                    mark_dur: 1.5,
                    splash: 0.0,
                    crit,
                    color: COLOR_SPELL,
                });
            }
        }
        if area.left <= 0.0 {
            commands.entity(e).despawn();
        }
    }

    for (e, tf, mut totem) in &mut totems {
        totem.left -= dt;
        if totem.left <= 0.0 {
            commands
                .entity(e)
                .remove::<Totem>()
                .insert(benilla_world::model_fade::DespawnFade::default());
            continue;
        }
        totem.tick -= dt;
        if totem.tick > 0.0 {
            continue;
        }
        let pos = tf.translation;
        let stats = with_crit(stats, run.affixes(totem.spell));
        if totem.pulse {
            let targets = around(&live, pos, totem.radius);
            totem.tick = run.bonuses.talents.totem_period(2.0);
            if targets.is_empty() {
                continue;
            }
            fx.cast(e, totem.cast, &[], None);
            for f in &targets {
                let (dmg, crit) = roll(&mut rng, &stats, totem.damage);
                hits.write(Hit {
                    color: COLOR_SPELL,
                    ..Hit::direct(totem.spell, f.e, dmg, crit)
                });
            }
        } else {
            totem.tick = run.bonuses.talents.totem_period(1.0);
            let target = live
                .iter()
                .map(|f| (flat(f.pos - pos).length(), f))
                .filter(|(d, _)| *d <= totem.range)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((dist, f)) = target else { continue };
            fx.cast(e, totem.cast, &[f.e], None);
            let speed = spells
                .as_deref()
                .and_then(|s| s.catalog.get(totem.cast))
                .map_or(0.0, |d| d.speed);
            let delay = if speed > 0.0 { dist / speed } else { 0.0 };
            let (dmg, crit) = roll(&mut rng, &stats, totem.damage);
            schedule(
                &mut pending,
                &mut hits,
                now,
                delay,
                Hit {
                    color: COLOR_SPELL,
                    ..Hit::direct(totem.spell, f.e, dmg, crit)
                },
            );
        }
    }
}

/// Land every hit due: damage and its number, the over-time part, crowd control, the marks, and
/// death with its loot.
pub(super) fn apply_hits(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<Run>,
    mut pending: ResMut<PendingHits>,
    mut incoming: MessageReader<Hit>,
    mut feedback: Local<Feedback>,
    hero_pos: Query<&Transform, With<Hero>>,
    mut rng: ResMut<Rng>,
    mut enemies: Query<(
        Entity,
        &Guid,
        &Transform,
        &mut Enemy,
        &mut ObjectStore,
        &mut Marks,
    )>,
    mut fx: Fx,
    mut loot: MessageWriter<Loot>,
    mut fields: MessageWriter<FieldChanged>,
) {
    let dt = time.delta_secs();
    let now = run.elapsed;
    let mut due: Vec<Hit> = incoming.read().cloned().collect();
    let stats = run.stats();
    for (target, power) in run.retaliations.drain(..) {
        let mut reflected = Hit::direct(data::ability("thorns").spell, target, power, false);
        reflected.secondary = true;
        due.push(reflected);
    }
    pending.0.retain(|(t, h)| {
        if *t <= now {
            due.push(h.clone());
            false
        } else {
            true
        }
    });

    // Splash reaches the target's neighbours at seventy percent.
    let mut all = Vec::with_capacity(due.len());
    for mut h in due {
        run.bonuses.talents.splash(&mut h);
        run.bonuses.gear.spread(&mut h, &mut pending, now);
        if h.splash > 0.0 {
            let center = enemies
                .get(h.target)
                .ok()
                .map(|(_, _, tf, ..)| tf.translation)
                .or_else(|| h.saved_center.map(Vec3::from_array));
            if let Some(c) = center {
                for (e, _, tf, en, ..) in enemies.iter() {
                    if e != h.target && !en.dead && flat(tf.translation - c).length() <= h.splash {
                        all.push(Hit {
                            secondary: true,
                            target: e,
                            saved_center: None,
                            damage: h.damage * 0.7,
                            splash: 0.0,
                            mark: 0,
                            ..h.clone()
                        });
                    }
                }
            }
        }
        // Fire Blast copies an existing Ignite to neighbours. The source
        // already has that pool, so copying it back would double its damage.
        if !(h.secondary && h.spell == super::styles::IGNITE && h.splash > 0.) {
            all.push(Hit { splash: 0.0, ..h });
        }
    }

    use super::{styles, talents::Spec};
    let mut triggers = Vec::new();
    let primary = run.primary();
    let evolved = run
        .abilities
        .iter()
        .any(|o| run.evolved_pain(o.def, o.level));
    let empowered = run.bonuses.talents.empowered_shades();
    let mut infections = Vec::new();
    let mut kill =
        |commands: &mut Commands, run: &mut Run, e: Entity, pos: Vec3, en: &mut Enemy| {
            en.dead = true;
            en.hp = 0.0;
            if !en.dots.is_empty() && run.bonuses.talents.seed() {
                let mut burst = Hit::direct(
                    data::ability("corruption").spell,
                    e,
                    stats.skill_damage(30.),
                    false,
                );
                burst.secondary = true;
                // Death carries the infection on to the next group. Each victim dies once.
                burst.splash = 8. * stats.area;
                burst.dot = stats.skill_damage(8.);
                burst.dot_dur = 5. * (1. + stats.combat.duration);
                pending.0.push((run.elapsed, burst));
            }
            if !en.orb() && !en.dots.is_empty() {
                infections.push((pos, std::mem::take(&mut en.dots)));
            }
            enemies::mark_dying(commands, e);
            if en.orb() {
                return;
            }
            loot.write(Loot {
                pos,
                xp: en.xp,
                boss: en.boss,
                elite: en.elite,
                name: en.def.name,
            });
            run.kills += 1;
        };

    // A nova can hit hundreds of units. Keep the area effect and the full
    // simulation, with a sample of combat text and debuff visuals per beat.
    feedback.begin(now);
    let player = hero_pos.single().map_or(Vec3::ZERO, |t| t.translation);
    let mut faerie_jumps: Vec<Vec3> = Vec::new();
    for mut h in all {
        let Ok((e, guid, tf, mut en, mut store, mut marks)) = enemies.get_mut(h.target) else {
            continue;
        };
        if en.dead {
            continue;
        }
        if h.spell != styles::SHADE {
            if primary == Spec::Assassin && h.spell == 2098 && !h.secondary {
                let stored: f32 = en
                    .dots
                    .iter()
                    .filter(|d| d.spell == styles::POISON)
                    .map(|d| d.dps * d.left * 3.)
                    .sum();
                if stored > 0. {
                    en.dots.retain(|d| d.spell != styles::POISON);
                    h.damage += stored;
                    // An unprimed opener can poison, but a detonation must spend
                    // its stacks without immediately generating a replacement.
                    h.secondary = true;
                    poison_pool(&mut commands, &mut run, &fx, tf.translation, stored);
                }
            }
            if primary == Spec::Fire && h.spell == 2136 && !h.secondary {
                if let Some(d) = en.dots.iter().find(|d| d.spell == styles::IGNITE) {
                    let mut spread = Hit::direct(styles::IGNITE, e, 0., false);
                    spread.secondary = true;
                    spread.dot = d.dps;
                    spread.dot_unit = d.unit;
                    spread.dot_dur = d.left.max(2.);
                    spread.splash = 8. * stats.area;
                    triggers.push((now, spread));
                }
            }
            super::talents::impact(
                &mut run,
                &mut h,
                &mut en,
                tf.translation,
                hero::reach(player, tf.translation),
                &mut rng,
            );
            super::gear::impact(
                &mut run,
                &mut h,
                &mut en,
                hero::reach(player, tf.translation),
            );
        }
        let mut dmg = if h.spell == styles::SHADE {
            h.damage
        } else {
            h.damage
                * stats.combat.against(en.elite || en.boss)
                * if h.damage > 0. {
                    en.vulnerability.hit(now, stats.combat.vulnerability)
                } else {
                    1.
                }
        };
        if let Effect::Execute(threshold) = h.effect {
            if !en.boss && en.hp / en.max_hp <= threshold {
                dmg = dmg.max(en.hp);
            }
        }
        if dmg > 0.0 {
            let effective = dmg.min(en.hp);
            run.record_damage(h.spell, effective, h.crit);
            if stats.combat.leech > 0. {
                run.hp = (run.hp + effective * stats.combat.leech).min(stats.max_hp);
            }
            if !run.training {
                en.hp -= dmg;
            }
            fx.number(e, effective, h.crit, h.color);
            if let Effect::Drain(frac) = h.effect {
                let max = run.stats().max_hp;
                run.hp = (run.hp + effective * frac).min(max);
            }
        }
        if h.dot > 0.0 && h.dot_dur > 0.0 {
            en.add_dot(enemies::Dot {
                spell: h.spell,
                dps: h.dot,
                unit: h.dot_unit,
                left: h.dot_dur,
                tick: stats.combat.period(),
            });
            if evolved && h.spell == styles::PAIN {
                en.add_dot(enemies::Dot {
                    spell: styles::TOUCH,
                    dps: h.dot * styles::TOUCH_POWER,
                    unit: 0.,
                    left: h.dot_dur,
                    tick: stats.combat.period(),
                });
            }
        }
        if primary == Spec::Balance && h.spell == 5570 {
            en.weaken = 0.72;
            en.weaken_t = h.dot_dur.max(4.);
        }
        let boss = en.boss;
        match h.effect {
            Effect::Slow(m, t) => {
                let m = if boss { m.max(0.75) } else { m };
                en.slow = if en.slow_t > 0.0 { en.slow.min(m) } else { m };
                en.slow_t = en.slow_t.max(t);
            }
            Effect::Root(t) => en.root_t = en.root_t.max(if boss { t * 0.3 } else { t }),
            Effect::Stun(t) => en.stun_t = en.stun_t.max(if boss { t * 0.3 } else { t }),
            Effect::Fear(t) if !boss => en.fear_t = en.fear_t.max(t),
            Effect::Weaken(m, t) => {
                en.weaken = m;
                en.weaken_t = t;
            }
            _ => {}
        }
        if h.mark != 0 && fx.auras() && (en.boss || feedback.mark()) {
            marks.add(h.mark, h.mark_dur);
        }
        if en.hp <= 0.0 {
            let had_dot = !en.dots.is_empty();
            let was_marked = en.hunters_mark;
            if en.faerie_fire {
                faerie_jumps.push(tf.translation);
            }
            let max_hp = en.max_hp;
            kill(&mut commands, &mut run, e, tf.translation, &mut en);
            super::talents::on_kill(&mut run, tf.translation, max_hp, had_dot, was_marked, &mut rng);
            units::kill_unit(&mut store);
            marks.clear();
        }
        marks.flush(e, guid.0, &mut store, &mut fields);
    }

    // Integrate only the active part of the final frame, even when multiple ticks are due.
    for (e, guid, tf, mut en, mut store, mut marks) in &mut enemies {
        if en.dead || en.dots.is_empty() {
            continue;
        }
        let mut dealt = 0.0;
        let hp = en.hp;
        let mut elite = stats.combat.against(en.elite || en.boss);
        if en.dots.iter().any(|d| d.tick - dt.min(d.left) <= 0.0001) {
            elite *= en.vulnerability.hit(now, stats.combat.vulnerability);
        }
        let eclipse = primary == Spec::Balance
            && en.dots.iter().any(|d| d.spell == 5570)
            && en.dots.iter().any(|d| d.spell == 8921);
        let mut star = false;
        for d in &mut en.dots {
            d.tick -= dt.min(d.left);
            d.left -= dt;
            while d.tick <= 0.0001 && dealt < hp {
                d.tick += stats.combat.period() / if d.spell == styles::POISON { 3. } else { 1. };
                let shadow = primary == Spec::Shadow && styles::shadow_dot(d.spell);
                let mut tick_stats = with_crit(stats, run.affixes(d.spell));
                if shadow && empowered {
                    tick_stats.crit += 0.15;
                }
                let (power, crit) = periodic(&mut rng, &tick_stats, d.spell, d.dps * elite);
                let effective = power.min(hp - dealt);
                run.record_damage(d.spell, effective, crit);
                super::talents::on_dot_tick(&mut run, d.spell, &mut rng);
                if shadow {
                    if d.spell == styles::TOUCH {
                        run.hp = (run.hp + effective * styles::TOUCH_DRAIN).min(stats.max_hp);
                    }
                    if let Some(power) = run.shadow.release(d.spell, crit, empowered) {
                        run.projections.push((e, power));
                    }
                }
                fx.number(e, effective, crit, COLOR_SPELL);
                if eclipse && !star && d.spell == 8921 {
                    star = true;
                    fx.impact(e, 2912);
                    let mut starfall = Hit::direct(2912, e, stats.skill_damage(32.), false);
                    starfall.secondary = true;
                    starfall.splash = 4. * stats.area;
                    triggers.push((now + 0.15, starfall));
                }
                dealt += power;
            }
        }
        en.dots.retain(|d| d.left > 0.0);
        if dealt > 0.0 {
            if stats.combat.leech > 0. {
                run.hp = (run.hp + dealt.min(hp) * stats.combat.leech).min(stats.max_hp);
            }
            if !run.training {
                en.hp -= dealt;
            }
            if en.hp <= 0.0 {
                let max_hp = en.max_hp;
                let was_marked = en.hunters_mark;
                if en.faerie_fire {
                    faerie_jumps.push(tf.translation);
                }
                kill(&mut commands, &mut run, e, tf.translation, &mut en);
                super::talents::on_kill(&mut run, tf.translation, max_hp, true, was_marked, &mut rng);
                units::kill_unit(&mut store);
                marks.clear();
                marks.flush(e, guid.0, &mut store, &mut fields);
            }
        }
    }
    // Resolve after *all* direct and periodic deaths in this frame. A single
    // recipient conserves the pool, avoids recursive proc chains and prevents
    // an about-to-die neighbour from swallowing the transfer.
    let contagion = run.bonuses.talents.has_node("wlk_aff_20");
    let spread_r = if contagion { 14.0 } else { 7.5 };
    for (pos, dots) in infections {
        let recipient = enemies
            .iter()
            .filter(|(_, _, _, en, ..)| !en.dead && !en.orb() && en.hp > 0.)
            .map(|(id, _, tf, ..)| (id, flat(tf.translation - pos).length_squared()))
            .filter(|(_, sq)| *sq <= spread_r * spread_r)
            .min_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
        if let Some((id, _)) = recipient {
            let (_, _, _, mut en, ..) = enemies.get_mut(id).unwrap();
            for mut d in dots {
                d.left = if contagion { d.left.max(6.) } else { 5. };
                en.add_dot(d);
            }
        }
    }
    for pos in faerie_jumps {
        let recipient = enemies
            .iter()
            .filter(|(_, _, _, en, ..)| !en.dead && !en.orb() && en.hp > 0. && !en.faerie_fire)
            .map(|(id, _, tf, ..)| (id, flat(tf.translation - pos).length_squared()))
            .filter(|(_, sq)| *sq <= 16. * 16.)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((id, _)) = recipient {
            if let Ok((_, _, _, mut en, ..)) = enemies.get_mut(id) {
                en.faerie_fire = true;
            }
        }
    }
    pending.0.extend(triggers);
}

/// Render limits are independent of the damage ledger. A new run rewinds the clock.
#[derive(Default)]
pub(super) struct Feedback {
    beat: f32,
    marks: u8,
}
impl Feedback {
    fn begin(&mut self, now: f32) {
        if now < self.beat || now - self.beat >= 0.125 || now == 0. {
            *self = Self {
                beat: now,
                ..default()
            };
        }
    }
    fn mark(&mut self) -> bool {
        if self.marks >= 5 {
            return false;
        }
        self.marks += 1;
        true
    }
}

#[cfg(test)]
pub(super) mod tests;
