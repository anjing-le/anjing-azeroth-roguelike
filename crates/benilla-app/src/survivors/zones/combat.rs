//! Boss telegraphs, attacks and affixes. Every warning owns its local MPQ effect.
//! All deadlines use the run clock, so cards, menus and loading screens stop them.
use super::{skills, Skill};
use crate::survivors::zones::ground::Ground;
use crate::survivors::{
    data,
    enemies::{self, Enemy, Loot, Rank, Spawner},
    hero::{self, Hero},
    units::{self, flat, Fx, COLOR_HURT},
    Notice, Rng, Run, Selection,
};
use benilla_world::{
    instance_tint::{self, InstanceTints},
    rig_palette::RigSkin,
};
use bevy::prelude::*;

pub(in crate::survivors) const RING: u32 = 410;
pub(in crate::survivors) const PURPLE: u32 = 465;
pub(in crate::survivors) const RED: u32 = 264;
pub(in crate::survivors) const ENRAGE: u32 = 8599;
pub(in crate::survivors) const NOVA: u32 = 23462;

impl Skill {
    pub(super) fn spell(self) -> u32 {
        match self {
            Self::Rain => 5740,
            Self::Rift => 27810,
            Self::Charge => 100,
            Self::Guard => 1122,
        }
    }
    fn radius(self) -> f32 {
        match self {
            Self::Rain => 4.,
            Self::Rift => 3.5,
            Self::Charge => 2.3,
            Self::Guard => 3.,
        }
    }
    fn warning(self) -> f32 {
        match self {
            Self::Rain => 1.65,
            Self::Rift => 1.8,
            Self::Charge => 1.35,
            Self::Guard => 2.,
        }
    }
}

#[derive(Component, Clone, serde::Serialize, serde::Deserialize)]
pub(in crate::survivors) struct Boss {
    pub lord: bool,
    pub frenzy: bool,
    pub next: f32,
    pub turns: usize,
    pub casting: Option<(Skill, f32)>,
    secondary: bool,
}
impl Boss {
    pub(in crate::survivors) fn new(lord: bool, floor: u32, secondary: bool) -> Self {
        Self {
            lord,
            frenzy: false,
            next: if floor >= 3 && secondary { 3.4 } else { 1.75 },
            turns: 0,
            casting: None,
            secondary,
        }
    }
    fn select(&mut self, r: &Run) -> Skill {
        let count = if r.rules().advanced { 2 } else { 1 };
        let i = (self.turns + usize::from(self.secondary)) % count;
        self.turns += 1;
        match r.journey.hall {
            Some(1) => [Skill::Rain, Skill::Guard][i],
            Some(14) => [Skill::Charge, Skill::Rift][i],
            _ => skills(r.journey.zone)[i],
        }
    }
}

#[derive(Component)]
pub(in crate::survivors) struct Explosive(pub f32);

#[derive(Component, Clone, serde::Serialize, serde::Deserialize)]
pub(in crate::survivors) struct Warning {
    #[serde(with = "crate::survivors::resume::id")]
    pub(in crate::survivors) owner: Entity,
    #[serde(with = "crate::survivors::resume::point")]
    at: Vec3,
    #[serde(skip)]
    pub(super) boundary: Vec<Vec3>,
    #[serde(skip)]
    pub(super) tint: Color,
    kind: Skill,
    radius: f32,
    fire_at: f32,
    wave: u8,
}

#[derive(Component)]
pub(in crate::survivors) struct Lingering(f32);

/// A dash checks the swept segment at any frame rate and hits the hero at most once.
#[derive(Component, Clone, serde::Serialize, serde::Deserialize)]
pub(in crate::survivors) struct Dash {
    #[serde(with = "crate::survivors::resume::point")]
    from: Vec3,
    #[serde(with = "crate::survivors::resume::point")]
    to: Vec3,
    start: f32,
    hit: bool,
    width: f32,
}
fn in_path(a: Vec3, b: Vec3, p: Vec3, r: f32) -> bool {
    let ab = flat(b - a);
    let t = (flat(p - a).dot(ab) / ab.length_squared().max(1e-5)).clamp(0., 1.);
    hero::reach(a + ab * t, p) <= r
}

// A charge uses the same capsule as its swept hit test. The outline follows terrain
// even if the centre and the rim are at different elevations.
fn outline(world: &Ground, from: Vec3, at: Vec3, kind: Skill, radius: f32) -> Vec<Vec3> {
    let origin = if kind == Skill::Charge { from } else { at };
    let mut dir = flat(at - origin).normalize_or_zero();
    if dir == Vec3::ZERO {
        dir = Vec3::Z;
    }
    let mut points = Vec::with_capacity(34);
    for (centre, sign) in [(at, 1.), (origin, -1.)] {
        for i in 0..=16 {
            let angle = (i as f32 / 16. - 0.5) * std::f32::consts::PI;
            let pos = centre + Quat::from_rotation_y(angle) * dir * (radius * sign);
            points.push(enemies::ground(world, pos, centre.y) + Vec3::Y * 0.15);
        }
    }
    points
}

impl Warning {
    pub(in crate::survivors) fn place(
        mut self,
        cmd: &mut Commands,
        r: &mut Run,
        world: &Ground,
        from: Vec3,
    ) {
        self.boundary = outline(world, from, self.at, self.kind, self.radius);
        self.tint = if self.kind == Skill::Guard {
            Color::srgb(1., 0.71, 0.11)
        } else if self.wave == 0 {
            Color::srgb(1., 0.11, 0.06)
        } else {
            Color::srgb(1., 0.43, 0.10)
        };
        let stamp = ring(cmd, r, self.at, self.radius, self.kind == Skill::Rift);
        cmd.entity(stamp).insert(self);
    }
}
fn ring(commands: &mut Commands, r: &mut Run, p: Vec3, radius: f32, shadow: bool) -> Entity {
    // The FlameCircle disk lives 0.378 yards below its pivot at scale 1.
    let (display, scale, y) = if shadow {
        (PURPLE, radius / 1.67, 0.20)
    } else {
        (RING, radius / 2.76, 0.378 * radius / 2.76 + 0.14)
    };
    let e = units::spawn_object(commands, r.guid(), display, scale, p + Vec3::Y * y);
    // A two-second appear ramp would outlast every windup.
    commands.entity(e).insert(crate::entities::Arrival(
        -benilla_world::model_fade::APPEAR_FADE_SECS,
    ));
    e
}

#[allow(clippy::too_many_arguments)]
pub(in crate::survivors) fn wind_up(
    mut commands: Commands,
    mut r: ResMut<Run>,
    time: Res<Time>,
    mut fx: Fx,
    world: Ground,
    hero: Query<&Transform, (With<Hero>, Without<Enemy>)>,
    mut bosses: Query<(Entity, &mut Transform, &mut Enemy, &mut Boss), Without<Dash>>,
) {
    let Ok(player) = hero.single() else { return };
    if r.dead_t.is_some() {
        return;
    }
    let now = r.elapsed;
    let rules = r.rules();
    for (id, mut tf, mut en, mut boss) in &mut bosses {
        if en.dead || !boss.lord {
            continue;
        }
        if rules.advanced && !boss.frenzy && en.hp <= en.max_hp * rules.frenzy {
            boss.frenzy = true;
            tf.scale = Vec3::splat(en.def.scale * 1.25);
            en.speed *= 1.30;
            en.radius *= 1.14;
            boss.next = boss.next.min(2.1);
            r.banners.push_front((Notice::Frenzy, 1.8));
            fx.cast(id, ENRAGE, &[id], None);
            info!(
                "survivors: enrage {} at {:.0}%",
                en.def.name,
                100. * en.hp / en.max_hp
            );
        }
        if boss.casting.is_some_and(|(_, t)| now >= t) {
            boss.casting = None;
        }
        boss.next -= time.delta_secs();
        if boss.next > 0. || boss.casting.is_some() {
            continue;
        }
        let kind = boss.select(&r);
        let lead = kind.warning() * if rules.pressure { 0.88 } else { 1. };
        let arena = &data::MAPS[r.arena_index()];
        let radius = kind.radius() * rules.area * (arena.leash / 40.).clamp(0.68, 1.);
        let origin = hero::arena(arena);
        let inside = |p: Vec3| {
            let off = flat(p - origin).clamp_length_max((arena.leash - radius).max(1.));
            Vec3::new(origin.x + off.x, p.y, origin.z + off.z)
        };
        let center = inside(player.translation);
        let from = tf.translation;
        let fire_at = now + lead;
        let delay = if boss.frenzy { 5.1 } else { 7.4 };
        boss.next = delay * rules.cd;
        boss.casting = Some((kind, fire_at));
        en.root_t = en.root_t.max(lead);
        en.attack_cd = en.attack_cd.max(lead);
        tf.rotation = Quat::from_rotation_y(units::yaw_toward(center - from));
        let waves = if rules.pressure && matches!(kind, Skill::Rain | Skill::Rift) {
            3
        } else {
            1
        };
        for wave in 0..waves {
            let off = match wave {
                1 => Vec3::new(radius, 0., radius * 0.7),
                2 => Vec3::new(-radius, 0., -radius * 0.7),
                _ => Vec3::ZERO,
            };
            let p = enemies::ground(&world, inside(center + off), center.y);
            Warning {
                owner: id,
                at: p,
                boundary: default(),
                tint: default(),
                kind,
                radius,
                fire_at: fire_at + wave as f32 * 0.38,
                wave,
            }
            .place(&mut commands, &mut r, &world, from);
        }
        if kind == Skill::Charge {
            let count = (hero::reach(from, center) / (radius * 1.35))
                .ceil()
                .clamp(1., 14.) as u32;
            for i in 1..count {
                let at =
                    enemies::ground(&world, from.lerp(center, i as f32 / count as f32), center.y);
                let s = ring(&mut commands, &mut r, at, radius * 0.78, false);
                commands.entity(s).insert(Lingering(fire_at));
            }
        }
        info!(
            "survivors: {} casts {kind:?} in {lead:.2}s, waves={waves}",
            en.def.name
        );
    }
}

fn damage(r: &mut Run, fx: &mut Fx, player: Entity, source: Entity, spell: u32, raw: f32) {
    let dealt = hero::hurt_hero(r, source, raw);
    fx.impact(player, spell);
    if dealt > 0. {
        fx.number(player, dealt, false, COLOR_HURT);
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(in crate::survivors) fn resolve(
    mut commands: Commands,
    mut r: ResMut<Run>,
    mut fx: Fx,
    world: Ground,
    sel: Res<Selection>,
    hero: Query<(Entity, &Transform), (With<Hero>, Without<Enemy>)>,
    mut bosses: Query<(&mut Transform, &mut Enemy, Option<&mut Dash>), With<Boss>>,
    markers: Query<(Entity, &Warning)>,
    lingering: Query<(Entity, &Lingering)>,
    dashes: Query<Entity, (With<Dash>, With<Boss>)>,
) {
    let now = r.elapsed;
    for (e, l) in &lingering {
        if now >= l.0 {
            commands.entity(e).try_despawn();
        }
    }
    let Ok((player, h)) = hero.single() else {
        return;
    };
    if r.dead_t.is_some() {
        return;
    }
    for (e, m) in &markers {
        let Ok((tf, mut en, _)) = bosses.get_mut(m.owner) else {
            commands.entity(e).try_despawn();
            continue;
        };
        if en.dead {
            commands.entity(e).try_despawn();
            continue;
        }
        if now < m.fire_at {
            continue;
        }
        commands.entity(e).try_despawn();
        let spell = m.kind.spell();
        let raw = en.damage * en.weaken;
        fx.cast(m.owner, spell, &[], Some(m.at));
        let rules = r.rules();
        match m.kind {
            Skill::Rain | Skill::Rift => {
                if fx.enabled() {
                    let field =
                        units::spawn_area_object(&mut commands, r.guid(), spell, m.radius, m.at);
                    commands.entity(field).insert(Lingering(now + 1.6));
                }
                if hero::reach(h.translation, m.at) <= m.radius {
                    let power = if m.wave == 0 { 0.55 } else { 0.30 };
                    damage(
                        &mut r,
                        &mut fx,
                        player,
                        m.owner,
                        if m.kind == Skill::Rift { 27812 } else { 2120 },
                        raw * power,
                    );
                }
            }
            Skill::Charge => {
                en.root_t = en.root_t.max(0.4);
                en.attack_cd = en.attack_cd.max(0.8);
                commands.entity(m.owner).insert(Dash {
                    from: tf.translation,
                    to: m.at,
                    start: now,
                    hit: false,
                    width: m.radius,
                });
            }
            Skill::Guard => {}
        }
        if m.kind == Skill::Guard || (rules.pressure && m.wave == 0) {
            let count = if rules.pressure { 5 } else { 3 };
            let pool = &data::roster(sel.map).enemies;
            let def = &pool[pool.len() - 1];
            for i in 0..count {
                let p = enemies::around(
                    &world,
                    sel.map_def(),
                    m.at,
                    i as f32 * std::f32::consts::TAU / count as f32,
                    if m.kind == Skill::Guard {
                        m.radius
                    } else {
                        10.
                    },
                );
                enemies::spawn_enemy(
                    &mut commands,
                    &mut r,
                    def,
                    p,
                    h.translation,
                    if rules.pressure {
                        Rank::Elite
                    } else {
                        Rank::Normal
                    },
                );
            }
        }
    }
    for e in &dashes {
        let Ok((mut tf, en, Some(mut dash))) = bosses.get_mut(e) else {
            continue;
        };
        if en.dead {
            commands.entity(e).remove::<Dash>();
            continue;
        }
        let t = ((now - dash.start) / 0.34).clamp(0., 1.);
        let p = enemies::ground(&world, dash.from.lerp(dash.to, t), tf.translation.y);
        if !dash.hit && in_path(tf.translation, p, h.translation, dash.width) {
            dash.hit = true;
            damage(
                &mut r,
                &mut fx,
                player,
                e,
                100,
                en.damage * en.weaken * 0.65,
            );
        }
        tf.translation = p;
        if t >= 1. {
            commands.entity(e).remove::<Dash>();
        }
    }
}

pub(in crate::survivors) fn bolster(
    r: Res<Run>,
    mut loot: MessageReader<Loot>,
    mut mobs: Query<(&Transform, &mut Enemy)>,
) {
    if !r.rules().bolstering {
        loot.clear();
        return;
    }
    for d in loot.read() {
        for (tf, mut en) in &mut mobs {
            if !en.dead && en.bolstered < 5 && hero::reach(tf.translation, d.pos) < 7.5 {
                en.bolster();
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::survivors) fn explosive(
    mut commands: Commands,
    time: Res<Time>,
    mut r: ResMut<Run>,
    mut spawner: ResMut<Spawner>,
    mut rng: ResMut<Rng>,
    world: Ground,
    sel: Res<Selection>,
    mut fx: Fx,
    hero: Query<(Entity, &Transform), With<Hero>>,
    mut orbs: Query<(Entity, &Explosive, &mut Enemy)>,
) {
    let Ok((player, h)) = hero.single() else {
        return;
    };
    if !r.rules().explosive || r.dead_t.is_some() {
        return;
    }
    let now = r.elapsed;
    for (e, fuse, mut en) in &mut orbs {
        if en.dead || fuse.0 > now {
            continue;
        }
        en.dead = true;
        fx.cast(e, NOVA, &[player], None);
        damage(&mut r, &mut fx, player, e, NOVA, en.damage * 0.55);
        commands.entity(e).try_despawn();
    }
    spawner.orb -= time.delta_secs();
    if spawner.orb > 0. {
        return;
    }
    spawner.orb = if r.journey.floor >= 5 { 8. } else { 13. };
    let at = enemies::around(
        &world,
        sel.map_def(),
        h.translation,
        rng.range(0., std::f32::consts::TAU),
        7.,
    );
    let e = enemies::spawn_enemy(
        &mut commands,
        &mut r,
        &enemies::ORB,
        at + Vec3::Y * 0.9,
        h.translation,
        Rank::Orb,
    );
    arm_orb(&mut commands, &mut r, e, at, now + 5.);
    r.banners.push_front((Notice::Explosive, 1.6));
}
pub(in crate::survivors) fn arm_orb(
    commands: &mut Commands,
    r: &mut Run,
    e: Entity,
    at: Vec3,
    fuse: f32,
) {
    commands.entity(e).insert(Explosive(fuse));
    let glow = units::spawn_object(commands, r.guid(), RED, 0.75, at);
    commands.entity(glow).insert((Lingering(fuse), OrbGlow(e)));
}
#[derive(Component)]
pub(in crate::survivors) struct OrbGlow(Entity);

pub(in crate::survivors) fn clear_glow(
    mut commands: Commands,
    markers: Query<(Entity, &OrbGlow)>,
    enemies: Query<&Enemy>,
) {
    for (e, m) in &markers {
        if !enemies.get(m.0).is_ok_and(|k| !k.dead) {
            commands.entity(e).try_despawn();
        }
    }
}

/// Override the aura pass for this rig only. Freed slots are also reset by the engine.
pub(in crate::survivors) fn tint(
    mut tints: ResMut<InstanceTints>,
    actors: Query<(&RigSkin, &Enemy, Option<&Boss>)>,
) {
    for (rig, e, b) in &actors {
        let color = if e.orb() {
            [255, 60, 15]
        } else if b.is_some_and(|b| b.frenzy) {
            [255, 49, 39]
        } else if e.elite && crate::survivors::rare::index(e.def.name).is_some() {
            [188, 222, 255]
        } else if e.bolstered != 0 {
            [255, 210, 124]
        } else if e.elite {
            [255, 235, 160]
        } else {
            continue;
        };
        tints.set(rig.slot, instance_tint::pack(color));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::difficulty::Difficulty;

    #[test]
    fn normal_repeats_one_skill_and_heroic_alternates_with_phase_offset() {
        let mut r = Run::default();
        for z in 0..13 {
            r.journey.zone = z;
            let [first, second] = skills(z);
            r.difficulty = default();
            let mut b = Boss::new(true, 0, false);
            assert_eq!([b.select(&r), b.select(&r)], [first, first]);
            r.difficulty = Difficulty::from_key("heroic_1");
            assert_eq!([b.select(&r), b.select(&r)], [first, second]);
            let mut partner = Boss::new(true, 3, true);
            assert_eq!([partner.select(&r), partner.select(&r)], [second, first]);
        }
    }
    #[test]
    fn charge_does_not_tunnel_or_hit_beyond_its_ends() {
        let lo = Vec3::ZERO;
        let hi = Vec3::new(30., 3., 0.);
        let width = Skill::Charge.radius();
        assert!(in_path(lo, hi, Vec3::new(15., 10., width), width));
        assert!(!in_path(lo, hi, Vec3::new(15., 2., width + 0.1), width));
        assert!(!in_path(lo, hi, hi + Vec3::X * 3., width));
        assert!(!in_path(lo, hi, -Vec3::X * 3., width));
        assert!(in_path(lo, lo, lo, width));
    }
}
