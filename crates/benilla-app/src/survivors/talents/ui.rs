//! Clean 3-tree 7x3 custom talent UI matching Azeroth Survivors (golden milestone spine,
//! purple/gold milestone frames, 3 loadouts, free reset, and live hover tooltip).
use super::*;
use crate::{
    glue::GlueClicks,
    survivors::{
        hud::{self, SpellIcon},
        i18n::HudFont,
        menu::{ArmoryTab, ArmoryTabBody},
        panel::*,
        settings::UiFocus,
        touch::{self, TouchUi},
    },
};
use bevy::ui::FocusPolicy;

#[derive(Component)]
struct Page;

#[derive(Component, Copy, Clone, PartialEq, Eq, Debug)]
enum Action {
    Node(&'static str),
    Adjust(bool),
    Mile(Spec, usize),
    Plan(usize),
    Guide(Spec),
    Reset,
}

#[derive(Component)]
enum Detail {
    Title,
    Body,
}

#[derive(Resource, Default)]
struct Focus {
    selected: Option<Action>,
    error: Option<Rejected>,
    guide: Option<Spec>,
    redraw: bool,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Focus>()
        .add_systems(Update, interact.before(hud::menu_preview))
        .add_systems(
            Update,
            (draw, describe)
                .chain()
                .after(hud::fill_icons)
                .run_if(in_state(Phase::Menu)),
        );
}

fn interact(
    touch: Res<TouchUi>,
    mut account: ResMut<AccountSave>,
    focus: Res<UiFocus>,
    buttons: Query<(Entity, &Interaction, &Action)>,
    clicks: Res<GlueClicks>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut view: ResMut<Focus>,
    phase: Res<State<Phase>>,
) {
    if *phase.get() != Phase::Menu || focus.modal {
        return;
    }
    for (e, i, a) in &buttons {
        let hover = *i != Interaction::None;
        let click = clicks.hit(e);
        let undo = !touch.0 && hover && mouse.just_pressed(MouseButton::Right);
        let inspect = if touch.0 { click } else { hover };
        if inspect
            && matches!(a, Action::Mile(..) | Action::Node(..))
            && (view.selected != Some(*a) || touch.is_changed())
        {
            view.selected = Some(*a);
            view.redraw |= touch.0;
            view.error = None;
        }
        if !click && !undo {
            continue;
        }
        let (action, undo) = match *a {
            Action::Node(..) | Action::Mile(..) if touch.0 => break,
            Action::Adjust(add) if touch.0 && click => {
                let Some(node @ Action::Node(..)) = view.selected else {
                    break;
                };
                (node, !add)
            }
            _ => (*a, undo),
        };
        view.error = None;
        let budget = account.shared_talent_points;
        let class = data::CLASSES[account.active_class].id;
        let h = account.hero_mut();
        let book = &mut h.talent_loadouts[h.active_loadout];
        match action {
            Action::Plan(n) if click => {
                h.active_loadout = n;
                view.selected = None;
            }
            Action::Guide(spec) if click => {
                view.guide = Some(spec);
                view.redraw = true;
            }
            Action::Reset if click => {
                book.clear();
                view.guide = None;
                view.selected = None;
            }
            Action::Node(id) => view.error = change(class, budget, book, id, !undo).err(),
            _ => {}
        }
        break;
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    touch: Res<TouchUi>,
    mut cmds: Commands,
    tabs: Query<(Entity, &ArmoryTabBody, &Node)>,
    pages: Query<Entity, With<Page>>,
    account: Res<AccountSave>,
    talents: Option<Res<Talents>>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    assets: Option<ResMut<benilla_assets::WorldAssets>>,
    mut images: ResMut<Assets<Image>>,
    mut view: ResMut<Focus>,
) {
    let Some((parent, _, n)) = tabs
        .iter()
        .find(|(_, body, _)| body.0 == ArmoryTab::Talents)
    else {
        return;
    };
    let Some(mut assets) = assets else { return };
    if !pages.is_empty()
        && !view.redraw
        && !account.is_changed()
        && !lang.is_changed()
        && !talents.as_ref().is_some_and(|t| t.is_added())
    {
        return;
    }
    for page in &pages {
        cmds.entity(page).despawn();
    }
    if pages.is_empty() && !view.redraw {
        *view = Focus::default();
    }
    let hero = account.hero();
    let class = &data::CLASSES[account.active_class];
    let book = &hero.talent_loadouts[hero.active_loadout];
    let t = Theme::new(*lang, &fonts);
    let w = width(n);
    if view.redraw {
        view.redraw = false;
    }
    let side = if touch.0 { 256. } else { 232. };
    let cw = (w - side - 24.) / 3.;
    let specs = crate::survivors::draft::branches(class.id);
    let guide = view.guide.filter(|s| specs.contains(s)).unwrap_or_else(|| {
        specs
            .into_iter()
            .max_by_key(|&s| {
                (
                    tree_points(s, book),
                    crate::survivors::draft::pool(s)[0] == class.start,
                )
            })
            .unwrap_or(specs[0])
    });
    let suggested = &crate::survivors::styles::STYLES[guide as usize];
    let best = forks::route_custom(suggested.main, suggested.off, LIMIT);
    let budget = account.shared_talent_points;
    let left = budget.saturating_sub(spent(book));

    let page = cmds
        .spawn((Page, at(0., 0., w, H)))
        .with_children(|p| {
            for (i, &spec) in specs.iter().enumerate() {
                let info = &TREES[spec as usize];
                let total = tree_points(spec, book);
                let x = i as f32 * (cw + 8.);
                let guiding = spec == guide;
                p.spawn(frame(at(x, 0., cw, H), if guiding { GOLD } else { EDGE }, DARK))
                    .with_children(|b| {
                        let name = t.t(info.en, info.zh);
                        t.button(
                            b,
                            at(3., 2., cw - 8., 32.),
                            Action::Guide(spec),
                            format!("{name}   ·   {total} {}", t.t("pts", "点")),
                            guiding,
                        );
                        let inner = cw - 6.;
                        let grid_h = 398.;
                        // Classic 1.12.1 4-quadrant TalentFrame artwork backdrop.
                        for (q, suffix) in
                            ["TopLeft", "TopRight", "BottomLeft", "BottomRight"]
                                .iter()
                                .enumerate()
                        {
                            let path =
                                format!(r"Interface\TalentFrame\{}-{suffix}.blp", info.background);
                            let Some(img) = assets.sprite_texture(&path, &mut images) else {
                                continue;
                            };
                            let qx = if q % 2 == 0 { 0. } else { 256. };
                            let qy = if q < 2 { 0. } else { 256. };
                            let sw = if qx == 0. { 256. } else { 44. };
                            let sh = if qy == 0. { 256. } else { 75. };
                            b.spawn((
                                at(
                                    2. + inner * qx / 300.,
                                    37. + grid_h * qy / 331.,
                                    inner * sw / 300. + 0.5,
                                    grid_h * sh / 331. + 0.5,
                                ),
                                ImageNode {
                                    image: img,
                                    rect: Some(Rect::new(0., 0., sw, sh)),
                                    color: Color::srgba(0.76, 0.76, 0.76, 0.76),
                                    ..default()
                                },
                                FocusPolicy::Pass,
                            ));
                        }
                        let cx = |col: u8| 18. + (cw - 36.) * (f32::from(col) + 0.5) / 3.;
                        let cy = |row: u8| 66. + 54. * f32::from(row);

                        // Prerequisite connector lines (golden when met, muted otherwise).
                        let tree_list: Vec<_> = nodes::tree_nodes(spec).collect();
                        for n in &tree_list {
                            for pre in [n.prereq, n.prereq_alt].into_iter().flatten() {
                                if let Some(src) = tree_list.iter().find(|p| p.id == pre.0) {
                                    let lit = rank(book, src.id) >= pre.1;
                                    let col = if lit { GOLD } else { MUTE };
                                    let sx = cx(src.col);
                                    let sy = cy(src.row);
                                    let nx = cx(n.col);
                                    let ny = cy(n.row);
                                    let thick = if n.milestone && src.milestone { 3. } else { 2. };
                                    line(b, at(sx - thick * 0.5, sy, thick, ny - sy), col);
                                    if src.col != n.col {
                                        line(b, at(sx.min(nx), ny, (sx - nx).abs(), 2.), col);
                                    }
                                }
                            }
                        }

                        // 7x3 talent cells
                        for n in &tree_list {
                            let r = rank(book, n.id);
                            let full = r == n.max_rank;
                            let unlocked = eligible(n, book);
                            let col = if full {
                                GOLD
                            } else if r > 0 {
                                GREEN
                            } else if n.milestone {
                                if unlocked && left > 0 { VIOLET } else { EDGE }
                            } else if unlocked && left > 0 {
                                GREEN
                            } else {
                                MUTE
                            };
                            let suggested_r = rank(&best, n.id);
                            if suggested_r > r {
                                line(
                                    b,
                                    at(cx(n.col) - 24., cy(n.row) - 24., 48., 48.),
                                    if unlocked {
                                        hud::rgb(0x5cc8ef)
                                    } else {
                                        hud::rgb(0x32637e)
                                    },
                                );
                            }
                            if touch.0 && view.selected == Some(Action::Node(n.id)) {
                                line(b, at(cx(n.col) - 25., cy(n.row) - 25., 50., 50.), GOLD);
                            }
                            b.spawn((
                                Button,
                                Action::Node(n.id),
                                frame(at(cx(n.col) - 22., cy(n.row) - 22., 44., 44.), col, DARK),
                            ))
                            .with_children(|cell| {
                                cell.spawn((
                                    at(1., 1., 40., 40.),
                                    ImageNode::default(),
                                    SpellIcon(n.icon),
                                    FocusPolicy::Pass,
                                ));
                                if !unlocked && r == 0 {
                                    line(
                                        cell,
                                        at(1., 1., 40., 40.),
                                        Color::srgba(0., 0., 0., 0.62),
                                    );
                                }
                                line(cell, at(14., 28., 30., 16.), Color::srgba(0., 0., 0., 0.85));
                                t.center(
                                    cell,
                                    at(14., 28., 30., 16.),
                                    format!("{r}/{}", n.max_rank),
                                    12.,
                                    col,
                                );
                            });
                        }

                        // Bottom 3 milestone summary badges (10 / 20 / 30 pt)
                        for (mi, m) in info.milestones.iter().enumerate() {
                            let need = (mi + 1) as u32 * 10;
                            let earned = rank(book, m.id) > 0 || total >= need;
                            let c = if mi == 2 { GOLD } else { VIOLET };
                            b.spawn((
                                Button,
                                Action::Mile(spec, mi),
                                frame(
                                    at(8., 444. + mi as f32 * 44., cw - 16., 38.),
                                    if earned { c } else { EDGE },
                                    if earned { SELECT } else { DIM },
                                ),
                            ))
                            .with_children(|row| {
                                row.spawn((
                                    at(4., 4., 28., 28.),
                                    ImageNode::default(),
                                    SpellIcon(m.icon),
                                    FocusPolicy::Pass,
                                ));
                                t.label(
                                    row,
                                    at(38., 0., cw - 60., 36.),
                                    format!(
                                        "{need}{} · {}",
                                        t.t("pt", "点"),
                                        t.t(m.name.0, m.name.1)
                                    ),
                                    14.,
                                    if earned { GOLD } else { PALE },
                                );
                            });
                        }
                    });
            }

            // Right sidebar: 3 loadouts, available points, reset, live detail tooltip
            p.spawn(frame(at(w - side, 0., side, H), EDGE, DARK))
                .with_children(|b| {
                    crate::survivors::gear::recommend_button(b, t, 9., 3., side - 18.);
                    let pw = (side - 24.) / 3.;
                    for i in 0..3 {
                        let lb = &hero.talent_loadouts[i];
                        let split = format!(
                            "{}/{}/{}",
                            tree_points(specs[0], lb),
                            tree_points(specs[1], lb),
                            tree_points(specs[2], lb)
                        );
                        let label = if spent(lb) > 0 {
                            format!("{}\n{split}", i + 1)
                        } else {
                            format!("{}\n{}", i + 1, t.t("Empty", "空"))
                        };
                        t.button(
                            b,
                            at(8. + (pw + 4.) * i as f32, 44., pw, 40.),
                            Action::Plan(i),
                            label,
                            hero.active_loadout == i,
                        );
                    }
                    t.label(
                        b,
                        at(14., 92., side - 28., 24.),
                        format!("{}   {left} / {budget}", t.t("Available", "可分配")),
                        16.,
                        GREEN,
                    );
                    t.label(
                        b,
                        at(14., 118., side - 28., 22.),
                        format!(
                            "{}   {} / 51",
                            t.t("Spent", "已花费"),
                            spent(book)
                        ),
                        14.,
                        PALE,
                    );
                    let xp = if budget == LIMIT {
                        COST
                    } else {
                        account.talent_xp.min(COST)
                    };
                    line(b, at(14., 146., side - 28., 20.), DIM);
                    line(
                        b,
                        at(14., 146., (side - 28.) * xp as f32 / COST as f32, 20.),
                        hud::rgb(0x67449c),
                    );
                    t.center(
                        b,
                        at(12., 146., side - 24., 20.),
                        format!("{}   {xp} / 100", t.t("Talent XP", "天赋经验")),
                        13.,
                        PALE,
                    );
                    t.button(
                        b,
                        at(13., 176., side - 26., 34.),
                        Action::Reset,
                        t.t("Reset for free", "免费重置"),
                        false,
                    );
                    t.center(
                        b,
                        at(4., 214., side - 8., 24.),
                        t.t(suggested.name.0, suggested.name.1),
                        15.,
                        GOLD,
                    );
                    line(b, at(13., 240., side - 26., 1.), EDGE);
                    for (part, y, h, size, col) in [
                        (Detail::Title, 244., 46., 18., GOLD),
                        (Detail::Body, 294., 184., 15., PALE),
                    ] {
                        b.spawn((at(15., y, side - 30., h), FocusPolicy::Pass))
                            .with_children(|c| {
                                c.spawn((part, hud::text_bundle(t.font, "", size, col), FocusPolicy::Pass));
                            });
                    }
                    line(b, at(13., 480., side - 26., 1.), EDGE);
                    if touch.0 {
                        if matches!(view.selected, Some(Action::Node(..))) {
                            for (x, add, label) in [
                                (6., true, t.t("+1 pt", "+1 点")),
                                (side * 0.5 + 2., false, t.t("-1 pt", "-1 点")),
                            ] {
                                touch::large_button(
                                    b,
                                    t,
                                    at(x, 486., side * 0.5 - 10., 90.),
                                    Action::Adjust(add),
                                    label,
                                    add,
                                );
                            }
                        } else {
                            t.label(
                                b,
                                at(13., 486., side - 26., 90.),
                                t.t(
                                    "Tap a talent, then use +1 or -1. Five points unlock a row.",
                                    "点选天赋后使用下方加点/退点。每 5 点解锁一行。",
                                ),
                                15.,
                                GOLD,
                            );
                        }
                        return;
                    }
                    t.label(
                        b,
                        at(13., 486., side - 26., 90.),
                        t.t(
                            "Left-click: learn. Right-click: refund. Every 5 points unlocks a row; 10/20/30 milestones reshape gameplay.",
                            "左键学习，右键收回。该系每投入 5 点开启一行；10、20 和 30 点里程碑将质变玩法。",
                        ),
                        13.5,
                        hud::rgb(0x89cbe8),
                    );
                });
        })
        .id();
    cmds.entity(parent).add_child(page);
}

fn describe(
    view: Res<Focus>,
    mut labels: Query<(&Detail, &mut Text)>,
    account: Res<AccountSave>,
    lang: Res<Locale>,
    new_pages: Query<(), Added<Page>>,
) {
    if labels.is_empty()
        || (new_pages.is_empty()
            && !view.is_changed()
            && !account.is_changed()
            && !lang.is_changed())
    {
        return;
    }
    let hero = account.hero();
    let book = &hero.talent_loadouts[hero.active_loadout];
    let (title, mut body) = match view.selected {
        Some(Action::Node(id)) => {
            if let Some(n) = nodes::by_id(id) {
                let r = rank(book, id);
                let mut lines = vec![format!(
                    "{} {r}/{}",
                    lang.text("Rank", "等级"),
                    n.max_rank
                )];
                if n.row > 0 {
                    lines.push(format!(
                        "{} {} {}",
                        lang.text("Requires", "需要本系投入"),
                        u32::from(n.row) * 5,
                        lang.text("pts in tree", "点")
                    ));
                }
                if let Some((pid, pr)) = n.prereq {
                    if let Some(pn) = nodes::by_id(pid) {
                        lines.push(format!(
                            "{} {} ({pr})",
                            lang.text("Requires", "前置："),
                            lang.text(pn.name.0, pn.name.1)
                        ));
                    }
                }
                if let Some(mid) = n.mutex {
                    if let Some(mn) = nodes::by_id(mid) {
                        lines.push(format!(
                            "{} {}",
                            lang.text("Exclusive with", "互斥："),
                            lang.text(mn.name.0, mn.name.1)
                        ));
                    }
                }
                lines.push(String::new());
                lines.push(lang.text(n.desc.0, n.desc.1).to_owned());
                (
                    lang.text(n.name.0, n.name.1).to_owned(),
                    lines.join("\n"),
                )
            } else {
                (String::new(), String::new())
            }
        }
        Some(Action::Mile(spec, idx)) => {
            let m = &TREES[spec as usize].milestones[idx];
            (
                lang.text(m.name.0, m.name.1).to_owned(),
                lang.text(m.effect.0, m.effect.1).to_owned(),
            )
        }
        _ => (
            lang.text("Talents", "天赋说明").to_owned(),
            lang.text(
                "Hover any talent node or milestone to inspect its effect.",
                "指向任意天赋节点或里程碑查看详细效果。",
            )
            .to_owned(),
        ),
    };
    if let Some(err) = view.error {
        let msg = match err {
            Rejected::Locked => lang.text("Prerequisites not met.", "尚未满足前置条件。"),
            Rejected::Full => lang.text("Already at maximum rank.", "已达最高等级。"),
            Rejected::Budget => lang.text("No talent points left.", "没有可分配的天赋点。"),
            Rejected::Dependency => {
                lang.text("Later talents depend on this point.", "后续天赋依赖此点数。")
            }
            Rejected::Empty => lang.text("No points spent here.", "尚未在此天赋加点。"),
        };
        body.push_str("\n\n");
        body.push_str(msg);
    }
    for (part, mut text) in &mut labels {
        text.0 = match part {
            Detail::Title => title.clone(),
            Detail::Body => body.clone(),
        };
    }
}
