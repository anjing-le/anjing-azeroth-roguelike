//! The level-up picker, as a survivors game deals it: three tall cards that flip up out of the
//! deck one after another, tilt toward the cursor, lift under it and burst on the pick. Each card
//! displays the rolled gain for this pick in the original five quality colours.

use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

use super::data::{self, Kind};
use super::fill::FillMaterial;
use super::hud::{self, HudFont, Offer, SpellIcon};
use super::i18n::Locale;
use super::{Phase, Rng, Run};

/// WoW's item-quality colours (`ITEM_QUALITY_COLORS`).
pub(super) const COMMON: Color = Color::srgb(1.0, 1.0, 1.0);
pub(super) const UNCOMMON: Color = Color::srgb(0.118, 1.0, 0.0);
pub(super) const RARE: Color = Color::srgb(0.0, 0.439, 0.867);
pub(super) const EPIC: Color = Color::srgb(0.639, 0.208, 0.933);
pub(super) const LEGENDARY: Color = Color::srgb(1.0, 0.502, 0.0);

pub(super) const CARD_W: f32 = 236.0;
pub(super) const PHONE_CARD_W: f32 = 300.;
pub(super) const CARD_GAP: f32 = 22.;
const CARD_H: f32 = 330.0;
/// Seconds between one card landing and the next.
const DEAL_STAGGER: f32 = 0.09;
const DEAL_SECS: f32 = 0.38;

pub(super) use super::draft::Rarity;

pub(super) fn badge(stat: super::draft::Stat, n: u16, lang: Locale) -> (String, Color) {
    use super::draft::Stat::*;
    let text = match stat {
        Power => format!("+{n}% {}", lang.text("Damage", "伤害")),
        Targets => format!("+{n} {}", lang.text("Target", "目标")),
        Haste => format!("-{n}% {}", lang.text("Cooldown", "冷却时间")),
        Area => format!("+{n}% {}", lang.text("Area", "范围")),
        Crit => format!("+{n}% {}", lang.text("Crit Chance", "暴击几率")),
    };
    (text, Color::srgb(0.18, 1.0, 0.36))
}

impl Rarity {
    pub(super) fn color(self) -> Color {
        match self {
            Self::Common => COMMON,
            Self::Uncommon => UNCOMMON,
            Self::Rare => RARE,
            Self::Epic => EPIC,
            Self::Legendary => LEGENDARY,
        }
    }

    pub(super) fn label(self, lang: Locale) -> &'static str {
        match self {
            Self::Common => lang.text("Common", "普通"),
            Self::Uncommon => lang.text("Uncommon", "优秀"),
            Self::Rare => lang.text("Rare", "精良"),
            Self::Epic => lang.text("Epic", "史诗"),
            Self::Legendary => lang.text("Legendary", "传说"),
        }
    }
}

/// A spell's rough damage per second at rank 1 against a crowd: per-cast damage times the
/// enemies it can reach, over its cooldown. Only for ranking a class's own spells against each
/// other; the defensive kinds have none and sit in the middle.
fn power(def: &data::AbilityDef) -> Option<f32> {
    let area = |r: f32| 1.0 + r * 0.6;
    let reach = match def.kind {
        Kind::Bolt | Kind::Strike => def.count as f32 + def.radius * 0.4,
        Kind::Melee | Kind::Orbit => def.count as f32,
        Kind::Nova | Kind::Cone | Kind::Ground | Kind::GroundSelf | Kind::Aura => area(def.radius),
        Kind::Chain => def.count as f32 + 1.0,
        Kind::Dot => def.count as f32,
        _ => return None,
    };
    let per = if def.damage > 0.0 {
        def.damage
    } else {
        def.dot * def.duration.max(1.0)
    };
    let ticks = if matches!(def.kind, Kind::Ground | Kind::GroundSelf) && def.duration > 0.0 {
        def.duration
    } else {
        1.0
    };
    Some(per * ticks * reach / def.cooldown.max(0.2))
}

/// Where a new spell stands among its class's: the strongest third Epic, the weakest third
/// Uncommon, the rest (and the defensive spells) Rare.
pub(super) fn spell_tier(def: &data::AbilityDef, run: &Run) -> Rarity {
    let Some(mine) = power(def) else {
        return Rarity::Rare;
    };
    let mut all: Vec<f32> = run
        .class
        .pool
        .iter()
        .filter_map(|k| power(data::ability(k)))
        .collect();
    all.sort_by(f32::total_cmp);
    let rank = all.iter().filter(|&&p| p < mine).count() as f32 / all.len().max(1) as f32;
    if rank >= 0.66 {
        Rarity::Epic
    } else if rank < 0.33 {
        Rarity::Uncommon
    } else {
        Rarity::Rare
    }
}

/// One card's motion: dealt in, tilted to the cursor, lifted under it, burst on the pick.
#[derive(Component)]
pub(super) struct Card {
    index: usize,
    /// Seconds since this card's deal began; negative while it waits its turn.
    t: f32,
    hover: f32,
    tilt: Vec2,
    picked: Option<f32>,
    rarity: Rarity,
}

/// The shine that sweeps across a card as it lands.
#[derive(Component)]
pub(super) struct CardShine(usize);

/// The radiant burst behind the row, turning slowly.
#[derive(Component)]
pub(super) struct Rays;

/// The pending pick: the card bursts, then the choice applies.
#[derive(Resource, Default)]
pub(super) struct PendingPick(Option<(usize, f32)>);

const PICK_SECS: f32 = 0.28;

/// The cards, rebuilt for each offer.
pub(super) fn deal_cards(
    mut commands: Commands,
    offer: Res<Offer>,
    run: Res<Run>,
    spells: Option<Res<crate::ui_action::Spells>>,
    font: Res<HudFont>,
    lang: Res<Locale>,
    rows: Query<Entity, With<hud::OfferRow>>,
    touch: Res<super::touch::TouchUi>,
    mut fills: ResMut<Assets<FillMaterial>>,
) {
    if !offer.is_changed() && !lang.is_changed() && !touch.is_changed() {
        return;
    }
    let Ok(row) = rows.single() else { return };
    let phone = touch.mobile_layout();
    let width = if phone { PHONE_CARD_W } else { CARD_W };
    let icon = if phone { 60. } else { 74. };
    commands.entity(row).despawn_related::<Children>();
    let f = font.get(*lang);
    commands.entity(row).with_children(|row| {
        for (i, &choice) in offer.choices().iter().enumerate() {
            let rarity = offer.grade(i);
            let roll = offer.rolled(i);
            let card = hud::describe_card(choice, roll, &run, spells.as_deref(), *lang);
            let rc = rarity.color();
            row.spawn((
                Card {
                    index: i,
                    t: -(i as f32) * DEAL_STAGGER,
                    hover: 0.0,
                    tilt: Vec2::ZERO,
                    picked: None,
                    rarity,
                },
                Button,
                super::skin::Skin::Tooltip,
                Interaction::default(),
                RelativeCursorPosition::default(),
                Node {
                    width: Val::Px(width),
                    flex_shrink: 0.,
                    height: Val::Px(CARD_H),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: if phone {
                        UiRect::all(px(12.))
                    } else {
                        UiRect::new(px(16.), px(16.), px(18.), px(14.))
                    },
                    row_gap: px(if phone { 4. } else { 6. }),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                BorderColor::all(rc),
                BorderGradient::from(LinearGradient::to_right(vec![
                    ColorStop::percent(rc, 0.),
                    ColorStop::percent(rc.mix(&hud::GOLD_TONE, 0.3), 32.),
                    ColorStop::percent(rc.mix(&Color::WHITE, 0.78), 49.),
                    ColorStop::percent(rc, 66.),
                    ColorStop::percent(rc.mix(&Color::BLACK, 0.38), 100.),
                ])),
                BoxShadow::new(
                    rc.with_alpha(0.0),
                    Val::Px(0.0),
                    Val::Px(0.0),
                    Val::Px(0.0),
                    Val::Px(26.0),
                ),
                UiTransform {
                    translation: Val2::px(0.0, 260.0),
                    scale: Vec2::splat(0.6),
                    rotation: Rot2::degrees(-14.0),
                },
                Visibility::Hidden,
            ))
            .with_children(|c| {
                // A dark face lit from the top in the rarity's colour, inside the border.
                let inner_h = CARD_H - 4.0;
                c.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(0.0),
                        right: Val::Px(0.0),
                        top: Val::Px(0.0),
                        bottom: Val::Px(0.0),
                        ..default()
                    },
                    ZIndex(-2),
                    MaterialNode(
                        fills.add(
                            FillMaterial::vertical(
                                rc.mix(&Color::BLACK, 0.55).with_alpha(0.77),
                                Color::srgba(0.05, 0.04, 0.035, 0.78),
                                0.42,
                                Color::srgba(0.02, 0.015, 0.01, 0.78),
                                8.0 / inner_h,
                            )
                            .with_glow(
                                rc.with_alpha(0.45),
                                Vec2::new(0.5, 60.0 / inner_h),
                                Vec2::new((width - 4.0) / 2.0 / inner_h, 90.0 / inner_h),
                            ),
                        ),
                    ),
                    bevy::ui::FocusPolicy::Pass,
                ));
                // Top row: circular key badge on left, crisp NEW / Lv N badge on right (1:1 Azeroth Survivors).
                c.spawn(Node {
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|top| {
                    top.spawn((
                        Node {
                            width: px(if phone { 26. } else { 22. }),
                            height: px(if phone { 26. } else { 22. }),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border: UiRect::all(px(1.)),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.08, 0.08, 0.09, 0.85)),
                        BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.25)),
                    ))
                    .with_child(hud::text_bundle(
                        f,
                        format!("{}", i + 1),
                        if phone { 16. } else { 13. },
                        Color::srgb(0.82, 0.82, 0.82),
                    ));
                    let (bg, fg, bd) = if card.corner_new {
                        (
                            if rarity == Rarity::Uncommon {
                                rc
                            } else {
                                Color::srgb(0.95, 0.95, 0.95)
                            },
                            Color::srgb(0.05, 0.05, 0.05),
                            rc.with_alpha(0.8),
                        )
                    } else {
                        (rc.with_alpha(0.22), rc.mix(&Color::WHITE, 0.3), rc.with_alpha(0.7))
                    };
                    top.spawn((
                        Node {
                            padding: UiRect::axes(px(7.), px(2.)),
                            border: UiRect::all(px(1.)),
                            border_radius: BorderRadius::all(px(3.)),
                            ..default()
                        },
                        BackgroundColor(bg),
                        BorderColor::all(bd),
                    ))
                    .with_child(hud::text_bundle(
                        f,
                        card.corner.clone(),
                        if phone { 15. } else { 12. },
                        fg,
                    ));
                });
                // The icon in a gold-rimmed socket.
                c.spawn((
                    Node {
                        width: px(icon),
                        height: px(icon),
                        margin: UiRect::vertical(Val::Px(6.0)),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BorderColor::all(rc.mix(&hud::GOLD_TONE, 0.4)),
                    BoxShadow::new(
                        rc.with_alpha(0.55),
                        Val::Px(0.0),
                        Val::Px(0.0),
                        Val::Px(2.0),
                        Val::Px(14.0),
                    ),
                ))
                .with_children(|s| {
                    let inner = (
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        ImageNode {
                            color: Color::srgba(0.0, 0.0, 0.0, 0.6),
                            ..default()
                        },
                    );
                    if let Some(disp) = card.item_icon {
                        s.spawn((inner, hud::ItemIcon(disp)));
                    } else {
                        s.spawn((inner, SpellIcon(card.spell)));
                    }
                });
                // Rarity subtitle right above the spell name.
                c.spawn(hud::centered_bundle(
                    f,
                    rarity.label(*lang),
                    if phone { 16. } else { 12.5 },
                    rc.mix(&Color::WHITE, 0.15),
                ));
                let long = card.name.chars().count() > 11;
                c.spawn(hud::centered_bundle(
                    f,
                    card.name,
                    if long {
                        if phone {
                            19.
                        } else {
                            16.
                        }
                    } else if phone {
                        24.
                    } else {
                        20.
                    },
                    rc.mix(&Color::WHITE, 0.35),
                ));
                c.spawn(hud::centered_bundle(
                    f,
                    card.tag,
                    if phone { 17. } else { 12.5 },
                    Color::srgb(0.68, 0.66, 0.60),
                ));
                // For new spells, show description first and green rarity bonus below (1:1 Azeroth Survivors).
                // For upgrades, show the big green single affix right at the top.
                let is_new_spell = matches!(choice, hud::Choice::NewAbility(_));
                if !is_new_spell {
                    if let Some((stat, n)) = roll.affixes.entries().next() {
                        let (label, ink) = badge(stat, n, *lang);
                        c.spawn((
                            Node {
                                margin: UiRect::vertical(px(4.)),
                                ..default()
                            },
                            hud::centered_bundle(f, label, if phone { 20. } else { 16.5 }, ink),
                        ));
                    }
                }
                c.spawn(hud::centered_bundle(
                    f,
                    card.desc,
                    if phone { 15. } else { 13. },
                    if matches!(choice, hud::Choice::Relic(_)) {
                        Color::srgb(0.24, 0.96, 0.42)
                    } else {
                        Color::srgb(0.88, 0.86, 0.80)
                    },
                ));
                if is_new_spell {
                    if let Some((stat, n)) = roll.affixes.entries().next() {
                        let (label, ink) = badge(stat, n, *lang);
                        c.spawn((
                            Node {
                                margin: UiRect::top(px(6.)),
                                ..default()
                            },
                            hud::centered_bundle(f, label, if phone { 18. } else { 15. }, ink),
                        ));
                    }
                }
                // Bottom divider & slot/empowerment footer pinned to card base.
                c.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        margin: UiRect::top(Val::Auto),
                        padding: UiRect::top(px(6.)),
                        border: UiRect::top(px(1.)),
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.14)),
                ))
                .with_child(hud::centered_bundle(
                    f,
                    card.footer,
                    if phone { 14. } else { 11.5 },
                    Color::srgb(0.62, 0.60, 0.54),
                ));
                // The landing shine, a bright band that crosses once.
                c.spawn((
                    CardShine(i),
                    Node {
                        position_type: PositionType::Absolute,
                        top: Val::Px(-40.0),
                        bottom: Val::Px(-40.0),
                        width: Val::Px(70.0),
                        left: Val::Px(-120.0),
                        ..default()
                    },
                    BackgroundGradient::from(LinearGradient::to_right(vec![
                        ColorStop::percent(Color::srgba(1.0, 1.0, 1.0, 0.0), 0.0),
                        ColorStop::percent(Color::srgba(1.0, 0.97, 0.85, 0.28), 50.0),
                        ColorStop::percent(Color::srgba(1.0, 1.0, 1.0, 0.0), 100.0),
                    ])),
                    UiTransform::from_rotation(Rot2::degrees(18.0)),
                    bevy::ui::FocusPolicy::Pass,
                ));
            });
        }
    });
}

fn ease_out_back(t: f32) -> f32 {
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

/// Deal, tilt, lift and burst: real time, since the game clock is paused under the picker.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn animate_cards(
    time: Res<Time<Real>>,
    phase: Res<State<Phase>>,
    mut cards: Query<(
        &mut Card,
        &Interaction,
        &RelativeCursorPosition,
        &mut UiTransform,
        &mut BoxShadow,
        &mut Visibility,
        &mut BorderGradient,
    )>,
    mut shines: Query<(&CardShine, &mut Node)>,
    mut rays: Query<(&mut UiTransform, &mut Visibility), (With<Rays>, Without<Card>)>,
    prefs: Res<super::settings::SurvivorsSettings>,
    mut pending: ResMut<PendingPick>,
    mut run: ResMut<Run>,
    mut offer: ResMut<Offer>,
    mut rng: ResMut<Rng>,
    mut next: ResMut<NextState<Phase>>,
) {
    if *phase.get() != Phase::LevelUp {
        pending.0 = None;
        return;
    }
    let dt = time.delta_secs().min(0.05);
    let now = time.elapsed_secs();
    for (mut r, mut visibility) in &mut rays {
        *visibility = if prefs.level_up_glow {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        r.rotation = Rot2::radians(now * 0.12);
        r.scale = Vec2::splat(1.0 + 0.03 * (now * 1.7).sin());
    }
    let chosen = pending.0.map(|(i, _)| i);
    let mut shine_at = [None::<f32>; 4];
    for (mut card, interaction, cursor, mut tf, mut shadow, mut vis, mut border) in &mut cards {
        let card = &mut *card;
        if prefs.level_up_glow {
            if let Some(bevy::ui::Gradient::Linear(g)) = border.0.first_mut() {
                g.angle = now * 1.25 + card.index as f32;
            }
        }
        card.t += dt;
        if card.t < 0.0 {
            *vis = Visibility::Hidden;
            continue;
        }
        *vis = Visibility::Inherited;
        let deal = (card.t / DEAL_SECS).clamp(0.0, 1.0);
        let e = ease_out_back(deal);
        let hot = *interaction != Interaction::None && chosen.is_none() && deal >= 1.0;
        let k = 1.0 - (-dt * 14.0).exp();
        let hv = card.hover;
        card.hover = hv + ((if hot { 1.0 } else { 0.0 }) - hv) * k;
        let want_tilt = if hot {
            cursor
                .normalized
                .unwrap_or_default()
                .clamp(Vec2::splat(-0.5), Vec2::splat(0.5))
        } else {
            Vec2::ZERO
        };
        let tl = card.tilt;
        card.tilt = tl + (want_tilt - tl) * k;
        let h = card.hover;
        // The pick: the chosen card swells and rises, the others drop away.
        let (pick_scale, pick_y, pick_fade) = match (chosen, card.picked) {
            (Some(c), _) if c == card.index => {
                let p = card.picked.get_or_insert(0.0);
                *p += dt;
                let u = (*p / PICK_SECS).clamp(0.0, 1.0);
                (1.0 + 0.18 * u, -30.0 * u, 0.0)
            }
            (Some(_), _) => {
                let p = card.picked.get_or_insert(0.0);
                *p += dt;
                let u = (*p / PICK_SECS).clamp(0.0, 1.0);
                (1.0 - 0.15 * u, 140.0 * u * u, u)
            }
            _ => (1.0, 0.0, 0.0),
        };
        // A perspective tilt, faked: the card turns about the cursor's side and leans with it.
        let lean = card.tilt.x * 7.0;
        let squash = 1.0 - card.tilt.x.abs() * 0.08;
        let bob = (now * 2.2 + card.index as f32 * 1.3).sin() * 1.5 * (1.0 - h);
        tf.translation = Val2::px(
            0.0,
            (1.0 - e) * 260.0 - 18.0 * h + card.tilt.y * 8.0 + bob + pick_y,
        );
        let s = (0.6 + 0.4 * e) * (1.0 + 0.06 * h) * pick_scale;
        tf.scale = Vec2::new(s * squash, s * (1.0 + card.tilt.y.abs() * 0.02));
        tf.rotation = Rot2::degrees((1.0 - e) * -14.0 + lean);
        let rc = card.rarity.color();
        if let Some(sh) = shadow.0.first_mut() {
            sh.color = rc.with_alpha(if prefs.level_up_glow {
                (0.25 + 0.6 * h) * (1.0 - pick_fade)
            } else {
                0.
            });
            sh.blur_radius = Val::Px(18.0 + 22.0 * h);
            sh.spread_radius = Val::Px(2.0 + 4.0 * h);
            sh.y_offset = Val::Px(6.0 + 10.0 * h);
        }
        if pick_fade >= 1.0 {
            *vis = Visibility::Hidden;
        }
        if card.index < shine_at.len() {
            shine_at[card.index] = Some(card.t);
        }
    }
    for (shine, mut node) in &mut shines {
        let Some(t) = shine_at.get(shine.0).copied().flatten() else {
            continue;
        };
        let u = ((t - DEAL_SECS * 0.6) / 0.5).clamp(0.0, 1.0);
        node.display = if !prefs.level_up_glow || u >= 1.0 {
            Display::None
        } else {
            Display::Flex
        };
        node.left = Val::Px(-120.0 + u * (CARD_W + 200.0));
    }
    if let Some((i, t)) = pending.0.as_mut() {
        *t += dt;
        if *t >= PICK_SECS {
            let i = *i;
            pending.0 = None;
            hud::pick(i, &mut run, &mut offer, &mut rng, &mut next);
        }
    }
}

#[derive(Component)]
pub(super) struct ControlRow;

#[derive(Component)]
pub(super) struct BanishRow;

#[derive(Component, Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum Control {
    Reroll,
    Skip,
    Banish(usize),
}

#[allow(clippy::too_many_arguments)]
pub(super) fn controls(
    mut commands: Commands,
    offer: Res<Offer>,
    run: Res<Run>,
    lang: Res<Locale>,
    font: Res<HudFont>,
    prefs: Res<super::settings::SurvivorsSettings>,
    mut rows: Query<(Entity, &mut Node), With<ControlRow>>,
) {
    if !offer.is_changed() && !lang.is_changed() && !prefs.is_changed() {
        return;
    }
    let Ok((row, mut node)) = rows.single_mut() else {
        return;
    };
    commands.entity(row).despawn_related::<Children>();
    let b = &run.bonuses;
    let can_change = offer.choices().iter().any(|c| c.power(&run).is_some());
    let banish = can_change && b.banishes > 0;
    let reroll = can_change;
    let cost = super::draft::price(b.paid_rolls);
    if offer.kind != hud::OfferKind::LevelUp
        || offer.len() == 0
        || (!banish && !reroll && b.skips == 0)
    {
        node.display = Display::None;
        return;
    }
    node.display = Display::Flex;
    let t = super::panel::Theme::new(*lang, &font);
    let button = |w| Node {
        width: px(w),
        height: px(34.),
        ..default()
    };
    commands.entity(row).with_children(|p| {
        if banish {
            p.spawn(Node {
                column_gap: px(CARD_GAP),
                ..default()
            })
            .insert(BanishRow)
            .with_children(|r| {
                for i in 0..offer.len() {
                    t.button(
                        r,
                        button(CARD_W),
                        Control::Banish(i),
                        format!("{} {}   ({})", t.t("Banish", "放逐"), i + 1, b.banishes),
                        false,
                    );
                }
            });
        }
        if reroll || b.skips > 0 {
            p.spawn(Node {
                column_gap: px(14.),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|r| {
                // Visual 6-slot SPELLS bar showing currently learned spells (1:1 Azeroth Survivors).
                r.spawn(Node {
                    column_gap: px(5.),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|bar| {
                    bar.spawn(hud::text_bundle(
                        t.font,
                        "SPELLS",
                        12.,
                        Color::srgb(0.68, 0.64, 0.56),
                    ));
                    for slot in 0..data::MAX_ABILITIES {
                        let owned = run.abilities.get(slot);
                        bar.spawn((
                            Node {
                                width: px(34.),
                                height: px(34.),
                                border: UiRect::all(px(1.5)),
                                border_radius: BorderRadius::all(px(4.)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.05, 0.04, 0.04, 0.88)),
                            BorderColor::all(if owned.is_some() {
                                hud::GOLD_TONE.with_alpha(0.75)
                            } else {
                                Color::srgba(1.0, 1.0, 1.0, 0.16)
                            }),
                        ))
                        .with_children(|cell| {
                            if let Some(o) = owned {
                                cell.spawn((
                                    Node {
                                        width: Val::Percent(100.),
                                        height: Val::Percent(100.),
                                        border_radius: BorderRadius::all(px(3.)),
                                        ..default()
                                    },
                                    ImageNode::default(),
                                    SpellIcon(o.def.spell),
                                ));
                            }
                        });
                    }
                });
                if reroll {
                    t.button(
                        r,
                        button(312.),
                        Control::Reroll,
                        if run.training {
                            format!(
                                "[{}]  {}  ({})",
                                prefs.key_reroll,
                                t.t("Reroll", "重抽"),
                                t.t("Free", "免费")
                            )
                        } else if b.rerolls > 0 {
                            format!(
                                "[{}]   {}   ({})",
                                prefs.key_reroll,
                                t.t("Reroll", "重抽"),
                                b.rerolls
                            )
                        } else {
                            format!(
                                "[{}]  {}  {} {}  /  {}",
                                prefs.key_reroll,
                                t.t("Reroll", "重抽"),
                                cost,
                                t.t("run gold", "局内金币"),
                                run.run_gold
                            )
                        },
                        run.training || b.rerolls > 0 || run.run_gold >= cost,
                    );
                }
                if b.skips > 0 {
                    t.button(
                        r,
                        button(225.),
                        Control::Skip,
                        format!(
                            "{}   ({})",
                            t.t("Skip   +20 gold", "跳过   +20 金币"),
                            b.skips
                        ),
                        false,
                    );
                }
            });
        }
    });
}
fn act(
    control: Control,
    run: &mut Run,
    offer: &mut Offer,
    rng: &mut Rng,
    next: &mut NextState<Phase>,
) {
    if offer.kind != hud::OfferKind::LevelUp || run.pending_levels == 0 {
        return;
    }
    match control {
        Control::Reroll if offer.choices().iter().any(|c| c.power(run).is_some()) => {
            if run.training {
                offer.roll(run, rng);
                return;
            }
            if run.bonuses.rerolls > 0 {
                run.bonuses.rerolls -= 1;
            } else {
                let cost = super::draft::price(run.bonuses.paid_rolls);
                if run.run_gold < cost {
                    return;
                }
                run.run_gold -= cost;
                run.bonuses.paid_rolls = run.bonuses.paid_rolls.saturating_add(1);
            }
            offer.roll(run, rng);
        }
        Control::Banish(i) => offer.banish(i, run, rng),
        Control::Skip if run.bonuses.skips > 0 => {
            run.bonuses.skips -= 1;
            if !run.training {
                run.coins(20);
            }
            hud::finish_offer(run, offer, rng, next);
        }
        _ => {}
    }
}

/// A click on a card, or 1–4, starts its burst. The choice applies when it finishes.
#[allow(clippy::too_many_arguments)]
pub(super) fn choose_card(
    phase: Res<State<Phase>>,
    keys: Res<ButtonInput<KeyCode>>,
    cards: Query<(Entity, &Card, &Interaction), Changed<Interaction>>,
    touch: Res<super::touch::TouchUi>,
    clicks: Res<crate::glue::GlueClicks>,
    buttons: Query<(Entity, &Control)>,
    mut next: ResMut<NextState<Phase>>,
    mut offer: ResMut<Offer>,
    mut rng: ResMut<Rng>,
    mut run: ResMut<Run>,
    prefs: Res<super::settings::SurvivorsSettings>,
    mut pending: ResMut<PendingPick>,
) {
    if *phase.get() != Phase::LevelUp || pending.0.is_some() {
        return;
    }
    let action = buttons
        .iter()
        .find_map(|(id, c)| clicks.hit(id).then_some(*c))
        .or_else(|| {
            keys.just_pressed(super::settings::key(prefs.key_reroll))
                .then_some(Control::Reroll)
        });
    if let Some(c) = action.filter(|_| offer.kind == hud::OfferKind::LevelUp) {
        act(c, &mut run, &mut offer, &mut rng, &mut next);
        return;
    }
    let mut pick = cards
        .iter()
        .find(|(id, c, i)| c.t >= DEAL_SECS && touch.activated(*id, i, &clicks))
        .map(|(_, c, _)| c.index);
    for (i, key) in [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
    ]
    .into_iter()
    .enumerate()
    {
        if keys.just_pressed(key) {
            pick = Some(i);
        }
    }
    if let Some(i) = pick.filter(|&i| i < offer.len()) {
        pending.0 = Some((i, 0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::super::{draft, finish_setup, profile::AccountSave, Owned};
    use super::*;

    #[test]
    fn a_touch_pick_waits_for_release_inside_the_same_card() {
        let mut app = App::new();
        let mut run = Run::default();
        run.pending_levels = 1;
        let mut offer = Offer::default();
        let mut rng = Rng(111);
        offer.roll(&mut run, &mut rng);
        app.insert_resource(State::new(Phase::LevelUp))
            .insert_resource(super::super::touch::TouchUi(true))
            .insert_resource(offer)
            .insert_resource(run)
            .insert_resource(rng)
            .init_resource::<PendingPick>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<crate::glue::GlueClicks>()
            .init_resource::<AccountSave>()
            .init_resource::<NextState<Phase>>()
            .init_resource::<super::super::settings::SurvivorsSettings>()
            .add_systems(Update, (crate::glue::glue_clicks, choose_card).chain());
        let id = app
            .world_mut()
            .spawn((
                Card {
                    index: 1,
                    t: DEAL_SECS,
                    hover: 0.,
                    tilt: Vec2::ZERO,
                    picked: None,
                    rarity: Rarity::Common,
                },
                Interaction::None,
            ))
            .id();
        for (interaction, expected) in [
            (Interaction::Pressed, None),
            (Interaction::None, None),
            (Interaction::Pressed, None),
            (Interaction::Hovered, Some((1, 0.))),
        ] {
            app.world_mut().entity_mut(id).insert(interaction);
            app.update();
            assert_eq!(app.world().resource::<PendingPick>().0, expected);
        }
    }

    #[test]
    fn new_and_upgraded_cards_distinguish_boons_from_class_spells() {
        let def = data::ability("cleave");
        let mut run = Run::default();
        run.abilities.push(Owned {
            affixes: Default::default(),
            def,
            level: 1,
            cd: 0.,
        });
        for (lang, boon, class) in [
            (Locale::Zh, "通用强化", "职业技能"),
            (Locale::En, "Core Boon", "Class Spell"),
        ] {
            let card =
                |choice, r: &Run| hud::describe_card(choice, Default::default(), r, None, lang);
            assert_eq!(card(hud::Choice::NewAbility(def), &run).tag, class);
            assert_eq!(
                card(hud::Choice::Upgrade(0, 2), &run).tag,
                format!("{class}  Lv 1 » 2")
            );
            for p in data::PASSIVES {
                run.passives = vec![(p, 1)];
                let new = card(hud::Choice::NewPassive(p), &run);
                let up = card(hud::Choice::UpPassive(0, 2), &run);
                assert_eq!(new.tag, boon);
                assert_eq!(up.tag, format!("{boon}  Lv 1 » 2"));
                assert_eq!(new.name, up.name);
                assert_eq!((new.spell, up.spell), (p.spell, p.spell));
            }
        }
    }

    #[test]
    fn every_specialization_starts_in_its_deck_and_two_bans_lock_six_spells() {
        for class in data::CLASSES {
            for spec in draft::branches(class.id) {
                let deck = draft::pool(spec);
                let mut r = Run {
                    class,
                    pending_levels: 100,
                    fresh: true,
                    ..default()
                };
                r.abilities.push(Owned {
                    affixes: Default::default(),
                    def: data::ability(class.start),
                    level: 1,
                    cd: 0.,
                });
                r.bonuses.talents.points[spec as usize] = 30;
                r.bonuses.banishes = 2;
                let mut app = App::new();
                app.insert_resource(r).add_systems(Update, finish_setup);
                app.update();
                let mut r = app.world_mut().remove_resource::<Run>().unwrap();
                assert_eq!(r.abilities[0].def.key, deck[0]);
                let mut rng = Rng(42);
                let mut offer = Offer::default();
                for _ in 0..32 {
                    offer.roll(&mut r, &mut rng);
                    let index = offer
                        .choices()
                        .iter()
                        .position(|c| matches!(c, hud::Choice::NewAbility(_)));
                    if let Some(i) = index {
                        offer.banish(i, &mut r, &mut rng);
                    }
                    if r.bonuses.banishes == 0 {
                        break;
                    }
                }
                assert_eq!(r.bonuses.banished.len(), 2);
                let mut next = NextState::default();
                let picks = 48;
                for _ in 0..picks {
                    for &c in offer.choices() {
                        assert!(c.allowed(&r));
                        if let hud::Choice::NewAbility(d) = c {
                            assert!(deck.contains(&d.key));
                        }
                    }
                    hud::pick(0, &mut r, &mut offer, &mut rng, &mut next);
                }
                assert!(!offer.choices().is_empty());
                assert!(r.abilities.iter().all(|o| {
                    !r.bonuses.banished.contains(&hud::Power::Ability(o.def.key))
                }));
                assert!(r.abilities.iter().any(|o| o.level > data::MAX_ABILITY_LEVEL));
            }
        }
    }

    #[test]
    fn quality_only_scales_the_selected_ranks() {
        use Rarity::*;
        for tier in [Common, Uncommon, Rare, Epic, Legendary] {
            let mut r = Run {
                pending_levels: 2,
                training: true,
                training_quality: tier,
                ..default()
            };
            let mut o = Offer::default();
            let mut rng = Rng(33);
            let mut next = NextState::default();
            o.roll(&mut r, &mut rng);
            let first = o
                .choices()
                .iter()
                .position(|c| matches!(c, hud::Choice::NewAbility(_)))
                .unwrap();
            let before = o.rolled(first).affixes;
            assert_eq!(before.entries().count(), usize::from(tier > Common));
            hud::pick(first, &mut r, &mut o, &mut rng, &mut next);
            assert_eq!(r.abilities[0].affixes, before);
            let key = r.abilities[0].def.key;
            assert_eq!(r.bonuses.extra(key), 0.);
            let i = (0..96)
                .find_map(|_| {
                    o.roll(&mut r, &mut rng);
                    o.choices()
                        .iter()
                        .position(|c| matches!(c, hud::Choice::Upgrade(0, 2)))
                })
                .unwrap();
            let upgrade = o.rolled(i).affixes;
            hud::pick(i, &mut r, &mut o, &mut rng, &mut next);
            assert_eq!(r.abilities[0].affixes, before.plus(upgrade));
            assert_eq!(r.bonuses.extra(key), 0.);
        }
    }

    #[test]
    fn divine_shield_quality_adds_only_the_picked_duration_including_chest_pairs() {
        use super::super::{abilities::Params, talents::Spec};
        use Rarity::*;
        let def = data::ability("divine_shield");
        for grades in [
            [Legendary; 8],
            [Epic, Common, Rare, Uncommon, Common, Legendary, Rare, Epic],
        ] {
            let mut r = Run {
                class: &data::CLASSES[1],
                pending_levels: 8,
                training: true,
                ..default()
            };
            r.bonuses.talents.points[Spec::Bulwark as usize] = 30;
            let mut o = Offer::default();
            let mut rng = Rng(671);
            let mut next = NextState::default();
            let mut duration = 0.;
            for (rank, grade) in grades.into_iter().enumerate() {
                r.training_quality = grade;
                let i = (0..128)
                    .find_map(|_| {
                        o.roll(&mut r, &mut rng);
                        o.choices()
                            .iter()
                            .position(|c| c.power(&r) == Some(hud::Power::Ability(def.key)))
                    })
                    .unwrap();
                duration += 4. * 0.01 * f32::from(o.rolled(i).affixes.power);
                hud::pick(i, &mut r, &mut o, &mut rng, &mut next);
                duration += if rank == 0 { 4. } else { 0.12 };
                let p = Params::for_owned(&r.abilities[0], &r.stats(), &r.bonuses);
                assert!(
                    (p.duration - duration).abs() < 1e-5,
                    "level {}: {} vs {duration}",
                    rank + 1,
                    p.duration
                );
            }
        }
        let mut r = Run {
            class: &data::CLASSES[1],
            pending_levels: 1,
            training: true,
            training_quality: Legendary,
            ..default()
        };
        r.abilities.push(Owned {
            affixes: Default::default(),
            def,
            level: 1,
            cd: 0.,
        });
        let mut rng = Rng(17);
        let mut o = Offer::default();
        let idx = (0..32)
            .find_map(|_| {
                o.roll(&mut r, &mut rng);
                o.choices()
                    .iter()
                    .position(|c| matches!(c, hud::Choice::Upgrade(0, 2)))
            })
            .expect("expected Divine Shield rank 2 upgrade in skill draft");
        let rolled_affixes = o.rolled(idx).affixes;
        let rolled = rolled_affixes.power;
        assert_eq!(rolled_affixes.entries().count(), 1);
        hud::pick(idx, &mut r, &mut o, &mut rng, &mut NextState::default());
        let p = Params::for_owned(&r.abilities[0], &r.stats(), &r.bonuses);
        // A level-up skill draft awards one rank and one rolled single affix.
        assert_eq!(r.abilities[0].affixes, rolled_affixes);
        assert!((p.duration - (4.12 + 4. * 0.01 * f32::from(rolled))).abs() < 1e-5);
    }

    #[test]
    fn banish_keeps_other_cards_and_survives_rerolls_and_chests() {
        let mut r = Run {
            pending_levels: 2,
            pending_chests: 1,
            ..default()
        };
        r.bonuses.first_four = true;
        r.bonuses.banishes = 1;
        r.bonuses.rerolls = 1;
        r.bonuses.skips = 2;
        let mut next = NextState::default();
        let mut rng = Rng(22);
        let mut o = Offer::default();
        o.roll(&mut r, &mut rng);
        let before: Vec<_> = o.choices().iter().map(|c| c.power(&r).unwrap()).collect();
        let rolls = (0..o.len()).map(|i| o.rolled(i)).collect::<Vec<_>>();
        assert_eq!(before.len(), 4);
        act(Control::Banish(1), &mut r, &mut o, &mut rng, &mut next);
        assert_eq!(o.len(), 4);
        for (i, item) in o.choices().iter().enumerate() {
            assert!(item.allowed(&r));
            if i != 1 {
                assert_eq!(item.power(&r), Some(before[i]));
                assert_eq!(o.rolled(i), rolls[i]);
            } else {
                assert_ne!(item.power(&r), Some(before[i]));
            }
        }
        assert_eq!(r.bonuses.banishes, 0);
        act(Control::Reroll, &mut r, &mut o, &mut rng, &mut next);
        assert_eq!((r.bonuses.rerolls, r.picks, o.len()), (0, 0, 4));
        for _ in 0..128 {
            o.roll(&mut r, &mut rng);
            assert!(o.choices().iter().all(|c| c.allowed(&r)));
            assert!(super::super::chest::rewards(&r, &mut rng)
                .iter()
                .all(|c| c.allowed(&r)));
        }
        act(Control::Skip, &mut r, &mut o, &mut rng, &mut next);
        assert_eq!(
            (r.picks, r.pending_levels, o.len(), r.run_gold),
            (1, 1, 3, 20)
        );
        act(Control::Skip, &mut r, &mut o, &mut rng, &mut next);
        r.bonuses.skips = 1;
        act(Control::Skip, &mut r, &mut o, &mut rng, &mut next);
        assert_eq!(
            (r.picks, r.pending_levels, r.pending_chests, r.run_gold),
            (2, 0, 1, 40)
        );
        assert_eq!(o.kind, hud::OfferKind::BossChest);
        assert_eq!(r.bonuses.skips, 1);
    }
}

#[cfg(test)]
mod paid_tests {
    use super::*;
    #[test]
    fn gold_only_after_free_rerolls_and_no_spend_when_short() {
        let mut r = Run {
            pending_levels: 1,
            ..default()
        };
        r.run_gold = 1499;
        r.bonuses.rerolls = 1;
        let mut o = Offer::default();
        let mut rng = Rng(31);
        o.roll(&mut r, &mut rng);
        let mut next = NextState::default();
        for gold in [1499, 1399, 1199, 799, 399, 399] {
            act(Control::Reroll, &mut r, &mut o, &mut rng, &mut next);
            assert_eq!(r.run_gold, gold);
            assert_eq!(r.pending_levels, 1);
        }
        assert_eq!(r.bonuses.paid_rolls, 4);
    }
}
