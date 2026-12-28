//! Two slots prioritize active warnings, then the final boss. No entity churn as HP changes.
use super::{
    combat::{Boss, Explosive},
    Skill,
};
use crate::survivors::{
    enemies::{Enemy, SLAUGHTER},
    hud,
    i18n::{self, Locale},
    panel::*,
    Phase, Run,
};
use bevy::{prelude::*, ui::FocusPolicy};

#[derive(Component)]
pub(in crate::survivors) enum Meter {
    Strip(usize),
    Hp(usize),
    Slaughter,
    Campaign,
}
#[derive(Component)]
pub(in crate::survivors) enum Label {
    Name(usize),
    Health(usize),
    Status,
    Money,
}
fn label(
    p: &mut ChildSpawnerCommands,
    f: &Handle<Font>,
    n: Node,
    id: Label,
    size: f32,
    color: Color,
    align: JustifyContent,
) {
    p.spawn((
        Node {
            align_items: AlignItems::Center,
            justify_content: align,
            ..n
        },
        FocusPolicy::Pass,
    ))
    .with_children(|b| {
        let phone = match id {
            Label::Status | Label::Money => size + 2.,
            Label::Health(_) => 15.,
            Label::Name(_) => size,
        };
        b.spawn((
            id,
            hud::PhoneText(size, phone),
            hud::text_bundle(f, "", size, color),
            FocusPolicy::Pass,
        ));
    });
}
pub(in crate::survivors) fn spawn(root: &mut ChildSpawnerCommands, f: &Handle<Font>) {
    for i in 0..2 {
        root.spawn((
            Meter::Strip(i),
            frame(
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(50),
                    margin: UiRect::left(px(-199)),
                    top: px(74. + i as f32 * 31.),
                    width: px(398),
                    height: px(28),
                    display: Display::None,
                    ..default()
                },
                GOLD,
                DARK,
            ),
            FocusPolicy::Pass,
        ))
        .with_children(|p| {
            p.spawn((
                Meter::Hp(i),
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(Color::srgb(0.75, 0.43, 0.08)),
                FocusPolicy::Pass,
            ));
            label(
                p,
                f,
                at(9., 0., 285., 26.),
                Label::Name(i),
                14.,
                PALE,
                JustifyContent::FlexStart,
            );
            label(
                p,
                f,
                at(294., 0., 94., 26.),
                Label::Health(i),
                13.,
                GOLD,
                JustifyContent::FlexEnd,
            );
        });
    }
    root.spawn((
        Meter::Campaign,
        crate::survivors::hud_layout::Dock::Campaign,
        frame(
            Node {
                position_type: PositionType::Absolute,
                left: px(14),
                bottom: px(26),
                width: px(284),
                height: px(56),
                ..default()
            },
            EDGE,
            Color::srgba(0.028, 0.018, 0.01, 0.72),
        ),
        FocusPolicy::Pass,
    ))
    .with_children(|p| {
        label(
            p,
            f,
            at(10., 1., 263., 23.),
            Label::Status,
            14.,
            PALE,
            JustifyContent::FlexStart,
        );
        label(
            p,
            f,
            at(10., 22., 263., 21.),
            Label::Money,
            13.,
            GOLD,
            JustifyContent::FlexStart,
        );
        p.spawn((
            at(9., 45., 264., 4.),
            BackgroundColor(Color::srgb(0.16, 0.1, 0.07)),
            FocusPolicy::Pass,
        ))
        .with_children(|b| {
            b.spawn((
                Meter::Slaughter,
                Node {
                    width: percent(0),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(Color::srgb(1., 0.43, 0.04)),
                FocusPolicy::Pass,
            ));
        });
    });
}
fn name(e: &Enemy, b: &Boss, l: Locale, now: f32) -> String {
    let mut title = l.text(e.def.name, i18n::boss(e.def.name)).to_owned();
    if b.frenzy {
        title.push_str(l.text("   Enraged", "   狂暴"));
    }
    if let Some((skill, deadline)) = b.casting {
        let cast = match skill {
            Skill::Rain => l.text("Rain of Fire", "火焰之雨"),
            Skill::Rift => l.text("Shadow Rift", "暗影裂隙"),
            Skill::Charge => l.text("Charge", "冲锋"),
            Skill::Guard => l.text("Guards", "召唤护卫"),
        };
        title += &format!("   {cast} {:.1}s", (deadline - now).max(0.));
    }
    title
}
pub(in crate::survivors) fn refresh(
    r: Res<Run>,
    l: Res<Locale>,
    phase: Res<State<Phase>>,
    bosses: Query<(Entity, &Enemy, &Boss)>,
    orbs: Query<(&Enemy, &Explosive)>,
    mut meters: Query<(&Meter, &mut Node, Option<&mut BackgroundColor>)>,
    mut labels: Query<(&Label, &mut Text)>,
) {
    if matches!(phase.get(), Phase::Menu | Phase::GameOver) {
        return;
    }
    let mut live: Vec<_> = bosses.iter().filter(|(_, e, _)| !e.dead).collect();
    // With overlapping arrivals, show the next imminent casts first.
    live.sort_unstable_by_key(|(id, _, b)| (b.casting.is_none(), !b.lord, !b.frenzy, *id));
    let progress = (r.journey.slaughter / SLAUGHTER).clamp(0., 1.);
    for (m, mut n, bg) in &mut meters {
        match *m {
            Meter::Campaign => {
                // Practice has no boss timer, economy or slaughter wave.
                let mode = if r.training {
                    Display::None
                } else {
                    Display::Flex
                };
                if n.display != mode {
                    n.display = mode;
                }
            }
            Meter::Strip(i) => {
                let mode = if live.len() > i {
                    Display::Flex
                } else {
                    Display::None
                };
                if n.display != mode {
                    n.display = mode;
                }
            }
            Meter::Hp(i) => {
                if let Some((_, e, b)) = live.get(i) {
                    let w = percent((e.hp / e.max_hp).clamp(0., 1.) * 100.);
                    if n.width != w {
                        n.width = w;
                    }
                    if let Some(mut bg) = bg {
                        let color = if b.frenzy {
                            Color::srgb(1., 0.055, 0.035)
                        } else {
                            Color::srgb(0.75, 0.43, 0.08)
                        };
                        if bg.0 != color {
                            bg.0 = color;
                        }
                    }
                }
            }
            Meter::Slaughter => {
                let w = percent(progress * 100.);
                if n.width != w {
                    n.width = w;
                }
            }
        }
    }
    let rules = r.rules();
    for (kind, mut text) in &mut labels {
        let value = match *kind {
            Label::Name(i) => live
                .get(i)
                .map(|(_, e, b)| name(e, b, *l, r.elapsed))
                .unwrap_or_default(),
            Label::Health(i) => live
                .get(i)
                .map(|(_, e, _)| {
                    format!(
                        "{}   {:.0}%",
                        hud::compact(e.hp.into()),
                        100. * e.hp / e.max_hp
                    )
                })
                .unwrap_or_default(),
            Label::Status => {
                let mut line = r
                    .daily
                    .as_ref()
                    .map(|d| d.title(*l))
                    .unwrap_or_else(|| r.difficulty.label(*l).to_owned());
                if rules.bolstering && r.daily.is_none() {
                    line.push_str(l.text("   ·   Bolstering", "   ·   激励"));
                }
                if rules.explosive {
                    if r.daily.is_none() {
                        line.push_str(l.text("   ·   Explosive", "   ·   易爆"));
                    }
                    if let Some((_, fuse)) = orbs.iter().find(|(e, _)| !e.dead) {
                        line += &format!(" {:.1}s", (fuse.0 - r.elapsed).max(0.));
                    }
                }
                if !rules.bolstering && r.daily.is_none() {
                    if let Some(s) =
                        crate::survivors::gear::loot_table::TIMES.get(r.bosses as usize)
                    {
                        line += &format!(
                            "   ·   {}  {}:{:02}",
                            l.text("Next boss", "下位首领"),
                            s / 60,
                            s % 60
                        );
                    } else if !r.journey.cleared && !live.iter().any(|(_, _, b)| b.lord) {
                        line.push_str(l.text("   ·   Open the final chest", "   ·   领取关底宝箱"));
                    }
                }
                line
            }
            Label::Money => format!(
                "{} {}%    ·    {} {}    ·    {} {}",
                l.text("Rush", "屠戮"),
                (progress * 100.) as u32,
                hud::compact(r.run_gold as f64),
                l.text("run gold", "局内金币"),
                hud::compact(r.journey.marks as f64),
                l.text("marks", "印记")
            ),
        };
        if text.0 != value {
            text.0 = value;
        }
    }
}

/// Draw the perimeter over the crowd. The actual ground model remains in world
/// space. This second cue uses a stock white texel, so it also works with FX off.
pub(super) const STROKE: &str = r"Interface\Buttons\WHITE8X8";
#[derive(Component)]
pub(in crate::survivors) enum Danger {
    Edge(Entity, usize),
    Fuse(Entity),
}
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(in crate::survivors) fn warnings(
    mut commands: Commands,
    r: Res<Run>,
    scale: Res<UiScale>,
    phase: Res<State<Phase>>,
    camera: Query<(&Camera, &Transform), With<benilla_world::view::WorldCamera>>,
    markers: Query<(Entity, Ref<super::combat::Warning>)>,
    orbs: Query<(Entity, Ref<Explosive>, &Transform, &Enemy)>,
    mut indicators: Query<(
        Entity,
        &Danger,
        &mut Node,
        &mut Visibility,
        &mut UiTransform,
    )>,
) {
    let Ok((cam, tf)) = camera.single() else {
        return;
    };
    let global = GlobalTransform::from(*tf);
    let project = |p: Vec3| {
        cam.world_to_viewport(&global, p)
            .ok()
            .map(|xy| xy / scale.0)
    };
    for (id, w) in &markers {
        if !w.is_added() {
            continue;
        }
        for i in 0..w.boundary.len() {
            commands.spawn((
                crate::survivors::RunEntity,
                Danger::Edge(id, i),
                GlobalZIndex(385),
                FocusPolicy::Pass,
                Visibility::Hidden,
                at(0., 0., 0., 4.),
                UiTransform::default(),
                ImageNode {
                    color: Color::NONE,
                    ..default()
                },
                hud::UiArt::tinted(STROKE, w.tint),
                BoxShadow::new(Color::BLACK, px(0), px(1), px(0), px(3)),
            ));
        }
    }
    for (id, f, _, _) in &orbs {
        if f.is_added() {
            commands.spawn((
                crate::survivors::RunEntity,
                Danger::Fuse(id),
                GlobalZIndex(390),
                FocusPolicy::Pass,
                Visibility::Hidden,
                frame(at(0., 0., 32., 32.), RED, DARK),
                UiTransform::default(),
                ImageNode::default(),
                hud::SpellIcon(super::combat::NOVA),
            ));
        }
    }
    for (id, cue, mut n, mut vis, mut tr) in &mut indicators {
        *vis = Visibility::Hidden;
        match *cue {
            Danger::Edge(src, i) => {
                let Ok((_, mark)) = markers.get(src) else {
                    commands.entity(id).try_despawn();
                    continue;
                };
                let a = mark.boundary[i];
                let b = mark.boundary[(i + 1) % mark.boundary.len()];
                let (Some(a), Some(b)) = (project(a), project(b)) else {
                    continue;
                };
                let span = b - a;
                let w = span.length();
                if !(0.5..2500.).contains(&w) {
                    continue;
                }
                let mid = (a + b) * 0.5;
                n.left = px(mid.x - w * 0.5 - 0.8);
                n.top = px(mid.y - 1.8);
                n.width = px(w + 1.6);
                n.height = px(3.6);
                tr.rotation = Rot2::radians(span.to_angle());
            }
            Danger::Fuse(src) => {
                let Ok((_, f, tf, en)) = orbs.get(src) else {
                    commands.entity(id).try_despawn();
                    continue;
                };
                if en.dead {
                    commands.entity(id).try_despawn();
                    continue;
                }
                let Some(mid) = project(tf.translation + Vec3::Y * 1.6) else {
                    continue;
                };
                n.left = px(mid.x - 16.);
                n.top = px(mid.y - 16.);
                tr.scale = Vec2::splat(1. + 0.12 * ((f.0 - r.elapsed) * 12.).sin());
            }
        }
        if *phase.get() == Phase::Playing {
            *vis = Visibility::Inherited;
        }
    }
}
