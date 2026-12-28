//! Touch positions are logical window points. Only UI hit tests use physical pixels.
//! A contact keeps its owner (widget, stick or camera) until release.
use super::{
    cards, chest, hud,
    i18n::{HudFont, Locale},
    menu, panel, privacy,
    settings::{self, MobilePerf, StickMode, SurvivorsSettings, TouchLayout, TouchMode, UiFocus},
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
            (
                overlay,
                stick_art,
                card_layout.after(cards::controls),
                hud::screen_layout,
            )
                .after(hud::apply_ui_scale),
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

impl TouchUi {
    pub(super) fn mobile_layout(&self) -> bool {
        MOBILE || self.0
    }

    // Lifting outside a card or a pause action cancels the touch.
    pub(super) fn activated(
        &self,
        id: Entity,
        interaction: &Interaction,
        clicks: &crate::glue::GlueClicks,
    ) -> bool {
        if self.mobile_layout() {
            clicks.hit(id)
        } else {
            *interaction == Interaction::Pressed
        }
    }
}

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
    pinch_blocked: bool,
    pub chest: bool,
}

/// One logical-point layout for drawing, capture, movement and paused preview.
#[derive(Clone, Copy)]
struct StickZone {
    center: Vec2,
    radius: f32,
    bounds: Rect,
    mode: StickMode,
}

impl StickZone {
    fn new(size: Vec2, layout: TouchLayout) -> Self {
        let safe = safe_area(size);
        // The campaign strip and XP bar occupy the band below the stick, including
        // at the largest supported HUD scale. Leave the same space in the preview.
        let lo = Vec2::new(safe.min.x + 3., size.y * 0.41);
        let hi = Vec2::new(
            safe.min.x + safe.width() * super::hud_layout::SIDE,
            safe.max.y - 78. * hud_scale(size, 1.4),
        )
        .max(lo);
        let radius = ((size.y * 0.14)
            .clamp(46., 80.)
            .min((hi - lo).min_element() * 0.5 / 1.35)
            * layout.scale)
            .max(1.);
        let min = lo + radius;
        let max = (hi - radius).max(min);
        let home = min + (max - min) * Vec2::new(0.32, 0.88);
        let shift = Vec2::new(layout.offset_x, -layout.offset_y).clamp(-Vec2::ONE, Vec2::ONE);
        let center =
            home + shift.max(Vec2::ZERO) * (max - home) + shift.min(Vec2::ZERO) * (home - min);
        Self {
            center,
            radius,
            bounds: Rect { min, max },
            mode: layout.mode,
        }
    }

    fn protects(self, at: Vec2) -> bool {
        at.distance_squared(self.center) <= (self.radius * 1.58).powi(2)
    }

    fn capture(self, at: Vec2) -> Option<Vec2> {
        let offset = at - self.center;
        if !self.protects(at) {
            return None;
        }
        let shift = match self.mode {
            StickMode::Fixed => Vec2::ZERO,
            StickMode::Floating => offset.clamp_length_max(self.radius * 0.48),
        };
        Some((self.center + shift).clamp(self.bounds.min, self.bounds.max))
    }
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
    pub(super) fn looking(&self) -> bool {
        !self.look.is_empty() || self.pan != Vec2::ZERO
    }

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
        self.pinch_blocked = self.stick.is_some();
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

    fn input(&mut self, id: u64, phase: TouchPhase, at: Vec2, zone: StickZone) {
        let end = matches!(phase, TouchPhase::Ended | TouchPhase::Canceled);
        // A late thumb-down cancels even a ratio accumulated earlier this frame.
        // Test both endpoints so crossing back out never applies a stale distance.
        self.pinch_blocked |= self.stick.is_some()
            || zone.protects(at)
            || self.look.iter().any(|f| zone.protects(f.at));
        if self.pinch_blocked {
            self.zoom = 1.;
        }
        if phase == TouchPhase::Started {
            let finger = Finger { id, at };
            if let Some(origin) = zone.capture(at) {
                if self.stick.is_none() {
                    self.stick = Some(finger);
                    self.origin = origin;
                }
            } else {
                if self.look.is_empty() {
                    self.tap = Some(Tap { at, time: self.now });
                } else {
                    self.interrupt_taps();
                    if !self.pinch_blocked {
                        self.pan = Vec2::ZERO;
                    }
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
            } else if self.look.len() == 2 && !self.pinch_blocked {
                let old = self.distance();
                self.look[i].at = at;
                // Ratios compose even when both fingers move in the same frame.
                self.zoom *= old / self.distance();
            } else {
                if self.tap.is_some_and(|t| t.at.distance(at) > 10.) {
                    self.interrupt_taps();
                }
                // While steering, only the original look finger can pan.
                if i == 0 && (self.look.len() == 1 || self.stick.is_some()) {
                    self.pan += at - self.look[i].at;
                }
                self.look[i].at = at;
            }
        }
        self.axis = self
            .stick
            .map_or(Vec2::ZERO, |f| axis(f.at - self.origin, zone.radius));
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
        && !run.opening_chest()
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
    let zone = StickZone::new(size, prefs.touch_layout);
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
            pad.input(id, event.phase, at, zone);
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
            pad.input(u64::MAX, TouchPhase::Canceled, Vec2::ZERO, zone);
            state.mouse = false;
        }
    } else if simulate || prefs.touch_controls == TouchMode::On {
        let at = win.cursor_position();
        if mouse.just_pressed(MouseButton::Left) {
            if let Some(p) = at.filter(|&p| hit(p).is_none()) {
                pad.input(u64::MAX, TouchPhase::Started, p, zone);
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
            pad.input(u64::MAX, phase, at.unwrap_or_default(), zone);
            state.mouse = held;
        }
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Levels,
    Black,
    View,
}

pub(super) fn shortcuts(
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
        Action::Levels => settings::key(prefs.key_banked_levelup),
    };
    if !keys.pressed(key) {
        keys.press(key);
        keys.release(key);
    }
}

/// Remember both the uncapped value and our last write. A separate video setting
/// can change the resource while capped, and must take priority on restoration.
#[derive(Default)]
struct Limit {
    saved: Option<(f32, f32)>,
}

impl Limit {
    fn apply(&mut self, current: f32, limit: f32) -> Option<f32> {
        let original = match self.saved.take() {
            Some((original, last)) if current == last => original,
            _ => current,
        };
        let next = original.min(limit);
        if next < original {
            self.saved = Some((original, next));
        }
        (next != current).then_some(next)
    }
}

// Terrain residency and emission density are independent of camera zoom.
fn performance(
    prefs: Res<SurvivorsSettings>,
    mut view: Option<ResMut<ViewDistance>>,
    mut particles: Option<ResMut<ParticleTuning>>,
    mut terrain: Local<Limit>,
    mut effects: Local<Limit>,
) {
    let (distance, density) = match prefs.mobile_perf {
        MobilePerf::PowerSaver => (180., 0.30),
        MobilePerf::Balanced => (220., 0.50),
        MobilePerf::High => (f32::INFINITY, 1.),
    };
    if let Some(v) = &mut view {
        if let Some(far) = terrain.apply(v.farclip, distance) {
            v.farclip = far;
        }
    }
    if let Some(p) = &mut particles {
        if let Some(rate) = effects.apply(p.density(), density) {
            p.set_density(rate);
        }
    }
}

/// Conservative landscape margins where the window backend exposes no cutout insets.
fn inset(size: Vec2) -> f32 {
    (size.x * 0.077).clamp(42., 68.)
}

pub(super) fn safe_area(size: Vec2) -> Rect {
    let side = inset(size).min(size.x * 0.12);
    let bottom = (size.y * 0.068).clamp(26., 36.).min(size.y * 0.15);
    Rect::new(
        side,
        6_f32.min(size.y * 0.1),
        size.x - side,
        size.y - bottom,
    )
}

pub(super) fn safe_padding(size: Vec2, scale: f32) -> UiRect {
    let safe = safe_area(size);
    UiRect::new(
        px(safe.min.x / scale),
        px((size.x - safe.max.x) / scale),
        px(safe.min.y / scale),
        px((size.y - safe.max.y) / scale),
    )
}

pub(super) fn hud_scale(size: Vec2, preference: f32) -> f32 {
    (size.y / 730. * preference)
        .min(size.y / 704.)
        .min(safe_area(size).width() / 1040.)
}

pub(super) fn modal_scale(size: Vec2) -> f32 {
    (size.y / 768.).min(safe_area(size).width() / 1040.)
}

pub(super) fn menu_scale(size: Vec2) -> f32 {
    let safe = safe_area(size);
    (safe.height() / 768.).min(safe.width() / 1230.).max(0.01)
}

pub(super) fn menu_width(size: Vec2) -> f32 {
    (safe_area(size).width() / menu_scale(size)).clamp(1230., 1500.)
}

pub(super) fn shortcut_rect(size: Vec2, index: usize) -> Rect {
    // The micro menu owns pause and world map. Leave a single column beside the
    // minimap for banked levels, touch view cycling and the privacy shield.
    let safe = safe_area(size);
    let edge = (size.y * 0.104).clamp(48., 58.);
    let x = safe.max.x - 201. * hud_scale(size, 1.4) - edge - 4.;
    let y = safe.min.y + 2. + index as f32 * (edge + 3.);
    Rect::new(x, y, x + edge, y + edge)
}

#[cfg(test)]
pub(super) fn stick_rect(size: Vec2, layout: TouchLayout) -> Rect {
    let zone = StickZone::new(size, layout);
    Rect::from_center_half_size(zone.center, Vec2::splat(zone.radius))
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
        && !run.picking_loot()
        && !run.training_panel
        && run.dead_t.is_none()
        && !focus.modal
        && !loading.covering();
    let size = win.size();
    let s = scale.0;
    let levels = if playing && (prefs.bank_level_ups || run.hold_levels) {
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

#[derive(Component, Clone, Copy)]
enum StickArt {
    Base,
    Compass,
    Tick(Vec2),
    Thumb,
}

impl StickArt {
    fn parts() -> impl Iterator<Item = Self> {
        [Self::Base, Self::Compass, Self::Thumb]
            .into_iter()
            .chain([Vec2::NEG_Y, Vec2::X, Vec2::Y, Vec2::NEG_X].map(Self::Tick))
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn stick_art(
    mut cmd: Commands,
    pad: Res<Gestures>,
    prefs: Res<SurvivorsSettings>,
    focus: Res<UiFocus>,
    options: Res<menu::Options>,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    loading: Res<crate::loading_screen::LoadingScreen>,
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
        &mut GlobalZIndex,
    )>,
) {
    let preview = focus.modal && !focus.armory_popup() && options.layout_preview();
    let visible = pad.enabled
        && !focus.modal
        && matches!(phase.get(), Phase::Playing | Phase::Portal)
        && !run.opening_chest()
        && !run.training_panel
        && run.dead_t.is_none()
        && !loading.covering();
    if !visible && !preview {
        *fade = 0.;
        for (entity, ..) in &parts {
            cmd.entity(entity).despawn();
        }
        return;
    }
    let Ok(win) = windows.single() else { return };
    let zone = StickZone::new(win.size(), prefs.touch_layout);
    let held = visible && pad.stick.is_some();
    let center = if held { pad.origin } else { zone.center };
    let r = zone.radius;
    if held {
        *fade = 1.;
    } else {
        *fade = (*fade - time.delta_secs() * 5.).max(0.);
    }
    let alpha = prefs.touch_layout.opacity;
    let light = alpha + (1. - alpha) * *fade * 0.24;
    let draw = |part: StickArt| {
        let obsidian = Color::srgb(0.028, 0.029, 0.042);
        let gold = Color::srgb(0.70, 0.54, 0.30);
        let (pos, half, fill, edge) = match part {
            StickArt::Base => (
                center,
                Vec2::splat(r),
                obsidian.with_alpha(light * 0.50),
                gold.with_alpha(light),
            ),
            StickArt::Compass => (
                center,
                Vec2::splat(r * 0.89),
                Color::NONE,
                gold.with_alpha(light * 0.48),
            ),
            StickArt::Tick(dir) => (
                center + dir * r * 0.89,
                Vec2::ONE + dir.abs() * r * 0.075,
                gold.with_alpha(light),
                Color::NONE,
            ),
            StickArt::Thumb => (
                center + pad.axis * r * 0.65,
                Vec2::splat(r * 0.32),
                obsidian.with_alpha(light * 0.85),
                gold.with_alpha(light),
            ),
        };
        let s = scale.0;
        let node = Node {
            border: UiRect::all(px(if matches!(part, StickArt::Tick(_)) {
                0.
            } else {
                1. / s
            })),
            border_radius: BorderRadius::MAX,
            ..panel::at(
                (pos.x - half.x) / s,
                (pos.y - half.y) / s,
                2. * half.x / s,
                2. * half.y / s,
            )
        };
        let z = if preview { 722 } else { 405 };
        (
            node,
            BorderColor::all(edge),
            BackgroundColor(fill),
            GlobalZIndex(z + i32::from(matches!(part, StickArt::Thumb))),
        )
    };
    if parts.is_empty() {
        for part in StickArt::parts() {
            cmd.spawn((part, draw(part), FocusPolicy::Pass));
        }
    } else {
        for (_, part, mut node, mut edge, mut bg, mut z) in &mut parts {
            let (n, e, b, order) = draw(*part);
            node.set_if_neq(n);
            edge.set_if_neq(e);
            bg.set_if_neq(b);
            z.set_if_neq(order);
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
            Has<cards::BanishRow>,
            Option<&cards::Control>,
            Option<&Children>,
        ),
        Or<(
            With<hud::LevelUpRoot>,
            With<hud::OfferRow>,
            With<cards::BanishRow>,
            With<cards::Control>,
        )>,
    >,
    mut fonts: Query<&mut TextFont>,
) {
    let phone = ui.mobile_layout();
    if !ui.is_changed() && (!phone || *phase.get() != Phase::LevelUp) {
        return;
    }
    let Ok(win) = windows.single() else { return };
    let (factor, banish_width) = if phone {
        card_metrics(safe_area(win.size()).width() / scale.0, offer.len())
    } else {
        (1., cards::CARD_W)
    };
    for (mut node, tf, row, banish, action, children) in &mut rows {
        if banish {
            let gap = px(cards::CARD_GAP * factor);
            if node.column_gap != gap {
                node.column_gap = gap;
            }
        } else if let Some(action) = action {
            let height = if phone {
                (44. / scale.0).clamp(64., 98.)
            } else {
                34.
            };
            if node.height != px(height) {
                node.height = px(height);
            }
            let width = px(match action {
                cards::Control::Banish(_) => banish_width,
                cards::Control::Reroll if phone => 435.,
                cards::Control::Skip if phone => 300.,
                cards::Control::Reroll => 312.,
                cards::Control::Skip => 225.,
            });
            if node.width != width {
                node.width = width;
            }
            if let Some(children) = children {
                for child in children.iter() {
                    if let Ok(mut f) = fonts.get_mut(child) {
                        let want = if phone { 23. } else { 15. };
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
            let margin = if phone {
                UiRect::vertical(px(20.))
            } else {
                UiRect::new(Val::ZERO, Val::ZERO, px(28.), px(16.))
            };
            if node.margin != margin {
                node.margin = margin;
            }
        } else {
            let padding = if phone {
                safe_padding(win.size(), scale.0)
            } else {
                default()
            };
            if node.padding != padding {
                node.padding = padding;
            }
            let gap = px(if phone { 6. } else { 18. });
            if node.row_gap != gap {
                node.row_gap = gap;
            }
        }
    }
}

// Line the banish targets up with the scaled cards, preserving the same gap.
fn card_metrics(available: f32, count: usize) -> (f32, f32) {
    let pitch = cards::PHONE_CARD_W + cards::CARD_GAP;
    let factor = (available / (pitch * count.max(1) as f32 - cards::CARD_GAP)).min(1.1);
    (factor, cards::PHONE_CARD_W * factor)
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

    fn zone() -> StickZone {
        StickZone::new(SIZE, TouchLayout::default())
    }

    #[test]
    fn stick_stays_in_the_safe_lower_left_at_all_sizes_and_offset_extremes() {
        for size in [
            SIZE,
            Vec2::new(640., 360.),
            Vec2::new(874., 402.),
            Vec2::new(1280., 720.),
        ] {
            let safe = safe_area(size);
            let home = StickZone::new(size, default());
            assert!(home.center.x < size.x * 0.24 && home.center.y > size.y * 0.66);
            assert_eq!(home.capture(home.center + Vec2::X * 10.), Some(home.center));
            assert!(home
                .capture(Vec2::new(size.x * 0.28, size.y * 0.30))
                .is_none());
            for scale in [0.75, 1., 1.35] {
                for offset_x in [-1., 1.] {
                    for offset_y in [-1., 1.] {
                        let zone = StickZone::new(
                            size,
                            TouchLayout {
                                mode: StickMode::Floating,
                                scale,
                                offset_x,
                                offset_y,
                                ..default()
                            },
                        );
                        assert!((zone.radius - home.radius * scale).abs() < 0.001);
                        assert_eq!(
                            zone.center.x,
                            if offset_x > 0. {
                                zone.bounds.max.x
                            } else {
                                zone.bounds.min.x
                            }
                        );
                        assert_eq!(
                            zone.center.y,
                            if offset_y > 0. {
                                zone.bounds.min.y
                            } else {
                                zone.bounds.max.y
                            }
                        );
                        for dir in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                            let at = zone.center + dir * zone.radius;
                            let origin = zone.capture(at).unwrap();
                            assert!(origin.distance(zone.center) <= 0.48 * zone.radius + 0.001);
                            assert!(origin.x - zone.radius >= safe.min.x);
                            assert!(
                                origin.y + zone.radius < safe.max.y - 73. * hud_scale(size, 1.4)
                            );
                            assert!(origin.x + zone.radius <= size.x * 0.36 + 0.001);
                            assert!(origin.y - zone.radius >= size.y * 0.41 - 0.001);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn floating_origin_tracks_nearby_presses_and_returns_control_on_release() {
        let zone = StickZone::new(
            SIZE,
            TouchLayout {
                mode: StickMode::Floating,
                ..default()
            },
        );
        let mut pad = Gestures::default();
        pad.begin_frame(true, true, 0.);
        let at = zone.center + Vec2::X * zone.radius * 0.3;
        pad.input(3, Started, at, zone);
        assert_eq!(pad.origin, at);
        assert_eq!(pad.axis, Vec2::ZERO);
        pad.input(3, Moved, at - Vec2::Y * zone.radius, zone);
        assert!(pad.axis.abs_diff_eq(Vec2::NEG_Y, 1e-5));
        pad.input(3, Ended, at, zone);
        assert_eq!(pad.axis, Vec2::ZERO);
        assert!(!pad.held());
        pad.input(4, Started, zone.center + Vec2::X * zone.radius * 1.5, zone);
        assert_eq!(pad.stick.unwrap().id, 4);
        pad.input(4, Ended, zone.center, zone);
        pad.input(5, Started, zone.center + Vec2::X * zone.radius * 1.7, zone);
        assert!(pad.stick.is_none());
        assert_eq!(pad.look.len(), 1);
    }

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
    fn steering_locks_zoom_and_only_the_primary_look_finger_pans() {
        let mut pad = Gestures::default();
        pad.begin_frame(true, true, 0.);
        let point = |x| Vec2::new(x, 150.);
        pad.input(1, Started, zone().center, zone());
        pad.input(1, Moved, zone().center + Vec2::X * 380., zone());
        pad.input(2, Started, point(600.), zone());
        pad.input(2, Moved, point(400.), zone());
        assert_eq!(pad.axis, Vec2::X);
        assert_eq!(pad.pan, Vec2::new(-200., 0.));
        pad.begin_frame(true, true, 0.);
        pad.input(3, Started, point(500.), zone());
        pad.input(4, Started, point(700.), zone());
        pad.input(4, Moved, point(750.), zone());
        pad.input(3, Moved, point(550.), zone());
        pad.input(2, Moved, point(350.), zone());
        assert_eq!(pad.zoom, 1.);
        assert_eq!(pad.pan, Vec2::new(-50., 0.));
        pad.begin_frame(true, true, 0.1);
        pad.input(4, Ended, point(750.), zone());
        pad.input(2, Ended, point(350.), zone());
        pad.input(3, Moved, point(555.), zone());
        assert_eq!(pad.pan, Vec2::new(5., 0.));
        pad.input(1, Canceled, point(500.), zone());
        assert_eq!(pad.axis, Vec2::ZERO);
        assert!(pad.held());
        pad.begin_frame(true, false, 0.);
        assert!(!pad.held());
        assert_eq!(pad.zoom, 1.);
    }

    #[test]
    fn entering_the_guard_or_adding_a_late_thumb_cancels_the_entire_pinch_frame() {
        let z = zone();
        for phase in [Started, Moved] {
            let mut pad = Gestures::default();
            pad.begin_frame(true, true, 0.);
            pad.input(1, Started, Vec2::new(300., 90.), z);
            pad.input(2, Started, Vec2::new(600., 90.), z);
            pad.input(2, Moved, Vec2::new(450., 90.), z);
            assert_eq!(pad.zoom, 2.);
            pad.input(if phase == Started { 3 } else { 1 }, phase, z.center, z);
            pad.input(2, Moved, Vec2::new(800., 90.), z);
            assert_eq!(pad.zoom, 1.);
            pad.begin_frame(true, true, 0.02);
            pad.input(2, Moved, Vec2::new(500., 90.), z);
            assert_eq!(pad.zoom, 1.);
        }
    }

    #[test]
    fn landscape_layout_keeps_three_auxiliary_targets_inside_safe_margins() {
        for size in [
            SIZE,
            Vec2::new(640., 360.),
            Vec2::new(932., 430.),
            Vec2::new(1280., 720.),
        ] {
            let mut bottom = 0.;
            for i in 0..3 {
                let r = shortcut_rect(size, i);
                assert!(r.min.y > bottom && r.min.x > size.x / 2.);
                assert!(r.width() >= 48. && r.height() >= 48.);
                assert!(r.max.x <= size.x - inset(size) + 0.01 && r.max.y <= size.y - 24.);
                bottom = r.max.y;
            }
            assert!(menu_width(size) * menu_scale(size) + inset(size) * 2. <= size.x + 0.01);
        }
    }

    #[test]
    fn performance_limits_restore_prior_values_without_increasing_low_settings() {
        use MobilePerf::*;
        let mut app = App::new();
        app.init_resource::<SurvivorsSettings>()
            .insert_resource(ViewDistance {
                farclip: 350.,
                nearclip: 0.1,
            })
            .init_resource::<ParticleTuning>()
            .add_systems(Update, performance);
        let switch = |app: &mut App, level, expected| {
            app.world_mut()
                .resource_mut::<SurvivorsSettings>()
                .mobile_perf = level;
            // A stable second frame must not replace the remembered values with our caps.
            for _ in 0..2 {
                app.update();
                let far = app.world().resource::<ViewDistance>().farclip;
                let rate = app.world().resource::<ParticleTuning>().density();
                assert_eq!((far, rate), expected);
            }
            benilla_world::terrain_stream::StreamWindow::at(expected.0, 0., 0.)
        };
        let balanced = switch(&mut app, Balanced, (220., 0.5));
        let saver = switch(&mut app, PowerSaver, (180., 0.3));
        switch(&mut app, Balanced, (220., 0.5));
        let high = switch(&mut app, High, (350., 1.));
        assert!(saver.inner < balanced.inner && saver.outer < balanced.outer);
        assert!(balanced.inner < high.inner && balanced.outer < high.outer);
        app.world_mut().resource_mut::<ViewDistance>().farclip = 200.;
        app.world_mut()
            .resource_mut::<ParticleTuning>()
            .set_density(0.33);
        switch(&mut app, Balanced, (200., 0.33));
        switch(&mut app, PowerSaver, (180., 0.3));
        switch(&mut app, High, (200., 0.33));
        // External changes while capped are honored, independently for each resource.
        switch(&mut app, PowerSaver, (180., 0.3));
        app.world_mut().resource_mut::<ViewDistance>().farclip = 500.;
        app.world_mut()
            .resource_mut::<ParticleTuning>()
            .set_density(0.2);
        switch(&mut app, Balanced, (220., 0.2));
        switch(&mut app, High, (500., 0.2));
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
    fn hud_pause_and_picker_stay_inside_the_landscape_insets() {
        use super::super::{fill::FillMaterial, profile::AccountSave, Rng};
        let (mut app, window) = input_app();
        app.init_resource::<AccountSave>()
            .init_resource::<Assets<FillMaterial>>()
            .add_systems(Update, (cards::deal_cards, cards::controls));
        let world = app.world_mut();
        world.resource_mut::<SurvivorsSettings>().touch_controls = TouchMode::On;
        let hud = world.spawn((hud::ScreenPart::Hud, Node::default())).id();
        let pause = world
            .spawn((hud::ScreenPart::PauseButton, Node::default()))
            .id();
        let row = world.spawn((hud::OfferRow, Node::default())).id();
        world.spawn((cards::ControlRow, Node::default()));
        let points = |v| match v {
            Val::Px(x) => x,
            _ => panic!("not a pixel measurement"),
        };
        for (width, height) in [(640, 360), (844, 390), (874, 402), (932, 430), (1280, 720)] {
            let size = Vec2::new(width as f32, height as f32);
            let safe = safe_area(size);
            app.world_mut()
                .get_mut::<Window>(window)
                .unwrap()
                .resolution
                .set_physical_resolution(width * 2, height * 2);
            app.insert_resource(State::new(Phase::Playing));
            for preference in [0.7, 1., 1.4] {
                app.world_mut()
                    .resource_mut::<SurvivorsSettings>()
                    .hud_scale = preference;
                app.update();
                let scale = app.world().resource::<UiScale>().0;
                let root = app.world().get::<Node>(hud).unwrap();
                assert!((points(root.left) * scale - safe.min.x).abs() < 0.01);
                assert!((points(root.top) * scale - safe.min.y).abs() < 0.01);
                assert!(points(root.width) >= 1024.);
                assert!((points(root.width) * scale - safe.width()).abs() < 0.01);
                assert!((points(root.height) * scale - safe.height()).abs() < 0.01);
                let plan = super::super::hud_layout::Plan::new(size, scale, true, 7);
                assert!(
                    safe.min.y + plan.mobility.rect.min.y * scale > shortcut_rect(size, 2).max.y
                );
                assert!(plan.mobility.rect.max.y < plan.meter.rect.min.y);
            }
            app.insert_resource(State::new(Phase::Paused));
            app.update();
            let scale = app.world().resource::<UiScale>().0;
            let h = points(app.world().get::<Node>(pause).unwrap().height) * scale;
            assert!(h >= 40. && h * 6. + 75. <= safe.height());
            app.insert_resource(State::new(Phase::LevelUp));
            for count in [3, 4] {
                let mut offer = hud::Offer::default();
                let mut run = Run::default();
                run.pending_levels = 1;
                run.bonuses.banishes = 2;
                run.bonuses.first_four = count == 4;
                offer.roll(&mut run, &mut Rng(123));
                assert_eq!(offer.len(), count);
                app.insert_resource(run).insert_resource(offer);
                app.update();
                let world = app.world_mut();
                let factor = world.get::<UiTransform>(row).unwrap().scale.x;
                let cards = world
                    .query_filtered::<&Node, With<cards::Card>>()
                    .iter(world)
                    .map(|n| points(n.width))
                    .collect::<Vec<_>>();
                assert_eq!(cards, vec![cards::PHONE_CARD_W; count]);
                let gaps = cards::CARD_GAP * (count - 1) as f32;
                let span = (cards.iter().sum::<f32>() + gaps) * factor;
                assert!(span * scale <= safe.width() + 0.01);
                let banish = world
                    .query_filtered::<&Node, With<cards::BanishRow>>()
                    .single(world)
                    .unwrap();
                let mut targets = points(banish.column_gap) * (count - 1) as f32;
                assert!((targets - gaps * factor).abs() < 0.01);
                for (control, node) in world.query::<(&cards::Control, &Node)>().iter(world) {
                    assert!(points(node.height) * scale >= 43.);
                    if matches!(control, cards::Control::Banish(_)) {
                        assert!((points(node.width) - cards::PHONE_CARD_W * factor).abs() < 0.01);
                        targets += points(node.width);
                    }
                }
                assert!((targets - span).abs() < 0.01);
            }
        }
    }

    #[test]
    fn idle_stick_brightens_on_press_fades_on_release_and_hides_on_pause() {
        let (mut app, w) = input_app();
        app.world_mut()
            .resource_mut::<SurvivorsSettings>()
            .touch_controls = TouchMode::On;
        app.world_mut()
            .resource_mut::<Time<Real>>()
            .advance_by(std::time::Duration::from_millis(50));
        app.update();
        let opacity = |app: &mut App| {
            let world = app.world_mut();
            world
                .query::<(&StickArt, &BorderColor, Has<Interaction>)>()
                .iter(world)
                .find_map(|(part, edge, widget)| {
                    assert!(!widget);
                    matches!(part, StickArt::Base).then_some(edge.top.alpha())
                })
        };
        assert_eq!(opacity(&mut app), Some(0.28));
        event(&mut app, w, 1, Started, zone().center);
        app.update();
        let pressed = opacity(&mut app).unwrap();
        assert!(pressed > 0.28 && pressed < 0.5);
        event(&mut app, w, 1, Ended, zone().center);
        app.update();
        let fading = opacity(&mut app).unwrap();
        assert!(fading > 0.28 && fading < pressed);
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(opacity(&mut app), Some(0.28));
        app.world_mut().insert_resource(State::new(Phase::Paused));
        app.update();
        assert_eq!(opacity(&mut app), None);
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
    fn cross_screen_pinch_requires_a_free_stick_and_keeps_distance_after_release() {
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
                let at = zone().center;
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
            assert_eq!(pad.pan.x, if moving { 225. } else { 0. });
            assert_eq!(pad.zoom, if moving { 1. } else { 4. });
            let rig = app.world().resource::<CamRig>();
            if moving {
                assert_eq!(rig.dist, 18.);
                assert!(rig.yaw < 0.);
            } else {
                assert!(rig.dist > 18. && rig.dist < 36.);
            }
            let yaw = rig.yaw;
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
            assert!((rig.dist - if moving { 18. } else { 36. }).abs() < 0.001);
            assert_eq!(rig.yaw, yaw);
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
        let at = locate(&mut app, Action::View, 1);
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
            pad.input(1, Started, at, zone());
            pad.input(1, Ended, at, zone());
            assert!(!pad.recenter);
        };
        tap(&mut pad, at, 0.);
        tap(&mut pad, at, 0.5);
        tap(&mut pad, at + Vec2::X * 50., 0.6);
        pad.input(2, Started, at, zone());
        pad.input(2, Moved, at + Vec2::X * 40., zone());
        pad.input(2, Ended, at, zone());
        tap(&mut pad, at, 0.7);
        pad.input(2, Started, at, zone());
        pad.input(2, Canceled, at, zone());
        tap(&mut pad, at, 0.8);
        pad.input(2, Started, at, zone());
        pad.begin_frame(true, true, 1.2);
        pad.input(2, Ended, at, zone());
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
        let start = zone().center;
        event(&mut app, w, 1, Started, start);
        event(&mut app, w, 1, Moved, start + Vec2::X * 100.);
        app.update();
        assert!(app.world().resource::<TouchUi>().0);
        let button = locate(&mut app, Action::Levels, 0);
        event(&mut app, w, 2, Started, button);
        event(&mut app, w, 2, Ended, button);
        app.update();
        app.update();
        let tapped = |a: &App| {
            a.world()
                .resource::<ButtonInput<KeyCode>>()
                .just_pressed(KeyCode::KeyL)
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
    fn rebound_level_shortcut_emits_one_edge_without_holding_keys() {
        let (mut app, w) = input_app();
        let mut prefs = app.world_mut().resource_mut::<SurvivorsSettings>();
        prefs.touch_controls = TouchMode::On;
        prefs.bank_level_ups = true;
        prefs.key_banked_levelup = 'Q';
        app.world_mut().resource_mut::<Run>().pending_levels = 2;
        app.update();
        {
            let key = KeyCode::KeyQ;
            let at = locate(&mut app, Action::Levels, 0);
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
        let button = locate(&mut app, Action::Black, 2);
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
