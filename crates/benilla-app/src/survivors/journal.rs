//! Non-modal, read-only views of the live run. The close button and page
//! controls stay mounted while time-limited buffs change the numbers.
use super::{
    abilities::Params,
    cards, draft, gear, hud,
    i18n::{self, HudFont, Locale},
    panel::{at, Theme, GOLD, GREEN, MUTE, PALE, VIOLET},
    skin::Skin,
    talents, touch, Phase, Run,
};
use bevy::{prelude::*, ui::FocusPolicy, window::PrimaryWindow};

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Book>().add_systems(
        Update,
        (controls, display, position)
            .chain()
            .after(hud::apply_ui_scale),
    );
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    Character,
    Spells,
    Talents,
}
impl Tab {
    fn title(self, l: Locale) -> &'static str {
        match self {
            Self::Character => l.text("Character [C]", "人物属性 [C]"),
            Self::Spells => l.text("Spellbook [P]", "本局构筑 [P]"),
            Self::Talents => l.text("Talents [N]", "天赋总览 [N]"),
        }
    }
}
#[derive(Resource, Default)]
pub(super) struct Book {
    pub open: Option<Tab>,
    page: usize,
}
impl Book {
    pub fn close(&mut self) {
        self.open = None;
        self.page = 0;
    }
    pub fn toggle(&mut self, tab: Tab) {
        self.open = (self.open != Some(tab)).then_some(tab);
        self.page = 0;
    }
}
type Column = Vec<(String, Color)>;
fn character(r: &Run, l: Locale) -> [Column; 2] {
    let s = r.stats();
    let c = s.combat;
    let style = r.style().name;
    let mut left = vec![
        (
            format!(
                "{} {}   {}   ·   {}",
                l.text("Lv", "等级"),
                r.level,
                l.class(r.class),
                l.text(style.0, style.1)
            ),
            GOLD,
        ),
        (
            format!(
                "{} {:.0}/{:.0}   +{:.0} {}",
                l.text("HP", "生命"),
                r.hp,
                s.max_hp,
                r.shield,
                l.text("shield", "护盾")
            ),
            GREEN,
        ),
        (
            format!(
                "{} ×{:.2}    {} +{:.1}",
                l.text("Damage", "伤害"),
                s.might,
                l.text("Flat", "基础"),
                c.flat
            ),
            PALE,
        ),
        (
            format!(
                "{} {:.1}%   {} {:.0}%",
                l.text("Crit", "暴击"),
                100. * s.crit.min(1.),
                l.text("Crit dmg", "暴伤"),
                100. * c.critical(s.crit)
            ),
            PALE,
        ),
        (
            format!(
                "{} {:.1}%   {} {:.1}%",
                l.text("Haste", "急速"),
                100. * s.haste,
                l.text("CDR", "冷却缩减"),
                100. * c.cooldown_cut
            ),
            PALE,
        ),
        (
            format!(
                "{} ×{:.2}   {} {:.1} {}",
                l.text("Area", "范围"),
                s.area,
                l.text("Speed", "移速"),
                s.speed,
                l.text("yd/s", "码/秒")
            ),
            PALE,
        ),
        (
            format!(
                "{} {:.1}   {} {:.1}%",
                l.text("Armor", "护甲"),
                s.armor,
                l.text("Reduction", "减伤"),
                100. * c.reduction.min(super::math::REDUCTION_LIMIT)
            ),
            PALE,
        ),
        (
            format!(
                "{} +{:.1}/s   {} {:.1}%",
                l.text("Regen", "回血"),
                s.regen,
                l.text("Leech", "吸血"),
                100. * c.leech
            ),
            PALE,
        ),
        (
            format!(
                "{} +{:.1}%   {} ×{:.2}",
                l.text("Luck", "幸运"),
                100. * r.luck(false).total(),
                l.text("XP", "经验"),
                s.growth
            ),
            PALE,
        ),
        (
            format!(
                "{} {:.1}   {} +{:.0}%",
                l.text("Pickup", "拾取"),
                s.magnet,
                l.text("Elite", "精英伤害"),
                100. * c.elite_damage
            ),
            PALE,
        ),
        (l.text("Necklaces & relics", "项链与遗物").into(), GOLD),
    ];
    let relics = gear::run_relics(r);
    if relics.is_empty() {
        left.push((l.text("None collected", "尚未获得").into(), MUTE));
    }
    for relic in relics {
        let (prefix, tint) = if relic.skill().is_some() {
            (l.text("Neck", "项链"), GOLD)
        } else {
            (l.text("Relic", "遗物"), VIOLET)
        };
        left.push((format!("{prefix}    {}", relic.name(l)), tint));
    }
    let mut right = vec![(
        l.text("Equipped  ·  Set bonuses", "当前装备  ·  套装效果")
            .into(),
        GOLD,
    )];
    right.extend(gear::equipment(r, l));
    [left, right]
}
fn spells_for(r: &Run, l: Locale, spells: Option<&crate::ui_action::Spells>) -> [Column; 2] {
    let stats = r.stats();
    let mut columns: [Column; 2] = default();
    for i in 0..6 {
        let col = &mut columns[i / 3];
        let Some(o) = r.abilities.get(i) else {
            col.push((
                format!("{}   {}", i + 1, l.text("Empty slot", "空技能槽")),
                MUTE,
            ));
            continue;
        };
        let name = hud::rank_name(o.def, o.level, r, spells, l);
        let params = Params::for_owned(o, &stats, &r.bonuses);
        col.push((
            format!(
                "{}  {name}  ·  {}    {:.1}s",
                i + 1,
                o.level,
                params.cooldown
            ),
            GOLD,
        ));
        let mut description = hud::body(o.def, &params, l);
        if r.evolved_pain(o.def, o.level) {
            description = format!(
                "{:.0} + {:.0} {} · {} · 6% {}",
                params.dot,
                params.dot * super::styles::TOUCH_POWER,
                l.text("per tick", "每跳"),
                params.count,
                l.text("leech", "吸血")
            );
        }
        col.push((description, PALE));
        let rolls = o
            .affixes
            .entries()
            .map(|(kind, n)| cards::badge(kind, n, l).0)
            .collect::<Vec<_>>();
        if !rolls.is_empty() {
            col.push((rolls.join("  "), GREEN));
        }
        if let Some(effect) = r.bonuses.gear.tooltip(o.def, l) {
            col.push((effect, VIOLET));
        }
    }
    for (i, &(p, rank)) in r.passives.iter().enumerate() {
        let col = &mut columns[(i / 3).min(1)];
        let amount = (rank as f32 + r.bonuses.extra(p.key)) * p.per_level;
        col.push((
            format!("{}  ·  {rank}", l.text(p.name, i18n::passive(p.key))),
            GOLD,
        ));
        col.push((hud::passive_text(p.stat, amount, l), PALE));
    }
    columns
}
fn talents(r: &Run, l: Locale) -> [Column; 2] {
    let mut columns: [Column; 2] = default();
    let points = r.bonuses.talents.points;
    let mut branches = draft::branches(r.class.id);
    let active = r.primary();
    branches.sort_by_key(|&s| {
        (
            s != active,
            std::cmp::Reverse(points[s as usize]),
            s != r.style().off,
        )
    });
    let choices = r
        .avatar
        .as_ref()
        .and_then(|a| a.profile.choices.get(a.profile.active_loadout))
        .copied();
    for (i, spec) in branches.into_iter().enumerate() {
        let n = points[spec as usize];
        if i == 2 && n == 0 {
            break;
        }
        let col = &mut columns[i % 2];
        col.extend(talents::report(spec, n, l));
        if let Some(c) = choices {
            if n >= 10 {
                let choice = talents::option_name(4, c.single[spec as usize % 3]);
                col.push((l.text(choice.0, choice.1).into(), VIOLET));
            }
        }
    }
    if let Some(c) = choices {
        columns[1].push((l.text("Utility", "通用天赋").into(), GOLD));
        for (i, r) in c.utility.into_iter().enumerate() {
            let name = talents::option_name(i, r);
            columns[1].push((l.text(name.0, name.1).into(), GREEN));
        }
    }
    columns
}

#[derive(Component)]
struct Sheet;
#[derive(Component, Clone, Copy)]
enum Control {
    Prev,
    Next,
    Close,
}
#[derive(Component)]
struct Line(usize, usize);
const ROWS: usize = 17;
const W: f32 = 654.;
const H: f32 = 486.;
const COL: f32 = 302.;
fn controls(
    mut book: ResMut<Book>,
    clicks: Res<crate::glue::GlueClicks>,
    buttons: Query<(Entity, &Control)>,
) {
    for (e, c) in &buttons {
        if clicks.hit(e) {
            match c {
                Control::Prev => book.page = book.page.saturating_sub(1),
                Control::Next => book.page += 1,
                Control::Close => book.close(),
            }
        }
    }
}

fn position(
    windows: Query<&Window, With<PrimaryWindow>>,
    ui: Res<UiScale>,
    touch: Res<touch::TouchUi>,
    mut sheet: Query<(&mut Node, &mut UiTransform), With<Sheet>>,
) {
    let (Ok(w), Ok((mut n, mut tf))) = (windows.single(), sheet.single_mut()) else {
        return;
    };
    let phone = touch.mobile_layout();
    let canvas = if phone {
        touch::safe_area(w.size()).size()
    } else {
        w.size()
    } / ui.0;
    let scale = (canvas.x * 0.59 / W)
        .min((canvas.y - 143.).max(1.) / H)
        .min(1.13);
    // Keep both thumbs, the menu and the hero's portrait usable while reading.
    let x = if phone {
        canvas.x / 2.
    } else {
        W * scale * 0.5 + 16.
    };
    n.set_if_neq(at(
        x - W / 2.,
        (canvas.y - H * scale - 119.) * 0.5 + (scale - 1.) * H * 0.5,
        W,
        H,
    ));
    tf.set_if_neq(UiTransform::from_scale(Vec2::splat(scale)));
}
fn width(s: &str) -> f32 {
    s.chars()
        .map(|c| {
            if c == ' ' {
                0.32
            } else if c.is_ascii() {
                0.59
            } else {
                1.
            }
        })
        .sum()
}
fn wrap(input: Column) -> Column {
    let mut rows = vec![];
    for (s, color) in input {
        for part in s.lines() {
            let mut text = String::new();
            for word in part.split_inclusive([' ', '，', '。', '、', '·']) {
                if !text.is_empty() && width(&text) + width(word) > 21. {
                    rows.push((std::mem::take(&mut text), color));
                }
                for c in word.chars() {
                    if width(&text) >= 22. {
                        rows.push((std::mem::take(&mut text), color));
                    }
                    text.push(c);
                }
            }
            if !text.trim().is_empty() {
                rows.push((text, color));
            }
        }
    }
    rows
}
fn font_size(s: &str) -> f32 {
    (COL / width(s).max(1.)).clamp(12., 18.)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn display(
    mut cmd: Commands,
    mut book: ResMut<Book>,
    run: Res<Run>,
    phase: Res<State<Phase>>,
    roots: Query<Entity, With<hud::HudRoot>>,
    old: Query<Entity, With<Sheet>>,
    mut labels: Query<(&Line, &mut Text, &mut TextColor, &mut TextFont)>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    spells: Option<Res<crate::ui_action::Spells>>,
    mut last: Local<Option<(Tab, Locale, usize, usize)>>,
    mut tick: Local<f32>,
) {
    let Some(tab) = book.open.filter(|_| *phase.get() == Phase::Playing) else {
        for e in &old {
            cmd.entity(e).despawn();
        }
        *last = None;
        return;
    };
    if !lang.is_changed() && !book.is_changed() && run.elapsed < *tick && !old.is_empty() {
        return;
    }
    *tick = run.elapsed + 0.2;
    let l = *lang;
    let data = match tab {
        Tab::Character => character(&run, l),
        Tab::Spells => spells_for(&run, l, spells.as_deref()),
        Tab::Talents => talents(&run, l),
    }
    .map(wrap);
    let pages = data[0].len().max(data[1].len()).div_ceil(ROWS).max(1);
    let page = book.page.min(pages - 1);
    if page != book.page {
        book.page = page;
    }
    let get = |col: usize, row: usize| {
        data[col]
            .get(page * ROWS + row)
            .cloned()
            .unwrap_or((String::new(), PALE))
    };
    let tag = (tab, l, page, pages);
    if *last == Some(tag) && !old.is_empty() {
        for (&Line(i, j), mut text, mut color, mut font) in &mut labels {
            let (s, c) = get(i, j);
            if text.0 != s {
                font.font_size = font_size(&s);
                text.0 = s;
            }
            if color.0 != c {
                color.0 = c;
            }
        }
        return;
    }
    let Ok(root) = roots.single() else { return };
    for e in &old {
        cmd.entity(e).despawn();
    }
    *last = Some(tag);
    let t = Theme::new(l, &fonts);
    cmd.entity(root).with_children(|p| {
        p.spawn((
            Sheet,
            Node::default(),
            Skin::Overlay,
            BackgroundColor(Color::srgba(0.016, 0.014, 0.018, 0.68)),
            ZIndex(30),
            FocusPolicy::Pass,
        ))
        .with_children(|b| {
            t.center(b, at(88., 1., W - 176., 31.), tab.title(l), 21., GOLD);
            t.button(b, at(W - 66., 8., 52., 43.), Control::Close, "X", true);
            super::panel::line(b, at(W * 0.5, 46., 1., 380.), super::panel::EDGE);
            for col in 0..2 {
                for row in 0..ROWS {
                    let (s, c) = get(col, row);
                    b.spawn((
                        at(19. + col as f32 * 319., 47. + row as f32 * 22.5, COL, 22.),
                        FocusPolicy::Pass,
                    ))
                    .with_children(|p| {
                        p.spawn((
                            Line(col, row),
                            hud::text_bundle(t.font, &s, font_size(&s), c),
                            TextLayout::new(Justify::Left, bevy::text::LineBreak::NoWrap),
                            FocusPolicy::Pass,
                        ));
                    });
                }
            }
            if page > 0 {
                t.button(
                    b,
                    at(18., 431., 113., 42.),
                    Control::Prev,
                    t.t("Previous", "上一页"),
                    false,
                );
            }
            if page + 1 < pages {
                t.button(
                    b,
                    at(W - 131., 431., 113., 42.),
                    Control::Next,
                    t.t("Next", "下一页"),
                    false,
                );
            }
            t.center(
                b,
                at(134., 432., W - 268., 40.),
                format!(
                    "{}    {}/{}",
                    l.text("Live · Read only", "战斗中 · 只读"),
                    page + 1,
                    pages
                ),
                15.,
                MUTE,
            );
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::{data, profile::AccountSave, resume::Avatar, Owned};

    #[test]
    fn loadout_uses_pulled_items_not_cosmetics_or_later_lobby_changes() {
        let mut a = AccountSave::default();
        let mut run = Run {
            class: &data::CLASSES[a.active_class],
            ..default()
        };
        a.hero_mut().equipped_gear = [const { None }; 10];
        for (i, slot) in [0, 1, 3, 6, 7, 8, 4, 5].into_iter().enumerate() {
            let code = format!("set.{}.{}.{slot}", run.class.id, if i < 4 { 1 } else { 3 });
            a.hero_mut().equipped_gear[slot] = Some(code.clone());
            a.hero_mut().collected_gear.insert(code);
            if i == 0 {
                run.avatar = Some(Box::new(Avatar::new(&a)));
                assert!(character(&run, Locale::Zh)[1]
                    .iter()
                    .any(|(s, c)| s.contains("(1/2)") && *c == Color::srgb_u8(136, 136, 136)));
            }
        }
        run.avatar = Some(Box::new(Avatar::new(&a)));
        a.hero_mut().equipped_gear.fill(None);
        let [left, right] = character(&run, Locale::Zh);
        assert_eq!(
            right
                .iter()
                .filter(|(s, c)| s.starts_with("(4/4)") && *c == GREEN)
                .count(),
            2
        );
        assert!(left.iter().any(|(s, _)| s.contains("幸运")));
        run.shield = 214.;
        assert_ne!(left, character(&run, Locale::Zh)[0]);
    }
    #[test]
    fn spell_and_talent_views_follow_run_progress() {
        let mut run = Run {
            class: data::CLASSES.iter().find(|d| d.id == 5).unwrap(),
            ..default()
        };
        talents::test_branch(&mut run.bonuses, talents::Spec::Shadow);
        run.abilities.push(Owned {
            def: data::ability("shadow_word_pain"),
            level: data::MAX_ABILITY_LEVEL,
            cd: 0.,
            affixes: draft::Affixes {
                crit: 7,
                ..default()
            },
        });
        let cols = spells_for(&run, Locale::Zh, None);
        assert!(cols[0].iter().any(|(s, _)| s.contains("吸血鬼之触")));
        assert!(cols[0].iter().any(|(s, _)| s.contains("+7%")));
        assert_eq!(
            talents(&run, Locale::Zh)[0]
                .iter()
                .filter(|(_, c)| *c == GREEN)
                .count(),
            3
        );
    }
}
