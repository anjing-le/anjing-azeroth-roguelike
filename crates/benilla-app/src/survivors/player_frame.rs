//! Mirrored 1.12 target frame, with a race portrait and a class fallback.
use super::{
    action_bar::Action,
    hud::{self, UiArt},
    hud_layout::Dock,
    i18n::Locale,
    panel::{at, GOLD, PALE},
    rare, Run,
};
use crate::glue::art::{class_tc, race_tc};
use bevy::{prelude::*, ui::FocusPolicy};
const BORDER: &str = r"Interface\TargetingFrame\UI-TargetingFrame";
const LEVEL: &str = r"Interface\TargetingFrame\UI-TargetingFrame-LevelBackground";
const RACES: &str = r"Interface\Glues\CharacterCreate\UI-CharacterCreate-Races";
const CLASSES: &str = r"Interface\Glues\CharacterCreate\UI-CharacterCreate-Classes";
const STATUS: &str = r"Interface\TargetingFrame\UI-StatusBar";

#[derive(Component)]
enum Field {
    Level,
    Name,
    Health,
    Class,
}
#[derive(Component)]
struct Portrait;
#[derive(Component)]
struct Fill(bool);

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, update.after(hud::refresh_hud).before(hud::fill_art));
}
fn art() -> ImageNode {
    ImageNode {
        color: Color::NONE,
        ..default()
    }
}
pub(super) fn spawn(root: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    root.spawn((Dock::Player, Node::default(), FocusPolicy::Pass))
        .with_children(|p| {
            p.spawn((
                Button,
                Action::Character,
                hud::TipFor::Micro(Action::Character),
                at(4., 0., 211., 82.),
            ))
            .with_children(|f| {
                f.spawn((
                    Portrait,
                    Node {
                        border_radius: BorderRadius::MAX,
                        ..at(18., 10., 57., 57.)
                    },
                    art(),
                    FocusPolicy::Pass,
                ));
                f.spawn((
                    at(79., 16., 118., 43.),
                    BackgroundColor(Color::srgba(0.015, 0.018, 0.025, 0.86)),
                    FocusPolicy::Pass,
                ));
                // The transparent bar aperture on this build spans source x31..145.
                for shield in [false, true] {
                    let color = if shield {
                        Color::srgba(1., 1., 1., 0.94)
                    } else {
                        Color::srgb(0.13, 0.81, 0.15)
                    };
                    f.spawn((
                        Fill(shield),
                        at(
                            82.,
                            if shield { 30. } else { 17. },
                            0.,
                            if shield { 4. } else { 17. },
                        ),
                        art(),
                        UiArt::tinted(STATUS, color),
                        FocusPolicy::Pass,
                    ));
                }
                f.spawn((
                    at(9., 1., 193., 75.),
                    ImageNode {
                        flip_x: true,
                        ..art()
                    },
                    UiArt::crop(BORDER, [25. / 256., 218. / 256., 9. / 128., 84. / 128.]),
                    FocusPolicy::Pass,
                ));
                f.spawn((
                    at(7., 44., 37., 37.),
                    art(),
                    UiArt::crop(LEVEL, [0., 1., 0., 1.]),
                    FocusPolicy::Pass,
                ));
                for (kind, node, size, color) in [
                    (Field::Name, at(75., 0., 128., 17.), 14., GOLD),
                    (Field::Health, at(81., 16., 116., 18.), 13., Color::WHITE),
                    (Field::Class, at(81., 36., 116., 18.), 12., PALE),
                    (Field::Level, at(8., 47., 34., 29.), 15., GOLD),
                ] {
                    f.spawn((
                        Node {
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..node
                        },
                        FocusPolicy::Pass,
                    ))
                    .with_child((
                        kind,
                        hud::centered_bundle(font, "", size, color),
                        FocusPolicy::Pass,
                    ));
                }
            });
            rare::spawn(p, font);
        });
}
fn update(
    mut cmd: Commands,
    r: Res<Run>,
    l: Res<Locale>,
    icon: Query<Entity, With<Portrait>>,
    mut bars: Query<(&Fill, &mut Node)>,
    mut labels: Query<(&Field, &mut Text, &mut TextColor, &mut TextFont)>,
    mut old: Local<Option<(Entity, u8, u8, u8)>>,
) {
    let Ok(e) = icon.single() else { return };
    let hero = r.avatar.as_ref().map(|a| &a.profile);
    let sex = hero.map_or(0, |h| h.sex);
    let key = (e, r.race, sex, r.class.id);
    if *old != Some(key) {
        *old = Some(key);
        if let Some((path, uv)) = race_tc(r.race, sex)
            .map(|uv| (RACES, uv))
            .or_else(|| class_tc(r.class.id).map(|uv| (CLASSES, uv)))
        {
            cmd.entity(e)
                .remove::<hud::ArtDone>()
                .insert(UiArt::crop(path, uv));
        }
    }
    let max = r.stats().max_hp.max(1.);
    for (Fill(shield), mut node) in &mut bars {
        let amount = if *shield { r.shield } else { r.hp };
        let w = px(114. * (amount / max).clamp(0., 1.));
        if node.width != w {
            node.width = w;
        }
    }
    let class = l.class(r.class);
    for (kind, mut text, mut color, mut font) in &mut labels {
        let new = match kind {
            Field::Name => {
                let name = hero
                    .map(|h| h.name.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(class);
                let size = (120.
                    / name
                        .chars()
                        .map(|c| if c.is_ascii() { 0.58 } else { 1. })
                        .sum::<f32>()
                        .max(1.))
                .clamp(10., 14.);
                if font.font_size != size {
                    font.font_size = size;
                }
                name.chars().take(12).collect()
            }
            Field::Health => format!("{:.0} / {:.0}", r.hp.max(0.), max),
            Field::Class => {
                let c = hud::rgb(r.class.color);
                if color.0 != c {
                    color.0 = c;
                }
                if r.shield > 0. {
                    format!("{class} +{:.0}", r.shield)
                } else {
                    class.to_owned()
                }
            }
            Field::Level => r.level.to_string(),
        };
        if text.0 != new {
            text.0 = new;
        }
    }
}

#[test]
fn player_frame_races_classes_and_level_medallion_match_the_native_atlases() {
    let p = benilla_formats::wow_data_or_skip!();
    let c = benilla_formats::open_chain(&p).unwrap();
    for (path, size) in [
        (BORDER, (256, 128)),
        (LEVEL, (64, 64)),
        (RACES, (256, 256)),
        (CLASSES, (256, 256)),
        (
            r"Interface\TargetingFrame\UI-TargetingFrame-Rare",
            (256, 128),
        ),
    ] {
        super::skin::verify_sheet(&c, path, size);
    }
    for class in super::data::CLASSES {
        assert!(class_tc(class.id).is_some());
    }
    for race in 1..=8 {
        assert!(race_tc(race, 0).is_some() && race_tc(race, 1).is_some());
    }
}
