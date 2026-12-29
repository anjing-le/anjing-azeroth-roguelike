//! The Survivors lobby. The page body and data adapters are the boundary with progression plugins.
//! Keep the normal in-world player and camera for both the lobby and the dressing room.
#[path = "armory_ui.rs"]
mod armory_ui;
pub(in crate::survivors) use armory_ui::{traits as race_traits, Room};
#[path = "dps.rs"]
mod dps;
pub(super) use dps::top_skill;
#[path = "options_ui.rs"]
mod options_ui;
pub(super) use options_ui::Options;

use super::{
    data::{self, ClassDef},
    hero::Hero,
    hud::{self, MenuRoot, SpellIcon, UiArt},
    i18n::{self, HudFont, Locale},
    panel::{GOLD, GREEN, MUTE, PALE},
    profile::{AccountSave, HeroProfile},
    settings::{SurvivorsSettings, UiFocus},
    skin::Skin,
    units::{GearDisplays, GEAR_SLOTS},
    Phase, Rng, Run, Selection,
};
use crate::glue::{
    art::{class_tc, race_tc, tc_rect, GlueArt},
    widgets::{abs, glue_button, GlueBtnKind},
    GlueClicks,
};
use bevy::{prelude::*, ui::FocusPolicy, window::PrimaryWindow};

const EDGE: Color = Color::srgb(0.50, 0.364, 0.175);
const DARK: Color = Color::srgba(0.034, 0.026, 0.022, 0.95);
const LINE: Color = Color::srgba(0.61, 0.44, 0.19, 0.55);
const RED: Color = Color::srgb(1., 0.44, 0.29);
const PAGE: usize = 8;
const SIDE: f32 = 298.;
const PANEL_H: f32 = 586.;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum ArmoryTab {
    Character,
    Collection,
    Drops,
    Codex,
    Talents,
    Achievements,
    Rewards,
    Mounts,
}
impl ArmoryTab {
    const ALL: [Self; 8] = [
        Self::Character,
        Self::Collection,
        Self::Drops,
        Self::Codex,
        Self::Talents,
        Self::Achievements,
        Self::Rewards,
        Self::Mounts,
    ];
    fn nav_label(self, lang: Locale, touch: bool) -> &'static str {
        if !touch || lang.zh() {
            return self.label(lang);
        }
        match self {
            Self::Character => "Hero",
            Self::Collection => "Gear",
            Self::Drops => "Loot",
            Self::Achievements => "Feats",
            _ => self.label(lang),
        }
    }
    fn label(self, lang: Locale) -> &'static str {
        match self {
            Self::Character => lang.text("Character", "角色"),
            Self::Collection => lang.text("Collection", "收藏"),
            Self::Drops => lang.text("Loot table", "掉落表"),
            Self::Codex => lang.text("Codex", "图鉴"),
            Self::Talents => lang.text("Talents", "天赋"),
            Self::Achievements => lang.text("Achievements", "成就"),
            Self::Rewards => lang.text("Rewards", "奖励"),
            Self::Mounts => lang.text("Mounts", "坐骑"),
        }
    }
}

/// Listen for Added<ArmoryTabBody>. Children are disposed together when the active tab changes.
#[derive(Component, Debug, Clone, Copy)]
pub(super) struct ArmoryTabBody(pub ArmoryTab);
#[derive(Component)]
struct EmptyTab;
#[derive(Component)]
pub(super) struct RegionList;

/// Supplied by the campaign before the saved selection is restored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LobbyZone {
    pub map: usize,
    pub unlocked: bool,
    /// Seconds from run start and an English roster key.
    pub timeline: Vec<(u32, &'static str)>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct LobbyDifficulty {
    pub key: String,
    pub en: String,
    pub zh: String,
    pub unlocked: bool,
    pub cleared: bool,
}
#[derive(Resource, Default, PartialEq, Eq)]
pub(super) struct LobbyCatalog {
    pub zones: Vec<LobbyZone>,
    pub difficulties: Vec<LobbyDifficulty>,
}

#[derive(Resource, Default)]
pub(super) struct DifficultyPick(pub String);
impl LobbyCatalog {
    fn rows(&self) -> Vec<LobbyZone> {
        self.zones
            .iter()
            .filter(|z| z.map < data::MAPS.len())
            .cloned()
            .collect()
    }
    /// Return a playable zone and its page. If every row is locked, keep the current
    /// selection for inspection and let both entry controls remain disabled.
    fn resolve_map(&self, wanted: usize) -> (usize, usize) {
        let rows = self.rows();
        let index = rows
            .iter()
            .position(|z| z.map == wanted && z.unlocked)
            .or_else(|| rows.iter().position(|z| z.unlocked))
            .or_else(|| rows.iter().position(|z| z.map == wanted));
        index.map_or((wanted, 0), |i| (rows[i].map, i / PAGE))
    }
    pub(super) fn available(&self, map: usize) -> bool {
        map < data::MAPS.len()
            && (self.difficulties.is_empty() || self.difficulties.iter().any(|d| d.unlocked))
            && self.zones.iter().any(|z| z.map == map && z.unlocked)
    }
}
#[allow(dead_code)]
fn level_range(map: usize) -> (u32, u32) {
    let r = data::roster(map);
    let mut levels = r.enemies.iter().chain(&r.bosses).map(|e| e.level);
    let first = levels.next().unwrap_or(1);
    levels.fold((first, first), |(lo, hi), v| (lo.min(v), hi.max(v)))
}

#[derive(Resource, Default)]
pub(super) struct Lobby {
    pub daily_open: bool,
    today: super::daily::Challenge,
    tab: Option<ArmoryTab>,
    page: usize,
    difficulty_open: bool,
}
#[derive(Resource, Default)]
struct OutfitIcons([Option<Handle<Image>>; 9]);
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum MenuAction {
    Race(u8),
    Sex(u8),
    Class(usize),
    Map(usize),
    Language,
    Randomize,
    Enter,
    Train,
    Daily,
    StartDaily,
    Continue,
    Home,
    Tab(ArmoryTab),
    Page(bool),
    Rotate(i8),
    Dial(usize, i8),
    Name,
    RandomName,
    Options,
    Difficulty,
    ChooseDifficulty(usize),
}
#[derive(Component)]
struct Hot(Color);
#[derive(Component)]
struct HoverSpell(&'static data::AbilityDef);
#[derive(Component)]
struct PoolTip;
#[derive(Component)]
pub(super) struct DragPreview;
#[derive(Component)]
struct EditLabel;
#[derive(Component)]
struct MenuBuilt;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Lobby>()
        .init_resource::<LobbyCatalog>()
        .init_resource::<OutfitIcons>()
        .insert_resource(DifficultyPick("normal".into()))
        .add_plugins((armory_ui::plugin, options_ui::plugin, dps::plugin))
        .add_systems(
            Update,
            (
                super::zones::refresh.run_if(in_state(Phase::Menu)),
                restore_pick,
                refresh_day.run_if(in_state(Phase::Menu)),
                menu_clicks,
            )
                .chain()
                .after(hud::refresh_menu)
                .before(hud::menu_preview),
        )
        .add_systems(
            Update,
            (ready_art, outfit_icons, build_menu)
                .chain()
                .after(hud::menu_preview)
                .before(hud::fill_icons),
        )
        .add_systems(
            Update,
            (highlights, empty_tabs, pool_tooltip).after(build_menu),
        );
}

fn refresh_day(mut lobby: ResMut<Lobby>, time: Res<Time<Real>>, mut last: Local<Option<u64>>) {
    let sec = time.elapsed().as_secs();
    if !lobby.daily_open || *last == Some(sec) {
        return;
    }
    *last = Some(sec);
    let day = super::daily::today();
    if day != lobby.today.day {
        lobby.today = super::daily::Challenge::for_day(day);
    }
}

/// AccountSave migrates a legacy pick. A new run never changes a different class's appearance.
fn restore_pick(
    catalog: Option<Res<crate::entities::CharCreate>>,
    mut account: ResMut<AccountSave>,
    mut selection: ResMut<Selection>,
    zones: Res<LobbyCatalog>,
    phase: Res<State<Phase>>,
    mut lobby: ResMut<Lobby>,
    mut done: Local<bool>,
    mut difficulty: ResMut<DifficultyPick>,
) {
    if *phase.get() != Phase::Menu {
        return;
    }
    let Some(catalog) = catalog else {
        return;
    };
    let entering = !*done || phase.is_changed();
    if !*done {
        account.validate_looks(&catalog.0);
        selection.restore(&account, &catalog);
        *done = true;
    } else if !zones.is_changed() && !phase.is_changed() {
        return;
    }
    let (map, page) = zones.resolve_map(selection.map);
    if map != selection.map {
        selection.map = map;
        account.active_map = map;
        selection.version += 1;
    }
    if entering {
        selection.stage = map;
    }
    let preferred = zones
        .difficulties
        .iter()
        .find(|d| d.key == difficulty.0 && d.unlocked)
        .or_else(|| zones.difficulties.iter().find(|d| d.unlocked))
        .map_or("normal", |d| d.key.as_str());
    if preferred != difficulty.0 {
        difficulty.0 = preferred.into();
    }
    if entering || lobby.tab.is_none() {
        lobby.page = page;
        lobby.difficulty_open = false;
    }
    if entering {
        lobby.daily_open = false;
        lobby.tab = None;
    }
}

#[allow(clippy::too_many_arguments)]
fn menu_clicks(
    clicks: Res<GlueClicks>,
    actions: Query<(Entity, &MenuAction)>,
    phase: Res<State<Phase>>,
    mut lang: ResMut<Locale>,
    fonts: Res<HudFont>,
    mut focus: ResMut<UiFocus>,
    catalog: Option<Res<crate::entities::CharCreate>>,
    mut account: ResMut<AccountSave>,
    mut selection: ResMut<Selection>,
    mut run: ResMut<Run>,
    mut rng: ResMut<Rng>,
    mut next: ResMut<NextState<Phase>>,
    mut lobby: ResMut<Lobby>,
    zones: Res<LobbyCatalog>,
    mut difficulty: ResMut<DifficultyPick>,
    (mut room, mut options, mut saves): (
        ResMut<armory_ui::Room>,
        ResMut<options_ui::Options>,
        ResMut<super::resume::Store>,
    ),
) {
    if *phase.get() != Phase::Menu || focus.modal {
        return;
    }
    let Some(action) = actions
        .iter()
        .find_map(|(e, a)| clicks.hit(e).then_some(*a))
    else {
        return;
    };
    let Some(catalog) = catalog else {
        return;
    };
    if focus.typing && action != MenuAction::Name {
        room.finish(&mut account, &mut focus, true);
    }
    if action != MenuAction::Difficulty && lobby.difficulty_open {
        lobby.difficulty_open = false;
    }
    if !matches!(action, MenuAction::Daily | MenuAction::StartDaily) && lobby.daily_open {
        lobby.daily_open = false;
    }
    match action {
        MenuAction::Daily => {
            lobby.today = super::daily::Challenge::default();
            lobby.daily_open = !lobby.daily_open;
        }
        MenuAction::StartDaily => {
            let day = super::daily::Challenge::default();
            if day != lobby.today {
                lobby.today = day;
                return;
            }
            if lobby.daily_open && hud::start_run(&mut run, &mut selection) {
                day.start(&mut run, &mut rng);
                selection.map = day.map();
                selection.stage = selection.map;
                selection.version += 1;
                lobby.daily_open = false;
                next.set(Phase::Playing);
            }
        }
        MenuAction::Language => lang.toggle(&fonts),
        MenuAction::Options => options.open(&mut focus),
        MenuAction::Tab(tab) => lobby.tab = (lobby.tab != Some(tab)).then_some(tab),
        MenuAction::Home => lobby.tab = None,
        MenuAction::Difficulty => lobby.difficulty_open = !lobby.difficulty_open,
        MenuAction::ChooseDifficulty(i) => {
            if let Some(d) = zones.difficulties.get(i).filter(|d| d.unlocked) {
                difficulty.0 = d.key.clone();
            }
        }
        MenuAction::Page(forward) => {
            let pages = zones.rows().len().div_ceil(PAGE).max(1);
            lobby.page = (lobby.page + if forward { 1 } else { pages - 1 }) % pages;
        }
        MenuAction::Map(i) => {
            if zones.available(i) && selection.map != i {
                account.active_map = i;
                selection.map = i;
                selection.version += 1;
            }
        }
        MenuAction::Continue => {
            if saves.request(
                &catalog,
                &mut account,
                &mut selection,
                &mut difficulty,
                &mut run,
            ) {
                run.fresh = false;
                next.set(Phase::Playing);
            }
        }
        MenuAction::Train => {
            if hud::start_run(&mut run, &mut selection) {
                run.training = true;
                selection.map = if matches!(run.race, 2 | 5 | 6 | 8) {
                    24
                } else {
                    23
                };
                selection.stage = selection.map;
                selection.version += 1;
                next.set(Phase::Playing);
            }
        }
        MenuAction::Enter => {
            if zones.available(selection.map) && hud::start_run(&mut run, &mut selection) {
                next.set(Phase::Playing);
            }
        }
        MenuAction::Class(i) => {
            if i < data::CLASSES.len() {
                account.active_class = i;
                selection.restore(&account, &catalog);
            }
        }
        other => room.edit(
            other,
            &mut account,
            &mut selection,
            &catalog,
            &mut rng,
            &mut focus,
            *lang,
        ),
    }
}

/// A compact canvas keeps the three columns aligned on 4:3 and ultrawide displays alike.
#[derive(Clone, Copy)]
struct Theme<'a> {
    art: &'a GlueArt,
    lang: Locale,
    fonts: &'a HudFont,
}
impl Theme<'_> {
    fn t<'a>(&self, en: &'a str, zh: &'a str) -> &'a str {
        self.lang.text(en, zh)
    }
    fn f(&self) -> &Handle<Font> {
        self.fonts.get(self.lang)
    }
    fn font_for(&self, s: &str) -> &Handle<Font> {
        if self.fonts.has_zh && s.chars().any(|c| c >= '\u{2e80}') {
            &self.fonts.zh
        } else {
            self.f()
        }
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Node {
    abs(1., x, y, w, h)
}
fn center(mut node: Node) -> Node {
    node.align_items = AlignItems::Center;
    node.justify_content = JustifyContent::Center;
    node
}
fn fill() -> Node {
    crate::glue::widgets::overlay()
}
fn frame(node: Node) -> impl Bundle {
    let skin = match (node.width, node.height) {
        (Val::Px(w), Val::Px(h)) if h > 285. && w >= SIDE => Skin::Dialog,
        (_, Val::Px(h)) if h >= 48. => Skin::Panel,
        _ => Skin::Tooltip,
    };
    (
        node,
        skin,
        BackgroundColor(DARK),
        BoxShadow::new(Color::srgba(0., 0., 0., 0.7), px(0), px(4), px(1), px(16)),
    )
}
fn line(ui: &mut ChildSpawnerCommands, x: f32, y: f32, w: f32) {
    ui.spawn((rect(x, y, w, 1.), BackgroundColor(LINE), FocusPolicy::Pass));
}
fn label(
    ui: &mut ChildSpawnerCommands,
    t: Theme,
    node: Node,
    s: impl Into<String>,
    size: f32,
    col: Color,
) {
    let s = s.into();
    let f = t.font_for(&s);
    let centered = node.justify_content == JustifyContent::Center;
    ui.spawn((
        Node {
            align_items: AlignItems::Center,
            ..node
        },
        FocusPolicy::Pass,
    ))
    .with_children(|c| {
        if centered {
            c.spawn((hud::centered_bundle(f, s, size, col), FocusPolicy::Pass));
        } else {
            c.spawn((hud::text_bundle(f, s, size, col), FocusPolicy::Pass));
        }
    });
}
fn button<A: Component>(
    ui: &mut ChildSpawnerCommands,
    t: Theme,
    node: Node,
    a: A,
    s: impl Into<String>,
    active: bool,
    size: f32,
) {
    let s = s.into();
    ui.spawn((button_frame(node, active), a))
        .with_children(|c| {
            c.spawn((
                hud::centered_bundle(t.font_for(&s), s, size, if active { GOLD } else { PALE }),
                FocusPolicy::Pass,
            ));
        });
}

/// Shared lobby button, including hover and pressed border feedback. The
/// recommendation button adds the scroll icon beside its label.
pub(super) fn button_frame(node: Node, active: bool) -> impl Bundle {
    let edge = if active { GOLD } else { EDGE };
    (
        Button,
        Skin::Button,
        Hot(edge),
        center(node),
        BackgroundColor(if active {
            Color::srgb(0.21, 0.05, 0.03)
        } else {
            DARK
        }),
        BorderColor::all(edge),
    )
}
fn highlights(mut q: Query<(&Interaction, &Hot, &mut BorderColor), Changed<Interaction>>) {
    for (state, base, mut edge) in &mut q {
        *edge = BorderColor::all(match state {
            Interaction::Pressed => Color::WHITE,
            Interaction::Hovered => GOLD,
            Interaction::None => base.0,
        });
    }
}
fn icon(ui: &mut ChildSpawnerCommands, path: &'static str, node: Node) {
    ui.spawn((
        node,
        ImageNode::default(),
        UiArt::crop(path, [0., 1., 0., 1.]),
        FocusPolicy::Pass,
    ));
}
pub(super) fn atlas(
    ui: &mut ChildSpawnerCommands,
    node: Node,
    sheet: &Option<(Handle<Image>, Vec2)>,
    tc: Option<[f32; 4]>,
) {
    if let (Some((image, size)), Some(tc)) = (sheet, tc) {
        ui.spawn((
            node,
            ImageNode {
                image: image.clone(),
                rect: Some(tc_rect(*size, tc)),
                ..default()
            },
            FocusPolicy::Pass,
        ));
    }
}
fn heading(ui: &mut ChildSpawnerCommands, t: Theme, title: &str) {
    label(
        ui,
        t,
        center(rect(12., 1., SIDE - 24., 33.)),
        title,
        21.,
        GOLD,
    );
    line(ui, 17., 46., SIDE - 36.);
}

fn outfit_icons(
    heroes: Query<Ref<GearDisplays>, With<Hero>>,
    items: Res<crate::items::Items>,
    displays: Option<Res<crate::entities::ItemDisplays>>,
    assets: Option<ResMut<benilla_assets::WorldAssets>>,
    mut images: ResMut<Assets<Image>>,
    mut icons: ResMut<OutfitIcons>,
) {
    let (Ok(set), Some(displays), Some(mut assets)) = (heroes.single(), displays, assets) else {
        return;
    };
    if !set.is_changed() {
        return;
    }
    icons.0 = std::array::from_fn(|i| {
        let entry = set.entries[GEAR_SLOTS[i] as usize];
        let display = items.template_cached(entry)?.display_info_id;
        let icon = displays.catalog.get(display)?.icon.as_ref()?;
        assets.sprite_texture(&format!("{icon}.blp"), &mut images)
    });
}

fn ready_art(
    assets: Option<ResMut<benilla_assets::WorldAssets>>,
    mut art: ResMut<GlueArt>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<crate::glue::add_material::AddUiMaterial>>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    if let Some(mut assets) = assets {
        art.ensure_loaded(&mut assets, &mut images, &mut mats);
        *done = true;
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn build_menu(
    mut commands: Commands,
    roots: Query<(Entity, Has<MenuBuilt>), With<MenuRoot>>,
    win: Query<&Window, With<PrimaryWindow>>,
    phase: Res<State<Phase>>,
    (lang, fonts, art, touch): (
        Res<Locale>,
        Res<HudFont>,
        Res<GlueArt>,
        Res<super::touch::TouchUi>,
    ),
    selection: Res<Selection>,
    account: Res<AccountSave>,
    lobby: Res<Lobby>,
    icons: Res<OutfitIcons>,
    zones: Res<LobbyCatalog>,
    difficulty: Res<DifficultyPick>,
    catalog: Option<Res<crate::entities::CharCreate>>,
    spells: Option<Res<crate::ui_action::Spells>>,
    tabs: Query<(&ArmoryTabBody, &Children)>,
    fallbacks: Query<(), With<EmptyTab>>,
    mut old: Local<Option<(u32, u32, Option<ArmoryTab>, bool)>>,
) {
    if *phase.get() != Phase::Menu {
        return;
    }
    let (Ok((root, built)), Ok(window), Some(catalog), Some(class)) =
        (roots.single(), win.single(), catalog, selection.class_def())
    else {
        return;
    };
    let mobile = touch.mobile_layout();
    let layout = (
        window.physical_width(),
        window.physical_height(),
        lobby.tab,
        mobile,
    );
    if built
        && *old == Some(layout)
        && !phase.is_changed()
        && !lang.is_changed()
        && !art.is_changed()
        && !lobby.is_changed()
        && !selection.is_changed()
    {
        if !zones.is_changed()
            && !difficulty.is_changed()
            && !icons.is_changed()
            && !account.is_changed()
            && !spells.as_ref().is_some_and(|s| s.is_added())
        {
            return;
        }
        // Spending a point or equipping an item must not tear down the active extension's UI.
        if tabs.iter().any(|(tab, children)| {
            tab.0 != ArmoryTab::Character && children.iter().any(|e| !fallbacks.contains(e))
        }) {
            return;
        }
    }
    *old = Some(layout);
    let w = if mobile {
        super::touch::menu_width(window.size())
    } else {
        (window.width() / window.height().max(1.) * 768.).clamp(1100., 1500.)
    };
    let t = Theme {
        lang: *lang,
        fonts: &fonts,
        art: &art,
    };
    let profile = &account.heroes[selection.class.unwrap_or(0)];
    let mut root = commands.entity(root);
    root.despawn_related::<Children>()
        .insert(MenuBuilt)
        .with_children(|full| {
            full.spawn((
                fill(),
                BackgroundGradient::from(LinearGradient::to_right(vec![
                    ColorStop::percent(Color::srgba(0., 0., 0., 0.75), 0.),
                    ColorStop::percent(Color::srgba(0., 0., 0., 0.02), 36.),
                    ColorStop::percent(Color::srgba(0., 0., 0., 0.02), 64.),
                    ColorStop::percent(Color::srgba(0., 0., 0., 0.75), 100.),
                ])),
                FocusPolicy::Pass,
            ));
            let mut canvas = fill();
            if mobile {
                canvas.padding = super::touch::safe_padding(
                    window.size(),
                    super::touch::menu_scale(window.size()),
                );
            }
            full.spawn((center(canvas), FocusPolicy::Pass))
                .with_children(|c| {
                    c.spawn(Node {
                        width: px(w),
                        height: px(768),
                        ..default()
                    })
                    .with_children(|ui| {
                        navigation(ui, t, w, &lobby, mobile);
                        match lobby.tab {
                            None => {
                                ui.spawn(frame(rect(18., 87., SIDE, PANEL_H)))
                                    .with_children(|left| {
                                        class_panel(
                                            left,
                                            t,
                                            &selection,
                                            class,
                                            &zones,
                                            spells.as_deref(),
                                        );
                                    });
                                ui.spawn(rect(SIDE + 25., 87., w - 2. * (SIDE + 25.), PANEL_H))
                                    .with_children(|mid| {
                                        armory_ui::hero_panel(
                                            mid,
                                            t,
                                            w - 2. * (SIDE + 25.),
                                            profile,
                                            class,
                                            &account,
                                            &icons,
                                            false,
                                        );
                                    });
                                ui.spawn((
                                    RegionList,
                                    frame(rect(w - SIDE - 18., 87., SIDE, PANEL_H)),
                                ))
                                .with_children(|right| {
                                    zone_panel(right, t, &zones, &selection, &account, lobby.page);
                                });
                            }
                            Some(tab) => {
                                ui.spawn((ArmoryTabBody(tab), rect(18., 87., w - 36., PANEL_H)))
                                    .with_children(|body| {
                                        if tab == ArmoryTab::Character {
                                            armory_ui::appearance(
                                                body,
                                                t,
                                                w - 36.,
                                                &account,
                                                &catalog.0,
                                                &icons,
                                            );
                                        } else {
                                            fallback(body, t, tab, &account);
                                        }
                                    });
                            }
                        }
                        footer(ui, t, w, &selection, &lobby, &zones, &difficulty, mobile);
                        if lobby.daily_open && lobby.tab.is_none() {
                            daily_panel(ui, t, w, &lobby.today, &account);
                        }
                    });
                });
        });
}

fn navigation(ui: &mut ChildSpawnerCommands, t: Theme, w: f32, lobby: &Lobby, touch: bool) {
    let (top_y, bar_h, y, h) = if touch {
        (1., 81., 3., 73.)
    } else {
        (12., 62., 12., 36.)
    };
    ui.spawn(frame(rect(18., top_y, w - 36., bar_h)))
        .with_children(|top| {
            let inset = if touch { 12. } else { 0. };
            top.spawn((
                Button,
                MenuAction::Home,
                rect(10., 6., 160., 48. + 2. * inset),
            ))
            .with_children(|brand| {
                label(
                    brand,
                    t,
                    center(rect(0., inset, 156., 30.)),
                    t.t("AZEROTH", "艾泽拉斯"),
                    23.,
                    GOLD,
                );
                label(
                    brand,
                    t,
                    center(rect(0., inset + 29., 156., 17.)),
                    t.t("S U R V I V O R S", "幸 存 者"),
                    12.,
                    PALE,
                );
            });
            let step = (w - 36. - 180. - 212.) / ArmoryTab::ALL.len() as f32;
            for (i, tab) in ArmoryTab::ALL.into_iter().enumerate() {
                let x = 175. + step * i as f32;
                let selected = lobby.tab == Some(tab);
                let size = if touch && t.lang.zh() {
                    25.
                } else if touch {
                    (step * 0.20).min(22.)
                } else if t.lang.zh() {
                    16.
                } else if tab == ArmoryTab::Achievements && step < 119. {
                    (step * 0.115).clamp(9., 12.)
                } else if step < 100. {
                    12.
                } else {
                    14.
                };
                top.spawn((
                    button_frame(rect(x, y, step - 5., h), selected),
                    MenuAction::Tab(tab),
                ))
                .insert(Skin::Tab(selected))
                .with_child((
                    hud::centered_bundle(
                        t.f(),
                        tab.nav_label(t.lang, touch),
                        size,
                        if selected { GOLD } else { PALE },
                    ),
                    FocusPolicy::Pass,
                ));
                if selected {
                    line(top, x + 4., y + h + 2., step - 13.);
                }
            }
            let mut lang = t;
            if t.fonts.has_zh {
                lang.lang = Locale::Zh;
            }
            button(
                top,
                lang,
                rect(w - 245., y, if touch { 94. } else { 117. }, h),
                MenuAction::Language,
                if touch && t.fonts.has_zh {
                    "中文/EN"
                } else if touch {
                    "English"
                } else {
                    t.fonts.toggle_text()
                },
                false,
                if touch {
                    20.
                } else if t.fonts.has_zh {
                    14.
                } else {
                    11.
                },
            );
            button(
                top,
                t,
                if touch {
                    rect(w - 145., y, 97., h)
                } else {
                    rect(w - 120., y, 70., h)
                },
                MenuAction::Options,
                t.t("Options", "选项"),
                false,
                if touch { 22. } else { 14. },
            );
        });
}

fn class_intro(c: &ClassDef, lang: Locale) -> &'static str {
    match c.id {
        1 => lang.text(
            "Cleave through the front line and retaliate against attackers.",
            "以顺劈斩撕开前排，用反击风暴迎战围攻的敌人。",
        ),
        2 => lang.text(
            "Stand your ground with holy magic, healing and protection.",
            "以圣光守护自身，在奉献的范围内消灭敌人。",
        ),
        3 => lang.text(
            "Kite enemies with traps and volleys of arrows.",
            "用陷阱牵制追兵，在移动中向敌群倾泻箭雨。",
        ),
        4 => lang.text(
            "Strike quickly, evade danger and bleed enemies dry.",
            "以快速近战和流血消耗敌人，在包围中寻找脱身机会。",
        ),
        5 => lang.text(
            "Drain life with shadow magic and ward yourself with shields.",
            "以暗影汲取生命，用护盾与治疗抵御持续围攻。",
        ),
        7 => lang.text(
            "Call down lightning and control the field with totems.",
            "召唤闪电和图腾，封锁敌人接近你的路线。",
        ),
        8 => lang.text(
            "Freeze the pack, then blast it with arcane magic and fire.",
            "用寒冰控制追兵，以奥术和烈焰轰击密集的敌群。",
        ),
        9 => lang.text(
            "Spread curses and drain life as damage builds over time.",
            "散播诅咒与腐蚀，在持续伤害中汲取敌人的生命。",
        ),
        _ => lang.text(
            "Root enemies and call down the power of the stars.",
            "借助自然之力缠住追兵，召唤星火击溃敌人。",
        ),
    }
}

fn class_panel(
    ui: &mut ChildSpawnerCommands,
    t: Theme,
    sel: &Selection,
    class: &'static ClassDef,
    zones: &LobbyCatalog,
    spells: Option<&crate::ui_action::Spells>,
) {
    heading(ui, t, t.t("Class", "职业"));
    for (i, c) in data::CLASSES.iter().enumerate() {
        let active = sel.class == Some(i);
        let col = hud::rgb(c.color);
        let edge = if active { col.mix(&GOLD, 0.4) } else { LINE };
        ui.spawn((
            Button,
            MenuAction::Class(i),
            Hot(edge),
            Node {
                border: UiRect::all(px(if active { 2. } else { 1. })),
                border_radius: BorderRadius::all(px(6.)),
                ..rect(
                    17. + (i % 3) as f32 * 89.,
                    54. + (i / 3) as f32 * 76.,
                    84.,
                    71.,
                )
            },
            BorderColor::all(edge),
            BackgroundColor(if active {
                col.with_alpha(0.24)
            } else {
                Color::srgba(0.04, 0.03, 0.03, 0.72)
            }),
            BoxShadow::new(
                if active { col.with_alpha(0.55) } else { Color::NONE },
                px(0.),
                px(0.),
                px(1.),
                px(10.),
            ),
        ))
        .with_children(|b| {
            atlas(b, rect(17., 3., 48., 48.), &t.art.classes, class_tc(c.id));
            label(
                b,
                t,
                center(rect(0., 51., 82., 18.)),
                t.lang.class(c),
                12.5,
                if active { GOLD } else { col },
            );
        });
    }
    let stats = Run { class, ..default() }.stats();
    line(ui, 17., 287., SIDE - 36.);
    label(
        ui,
        t,
        rect(19., 292., SIDE - 38., 26.),
        t.lang.class(class),
        20.,
        hud::rgb(class.color),
    );
    label(
        ui,
        t,
        rect(19., 319., SIDE - 40., 40.),
        class_intro(class, t.lang),
        13.,
        PALE,
    );
    let first = data::ability(class.start);
    let open = zones.rows().iter().filter(|r| r.unlocked).count();
    let all_zones = zones.rows().len();
    for (idx, (cap, val)) in [
        (t.t("Health", "生命值"), format!("{:.0}", stats.max_hp)),
        (
            t.t("Starter", "初始技能"),
            hud::ability_name(first, spells, t.lang),
        ),
        (t.t("Zones", "已开放区域"), format!("{open}/{all_zones}")),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 16. + idx as f32 * 90.;
        ui.spawn((
            Node {
                border: UiRect::all(px(1.)),
                border_radius: BorderRadius::all(px(5.)),
                ..rect(x, 366., 85., 54.)
            },
            BackgroundColor(Color::srgba(0.05, 0.04, 0.04, 0.78)),
            BorderColor::all(LINE.with_alpha(0.55)),
        ))
        .with_children(|card| {
            label(card, t, rect(6., 4., 73., 16.), cap, 11., MUTE);
            label(card, t, rect(6., 22., 73., 26.), val, 13.5, GOLD);
        });
    }
    line(ui, 17., 429., SIDE - 36.);
    label(
        ui,
        t,
        rect(19., 434., SIDE - 40., 24.),
        format!("{}   ·   {}", t.t("Spell Pool", "法术池"), class.pool.len()),
        15.,
        GOLD,
    );
    let cols = class.pool.len().div_ceil(2).max(5);
    let pitch = 264. / cols as f32;
    let d = pitch.min(46.) - 5.;
    for (i, key) in class.pool.iter().enumerate() {
        let def = data::ability(key);
        let edge = if first.key == *key { GOLD } else { EDGE };
        ui.spawn((
            HoverSpell(def),
            Interaction::default(),
            Hot(edge),
            BorderColor::all(edge),
            BackgroundColor(Color::BLACK),
            Node {
                border: UiRect::all(px(1)),
                ..rect(
                    16. + (i % cols) as f32 * pitch + (pitch - d) * 0.5,
                    469. + (i / cols) as f32 * 48.,
                    d,
                    d,
                )
            },
        ))
        .with_children(|b| {
            b.spawn((
                SpellIcon(def.spell),
                ImageNode::default(),
                fill(),
                FocusPolicy::Pass,
            ));
        });
    }
}

fn zone_panel(
    ui: &mut ChildSpawnerCommands,
    t: Theme,
    catalog: &LobbyCatalog,
    sel: &Selection,
    account: &AccountSave,
    page: usize,
) {
    heading(ui, t, t.t("Zones", "区域"));
    let rows = catalog.rows();
    let count = rows.len().div_ceil(PAGE).max(1);
    for (i, z) in rows.iter().skip(page * PAGE).take(PAGE).enumerate() {
        let cur = sel.map == z.map;
        let edge = if cur { GOLD } else { Color::NONE };
        let color = if !z.unlocked {
            MUTE
        } else if cur {
            GOLD
        } else {
            PALE
        };
        let cleared_rank = super::gear::loot_table::ZONES
            .iter()
            .find(|zd| zd.name.0 == data::MAPS[z.map].name)
            .and_then(|zd| account.max_heroic_by_zone.get(zd.key).copied());
        ui.spawn((
            Button,
            MenuAction::Map(z.map),
            Hot(edge),
            BorderColor::all(edge),
            Node {
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4.)),
                ..rect(14., 54. + i as f32 * 34., SIDE - 30., 32.)
            },
            BackgroundColor(if cur {
                Color::srgba(0.49, 0.25, 0.06, 0.65)
            } else {
                Color::srgba(0., 0., 0., if i % 2 == 0 { 0.42 } else { 0.18 })
            }),
        ))
        .with_children(|b| {
            label(
                b,
                t,
                rect(10., 0., 178., 30.),
                t.lang.map(&data::MAPS[z.map]),
                14.5,
                color,
            );
            if !z.unlocked {
                label(
                    b,
                    t,
                    Node {
                        justify_content: JustifyContent::FlexEnd,
                        ..rect(191., 0., 65., 30.)
                    },
                    t.t("Locked", "未解锁"),
                    12.5,
                    RED,
                );
            } else if super::zones::hall(z.map) {
                label(
                    b,
                    t,
                    Node {
                        justify_content: JustifyContent::FlexEnd,
                        ..rect(191., 0., 65., 30.)
                    },
                    t.t("Endless", "无尽"),
                    12.5,
                    GOLD,
                );
            } else {
                // 6 completion dots (Normal + Heroic I..V) matching Azeroth Survivors zone list.
                b.spawn(Node {
                    column_gap: px(4.),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::FlexEnd,
                    ..rect(184., 0., 74., 30.)
                })
                .with_children(|dots| {
                    for rank in 0u8..6 {
                        let done = cleared_rank.is_some_and(|c| c >= rank);
                        dots.spawn((
                            Node {
                                width: px(8.),
                                height: px(8.),
                                border_radius: BorderRadius::MAX,
                                border: UiRect::all(px(1.)),
                                ..default()
                            },
                            BackgroundColor(if done {
                                if rank == 0 {
                                    GOLD
                                } else {
                                    Color::srgb(0.95, 0.36, 0.20)
                                }
                            } else {
                                Color::srgba(0.28, 0.26, 0.24, 0.65)
                            }),
                            BorderColor::all(if done {
                                GOLD.with_alpha(0.75)
                            } else {
                                Color::srgba(1., 1., 1., 0.14)
                            }),
                        ));
                    }
                });
            }
        });
    }
    if count > 1 {
        button(
            ui,
            t,
            rect(69., 332., 33., 26.),
            MenuAction::Page(false),
            "<",
            false,
            16.,
        );
        button(
            ui,
            t,
            rect(195., 332., 33., 26.),
            MenuAction::Page(true),
            ">",
            false,
            16.,
        );
        label(
            ui,
            t,
            center(rect(104., 332., 89., 26.)),
            format!("{} / {count}", page + 1),
            14.,
            PALE,
        );
    }
    line(ui, 17., 369., SIDE - 36.);
    icon(
        ui,
        r"Interface\Icons\INV_Misc_PocketWatch_01",
        rect(18., 381., 23., 23.),
    );
    label(
        ui,
        t,
        rect(48., 379., 110., 27.),
        t.t("Boss timeline", "首领时间轴"),
        16.,
        GOLD,
    );
    label(
        ui,
        t,
        Node {
            justify_content: JustifyContent::FlexEnd,
            ..rect(156., 379., 122., 27.)
        },
        t.lang.zone(sel.map_def()),
        12.,
        MUTE,
    );
    if super::zones::hall(sel.map) {
        let boss = data::roster(sel.map).bosses.last().unwrap();
        label(
            ui,
            t,
            rect(20., 414., SIDE - 36., 31.),
            t.t(boss.name, i18n::boss(boss.name)),
            17.,
            GOLD,
        );
        let desc = if sel.map == super::zones::ONYXIA_LAIR {
            t.t(
                "Hidden boss lair (unlocks after Blackrock Mountain). Onyxia leads the black dragonflight from Floor 1; double dragons from Floor 3. Extract from the pause menu.",
                "隐藏首领巢穴（通关黑石山解锁）。黑龙公主奥妮克希亚从第 1 层即刻迎战，第 3 层起双龙齐出。从暂停菜单撤离并结算。",
            )
        } else {
            t.t(
                "Endless hall (unlocks after Naxxramas). Start at floor 1. Clear a round in 90s or survive the timer. Double bosses from floor 3. Extract from the pause menu.",
                "终局无尽殿堂（通关纳克萨玛斯解锁），从第 1 层开始。击杀首领或坚持 90 秒进层，第 3 层起挑战双首领。从暂停菜单撤离并结算。",
            )
        };
        label(ui, t, rect(20., 450., SIDE - 38., 116.), desc, 15., PALE);
    } else if let Some(zone) = rows.iter().find(|z| z.map == sel.map) {
        let pitch = (155. / zone.timeline.len().max(1) as f32).min(29.);
        for (i, &(sec, name)) in zone.timeline.iter().enumerate() {
            let y = 412. + i as f32 * pitch;
            label(
                ui,
                t,
                rect(20., y, 55., pitch),
                format!("{:02}:{:02}", sec / 60, sec % 60),
                13.,
                GOLD,
            );
            label(
                ui,
                t,
                rect(78., y, 200., pitch),
                t.t(name, i18n::boss(name)),
                if t.lang.zh() { 14. } else { 13. },
                PALE,
            );
        }
    }
}
fn daily_panel(
    ui: &mut ChildSpawnerCommands,
    t: Theme,
    w: f32,
    d: &super::daily::Challenge,
    a: &AccountSave,
) {
    let x = (w * 0.25 - 228.).max(26.);
    ui.spawn((
        frame(rect(x, 364., 490., 316.)),
        ZIndex(9),
        Interaction::default(),
        FocusPolicy::Block,
    ))
    .with_children(|b| {
        label(
            b,
            t,
            rect(22., 14., 277., 34.),
            t.t("Daily Challenge", "每日挑战"),
            23.,
            GOLD,
        );
        label(
            b,
            t,
            center(rect(313., 14., 156., 34.)),
            d.day.clone(),
            17.,
            PALE,
        );
        line(b, 20., 55., 446.);
        label(
            b,
            t,
            rect(23., 62., 438., 28.),
            format!(
                "{}   ·   {}",
                t.lang.map(&data::MAPS[d.map()]),
                t.t("Normal", "普通")
            ),
            18.,
            PALE,
        );
        for (i, affix) in d.affixes.iter().enumerate() {
            let top = 96. + i as f32 * 33.;
            label(
                b,
                t,
                rect(23., top, 100., 28.),
                affix.name(t.lang),
                15.,
                GOLD,
            );
            label(
                b,
                t,
                rect(124., top, 344., 28.),
                affix.hint(t.lang),
                14.,
                PALE,
            );
        }
        line(b, 20., 168., 446.);
        label(
            b,
            t,
            center(rect(14., 176., 460., 27.)),
            d.best(a, t.lang),
            16.,
            GREEN,
        );
        label(
            b,
            t,
            center(rect(10., 205., 468., 28.)),
            t.t(
                "Keep earned loot. Campaign unlocks stay separate.",
                "保留战利品，单独计分，不解锁战役区域、难度和坐骑。",
            ),
            14.,
            MUTE,
        );
        button(
            b,
            t,
            rect(30., 247., 124., 43.),
            MenuAction::Daily,
            t.t("Back", "返回"),
            false,
            16.,
        );
        button(
            b,
            t,
            rect(164., 247., 294., 43.),
            MenuAction::StartDaily,
            t.t("Begin challenge", "开始挑战"),
            true,
            17.,
        );
    });
}

fn footer(
    ui: &mut ChildSpawnerCommands,
    t: Theme,
    w: f32,
    sel: &Selection,
    lobby: &Lobby,
    catalog: &LobbyCatalog,
    difficulty: &DifficultyPick,
    touch: bool,
) {
    let sub = lobby.tab.is_some();
    let hit = |x, y, width, h| {
        if touch {
            rect(x, 4., width, 70.)
        } else {
            rect(x, y, width, h)
        }
    };
    let font = |desktop| {
        if touch {
            if t.lang.zh() {
                21.
            } else {
                17.
            }
        } else {
            desktop
        }
    };
    let (bar_y, bar_height) = if touch { (680., 80.) } else { (686., 68.) };
    ui.spawn(frame(rect(18., bar_y, w - 36., bar_height)))
        .with_children(|b| {
            let dif = catalog.difficulties.iter().find(|d| d.key == difficulty.0);
            let name = dif.map_or(t.t("Normal", "普通"), |d| t.t(&d.en, &d.zh));
            if sub {
                button(
                    b,
                    t,
                    hit(18., 14., 177., 38.),
                    MenuAction::Home,
                    t.t("<  Back to lobby", "<  返回大厅"),
                    false,
                    font(16.),
                );
            } else {
                button(
                    b,
                    t,
                    hit(16., 14., 177., 38.),
                    MenuAction::Difficulty,
                    format!(
                        "{}   ·   {}   {}",
                        t.t(if touch { "Mode" } else { "Difficulty" }, "难度"),
                        name,
                        if lobby.difficulty_open { "-" } else { "+" }
                    ),
                    false,
                    font(15.),
                );
            }
            let enabled = catalog.available(sel.map);
            let caption = if !enabled {
                t.t("Locked", "未解锁").to_owned()
            } else if t.lang.zh() {
                format!("进入 {}", t.lang.map(sel.map_def()))
            } else {
                format!("Enter {}", sel.map_def().name)
            };
            b.spawn(center(hit((w - 36.) / 2. - 179., 1., 358., 65.)))
                .with_children(|host| {
                    let enter = glue_button(
                        host,
                        t.art,
                        t.f(),
                        MenuAction::Enter,
                        &caption,
                        348.,
                        if touch { 70. } else { 58. },
                        GlueBtnKind::Normal,
                        1.,
                    );
                    if !enabled {
                        host.commands()
                            .entity(enter)
                            .insert(crate::glue::widgets::GlueDisabled(true));
                    }
                });
            if !sub {
                button(
                    b,
                    t,
                    hit(203., 12., 139., 42.),
                    MenuAction::Daily,
                    t.t(if touch { "Daily" } else { "Daily Challenge" }, "每日挑战"),
                    lobby.daily_open,
                    font(15.),
                );
                button(
                    b,
                    t,
                    hit(w - 350., 12., 144., 42.),
                    MenuAction::Train,
                    t.t("Training", "木桩训练场"),
                    false,
                    font(16.),
                );
            }
            label(
                b,
                t,
                Node {
                    justify_content: JustifyContent::FlexEnd,
                    ..if sub {
                        rect(w - 358., 8., 295., 48.)
                    } else {
                        rect(w - 197., 8., 140., 48.)
                    }
                },
                if touch {
                    if sub {
                        t.t("Tap to inspect", "点按查看详情")
                    } else {
                        t.t("Touch", "触控模式")
                    }
                } else if sub {
                    t.t(
                        "ESC   Return    ·    ENTER   Play",
                        "ESC 返回     ·     ENTER 进入",
                    )
                } else {
                    t.t("ESC   Options", "ESC   选项")
                },
                14.,
                MUTE,
            );
        });
    if lobby.difficulty_open && !sub {
        let n = catalog.difficulties.len().max(1);
        let h = n as f32 * 48. + 82.;
        let width = 736.;
        ui.spawn((frame(rect(36., 680. - h, width, h)), ZIndex(9), Interaction::default()))
            .with_children(|b| {
                if catalog.difficulties.is_empty() {
                    button(
                        b,
                        t,
                        rect(12., 12., 210., 36.),
                        MenuAction::ChooseDifficulty(0),
                        t.t("Normal", "普通"),
                        true,
                        16.,
                    );
                }
                for (i, d) in catalog.difficulties.iter().enumerate() {
                    let mode = super::difficulty::Difficulty::from_key(&d.key);
                    let name = t.t(&d.en, &d.zh);
                    let suffix = if !d.unlocked {
                        t.t(" (Locked)", "（未解锁）")
                    } else if d.cleared {
                        t.t(" · Clear", " · 已通关")
                    } else {
                        ""
                    };
                    button(
                        b,
                        t,
                        rect(12., 12. + i as f32 * 48., 185., 43.),
                        MenuAction::ChooseDifficulty(i),
                        format!("{name}{suffix}"),
                        d.key == difficulty.0,
                        14.,
                    );
                    let y = 12. + i as f32 * 48.;
                    label(
                        b, t, rect(212., y, width - 222., 22.),
                        mode.description(t.lang), 14., if d.cleared { GREEN } else if d.unlocked { PALE } else { MUTE },
                    );
                    label(
                        b, t, rect(212., y + 21., width - 222., 21.),
                        mode.multipliers(t.lang), 13., GOLD,
                    );
                }
                line(b, 16., h - 61., width - 32.);
                let hint = t.t(
                    "Heroic clears open that rank on all unlocked maps. A higher clear includes every lower rank.",
                    "任意图通关英雄难度，所有已解锁地图可直打同阶。本图通关高阶即点亮所有低阶。",
                );
                label(b, t, center(rect(13., h - 55., width - 26., 45.)), hint, 14., PALE);
            });
    }
}

/// Until a content plugin mounts, show the actual account summary, never fabricated gear or points.
fn fallback(body: &mut ChildSpawnerCommands, t: Theme, tab: ArmoryTab, a: &AccountSave) {
    let h = a.hero();
    let (path, what, value) = match tab {
        ArmoryTab::Collection => (
            r"Interface\Icons\INV_Misc_ArmorKit_08",
            t.t("Collected gear", "已收集装备"),
            h.collected_gear.len() as u64,
        ),
        ArmoryTab::Drops => (
            r"Interface\Icons\INV_Misc_OrnateBox",
            t.t("Unlocked campaign zones", "已解锁战役区域"),
            a.unlocked_zones.len() as u64,
        ),
        ArmoryTab::Codex => (
            r"Interface\Icons\INV_Misc_Book_09",
            t.t("Discovered relics", "已发现的藏品"),
            a.codex_discovered.len() as u64,
        ),
        ArmoryTab::Talents => (
            r"Interface\Icons\INV_Misc_Note_01",
            t.t("Shared talent points", "账号天赋点"),
            u64::from(a.shared_talent_points),
        ),
        ArmoryTab::Achievements => (
            r"Interface\Icons\INV_Misc_Head_Dragon_01",
            t.t("Achievement points", "成就点数"),
            u64::from(a.achievement_points),
        ),
        ArmoryTab::Rewards => (
            r"Interface\Icons\INV_Misc_Coin_02",
            t.t("Expedition coins", "远征币"),
            a.gold,
        ),
        ArmoryTab::Character | ArmoryTab::Mounts => return,
    };
    body.spawn((EmptyTab, frame(rect(0., 0., SIDE, PANEL_H))))
        .with_children(|b| {
            heading(b, t, tab.label(t.lang));
            icon(b, path, rect(117., 79., 64., 64.));
            label(b, t, center(rect(16., 168., 265., 31.)), what, 16., PALE);
            label(
                b,
                t,
                center(rect(16., 208., 265., 60.)),
                value.to_string(),
                38.,
                GOLD,
            );
            line(b, 22., 292., 252.);
            label(
                b,
                t,
                center(rect(18., 317., 262., 65.)),
                t.t("This section is not available yet.", "此功能尚未开放。"),
                15.,
                MUTE,
            );
            button(
                b,
                t,
                rect(48., 505., 200., 41.),
                MenuAction::Home,
                t.t("Back to lobby", "返回大厅"),
                false,
                16.,
            );
        });
}
fn empty_tabs(
    tabs: Query<(&ArmoryTabBody, &Children)>,
    mut fallback: Query<&mut Node, With<EmptyTab>>,
) {
    for (tab, children) in &tabs {
        if tab.0 == ArmoryTab::Character {
            continue;
        }
        for e in children.iter() {
            if let Ok(mut node) = fallback.get_mut(e) {
                let display = if children.len() == 1 {
                    Display::Flex
                } else {
                    Display::None
                };
                if node.display != display {
                    node.display = display;
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn pool_tooltip(
    mut commands: Commands,
    hovered: Query<(&Interaction, &HoverSpell, &UiGlobalTransform)>,
    mut tips: Query<(Entity, &mut Node), With<PoolTip>>,
    mut showing: Local<Option<(u32, Locale)>>,
    win: Query<&Window, With<PrimaryWindow>>,
    scale: Res<UiScale>,
    phase: Res<State<Phase>>,
    focus: Res<UiFocus>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    settings: Res<SurvivorsSettings>,
    spells: Option<Res<crate::ui_action::Spells>>,
    sel: Res<Selection>,
) {
    let Ok(win) = win.single() else {
        return;
    };
    let active = hovered
        .iter()
        .find_map(|(i, h, tf)| (*i != Interaction::None).then_some((h.0, tf.translation)))
        .filter(|_| !focus.modal && *phase.get() == Phase::Menu);
    let (Some((def, at)), Some(class)) = (active, sel.class_def()) else {
        if showing.take().is_some() {
            for (e, _) in &tips {
                commands.entity(e).despawn();
            }
        }
        return;
    };
    // Anchor next to the icon wall so the tooltip never covers a neighboring spell.
    let canvas = (win.width() / win.height().max(1.) * 768.).clamp(1100., 1500.);
    let x = (win.width() / scale.0 - canvas) * 0.5 + SIDE + 26.;
    let y = (at.y / (scale.0 * win.scale_factor()) - 20.).min(win.height() / scale.0 - 205.);
    if *showing == Some((def.spell, *lang)) && !settings.is_changed() {
        for (_, mut n) in &mut tips {
            n.left = px(x);
            n.top = px(y);
        }
        return;
    }
    *showing = Some((def.spell, *lang));
    for (e, _) in &tips {
        commands.entity(e).despawn();
    }
    let f = fonts.get(*lang);
    commands
        .spawn((
            PoolTip,
            Skin::Tooltip,
            GlobalZIndex(620),
            FocusPolicy::Pass,
            Node {
                position_type: PositionType::Absolute,
                left: px(x),
                top: px(y),
                width: px(310),
                padding: UiRect::all(px(14)),
                border: UiRect::all(px(2)),
                row_gap: px(6),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BorderColor::all(EDGE),
            BackgroundColor(Color::srgba(0.035, 0.026, 0.07, 0.98)),
        ))
        .with_children(|b| {
            b.spawn(hud::text_bundle(
                f,
                hud::ability_name(def, spells.as_deref(), *lang),
                19.,
                Color::WHITE,
            ));
            b.spawn(hud::text_bundle(
                f,
                format!(
                    "{}    ·    {:.1} {}",
                    lang.text("Rank 1", "等级 1"),
                    def.cooldown,
                    lang.text("sec cooldown", "秒冷却")
                ),
                14.,
                MUTE,
            ));
            if settings.detailed_tooltips {
                b.spawn(hud::text_bundle(
                    f,
                    hud::starting_desc(def, &Run { class, ..default() }, *lang),
                    15.,
                    GOLD,
                ));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_lobby_matches_all_real_spawn_schedules() {
        let catalog = super::super::zones::catalog(&AccountSave::default(), 5);
        let zones = catalog.rows();
        assert_eq!(zones.len(), 16);
        for (z, row) in zones.into_iter().enumerate() {
            assert_eq!(catalog.available(row.map), z == 0);
            if super::super::zones::hall(row.map) {
                assert!(row.timeline.is_empty());
                continue;
            }
            let roster = data::roster(row.map);
            assert_eq!(row.timeline.len(), roster.bosses.len());
            for (i, &(seconds, key)) in row.timeline.iter().enumerate() {
                assert_eq!(seconds, super::super::gear::loot_table::TIMES[i]);
                assert_eq!(key, roster.bosses[i].name);
            }
        }
    }
    #[test]
    fn campaign_controls_visibility_and_selection_without_changing_the_roster() {
        let catalog = LobbyCatalog {
            zones: vec![
                LobbyZone {
                    map: 3,
                    unlocked: false,
                    timeline: vec![],
                },
                LobbyZone {
                    map: 5,
                    unlocked: true,
                    timeline: vec![],
                },
                LobbyZone {
                    map: usize::MAX,
                    unlocked: true,
                    timeline: vec![],
                },
            ],
            ..default()
        };
        assert_eq!(catalog.rows().len(), 2);
        assert!(catalog.available(5));
        assert!(!catalog.available(0));
        assert!(!catalog.available(3));
        assert!(!catalog.available(usize::MAX));
        assert_eq!(catalog.resolve_map(3), (5, 0));
        assert_eq!(catalog.resolve_map(usize::MAX), (5, 0));
    }
    #[test]
    fn addon_content_can_mount_and_unmount_without_losing_the_placeholder() {
        let mut app = App::new();
        app.add_systems(Update, empty_tabs);
        let world = app.world_mut();
        let placeholder = world.spawn((EmptyTab, Node::default())).id();
        let content = world.spawn(Node::default()).id();
        let root = world
            .spawn(ArmoryTabBody(ArmoryTab::Talents))
            .add_children(&[placeholder, content])
            .id();
        app.update();
        assert_eq!(
            app.world().get::<Node>(placeholder).unwrap().display,
            Display::None
        );
        app.world_mut().despawn(content);
        app.update();
        assert_eq!(
            app.world().get::<Node>(placeholder).unwrap().display,
            Display::Flex
        );
        app.world_mut().despawn(root);
        assert!(app.world().get_entity(placeholder).is_err());
    }
}
