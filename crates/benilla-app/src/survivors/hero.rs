//! The hero: its body, WASD movement over the terrain, the chase camera, and its health.

use crate::survivors::zones::ground::Ground;
use benilla_world::view::WorldCamera;
use bevy::input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

use super::data;
use super::units::{self, flat, wow_to_bevy, yaw_toward, Fx, Marks};
use super::{Phase, Run, Selection};
use crate::creature_anim::{move_flags, MovementState};
use crate::net::{FieldChanged, Guid, ObjectStore};

#[derive(Component)]
pub(super) struct Hero {
    /// Vertical velocity in yards/second while airborne; 0 on the ground.
    pub(super) vy: f32,
    /// Height above the ground while airborne. Kept here, not in the transform: the creature
    /// ground clamp (`net::motion::ground_clamp_creatures`) re-seats every unit on the floor at
    /// the top of the frame, so the arc is re-applied over the ground each frame.
    pub(super) air: f32,
}

/// The body radius enemies stop at.
pub(super) const HERO_RADIUS: f32 = 0.7;

/// The hop's initial upward speed and the gravity that brings it back down — the reference
/// `CMovement` jump seed and gravity (`player/state.rs`'s `JUMP_SPEED` / `GRAVITY`).
const JUMP_SPEED: f32 = 7.955_547;
const GRAVITY: f32 = 19.291_105;

/// Radians of orbit per raw mouse unit while right-dragging.
const ORBIT_RATE: f32 = 0.008;
/// Elevation clamp (radians): ~10°..~83° above the horizon, so the camera never dives underground.
const PITCH_MIN: f32 = 0.18;
const PITCH_MAX: f32 = 1.45;
const CHASE_PITCH: f32 = std::f32::consts::FRAC_PI_6;
const ZOOM_MIN: f32 = 3.;
const DRAG_SLOP: f32 = 4.;

use super::settings::{CameraMode as CamMode, SurvivorsSettings, TOUCH_FAR, TOUCH_NEAR};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum TouchView {
    Behind,
    Near,
    Standard,
    Far,
    Top,
}

#[derive(Resource, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct CamRig {
    pub dist: f32,
    target: f32,
    last_free: CamMode,
    /// A shortcut overrides the configured mode for this run, until that setting changes.
    #[serde(default)]
    touch_view: Option<(CamMode, TouchView)>,
    #[serde(skip)]
    recenter: bool,
    #[serde(skip)]
    drag: Option<f32>,
    #[serde(skip)]
    pub click: bool,
    #[serde(skip)]
    ui_drag: bool,
    #[serde(skip)]
    left: bool,
    #[serde(skip)]
    right: bool,
    #[serde(skip)]
    move_yaw: Option<f32>,
    #[serde(skip)]
    look_grace: f32,
    pub orbit: f32,
    #[serde(skip)]
    pub preview_yaw: Option<f32>,
    /// Orbit azimuth (radians) around the hero; right-drag swings it during play.
    pub yaw: f32,
    /// Elevation above the horizon (radians), clamped so the camera never dives underground.
    pub pitch: f32,
    pub mode: CamMode,
}

impl Default for CamRig {
    fn default() -> Self {
        Self {
            dist: 18.,
            target: 18.,
            last_free: CamMode::Follow,
            touch_view: None,
            recenter: false,
            drag: None,
            click: false,
            ui_drag: false,
            left: false,
            right: false,
            move_yaw: None,
            look_grace: 0.,
            orbit: 0.6,
            preview_yaw: None,
            yaw: 0.0,
            pitch: CHASE_PITCH,
            mode: CamMode::Follow,
        }
    }
}

/// Where a battleground's runs start.
pub(super) fn arena(map: &data::MapDef) -> Vec3 {
    wow_to_bevy(map.center)
}

/// The world is the battleground being stood in ([`Selection::stage`]): entering one on another
/// continent worldports, which raises the loading screen until the new ground is in.
pub(super) fn follow_map(
    selection: Res<Selection>,
    current: Option<ResMut<benilla_world::world_map::CurrentMap>>,
) {
    let Some(mut current) = current else {
        return;
    };
    let want = selection.stage_def().map;
    if current.0 != want {
        current.0 = want;
    }
}

/// Light the current 3D stage, even while a different menu row is highlighted.
pub(super) fn daylight(
    sel: Res<Selection>,
    debug: Option<ResMut<benilla_world::dev_state::DebugState>>,
) {
    let Some(mut debug) = debug else { return };
    let minute = super::zones::minute(sel.stage);
    if debug.lighting.follow_server_time || debug.lighting.manual_minute != minute {
        debug.lighting.follow_server_time = false;
        debug.lighting.manual_minute = minute;
    }
}

type CameraSubject = (With<Hero>, Without<WorldCamera>);

/// The ground under the mouse cursor, `None` with the cursor off the window. The locked camera's
/// hero faces it, and the aimed mobility spells (Blink, Charge) go toward it.
#[derive(Resource, Default)]
pub(super) struct AimPoint(pub(super) Option<Vec3>);

/// Cast the cursor onto the terrain: the camera ray meets the plane at the hero's height, then the
/// terrain height there, a few times over, which settles on hills within a frame.
pub(super) fn aim_cursor(
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    cams: Query<(&Camera, &Transform), With<WorldCamera>>,
    hero: Query<&Transform, CameraSubject>,
    world: Ground,
    mut aim: ResMut<AimPoint>,
) {
    let point = (|| {
        let cursor = windows.single().ok()?.cursor_position()?;
        let (cam, tf) = cams.single().ok()?;
        let ray = cam
            .viewport_to_world(&GlobalTransform::from(*tf), cursor)
            .ok()?;
        let mut y = hero.single().ok()?.translation.y;
        let mut at = None;
        for _ in 0..4 {
            if ray.direction.y.abs() < 1e-4 {
                break;
            }
            let t = (y - ray.origin.y) / ray.direction.y;
            if t <= 0.0 {
                break;
            }
            let p = ray.origin + *ray.direction * t;
            at = Some(p);
            match world.terrain_height_under(p) {
                Some(h) if (h - y).abs() > 0.05 => y = h,
                _ => break,
            }
        }
        at
    })();
    if aim.0 != point {
        aim.0 = point;
    }
}

/// Use the same tick's yaw for facing, movement and rendering. A click is a
/// completed tap. A chord, an interrupted drag or an interaction with UI cannot
/// accidentally start a click-to-move destination on release.
impl CamRig {
    fn forward(&self) -> Vec3 {
        Quat::from_rotation_y(self.yaw) * Vec3::NEG_Z
    }
    fn orbit_by(&mut self, delta: Vec2, sensitivity: f32, invert: bool) {
        let rate = ORBIT_RATE * sensitivity;
        self.yaw -= delta.x * rate;
        self.pitch = (self.pitch + delta.y * rate * if invert { -1. } else { 1. })
            .clamp(PITCH_MIN, PITCH_MAX);
    }
    fn zoom(&mut self, notches: f32, dt: f32, min: f32, cap: f32) {
        self.target = (self.target * (-notches * 0.13).exp()).clamp(min, cap);
        self.dist =
            (self.dist + (self.target - self.dist) * (1. - (-12. * dt).exp())).clamp(min, cap);
    }
    fn touch_mode(&mut self, base: CamMode, touch: &super::touch::Gestures) -> CamMode {
        use TouchView::*;
        if !touch.enabled || self.touch_view.is_some_and(|(old, _)| old != base) {
            self.touch_view = None;
        }
        if touch.cycle || touch.recenter {
            let view = if touch.recenter {
                Behind
            } else {
                match self.touch_view {
                    Some((_, Near)) => Standard,
                    Some((_, Standard)) => Far,
                    Some((_, Far)) => Top,
                    _ => Near,
                }
            };
            self.touch_view = Some((base, view));
            self.target = match view {
                Near => 11.,
                Standard => 18.,
                Far | Top => 30.,
                Behind => self.target,
            };
            self.pitch = CHASE_PITCH;
            self.recenter = false;
        }
        match self.touch_view {
            Some((_, Top)) => CamMode::Fixed,
            Some(_) if base == CamMode::Fixed => self.last_free,
            _ => base,
        }
    }
    fn follow(&mut self, heading: f32, dt: f32) {
        let diff = heading - self.yaw;
        let delta = diff.sin().atan2(diff.cos());
        self.yaw += delta * (1. - (-6. * dt).exp());
        if delta.abs() < 0.005 {
            self.recenter = false;
            self.yaw = heading;
        }
    }
    // Latch the axes at the start of a continuous push. Feeding the camera's own
    // rotation back into a held diagonal would turn a straight run into a circle.
    fn movement_yaw(&mut self, smart: bool, moving: bool, heading: Vec3) -> f32 {
        if smart && self.mode == CamMode::Follow && moving && !self.right {
            return *self.move_yaw.get_or_insert(self.yaw);
        }
        self.move_yaw = None;
        if !self.right && (self.left || self.recenter) {
            yaw_toward(heading)
        } else {
            self.yaw
        }
    }

    fn chase(&mut self, smart: bool, looking: bool, heading: f32, moving: bool, dt: f32) {
        if self.mode != CamMode::Follow {
            return;
        }
        if !smart {
            self.look_grace = 0.;
            if self.recenter && moving && !self.left && !self.right {
                self.follow(heading, dt);
            }
            return;
        }
        if looking || self.left || self.right {
            self.look_grace = 0.38;
            return;
        }
        self.look_grace = (self.look_grace - dt).max(0.);
        if self.look_grace > 0. || !moving {
            return;
        }
        let diff = heading - self.yaw;
        let delta = diff.sin().atan2(diff.cos());
        let dt = dt.min(0.05);
        let limit = 2.8 * dt;
        self.yaw += (delta * (1. - (-4.5 * dt).exp())).clamp(-limit, limit);
    }
    fn pointer(&mut self, mouse: &ButtonInput<MouseButton>, over_ui: bool, delta: Vec2) {
        let l = MouseButton::Left;
        let r = MouseButton::Right;
        if mouse.just_pressed(l) || mouse.just_pressed(r) {
            let held = (mouse.pressed(l) && !mouse.just_pressed(l))
                || (mouse.pressed(r) && !mouse.just_pressed(r));
            self.ui_drag = over_ui || (self.ui_drag && held);
        }
        if mouse.just_pressed(l) {
            self.drag = Some(0.);
        }
        if mouse.pressed(r) || mouse.just_pressed(r) || self.ui_drag {
            self.drag = None;
        }
        if let Some(d) = &mut self.drag {
            *d += delta.length();
        }
        self.click =
            mouse.just_released(l) && self.drag.take().is_some_and(|d| d < DRAG_SLOP) && !over_ui;
        self.left = mouse.pressed(l) && !self.ui_drag;
        self.right = mouse.pressed(r) && !self.ui_drag;
    }
}
pub(super) fn reset_camera(
    mut rig: ResMut<CamRig>,
    prefs: Res<SurvivorsSettings>,
    mut h: Query<&mut Transform, With<Hero>>,
) {
    *rig = CamRig {
        dist: prefs.default_camera_dist,
        target: prefs.default_camera_dist,
        mode: prefs.camera_follow_mode,
        ..default()
    };
    if let Ok(mut tf) = h.single_mut() {
        tf.rotation = Quat::IDENTITY;
    }
}
#[allow(clippy::too_many_arguments)]
pub(super) fn camera_input(
    phase: Res<State<Phase>>,
    run: Res<Run>,
    mut rig: ResMut<CamRig>,
    mut prefs: ResMut<SurvivorsSettings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    touch: Res<super::touch::Gestures>,
    hero: Query<&Transform, With<Hero>>,
    ui: Query<&Interaction, With<Button>>,
    mut wheel: MessageReader<MouseWheel>,
    time: Res<Time<Real>>,
) {
    let active = matches!(phase.get(), Phase::Playing | Phase::Portal) && !run.picking_loot();
    let notches: f32 = wheel
        .read()
        .map(|w| match w.unit {
            MouseScrollUnit::Line => w.y,
            MouseScrollUnit::Pixel => w.y * 0.02,
        })
        .sum();
    if !active {
        rig.move_yaw = None;
        rig.drag = None;
        rig.click = false;
        rig.left = false;
        rig.right = false;
        return;
    }
    if keys.just_pressed(super::settings::CAMERA_KEY) {
        rig.touch_view = None;
        prefs.camera_follow_mode = if rig.mode == CamMode::Fixed {
            rig.last_free
        } else {
            rig.last_free = rig.mode;
            CamMode::Fixed
        };
    }
    let mode = rig.touch_mode(prefs.camera_follow_mode, &touch);
    let heading = || {
        hero.single()
            .map_or(0., |h| yaw_toward(h.rotation * Vec3::NEG_Z))
    };
    if rig.mode != mode {
        rig.move_yaw = None;
        let was_fixed = rig.mode == CamMode::Fixed;
        rig.mode = mode;
        rig.recenter = false;
        if mode == CamMode::Fixed {
            rig.yaw = 0.;
        } else if was_fixed {
            rig.yaw = heading();
        }
    }
    if touch.recenter {
        rig.yaw = heading();
    }
    if touch.enabled {
        rig.target *= touch.zoom.powf(prefs.pinch_sensitivity);
        rig.zoom(notches, time.delta_secs().min(0.05), TOUCH_NEAR, TOUCH_FAR);
    } else {
        rig.zoom(notches, time.delta_secs(), ZOOM_MIN, prefs.max_camera_dist);
    }
    if touch.captured {
        rig.left = false;
        rig.right = false;
        rig.drag = None;
        rig.click = touch.chest;
        rig.recenter = false;
        if rig.mode != CamMode::Fixed && !touch.recenter {
            rig.orbit_by(touch.pan, prefs.touch_sensitivity, false);
        }
        return;
    }
    let over_ui = ui.iter().any(|i| *i != Interaction::None);
    rig.pointer(&mouse, over_ui, motion.delta);
    if rig.mode != CamMode::Fixed && (rig.left || rig.right) {
        rig.orbit_by(motion.delta, prefs.mouse_sensitivity, prefs.invert_mouse);
        if rig.right {
            rig.recenter = false;
        } else if !prefs.smart_camera && rig.mode == CamMode::Follow && motion.delta != Vec2::ZERO {
            rig.recenter = true;
        }
    }
    if prefs.smart_camera {
        rig.recenter = false;
    }
}

/// WASD over the terrain within the battleground's leash, and the streaming focus on the hero.
#[allow(clippy::too_many_arguments)]
pub(super) fn drive_hero(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    selection: Res<Selection>,
    mut rig: ResMut<CamRig>,
    aim: Res<AimPoint>,
    touch: Res<super::touch::Gestures>,
    prefs: Res<SurvivorsSettings>,
    mut destination: Local<Option<Vec3>>,
    world: Ground,
    auto: Option<Res<super::auto::Auto>>,
    loading: Res<crate::loading_screen::LoadingScreen>,
    mut player: ResMut<crate::player::Player>,
    mut hero: Query<(&mut Transform, &mut MovementState, &mut Hero)>,
) {
    let focus = match hero.single_mut() {
        Ok((mut tf, mut mv, mut hm)) => {
            let dt = time.delta_secs();
            let mut dir = Vec3::ZERO;
            let mut throttle = 1.;
            let playing = matches!(phase.get(), Phase::Playing | Phase::Portal)
                && run.dead_t.is_none()
                && !run.opening_chest()
                && !loading.covering();
            let held_heading = tf.rotation * Vec3::NEG_Z;
            let orbit = rig.mode != CamMode::Fixed;
            if let Some(auto) = auto
                .as_deref()
                .filter(|a| !a.manual() && *phase.get() == Phase::Playing && playing)
            {
                dir = super::auto::steer(auto);
            } else if playing {
                if keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
                    dir.z -= 1.0;
                }
                if keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) {
                    dir.z += 1.0;
                }
                if keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
                    dir.x -= 1.0;
                }
                if keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
                    dir.x += 1.0;
                }
                if rig.left && rig.right {
                    dir.z = -1.;
                }
                if touch.axis != Vec2::ZERO {
                    dir = Vec3::new(touch.axis.x, 0., touch.axis.y);
                    throttle = touch.axis.length();
                }
                if orbit {
                    let yaw = rig.movement_yaw(prefs.smart_camera, dir != Vec3::ZERO, held_heading);
                    dir = Quat::from_rotation_y(yaw) * dir;
                }
            }
            let autopilot = auto.as_deref().is_some_and(|a| !a.manual());
            if !playing
                || rig.right
                || rig.left
                || touch.captured
                || !prefs.click_to_move
                || dir != Vec3::ZERO
                || autopilot
                || run.dead_t.is_some()
            {
                *destination = None;
            } else {
                if rig.click {
                    *destination = aim.0;
                }
                if let Some(target) = *destination {
                    let delta = flat(target - tf.translation);
                    if delta.length()
                        <= 0.4f32
                            .max(run.stats().speed * run.haste_mult() * run.ride.multiplier() * dt)
                    {
                        *destination = None;
                    } else {
                        dir = delta;
                    }
                }
            }
            let mut pos = tf.translation;
            let face = if autopilot || !playing {
                None
            } else if rig.right {
                Some(rig.forward())
            } else if rig.left || (orbit && rig.recenter && destination.is_none()) {
                Some(held_heading)
            } else if !orbit {
                aim.0
                    .map(|a| flat(a - pos))
                    .filter(|d| d.length() > 0.5)
                    .map(|d| d.normalize())
            } else {
                None
            };
            if let Some(look) = face {
                let target = Quat::from_rotation_y(yaw_toward(look));
                tf.rotation = if rig.right {
                    target
                } else {
                    tf.rotation.slerp(target, (dt * 20.).min(1.))
                };
            }
            if dir != Vec3::ZERO && dt > 0.0 {
                let dir = dir.normalize();
                let speed = run.stats().speed * run.haste_mult() * run.ride.multiplier() * throttle;
                pos += dir * speed * dt;
                mv.speed = speed;
                mv.flags = match face {
                    Some(look) => gait(look, dir),
                    None => {
                        let target = Quat::from_rotation_y(yaw_toward(dir));
                        tf.rotation = tf.rotation.slerp(target, (dt * 20.0).min(1.0));
                        move_flags::FORWARD
                    }
                };
            } else if mv.speed != 0.0 || mv.flags != 0 {
                mv.speed = 0.0;
                mv.flags = 0;
            }
            let map = selection.stage_def();
            let center = arena(map);
            let off = flat(pos - center);
            if off.length() > map.leash * 2.0 {
                // Just entered another battleground: start at its centre.
                pos = center;
            } else if off.length() > map.leash {
                let held = center + off.normalize() * map.leash;
                pos.x = held.x;
                pos.z = held.z;
            }
            let ground = world.terrain_height_under(pos).unwrap_or(pos.y);

            // Space hops: lift off the terrain, then gravity brings the hero back down.
            if playing && keys.just_pressed(KeyCode::Space) && hm.vy == 0.0 && hm.air == 0.0 {
                hm.vy = JUMP_SPEED;
            }
            if playing && (hm.vy != 0.0 || hm.air > 0.0) {
                hm.vy -= GRAVITY * dt;
                hm.air += hm.vy * dt;
                if hm.air <= 0.0 {
                    hm.air = 0.0;
                    hm.vy = 0.0;
                }
            } else {
                hm.air = 0.0;
                hm.vy = 0.0;
            }
            pos.y = ground + hm.air;
            // Feed the animation driver: `vertical_speed`'s sign and the `FALLING` flag are what
            // select the Jump (37/38) / Fall (40) animation (`creature_anim::select`).
            mv.vertical_speed = hm.vy;
            if hm.vy != 0.0 {
                mv.flags |= move_flags::FALLING;
            }
            if tf.translation != pos {
                tf.translation = pos;
            }
            pos
        }
        Err(_) => {
            let mut p = arena(selection.stage_def());
            if let Some(h) = world.terrain_height_under(p) {
                p.y = h;
            }
            p
        }
    };
    // The terrain streams and the loading screen waits on the ground under this.
    player.active = true;
    player.detached = false;
    player.settling = false;
    player.world_stale = false;
    player.pos = focus;
}

/// Let go of the mouse buttons when the page loses focus or the pointer leaves it. A release that
/// lands elsewhere (alt-tab mid-drag, a browser or OS popup) never reaches the game, so the button
/// would read as held and the unlocked camera would swing with every move until both buttons were
/// clicked again. Survivors only: the engine's mouse-look keeps its buttons across a deactivate,
/// as 1.12.1 does.
pub(super) fn drop_stray_buttons(
    mut focus: MessageReader<bevy::window::WindowFocused>,
    mut left: MessageReader<bevy::window::CursorLeft>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    rig: Option<ResMut<CamRig>>,
) {
    let lost = focus.read().any(|f| !f.focused);
    if lost | (left.read().count() > 0) {
        mouse.release_all();
        if let Some(mut rig) = rig {
            rig.drag = None;
            rig.left = false;
            rig.right = false;
        }
    }
}

/// Lift the entire sight line over intervening slopes, not just the camera's
/// endpoint. Sampling from the pivot also works on the first streamed-in frame.
fn lifted(look: Vec3, mut eye: Vec3, mut height: impl FnMut(Vec3) -> Option<f32>) -> Vec3 {
    let n = (flat(eye - look).length() / 1.25).ceil().clamp(1., 80.) as usize;
    let ray = eye - look;
    for i in 1..=n {
        let f = i as f32 / n as f32;
        if let Some(h) = height(look + ray * f) {
            eye.y = eye.y.max(look.y + (h + 0.55 - look.y) / f);
        }
    }
    eye
}
pub(super) fn place_camera(
    time: Res<Time<Real>>,
    phase: Res<State<Phase>>,
    mut rig: ResMut<CamRig>,
    player: Res<crate::player::Player>,
    run: Res<Run>,
    prefs: Res<super::settings::SurvivorsSettings>,
    touch: Res<super::touch::Gestures>,
    world: Ground,
    hero: Query<(&Transform, &MovementState), CameraSubject>,
    mut cams: Query<&mut Transform, With<WorldCamera>>,
) {
    let focus = hero.single().map_or(player.pos, |(t, _)| t.translation);
    let (eye, look) = if *phase.get() == Phase::Menu {
        if let Some(yaw) = rig.preview_yaw {
            rig.orbit = yaw;
        } else {
            rig.orbit += time.delta_secs() * 0.2;
        }
        let d = 7.0;
        (
            focus + Vec3::new(rig.orbit.sin() * d, 2.4, rig.orbit.cos() * d),
            focus + Vec3::Y * 1.1,
        )
    } else {
        if matches!(phase.get(), Phase::Playing | Phase::Portal) && !run.opening_chest() {
            if let Ok((h, m)) = hero.single() {
                rig.chase(
                    prefs.smart_camera,
                    touch.looking(),
                    yaw_toward(h.rotation * Vec3::NEG_Z),
                    m.speed > 0.1,
                    time.delta_secs(),
                );
            }
        }
        let top = rig.mode == CamMode::Fixed;
        let (sy, cy) = rig.yaw.sin_cos();
        let (sp, cp) = if top { (1., 0.) } else { rig.pitch.sin_cos() };
        let shoulder = if top {
            0.
        } else {
            (1. - (rig.dist - 3.) / 6.).clamp(0., 1.) * 0.48
        };
        let look = focus + Vec3::Y * (1.4 + run.ride.lift()) + Vec3::new(cy, 0., -sy) * shoulder;
        let eye = look + Vec3::new(cp * sy, sp, cp * cy) * rig.dist;
        (lifted(look, eye, |p| world.terrain_height_under(p)), look)
    };
    let up = if rig.mode == CamMode::Fixed && *phase.get() != Phase::Menu {
        Vec3::NEG_Z
    } else {
        Vec3::Y
    };
    let mut placed = Transform::from_translation(eye).looking_at(look, up);
    if *phase.get() == Phase::Playing && prefs.hit_shake && !run.training_panel {
        let (when, amount) = run.events.shake;
        let t = run.elapsed - when;
        if (0.0..0.14).contains(&t) {
            let impulse = amount * (1. - t / 0.14).powi(2);
            placed.translation +=
                placed.rotation * Vec3::new((t * 108.).sin(), (t * 139.).cos(), 0.) * impulse;
        }
    }
    for mut cam in &mut cams {
        *cam = placed;
    }
}

/// Damage the hero takes from one blow, after immunity, armour and the shield; returns what got
/// through.
pub(super) fn hurt_hero(run: &mut Run, source: Entity, raw: f32) -> f32 {
    if run.finale.is_some() || run.immune_t > 0.0 || run.dead_t.is_some() {
        return 0.0;
    }
    if raw > 0. {
        run.ride.interrupt(run.elapsed);
    }
    let stats = run.stats();
    let (mut dmg, excess) = stats.combat.mitigate(
        raw,
        super::talents::modify_damage_taken(run, raw),
        stats.armor,
    );
    // Temporary Fade/Vanish protects against contact and telegraphed damage alike.
    if run.mobile.vanish_t > 0. {
        dmg *= 0.30;
    }
    let reflect = raw * stats.combat.reflect + excess;
    if reflect > 0. {
        run.retaliations.push((source, reflect));
    }
    if excess > 0. {
        let last = if run.counter.1 > run.elapsed {
            run.counter.0
        } else {
            0.
        };
        run.counter = (last.max(excess), run.elapsed + 4.);
    }
    let ward = run.shield_t > 0. && run.shield > 0.;
    if run.shield_t > 0.0 && run.shield > 0.0 {
        let absorbed = dmg.min(run.shield);
        run.shield -= absorbed;
        dmg -= absorbed;
    }
    run.hp -= dmg;
    super::talents::on_wound(run, dmg, ward && run.shield <= 0.);
    super::talents::rescue(run);
    dmg
}

/// The clock, regeneration, the timed buffs and their visuals, death and victory.
pub(super) fn hero_vitals(
    time: Res<Time>,
    mut run: ResMut<Run>,
    mut next: ResMut<NextState<Phase>>,
    mut hero: Query<(Entity, &Guid, &mut ObjectStore, &mut Marks), With<Hero>>,
    mut fields: MessageWriter<FieldChanged>,
    fx: Fx,
) {
    let dt = time.delta_secs();
    let stats = run.stats();
    let Ok((entity, guid, mut store, mut marks)) = hero.single_mut() else {
        return;
    };
    if let Some(t) = run.dead_t.as_mut() {
        *t += dt;
        if *t > 3.0 {
            next.set(Phase::GameOver);
        }
        return;
    }
    run.elapsed += dt;
    let r = &mut *run;
    for t in [&mut r.shield_t, &mut r.immune_t, &mut r.thorns_t] {
        *t = (*t - dt).max(0.0);
    }
    super::talents::ward(r, stats.max_hp);
    let mut heal = stats.regen * dt;
    if run.heal_t > 0.0 {
        heal += run.heal_rate * dt.min(run.heal_t);
        run.heal_t = (run.heal_t - dt).max(0.0);
    }
    run.heals.retain_mut(|(_, rate, left)| {
        heal += *rate * dt.min(*left);
        *left -= dt;
        *left > 0.
    });
    run.hp = (run.hp + heal).min(stats.max_hp);

    // The buffs show as their own state kits: the shield bubble, the immunity glow, the orbs.
    let mut shown: Vec<u32> = Vec::new();
    if run.mobile.vanish_t > 0. {
        shown.push(if run.class.id == 4 { 1856 } else { 586 });
    }
    if run.shield_t > 0.0 && run.shield > 0.0 {
        shown.push(17);
    }
    if run.immune_t > 0.0 {
        shown.push(642);
    }
    if run.thorns_t > 0.0 {
        shown.push(run.thorns_spell);
    }
    if run.heal_t > 0.0 {
        shown.push(774);
    }
    for &(spell, _, _) in &run.heals {
        if !shown.contains(&spell) {
            shown.push(spell);
        }
    }
    for owned in &run.abilities {
        if owned.def.key == "lightning_shield" || owned.def.kind == data::Kind::Aura {
            shown.push(owned.def.spell);
        }
    }
    run.bonuses.talents.auras(&mut shown);
    if !fx.auras() {
        shown.clear();
    }
    marks.set(&shown);
    marks.flush(entity, guid.0, &mut store, &mut fields);

    if run.hp <= 0.0 {
        run.hp = 0.0;
        run.dead_t = Some(0.0);
        units::kill_unit(&mut store);
        marks.clear();
        marks.flush(entity, guid.0, &mut store, &mut fields);
    }
}

/// The movement flags for running `dir` while facing `look`: forward, backpedal or strafe, by
/// which quarter the run falls in, so the walk, backpedal and strafe animations play.
fn gait(look: Vec3, dir: Vec3) -> u32 {
    let ahead = look.dot(dir);
    // Positive when `dir` is to the hero's left: WoW faces −Z with +X on the right.
    let left = look.cross(dir).y;
    let quarter = std::f32::consts::FRAC_1_SQRT_2;
    if ahead >= quarter {
        move_flags::FORWARD
    } else if ahead <= -quarter {
        move_flags::BACKWARD
    } else if left > 0.0 {
        move_flags::STRAFE_LEFT
    } else {
        move_flags::STRAFE_RIGHT
    }
}

/// The ground-plane distance, independent of camera elevation and jumps.
pub(super) fn reach(hero: Vec3, other: Vec3) -> f32 {
    flat(other - hero).length()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::window::{CursorLeft, WindowFocused};

    #[test]
    fn smart_camera_follows_a_steady_diagonal_without_steering_it_and_yields_to_look() {
        for hz in [30., 60., 120.] {
            let mut rig = CamRig::default();
            let dt = 1. / hz;
            let mut dir = Vec3::NEG_Z;
            for _ in 0..(2. * hz) as usize {
                let basis = rig.movement_yaw(true, true, dir);
                dir = Quat::from_rotation_y(basis) * Vec3::new(1., 0., -1.).normalize();
                assert!((yaw_toward(dir) + std::f32::consts::FRAC_PI_4).abs() < 0.001);
                rig.chase(true, false, yaw_toward(dir), true, dt);
            }
            assert!((rig.yaw - yaw_toward(dir)).abs() < 0.001);
            rig.orbit_by(Vec2::new(150., 0.), 1., false);
            let manual = rig.yaw;
            rig.chase(true, true, 0., true, dt);
            for _ in 0..(0.3 * hz) as usize {
                rig.chase(true, false, 0., true, dt);
            }
            assert_eq!(rig.yaw, manual);
            for _ in 0..(0.3 * hz) as usize {
                let before = rig.yaw;
                rig.chase(true, false, 0., true, dt);
                assert!((rig.yaw - before).abs() <= 2.81 * dt);
            }
            assert!(rig.yaw > manual && rig.yaw < 0.);
            rig.movement_yaw(true, false, dir);
            assert_eq!(rig.movement_yaw(true, true, dir), rig.yaw);
        }
    }

    #[test]
    fn smart_camera_uses_shortest_arc_and_respects_manual_modes_and_idle() {
        let mut rig = CamRig {
            yaw: 3.1,
            ..default()
        };
        rig.chase(true, false, -3.1, true, 0.04);
        assert!(rig.yaw > 3.1);
        let before = rig.yaw;
        rig.chase(true, false, 1., false, 0.04);
        rig.chase(false, false, 1., true, 0.04);
        for mode in [CamMode::Fixed, CamMode::Orbit] {
            rig.mode = mode;
            rig.chase(true, false, 1., true, 0.04);
        }
        assert_eq!(before, rig.yaw);
    }

    #[test]
    fn classic_orbit_preserves_heading_until_right_drag_and_ignores_gui_drags() {
        let prefs = SurvivorsSettings::default();
        let mut rig = CamRig::default();
        assert_eq!(rig.mode, CamMode::Follow);
        assert!((rig.pitch.to_degrees() - 30.).abs() < 0.01);
        assert_eq!(rig.dist, 18.);
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Left);
        rig.pointer(&mouse, false, Vec2::ZERO);
        mouse.clear();
        let delta = Vec2::new(93., 71.);
        rig.pointer(&mouse, false, delta);
        rig.orbit_by(delta, prefs.mouse_sensitivity, prefs.invert_mouse);
        assert!(rig.left && !rig.right);
        let offset = rig.yaw.abs();
        rig.follow(0., 1. / 60.);
        assert!(rig.yaw.abs() > 0. && rig.yaw.abs() < offset);
        mouse.release(MouseButton::Left);
        rig.pointer(&mouse, false, Vec2::ZERO);
        assert!(!rig.click);
        mouse.clear();
        mouse.press(MouseButton::Left);
        rig.pointer(&mouse, true, delta);
        assert!(!rig.left);
        mouse.release(MouseButton::Left);
        mouse.clear();
        mouse.press(MouseButton::Right);
        mouse.press(MouseButton::Left);
        rig.pointer(&mouse, false, Vec2::ZERO);
        assert!(rig.left && rig.right);
        mouse.clear();
        mouse.release(MouseButton::Left);
        rig.pointer(&mouse, false, Vec2::ZERO);
        assert!(!rig.click);
        assert!((yaw_toward(rig.forward()) - rig.yaw).abs() < 0.001);
    }

    #[test]
    fn click_to_move_requires_a_clean_tap_even_at_low_frame_rates() {
        let mut rig = CamRig::default();
        for (distance, ui, expect) in [(9., false, false), (0., true, false), (0., false, true)] {
            let mut mouse = ButtonInput::default();
            mouse.press(MouseButton::Left);
            rig.pointer(&mouse, false, Vec2::X * distance);
            mouse.clear();
            mouse.release(MouseButton::Left);
            rig.pointer(&mouse, ui, Vec2::ZERO);
            assert_eq!(rig.click, expect);
        }
    }

    #[test]
    fn starting_distance_applies_on_new_runs_and_legacy_cameras_keep_their_zoom() {
        let mut world = World::new();
        world.init_resource::<CamRig>();
        world.insert_resource(SurvivorsSettings {
            default_camera_dist: 25.,
            ..default()
        });
        world.run_system_once(reset_camera).unwrap();
        let rig = world.resource::<CamRig>();
        assert_eq!((rig.dist, rig.target), (25., 25.));
        let mut saved = serde_json::to_value(rig).unwrap();
        saved.as_object_mut().unwrap().remove("touch_view");
        saved["target"] = 41.into();
        let old: CamRig = serde_json::from_value(saved).unwrap();
        assert_eq!((old.dist, old.target, old.touch_view), (25., 41., None));
    }

    #[test]
    fn smooth_zoom_limits_and_an_intervening_ridge_are_respected() {
        let mut rig = CamRig::default();
        rig.zoom(50., 1. / 60., ZOOM_MIN, 50.);
        assert_eq!(rig.target, 3.);
        assert!(rig.dist > 3. && rig.dist < 18.);
        rig.zoom(-80., 0.5, ZOOM_MIN, 50.);
        assert_eq!(rig.target, 50.);
        assert!(rig.dist > 49. && rig.dist <= 50.);
        rig.zoom(0., 0., ZOOM_MIN, 15.);
        assert_eq!(rig.dist, 15.);
        let look = Vec3::new(0., 1.4, 0.);
        let eye = Vec3::new(0., 5., 20.);
        assert_eq!(lifted(look, eye, |_| None), eye);
        let raised = lifted(look, eye, |p| {
            Some(if (p.z - 10.).abs() < 0.5 { 9. } else { 0. })
        });
        assert!(look.lerp(raised, 0.5).y >= 9.54);
        assert_eq!(flat(raised), flat(eye));
    }

    fn held_left() -> World {
        let mut world = World::new();
        world.init_resource::<Messages<WindowFocused>>();
        world.init_resource::<Messages<CursorLeft>>();
        let mut mouse = ButtonInput::<MouseButton>::default();
        mouse.press(MouseButton::Left);
        world.insert_resource(mouse);
        world
    }

    fn left_held(world: &World) -> bool {
        world
            .resource::<ButtonInput<MouseButton>>()
            .pressed(MouseButton::Left)
    }

    #[test]
    fn a_held_button_is_dropped_when_the_page_loses_focus() {
        let mut world = held_left();
        world.run_system_once(drop_stray_buttons).unwrap();
        assert!(left_held(&world), "nothing happened: the drag goes on");
        world.write_message(WindowFocused {
            window: Entity::PLACEHOLDER,
            focused: true,
        });
        world.run_system_once(drop_stray_buttons).unwrap();
        assert!(left_held(&world), "gaining focus is no release");
        world.write_message(WindowFocused {
            window: Entity::PLACEHOLDER,
            focused: false,
        });
        world.run_system_once(drop_stray_buttons).unwrap();
        assert!(!left_held(&world));
    }

    #[test]
    fn a_held_button_is_dropped_when_the_pointer_leaves_the_page() {
        let mut world = held_left();
        world.write_message(CursorLeft {
            window: Entity::PLACEHOLDER,
        });
        world.run_system_once(drop_stray_buttons).unwrap();
        assert!(!left_held(&world));
    }
}

/// Fade just the enemies between the camera and the player. Use each submesh's
/// own blend twin, preserving the original appearance and corpse transitions.
fn blocks_view(eye: Vec3, hero: Vec3, pos: Vec3, radius: f32, big: bool) -> bool {
    let path = flat(eye - hero);
    let d = path.length();
    if d < 0.25 {
        return false;
    }
    let offset = flat(pos - hero);
    let along = offset.dot(path / d);
    if along < 0.15 || along > d + radius {
        return false;
    }
    let dx = offset - path * (along / d);
    let y = hero.y + 1. + (eye.y - hero.y - 1.) * (along / d);
    dx.length() < 1.4 + radius && pos.y + if big { 6.8 } else { 3.7 } > y - 0.45 && pos.y < y + 1.5
}

#[allow(clippy::type_complexity)]
pub(super) fn clear_sight(
    mut commands: Commands,
    time: Res<Time>,
    camera: Query<&Transform, With<WorldCamera>>,
    hero: Query<&Transform, With<Hero>>,
    mobs: Query<
        (Entity, &Transform, &super::enemies::Enemy),
        Without<benilla_world::model_fade::DespawnFade>,
    >,
    children: Query<&Children>,
    parts: Query<
        Option<&benilla_world::model_fade::RenderFade>,
        (
            With<benilla_world::model_fade::FadeMaterials>,
            Without<benilla_world::model_fade::PendingAppearFade>,
        ),
    >,
    mut previous: Local<bevy::ecs::entity::EntityHashSet>,
) {
    use benilla_world::model_fade::{FadeCurve, RenderFade};
    let (Ok(camera), Ok(hero)) = (camera.single(), hero.single()) else {
        return;
    };
    let now = time.elapsed_secs();
    let mut obscured = bevy::ecs::entity::EntityHashSet::default();
    for (who, tf, e) in &mobs {
        let block = !e.orb()
            && blocks_view(
                camera.translation,
                hero.translation,
                tf.translation,
                e.radius,
                e.boss || e.def.big,
            );
        if block {
            obscured.insert(who);
        } else if !previous.contains(&who) {
            continue;
        }
        let target = if !block {
            1.
        } else if e.boss {
            0.29
        } else {
            0.075
        };
        for child in children.iter_descendants(who) {
            let Ok(current) = parts.get(child) else {
                continue;
            };
            if current.is_some_and(|f| f.curve == FadeCurve::Smoothstep || f.to == target) {
                continue;
            }
            let alpha = current.map_or(1., |f| {
                f.alpha_at((now - f.started) / f.duration.max(0.001))
            });
            commands.entity(child).try_insert(RenderFade {
                started: now,
                duration: 0.13,
                from: alpha,
                to: target,
                curve: FadeCurve::Cubic,
            });
        }
    }
    *previous = obscured;
}
