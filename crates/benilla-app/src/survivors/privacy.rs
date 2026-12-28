//! A black, input-blocking layer above the loading screen and every menu. Keep
//! the actual Phase intact so restoring never rerolls a hand or restarts a run.
use super::{
    menu::Options,
    settings::{self, SurvivorsSettings, UiFocus},
};
use crate::sound::SoundConfig;
use benilla_world::schedule::WorldStage;
use bevy::{
    input::{
        keyboard::KeyboardInput,
        mouse::{AccumulatedMouseMotion, MouseWheel},
        InputSystems,
    },
    prelude::*,
    ui::{FocusPolicy, UiSystems},
    window::Ime,
};

#[derive(Component)]
struct Curtain;
#[derive(Resource, Default)]
pub(super) struct Shield {
    hidden: bool,
    previous_mute: Option<bool>,
    previous_pause: Option<bool>,
    consume: bool,
}
pub(super) fn visible(s: Option<Res<Shield>>) -> bool {
    s.is_none_or(|s| !s.hidden)
}
pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Shield>()
        .add_systems(Startup, curtain)
        .add_systems(
            PreUpdate,
            toggle.after(InputSystems).before(UiSystems::Focus),
        )
        .add_systems(
            PreUpdate,
            swallow
                .after(UiSystems::Focus)
                .before(crate::glue::glue_clicks),
        )
        .add_systems(Update, freeze.before(WorldStage::Input));
}
fn curtain(mut cmd: Commands) {
    cmd.spawn((
        Curtain,
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            width: percent(100.),
            height: percent(100.),
            left: px(0),
            top: px(0),
            ..default()
        },
        BackgroundColor(Color::BLACK),
        FocusPolicy::Block,
        GlobalZIndex(i32::MAX - 1),
        Interaction::default(),
    ));
}

#[allow(clippy::too_many_arguments)]
fn toggle(
    mut state: ResMut<Shield>,
    prefs: Res<SurvivorsSettings>,
    focus: Res<UiFocus>,
    options: Res<Options>,
    mut input: MessageReader<KeyboardInput>,
    mut overlay: Query<&mut Node, With<Curtain>>,
    config: Option<ResMut<SoundConfig>>,
) {
    let key = settings::privacy_key(&prefs.key_privacy).unwrap_or(KeyCode::F9);
    let pressed = input
        .read()
        .any(|e| e.key_code == key && e.state.is_pressed() && !e.repeat);
    state.consume = state.hidden;
    // Allow entering a name containing the bound letter. Function keys keep working.
    if !pressed
        || (!state.hidden
            && (options.rebinding() || (focus.typing && prefs.key_privacy.len() == 1)))
    {
        return;
    }
    state.hidden = !state.hidden;
    state.consume = true;
    for mut node in &mut overlay {
        node.display = if state.hidden {
            Display::Flex
        } else {
            Display::None
        };
    }
    if let Some(mut cfg) = config {
        if state.hidden {
            state.previous_mute = Some(cfg.muted);
            cfg.muted = true;
        } else if let Some(prior) = state.previous_mute.take() {
            cfg.muted = prior;
        }
    }
}

// Run after any pending OnEnter has established whether that phase itself
// requires a pause. Card animations also have a real-time clock, gated separately.
fn freeze(mut state: ResMut<Shield>, mut time: ResMut<Time<Virtual>>) {
    if state.hidden {
        if state.previous_pause.is_none() {
            state.previous_pause = Some(time.is_paused());
        }
        if !time.is_paused() {
            time.pause();
        }
    } else if let Some(was_paused) = state.previous_pause.take() {
        if !was_paused {
            time.unpause();
        }
    }
}

// Suppress both edges of the toggle and discard input while the curtain is up.
// A release under the curtain must not hit a choice on the way back.
#[allow(clippy::too_many_arguments)]
fn swallow(
    state: Res<Shield>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut keyboard: ResMut<Messages<KeyboardInput>>,
    mut ime: ResMut<Messages<Ime>>,
    mut wheel: ResMut<Messages<MouseWheel>>,
    mut delta: ResMut<AccumulatedMouseMotion>,
    mut ui: Query<&mut Interaction>,
) {
    if !state.consume {
        return;
    }
    keys.reset_all();
    mouse.reset_all();
    keyboard.clear();
    ime.clear();
    wheel.clear();
    delta.delta = Vec2::ZERO;
    for mut press in &mut ui {
        if *press != Interaction::None {
            *press = Interaction::None;
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use bevy::input::{
        keyboard::{Key, NativeKey},
        ButtonState,
    };

    pub(in crate::survivors) fn app() -> App {
        let mut a = App::new();
        a.init_resource::<SurvivorsSettings>()
            .init_resource::<UiFocus>()
            .init_resource::<Options>()
            .init_resource::<SoundConfig>()
            .init_resource::<Time<Virtual>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<AccumulatedMouseMotion>()
            .add_message::<KeyboardInput>()
            .add_message::<Ime>()
            .add_message::<MouseWheel>()
            .add_plugins(plugin);
        a.update();
        a
    }
    pub(in crate::survivors) fn press(a: &mut App, key_code: KeyCode, repeat: bool) {
        a.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key: Key::Unidentified(NativeKey::Unidentified),
            state: ButtonState::Pressed,
            text: None,
            repeat,
            window: Entity::PLACEHOLDER,
        });
        a.update();
    }
    fn check(a: &mut App, hidden: bool, paused: bool, muted: bool) {
        let w = a.world_mut();
        assert_eq!(w.resource::<Shield>().hidden, hidden);
        assert_eq!(w.resource::<Time<Virtual>>().is_paused(), paused);
        assert_eq!(w.resource::<SoundConfig>().muted, muted);
        let curtain = w
            .query_filtered::<&Node, With<Curtain>>()
            .single(w)
            .unwrap();
        assert_eq!(curtain.display == Display::Flex, hidden);
    }

    #[test]
    fn privacy_blocks_clicks_ignores_repeat_and_preserves_prior_pause_and_mute() {
        let mut a = app();
        for (paused, muted) in [(false, false), (false, true), (true, false), (true, true)] {
            if paused {
                a.world_mut().resource_mut::<Time<Virtual>>().pause();
            }
            a.world_mut().resource_mut::<SoundConfig>().muted = muted;
            press(&mut a, KeyCode::F9, false);
            check(&mut a, true, true, true);
            let id = a.world_mut().spawn(Interaction::Pressed).id();
            a.world_mut()
                .resource_mut::<ButtonInput<MouseButton>>()
                .press(MouseButton::Left);
            a.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::Escape);
            press(&mut a, KeyCode::F9, true);
            check(&mut a, true, true, true);
            assert_eq!(a.world().get::<Interaction>(id), Some(&Interaction::None));
            assert!(!a
                .world()
                .resource::<ButtonInput<MouseButton>>()
                .pressed(MouseButton::Left));
            assert!(!a
                .world()
                .resource::<ButtonInput<KeyCode>>()
                .just_pressed(KeyCode::Escape));
            press(&mut a, KeyCode::F9, false);
            check(&mut a, false, paused, muted);
        }
    }
    #[test]
    fn rebind_disables_old_key_and_does_not_intercept_name_entry() {
        let mut a = app();
        a.world_mut()
            .resource_mut::<SurvivorsSettings>()
            .key_privacy = "B".into();
        press(&mut a, KeyCode::F9, false);
        check(&mut a, false, false, false);
        a.world_mut().resource_mut::<UiFocus>().typing = true;
        press(&mut a, KeyCode::KeyB, false);
        check(&mut a, false, false, false);
        a.world_mut().resource_mut::<UiFocus>().typing = false;
        press(&mut a, KeyCode::KeyB, false);
        check(&mut a, true, true, true);
        press(&mut a, KeyCode::KeyB, false);
        check(&mut a, false, false, false);
    }
}
