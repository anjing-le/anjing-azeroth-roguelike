//! The run owns timing. The world owns the actual animated lid and the hero pose.
//! Suspending during a cast therefore saves no transient ECS identifiers.
use super::{BossChest, BossChestOpened};
use crate::{
    creature_anim::MovementState,
    go_anim::{GoAnim, LocalLid},
    net::ObjectStore,
    survivors::{
        data,
        hero::Hero,
        i18n::{HudFont, Locale},
        panel::*,
        units::{self, Fx},
        Notice, Phase, Run, Selection,
    },
};
use bevy::prelude::*;
use std::time::Duration;

const CAST: Duration = Duration::from_secs(2);
const HOLY_LIGHT: u32 = 635;
const LOOTING: u32 = 0x400;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(in crate::survivors) enum Finale {
    Approach,
    Unlocking(Duration),
    Opening(Duration),
}

impl Run {
    pub(in crate::survivors) fn opening_chest(&self) -> bool {
        self.finale
            .as_ref()
            .is_some_and(|f| !matches!(f, Finale::Approach))
    }
}

pub(in crate::survivors) fn in_finale(run: Res<Run>) -> bool {
    run.finale.is_some()
}

pub(in crate::survivors) fn lord(map: usize) -> Option<&'static str> {
    data::roster(map).bosses.get(4).map(|b| b.name)
}

/// A two-lord floor has one final cache with the zone lord's drop table,
/// independent of which of the pair died last (including simultaneous kills).
pub(in crate::survivors) fn boss_drop(
    r: &mut Run,
    name: &'static str,
    remaining: &mut u8,
) -> Option<&'static str> {
    if r.finale.is_some() {
        return None;
    }
    let last = lord(r.arena_index());
    if r.journey.floor > 0 {
        *remaining = remaining.saturating_sub(1);
        if *remaining != 0 {
            return None;
        }
    } else if last != Some(name) {
        return Some(name);
    }
    r.finale = Some(Finale::Approach);
    Some(last.unwrap_or(name))
}

impl Finale {
    /// The initiating frame never contributes its previous delta. Only active,
    /// visible real time counts, independent of the current heroic speed.
    fn tick(&mut self, dt: Duration, lid: Option<bool>) -> Step {
        match self {
            Self::Unlocking(t) => {
                *t = t.saturating_add(dt);
                if *t >= CAST {
                    *self = Self::Opening(Duration::ZERO);
                    return Step::Raise;
                }
            }
            Self::Opening(t) => {
                *t = t.saturating_add(dt);
                // Missing or partial local data must never trap a saved run.
                if lid == Some(true)
                    || (lid.is_none() && *t >= Duration::from_millis(666))
                    || *t >= Duration::from_secs(3)
                {
                    return Step::Ready;
                }
            }
            Self::Approach => {}
        }
        Step::Wait
    }
}
#[derive(Debug, PartialEq)]
enum Step {
    Wait,
    Raise,
    Ready,
}

pub(in crate::survivors) fn advance(
    mut cmd: Commands,
    mut r: ResMut<Run>,
    time: Res<Time<Real>>,
    chests: Query<(Entity, &Transform, &BossChest, Option<&GoAnim>)>,
    player: Query<Entity, With<Hero>>,
    mut fx: Fx,
    mut opened: MessageWriter<BossChestOpened>,
    selection: Res<Selection>,
    mut next: ResMut<NextState<Phase>>,
) {
    let Some(stage) = &mut r.finale else { return };
    let Some((entity, tf, chest, anim)) = chests.iter().find(|(_, _, c, _)| c.lord) else {
        return;
    };
    match stage.tick(time.delta(), anim.map(GoAnim::lid_raised)) {
        Step::Wait => (),
        Step::Raise => {
            cmd.entity(entity).insert(LocalLid::Raise);
            cmd.entity(chest.marker).try_despawn();
            fx.impact(entity, HOLY_LIGHT);
            if let Ok(hero) = player.single() {
                fx.impact(hero, HOLY_LIGHT);
            }
            r.sounds.chest = true;
            r.sounds.roll(super::Rarity::Epic);
        }
        Step::Ready => {
            cmd.entity(entity).try_despawn();
            cmd.entity(chest.pin).try_despawn();
            super::heal(&mut r);
            super::on_boss_chest_opened(&mut opened, chest.boss, selection.map, tf.translation);
            r.finale = None;
            r.won = true;
            next.set(Phase::Cleared);
        }
    }
}

pub(super) fn start(r: &mut Run) {
    r.finale = Some(Finale::Unlocking(Duration::ZERO));
    r.ride.interrupt(r.elapsed);
    r.banners.retain(|(n, _)| !matches!(n, Notice::Slain(_)));
    r.sounds.unlocking = true;
}

/// The locally spawned survivor uses the remote-unit branch of the shared
/// animation selector. Preserve every unrelated flag when entering/leaving Loot.
pub(in crate::survivors) fn loot_pose(
    run: Res<Run>,
    mut hero: Query<(&mut Transform, &mut ObjectStore, &mut MovementState), With<Hero>>,
    chests: Query<(&Transform, &BossChest), Without<Hero>>,
) {
    let Ok((mut tf, mut store, mut mv)) = hero.single_mut() else {
        return;
    };
    let kneel = matches!(run.finale, Some(Finale::Unlocking(_)));
    let flags = store.0.unit_flags();
    let updated = if kneel {
        flags | LOOTING
    } else {
        flags & !LOOTING
    };
    if flags != updated {
        store
            .0
            .merge(benilla_protocol::messages::ObjectFields::from_pairs(&[(
                benilla_protocol::field::FIELD_UNIT_FLAGS,
                updated,
            )]));
    }
    if run.opening_chest() {
        mv.flags = 0;
        mv.speed = 0.;
        mv.vertical_speed = 0.;
        if let Some((at, _)) = chests.iter().find(|(_, c)| c.lord) {
            let look = units::flat(at.translation - tf.translation);
            if look.length_squared() > 0.0001 {
                tf.rotation = Quat::from_rotation_y(units::yaw_toward(look));
            }
        }
    }
}

#[derive(Component)]
pub(in crate::survivors) struct CastBar;
#[derive(Component)]
pub(in crate::survivors) struct CastFill;

pub(in crate::survivors) fn cast_bar(
    mut commands: Commands,
    run: Res<Run>,
    phase: Res<State<Phase>>,
    roots: Query<Entity, With<CastBar>>,
    mut fills: Query<&mut Node, With<CastFill>>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    scale: Res<UiScale>,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
) {
    let Some(Finale::Unlocking(elapsed)) = run
        .finale
        .as_ref()
        .filter(|_| *phase.get() == Phase::Playing)
    else {
        for e in &roots {
            commands.entity(e).try_despawn();
        }
        return;
    };
    let progress = percent(elapsed.as_secs_f32() * 100. / CAST.as_secs_f32());
    if let Ok(mut fill) = fills.single_mut() {
        fill.width = progress;
        return;
    }
    let Ok(win) = windows.single() else { return };
    let s = scale.0.min(1.25);
    let width = (win.width() * 0.48 / s).clamp(300., 456.);
    let theme = Theme::new(*lang, &fonts);
    commands
        .spawn((
            CastBar,
            GlobalZIndex(414),
            Node {
                position_type: PositionType::Absolute,
                bottom: percent(24),
                width: percent(100),
                height: px(52.),
                justify_content: JustifyContent::Center,
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
        ))
        .with_children(|p| {
            p.spawn((
                frame(
                    Node {
                        width: px(width),
                        height: px(48.),
                        ..default()
                    },
                    GOLD,
                    DARK,
                ),
                BoxShadow::new(Color::BLACK, px(0.), px(2.), px(2.), px(12.)),
            ))
            .with_children(|p| {
                theme.center(
                    p,
                    at(0., 0., width - 2., 28.),
                    theme.t("Opening boss chest...", "正在开启首领宝箱..."),
                    18.,
                    PALE,
                );
                p.spawn(frame(at(6., 29., width - 14., 12.), EDGE, Color::BLACK))
                    .with_children(|p| {
                        p.spawn((
                            CastFill,
                            Node {
                                width: progress,
                                height: percent(100),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(1., 0.71, 0.025)),
                        ))
                        .with_children(|p| line(p, at(0., 0., 1., 10.), GOLD));
                    });
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::{chest, hero, zones};

    #[test]
    fn four_instant_caches_then_one_safe_lord_cache_even_on_double_floors() {
        for z in 0..crate::survivors::gear::loot_table::ZONES.len() {
            let mut r = Run::default();
            r.journey.zone = z;
            let bosses = &data::roster(zones::map(z)).bosses;
            let mut remaining = 0;
            for boss in &bosses[..4] {
                assert_eq!(
                    boss_drop(&mut r, boss.name, &mut remaining),
                    Some(boss.name)
                );
                assert!(r.finale.is_none());
            }
            let last = bosses[4].name;
            assert_eq!(boss_drop(&mut r, last, &mut remaining), Some(last));
            assert!(!r.opening_chest());
            let hp = r.hp;
            assert_eq!(hero::hurt_hero(&mut r, Entity::PLACEHOLDER, 99999.), 0.);
            assert_eq!(r.hp, hp);
            for pair in [[3, 4], [4, 3]] {
                r.finale = None;
                r.journey.floor = 3;
                remaining = 2;
                assert_eq!(
                    boss_drop(&mut r, bosses[pair[0]].name, &mut remaining),
                    None
                );
                assert_eq!(
                    boss_drop(&mut r, bosses[pair[1]].name, &mut remaining),
                    Some(last)
                );
                assert_eq!(boss_drop(&mut r, last, &mut remaining), None);
                assert_eq!(r.finale, Some(Finale::Approach));
            }
        }
    }

    #[test]
    fn unlock_takes_exactly_two_active_seconds_across_a_suspend_and_waits_for_the_lid() {
        let mut r = Run::default();
        start(&mut r);
        assert!(r.opening_chest() && r.sounds.unlocking);
        assert_eq!(
            r.finale
                .as_mut()
                .unwrap()
                .tick(Duration::from_millis(1387), None),
            Step::Wait
        );
        let mut r: Run = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert!(!r.sounds.unlocking);
        let f = r.finale.as_mut().unwrap();
        assert_eq!(f.tick(Duration::from_millis(612), None), Step::Wait);
        assert_eq!(f.tick(Duration::from_micros(999), None), Step::Wait);
        assert_eq!(f.tick(Duration::from_micros(1), None), Step::Raise);
        assert_eq!(f.tick(Duration::from_millis(700), Some(false)), Step::Wait);
        assert_eq!(f.tick(Duration::ZERO, Some(true)), Step::Ready);
        let mut v = serde_json::to_value(r).unwrap();
        v.as_object_mut().unwrap().remove("finale");
        assert!(serde_json::from_value::<Run>(v).unwrap().finale.is_none());
    }

    #[test]
    fn native_lord_chest_and_loot_flag_drive_the_hero_and_release_other_flags() {
        use benilla_protocol::{field::FIELD_UNIT_FLAGS, messages::ObjectFields};
        let mut app = App::new();
        let mut r = Run::default();
        start(&mut r);
        let name = lord(r.arena_index()).unwrap();
        chest::spawn(&mut app.world_mut().commands(), &mut r, Vec3::X * 2., name);
        app.world_mut().flush();
        let e = app
            .world_mut()
            .spawn((
                Hero { air: 0., vy: 0. },
                Transform::default(),
                MovementState::default(),
                ObjectStore(ObjectFields::from_pairs(&[(FIELD_UNIT_FLAGS, 0x40)])),
            ))
            .id();
        app.insert_resource(r).add_systems(Update, loot_pose);
        app.update();
        let go = app
            .world_mut()
            .query_filtered::<&ObjectStore, With<BossChest>>()
            .single(app.world())
            .unwrap();
        assert_eq!(go.0.gameobject_type_id(), 3);
        assert_eq!(go.0.gameobject_state(), Some(1));
        assert!(crate::go_anim::go_animates(go.0.gameobject_type_id()));
        assert!(
            app.world()
                .get::<Transform>(e)
                .unwrap()
                .forward()
                .as_vec3()
                .distance(Vec3::X)
                < 0.001
        );
        assert_eq!(
            app.world().get::<ObjectStore>(e).unwrap().0.unit_flags(),
            0x440
        );
        app.world_mut().resource_mut::<Run>().finale = Some(Finale::Opening(Duration::ZERO));
        app.update();
        assert_eq!(
            app.world().get::<ObjectStore>(e).unwrap().0.unit_flags(),
            0x40
        );
    }
}
