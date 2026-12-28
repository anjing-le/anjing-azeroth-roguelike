//! Opt-in native smoke runs. Only the staging modes move encounter clocks and
//! inject damage. The normal automated driver and :pace leave combat untouched.
use super::*;
use crate::survivors::{
    abilities::Hit,
    cards::Control,
    chest::BossChest,
    endgame::Route,
    gear::loot_table::{TIMES, ZONES},
    hero,
    hud::UiAction,
    menu::{ArmoryTab, MenuAction},
    perks, zones,
};
use bevy::input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Trial {
    Off,
    Campaign,
    Endless,
    Boss,
    Victory,
    Pace,
    Camera,
    Perks,
    Hand,
}
impl Trial {
    pub(super) fn parse(mode: &str) -> Self {
        match mode {
            "campaign" => Self::Campaign,
            "endless" => Self::Endless,
            "boss" => Self::Boss,
            "victory" => Self::Victory,
            "pace" => Self::Pace,
            "camera" => Self::Camera,
            "perks" => Self::Perks,
            "hand" => Self::Hand,
            _ => Self::Off,
        }
    }
    pub(super) fn final_only(self) -> bool {
        matches!(self, Self::Endless | Self::Victory | Self::Boss)
    }
    pub(super) fn staged(self) -> bool {
        self.final_only() || matches!(self, Self::Campaign | Self::Camera | Self::Hand)
    }
}
impl Auto {
    pub(in crate::survivors) fn manual(&self) -> bool {
        self.trial == Trial::Camera
    }
}

#[derive(Default)]
pub(in crate::survivors) struct Stage {
    round: Option<(usize, u32, u32)>,
    age: f32,
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(in crate::survivors) fn stage(
    mut commands: Commands,
    mut auto: ResMut<Auto>,
    mut trial: Local<Stage>,
    mut run: ResMut<Run>,
    time: Res<Time>,
    hero: Query<&Transform, (With<Hero>, Without<Enemy>)>,
    mut bosses: Query<(Entity, &mut Transform, &mut Enemy, &zones::combat::Boss)>,
    caches: Query<&Transform, (With<BossChest>, Without<Enemy>)>,
    world: crate::survivors::zones::ground::Ground,
    current: Res<benilla_world::world_map::CurrentMap>,
    loading: Res<crate::loading_screen::LoadingScreen>,
    mut hits: MessageWriter<Hit>,
) {
    if !auto.trial.staged() {
        return;
    }
    auto.dir = Vec3::ZERO;
    if loading.covering() {
        return;
    }
    let Ok(h) = hero.single() else { return };
    if auto.trial == Trial::Hand {
        if run.level == 1 {
            run.level_up();
        }
        return;
    }
    if auto.trial == Trial::Camera {
        return;
    }
    if auto.trial == Trial::Campaign {
        // Travel resets entry protection in the real game. The staged 65-boss
        // traversal exercises portals and caches independently of hero balance.
        run.immune_t = 60.;
    }
    let z = run.journey.zone;
    let f = run.journey.floor;
    let map = &data::MAPS[zones::map(z)];
    if map.map != current.0
        || hero::reach(h.translation, hero::arena(map)) > map.leash + 0.5
        || world.terrain_height_under(h.translation).is_none()
    {
        return;
    }
    let count = bosses.iter().filter(|(_, _, e, _)| !e.dead).count();
    if let Some(chest) = caches
        .iter()
        .min_by_key(|t| (hero::reach(t.translation, h.translation) * 100.) as u32)
    {
        auto.dir = flat(chest.translation - h.translation).normalize_or_zero();
        return;
    }
    if count == 0 {
        if auto.trial == Trial::Campaign
            && !run.journey.cleared
            && run.pending_levels + run.pending_chests == 0
        {
            if let Some(&s) = TIMES.get(run.bosses as usize) {
                run.elapsed = run.journey.began + s as f32;
                run.rings = zones::rings(s as f32);
            }
        }
        return;
    }
    let key = (z, f, run.bosses);
    if trial.round != Some(key) {
        trial.round = Some(key);
        trial.age = 0.;
        info!("survivors auto: stage zone={} map={} mode={} floor={f} live={count} pos={:?} height={:?}",ZONES[z].key,current.0,run.difficulty.key(),h.translation,world.terrain_height_under(h.translation));
        for (i, (_, mut tf, mut en, _)) in
            bosses.iter_mut().filter(|(_, _, e, _)| !e.dead).enumerate()
        {
            let dx = if count == 1 {
                0.
            } else if i == 0 {
                -4.
            } else {
                4.
            };
            let dz = if h.translation.z < hero::arena(map).z - map.leash * 0.5 {
                8.
            } else {
                -8.
            };
            let p = h.translation + Vec3::new(dx, 0., dz);
            tf.translation = super::super::enemies::ground(&world, p, h.translation.y);
            en.xp = 0;
            if en.boss && en.max_hp > 10000. {
                en.hp = en.max_hp * 0.49;
            }
        }
    }
    trial.age += time.delta_secs();
    let age = trial.age;
    let lord = bosses.iter().any(|(_, _, e, b)| !e.dead && b.lord);
    if lord && age > 2.25 {
        auto.capture_once(&mut commands, format!("boss-{:02}-{f}", z + 1));
    }
    if auto.trial == Trial::Boss && age > 6.3 {
        auto.capture_once(&mut commands, "second".into());
    }
    if f >= 5 {
        return;
    }
    let wait = match auto.trial {
        Trial::Boss => 16.,
        Trial::Victory => 4.,
        Trial::Campaign if !lord => 0.9,
        _ => 3.4,
    };
    if age > wait {
        for (id, _, e, _) in bosses.iter().filter(|(_, _, e, _)| !e.dead) {
            hits.write(Hit::direct(
                run.abilities[0].def.spell,
                id,
                e.max_hp * 4.,
                false,
            ));
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(in crate::survivors) fn interact(
    mut commands: Commands,
    mut auto: ResMut<Auto>,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut buttons: Query<
        (
            Option<&MenuAction>,
            Option<&perks::Action>,
            Option<&Control>,
            Option<&Route>,
            Option<&UiAction>,
            &mut Interaction,
        ),
        With<Button>,
    >,
    mut step: Local<usize>,
    mut next: Local<f32>,
    mut pressed: Local<bool>,
    mut exit: MessageWriter<AppExit>,
) {
    use perks::{Action::*, View};
    enum Click {
        Menu(MenuAction),
        Shop(perks::Action),
        Card(Control),
        Path(Route),
        Extract,
    }
    use Click::*;
    if auto.trial == Trial::Off {
        return;
    }
    if auto.trial == Trial::Campaign && *phase.get() != Phase::Portal {
        keys.release(KeyCode::KeyW);
    }
    let mut delay = 0.45;
    let action = match *phase.get() {
        Phase::Menu if auto.trial == Trial::Perks && auto.wait >= 3. => {
            let steps = [
                (Menu(MenuAction::Difficulty), "difficulty"),
                (Menu(MenuAction::ChooseDifficulty(5)), "rank"),
                (
                    Menu(MenuAction::Tab(ArmoryTab::Achievements)),
                    "achievements",
                ),
                (Menu(MenuAction::Tab(ArmoryTab::Rewards)), "perks"),
                (Shop(Learn(0)), "reroll"),
                (Shop(Learn(1)), "banish"),
                (Shop(Learn(2)), "skip"),
                (Shop(Learn(3)), "hand"),
                (Shop(Learn(4)), "eye"),
                (Shop(Page(View::Pets)), "pets"),
                (Shop(Pet(1)), "party"),
                (Shop(Page(View::Looks)), "looks"),
                (Shop(Wear(0)), "hat"),
                (Shop(Wear(4)), "cape"),
                (Shop(Wear(1)), "goggles"),
                (Shop(Wear(2)), "summer"),
            ];
            let Some((c, s)) = steps.into_iter().nth(*step / 3) else {
                exit.write(AppExit::Success);
                return;
            };
            if auto.wait < *next {
                return;
            }
            if *step % 3 == 2 {
                auto.capture_once(&mut commands, s.into());
                *step += 1;
                *next = auto.wait + 0.18;
                return;
            }
            if *step >= 36 {
                delay = 1.25;
            }
            c
        }
        Phase::LevelUp if auto.trial == Trial::Hand => {
            if auto.wait < 1.2 || auto.wait < *next {
                return;
            }
            if (*step).is_multiple_of(3) {
                auto.capture_once(&mut commands, format!("hand-{}", *step / 3));
                *step += 1;
                *next = auto.wait + 0.28;
                return;
            }
            delay = 1.1;
            let Some(c) = [Control::Banish(0), Control::Reroll, Control::Skip].get(*step / 3)
            else {
                return;
            };
            Card(*c)
        }
        Phase::Playing if auto.trial == Trial::Hand && *step >= 9 => {
            info!(
                "survivors auto: hand finished gold={} picks={} queue={}",
                run.run_gold, run.picks, run.pending_levels
            );
            exit.write(AppExit::Success);
            return;
        }
        Phase::Paused if auto.trial == Trial::Endless && run.journey.floor >= 5 => {
            keys.release(KeyCode::Escape);
            Extract
        }
        Phase::Playing
            if auto.trial == Trial::Endless
                && run.journey.floor >= 5
                && run.elapsed - run.journey.floor_began > 4.5 =>
        {
            keys.press(KeyCode::Escape);
            return;
        }
        Phase::Cleared if auto.wait > 1.22 => Path(match auto.trial {
            Trial::Endless => Route::Endless,
            Trial::Campaign if run.journey.zone + 1 < ZONES.len() => Route::Expedition,
            _ => Route::Victory,
        }),
        // Walk through the entrance on the first map. Exercise the button on
        // later, less predictable terrain, with the same resulting transition.
        Phase::Portal if auto.wait > 1.3 && run.journey.zone == 0 => {
            keys.press(KeyCode::KeyW);
            return;
        }
        Phase::Portal if auto.wait > 1.3 => Path(Route::Cross),
        _ => return,
    };
    let Some((_, _, _, _, _, mut mouse)) =
        buttons.iter_mut().find(|(m, p, c, r, u, _)| match &action {
            Menu(t) => *m == Some(t),
            Shop(t) => *p == Some(t),
            Card(t) => *c == Some(t),
            Path(t) => *r == Some(t),
            Extract => *u == Some(&UiAction::Extract),
        })
    else {
        return;
    };
    *pressed = !*pressed;
    *mouse = if *pressed {
        Interaction::Pressed
    } else {
        Interaction::Hovered
    };
    if !matches!(action, Path(_)) {
        *step += 1;
        *next = auto.wait + if *pressed { 0. } else { delay };
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::survivors) fn camera(
    mut commands: Commands,
    mut auto: ResMut<Auto>,
    phase: Res<State<Phase>>,
    rig: Res<hero::CamRig>,
    run: Res<Run>,
    hero: Query<&Transform, With<Hero>>,
    windows: Query<Entity, With<bevy::window::PrimaryWindow>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut motion: ResMut<AccumulatedMouseMotion>,
    mut wheel: MessageWriter<MouseWheel>,
    mut step: Local<usize>,
    mut exit: MessageWriter<AppExit>,
) {
    if !auto.manual() || *phase.get() != Phase::Playing {
        return;
    }
    let at = 1. + *step as f32 * 0.72;
    // Capture the settled frame before the next gesture or the window closes.
    if run.elapsed < at {
        if run.elapsed >= at - 0.18 {
            auto.capture_once(&mut commands, format!("cam-{}", *step));
        }
        return;
    }
    let (Ok(window), Ok(h)) = (windows.single(), hero.single()) else {
        return;
    };
    info!(
        "survivors auto: camera {} {:?} yaw={:.2} facing={:.2} pitch={:.1} distance={:.1} at={:?}",
        *step,
        rig.mode,
        rig.yaw,
        super::super::units::yaw_toward(h.rotation * Vec3::NEG_Z),
        rig.pitch.to_degrees(),
        rig.dist,
        h.translation
    );
    match *step {
        0 => mouse.press(MouseButton::Left),
        1 => motion.delta = Vec2::new(155., 16.),
        2 => {
            mouse.release(MouseButton::Left);
            keys.press(KeyCode::KeyW);
        }
        3 => {
            keys.release(KeyCode::KeyW);
            mouse.press(MouseButton::Right);
        }
        4 => motion.delta = Vec2::new(-120., -16.),
        5 => mouse.press(MouseButton::Left),
        6 => {
            mouse.release(MouseButton::Left);
            mouse.release(MouseButton::Right);
        }
        7 | 8 => {
            wheel.write(MouseWheel {
                unit: MouseScrollUnit::Line,
                x: 0.,
                y: if *step == 7 { 30. } else { -30. },
                window,
            });
        }
        9 => keys.press(super::super::settings::CAMERA_KEY),
        10 => keys.release(super::super::settings::CAMERA_KEY),
        11 => keys.press(super::super::settings::CAMERA_KEY),
        12 => {
            exit.write(AppExit::Success);
        }
        _ => return,
    }
    *step += 1;
}
