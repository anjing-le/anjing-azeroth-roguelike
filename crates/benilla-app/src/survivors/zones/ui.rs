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

pub(super) const CAST_BORDER: &str = r"Interface\CastingBar\UI-CastingBar-Border";
pub(super) const CAST_SPARK: &str = r"Interface\CastingBar\UI-CastingBar-Spark";
const CAST_BAR_W: f32 = 240.;
const CAST_BAR_H: f32 = 18.;

#[derive(Component)]
pub(in crate::survivors) enum Meter {
    Strip(usize),
    Hp(usize),
    CastBox,
    CastFill,
    CastSpark,
    Slaughter,
    Campaign,
}
#[derive(Component)]
pub(in crate::survivors) struct CastIcon;
#[derive(Component)]
pub(in crate::survivors) enum Label {
    Name(usize),
    Health(usize),
    Cast,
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
            Label::Name(_) | Label::Cast => size,
        };
        b.spawn((
            id,
            hud::PhoneText(size, phone),
            hud::text_bundle(f, "", size, color),
            FocusPolicy::Pass,
        ));
    });
}
fn cast_top(live_bosses: usize) -> f32 {
    74. + live_bosses.clamp(1, 2) as f32 * 31. + 6.
}
fn cast_progress(skill: Skill, deadline: f32, now: f32, pressure: bool) -> f32 {
    let total = skill.warning(pressure).max(0.01);
    (1. - (deadline - now) / total).clamp(0., 1.)
}
fn skill_name(skill: Skill, l: Locale) -> &'static str {
    match skill {
        Skill::Rain => l.text("Rain of Fire", "火焰之雨"),
        Skill::Rift => l.text("Shadow Rift", "暗影裂隙"),
        Skill::Charge => l.text("Charge", "冲锋"),
        Skill::Guard => l.text("Guards", "召唤护卫"),
    }
}
pub(in crate::survivors) fn bosses(root: &mut ChildSpawnerCommands, f: &Handle<Font>) {
    for i in 0..2 {
        root.spawn((
            Meter::Strip(i),
            frame(
                Node {
                    position_type: PositionType::Absolute,
                    left: px(3.),
                    top: px(74. + i as f32 * 31.),
                    width: px(398.),
                    height: px(28.),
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
                ImageNode {
                    color: Color::NONE,
                    ..default()
                },
                hud::UiArt::tinted(
                    r"Interface\TargetingFrame\UI-StatusBar",
                    Color::srgb(0.75, 0.43, 0.08),
                ),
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
    // Classic WoW 1.12.1 golden Boss CastingBar anchored directly under the active boss frames.
    root.spawn((
        Meter::CastBox,
        Node {
            position_type: PositionType::Absolute,
            left: px((404. - CAST_BAR_W) * 0.5 + 10.),
            top: px(cast_top(1)),
            width: px(CAST_BAR_W),
            height: px(CAST_BAR_H),
            display: Display::None,
            ..default()
        },
        BackgroundColor(Color::srgba(0.03, 0.02, 0.01, 0.85)),
        FocusPolicy::Pass,
    ))
    .with_children(|bar| {
        bar.spawn((
            Meter::CastFill,
            Node {
                position_type: PositionType::Absolute,
                left: px(0.),
                top: px(0.),
                width: percent(0),
                height: percent(100),
                ..default()
            },
            ImageNode {
                color: Color::NONE,
                ..default()
            },
            hud::UiArt::tinted(
                r"Interface\TargetingFrame\UI-StatusBar",
                Color::srgb(1., 0.72, 0.08),
            ),
            FocusPolicy::Pass,
        ));
        bar.spawn((
            Meter::CastSpark,
            Node {
                position_type: PositionType::Absolute,
                left: px(-12.),
                top: px(-8.),
                width: px(24.),
                height: px(34.),
                ..default()
            },
            ImageNode {
                color: Color::NONE,
                ..default()
            },
            hud::UiArt::crop(CAST_SPARK, [0., 1., 0., 1.]),
            FocusPolicy::Pass,
        ));
        // Stock 256×64 border scales proportionally over the 195×13 bar interior.
        bar.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(-37.5),
                top: px(-29.),
                width: px(315.),
                height: px(78.),
                ..default()
            },
            ImageNode {
                color: Color::NONE,
                ..default()
            },
            hud::UiArt::crop(CAST_BORDER, [0., 1., 0., 1.]),
            FocusPolicy::Pass,
        ));
        bar.spawn((
            at(-29., -3., 24., 24.),
            BorderColor::all(GOLD),
            BackgroundColor(DARK),
            FocusPolicy::Pass,
        ))
        .with_child((
            CastIcon,
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
            ImageNode::default(),
            hud::SpellIcon(Skill::Rain.spell()),
            FocusPolicy::Pass,
        ));
        label(
            bar,
            f,
            at(6., -1., CAST_BAR_W - 12., CAST_BAR_H + 1.),
            Label::Cast,
            13.,
            Color::WHITE,
            JustifyContent::Center,
        );
    });
}
pub(in crate::survivors) fn campaign(root: &mut ChildSpawnerCommands, f: &Handle<Font>) {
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
fn name(e: &Enemy, b: &Boss, l: Locale) -> String {
    let mut title = l.text(e.def.name, i18n::boss(e.def.name)).to_owned();
    if b.frenzy {
        title.push_str(l.text("   Enraged", "   狂暴"));
    }
    title
}
#[allow(clippy::too_many_arguments)]
pub(in crate::survivors) fn refresh(
    mut commands: Commands,
    r: Res<Run>,
    l: Res<Locale>,
    phase: Res<State<Phase>>,
    bosses: Query<(Entity, &Enemy, &Boss)>,
    orbs: Query<(&Enemy, &Explosive)>,
    mut meters: Query<(&Meter, &mut Node, Option<&mut ImageNode>)>,
    mut cast_icon: Query<(Entity, &mut hud::SpellIcon), With<CastIcon>>,
    mut labels: Query<(&Label, &mut Text)>,
) {
    if matches!(phase.get(), Phase::Menu | Phase::GameOver) {
        return;
    }
    let mut live: Vec<_> = bosses.iter().filter(|(_, e, _)| !e.dead).collect();
    // With overlapping arrivals, show the next imminent casts first.
    live.sort_unstable_by_key(|(id, _, b)| (b.casting.is_none(), !b.lord, !b.frenzy, *id));
    let rules = r.rules();
    let active_cast = live.iter().find_map(|(_, _, b)| {
        b.casting
            .filter(|(_, deadline)| *deadline > r.elapsed)
            .map(|(skill, deadline)| (skill, deadline, b.frenzy))
    });
    let progress = (r.journey.slaughter / SLAUGHTER).clamp(0., 1.);
    for (m, mut n, img) in &mut meters {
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
                    if let Some(mut img) = img {
                        let color = if b.frenzy {
                            Color::srgb(1., 0.14, 0.08)
                        } else {
                            Color::srgb(0.82, 0.45, 0.08)
                        };
                        if img.image != Handle::default() && img.color != color {
                            img.color = color;
                        }
                    }
                }
            }
            Meter::CastBox => {
                let mode = if active_cast.is_some() {
                    Display::Flex
                } else {
                    Display::None
                };
                if n.display != mode {
                    n.display = mode;
                }
                let top = px(cast_top(live.len()));
                if n.top != top {
                    n.top = top;
                }
            }
            Meter::CastFill => {
                if let Some((skill, deadline, frenzy)) = active_cast {
                    let frac = cast_progress(skill, deadline, r.elapsed, rules.pressure);
                    let w = percent(frac * 100.);
                    if n.width != w {
                        n.width = w;
                    }
                    if let Some(mut img) = img {
                        let color = if frenzy {
                            Color::srgb(1., 0.42, 0.08)
                        } else {
                            Color::srgb(1., 0.72, 0.08)
                        };
                        if img.image != Handle::default() && img.color != color {
                            img.color = color;
                        }
                    }
                }
            }
            Meter::CastSpark => {
                if let Some((skill, deadline, _)) = active_cast {
                    let frac = cast_progress(skill, deadline, r.elapsed, rules.pressure);
                    let left = px(frac * CAST_BAR_W - 12.);
                    if n.left != left {
                        n.left = left;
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
    if let (Some((skill, _, _)), Ok((entity, mut icon))) = (active_cast, cast_icon.single_mut()) {
        let spell = skill.spell();
        if icon.0 != spell {
            icon.0 = spell;
            commands.entity(entity).remove::<hud::IconDone>();
        }
    }
    for (kind, mut text) in &mut labels {
        let value = match *kind {
            Label::Name(i) => live
                .get(i)
                .map(|(_, e, b)| name(e, b, *l))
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
            Label::Cast => active_cast
                .map(|(skill, deadline, _)| {
                    format!(
                        "{}   {:.1}s",
                        skill_name(skill, *l),
                        (deadline - r.elapsed).max(0.)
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
                "{} {}%   ·   {} {}   ·   {} {}",
                l.text("Rush", "屠戮"),
                (progress * 100.) as u32,
                hud::compact(r.run_gold as f64),
                l.text("gold", "金币"),
                l.text("Cache", "宝箱"),
                crate::survivors::chest::world_chest_cost(r.world_chests_opened),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boss_cast_bar_tracks_pressure_and_fits_above_raid_banner() {
        for skill in [Skill::Rain, Skill::Rift, Skill::Charge, Skill::Guard] {
            let normal = skill.warning(false);
            let fast = skill.warning(true);
            assert!(fast < normal);
            assert!((cast_progress(skill, 10. + normal, 10., false) - 0.).abs() < 1e-4);
            assert!((cast_progress(skill, 10. + normal, 10. + normal * 0.5, false) - 0.5).abs() < 1e-4);
            assert!((cast_progress(skill, 10. + fast, 10. + fast * 0.5, true) - 0.5).abs() < 1e-4);
            assert_eq!(cast_progress(skill, 10., 12., false), 1.);
            assert!(!skill_name(skill, Locale::En).is_empty());
            assert!(!skill_name(skill, Locale::Zh).is_empty());
        }
        // Under 1 or 2 boss bars, the cast bar clears the raid warning banner at y=190.
        assert!(cast_top(1) + CAST_BAR_H < 190.);
        assert!(cast_top(2) + CAST_BAR_H < 190.);
    }
}
