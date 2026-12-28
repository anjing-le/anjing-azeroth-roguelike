//! Spend expedition coins on missing items and permanent stat tomes.
//! then publish the new balance only after the account has been saved.
use super::{
    loot_table::{TIMES, ZONES},
    sets::{TIERS, TIER_NAMES},
    text, weapons, Acquisition, Icons, Piece,
};
use crate::{
    glue::GlueClicks,
    survivors::{
        data, hud,
        i18n::{HudFont, Locale},
        menu, mounts,
        panel::*,
        perks::{self, Tome},
        privacy,
        profile::AccountSave,
        settings::UiFocus,
        touch, Phase,
    },
};
use bevy::{prelude::*, ui::FocusPolicy, window::PrimaryWindow};
use std::io;

const ARMOR_GOLD: [u64; TIERS] = [60, 100, 160, 240, 300, 380, 500];
const WEAPON_GOLD: u64 = 1800;
const MOUNT_GOLD: u64 = 1200;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    #[default]
    Armor,
    Weapons,
    Mounts,
    Looks,
    Tomes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Product {
    Gear(Piece),
    Mount(usize),
    Look(usize),
    /// Include the quoted rank in the order so a stale click cannot pay more.
    Tome(Tome, u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Order {
    class: usize,
    product: Product,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    Unavailable,
    Short(u64),
    Save,
}

impl Product {
    fn price(self) -> u64 {
        match self {
            Self::Gear(p) if p.signature() => WEAPON_GOLD,
            Self::Gear(p) => ARMOR_GOLD[p.tier],
            Self::Mount(_) => MOUNT_GOLD,
            Self::Look(i) => perks::LOOKS[i].marks * 30,
            Self::Tome(_, rank) => Tome::price(rank),
        }
    }

    fn available(self, a: &AccountSave) -> bool {
        let class = a.active_class;
        match self {
            Self::Tome(kind, rank) => rank < u16::MAX && kind.rank(a) == rank,
            Self::Gear(p) => {
                p.class == class
                    && ((p.slot < 9 && p.tier < TIERS) || p.signature())
                    && !p.owned(a.hero())
            }
            Self::Mount(i) => {
                mounts::available(data::CLASSES[class].id).any(|m| m == i) && !a.mounts.owns(i)
            }
            Self::Look(i) => perks::LOOKS
                .get(i)
                .is_some_and(|v| !a.unlocked_cosmetics.contains(v.key)),
        }
    }

    fn name(self, a: &AccountSave, l: Locale) -> String {
        match self {
            Self::Gear(p) => p.label(l, a.hero().race),
            Self::Mount(i) => mounts::name(i, l).into(),
            Self::Look(i) => text(l, perks::LOOKS[i].name).into(),
            Self::Tome(kind, rank) => {
                format!("{}  {} → {}", kind.name(l), rank, rank.saturating_add(1))
            }
        }
    }

    fn source(self, l: Locale) -> String {
        match self {
            Self::Gear(p) => {
                let (z, b) = p.source();
                let time = TIMES[b];
                format!(
                    "{}  ·  {}:{:02}",
                    text(l, ZONES[z].name),
                    time / 60,
                    time % 60
                )
            }
            Self::Mount(i) => mounts::source(i, l),
            Self::Look(_) => l.text("Account appearance", "账号共享外观").into(),
            Self::Tome(kind, _) => {
                format!("{} · {}", l.text("All heroes", "全职业"), kind.effect(l))
            }
        }
    }
}

fn stock(a: &AccountSave, group: Group, tier: usize) -> Vec<Product> {
    let class = a.active_class;
    let mut items = Vec::new();
    match group {
        Group::Armor => items.extend((0..9).map(|slot| Product::Gear(Piece { class, tier, slot }))),
        Group::Weapons => items.extend(weapons::pieces(class).map(Product::Gear)),
        Group::Mounts => {
            items.extend(mounts::available(data::CLASSES[class].id).map(Product::Mount))
        }
        Group::Looks => items.extend((0..perks::LOOKS.len()).map(Product::Look)),
        Group::Tomes => items.extend(Tome::ALL.map(|kind| Product::Tome(kind, kind.rank(a)))),
    }
    items.retain(|p| p.available(a));
    items
}

impl Order {
    fn check(self, a: &AccountSave) -> Result<u64, Failure> {
        if self.class != a.active_class || !self.product.available(a) {
            return Err(Failure::Unavailable);
        }
        let price = self.product.price();
        a.gold
            .checked_sub(price)
            .ok_or_else(|| Failure::Short(price.saturating_sub(a.gold)))
    }

    fn buy(
        self,
        a: &mut AccountSave,
        save: impl FnOnce(&AccountSave) -> io::Result<()>,
    ) -> Result<(), Failure> {
        let remaining = self.check(a)?;
        let mut after = a.clone();
        after.gold = remaining;
        let unlocked = match self.product {
            Product::Gear(p) => p.collect(&mut after, 0) == Acquisition::New,
            Product::Mount(i) => after.mounts.grant(i),
            Product::Look(i) => after.unlocked_cosmetics.insert(perks::LOOKS[i].key.into()),
            Product::Tome(kind, rank) => {
                after.tomes[kind as usize] = rank + 1;
                true
            }
        };
        if !unlocked {
            return Err(Failure::Unavailable);
        }
        save(&after).map_err(|error| {
            warn!("survivors: quartermaster could not save the purchase: {error}");
            Failure::Save
        })?;
        *a = after;
        Ok(())
    }
}

#[derive(Resource, Default)]
struct Shop {
    group: Group,
    tier: usize,
    page: usize,
    pending: Option<Order>,
    result: Option<Result<Product, Failure>>,
}
#[derive(Component)]
struct Popup;

#[derive(Clone, Copy, Debug, Component, PartialEq, Eq)]
enum Action {
    Open,
    Tomes,
    Back,
    Tab(Group),
    Tier(usize),
    Page(usize),
    Select(Order),
    Confirm(Order),
}

impl Shop {
    fn open(a: &AccountSave) -> Self {
        let first = (0..TIERS).find(|&t| !stock(a, Group::Armor, t).is_empty());
        Self {
            group: if first.is_some() {
                Group::Armor
            } else {
                Group::Weapons
            },
            tier: first.unwrap_or(0),
            ..default()
        }
    }

    /// Revalidate the exact order, including ownership and available gold, at
    /// confirmation time. A stale button must never buy a different item.
    fn handle(
        &mut self,
        a: &mut AccountSave,
        action: Action,
        save: impl FnOnce(&AccountSave) -> io::Result<()>,
    ) -> bool {
        if let Some(order) = self.pending {
            match action {
                Action::Back => {
                    self.pending = None;
                    self.result = None;
                }
                Action::Confirm(current) if current == order => {
                    self.pending = None;
                    self.result = Some(order.buy(a, save).map(|()| order.product));
                }
                _ => (),
            }
            return true;
        }
        self.result = None;
        match action {
            Action::Open => *self = Self::open(a),
            Action::Tomes => {
                *self = Self {
                    group: Group::Tomes,
                    ..default()
                }
            }
            Action::Back => return false,
            Action::Tab(g) => {
                self.group = g;
                self.page = 0;
            }
            Action::Tier(t) if t < TIERS => {
                self.tier = t;
                self.page = 0;
            }
            Action::Page(p) => self.page = p,
            Action::Select(order) => match order.check(a) {
                Err(e) => self.result = Some(Err(e)),
                Ok(_) => self.pending = Some(order),
            },
            _ => (),
        }
        true
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Shop>()
        .add_systems(
            Update,
            (
                click.after(hud::keys).run_if(privacy::visible),
                draw.after(hud::apply_ui_scale),
            )
                .chain()
                .run_if(in_state(Phase::Menu)),
        )
        .add_systems(OnExit(Phase::Menu), close);
}

fn close(
    mut cmd: Commands,
    roots: Query<Entity, With<Popup>>,
    mut focus: ResMut<UiFocus>,
    mut shop: ResMut<Shop>,
) {
    for e in &roots {
        cmd.entity(e).try_despawn();
    }
    if focus.shopping {
        focus.modal = false;
        focus.shopping = false;
        *shop = default();
    }
}

fn click(
    mut focus: ResMut<UiFocus>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    clicks: Res<GlueClicks>,
    actions: Query<(Entity, &Action)>,
    mut shop: ResMut<Shop>,
    mut a: ResMut<AccountSave>,
) {
    if focus.typing || (focus.modal && !focus.shopping) {
        return;
    }
    let action = if focus.shopping && keys.clear_just_pressed(KeyCode::Escape) {
        Action::Back
    } else if let Some(action) = actions
        .iter()
        .find_map(|(e, act)| clicks.hit(e).then_some(*act))
    {
        action
    } else {
        return;
    };
    if focus.shopping == matches!(action, Action::Open | Action::Tomes) {
        return;
    }
    // Only accepting a purchase can change the account. Avoid marking it
    // dirty when browsing, cancelling or failing to write.
    let saved = matches!(action, Action::Confirm(_));
    let stays = shop.handle(a.bypass_change_detection(), action, AccountSave::save);
    if saved && matches!(shop.result, Some(Ok(_))) {
        a.set_changed();
    }
    focus.shopping = stays;
    focus.modal = stays;
}

pub(super) fn open_button(p: &mut ChildSpawnerCommands, t: Theme, x: f32, y: f32, w: f32) {
    p.spawn((
        menu::button_frame(at(x, y, w, 36.), true),
        hud::ScreenPart::Recommend,
        Action::Open,
    ))
    .with_child((
        hud::PhoneText(16., 19.),
        hud::centered_bundle(t.font, t.t("Quartermaster", "军需官"), 16., GOLD),
        FocusPolicy::Pass,
    ));
}

pub(in crate::survivors) fn tomes_button(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    x: f32,
    y: f32,
    w: f32,
) {
    button(
        p,
        t,
        at(x, y, w, 38.),
        Action::Tomes,
        t.t("Stat Tomes", "属性秘典"),
        16.,
        true,
    );
}

const HEADER: f32 = 88.;
const ROW: f32 = 56.;
const FOOTER: f32 = 48.;
#[derive(Debug, PartialEq, Clone, Copy)]
struct Layout {
    origin: Vec2,
    unit: f32,
    width: f32,
    height: f32,
    top: f32,
    cols: usize,
    capacity: usize,
    pages: usize,
    page: usize,
}
impl Layout {
    fn new(size: Vec2, scale: f32, phone: bool, shop: &Shop, n: usize) -> Self {
        let safe = if phone {
            touch::safe_area(size)
        } else {
            Rect::from_corners(Vec2::ZERO, size)
        };
        let zoom = scale.clamp(1., 1.2).min((safe.height() / 408.).max(1.));
        let unit = zoom / scale;
        let space = safe.size() / zoom;
        let width = space.x.min(810.);
        let cols = if width < 580. { 1 } else { 2 };
        let top = HEADER + if shop.group == Group::Armor { 40. } else { 0. };
        let rows = (((space.y - top - FOOTER) / ROW).floor() as usize).clamp(1, 5);
        let capacity = cols * rows;
        let pages = n.div_ceil(capacity).max(1);
        let height = top + ROW * rows as f32 + FOOTER;
        let origin = safe.center() / scale - Vec2::new(width, height) * unit * 0.5;
        Self {
            origin,
            unit,
            width,
            height,
            top,
            cols,
            capacity,
            pages,
            page: shop.page.min(pages - 1),
        }
    }
    fn at(self, x: f32, y: f32, w: f32, h: f32) -> Node {
        at(x * self.unit, y * self.unit, w * self.unit, h * self.unit)
    }
}

fn button(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    node: Node,
    action: Action,
    label: &str,
    size: f32,
    on: bool,
) {
    p.spawn((menu::button_frame(node, on), action)).with_child((
        hud::centered_bundle(t.font, label, size, if on { GOLD } else { PALE }),
        FocusPolicy::Pass,
    ));
}

fn picture(
    p: &mut ChildSpawnerCommands,
    f: Layout,
    node: Node,
    item: Product,
    a: &AccountSave,
    icons: &mut Option<Icons>,
) {
    p.spawn(frame(
        node,
        match item {
            Product::Gear(_) => Color::WHITE,
            Product::Mount(_) => super::quality(6),
            Product::Look(_) => VIOLET,
            Product::Tome(..) => GOLD,
        },
        Color::BLACK,
    ))
    .with_children(|c| {
        let n = f.at(1., 1., 38., 38.);
        let id = match item {
            Product::Gear(piece) => piece.visual(a.hero().race).display,
            Product::Look(i) => perks::LOOKS[i].display,
            Product::Tome(kind, _) => {
                c.spawn((
                    n,
                    ImageNode::default(),
                    hud::SpellIcon(kind.icon()),
                    FocusPolicy::Pass,
                ));
                return;
            }
            Product::Mount(i) => {
                c.spawn((
                    n,
                    ImageNode::default(),
                    hud::SpellIcon(mounts::spell(i)),
                    FocusPolicy::Pass,
                ));
                return;
            }
        };
        if let Some(icons) = icons {
            icons.item(c, n, id, true);
        }
    });
}

fn confirm(
    root: &mut ChildSpawnerCommands,
    t: Theme,
    f: Layout,
    order: Order,
    a: &AccountSave,
    icons: &mut Option<Icons>,
) {
    let u = f.unit;
    let w = f.width.min(490.);
    let h = 252.;
    let mid = f.origin + Vec2::new(f.width, f.height) * u * 0.5;
    let item = order.product;
    root.spawn(frame(
        at(mid.x - w * u * 0.5, mid.y - h * u * 0.5, w * u, h * u),
        GOLD,
        DARK,
    ))
    .with_children(|p| {
        t.center(
            p,
            f.at(10., 6., w - 20., 36.),
            t.t("Confirm purchase", "确认购买"),
            21. * u,
            GOLD,
        );
        line(p, f.at(15., 44., w - 30., 1.), EDGE);
        picture(p, f, f.at(18., 55., 42., 42.), item, a, icons);
        t.label(
            p,
            f.at(70., 49., w - 86., 30.),
            item.name(a, t.lang),
            18. * u,
            Color::WHITE,
        );
        t.label(
            p,
            f.at(70., 77., w - 86., 24.),
            item.source(t.lang),
            14. * u,
            MUTE,
        );
        let cost = item.price();
        let summary = if t.lang.zh() {
            format!(
                "消耗 {cost} 远征币    ·    余额 {} → {}",
                a.gold,
                a.gold.saturating_sub(cost)
            )
        } else {
            format!(
                "{cost} expedition coins    ·    Balance {} → {}",
                a.gold,
                a.gold.saturating_sub(cost)
            )
        };
        t.center(
            p,
            f.at(10., 105., w - 20., 32.),
            &summary,
            fitted(&summary, w - 20., 16.) * u,
            GOLD,
        );
        t.center(
            p,
            f.at(14., 139., w - 28., 42.),
            match item {
                Product::Tome(..) => t.t(
                    "Permanent for all heroes from the next new run. Each rank costs more.",
                    "下次新开局起永久生效，全职业共享，每阶价格递增。",
                ),
                Product::Gear(piece) if piece.signature() => t.t(
                    "Common quality. Earn legendary at Heroic V in its home region.",
                    "白色普通品质入库。原产地英雄 V 可升为传说橙。",
                ),
                Product::Gear(_) => t.t(
                    "Common quality. Earn epic at Heroic III in its home region.",
                    "白色普通品质入库。原产地英雄 III 可升为史诗紫。",
                ),
                _ => t.t(
                    "Unlock this appearance for all eligible heroes.",
                    "为全账号符合使用条件的角色解锁。",
                ),
            },
            15. * u,
            PALE,
        );
        let half = (w - 52.) / 2.;
        button(
            p,
            t,
            f.at(16., 186., half, 52.),
            Action::Back,
            t.t("Cancel", "取消"),
            17. * u,
            false,
        );
        button(
            p,
            t,
            f.at(w - 18. - half, 186., half, 52.),
            Action::Confirm(order),
            t.t("Buy", "确认购买"),
            17. * u,
            true,
        );
    });
}

fn message(shop: &Shop, a: &AccountSave, l: Locale) -> (String, Color) {
    match shop.result {
        Some(Ok(item)) => (
            format!("{}  ·  {}", l.text("Collected", "已入库"), item.name(a, l)),
            GREEN,
        ),
        Some(Err(Failure::Unavailable)) => (
            l.text("Offer changed", "已收藏、等级或职业已变化").into(),
            RED,
        ),
        Some(Err(Failure::Short(n))) => (
            format!(
                "{} {n}",
                l.text("Expedition coins needed", "远征币不足，还差")
            ),
            RED,
        ),
        Some(Err(Failure::Save)) => (
            l.text("Save failed. Coins unchanged.", "保存失败，未扣除远征币")
                .into(),
            RED,
        ),
        None => match shop.group {
            Group::Tomes => (
                l.text(
                    "Permanent · price = 5,000 × next rank³",
                    "永久属性 · 价格为 5,000 × 下一等级的三次方",
                )
                .into(),
                GOLD,
            ),
            Group::Armor | Group::Weapons => (
                l.text(
                    "Common quality · upgrade in the region shown",
                    "白色入库 · 原产地挑战升品",
                )
                .into(),
                PALE,
            ),
            _ => (l.text("Shared collection", "全账号共享收藏").into(), PALE),
        },
    }
}

/// Keep both the item title and its source to one line on small landscape panels.
fn fitted(text: &str, width: f32, max: f32) -> f32 {
    let em = text
        .chars()
        .map(|c| if c.is_ascii() { 0.57 } else { 1. })
        .sum::<f32>();
    (width / em.max(1.)).clamp(11., max)
}

fn catalog(
    p: &mut ChildSpawnerCommands,
    t: Theme,
    f: Layout,
    shop: &Shop,
    a: &AccountSave,
    items: &[Product],
    icons: &mut Option<Icons>,
) {
    let (w, u) = (f.width, f.unit);
    let class = t.lang.class(&data::CLASSES[a.active_class]);
    t.label(
        p,
        f.at(13., 3., w * 0.49, 37.),
        format!("{} · {class}", t.t("Quartermaster", "军需官")),
        18. * u,
        GOLD,
    );
    let purse = format!("{} {}", a.gold, t.t("expedition coins", "远征币"));
    t.center(
        p,
        f.at(w * 0.5, 3., w * 0.5 - 90., 36.),
        &purse,
        fitted(&purse, w * 0.5 - 90., 16.) * u,
        GOLD,
    );
    button(
        p,
        t,
        f.at(w - 83., 3., 76., 38.),
        Action::Back,
        t.t("Close", "关闭"),
        15. * u,
        false,
    );
    let tab = (w - 16.) / 5.;
    for (i, (group, name)) in [
        (Group::Armor, t.t("Armor", "套装防具")),
        (Group::Weapons, t.t("Weapons", "毕业神兵")),
        (Group::Mounts, t.t("Mounts", "坐骑")),
        (Group::Looks, t.t("Looks", "外观")),
        (Group::Tomes, t.t("Stat Tomes", "属性秘典")),
    ]
    .into_iter()
    .enumerate()
    {
        button(
            p,
            t,
            f.at(8. + tab * i as f32, 44., tab - 3., 39.),
            Action::Tab(group),
            name,
            16. * u,
            shop.group == group,
        );
    }
    if shop.group == Group::Armor {
        let step = (w - 16.) / TIERS as f32;
        for (i, name) in TIER_NAMES.into_iter().enumerate() {
            let name = text(t.lang, name);
            button(
                p,
                t,
                f.at(8. + i as f32 * step, 86., step - 3., 37.),
                Action::Tier(i),
                name,
                fitted(name, step - 7., 14.) * u,
                shop.tier == i,
            );
        }
    }
    let stride = (w - 16.) / f.cols as f32;
    for (i, &item) in items
        .iter()
        .skip(f.page * f.capacity)
        .take(f.capacity)
        .enumerate()
    {
        let (x, y) = (
            8. + (i % f.cols) as f32 * stride,
            f.top + (i / f.cols) as f32 * ROW,
        );
        let order = Order {
            class: a.active_class,
            product: item,
        };
        p.spawn((
            menu::button_frame(f.at(x, y, stride - 4., 52.), false),
            Action::Select(order),
        ))
        .with_children(|b| {
            picture(b, f, f.at(4., 4., 42., 42.), item, a, icons);
            let text_width = stride - 148.;
            let name = item.name(a, t.lang);
            let source = item.source(t.lang);
            t.label(
                b,
                f.at(53., 1., text_width, 26.),
                &name,
                fitted(&name, text_width, 16.) * u,
                Color::WHITE,
            );
            t.label(
                b,
                f.at(53., 25., text_width, 23.),
                &source,
                fitted(&source, text_width, 13.) * u,
                MUTE,
            );
            let price = item.price();
            let amount = format!("{price} {}", t.t("EC", "币"));
            t.center(
                b,
                f.at(stride - 94., 0., 86., 50.),
                &amount,
                fitted(&amount, 86., 14.) * u,
                if price <= a.gold { GOLD } else { RED },
            );
        });
    }
    if items.is_empty() {
        t.center(
            p,
            f.at(10., f.top, w - 20., f.height - f.top - FOOTER),
            t.t("Collection complete", "这一组已全部收藏"),
            18. * u,
            GREEN,
        );
    }
    let y = f.height - FOOTER;
    let (status, col) = message(shop, a, t.lang);
    let (x, room) = if f.pages > 1 {
        if f.page > 0 {
            button(
                p,
                t,
                f.at(8., y, 78., 42.),
                Action::Page(f.page - 1),
                t.t("Prev", "上一页"),
                14. * u,
                false,
            );
        }
        if f.page + 1 < f.pages {
            button(
                p,
                t,
                f.at(w - 88., y, 78., 42.),
                Action::Page(f.page + 1),
                t.t("Next", "下一页"),
                14. * u,
                false,
            );
        }
        (90., w - 180.)
    } else {
        (10., w - 20.)
    };
    let caption = if f.pages > 1 {
        format!("{} / {}   ·   {status}", f.page + 1, f.pages)
    } else {
        status
    };
    t.center(
        p,
        f.at(x, y, room, 42.),
        &caption,
        fitted(&caption, room, 15.) * u,
        col,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut cmd: Commands,
    roots: Query<Entity, With<Popup>>,
    shop: Res<Shop>,
    focus: Res<UiFocus>,
    a: Res<AccountSave>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    scale: Res<UiScale>,
    windows: Query<&Window, With<PrimaryWindow>>,
    ui: Res<touch::TouchUi>,
    mut images: ResMut<Assets<Image>>,
    assets: Option<ResMut<benilla_assets::WorldAssets>>,
    items: Option<Res<crate::entities::ItemDisplays>>,
    mut previous: Local<Option<(Vec2, f32, bool, bool)>>,
) {
    if !focus.shopping {
        if previous.take().is_some() {
            for e in &roots {
                cmd.entity(e).try_despawn();
            }
        }
        return;
    }
    let Ok(win) = windows.single() else {
        return;
    };
    let key = (
        win.size(),
        scale.0,
        ui.mobile_layout(),
        assets.is_some() && items.is_some(),
    );
    if *previous == Some(key) && !shop.is_changed() && !lang.is_changed() && !a.is_changed() {
        return;
    }
    *previous = Some(key);
    for e in &roots {
        cmd.entity(e).try_despawn();
    }
    let mut assets = assets;
    let mut icons = items
        .as_ref()
        .zip(assets.as_deref_mut())
        .map(|(cat, assets)| Icons {
            items: &cat.catalog,
            assets,
            images: &mut images,
        });
    let products = stock(&a, shop.group, shop.tier);
    let f = Layout::new(key.0, key.1, key.2, &shop, products.len());
    let t = Theme::new(*lang, &fonts);
    cmd.spawn((
        Popup,
        GlobalZIndex(730),
        Interaction::default(),
        FocusPolicy::Block,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::srgba(0., 0., 0., 0.8)),
    ))
    .with_children(|root| {
        if let Some(order) = shop.pending {
            confirm(root, t, f, order, &a, &mut icons);
        } else {
            root.spawn(frame(
                at(f.origin.x, f.origin.y, f.width * f.unit, f.height * f.unit),
                GOLD,
                DARK,
            ))
            .with_children(|p| catalog(p, t, f, &shop, &a, &products, &mut icons));
        }
    });
}

#[cfg(test)]
mod tests;
