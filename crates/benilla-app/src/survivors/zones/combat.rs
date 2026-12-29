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
    pub(super) fn warning(self, pressure:bool) -> f32 {
        let lead = match self {
            Self::Rain => 1.65,
            Self::Rift => 1.8,
            Self::Charge => 1.35,
            Self::Guard => 2.,
        };
        lead * if pressure { 0.88 } else { 1. }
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
        let count = if self.lord || r.rules().advanced {
            2
        } else {
            1
        };
        let i = (self.turns + usize::from(self.secondary)) % count;
        self.turns += 1;
        match r.journey.hall {
            Some(1) => [Skill::Rain, Skill::Guard][i],
            Some(14) => [Skill::Charge, Skill::Rift][i],
            Some(super::ONYXIA_LAIR) => [Skill::Rain, Skill::Charge][i],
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
    pub(in crate::survivors) at: Vec3,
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
    pub(in crate::survivors) from: Vec3,
    #[serde(with = "crate::survivors::resume::point")]
    pub(in crate::survivors) to: Vec3,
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
        let arena = &data::MAPS[r.arena_index()];
        self.at = enemies::ground(
            world,
            enemies::inside(arena, self.at, self.radius),
            self.at.y,
        );
        let from = enemies::inside(arena, from, self.radius);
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

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(in crate::survivors) fn wind_up(
    mut commands: Commands,
    mut r: ResMut<Run>,
    time: Res<Time>,
    mut fx: Fx,
    world: Ground,
    hero: Query<&Transform, (With<Hero>, Without<Enemy>)>,
    mut bosses: Query<(
        Entity,
        &mut Transform,
        &mut Enemy,
        &mut Boss,
        &mut crate::net::NetEntity,
        &mut crate::net::ObjectStore,
        Has<Dash>,
    )>,
) {
    let Ok(player) = hero.single() else { return };
    if r.dead_t.is_some() {
        return;
    }
    let now = r.elapsed;
    let rules = r.rules();
    for (id, mut tf, mut en, mut boss, mut net, mut store, dashing) in &mut bosses {
        if en.dead {
            continue;
        }
        let threshold = if boss.lord { rules.frenzy } else { 0.35 };
        if !boss.frenzy && en.hp <= en.max_hp * threshold {
            boss.frenzy = true;
            en.speed *= 1.30;
            en.damage *= 1.35;
            en.radius *= 1.14;
            boss.next = boss.next.min(2.1);
            r.alert(Notice::Frenzy);
            fx.cast(id, ENRAGE, &[id], None);
            info!(
                "survivors: enrage {} at {:.0}%",
                en.def.name,
                100. * en.hp / en.max_hp
            );
        }
        // Attach and resume can rebuild the model from OBJECT_FIELD_SCALE_X.
        if boss.frenzy {
            let scale = en.def.scale * 1.25;
            if net.scale != scale {
                tf.scale = Vec3::splat(scale);
                net.scale = scale;
                store
                    .0
                    .merge(benilla_protocol::messages::ObjectFields::from_pairs(&[(
                        4,
                        scale.to_bits(),
                    )]));
            }
        }
        if dashing {
            continue;
        }
        if boss.casting.is_some_and(|(_, t)| now >= t) {
            boss.casting = None;
        }
        boss.next -= time.delta_secs();
        if boss.next > 0. || boss.casting.is_some() {
            continue;
        }
        let kind = boss.select(&r);
        let lead = kind.warning(rules.pressure);
        let arena = &data::MAPS[r.arena_index()];
        let radius = kind.radius()
            * rules.area
            * (arena.leash / 40.).clamp(0.68, 1.)
            * if boss.lord { 1. } else { 0.82 };
        // A charge is a capsule. Both endpoints must leave room for its rim.
        let inside = |p: Vec3| enemies::inside(arena, p, radius);
        let center = inside(player.translation);
        if kind == Skill::Charge {
            tf.translation = enemies::ground(&world, inside(tf.translation), tf.translation.y);
        }
        let from = tf.translation;
        let fire_at = now + lead;
        let delay = if boss.frenzy { 5.1 } else { 7.4 };
        boss.next = delay * rules.cd * if boss.lord { 1. } else { 1.25 };
        boss.casting = Some((kind, fire_at));
        en.root_t = en.root_t.max(lead);
        en.attack_cd = en.attack_cd.max(lead);
        tf.rotation = Quat::from_rotation_y(units::yaw_toward(center - from));
        let waves = match kind {
            Skill::Rain | Skill::Rift if rules.pressure => 3,
            Skill::Rain | Skill::Rift if boss.lord && boss.frenzy => 2,
            _ => 1,
        };
        for wave in 0..waves {
            let off = match wave {
                1 => Vec3::new(radius, 0., radius * 0.7),
                2 => Vec3::new(-radius, 0., -radius * 0.7),
                _ => Vec3::ZERO,
            };
            Warning {
                owner: id,
                at: center + off,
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
    mut bosses: Query<(&mut Transform, &mut Enemy, Option<&mut Dash>, &Boss)>,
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
        let Ok((tf, mut en, _, boss)) = bosses.get_mut(m.owner) else {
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
            let tier = if boss.lord {
                pool.len() - 1
            } else {
                data::wave_pool(r.clock(), pool.len())[2]
            };
            let def = &pool[tier];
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
        let Ok((mut tf, en, Some(mut dash), _)) = bosses.get_mut(e) else {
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
    if r.finale.is_some() || !r.rules().explosive || r.dead_t.is_some() {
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
    gilded: Query<&RigSkin, With<crate::survivors::chest::Gilded>>,
) {
    for rig in &gilded {
        tints.set(rig.slot, instance_tint::pack([255, 209, 90]));
    }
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
    use crate::survivors::{
        abilities::tests::{battle, enemy},
        difficulty::Difficulty,
        zones,
    };

    fn edge_battle(r: Run) -> App {
        let map = &data::MAPS[r.arena_index()];
        let mut app = battle(r);
        let w = app.world_mut();
        w.query_filtered::<&mut Transform, With<Hero>>()
            .single_mut(w)
            .unwrap()
            .translation = hero::arena(map) + Vec3::X * map.leash;
        app
    }

    #[test]
    fn small_arenas_keep_the_entire_windup_dash_and_adds_inside_the_playable_disk() {
        for z in [3, 6, 10] {
            let map = &data::MAPS[zones::map(z)];
            let center = hero::arena(map);
            let inside = |p| hero::reach(p, center) <= map.leash + 0.005;
            for (turn, skill) in skills(z).into_iter().enumerate() {
                let mut r = Run {
                    difficulty: Difficulty::from_key("heroic_5"),
                    elapsed: 1.,
                    ..default()
                };
                r.journey.zone = z;
                let mut app = edge_battle(r);
                let boss = enemy(&mut app, center - Vec3::X * map.leash, Rank::Lord);
                {
                    let mut b = app.world_mut().get_mut::<Boss>(boss).unwrap();
                    b.next = 0.;
                    b.turns = turn;
                }
                app.world_mut().get_mut::<Enemy>(boss).unwrap().hp = 4_900.;
                app.add_systems(Update, (wind_up, resolve).chain());
                app.update();
                let w = app.world_mut();
                assert!(w.get::<Boss>(boss).unwrap().frenzy);
                let mut marks = w.query::<&Warning>();
                assert_eq!(
                    marks.iter(w).count(),
                    if matches!(skill, Skill::Rain | Skill::Rift) {
                        3
                    } else {
                        1
                    }
                );
                for mark in marks.iter(w) {
                    assert_eq!(mark.kind, skill);
                    assert_eq!(mark.boundary.len(), 34);
                    assert!(
                        mark.boundary.iter().copied().all(inside),
                        "{} {skill:?}",
                        map.name
                    );
                }
                w.resource_mut::<Run>().elapsed += 3.;
                app.update();
                let w = app.world_mut();
                assert_eq!(marks.iter(w).count(), 0);
                let mut mobs = w.query_filtered::<&Transform, With<Enemy>>();
                assert_eq!(mobs.iter(w).count(), 6); // lord + Heroic V pressure wave
                assert!(mobs.iter(w).all(|t| inside(t.translation)));
                if skill == Skill::Charge {
                    let dash = w.get::<Dash>(boss).unwrap();
                    for p in [dash.from, dash.to] {
                        assert!(hero::reach(p, center) + dash.width <= map.leash + 0.005);
                    }
                    let to = dash.to;
                    w.resource_mut::<Run>().elapsed += 0.35;
                    app.update();
                    let w = app.world();
                    assert!(w.get::<Dash>(boss).is_none());
                    assert!(hero::reach(w.get::<Transform>(boss).unwrap().translation, to) < 0.01);
                }
            }
        }
    }

    #[test]
    fn every_campaign_boss_warns_and_enrages_once_at_the_exact_threshold() {
        for z in 0..13 {
            let mut r = Run {
                elapsed: 601.,
                ..default()
            };
            r.journey.zone = z;
            let map = r.arena_index();
            let center = hero::arena(&data::MAPS[map]);
            let mut app = edge_battle(r);
            let mut ids = Vec::new();
            for (i, def) in data::roster(map).bosses.iter().enumerate() {
                let w = app.world_mut();
                let id = w.resource_scope(|w, mut r: Mut<Run>| {
                    enemies::spawn_enemy(
                        &mut w.commands(),
                        &mut r,
                        def,
                        center,
                        center + Vec3::X,
                        if i == 4 { Rank::Lord } else { Rank::Boss },
                    )
                });
                w.flush();
                w.get_mut::<Boss>(id).unwrap().next = 0.;
                let mut e = w.get_mut::<Enemy>(id).unwrap();
                let threshold = e.max_hp * if i == 4 { 0.40 } else { 0.35 };
                e.hp = threshold + 1.;
                ids.push((id, threshold, e.speed, e.damage, def.scale));
            }
            app.add_systems(Update, wind_up);
            app.update();
            let w = app.world_mut();
            assert_eq!(w.query::<&Warning>().iter(w).count(), 5);
            for &(id, hp, _, _, _) in &ids {
                let b = w.get::<Boss>(id).unwrap();
                assert!(!b.frenzy && b.casting.unwrap().0 == skills(z)[0]);
                assert_eq!(b.next, if b.lord { 7.4 } else { 7.4 * 1.25 });
                w.get_mut::<Enemy>(id).unwrap().hp = hp;
            }
            app.update();
            app.update();
            let w = app.world_mut();
            assert_eq!(
                w.resource::<Run>()
                    .banners
                    .iter()
                    .filter(|(n, _)| *n == Notice::Frenzy)
                    .count(),
                5
            );
            for &(id, _, speed, damage, scale) in &ids {
                let b = w.get::<Boss>(id).unwrap();
                assert!(b.frenzy && b.next <= 2.1);
                let e = w.get::<Enemy>(id).unwrap();
                assert_eq!((e.speed, e.damage), (speed * 1.30, damage * 1.35));
                assert_eq!(
                    w.get::<Transform>(id).unwrap().scale,
                    Vec3::splat(scale * 1.25)
                );
                assert_eq!(
                    w.get::<crate::net::ObjectStore>(id)
                        .unwrap()
                        .0
                        .object_scale_x(),
                    Some(scale * 1.25)
                );
                w.get_mut::<Boss>(id).unwrap().next = 0.;
            }
            w.resource_mut::<Run>().elapsed += 3.;
            app.update();
            for &(id, ..) in &ids {
                let b = app.world().get::<Boss>(id).unwrap();
                assert_eq!(b.next, if b.lord { 5.1 } else { 5.1 * 1.25 });
                assert_eq!(b.casting.unwrap().0, skills(z)[usize::from(b.lord)]);
            }
        }
    }

    #[test]
    fn waves_dispatch_once_at_each_deadline_and_floor_three_adds_the_second_lord() {
        for z in [3, 6, 10] {
            let map = &data::MAPS[zones::map(z)];
            let center = hero::arena(map);
            let mut r = Run::default();
            r.journey.zone = z;
            let mut app = edge_battle(r);
            app.add_systems(Update, enemies::spawn_enemies);
            for (i, at) in [90., 210., 330., 450., 600.].into_iter().enumerate() {
                for (now, count) in [(at - 0.01, i), (at, i + 1), (at + 0.01, i + 1)] {
                    app.world_mut().resource_mut::<Run>().elapsed = now;
                    app.update();
                    let w = app.world_mut();
                    let mut bosses = w.query::<&Boss>();
                    assert_eq!(bosses.iter(w).count(), count);
                    assert_eq!(
                        bosses.iter(w).filter(|b| b.lord).count(),
                        usize::from(count == 5)
                    );
                    assert!(w
                        .query_filtered::<&Transform, With<Enemy>>()
                        .iter(w)
                        .all(|t| hero::reach(t.translation, center) <= map.leash + 0.005));
                }
            }
        }
        for floor in 1..=5 {
            let mut r = Run::default();
            r.journey.floor = floor;
            r.journey.floor_began = 600.;
            let mut app = edge_battle(r);
            app.add_systems(Update, enemies::spawn_enemies);
            for now in [600.99, 601., 605.] {
                app.world_mut().resource_mut::<Run>().elapsed = now;
                app.update();
                let w = app.world_mut();
                let mut bosses = w.query::<&Boss>();
                let expected = if now < 601. {
                    0
                } else if floor < 3 {
                    1
                } else {
                    2
                };
                assert_eq!(bosses.iter(w).count(), expected);
                assert!(bosses.iter(w).all(|b| b.lord));
                assert_eq!(
                    bosses.iter(w).filter(|b| b.secondary).count(),
                    usize::from(expected == 2)
                );
            }
        }
    }

    #[test]
    fn heroic_and_endless_thresholds_change_live_casts_bolstering_and_orbs() {
        for (difficulty, floor) in Difficulty::all()
            .take(6)
            .map(|d| (d, 0))
            .chain((1..=5).map(|f| (Difficulty::default(), f)))
        {
            let rank = difficulty.rank();
            let mut r = Run {
                difficulty,
                elapsed: 4.,
                ..default()
            };
            r.journey.floor = floor;
            let center = hero::arena(&data::MAPS[r.arena_index()]);
            let mut app = edge_battle(r);
            let id = enemy(&mut app, center, Rank::Lord);
            let w = app.world_mut();
            w.get_mut::<Boss>(id).unwrap().next = 0.;
            let mut target = w.get_mut::<Enemy>(id).unwrap();
            let speed = target.speed;
            target.hp = if floor == 0 { 5000. } else { 7000. };
            w.resource_mut::<Spawner>().orb = 0.;
            w.write_message(Loot {
                pos: center,
                xp: 1,
                name: "minion",
                boss: false,
                elite: false,
            });
            app.add_systems(Update, (wind_up, bolster, explosive).chain());
            app.update();
            let w = app.world_mut();
            let boss = w.get::<Boss>(id).unwrap();
            let monster = w.get::<Enemy>(id).unwrap();
            let enrage = rank > 0 || floor > 0;
            let quick = rank >= 3 || floor > 0;
            assert_eq!(boss.frenzy, enrage);
            assert_eq!(monster.speed, speed * if enrage { 1.30 } else { 1. });
            assert_eq!(monster.bolstered, u8::from(quick));
            let cd = if floor >= 5 {
                0.56
            } else if quick {
                0.75
            } else {
                1.
            };
            assert_eq!(boss.next, cd * if enrage { 5.1 } else { 7.4 });
            let armed = rank == 5 || floor >= 3;
            let mut bombs = w.query::<&Explosive>();
            assert_eq!(bombs.iter(w).count(), usize::from(armed));
            let hp = w.resource::<Run>().hp;
            w.resource_mut::<Run>().elapsed += 5.;
            app.update();
            assert_eq!(app.world().resource::<Run>().hp < hp, armed);
            assert_eq!(bombs.iter(app.world()).count(), 0);
        }
    }

    #[test]
    fn normal_lords_and_heroics_alternate_skills_with_phase_offset() {
        let mut r = Run::default();
        for z in 0..13 {
            r.journey.zone = z;
            let [first, second] = skills(z);
            r.difficulty = default();
            let mut b = Boss::new(false, 0, false);
            assert_eq!([b.select(&r), b.select(&r)], [first, first]);
            let mut lord = Boss::new(true, 0, false);
            assert_eq!([lord.select(&r), lord.select(&r)], [first, second]);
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
