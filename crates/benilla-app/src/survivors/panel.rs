//! Shared frame primitives for the extension tabs. Use the same logical canvas as the lobby.
use super::{
    hud,
    i18n::{HudFont, Locale},
    skin::Skin,
};
use bevy::{prelude::*, ui::FocusPolicy};
pub(super) const GOLD: Color = Color::srgb(1., 209. / 255., 0.);
pub(super) const PALE: Color = Color::srgb(245. / 255., 230. / 255., 196. / 255.);
pub(super) const MUTE: Color = Color::srgb(184. / 255., 168. / 255., 138. / 255.);
pub(super) const EDGE: Color = Color::srgb(0.53, 0.37, 0.16);
pub(super) const GREEN: Color = Color::srgb(30. / 255., 1., 0.);
pub(super) const RED: Color = Color::srgb(1., 0.42, 0.29);
pub(super) const VIOLET: Color = Color::srgb(0.80, 0.55, 1.);
pub(super) const DARK: Color = Color::srgba(0.027, 0.021, 0.016, 0.97);
pub(super) const DIM: Color = Color::srgba(0.06, 0.041, 0.022, 0.86);
pub(super) const SELECT: Color = Color::srgb(0.29, 0.129, 0.033);
pub(super) const H: f32 = 586.;

pub(super) fn width(node: &Node) -> f32 {
    if let Val::Px(w) = node.width {
        w
    } else {
        1064.
    }
}
pub(super) fn at(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(x),
        top: px(y),
        width: px(w),
        height: px(h),
        ..default()
    }
}
pub(super) fn frame(n: Node, edge: Color, bg: Color) -> impl Bundle {
    let skin = match (n.width, n.height) {
        (Val::Px(w), Val::Px(h)) if w >= 440. && h >= 320. => Skin::Dialog,
        (Val::Px(_), Val::Px(h)) if h >= 400. => Skin::Panel,
        _ => Skin::Tooltip,
    };
    (
        skin,
        Node {
            border: UiRect::all(px(1.)),
            ..n
        },
        BorderColor::all(edge),
        BackgroundColor(bg),
    )
}
pub(super) fn line(p: &mut ChildSpawnerCommands, n: Node, c: Color) {
    p.spawn((n, BackgroundColor(c), FocusPolicy::Pass));
}
#[derive(Clone, Copy)]
pub(super) struct Theme<'a> {
    pub lang: Locale,
    pub font: &'a Handle<Font>,
}
impl<'a> Theme<'a> {
    pub fn new(lang: Locale, fonts: &'a HudFont) -> Self {
        Self {
            lang,
            font: fonts.get(lang),
        }
    }
    pub fn t<'b>(&self, en: &'b str, zh: &'b str) -> &'b str {
        self.lang.text(en, zh)
    }
    pub fn label(
        self,
        p: &mut ChildSpawnerCommands,
        n: Node,
        text: impl Into<String>,
        size: f32,
        color: Color,
    ) {
        p.spawn((
            Node {
                align_items: AlignItems::Center,
                ..n
            },
            FocusPolicy::Pass,
        ))
        .with_children(|b| {
            b.spawn((
                hud::text_bundle(self.font, text, size, color),
                FocusPolicy::Pass,
            ));
        });
    }
    pub fn center(
        self,
        p: &mut ChildSpawnerCommands,
        n: Node,
        text: impl Into<String>,
        size: f32,
        color: Color,
    ) {
        p.spawn((
            Node {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..n
            },
            FocusPolicy::Pass,
        ))
        .with_children(|b| {
            b.spawn((
                hud::centered_bundle(self.font, text, size, color),
                FocusPolicy::Pass,
            ));
        });
    }
    pub fn button(
        self,
        p: &mut ChildSpawnerCommands,
        n: Node,
        action: impl Component,
        text: impl Into<String>,
        active: bool,
    ) {
        let color = if active { GOLD } else { PALE };
        p.spawn((super::menu::button_frame(n, active), action))
            .with_children(|b| {
                b.spawn((
                    hud::centered_bundle(self.font, text, 15., color),
                    FocusPolicy::Pass,
                ));
            });
    }
}
