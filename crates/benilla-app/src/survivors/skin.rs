//! Native, non-interactive artwork shared by the Survivors screens. Keep the
//! original hit boxes, labels and keyboard events on their owner's entity.
use super::i18n::{HudFont, Locale};
use crate::glue::{
    add_material::AddUiMaterial,
    art::GlueArt,
    backdrop::{backdrop_border, backdrop_edges, tiled_bg_node, BackdropEdges},
};
use benilla_assets::WorldAssets;
use bevy::{
    prelude::*,
    ui::{FocusPolicy, UiSystems},
};

const STONE: &str = r"Interface\DialogFrame\UI-DialogBox-Border";
const WALL: &str = r"Interface\DialogFrame\UI-DialogBox-Background";
const HEADER: &str = r"Interface\DialogFrame\UI-DialogBox-Header";
const SILVER: &str = r"Interface\Tooltips\UI-Tooltip-Border";
const FABRIC: &str = r"Interface\Tooltips\UI-Tooltip-Background";
const UP: &str = r"Interface\Buttons\UI-Panel-Button-Up";
const DOWN: &str = r"Interface\Buttons\UI-Panel-Button-Down";
const LIGHT: &str = r"Interface\Buttons\UI-Panel-Button-Highlight";
const ACTIVE: &str = r"Interface\PaperDollInfoFrame\UI-Character-ActiveTab";
const INACTIVE: &str = r"Interface\PaperDollInfoFrame\UI-Character-InActiveTab";

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (decorate, press, typography)
            .chain()
            .before(UiSystems::Prepare),
    );
}

#[derive(Component, Clone, Copy)]
pub(super) enum Skin {
    Dialog,
    Overlay,
    Panel,
    Tooltip,
    Button,
    Tab(bool),
}

#[derive(Component)]
struct Decorated;
#[derive(Component)]
struct Face {
    down: Option<Handle<Image>>,
    up: Handle<Image>,
}
#[derive(Component)]
struct Glow;

struct Art {
    stone: Option<BackdropEdges>,
    silver: Option<BackdropEdges>,
    wall: Option<Handle<Image>>,
    fabric: Option<Handle<Image>>,
    header: Option<Handle<Image>>,
    up: Option<Handle<Image>>,
    down: Option<Handle<Image>>,
    active: Option<Handle<Image>>,
    inactive: Option<Handle<Image>>,
    glow: Option<Handle<AddUiMaterial>>,
}
impl Art {
    fn load(
        world: &mut WorldAssets,
        images: &mut Assets<Image>,
        materials: &mut Assets<AddUiMaterial>,
        glue: Option<&GlueArt>,
    ) -> Self {
        Self {
            stone: glue
                .and_then(|g| g.dialog_border.clone())
                .or_else(|| backdrop_edges(world, STONE, images)),
            silver: glue
                .and_then(|g| g.tooltip_border.clone())
                .or_else(|| backdrop_edges(world, SILVER, images)),
            wall: world.sprite_texture_tiled(WALL, images),
            fabric: world.sprite_texture_tiled(FABRIC, images),
            header: world.sprite_texture(HEADER, images),
            up: world.sprite_texture(UP, images),
            down: world.sprite_texture(DOWN, images),
            active: world.sprite_texture(ACTIVE, images),
            inactive: world.sprite_texture(INACTIVE, images),
            glow: world.sprite_texture(LIGHT, images).map(|texture| {
                materials.add(AddUiMaterial {
                    texture,
                    rect: Vec4::new(0., 0., 0.625, 0.6875),
                })
            }),
        }
    }
}
fn layer(inset: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(inset),
        right: px(inset),
        top: px(inset),
        bottom: px(inset),
        ..default()
    }
}

fn frame(p: &mut ChildSpawnerCommands, art: &Art, kind: Skin) {
    let (bg, edges, size, tint) = if matches!(kind, Skin::Tooltip) {
        (
            &art.fabric,
            &art.silver,
            10.,
            Color::srgba(0.12, 0.12, 0.23, 0.76),
        )
    } else {
        (
            &art.wall,
            &art.stone,
            20.,
            if matches!(kind, Skin::Overlay) {
                Color::WHITE.with_alpha(0.52)
            } else {
                Color::WHITE
            },
        )
    };
    if let Some(bg) = bg {
        p.spawn((
            layer(size * 0.20),
            ZIndex(-3),
            FocusPolicy::Pass,
            tiled_bg_node(bg.clone(), 64., 1., tint),
        ));
    }
    if let Some(edges) = edges {
        p.spawn((layer(0.), ZIndex(-1), FocusPolicy::Pass))
            .with_children(|p| backdrop_border(p, edges, size, Color::WHITE));
    }
    if matches!(kind, Skin::Dialog | Skin::Overlay) {
        if let Some(header) = &art.header {
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(-9.),
                    left: percent(20),
                    width: percent(60),
                    height: px(46.),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                FocusPolicy::Pass,
                ZIndex(-1),
            ))
            .with_children(|b| {
                b.spawn((
                    Node {
                        width: percent(100),
                        max_width: px(300.),
                        height: percent(100),
                        ..default()
                    },
                    ImageNode {
                        image: header.clone(),
                        rect: Some(Rect::new(60., 2., 195., 38.)),
                        ..default()
                    },
                    FocusPolicy::Pass,
                ));
            });
        }
    }
}
fn button(p: &mut ChildSpawnerCommands, art: &Art, kind: Skin) {
    // 1.12 button sheets contain transparent padding outside the 80x22 face.
    let (up, rect, down) = match kind {
        Skin::Tab(true) => (&art.active, Rect::new(8., 0., 120., 32.), None),
        Skin::Tab(false) => (&art.inactive, Rect::new(9., 1., 120., 28.), None),
        _ => (&art.up, Rect::new(1., 1., 79., 22.), art.down.clone()),
    };
    if let Some(up) = up {
        p.spawn((
            layer(0.),
            ZIndex(-2),
            FocusPolicy::Pass,
            Face {
                up: up.clone(),
                down,
            },
            ImageNode {
                image: up.clone(),
                rect: Some(rect),
                ..default()
            },
        ));
    }
    if let Some(glow) = &art.glow {
        p.spawn((
            layer(0.),
            ZIndex(-1),
            FocusPolicy::Pass,
            Glow,
            MaterialNode(glow.clone()),
            Visibility::Hidden,
        ));
    }
}
fn decorate(
    mut cmd: Commands,
    q: Query<(Entity, &Skin, &Node), Without<Decorated>>,
    mut art: Local<Option<Art>>,
    mut world: Option<ResMut<WorldAssets>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<AddUiMaterial>>,
    glue: Option<Res<GlueArt>>,
) {
    if q.is_empty() {
        return;
    }
    let Some(world) = world.as_deref_mut() else {
        return;
    };
    let art =
        art.get_or_insert_with(|| Art::load(world, &mut images, &mut materials, glue.as_deref()));
    for (e, &skin, node) in &q {
        // Item and talent sockets already carry their own quality border.
        if matches!(skin, Skin::Tooltip)
            && (matches!(node.width,Val::Px(w) if w<60.)
                || matches!(node.height,Val::Px(h) if h<22.))
        {
            cmd.entity(e).insert(Decorated);
            continue;
        }
        cmd.entity(e)
            .insert(Decorated)
            .with_children(|p| match skin {
                Skin::Button | Skin::Tab(_) => button(p, art, skin),
                _ => frame(p, art, skin),
            });
    }
}
fn press(
    q: Query<(&Children, &Interaction, &Skin), Or<(Changed<Interaction>, Added<Decorated>)>>,
    mut faces: Query<(&Face, &mut ImageNode)>,
    mut glows: Query<&mut Visibility, With<Glow>>,
    mut captions: Query<&mut UiTransform, With<Text>>,
) {
    for (children, state, kind) in &q {
        if !matches!(kind, Skin::Button | Skin::Tab(_)) {
            continue;
        }
        let pressed = *state == Interaction::Pressed;
        for child in children.iter() {
            if let Ok((face, mut image)) = faces.get_mut(child) {
                image.image = if pressed {
                    face.down.as_ref().unwrap_or(&face.up)
                } else {
                    &face.up
                }
                .clone();
            } else if let Ok(mut vis) = glows.get_mut(child) {
                *vis = if *state == Interaction::Hovered {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            } else if let Ok(mut t) = captions.get_mut(child) {
                t.translation = if pressed {
                    Val2::px(1., 1.)
                } else {
                    Val2::ZERO
                };
            }
        }
    }
}

fn typography(
    mut cmd: Commands,
    fonts: Option<Res<HudFont>>,
    lang: Res<Locale>,
    mut q: Query<
        (Entity, &Text, &mut TextFont, Option<&TextShadow>),
        Or<(Changed<Text>, Changed<TextFont>)>,
    >,
) {
    let Some(fonts) = fonts else { return };
    for (e, text, mut font, shadow) in &mut q {
        if font.font != fonts.zh && font.font != fonts.en {
            continue;
        }
        if shadow.is_none() {
            cmd.entity(e).insert(TextShadow {
                offset: Vec2::ONE,
                color: Color::BLACK,
            });
        }
        let target = if text.is_ascii() && text.bytes().any(|b| b.is_ascii_digit()) {
            &fonts.en
        } else if !text.is_ascii() && fonts.has_zh {
            &fonts.zh
        } else {
            fonts.get(*lang)
        };
        if font.font != *target {
            font.font = target.clone();
        }
    }
}

#[cfg(test)]
pub(super) fn verify_sheet(c: &benilla_formats::Chain, path: &str, size: (u32, u32)) {
    let bytes = c
        .read(&format!("{path}.blp"))
        .unwrap_or_else(|e| panic!("{path}: {e}"));
    let (w, h, p) = benilla_formats::blp_to_rgba(&bytes).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert_eq!((w, h), size, "{path}");
    assert!(p.chunks_exact(4).any(|px| px[3] > 16), "{path}");
}
#[test]
fn native_chrome_and_fonts_decode_from_local_client() {
    let path = benilla_formats::wow_data_or_skip!();
    let c = benilla_formats::open_chain(&path).unwrap();
    for (path, size) in [
        (STONE, (256, 32)),
        (SILVER, (128, 16)),
        (HEADER, (256, 64)),
        (WALL, (64, 64)),
        (FABRIC, (64, 64)),
        (UP, (128, 32)),
        (DOWN, (128, 32)),
        (LIGHT, (128, 32)),
        (ACTIVE, (128, 32)),
        (INACTIVE, (128, 32)),
    ] {
        verify_sheet(&c, path, size);
    }
    for path in [r"Fonts\FRIZQT__.TTF", r"Fonts\ARIALN.TTF"] {
        let bytes = c.read(path).unwrap();
        let face = ttf_parser::Face::parse(&bytes, 0).unwrap();
        assert!("0123456789%".chars().all(|c| face.glyph_index(c).is_some()));
    }
}

#[test]
fn button_faces_and_type_follow_interaction_without_rebuilding_labels() {
    let mut app = App::new();
    let images = Assets::<Image>::default();
    let fonts = Assets::<Font>::default();
    let (up, down) = (images.reserve_handle(), images.reserve_handle());
    let (en, zh) = (fonts.reserve_handle(), fonts.reserve_handle());
    app.insert_resource(HudFont {
        en: en.clone(),
        zh: zh.clone(),
        has_zh: true,
    })
    .insert_resource(Locale::Zh)
    .add_systems(Update, (press, typography));
    let face = app
        .world_mut()
        .spawn((
            Face {
                up: up.clone(),
                down: Some(down.clone()),
            },
            ImageNode::default(),
        ))
        .id();
    let glow = app.world_mut().spawn((Glow, Visibility::Hidden)).id();
    let label = app
        .world_mut()
        .spawn((Text::new("78%"), TextFont::default().with_font(zh.clone())))
        .id();
    let button = app
        .world_mut()
        .spawn((Skin::Button, Button, Interaction::Hovered))
        .add_children(&[face, glow, label])
        .id();
    app.update();
    assert_eq!(app.world().get::<ImageNode>(face).unwrap().image, up);
    assert_eq!(
        app.world().get::<Visibility>(glow),
        Some(&Visibility::Inherited)
    );
    assert_eq!(app.world().get::<TextFont>(label).unwrap().font, en);
    assert_eq!(
        app.world().get::<TextShadow>(label).unwrap().offset,
        Vec2::ONE
    );
    app.world_mut()
        .entity_mut(button)
        .insert(Interaction::Pressed);
    app.world_mut()
        .entity_mut(label)
        .insert(Text::new("继续游戏"));
    app.update();
    assert_eq!(app.world().get::<TextFont>(label).unwrap().font, zh);
    assert_eq!(
        app.world().get::<Visibility>(glow),
        Some(&Visibility::Hidden)
    );
    assert_eq!(app.world().get::<ImageNode>(face).unwrap().image, down);
    assert_eq!(
        app.world().get::<UiTransform>(label).unwrap().translation,
        Val2::px(1., 1.)
    );
    app.world_mut().entity_mut(button).insert(Interaction::None);
    app.update();
    assert_eq!(
        app.world().get::<UiTransform>(label).unwrap().translation,
        Val2::ZERO
    );
}
