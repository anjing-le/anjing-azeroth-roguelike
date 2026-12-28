//! One modal, shared between the lobby and pause menu. Controls operate directly on the
//! persisted settings resource, and escape is consumed by the innermost active editor.
use super::super::{
    chest,
    profile::{save_code, BACKUPS, EXCHANGE},
    settings::{self, CameraMode, MobilePerf, NumberMode, StickMode, TextMode, TouchMode},
    touch,
};
use super::*;
#[cfg(not(target_arch = "wasm32"))]
use crate::textinput::{wayland_display, HostClipboard};
use bevy::{
    input::keyboard::KeyboardInput,
    ui::RelativeCursorPosition,
    window::{Ime, RawHandleWrapper},
};

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Options>()
        .add_systems(Update, pause_entry)
        .add_systems(
            Update,
            (
                save_actions.run_if(super::super::privacy::visible),
                handle,
                save_ime,
            )
                .chain()
                .after(hud::keys)
                .before(armory_ui::edit_name),
        )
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
    Touch,
    Layout,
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
    Performance,
    Bar(Bar),
    Key(Binding),
    Camera,
    TouchMode,
    StickMode,
    Numbers,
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
            "scale" => format!("{value:.2}x"),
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
    const TABS: [Self; 9] = [
        Self::Controls,
        Self::Touch,
        Self::Layout,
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
            Self::Touch => t.t("Touch", "触控"),
            Self::Layout => t.t("Touch layout", "触控布局"),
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
                        ("Camera mode [V]", "镜头模式 [V]", Field::Camera),
                        ("Smart Camera", "智能视角", Switch(|s| &mut s.smart_camera)),
                        (
                            "Mouse zoom limit",
                            "鼠标最大视距",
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
            Self::Touch => {
                const {
                    &[
                        ("Touch controls", "触控操作", Field::TouchMode),
                        (
                            "Starting distance (yd)",
                            "默认视距（码）",
                            Field::Bar(Bar::new(
                                |s| &mut s.default_camera_dist,
                                settings::TOUCH_NEAR,
                                settings::TOUCH_FAR,
                                1.,
                                "",
                            )),
                        ),
                        (
                            "Look sensitivity",
                            "触控镜头灵敏度",
                            Field::Bar(Bar::new(|s| &mut s.touch_sensitivity, 0.2, 3., 0.1, "x")),
                        ),
                        (
                            "Pinch sensitivity",
                            "双指缩放灵敏度",
                            Field::Bar(Bar::new(|s| &mut s.pinch_sensitivity, 0.2, 3., 0.1, "x")),
                        ),
                    ]
                }
            }
            Self::Layout => {
                const {
                    &[
                        ("Stick mode", "摇杆模式", Field::StickMode),
                        (
                            "Horizontal X",
                            "水平偏移 X",
                            Field::Bar(Bar::new(
                                |s| &mut s.touch_layout.offset_x,
                                -1.,
                                1.,
                                0.01,
                                "%",
                            )),
                        ),
                        (
                            "Vertical Y",
                            "垂直偏移 Y",
                            Field::Bar(Bar::new(
                                |s| &mut s.touch_layout.offset_y,
                                -1.,
                                1.,
                                0.01,
                                "%",
                            )),
                        ),
                        (
                            "Size",
                            "摇杆大小",
                            Field::Bar(Bar::new(
                                |s| &mut s.touch_layout.scale,
                                0.75,
                                1.35,
                                0.01,
                                "scale",
                            )),
                        ),
                        (
                            "Opacity",
                            "摇杆透明度",
                            Field::Bar(Bar::new(
                                |s| &mut s.touch_layout.opacity,
                                0.10,
                                0.80,
                                0.01,
                                "%",
                            )),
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
                            "Health bar at feet",
                            "显示脚底血条",
                            Switch(|s| &mut s.show_hero_foot_bar),
                        ),
                        (
                            "Pause on unfocus",
                            "切后台自动暂停",
                            Switch(|s| &mut s.auto_pause_unfocus),
                        ),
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
                        ("Floating combat text", "浮动战斗信息", Field::Numbers),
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
                        ("Mobile quality", "移动端性能", Field::Performance),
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
            Self::Touch => t.t(
                "Release the stick and pinch outside it to zoom. Double-tap open ground to recenter.",
                "松开摇杆，在摇杆区外双指缩放。双击空地回正。默认视距在新开局时生效。",
            ),
            Self::Layout => t.t("Drag to preview", "拖动实时预览"),
            Self::Interface => t.t(
                "The final damage summary always appears at the end of a run.",
                "无论是否置顶，结算时都会显示本局伤害统计。",
            ),
            Self::Combat => t.t(
                "Compact shows heavy, critical and combined hits, healing and incoming damage.",
                "精简模式仅显示重击、暴击、合并的大额伤害及自身治疗和受伤。",
            ),
            Self::Graphics => t.t(
                "Power saver caps terrain at 180 yd and particles at 30%. Balanced uses 220 yd and 50%. High restores your settings.",
                "省电限制地形视距为 180 码、粒子密度为 30%。均衡为 220 码、50%。高画质恢复原设置。",
            ),
            Self::Sound => t.t(
                "Each channel is also affected by master volume.",
                "各声道音量同时受主音量控制。",
            ),
            Self::Keys => t.t(
                "C Character   P Spells   N Talents   M Map   V Camera   F Mobility   Esc Menu",
                "C 人物    P 构筑    N 天赋    M 地图    V 视角    F 位移    Esc 菜单。老板键可用 F1–F12。",
            ),
            Self::Account => t.t(
                "Paste a save code or old JSON. Review the account before replacing it.",
                "支持存档码和旧版 JSON。核对并确认后才会覆盖当前账号。",
            ),
        }
        .to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Code,
    Import,
    Backup(usize),
}
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Open,
    Close,
    Tab(Page),
    Change(usize),
    ResetLayout,
    CopyCode,
    EditCode,
    ClearCode,
    CheckCode,
    #[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
    TogglePath,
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
    confirm: Option<(Source, AccountSave)>,
    draft: Option<String>,
    #[cfg(target_arch = "wasm32")]
    pending: Option<crossbeam_channel::Receiver<browser::Outcome>>,
    default_path: bool,
    feedback: Option<(&'static str, &'static str, bool)>,
}
impl Options {
    pub(in crate::survivors) fn layout_preview(&self) -> bool {
        self.page == Page::Layout
    }
    pub(in crate::survivors) fn rebinding(&self) -> bool {
        self.binding.is_some()
    }
    pub(super) fn open(&mut self, focus: &mut UiFocus) {
        self.reset();
        self.default_path = false;
        focus.modal = true;
    }
    fn reset(&mut self) {
        self.feedback = None;
        self.binding = None;
        self.confirm = None;
        self.draft = None;
        #[cfg(target_arch = "wasm32")]
        {
            self.pending = None;
        }
    }
    // Keep the exact validated snapshot until confirmation, even if the
    // clipboard, the selected file or a backup changes in the meantime.
    fn preview(&mut self, source: Source, result: std::io::Result<AccountSave>) {
        self.confirm = None;
        match result {
            Ok(save) => {
                self.reset();
                self.confirm = Some((source, save));
            }
            Err(_) => {
                self.feedback = Some((
                    "Invalid save or checksum. Check the complete code or JSON file.",
                    "存档无效或校验失败，请检查存档码是否完整或 JSON 文件是否正确。",
                    false,
                ));
            }
        }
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
            Field::Performance => {
                s.mobile_perf = match s.mobile_perf {
                    MobilePerf::PowerSaver => MobilePerf::Balanced,
                    MobilePerf::Balanced => MobilePerf::High,
                    MobilePerf::High => MobilePerf::PowerSaver,
                };
            }
            Field::StickMode => {
                s.touch_layout.mode = match s.touch_layout.mode {
                    StickMode::Fixed => StickMode::Floating,
                    StickMode::Floating => StickMode::Fixed,
                };
            }
            Field::TouchMode => {
                s.touch_controls = match s.touch_controls {
                    TouchMode::Auto => TouchMode::On,
                    TouchMode::On => TouchMode::Off,
                    TouchMode::Off => TouchMode::Auto,
                }
            }
            Field::Camera => {
                s.camera_follow_mode = match s.camera_follow_mode {
                    CameraMode::Fixed => CameraMode::Follow,
                    CameraMode::Follow => CameraMode::Orbit,
                    CameraMode::Orbit => CameraMode::Fixed,
                }
            }
            Field::Numbers => {
                s.floating_combat_text = match s.floating_combat_text {
                    NumberMode::Compact => NumberMode::Standard,
                    NumberMode::Standard => NumberMode::Off,
                    NumberMode::Off => NumberMode::Compact,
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
    roots: Query<Entity, Added<hud::PausePanel>>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
) {
    for e in &roots {
        let entry = cmds
            .spawn((
                Button,
                Skin::Button,
                Action::Open,
                hud::ScreenPart::PauseButton,
                Hot(EDGE),
                BackgroundColor(DARK),
                BorderColor::all(EDGE),
                center(Node {
                    width: px(240),
                    height: px(46),
                    border: UiRect::all(px(2)),
                    ..default()
                }),
            ))
            .with_children(|b| {
                b.spawn((
                    i18n::Words("Options", "选项"),
                    hud::PhoneText(20., 30.),
                    hud::centered_bundle(fonts.get(*lang), lang.text("Options", "选项"), 20., PALE),
                    FocusPolicy::Pass,
                ));
            })
            .id();
        cmds.entity(e).insert_children(2, &[entry]);
    }
}

const COPIED: (&str, &str, bool) = (
    "Save code copied. Paste it on your phone or computer.",
    "已复制存档码，可直接粘贴发给手机或电脑。",
    true,
);
const PASTE_MANUALLY: (&str, &str, bool) = (
    "Clipboard unavailable or empty. Paste or type in the field below.",
    "剪贴板为空或不可用，请在输入框中粘贴或输入存档码。",
    false,
);

#[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
fn json_dialog(window: Option<Entity>, lang: Locale, export: bool) -> Option<std::path::PathBuf> {
    use bevy::winit::WINIT_WINDOWS;
    let dialog = rfd::FileDialog::new().add_filter("JSON", &["json"]);
    // Do not borrow winit across a native modal event loop.
    let dialog =
        WINIT_WINDOWS.with_borrow(
            |windows| match window.and_then(|id| windows.get_window(id)) {
                Some(parent) => dialog.set_parent(&**parent),
                None => dialog,
            },
        );
    if export {
        dialog
            .set_title(lang.text("Export save", "导出存档"))
            .set_file_name(EXCHANGE)
            .save_file()
    } else {
        dialog
            .set_title(lang.text("Import save", "导入存档"))
            .pick_file()
    }
}

fn exchange_json(
    state: &mut Options,
    account: &AccountSave,
    export: bool,
    _window: Option<Entity>,
    _lang: Locale,
) {
    state.reset();
    // Cancellation is never permission to overwrite the default export.
    #[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
    if !state.default_path {
        let Some(path) = json_dialog(_window, _lang, export) else {
            return;
        };
        if export {
            state.exported(account.export_to(&path));
        } else {
            state.preview(Source::Import, AccountSave::import_from(&path));
        }
        return;
    }
    if export {
        state.exported(account.export());
    } else {
        state.preview(Source::Import, AccountSave::import_file());
    }
}

impl Options {
    fn exported(&mut self, result: std::io::Result<()>) {
        self.feedback = Some(match result {
            Ok(()) => ("JSON save exported.", "已导出 JSON 存档。", true),
            Err(_) => (
                "Could not write the JSON file.",
                "无法写入 JSON 文件。",
                false,
            ),
        });
    }

    fn check_draft(&mut self) {
        let result = AccountSave::import(self.draft.as_deref().unwrap_or_default());
        self.preview(Source::Code, result);
    }

    fn pasted(&mut self, text: Option<String>, manual: bool) {
        if let Some(s) = text.filter(|s| !s.trim().is_empty()) {
            if manual {
                self.draft.get_or_insert_default().push_str(&s);
                self.feedback = None;
            } else {
                self.preview(Source::Code, AccountSave::import(&s));
            }
        } else {
            self.draft.get_or_insert_default();
            self.feedback = Some(PASTE_MANUALLY);
        }
    }
}

// Browsers gate the clipboard behind asynchronous permission checks. Dropping
// the receiver on cancel/page change prevents a late paste from opening a dialog.
#[cfg(target_arch = "wasm32")]
mod browser {
    use super::*;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::{spawn_local, JsFuture};

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(catch, js_namespace = ["navigator", "clipboard"], js_name = readText)]
        fn read() -> Result<js_sys::Promise, JsValue>;
        #[wasm_bindgen(catch, js_namespace = ["navigator", "clipboard"], js_name = writeText)]
        fn write(code: &str) -> Result<js_sys::Promise, JsValue>;
    }

    pub(super) enum Outcome {
        Copied,
        CopyManually(String),
        Paste(Option<String>, bool),
    }

    pub(super) fn request(state: &mut Options, code: Option<String>, manual: bool) {
        let (tx, rx) = crossbeam_channel::bounded(1);
        state.pending = Some(rx);
        let promise = code.as_deref().map_or_else(read, write);
        spawn_local(async move {
            let value = match promise {
                Ok(p) => JsFuture::from(p).await.ok(),
                Err(_) => None,
            };
            let _ = tx.try_send(match code {
                Some(_) if value.is_some() => Outcome::Copied,
                Some(c) => Outcome::CopyManually(c),
                None => Outcome::Paste(value.and_then(|v| v.as_string()), manual),
            });
        });
    }

    pub(super) fn prompt(l: Locale) -> Option<String> {
        web_sys::window()?
            .prompt_with_message(l.text("Paste save code or JSON", "粘贴存档码或 JSON"))
            .ok()?
    }

    pub(super) fn finish(state: &mut Options, outcome: Outcome, lang: Locale) {
        state.pending = None;
        match outcome {
            Outcome::Copied => state.feedback = Some(COPIED),
            Outcome::CopyManually(code) => {
                if let Some(window) = web_sys::window() {
                    let _ = window.prompt_with_message_and_default(
                        lang.text("Copy this save code", "请手动复制存档码"),
                        &code,
                    );
                }
            }
            Outcome::Paste(text, manual) => state.pasted(text.or_else(|| prompt(lang)), manual),
        }
    }
}

fn save_ime(
    state: Res<Options>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut editing: Local<bool>,
) {
    if *editing != state.draft.is_some() {
        *editing = state.draft.is_some();
        if let Ok(mut window) = windows.single_mut() {
            window.ime_enabled = *editing;
            if *editing {
                window.ime_position = Vec2::new(window.width() * 0.5, window.height() * 0.37);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn save_actions(
    mut state: ResMut<Options>,
    focus: Res<UiFocus>,
    actions: Query<(Entity, &Action)>,
    clicks: Res<GlueClicks>,
    keys: Res<ButtonInput<KeyCode>>,
    mut keyboard: MessageReader<KeyboardInput>,
    mut ime: MessageReader<Ime>,
    account: Res<AccountSave>,
    lang: Res<Locale>,
    // Same main-thread handle as character creation. Mobile pasteboards plug
    // into HostClipboard::read/write without a dependency on the desktop picker.
    #[cfg(not(target_arch = "wasm32"))] mut clipboard: NonSendMut<HostClipboard>,
    windows: Query<(Entity, Option<&RawHandleWrapper>), With<PrimaryWindow>>,
) {
    if !focus.modal
        || focus.armory_popup()
        || focus.typing
        || state.page != Page::Account
        || state.confirm.is_some()
        || keys.just_pressed(KeyCode::Escape)
    {
        return;
    }
    #[cfg(target_arch = "wasm32")]
    if let Some(rx) = &state.pending {
        if let Ok(outcome) = rx.try_recv() {
            browser::finish(&mut state, outcome, *lang);
        }
        return;
    }
    let window = windows.single().ok();
    #[cfg(not(target_arch = "wasm32"))]
    let display = wayland_display(window.and_then(|(_, raw)| raw));
    let action = actions
        .iter()
        .find_map(|(e, a)| clicks.hit(e).then_some(*a));
    let command = keys.any_pressed([
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
    ]);
    let editing = state.draft.is_some();
    match action {
        Some(Action::CopyCode) => {
            state.reset();
            let Ok(code) = save_code::encode_account(&account) else {
                state.feedback = Some(("Could not encode save.", "无法生成存档码。", false));
                return;
            };
            #[cfg(target_arch = "wasm32")]
            browser::request(&mut state, Some(code), false);
            #[cfg(not(target_arch = "wasm32"))]
            {
                clipboard.write(display, &code);
                // HostClipboard::write only logs failures. Verify before claiming success.
                if clipboard.read(display).as_deref() == Some(&code) {
                    state.feedback = Some(COPIED);
                } else {
                    state.feedback = Some((
                        "Copy failed. Use JSON export.",
                        "复制失败，请使用 JSON 导出。",
                        false,
                    ));
                }
            }
        }
        Some(Action::EditCode) => {
            state.feedback = None;
            state.draft.get_or_insert_default();
            #[cfg(target_arch = "wasm32")]
            if let Some(text) = browser::prompt(*lang) {
                state.pasted(Some(text), true);
            }
            keyboard.clear();
            ime.clear();
        }
        Some(Action::ClearCode) => {
            state.reset();
            state.draft = Some(String::new());
        }
        Some(Action::CheckCode) => state.check_draft(),
        Some(Action::Load(Source::Code)) => {
            #[cfg(target_arch = "wasm32")]
            browser::request(&mut state, None, false);
            #[cfg(not(target_arch = "wasm32"))]
            state.pasted(clipboard.read(display), false);
        }
        #[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
        Some(Action::TogglePath) => {
            state.reset();
            state.default_path = !state.default_path;
        }
        Some(Action::Export | Action::Load(Source::Import)) => exchange_json(
            &mut state,
            &account,
            action == Some(Action::Export),
            window.map(|(id, _)| id),
            *lang,
        ),
        Some(Action::Load(src @ Source::Backup(i))) => state.preview(src, AccountSave::restore(i)),
        None if editing => {
            let mut committed = false;
            for event in ime.read() {
                if let Ime::Commit { value, .. } = event {
                    state.draft.get_or_insert_default().push_str(value);
                    state.feedback = None;
                    committed = true;
                }
            }
            if committed {
                keyboard.clear();
                return;
            }
            if command && keys.just_pressed(KeyCode::KeyV) {
                #[cfg(target_arch = "wasm32")]
                browser::request(&mut state, None, true);
                #[cfg(not(target_arch = "wasm32"))]
                state.pasted(clipboard.read(display), true);
                keyboard.clear();
                return;
            }
            for event in keyboard.read().filter(|e| e.state.is_pressed() && !command) {
                match event.key_code {
                    KeyCode::Enter | KeyCode::NumpadEnter => {
                        state.check_draft();
                        break;
                    }
                    KeyCode::Backspace => {
                        state.draft.get_or_insert_default().pop();
                    }
                    _ => {
                        if let Some(text) = &event.text {
                            state.draft.get_or_insert_default().push_str(text);
                        }
                    }
                }
                state.feedback = None;
            }
        }
        _ => {}
    }
}

fn load_account(
    mut restored: AccountSave,
    catalog: &crate::entities::CharCreate,
) -> std::io::Result<(AccountSave, usize)> {
    restored.validate_looks(&catalog.0);
    let zones = super::super::zones::catalog(&restored, restored.active_map);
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
) {
    if !matches!(phase.get(), Phase::Menu | Phase::Paused) {
        if focus.modal {
            focus.modal = false;
            state.reset();
        }
        return;
    }
    if focus.typing || focus.armory_popup() {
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
        if state.confirm.is_none() && state.binding.is_none() && state.draft.is_none() {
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
        Some(Action::ResetLayout) if state.layout_preview() => {
            settings.touch_layout = default();
            state.reset();
        }
        Some(Action::Cancel) => state.reset(),
        Some(Action::Confirm) => {
            let Some(cat) = catalog else {
                state.feedback = Some((
                    "Character data not ready.",
                    "角色数据尚未就绪，请稍后重试。",
                    false,
                ));
                return;
            };
            let Some((_, save)) = state.confirm.take() else {
                return;
            };
            state.reset();
            match load_account(save, &cat) {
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
                        "Unable to write the save. Current account kept.",
                        "无法写入存档，当前账号已保留。",
                        false,
                    ));
                }
            }
        }
        _ => {}
    }
}

fn slider(
    ui: &mut ChildSpawnerCommands,
    t: Theme,
    bounds: Rect,
    font: f32,
    bar: Bar,
    s: &mut SurvivorsSettings,
) {
    let v = *(bar.value)(s);
    let (w, h) = (bounds.width() - font * 4.6, bounds.height());
    ui.spawn((
        Slider(bar),
        Interaction::default(),
        RelativeCursorPosition::default(),
        rect(bounds.min.x, bounds.min.y, w, h),
    ))
    .with_children(|b| {
        b.spawn((
            rect(0., h * 0.5 - font * 0.3, w, font * 0.6),
            BackgroundColor(Color::BLACK),
            FocusPolicy::Pass,
        ));
        b.spawn((
            Track,
            Node {
                width: percent(100. * bar.fraction(v)),
                ..rect(0., h * 0.5 - font * 0.22, w, font * 0.44)
            },
            BackgroundColor(EDGE),
            FocusPolicy::Pass,
        ))
        .with_children(|track| {
            track.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: px(-0.32 * font),
                    top: px(-0.50 * font),
                    width: px(0.64 * font),
                    height: px(1.44 * font),
                    border_radius: BorderRadius::all(px(font * 0.2)),
                    ..default()
                },
                BackgroundColor(GOLD),
                FocusPolicy::Pass,
            ));
        });
        b.spawn((
            Value,
            center(rect(w + 0.5 * font, 0., 4.1 * font, h)),
            FocusPolicy::Pass,
        ))
        .with_children(|n| {
            n.spawn(hud::centered_bundle(t.f(), bar.caption(v), font, GOLD));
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
    if !focus.modal || focus.armory_popup() {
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
                line.width = percent(100. * bar.fraction(value));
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
    area: Rect,
    pitch: f32,
    font: f32,
) {
    let label_width = area.width() * if state.layout_preview() { 0.36 } else { 0.51 };
    let height = pitch * 0.86;
    for (i, &(en, zh, field)) in state.page.rows().iter().enumerate() {
        let y = area.min.y + i as f32 * pitch;
        label(
            ui,
            t,
            rect(area.min.x, y, label_width - font * 0.6, height),
            t.t(en, zh),
            font,
            PALE,
        );
        line(ui, area.min.x, y + 0.93 * pitch, area.width());
        let (caption, on) = match field {
            Field::Switch(flag) => {
                if *flag(s) {
                    (t.t("On", "开启").to_string(), true)
                } else {
                    (t.t("Off", "关闭").to_string(), false)
                }
            }
            Field::Performance => (
                match s.mobile_perf {
                    MobilePerf::PowerSaver => t.t("Power saver", "省电"),
                    MobilePerf::Balanced => t.t("Balanced", "均衡"),
                    MobilePerf::High => t.t("High", "高画质"),
                }
                .into(),
                false,
            ),
            Field::StickMode => (
                match s.touch_layout.mode {
                    StickMode::Fixed => t.t("Fixed", "左下固定"),
                    StickMode::Floating => t.t("Floating", "小幅浮动"),
                }
                .into(),
                s.touch_layout.mode == StickMode::Floating,
            ),
            Field::TouchMode => (
                match s.touch_controls {
                    TouchMode::Auto => t.t("Auto", "自动"),
                    TouchMode::On => t.t("On", "开启"),
                    TouchMode::Off => t.t("Off", "关闭"),
                }
                .into(),
                s.touch_controls != TouchMode::Off,
            ),
            Field::Camera => (
                match s.camera_follow_mode {
                    CameraMode::Fixed => t.t("Top down", "垂直俯视"),
                    CameraMode::Follow => t.t("Chase", "移动回正"),
                    CameraMode::Orbit => t.t("Orbit", "自由旋转"),
                }
                .into(),
                false,
            ),
            Field::Numbers => (
                match s.floating_combat_text {
                    NumberMode::Compact => t.t("Compact", "精简"),
                    NumberMode::Standard => t.t("Standard", "标准"),
                    NumberMode::Off => t.t("Off", "关闭"),
                }
                .into(),
                s.floating_combat_text != NumberMode::Off,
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
                let bounds = Rect::new(area.min.x + label_width, y, area.max.x, y + height);
                slider(ui, t, bounds, font, bar, s);
                continue;
            }
        };
        button(
            ui,
            t,
            rect(
                area.max.x - area.width() * 0.40,
                y,
                area.width() * 0.40,
                height,
            ),
            Action::Change(i),
            caption,
            on,
            font,
        );
    }
}

fn account_caption(t: Theme, a: &AccountSave) -> String {
    let h = a.hero();
    let who = if h.name.is_empty() || (!t.fonts.has_zh && !h.name.is_ascii()) {
        t.lang.race(h.race)
    } else {
        &h.name
    };
    format!(
        "{who}   ·   {}   ·   {} {}",
        t.lang.class(&data::CLASSES[a.active_class]),
        a.gold,
        t.t("expedition coins", "远征币")
    )
}

// Bound the rendered text even when the pasted save is many kilobytes long.
fn draft_caption(t: Theme, draft: Option<&str>) -> String {
    match draft {
        None => t
            .t("Click to paste a code or JSON", "点此手动粘贴存档码或 JSON")
            .into(),
        Some("") => t
            .t(
                "Paste (Ctrl / Cmd + V) or type here |",
                "按 Ctrl / Cmd + V 粘贴，或直接输入 |",
            )
            .into(),
        Some(text) => {
            let tail = text
                .chars()
                .rev()
                .filter(|c| !c.is_control())
                .take(16)
                .collect::<Vec<_>>();
            let suffix: String = tail.into_iter().rev().collect();
            let count = text.chars().count();
            format!(
                "{}{}|   ({})",
                if count > 16 { "…" } else { "" },
                suffix,
                count
            )
        }
    }
}

fn saves(ui: &mut ChildSpawnerCommands, t: Theme, state: &Options, paused: bool) {
    if let Some((src, save)) = &state.confirm {
        label(
            ui,
            t,
            center(rect(226., 128., 558., 45.)),
            account_caption(t, save),
            17.,
            PALE,
        );
        let msg = match src {
            Source::Code => t
                .t(
                    "Replace this account with the pasted save?",
                    "用粘贴的存档覆盖当前账号？",
                )
                .to_owned(),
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
        let warning = if paused {
            t.t(
                "Loading ends the current run and returns to the lobby.",
                "载入后将结束当前对局并返回大厅。",
            )
        } else {
            t.t(
                "Loading clears any suspended run.",
                "载入后将清除本机的暂离进度。",
            )
        };
        label(
            ui,
            t,
            center(rect(226., 245., 558., 31.)),
            warning,
            15.,
            RED,
        );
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
        rect(225., 88., 270., 38.),
        Action::CopyCode,
        t.t("Copy save code", "复制存档码"),
        false,
        16.,
    );
    button(
        ui,
        t,
        rect(511., 88., 272., 38.),
        Action::Load(Source::Code),
        t.t("Paste and import code", "粘贴存档码导入"),
        false,
        16.,
    );
    button(
        ui,
        t,
        rect(225., 135., 350., 35.),
        Action::EditCode,
        draft_caption(t, state.draft.as_deref()),
        state.draft.is_some(),
        14.,
    );
    button(
        ui,
        t,
        rect(583., 135., 77., 35.),
        Action::ClearCode,
        t.t("Clear", "清空"),
        false,
        14.,
    );
    button(
        ui,
        t,
        rect(669., 135., 114., 35.),
        Action::CheckCode,
        t.t("Review", "校验导入"),
        false,
        15.,
    );
    button(
        ui,
        t,
        rect(225., 181., 188., 35.),
        Action::Export,
        t.t("Export JSON", "导出 JSON 存档"),
        false,
        15.,
    );
    button(
        ui,
        t,
        rect(422., 181., 188., 35.),
        Action::Load(Source::Import),
        t.t("Import JSON", "导入 JSON 存档"),
        false,
        15.,
    );
    #[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
    button(
        ui,
        t,
        rect(619., 181., 164., 35.),
        Action::TogglePath,
        if state.default_path {
            t.t("Use file picker", "改用文件对话框")
        } else {
            t.t("Use default file", "改用默认文件")
        },
        state.default_path,
        14.,
    );
    #[cfg(any(target_arch = "wasm32", target_os = "ios", target_os = "android"))]
    label(ui, t, rect(619., 181., 164., 35.), EXCHANGE, 13., MUTE);
    label(
        ui,
        t,
        rect(225., 226., 558., 28.),
        t.t(
            "Automatic backups   ·   newest first",
            "自动备份    ·    从新到旧",
        ),
        16.,
        GOLD,
    );
    line(ui, 225., 256., 558.);
    for i in 0..BACKUPS {
        let y = 264. + 42. * i as f32;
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
                label(
                    ui,
                    t,
                    rect(360., y, 300., 35.),
                    account_caption(t, &a),
                    14.,
                    MUTE,
                );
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

// Keep the left 36% clear so the preview occupies its exact in-game footprint.
fn layout_bounds(size: Vec2) -> Rect {
    let safe = touch::safe_area(size);
    let w = (safe.max.x - size.x * 0.38).clamp(1., 540.);
    let h = safe.height().clamp(1., 406.);
    let y = safe.center().y - h * 0.5;
    Rect::new(safe.max.x - w, y, safe.max.x, y + h)
}

fn layout_page(
    screen: &mut ChildSpawnerCommands,
    t: Theme,
    state: &Options,
    s: &mut SurvivorsSettings,
    size: Vec2,
    scale: f32,
) {
    let bounds = layout_bounds(size);
    let dim = bounds.size() / scale;
    let pitch = dim.y / 7.3;
    let font = (pitch * 0.31).min(dim.x / 25.);
    let pad = font;
    screen
        .spawn(frame(rect(
            bounds.min.x / scale,
            bounds.min.y / scale,
            dim.x,
            dim.y,
        )))
        .with_children(|ui| {
            label(
                ui,
                t,
                rect(pad, 0., dim.x * 0.60, pitch),
                state.page.title(t),
                font * 1.2,
                GOLD,
            );
            button(
                ui,
                t,
                rect(dim.x * 0.64, pitch * 0.1, dim.x * 0.36 - pad, pitch * 0.82),
                Action::Tab(Page::Touch),
                t.t("Back", "返回"),
                false,
                font,
            );
            preferences(
                ui,
                t,
                state,
                s,
                Rect::new(pad, pitch, dim.x - pad, 6. * pitch),
                pitch,
                font,
            );
            let width = (dim.x - 3. * pad) * 0.5;
            for (i, action, label) in [
                (0., Action::ResetLayout, t.t("Reset layout", "恢复默认")),
                (1., Action::Close, t.t("Done", "完成")),
            ] {
                button(
                    ui,
                    t,
                    rect(pad + (width + pad) * i, 6.1 * pitch, width, pitch * 0.90),
                    action,
                    label,
                    i == 1.,
                    font,
                );
            }
        });
}

fn footer_message(t: Theme, state: &Options, s: &SurvivorsSettings) -> (String, Color) {
    if let Some((en, zh, ok)) = state.feedback {
        (t.t(en, zh).to_owned(), if ok { GREEN } else { RED })
    } else if state.page == Page::Account && state.default_path && state.confirm.is_none() {
        let path = crate::local_state::home()
            .map(|dir| dir.join(EXCHANGE).display().to_string())
            .unwrap_or_else(|| EXCHANGE.into());
        (path, MUTE)
    } else {
        (state.page.hint(t, s), MUTE)
    }
}

/// A single row of tabs leaves the full width for the two sensitivity tracks.
fn phone_options(
    screen: &mut ChildSpawnerCommands,
    t: Theme,
    state: &Options,
    s: &mut SurvivorsSettings,
    size: Vec2,
    scale: f32,
    paused: bool,
) {
    let safe = touch::safe_area(size);
    let dim = safe.size().min(Vec2::new(830., 440.)) / scale;
    let origin = safe.center() / scale - dim * 0.5;
    let pad = dim.y * 0.025;
    let tab = (dim.x - pad * 2.) / Page::TABS.len() as f32;
    let bar = dim.y * 0.145;
    let font = (dim.y * 0.045).min(tab * 0.225);
    screen
        .spawn(frame(rect(origin.x, origin.y, dim.x, dim.y)))
        .with_children(|ui| {
            for (i, page) in Page::TABS.into_iter().enumerate() {
                let title = match page {
                    Page::Controls => t.t("Control", "控制"),
                    Page::Layout => t.t("Layout", "触控布局"),
                    Page::Interface => t.t("UI", "界面"),
                    Page::Graphics => t.t("Video", "图像"),
                    Page::Keys => t.t("Keys", "按键"),
                    Page::Account => t.t("Save", "存档"),
                    _ => page.title(t),
                };
                button(
                    ui,
                    t,
                    rect(pad + i as f32 * tab, pad, tab - pad * 0.48, bar - pad),
                    Action::Tab(page),
                    title,
                    page == state.page,
                    font * 0.94,
                );
            }
            let area = Rect::new(pad * 2., bar + pad, dim.x - pad * 2., dim.y - bar - pad);
            if state.page == Page::Account {
                // Keep the save editor and confirmation prompts on the same coordinate grid.
                let zoom = (area.height() / 384.).min(area.width() / 562.);
                let origin = area.center() - Vec2::new(279., 192.);
                ui.spawn((
                    rect(origin.x, origin.y, 558., 384.),
                    UiTransform::from_scale(Vec2::splat(zoom)),
                ))
                .with_children(|host| {
                    host.spawn(rect(-225., -88., 832., 574.))
                        .with_children(|body| saves(body, t, state, paused));
                });
            } else {
                let pitch = area.height() / (state.page.rows().len().max(4) as f32);
                preferences(ui, t, state, s, area, pitch, font);
            }
            let (message, color) = footer_message(t, state, s);
            label(
                ui,
                t,
                rect(pad * 2., dim.y - bar, dim.x * 0.74, bar - pad),
                message,
                font * 0.84,
                color,
            );
            button(
                ui,
                t,
                rect(dim.x * 0.8, dim.y - bar, dim.x * 0.2 - pad, bar - pad),
                Action::Close,
                t.t("Done", "完成"),
                true,
                font,
            );
        });
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    roots: Query<Entity, With<Overlay>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Res<UiScale>,
    touch: Res<touch::TouchUi>,
    mut previous: Local<Option<(Vec2, f32, bool)>>,
    state: Res<Options>,
    focus: Res<UiFocus>,
    phase: Res<State<Phase>>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    art: Res<GlueArt>,
    s: Res<SurvivorsSettings>,
) {
    if !focus.modal || focus.armory_popup() {
        for e in &roots {
            commands.entity(e).despawn();
        }
        return;
    }
    let Ok(window) = windows.single() else { return };
    let viewport = (window.size(), scale.0, touch.mobile_layout());
    if !roots.is_empty() && !state.is_changed() && !lang.is_changed() && *previous == Some(viewport)
    {
        return;
    }
    *previous = Some(viewport);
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
            BackgroundColor(Color::srgba(
                0.,
                0.,
                0.,
                if state.layout_preview() { 0.24 } else { 0.77 },
            )),
        ))
        .with_children(|screen| {
            if state.layout_preview() {
                layout_page(screen, t, &state, &mut s.clone(), viewport.0, viewport.1);
                return;
            }
            if viewport.2 {
                phone_options(
                    screen,
                    t,
                    &state,
                    &mut s.clone(),
                    viewport.0,
                    viewport.1,
                    *phase.get() == Phase::Paused,
                );
                return;
            }
            screen
                .spawn(frame(Node {
                    width: px(832.),
                    height: px(574.),
                    ..default()
                }))
                .with_children(|ui| {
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
                            rect(24., 84. + i as f32 * 44., 162., 40.),
                            Action::Tab(page),
                            page.title(t),
                            page == state.page,
                            16.,
                        );
                    }
                    if state.page == Page::Account {
                        saves(ui, t, &state, *phase.get() == Phase::Paused);
                    } else {
                        preferences(
                            ui,
                            t,
                            &state,
                            &mut s.clone(),
                            Rect::new(226., 92., 795., 473.),
                            54_f32.min(381. / state.page.rows().len() as f32),
                            16.,
                        );
                    }
                    line(ui, 25., 483., 780.);
                    let (msg, col) = footer_message(t, &state, &s);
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
    touches: Res<Touches>,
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
    if *resize && !mouse.pressed(MouseButton::Left) && touches.iter().next().is_none() {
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
    ui: Res<touch::TouchUi>,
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
    // The touch strip already includes a level-up button with a count.
    if ui.0
        || !(s.bank_level_ups || run.hold_levels)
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

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn manual_code_preview_and_cancel_leave_the_account_and_paused_run_intact() {
        let mut app = App::new();
        app.insert_resource(State::new(Phase::Paused))
            .init_resource::<NextState<Phase>>()
            .init_resource::<Selection>()
            .init_resource::<AccountSave>()
            .init_resource::<SurvivorsSettings>()
            .init_resource::<Lobby>()
            .init_resource::<GlueClicks>()
            .init_resource::<Locale>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_non_send_resource::<HostClipboard>()
            .add_message::<Ime>()
            .add_message::<KeyboardInput>()
            .insert_resource(UiFocus {
                modal: true,
                ..default()
            })
            .insert_resource(Options {
                page: Page::Account,
                ..default()
            })
            .add_systems(
                Update,
                (crate::glue::glue_clicks, save_actions, handle, save_ime).chain(),
            );
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        let click = |app: &mut App, action| {
            let id = app.world_mut().spawn((action, Interaction::Pressed)).id();
            app.update();
            app.world_mut().entity_mut(id).insert(Interaction::Hovered);
            app.update();
            app.world_mut().despawn(id);
        };
        click(&mut app, Action::EditCode);
        assert!(app.world().get::<Window>(window).unwrap().ime_enabled);
        let incoming = AccountSave {
            gold: 932,
            ..default()
        };
        app.world_mut().write_message(Ime::Commit {
            window,
            value: save_code::encode_account(&incoming).unwrap(),
        });
        app.update();
        click(&mut app, Action::CheckCode);
        let preview = app.world().resource::<Options>().confirm.as_ref().unwrap();
        assert_eq!(preview, &(Source::Code, incoming));
        assert!(!app.world().get::<Window>(window).unwrap().ime_enabled);
        click(&mut app, Action::Cancel);
        assert!(app.world().resource::<Options>().confirm.is_none());
        assert_eq!(
            *app.world().resource::<AccountSave>(),
            AccountSave::default()
        );
        assert!(app.world().resource::<UiFocus>().modal);
        assert!(matches!(
            *app.world().resource::<NextState<Phase>>(),
            NextState::Unchanged
        ));
    }

    #[test]
    fn empty_or_damaged_paste_never_enables_confirmation() {
        let mut options = Options::default();
        options.pasted(None, false);
        assert_eq!(options.draft.as_deref(), Some(""));
        assert!(options.confirm.is_none());
        options.pasted(Some("AZS1:00000000:e30".into()), false);
        assert!(options.confirm.is_none());
        assert!(!options.feedback.unwrap().2);
        options.pasted(Some(r#"{"heroes":[{}],"gold":17}"#.into()), false);
        assert_eq!(options.confirm.unwrap().1.gold, 17);
    }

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
    fn paused_layout_adjustments_preview_and_reset_only_the_stick() {
        for size in [
            Vec2::new(640., 360.),
            Vec2::new(874., 402.),
            Vec2::new(1280., 720.),
        ] {
            let panel = layout_bounds(size);
            assert!(panel.min.x > size.x * 0.36);
            assert!(panel.max.y <= touch::safe_area(size).max.y + 0.001);
        }
        let mut app = App::new();
        let old = SurvivorsSettings {
            pinch_sensitivity: 2.5,
            default_camera_dist: 33.,
            ..default()
        };
        app.insert_resource(State::new(Phase::Paused))
            .init_resource::<NextState<Phase>>()
            .init_resource::<Selection>()
            .init_resource::<AccountSave>()
            .init_resource::<Lobby>()
            .init_resource::<GlueClicks>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Locale>()
            .init_resource::<GlueArt>()
            .init_resource::<UiScale>()
            .insert_resource(touch::TouchUi(true))
            .insert_resource(HudFont {
                en: default(),
                zh: default(),
                has_zh: true,
            })
            .insert_resource(old.clone())
            .insert_resource(UiFocus {
                modal: true,
                ..default()
            })
            .insert_resource(Options {
                page: Page::Layout,
                ..default()
            })
            .add_systems(
                Update,
                (crate::glue::glue_clicks, handle, draw, sliders).chain(),
            );
        app.world_mut().spawn((PrimaryWindow, Window::default()));
        app.update();
        let click = |app: &mut App, action| {
            let world = app.world_mut();
            let button = world
                .query::<(Entity, &Action)>()
                .iter(world)
                .find(|(_, a)| **a == action)
                .unwrap()
                .0;
            for state in [Interaction::Pressed, Interaction::Hovered] {
                app.world_mut().entity_mut(button).insert(state);
                app.update();
            }
        };
        click(&mut app, Action::Change(0));
        let world = app.world_mut();
        for (mut pressed, mut cursor) in world
            .query_filtered::<(&mut Interaction, &mut RelativeCursorPosition), With<Slider>>()
            .iter_mut(world)
        {
            *pressed = Interaction::Pressed;
            cursor.normalized = Some(Vec2::new(0.5, 0.));
        }
        app.update();
        let layout = app.world().resource::<SurvivorsSettings>().touch_layout;
        assert_eq!(layout.mode, StickMode::Floating);
        assert_eq!((layout.offset_x, layout.offset_y), (1., 1.));
        assert!((layout.scale - 1.35).abs() < 1e-5 && (layout.opacity - 0.8).abs() < 1e-5);
        assert!(app.world().resource::<Options>().layout_preview());
        click(&mut app, Action::ResetLayout);
        assert_eq!(*app.world().resource::<SurvivorsSettings>(), old);
        assert!(app.world().resource::<UiFocus>().modal);
        click(&mut app, Action::Tab(Page::Touch));
        let world = app.world_mut();
        assert_eq!(world.query::<&Slider>().iter(world).count(), 3);
        for n in world.query_filtered::<&Node, With<Slider>>().iter(world) {
            assert!(matches!(n.height,Val::Px(h) if h >= 44.));
        }
        click(&mut app, Action::Tab(Page::Layout));
        assert!(app.world().resource::<Options>().layout_preview());
    }

    #[test]
    fn graphics_cycles_three_levels_without_changing_render_scale() {
        use MobilePerf::*;
        let mut settings = SurvivorsSettings {
            mobile_perf: Balanced,
            render_scale: 0.75,
            ..default()
        };
        let mut options = Options {
            page: Page::Graphics,
            ..default()
        };
        let i = Page::Graphics
            .rows()
            .iter()
            .position(|r| matches!(r.2, Field::Performance))
            .unwrap();
        for level in [High, PowerSaver, Balanced] {
            options.change(i, &mut settings);
            assert_eq!((settings.mobile_perf, settings.render_scale), (level, 0.75));
        }
    }

    #[test]
    fn controls_cover_saved_settings_without_clobbering_other_keys() {
        let mut s = SurvivorsSettings::default();
        assert_eq!(Page::TABS.iter().map(|p| p.rows().len()).sum::<usize>(), 42);
        let mut options = Options {
            page: Page::Interface,
            ..default()
        };
        let foot = options
            .page
            .rows()
            .iter()
            .position(|r| r.0 == "Health bar at feet")
            .unwrap();
        options.change(foot, &mut s);
        assert!(!s.show_hero_foot_bar && s.pin_dps_meter);
        let unfocus = options
            .page
            .rows()
            .iter()
            .position(|r| r.0 == "Pause on unfocus")
            .unwrap();
        options.change(unfocus, &mut s);
        assert!(!s.auto_pause_unfocus);
        options.page = Page::Controls;
        let smart = Page::Controls
            .rows()
            .iter()
            .position(|r| r.0 == "Smart Camera")
            .unwrap();
        let was_on = s.smart_camera;
        options.change(smart, &mut s);
        assert_ne!(s.smart_camera, was_on);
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
                    // Integer yard ranges can have a half-yard midpoint.
                    let half_step = 0.5 * b.step / (b.max - b.min);
                    assert!((b.fraction(b.at(0.5)) - 0.5).abs() <= half_step + 1e-5);
                }
            }
        }
    }
}
