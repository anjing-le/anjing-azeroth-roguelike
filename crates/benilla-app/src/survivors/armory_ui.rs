//! Character controls edit one class profile. The existing world avatar is also the fitting model.
use super::*;
use benilla_world::{
    dev_state::DebugState,
    model_fade::{RenderFade, UnitAppearFade, APPEAR_FADE_SECS},
    model_render::{kind_index, ModelKind},
    view::WorldCamera,
};
use bevy::{
    camera::visibility::RenderLayers,
    input::{keyboard::KeyboardInput, mouse::AccumulatedMouseMotion},
    window::Ime,
};

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Room>()
        .add_systems(PreUpdate, reserve_keys.after(bevy::input::InputSystems))
        .add_systems(Update, edit_name.after(hud::keys).before(menu_clicks))
        .add_systems(
            Update,
            (draw_name, preview, scenery, finish_preview_fade).after(build_menu),
        )
        .add_systems(
            PostUpdate,
            background.before(bevy::camera::visibility::VisibilitySystems::CheckVisibility),
        );
}

#[derive(Resource, Default)]
pub(in crate::survivors) struct Room {
    preset: Option<usize>,
    yaw: f32,
    draft: Option<String>,
    composition: String,
}

fn shift(value: u8, step: i8, count: u8) -> u8 {
    (i16::from(value) + i16::from(step)).rem_euclid(i16::from(count.max(1))) as u8
}

fn random_name(rng: &mut Rng, lang: Locale) -> String {
    let (first, last) = if lang.zh() {
        (
            ["霜", "林", "月", "星", "风", "青", "晨", "夜"],
            ["行者", "之歌", "语", "落", "羽", "之刃", "影", "逐光"],
        )
    } else {
        (
            ["Eri", "Ara", "Tal", "Gre", "Vey", "Tor", "Kri", "Zar"],
            ["na", "riel", "dan", "nor", "wyn", "ara", "ros", "in"],
        )
    };
    format!(
        "{}{}",
        first[rng.index(first.len())],
        last[rng.index(last.len())]
    )
}

impl Room {
    pub(in crate::survivors) fn begin_preset(&mut self, n: usize, name: &str, focus: &mut UiFocus) {
        self.preset = Some(n);
        self.draft = Some(name.to_owned());
        self.composition.clear();
        focus.typing = true;
    }
    pub(in crate::survivors) fn draft_for(&self, n: usize) -> Option<String> {
        (self.preset == Some(n)).then(|| {
            format!(
                "{}{}|",
                self.draft.as_deref().unwrap_or_default(),
                self.composition
            )
        })
    }
    pub(super) fn finish(&mut self, account: &mut AccountSave, focus: &mut UiFocus, save: bool) {
        if let Some(name) = self.draft.take().filter(|_| save) {
            let h = account.hero_mut();
            if let Some(n) = self.preset {
                h.presets[n].name = name.trim().to_owned();
            } else {
                h.name = name.trim().to_owned();
            }
        }
        self.preset = None;
        self.composition.clear();
        focus.typing = false;
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn edit(
        &mut self,
        action: MenuAction,
        account: &mut AccountSave,
        sel: &mut Selection,
        catalog: &crate::entities::CharCreate,
        rng: &mut Rng,
        focus: &mut UiFocus,
        lang: Locale,
    ) {
        let class = &data::CLASSES[account.active_class];
        let h = account.hero_mut();
        match action {
            MenuAction::Rotate(step) => {
                self.yaw += f32::from(step) * std::f32::consts::FRAC_PI_6;
                return;
            }
            MenuAction::Name => {
                if self.draft.is_none() {
                    self.draft = Some(h.name.clone());
                    focus.typing = true;
                }
                return;
            }
            MenuAction::RandomName => {
                h.name = random_name(rng, lang);
                return;
            }
            MenuAction::Race(race) if catalog.0.allows(race, class.id) => h.race = race,
            MenuAction::Sex(sex) if sex <= 1 => h.sex = sex,
            MenuAction::Dial(i, step) if i < 5 => {
                let counts = h.clamp_appearance(&catalog.0);
                let mut values = h.appearance.indices();
                values[i] = shift(values[i], step, counts[i]);
                h.appearance.set(values);
            }
            MenuAction::Randomize => {
                let counts = h.clamp_appearance(&catalog.0);
                h.appearance
                    .set(counts.map(|n| rng.index(n as usize) as u8));
            }
            _ => return,
        }
        h.clamp_appearance(&catalog.0);
        sel.restore(account, catalog);
    }
}

// G is also the post-processing hotkey. Text input and rebinding consume the keyboard message.
fn reserve_keys(
    focus: Res<UiFocus>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    zones: Res<LobbyCatalog>,
    sel: Res<Selection>,
) {
    if focus.typing || focus.modal {
        keys.clear_just_pressed(KeyCode::KeyG);
    }
    if *phase.get() == Phase::Menu && !zones.available(sel.map) {
        keys.clear_just_pressed(KeyCode::Enter);
    }
}

fn append_name(name: &mut String, input: &str, cjk: bool) {
    let remaining = 12_usize.saturating_sub(name.chars().count());
    name.extend(
        input
            .chars()
            .filter(|c| {
                c.is_ascii_alphanumeric()
                    || matches!(*c, ' ' | '-' | '\'')
                    || (cjk && ('\u{4e00}'..='\u{9fff}').contains(c))
            })
            .take(remaining),
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn edit_name(
    mut room: ResMut<Room>,
    mut focus: ResMut<UiFocus>,
    mut account: ResMut<AccountSave>,
    phase: Res<State<Phase>>,
    fonts: Res<HudFont>,
    mut keyboard: MessageReader<KeyboardInput>,
    mut ime: MessageReader<Ime>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    fields: Query<&Interaction, With<MenuAction>>,
) {
    if !focus.typing {
        keyboard.clear();
        ime.clear();
        return;
    }
    if *phase.get() != Phase::Menu {
        room.finish(&mut account, &mut focus, false);
        return;
    }
    let mut composing = !room.composition.is_empty();
    for event in ime.read() {
        match event {
            Ime::Preedit { value, .. } => {
                room.composition.clone_from(value);
                composing |= !value.is_empty();
            }
            Ime::Commit { value, .. } => {
                if let Some(draft) = &mut room.draft {
                    append_name(draft, value, fonts.has_zh);
                }
                room.composition.clear();
                composing = true;
            }
            Ime::Disabled { .. } => room.composition.clear(),
            _ => {}
        }
    }
    if composing {
        keyboard.clear();
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        room.finish(&mut account, &mut focus, false);
    } else if keys.just_pressed(KeyCode::Enter)
        || keys.just_pressed(KeyCode::NumpadEnter)
        || (mouse.just_pressed(MouseButton::Left)
            && !fields.iter().any(|i| *i == Interaction::Pressed))
    {
        room.finish(&mut account, &mut focus, true);
    } else if let Some(draft) = &mut room.draft {
        for e in keyboard.read().filter(|e| e.state.is_pressed()) {
            if e.key_code == KeyCode::Backspace {
                draft.pop();
            } else if let Some(s) = e.text.as_deref() {
                append_name(draft, s, fonts.has_zh);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_name(
    room: Res<Room>,
    account: Res<AccountSave>,
    fonts: Res<HudFont>,
    lang: Res<Locale>,
    time: Res<Time<Real>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
    mut texts: Query<(&mut Text, &mut TextFont, &mut TextColor), With<EditLabel>>,
    focus: Res<UiFocus>,
    phase: Res<State<Phase>>,
    mut ime_on: Local<bool>,
) {
    if *ime_on != focus.typing {
        if let Ok(mut w) = windows.single_mut() {
            w.ime_enabled = focus.typing && fonts.has_zh;
            w.ime_position = Vec2::new(w.width() * 0.44, w.height() * 0.62);
        }
        *ime_on = focus.typing;
    }
    if *phase.get() != Phase::Menu || texts.is_empty() {
        return;
    }
    let saved = &account.hero().name;
    let (s, col) = if let Some(name) = room.draft.as_ref().filter(|_| room.preset.is_none()) {
        let cursor = if time.elapsed_secs() % 1. < 0.55 {
            "|"
        } else {
            " "
        };
        (
            format!(
                "{name}{}{cursor}",
                room.composition.chars().take(12).collect::<String>()
            ),
            GOLD,
        )
    } else if saved.is_empty() || (!fonts.has_zh && !saved.is_ascii()) {
        (lang.text("Enter a name", "点击输入角色名").into(), MUTE)
    } else {
        (saved.clone(), PALE)
    };
    let f = if fonts.has_zh && !s.is_ascii() {
        &fonts.zh
    } else {
        fonts.get(*lang)
    };
    for (mut text, mut font, mut color) in &mut texts {
        if text.0 != s {
            text.0.clone_from(&s);
        }
        if font.font != *f {
            font.font = f.clone();
        }
        if color.0 != col {
            color.0 = col;
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn preview(
    phase: Res<State<Phase>>,
    lobby: Res<Lobby>,
    mut room: ResMut<Room>,
    mouse: Res<AccumulatedMouseMotion>,
    drag: Query<&Interaction, With<DragPreview>>,
    focus: Res<UiFocus>,
    win: Query<&Window, With<PrimaryWindow>>,
    account: Res<AccountSave>,
    prefs: Res<SurvivorsSettings>,
    mut player: Query<&mut Transform, (With<Hero>, Without<WorldCamera>)>,
    mut cameras: Query<&mut Transform, With<WorldCamera>>,
) {
    if *phase.get() != Phase::Menu {
        return;
    }
    let (Ok(mut actor), Ok(window)) = (player.single_mut(), win.single()) else {
        return;
    };
    if !focus.modal && drag.iter().any(|i| *i == Interaction::Pressed) {
        room.yaw -= crate::glue::drag_yaw(mouse.delta.x, Some(window)) * prefs.mouse_sensitivity;
    }
    actor.rotation = Quat::from_rotation_y(room.yaw);
    // Frame the soles above the nameplate on all aspect ratios. The short races need a closer lens.
    let fitting = matches!(
        lobby.tab,
        Some(ArmoryTab::Character | ArmoryTab::Collection)
    );
    let mounted = lobby.tab == Some(ArmoryTab::Mounts);
    let scale = match account.hero().race {
        3 => 0.78,
        6 => 1.32,
        7 => 0.61,
        4 | 8 => 1.1,
        _ => 1.,
    };
    let scale = if mounted {
        1.0_f32.max(scale * 0.86)
    } else {
        scale
    };
    let aspect = (window.width() / window.height().max(1.) * 768. / 1100.).clamp(0.25, 1.);
    let (dist, lift) = if mounted {
        (9.8, 1.72)
    } else if fitting {
        (4.67, 0.94)
    } else {
        (6.96, 0.285)
    };
    let pos = actor.translation;
    let eye = pos + Vec3::new(0., if mounted { 3.05 } else { 1.65 }, -dist / aspect) * scale;
    let look = pos + Vec3::Y * lift * scale;
    for mut cam in &mut cameras {
        *cam = Transform::from_translation(eye).looking_at(look, Vec3::Y);
    }
}

// New unit visuals normally take two seconds to appear. Let the engine complete this ramp
// on the following frame in the dressing room, including weapon and armour attachments.
fn finish_preview_fade(
    phase: Res<State<Phase>>,
    time: Res<Time>,
    children: Query<&Children>,
    mut heroes: Query<(Entity, &mut UnitAppearFade), With<Hero>>,
    mut fades: Query<&mut RenderFade>,
) {
    if *phase.get() != Phase::Menu {
        return;
    }
    for (hero, mut unit) in &mut heroes {
        if let UnitAppearFade::Live { started } = &mut *unit {
            *started = time.elapsed_secs() - APPEAR_FADE_SECS - 0.01;
            for part in children.iter_descendants(hero) {
                if let Ok(mut fade) = fades.get_mut(part) {
                    if fade.to == 1. {
                        fade.started = *started;
                    }
                }
            }
        }
    }
}

// The static world batches bypass Bevy camera layers. Suppress their two draw lists
// while fitting against black and put back the exact user's visibility flags on exit.
fn scenery(
    phase: Res<State<Phase>>,
    prefs: Res<SurvivorsSettings>,
    debug: Option<ResMut<DebugState>>,
    mut prior: Local<Option<[bool; 2]>>,
) {
    let Some(mut debug) = debug else {
        return;
    };
    let [doodad, wmo] = [ModelKind::Doodad, ModelKind::Wmo].map(kind_index);
    if *phase.get() == Phase::Menu && prefs.menu_bg_black {
        if prior.is_none() {
            let flags = &mut debug.models.kind_visible;
            *prior = Some([flags[doodad], flags[wmo]]);
            flags[doodad] = false;
            flags[wmo] = false;
        }
    } else if let Some([a, b]) = prior.take() {
        debug.models.kind_visible[doodad] = a;
        debug.models.kind_visible[wmo] = b;
    }
}

const PREVIEW_LAYER: usize = 62;
#[derive(Component)]
struct OldLayer(Option<RenderLayers>);
#[derive(Component)]
struct OldClear(ClearColorConfig);

/// Keep camera targets, lens and UI intact. Only select the preview layer while the black
/// backdrop is active, including attachments that stream in after the body.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn background(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    settings: Res<SurvivorsSettings>,
    players: Query<Entity, With<Hero>>,
    children: Query<&Children>,
    mut cameras: Query<
        (
            Entity,
            &mut Camera,
            Option<&RenderLayers>,
            Option<&OldClear>,
        ),
        With<WorldCamera>,
    >,
    parts: Query<Option<&RenderLayers>, (Without<OldLayer>, Without<WorldCamera>)>,
    saved: Query<(Entity, &OldLayer)>,
) {
    let active = *phase.get() == Phase::Menu && settings.menu_bg_black;
    for (e, mut cam, layer, clear) in &mut cameras {
        if active && clear.is_none() {
            commands.entity(e).insert((
                OldLayer(layer.cloned()),
                OldClear(cam.clear_color),
                RenderLayers::layer(PREVIEW_LAYER),
            ));
            cam.clear_color = ClearColorConfig::Custom(Color::BLACK);
        } else if let Some(clear) = clear.filter(|_| !active) {
            cam.clear_color = clear.0;
            commands.entity(e).remove::<OldClear>();
        }
    }
    if active {
        for hero in &players {
            for e in std::iter::once(hero).chain(children.iter_descendants(hero)) {
                if let Ok(layer) = parts.get(e) {
                    commands
                        .entity(e)
                        .insert((OldLayer(layer.cloned()), RenderLayers::layer(PREVIEW_LAYER)));
                }
            }
        }
    } else {
        for (e, old) in &saved {
            let mut c = commands.entity(e);
            c.remove::<OldLayer>();
            if let Some(layer) = &old.0 {
                c.insert(layer.clone());
            } else {
                c.remove::<RenderLayers>();
            }
        }
    }
}

// In account order (the weapon is carried by the avatar). The cloak uses its 1.12 inventory icon.
const SLOTS: [(&str, &str, &str); 9] = [
    (
        "Head",
        "头部",
        r"Interface\PaperDoll\UI-PaperDoll-Slot-Head",
    ),
    (
        "Shoulders",
        "肩部",
        r"Interface\PaperDoll\UI-PaperDoll-Slot-Shoulder",
    ),
    ("Back", "背部", r"Interface\Icons\INV_Misc_Cape_02"),
    (
        "Chest",
        "胸部",
        r"Interface\PaperDoll\UI-PaperDoll-Slot-Chest",
    ),
    (
        "Wrists",
        "手腕",
        r"Interface\PaperDoll\UI-PaperDoll-Slot-Wrists",
    ),
    (
        "Hands",
        "手部",
        r"Interface\PaperDoll\UI-PaperDoll-Slot-Hands",
    ),
    (
        "Waist",
        "腰部",
        r"Interface\PaperDoll\UI-PaperDoll-Slot-Waist",
    ),
    (
        "Legs",
        "腿部",
        r"Interface\PaperDoll\UI-PaperDoll-Slot-Legs",
    ),
    (
        "Feet",
        "脚部",
        r"Interface\PaperDoll\UI-PaperDoll-Slot-Feet",
    ),
];

fn gear_slot(ui: &mut ChildSpawnerCommands, icons: &OutfitIcons, i: usize, node: Node) {
    let has = icons.0[i].is_some();
    ui.spawn((
        Node {
            border: UiRect::all(px(1)),
            ..node
        },
        BorderColor::all(if has { GOLD } else { EDGE }),
        BackgroundColor(Color::srgba(0.025, 0.019, 0.013, 0.92)),
    ))
    .with_children(|b| {
        if let Some(icon) = &icons.0[i] {
            b.spawn((fill(), ImageNode::new(icon.clone()), FocusPolicy::Pass));
        } else {
            icon(b, SLOTS[i].2, fill());
            b.spawn((
                fill(),
                BackgroundColor(Color::srgba(0., 0., 0., 0.48)),
                FocusPolicy::Pass,
            ));
        }
    });
}

// These are Classic racial descriptions. Combat effects are not awarded simply by visiting the UI.
pub(in crate::survivors) fn traits(race: u8, lang: Locale) -> [(&'static str, &'static str); 3] {
    let rows = match race {
        1 => [
            ("Perception", "感知", "Detect stealth", "提高潜行侦测能力"),
            (
                "The Human Spirit",
                "人类精魂",
                "Increased Spirit",
                "提高精神",
            ),
            ("Diplomacy", "外交", "More reputation", "提高声望获取速度"),
        ],
        2 => [
            (
                "Blood Fury",
                "血性狂暴",
                "Melee attack power",
                "提高近战攻击强度",
            ),
            ("Hardiness", "坚韧", "Resist stuns", "提高抵抗昏迷的几率"),
            (
                "Axe Specialization",
                "斧专精",
                "Improved axe skill",
                "提高斧类武器技能",
            ),
        ],
        3 => [
            (
                "Stoneform",
                "石像形态",
                "Cleanse and harden skin",
                "解除负面效果并提高护甲",
            ),
            (
                "Gun Specialization",
                "枪械专精",
                "Improved gun skill",
                "提高枪械技能",
            ),
            (
                "Find Treasure",
                "寻找财宝",
                "Sense nearby treasure",
                "感知附近的财宝",
            ),
        ],
        4 => [
            ("Shadowmeld", "影遁", "Hide in the shadows", "遁入阴影之中"),
            ("Quickness", "迅捷", "Increased dodge", "提高躲闪几率"),
            (
                "Nature Resistance",
                "自然抗性",
                "Resist Nature magic",
                "提高自然抗性",
            ),
        ],
        5 => [
            (
                "Will of the Forsaken",
                "亡灵意志",
                "Break fear, charm and sleep",
                "解除恐惧、魅惑和睡眠",
            ),
            (
                "Cannibalize",
                "食尸",
                "Recover health from corpses",
                "吞食尸体恢复生命",
            ),
            (
                "Shadow Resistance",
                "暗影抗性",
                "Resist Shadow magic",
                "提高暗影抗性",
            ),
        ],
        6 => [
            (
                "War Stomp",
                "战争践踏",
                "Stun nearby enemies",
                "使附近敌人昏迷",
            ),
            ("Endurance", "耐久", "Increased health", "提高生命值上限"),
            (
                "Nature Resistance",
                "自然抗性",
                "Resist Nature magic",
                "提高自然抗性",
            ),
        ],
        7 => [
            (
                "Escape Artist",
                "逃命专家",
                "Break roots and snares",
                "解除定身和减速效果",
            ),
            (
                "Expansive Mind",
                "开阔思维",
                "Increased Intellect",
                "提高智力",
            ),
            (
                "Engineering Specialist",
                "工程学专精",
                "Improved engineering skill",
                "提高工程学技能",
            ),
        ],
        _ => [
            (
                "Berserking",
                "狂暴",
                "Faster attacks and casting",
                "提高攻击和施法速度",
            ),
            (
                "Regeneration",
                "再生",
                "Regenerate in combat",
                "战斗中也能恢复生命",
            ),
            (
                "Beast Slaying",
                "野兽杀手",
                "More damage against beasts",
                "提高对野兽的伤害",
            ),
        ],
    };
    rows.map(|(en, zh, desc, detail)| (lang.text(en, zh), lang.text(desc, detail)))
}

fn name_box(ui: &mut ChildSpawnerCommands, t: Theme, cx: f32, y: f32) {
    ui.spawn((
        Button,
        MenuAction::Name,
        Hot(EDGE),
        BorderColor::all(EDGE),
        center(Node {
            border: UiRect::all(px(1)),
            overflow: Overflow::clip(),
            ..rect(cx - 196., y, 263., 36.)
        }),
        BackgroundColor(Color::srgba(0.015, 0.011, 0.009, 0.92)),
    ))
    .with_children(|n| {
        n.spawn((
            EditLabel,
            hud::centered_bundle(t.f(), "", 17., PALE),
            FocusPolicy::Pass,
        ));
    });
    button(
        ui,
        t,
        rect(cx + 74., y, 122., 36.),
        MenuAction::RandomName,
        t.t("Random name", "随机名"),
        false,
        14.,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn hero_panel(
    ui: &mut ChildSpawnerCommands,
    t: Theme,
    w: f32,
    profile: &HeroProfile,
    class: &'static ClassDef,
    account: &AccountSave,
    icons: &OutfitIcons,
    dressing: bool,
) {
    let cx = w * 0.5;
    let title = format!(
        "{}    ·    {}",
        t.lang.race(profile.race),
        t.lang.class(class)
    );
    let theme = super::super::panel::Theme::new(t.lang, t.fonts);
    super::super::gear::recommend_button(ui, theme, cx + 4., 0., 190.);
    ui.spawn(frame(rect(cx - 195., 0., 196., 38.)))
        .with_children(|b| {
            label(b, t, center(fill()), title, 16., hud::rgb(class.color));
        });
    let y = if dressing { 506. } else { 351. };
    ui.spawn((
        DragPreview,
        Interaction::default(),
        rect(54., 39., w - 108., y - 45.),
    ));
    for (i, x) in [(-1, cx - 171.), (1, cx + 127.)] {
        button(
            ui,
            t,
            rect(x, y - 53., 44., 36.),
            MenuAction::Rotate(i),
            if i < 0 { "<" } else { ">" },
            false,
            22.,
        );
    }
    if !dressing {
        ui.spawn((
            super::super::resume::Slot,
            rect(cx - 121., y - 65., 242., 60.),
        ));
    }
    name_box(ui, t, cx, y);
    if dressing {
        super::super::gear::active_sets(ui, theme, account, cx, 381.);
        label(
            ui,
            t,
            center(rect(0., 552., w, 30.)),
            t.t(
                "Drag to rotate   ·   ENTER to save name",
                "拖动角色旋转    ·    回车保存名字",
            ),
            14.,
            PALE,
        );
        return;
    }
    for i in 0..9 {
        let (x, v) = if i < 5 {
            (9., 57. + i as f32 * 54.)
        } else {
            (w - 54., 84. + (i - 5) as f32 * 54.)
        };
        gear_slot(ui, icons, i, rect(x, v, 45., 45.));
    }
    button(
        ui,
        t,
        rect(cx - 197., 397., 192., 45.),
        MenuAction::Tab(ArmoryTab::Character),
        t.t("Armory", "军械库"),
        true,
        19.,
    );
    let talents = format!(
        "{}  ({}/51{})",
        t.t("Talents", "天赋"),
        account.shared_talent_points,
        t.t("", "点")
    );
    button(
        ui,
        t,
        rect(cx + 5., 397., 192., 45.),
        MenuAction::Tab(ArmoryTab::Talents),
        talents,
        false,
        18.,
    );
    let width = (w - 16.).min(524.);
    // Collection progress bar (1:1 Azeroth Survivors: "收藏  X / 63").
    let collected = profile.collected_gear.len();
    let total_gear = 63usize;
    let bar_w = width - 16.;
    ui.spawn(rect(cx - bar_w * 0.5, 344., bar_w, 26.))
        .with_children(|col| {
            label(col, t, rect(0., 0., 120., 16.), t.t("Collection", "收藏"), 12., MUTE);
            label(
                col,
                t,
                Node {
                    justify_content: JustifyContent::FlexEnd,
                    ..rect(bar_w - 90., 0., 90., 16.)
                },
                format!("{collected} / {total_gear}"),
                12.,
                GOLD,
            );
            col.spawn((
                Node {
                    border_radius: BorderRadius::all(px(2.)),
                    ..rect(0., 18., bar_w, 5.)
                },
                BackgroundColor(Color::srgba(0.14, 0.12, 0.10, 0.9)),
            ))
            .with_child((
                Node {
                    width: Val::Percent((collected as f32 / total_gear as f32 * 100.).clamp(0., 100.)),
                    height: Val::Percent(100.),
                    border_radius: BorderRadius::all(px(2.)),
                    ..default()
                },
                BackgroundColor(GOLD),
            ));
        });
    // Compact green stat summary of currently equipped gear (1:1 Azeroth Survivors lobby).
    let gear_summary = {
        let mut b = super::super::RunBonuses::default();
        super::super::gear::apply_preview(&mut b, account);
        let mut parts: Vec<String> = Vec::new();
        if b.max_hp > 0.005 {
            parts.push(format!(
                "+{:.0}% {}",
                b.max_hp * 100.,
                t.t("Max HP", "最大生命值")
            ));
        }
        if b.might > 0.005 {
            parts.push(format!(
                "+{:.0}% {}",
                b.might * 100.,
                t.t("Damage", "伤害")
            ));
        }
        if b.crit > 0.005 {
            parts.push(format!(
                "+{:.0}% {}",
                b.crit * 100.,
                t.t("Crit", "暴击几率")
            ));
        }
        if b.combat.crit_bonus > 0.005 {
            parts.push(format!(
                "+{:.0}% {}",
                b.combat.crit_bonus * 100.,
                t.t("Crit dmg", "暴击伤害")
            ));
        }
        if b.area > 0.005 {
            parts.push(format!(
                "+{:.0}% {}",
                b.area * 100.,
                t.t("Area", "范围")
            ));
        }
        if b.combat.cooldown_cut > 0.005 {
            parts.push(format!(
                "-{:.0}% {}",
                b.combat.cooldown_cut * 100.,
                t.t("Cooldown", "冷却")
            ));
        }
        if b.speed > 0.005 {
            parts.push(format!(
                "+{:.0}% {}",
                b.speed * 100.,
                t.t("Speed", "移速")
            ));
        }
        if b.combat.extra_targets > 0 {
            parts.push(format!(
                "+{} {}",
                b.combat.extra_targets,
                t.t("Target", "目标")
            ));
        }
        if b.armor > 0.05 {
            parts.push(format!("+{:.1} {}", b.armor, t.t("Armor", "护甲")));
        }
        if b.combat.repeat > 0.005 {
            parts.push(format!(
                "{:.0}% {}",
                b.combat.repeat * 100.,
                t.t("Double cast", "双重施法")
            ));
        }
        parts.join("  ·  ")
    };
    if !gear_summary.is_empty() {
        label(
            ui,
            t,
            center(rect(cx - width / 2., 374., width, 20.)),
            gear_summary,
            12.,
            GREEN,
        );
    }
    ui.spawn(frame(rect(cx - width / 2., 455., width, 131.)))
        .with_children(|b| {
            // Hero race icon on the left of the racial traits box (1:1 Azeroth Survivors).
            b.spawn((
                Node {
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(6.)),
                    ..rect(16., 44., 54., 54.)
                },
                BorderColor::all(GOLD.with_alpha(0.7)),
                BackgroundColor(Color::srgba(0.04, 0.03, 0.03, 0.9)),
            ))
            .with_children(|box_ic| {
                atlas(
                    box_ic,
                    rect(2., 2., 47., 47.),
                    &t.art.races,
                    race_tc(profile.race, profile.sex),
                );
            });
            label(
                b,
                t,
                rect(82., 7., width - 98., 26.),
                format!(
                    "{}  ·  {}",
                    t.lang.race(profile.race),
                    t.t("Racial traits", "种族特长")
                ),
                16.,
                GOLD,
            );
            line(b, 82., 34., width - 98.);
            for (i, (name, desc)) in traits(profile.race, t.lang).into_iter().enumerate() {
                let y = 40. + i as f32 * 27.;
                label(b, t, rect(82., y, width * 0.32, 25.), name, 13.5, PALE);
                label(
                    b,
                    t,
                    rect(82. + width * 0.32, y, width - 96. - width * 0.32, 25.),
                    desc,
                    12.5,
                    MUTE,
                );
            }
        });
}

pub(super) fn appearance(
    body: &mut ChildSpawnerCommands,
    t: Theme,
    w: f32,
    account: &AccountSave,
    catalog: &benilla_formats::CharCreateCatalog,
    icons: &OutfitIcons,
) {
    let h = account.hero();
    let class = &data::CLASSES[account.active_class];
    body.spawn(frame(rect(0., 0., SIDE, PANEL_H)))
        .with_children(|left| {
            heading(left, t, t.t("Race and gender", "种族与性别"));
            for (row, (faction, races)) in [
                (t.t("Alliance", "联盟"), [1, 3, 4, 7]),
                (t.t("Horde", "部落"), [2, 5, 6, 8]),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 54. + row as f32 * 58.;
                label(
                    left,
                    t,
                    rect(14., y, 76., 49.),
                    faction,
                    15.,
                    if row == 0 {
                        Color::srgb(0.54, 0.76, 1.)
                    } else {
                        RED
                    },
                );
                for (j, race) in races.into_iter().enumerate() {
                    let active = race == h.race;
                    let allowed = catalog.allows(race, class.id);
                    let edge = if active { GOLD } else { EDGE };
                    left.spawn((
                        Button,
                        MenuAction::Race(race),
                        Hot(edge),
                        BorderColor::all(edge),
                        BackgroundColor(Color::BLACK),
                        Node {
                            border: UiRect::all(px(if active { 2. } else { 1. })),
                            ..rect(83. + j as f32 * 50., y, 47., 47.)
                        },
                    ))
                    .with_children(|b| {
                        atlas(b, fill(), &t.art.races, race_tc(race, h.sex));
                        if !allowed {
                            b.spawn((
                                fill(),
                                BackgroundColor(Color::srgba(0., 0., 0., 0.76)),
                                FocusPolicy::Pass,
                            ));
                        }
                    });
                }
            }
            label(
                left,
                t,
                center(rect(10., 168., SIDE - 20., 22.)),
                t.t(
                    "Dimmed races cannot play this class",
                    "灰色种族无法选择当前职业",
                ),
                13.,
                MUTE,
            );
            for (i, sex) in [t.t("Male", "男"), t.t("Female", "女")]
                .into_iter()
                .enumerate()
            {
                button(
                    left,
                    t,
                    rect(18. + i as f32 * 134., 197., 126., 33.),
                    MenuAction::Sex(i as u8),
                    sex,
                    h.sex as usize == i,
                    16.,
                );
            }
            line(left, 16., 245., SIDE - 34.);
            label(
                left,
                t,
                center(rect(0., 248., SIDE, 30.)),
                t.t("Equipment", "身上装备"),
                17.,
                GOLD,
            );
            for (i, &(en, zh, _)) in SLOTS.iter().enumerate() {
                let y = 282. + i as f32 * 32.;
                gear_slot(left, icons, i, rect(21., y, 29., 29.));
                label(left, t, rect(63., y, 110., 28.), t.t(en, zh), 14., PALE);
                let (value, color) = if h.equipped_gear[i].is_some() {
                    (t.t("Equipped", "已装备"), GREEN)
                } else if icons.0[i].is_some() {
                    (t.t("Starter", "初始外观"), MUTE)
                } else {
                    (t.t("Empty", "空"), MUTE)
                };
                label(
                    left,
                    t,
                    Node {
                        justify_content: JustifyContent::FlexEnd,
                        ..rect(171., y, 101., 28.)
                    },
                    value,
                    13.,
                    color,
                );
            }
        });
    let width = w - 2. * (SIDE + 7.);
    body.spawn(rect(SIDE + 7., 0., width, PANEL_H))
        .with_children(|mid| {
            hero_panel(mid, t, width, h, class, account, icons, true);
        });
    body.spawn(frame(rect(w - SIDE, 0., SIDE, PANEL_H)))
        .with_children(|right| {
            heading(right, t, t.t("Appearance", "自定义外观"));
            let counts = h.clone().clamp_appearance(catalog);
            let values = h.appearance.indices();
            for (i, name) in [
                t.t("Skin color", "肤色"),
                t.t("Face", "脸型"),
                t.t("Hair style", "发型"),
                t.t("Hair color", "发色"),
                t.t("Features", "特征"),
            ]
            .into_iter()
            .enumerate()
            {
                let y = 55. + i as f32 * 83.;
                label(right, t, center(rect(0., y, SIDE, 26.)), name, 16., GOLD);
                for (x, d) in [(32., -1), (218., 1)] {
                    button(
                        right,
                        t,
                        rect(x, y + 31., 46., 34.),
                        MenuAction::Dial(i, d),
                        if d < 0 { "<" } else { ">" },
                        false,
                        19.,
                    );
                }
                label(
                    right,
                    t,
                    center(rect(79., y + 31., 138., 34.)),
                    format!("{}   /   {}", values[i] + 1, counts[i]),
                    17.,
                    PALE,
                );
            }
            line(right, 19., 475., SIDE - 40.);
            button(
                right,
                t,
                rect(43., 494., 210., 39.),
                MenuAction::Randomize,
                t.t("Randomize", "随机外观"),
                true,
                17.,
            );
            label(
                right,
                t,
                center(rect(12., 541., SIDE - 24., 30.)),
                t.t("Saved separately for each class", "外观按职业自动保存"),
                14.,
                MUTE,
            );
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_confirms_a_name_without_starting_play_and_escape_discards_edits() {
        let data = benilla_formats::wow_data_or_skip!();
        let mut chain = benilla_formats::open_chain(&data).unwrap();
        let catalog = crate::entities::CharCreate(
            benilla_formats::CharCreateCatalog::load(&mut chain).unwrap(),
        );
        let account = AccountSave::default();
        let mut sel = Selection::default();
        sel.restore(&account, &catalog);
        assert!(sel.look.is_some());
        let mut app = App::new();
        app.insert_resource(State::new(Phase::Menu))
            .init_resource::<NextState<Phase>>()
            .init_resource::<Run>()
            .insert_resource(crate::survivors::zones::catalog(&account, sel.map))
            .insert_resource(sel)
            .insert_resource(account)
            .insert_resource(HudFont {
                en: default(),
                zh: default(),
                has_zh: true,
            })
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<UiFocus>()
            .init_resource::<Room>()
            .add_message::<KeyboardInput>()
            .add_message::<Ime>()
            .add_systems(Update, (hud::keys, edit_name).chain());
        for (key, name) in [(KeyCode::Enter, "林语"), (KeyCode::Escape, "取消")] {
            app.world_mut().resource_mut::<UiFocus>().typing = true;
            app.world_mut().resource_mut::<Room>().draft = Some(String::new());
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            app.world_mut().write_message(Ime::Commit {
                window: Entity::PLACEHOLDER,
                value: name.into(),
            });
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.update();
            assert_eq!(app.world().resource::<AccountSave>().hero().name, "林语");
            assert!(!app.world().resource::<UiFocus>().typing);
            assert!(matches!(
                app.world().resource::<NextState<Phase>>(),
                NextState::Unchanged
            ));
        }
    }
    #[test]
    fn preset_edits_are_scoped_to_the_selected_slot_and_escape_discards_the_draft() {
        let mut a = AccountSave::default();
        let mut room = Room::default();
        let mut focus = UiFocus::default();
        let original = a.clone();
        room.begin_preset(1, "", &mut focus);
        append_name(room.draft.as_mut().unwrap(), "冰霜方案", true);
        assert_eq!(room.draft_for(1).as_deref(), Some("冰霜方案|"));
        assert_eq!(room.draft_for(0), None);
        assert_eq!(a, original);
        room.finish(&mut a, &mut focus, false);
        assert_eq!(a, original);
        assert!(!focus.typing);

        room.begin_preset(1, "", &mut focus);
        append_name(room.draft.as_mut().unwrap(), " 冰霜方案 ", true);
        room.finish(&mut a, &mut focus, true);
        let mut expected = original;
        expected.hero_mut().presets[1].name = "冰霜方案".into();
        assert_eq!(a, expected);
        assert_eq!(room.draft_for(1), None);
        assert!(!focus.typing);
    }

    #[test]
    fn black_background_restores_the_previous_world_draw_flags() {
        let mut app = App::new();
        let mut debug = DebugState::default();
        debug.models.kind_visible[kind_index(ModelKind::Wmo)] = false;
        let original = debug.models.kind_visible;
        app.insert_resource(debug)
            .insert_resource(State::new(Phase::Menu))
            .insert_resource(SurvivorsSettings {
                menu_bg_black: true,
                ..default()
            })
            .add_systems(Update, scenery);
        app.update();
        assert!(
            !app.world().resource::<DebugState>().models.kind_visible
                [kind_index(ModelKind::Doodad)]
        );
        app.insert_resource(State::new(Phase::Playing));
        app.update();
        assert_eq!(
            original,
            app.world().resource::<DebugState>().models.kind_visible
        );
    }

    #[test]
    fn dials_wrap_even_for_a_single_option() {
        assert_eq!(shift(0, -1, 7), 6);
        assert_eq!(shift(6, 1, 7), 0);
        assert_eq!(shift(0, -1, 1), 0);
    }
    #[test]
    fn name_limit_counts_characters_and_rejects_controls() {
        let mut s = String::new();
        append_name(&mut s, "暮色\r\nA\u{1f388}", true);
        assert_eq!(s, "暮色A");
        append_name(&mut s, "九abcdefghijk", false);
        assert_eq!(s, "暮色Aabcdefghi");
    }
    #[test]
    fn each_race_has_three_bilingual_descriptions() {
        for race in 1..=8 {
            for ((en, a), (zh, b)) in traits(race, Locale::En)
                .into_iter()
                .zip(traits(race, Locale::Zh))
            {
                assert!(en.is_ascii() && a.is_ascii() && !zh.is_ascii() && !b.is_ascii());
            }
        }
    }
}
