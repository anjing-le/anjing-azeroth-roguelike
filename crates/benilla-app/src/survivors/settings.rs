//! Survivors preferences. The browser uses the same virtual paths in localStorage.
use crate::local_state;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub(super) const TOUCH_NEAR: f32 = 4.;
pub(super) const TOUCH_FAR: f32 = 55.;

const FILE: &str = "survivors-settings.json";

/// The active overlay owns Enter/Escape and game keyboard input while typing or rebinding.
#[derive(Resource, Default)]
pub(super) struct UiFocus {
    pub modal: bool,
    pub planning: bool,
    pub shopping: bool,
    pub typing: bool,
}
impl UiFocus {
    pub(super) fn armory_popup(&self) -> bool {
        self.planning || self.shopping
    }
}

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum TouchMode {
    #[default]
    Auto,
    On,
    Off,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum MobilePerf {
    PowerSaver,
    Balanced,
    High,
}

impl MobilePerf {
    fn from_enabled(enabled: bool) -> Self {
        if enabled {
            Self::Balanced
        } else {
            Self::High
        }
    }

    // v0.2 wrote a boolean. Retain the old opt-in caps and any explicit opt-out.
    fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Value {
            Level(MobilePerf),
            Legacy(bool),
        }
        Ok(match Value::deserialize(d)? {
            Value::Level(level) => level,
            Value::Legacy(enabled) => Self::from_enabled(enabled),
        })
    }
}

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum StickMode {
    #[default]
    Fixed,
    Floating,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct TouchLayout {
    pub mode: StickMode,
    /// Fractions of available travel toward each edge. Positive Y is up.
    pub offset_x: f32,
    pub offset_y: f32,
    pub scale: f32,
    pub opacity: f32,
}

impl Default for TouchLayout {
    fn default() -> Self {
        Self {
            mode: StickMode::Fixed,
            offset_x: 0.,
            offset_y: 0.,
            scale: 1.,
            opacity: 0.28,
        }
    }
}

impl TouchLayout {
    fn normalize(&mut self) {
        self.offset_x = self.offset_x.clamp(-1., 1.);
        self.offset_y = self.offset_y.clamp(-1., 1.);
        self.scale = self.scale.clamp(0.75, 1.35);
        self.opacity = self.opacity.clamp(0.10, 0.80);
    }
}

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum CameraMode {
    Fixed,
    Orbit,
    #[default]
    Follow,
}

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum TextMode {
    #[default]
    Rising,
    Left,
    Right,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum NumberMode {
    Compact,
    Standard,
    Off,
}
impl Default for NumberMode {
    fn default() -> Self {
        if super::touch::mobile_default() {
            Self::Compact
        } else {
            Self::Standard
        }
    }
}
impl NumberMode {
    fn read<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Value {
            Mode(NumberMode),
            Legacy(bool),
        }
        Ok(match Value::deserialize(d)? {
            Value::Mode(m) => m,
            Value::Legacy(true) => Self::default(),
            Value::Legacy(false) => Self::Off,
        })
    }
}

#[derive(Resource, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct SurvivorsSettings {
    pub touch_controls: TouchMode,
    pub touch_layout: TouchLayout,
    #[serde(deserialize_with = "MobilePerf::read")]
    pub mobile_perf: MobilePerf,
    pub click_to_open_chest: bool,
    pub bank_level_ups: bool,
    pub max_camera_dist: f32,
    pub default_camera_dist: f32,
    pub touch_sensitivity: f32,
    pub pinch_sensitivity: f32,
    pub click_to_move: bool,
    pub camera_follow_mode: CameraMode,
    #[serde(default = "super::touch::mobile_default")]
    pub smart_camera: bool,
    pub mouse_sensitivity: f32,
    pub invert_mouse: bool,
    pub pin_dps_meter: bool,
    pub show_hero_foot_bar: bool,
    pub auto_pause_unfocus: bool,
    #[serde(default = "super::touch::mobile_default")]
    pub dps_collapsed: bool,
    pub hud_scale: f32,
    pub show_timer: bool,
    pub detailed_tooltips: bool,
    #[serde(deserialize_with = "NumberMode::read")]
    pub floating_combat_text: NumberMode,
    pub combat_text_mode: TextMode,
    pub show_auras: bool,
    pub disable_spell_fx: bool,
    pub hit_shake: bool,
    pub level_up_glow: bool,
    pub menu_bg_black: bool,
    pub render_scale: f32,
    pub vsync: bool,
    pub sound_enabled: bool,
    pub master_vol: f32,
    pub sfx_vol: f32,
    pub music_vol: f32,
    pub ambient_vol: f32,
    pub sound_in_background: bool,
    pub key_reroll: char,
    pub key_banked_levelup: char,
    pub key_privacy: String,
}

impl Default for SurvivorsSettings {
    fn default() -> Self {
        Self {
            touch_controls: TouchMode::Auto,
            touch_layout: default(),
            mobile_perf: MobilePerf::from_enabled(super::touch::mobile_default()),
            click_to_open_chest: false,
            bank_level_ups: false,
            max_camera_dist: 50.0,
            default_camera_dist: 18.,
            touch_sensitivity: 1.,
            pinch_sensitivity: 1.,
            click_to_move: false,
            camera_follow_mode: CameraMode::Follow,
            smart_camera: super::touch::mobile_default(),
            mouse_sensitivity: 1.0,
            invert_mouse: false,
            pin_dps_meter: true,
            show_hero_foot_bar: true,
            auto_pause_unfocus: true,
            dps_collapsed: super::touch::mobile_default(),
            hud_scale: 1.0,
            show_timer: true,
            detailed_tooltips: true,
            floating_combat_text: default(),
            combat_text_mode: TextMode::Rising,
            show_auras: true,
            disable_spell_fx: false,
            hit_shake: true,
            level_up_glow: true,
            menu_bg_black: false,
            render_scale: 1.0,
            vsync: true,
            sound_enabled: true,
            master_vol: 1.0,
            sfx_vol: 1.0,
            music_vol: 0.5,
            ambient_vol: 0.6,
            sound_in_background: false,
            key_reroll: 'R',
            key_banked_levelup: 'L',
            key_privacy: "F9".into(),
        }
    }
}

const LETTERS: [KeyCode; 26] = {
    use KeyCode::*;
    [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
        KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ]
};
pub(super) fn key(c: char) -> KeyCode {
    LETTERS
        .get((c as usize).saturating_sub('A' as usize))
        .copied()
        .unwrap_or(KeyCode::KeyF)
}

pub(super) const FUNCTION_KEYS: [(&str, KeyCode); 12] = [
    ("F1", KeyCode::F1),
    ("F2", KeyCode::F2),
    ("F3", KeyCode::F3),
    ("F4", KeyCode::F4),
    ("F5", KeyCode::F5),
    ("F6", KeyCode::F6),
    ("F7", KeyCode::F7),
    ("F8", KeyCode::F8),
    ("F9", KeyCode::F9),
    ("F10", KeyCode::F10),
    ("F11", KeyCode::F11),
    ("F12", KeyCode::F12),
];
pub(super) fn privacy_key(label: &str) -> Option<KeyCode> {
    FUNCTION_KEYS
        .iter()
        .find(|(name, _)| *name == label)
        .map(|(_, code)| *code)
        .or_else(|| {
            label
                .chars()
                .next()
                .filter(|c| label.len() == 1 && bindable(*c))
                .map(key)
        })
}

pub(super) const CHARACTER_KEY: KeyCode = KeyCode::KeyC;
pub(super) const CAMERA_KEY: KeyCode = KeyCode::KeyV;
pub(super) fn bindable(c: char) -> bool {
    c.is_ascii_uppercase() && !"WASDCGMVPNF".contains(c)
}

impl SurvivorsSettings {
    fn normalize(&mut self) {
        self.touch_layout.normalize();
        self.max_camera_dist = self.max_camera_dist.clamp(10.0, 100.0);
        self.default_camera_dist = self.default_camera_dist.clamp(TOUCH_NEAR, TOUCH_FAR);
        self.touch_sensitivity = self.touch_sensitivity.clamp(0.2, 3.);
        self.pinch_sensitivity = self.pinch_sensitivity.clamp(0.2, 3.);
        self.mouse_sensitivity = self.mouse_sensitivity.clamp(0.2, 3.0);
        self.hud_scale = self.hud_scale.clamp(0.7, 1.4);
        self.render_scale = self.render_scale.clamp(0.5, 1.5);
        for v in [
            &mut self.master_vol,
            &mut self.sfx_vol,
            &mut self.music_vol,
            &mut self.ambient_vol,
        ] {
            *v = v.clamp(0.0, 1.0);
        }
        let [a, b] = [self.key_reroll, self.key_banked_levelup].map(|k| k.to_ascii_uppercase());
        (self.key_reroll, self.key_banked_levelup) = if bindable(a) && bindable(b) && a != b {
            (a, b)
        } else {
            ('R', 'L')
        };
        self.key_privacy.make_ascii_uppercase();
        if privacy_key(&self.key_privacy)
            .is_none_or(|k| k == key(self.key_reroll) || k == key(self.key_banked_levelup))
        {
            self.key_privacy = "F9".into();
        }
    }

    pub fn load() -> Self {
        let Some(text) =
            local_state::home().and_then(|p| local_state::read_to_string(&p.join(FILE)).ok())
        else {
            return Self::default();
        };
        match serde_json::from_str::<Self>(&text) {
            Ok(mut prefs) => {
                prefs.normalize();
                prefs
            }
            Err(e) => {
                warn!("survivors: cannot parse {FILE}: {e}");
                Self::default()
            }
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        let dir =
            local_state::home().ok_or_else(|| std::io::Error::other("settings unavailable"))?;
        local_state::write_atomic(&dir.join(FILE), &serde_json::to_string_pretty(self)?)
    }
}

/// Changes are saved once the interaction finishes, not on every slider motion.
pub(super) fn persist(
    prefs: Res<SurvivorsSettings>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    mut saved: Local<Option<SurvivorsSettings>>,
) {
    if saved.is_none() {
        *saved = Some(prefs.clone());
        return;
    }
    if mouse.pressed(MouseButton::Left)
        || touches.iter().next().is_some()
        || saved.as_ref() == Some(&*prefs)
    {
        return;
    }
    if let Err(e) = prefs.save() {
        warn!("survivors: could not save preferences: {e}");
    }
    *saved = Some(prefs.clone());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_hud_defaults_and_explicit_preferences_survive_round_trips() {
        let mut prefs: SurvivorsSettings = serde_json::from_str("{}").unwrap();
        assert!(prefs.show_hero_foot_bar);
        assert_eq!(prefs.dps_collapsed, super::super::touch::mobile_default());
        for collapsed in [true, false] {
            prefs.dps_collapsed = collapsed;
            prefs.show_hero_foot_bar = false;
            let copy: SurvivorsSettings =
                serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
            assert_eq!(copy, prefs);
        }
    }

    #[test]
    fn classic_keys_are_reserved_and_old_conflicts_are_migrated() {
        assert_eq!(CHARACTER_KEY, KeyCode::KeyC);
        assert_eq!(CAMERA_KEY, KeyCode::KeyV);
        for c in "CVPNMF".chars() {
            assert!(!bindable(c));
            let mut s = SurvivorsSettings {
                key_banked_levelup: c,
                key_privacy: c.to_string(),
                ..default()
            };
            s.normalize();
            assert_eq!((s.key_banked_levelup, s.key_privacy), ('L', "F9".into()));
        }
    }
    #[test]
    fn performance_loads_v02_switches_and_round_trips_all_profiles() {
        use MobilePerf::*;
        let defaults: SurvivorsSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(defaults.smart_camera, super::super::touch::mobile_default());
        for enabled in [true, false] {
            let prefs = SurvivorsSettings {
                smart_camera: enabled,
                ..default()
            };
            let json = serde_json::to_string(&prefs).unwrap();
            assert_eq!(
                serde_json::from_str::<SurvivorsSettings>(&json).unwrap(),
                prefs
            );
        }
        assert_eq!(
            defaults.mobile_perf,
            if super::super::touch::mobile_default() {
                Balanced
            } else {
                High
            }
        );
        for (old, expected) in [(true, Balanced), (false, High)] {
            let s: SurvivorsSettings = serde_json::from_value(serde_json::json!({
                "mobile_perf":old, "hud_scale":1.25, "touch_controls":"Off"
            }))
            .unwrap();
            assert_eq!(
                (s.mobile_perf, s.hud_scale, s.touch_controls),
                (expected, 1.25, TouchMode::Off)
            );
        }
        for level in [PowerSaver, Balanced, High] {
            let s = SurvivorsSettings {
                mobile_perf: level,
                ..default()
            };
            let json = serde_json::to_string(&s).unwrap();
            assert_eq!(serde_json::from_str::<SurvivorsSettings>(&json).unwrap(), s);
        }
    }

    #[test]
    fn partial_layout_uses_defaults_and_normalizes_old_or_outlying_values() {
        let mut p: SurvivorsSettings = serde_json::from_str(
            r#"{
            "touch_layout":{"mode":"Floating","offset_x":-8,"offset_y":7,"scale":2},
            "default_camera_dist":100, "touch_sensitivity":-1, "pinch_sensitivity":5
        }"#,
        )
        .unwrap();
        p.normalize();
        let l = p.touch_layout;
        assert_eq!(
            (l.mode, l.offset_x, l.offset_y),
            (StickMode::Floating, -1., 1.)
        );
        assert_eq!((l.scale, l.opacity), (1.35, 0.28));
        assert_eq!(
            (
                p.default_camera_dist,
                p.touch_sensitivity,
                p.pinch_sensitivity
            ),
            (55., 0.2, 3.)
        );
        p.touch_layout.opacity = 0.;
        p.touch_layout.scale = 0.;
        p.normalize();
        assert_eq!((p.touch_layout.opacity, p.touch_layout.scale), (0.1, 0.75));
        assert_eq!(
            p,
            serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap()
        );
    }

    #[test]
    fn old_preferences_keep_defaults_and_repair_invalid_values() {
        let mut p: SurvivorsSettings =
            serde_json::from_str(r#"{"key_mobility":"L","hud_scale":9}"#).unwrap();
        p.normalize();
        assert_eq!(p.key_banked_levelup, 'L');
        assert_eq!(p.hud_scale, 1.4);
        assert!(p.show_timer);
        assert!(p.auto_pause_unfocus);
        assert_eq!(
            (
                p.default_camera_dist,
                p.touch_sensitivity,
                p.pinch_sensitivity
            ),
            (18., 1., 1.)
        );
        assert_eq!(
            p,
            serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap()
        );
    }
}
