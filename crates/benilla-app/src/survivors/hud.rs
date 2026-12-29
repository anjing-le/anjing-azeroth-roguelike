//! The mode's screens, in bevy_ui since FrameXML is off: the class and hero pick, the in-run HUD,
//! the level-up cards, pause, and the results.

use std::collections::HashMap;

use benilla_ui::script::nameplate;
use benilla_world::view::WorldCamera;
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use bevy::ui_render::ui_material::{MaterialNode, UiMaterial};
use bevy::window::PrimaryWindow;

use super::data::{self, AbilityDef, Effect, Kind, PassiveDef, Stat};
use super::draft::{Affixes, Roll};
use super::hero::{self, Hero};
use super::minimap::{self, MiniMap};
use super::{chest, Owned, Phase, Rng, Run, Selection, Stats};

use super::{panel::GOLD, skin::Skin};
const EDGE: Color = Color::srgb(0.55, 0.45, 0.25);
const BUTTON: Color = Color::srgba(0.18, 0.06, 0.04, 0.95);
const BUTTON_HOT: Color = Color::srgba(0.36, 0.12, 0.06, 0.98);
const DIM: Color = Color::srgb(0.6, 0.6, 0.6);
#[allow(dead_code)]
pub(super) const DIM_GREY: Color = DIM;
pub(super) const GOLD_TONE: Color = GOLD;

#[derive(Component)]
pub(super) struct MenuRoot;
#[derive(Component)]
pub(super) struct HudRoot;

/// Only screen-space chrome is inset. Nameplates remain attached to the 3D view.
#[derive(Component, Clone, Copy)]
pub(super) enum ScreenPart {
    Hud,
    Pause,
    PauseContent,
    PauseButton,
    Recommend,
    Popup,
}

#[derive(Component)]
pub(super) struct PhoneText(pub f32, pub f32);

#[derive(Component)]
pub(super) struct LevelUpRoot;
#[derive(Component)]
pub(super) struct PauseRoot;
#[derive(Component)]
pub(super) struct PausePanel;
#[derive(Component)]
pub(super) struct OverPanel;
#[derive(Component)]
pub(super) struct OverRoot;
#[derive(Component)]
pub(super) struct XpBar;
#[derive(Component)]
pub(super) struct XpFill;
#[derive(Component)]
pub(super) struct XpText;
#[derive(Component)]
pub(super) struct LevelText;
#[derive(Component)]
pub(super) struct TimerText;
#[derive(Component)]
pub(super) struct KillText;
#[derive(Component)]
pub(super) struct HpFrame;
#[derive(Component)]
pub(super) struct HpBar;
#[derive(Component)]
pub(super) struct HpLevelSeat;
#[derive(Component)]
pub(super) struct HpLevel;
#[derive(Component)]
pub(super) struct HpFill;
#[derive(Component)]
pub(super) struct ShieldFill;
#[derive(Component)]
pub(super) struct AbilityRow;
#[derive(Component)]
pub(super) struct PassiveRow;
#[derive(Component)]
pub(super) struct OfferRow;
/// The line under LEVEL UP: which level this is.
#[derive(Component)]
pub(super) struct LevelBadge;
#[derive(Component)]
pub(super) struct LevelUpSub;
#[derive(Component)]
pub(super) struct OfferTitle;
#[derive(Component)]
pub(super) struct OfferHint;

/// A radial cooldown sweep over one ability icon: `sweep` is the remaining fraction
/// (1.0 = just cast, 0.0 = ready), drawn by `ui_sweep.wgsl`.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub(super) struct SweepUiMaterial {
    #[uniform(0)]
    pub(super) sweep: f32,
}

impl UiMaterial for SweepUiMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://benilla_app/shaders/ui_sweep.wgsl".into()
    }
}

/// The cooldown overlay on one ability slot, driven every frame.
#[derive(Component)]
pub(super) struct AbilitySweep {
    handle: Handle<SweepUiMaterial>,
    index: usize,
}

/// The class mobility's action button, bottom centre over the XP bar; shown once it is learned.
#[derive(Component)]
pub(super) struct MobilitySlot;
#[derive(Component)]
pub(super) struct MobilityIcon;
#[derive(Component)]
pub(super) struct MobilityKey;
#[derive(Component)]
pub(super) struct MobilityReady;
#[derive(Component)]
pub(super) struct MobilitySweep(Handle<SweepUiMaterial>);
#[derive(Component)]
pub(super) struct OverTitle;
#[derive(Component)]
pub(super) struct OverStats;
#[derive(Component)]
pub(super) struct OverLine;
#[derive(Component)]
pub(super) struct OverStat(usize);

#[derive(Component)]
pub(super) struct StartPrompt;
#[derive(Component)]
pub(super) struct StartPromptText;
#[derive(Component)]
pub(super) struct LeftBuildBar;
#[derive(Component)]
pub(super) struct LeftSpellRow;
#[derive(Component)]
pub(super) struct LeftRelicRow;
#[derive(Component)]
pub(super) struct ChatLogBox;

/// An icon slot filled from the spell's `SpellIcon` once the client data is up.
#[derive(Component)]
pub(super) struct SpellIcon(pub(super) u32);
#[derive(Component)]
pub(super) struct ItemIcon(pub(super) u32);
#[derive(Component)]
pub(super) struct IconDone;

/// A FrameXML `Texture` region: a client art file, its `TexCoords` (left, right, top, bottom) and
/// vertex colour, drawn once the archives are readable.
#[derive(Component)]
pub(super) struct UiArt {
    path: &'static str,
    coords: [f32; 4],
    tint: Color,
}

impl UiArt {
    pub(super) fn crop(path: &'static str, coords: [f32; 4]) -> Self {
        Self {
            path,
            coords,
            tint: Color::WHITE,
        }
    }

    pub(super) fn tinted(path: &'static str, tint: Color) -> Self {
        Self {
            path,
            coords: [0.0, 1.0, 0.0, 1.0],
            tint,
        }
    }
}

#[derive(Component)]
pub(super) struct ArtDone;

/// What an icon slot's tooltip describes: an index into the run's abilities or passives.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum TipFor {
    Ability(usize),
    Passive(usize),
    Relic(usize),
    Micro(super::action_bar::Action),
    Mobility,
}

/// The one `GameTooltip`, and the column its lines go in.
#[derive(Component)]
pub(super) struct GameTooltip;
#[derive(Component)]
pub(super) struct TipBody;

#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum UiAction {
    Resume,
    Suspend,
    Extract,
    Poster,
    Language,
    MainMenu,
    Quit,
}

/// The colour a button returns to when not hovered.
#[derive(Component)]
pub(super) struct BaseColor(Color);

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub(super) enum Choice {
    NewAbility(&'static AbilityDef),
    Upgrade(usize, u8),
    NewPassive(&'static PassiveDef),
    UpPassive(usize, u8),
    Relic(super::gear::Relic),
    Blessing(chest::Blessing),
    Heal,
}

#[derive(PartialEq, Eq, Hash, Clone, Copy, Debug, serde::Serialize)]
pub(super) enum Power {
    Ability(&'static str),
    Passive(&'static str),
}

impl Choice {
    pub(super) fn power(self, r: &Run) -> Option<Power> {
        match self {
            Self::NewAbility(d) => Some(Power::Ability(d.key)),
            Self::Upgrade(i, _) => Some(Power::Ability(r.abilities.get(i)?.def.key)),
            Self::NewPassive(d) => Some(Power::Passive(d.key)),
            Self::UpPassive(i, _) => Some(Power::Passive(r.passives.get(i)?.0.key)),
            _ => None,
        }
    }
    // Abilities scale directly through their rarity-rolled affixes with no double-dipping;
    // passives scale their single stat modestly by card quality.
    fn quality_gain(self, r: &Run, factor: f32) -> f32 {
        let delta = match self {
            Self::NewPassive(_) => 1.,
            Self::UpPassive(i, n) => f32::from(n.saturating_sub(r.passives[i].1)),
            _ => 0.,
        };
        delta * (factor - 1.)
    }
    pub(super) fn allowed(self, r: &Run) -> bool {
        !self
            .power(r)
            .is_some_and(|k| r.bonuses.banished.contains(&k))
    }
}

#[derive(Default, PartialEq, Eq, Clone, Copy, Debug)]
pub(super) enum OfferKind {
    #[default]
    LevelUp,
    BossChest,
    SilverRare,
    WorldChest,
}

/// Roll one offer at a time, after the previous pick has changed the build.
#[derive(Resource, Default)]
pub(super) struct Offer {
    pub kind: OfferKind,
    choices: Vec<Choice>,
    rolls: Vec<Roll>,
}

impl Offer {
    pub(super) fn len(&self) -> usize {
        self.choices.len()
    }

    pub(super) fn grade(&self, i: usize) -> super::draft::Rarity {
        self.rolled(i).grade
    }
    pub(super) fn rolled(&self, i: usize) -> Roll {
        self.rolls.get(i).copied().unwrap_or_default()
    }
    pub(super) fn choices(&self) -> &[Choice] {
        &self.choices
    }
}

pub(super) use super::i18n::HudFont;
use super::i18n::{self, Locale, Words};
use super::settings::SurvivorsSettings;

pub(super) fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn text(font: &Handle<Font>, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(s),
        TextFont {
            font: font.clone(),
            font_size: size,
            ..default()
        },
        TextColor(color),
        TextShadow {
            offset: Vec2::ONE,
            color: Color::BLACK,
        },
    )
}

pub(super) fn text_bundle(
    font: &Handle<Font>,
    s: impl Into<String>,
    size: f32,
    color: Color,
) -> impl Bundle {
    text(font, s, size, color)
}

pub(super) fn centered_bundle(
    font: &Handle<Font>,
    s: impl Into<String>,
    size: f32,
    color: Color,
) -> impl Bundle {
    centered(font, s, size, color)
}

fn centered(font: &Handle<Font>, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        text(font, s, size, color),
        TextLayout::new_with_justify(Justify::Center),
    )
}

fn button(action: UiAction, base: Color) -> impl Bundle {
    edged_button(action, base, EDGE)
}

fn edged_button(action: UiAction, base: Color, edge: Color) -> impl Bundle {
    (
        Button,
        Skin::Button,
        action,
        BaseColor(base),
        BackgroundColor(base),
        BorderColor::all(edge),
    )
}

fn slot_node(size: f32) -> Node {
    Node {
        width: px(size),
        height: px(size),
        flex_shrink: 0.,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}

fn icon(spell: u32, size: f32) -> impl Bundle {
    (
        Node {
            width: Val::Px(size),
            height: Val::Px(size),
            ..default()
        },
        ImageNode {
            color: Color::srgba(0.0, 0.0, 0.0, 0.6),
            ..default()
        },
        SpellIcon(spell),
    )
}

fn spell_name(spells: Option<&crate::ui_action::Spells>, spell: u32, fallback: &str) -> String {
    spells
        .and_then(|s| s.catalog.get(spell))
        .map(|d| d.name.clone())
        .unwrap_or_else(|| fallback.replace('_', " "))
}

pub(super) fn setup_hud(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut lang: ResMut<Locale>,
    mut fonts: ResMut<Assets<Font>>,
    mut images: ResMut<Assets<Image>>,
    mut sweeps_init: ResMut<Assets<SweepUiMaterial>>,
    mut fills: ResMut<Assets<super::fill::FillMaterial>>,
) {
    let font = HudFont::load(&asset_server, &mut fonts, &mut lang);
    let f = font.get(*lang);
    let number_font = f;

    let map = MiniMap::new(&mut images);

    super::alerts::edges(&mut commands);
    // --- The in-run HUD. ---
    commands
        .spawn((
            HudRoot,
            ScreenPart::Hud,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            GlobalZIndex(400),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((
                super::action_bar::Rack,
                Node::default(),
                bevy::ui::FocusPolicy::Pass,
            ))
            .with_children(|root| {
                super::action_bar::spawn(root, f);
                root.spawn((
                    XpBar,
                    bevy::ui::FocusPolicy::Pass,
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(0.),
                        bottom: Val::Px(0.0),
                        width: percent(100),
                        height: px(18.),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
                ))
                .with_children(|bar| {
                    bar.spawn((
                        XpFill,
                        Node {
                            width: Val::Percent(0.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        ImageNode {
                            color: Color::NONE,
                            ..default()
                        },
                        UiArt::tinted(
                            "Interface\\TargetingFrame\\UI-StatusBar",
                            Color::srgb(0.56, 0.11, 0.86),
                        ),
                    ));
                    // `MainMenuXPBarTexture0`..`3`: the segment rules, 256×10 on the bar's top.
                    for (i, top) in [0.792_968_75, 0.542_968_75, 0.292_968_75, 0.042_968_75]
                        .into_iter()
                        .enumerate()
                    {
                        bar.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: percent(25. * i as f32),
                                top: Val::Px(0.0),
                                width: percent(25),
                                height: percent(100),
                                ..default()
                            },
                            ImageNode {
                                color: Color::NONE,
                                ..default()
                            },
                            UiArt::crop(
                                "Interface\\MainMenuBar\\UI-MainMenuBar-Dwarf",
                                [0.0, 1.0, top, top + 0.039_062_5],
                            ),
                        ));
                    }
                    // `MainMenuBarExpText`, `TextStatusBarText` always visible below the active spells.
                    bar.spawn(Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        top: Val::Px(-1.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|n| {
                        n.spawn((
                            XpText,
                            Text::new(""),
                            TextFont {
                                font: number_font.clone(),
                                font_size: 14.0,
                                ..default()
                            },
                            TextColor(Color::WHITE),
                            TextShadow {
                                offset: Vec2::new(1.0, 1.0),
                                color: Color::BLACK,
                            },
                            TextLayout::new(Justify::Center, LineBreak::NoWrap),
                            bevy::ui::FocusPolicy::Pass,
                        ));
                    });
                });
            });
            minimap::spawn_cluster(root, f, &map);
            super::zones::ui::campaign(root, f);
            super::player_frame::spawn(root, f);
            // Center-screen "Move to begin." prompt (1:1 Azeroth Survivors).
            root.spawn((
                StartPrompt,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(0.0),
                    right: Val::Percent(0.0),
                    top: Val::Percent(36.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Visibility::Hidden,
                bevy::ui::FocusPolicy::Pass,
            ))
            .with_child((
                StartPromptText,
                centered(f, "Move to begin.", 42.0, Color::srgb(0.95, 0.85, 0.52)),
                bevy::ui::FocusPolicy::Pass,
            ));
            // Left-side 2-row spell & relic overview under the portrait (desktop, 1:1 Azeroth Survivors).
            root.spawn((
                LeftBuildBar,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(10.),
                    top: px(112.),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(5.),
                    ..default()
                },
                bevy::ui::FocusPolicy::Pass,
            ))
            .with_children(|col| {
                col.spawn((
                    LeftSpellRow,
                    Node {
                        column_gap: px(4.),
                        ..default()
                    },
                    bevy::ui::FocusPolicy::Pass,
                ));
                col.spawn((
                    LeftRelicRow,
                    Node {
                        column_gap: px(4.),
                        row_gap: px(4.),
                        flex_wrap: FlexWrap::Wrap,
                        max_width: px(260.),
                        ..default()
                    },
                    bevy::ui::FocusPolicy::Pass,
                ));
            });
            // Bottom-left classic WoW transparent combat/event chat feed (desktop, 1:1 Azeroth Survivors).
            root.spawn((
                ChatLogBox,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(12.),
                    bottom: px(76.),
                    width: px(390.),
                    flex_direction: FlexDirection::Column,
                    row_gap: px(2.),
                    ..default()
                },
                bevy::ui::FocusPolicy::Pass,
            ));
            let size = super::hud_layout::MOVE;
            root.spawn((
                MobilitySlot,
                super::hud_layout::Dock::Mobility,
                TipFor::Mobility,
                Button,
                Node {
                    display: Display::None,
                    ..slot_node(size)
                },
            ))
            .with_children(|slot| {
                super::action_bar::quick_frame(slot, size);
                let inset = super::panel::at(3., 3., size - 6., size - 6.);
                slot.spawn((
                    MobilityIcon,
                    inset.clone(),
                    ImageNode {
                        color: Color::NONE,
                        ..default()
                    },
                ));
                let handle = sweeps_init.add(SweepUiMaterial { sweep: 0. });
                slot.spawn((inset, MaterialNode(handle.clone()), MobilitySweep(handle)));
                slot.spawn((
                    MobilityReady,
                    Node {
                        border: UiRect::all(px(2.)),
                        ..super::panel::at(0., 0., size, size)
                    },
                    BorderColor::all(Color::NONE),
                ));
                slot.spawn((
                    MobilityKey,
                    Node {
                        position_type: PositionType::Absolute,
                        ..default()
                    },
                    centered(f, "", 13., Color::WHITE),
                    bevy::ui::FocusPolicy::Pass,
                ));
            });
            root.spawn((
                super::hud_layout::Dock::Encounter,
                Node::default(),
                bevy::ui::FocusPolicy::Pass,
            )).with_children(|top|{
                top.spawn((Node{
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..super::panel::at(0.,0.,404.,72.)
                },bevy::ui::FocusPolicy::Pass)).with_children(|col|{
                    col.spawn((TimerText, centered(f,"00:00",38.,GOLD)));
                    col.spawn((
                        Node {
                            column_gap: px(12.),
                            padding: UiRect::axes(px(10.), px(2.)),
                            border_radius: BorderRadius::all(px(3.)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.02, 0.02, 0.025, 0.58)),
                    )).with_children(|line|{
                        line.spawn((LevelText,PhoneText(13.,18.),text(f,"Next boss 03:00",13.,Color::srgb(0.86, 0.84, 0.76))));
                        line.spawn((KillText,PhoneText(13.,18.),text(f,"Kills 0  ·  Gold 0  ·  Chests 0",13.,GOLD)));
                    });
                });
                super::zones::ui::bosses(top,f);
                super::alerts::banner(top,f);
            });
            // The hero's health as a nameplate (`CGNamePlateFrame`): the bar under the border that
            // caps it, the level in the border's seat; [`hero_plate`] sizes and seats it.
            let absolute = || Node {
                position_type: PositionType::Absolute,
                ..default()
            };
            let unpainted = || ImageNode {
                color: Color::NONE,
                ..default()
            };
            let [r, g, b, _] = crate::vplates::PLATE_FRIENDLY;
            root.spawn((HpFrame, absolute(), Visibility::Hidden))
                .with_children(|plate| {
                    plate.spawn((HpBar, absolute())).with_children(|bar| {
                        bar.spawn((
                            HpFill,
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            unpainted(),
                            UiArt::tinted(nameplate::BAR_FILL_TEXTURE, Color::srgb(r, g, b)),
                        ));
                        bar.spawn((
                            ShieldFill,
                            Node {
                                width: Val::Percent(0.0),
                                height: Val::Percent(100.0),
                                ..absolute()
                            },
                            unpainted(),
                            UiArt::tinted(
                                nameplate::BAR_FILL_TEXTURE,
                                Color::srgba(0.85, 0.9, 1.0, 0.75),
                            ),
                        ));
                    });
                    plate.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..absolute()
                        },
                        unpainted(),
                        UiArt::crop(nameplate::BORDER_TEXTURE, [0.0, 1.0, 0.0, 1.0]),
                    ));
                    let [r, g, b, _] = crate::vplates::CON_YELLOW;
                    plate
                        .spawn((
                            HpLevelSeat,
                            Node {
                                width: Val::Px(0.0),
                                height: Val::Px(0.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                overflow: Overflow::visible(),
                                ..absolute()
                            },
                        ))
                        .with_children(|seat| {
                            seat.spawn((
                                HpLevel,
                                Text::new("1"),
                                TextFont {
                                    font: f.clone(),
                                    font_size: 11.0,
                                    ..default()
                                },
                                TextColor(Color::srgb(r, g, b)),
                                TextShadow {
                                    offset: Vec2::new(1.0, 1.0),
                                    color: Color::BLACK,
                                },
                                TextLayout::new(Justify::Center, LineBreak::NoWrap),
                            ));
                        });
                });
        });
    commands.insert_resource(map);

    // --- The run's pick screen; [`super::menu`] builds into it once the glue art is in. ---
    commands.spawn((
        MenuRoot,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        GlobalZIndex(410),
        bevy::ui::FocusPolicy::Pass,
    ));

    // --- Level up. ---
    commands
        .spawn((
            LevelUpRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(18.0),
                ..default()
            },
            // A dark vignette closing in on the cards, a slow golden light at its heart (the
            // 1400-unit burst's radius over the 768-unit canvas).
            MaterialNode(
                fills.add(
                    super::fill::FillMaterial::radial(
                        Color::srgba(0.04, 0.025, 0.0, 0.72),
                        Color::srgba(0.0, 0.0, 0.0, 0.9),
                    )
                    .with_glow(
                        Color::srgba(1.0, 0.75, 0.25, 0.22),
                        Vec2::splat(0.5),
                        Vec2::splat(700.0 / 768.0),
                    ),
                ),
            ),
            GlobalZIndex(420),
            Visibility::Hidden,
            // The build's icons stay hoverable under the cards.
            bevy::ui::FocusPolicy::Pass,
        ))
        .with_children(|root| {
            // The slow golden burst behind everything.
            root.spawn((
                super::cards::Rays,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(1400.0),
                    height: Val::Px(1400.0),
                    left: Val::Percent(50.0),
                    top: Val::Percent(50.0),
                    margin: UiRect::new(
                        Val::Px(-700.0),
                        Val::Px(0.0),
                        Val::Px(-700.0),
                        Val::Px(0.0),
                    ),
                    ..default()
                },
                BackgroundGradient(vec![Gradient::Conic(ConicGradient::new(
                    UiPosition::CENTER,
                    (0..24)
                        .map(|i| {
                            let a = i as f32 / 24.0 * std::f32::consts::TAU;
                            let on = i % 2 == 0;
                            AngularColorStop::new(
                                if on {
                                    Color::srgba(1.0, 0.8, 0.3, 0.07)
                                } else {
                                    Color::srgba(1.0, 0.8, 0.3, 0.0)
                                },
                                a,
                            )
                        })
                        .collect(),
                ))]),
                UiTransform::default(),
                bevy::ui::FocusPolicy::Pass,
            ));
            root.spawn((
                Node {
                    padding: UiRect::axes(px(12.), px(3.)),
                    border: UiRect::all(px(1.)),
                    border_radius: BorderRadius::all(px(3.)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.75, 0.56, 0.16, 0.25)),
                BorderColor::all(GOLD.with_alpha(0.75)),
                bevy::ui::FocusPolicy::Pass,
            ))
            .with_child((
                LevelBadge,
                PhoneText(13., 18.),
                centered(f, "LEVEL 2", 13.0, GOLD),
            ));
            root.spawn((
                OfferTitle,
                PhoneText(48., 36.),
                centered(f, "LEVEL UP!", 48.0, GOLD),
            ));
            root.spawn((
                LevelUpSub,
                PhoneText(15., 20.),
                centered(
                    f,
                    "Choose a spell. Its rarity determines its power.",
                    15.0,
                    Color::srgb(0.85, 0.78, 0.6),
                ),
            ));
            root.spawn((
                OfferRow,
                Node {
                    column_gap: px(super::cards::CARD_GAP),
                    // Room for a hovered card's lift.
                    margin: UiRect::new(Val::ZERO, Val::ZERO, Val::Px(28.0), Val::Px(16.0)),
                    ..default()
                },
            ));
            root.spawn((
                super::cards::ControlRow,
                Node {
                    display: Display::None,
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(10.),
                    ..default()
                },
            ));
            root.spawn((OfferHint, PhoneText(14., 18.), centered(f, "", 14.0, DIM)));
        });

    // --- Pause. ---
    commands
        .spawn((
            PauseRoot,
            ScreenPart::Pause,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(12.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            GlobalZIndex(430),
            Visibility::Hidden,
            bevy::ui::FocusPolicy::Pass,
        ))
        .with_children(|root| {
            root.spawn((
                PausePanel,
                ScreenPart::PauseContent,
                Skin::Dialog,
                Node {
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::new(px(32.), px(32.), px(3.), px(20.)),
                    align_items: AlignItems::Center,
                    row_gap: px(7.),
                    ..default()
                },
                BackgroundColor(super::panel::DARK),
            ))
            .with_children(|root| {
                root.spawn((Words("Menu", "菜单"), centered(f, "", 36.0, GOLD)));
                root.spawn((
                    Words("Press Esc to resume", "按 Esc 键返回"),
                    centered(f, "", 14., DIM),
                ));
                root.spawn((
                    super::resume::ErrorLabel,
                    centered(f, "", 15., Color::srgb(1., 0.39, 0.18)),
                    Node {
                        display: Display::None,
                        ..default()
                    },
                ));
                for (label, zh, action) in [
                    ("Resume", "继续游戏", UiAction::Resume),
                    ("Extract and settle", "撤离并结算", UiAction::Extract),
                    ("Save and leave", "保存进度并暂离", UiAction::Suspend),
                    ("Language: English", "语言：中文", UiAction::Language),
                    ("Abandon run", "放弃本局", UiAction::MainMenu),
                    ("Quit game", "退出游戏", UiAction::Quit),
                ] {
                    root.spawn((
                        ScreenPart::PauseButton,
                        button(action, BUTTON),
                        Node {
                            width: Val::Px(240.0),
                            justify_content: JustifyContent::Center,
                            padding: UiRect::axes(Val::Px(20.0), Val::Px(8.0)),
                            border: UiRect::all(Val::Px(2.0)),
                            ..default()
                        },
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Words(label, zh),
                            PhoneText(20., 30.),
                            text(f, label, 20.0, Color::WHITE),
                        ));
                    });
                }
            });
        });

    // --- Results. ---
    commands
        .spawn((
            OverRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(14.0),
                ..default()
            },
            MaterialNode(fills.add(super::fill::FillMaterial::radial(
                Color::srgba(0.07, 0.02, 0.0, 0.8),
                Color::srgba(0.0, 0.0, 0.0, 0.94),
            ))),
            GlobalZIndex(440),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((
                OverPanel,
                Skin::Dialog,
                Node {
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::new(px(32.), px(32.), px(3.), px(20.)),
                    align_items: AlignItems::Center,
                    row_gap: px(7.),
                    ..default()
                },
                BackgroundColor(super::panel::DARK),
            ))
            .with_children(|root| {
                root.spawn((OverTitle, centered(f, "", 34.0, GOLD)));
                root.spawn((
                    OverLine,
                    centered(f, "", 18.0, Color::srgb(0.85, 0.78, 0.6)),
                ));
                // The run in numbers, one tile each.
                root.spawn(Node {
                    column_gap: Val::Px(12.0),
                    margin: UiRect::vertical(Val::Px(14.0)),
                    ..default()
                })
                .with_children(|row| {
                    for (i, label) in ["Survived", "Level", "Kills", "Damage", "Bosses"]
                        .into_iter()
                        .enumerate()
                    {
                        row.spawn((
                            Skin::Tooltip,
                            Node {
                                width: Val::Px(128.0),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(12.0)),
                                row_gap: Val::Px(4.0),
                                border: UiRect::all(Val::Px(1.0)),
                                ..default()
                            },
                            BackgroundGradient::from(LinearGradient::to_bottom(vec![
                                ColorStop::percent(Color::srgba(0.2, 0.14, 0.05, 0.92), 0.0),
                                ColorStop::percent(Color::srgba(0.04, 0.03, 0.02, 0.94), 100.0),
                            ])),
                            BorderColor::all(EDGE),
                        ))
                        .with_children(|tile| {
                            tile.spawn((OverStat(i), centered(f, "", 26.0, Color::WHITE)));
                            tile.spawn((
                                Words(label, ["存活时间", "等级", "击杀", "伤害", "首领击杀"][i]),
                                centered(f, label, 12.0, DIM),
                            ));
                        });
                    }
                });
                root.spawn((OverStats, centered(f, "", 15.0, DIM)));
                root.spawn(Node {
                    column_gap: px(16.),
                    ..default()
                })
                .with_children(|row| {
                    for (action, en, zh) in [
                        (UiAction::Poster, "Battle record", "战绩总览卡"),
                        (UiAction::MainMenu, "Play again", "再来一局"),
                    ] {
                        row.spawn((
                            edged_button(action, BUTTON, GOLD),
                            Node {
                                width: px(242.),
                                height: px(48.),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(px(2.)),
                                ..default()
                            },
                            BoxShadow::new(
                                Color::srgba(1., 0.7, 0.2, 0.23),
                                px(0.),
                                px(0.),
                                px(0.),
                                px(12.),
                            ),
                        ))
                        .with_children(|b| {
                            b.spawn((
                                Words(en, zh),
                                text(f, "", 20., GOLD),
                                bevy::ui::FocusPolicy::Pass,
                            ));
                        });
                    }
                });
                root.spawn((
                    button(UiAction::Quit, Color::NONE),
                    Node {
                        justify_content: JustifyContent::Center,
                        padding: UiRect::axes(Val::Px(16.0), Val::Px(6.0)),
                        ..default()
                    },
                ))
                .with_children(|b| {
                    b.spawn((Words("Quit game", "退出游戏"), text(f, "", 15.0, DIM)));
                });
            });
        });
    commands.insert_resource(font);
}

/// The same player remains on the field through a run. Swapping equipment updates visible
/// entries in place, without disturbing movement, auras, current health or pending projectiles.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn menu_preview(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    selection: Res<Selection>,
    mut run: ResMut<Run>,
    account: Res<super::profile::AccountSave>,
    catalog: Option<Res<crate::entities::CharCreate>>,
    displays: Option<Res<crate::entities::ItemDisplays>>,
    gear: Res<super::units::GearCatalog>,
    mut items: ResMut<crate::items::Items>,
    mut heroes: Query<
        (
            Entity,
            &mut super::units::GearDisplays,
            &mut crate::net::ObjectStore,
        ),
        With<Hero>,
    >,
    world: crate::survivors::zones::ground::Ground,
    mut shown: Local<Option<(usize, u32, super::profile::Appearance, usize)>>,
) {
    if !heroes.is_empty() && !selection.is_changed() && !account.is_changed() && !gear.is_changed()
    {
        return;
    }
    let (Some(catalog), Some(displays), Some(class), Some(&(_, race, sex))) = (
        catalog,
        displays,
        selection.class,
        selection.look.and_then(|i| selection.looks.get(i)),
    ) else {
        return;
    };
    let mut profile = account.heroes[class].clone();
    profile.race = race;
    profile.sex = sex;
    if let Some(saved) = &run.avatar {
        profile = saved.profile.clone();
    }
    profile.clamp_appearance(&catalog.0);
    let Some(mut set) = super::units::GearDisplays::resolve(
        &profile,
        class,
        &catalog.0,
        &gear,
        &displays.catalog,
        &mut items,
    ) else {
        return;
    };
    let key = Some((class, set.body, profile.appearance, selection.stage));
    set.enchant = run
        .avatar
        .as_ref()
        .map_or_else(|| super::gear::enchants(&account), |a| a.enchant);
    if *phase.get() != Phase::Menu || key == *shown {
        if let Ok((_, mut worn, mut store)) = heroes.single_mut() {
            if *worn != set {
                set.apply(&mut store);
                *worn = set;
            }
            return;
        }
        if *phase.get() != Phase::Menu {
            return;
        }
    }
    for (e, ..) in &heroes {
        commands.entity(e).despawn();
    }
    *shown = key;
    let mut pos = hero::arena(selection.stage_def());
    if let Some(h) = world.terrain_height_under(pos) {
        pos.y = h;
    }
    super::units::spawn_player_hero(&mut commands, run.guid(), &profile, &set, pos, 0.);
}

pub(super) fn start_run(run: &mut Run, selection: &mut Selection) -> bool {
    let (Some(class), Some(&(_, race, _))) = (
        selection.class_def(),
        selection.look.and_then(|i| selection.looks.get(i)),
    ) else {
        return false;
    };
    // The world goes to the battleground picked; until now it stood in the last one.
    selection.stage = selection.map;
    let next_guid = run.next_guid;
    *run = Run {
        class,
        race,
        fresh: true,
        next_guid,
        ..Run::default()
    };
    run.abilities.push(Owned {
        affixes: Default::default(),
        def: data::ability(class.start),
        level: 1,
        cd: 0.5,
    });
    run.hp = run.stats().max_hp;
    run.version += 1;
    true
}

fn choices_for(run: &Run, rng: &mut Rng, keep: &[Choice]) -> Vec<Choice> {
    let mut pool: Vec<(Choice, f32)> = Vec::new();
    for (i, o) in run.abilities.iter().enumerate() {
        if o.level < u8::MAX {
            pool.push((
                Choice::Upgrade(i, o.level + 1),
                1.2 * super::talents::weight(run, o.def.key),
            ));
        }
    }
    if run.abilities.len() < data::MAX_ABILITIES {
        for key in run.pool() {
            if !run.abilities.iter().any(|o| o.def.key == *key) {
                pool.push((
                    Choice::NewAbility(data::ability(key)),
                    super::talents::weight(run, key),
                ));
            }
        }
    }
    // Level-up drafts deal pure class spells (matching Azeroth Survivors), leaving global stat
    // bonuses to relics/rings/trinkets/gear/talents. Passives remain supported for legacy saves.
    let count = if run.picks == 0 && run.bonuses.first_four {
        4
    } else {
        3
    };
    pool.retain(|(c, _)| c.allowed(run) && !keep.iter().any(|old| old.power(run) == c.power(run)));
    let mut out = keep.to_vec();
    while out.len() < count && !pool.is_empty() {
        let total: f32 = pool.iter().map(|(_, w)| w).sum();
        let mut pick = rng.f32() * total;
        let mut idx = pool.len() - 1;
        for (i, (_, w)) in pool.iter().enumerate() {
            if pick < *w {
                idx = i;
                break;
            }
            pick -= w;
        }
        out.push(pool.swap_remove(idx).0);
    }
    if out.is_empty() {
        out.push(Choice::Heal);
    }
    out
}

pub(super) fn roll_offer(mut run: ResMut<Run>, mut rng: ResMut<Rng>, mut offer: ResMut<Offer>) {
    offer.roll(&mut run, &mut rng);
}

impl Offer {
    pub(super) fn banish(&mut self, index: usize, r: &mut Run, rng: &mut Rng) {
        if self.kind != OfferKind::LevelUp || r.bonuses.banishes == 0 {
            return;
        }
        let Some(k) = self.choices.get(index).and_then(|c| c.power(r)) else {
            return;
        };
        if !r.bonuses.banished.insert(k) {
            return;
        }
        r.bonuses.banishes -= 1;
        let old = self.choices.len();
        self.choices.remove(index);
        self.rolls.remove(index);
        self.choices = choices_for(r, rng, &self.choices);
        if old == self.choices.len() {
            self.choices[index..].rotate_right(1);
            self.rolls
                .insert(index, Self::draw(self.kind, self.choices[index], r, rng));
        }
    }

    fn draw(kind: OfferKind, choice: Choice, run: &mut Run, rng: &mut Rng) -> Roll {
        let grade = Self::draw_grade(kind, choice, run, rng);
        let affixes = match choice {
            Choice::NewAbility(_) => {
                use super::draft::Rarity::*;
                let power = match grade {
                    Common => 0,
                    Uncommon => 15,
                    Rare => 25,
                    Epic => 34,
                    Legendary => 48,
                };
                Affixes {
                    power,
                    ..Default::default()
                }
            }
            Choice::Upgrade(i, _) => run
                .luck(kind == OfferKind::BossChest)
                .affixes(run.abilities[i].def, grade, rng),
            _ => Affixes::default(),
        };
        Roll { grade, affixes }
    }

    fn draw_grade(
        kind: OfferKind,
        choice: Choice,
        r: &mut Run,
        rng: &mut Rng,
    ) -> super::draft::Rarity {
        use super::draft::Rarity;
        if kind == OfferKind::SilverRare {
            if matches!(choice, Choice::Blessing(_)) {
                r.sounds.roll(Rarity::Legendary);
                return Rarity::Legendary;
            }
            return super::rare::grade(r, rng);
        }
        if let Choice::Relic(relic) = choice {
            if relic.skill().is_some() {
                if kind != OfferKind::BossChest {
                    r.sounds.roll(Rarity::Legendary);
                }
                return Rarity::Legendary;
            }
            if r.training {
                return r.training_quality;
            }
            let chest = kind == OfferKind::BossChest;
            let roll = r.luck(chest).draw(&mut r.bonuses.dry_cards, rng.f32());
            if !chest {
                r.sounds.roll(roll);
            }
            return if chest {
                if roll >= Rarity::Epic {
                    Rarity::Legendary
                } else {
                    Rarity::Epic
                }
            } else {
                roll
            };
        }
        if choice.power(r).is_none() {
            return if matches!(choice, Choice::Blessing(_)) {
                Rarity::Legendary
            } else {
                Rarity::Common
            };
        }
        if r.training {
            return r.training_quality;
        }
        let chest = kind == OfferKind::BossChest;
        let roll = r.luck(chest).draw(&mut r.bonuses.dry_cards, rng.f32());
        if !chest {
            r.sounds.roll(roll);
        }
        if chest {
            // All boss items keep the original epic floor. High rolls promote to legendary.
            if roll >= Rarity::Epic {
                Rarity::Legendary
            } else {
                chest::rarity(choice, r)
            }
        } else {
            roll
        }
    }
    pub(super) fn roll(&mut self, run: &mut Run, rng: &mut Rng) {
        if run.hunt.pending > 0 {
            self.kind = OfferKind::SilverRare;
            let card = super::gear::chest_relic_choices(run, rng)
                .into_iter()
                .next()
                .map(Choice::Relic)
                .unwrap_or(Choice::Blessing(chest::Blessing::Lord));
            self.choices = vec![card];
        } else if run.pending_levels > 0 && !run.hold_levels {
            self.kind = OfferKind::LevelUp;
            self.choices = choices_for(run, rng, &[]);
        } else if run.pending_chests > 0 {
            self.kind = OfferKind::BossChest;
            self.choices = super::gear::chest_relic_choices(run, rng)
                .into_iter()
                .map(Choice::Relic)
                .collect();
        } else if run.pending_relic_chests > 0 {
            self.kind = OfferKind::WorldChest;
            self.choices = super::gear::chest_relic_choices(run, rng)
                .into_iter()
                .map(Choice::Relic)
                .collect();
        } else {
            self.choices.clear();
        }
        self.rolls = self
            .choices
            .iter()
            .map(|&c| Self::draw(self.kind, c, run, rng))
            .collect();
    }
}

pub(super) fn offer_title(
    touch: Res<super::touch::TouchUi>,
    spells: Option<Res<crate::ui_action::Spells>>,
    lang: Res<Locale>,
    offer: Res<Offer>,
    run: Res<Run>,
    mut badge_q: Query<
        &mut Text,
        (
            With<LevelBadge>,
            Without<OfferHint>,
            Without<OfferTitle>,
            Without<LevelUpSub>,
        ),
    >,
    mut hint: Query<
        &mut Text,
        (
            With<OfferHint>,
            Without<OfferTitle>,
            Without<LevelUpSub>,
            Without<LevelBadge>,
        ),
    >,
    mut title: Query<&mut Text, (With<OfferTitle>, Without<LevelBadge>)>,
    mut sub: Query<&mut Text, (With<LevelUpSub>, Without<OfferTitle>, Without<LevelBadge>)>,
) {
    if !offer.is_changed() && !lang.is_changed() && !touch.is_changed() {
        return;
    }
    if let Ok(mut text) = hint.single_mut() {
        let max = offer.len().max(1);
        let s = if touch.mobile_layout() {
            lang.text("Tap a card", "点按卡牌选择").to_owned()
        } else if lang.zh() {
            format!("点击卡牌或按 1–{max} 选择")
        } else {
            format!("Click a card or press 1–{max}")
        };
        let luck = run.luck(offer.kind == OfferKind::BossChest);
        let details = if lang.zh() {
            format!(
                "幸运  时间 +{} · 难度/层数 +{} · 种族/特权/天赋/装备 +{} · 宝箱 ×{} · 保底 {}/5",
                pct(luck.time),
                pct(luck.danger),
                pct(luck.bonus),
                if luck.chest { 3 } else { 1 },
                run.bonuses.dry_cards
            )
        } else {
            format!(
                "Luck  Time +{} · Rank/floor +{} · Perks/race/talents/gear +{} · Chest ×{} · Pity {}/5",
                pct(luck.time),
                pct(luck.danger),
                pct(luck.bonus),
                if luck.chest { 3 } else { 1 },
                run.bonuses.dry_cards
            )
        };
        text.0 = if offer.kind == OfferKind::SilverRare {
            if touch.mobile_layout() {
                lang.text("Tap to claim", "点按卡牌领取")
            } else {
                lang.text("Click the card or press 1", "点击卡牌或按 1 领取")
            }
            .to_owned()
        } else {
            format!("{s}    {details}")
        };
    }
    let level = run
        .level
        .saturating_sub(run.pending_levels.saturating_sub(1));
    let (b, t, s) = match offer.kind {
        OfferKind::LevelUp => (
            if lang.zh() {
                format!("等级 {level}")
            } else {
                format!("LEVEL {level}")
            },
            lang.text("LEVEL UP!", "升级！"),
            lang.text(
                "Choose a spell. Its rarity determines its power.",
                "选择一个法术。它的稀有度决定了它的强度。",
            )
            .to_owned(),
        ),
        OfferKind::SilverRare => (
            lang.text("RARE", "稀有").to_owned(),
            lang.text("RARE ELITE", "银龙战利品"),
            super::rare::subtitle(*lang),
        ),
        OfferKind::BossChest => (
            lang.text("BOSS GEAR", "领主装备").to_owned(),
            lang.text("BOSS CHEST", "领主装备宝箱"),
            {
                let receipt = run.bonuses.gear.receipt(*lang, run.race, spells.as_deref());
                let pick = lang.text(
                    "Choose a high-grade ring, trinket or class amulet.",
                    "选择一件高品戒指、饰品或职业传说项链。",
                );
                if receipt.is_empty() {
                    pick.to_owned()
                } else {
                    format!("{pick}  ·  {receipt}")
                }
            },
        ),
        OfferKind::WorldChest => (
            lang.text("GEAR CACHE", "装备宝箱").to_owned(),
            lang.text("BATTLEGROUND CACHE!", "开启战场装备箱！"),
            lang.text(
                "Choose a ring, trinket or class amulet. Repeats keep upgrading.",
                "选择一件戒指、饰品或职业传说项链。重复选择将持续强化升级。",
            )
            .to_owned(),
        ),
    };
    if let Ok(mut text) = badge_q.single_mut() {
        text.0 = b;
    }
    if let Ok(mut text) = title.single_mut() {
        text.0 = t.into();
    }
    if let Ok(mut text) = sub.single_mut() {
        text.0 = s;
    }
}

pub(super) fn pick(
    i: usize,
    run: &mut Run,
    offer: &mut Offer,
    rng: &mut Rng,
    next: &mut NextState<Phase>,
) {
    let Some(&choice) = offer.choices.get(i) else {
        return;
    };
    let roll = offer.rolled(i);
    let bonus = choice.quality_gain(run, roll.grade.factor());
    if let Some(Power::Ability(key) | Power::Passive(key)) = choice.power(run) {
        *run.bonuses.enhancements.entry(key.to_owned()).or_default() += bonus;
    }
    match choice {
        Choice::NewAbility(def) => {
            run.abilities.push(Owned {
                affixes: roll.affixes,
                def,
                level: 1,
                cd: 0.3,
            });
            run.push_chat_line(
                format!("你学会了新法术：{}（等级 1）。", i18n::ability(def.key)),
                Color::srgb(0.96, 0.92, 0.46),
            );
        }
        Choice::Upgrade(k, rank) => {
            let o = &mut run.abilities[k];
            o.level = rank;
            o.affixes = o.affixes.plus(roll.affixes);
            let key = o.def.key;
            run.push_chat_line(
                format!("{} 强化至等级 {rank}。", i18n::ability(key)),
                Color::srgb(0.96, 0.92, 0.46),
            );
        }
        Choice::NewPassive(p) => run.passives.push((p, 1)),
        Choice::UpPassive(k, rank) => run.passives[k].1 = rank,
        Choice::Relic(relic) => {
            let (rank, replaced) = relic.upgrade(run, roll.grade.factor());
            let slot_zh = relic.slot_name(Locale::Zh);
            let msg = if let Some(old) = replaced {
                format!(
                    "已佩戴{}：{}（替换了 {}）。",
                    slot_zh,
                    relic.name(Locale::Zh),
                    old.name(Locale::Zh)
                )
            } else if rank > 1 {
                format!(
                    "{} {} 强化至等级 {rank}。",
                    slot_zh,
                    relic.name(Locale::Zh)
                )
            } else {
                format!("已装备{}：{}。", slot_zh, relic.name(Locale::Zh))
            };
            run.push_chat_line(
                msg,
                if relic.skill().is_some() {
                    super::cards::LEGENDARY
                } else {
                    Color::srgb(0.58, 0.88, 1.0)
                },
            );
        }
        Choice::Blessing(gift) => chest::bless(run, gift),
        Choice::Heal => run.hp = run.stats().max_hp,
    }
    finish_offer(run, offer, rng, next);
}
pub(super) fn finish_offer(
    run: &mut Run,
    offer: &mut Offer,
    rng: &mut Rng,
    next: &mut NextState<Phase>,
) {
    run.version += 1;
    match offer.kind {
        OfferKind::LevelUp => {
            run.pending_levels = run.pending_levels.saturating_sub(1);
            run.picks += 1;
            run.hold_levels = run.elapsed < run.auto_level_at;
        }
        OfferKind::SilverRare => {
            run.hunt.pending = run.hunt.pending.saturating_sub(1);
        }
        OfferKind::BossChest => {
            run.pending_chests = run.pending_chests.saturating_sub(1);
            run.bonuses.gear.claim();
        }
        OfferKind::WorldChest => {
            run.pending_relic_chests = run.pending_relic_chests.saturating_sub(1);
        }
    }
    offer.roll(run, rng);
    if offer.choices.is_empty() {
        next.set(super::endgame::after_offers(run));
    }
}

pub(super) fn looks_for(
    class: &data::ClassDef,
    catalog: &crate::entities::CharCreate,
) -> Vec<(u32, u8, u8)> {
    let mut looks = Vec::new();
    for race in 1..=8 {
        if !catalog.0.allows(race, class.id) {
            continue;
        }
        for sex in 0..=1 {
            if let Some(display) = catalog.0.body_display(race, sex) {
                looks.push((display, race, sex));
            }
        }
    }
    looks
}

#[allow(clippy::too_many_arguments)]
pub(super) fn buttons(
    album: Option<Res<super::poster::Album>>,
    touch: Res<super::touch::TouchUi>,
    clicks: Res<crate::glue::GlueClicks>,
    mut presses: Query<
        (
            Entity,
            &Interaction,
            &UiAction,
            &BaseColor,
            &mut BackgroundColor,
        ),
        Changed<Interaction>,
    >,
    mut next: ResMut<NextState<Phase>>,
    mut exit: MessageWriter<AppExit>,
    mut run: ResMut<Run>,
    mut lang: ResMut<Locale>,
    fonts: Res<HudFont>,
    phase: Res<State<Phase>>,
) {
    if album.is_some_and(|a| a.open) {
        return;
    }
    for (id, interaction, action, base, mut bg) in &mut presses {
        bg.0 = if *interaction == Interaction::None {
            base.0
        } else {
            BUTTON_HOT
        };
        if touch.activated(id, interaction, &clicks) {
            match (*action, *phase.get()) {
                (UiAction::Language, Phase::Paused) => lang.toggle(&fonts),
                (UiAction::Resume, Phase::Paused) => next.set(Phase::Playing),
                (UiAction::Extract, Phase::Paused) => super::endgame::extract(&mut run, &mut next),
                (UiAction::MainMenu, Phase::Paused | Phase::GameOver) => next.set(Phase::Menu),
                (UiAction::Quit, Phase::Paused | Phase::GameOver) => {
                    exit.write(AppExit::Success);
                }
                _ => {}
            }
        }
    }
}

pub(super) fn keys(
    album: Option<Res<super::poster::Album>>,
    lobby: Option<Res<super::menu::Lobby>>,
    focus: Res<super::settings::UiFocus>,
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    catalog: Res<super::menu::LobbyCatalog>,
    mut selection: ResMut<Selection>,
    mut run: ResMut<Run>,
    mut next: ResMut<NextState<Phase>>,
) {
    if focus.typing || focus.modal || run.training_panel || album.is_some_and(|a| a.open) {
        return;
    }
    match phase.get() {
        Phase::Menu => {
            if keys.just_pressed(KeyCode::Enter)
                && !lobby.is_some_and(|x| x.daily_open)
                && catalog.available(selection.map)
                && start_run(&mut run, &mut selection)
            {
                next.set(Phase::Playing);
            }
        }
        Phase::Playing => {
            if keys.just_pressed(KeyCode::Escape) && run.dead_t.is_none() {
                next.set(Phase::Paused);
            }
        }
        Phase::Paused => {
            if keys.just_pressed(KeyCode::Escape) {
                next.set(Phase::Playing);
            }
        }
        Phase::LevelUp | Phase::Cleared | Phase::Portal => {}
        Phase::GameOver => {
            if keys.just_pressed(KeyCode::Enter) {
                next.set(Phase::Menu);
            }
        }
    }
}

/// The class's looks once the character data is in, defaulting to the first. The auto-runner picks
/// a class with no look; the menu itself always sets both.
pub(super) fn refresh_menu(
    mut selection: ResMut<Selection>,
    catalog: Option<Res<crate::entities::CharCreate>>,
) {
    if let (Some(class), Some(catalog)) = (selection.class_def(), catalog.as_deref()) {
        if selection.looks.is_empty() {
            let looks = looks_for(class, catalog);
            if !looks.is_empty() {
                selection.looks = looks;
                selection.look = Some(0);
                selection.version += 1;
            }
        }
    }
}

/// What a level-up card shows.
pub(super) struct CardText {
    pub spell: u32,
    pub item_icon: Option<u32>,
    pub name: String,
    pub tag: String,
    #[allow(dead_code)]
    pub tag_color: Color,
    pub corner: String,
    pub corner_new: bool,
    pub footer: String,
    pub desc: String,
    /// `(rank now, awarded rank, top rank)`, for the pips; `None` for the healthstone.
    #[allow(dead_code)]
    pub ranks: Option<(u8, u8, u8)>,
}

pub(super) fn describe_card(
    choice: Choice,
    roll: Roll,
    run: &Run,
    spells: Option<&crate::ui_action::Spells>,
    lang: Locale,
) -> CardText {
    let factor = roll.grade.factor();
    let bonus = choice.quality_gain(run, factor);
    let after = |def: &'static AbilityDef, level| {
        Cast::preview(
            &Owned {
                affixes: run.affixes(def.spell).plus(roll.affixes),
                def,
                level,
                cd: 0.,
            },
            &run.stats(),
            &run.bonuses,
            bonus,
        )
    };
    let new = Color::srgb(0.3, 1.0, 0.3);
    let class = lang.text("Class Spell", "职业技能");
    let boon = lang.text("Core Boon", "通用强化");
    match choice {
        Choice::NewAbility(def) => CardText {
            spell: def.spell,
            item_icon: None,
            name: ability_name(def, spells, lang),
            tag: class.into(),
            tag_color: new,
            corner: lang.text("NEW", "新").into(),
            corner_new: true,
            footer: format!(
                "{} · {}/{}",
                lang.text("Uses spell slot", "占用法术栏位"),
                (run.abilities.len() + 1).min(data::MAX_ABILITIES),
                data::MAX_ABILITIES
            ),
            desc: body(def, &after(def, 1), lang),
            ranks: None,
        },
        Choice::Upgrade(k, next) => {
            let o = &run.abilities[k];
            let (a, b) = (cast_at(o.def, o.level, run), after(o.def, next));
            // What actually changes, as before → after.
            let mut lines = Vec::new();
            let (da, db) = if a.dmg > 0.0 {
                (a.dmg, b.dmg)
            } else {
                (a.dot, b.dot)
            };
            let mut line = |en, zh, from: String, to: String, suffix: &str| {
                lines.push(format!("{} {from} » {to}{suffix}", lang.text(en, zh)));
            };
            if db > da {
                let (en, zh) = match o.def.kind {
                    Kind::Heal => ("Healing", "治疗"),
                    Kind::Shield => ("Absorb", "吸收"),
                    _ => ("Damage", "伤害"),
                };
                line(en, zh, num(da), num(db), "");
            }
            if b.cooldown < a.cooldown - 0.01 {
                line(
                    "Cooldown",
                    "冷却",
                    num(a.cooldown),
                    num(b.cooldown),
                    lang.text("s", " 秒"),
                );
            }
            if b.count > a.count
                && matches!(
                    o.def.kind,
                    Kind::Bolt | Kind::Melee | Kind::Strike | Kind::Chain | Kind::Dot | Kind::Orbit
                )
            {
                line(
                    "Targets",
                    "目标",
                    a.count.to_string(),
                    b.count.to_string(),
                    "",
                );
            }
            if b.radius > a.radius + 0.05 {
                line(
                    "Area",
                    "范围",
                    num(a.radius),
                    num(b.radius),
                    lang.text(" yd", " 码"),
                );
            }
            if b.duration > a.duration + 0.05 {
                line(
                    "Lasts",
                    "持续",
                    num(a.duration),
                    num(b.duration),
                    lang.text("s", " 秒"),
                );
            }
            if run.evolved_pain(o.def, next) {
                lines.insert(
                    0,
                    lang.text("Two ticks · Touch heals 6%", "痛、触独立跳伤 · 触吸血 6%")
                        .into(),
                );
            }
            CardText {
                spell: if run.evolved_pain(o.def, next) {
                    super::styles::TOUCH
                } else {
                    o.def.spell
                },
                item_icon: None,
                name: rank_name(o.def, next, run, spells, lang),
                tag: format!("{class}  Lv {} » {next}", o.level),
                tag_color: Color::WHITE,
                corner: format!("{} {next}", lang.text("Lv", "等级")),
                corner_new: false,
                footer: lang.text("Empowers your spell", "强化你已掌握的法术").into(),
                desc: lines.join("\n"),
                ranks: None,
            }
        }
        Choice::NewPassive(p) => CardText {
            spell: p.spell,
            item_icon: None,
            name: lang.text(p.name, i18n::passive(p.key)).into(),
            tag: boon.into(),
            tag_color: new,
            corner: lang.text("NEW", "新").into(),
            corner_new: true,
            footer: lang.text("Passive boon", "通用被动强化").into(),
            desc: passive_text(p.stat, p.per_level * factor, lang),
            ranks: None,
        },
        Choice::UpPassive(k, next) => {
            let (p, level) = run.passives[k];
            let fmt = |v: f32| stat_value(p.stat, v);
            CardText {
                spell: p.spell,
                item_icon: None,
                name: lang.text(p.name, i18n::passive(p.key)).into(),
                tag: format!("{boon}  Lv {level} » {next}"),
                tag_color: Color::WHITE,
                corner: format!("{} {next}", lang.text("Lv", "等级")),
                corner_new: false,
                footer: lang.text("Empowers your boon", "强化已有被动").into(),
                desc: format!(
                    "{}\n{} » {}",
                    lang.text(stat_label(p.stat), zh_stat(p.stat)),
                    fmt(p.per_level * (f32::from(level) + run.bonuses.extra(p.key))),
                    fmt(p.per_level * (f32::from(next) + run.bonuses.extra(p.key) + bonus)),
                ),
                ranks: None,
            }
        }
        Choice::Relic(relic) => {
            use super::gear::{RelicSlot, MAX_AMULETS, MAX_RINGS, MAX_TRINKETS};
            let gear = &run.bonuses.gear;
            let have = gear.relic_rank(relic);
            let next = have.saturating_add(1);
            let slot = relic.slot();
            let worn_amulet = gear.worn_amulet();
            let replacing_amulet = slot == RelicSlot::Amulet
                && worn_amulet.is_some_and(|old| old != relic);
            let tag = if let Some(def) = relic.skill() {
                let spell = if lang.zh() {
                    i18n::ability(def.key)
                } else {
                    def.key
                };
                if have == 0 {
                    format!(
                        "{} · {}",
                        lang.text("LEGENDARY AMULET", "传说项链"),
                        spell
                    )
                } else {
                    format!(
                        "{} · {} {have} » {next}",
                        lang.text("LEGENDARY AMULET", "传说项链"),
                        lang.text("Lv", "等级")
                    )
                }
            } else if have == 0 {
                relic.slot_name(lang).into()
            } else {
                format!(
                    "{} · {} {have} » {next}",
                    relic.slot_name(lang),
                    lang.text("Lv", "等级")
                )
            };
            let footer = match slot {
                RelicSlot::Ring if have == 0 => format!(
                    "{} · {}/{}",
                    lang.text("Takes a ring slot", "占用戒指槽"),
                    gear.ring_count(),
                    MAX_RINGS
                ),
                RelicSlot::Ring => lang
                    .text("Upgrades a ring you wear", "强化已佩戴的戒指")
                    .into(),
                RelicSlot::Trinket if have == 0 => format!(
                    "{} · {}/{}",
                    lang.text("Takes a trinket slot", "占用饰品槽"),
                    gear.trinket_count(),
                    MAX_TRINKETS
                ),
                RelicSlot::Trinket => lang
                    .text("Upgrades a trinket you wear", "强化已佩戴的饰品")
                    .into(),
                RelicSlot::Amulet if have > 0 => {
                    lang.text("Empowers your amulet", "强化当前佩戴的项链").into()
                }
                RelicSlot::Amulet if replacing_amulet => {
                    let old = worn_amulet.unwrap().name(lang);
                    if lang.zh() {
                        format!("将替换当前项链：{old}")
                    } else {
                        format!("Replaces {old}")
                    }
                }
                RelicSlot::Amulet => format!(
                    "{} · 0/{MAX_AMULETS}",
                    lang.text("Takes the amulet slot", "占用项链槽")
                ),
            };
            CardText {
                spell: relic.skill().map_or(0, |d| d.spell),
                item_icon: relic.display(),
                name: relic.name(lang).into(),
                tag,
                tag_color: if relic.skill().is_some() {
                    super::cards::LEGENDARY
                } else if replacing_amulet {
                    Color::srgb(1.0, 0.72, 0.32)
                } else if have == 0 {
                    new
                } else {
                    Color::WHITE
                },
                corner: if replacing_amulet {
                    lang.text("SWAP", "替换").into()
                } else if have == 0 {
                    lang.text("NEW", "新").into()
                } else {
                    format!("{} {next}", lang.text("Lv", "等级"))
                },
                corner_new: have == 0 && !replacing_amulet,
                footer,
                desc: relic.scaled_effect(factor, lang),
                ranks: None,
            }
        }
        Choice::Blessing(chest::Blessing::Lord) => CardText {
            spell: 24865,
            item_icon: None,
            name: lang.text("Lord's Blessing", "领主赐福").into(),
            tag: lang.text("For this run", "本局永久生效").into(),
            tag_color: GOLD,
            corner: lang.text("BOON", "赐福").into(),
            corner_new: false,
            footer: lang.text("Permanent this run", "本局永久生效").into(),
            desc: lang
                .text(
                    "+10% damage, +15% maximum health. Restores all health.",
                    "伤害提高 10%，最大生命值提高 15%，并回满生命值。",
                )
                .into(),
            ranks: None,
        },
        Choice::Blessing(chest::Blessing::Might) => CardText {
            spell: 16666,
            item_icon: None,
            name: lang.text("Lord's Might", "领主之力").into(),
            tag: lang.text("For this run", "本局永久生效").into(),
            tag_color: GOLD,
            corner: lang.text("BOON", "赐福").into(),
            corner_new: false,
            footer: lang.text("Permanent this run", "本局永久生效").into(),
            desc: lang
                .text(
                    "+20% damage. Restores all health.",
                    "伤害提高 20%，并回满生命值。",
                )
                .into(),
            ranks: None,
        },
        Choice::Blessing(chest::Blessing::Fortitude) => CardText {
            spell: 28773,
            item_icon: None,
            name: lang.text("Lord's Fortitude", "领主坚韧").into(),
            tag: lang.text("For this run", "本局永久生效").into(),
            tag_color: GOLD,
            corner: lang.text("BOON", "赐福").into(),
            corner_new: false,
            footer: lang.text("Permanent this run", "本局永久生效").into(),
            desc: lang
                .text(
                    "+30% maximum health. Restores all health.",
                    "最大生命值提高 30%，并回满生命值。",
                )
                .into(),
            ranks: None,
        },
        Choice::Heal => CardText {
            spell: 5720,
            item_icon: None,
            name: lang.text("Healthstone", "治疗石").into(),
            tag: lang.text("Restore", "恢复").into(),
            tag_color: Color::WHITE,
            corner: lang.text("HEAL", "恢复").into(),
            corner_new: false,
            footer: lang.text("Instant restore", "立即恢复生命").into(),
            desc: lang
                .text(
                    "Everything is mastered. Restores all health.",
                    "所有能力已达满级。恢复全部生命值。",
                )
                .into(),
            ranks: None,
        },
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn refresh_hud(
    mut commands: Commands,
    account: Res<super::profile::AccountSave>,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    selection: Res<Selection>,
    font: Res<HudFont>,
    lang: Res<Locale>,
    settings: Res<SurvivorsSettings>,
    mut texts: ParamSet<(
        Query<&mut Text, With<LevelText>>,
        Query<&mut Text, With<TimerText>>,
        Query<&mut Text, With<KillText>>,
        Query<&mut Text, With<OverTitle>>,
        Query<&mut Text, With<OverStats>>,
        Query<&mut Text, With<XpText>>,
    )>,
    mut xp_fill: Query<&mut Node, With<XpFill>>,
    rows: Query<(Entity, Has<AbilityRow>), Or<(With<AbilityRow>, With<PassiveRow>)>>,
    mut sweeps: ResMut<Assets<SweepUiMaterial>>,
    mut last_version: Local<Option<u32>>,
) {
    let need = data::xp_to_next(run.level);
    if let Ok(mut n) = xp_fill.single_mut() {
        n.width = Val::Percent((run.xp / need * 100.0).clamp(0.0, 100.0));
    }
    if let Ok(mut t) = texts.p5().single_mut() {
        let xp = format!("{} / {}", run.xp as u32, need as u32);
        if **t != xp {
            **t = xp;
        }
    }
    if let Ok(mut t) = texts.p0().single_mut() {
        let next_boss = super::gear::loot_table::TIMES
            .iter()
            .copied()
            .find(|&at| (at as f32) > run.elapsed);
        **t = if let Some(at) = next_boss {
            let left = ((at as f32) - run.elapsed).max(0.).ceil() as u32;
            format!(
                "{} {:02}:{:02}",
                lang.text("Next boss:", "下个首领:"),
                left / 60,
                left % 60
            )
        } else {
            format!("{} {}", lang.text("Level", "等级"), run.level)
        };
    }
    let secs = run.clock() as u32;
    if let Ok(mut t) = texts.p1().single_mut() {
        **t = if run.journey.floor > 0 {
            let floor = run.journey.floor;
            let left = (super::endgame::FLOOR_SECONDS - run.elapsed + run.journey.floor_began)
                .max(0.)
                .ceil() as u32;
            if lang.zh() {
                format!("无尽 {floor} 层  {:01}:{:02}", left / 60, left % 60)
            } else {
                format!("Floor {floor}  {:01}:{:02}", left / 60, left % 60)
            }
        } else if settings.show_timer {
            format!("{:02}:{:02}", secs / 60, secs % 60)
        } else {
            String::new()
        };
    }
    let kills = run.kills;
    if let Ok(mut t) = texts.p2().single_mut() {
        **t = if lang.zh() {
            format!(
                "击杀 {kills}   金币 {}   宝箱 {}",
                run.run_gold, run.world_chests_left
            )
        } else {
            format!(
                "Kills {kills}   Gold {}   Chests {}",
                run.run_gold, run.world_chests_left
            )
        };
    }
    let title = if run.won {
        lang.text("Victory!", "胜利！")
    } else {
        lang.text("You have fallen", "你已阵亡")
    }
    .to_string();
    if let Ok(mut t) = texts.p3().single_mut() {
        **t = title;
    }
    let summary = if let Some(day) = run
        .daily
        .as_ref()
        .filter(|_| *phase.get() == Phase::GameOver)
    {
        format!(
            "{}   ·   {}   ·   {}",
            day.day,
            day.title(*lang),
            day.best(&account, *lang)
        )
    } else {
        format!(
            "{} {}  ·  {}   —   {}",
            lang.race(run.race),
            lang.class(run.class),
            lang.map(selection.map_def()),
            lang.text("Press Enter to play again", "按回车键再来一局"),
        )
    };
    if let Ok(mut t) = texts.p4().single_mut() {
        if **t != summary {
            **t = summary;
        }
    }

    // The ability and passive icons, rebuilt when the build changes.
    if *phase.get() == Phase::Menu {
        *last_version = None;
        return;
    }
    if *last_version == Some(run.version) && !lang.is_changed() {
        return;
    }
    *last_version = Some(run.version);
    let f = font.get(*lang);
    for (row, is_abilities) in &rows {
        commands.entity(row).despawn_related::<Children>();
        commands.entity(row).with_children(|row| {
            let entries: Vec<(u32, u8, f32, TipFor)> = if is_abilities {
                run.abilities
                    .iter()
                    .enumerate()
                    .map(|(i, o)| {
                        let icon = if run.evolved_pain(o.def, o.level) {
                            super::styles::TOUCH
                        } else {
                            o.def.spell
                        };
                        (icon, o.level, super::action_bar::SLOT, TipFor::Ability(i))
                    })
                    .collect()
            } else {
                run.passives
                    .iter()
                    .enumerate()
                    .map(|(i, (p, l))| (p.spell, *l, super::action_bar::PIP, TipFor::Passive(i)))
                    .collect()
            };
            let occupied = entries.len();
            for (spell, level, size, tip) in entries {
                let ability = if let TipFor::Ability(i) = tip {
                    Some(i)
                } else {
                    None
                };
                row.spawn((slot_node(size), Interaction::default(), tip))
                    .with_children(|slot| {
                        super::action_bar::quick_frame(slot, size);
                        slot.spawn(icon(spell, size - if is_abilities { 7. } else { 4. }));
                        // The cooldown sweep sits over the icon, under the level text.
                        if let Some(i) = ability {
                            let handle = sweeps.add(SweepUiMaterial { sweep: 0.0 });
                            slot.spawn((
                                Node {
                                    position_type: PositionType::Absolute,
                                    width: Val::Percent(100.0),
                                    height: Val::Percent(100.0),
                                    ..default()
                                },
                                MaterialNode(handle.clone()),
                                AbilitySweep { handle, index: i },
                            ));
                        }
                        slot.spawn(Node {
                            position_type: PositionType::Absolute,
                            right: Val::Px(2.0),
                            bottom: Val::Px(0.0),
                            ..default()
                        })
                        .with_children(|n| {
                            n.spawn((
                                PhoneText(12., 17.),
                                text(f, level.to_string(), 12.0, Color::WHITE),
                            ));
                        });
                    });
            }
            if is_abilities {
                for _ in occupied..data::MAX_ABILITIES {
                    row.spawn((
                        slot_node(super::action_bar::SLOT),
                        bevy::ui::FocusPolicy::Pass,
                    ))
                    .with_children(|slot| {
                        super::action_bar::quick_frame(slot, super::action_bar::SLOT);
                    });
                }
            }
        });
    }
}

/// Fill icon slots from `SpellIcon.dbc` once the client data and the asset reader are up.
#[derive(Default)]
pub(super) struct ExtrasCache {
    build: Option<(u32, usize, Locale, bool)>,
    chat: Option<(u32, bool, Locale, bool)>,
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn refresh_extras(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    selection: Res<Selection>,
    font: Res<HudFont>,
    lang: Res<Locale>,
    settings: Res<SurvivorsSettings>,
    touch: Res<super::touch::TouchUi>,
    mut prompt: Query<&mut Visibility, With<StartPrompt>>,
    mut prompt_text: Query<&mut Text, With<StartPromptText>>,
    mut left_bar: Query<
        &mut Visibility,
        (
            With<LeftBuildBar>,
            Without<StartPrompt>,
            Without<ChatLogBox>,
        ),
    >,
    left_rows: Query<(Entity, Has<LeftSpellRow>), Or<(With<LeftSpellRow>, With<LeftRelicRow>)>>,
    mut chat_box: Query<
        (Entity, &mut Visibility),
        (
            With<ChatLogBox>,
            Without<StartPrompt>,
            Without<LeftBuildBar>,
        ),
    >,
    mut sweeps: ResMut<Assets<SweepUiMaterial>>,
    mut cache: Local<ExtrasCache>,
) {
    let phone = touch.mobile_layout();
    let playing = *phase.get() == Phase::Playing;
    if let Ok(mut vis) = prompt.single_mut() {
        let want = if playing && run.awaiting_move {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != want {
            *vis = want;
        }
    }
    if let Ok(mut t) = prompt_text.single_mut() {
        let want = lang.text("Move to begin.", "移动以开始。");
        if t.0 != want {
            t.0 = want.into();
        }
    }
    if let Ok(mut vis) = left_bar.single_mut() {
        let want = if !phone && matches!(*phase.get(), Phase::Playing | Phase::LevelUp) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != want {
            *vis = want;
        }
    }
    let f = font.get(*lang);
    let build_key = (run.version, run.bonuses.gear.relic_count(), *lang, phone);
    if !phone && *phase.get() != Phase::Menu && cache.build != Some(build_key) {
        cache.build = Some(build_key);
        for (row, is_spells) in &left_rows {
            commands.entity(row).despawn_related::<Children>();
            if is_spells {
                commands.entity(row).with_children(|r| {
                    for (i, o) in run.abilities.iter().enumerate() {
                        let sp = if run.evolved_pain(o.def, o.level) {
                            super::styles::TOUCH
                        } else {
                            o.def.spell
                        };
                        let size = 44.;
                        r.spawn((slot_node(size), Interaction::default(), TipFor::Ability(i)))
                            .with_children(|slot| {
                                super::action_bar::quick_frame(slot, size);
                                slot.spawn(icon(sp, size - 6.));
                                let handle = sweeps.add(SweepUiMaterial { sweep: 0.0 });
                                slot.spawn((
                                    Node {
                                        position_type: PositionType::Absolute,
                                        width: Val::Percent(100.0),
                                        height: Val::Percent(100.0),
                                        ..default()
                                    },
                                    MaterialNode(handle.clone()),
                                    AbilitySweep { handle, index: i },
                                ));
                                if o.level > 1 {
                                    slot.spawn(Node {
                                        position_type: PositionType::Absolute,
                                        right: px(2.),
                                        bottom: px(0.),
                                        ..default()
                                    })
                                    .with_child(text(f, o.level.to_string(), 11.5, Color::WHITE));
                                }
                            });
                    }
                });
            } else {
                commands.entity(row).with_children(|r| {
                    for (i, relic) in run.bonuses.gear.relic_list().into_iter().take(12).enumerate()
                    {
                        let size = 38.;
                        let rank = run.bonuses.gear.relic_rank(relic);
                        let edge = if relic.skill().is_some() {
                            super::cards::LEGENDARY
                        } else {
                            match relic.slot() {
                                super::gear::RelicSlot::Amulet => super::cards::EPIC,
                                super::gear::RelicSlot::Ring => super::cards::RARE,
                                super::gear::RelicSlot::Trinket => super::cards::UNCOMMON,
                            }
                        };
                        r.spawn((
                            Interaction::default(),
                            TipFor::Relic(i),
                            Node {
                                width: px(size),
                                height: px(size),
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(4.)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.03, 0.03, 0.04, 0.9)),
                            BorderColor::all(edge),
                        ))
                        .with_children(|slot| {
                            let inner = Node {
                                width: px(size - 5.),
                                height: px(size - 5.),
                                ..default()
                            };
                            if let Some(def) = relic.skill() {
                                slot.spawn((
                                    inner,
                                    ImageNode {
                                        color: Color::NONE,
                                        ..default()
                                    },
                                    SpellIcon(def.spell),
                                ));
                            } else if let Some(disp) = relic.display() {
                                slot.spawn((
                                    inner,
                                    ImageNode {
                                        color: Color::NONE,
                                        ..default()
                                    },
                                    ItemIcon(disp),
                                ));
                            }
                            if rank > 1 {
                                slot.spawn(Node {
                                    position_type: PositionType::Absolute,
                                    right: px(2.),
                                    bottom: px(0.),
                                    ..default()
                                })
                                .with_child(text(f, rank.to_string(), 11.0, Color::WHITE));
                            }
                        });
                    }
                });
            }
        }
    }
    if let Ok((box_e, mut vis)) = chat_box.single_mut() {
        let show = !phone && matches!(*phase.get(), Phase::Playing | Phase::LevelUp);
        let want = if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != want {
            *vis = want;
        }
        let chat_key = (run.chat_ver, run.awaiting_move, *lang, show);
        if show && cache.chat != Some(chat_key) {
            cache.chat = Some(chat_key);
            commands.entity(box_e).despawn_related::<Children>();
            commands.entity(box_e).with_children(|c| {
                let hero_name = run
                    .avatar
                    .as_ref()
                    .map(|a| a.profile.name.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("");
                let intro = if lang.zh() {
                    format!(
                        "{}{}{}进入了{}。{}",
                        lang.race(run.race),
                        lang.class(run.class),
                        hero_name,
                        lang.map(selection.map_def()),
                        if run.awaiting_move {
                            "移动以开始。"
                        } else {
                            ""
                        }
                    )
                } else {
                    format!(
                        "{} {} {} entered {}.{}",
                        lang.race(run.race),
                        lang.class(run.class),
                        hero_name,
                        lang.map(selection.map_def()),
                        if run.awaiting_move {
                            " Move to begin."
                        } else {
                            ""
                        }
                    )
                };
                c.spawn(text(f, intro, 12.5, Color::srgb(0.95, 0.90, 0.42)));
                if run.chat_text.is_empty() && run.chat_log.is_empty() {
                    for (t_name, t_desc) in super::menu::race_traits(run.race, *lang) {
                        c.spawn(text(
                            f,
                            format!("· {t_name}: {t_desc}"),
                            12.0,
                            Color::srgb(0.86, 0.84, 0.62),
                        ));
                    }
                }
                for (line, col) in &run.chat_text {
                    c.spawn(text(f, line.clone(), 12.5, *col));
                }
                for &notice in &run.chat_log {
                    let msg = lang.notice(notice, settings.click_to_open_chest);
                    let col = match notice {
                        super::Notice::Approaching(_) | super::Notice::Frenzy => {
                            Color::srgb(1.0, 0.34, 0.28)
                        }
                        super::Notice::Relic(r) if r.skill().is_some() => super::cards::LEGENDARY,
                        _ => Color::srgb(0.96, 0.92, 0.46),
                    };
                    c.spawn(text(f, msg, 12.5, col));
                }
            });
        }
    }
    if *phase.get() == Phase::Menu {
        cache.build = None;
        cache.chat = None;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn fill_icons(
    mut commands: Commands,
    mut slots: Query<(Entity, &mut ImageNode, &SpellIcon), Without<IconDone>>,
    mut item_slots: Query<
        (Entity, &mut ImageNode, &ItemIcon),
        (Without<IconDone>, Without<SpellIcon>),
    >,
    spells: Option<Res<crate::ui_action::Spells>>,
    items: Option<Res<crate::entities::ItemDisplays>>,
    mut assets: Option<ResMut<benilla_assets::WorldAssets>>,
    mut images: ResMut<Assets<Image>>,
    mut cache: Local<HashMap<u32, Handle<Image>>>,
    mut item_cache: Local<HashMap<u32, Handle<Image>>>,
) {
    let Some(assets) = assets.as_deref_mut() else {
        return;
    };
    if let Some(spells) = spells.as_deref() {
        for (e, mut img, icon) in &mut slots {
            let handle = match cache.get(&icon.0) {
                Some(h) => Some(h.clone()),
                None => {
                    let path = spells
                        .catalog
                        .get(icon.0)
                        .and_then(|d| d.icon.clone())
                        .unwrap_or_else(|| "Interface\\Icons\\INV_Misc_QuestionMark".into());
                    let h = assets.sprite_texture(&format!("{path}.blp"), &mut images);
                    if let Some(h) = &h {
                        cache.insert(icon.0, h.clone());
                    }
                    h
                }
            };
            if let Some(h) = handle {
                img.image = h;
                img.color = Color::WHITE;
            }
            commands.entity(e).insert(IconDone);
        }
    }
    if let Some(items) = items.as_deref() {
        for (e, mut img, icon) in &mut item_slots {
            let handle = match item_cache.get(&icon.0) {
                Some(h) => Some(h.clone()),
                None => {
                    let path = items
                        .catalog
                        .get(icon.0)
                        .and_then(|d| d.icon.clone())
                        .unwrap_or_else(|| "Interface\\Icons\\INV_Misc_QuestionMark".into());
                    let h = assets.sprite_texture(&format!("{path}.blp"), &mut images);
                    if let Some(h) = &h {
                        item_cache.insert(icon.0, h.clone());
                    }
                    h
                }
            };
            if let Some(h) = handle {
                img.image = h;
                img.color = Color::WHITE;
            }
            commands.entity(e).insert(IconDone);
        }
    }
}

/// The mobility button: shown once learned, its icon the class's spell, its sweep the cooldown.
#[allow(clippy::type_complexity)]
pub(super) fn refresh_mobility(
    lang: Res<Locale>,
    touch: Res<super::touch::TouchUi>,
    mut ready: Query<&mut BorderColor, With<MobilityReady>>,
    mut flash: Local<(f32, f32)>,
    mut key: Query<&mut Text, With<MobilityKey>>,
    run: Res<Run>,
    mut commands: Commands,
    mut slot: Query<&mut Node, With<MobilitySlot>>,
    icon: Query<(Entity, Option<&SpellIcon>), With<MobilityIcon>>,
    sweep: Query<&MobilitySweep>,
    mut mats: ResMut<Assets<SweepUiMaterial>>,
) {
    let cd = run.mobile.cd;
    if let Ok(mut text) = key.single_mut() {
        let label = if cd > 0. {
            format!("{:.0}", cd.ceil())
        } else if touch.mobile_layout() {
            lang.text("Auto", "自动").into()
        } else {
            "[F]".into()
        };
        if text.0 != label {
            text.0 = label;
        }
    }
    if flash.0 > 0. && cd <= 0. {
        flash.1 = run.elapsed + 0.55;
    }
    flash.0 = cd;
    let glow = ((flash.1 - run.elapsed) / 0.55).clamp(0., 1.);
    if let Ok(mut border) = ready.single_mut() {
        border.set_if_neq(BorderColor::all(
            GOLD.with_alpha((glow * std::f32::consts::PI).sin().max(0.)),
        ));
    }
    let def = run.mobility();
    if let Ok(mut node) = slot.single_mut() {
        let display = if def.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    let Some(def) = def else { return };
    // A new spell re-arms the icon fill ([`fill_icons`]).
    if let Ok((e, have)) = icon.single() {
        if have.is_none_or(|s| s.0 != def.spell) {
            commands
                .entity(e)
                .remove::<IconDone>()
                .insert(SpellIcon(def.spell));
        }
    }
    if let Ok(s) = sweep.single() {
        let f = (run.mobile.cd / def.cooldown.max(0.01)).clamp(0.0, 1.0);
        if let Some(m) = mats.get_mut(&s.0) {
            if m.sweep != f {
                m.sweep = f;
            }
        }
    }
}

/// Drive each ability icon's cooldown sweep from its remaining cooldown.
pub(super) fn update_cooldown_sweeps(
    run: Res<Run>,
    mut mats: ResMut<Assets<SweepUiMaterial>>,
    sweeps: Query<&AbilitySweep>,
) {
    let stats = run.stats();
    for s in &sweeps {
        let Some(o) = run.abilities.get(s.index) else {
            continue;
        };
        let total = Cast::for_owned(o, &stats, &run.bonuses).cooldown.max(0.01);
        let f = (o.cd / total).clamp(0.0, 1.0);
        if let Some(m) = mats.get_mut(&s.handle) {
            m.sweep = f;
        }
    }
}

/// Draw each [`UiArt`] region once its file can be read.
pub(super) fn fill_art(
    mut commands: Commands,
    mut regions: Query<(Entity, &mut ImageNode, &UiArt), Without<ArtDone>>,
    assets: Option<ResMut<benilla_assets::WorldAssets>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut assets) = assets else { return };
    for (e, mut img, art) in &mut regions {
        commands.entity(e).insert(ArtDone);
        let Some(h) = assets.sprite_texture(art.path, &mut images) else {
            warn!("survivors: no UI art {}", art.path);
            continue;
        };
        let [l, r, t, b] = art.coords;
        if let Some(size) = images.get(&h).map(Image::size_f32) {
            img.rect = Some(Rect::new(l * size.x, t * size.y, r * size.x, b * size.y));
        }
        img.image = h;
        img.color = art.tint;
    }
}

/// The reference lays its UI out on a screen 768 units tall at any resolution (`useUiScale` off).
pub(super) fn apply_ui_scale(
    touch: Res<super::touch::TouchUi>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut scale: ResMut<UiScale>,
    settings: Res<SurvivorsSettings>,
    phase: Res<State<Phase>>,
) {
    let Ok(window) = windows.single() else { return };
    let base = window.height() / 768.;
    let want = match *phase.get() {
        Phase::Playing | Phase::Portal if touch.mobile_layout() => {
            super::touch::hud_scale(window.size(), settings.hud_scale)
        }
        Phase::Playing => (base * settings.hud_scale).min(window.width() / 800.),
        Phase::Menu if touch.mobile_layout() => super::touch::menu_scale(window.size()),
        _ if touch.mobile_layout() => super::touch::modal_scale(window.size()),
        Phase::Menu => base.min(window.width() / 1100.),
        _ => base.min(window.width() / 1040.),
    };
    if want > 0.0 && (scale.0 - want).abs() > 1e-4 {
        scale.0 = want;
    }
}

pub(super) fn screen_layout(
    touch: Res<super::touch::TouchUi>,
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Res<UiScale>,
    mut parts: Query<(&ScreenPart, &mut Node, Option<&UiAction>)>,
    run: Option<Res<Run>>,
    mut fonts: Query<(&PhoneText, &mut TextFont)>,
) {
    let Ok(window) = windows.single() else { return };
    let phone = touch.mobile_layout();
    let size = window.size();
    let safe = super::touch::safe_area(size);
    let s = scale.0;
    for (part, mut node, action) in &mut parts {
        let mut next = node.clone();
        match part {
            ScreenPart::Hud => {
                next.left = if phone { px(safe.min.x / s) } else { Val::Auto };
                next.top = if phone { px(safe.min.y / s) } else { Val::Auto };
                next.width = if phone {
                    px(safe.width() / s)
                } else {
                    percent(100)
                };
                next.height = if phone {
                    px(safe.height() / s)
                } else {
                    percent(100)
                };
            }
            ScreenPart::Recommend => next.height = px(if phone { 40. } else { 36. }),
            ScreenPart::Pause | ScreenPart::Popup => {
                next.padding = if phone {
                    super::touch::safe_padding(size, s)
                } else {
                    default()
                };
            }
            ScreenPart::PauseContent => {
                next.row_gap = px(if phone { 4. / s } else { 8. });
            }
            ScreenPart::PauseButton => {
                let endless = run.as_deref().is_some_and(super::endgame::can_extract);
                if matches!(action, Some(UiAction::Extract)) {
                    next.display = if endless {
                        Display::Flex
                    } else {
                        Display::None
                    };
                }
                next.width = px(if phone {
                    (safe.width() * 0.40).clamp(194., 276.) / s
                } else {
                    240.
                });
                next.height = px(if phone {
                    ((safe.height() - 80.) / if endless { 7. } else { 6. }).clamp(28., 50.) / s
                } else {
                    46.
                });
                next.align_items = AlignItems::Center;
            }
        }
        node.set_if_neq(next);
    }
    for (size, mut font) in &mut fonts {
        let value = if phone { size.1 } else { size.0 };
        if font.font_size != value {
            font.font_size = value;
        }
    }
}

/// Between the hero's feet and the top of its plate's bar, in gx units.
const PLATE_FEET_GAP: f32 = 0.004;
/// A couple of screen pixels lower than the gap alone sets it.
const PLATE_NUDGE: f32 = 2.0;

/// The hero's nameplate under its feet, sized from the screen diagonal as [`crate::vplates`]
/// sizes a plate, outside the UI scale. The border's top half seats a name the hero has none of,
/// so the plate rises until its bar sits just under the feet.
#[allow(clippy::type_complexity)]
pub(super) fn hero_plate(
    prefs: Res<SurvivorsSettings>,
    run: Res<Run>,
    touch: Res<super::touch::TouchUi>,
    ui_scale: Res<UiScale>,
    hero: Query<&Transform, With<Hero>>,
    cams: Query<(&Camera, &Transform), With<WorldCamera>>,
    mut nodes: ParamSet<(
        Query<(&mut Node, &mut Visibility), With<HpFrame>>,
        Query<&mut Node, With<HpBar>>,
        Query<&mut Node, With<HpFill>>,
        Query<&mut Node, With<ShieldFill>>,
        Query<&mut Node, With<HpLevelSeat>>,
    )>,
    mut level: Query<(&mut Text, &mut TextFont), With<HpLevel>>,
) {
    use crate::vplates::{
        gx_px, plate_basis, text_px, BAR_H, BAR_OFF_X, BAR_OFF_Y, BAR_W, LEVEL_H, LEVEL_OFF_X,
        LEVEL_OFF_Y, PLATE_H, PLATE_W,
    };
    let seat = hero.single().ok().and_then(|h| {
        let (cam, tf) = cams.single().ok()?;
        let viewport = cam.logical_viewport_size()?;
        let feet = cam
            .world_to_viewport(&GlobalTransform::from(*tf), h.translation)
            .ok()?;
        Some((feet, viewport))
    });
    let mut frames = nodes.p0();
    let Ok((mut frame, mut vis)) = frames.single_mut() else {
        return;
    };
    let Some((feet, viewport)) = seat.filter(|_| prefs.show_hero_foot_bar) else {
        *vis = Visibility::Hidden;
        return;
    };
    *vis = Visibility::Inherited;
    let s = ui_scale.0;
    let feet = if touch.mobile_layout() {
        feet - super::touch::safe_area(viewport).min
    } else {
        feet
    };
    let basis = plate_basis(viewport);
    let gx = |v: f32| gx_px(v, basis) / s;
    let (pw, ph) = (gx(PLATE_W), gx(PLATE_H));
    let bar_top = ph - gx(BAR_OFF_Y) - gx(BAR_H);
    frame.width = Val::Px(pw);
    frame.height = Val::Px(ph);
    frame.left = Val::Px(feet.x / s - pw / 2.0);
    frame.top = Val::Px(feet.y / s + gx(PLATE_FEET_GAP) - bar_top + PLATE_NUDGE / s);
    if let Ok(mut bar) = nodes.p1().single_mut() {
        bar.left = Val::Px(gx(BAR_OFF_X));
        bar.top = Val::Px(bar_top);
        bar.width = Val::Px(gx(BAR_W));
        bar.height = Val::Px(gx(BAR_H));
    }
    let stats = run.stats();
    let hp = (run.hp / stats.max_hp).clamp(0.0, 1.0);
    let shield = if run.shield_t > 0.0 {
        (run.shield / stats.max_hp).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if let Ok(mut n) = nodes.p2().single_mut() {
        n.width = Val::Percent(hp * 100.0);
    }
    if let Ok(mut n) = nodes.p3().single_mut() {
        n.width = Val::Percent(shield * 100.0);
    }
    if let Ok(mut seat) = nodes.p4().single_mut() {
        seat.left = Val::Px(pw - gx(LEVEL_OFF_X));
        seat.top = Val::Px(ph - gx(LEVEL_OFF_Y));
    }
    if let Ok((mut text, mut font)) = level.single_mut() {
        let n = run.level.to_string();
        if text.0 != n {
            text.0 = n;
        }
        let size = text_px(LEVEL_H, basis) / s;
        if font.font_size != size {
            font.font_size = size;
        }
    }
}

// ── The build icons' `GameTooltip` ──────────────────────────────────────────────────────────────

/// `TOOLTIP_DEFAULT_BACKGROUND_COLOR`, the `GameTooltip` backdrop tint (`GameTooltip.lua`).
const TIP_FILL: Color = Color::srgb(0.09, 0.09, 0.19);
/// The grey a spell tooltip prints its rank in, right of the name.
const TIP_GREY: Color = Color::srgb(0.5, 0.5, 0.5);

/// One tooltip line: the left text, an optional right-aligned one, the colour and font size
/// (`GameTooltipHeaderText` 14, `GameTooltipText` 12).
struct TipLine {
    left: String,
    right: Option<(String, Color)>,
    color: Color,
    size: f32,
}

impl TipLine {
    fn new(left: impl Into<String>, color: Color) -> Self {
        Self {
            left: left.into(),
            right: None,
            color,
            size: 12.0,
        }
    }

    fn right(mut self, text: impl Into<String>, color: Color) -> Self {
        self.right = Some((text.into(), color));
        self
    }

    fn header(mut self) -> Self {
        self.size = 14.0;
        self
    }
}

/// The results screen's tiles and its line under the title.
#[allow(clippy::type_complexity)]
pub(super) fn refresh_results(
    lang: Res<Locale>,
    run: Res<Run>,
    selection: Res<Selection>,
    mut over_texts: ParamSet<(
        Query<(&OverStat, &mut Text)>,
        Query<&mut Text, With<OverLine>>,
    )>,
) {
    let secs = run.elapsed as u32;
    let stats_line = if run.won {
        lang.victory(selection.map_def())
    } else {
        lang.text(
            "The horde was too much this time.",
            "敌人如潮水般涌来，这一次你没能守住。",
        )
    };
    let values = [
        format!("{:02}:{:02}", secs / 60, secs % 60),
        run.level.to_string(),
        run.kills.to_string(),
        if lang.zh() && run.damage_done >= 1e4 {
            format!("{:.1}万", run.damage_done / 1e4)
        } else {
            compact(run.damage_done)
        },
        run.boss_kills.to_string(),
    ];
    for (stat, mut t) in &mut over_texts.p0() {
        if let Some(v) = values.get(stat.0) {
            if **t != *v {
                **t = v.clone();
            }
        }
    }
    if let Ok(mut t) = over_texts.p1().single_mut() {
        let stage = if run.journey.floor > 0 {
            format!("{} {}", lang.text("Floor", "无尽层数"), run.journey.floor)
        } else {
            stats_line.to_string()
        };
        let rewards = run.settlement.unwrap_or_default();
        let total = rewards.total();
        let converted = rewards.converted;
        let marks = run.journey.marks;
        let line = if lang.zh() {
            format!("{stage}  ·  远征币 +{total}（含金币折算 {converted}）  ·  印记 +{marks}")
        } else {
            format!(
                "{stage}  ·  +{total} expedition coins ({converted} from gold)  ·  +{marks} marks"
            )
        };
        if **t != line {
            **t = line;
        }
    }
}

/// 12.3k, 4.5M.
pub(super) fn compact(v: f64) -> String {
    if v >= 1e6 {
        format!("{:.1}M", v / 1e6)
    } else if v >= 1e4 {
        format!("{:.1}k", v / 1e3)
    } else {
        format!("{}", v.round() as u64)
    }
}

/// The tooltip displays a whole number when possible and one decimal otherwise.
fn num(v: f32) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{}", v.round() as i64)
    } else {
        format!("{v:.1}")
    }
}

fn pct(v: f32) -> String {
    format!("{}%", num(v * 100.0))
}

// Tooltips, cards and cooldown sweeps share combat's talent and relic modifiers.
type Cast = super::abilities::Params;

fn cast_at(def: &'static AbilityDef, level: u8, run: &Run) -> Cast {
    Cast::for_owned(
        &Owned {
            affixes: run.affixes(def.spell),
            def,
            level,
            cd: 0.,
        },
        &run.stats(),
        &run.bonuses,
    )
}

fn effect_text(effect: Effect) -> Option<String> {
    Some(match effect {
        Effect::None => return None,
        Effect::Slow(m, t) => format!("slowing them by {} for {} sec", pct(1.0 - m), num(t)),
        Effect::Root(t) => format!("freezing them in place for {} sec", num(t)),
        Effect::Stun(t) => format!("stunning them for {} sec", num(t)),
        Effect::Fear(t) => format!("sending them fleeing for {} sec", num(t)),
        Effect::Weaken(m, t) => format!(
            "cutting their damage by {} for {} sec",
            pct(1.0 - m),
            num(t)
        ),
        Effect::Drain(f) => format!("healing you for {} of the damage", pct(f)),
        Effect::Execute(f) => format!("killing them outright below {} health", pct(f)),
    })
}

/// What an ability does at these numbers, in the voice of a spell description.
pub(super) fn ability_name(
    def: &AbilityDef,
    spells: Option<&crate::ui_action::Spells>,
    lang: Locale,
) -> String {
    if lang.zh() {
        i18n::ability(def.key).into()
    } else {
        spell_name(spells, def.spell, def.key)
    }
}

pub(super) fn rank_name(
    def: &AbilityDef,
    level: u8,
    run: &Run,
    spells: Option<&crate::ui_action::Spells>,
    lang: Locale,
) -> String {
    if run.evolved_pain(def, level) {
        lang.text("Vampiric Touch · Twin DoTs", "吸血鬼之触 · 双 DoT 合体")
            .into()
    } else {
        ability_name(def, spells, lang)
    }
}

pub(super) fn body(def: &AbilityDef, c: &Cast, lang: Locale) -> String {
    if lang.zh() {
        zh_body(def, c)
    } else {
        ability_body(def, c)
    }
}

pub(super) fn starting_desc(def: &'static AbilityDef, run: &Run, lang: Locale) -> String {
    body(def, &cast_at(def, 1, run), lang)
}

fn ability_body(def: &AbilityDef, c: &Cast) -> String {
    let d = num(c.dmg);
    let burst = def.duration <= 0.0;
    let mut s = match def.kind {
        Kind::Bolt | Kind::Strike | Kind::Melee => {
            let toughest = matches!(def.key, "pyroblast" | "aimed_shot" | "exorcism" | "starfire");
            let melee = def.kind == Kind::Melee;
            let who = match (toughest, melee, c.count) {
                (true, _, 1) => "the toughest enemy in range".to_string(),
                (true, _, n) => format!("the {n} toughest enemies in range"),
                (false, true, 1) => "the closest enemy".into(),
                (false, true, n) => format!("the {n} closest enemies"),
                (false, false, 1) => "the nearest enemy".into(),
                (false, false, n) => format!("the {n} nearest enemies"),
            };
            let mut s = format!("{} {who} for {d} damage", if melee { "Strikes" } else { "Hits" });
            if c.radius > 0.0 && !melee {
                s += &format!(", and everything within {} yd of the hit", num(c.radius));
            }
            s
        }
        Kind::Nova => format!("Deals {d} damage to every enemy within {} yd of you", num(c.radius)),
        Kind::Cone => format!("Deals {d} damage to every enemy in a {} yd cone toward the closest", num(c.radius)),
        Kind::Ground | Kind::GroundSelf => {
            let at = if def.kind == Kind::GroundSelf { "around you" } else { "on the thickest pack" };
            if burst {
                format!("Strikes a {} yd area {at} for {d} damage", num(c.radius))
            } else {
                format!(
                    "Covers a {} yd area {at} for {} sec, dealing {d} damage every second",
                    num(c.radius),
                    num(c.duration)
                )
            }
        }
        Kind::Chain => format!(
            "Strikes the nearest enemy for {d} damage, then jumps to {} more within {} yd of each other, 15% weaker with every jump",
            c.count,
            num(c.radius)
        ),
        Kind::Dot => format!(
            "Afflicts {} enemies in range with {} damage every second for {} sec",
            c.count,
            num(c.dot),
            num(c.duration)
        ),
        Kind::Aura => format!(
            "Every {} sec, deals {d} damage to every enemy within {} yd of you",
            num(c.cooldown),
            num(c.radius)
        ),
        Kind::Orbit => format!(
            "Every {} sec, zaps {} within {} yd of you for {d} damage",
            num(c.cooldown),
            if c.count == 1 { "an enemy".to_string() } else { format!("{} enemies", c.count) },
            num(c.radius)
        ),
        Kind::Shield => format!("Absorbs the next {d} damage you take within {} sec", num(c.duration)),
        Kind::Immune => format!(
            "When an enemy closes in, makes you immune to all damage for {} sec",
            num(c.duration)
        ),
        Kind::Thorns => format!(
            "When enemies close in, deals {d} damage to every attacker for {} sec",
            num(c.duration)
        ),
        Kind::Heal => format!("Below 85% health, heals you for {d} over {} sec", num(c.duration)),
        Kind::Buff => match def.key {
            "adrenaline_rush" => format!(
                "Increases cooldown recovery speed by {} for {} sec",
                pct(def.damage),
                num(c.duration)
            ),
            "demonic_empowerment" => format!(
                "Increases your summons' damage by {} for {} sec",
                pct(def.damage),
                num(c.duration)
            ),
            _ => format!(
                "Increases all damage you deal by {} for {} sec",
                pct(def.damage),
                num(c.duration)
            ),
        },
        Kind::Totem if matches!(def.key,"magma_totem"|"fire_nova_totem") => format!(
            "Drops a totem for {} sec that burns every enemy within {} yd for {d} damage every 2 sec",
            num(c.duration),
            num(c.radius)
        ),
        Kind::Totem => format!(
            "Drops a totem for {} sec that hits the nearest enemy within {} yd for {d} damage every second",
            num(c.duration),
            num(def.range)
        ),
    };
    // Areas that tick carry no over-time part; a burst leaves a 5 second one.
    let ground = matches!(def.kind, Kind::Ground | Kind::GroundSelf);
    if c.dot > 0.0 && def.kind != Kind::Dot && (!ground || burst) {
        let secs = if ground { 5.0 } else { c.duration };
        s += &format!(
            ", then {} damage every second for {} sec",
            num(c.dot),
            num(secs)
        );
    }
    if let Some(e) = effect_text(def.effect) {
        s += ", ";
        s += &e;
    }
    s.push('.');
    s
}

/// What the next rank changes, at the current stats.
fn next_rank(def: &AbilityDef, now: &Cast, next: &Cast) -> String {
    let what = match def.kind {
        Kind::Shield => "absorbed",
        Kind::Heal => "healing",
        _ => "damage",
    };
    let mut gains = Vec::new();
    if next.dmg > 0.0 && def.kind != Kind::Dot && def.kind != Kind::Immune {
        gains.push(format!("{} {what}", num(next.dmg)));
    }
    if next.dot > 0.0 {
        gains.push(format!("{} damage per second", num(next.dot)));
    }
    if next.count != now.count
        && matches!(
            def.kind,
            Kind::Bolt | Kind::Strike | Kind::Melee | Kind::Dot | Kind::Chain | Kind::Orbit
        )
    {
        gains.push(match def.kind {
            Kind::Chain => format!("{} jumps", next.count),
            _ => format!("{} targets", next.count),
        });
    }
    if next.radius > 0.0 {
        gains.push(format!("{} yd", num(next.radius)));
    }
    if next.duration > 0.0 {
        gains.push(format!("{} sec", num(next.duration)));
    }
    gains.push(format!("{} sec cooldown", num(next.cooldown)));
    gains.join(", ")
}

fn ability_tip(
    o: &Owned,
    run: &Run,
    spells: Option<&crate::ui_action::Spells>,
    lang: Locale,
) -> Vec<TipLine> {
    let def = o.def;
    let now = cast_at(def, o.level, run);
    let stats = run.stats();
    let mut lines = vec![
        TipLine::new(rank_name(def, o.level, run, spells, lang), Color::WHITE)
            .header()
            .right(
                format!("{} {}", lang.text("Rank", "等级"), o.level),
                TIP_GREY,
            ),
    ];
    let range = match def.kind {
        Kind::Melee => Some(lang.text("Melee Range", "近战范围").to_string()),
        Kind::Bolt | Kind::Strike | Kind::Chain | Kind::Dot | Kind::Ground | Kind::Totem => Some(
            format!("{} {}", num(def.range), lang.text("yd range", "码射程")),
        ),
        _ => None,
    };
    let mut cast = TipLine::new(lang.text("Casts itself", "自动施放"), Color::WHITE);
    if let Some(range) = range {
        cast = cast.right(range, Color::WHITE);
    }
    lines.push(cast);
    lines.push(
        TipLine::new(lang.text("Instant", "瞬发"), Color::WHITE).right(
            format!(
                "{} {}",
                num(now.cooldown),
                lang.text("sec cooldown", "秒冷却")
            ),
            Color::WHITE,
        ),
    );
    lines.push(TipLine::new(body(def, &now, lang), GOLD));
    if now.dot > 0. {
        lines.push(TipLine::new(
            lang.text(
                "On death, stacks on the nearest foe within 7.5 yd (up to 8×).",
                "死亡时传给 7.5 码内最近的敌人，同法术叠加，最多 8 倍。",
            ),
            DIM,
        ));
    }
    if run.evolved_pain(def, data::MAX_ABILITY_LEVEL) {
        let hint = if run.evolved_pain(def, o.level) {
            let n = num(now.dot * super::styles::TOUCH_POWER);
            if lang.zh() {
                format!(
                    "触每跳另造成 {n} 点伤害并吸血 6%。痛、触暴击各召唤一个幻灵，爆炸范围 4.5 码。"
                )
            } else {
                format!("Touch adds {n} per tick and drains 6%. Either crit summons a shade with a 4.5 yd blast.")
            }
        } else {
            lang.text(
                "At max rank Pain gains Vampiric Touch in the same slot.",
                "满级进化为吸血鬼之触，痛与触共用一格。",
            )
            .into()
        };
        lines.push(TipLine::new(hint, rgb(0xCE98FF)));
    }
    let support = matches!(
        def.kind,
        Kind::Shield | Kind::Immune | Kind::Heal | Kind::Thorns | Kind::Buff
    );
    let pain = def.spell == super::styles::PAIN && stats.combat.pain_crit;
    let periodic = matches!(def.kind, Kind::Dot)
        || (matches!(def.kind, Kind::Ground | Kind::GroundSelf) && def.duration > 0.);
    if o.affixes.crit > 0 || !support && (!periodic || pain || stats.combat.periodic_crit) {
        let chance = stats.crit
            + Affixes::percent(o.affixes.crit)
            + if pain
                && run.primary() == super::talents::Spec::Shadow
                && run.bonuses.talents.empowered_shades()
            {
                0.15
            } else {
                0.
            };
        let multiplier = if pain || support {
            1.35
        } else if periodic {
            1.5
        } else {
            stats.combat.critical(chance)
        };
        lines.push(TipLine::new(
            format!(
                "{} {}  ×{:.2}",
                lang.text("Critical strike", "暴击"),
                pct(chance.min(1.)),
                multiplier
            ),
            DIM,
        ));
    }
    for (stat, value) in o.affixes.entries() {
        let (label, color) = super::cards::badge(stat, value, lang);
        lines.push(TipLine::new(label, color));
    }
    if o.level < u8::MAX {
        let next = cast_at(def, o.level + 1, run);
        lines.push(TipLine::new(
            lang.text("Next rank:", "下一级"),
            Color::WHITE,
        ));
        lines.push(TipLine::new(
            if lang.zh() {
                zh_body(def, &next)
            } else {
                next_rank(def, &now, &next)
            },
            GOLD,
        ));
    }
    lines
}

/// What a passive's bonus `v` does, in the voice of a buff.
/// A stat's short name, for the card's before » after line.
fn stat_label(stat: Stat) -> &'static str {
    match stat {
        Stat::Might => "All damage",
        Stat::MaxHp => "Maximum health",
        Stat::Speed => "Movement speed",
        Stat::Regen => "Health per second",
        Stat::Haste => "Recharge speed",
        Stat::Area => "Area size",
        Stat::Magnet => "Pickup range",
        Stat::Growth => "Experience gained",
        Stat::Armor => "Damage blocked per hit",
        Stat::Crit => "Critical strike chance",
    }
}

pub(super) fn passive_text(stat: Stat, v: f32, lang: Locale) -> String {
    if lang.zh() {
        return format!("{} +{}。", zh_stat(stat), stat_value(stat, v));
    }
    match stat {
        Stat::Might => format!("Increases all damage you deal by {}.", pct(v)),
        Stat::MaxHp => format!("Increases your maximum health by {}.", pct(v)),
        Stat::Speed => format!("Increases your movement speed by {}.", pct(v)),
        Stat::Regen => format!("Restores {} health every second.", num(v)),
        Stat::Haste => format!("Your abilities recharge {} faster.", pct(v)),
        Stat::Area => format!("Increases the size of your areas of effect by {}.", pct(v)),
        Stat::Magnet => format!("Increases your pickup range by {}.", pct(v)),
        Stat::Growth => format!("Increases the experience you gain by {}.", pct(v)),
        Stat::Armor => format!("Reduces the damage of every hit you take by {}.", num(v)),
        Stat::Crit => format!(
            "Increases critical chance by {}. Excess increases critical damage.",
            pct(v)
        ),
    }
}

/// The hero's total for the stat a passive raises, every source counted.
fn stat_total(stat: Stat, s: &Stats) -> String {
    match stat {
        Stat::Might => format!("Damage dealt: {}", pct(s.might)),
        Stat::MaxHp => format!("Maximum health: {}", num(s.max_hp)),
        Stat::Speed => format!("Movement speed: {} yd per second", num(s.speed)),
        Stat::Regen => format!("Health restored: {} per second", num(s.regen)),
        Stat::Haste => format!("Haste: {}", pct(s.haste)),
        Stat::Area => format!("Area of effect: {}", pct(s.area)),
        Stat::Magnet => format!("Pickup range: {} yd", num(s.magnet)),
        Stat::Growth => format!("Experience gained: {}", pct(s.growth)),
        Stat::Armor => format!("Damage blocked per hit: {}", num(s.armor)),
        Stat::Crit => format!(
            "Critical strike: {} ×{:.2}",
            pct(s.crit.min(1.)),
            s.combat.critical(s.crit)
        ),
    }
}

fn passive_tip(p: &PassiveDef, level: u8, extra: f32, stats: &Stats, lang: Locale) -> Vec<TipLine> {
    let mut lines = vec![
        TipLine::new(lang.text(p.name, i18n::passive(p.key)), Color::WHITE)
            .header()
            .right(format!("{} {level}", lang.text("Rank", "等级")), TIP_GREY),
        TipLine::new(
            passive_text(p.stat, p.per_level * (f32::from(level) + extra), lang),
            GOLD,
        ),
        TipLine::new(
            if lang.zh() {
                format!("当前{}：{}", zh_stat(p.stat), stat_at(p.stat, stats))
            } else {
                stat_total(p.stat, stats)
            },
            Color::WHITE,
        ),
    ];
    if level < u8::MAX {
        lines.push(TipLine::new(
            lang.text("Next rank:", "下一级"),
            Color::WHITE,
        ));
        lines.push(TipLine::new(
            passive_text(p.stat, p.per_level * (f32::from(level + 1) + extra), lang),
            GOLD,
        ));
    }
    lines
}

/// The `GameTooltip` frame: `UI-Tooltip-Background` tiled under `UI-Tooltip-Border`, 16-unit edges
/// and 5-unit insets, its lines 10 units in. Returns the frame and its line column.
fn spawn_tooltip(
    commands: &mut Commands,
    assets: &mut benilla_assets::WorldAssets,
    images: &mut Assets<Image>,
    ui_scale: f32,
) -> (Entity, Entity) {
    use crate::glue::backdrop::{backdrop_border, backdrop_edges, tiled_bg_node};
    let bg = assets.sprite_texture("Interface\\Tooltips\\UI-Tooltip-Background", images);
    let edges = backdrop_edges(assets, "Interface\\Tooltips\\UI-Tooltip-Border", images);
    let mut body = Entity::PLACEHOLDER;
    let mut root = commands.spawn((
        GameTooltip,
        Node {
            position_type: PositionType::Absolute,
            max_width: Val::Px(300.0),
            ..default()
        },
        GlobalZIndex(1000),
        Visibility::Hidden,
        bevy::ui::FocusPolicy::Pass,
    ));
    if bg.is_none() || edges.is_none() {
        root.insert(BackgroundColor(TIP_FILL.with_alpha(0.95)));
    }
    root.with_children(|t| {
        if let Some(bg) = bg {
            t.spawn((
                tiled_bg_node(bg, 16.0, ui_scale, TIP_FILL),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(5.0),
                    right: Val::Px(5.0),
                    top: Val::Px(5.0),
                    bottom: Val::Px(5.0),
                    ..default()
                },
            ));
        }
        if let Some(edges) = &edges {
            backdrop_border(t, edges, 16.0, Color::WHITE);
        }
        body = t
            .spawn((
                TipBody,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    padding: UiRect::all(Val::Px(10.0)),
                    ..default()
                },
            ))
            .id();
    });
    (root.id(), body)
}

/// Prefer the space below the build bar, but open above the bottom mobility
/// slot. All dimensions are in the same scaled UI units as the frame offsets.
fn tooltip_origin(canvas: Vec2, icon: Rect, size: Vec2) -> Vec2 {
    let gap = 4.;
    let below = icon.max.y + gap;
    let top = if below + size.y <= canvas.y {
        below
    } else {
        icon.min.y - gap - size.y
    };
    Vec2::new(icon.min.x, top)
        .min(canvas - size)
        .max(Vec2::ZERO)
}

/// Hovering a build icon raises its `GameTooltip` with the current rank,
/// stats, and what the next rank brings.
#[allow(clippy::too_many_arguments)]
pub(super) fn icon_tooltip(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    spells: Option<Res<crate::ui_action::Spells>>,
    font: Res<HudFont>,
    lang: Res<Locale>,
    settings: Res<SurvivorsSettings>,
    ui_scale: Res<UiScale>,
    mut assets: Option<ResMut<benilla_assets::WorldAssets>>,
    mut images: ResMut<Assets<Image>>,
    slots: Query<(
        &Interaction,
        &TipFor,
        &ComputedNode,
        &bevy::ui::UiGlobalTransform,
    )>,
    mut frames: Query<
        (
            &mut Node,
            &mut Visibility,
            &ComputedNode,
            &bevy::ui::ComputedUiRenderTargetInfo,
        ),
        With<GameTooltip>,
    >,
    mut built: Local<Option<(Entity, Entity)>>,
    mut shown: Local<Option<(TipFor, u32)>>,
    help: Res<super::mobility::Help>,
) {
    let Some((frame, body)) = *built else {
        if let Some(assets) = assets.as_deref_mut() {
            *built = Some(spawn_tooltip(
                &mut commands,
                assets,
                &mut images,
                ui_scale.0,
            ));
        }
        return;
    };
    let Ok((mut node, mut vis, tip_size, target)) = frames.get_mut(frame) else {
        return;
    };
    let hovered = slots
        .iter()
        .find(|(i, ..)| **i != Interaction::None)
        .or_else(|| {
            if help.0 > run.elapsed {
                slots.iter().find(|(_, t, ..)| **t == TipFor::Mobility)
            } else {
                None
            }
        })
        .filter(|_| *phase.get() == Phase::Playing && !run.picking_loot());
    let Some((_, &tip, computed, at)) = hovered else {
        if *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
        *shown = None;
        return;
    };
    let inv = computed.inverse_scale_factor;
    let pos = tooltip_origin(
        target.physical_size().as_vec2() * inv,
        Rect::from_center_size(at.translation * inv, computed.size() * inv),
        tip_size.size() * inv,
    );
    let (left, top) = (Val::Px(pos.x), Val::Px(pos.y));
    if node.left != left || node.top != top {
        node.left = left;
        node.top = top;
    }
    if *shown == Some((tip, run.version)) && !lang.is_changed() && !settings.is_changed() {
        if *vis != Visibility::Inherited {
            *vis = Visibility::Inherited;
        }
        return;
    }
    let stats = run.stats();
    let lines = match tip {
        TipFor::Ability(i) => run.abilities.get(i).map(|o| {
            let mut tip = ability_tip(o, &run, spells.as_deref(), *lang);
            if let Some(label) = run.bonuses.gear.tooltip(o.def, *lang) {
                tip.push(TipLine::new(label, Color::srgb(1., 0.55, 0.12)));
            }
            tip
        }),
        TipFor::Passive(i) => run
            .passives
            .get(i)
            .map(|&(p, level)| passive_tip(p, level, run.bonuses.extra(p.key), &stats, *lang)),
        TipFor::Relic(i) => run.bonuses.gear.relic_list().get(i).copied().map(|r| {
            let col = if r.skill().is_some() {
                super::cards::LEGENDARY
            } else {
                match r.slot() {
                    super::gear::RelicSlot::Amulet => super::cards::EPIC,
                    super::gear::RelicSlot::Ring => super::cards::RARE,
                    super::gear::RelicSlot::Trinket => super::cards::UNCOMMON,
                }
            };
            let rank = run.bonuses.gear.relic_rank(r);
            let total_factor = run.bonuses.gear.relic_factor(r);
            let mut out = vec![
                TipLine::new(r.name(*lang), col)
                    .header()
                    .right(format!("{} {rank}", lang.text("Lv", "等级")), TIP_GREY),
                TipLine::new(r.slot_name(*lang), TIP_GREY),
            ];
            for line in r.scaled_effect(total_factor, *lang).lines() {
                out.push(TipLine::new(line, Color::srgb(0.25, 1.0, 0.42)));
            }
            out
        }),
        TipFor::Micro(action) => Some(vec![TipLine::new(
            action.label(*lang, settings.sound_enabled),
            GOLD,
        )
        .header()]),
        TipFor::Mobility => run.mobility().map(|m| {
            vec![
                TipLine::new(
                    if lang.zh() {
                        i18n::mobility(m.name).0.into()
                    } else {
                        spell_name(spells.as_deref(), m.spell, m.name)
                    },
                    Color::WHITE,
                )
                .header(),
                TipLine::new(
                    lang.text("Automatic when threatened", "遇险自动触发"),
                    Color::WHITE,
                )
                .right(
                    format!(
                        "{} {}",
                        num(m.cooldown),
                        lang.text("sec cooldown", "秒冷却")
                    ),
                    Color::WHITE,
                ),
                TipLine::new(lang.text(m.desc, i18n::mobility(m.name).1), GOLD),
            ]
        }),
    };
    let Some(mut lines) = lines else { return };
    if !settings.detailed_tooltips {
        lines.truncate(2);
    }
    *shown = Some((tip, run.version));
    // Shown from the next frame, once the new lines have laid out.
    *vis = Visibility::Hidden;
    let f = font.get(*lang);
    commands.entity(body).despawn_related::<Children>();
    commands.entity(body).with_children(|b| {
        for line in lines {
            let face = |s: String, size: f32, color: Color| {
                (
                    Text::new(s),
                    TextFont {
                        font: f.clone(),
                        font_size: size,
                        ..default()
                    },
                    TextColor(color),
                    TextShadow {
                        offset: Vec2::splat(1.0),
                        color: Color::BLACK,
                    },
                )
            };
            b.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                column_gap: Val::Px(16.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn(face(line.left, line.size, line.color));
                if let Some((text, color)) = line.right {
                    row.spawn((
                        face(text, line.size, color),
                        TextLayout::new(Justify::Right, LineBreak::NoWrap),
                    ));
                }
            });
        }
    });
}

#[allow(clippy::type_complexity)]
pub(super) fn show_panels(
    phase: Res<State<Phase>>,
    focus: Res<super::settings::UiFocus>,
    mut roots: ParamSet<(
        Query<(&mut Visibility, &mut Node), With<MenuRoot>>,
        Query<(&mut Visibility, &mut Node), With<HudRoot>>,
        Query<(&mut Visibility, &mut Node), With<LevelUpRoot>>,
        Query<(&mut Visibility, &mut Node), With<PauseRoot>>,
        Query<(&mut Visibility, &mut Node), With<OverRoot>>,
    )>,
) {
    let p = *phase.get();
    // A hidden panel leaves the layout too: a merely invisible button still takes clicks.
    let set = |(mut v, mut node): (Mut<Visibility>, Mut<Node>), on: bool| {
        let want = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *v != want {
            *v = want;
        }
        let display = if on { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    };
    for root in &mut roots.p0() {
        set(root, p == Phase::Menu);
    }
    for root in &mut roots.p1() {
        set(root, p != Phase::Menu && p != Phase::GameOver);
    }
    for root in &mut roots.p2() {
        set(root, p == Phase::LevelUp);
    }
    for root in &mut roots.p3() {
        set(root, p == Phase::Paused && !focus.modal);
    }
    for root in &mut roots.p4() {
        set(root, p == Phase::GameOver);
    }
}
fn zh_body(def: &AbilityDef, c: &Cast) -> String {
    let d = num(c.dmg);
    let r = num(c.radius);
    let t = num(c.duration);
    let n = c.count;
    let cd = num(c.cooldown);
    let mut s = match def.kind {
        Kind::Bolt | Kind::Strike | Kind::Melee => {
            let target = if matches!(
                def.key,
                "pyroblast" | "aimed_shot" | "exorcism" | "starfire"
            ) {
                "生命值最高"
            } else {
                "距离最近"
            };
            let mut hits = format!("攻击{target}的 {n} 个敌人，造成 {d} 点伤害");
            if c.radius > 0.0 && def.kind != Kind::Melee {
                hits += &format!("，并溅射至 {r} 码内的敌人");
            }
            hits
        }
        Kind::Nova => format!("对周围 {r} 码内的敌人造成 {d} 点伤害"),
        Kind::Cone => format!("朝最近的敌人施放锥形攻击，对 {r} 码内的目标造成 {d} 点伤害"),
        Kind::Ground | Kind::GroundSelf => {
            let at = if def.kind == Kind::GroundSelf {
                "自身周围"
            } else {
                "敌人最密集处"
            };
            if def.duration <= 0.0 {
                format!("对{at} {r} 码内的敌人造成 {d} 点伤害")
            } else {
                format!("在{at}制造半径 {r} 码的区域，每秒造成 {d} 点伤害，持续 {t} 秒")
            }
        }
        Kind::Chain => {
            format!("对最近的敌人造成 {d} 点伤害，在 {r} 码内额外跳跃 {n} 次，每次伤害降低 15%")
        }
        Kind::Dot => format!("使 {n} 个目标每秒受到 {} 点伤害，持续 {t} 秒", num(c.dot)),
        Kind::Aura => format!("每 {cd} 秒对周围 {r} 码内的敌人造成 {d} 点伤害"),
        Kind::Orbit => format!("每 {cd} 秒击中周围 {r} 码内的 {n} 个敌人，造成 {d} 点伤害"),
        Kind::Shield => format!("获得可吸收 {d} 点伤害的护盾，持续 {t} 秒"),
        Kind::Immune => format!("敌人靠近时，免疫所有伤害，持续 {t} 秒"),
        Kind::Thorns => format!("敌人靠近时，反弹 {d} 点伤害给每个攻击者，持续 {t} 秒"),
        Kind::Heal => format!("生命低于 85% 时，在 {t} 秒内恢复 {d} 点生命值"),
        Kind::Buff => match def.key {
            "adrenaline_rush" => format!("你的冷却恢复速度提高 {}，持续 {t} 秒", pct(def.damage)),
            "demonic_empowerment" => format!("你的恶魔与召唤物伤害提高 {}，持续 {t} 秒", pct(def.damage)),
            _ => format!("使你的所有伤害提高 {}，持续 {t} 秒", pct(def.damage)),
        },
        Kind::Totem if matches!(def.key, "magma_totem" | "fire_nova_totem") => {
            format!("召唤图腾，持续 {t} 秒，每 2 秒对周围 {r} 码内的敌人造成 {d} 点伤害")
        }
        Kind::Totem => format!(
            "召唤图腾，持续 {t} 秒，每秒对 {} 码内最近的敌人造成 {d} 点伤害",
            num(def.range)
        ),
    };
    let ground = matches!(def.kind, Kind::Ground | Kind::GroundSelf);
    if c.dot > 0.0 && def.kind != Kind::Dot && (!ground || def.duration <= 0.0) {
        s += &format!(
            "，随后每秒造成 {} 点伤害，持续 {} 秒",
            num(c.dot),
            num(if ground { 5.0 } else { c.duration })
        );
    }
    s += &match def.effect {
        Effect::None => String::new(),
        Effect::Slow(m, t) => format!("，使其减速 {}，持续 {} 秒", pct(1.0 - m), num(t)),
        Effect::Root(t) => format!("，使其定身 {} 秒", num(t)),
        Effect::Stun(t) => format!("，使其昏迷 {} 秒", num(t)),
        Effect::Fear(t) => format!("，使其恐惧逃跑 {} 秒", num(t)),
        Effect::Weaken(m, t) => {
            format!("，使其虚弱，伤害降低 {}，持续 {} 秒", pct(1.0 - m), num(t))
        }
        Effect::Drain(f) => format!("，吸取相当于伤害 {} 的生命值", pct(f)),
        Effect::Execute(f) => format!("，斩杀生命值低于 {} 的非首领敌人", pct(f)),
    };
    s.push('。');
    s
}

fn zh_stat(stat: Stat) -> &'static str {
    match stat {
        Stat::Might => "所有伤害",
        Stat::MaxHp => "最大生命值",
        Stat::Speed => "移动速度",
        Stat::Regen => "每秒恢复生命值",
        Stat::Haste => "急速",
        Stat::Area => "作用范围",
        Stat::Magnet => "拾取范围",
        Stat::Growth => "经验获取",
        Stat::Armor => "每次受击减伤",
        Stat::Crit => "暴击几率",
    }
}
fn stat_value(stat: Stat, v: f32) -> String {
    if matches!(stat, Stat::Armor | Stat::Regen) {
        num(v)
    } else {
        pct(v)
    }
}

fn stat_at(stat: Stat, s: &Stats) -> String {
    match stat {
        Stat::Might => pct(s.might),
        Stat::MaxHp => num(s.max_hp),
        Stat::Speed => format!("{} 码/秒", num(s.speed)),
        Stat::Regen => num(s.regen),
        Stat::Haste => pct(s.haste),
        Stat::Area => pct(s.area),
        Stat::Magnet => format!("{} 码", num(s.magnet)),
        Stat::Growth => pct(s.growth),
        Stat::Armor => num(s.armor),
        Stat::Crit => format!("{} ×{:.2}", pct(s.crit.min(1.)), s.combat.critical(s.crit)),
    }
}

#[cfg(test)]
mod tooltip_tests {
    use super::*;

    #[test]
    fn compact_hud_keeps_build_and_mobility_tooltips_on_screen() {
        for scale in [0.7, 1., 1.4] {
            let canvas = Vec2::new(640., 400.) / (400. / 768. * scale);
            let size = Vec2::new(300., 180.);
            let top = Rect::from_center_size(Vec2::splat(32.), Vec2::splat(40.));
            let bottom = Rect::from_center_size(canvas - Vec2::splat(42.), Vec2::splat(40.));
            let under = tooltip_origin(canvas, top, size);
            let above = tooltip_origin(canvas, bottom, size);
            assert!(under.y > top.max.y);
            assert!(above.y + size.y < bottom.min.y);
            for pos in [under, above] {
                assert!(pos.cmpge(Vec2::ZERO).all());
                assert!((pos + size).cmple(canvas).all());
            }
        }
    }
}
