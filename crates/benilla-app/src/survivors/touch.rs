//! Touch positions are logical window points. Only UI hit tests use physical pixels.
//! A contact keeps its owner (widget, stick or camera) until release.
use super::{
    cards, chest, hud,
    i18n::{HudFont, Locale},
    menu, panel, privacy,
    settings::{self, SurvivorsSettings, TouchMode, UiFocus},
    Phase, Run,
};
use benilla_world::{particles::ParticleTuning, schedule::WorldStage, view::ViewDistance};
use bevy::{
    input::{
        keyboard::{Key, KeyboardInput, NativeKey},
        mouse::MouseButtonInput,
        touch::{TouchInput, TouchPhase},
        ButtonState,
    },
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition, UiGlobalTransform, UiSystems},
    window::PrimaryWindow,
};

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<TouchUi>()
        .init_resource::<Gestures>()
        .add_systems(
            PreUpdate,
            route
                .after(UiSystems::Focus)
                .before(crate::glue::glue_clicks),
        )
        .add_systems(
            Update,
            (shortcuts, performance).chain().before(WorldStage::Input),
        )
        .add_systems(
            Update,
            (overlay, stick_art, card_layout).after(hud::apply_ui_scale),
        );
}

fn forced() -> bool {
    crate::webenv::var("WOW_TOUCH_UI").as_deref() == Some("1")
}

const MOBILE: bool = cfg!(any(target_os = "android", target_os = "ios"));

pub(super) fn mobile_default() -> bool {
    #[cfg(target_arch = "wasm32")]
    if let Ok(nav) = js_sys::Reflect::get(&js_sys::global(), &"navigator".into()) {
        if js_sys::Reflect::get(&nav, &"maxTouchPoints".into())
            .ok()
            .and_then(|v| v.as_f64())
            .is_some_and(|n| n > 0.)
        {
            return true;
        }
    }
    MOBILE || forced()
}

#[derive(Resource, Default, PartialEq, Eq)]
pub(super) struct TouchUi(pub bool);

#[derive(Clone, Copy)]
struct Finger {
    id: u64,
    at: Vec2,
}

#[derive(Clone, Copy)]
struct Tap {
    at: Vec2,
    time: f64,
}

#[derive(Resource, Default)]
pub(super) struct Gestures {
    stick: Option<Finger>,
    origin: Vec2,
    look: Vec<Finger>,
    now: f64,
    tap: Option<Tap>,
    previous: Option<Tap>,
    pub recenter: bool,
    pub cycle: bool,
    pub enabled: bool,
    pub captured: bool,
    pub axis: Vec2,
    pub pan: Vec2,
    pub zoom: f32,
    pub chest: bool,
}

fn radius(height: f32) -> f32 {
    (height * 0.14).clamp(46., 80.)
}

fn axis(offset: Vec2, radius: f32) -> Vec2 {
    const DEAD: f32 = 0.14;
    let length = offset.length() / radius;
    if length <= DEAD {
        Vec2::ZERO
    } else {
        offset.normalize() * ((length.min(1.) - DEAD) / (1. - DEAD))
    }
}

impl Gestures {
    fn held(&self) -> bool {
        self.stick.is_some() || !self.look.is_empty()
    }

    fn begin_frame(&mut self, enabled: bool, playable: bool, now: f64) {
        if !enabled || !playable {
            *self = default();
        }
        self.now = now;
        self.recenter = false;
        self.cycle = false;
        self.enabled = enabled;
        self.captured = self.held();
        self.pan = Vec2::ZERO;
        self.zoom = 1.;
        self.chest = false;
    }

    fn interrupt_taps(&mut self) {
        self.tap = None;
        self.previous = None;
    }

    fn release_tap(&mut self, at: Vec2) {
        let Some(tap) = self.tap.take() else { return };
        if self.now - tap.time > 0.25 || tap.at.distance(at) > 10. {
            self.previous = None;
        } else if self
            .previous
            .is_some_and(|last| tap.time - last.time <= 0.30 && tap.at.distance(last.at) <= 28.)
        {
            self.previous = None;
            self.recenter = true;
        } else {
            self.previous = Some(Tap { at, time: self.now });
        }
    }

    fn distance(&self) -> f32 {
        self.look[0].at.distance(self.look[1].at).max(12.)
    }

    fn input(&mut self, id: u64, phase: TouchPhase, at: Vec2, size: Vec2) {
        let end = matches!(phase, TouchPhase::Ended | TouchPhase::Canceled);
        if phase == TouchPhase::Started {
            let finger = Finger { id, at };
            if self.stick.is_none() && at.x <= size.x * 0.36 && at.y >= size.y * 0.45 {
                self.stick = Some(finger);
                self.origin = at;
            } else {
                if self.look.is_empty() {
                    self.tap = Some(Tap { at, time: self.now });
                } else {
                    self.interrupt_taps();
                    self.pan = Vec2::ZERO;
                }
                self.look.push(finger);
            }
        } else if self.stick.is_some_and(|f| f.id == id) {
            self.stick = (!end).then_some(Finger { id, at });
        } else if let Some(i) = self.look.iter().position(|f| f.id == id) {
            if end {
                if phase == TouchPhase::Ended {
                    self.release_tap(at);
                } else {
                    self.interrupt_taps();
                }
                // Promote any remaining contact at its current position, without a zoom jump.
                self.look.remove(i);
            } else if self.look.len() >= 2 {
                let old = self.distance();
                self.look[i].at = at;
                // Ratios compose even when both fingers move in the same frame.
                self.zoom *= old / self.distance();
            } else {
                if self.tap.is_some_and(|t| t.at.distance(at) > 10.) {
                    self.interrupt_taps();
                }
                self.pan += at - self.look[i].at;
                self.look[i].at = at;
            }
        }
        self.axis = self
            .stick
            .map_or(Vec2::ZERO, |f| axis(f.at - self.origin, radius(size.y)));
        self.captured |= self.held();
    }
}

#[derive(Default)]
struct Pointers {
    seen: bool,
    simulate: Option<bool>,
    widget: Option<(u64, Entity)>,
    release: Option<Entity>,
    mouse: bool,
    size: Vec2,
}

// Bevy's UI uses one arbitrary pressed finger and has no cursor after the last
// finger lifts. GlueClicks needs Pressed -> Hovered on the *same* widget.
// Resolve that pointer after UI focus, before glue records the release.
#[allow(clippy::type_complexity)]
fn route(
    mut events: MessageReader<TouchInput>,
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    prefs: Res<SurvivorsSettings>,
    phase: Res<State<Phase>>,
    focus: Res<UiFocus>,
    run: Res<Run>,
    loading: Res<crate::loading_screen::LoadingScreen>,
    shield: Option<Res<privacy::Shield>>,
    (mouse, time): (Res<ButtonInput<MouseButton>>, Res<Time<Real>>),
    nodes: Query<
        (
            Entity,
            &ComputedNode,
            &UiGlobalTransform,
            &InheritedVisibility,
        ),
        With<Interaction>,
    >,
    pins: Query<(), With<chest::ChestPin>>,
    mut widgets: Query<(&mut Interaction, Option<&mut RelativeCursorPosition>)>,
    mut state: Local<Pointers>,
    mut ui: ResMut<TouchUi>,
    mut pad: ResMut<Gestures>,
) {
    let Ok((window, win)) = windows.single() else {
        return;
    };
    let size = win.size();
    let visible = privacy::visible(shield) && win.focused && !loading.covering();
    let playing = visible
        && matches!(phase.get(), Phase::Playing | Phase::Portal)
        && run.dead_t.is_none()
        && !run.training_panel
        && !focus.modal;
    let simulate = *state.simulate.get_or_insert_with(forced);
    let mut input = events.read().filter(|e| e.window == window).peekable();
    let real = input.peek().is_some();
    state.seen |= real;
    let enabled = match prefs.touch_controls {
        TouchMode::Auto => MOBILE || simulate || state.seen,
        TouchMode::On => true,
        TouchMode::Off => false,
    };
    if !visible || state.size != size {
        state.size = size;
        state.widget = None;
        state.release = None;
        state.mouse = false;
        *pad = default();
    }
    pad.begin_frame(enabled, playing, time.elapsed_secs_f64());
    if !visible {
        ui.set_if_neq(TouchUi(enabled));
        input.for_each(drop);
        return;
    }

    let hit = |at: Vec2| {
        let point = at * win.scale_factor();
        nodes
            .iter()
            .filter(|(_, n, tf, shown)| shown.get() && n.contains_point(**tf, point))
            .max_by_key(|(_, n, ..)| n.stack_index())
            .map(|(e, ..)| e)
    };
    let mut released = state.release.take();
    let mut pressed = None;
    let mut cursor = None;
    for event in input {
        let (id, at) = (event.id, event.position);
        if event.phase == TouchPhase::Started {
            if let Some(e) = hit(at) {
                pad.interrupt_taps();
                if state.widget.is_none() {
                    state.widget = Some((id, e));
                    pressed = Some(e);
                    cursor = Some(at);
                }
                continue;
            }
        } else if let Some((owner, target)) = state.widget {
            if id == owner {
                cursor = Some(at);
                if matches!(event.phase, TouchPhase::Ended | TouchPhase::Canceled) {
                    state.widget = None;
                    if event.phase == TouchPhase::Ended && hit(at) == Some(target) {
                        if pressed == Some(target) {
                            // A very short tap can begin and end in one frame.
                            state.release = Some(target);
                        } else {
                            released = Some(target);
                        }
                    } else {
                        pressed = None;
                    }
                }
                continue;
            }
        }
        if enabled && playing {
            pad.input(id, event.phase, at, size);
        }
    }
    // Reflow after the first menu tap, not between its press and release:
    // rebuilding the menu during capture would despawn the tapped entity.
    if *phase.get() != Phase::Menu || (state.widget.is_none() && state.release.is_none()) {
        ui.set_if_neq(TouchUi(enabled));
    }
    if real || released.is_some() || state.widget.is_some() {
        pad.captured = true;
        pad.chest = released.is_some_and(|e| pins.contains(e));
        let active = state.widget.map(|(_, e)| e).or(pressed);
        for (entity, n, tf, _) in &nodes {
            let Ok((mut interaction, relative)) = widgets.get_mut(entity) else {
                continue;
            };
            let value = if Some(entity) == active {
                if let (Some(mut pos), Some(point)) = (relative, cursor) {
                    pos.normalized = n.normalize_point(*tf, point * win.scale_factor());
                }
                Interaction::Pressed
            } else if Some(entity) == released {
                Interaction::Hovered
            } else {
                Interaction::None
            };
            interaction.set_if_neq(value);
        }
    }

    // In the desktop simulator a left drag follows the same stick and camera rules.
    // Right drag, wheel and keys retain the existing desktop bindings.
    if !enabled || !playing || real {
        if state.mouse {
            pad.input(u64::MAX, TouchPhase::Canceled, Vec2::ZERO, size);
            state.mouse = false;
        }
    } else if simulate || prefs.touch_controls == TouchMode::On {
        let at = win.cursor_position();
        if mouse.just_pressed(MouseButton::Left) {
            if let Some(p) = at.filter(|&p| hit(p).is_none()) {
                pad.input(u64::MAX, TouchPhase::Started, p, size);
                state.mouse = true;
            } else {
                pad.interrupt_taps();
            }
        }
        if state.mouse {
            let held = mouse.pressed(MouseButton::Left) && at.is_some();
            let phase = if held {
                TouchPhase::Moved
            } else {
                TouchPhase::Ended
            };
            pad.input(u64::MAX, phase, at.unwrap_or_default(), size);
            state.mouse = held;
        }
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Action {
    Pause,
    Map,
    Levels,
    Black,
    View,
}

fn shortcuts(
    buttons: Query<(Entity, &Action)>,
    clicks: Res<crate::glue::GlueClicks>,
    prefs: Res<SurvivorsSettings>,
    mut pad: ResMut<Gestures>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut keyboard: MessageWriter<KeyboardInput>,
    mut touch: MessageReader<TouchInput>,
    mut mouse: MessageReader<MouseButtonInput>,
    shield: Option<Res<privacy::Shield>>,
    window: Query<Entity, With<PrimaryWindow>>,
    ui: Res<TouchUi>,
    focus: Res<UiFocus>,
    phase: Res<State<Phase>>,
) {
    let Some(window) = window.iter().next() else {
        return;
    };
    let action = if privacy::visible(shield) {
        touch.clear();
        mouse.clear();
        buttons
            .iter()
            .find_map(|(e, a)| clicks.hit(e).then_some(*a))
    } else {
        let wake = touch
            .read()
            .any(|e| e.window == window && e.phase == TouchPhase::Started)
            || mouse
                .read()
                .any(|e| e.window == window && e.state.is_pressed());
        (wake && ui.0).then_some(Action::Black)
    };
    let Some(action) = action else { return };
    let key = match action {
        Action::Black => {
            // The privacy plugin owns mute, pause, and swallowing both input edges.
            for state in [ButtonState::Pressed, ButtonState::Released] {
                keyboard.write(KeyboardInput {
                    window,
                    key_code: settings::privacy_key(&prefs.key_privacy).unwrap_or(KeyCode::F9),
                    logical_key: Key::Unidentified(NativeKey::Unidentified),
                    state,
                    repeat: false,
                    text: None,
                });
            }
            return;
        }
        _ if !ui.0 || focus.modal || *phase.get() != Phase::Playing => return,
        Action::View => {
            pad.cycle = true;
            return;
        }
        Action::Pause => KeyCode::KeyP,
        Action::Map => KeyCode::KeyM,
        Action::Levels => settings::key(prefs.key_banked_levelup),
    };
    if !keys.pressed(key) {
        keys.press(key);
        keys.release(key);
    }
}

// ViewDistance also supplies StreamWindow's terrain residency radius. Leave
// already lower values alone, and restore the user's values on opt-out.
fn performance(
    prefs: Res<SurvivorsSettings>,
    mut view: Option<ResMut<ViewDistance>>,
    mut particles: Option<ResMut<ParticleTuning>>,
    mut saved: Local<(Option<f32>, Option<f32>)>,
) {
    fn cap(value: f32, limit: f32, old: &mut Option<f32>, enabled: bool) -> Option<f32> {
        if !enabled {
            return old.take().filter(|_| value == limit);
        }
        if value > limit {
            *old = Some(value);
            Some(limit)
        } else {
            None
        }
    }
    if let Some(v) = &mut view {
        if let Some(far) = cap(v.farclip, 220., &mut saved.0, prefs.mobile_perf) {
            v.farclip = far;
        }
    }
    if let Some(p) = &mut particles {
        if let Some(density) = cap(p.density(), 0.5, &mut saved.1, prefs.mobile_perf) {
            p.set_density(density);
        }
    }
}

/// Conservative landscape margins where the window backend exposes no cutout insets.
fn inset(size: Vec2) -> f32 {
    (size.x * 0.07).clamp(32., 64.)
}

pub(super) fn menu_scale(size: Vec2) -> f32 {
    ((size.y - 20.) / 768.)
        .min((size.x - 2. * inset(size)) / 1230.)
        .max(0.01)
}

pub(super) fn menu_width(size: Vec2) -> f32 {
    ((size.x - 2. * inset(size)) / menu_scale(size)).clamp(1230., 1500.)
}

fn shortcut_rect(size: Vec2, index: usize) -> Rect {
    let edge = (size.y * 0.125).clamp(48., 68.);
    let x = size.x - inset(size) - edge - (4 - index) as f32 * (edge + 6.);
    let y = size.y - 26. - edge;
    Rect::new(x, y, x + edge, y + edge)
}

#[derive(Component)]
struct Strip;

#[derive(PartialEq)]
struct Layout {
    size: Vec2,
    scale: f32,
    lang: Locale,
    playing: bool,
    levels: u32,
}

fn overlay(
    mut cmd: Commands,
    old: Query<Entity, With<Strip>>,
    mut last: Local<Option<Layout>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Res<UiScale>,
    lang: Res<Locale>,
    font: Res<HudFont>,
    ui: Res<TouchUi>,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    prefs: Res<SurvivorsSettings>,
    focus: Res<UiFocus>,
    loading: Res<crate::loading_screen::LoadingScreen>,
) {
    let Ok(win) = windows.single() else { return };
    let playing = ui.0
        && *phase.get() == Phase::Playing
        && !run.training_panel
        && run.dead_t.is_none()
        && !focus.modal
        && !loading.covering();
    let size = win.size();
    let s = scale.0;
    let levels = if playing && prefs.bank_level_ups {
        run.pending_levels
    } else {
        0
    };
    let layout = Layout {
        size,
        scale: s,
        lang: *lang,
        playing,
        levels,
    };
    if last.as_ref() == Some(&layout) {
        return;
    }
    *last = Some(layout);
    for e in &old {
        cmd.entity(e).despawn();
    }
    if !playing {
        return;
    }

    let t = panel::Theme::new(*lang, &font);
    cmd.spawn((
        Strip,
        GlobalZIndex(408),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        FocusPolicy::Pass,
    ))
    .with_children(|p| {
        for (i, (action, label)) in [
            (Action::Pause, t.t("Pause", "暂停")),
            (Action::Map, t.t("Map", "地图")),
            (Action::Levels, t.t("Level", "升级")),
            (Action::View, t.t("View", "视角")),
            (Action::Black, t.t("Hide", "黑屏")),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = shortcut_rect(size, i);
            let can_level = action == Action::Levels && levels > 0;
            let color = if action == Action::Levels && !can_level {
                panel::MUTE
            } else {
                panel::GOLD
            };
            let label = if can_level {
                format!("{label}\n{levels}")
            } else {
                label.to_owned()
            };
            let node = panel::at(
                rect.min.x / s,
                rect.min.y / s,
                rect.width() / s,
                rect.height() / s,
            );
            let mut button = if action == Action::View {
                p.spawn((
                    Button,
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        border: UiRect::all(px(1. / s)),
                        border_radius: BorderRadius::MAX,
                        ..node
                    },
                    BackgroundColor(Color::srgba(0.02, 0.017, 0.012, 0.35)),
                    BorderColor::all(panel::EDGE.with_alpha(0.5)),
                    action,
                ))
            } else {
                p.spawn((menu::button_frame(node, can_level), action))
            };
            button.with_child((
                hud::centered_bundle(t.font, label, rect.height() * 0.255 / s, color),
                FocusPolicy::Pass,
            ));
        }
    });
}

#[derive(Component)]
struct StickArt(bool);

fn stick_art(
    mut cmd: Commands,
    pad: Res<Gestures>,
    phase: Res<State<Phase>>,
    time: Res<Time<Real>>,
    scale: Res<UiScale>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut fade: Local<f32>,
    mut parts: Query<(
        Entity,
        &StickArt,
        &mut Node,
        &mut BorderColor,
        &mut BackgroundColor,
    )>,
) {
    if pad.stick.is_some() {
        *fade = 1.;
    } else if *fade == 0. {
        return;
    } else if !pad.enabled || !matches!(phase.get(), Phase::Playing | Phase::Portal) {
        *fade = 0.;
    } else {
        *fade = (*fade - time.delta_secs() * 6.).max(0.);
    }
    if *fade == 0. {
        for (entity, ..) in &parts {
            cmd.entity(entity).despawn();
        }
        return;
    }
    let Ok(win) = windows.single() else { return };
    let r = radius(win.height());
    let ring = |thumb| {
        let center = if thumb {
            pad.origin + pad.axis * r
        } else {
            pad.origin
        };
        let half = if thumb { r * 0.4 } else { r };
        let s = scale.0;
        let node = Node {
            border: UiRect::all(px(2. / s)),
            border_radius: BorderRadius::MAX,
            ..panel::at(
                (center.x - half) / s,
                (center.y - half) / s,
                2. * half / s,
                2. * half / s,
            )
        };
        let (fill, edge) = if thumb {
            (
                Color::srgba(0.54, 0.25, 0.045, *fade * 0.84),
                panel::GOLD.with_alpha(*fade),
            )
        } else {
            (
                Color::srgba(0.025, 0.015, 0.01, *fade * 0.55),
                panel::EDGE.with_alpha(*fade * 0.85),
            )
        };
        (node, BorderColor::all(edge), BackgroundColor(fill))
    };
    if parts.is_empty() {
        for thumb in [false, true] {
            cmd.spawn((
                StickArt(thumb),
                ring(thumb),
                GlobalZIndex(405 + i32::from(thumb)),
                FocusPolicy::Pass,
            ));
        }
    } else {
        for (_, art, mut node, mut edge, mut bg) in &mut parts {
            (*node, *edge, *bg) = ring(art.0);
        }
    }
}

// Keep the existing deal, choice and banish systems. Scale the whole row so
// the animation and the hit test use the same transform even during a redraw.
#[allow(clippy::type_complexity)]
fn card_layout(
    ui: Res<TouchUi>,
    phase: Res<State<Phase>>,
    scale: Res<UiScale>,
    windows: Query<&Window, With<PrimaryWindow>>,
    offer: Res<hud::Offer>,
    mut rows: Query<
        (
            &mut Node,
            Option<&mut UiTransform>,
            Has<hud::OfferRow>,
            Option<&cards::Control>,
            Option<&Children>,
        ),
        Or<(
            With<hud::LevelUpRoot>,
            With<hud::OfferRow>,
            With<cards::Control>,
        )>,
    >,
    mut fonts: Query<&mut TextFont>,
) {
    if !ui.is_changed() && (!ui.0 || *phase.get() != Phase::LevelUp) {
        return;
    }
    let Ok(win) = windows.single() else { return };
    let count = offer.len().max(1) as f32;
    let usable = (win.width() - 2. * inset(win.size())) / scale.0;
    let factor = if ui.0 {
        (usable / (258. * count - 22.)).clamp(0.7, 1.12)
    } else {
        1.
    };
    for (mut node, tf, row, action, children) in &mut rows {
        if let Some(action) = action {
            let height = if ui.0 {
                (48. / scale.0).clamp(64., 111.)
            } else {
                34.
            };
            if node.height != px(height) {
                node.height = px(height);
            }
            if matches!(action, cards::Control::Banish(_)) {
                let width = px(258. * factor - 22.);
                if node.width != width {
                    node.width = width;
                }
            }
            if let Some(children) = children {
                for child in children.iter() {
                    if let Ok(mut f) = fonts.get_mut(child) {
                        let want = if ui.0 { 20. } else { 15. };
                        if f.font_size != want {
                            f.font_size = want;
                        }
                    }
                }
            }
        } else if row {
            if let Some(mut tf) = tf {
                if tf.scale != Vec2::splat(factor) {
                    tf.scale = Vec2::splat(factor);
                }
            }
            let margin = if ui.0 {
                UiRect::vertical(px(23.))
            } else {
                UiRect::new(Val::ZERO, Val::ZERO, px(28.), px(16.))
            };
            if node.margin != margin {
                node.margin = margin;
            }
        } else {
            let gap = px(if ui.0 { 9. } else { 18. });
            if node.row_gap != gap {
                node.row_gap = gap;
            }
        }
    }
}

pub(super) fn large_button(
    parent: &mut ChildSpawnerCommands,
    t: panel::Theme,
    node: Node,
    action: impl Component,
    label: &str,
    active: bool,
) {
    parent
        .spawn((menu::button_frame(node, active), action))
        .with_child((
            hud::centered_bundle(t.font, label, 21., panel::GOLD),
            FocusPolicy::Pass,
        ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use TouchPhase::*;

    const SIZE: Vec2 = Vec2::new(844., 390.);

    #[test]
    fn radial_dead_zone_then_proportional_speed_with_unit_diagonals() {
        assert_eq!(axis(Vec2::ZERO, 50.), Vec2::ZERO);
        assert_eq!(axis(Vec2::new(3., -4.), 50.), Vec2::ZERO);
        assert!((axis(Vec2::new(0., -28.5), 50.).y + 0.5).abs() < 1e-5);
        for i in 0..360 {
            let dir = Vec2::from_angle((i as f32).to_radians());
            assert!(axis(dir * 200., 50.).abs_diff_eq(dir, 1e-5));
        }
    }

    #[test]
    fn fingers_keep_their_zone_and_pinch_returns_to_drag_without_a_jump() {
        let mut pad = Gestures::default();
        pad.begin_frame(true, true, 0.);
        let point = |x| Vec2::new(x, 150.);
        pad.input(1, Started, Vec2::new(120., 270.), SIZE);
        pad.input(1, Moved, Vec2::new(500., 270.), SIZE);
        pad.input(2, Started, point(600.), SIZE);
        pad.input(2, Moved, point(400.), SIZE);
        assert_eq!(pad.axis, Vec2::X);
        assert_eq!(pad.pan, Vec2::new(-200., 0.));
        pad.begin_frame(true, true, 0.);
        pad.input(3, Started, point(500.), SIZE);
        pad.input(4, Started, point(700.), SIZE);
        pad.input(4, Moved, point(750.), SIZE);
        pad.input(3, Moved, point(550.), SIZE);
        pad.input(2, Moved, point(350.), SIZE);
        assert!((pad.zoom - 0.5).abs() < 1e-5);
        assert_eq!(pad.pan, Vec2::ZERO);
        pad.input(4, Ended, point(750.), SIZE);
        pad.input(2, Ended, point(350.), SIZE);
        pad.input(3, Moved, point(555.), SIZE);
        assert_eq!(pad.pan, Vec2::new(5., 0.));
        pad.input(1, Canceled, point(500.), SIZE);
        assert_eq!(pad.axis, Vec2::ZERO);
        assert!(pad.held());
        pad.begin_frame(true, false, 0.);
        assert!(!pad.held());
        assert_eq!(pad.zoom, 1.);
    }

    #[test]
    fn landscape_layout_keeps_five_distinct_targets_inside_safe_margins() {
        for size in [
            SIZE,
            Vec2::new(640., 360.),
            Vec2::new(932., 430.),
            Vec2::new(1280., 720.),
        ] {
            let mut right = 0.;
            for i in 0..5 {
                let r = shortcut_rect(size, i);
                assert!(r.min.x > right && r.min.x > size.x / 2.);
                assert!(r.width() >= 48. && r.height() >= 48.);
                assert!(r.max.x <= size.x - inset(size) + 0.01 && r.max.y <= size.y - 24.);
                right = r.max.x;
            }
            assert!(menu_width(size) * menu_scale(size) + inset(size) * 2. <= size.x + 0.01);
        }
    }

    #[test]
    fn performance_limits_restore_prior_values_without_increasing_low_settings() {
        let mut app = App::new();
        app.insert_resource(SurvivorsSettings {
            mobile_perf: true,
            ..default()
        })
        .insert_resource(ViewDistance {
            farclip: 350.,
            nearclip: 0.1,
        })
        .init_resource::<ParticleTuning>()
        .add_systems(Update, performance);
        let values = |app: &App| {
            (
                app.world().resource::<ViewDistance>().farclip,
                app.world().resource::<ParticleTuning>().density(),
            )
        };
        app.update();
        assert_eq!(values(&app), (220., 0.5));
        let window = |far| benilla_world::terrain_stream::StreamWindow::at(far, 0., 0.);
        let reduced = window(values(&app).0);
        assert!(reduced.inner < window(350.).inner && reduced.outer < window(350.).outer);
        app.world_mut()
            .resource_mut::<SurvivorsSettings>()
            .mobile_perf = false;
        app.update();
        assert_eq!(values(&app), (350., 1.));
        app.world_mut().resource_mut::<ViewDistance>().farclip = 180.;
        app.world_mut()
            .resource_mut::<ParticleTuning>()
            .set_density(0.33);
        app.world_mut()
            .resource_mut::<SurvivorsSettings>()
            .mobile_perf = true;
        app.update();
        assert_eq!(values(&app), (180., 0.33));
    }

    // Use the real input, privacy, and release systems, without a renderer.
    fn input_app() -> (App, Entity) {
        use bevy::{
            input::{InputPlugin, InputSystems},
            window::{Ime, WindowResolution},
        };
        let mut app = App::new();
        app.add_plugins(InputPlugin)
            .add_message::<Ime>()
            .init_resource::<Time<Virtual>>()
            .init_resource::<Time<Real>>()
            .init_resource::<crate::loading_screen::LoadingScreen>()
            .init_resource::<SurvivorsSettings>()
            .init_resource::<UiFocus>()
            .init_resource::<menu::Options>()
            .init_resource::<crate::glue::GlueClicks>()
            .init_resource::<Locale>()
            .init_resource::<UiScale>()
            .init_resource::<Run>()
            .init_resource::<hud::Offer>()
            .init_resource::<super::super::hero::CamRig>()
            .add_systems(
                Update,
                super::super::hero::camera_input.in_set(WorldStage::Input),
            )
            .insert_resource(HudFont {
                en: default(),
                zh: default(),
                has_zh: true,
            })
            .insert_resource(State::new(Phase::Playing))
            .add_plugins((privacy::plugin, plugin))
            .configure_sets(PreUpdate, UiSystems::Focus.after(InputSystems))
            .add_systems(PreUpdate, crate::glue::glue_clicks.after(UiSystems::Focus))
            .add_systems(Update, hud::apply_ui_scale);
        let window = app
            .world_mut()
            .spawn((
                PrimaryWindow,
                Window {
                    resolution: WindowResolution::new(1688, 780).with_scale_factor_override(2.),
                    focused: true,
                    ..default()
                },
            ))
            .id();
        app.update();
        (app, window)
    }

    fn event(app: &mut App, window: Entity, id: u64, phase: TouchPhase, position: Vec2) {
        app.world_mut().write_message(TouchInput {
            window,
            id,
            phase,
            position,
            force: None,
        });
    }

    fn locate(app: &mut App, action: Action, i: usize) -> Vec2 {
        let world = app.world_mut();
        let id = world
            .query::<(Entity, &Action)>()
            .iter(world)
            .find(|(_, a)| **a == action)
            .unwrap()
            .0;
        let rect = shortcut_rect(SIZE, i);
        world.entity_mut(id).insert((
            ComputedNode {
                size: rect.size() * 2.,
                ..default()
            },
            UiGlobalTransform::from_translation(rect.center() * 2.),
            InheritedVisibility::VISIBLE,
        ));
        rect.center()
    }

    #[test]
    fn first_menu_tap_survives_auto_switch_and_manual_off_disables_gameplay() {
        let (mut app, w) = input_app();
        app.world_mut().insert_resource(State::new(Phase::Menu));
        let at = Vec2::new(230., 150.);
        let button = app
            .world_mut()
            .spawn((
                Button,
                ComputedNode {
                    size: Vec2::splat(100.),
                    ..default()
                },
                UiGlobalTransform::from_translation(at * 2.),
                InheritedVisibility::VISIBLE,
            ))
            .id();
        let was_enabled = app.world().resource::<TouchUi>().0;
        event(&mut app, w, 5, Started, at);
        app.update();
        assert_eq!(app.world().resource::<TouchUi>().0, was_enabled);
        event(&mut app, w, 5, Ended, at);
        app.update();
        assert!(app
            .world()
            .resource::<crate::glue::GlueClicks>()
            .hit(button));
        assert!(app.world().resource::<TouchUi>().0);
        app.world_mut()
            .resource_mut::<SurvivorsSettings>()
            .touch_controls = TouchMode::Off;
        app.world_mut().insert_resource(State::new(Phase::Playing));
        event(&mut app, w, 9, Started, Vec2::splat(10.));
        event(&mut app, w, 9, Moved, Vec2::splat(100.));
        app.update();
        assert!(!app.world().resource::<TouchUi>().0);
        assert!(!app.world().resource::<Gestures>().held());
    }

    #[test]
    fn cross_screen_pinch_keeps_zoom_after_release_and_leaves_the_stick_alone() {
        use super::super::hero::CamRig;
        for moving in [false, true] {
            let (mut app, w) = input_app();
            app.world_mut()
                .resource_mut::<Time<Real>>()
                .advance_by(std::time::Duration::from_millis(50));
            app.world_mut()
                .resource_mut::<SurvivorsSettings>()
                .pinch_sensitivity = 0.5;
            if moving {
                let at = Vec2::new(150., 280.);
                event(&mut app, w, 7, Started, at);
                event(&mut app, w, 7, Moved, at + Vec2::X * 100.);
            }
            let point = |x| Vec2::new(x, 130.);
            event(&mut app, w, 1, Started, point(100.));
            event(&mut app, w, 2, Started, point(700.));
            event(&mut app, w, 1, Moved, point(325.));
            event(&mut app, w, 2, Moved, point(475.));
            app.update();
            let pad = app.world().resource::<Gestures>();
            assert_eq!(pad.axis, if moving { Vec2::X } else { Vec2::ZERO });
            assert_eq!(pad.pan, Vec2::ZERO);
            assert!((pad.zoom - 4.).abs() < 1e-5);
            let rig = app.world().resource::<CamRig>();
            assert!(rig.dist > 18. && rig.dist < 36.);
            event(&mut app, w, 1, Ended, point(325.));
            event(&mut app, w, 2, Ended, point(475.));
            app.update();
            app.world_mut().insert_resource(State::new(Phase::Paused));
            app.update();
            app.world_mut().insert_resource(State::new(Phase::Playing));
            for _ in 0..30 {
                app.update();
            }
            let rig = app.world().resource::<CamRig>();
            assert!((rig.dist - 36.).abs() < 0.001);
            assert_eq!(rig.yaw, 0.);
        }
    }

    #[test]
    fn view_button_cycles_once_per_tap_and_double_tap_faces_the_hero() {
        use super::super::{
            hero::{CamRig, Hero},
            settings::CameraMode,
        };
        let (mut app, w) = input_app();
        app.world_mut()
            .resource_mut::<SurvivorsSettings>()
            .touch_controls = TouchMode::On;
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_millis(50));
        app.world_mut().spawn((
            Hero { vy: 0., air: 0. },
            Transform::from_rotation(Quat::from_rotation_y(1.2)),
        ));
        app.update();
        let at = locate(&mut app, Action::View, 3);
        for (dist, mode) in [
            (11., CameraMode::Follow),
            (18., CameraMode::Follow),
            (30., CameraMode::Follow),
            (30., CameraMode::Fixed),
            (11., CameraMode::Follow),
        ] {
            for phase in [Started, Ended] {
                event(&mut app, w, 2, phase, at);
                app.update();
            }
            for _ in 0..30 {
                app.update();
            }
            let rig = app.world().resource::<CamRig>();
            assert!((rig.dist - dist).abs() < 0.001);
            assert_eq!(rig.mode, mode);
        }
        let ground = Vec2::new(200., 130.);
        app.world_mut().resource_mut::<CamRig>().yaw = -0.4;
        for id in 1..=2 {
            for phase in [Started, Ended] {
                event(&mut app, w, id, phase, ground);
            }
            app.update();
            assert_eq!(app.world().resource::<Gestures>().recenter, id == 2);
        }
        let rig = app.world().resource::<CamRig>();
        assert!((rig.yaw - 1.2).abs() < 1e-5);
        assert!((rig.dist - 11.).abs() < 0.001);
        let prefs = app.world().resource::<SurvivorsSettings>();
        assert_eq!(prefs.default_camera_dist, 18.);
        assert_eq!(prefs.camera_follow_mode, CameraMode::Follow);
    }

    #[test]
    fn long_distant_dragged_or_interrupted_contacts_do_not_recenter() {
        let at = Vec2::new(320., 110.);
        let mut pad = Gestures::default();
        let tap = |pad: &mut Gestures, at, time| {
            pad.begin_frame(true, true, time);
            pad.input(1, Started, at, SIZE);
            pad.input(1, Ended, at, SIZE);
            assert!(!pad.recenter);
        };
        tap(&mut pad, at, 0.);
        tap(&mut pad, at, 0.5);
        tap(&mut pad, at + Vec2::X * 50., 0.6);
        pad.input(2, Started, at, SIZE);
        pad.input(2, Moved, at + Vec2::X * 40., SIZE);
        pad.input(2, Ended, at, SIZE);
        tap(&mut pad, at, 0.7);
        pad.input(2, Started, at, SIZE);
        pad.input(2, Canceled, at, SIZE);
        tap(&mut pad, at, 0.8);
        pad.input(2, Started, at, SIZE);
        pad.begin_frame(true, true, 1.2);
        pad.input(2, Ended, at, SIZE);
        assert!(!pad.recenter);
    }

    #[test]
    fn orbit_and_pinch_drive_the_smoothed_camera_with_mobile_limits() {
        use super::super::hero::CamRig;
        let (mut app, w) = input_app();
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_millis(50));
        let mut prefs = app.world_mut().resource_mut::<SurvivorsSettings>();
        prefs.max_camera_dist = 10.;
        prefs.mouse_sensitivity = 0.2;
        prefs.touch_sensitivity = 2.;
        let original = app.world().resource::<CamRig>().pitch;
        event(&mut app, w, 3, Started, Vec2::new(480., 150.));
        event(&mut app, w, 3, Moved, Vec2::new(500., 180.));
        app.update();
        let rig = app.world().resource::<CamRig>();
        assert!((rig.yaw + 0.32).abs() < 1e-5 && rig.pitch > original);
        let yaw = rig.yaw;
        event(&mut app, w, 4, Started, Vec2::new(512., 180.));
        event(&mut app, w, 4, Moved, Vec2::new(800., 180.));
        app.update();
        let rig = app.world().resource::<CamRig>();
        assert!(rig.dist > 4. && rig.dist < 18.);
        assert_eq!(rig.yaw, yaw);
        for _ in 0..30 {
            app.update();
        }
        assert!((app.world().resource::<CamRig>().dist - 4.).abs() < 0.001);
        event(&mut app, w, 4, Moved, Vec2::new(500., 180.));
        for _ in 0..30 {
            app.update();
        }
        assert!((app.world().resource::<CamRig>().dist - 55.).abs() < 0.001);
    }

    #[test]
    fn touch_during_movement_routes_a_quick_tap_once_and_cancels_sliding_out() {
        let (mut app, w) = input_app();
        let start = Vec2::new(150., 280.);
        event(&mut app, w, 1, Started, start);
        event(&mut app, w, 1, Moved, start + Vec2::X * 100.);
        app.update();
        assert!(app.world().resource::<TouchUi>().0);
        let button = locate(&mut app, Action::Map, 1);
        event(&mut app, w, 2, Started, button);
        event(&mut app, w, 2, Ended, button);
        app.update();
        app.update();
        let tapped = |a: &App| {
            a.world()
                .resource::<ButtonInput<KeyCode>>()
                .just_pressed(KeyCode::KeyM)
        };
        assert!(tapped(&app));
        let pad = app.world().resource::<Gestures>();
        assert_eq!(pad.axis, Vec2::X);
        assert!(pad.look.is_empty());
        event(&mut app, w, 3, Started, button);
        app.update();
        assert!(!tapped(&app));
        event(&mut app, w, 3, Ended, button - Vec2::Y * 100.);
        app.update();
        assert!(!tapped(&app));
        app.world_mut().get_mut::<Window>(w).unwrap().focused = false;
        app.update();
        assert_eq!(app.world().resource::<Gestures>().axis, Vec2::ZERO);
    }

    #[test]
    fn pause_and_rebound_level_shortcuts_emit_one_edge_without_holding_keys() {
        let (mut app, w) = input_app();
        let mut prefs = app.world_mut().resource_mut::<SurvivorsSettings>();
        prefs.touch_controls = TouchMode::On;
        prefs.bank_level_ups = true;
        prefs.key_banked_levelup = 'Q';
        app.world_mut().resource_mut::<Run>().pending_levels = 2;
        app.update();
        for (action, i, key) in [
            (Action::Levels, 2, KeyCode::KeyQ),
            (Action::Pause, 0, KeyCode::KeyP),
        ] {
            let at = locate(&mut app, action, i);
            for phase in [Started, Ended] {
                event(&mut app, w, 1, phase, at);
                app.update();
            }
            let keys = app.world().resource::<ButtonInput<KeyCode>>();
            assert!(keys.just_pressed(key) && !keys.pressed(key));
            app.update();
            assert!(!app
                .world()
                .resource::<ButtonInput<KeyCode>>()
                .just_pressed(key));
        }
    }

    #[test]
    fn black_shortcut_follows_rebinding_and_next_touch_wakes_without_movement() {
        let (mut app, w) = input_app();
        let mut prefs = app.world_mut().resource_mut::<SurvivorsSettings>();
        prefs.key_privacy = "F8".into();
        prefs.touch_controls = TouchMode::On;
        app.update();
        let button = locate(&mut app, Action::Black, 4);
        for phase in [Started, Ended] {
            event(&mut app, w, 1, phase, button);
            app.update();
        }
        app.update();
        assert!(app.world().resource::<Time<Virtual>>().is_paused());
        event(&mut app, w, 2, Started, Vec2::splat(100.));
        app.update();
        event(&mut app, w, 2, Moved, Vec2::splat(200.));
        app.update();
        assert!(!app.world().resource::<Time<Virtual>>().is_paused());
        assert!(!app.world().resource::<Gestures>().held());
    }
}
