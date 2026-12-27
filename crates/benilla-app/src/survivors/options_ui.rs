//! One modal, shared between the lobby and pause menu. Controls operate directly on the
//! persisted settings resource, and escape is consumed by the innermost active editor.
use super::super::{
    chest,
    profile::{BACKUPS, EXCHANGE},
    settings::{self, CameraMode, TextMode},
};
use super::*;
use bevy::ui::RelativeCursorPosition;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Options>()
        .add_systems(Update, pause_entry)
        .add_systems(Update, handle.after(hud::keys).before(armory_ui::edit_name))
        .add_systems(
            Update,
            (draw, sliders)
                .chain()
                .after(menu_clicks)
                .before(hud::menu_preview),
        )
        .add_systems(
            Update,
            bank_badge
                .after(chest::present_rewards)
                .after(hud::show_panels),
        )
        .add_systems(Last, apply_settings);
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Controls,
    Interface,
    Combat,
    Graphics,
    Sound,
    Keys,
    Account,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Binding {
    Reroll,
    Levels,
    Privacy,
}
impl Binding {
    const ALL: [Self; 3] = [Self::Reroll, Self::Levels, Self::Privacy];
    fn value(self, s: &SurvivorsSettings) -> String {
        match self {
            Self::Reroll => s.key_reroll.to_string(),
            Self::Levels => s.key_banked_levelup.to_string(),
            Self::Privacy => s.key_privacy.clone(),
        }
    }
    fn set(self, s: &mut SurvivorsSettings, k: char) -> bool {
        if !settings::bindable(k)
            || Self::ALL
                .iter()
                .any(|b| *b != self && b.value(s) == k.to_string())
        {
            return false;
        }
        match self {
            Self::Reroll => s.key_reroll = k,
            Self::Levels => s.key_banked_levelup = k,
            Self::Privacy => s.key_privacy = k.to_string(),
        }
        true
    }
}

type Flag = fn(&mut SurvivorsSettings) -> &mut bool;
#[derive(Clone, Copy)]
enum Field {
    Switch(Flag),
    Bar(Bar),
    Key(Binding),
    Camera,
    Scroll,
    Background,
}
#[derive(Clone, Copy)]
struct Bar {
    value: fn(&mut SurvivorsSettings) -> &mut f32,
    min: f32,
    max: f32,
    step: f32,
    unit: &'static str,
}
impl Bar {
    const fn new(
        value: fn(&mut SurvivorsSettings) -> &mut f32,
        min: f32,
        max: f32,
        step: f32,
        unit: &'static str,
    ) -> Self {
        Self {
            value,
            min,
            max,
            step,
            unit,
        }
    }
    const fn volume(value: fn(&mut SurvivorsSettings) -> &mut f32) -> Self {
        Self::new(value, 0., 1., 0.01, "%")
    }
    fn caption(self, value: f32) -> String {
        match self.unit {
            "%" => format!("{:.0}%", value * 100.),
            "x" => format!("{value:.1}x"),
            _ => format!("{value:.0}"),
        }
    }
    fn at(self, fraction: f32) -> f32 {
        let scaled = (self.max - self.min) * fraction.clamp(0., 1.);
        (self.min + (scaled / self.step).round() * self.step).clamp(self.min, self.max)
    }
    fn fraction(self, value: f32) -> f32 {
        ((value - self.min) / (self.max - self.min)).clamp(0., 1.)
    }
}

impl Page {
    const TABS: [Self; 7] = [
        Self::Controls,
        Self::Interface,
        Self::Combat,
        Self::Graphics,
        Self::Sound,
        Self::Keys,
        Self::Account,
    ];
    fn title(self, t: Theme) -> &'static str {
        match self {
            Self::Controls => t.t("Controls", "控制"),
            Self::Interface => t.t("Interface", "界面"),
            Self::Combat => t.t("Combat", "战斗"),
            Self::Graphics => t.t("Graphics", "图像"),
            Self::Sound => t.t("Sound", "声音"),
            Self::Keys => t.t("Key bindings", "按键设置"),
            Self::Account => t.t("Save data", "存档"),
        }
    }
    fn rows(self) -> &'static [(&'static str, &'static str, Field)] {
        use Field::{Key, Switch};
        match self {
            Self::Controls => {
                const {
                    &[
                        (
                            "Click to open nearby chests",
                            "点击开启附近宝箱",
                            Switch(|s| &mut s.click_to_open_chest),
                        ),
                        (
                            "Bank level-ups",
                            "保留升级",
                            Switch(|s| &mut s.bank_level_ups),
                        ),
                        (
                            "Click to move",
                            "点击移动",
                            Switch(|s| &mut s.click_to_move),
                        ),
                        ("Camera mode", "镜头模式", Field::Camera),
                        (
                            "Maximum camera distance",
                            "最大镜头距离",
                            Field::Bar(Bar::new(|s| &mut s.max_camera_dist, 10., 100., 1., "")),
                        ),
                        (
                            "Mouse sensitivity",
                            "鼠标灵敏度",
                            Field::Bar(Bar::new(|s| &mut s.mouse_sensitivity, 0.2, 3., 0.1, "x")),
                        ),
                        (
                            "Invert vertical mouse",
                            "反转鼠标纵轴",
                            Switch(|s| &mut s.invert_mouse),
                        ),
                    ]
                }
            }
            Self::Interface => {
                const {
                    &[
                        (
                            "Pin damage meter",
                            "伤害统计置顶",
                            Switch(|s| &mut s.pin_dps_meter),
                        ),
                        (
                            "HUD scale",
                            "界面缩放",
                            Field::Bar(Bar::new(|s| &mut s.hud_scale, 0.7, 1.4, 0.05, "%")),
                        ),
                        ("Run timer", "显示计时", Switch(|s| &mut s.show_timer)),
                        (
                            "Detailed tooltips",
                            "详细提示",
                            Switch(|s| &mut s.detailed_tooltips),
                        ),
                    ]
                }
            }
            Self::Combat => {
                const {
                    &[
                        (
                            "Floating combat text",
                            "浮动战斗信息",
                            Switch(|s| &mut s.floating_combat_text),
                        ),
                        ("Scroll direction", "战斗信息滚动方式", Field::Scroll),
                        ("Show auras", "显示光环", Switch(|s| &mut s.show_auras)),
                        (
                            "Impact shake",
                            "暴击与重击震屏",
                            Switch(|s| &mut s.hit_shake),
                        ),
                    ]
                }
            }
            Self::Graphics => {
                const {
                    &[
                        (
                            "Disable spell effects",
                            "关闭法术特效",
                            Switch(|s| &mut s.disable_spell_fx),
                        ),
                        (
                            "Level-up glow",
                            "升级光芒",
                            Switch(|s| &mut s.level_up_glow),
                        ),
                        ("Lobby background", "主菜单背景", Field::Background),
                        (
                            "Render scale",
                            "渲染比例",
                            Field::Bar(Bar::new(|s| &mut s.render_scale, 0.5, 1.5, 0.05, "%")),
                        ),
                        ("Vertical sync", "垂直同步", Switch(|s| &mut s.vsync)),
                    ]
                }
            }
            Self::Sound => {
                const {
                    &[
                        ("Enable sound", "启用声音", Switch(|s| &mut s.sound_enabled)),
                        (
                            "Master volume",
                            "主音量",
                            Field::Bar(Bar::volume(|s| &mut s.master_vol)),
                        ),
                        (
                            "Sound effects",
                            "音效音量",
                            Field::Bar(Bar::volume(|s| &mut s.sfx_vol)),
                        ),
                        (
                            "Music",
                            "音乐音量",
                            Field::Bar(Bar::volume(|s| &mut s.music_vol)),
                        ),
                        (
                            "Ambience",
                            "环境音量",
                            Field::Bar(Bar::volume(|s| &mut s.ambient_vol)),
                        ),
                        (
                            "Play in background",
                            "后台播放",
                            Switch(|s| &mut s.sound_in_background),
                        ),
                    ]
                }
            }
            Self::Keys => {
                const {
                    &[
                        ("Reroll choices", "重抽选项", Key(Binding::Reroll)),
                        ("Use banked levels", "展开保留的升级", Key(Binding::Levels)),
                        (
                            "Boss key (pause, mute and hide)",
                            "老板键（暂停、静音、黑屏）",
                            Key(Binding::Privacy),
                        ),
                    ]
                }
            }
            Self::Account => &[],
        }
    }
    fn hint(self, t: Theme, s: &SurvivorsSettings) -> String {
        match self {
            Self::Controls => {
                return format!(
                    "{}  [ {} ]  {}",
                    t.t("Press", "按"),
                    s.key_banked_levelup,
                    t.t(
                        "to spend banked levels. Chests open within 2.2 yards.",
                        "展开保留的升级。宝箱开启距离为 2.2 码。"
                    )
                )
            }
            Self::Interface => t.t(
                "The final damage summary always appears at the end of a run.",
                "无论是否置顶，结算时都会显示本局伤害统计。",
            ),
            Self::Combat => t.t(
                "Choose how damage and healing numbers travel.",
                "选择伤害与治疗数字的滚动方向。",
            ),
            Self::Graphics => t.t(
                "Render scale changes the world resolution. UI stays sharp.",
                "渲染比例只调整场景分辨率，界面保持原有清晰度。",
            ),
            Self::Sound => t.t(
                "Each channel is also affected by master volume.",
                "各声道音量同时受主音量控制。",
            ),
            Self::Keys => t.t(
                "Choose a letter, or F1–F12 for the boss key. W A S D C G M P are reserved.",
                "点击后按字母键，老板键也支持 F1–F12。W A S D C G M P 为保留键。",
            ),
            Self::Account => t.t(
                "Export and import use the same local JSON file.",
                "导出和导入使用同一个本地 JSON 文件。",
            ),
        }
        .to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Import,
    Backup(usize),
}
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Open,
    Close,
    Tab(Page),
    Change(usize),
    Export,
    Load(Source),
    Confirm,
    Cancel,
}
#[derive(Component)]
struct Overlay;
#[derive(Component)]
struct Slider(Bar);
#[derive(Component)]
struct Track;
#[derive(Component)]
struct Value;
#[derive(Component)]
struct Badge;

#[derive(Resource, Default)]
pub(in crate::survivors) struct Options {
    page: Page,
    binding: Option<Binding>,
    confirm: Option<Source>,
    feedback: Option<(&'static str, &'static str, bool)>,
}
impl Options {
    pub(in crate::survivors) fn rebinding(&self) -> bool {
        self.binding.is_some()
    }
    pub(super) fn open(&mut self, focus: &mut UiFocus) {
        self.reset();
        focus.modal = true;
    }
    fn reset(&mut self) {
        self.feedback = None;
        self.binding = None;
        self.confirm = None;
    }
    fn change(&mut self, i: usize, s: &mut SurvivorsSettings) {
        let Some(&(_, _, field)) = self.page.rows().get(i) else {
            return;
        };
        self.reset();
        match field {
            Field::Switch(f) => {
                let val = f(s);
                *val = !*val;
            }
            Field::Key(k) => self.binding = Some(k),
            Field::Camera => {
                s.camera_follow_mode = match s.camera_follow_mode {
                    CameraMode::Fixed => CameraMode::Follow,
                    CameraMode::Follow => CameraMode::Orbit,
                    CameraMode::Orbit => CameraMode::Fixed,
                }
            }
            Field::Scroll => {
                s.combat_text_mode = match s.combat_text_mode {
                    TextMode::Rising => TextMode::Left,
                    TextMode::Left => TextMode::Right,
                    TextMode::Right => TextMode::Rising,
                }
            }
            Field::Background => s.menu_bg_black = !s.menu_bg_black,
            Field::Bar(_) => {}
        }
    }
}

fn pause_entry(
    mut cmds: Commands,
    roots: Query<Entity, Added<hud::PauseRoot>>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
) {
    for e in &roots {
        let entry = cmds
            .spawn((
                Button,
                Action::Open,
                Hot(EDGE),
                BackgroundColor(DARK),
                BorderColor::all(EDGE),
                center(Node {
                    width: px(240),
                    height: px(46),
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                }),
            ))
            .with_children(|b| {
                b.spawn((
                    i18n::Words("Options", "选项"),
                    hud::centered_bundle(fonts.get(*lang), lang.text("Options", "选项"), 20., PALE),
                    FocusPolicy::Pass,
                ));
            })
            .id();
        cmds.entity(e).insert_children(2, &[entry]);
    }
}

fn load_account(
    source: Source,
    catalog: &crate::entities::CharCreate,
    zones: &LobbyCatalog,
) -> std::io::Result<(AccountSave, usize)> {
    let mut restored = match source {
        Source::Import => AccountSave::import_file()?,
        Source::Backup(i) => AccountSave::restore(i)?,
    };
    restored.validate_looks(&catalog.0);
    let (map, page) = zones.resolve_map(restored.active_map);
    restored.active_map = map;
    restored.save()?;
    Ok((restored, page))
}

#[allow(clippy::too_many_arguments)]
fn handle(
    mut state: ResMut<Options>,
    mut focus: ResMut<UiFocus>,
    phase: Res<State<Phase>>,
    mut lobby: ResMut<Lobby>,
    actions: Query<(Entity, &Action)>,
    clicks: Res<GlueClicks>,
    keys: Res<ButtonInput<KeyCode>>,
    mut settings: ResMut<SurvivorsSettings>,
    mut account: ResMut<AccountSave>,
    mut selection: ResMut<Selection>,
    catalog: Option<Res<crate::entities::CharCreate>>,
    mut next: ResMut<NextState<Phase>>,
    saves: Option<ResMut<super::super::resume::Store>>,
    zones: Res<LobbyCatalog>,
) {
    if !matches!(phase.get(), Phase::Menu | Phase::Paused) {
        if focus.modal {
            focus.modal = false;
            state.reset();
        }
        return;
    }
    if focus.typing || focus.planning {
        return;
    }
    let action = actions
        .iter()
        .find_map(|(e, a)| clicks.hit(e).then_some(*a));
    let escape = keys.just_pressed(KeyCode::Escape);
    if !focus.modal {
        if action == Some(Action::Open) && *phase.get() == Phase::Paused {
            state.open(&mut focus);
        } else if escape && *phase.get() == Phase::Menu {
            if lobby.daily_open {
                lobby.daily_open = false;
            } else if lobby.difficulty_open {
                lobby.difficulty_open = false;
            } else if lobby.tab.is_some() {
                lobby.tab = None;
            } else {
                state.open(&mut focus);
            }
        }
        return;
    }
    if escape {
        if state.confirm.is_none() && state.binding.is_none() {
            focus.modal = false;
        }
        state.reset();
        return;
    }
    if let Some(k) = state.binding {
        if k == Binding::Privacy {
            if let Some((name, _)) = settings::FUNCTION_KEYS
                .into_iter()
                .find(|(_, code)| keys.just_pressed(*code))
            {
                settings.key_privacy = name.to_string();
                state.reset();
                state.feedback = Some(("Binding saved.", "按键已更新。", true));
                return;
            }
        }
        if let Some(letter) = ('A'..='Z').find(|c| keys.just_pressed(settings::key(*c))) {
            if k.set(&mut settings, letter) {
                state.reset();
                state.feedback = Some(("Binding saved.", "按键已更新。", true));
            } else {
                state.feedback = Some((
                    "Reserved or already bound. Press another letter.",
                    "按键已占用或被保留，请换一个字母。",
                    false,
                ));
            }
            return;
        }
    }
    match action {
        Some(Action::Close) => {
            state.reset();
            focus.modal = false;
        }
        Some(Action::Tab(page)) => {
            state.reset();
            state.page = page;
        }
        Some(Action::Change(i)) => state.change(i, &mut settings),
        Some(Action::Export) => {
            state.reset();
            state.feedback = Some(match account.export() {
                Ok(()) => (
                    "Exported to survivors-export.json.",
                    "已导出至 survivors-export.json。",
                    true,
                ),
                Err(e) => {
                    warn!("survivors: export failed: {e}");
                    (
                        "Could not write the export file.",
                        "无法写入导出文件。",
                        false,
                    )
                }
            });
        }
        Some(Action::Load(src)) => {
            state.reset();
            state.confirm = Some(src);
        }
        Some(Action::Cancel) => state.reset(),
        Some(Action::Confirm) => {
            let (Some(src), Some(cat)) = (state.confirm, catalog) else {
                return;
            };
            state.reset();
            match load_account(src, &cat, &zones) {
                Ok((restored, page)) => {
                    if let Some(mut saves) = saves {
                        saves.clear();
                    }
                    *account = restored;
                    selection.restore(&account, &cat);
                    lobby.page = page;
                    lobby.tab = None;
                    if *phase.get() == Phase::Paused {
                        focus.modal = false;
                        next.set(Phase::Menu);
                    } else {
                        state.feedback = Some(("Save loaded.", "存档已载入。", true));
                    }
                }
                Err(e) => {
                    warn!("survivors: load failed: {e}");
                    state.feedback = Some((
                        "Cannot load save. Check the file. Current account kept.",
                        "载入失败，请检查存档文件。当前账号已保留。",
                        false,
                    ));
                }
            }
        }
        _ => {}
    }
}

fn slider(ui: &mut ChildSpawnerCommands, t: Theme, y: f32, bar: Bar, s: &mut SurvivorsSettings) {
    let v = *(bar.value)(s);
    ui.spawn((
        Slider(bar),
        Interaction::default(),
        RelativeCursorPosition::default(),
        rect(519., y + 6., 200., 30.),
    ))
    .with_children(|b| {
        b.spawn((
            rect(0., 10., 200., 10.),
            BackgroundColor(Color::BLACK),
            FocusPolicy::Pass,
        ));
        b.spawn((
            Track,
            rect(0., 11., 200. * bar.fraction(v), 8.),
            BackgroundColor(EDGE),
            FocusPolicy::Pass,
        ))
        .with_children(|track| {
            track.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: px(-4.),
                    top: px(-6.),
                    width: px(9.),
                    height: px(20.),
                    border_radius: BorderRadius::all(px(3.)),
                    ..default()
                },
                BackgroundColor(GOLD),
                FocusPolicy::Pass,
            ));
        });
        b.spawn((Value, center(rect(206., 0., 74., 30.)), FocusPolicy::Pass))
            .with_children(|n| {
                n.spawn(hud::centered_bundle(t.f(), bar.caption(v), 15., GOLD));
            });
    });
}

#[allow(clippy::type_complexity)]
fn sliders(
    mut settings: ResMut<SurvivorsSettings>,
    focus: Res<UiFocus>,
    bars: Query<(&Slider, &Interaction, &RelativeCursorPosition, &Children)>,
    mut tracks: Query<&mut Node, With<Track>>,
    values: Query<&Children, With<Value>>,
    mut text: Query<&mut Text>,
) {
    if !focus.modal || focus.planning {
        return;
    }
    for (Slider(bar), pressed, pos, kids) in &bars {
        if *pressed != Interaction::Pressed {
            continue;
        }
        let Some(pos) = pos.normalized else {
            continue;
        };
        let value = bar.at(pos.x + 0.5);
        *(bar.value)(&mut settings) = value;
        for child in kids.iter() {
            if let Ok(mut line) = tracks.get_mut(child) {
                line.width = px(200. * bar.fraction(value));
            }
            if let Ok(labels) = values.get(child) {
                for label in labels.iter() {
                    if let Ok(mut text) = text.get_mut(label) {
                        text.0 = bar.caption(value);
                    }
                }
            }
        }
    }
}

fn preferences(
    ui: &mut ChildSpawnerCommands,
    t: Theme,
    state: &Options,
    s: &mut SurvivorsSettings,
) {
    for (i, &(en, zh, field)) in state.page.rows().iter().enumerate() {
        let y = 95. + i as f32 * 54.;
        label(ui, t, rect(226., y, 280., 42.), t.t(en, zh), 16., PALE);
        line(ui, 225., y + 47., 570.);
        let (caption, on) = match field {
            Field::Switch(flag) => {
                if *flag(s) {
                    (t.t("On", "开启").to_string(), true)
                } else {
                    (t.t("Off", "关闭").to_string(), false)
                }
            }
            Field::Camera => (
                match s.camera_follow_mode {
                    CameraMode::Fixed => t.t("Top down", "垂直俯视"),
                    CameraMode::Follow => t.t("Chase", "移动回正"),
                    CameraMode::Orbit => t.t("Orbit", "自由旋转"),
                }
                .into(),
                false,
            ),
            Field::Scroll => (
                match s.combat_text_mode {
                    TextMode::Rising => t.t("Up", "向上"),
                    TextMode::Left => t.t("Left", "向左"),
                    TextMode::Right => t.t("Right", "向右"),
                }
                .into(),
                false,
            ),
            Field::Background => (
                if s.menu_bg_black {
                    t.t("Black", "黑屏")
                } else {
                    t.t("Live zone", "动态区域")
                }
                .into(),
                false,
            ),
            Field::Key(k) if state.binding == Some(k) => (
                if k == Binding::Privacy {
                    t.t("A–Z / F1–F12", "字母 / F1–F12")
                } else {
                    t.t("Press a letter", "按下新按键")
                }
                .into(),
                true,
            ),
            Field::Key(k) => (format!("[ {} ]", k.value(s)), false),
            Field::Bar(bar) => {
                slider(ui, t, y, bar, s);
                continue;
            }
        };
        button(
            ui,
            t,
            rect(616., y + 4., 172., 34.),
            Action::Change(i),
            caption,
            on,
            16.,
        );
    }
}

fn saves(ui: &mut ChildSpawnerCommands, t: Theme, state: &Options, paused: bool) {
    let path = crate::local_state::home()
        .map(|dir| dir.join(EXCHANGE).display().to_string())
        .unwrap_or_else(|| EXCHANGE.into());
    label(ui, t, rect(224., 85., 559., 55.), path, 13., MUTE);
    if let Some(src) = state.confirm {
        let msg = match src {
            Source::Import => t
                .t(
                    "Replace this account with the exported save?",
                    "用导出文件中的账号覆盖当前存档？",
                )
                .to_string(),
            Source::Backup(i) => format!(
                "{} {}{}",
                t.t("Load backup", "恢复第"),
                i + 1,
                t.t(" and replace this account?", " 份备份并覆盖当前存档？")
            ),
        };
        label(ui, t, center(rect(226., 185., 558., 54.)), msg, 19., GOLD);
        if paused {
            label(
                ui,
                t,
                center(rect(226., 245., 558., 31.)),
                t.t(
                    "Loading ends the current run and returns to the lobby.",
                    "载入后将结束当前对局并返回大厅。",
                ),
                15.,
                RED,
            );
        }
        button(
            ui,
            t,
            rect(296., 308., 192., 41.),
            Action::Cancel,
            t.t("Cancel", "取消"),
            false,
            17.,
        );
        button(
            ui,
            t,
            rect(526., 308., 192., 41.),
            Action::Confirm,
            t.t("Load save", "确认载入"),
            true,
            17.,
        );
        return;
    }
    button(
        ui,
        t,
        rect(225., 146., 270., 39.),
        Action::Export,
        t.t("Export JSON", "导出 JSON 存档"),
        false,
        16.,
    );
    button(
        ui,
        t,
        rect(511., 146., 272., 39.),
        Action::Load(Source::Import),
        t.t("Import JSON", "导入 JSON 存档"),
        false,
        16.,
    );
    label(
        ui,
        t,
        rect(225., 199., 558., 28.),
        t.t(
            "Automatic backups   ·   newest first",
            "自动备份    ·    从新到旧",
        ),
        16.,
        GOLD,
    );
    line(ui, 225., 231., 558.);
    for i in 0..BACKUPS {
        let y = 239. + 44. * i as f32;
        label(
            ui,
            t,
            rect(226., y, 138., 35.),
            format!("{}  {}", t.t("Backup", "备份"), i + 1),
            15.,
            PALE,
        );
        match AccountSave::restore(i) {
            Ok(a) => {
                let h = a.hero();
                let who = if h.name.is_empty() || (!t.fonts.has_zh && !h.name.is_ascii()) {
                    t.lang.race(h.race)
                } else {
                    &h.name
                };
                let caption = format!(
                    "{who}   ·   {}   ·   {} {}",
                    t.lang.class(&data::CLASSES[a.active_class]),
                    a.gold,
                    t.t("gold", "金币")
                );
                label(ui, t, rect(360., y, 300., 35.), caption, 14., MUTE);
                button(
                    ui,
                    t,
                    rect(669., y, 114., 33.),
                    Action::Load(Source::Backup(i)),
                    t.t("Restore", "恢复"),
                    false,
                    15.,
                );
            }
            Err(_) => label(
                ui,
                t,
                rect(360., y, 300., 35.),
                t.t("Unavailable", "暂无可用备份"),
                14.,
                MUTE,
            ),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    roots: Query<Entity, With<Overlay>>,
    state: Res<Options>,
    focus: Res<UiFocus>,
    phase: Res<State<Phase>>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    art: Res<GlueArt>,
    s: Res<SurvivorsSettings>,
) {
    if !focus.modal || focus.planning {
        for e in &roots {
            commands.entity(e).despawn();
        }
        return;
    }
    if !roots.is_empty() && !state.is_changed() && !lang.is_changed() {
        return;
    }
    for e in &roots {
        commands.entity(e).despawn();
    }
    let t = Theme {
        lang: *lang,
        fonts: &fonts,
        art: &art,
    };
    commands
        .spawn((
            Overlay,
            GlobalZIndex(720),
            center(fill()),
            Interaction::default(),
            FocusPolicy::Block,
            BackgroundColor(Color::srgba(0., 0., 0., 0.77)),
        ))
        .with_children(|screen| {
            screen
                .spawn(frame(Node {
                    width: px(832.),
                    height: px(574.),
                    ..default()
                }))
                .with_children(|ui| {
                    trim(ui, t);
                    label(
                        ui,
                        t,
                        center(rect(0., 17., 210., 51.)),
                        t.t("Options", "选项"),
                        26.,
                        GOLD,
                    );
                    label(
                        ui,
                        t,
                        rect(224., 24., 563., 39.),
                        state.page.title(t),
                        22.,
                        GOLD,
                    );
                    line(ui, 25., 74., 780.);
                    for (i, page) in Page::TABS.into_iter().enumerate() {
                        button(
                            ui,
                            t,
                            rect(24., 95. + i as f32 * 54., 162., 43.),
                            Action::Tab(page),
                            page.title(t),
                            page == state.page,
                            16.,
                        );
                    }
                    if state.page == Page::Account {
                        saves(ui, t, &state, *phase.get() == Phase::Paused);
                    } else {
                        preferences(ui, t, &state, &mut s.clone());
                    }
                    line(ui, 25., 483., 780.);
                    let (msg, col) = if let Some((en, zh, ok)) = state.feedback {
                        (t.t(en, zh).to_owned(), if ok { GREEN } else { RED })
                    } else {
                        (state.page.hint(t, &s), MUTE)
                    };
                    label(ui, t, rect(27., 496., 570., 58.), msg, 14., col);
                    button(
                        ui,
                        t,
                        rect(636., 503., 163., 42.),
                        Action::Close,
                        t.t("Done", "完成"),
                        true,
                        18.,
                    );
                });
        });
}

// The render target is reallocated on scale changes, so only resize it after releasing the thumb.
fn apply_settings(
    s: Res<SurvivorsSettings>,
    mouse: Res<ButtonInput<MouseButton>>,
    sound: Option<ResMut<crate::sound::SoundConfig>>,
    video: Option<ResMut<crate::video::VideoConfig>>,
    scale: Option<ResMut<crate::world_backdrop::RenderScale>>,
    mut resize: Local<bool>,
) {
    if s.is_changed() {
        *resize = true;
        if let Some(mut cfg) = sound {
            cfg.enabled = s.sound_enabled;
            cfg.master = s.master_vol;
            cfg.sfx = s.sfx_vol;
            cfg.music = s.music_vol;
            cfg.ambience = s.ambient_vol;
            cfg.background_sound = s.sound_in_background;
        }
        if let Some(mut cfg) = video {
            let vsync = s.vsync && !crate::video::novsync_env();
            if cfg.vsync != vsync {
                cfg.vsync = vsync;
            }
        }
    }
    if *resize && !mouse.pressed(MouseButton::Left) {
        if let Some(mut render) = scale {
            if crate::webenv::var("WOW_RENDER_SCALE").is_none() && render.0 != s.render_scale {
                render.0 = s.render_scale;
            }
        }
        *resize = false;
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn bank_badge(
    mut commands: Commands,
    root: Query<Entity, With<hud::HudRoot>>,
    mut badge: Query<(Entity, &mut BorderColor, &Children), With<Badge>>,
    mut text: Query<(&mut Text, &mut TextFont)>,
    time: Res<Time<Real>>,
    s: Res<SurvivorsSettings>,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
) {
    if !s.bank_level_ups
        || run.pending_levels == 0
        || *phase.get() != Phase::Playing
        || run.dead_t.is_some()
    {
        for (e, ..) in &mut badge {
            commands.entity(e).despawn();
        }
        return;
    }
    let f = fonts.get(*lang);
    let msg = format!(
        "{} ({})    [{}]",
        lang.text("Level up", "升级"),
        run.pending_levels,
        s.key_banked_levelup
    );
    let glow = 0.61 + 0.38 * (time.elapsed_secs() * 5.).sin();
    let tint = BorderColor::all(GOLD.with_alpha(glow));
    if let Ok((_, mut edge, kids)) = badge.single_mut() {
        *edge = tint;
        for child in kids.iter() {
            if let Ok((mut label, mut font)) = text.get_mut(child) {
                if label.0 != msg {
                    label.0.clone_from(&msg);
                }
                if font.font != *f {
                    font.font = f.clone();
                }
            }
        }
    } else if let Ok(e) = root.single() {
        commands.entity(e).with_children(|ui| {
            ui.spawn((
                Badge,
                FocusPolicy::Pass,
                tint,
                BackgroundColor(Color::srgba(0.27, 0.056, 0.008, 0.92)),
                center(Node {
                    border: UiRect::all(px(2.)),
                    border_radius: BorderRadius::all(px(5.)),
                    ..rect(14., 128., 190., 38.)
                }),
            ))
            .with_children(|b| {
                b.spawn((hud::text_bundle(f, msg, 17., GOLD), FocusPolicy::Pass));
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_is_owned_by_the_innermost_dialog() {
        let mut app = App::new();
        app.insert_resource(State::new(Phase::Paused))
            .init_resource::<NextState<Phase>>()
            .init_resource::<Run>()
            .init_resource::<Selection>()
            .init_resource::<AccountSave>()
            .init_resource::<SurvivorsSettings>()
            .init_resource::<Lobby>()
            .init_resource::<LobbyCatalog>()
            .init_resource::<GlueClicks>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(UiFocus {
                modal: true,
                ..default()
            })
            .insert_resource(Options {
                binding: Some(Binding::Levels),
                ..default()
            })
            .add_systems(Update, (hud::keys, handle).chain());
        for (modal, resumed) in [(true, false), (false, false), (false, true)] {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(KeyCode::Escape);
            app.update();
            assert!(app.world().resource::<Options>().binding.is_none());
            assert_eq!(app.world().resource::<UiFocus>().modal, modal);
            assert_eq!(
                matches!(
                    app.world().resource::<NextState<Phase>>(),
                    NextState::Pending(Phase::Playing)
                ),
                resumed
            );
        }
    }

    #[test]
    fn controls_cover_saved_settings_without_clobbering_other_keys() {
        let mut s = SurvivorsSettings::default();
        assert_eq!(Page::TABS.iter().map(|p| p.rows().len()).sum::<usize>(), 29);
        assert_eq!(s.key_privacy, "F9");
        assert!(Binding::Privacy.set(&mut s, 'Z'));
        for key in ['W', 'G', 'C', 'R', '1', 'P', 'M', 'Z'] {
            assert!(!Binding::Levels.set(&mut s, key));
        }
        assert_eq!(s.key_banked_levelup, 'L');
        assert!(Binding::Levels.set(&mut s, 'Q'));
        assert_eq!(s.key_banked_levelup, 'Q');
        assert_eq!(s.key_reroll, 'R');
    }
    #[test]
    fn sliders_round_and_clamp_to_the_declared_range() {
        for p in Page::TABS {
            for &(_, _, control) in p.rows() {
                if let Field::Bar(b) = control {
                    assert_eq!(b.at(-3.), b.min);
                    assert!((b.at(2.) - b.max).abs() < 0.00001);
                    assert!((b.fraction(b.at(0.5)) - 0.5).abs() < 0.001);
                }
            }
        }
    }
}
