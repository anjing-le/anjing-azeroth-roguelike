//! One local display budget for every damage source and all three scroll directions.
//! Net combat text is separate. The run's ledger remains authoritative even with text off.
use super::{
    hero::Hero,
    hud,
    settings::{NumberMode, SurvivorsSettings, TextMode},
    touch::TouchUi,
    units::{COLOR_HEAL, COLOR_HURT, COLOR_MELEE, COLOR_SPELL},
    Phase, Run, RunEntity,
};
use benilla_world::view::WorldCamera;
use bevy::{prelude::*, ui::FocusPolicy};
use std::collections::HashMap;

const WINDOW: f64 = 0.35;
const LIFE: f64 = 1.05;
fn limit(phone: bool) -> usize {
    if phone {
        18
    } else {
        36
    }
}

#[derive(Message, Clone, Copy)]
pub(super) struct Number {
    pub anchor: Entity,
    pub amount: f32,
    pub crit: bool,
    pub color: u32,
}

fn mean(run: &Run) -> f32 {
    let hits: u64 = run.by_spell.values().map(|s| u64::from(s.hits)).sum();
    if hits == 0 {
        return 1.;
    }
    (run.damage_done / hits as f64).max(f64::EPSILON) as f32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    Small,
    Normal,
    Heavy,
    Massive,
}
impl Tier {
    fn of(amount: f32, avg: f32, crit: bool) -> Self {
        if crit && amount > 3. * avg {
            Self::Massive
        } else if crit || amount > 1.5 * avg {
            Self::Heavy
        } else if amount < 0.5 * avg {
            Self::Small
        } else {
            Self::Normal
        }
    }
    fn scale(self, age: f32) -> f32 {
        let pop = (std::f32::consts::PI * (age / 0.19).clamp(0., 1.)).sin();
        match self {
            Self::Small => 0.72,
            Self::Normal => 1.,
            Self::Heavy => 1.35 + 0.17 * pop,
            Self::Massive => (1.54 + 0.21 * pop).min(1.75),
        }
    }
}

impl Number {
    fn personal(self) -> bool {
        matches!(self.color, COLOR_HEAL | COLOR_HURT)
    }
    fn tint(self, tier: Tier) -> u32 {
        match (self.color, tier) {
            (COLOR_HEAL | COLOR_HURT, _) => self.color,
            (_, Tier::Massive) => 0xffffa62b,
            (_, Tier::Heavy) => 0xffffe957,
            (COLOR_MELEE, _) => COLOR_MELEE,
            _ => COLOR_SPELL,
        }
    }
}

struct Popup {
    hit: Number,
    pos: Vec3,
    tier: Tier,
    born: f64,
    last: f64,
    lane: usize,
    merged: bool,
}
impl Popup {
    fn priority(&self) -> u8 {
        match self.tier {
            Tier::Massive => 5,
            Tier::Heavy if self.hit.crit => 4,
            Tier::Heavy => 3,
            _ if self.hit.personal() => 2,
            Tier::Normal => 1,
            Tier::Small => 0,
        }
    }
}

#[derive(Default)]
pub(super) struct Pool {
    live: Vec<Popup>,
    pending: HashMap<Entity, (f64, f32)>,
    mode: Option<NumberMode>,
}
impl Pool {
    fn start(&mut self, now: f64, mode: NumberMode, cap: usize) {
        if self.mode != Some(mode) || mode == NumberMode::Off {
            self.live.clear();
            self.pending.clear();
            self.mode = Some(mode);
        }
        self.pending.retain(|_, (last, _)| now - *last <= WINDOW);
        self.live.retain(|p| now - p.born < LIFE);
        while self.live.len() > cap {
            let i = self.weakest();
            self.live.swap_remove(i);
        }
    }
    fn weakest(&self) -> usize {
        self.live
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                a.priority()
                    .cmp(&b.priority())
                    .then_with(|| a.last.total_cmp(&b.last))
            })
            .unwrap()
            .0
    }
    fn push(&mut self, mut hit: Number, pos: Vec3, avg: f32, now: f64, cap: usize) {
        let Some(mode) = self.mode.filter(|m| *m != NumberMode::Off) else {
            return;
        };
        let mut tier = if hit.personal() {
            if hit.crit {
                Tier::Heavy
            } else {
                Tier::Normal
            }
        } else {
            Tier::of(hit.amount, avg, hit.crit)
        };
        let merged = tier == Tier::Small;
        if merged {
            // The window slides on each tick, including a tick that moved the total
            // above the small-hit threshold. Never merge across targets or into a crit.
            if let Some(prev) = self
                .live
                .iter_mut()
                .rev()
                .find(|p| p.merged && p.hit.anchor == hit.anchor && now - p.last <= WINDOW)
            {
                prev.hit.amount += hit.amount;
                prev.pos = pos;
                prev.last = now;
                prev.born = prev.born.max(now - 0.46);
                return;
            }
            if mode == NumberMode::Compact {
                let total = self.pending.entry(hit.anchor).or_insert((now, 0.));
                if now - total.0 > WINDOW {
                    total.1 = 0.;
                }
                *total = (now, total.1 + hit.amount);
                if total.1 < avg {
                    return;
                }
                hit.amount = total.1;
                self.pending.remove(&hit.anchor);
                tier = Tier::Normal;
            }
        } else if mode == NumberMode::Compact && tier < Tier::Heavy && !hit.personal() {
            return;
        }
        let lane = self
            .live
            .iter()
            .filter(|p| p.hit.anchor == hit.anchor && now - p.last < 0.24)
            .count()
            % 5;
        let p = Popup {
            hit,
            pos,
            tier,
            born: now,
            last: now,
            merged,
            lane,
        };
        if self.live.len() < cap {
            self.live.push(p);
        } else {
            let i = self.weakest();
            if p.priority() >= self.live[i].priority() {
                self.live[i] = p;
            }
        }
    }
}

#[derive(Component)]
pub(super) struct Label(usize, i64);

fn drift(side: TextMode, age: f32, lane: usize) -> Vec2 {
    let dir = match side {
        TextMode::Rising => 0.,
        TextMode::Left => -1.,
        TextMode::Right => 1.,
    };
    Vec2::new(
        dir * (12. + 90. * age) + [0., -34., 34., -21., 21.][lane],
        -18. - 64. * age - 21. * lane as f32,
    )
}

fn clear_hero(mut at: Vec2, hero: Option<Rect>, size: f32, digits: usize) -> Vec2 {
    if let Some(hero) = hero {
        let half = Vec2::new(size * 0.38 * digits as f32, size * 0.72);
        if at.x + half.x > hero.min.x
            && at.x - half.x < hero.max.x
            && at.y + half.y > hero.min.y
            && at.y - half.y < hero.max.y
        {
            // Leave room below the descender for the shadow at the pop apex.
            at.y = hero.min.y - half.y - 6.;
        }
    }
    at
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn draw(
    mut cmds: Commands,
    mut events: MessageReader<Number>,
    time: Res<Time>,
    run: Res<Run>,
    prefs: Res<SurvivorsSettings>,
    touch: Res<TouchUi>,
    phase: Res<State<Phase>>,
    cameras: Query<(&Camera, &Transform), With<WorldCamera>>,
    positions: Query<&Transform>,
    hero: Query<&Transform, With<Hero>>,
    ui: Res<UiScale>,
    font: Res<hud::HudFont>,
    mut pool: Local<Pool>,
    mut labels: Query<(
        Entity,
        &mut Label,
        &mut Text,
        &mut TextFont,
        &mut TextColor,
        &mut TextShadow,
        &mut UiTransform,
        &mut Visibility,
        &mut GlobalZIndex,
    )>,
) {
    let cap = limit(touch.mobile_layout());
    let now = time.elapsed_secs_f64();
    let cam = cameras.single().ok();
    let mode = if *phase.get() == Phase::Playing && cam.is_some() {
        prefs.floating_combat_text
    } else {
        NumberMode::Off
    };
    pool.start(now, mode, cap);
    if mode == NumberMode::Off {
        events.clear();
        for (e, ..) in &labels {
            cmds.entity(e).try_despawn();
        }
        return;
    }
    let (camera, tf) = cam.unwrap();
    let tf = GlobalTransform::from(*tf);
    let viewport = Rect::from_corners(
        Vec2::ZERO,
        camera.logical_viewport_size().unwrap_or_default(),
    );
    let project = |v| camera.world_to_viewport(&tf, v).ok().map(|p| p / ui.0);
    let on_screen = |pos| project(pos).is_some_and(|v| viewport.contains(v * ui.0));
    pool.live.retain(|p| on_screen(p.pos));
    if !events.is_empty() {
        let avg = mean(&run);
        for event in events.read() {
            if let Ok(at) = positions.get(event.anchor) {
                let pos = at.translation + Vec3::Y * 2.;
                if on_screen(pos) {
                    pool.push(*event, pos, avg, now, cap);
                }
            }
        }
    }
    let guard = hero.single().ok().and_then(|h| {
        let feet = project(h.translation)?;
        let head = project(h.translation + Vec3::Y * 2.4)?;
        Some(Rect::from_corners(feet, head).inflate(26.))
    });
    let base = (18. * ui.0).clamp(12., 28.) / ui.0;
    // Reuse slots. Only a changed integer or font size causes text reshaping.
    let render = |p: &Popup| {
        let age = (now - p.born) as f32;
        let value = p.hit.amount.round().max(1.) as i64;
        let scale = p.tier.scale(age);
        let alpha = ((LIFE as f32 - age) * 3.4).clamp(0., 1.)
            * if p.tier == Tier::Small { 0.72 } else { 1. };
        let color = hud::rgb(p.hit.tint(p.tier)).with_alpha(alpha);
        let point = project(p.pos).map(|v| {
            let at = v + drift(prefs.combat_text_mode, age, p.lane);
            if p.tier >= Tier::Heavy {
                clear_hero(at, guard, base * scale, value.ilog10() as usize + 1)
            } else {
                at
            }
        });
        let at = point.unwrap_or_default();
        let tf = UiTransform {
            translation: Val2::px(at.x, at.y),
            scale: Vec2::splat(scale),
            ..default()
        };
        (
            value,
            color,
            tf,
            if point.is_some() {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        )
    };
    let mut present = 0u64;
    for (
        e,
        mut slot,
        mut text,
        mut style,
        mut color,
        mut shadow,
        mut transform,
        mut visibility,
        mut z,
    ) in &mut labels
    {
        let Some(p) = pool.live.get(slot.0) else {
            cmds.entity(e).try_despawn();
            continue;
        };
        present |= 1 << slot.0;
        let (value, c, tf, vis) = render(p);
        if slot.1 != value {
            slot.1 = value;
            text.0 = value.to_string();
        }
        if style.font_size != base {
            style.font_size = base;
        }
        if shadow.color.alpha() != c.alpha() {
            shadow.color.set_alpha(c.alpha());
        }
        color.set_if_neq(TextColor(c));
        transform.set_if_neq(tf);
        visibility.set_if_neq(vis);
        z.set_if_neq(GlobalZIndex(101 + i32::from(p.priority())));
    }
    for (i, p) in pool.live.iter().enumerate() {
        if present & (1 << i) != 0 {
            continue;
        }
        let (value, c, tf, vis) = render(p);
        cmds.spawn((
            RunEntity,
            Label(i, value),
            Node {
                position_type: PositionType::Absolute,
                width: px(200.),
                height: px(40.),
                top: px(-20.),
                left: px(-100.),
                ..default()
            },
            tf,
            vis,
            Text::new(value.to_string()),
            TextLayout::new_with_justify(Justify::Center).with_no_wrap(),
            TextFont {
                font: font.en.clone(),
                font_size: base,
                ..default()
            },
            TextColor(c),
            TextShadow {
                offset: Vec2::ONE,
                color: Color::BLACK.with_alpha(c.alpha()),
            },
            GlobalZIndex(101 + i32::from(p.priority())),
            FocusPolicy::Pass,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hit(id: u32, amount: f32, crit: bool) -> Number {
        Number {
            anchor: Entity::from_raw_u32(id).unwrap(),
            amount,
            crit,
            color: COLOR_MELEE,
        }
    }

    #[test]
    fn tiers_use_live_effective_damage_and_preserve_color_and_scale() {
        use Tier::*;
        let mut r = Run::default();
        for (n, m) in [(50., 50.), (99950., 50000.)] {
            r.record_damage(1, n, true);
            assert_eq!(mean(&r), m);
            for (ratio, crit, expected) in [
                (0.499, false, Small),
                (0.5, false, Normal),
                (1.5, false, Normal),
                (1.51, false, Heavy),
                (4., false, Heavy),
                (0.1, true, Heavy),
                (3., true, Heavy),
                (3.01, true, Massive),
            ] {
                assert_eq!(Tier::of(m * ratio, m, crit), expected);
            }
        }
        assert_eq!(Small.scale(0.), 0.72);
        assert_eq!(Normal.scale(0.), 1.);
        assert_eq!(Heavy.scale(0.), 1.35);
        assert!(Heavy.scale(0.08) > Heavy.scale(0.3));
        assert!((Massive.scale(0.095) - 1.75).abs() < 0.0001);
        for i in 0..120 {
            assert!(Massive.scale(i as f32 / 100.) <= 1.75);
        }
        let mut n = hit(1, 12., false);
        assert_eq!(n.tint(Normal), COLOR_MELEE);
        n.color = 0xffaaccff;
        assert_eq!(n.tint(Normal), COLOR_SPELL);
        assert_ne!(n.tint(Massive), n.tint(Heavy));
        for c in [COLOR_HEAL, COLOR_HURT] {
            n.color = c;
            assert_eq!(n.tint(Heavy), c);
        }
        assert!(drift(TextMode::Right, 0.3, 0).x > 0. && drift(TextMode::Left, 0.3, 0).x < 0.);
        let guard = Rect::new(150., 120., 200., 220.);
        let raised = clear_hero(Vec2::new(160., 160.), Some(guard), 36., 6);
        assert!(raised.y + 36. * 0.72 < guard.min.y);
        let clear = Vec2::new(24., 48.);
        assert_eq!(clear_hero(clear, Some(guard), 36., 6), clear);
    }

    #[test]
    fn small_ticks_slide_for_350ms_per_target_and_compact_waits_for_a_total() {
        let mut p = Pool::default();
        for t in [0., 0.35, 0.69, 1.03] {
            p.start(t, NumberMode::Standard, 36);
            p.push(hit(1, 25., false), Vec3::ZERO, 100., t, 36);
        }
        assert_eq!(p.live.len(), 1);
        assert_eq!(p.live[0].hit.amount, 100.);
        p.push(hit(2, 25., false), Vec3::ZERO, 100., 1.1, 36);
        p.push(hit(1, 25., true), Vec3::ZERO, 100., 1.1, 36);
        p.push(hit(1, 15., false), Vec3::ZERO, 100., 1.381, 36);
        assert_eq!(p.live.len(), 4);
        p.start(1.39, NumberMode::Compact, 18);
        p.push(hit(3, 56., false), Vec3::ZERO, 100., 1.39, 18);
        for id in 1..=2 {
            p.push(hit(id, 44., false), Vec3::ZERO, 100., 1.4, 18);
            p.push(hit(id, 44., false), Vec3::ZERO, 100., 1.7, 18);
        }
        assert!(p.live.is_empty());
        p.push(hit(2, 33., false), Vec3::ZERO, 100., 1.99, 18);
        assert_eq!(p.live[0].hit.amount, 121.);
        p.start(2.06, NumberMode::Compact, 18);
        assert!(p.pending.is_empty());
        p.start(2.1, NumberMode::Off, 18);
        p.push(hit(1, 9999., true), Vec3::ZERO, 100., 2.11, 18);
        assert!(p.live.is_empty());
    }
    #[test]
    fn retaining_large_crits_precedes_replacing_a_small_white_hit() {
        for (mobile, cap) in [(true, 18), (false, 36)] {
            assert_eq!(limit(mobile), cap);
            let mut p = Pool::default();
            p.start(0., NumberMode::Standard, cap);
            for id in 0..cap as u32 {
                p.push(
                    hit(id, if id == 3 { 25. } else { 80. }, false),
                    Vec3::ZERO,
                    100.,
                    0.,
                    cap,
                );
            }
            p.push(hit(82, 650., true), Vec3::ZERO, 100., 0.1, cap);
            assert!(!p.live.iter().any(|v| v.tier == Tier::Small));
            for id in 0..400 {
                p.push(hit(id, 250., false), Vec3::ZERO, 100., 0.2, cap);
                assert_eq!(p.live.len(), cap);
            }
            assert!(p.live.iter().any(|v| v.tier == Tier::Massive));
            p.start(2., NumberMode::Standard, cap);
            assert!(p.live.is_empty());
        }
    }
    #[test]
    fn old_boolean_and_new_modes_round_trip_independently_of_direction() {
        for (old, want) in [(true, NumberMode::default()), (false, NumberMode::Off)] {
            let s: SurvivorsSettings = serde_json::from_value(
                serde_json::json!({"floating_combat_text":old,"combat_text_mode":"Left"}),
            )
            .unwrap();
            assert_eq!(
                (s.floating_combat_text, s.combat_text_mode),
                (want, TextMode::Left)
            );
        }
        for mode in [NumberMode::Compact, NumberMode::Standard, NumberMode::Off] {
            let s = SurvivorsSettings {
                floating_combat_text: mode,
                ..default()
            };
            assert_eq!(
                serde_json::from_str::<SurvivorsSettings>(&serde_json::to_string(&s).unwrap())
                    .unwrap(),
                s
            );
        }
    }
    #[test]
    fn actual_text_slots_follow_the_display_limit_across_layout_changes() {
        let mut app = App::new();
        let mut run = Run::default();
        run.record_damage(1, 10., false);
        app.insert_resource(run)
            .insert_resource(State::new(Phase::Playing))
            .insert_resource(SurvivorsSettings {
                floating_combat_text: NumberMode::Standard,
                ..default()
            })
            .insert_resource(hud::HudFont {
                en: default(),
                zh: default(),
                has_zh: true,
            })
            .init_resource::<UiScale>()
            .init_resource::<Time>()
            .init_resource::<TouchUi>()
            .add_message::<Number>()
            .add_systems(Update, draw);
        let mut camera = Camera::default();
        camera.computed.target_info = Some(bevy::camera::RenderTargetInfo {
            physical_size: UVec2::new(932, 430),
            ..default()
        });
        camera.computed.clip_from_view = Mat4::IDENTITY;
        app.world_mut()
            .spawn((WorldCamera, camera, Transform::default()));
        let anchor = app
            .world_mut()
            .spawn(Transform::from_xyz(0., -2., 0.5))
            .id();
        for (mode, mobile, count) in [
            (NumberMode::Standard, false, 36),
            (NumberMode::Standard, true, 18),
            (NumberMode::Off, true, 0),
        ] {
            app.world_mut().resource_mut::<TouchUi>().0 = mobile;
            app.world_mut()
                .resource_mut::<SurvivorsSettings>()
                .floating_combat_text = mode;
            for _ in 0..80 {
                app.world_mut().write_message(Number {
                    anchor,
                    amount: 12.,
                    crit: false,
                    color: COLOR_SPELL,
                });
            }
            app.world_mut().write_message(Number {
                anchor,
                amount: 750.,
                crit: true,
                color: COLOR_SPELL,
            });
            app.update();
            let w = app.world_mut();
            let q = w
                .query_filtered::<(&Text, &Visibility, &TextShadow), With<Label>>()
                .iter(w)
                .collect::<Vec<_>>();
            assert_eq!(q.len(), count);
            assert!(q
                .iter()
                .all(|(_, v, s)| **v == Visibility::Inherited && s.offset == Vec2::ONE));
            if count > 0 {
                assert!(q.iter().any(|(t, _, _)| t.0 == "750"));
            }
        }
    }
}
