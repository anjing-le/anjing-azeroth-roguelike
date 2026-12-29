//! The horde, contact damage, kill experience and physical loot.

use std::collections::{HashMap, VecDeque};

use crate::survivors::zones::ground::Ground;
use benilla_world::rig_anim::GlobalSeqDrive;
use bevy::prelude::*;

use super::abilities::Hit;
use super::data::{self, EnemyDef};
use super::hero::{self, Hero, HERO_RADIUS};
use super::units::{self, flat, yaw_toward, Fx, Marks, UnitSpec, COLOR_HURT};
use super::{chest, Notice, Rng, Run, Selection};
use crate::creature_anim::{move_flags, MovementState};
use crate::net::{FieldChanged, Guid, ObjectStore};

#[derive(Component, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Enemy {
    #[serde(with = "super::resume::enemy")]
    pub def: &'static EnemyDef,
    pub hp: f32,
    pub max_hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub radius: f32,
    pub xp: u32,
    pub boss: bool,
    pub elite: bool,
    pub attack_cd: f32,
    pub slow: f32,
    pub slow_t: f32,
    pub root_t: f32,
    pub stun_t: f32,
    pub fear_t: f32,
    pub weaken: f32,
    pub weaken_t: f32,
    pub dots: Vec<Dot>,
    pub exposed_until: f32,
    #[serde(default)]
    pub sheep_until: f32,
    #[serde(default)]
    pub hunters_mark: bool,
    #[serde(default)]
    pub faerie_fire: bool,
    pub vulnerability: super::math::Vulnerability,
    pub bolstered: u8,
    pub dead: bool,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Dot {
    pub spell: u32,
    pub dps: f32,
    /// Highest single application, carried unchanged across death transfers.
    #[serde(default)]
    pub unit: f32,
    pub left: f32,
    pub tick: f32,
}

/// A corpse playing its death before it fades.
#[derive(Component)]
pub(super) struct Dying(f32);

#[derive(Resource, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Spawner {
    timer: f32,
    elites: f32,
    pub orb: f32,
}
impl Default for Spawner {
    fn default() -> Self {
        Self {
            timer: 0.,
            elites: 0.,
            orb: 7.,
        }
    }
}

/// An enemy died here, worth this much.
#[derive(Message, Clone, Copy)]
pub(super) struct Loot {
    pub pos: Vec3,
    pub xp: u32,
    pub boss: bool,
    pub elite: bool,
    pub name: &'static str,
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(super) enum GemKind {
    Heal(f32),
    Relic(bool),
    Gold(u32),
}

#[derive(Component, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Gem {
    pub kind: GemKind,
    pub pulled: bool,
    speed: f32,
}

/// Local GameObjectDisplayInfo. GoldPileSmall01 measures 1.94 yd across unscaled.
pub(super) fn look_for(kind: GemKind) -> (u32, f32) {
    match kind {
        GemKind::Gold(_) => (2614, 0.44),
        GemKind::Heal(_) => (114, 2.5),
        GemKind::Relic(_) => (1307, 1.8),
    }
}

/// Body radius: the big beasts need more room.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rank {
    Normal,
    Elite,
    Boss,
    Lord,
    Orb,
    Practice(bool),
}
pub(super) static ORB: EnemyDef = EnemyDef {
    name: "Explosive",
    display: 6148,
    hp: 20.,
    speed: 0.,
    damage: 40.,
    scale: 0.60,
    xp: 0,
    level: 1,
    big: false,
};
impl Enemy {
    /// One ticking pool per spell. Refreshing a pool never postpones its next
    /// tick and an inherited pool cannot become the basis of a larger cap.
    pub fn add_dot(&mut self, mut dot: Dot) {
        if dot.left <= 0. || dot.dps <= 0. {
            return;
        }
        if dot.left > 6. {
            dot.dps *= dot.left / 6.;
            dot.left = 6.;
        }
        if dot.unit <= 0. {
            dot.unit = dot.dps;
        }
        if let Some(pool) = self.dots.iter_mut().find(|d| d.spell == dot.spell) {
            pool.unit = pool.unit.max(dot.unit);
            pool.dps = (pool.dps + dot.dps).min(8. * pool.unit);
            pool.left = pool.left.max(dot.left);
            pool.tick = pool.tick.min(dot.tick);
        } else {
            dot.dps = dot.dps.min(8. * dot.unit);
            self.dots.push(dot);
        }
    }

    pub fn orb(&self) -> bool {
        std::ptr::eq(self.def, &ORB)
    }
    pub fn bolster(&mut self) {
        if self.orb() || self.dead || self.bolstered >= 5 {
            return;
        }
        self.bolstered += 1;
        self.max_hp *= 1.08;
        self.hp *= 1.08;
        self.damage *= 1.10;
    }
}

pub(super) fn spawn_enemy(
    commands: &mut Commands,
    run: &mut Run,
    def: &'static EnemyDef,
    pos: Vec3,
    hero: Vec3,
    rank: Rank,
) -> Entity {
    let rules = run.rules();
    let elapsed = run.clock();
    let boss = matches!(rank, Rank::Lord | Rank::Boss | Rank::Practice(true));
    let elite = rank == Rank::Elite;
    let orb = rank == Rank::Orb;
    let growth = if matches!(rank, Rank::Normal | Rank::Elite) {
        growth(run)
    } else {
        Growth {
            hp: data::hp_scale(elapsed),
            damage: data::damage_scale(elapsed),
            speed: 1.,
            elite: 0.,
        }
    };
    let scale = def.scale * if elite { 1.28 } else { 1. };
    let e = units::spawn_unit(
        commands,
        &UnitSpec {
            serial: run.guid(),
            display: def.display,
            scale,
            level: def.level,
            faction: units::FACTION_MONSTER,
            bytes0: 1 << 8,
            weapons: &[],
            sheath: 0,
        },
        pos,
        yaw_toward(hero - pos),
    );
    let region = run.journey.zone as f32;
    let hp = if orb {
        def.hp * (1. + region * 0.04)
    } else {
        def.hp * growth.hp * rules.hp * (1. + region * 0.055) * if elite { 2.25 } else { 1. }
    };
    let damage = def.damage
        * growth.damage
        * rules.damage
        * (1. + region * 0.028)
        * if elite { 1.22 } else { 1. };
    commands.entity(e).insert((
        Enemy {
            def,
            hp,
            max_hp: hp,
            speed: def.speed * rules.speed * growth.speed,
            damage,
            radius: if boss {
                if rank == Rank::Lord {
                    1.7
                } else {
                    1.3
                }
            } else {
                (if def.big { 1.1 } else { 0.6 }) * scale
            },
            xp: def.xp * if elite { 3 } else { 1 },
            boss,
            elite,
            attack_cd: 0.5,
            slow: 1.,
            slow_t: 0.,
            root_t: 0.,
            stun_t: 0.,
            fear_t: 0.,
            weaken: 1.,
            weaken_t: 0.,
            dots: Vec::new(),
            exposed_until: 0.,
            sheep_until: 0.,
            hunters_mark: false,
            faerie_fire: false,
            vulnerability: default(),
            dead: false,
            bolstered: 0,
        },
        Marks::debuffs(),
    ));
    if elite && super::rare::index(def.name).is_some() {
        commands.entity(e).insert(super::minimap::RareStar);
    }
    if boss && !matches!(rank, Rank::Practice(_)) {
        commands.entity(e).insert(super::zones::combat::Boss::new(
            rank == Rank::Lord,
            run.journey.floor,
            data::roster(run.arena_index())
                .bosses
                .iter()
                .rev()
                .nth(1)
                .is_some_and(|b| b.name == def.name),
        ));
    }
    e
}

pub(super) fn ground(world: &Ground, mut p: Vec3, fallback: f32) -> Vec3 {
    p.y = world.terrain_height_under(p).unwrap_or(fallback);
    p
}

/// Heroes, enemies and loot share one walkable disk. Separation at its rim
/// must not push a boss (and the keys to the next region) out of reach.
fn confine(arena: &data::MapDef, p: Vec3) -> Vec3 {
    inside(arena, p, 0.)
}

pub(super) fn inside(arena: &data::MapDef, mut p: Vec3, margin: f32) -> Vec3 {
    let center = hero::arena(arena);
    let offset = flat(p - center).clamp_length_max((arena.leash - margin).max(0.));
    p.x = center.x + offset.x;
    p.z = center.z + offset.z;
    p
}

/// Rotate a blocked approach around the player. In a small arena a 34 yard spawn
/// could land behind the stands or in the lake.
pub(super) fn around(world: &Ground, arena: &data::MapDef, h: Vec3, angle: f32, r: f32) -> Vec3 {
    let center = hero::arena(arena);
    let distance = (r * (arena.leash / 39.).clamp(0.60, 1.)).min(arena.leash * 0.85);
    let mut best = h;
    let mut loss = f32::MAX;
    for k in [0., 1., -1., 2., -2., 3., -3., 4.] {
        let a = angle + k * std::f32::consts::FRAC_PI_4;
        let raw = h + Vec3::new(a.cos(), 0., a.sin()) * distance;
        let p = ground(world, confine(arena, raw), h.y);
        let cost = (p.y - h.y).abs() + ((flat(raw - center).length() - arena.leash).max(0.) * 3.);
        if cost < loss {
            best = p;
            loss = cost;
        }
        if cost < 5. {
            break;
        }
    }
    ground(world, confine(arena, best), best.y)
}

pub(super) const SLAUGHTER: f32 = 28.;

/// One sample per killing frame on the simulation clock. Pausing and restoring
/// cannot age the window. Slaughter spends a separate meter on elite waves.
#[derive(Default, Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct KillWindow {
    samples: VecDeque<(f32, u32)>,
    total: u32,
}

impl KillWindow {
    fn advance(&mut self, now: f32, kills: u32) {
        while self.samples.front().is_some_and(|(at, _)| now - at >= 20.) {
            self.total = self
                .total
                .saturating_sub(self.samples.pop_front().unwrap().1);
        }
        if kills > 0 {
            self.total = self.total.saturating_add(kills);
            self.samples.push_back((now, kills));
        }
    }
}

struct Growth {
    hp: f32,
    damage: f32,
    speed: f32,
    elite: f32,
}

// Apply once, on spawn. Diminishing returns keep exceptional builds from
// permanently outrunning the player or triggering a runaway elite feedback loop.
fn growth(r: &Run) -> Growth {
    let t = data::progress(r.clock());
    let levels = r.level.saturating_sub(1) as f32;
    let level = levels / (levels + 30.);
    let kps = r.journey.pace.total as f32 / 20.;
    let pace = kps / (kps + 5.);
    Growth {
        hp: (1. + 1.2 * t + 0.9 * t * t) * (1. + 0.72 * level + 0.68 * pace),
        damage: (1. + 1.05 * t) * (1. + 0.35 * level + 0.32 * pace),
        speed: 1. + 0.08 * t + 0.095 * level + 0.10 * pace,
        elite: (elite_rate(r.journey.floor) + 0.032 * t + 0.045 * level + 0.075 * pace).min(0.46),
    }
}

fn target(run: &Run) -> usize {
    let f = run.journey.floor;
    data::target_alive(run.clock()) + (f.min(12) * 10) as usize
}
fn elite_rate(f: u32) -> f32 {
    0.018 + 0.014 * f.min(12) as f32 + if f >= 5 { 0.12 } else { 0. }
}

/// Boss times never slip with the kill rate. The meter advances separate elite
/// waves. Limit each regular refill to eight units and retain fractional time.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_enemies(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<Run>,
    mut rng: ResMut<Rng>,
    mut spawner: ResMut<Spawner>,
    selection: Res<Selection>,
    lang: Option<Res<super::i18n::Locale>>,
    hero: Query<&Transform, With<Hero>>,
    enemies: Query<&Enemy>,
    world: Ground,
) {
    let Ok(h) = hero.single() else { return };
    if run.dead_t.is_some() || run.training || run.awaiting_move {
        return;
    }
    let h = h.translation;
    let elapsed = run.clock();
    let floor = run.journey.floor;
    let now = run.elapsed;
    run.journey.pace.advance(now, 0);
    let roster = data::roster(selection.map);
    let pool = data::wave_pool(elapsed, roster.enemies.len());
    let arena = selection.map_def();
    super::rare::encounter(&mut commands, &mut run, &mut rng, &world, arena, h);
    let dt = time.delta_secs();
    let at = |a, d| around(&world, arena, h, a, d);
    let mut announce = |index: usize, a: f32, lord: bool, run: &mut Run| {
        let def = &roster.bosses[index];
        let p = at(a, 23.);
        spawn_enemy(
            &mut commands,
            run,
            def,
            p,
            h,
            if lord { Rank::Lord } else { Rank::Boss },
        );
        run.sounds.arrival(def.name);
        run.alert(Notice::Approaching(def.name));
        let locale = lang.as_deref().copied().unwrap_or_default();
        if let Some(yell) = super::i18n::boss_yell(def.name, locale) {
            let speaker = locale.text(def.name, super::i18n::boss(def.name));
            run.push_chat_line(
                format!("[{speaker}] {yell}"),
                Color::srgb(1.0, 0.28, 0.22),
            );
        }
        info!("survivors: {} at {:.1}s, floor {floor}", def.name, elapsed);
    };
    if floor > 0 {
        if !run.journey.sent && run.elapsed - run.journey.floor_began >= 1. {
            let a = rng.range(0., std::f32::consts::TAU);
            let last = roster.bosses.len() - 1;
            announce(last, a, true, &mut run);
            if floor >= 3 {
                announce(last - 1, a + std::f32::consts::PI, true, &mut run);
            }
            run.journey.sent = true;
        }
    } else {
        let due = super::zones::due(elapsed).min(roster.bosses.len() as u32);
        while run.bosses < due {
            let index = run.bosses as usize;
            announce(
                index,
                rng.range(0., std::f32::consts::TAU),
                index == 4,
                &mut run,
            );
            run.bosses += 1;
        }
    }
    let due = super::zones::rings(elapsed);
    if floor == 0 && run.rings < due {
        run.rings = due;
        let n = if arena.map == 209 && due == 4 {
            100
        } else {
            26 + (data::progress(elapsed) * 46.) as usize
        };
        for i in 0..n {
            let p = at(i as f32 / n as f32 * std::f32::consts::TAU, 23.);
            spawn_enemy(
                &mut commands,
                &mut run,
                &roster.enemies[pool[0]],
                p,
                h,
                Rank::Normal,
            );
        }
        run.announce(Notice::Surrounded, 2.);
    }

    spawner.elites -= dt;
    let rush = run.journey.slaughter >= SLAUGHTER;
    if rush && spawner.elites <= 0. || floor >= 5 && spawner.elites <= -9. {
        if rush {
            run.journey.slaughter = (run.journey.slaughter - SLAUGHTER).max(0.);
        }
        run.journey.packs += 1;
        spawner.elites = if floor >= 5 { 3. } else { 5. };
        let a = rng.range(0., std::f32::consts::TAU);
        for k in 0..if floor >= 5 { 9 } else { 4 } {
            let p = at(a + k as f32 * 0.14, 16. + (k % 3) as f32);
            spawn_enemy(
                &mut commands,
                &mut run,
                &roster.enemies[pool[2]],
                p,
                h,
                Rank::Elite,
            );
        }
        if run.banners.is_empty() {
            run.announce(Notice::Slaughter, 1.4);
        }
    }
    run.journey.slaughter = (run.journey.slaughter - 1.1 * dt).max(0.);
    spawner.timer -= dt;
    if spawner.timer > 0. {
        return;
    }
    spawner.timer = (spawner.timer + 0.08).max(0.);
    let alive = enemies.iter().filter(|e| !e.dead).count();
    let capacity = (target(&run) as f32 * (arena.leash / 39.).clamp(0.72, 1.)).ceil() as usize;
    let deficit = capacity.saturating_sub(alive);
    let n = deficit.min(8);
    let elite = growth(&run).elite;
    for _ in 0..n {
        let def = &roster.enemies[pool[rng.index(pool.len())]];
        let p = at(rng.range(0., std::f32::consts::TAU), rng.range(25., 34.));
        let rank = if rng.f32() < elite {
            Rank::Elite
        } else {
            Rank::Normal
        };
        spawn_enemy(&mut commands, &mut run, def, p, h, rank);
    }
}

#[derive(Default)]
pub(super) struct Neighbors {
    bodies: Vec<(Entity, Vec3, f32)>,
    heads: HashMap<(i32, i32), usize>,
    previous: Vec<usize>,
    pushes: HashMap<Entity, Vec3>,
}

/// The chase: straight at the hero, pushed apart from each other, stopped by crowd control, and
/// swinging when in reach.
#[allow(clippy::type_complexity)]
pub(super) fn move_enemies(
    time: Res<Time>,
    mut rng: ResMut<Rng>,
    mut run: ResMut<Run>,
    world: Ground,
    hero: Query<(Entity, &Transform), (With<Hero>, Without<Enemy>)>,
    mut enemies: Query<(Entity, &mut Transform, &mut Enemy, &mut MovementState), Without<Hero>>,
    selection: Res<Selection>,
    bosses: Query<(&super::zones::combat::Boss, Has<super::zones::combat::Dash>)>,
    mut nearby: Local<Neighbors>,
    mut fx: Fx,
    mut hits: MessageWriter<Hit>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 || run.training {
        return;
    }
    let Ok((hero_e, htf)) = hero.single() else {
        return;
    };
    let hpos = htf.translation;
    let hero_down = run.dead_t.is_some();

    // Separation over a coarse grid: only neighbours in the same or adjacent cells push.
    const CELL: f32 = 3.0;
    // Retain allocations across frames. Each cell points at a chain of dense body indices.
    let Neighbors {
        bodies,
        heads,
        previous,
        pushes: push,
    } = &mut *nearby;
    bodies.clear();
    heads.clear();
    previous.clear();
    push.clear();
    bodies.extend(
        enemies
            .iter()
            .filter(|(_, _, e, _)| !e.dead)
            .map(|(ent, tf, e, _)| (ent, tf.translation, e.radius)),
    );
    let key = |p: Vec3| ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32);
    for (i, b) in bodies.iter().enumerate() {
        previous.push(heads.insert(key(b.1), i).unwrap_or(usize::MAX));
    }
    for (i, &(ent, pos, r)) in bodies.iter().enumerate() {
        let (cx, cz) = key(pos);
        let mut acc = Vec3::ZERO;
        for dx in -1..=1 {
            for dz in -1..=1 {
                let mut head = heads
                    .get(&(cx + dx, cz + dz))
                    .copied()
                    .unwrap_or(usize::MAX);
                while head != usize::MAX {
                    let j = head;
                    head = previous[j];
                    if j == i {
                        continue;
                    }
                    let (_, other, or) = bodies[j];
                    let d = flat(pos - other);
                    let min = r + or;
                    let sq = d.length_squared();
                    if sq >= min * min {
                        continue;
                    }
                    let len = sq.sqrt();
                    if len < min && len > 1e-4 {
                        acc += d / len * (min - len);
                    } else if len <= 1e-4 {
                        acc += Vec3::new((i as f32).sin(), 0.0, (i as f32).cos()) * 0.1;
                    }
                }
            }
        }
        push.insert(ent, acc);
    }

    let fade = std::mem::take(&mut run.mobile.push_back);
    for (ent, mut tf, mut e, mut mv) in &mut enemies {
        let e = &mut *e;
        if e.dead || e.orb() {
            if mv.speed != 0.0 || mv.flags != 0 {
                mv.speed = 0.0;
                mv.flags = 0;
            }
            continue;
        }
        e.attack_cd -= dt;
        for t in [
            &mut e.slow_t,
            &mut e.root_t,
            &mut e.stun_t,
            &mut e.fear_t,
            &mut e.weaken_t,
        ] {
            *t = (*t - dt).max(0.0);
        }
        if e.slow_t <= 0.0 {
            e.slow = 1.0;
        }
        if e.weaken_t <= 0.0 {
            e.weaken = 1.0;
        }
        if e.boss
            && bosses
                .get(ent)
                .is_ok_and(|(b, dash)| dash || b.casting.is_some())
        {
            // Hold the exact announced path. Separation must not slide a charge sideways.
            mv.flags = 0;
            mv.speed = 0.;
            continue;
        }
        if fade && !e.boss {
            let away = flat(tf.translation - hpos);
            if away.length_squared() <= 6. * 6. {
                tf.translation = confine(
                    selection.map_def(),
                    tf.translation + away.normalize_or(Vec3::X) * 3.2,
                );
                if e.slow >= 0.78 {
                    e.slow = 0.78;
                    e.slow_t = e.slow_t.max(1.5);
                }
            }
        }
        let pos = tf.translation;
        let to_hero = flat(hpos - pos);
        let dist = to_hero.length();

        // Strays far behind are brought back in front, as the reference genre does.
        if dist > 75.0 {
            let back = hpos + to_hero.normalize_or_zero() * 38.0;
            tf.translation = ground(&world, confine(selection.map_def(), back), hpos.y);
            continue;
        }

        let held = e.stun_t > 0.0 || e.root_t > 0.0;
        let contact = dist <= HERO_RADIUS + e.radius + 0.35;
        let mut step = Vec3::ZERO;
        let mut speed = 0.0;
        if !held && !hero_down {
            let fleeing = e.def.name == super::events::THIEF.name;
            let dir = if fleeing {
                let away = -to_hero.normalize_or_zero();
                let radial = flat(pos - hero::arena(selection.map_def()));
                if radial.length() > selection.map_def().leash - 4. {
                    let normal = radial.normalize_or_zero();
                    (Vec3::Y.cross(normal) - normal * 0.4).normalize_or_zero()
                } else {
                    away
                }
            } else if e.fear_t > 0.0 {
                -to_hero.normalize_or_zero()
            } else {
                to_hero.normalize_or_zero()
            };
            if !contact || e.fear_t > 0.0 || fleeing {
                speed = e.speed * e.slow;
                step = dir * speed;
            }
            if dir != Vec3::ZERO {
                let target = Quat::from_rotation_y(yaw_toward(dir));
                tf.rotation = tf.rotation.slerp(target, (dt * 10.0).min(1.0));
            }
        }
        let shove = push.get(&ent).copied().unwrap_or_default();
        let mut next = pos + step * dt + shove * (dt * 8.0).min(0.5);
        next = ground(&world, confine(selection.map_def(), next), pos.y);
        tf.translation = next;
        if speed > 0.0 {
            mv.speed = speed;
            mv.flags = move_flags::FORWARD;
        } else if mv.speed != 0.0 || mv.flags != 0 {
            mv.speed = 0.0;
            mv.flags = 0;
        }

        if contact
            && e.def.name != super::events::THIEF.name
            && e.stun_t <= 0.0
            && e.fear_t <= 0.0
            && e.attack_cd <= 0.0
            && !hero_down
        {
            e.attack_cd = if e.boss { 1.0 } else { 1.3 };
            if run.bonuses.defense.dodge > 0. && rng.f32() < run.bonuses.defense.dodge {
                continue;
            }
            let raw = e.damage * e.weaken;
            let taken = hero::hurt_hero(&mut run, ent, raw);
            fx.swing(ent, hero_e, taken);
            if taken > 0.0 {
                fx.number(hero_e, taken, false, COLOR_HURT);
            }
            if run.thorns_t > 0.0 {
                // Kind::Thorns stores the fully scaled cast damage, like an area tick.
                hits.write(Hit::direct(run.thorns_spell, ent, run.thorns, false));
            }
        }
    }
    if std::mem::take(&mut run.bonuses.defense.repel) {
        fx.impact(hero_e, 642);
        for (ent, mut tf, mut en, _) in &mut enemies {
            let off = flat(tf.translation - hpos);
            if en.dead
                || off.length_squared() > 9. * 9.
                || bosses
                    .get(ent)
                    .is_ok_and(|(b, dash)| dash || b.casting.is_some())
            {
                continue;
            }
            let step = if en.boss { 1.5 } else { 6. };
            let pushed = confine(
                selection.map_def(),
                tf.translation + off.normalize_or(Vec3::X) * step,
            );
            tf.translation = ground(&world, pushed, tf.translation.y);
            if !en.boss {
                en.stun_t = en.stun_t.max(1.5);
            }
        }
    }
}

/// Mark timers run down; the state kits reap with them.
pub(super) fn tick_marks(
    prefs: Res<super::settings::SurvivorsSettings>,
    time: Res<Time>,
    mut units: Query<(Entity, &Guid, &mut ObjectStore, &mut Marks), With<Enemy>>,
    mut fields: MessageWriter<FieldChanged>,
) {
    let dt = time.delta_secs();
    for (entity, guid, mut store, mut marks) in &mut units {
        if !prefs.show_auras || prefs.disable_spell_fx {
            marks.clear();
        }
        marks.tick(dt);
        marks.flush(entity, guid.0, &mut store, &mut fields);
    }
}

/// Corpses fade once their death has played.
pub(super) fn reap_dead(
    mut commands: Commands,
    time: Res<Time>,
    mut dying: Query<(Entity, &mut Dying)>,
) {
    let pressure = dying.iter().len();
    for (e, mut d) in &mut dying {
        d.0 += time.delta_secs();
        // Dense waves should not keep hundreds of defeated meshes and effects
        // on screen for the full corpse animation plus a second fade.
        if pressure > 96 && d.0 > 0.9 {
            commands.entity(e).try_despawn();
        } else if d.0 > 2.5 {
            commands
                .entity(e)
                .remove::<Dying>()
                .insert(benilla_world::model_fade::DespawnFade::default());
        }
    }
}

pub(super) fn mark_dying(commands: &mut Commands, e: Entity) {
    commands.entity(e).insert(Dying(0.0));
}

/// Coins at the cap merge without displacing a heal or a relic.
const MAX_PILES: usize = 64;

impl Run {
    pub(super) fn credit_xp(&mut self, xp: u32) {
        if xp > 0 {
            self.xp += xp as f32 * data::XP_RATE * self.stats().growth;
        }
    }
}

pub(super) fn drop_loot(
    mut commands: Commands,
    mut drops: MessageReader<Loot>,
    world: Ground,
    mut rng: ResMut<Rng>,
    mut run: ResMut<Run>,
    mut gems: Query<(&Transform, &mut Gem)>,
    mut account: ResMut<super::profile::AccountSave>,
) {
    let mut xp = 0u32;
    let mut kills = 0;
    let mut piles = Vec::<(Vec3, u32)>::new();
    // rounds() consumes the same stream for the persistent floor counter.
    let mut remaining = run.journey.remaining;
    for d in drops.read() {
        xp = xp.saturating_add(d.xp);
        if d.elite && super::rare::index(d.name).is_some() {
            super::rare::reward(&mut run);
        }
        if d.name == super::events::THIEF.name {
            run.coins(175);
            run.events.escape = 0.;
            let necklace = rng.f32() < 0.35;
            if super::gear::draw(&mut run, &mut account, &mut rng, necklace).is_none() {
                run.coins(100);
            }
        }
        if !d.boss {
            kills += 1;
            run.journey.slaughter =
                (run.journey.slaughter + if d.elite { 2. } else { 1. }).min(SLAUGHTER * 2.);
        }
        if !d.boss && (d.elite || rng.f32() < 0.12) {
            piles.push((d.pos, if d.elite { 12 } else { 4 }));
        }
        if d.boss {
            run.boss_kills += 1;
            run.banners
                .retain(|(n, _)| *n != Notice::Approaching(d.name));
            let Some(boss) = chest::boss_drop(&mut run, d.name, &mut remaining) else {
                continue;
            };
            if run.finale.is_none() {
                run.banners.push_front((Notice::Slain(boss), 2.5));
            }
            let arena = &data::MAPS[run.arena_index()];
            let pos = ground(&world, confine(arena, d.pos), d.pos.y);
            chest::spawn(&mut commands, &mut run, pos, boss);
            if run.finale.is_some() {
                continue;
            }
            run.level_up();
        } else if rng.f32() < 0.015 {
            let heal = GemKind::Heal(30.0);
            spawn_gem(&mut commands, run.guid(), d.pos + Vec3::X * 0.8, heal);
        }
        if d.elite && !d.boss && d.name != super::events::THIEF.name && rng.f32() < 0.035 {
            spawn_gem(
                &mut commands,
                run.guid(),
                d.pos + Vec3::Y,
                GemKind::Relic(rng.f32() < 0.30),
            );
        }
    }
    // Credit even a final lord and the first of a simultaneous pair. While the
    // cache is open the progress bar banks XP until combat is resumed.
    let now = run.elapsed;
    run.journey.pace.advance(now, kills);
    run.credit_xp(xp);
    if run.finale.is_none() {
        while run.xp >= data::xp_to_next(run.level) {
            run.xp -= data::xp_to_next(run.level);
            run.level_up();
        }
    }
    if piles.is_empty() {
        return;
    }
    let mut count = gems
        .iter()
        .filter(|(_, g)| matches!(g.kind, GemKind::Gold(_)))
        .count();
    // Commands are deferred. Merge simultaneous drops before spawning, too.
    let mut fresh = Vec::<(Vec3, u32)>::new();
    for (pos, value) in piles {
        let at_cap = count >= MAX_PILES;
        if let Some((_, amount)) = fresh
            .iter_mut()
            .find(|(p, _)| at_cap || hero::reach(*p, pos) <= 1.6)
        {
            *amount = amount.saturating_add(value);
        } else if let Some(mut g) = gems.iter_mut().find_map(|(tf, g)| {
            (matches!(g.kind, GemKind::Gold(_))
                && (at_cap || (!g.pulled && hero::reach(tf.translation, pos) <= 1.6)))
                .then_some(g)
        }) {
            if let GemKind::Gold(n) = &mut g.kind {
                *n = n.saturating_add(value);
            }
        } else {
            fresh.push((pos, value));
            count += 1;
        }
    }
    for (pos, value) in fresh {
        let p = ground(&world, pos, pos.y);
        spawn_gem(&mut commands, run.guid(), p, GemKind::Gold(value));
    }
}

pub(super) fn spawn_gem(commands: &mut Commands, serial: u64, pos: Vec3, kind: GemKind) {
    spawn_pickup(
        commands,
        serial,
        pos + Vec3::Y
            * if matches!(kind, GemKind::Gold(_)) {
                0.08
            } else {
                0.5
            },
        Gem {
            kind,
            pulled: false,
            speed: 6.,
        },
    );
}
pub(super) fn spawn_pickup(commands: &mut Commands, serial: u64, pos: Vec3, gem: Gem) {
    let (display, scale) = look_for(gem.kind);
    let e = units::spawn_object(commands, serial, display, scale, pos);
    commands.entity(e).insert(gem);
}

/// Pets and the magnet rune initiate the same flight as walking into pickup range.
pub(super) fn collect_gems(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<Run>,
    mut account: ResMut<super::profile::AccountSave>,
    mut rng: ResMut<Rng>,
    hero: Query<&Transform, (With<Hero>, Without<Gem>)>,
    mut gems: Query<(Entity, &mut Transform, &mut Gem)>,
) {
    let Ok(h) = hero.single() else { return };
    if run.dead_t.is_some() {
        return;
    }
    let dt = time.delta_secs();
    let stats = run.stats();
    let target = h.translation + Vec3::Y * 1.0;
    for (e, mut tf, mut g) in &mut gems {
        let d = target - tf.translation;
        let dist = d.length();
        if !g.pulled && flat(d).length() <= stats.magnet {
            g.pulled = true;
        }
        if !g.pulled {
            continue;
        }
        if dist < 0.9 {
            match g.kind {
                GemKind::Gold(n) => {
                    run.coins(u64::from(n));
                }
                GemKind::Heal(hp) => run.hp = (run.hp + hp).min(stats.max_hp),
                GemKind::Relic(necklace) => {
                    super::gear::draw(&mut run, &mut account, &mut rng, necklace);
                }
            }
            commands.entity(e).despawn();
            continue;
        }
        g.speed += 30.0 * dt;
        tf.translation += d / dist * (g.speed * dt).min(dist);
    }
}

/// Pickups hang still: a wisp's own loop (its circling motes and their trails) stops on its first
/// frame, clip and global sequences alike, as soon as the model attaches.
pub(super) fn still_gems(
    mut players: Query<&mut AnimationPlayer, (With<Gem>, Added<AnimationPlayer>)>,
    mut drives: Query<&mut GlobalSeqDrive, (With<Gem>, Added<GlobalSeqDrive>)>,
) {
    for mut player in &mut players {
        for (_, active) in player.playing_animations_mut() {
            active.set_speed(0.0);
        }
    }
    for mut drive in &mut drives {
        drive.set_paused(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dense_kills_bank_levels_and_merge_piles_without_losing_value() {
        use super::super::abilities::tests::battle;
        let mut app = battle(Run::default());
        app.add_systems(Update, drop_loot);
        let cost = data::xp_to_next(1);
        let count = MAX_PILES * 2;
        for i in 0..count {
            app.world_mut().write_message(Loot {
                pos: Vec3::new(3. * (i % 12) as f32, 0., 3. * (i / 12) as f32),
                xp: 1,
                elite: true,
                boss: false,
                name: "elite",
            });
        }
        app.update();
        let w = app.world_mut();
        let r = w.resource::<Run>();
        assert!(r.level >= 2 && r.pending_levels == r.level - 1);
        let spent: f32 = (1..r.level).map(data::xp_to_next).sum();
        assert!(spent >= cost);
        assert_eq!(
            spent + r.xp,
            count as f32 * data::XP_RATE * r.stats().growth
        );
        let coins = w
            .query::<&Gem>()
            .iter(w)
            .filter_map(|g| match g.kind {
                GemKind::Gold(n) => Some(n),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(coins.len(), MAX_PILES);
        assert_eq!(coins.iter().sum::<u32>(), 12 * count as u32);
    }

    #[test]
    fn every_chest_remains_reachable_after_shoves_at_the_boundary() {
        for z in 0..super::super::gear::loot_table::ZONES.len() {
            let map = &data::MAPS[super::super::zones::map(z)];
            let center = hero::arena(map);
            for n in 0..64 {
                let (s, c) = (std::f32::consts::TAU * n as f32 / 64.).sin_cos();
                let p = center + Vec3::new(s, 0., c) * (map.leash + 20.);
                let limited = confine(map, p);
                assert!((hero::reach(limited, center) - map.leash).abs() < 0.005);
                assert_eq!(confine(map, center), center);
            }
        }
    }
    #[test]
    fn fast_start_and_dense_late_waves_both_leave_time_to_play() {
        let cost = data::xp_to_next;
        assert_eq!((cost(1), cost(10), cost(25)), (36., 296., 1198.));
        // An initial burst of ten common kills used to open two consecutive drafts.
        assert!(10. * 1.5 * data::XP_RATE < cost(1));
        assert!((1..500).all(|n| cost(n) < cost(n + 1)));
        let mut earned = 33_620.;
        let mut level = 1;
        while earned >= cost(level) {
            earned -= cost(level);
            level += 1;
        }
        assert!((36..=40).contains(&level));
        // Even 100 final-wave kills with 40% growth cannot trigger two
        // healthstone prompts back to back.
        assert!(cost(80) > 100. * 24. * data::XP_RATE * 1.4 * 3.);
    }
    #[test]
    fn fade_protects_the_hero_but_both_near_and_far_mobs_keep_chasing() {
        use crate::survivors::{
            abilities::tests::{battle, enemy},
            mobility, Phase,
        };
        let r = Run {
            class: data::CLASSES.iter().find(|c| c.id == 5).unwrap(),
            level: mobility::LEARN_LEVEL,
            ..default()
        };
        let center = hero::arena(&data::MAPS[r.arena_index()]);
        let mut app = battle(r);
        let near = enemy(&mut app, center + Vec3::X * 2., Rank::Normal);
        let far = enemy(&mut app, center - Vec3::X * 12., Rank::Elite);
        let w = app.world_mut();
        w.query_filtered::<&mut Transform, With<Hero>>()
            .single_mut(w)
            .unwrap()
            .translation = center;
        app.insert_resource(State::new(Phase::Playing))
            .add_systems(Update, (mobility::cast_mobility, move_enemies).chain());
        app.update();
        let distance = |app: &App, id| {
            hero::reach(
                app.world().get::<Transform>(id).unwrap().translation,
                center,
            )
        };
        let pushed = distance(&app, near);
        assert!(pushed > 4. && distance(&app, far) < 12.);
        let close = app.world().get::<Enemy>(near).unwrap();
        assert!((0.7..1.).contains(&close.slow) && close.stun_t == 0.);
        let mut r = app.world_mut().resource_mut::<Run>();
        assert_eq!(r.haste_mult(), 1.4);
        let hit = hero::hurt_hero(&mut r, near, 10.);
        assert!((hit - 3.).abs() < 1e-5);
        for _ in 0..8 {
            let before = [distance(&app, near), distance(&app, far)];
            app.update();
            assert!(distance(&app, near) < before[0] && distance(&app, far) < before[1]);
        }
        let mut r = app.world_mut().resource_mut::<Run>();
        r.mobile.vanish_t = 0.;
        r.mobile.haste_t = 0.;
        assert_eq!(hero::hurt_hero(&mut r, near, 10.), 10.);
        // The rogue's Shadow Dance calls this same path without overriding Sprint.
        r.vanish(3.);
        assert_eq!(r.haste_mult(), 1.4);
        r.mobile.haste_t = 1.;
        r.mobile.haste = 1.8;
        assert_eq!(r.haste_mult(), 1.8);
    }

    #[test]
    fn time_level_and_a_sliding_twenty_second_window_each_increase_all_four_axes() {
        let mut run = Run::default();
        let stronger = |a: &Growth, b: &Growth| {
            assert!(b.hp > a.hp && b.damage > a.damage && b.speed > a.speed && b.elite > a.elite);
        };
        let base = growth(&run);
        run.elapsed = 600.;
        let late = growth(&run);
        stronger(&base, &late);
        assert!(late.hp > 3.);
        run.level = 30;
        let leveled = growth(&run);
        stronger(&late, &leveled);
        run.journey.pace.advance(580.01, 80);
        run.journey.pace.advance(598., 10);
        run.journey.pace.advance(600., 0);
        assert_eq!(run.journey.pace.total, 90);
        let fast = growth(&run);
        stronger(&leveled, &fast);
        let mut restored: Run =
            serde_json::from_str(&serde_json::to_string(&run).unwrap()).unwrap();
        restored.journey.pace.advance(600.02, 0);
        assert_eq!(restored.journey.pace.total, 10);
        restored.journey.pace.advance(618., 0);
        assert_eq!(growth(&restored).hp, leveled.hp);
        let mut world = World::new();
        for rank in [Rank::Normal, Rank::Elite] {
            let spawn = |w: &mut World, r: &mut Run| {
                let e = spawn_enemy(
                    &mut w.commands(),
                    r,
                    &data::ENEMIES[0],
                    Vec3::X,
                    Vec3::ZERO,
                    rank,
                );
                w.flush();
                w.get::<Enemy>(e).unwrap().clone()
            };
            let old = spawn(&mut world, &mut restored);
            let new = spawn(&mut world, &mut run);
            assert!(new.hp > old.hp && new.speed > old.speed && new.damage > old.damage);
        }
        run.journey.pace.advance(600., 1_000_000);
        let capped = growth(&run);
        assert!(capped.speed < 1.3 && capped.elite < 0.5 && capped.hp < 7.5);
    }

    #[test]
    fn melee_contact_consumes_the_scaled_thorns_damage_exactly_once() {
        use crate::survivors::{
            abilities::{
                apply_hits, cast_abilities,
                tests::{battle, enemy},
            },
            Owned,
        };
        for key in ["thorns", "holy_shield"] {
            let def = data::ability(key);
            let mut r = Run {
                class: data::CLASSES
                    .iter()
                    .find(|c| c.pool.contains(&key))
                    .unwrap(),
                abilities: vec![Owned {
                    affixes: Default::default(),
                    def,
                    level: 1,
                    cd: 0.,
                }],
                ..default()
            };
            r.bonuses.might = 0.5;
            let expected = def.damage * 1.5;
            let center = hero::arena(&data::MAPS[r.arena_index()]);
            let mut app = battle(r);
            let id = enemy(&mut app, center + Vec3::X, Rank::Normal);
            let w = app.world_mut();
            w.query_filtered::<&mut Transform, With<Hero>>()
                .single_mut(w)
                .unwrap()
                .translation = center;
            w.get_mut::<Enemy>(id).unwrap().attack_cd = 0.;
            app.add_systems(Update, (cast_abilities, move_enemies, apply_hits).chain());
            app.update();
            let r = app.world().resource::<Run>();
            assert_eq!(r.thorns, expected, "{key} cast");
            assert_eq!(
                r.by_spell[&def.spell].total,
                f64::from(expected),
                "{key} hit"
            );
            assert_eq!(app.world().get::<Enemy>(id).unwrap().hp, 10_000. - expected);
        }
    }

    #[test]
    fn floor_five_starts_a_nine_elite_wave_even_without_slaughter() {
        use crate::survivors::abilities::tests::battle;
        for floor in 1..=5 {
            let mut r = Run::default();
            r.journey.floor = floor;
            r.journey.sent = true;
            let mut app = battle(r);
            app.insert_resource(Spawner {
                elites: -9.,
                timer: 1.,
                ..default()
            })
            .add_systems(Update, spawn_enemies);
            app.update();
            app.update();
            let w = app.world_mut();
            let mut wave = w.query::<&Enemy>();
            assert_eq!(wave.iter(w).count(), if floor < 5 { 0 } else { 9 });
            assert!(wave.iter(w).all(|e| e.elite));
            assert_eq!(w.resource::<Run>().journey.packs, u32::from(floor >= 5));
        }
    }

    #[test]
    fn endless_refills_and_elites_climb_with_floor() {
        let mut r = Run {
            elapsed: 600.,
            ..default()
        };
        for (i, expected) in [
            (0, 240),
            (1, 250),
            (3, 270),
            (5, 290),
            (12, 360),
            (100, 360),
        ] {
            r.journey.floor = i;
            assert_eq!(target(&r), expected);
        }
        assert!(elite_rate(5) > elite_rate(3) * 2.);
        assert!(elite_rate(12) < 0.5);
    }
}
