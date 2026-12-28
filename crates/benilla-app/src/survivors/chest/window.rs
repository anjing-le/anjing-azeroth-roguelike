//! Logical window points are converted to UI coordinates once. The in-game
//! HUD can be scaled down independently without shrinking a loot hit target.
use super::{loot::Prize, BossChest};
use crate::{
    glue::GlueClicks,
    survivors::{
        endgame,
        gear::{self, Icons},
        hero, hud,
        i18n::{HudFont, Locale},
        mounts,
        panel::*,
        privacy,
        profile::AccountSave,
        touch, Phase, Run,
    },
};
use bevy::{prelude::*, ui::FocusPolicy, window::PrimaryWindow};

pub(in crate::survivors) fn plugin(app: &mut App) {
    app.init_resource::<Page>().add_systems(
        Update,
        (
            input
                .after(hero::hero_vitals)
                .after(hud::keys)
                .run_if(in_state(Phase::Playing))
                .run_if(privacy::visible),
            draw.after(input).after(hud::apply_ui_scale),
            (highlight, animate).run_if(privacy::visible),
        ),
    );
}

const PITCH: f32 = 60.;
const ROW: f32 = 56.;
const HEADER: f32 = 62.;
const FOOTER: f32 = 54.;
const GOLD_ICON: &str = r"Interface\Icons\INV_Misc_Coin_02";

#[derive(Resource, Default)]
struct Page(usize);
#[derive(Component)]
struct Root;
#[derive(Component, Clone, Copy)]
enum Action {
    Pause,
    Page(usize),
    Claim(Prize, Vec2, f32),
}
#[derive(Component)]
struct Flash {
    from: Vec2,
    age: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    origin: Vec2,
    width: f32,
    height: f32,
    unit: f32,
    capacity: usize,
    pages: usize,
    page: usize,
}

impl Layout {
    fn new(size: Vec2, scale: f32, mobile: bool, n: usize, page: usize) -> Self {
        let safe = if mobile {
            touch::safe_area(size)
        } else {
            Rect::from_corners(Vec2::ZERO, size)
        };
        let factor = scale.clamp(1., 1.25).min((safe.height() / 310.).max(1.));
        let unit = factor / scale;
        let available = safe.size() / factor;
        let width = available.x.min(464.);
        let space = available.y - HEADER - 8.;
        let paged = n as f32 * PITCH > space;
        let footer = if paged { FOOTER } else { 0. };
        let capacity = (((space - footer) / PITCH).floor() as usize)
            .max(1)
            .min(n.max(1));
        let pages = n.div_ceil(capacity).max(1);
        let height = HEADER + 8. + capacity as f32 * PITCH + footer;
        let origin = safe.center() / scale - Vec2::new(width, height) * unit * 0.5;
        Self {
            origin,
            width,
            height,
            unit,
            capacity,
            pages,
            page: page.min(pages - 1),
        }
    }
    fn node(self, x: f32, y: f32, w: f32, h: f32) -> Node {
        at(x * self.unit, y * self.unit, w * self.unit, h * self.unit)
    }
}

enum Art {
    Coins,
    Item(u32),
    Spell(u32),
}

struct Row {
    title: String,
    note: String,
    tint: Color,
    art: Art,
}

fn describe(prize: Prize, r: &Run, a: &AccountSave, l: Locale) -> Row {
    let (title, note, tint, art) = match prize {
        Prize::Coins => (
            format!("{} {}", endgame::purse_gold(r), l.text("gold", "金币")),
            l.text("Run gold and boss marks", "局内金币 · 首领印记")
                .into(),
            GOLD,
            Art::Coins,
        ),
        Prize::Gear(p) => {
            let rank = p.grade(r.difficulty.rank());
            let name = |grade| {
                let (en, zh) = gear::rank_name(grade);
                l.text(en, zh)
            };
            let note = match p.preview(a, rank) {
                gear::Acquisition::New if rank == 5 => l
                    .text("New legendary weapon!", "新收藏！ · 传说神兵")
                    .to_owned(),
                gear::Acquisition::New if p.signature() => format!(
                    "{} · {}",
                    l.text("New signature weapon!", "新收藏！ · 毕业神兵"),
                    name(rank)
                ),
                gear::Acquisition::New => {
                    format!("{} · {}", l.text("New collection!", "新收藏！"), name(rank))
                }
                gear::Acquisition::Upgrade(old) => format!(
                    "{}  {} → {}！",
                    l.text("Upgraded", "品质晋升"),
                    name(old),
                    name(rank)
                ),
                gear::Acquisition::Duplicate(gold) => {
                    format!("{} +{gold}", l.text("Duplicate · gold", "重复折金"))
                }
            };
            (
                p.label(l, r.race),
                note,
                gear::quality(gear::rarity(rank)),
                Art::Item(p.visual(r.race).display),
            )
        }
        Prize::Relic(relic) => {
            let (note, tint, art) = if let Some(skill) = relic.skill() {
                (
                    l.text("Legendary necklace · this run", "本局传说项链"),
                    gear::quality(6),
                    Art::Spell(skill.spell),
                )
            } else {
                (
                    l.text("Trinket · this run", "本局饰品"),
                    gear::quality(3),
                    Art::Item(relic.display().unwrap_or_default()),
                )
            };
            (relic.name(l).into(), note.into(), tint, art)
        }
        Prize::Mount(i) => (
            mounts::name(i, l).into(),
            l.text("Rare mount · shared", "稀有坐骑 · 全账号共享")
                .into(),
            gear::quality(6),
            Art::Spell(mounts::spell(i)),
        ),
    };
    Row {
        title,
        note,
        tint,
        art,
    }
}

fn input(
    mut cmd: Commands,
    mut r: ResMut<Run>,
    mut a: ResMut<AccountSave>,
    mut page: ResMut<Page>,
    actions: Query<(Entity, &Action)>,
    clicks: Res<GlueClicks>,
    chests: Query<(Entity, &BossChest)>,
    mut next: ResMut<NextState<Phase>>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    loading: Res<crate::loading_screen::LoadingScreen>,
) {
    if !r.picking_loot() || loading.covering() || matches!(*next, NextState::Pending(_)) {
        return;
    }
    let Some(action) = actions
        .iter()
        .find_map(|(e, b)| clicks.hit(e).then_some(*b))
    else {
        return;
    };
    match action {
        Action::Pause => next.set(Phase::Paused),
        Action::Page(n) => page.0 = n,
        Action::Claim(prize, from, unit) => {
            let row = describe(prize, &r, &a, *lang);
            let Some(last) = prize.claim(&mut r, &mut a) else {
                return;
            };
            // This label never participates in hit-testing, even directly over another row.
            cmd.spawn((
                Flash { from, age: 0. },
                GlobalZIndex(875),
                FocusPolicy::Pass,
                frame(at(from.x, from.y, 320. * unit, 34. * unit), row.tint, DARK),
                BoxShadow::new(GOLD, px(0.), px(0.), px(1.), px(9.)),
            ))
            .with_children(|p| {
                Theme::new(*lang, &fonts).center(
                    p,
                    at(0., 0., 318. * unit, 31. * unit),
                    format!("{}  {}", lang.text("Received", "已领取"), row.title),
                    16. * unit,
                    row.tint,
                )
            });
            if last {
                for (e, c) in &chests {
                    if c.lord {
                        cmd.entity(e).try_despawn();
                        cmd.entity(c.pin).try_despawn();
                        cmd.entity(c.marker).try_despawn();
                    }
                }
                page.0 = 0;
                next.set(Phase::Cleared);
            }
        }
    }
}

fn animate(
    mut cmd: Commands,
    time: Res<Time<Real>>,
    mut flashes: Query<(Entity, &mut Flash, &mut Node)>,
) {
    for (e, mut flash, mut node) in &mut flashes {
        flash.age += time.delta_secs();
        let t = flash.age / 0.46;
        if t >= 1. {
            cmd.entity(e).try_despawn();
            continue;
        }
        node.top = px(flash.from.y - 52. * (1. - (1. - t).powi(3)));
    }
}

fn highlight(
    mut buttons: Query<(&Interaction, &mut BackgroundColor), (With<Action>, Changed<Interaction>)>,
) {
    for (state, mut bg) in &mut buttons {
        bg.0 = match state {
            Interaction::Pressed => Color::srgb(0.44, 0.22, 0.045),
            Interaction::Hovered => SELECT,
            _ => DIM,
        };
    }
}

fn button(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    n: Node,
    action: impl Component,
    title: &str,
    u: f32,
) {
    p.spawn((
        Button,
        action,
        frame(
            Node {
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..n
            },
            EDGE,
            DIM,
        ),
    ))
    .with_children(|p| {
        p.spawn((
            hud::centered_bundle(t.font, title, 15. * u, PALE),
            FocusPolicy::Pass,
        ));
    });
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut cmd: Commands,
    roots: Query<Entity, With<Root>>,
    mut old: Local<Option<(Layout, usize, Locale, bool)>>,
    phase: Res<State<Phase>>,
    r: Res<Run>,
    a: Res<AccountSave>,
    page: Res<Page>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Res<UiScale>,
    touch: Res<touch::TouchUi>,
    items: Option<Res<crate::entities::ItemDisplays>>,
    assets: Option<ResMut<benilla_assets::WorldAssets>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(rows) = r.pending_loot().filter(|_| *phase.get() == Phase::Playing) else {
        if old.take().is_some() {
            for root in &roots {
                cmd.entity(root).try_despawn();
            }
        }
        return;
    };
    let Ok(win) = windows.single() else { return };
    let f = Layout::new(
        win.size(),
        scale.0,
        touch.mobile_layout(),
        rows.len(),
        page.0,
    );
    let key = (f, rows.len(), *lang, items.is_some() && assets.is_some());
    if *old == Some(key) {
        return;
    }
    *old = Some(key);
    for root in &roots {
        cmd.entity(root).try_despawn();
    }
    let mut assets = assets;
    let mut icons = items
        .as_ref()
        .zip(assets.as_deref_mut())
        .map(|(catalog, assets)| Icons {
            items: &catalog.catalog,
            assets,
            images: &mut images,
        });
    let t = Theme::new(*lang, &fonts);
    let (u, w) = (f.unit, f.width);
    cmd.spawn((
        Root,
        GlobalZIndex(419),
        Interaction::default(),
        FocusPolicy::Block,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgba(0., 0., 0., 0.47)),
    ))
    .with_children(|root| {
        root.spawn((
            frame(at(f.origin.x, f.origin.y, w * u, f.height * u), GOLD, DARK),
            BoxShadow::new(Color::BLACK, px(0.), px(5.), px(6.), px(29.)),
        ))
        .with_children(|p| {
            button(
                p,
                t,
                f.node(7., 5., 72., 50.),
                Action::Pause,
                t.t("Pause", "暂停"),
                u,
            );
            button(
                p,
                t,
                f.node(w - 81., 5., 72., 50.),
                touch::Action::Black,
                t.t("Hide", "黑屏"),
                u,
            );
            t.center(
                p,
                f.node(80., 4., w - 160., 48.),
                t.t("Boss Loot", "首领战利品"),
                23. * u,
                GOLD,
            );
            line(p, f.node(10., 57., w - 20., 1.), EDGE);
            for (i, &prize) in rows
                .iter()
                .skip(f.page * f.capacity)
                .take(f.capacity)
                .enumerate()
            {
                let y = HEADER + i as f32 * PITCH;
                let row = describe(prize, &r, &a, *lang);
                let flash = f.origin + Vec2::new((w - 320.) * 0.5, y + 6.) * u;
                p.spawn((
                    Button,
                    Action::Claim(prize, flash, u),
                    frame(f.node(9., y, w - 20., ROW), EDGE, DIM),
                ))
                .with_children(|b| {
                    b.spawn(frame(f.node(5., 4., 45., 45.), row.tint, Color::BLACK))
                        .with_children(|cell| {
                            let n = f.node(1., 1., 41., 41.);
                            match row.art {
                                Art::Coins => {
                                    cell.spawn((
                                        n,
                                        ImageNode::default(),
                                        hud::UiArt::tinted(GOLD_ICON, Color::WHITE),
                                        FocusPolicy::Pass,
                                    ));
                                }
                                Art::Spell(id) => {
                                    cell.spawn((
                                        n,
                                        ImageNode::default(),
                                        hud::SpellIcon(id),
                                        FocusPolicy::Pass,
                                    ));
                                }
                                Art::Item(id) => {
                                    if let Some(icons) = &mut icons {
                                        icons.item(cell, n, id, true)
                                    }
                                }
                            }
                        });
                    let width = w - 93.;
                    let len = row
                        .title
                        .chars()
                        .map(|c| if c.is_ascii() { 0.59 } else { 1.0 })
                        .sum::<f32>();
                    let font = (width / len.max(1.)).clamp(13., 18.);
                    t.label(
                        b,
                        f.node(61., 3., width, 25.),
                        row.title,
                        font * u,
                        row.tint,
                    );
                    t.label(b, f.node(61., 28., width, 22.), row.note, 14. * u, PALE);
                });
            }
            if f.pages > 1 {
                let y = f.height - FOOTER;
                if f.page > 0 {
                    button(
                        p,
                        t,
                        f.node(9., y, 100., 46.),
                        Action::Page(f.page - 1),
                        t.t("Previous", "上一页"),
                        u,
                    );
                }
                if f.page + 1 < f.pages {
                    button(
                        p,
                        t,
                        f.node(w - 111., y, 100., 46.),
                        Action::Page(f.page + 1),
                        t.t("Next", "下一页"),
                        u,
                    );
                }
                t.center(
                    p,
                    f.node(109., y, w - 218., 46.),
                    format!("{} / {}", f.page + 1, f.pages),
                    16. * u,
                    GOLD,
                );
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pending_upgrade_previews_its_actual_color_and_becomes_gold_on_repeat() {
        use crate::survivors::{chest::Finale, difficulty::Difficulty};
        let mut a = AccountSave::default();
        let p = gear::loot_table::drops(0, 0, 4).next().unwrap();
        assert_eq!(p.collect(&mut a, 2), gear::Acquisition::New);
        let item = Prize::Gear(p);
        let mut r = Run {
            difficulty: Difficulty::all().nth(5).unwrap(),
            finale: Some(Finale::Picking(vec![item, Prize::Coins])),
            ..default()
        };
        let before = describe(item, &r, &a, Locale::Zh);
        assert!(before.note.contains("精良 → 史诗"));
        assert_eq!(item.claim(&mut r, &mut a), Some(false));
        assert_eq!(before.tint, p.tint(&a));
        assert_eq!(p.rank(&a), 3);
        assert!(describe(item, &r, &a, Locale::Zh).note.contains("重复折金"));
        assert_eq!(a.gold, 0);
    }

    #[test]
    fn opening_the_curtain_during_a_press_never_collects_or_repeats_a_row() {
        use crate::survivors::{
            chest::Finale,
            privacy::tests::{app, press},
        };
        let mut a = app();
        let r = Run {
            finale: Some(Finale::Picking(vec![Prize::Coins, Prize::Mount(4)])),
            ..default()
        };
        a.insert_resource(r)
            .init_resource::<AccountSave>()
            .init_resource::<GlueClicks>()
            .init_resource::<Locale>()
            .init_resource::<Time<Real>>()
            .init_resource::<UiScale>()
            .init_resource::<touch::TouchUi>()
            .init_resource::<Assets<Image>>()
            .init_resource::<crate::loading_screen::LoadingScreen>()
            .insert_resource(HudFont {
                en: default(),
                zh: default(),
                has_zh: true,
            })
            .insert_resource(State::new(Phase::Playing))
            .init_resource::<NextState<Phase>>()
            .add_systems(PreUpdate, crate::glue::glue_clicks)
            .add_plugins(plugin);
        a.world_mut().spawn((Window::default(), PrimaryWindow));
        a.update();
        let row = |a: &mut App, p: Prize| {
            let w = a.world_mut();
            w.query::<(Entity, &Action)>()
                .iter(w)
                .find_map(|(e, x)| matches!(*x,Action::Claim(q,_,_) if q==p).then_some(e))
                .unwrap()
        };
        let coins = row(&mut a, Prize::Coins);
        let interact = |a: &mut App, id, state| {
            *a.world_mut().get_mut::<Interaction>(id).unwrap() = state;
            a.update();
        };
        interact(&mut a, coins, Interaction::Pressed);
        press(&mut a, KeyCode::F9, false);
        interact(&mut a, coins, Interaction::Hovered);
        press(&mut a, KeyCode::F9, false);
        a.update();
        assert_eq!(a.world().resource::<AccountSave>().gold, 0);
        interact(&mut a, coins, Interaction::Pressed);
        interact(&mut a, coins, Interaction::None);
        assert_eq!(a.world().resource::<AccountSave>().gold, 0);
        interact(&mut a, coins, Interaction::Pressed);
        interact(&mut a, coins, Interaction::Hovered);
        assert!(a.world().get_entity(coins).is_err());
        assert_eq!(a.world().resource::<AccountSave>().gold, 0);
        assert_eq!(a.world().resource::<Run>().run_gold, 55);
        let mount = row(&mut a, Prize::Mount(4));
        interact(&mut a, mount, Interaction::Pressed);
        interact(&mut a, mount, Interaction::Hovered);
        assert_eq!(a.world().resource::<AccountSave>().gold, 0);
        assert_eq!(a.world().resource::<Run>().run_gold, 55);
        assert!(a.world().resource::<AccountSave>().mounts.owns(4));
        assert!(matches!(
            *a.world().resource::<NextState<Phase>>(),
            NextState::Pending(Phase::Cleared)
        ));
        let w = a.world_mut();
        assert_eq!(w.query::<&Root>().iter(w).count(), 0);
    }

    #[test]
    fn all_loot_rows_are_at_least_52_points_and_fit_inside_the_safe_area() {
        for (size, scale, mobile) in [
            (Vec2::new(568., 320.), 0.43, true),
            (Vec2::new(874., 402.), 0.51, true),
            (Vec2::new(932., 430.), 0.58, true),
            (Vec2::new(1024., 768.), 1.3, true),
            (Vec2::new(1280., 720.), 0.7, false),
            (Vec2::new(1920., 1080.), 1.4, false),
        ] {
            for n in 1..=10 {
                let f = Layout::new(size, scale, mobile, n, 100);
                let rect = Rect::from_corners(
                    f.origin * scale,
                    (f.origin + Vec2::new(f.width, f.height) * f.unit) * scale,
                );
                let safe = if mobile {
                    touch::safe_area(size)
                } else {
                    Rect::from_corners(Vec2::ZERO, size)
                };
                assert!(
                    safe.contains(rect.min) && safe.contains(rect.max),
                    "{size} {rect:?} {safe:?}"
                );
                assert!(ROW * f.unit * scale >= 52.);
                assert_eq!(f.page + 1, f.pages);
                assert!(f.pages * f.capacity >= n);
            }
        }
    }
}
