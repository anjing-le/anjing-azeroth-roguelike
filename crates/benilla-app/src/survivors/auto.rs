//! `WOW_SURVIVORS_AUTO=<class name>`: a hands-off run for testing. It picks the class and its first
//! look, begins once the world is up, takes a random card at every level, walks to the nearest
//! gem away from the crowd and logs the run every ten seconds; `WOW_SURVIVORS_SHOTS=<dir>` also
//! saves a screenshot every few seconds, which needs no window focus. A `:idle`, `:all` or `:late`
//! suffix on the class name changes the run, as the fields below say. `WOW_SURVIVORS_MAP=<index or
//! name>` picks the battleground.

pub(super) mod trial;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use trial::Trial;

use super::enemies::{Enemy, Gem};
use super::hero::Hero;
use super::hud::{self, Offer};
use super::units::flat;
use super::{data, Phase, Rng, Run, Selection};

#[derive(Resource)]
pub(super) struct Auto {
    class: usize,
    trial: Trial,
    /// An index into [`data::MAPS`].
    map: usize,
    /// `<class>:idle`: stand still, to reach the results screen quickly.
    idle: bool,
    /// A short local smoke run, using a weakened first boss and the real damage pipeline.
    chest: bool,
    locale: bool,
    fitting: bool,
    tabs: bool,
    gear: bool,
    chest_wait: f32,
    opened: bool,
    /// `<class>:all`: the class's whole ability pool from the first second.
    all: bool,
    /// `<class>:late`: the whole pool at its top level, two thirds of the way in, for the crowd at
    /// its thickest.
    late: bool,
    frames: u32,
    wait: f32,
    shots: Option<std::path::PathBuf>,
    shot_t: f32,
    shot_n: u32,
    log_t: f32,
    dir: Vec3,
    /// The screens already captured once: the menu, the first level-ups, the results.
    seen: Vec<String>,
}

impl Auto {
    /// One screenshot named for this screen, the first time it shows.
    fn capture_once(&mut self, commands: &mut Commands, name: String) {
        if self.seen.contains(&name) {
            return;
        }
        // A browser has no folder to write to: the moment goes to the console instead, for a
        // DevTools driver to screenshot.
        let Some(dir) = &self.shots else {
            info!("survivors auto: capture {name}");
            self.seen.push(name);
            return;
        };
        let path = dir.join(format!("{name}.png"));
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
        self.seen.push(name);
    }
}

pub(super) fn from_env() -> Option<Auto> {
    let want = crate::webenv::var("WOW_SURVIVORS_AUTO")?;
    let (name, mode) = want.trim().split_once(':').unwrap_or((want.trim(), ""));
    let chest = mode.eq_ignore_ascii_case("chest");
    let trial = Trial::parse(mode);
    let idle = mode.eq_ignore_ascii_case("idle") || trial.staged();
    let late = mode.eq_ignore_ascii_case("late");
    let all = late || mode.eq_ignore_ascii_case("all");
    let class = data::CLASSES
        .iter()
        .position(|c| c.name.eq_ignore_ascii_case(name))
        .unwrap_or(0);
    let first = super::zones::map(0);
    let map = crate::webenv::var("WOW_SURVIVORS_MAP").map_or(first, |m| {
        let m = m.trim().to_ascii_lowercase();
        m.parse::<usize>()
            .ok()
            .filter(|&i| i < data::MAPS.len())
            .unwrap_or_else(|| {
                data::MAPS
                    .iter()
                    .position(|d| d.name.to_ascii_lowercase().contains(&m))
                    .unwrap_or(first)
            })
    });
    #[cfg(target_arch = "wasm32")]
    let shots = None::<std::path::PathBuf>;
    #[cfg(not(target_arch = "wasm32"))]
    let shots = std::env::var_os("WOW_SURVIVORS_SHOTS").map(std::path::PathBuf::from);
    if let Some(dir) = &shots {
        let _ = std::fs::create_dir_all(dir);
    }
    Some(Auto {
        class,
        trial,
        map,
        idle,
        chest,
        locale: mode.eq_ignore_ascii_case("locale"),
        fitting: mode.eq_ignore_ascii_case("fitting"),
        tabs: mode.eq_ignore_ascii_case("tabs"),
        gear: mode.eq_ignore_ascii_case("gear"),
        chest_wait: 0.0,
        opened: false,
        all,
        late,
        frames: 0,
        wait: 0.0,
        shots,
        shot_t: 3.0,
        shot_n: 0,
        log_t: 0.0,
        dir: Vec3::ZERO,
        seen: Vec::new(),
    })
}

/// The walk the autopilot steers, for [`super::hero::drive_hero`].
pub(super) fn steer(auto: &Auto) -> Vec3 {
    auto.dir
}

/// Toward the nearest gem, pushed off by every enemy close enough to bite, drifting home when
/// there is nothing to pick up.
pub(super) fn plan(
    time: Res<Time<Real>>,
    mut auto: ResMut<Auto>,
    selection: Res<Selection>,
    hero: Query<&Transform, With<Hero>>,
    gems: Query<&Transform, (With<Gem>, Without<Hero>)>,
    foes: Query<(&Transform, &Enemy), Without<Hero>>,
    caches: Query<&Transform, With<super::chest::BossChest>>,
) {
    if auto.trial.staged() {
        if selection.is_changed() {
            auto.dir = Vec3::ZERO;
        }
        return;
    }
    let Some(hero) = hero.single().ok().filter(|_| !auto.idle) else {
        auto.dir = Vec3::ZERO;
        return;
    };
    let at = hero.translation;
    if auto.trial == Trial::Pace {
        if let Some(c) = caches
            .iter()
            .min_by_key(|c| (flat(c.translation - at).length() * 10.) as u32)
        {
            auto.dir = flat(c.translation - at).normalize_or_zero();
            return;
        }
    }
    if auto.chest {
        auto.dir = Vec3::ZERO;
        return;
    }
    let mut want = gems
        .iter()
        .map(|t| flat(t.translation - at))
        .filter(|d| d.length() < 30.0)
        .min_by(|a, b| a.length().total_cmp(&b.length()))
        .map_or(Vec3::ZERO, |d| d.normalize_or_zero());
    if want == Vec3::ZERO {
        let a = time.elapsed_secs() * 0.35;
        want = Vec3::new(a.cos(), 0.0, a.sin()) * 0.5;
        let map = selection.map_def();
        let home = flat(super::hero::arena(map) - at);
        if home.length() > (map.leash * 0.5).min(40.0) {
            want += home.normalize();
        }
    }
    let mut away = Vec3::ZERO;
    for (t, e) in &foes {
        if e.dead {
            continue;
        }
        let d = flat(at - t.translation);
        let len = d.length();
        let reach = 7.0 + e.radius;
        if len < reach && len > 0.01 {
            away += d / len * (reach - len) / reach * 3.0;
        }
    }
    auto.dir = (want + away).normalize_or_zero();
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut auto: ResMut<Auto>,
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    mut selection: ResMut<Selection>,
    mut run: ResMut<Run>,
    mut offer: ResMut<Offer>,
    mut rng: ResMut<Rng>,
    loading: Res<crate::loading_screen::LoadingScreen>,
    heroes: Query<(), With<Hero>>,
    enemies: Query<&Enemy>,
    mut opened: MessageReader<super::chest::BossChestOpened>,
    mut exit: MessageWriter<AppExit>,
    mut mode: ResMut<super::menu::DifficultyPick>,
) {
    let dt = time.delta_secs();
    if phase.is_changed() {
        auto.wait = 0.;
    }
    auto.wait += dt;
    for event in opened.read() {
        auto.opened = true;
        info!(
            "survivors auto: opened {} map={} at {:?}, hp={}",
            event.boss, event.map, event.pos, run.hp
        );
    }
    if auto.chest && *phase.get() == Phase::Playing && auto.opened && run.pending_chests == 0 {
        auto.chest_wait += dt;
        if auto.chest_wait > 9.0 {
            info!(
                "survivors auto: smoke done level={} kills={} queued={}/{}",
                run.level, run.boss_kills, run.pending_levels, run.pending_chests
            );
            exit.write(AppExit::Success);
        }
    }
    auto.frames += 1;
    match phase.get() {
        Phase::Menu => {
            if selection.map != auto.map {
                selection.map = auto.map;
                selection.version += 1;
                auto.wait = 0.0;
            } else if selection.class != Some(auto.class) {
                selection.class = Some(auto.class);
                selection.looks.clear();
                selection.look = None;
                selection.version += 1;
                auto.wait = 0.0;
            } else if heroes.is_empty() || loading.covering() {
                auto.wait = 0.0;
            } else if auto.wait > 2.0 && auto.wait < 3.0 {
                auto.capture_once(&mut commands, "menu".into());
            } else if !auto.fitting
                && !auto.tabs
                && !auto.gear
                && auto.trial != Trial::Perks
                && auto.wait > (if auto.locale { 5.0 } else { 3.0 })
                && hud::start_run(&mut run, &mut selection)
            {
                info!(
                    "survivors auto: run begins as {} at {}",
                    run.class.name,
                    selection.map_def().name
                );
                if let Some(diff) = crate::webenv::var("WOW_SURVIVORS_DIFFICULTY") {
                    mode.0 = diff;
                }
                if auto.trial.staged() {
                    run.immune_t = 10000.;
                    if auto.trial.final_only() {
                        run.elapsed = data::VICTORY_SECS;
                        run.bosses = 4;
                        run.rings = 5;
                    }
                }
                if auto.all {
                    for key in run.class.pool {
                        if !run.abilities.iter().any(|o| o.def.key == *key) {
                            run.abilities.push(super::Owned {
                                affixes: Default::default(),
                                def: data::ability(key),
                                level: 1,
                                cd: 0.5,
                            });
                        }
                    }
                }
                if auto.chest {
                    run.elapsed = super::gear::loot_table::TIMES[0] as f32;
                    run.level = 4;
                    run.starting_health = 0.25;
                    run.immune_t = 60.0;
                    run.rings = 1;
                }
                if auto.late {
                    for o in &mut run.abilities {
                        o.level = data::MAX_ABILITY_LEVEL;
                    }
                    run.elapsed = data::VICTORY_SECS * 2.0 / 3.0;
                    run.bosses = 3;
                    run.rings = 4;
                }
                next.set(Phase::Playing);
                auto.wait = 0.0;
            }
        }
        Phase::LevelUp => {
            // After the deal-in, so the shot shows the cards settled.
            if auto.wait > 1.2 && auto.chest {
                auto.capture_once(&mut commands, format!("offer-{:?}", offer.kind));
            } else if auto.wait > 1.2 && (run.level <= 3 || run.level == 10) {
                auto.capture_once(&mut commands, format!("levelup-{}", run.level));
            }
            if auto.trial == Trial::Hand {
                return;
            }
            if auto.wait
                > if auto.trial == Trial::Campaign {
                    0.18
                } else if auto.trial == Trial::Endless || auto.trial == Trial::Pace {
                    0.32
                } else {
                    1.6
                }
            {
                let n = offer.len().max(1);
                let i = (rng.range(0.0, n as f32) as usize).min(n - 1);
                hud::pick(i, &mut run, &mut offer, &mut rng, &mut next);
                auto.wait = 0.0;
            }
        }
        Phase::GameOver => {
            if auto.wait > 1.5 {
                auto.capture_once(&mut commands, "over".into());
            }
            if auto.trial != Trial::Off && auto.wait > 2.2 {
                info!("survivors auto: settled victory={} bosses={} regions={} floor={} packs={} gold={} marks={} earned_xp={} pets={} queue={}/{}",run.won,run.boss_kills,run.journey.regions,run.journey.floor,run.journey.packs,run.journey.gold,run.journey.marks,run.journey.floor_xp,run.journey.pet_pickups,run.pending_levels,run.pending_chests);
                exit.write(AppExit::Success);
            } else if auto.wait > 6.0 {
                next.set(Phase::Menu);
                auto.wait = 0.0;
            }
        }
        Phase::Cleared | Phase::Portal if auto.trial != Trial::Off => {
            if auto.wait > 0.85 && run.journey.cleared {
                let name = format!("region-{:02}-{:?}", run.journey.zone + 1, phase.get());
                auto.capture_once(&mut commands, name);
            }
        }
        _ => auto.wait = 0.0,
    }

    auto.log_t -= dt;
    if auto.log_t <= 0.0 && *phase.get() != Phase::Menu {
        auto.log_t = 10.0;
        let fps = auto.frames as f32 / 10.0;
        auto.frames = 0;
        let alive = enemies.iter().filter(|e| !e.dead).count();
        let build: Vec<String> = run
            .abilities
            .iter()
            .map(|o| format!("{}:{}", o.def.key, o.level))
            .chain(run.passives.iter().map(|(p, l)| format!("{}:{}", p.key, l)))
            .collect();
        info!(
            "survivors auto: {:?} t={:.0}s fps={fps:.0} alive={alive} level={} hp={:.0} kills={} damage={:.0} build=[{}]",
            phase.get(),
            run.elapsed,
            run.level,
            run.hp,
            run.kills,
            run.damage_done,
            build.join(" ")
        );
    }

    if let Some(dir) = auto.shots.clone() {
        auto.shot_t -= dt;
        if auto.shot_t <= 0.0 {
            auto.shot_t = match auto.trial {
                Trial::Campaign | Trial::Pace => 50.,
                _ => 6.,
            };
            auto.shot_n += 1;
            let path = dir.join(format!("shot-{:03}.png", auto.shot_n));
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path));
        }
    }
}

/// Keep the chest visible before walking to it. No fabricated loot, levels or picks.
#[allow(clippy::type_complexity)]
pub(super) fn chest_smoke(
    mut auto: ResMut<Auto>,
    mut commands: Commands,
    time: Res<Time>,
    mut hero: Query<&mut Transform, (With<Hero>, Without<Enemy>, Without<super::chest::BossChest>)>,
    mut enemies: Query<(&mut Transform, &mut Enemy), Without<super::chest::BossChest>>,
    chests: Query<&Transform, With<super::chest::BossChest>>,
    mut staged: Local<bool>,
) {
    if !auto.chest || auto.opened {
        return;
    }
    let Ok(mut player) = hero.single_mut() else {
        return;
    };
    if !*staged {
        if let Some((mut tf, mut enemy)) = enemies.iter_mut().find(|(_, e)| e.boss && !e.dead) {
            enemy.hp = 1.0;
            enemy.speed = 0.0;
            enemy.xp = 0;
            tf.translation = player.translation + Vec3::NEG_Z * 8.0;
            *staged = true;
        }
    }
    if let Some(chest) = chests.iter().next() {
        auto.chest_wait += time.delta_secs();
        if auto.chest_wait > 3.8 {
            auto.capture_once(&mut commands, "chest".into());
        }
        if auto.chest_wait > 4.8 {
            let dir = flat(chest.translation - player.translation).normalize_or_zero();
            player.translation += dir * 7.0 * time.delta_secs();
        }
    }
}

/// Exercise the actual release-to-click menu and the pause buttons in the same process.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn locale_smoke(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut auto: ResMut<Auto>,
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    selection: Res<Selection>,
    locale: Res<super::i18n::Locale>,
    mut widgets: Query<(
        &mut Interaction,
        Option<&super::menu::MenuAction>,
        Option<&hud::UiAction>,
    )>,
    loading: Res<crate::loading_screen::LoadingScreen>,
    mut step: Local<u8>,
    mut elapsed: Local<f32>,
    mut exit: MessageWriter<AppExit>,
) {
    if !auto.locale {
        return;
    }
    *elapsed += time.delta_secs();
    match (*phase.get(), *step) {
        (Phase::Menu, 0 | 1) if auto.wait > 3.0 => {
            for (mut state, action, _) in &mut widgets {
                if action == Some(&super::menu::MenuAction::Language) {
                    *state = if *step == 0 {
                        Interaction::Pressed
                    } else {
                        Interaction::Hovered
                    };
                    *step += 1;
                    break;
                }
            }
        }
        (Phase::Menu, 2) if auto.wait > 4.3 => {
            auto.capture_once(&mut commands, "menu-toggled".into());
            info!(
                "survivors auto: menu language {:?} class={:?} look={:?} map={}",
                *locale, selection.class, selection.look, selection.map
            );
            *step += 1;
            *elapsed = 0.;
        }
        (Phase::Playing, 3) if !loading.covering() && *elapsed > 0.75 => {
            next.set(Phase::Paused);
            *elapsed = 0.;
            *step += 1;
        }
        (Phase::Paused, 4 | 6 | 8) if *elapsed > 1.3 => {
            auto.capture_once(&mut commands, format!("paused-{:?}", *locale));
            info!(
                "survivors auto: paused language {:?} saved {:?}",
                *locale,
                super::i18n::Locale::load()
            );
            *elapsed = 0.;
            *step += 1;
        }
        (Phase::Paused, 5 | 7) if *elapsed > 0.5 => {
            for (mut state, _, action) in &mut widgets {
                if action == Some(&hud::UiAction::Language) {
                    *state = Interaction::Pressed;
                    *step += 1;
                    *elapsed = 0.;
                    break;
                }
            }
        }
        (Phase::Paused, 9) if *elapsed > 1. => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}

/// Supply nine comma-separated ItemDisplayInfo ids and "fit-0" … "fit-8" in the corresponding
/// equipment slots of a throwaway save. Compare the same player before, during and after dressing.
pub(super) fn fitting_smoke(
    mut commands: Commands,
    mut auto: ResMut<Auto>,
    mut gear: ResMut<super::units::GearCatalog>,
    mut rig: ResMut<super::hero::CamRig>,
    player: Query<(Entity, &crate::entities::Equipment), With<Hero>>,
    mut step: Local<u8>,
    mut exit: MessageWriter<AppExit>,
) {
    if !auto.fitting {
        return;
    }
    rig.preview_yaw = Some(2.8);
    let Ok((entity, equipment)) = player.single() else {
        return;
    };
    match *step {
        0 if auto.wait > 3. => {
            let ids = crate::webenv::var("WOW_SURVIVORS_FITTING").unwrap_or_default();
            for (i, (id, inventory_type)) in ids
                .split(',')
                .zip([1, 3, 16, 5, 9, 10, 6, 7, 8])
                .enumerate()
            {
                if let Ok(display) = id.parse::<u32>() {
                    gear.0.insert(
                        format!("fit-{i}"),
                        super::units::GearVisual {
                            display,
                            inventory_type,
                            class: 4,
                            ..default()
                        },
                    );
                }
            }
        }
        1 if auto.wait > 5. => auto.capture_once(&mut commands, "dressed".into()),
        2 if auto.wait > 6. => gear.0.retain(|name, _| !name.starts_with("fit-")),
        3 if auto.wait > 8. => auto.capture_once(&mut commands, "restored".into()),
        4 if auto.wait > 9. => {
            exit.write(AppExit::Success);
        }
        _ => return,
    }
    info!(
        "survivors auto: fitting {} entity={entity:?} {equipment:?}",
        *step
    );
    *step += 1;
}

/// `:tabs` captures the live extension pages through release-to-click without editing a save.
pub(super) fn tour(
    mut cmds: Commands,
    mut auto: ResMut<Auto>,
    mut actions: Query<(&super::menu::MenuAction, &mut Interaction)>,
    mut step: Local<usize>,
    mut next: Local<f32>,
    mut exit: MessageWriter<AppExit>,
) {
    use super::menu::{ArmoryTab::*, MenuAction};
    if !auto.tabs || auto.wait < 3. || auto.wait < *next {
        return;
    }
    let targets = [
        Talents,
        Collection,
        Drops,
        Codex,
        Achievements,
        Rewards,
        Character,
    ];
    let Some(tab) = targets.get(*step / 3).copied() else {
        exit.write(AppExit::Success);
        return;
    };
    if *step % 3 == 2 {
        auto.capture_once(&mut cmds, format!("page-{tab:?}"));
        *next = auto.wait + 0.25;
    } else {
        let Some((_, mut i)) = actions
            .iter_mut()
            .find(|(a, _)| **a == MenuAction::Tab(tab))
        else {
            return;
        };
        *i = if (*step).is_multiple_of(3) {
            Interaction::Pressed
        } else {
            Interaction::Hovered
        };
        *next = auto.wait + if (*step).is_multiple_of(3) { 0. } else { 0.8 };
    }
    *step += 1;
}

/// Exercise actual release-to-click dressing and the three extension tabs in an isolated save.
#[allow(clippy::type_complexity)]
pub(super) fn gear_smoke(
    mut commands: Commands,
    mut auto: ResMut<Auto>,
    mut buttons: Query<
        (
            Option<&super::menu::MenuAction>,
            Option<&super::gear::GearAction>,
            &mut Interaction,
        ),
        With<Button>,
    >,
    mut step: Local<usize>,
    mut next: Local<f32>,
    mut exit: MessageWriter<AppExit>,
) {
    use super::gear::GearAction::*;
    use super::menu::{ArmoryTab::*, MenuAction::Tab};
    if !auto.gear || auto.wait < 3. || auto.wait < *next {
        return;
    }
    enum Action {
        Go(super::menu::MenuAction),
        Press(super::gear::GearAction),
    }
    use Action::{Go, Press};
    let steps = [
        (Go(Tab(Collection)), "collection"),
        (Press(Piece(6, 9)), "weapon"),
        (Press(Outfit(false)), "tier3"),
        (Press(Preview), "equipped"),
        (Press(Piece(2, 9)), "tier1"),
        (Press(Outfit(true)), "pinned"),
        (Press(Look), "weapon-clear"),
        (Press(Clear), "restored"),
        (Go(Tab(Drops)), "drops"),
        (Press(Zone(10)), "stratholme"),
        (Press(Zone(12)), "naxxramas"),
        (Go(Tab(Codex)), "necks"),
        (Press(Group(1)), "rings"),
        (Press(Group(2)), "trinkets"),
        (Press(Group(3)), "common"),
    ];
    let Some((button, label)) = steps.get(*step / 3) else {
        exit.write(AppExit::Success);
        return;
    };
    if *step % 3 == 2 {
        auto.capture_once(&mut commands, (*label).into());
        *next = auto.wait + 0.2;
    } else {
        let Some((_, _, mut interaction)) = buttons.iter_mut().find(|(m, g, _)| match button {
            Go(a) => *m == Some(a),
            Press(a) => *g == Some(a),
        }) else {
            return;
        };
        let press = (*step).is_multiple_of(3);
        *interaction = if press {
            Interaction::Pressed
        } else {
            Interaction::Hovered
        };
        *next = auto.wait
            + if press {
                0.
            } else if matches!(*label, "equipped" | "pinned" | "restored") {
                1.6
            } else {
                0.45
            };
    }
    *step += 1;
}
