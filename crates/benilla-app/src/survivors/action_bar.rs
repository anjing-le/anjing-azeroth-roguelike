//! One bottom shelf for active spells, passives, effects and the five micro buttons.
//! The native sprites have transparent margins. Crop the art, keep the whole cell clickable.
use super::{
    hud::{self, TipFor, UiArt},
    i18n::Locale,
    journal::{Book, Tab},
    panel::{at, GOLD},
    settings::{self, SurvivorsSettings, UiFocus},
    touch, Phase, Run,
};
use benilla_world::schedule::WorldStage;
use bevy::{prelude::*, ui::FocusPolicy, window::PrimaryWindow};

pub(super) const QUICK: &str = r"Interface\Buttons\UI-Quickslot2";
const LEFT: &str = r"Interface\MainMenuBar\UI-MainMenuBar-EndCap-Human";
const RIGHT: &str = r"Interface\MainMenuBar\UI-MainMenuBar-EndCap-Dwarf";
const HORN: &str = r"Interface\Icons\INV_Misc_Horn_01";
const SYMBOLS: [(&str, &str); 6] = [
    (
        r"Interface\Buttons\UI-MicroButton-CharacterNightElf-Up",
        r"Interface\Buttons\UI-MicroButton-CharacterNightElf-Down",
    ),
    (
        r"Interface\Buttons\UI-MicroButton-Spellbook-Up",
        r"Interface\Buttons\UI-MicroButton-Spellbook-Down",
    ),
    (
        r"Interface\Buttons\UI-MicroButton-Talents-Up",
        r"Interface\Buttons\UI-MicroButton-Talents-Down",
    ),
    (
        r"Interface\Buttons\UI-MicroButton-World-Up",
        r"Interface\Buttons\UI-MicroButton-World-Down",
    ),
    (
        r"Interface\Buttons\UI-MicroButton-MainMenu-Up",
        r"Interface\Buttons\UI-MicroButton-MainMenu-Down",
    ),
    (HORN, HORN),
];

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        input
            .after(touch::shortcuts)
            .before(WorldStage::Input)
            .run_if(super::privacy::visible),
    )
    .add_systems(
        Update,
        (layout, feedback)
            .chain()
            .after(hud::apply_ui_scale)
            .before(hud::fill_art),
    );
}
#[derive(Component)]
pub(super) struct Rack;
#[derive(Component)]
struct Wing;
#[derive(Component)]
struct Muted;
#[derive(Component, Copy, Clone, PartialEq, Eq, Debug)]
pub(super) enum Action {
    Character,
    Spells,
    Talents,
    Map,
    Menu,
    Mute,
}
impl Action {
    const ALL: [Self; 6] = [
        Self::Character,
        Self::Spells,
        Self::Talents,
        Self::Map,
        Self::Menu,
        Self::Mute,
    ];
    fn key(self) -> Option<KeyCode> {
        Some(match self {
            Self::Character => settings::CHARACTER_KEY,
            Self::Spells => KeyCode::KeyP,
            Self::Talents => KeyCode::KeyN,
            Self::Map => KeyCode::KeyM,
            Self::Menu => KeyCode::Escape,
            Self::Mute => return None,
        })
    }
    pub(super) fn label(self, l: Locale, sound: bool) -> &'static str {
        match self {
            Self::Character => l.text("Character [C]", "人物属性 [C]"),
            Self::Spells => l.text("Spellbook [P]", "本局构筑 [P]"),
            Self::Talents => l.text("Talents [N]", "天赋总览 [N]"),
            Self::Map => l.text("World map [M]", "战术地图 [M]"),
            Self::Menu => l.text("Game menu [Esc]", "系统菜单 [Esc]"),
            Self::Mute if sound => l.text("Mute", "静音"),
            Self::Mute => l.text("Enable sound", "开启声音"),
        }
    }
    fn tab(self) -> Option<Tab> {
        Some(match self {
            Self::Character => Tab::Character,
            Self::Spells => Tab::Spells,
            Self::Talents => Tab::Talents,
            _ => return None,
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn input(
    phase: Res<State<Phase>>,
    run: Res<Run>,
    focus: Res<UiFocus>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    clicks: Res<crate::glue::GlueClicks>,
    actions: Query<(Entity, &Action)>,
    mut prefs: ResMut<SurvivorsSettings>,
    mut book: ResMut<Book>,
    mut map: ResMut<super::minimap::MiniMap>,
) {
    if *phase.get() != Phase::Playing
        || focus.modal
        || focus.typing
        || run.training_panel
        || run.picking_loot()
        || run.dead_t.is_some()
    {
        book.close();
        return;
    }
    let clicked = actions
        .iter()
        .find_map(|(e, &action)| clicks.hit(e).then_some(action));
    let Some(action) = clicked.or_else(|| {
        Action::ALL
            .into_iter()
            .find(|a| a.key().is_some_and(|k| keys.just_pressed(k)))
    }) else {
        return;
    };
    match action {
        Action::Mute => prefs.sound_enabled = !prefs.sound_enabled,
        Action::Map | Action::Menu => {
            book.close();
            // Map and pause keep a single event path even on a touchscreen.
            let key = action.key().unwrap();
            if clicked.is_some() && !keys.pressed(key) {
                keys.press(key);
                keys.release(key);
            }
        }
        _ => {
            if map.big {
                map.big = false;
            }
            book.toggle(action.tab().unwrap());
        }
    }
}

#[derive(Component, Copy, Clone)]
struct Micro(usize);
#[derive(Component)]
struct PressedFace;
#[derive(Component)]
struct MicroHint;
#[derive(Component)]
struct SoundIcon;
const H: f32 = 126.;
pub(super) const WIDTH: f32 = 608.;
const MOBILE_WIDTH: f32 = 724.;
pub(super) const SLOT: f32 = 44.;
pub(super) const PIP: f32 = 26.;

fn sprite(node: Node, path: &'static str, coords: [f32; 4]) -> impl Bundle {
    (
        node,
        UiArt::crop(path, coords),
        ImageNode {
            color: Color::NONE,
            ..default()
        },
        FocusPolicy::Pass,
    )
}
pub(super) fn quick_frame(parent: &mut ChildSpawnerCommands, size: f32) {
    // The visible border is x=12..51 on a 64² sheet. Leave the icon inset by three pixels.
    parent.spawn(sprite(
        at(0., 0., size, size),
        QUICK,
        [11. / 64., 53. / 64., 11. / 64., 53. / 64.],
    ));
}

pub(super) fn spawn(parent: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    for (path, right) in [(LEFT, false), (RIGHT, true)] {
        parent.spawn((
            Wing,
            Node {
                position_type: PositionType::Absolute,
                left: if right { Val::Auto } else { px(-72.) },
                right: if right { px(-72.) } else { Val::Auto },
                bottom: px(1.),
                width: px(78.),
                height: px(62.),
                ..default()
            },
            ImageNode {
                color: Color::NONE,
                flip_x: right,
                ..default()
            },
            UiArt::crop(path, [0., 1., 0.35, 1.]),
            FocusPolicy::Pass,
        ));
    }
    parent.spawn((
        hud::AbilityRow,
        Node {
            column_gap: px(2.),
            ..at(0., H - 65., 276., SLOT)
        },
    ));
    parent.spawn((
        hud::PassiveRow,
        Node {
            column_gap: px(2.),
            row_gap: px(2.),
            flex_wrap: FlexWrap::Wrap,
            ..at(278., H - 75., 84., 54.)
        },
    ));
    for (i, action) in Action::ALL.into_iter().enumerate() {
        let (up, down) = SYMBOLS[i];
        let horn = action == Action::Mute;
        parent
            .spawn((
                Micro(i),
                action,
                TipFor::Micro(action),
                Button,
                Node {
                    position_type: PositionType::Absolute,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ))
            .with_children(|b| {
                if horn {
                    b.spawn((
                        SoundIcon,
                        sprite(
                            Node {
                                width: percent(83),
                                aspect_ratio: Some(1.),
                                ..default()
                            },
                            up,
                            [0.05, 0.95, 0.05, 0.95],
                        ),
                    ));
                    b.spawn((
                        Muted,
                        Node {
                            position_type: PositionType::Absolute,
                            ..default()
                        },
                        hud::text_bundle(font, "X", 24., Color::srgb(1., 0.19, 0.1)),
                        Visibility::Hidden,
                        FocusPolicy::Pass,
                    ));
                } else {
                    for (src, is_down) in [(up, false), (down, true)] {
                        let mut img = b.spawn(sprite(
                            Node {
                                position_type: PositionType::Absolute,
                                width: percent(96),
                                height: percent(100),
                                ..default()
                            },
                            src,
                            [2. / 32., 30. / 32., 25. / 64., 62. / 64.],
                        ));
                        if is_down {
                            img.insert((PressedFace, Visibility::Hidden));
                        }
                    }
                    b.spawn((
                        MicroHint,
                        Node {
                            position_type: PositionType::Absolute,
                            top: px(-13.),
                            ..default()
                        },
                        hud::text_bundle(font, ["C", "P", "N", "M", "Esc"][i], 12., GOLD),
                        FocusPolicy::Pass,
                    ));
                }
            });
    }
}

fn feedback(
    prefs: Res<SurvivorsSettings>,
    book: Res<Book>,
    parents: Query<(&Interaction, &Action, &Children), With<Micro>>,
    mut down: Query<&mut Visibility, With<PressedFace>>,
    mut muted: Query<&mut Visibility, (With<Muted>, Without<PressedFace>)>,
    mut colors: Query<(&mut ImageNode, Has<SoundIcon>), With<hud::ArtDone>>,
) {
    for (interaction, &action, children) in &parents {
        let pressed = *interaction == Interaction::Pressed
            || action.tab().is_some_and(|tab| book.open == Some(tab));
        for e in children.iter() {
            if let Ok(mut v) = down.get_mut(e) {
                v.set_if_neq(if pressed {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
            if let Ok(mut v) = muted.get_mut(e) {
                v.set_if_neq(if prefs.sound_enabled {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                });
            }
            if let Ok((mut img, horn)) = colors.get_mut(e) {
                let tint = if horn && !prefs.sound_enabled {
                    Color::srgb(0.45, 0.4, 0.38)
                } else if *interaction == Interaction::Hovered {
                    Color::linear_rgb(1.5, 1.35, 1.)
                } else {
                    Color::WHITE
                };
                if img.color != tint {
                    img.color = tint;
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub bounds: Rect,
    pub width: f32,
    pub scale: f32,
    pub wings: bool,
}
pub(super) fn geometry(view: Vec2, canvas: Vec2, phone: bool) -> Layout {
    let wings = !phone && view.x >= 1080. && canvas.x >= 1240.;
    let width = if phone { MOBILE_WIDTH } else { WIDTH };
    let full = width + if wings { 144. } else { 0. };
    let scale = (canvas.x * 0.54 / full).min(if phone { 1.08 } else { 1. });
    let size = Vec2::new(full, H) * scale;
    let bounds = Rect::from_center_size(Vec2::new(canvas.x * 0.5, canvas.y - size.y * 0.5), size);
    Layout {
        bounds,
        width,
        scale,
        wings,
    }
}

fn layout(
    windows: Query<&Window, With<PrimaryWindow>>,
    ui: Res<UiScale>,
    touch: Res<touch::TouchUi>,
    mut rack: Query<(&mut Node, &mut UiTransform), With<Rack>>,
    mut micros: Query<(&mut Node, &Micro), Without<Rack>>,
    mut decoration: Query<(&mut Visibility, Has<Wing>), Or<(With<Wing>, With<MicroHint>)>>,
) {
    let Ok(w) = windows.single() else { return };
    let phone = touch.mobile_layout();
    let view = w.size();
    let canvas = if phone {
        touch::safe_area(view).size()
    } else {
        view
    } / ui.0;
    let g = geometry(view, canvas, phone);
    for (mut node, mut tf) in &mut rack {
        let mid = g.bounds.center();
        node.set_if_neq(at(mid.x - g.width / 2., mid.y - H / 2., g.width, H));
        tf.set_if_neq(UiTransform::from_scale(Vec2::splat(g.scale)));
    }
    let pitch = if phone { 60. } else { 32. };
    let height = if phone { 70. } else { 42. };
    for (mut n, Micro(i)) in &mut micros {
        let pos = at(364. + *i as f32 * pitch, H - height - 21., pitch, height);
        n.set_if_neq(Node {
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..pos
        });
    }
    for (mut v, wing) in &mut decoration {
        let shown = if wing { g.wings } else { !phone };
        v.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_micro_buttons_sockets_and_end_caps_decode() {
        let p = benilla_formats::wow_data_or_skip!();
        let c = benilla_formats::open_chain(&p).unwrap();
        let check = |path, size| super::super::skin::verify_sheet(&c, path, size);
        for (up, down) in &SYMBOLS[..5] {
            check(up, (32, 64));
            check(down, (32, 64));
        }
        check(HORN, (64, 64));
        check(QUICK, (64, 64));
        check(LEFT, (128, 128));
        check(RIGHT, (128, 128));
        check(r"Interface\MainMenuBar\UI-MainMenuBar-Dwarf", (256, 256));
    }
    #[test]
    fn reserved_micro_keys_and_camera_are_disjoint() {
        use std::collections::HashSet;
        let keys = Action::ALL
            .into_iter()
            .filter_map(Action::key)
            .collect::<HashSet<_>>();
        assert_eq!(keys.len(), 5);
        assert!(!keys.contains(&settings::CAMERA_KEY));
        assert_eq!(Action::Character.key(), Some(KeyCode::KeyC));
        assert_eq!(Action::Menu.key(), Some(KeyCode::Escape));
        assert_eq!(Action::Spells.key(), Some(KeyCode::KeyP));
        assert_eq!(Action::Talents.key(), Some(KeyCode::KeyN));
    }

    #[test]
    fn hotkeys_and_released_buttons_share_one_non_modal_view() {
        use crate::{
            glue::{glue_clicks, GlueClicks},
            survivors::{i18n::HudFont, minimap::MiniMap},
        };
        let mut app = App::new();
        app.init_resource::<Run>()
            .init_resource::<UiFocus>()
            .init_resource::<GlueClicks>()
            .init_resource::<SurvivorsSettings>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(State::new(Phase::Playing))
            .insert_resource(MiniMap::new(&mut Assets::<Image>::default()))
            .init_resource::<Locale>()
            .init_resource::<UiScale>()
            .init_resource::<touch::TouchUi>()
            .insert_resource(HudFont {
                en: default(),
                zh: default(),
                has_zh: true,
            })
            .add_plugins(super::super::journal::plugin)
            .add_systems(PreUpdate, glue_clicks)
            .add_plugins(super::plugin);
        app.world_mut().spawn((Window::default(), PrimaryWindow));
        app.world_mut().spawn(hud::HudRoot);
        let character = app.world_mut().spawn((Button, Action::Character)).id();
        let mute = app.world_mut().spawn((Button, Action::Mute)).id();
        let click = |a: &mut App, e: Entity| {
            for state in [Interaction::Pressed, Interaction::Hovered] {
                a.world_mut().entity_mut(e).insert(state);
                a.update();
            }
        };
        let press = |a: &mut App, key| {
            a.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            a.update();
            a.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
        };
        press(&mut app, KeyCode::KeyC);
        assert_eq!(app.world().resource::<Book>().open, Some(Tab::Character));
        click(&mut app, character);
        assert_eq!(app.world().resource::<Book>().open, None);
        press(&mut app, KeyCode::KeyP);
        assert_eq!(app.world().resource::<Book>().open, Some(Tab::Spells));
        press(&mut app, KeyCode::KeyN);
        assert_eq!(app.world().resource::<Book>().open, Some(Tab::Talents));
        press(&mut app, KeyCode::KeyV);
        assert_eq!(app.world().resource::<Book>().open, Some(Tab::Talents));
        click(&mut app, mute);
        assert!(!app.world().resource::<SurvivorsSettings>().sound_enabled);
        click(&mut app, mute);
        assert!(app.world().resource::<SurvivorsSettings>().sound_enabled);
        assert!(!app.world().resource::<UiFocus>().modal);
        press(&mut app, KeyCode::Escape);
        assert!(app.world().resource::<Book>().open.is_none());
    }
}
