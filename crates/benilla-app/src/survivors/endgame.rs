//! A clear is earned at the final cache, never by waiting at the clock. Offers
//! drain before the fork. Each floor has one independently settled boss round.
use super::zones::combat::{Lingering, Warning};
use super::{
    abilities::{GroundArea, PendingHits, Totem},
    chest::BossChestOpened,
    data,
    enemies::{Enemy, Loot, Spawner},
    gear::loot_table::ZONES,
    hero::{self, Hero},
    hud,
    i18n::{HudFont, Locale},
    menu::DifficultyPick,
    panel::*,
    profile::AccountSave,
    talents, touch,
    units::{self, Fx},
    zones, Notice, Phase, Run, RunEntity, Selection,
};
use crate::glue::GlueClicks;
use crate::survivors::zones::ground::Ground;
use bevy::prelude::*;

/// COT_portal01: an upright, two-sided animated portal with stone surround.
pub(super) const PORTAL: u32 = 4713;
pub(super) const FLOOR_SECONDS: f32 = 90.;

#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Journey {
    pub zone: usize,
    pub hall: Option<usize>,
    pub began: f32,
    pub kill_start: u32,
    pub boss_start: u32,
    pub cleared: bool,
    pub floor: u32,
    pub floor_began: f32,
    pub sent: bool,
    pub remaining: u8,
    pub marks: u64,
    #[serde(default)]
    pub defeated_floors: u32,
    /// Lock the premium at the difficulty actually beaten before crossing a portal.
    #[serde(default)]
    completed_bonus: u64,
    pub regions: u32,
    pub floor_xp: u32,
    pub pet_pickups: u32,
    pub slaughter: f32,
    #[serde(default)]
    pub pace: super::enemies::KillWindow,
    pub packs: u32,
}
impl Run {
    pub fn arena_index(&self) -> usize {
        self.journey
            .hall
            .unwrap_or_else(|| zones::map(self.journey.zone))
    }
    pub fn clock(&self) -> f32 {
        (self.elapsed - self.journey.began).max(0.)
    }
    pub(super) fn rules(&self) -> super::difficulty::Rules {
        let mut rules = self.difficulty.rules(self.journey.floor);
        if let Some(day) = &self.daily {
            day.apply(&mut rules);
        }
        rules
    }
    pub(super) fn coins(&mut self, n: u64) {
        if self.training || self.settlement.is_some() {
            return;
        }
        self.run_gold = self.run_gold.saturating_add(n);
    }
    fn earn_marks(&mut self, a: &mut AccountSave, n: u32) {
        let gain = (n as f32 * self.difficulty.marks()).round() as u64;
        a.marks = a.marks.saturating_add(gain);
        self.journey.marks = self.journey.marks.saturating_add(gain);
    }
}

/// Only completed encounters create permanent value. A new endless wave
/// is not a victory, and re-entering the result screen cannot pay twice.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Settlement {
    pub progress: u64,
    pub endless: u64,
    pub converted: u64,
}
impl Settlement {
    pub fn total(self) -> u64 {
        self.progress
            .saturating_add(self.endless)
            .saturating_add(self.converted)
    }
}
impl Run {
    fn region_bonus(&self) -> u64 {
        let bosses = u64::from(self.boss_kills.saturating_sub(self.journey.boss_start));
        let rate = [0, 25, 60, 100, 150, 225][self.difficulty.rank() as usize];
        (12 * bosses + 100 * u64::from(self.journey.cleared)) * rate / 100
    }

    pub(super) fn payout(&self) -> Settlement {
        if self.training {
            return Settlement::default();
        }
        let bosses = u64::from(self.boss_kills);
        let clears = u64::from(self.journey.regions);
        let floors = u64::from(self.journey.defeated_floors);
        // A tier every three completed floors, bounded marginal bonus.
        let endless = floors * 30
            + (1..=10)
                .map(|i| floors.saturating_sub(i * 3) * 12)
                .sum::<u64>();
        let cap = (bosses * 18 + clears * 35 + floors * 12).min(120);
        Settlement {
            progress: (12 * bosses + 100 * clears + self.region_bonus())
                .saturating_add(self.journey.completed_bonus),
            endless,
            converted: ((60. * (self.run_gold as f64 / 120.).ln_1p()).floor() as u64).min(cap),
        }
    }

    fn settle(&mut self, a: &mut AccountSave) {
        if self.training || self.settlement.is_some() {
            return;
        }
        let payout = self.payout();
        a.gold = a.gold.saturating_add(payout.total());
        self.settlement = Some(payout);
    }
}
fn settle(mut run: ResMut<Run>, mut a: ResMut<AccountSave>) {
    run.settle(&mut a);
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(OnEnter(Phase::GameOver), settle);
    app.add_systems(OnEnter(Phase::Cleared), (super::pause, show_choice))
        .add_systems(OnExit(Phase::Cleared), remove_overlay)
        .add_systems(OnEnter(Phase::Portal), (super::unpause, open_gate))
        .add_systems(OnExit(Phase::Portal), remove_overlay)
        .add_systems(
            Update,
            (
                choose
                    .after(hud::keys)
                    .run_if(in_state(Phase::Cleared))
                    .run_if(super::privacy::visible),
                extract
                    .after(hero::hero_vitals)
                    .after(super::cards::animate_cards),
                travel
                    .run_if(super::privacy::visible)
                    .after(hero::drive_hero)
                    .before(hero::follow_map)
                    .run_if(in_state(Phase::Portal)),
            ),
        );
}

/// Apply extraction last, including on frames that open a chest or finish a card.
fn extract(
    phase: Res<State<Phase>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut r: ResMut<Run>,
    mut next: ResMut<NextState<Phase>>,
) {
    if !matches!(phase.get(), Phase::Playing | Phase::LevelUp)
        || r.journey.floor == 0
        || r.finale.is_some()
        || r.won
        || r.dead_t.is_some()
        || r.hp <= 0.
        || !keys.just_pressed(KeyCode::Escape)
    {
        return;
    }
    r.won = true;
    next.set(Phase::GameOver);
    info!(
        "survivors: extraction floor {} gold={} marks={} XP={}",
        r.journey.floor, r.run_gold, r.journey.marks, r.journey.floor_xp
    );
}

fn opened(r: &mut Run, a: &mut AccountSave, event: &BossChestOpened) {
    let z = r.journey.zone;
    if r.journey.hall == Some(event.map) {
        r.earn_marks(a, 12);
        r.coins(55);
        return;
    }
    if zones::index(event.map) != Some(z) {
        return;
    }
    if ZONES[z].bosses[..4].iter().any(|b| b.0 == event.boss) {
        r.earn_marks(a, 4);
        r.coins(15);
    }
}

fn floor_gold(floor: u32) -> u64 {
    100 + u64::from(floor) * 25
}

pub(super) fn purse_gold(r: &Run) -> u64 {
    55 + if r.journey.floor > 0 {
        floor_gold(r.journey.floor)
    } else {
        0
    }
}

/// The purse is a row like any other. Continuing to another floor must not
/// award the floor a second time, and extracting must not forfeit its bonus.
pub(super) fn claim_purse(r: &mut Run, a: &mut AccountSave) {
    r.coins(55);
    r.earn_marks(a, 12);
    award_floor(r, a);
}

pub(super) fn finish_cache(r: &mut Run, a: &mut AccountSave) {
    r.won = true;
    if r.journey.cleared || r.journey.floor > 0 {
        return;
    }
    let z = r.journey.zone;
    r.journey.cleared = true;
    r.journey.regions += 1;
    if r.daily.is_none() && r.journey.hall.is_none() {
        zones::clear(a, z, r.difficulty);
    }
    info!(
        "survivors: cleared {} at {} ({})",
        ZONES[z].key,
        r.clock(),
        r.difficulty.key()
    );
}
pub(super) fn credit_cache(
    mut r: ResMut<Run>,
    mut a: ResMut<AccountSave>,
    mut events: MessageReader<BossChestOpened>,
) {
    for e in events.read() {
        opened(&mut r, &mut a, e);
    }
}

pub(super) fn after_offers(r: &Run) -> Phase {
    if r.journey.cleared && r.journey.floor == 0 {
        Phase::Cleared
    } else {
        Phase::Playing
    }
}

fn award_floor(r: &mut Run, a: &mut AccountSave) {
    let f = r.journey.floor;
    if f > 0 {
        r.journey.defeated_floors = r.journey.defeated_floors.saturating_add(1);
        let xp = ((120. + 20. * f as f32) * r.difficulty.drops()).round() as u32;
        talents::award(a, xp);
        r.journey.floor_xp = r.journey.floor_xp.saturating_add(xp);
        r.coins(floor_gold(f));
        r.earn_marks(a, 10 + 2 * f.min(1000));
    }
}
pub(super) fn next_floor(r: &mut Run, a: &mut AccountSave) {
    let j = &mut r.journey;
    j.floor = j.floor.saturating_add(1);
    j.floor_began = r.elapsed;
    j.sent = false;
    j.remaining = if j.floor >= 3 { 2 } else { 1 };
    a.endless_best_floor = a.endless_best_floor.max(j.floor);
    r.won = false;
    let n = j.floor;
    r.banners.push_front((Notice::Floor(n), 2.2));
    info!(
        "survivors: floor {n}, gold={} marks={} floor_xp={}",
        r.run_gold, r.journey.marks, r.journey.floor_xp
    );
}

/// A timeout and the last kill in the same frame still grant only one payout.
pub(super) fn rounds(
    mut commands: Commands,
    mut r: ResMut<Run>,
    mut a: ResMut<AccountSave>,
    mut deaths: MessageReader<Loot>,
    mut enemies: Query<(Entity, &mut Enemy)>,
) {
    let kills = deaths.read().filter(|l| l.boss).count();
    if r.journey.floor == 0 || r.dead_t.is_some() || r.hp <= 0. || !r.journey.sent {
        return;
    }
    r.journey.remaining = r.journey.remaining.saturating_sub(kills.min(2) as u8);
    // The final kill outranks a simultaneous timeout. Its chest owns this
    // floor until the player has collected the loot and chosen a route.
    if r.finale.is_some() || r.won {
        return;
    }
    if r.journey.remaining == 0 || r.elapsed - r.journey.floor_began >= FLOOR_SECONDS {
        let before = r.rules();
        if r.journey.remaining == 0 {
            award_floor(&mut r, &mut a);
        }
        next_floor(&mut r, &mut a);
        let after = r.rules();
        // Carry over the current wave at the new floor's strength. Preserve
        // each creature's health fraction, buffs and debuffs across the change.
        for (e, mut en) in &mut enemies {
            if en.dead {
                continue;
            }
            if en.boss {
                commands.entity(e).try_despawn();
                continue;
            }
            if !en.orb() {
                en.hp *= after.hp / before.hp;
                en.max_hp *= after.hp / before.hp;
            }
            en.damage *= after.damage / before.damage;
            en.speed *= after.speed / before.speed;
        }
    }
}

#[derive(Component)]
struct Overlay;
#[derive(Component)]
struct Gate;
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Route {
    Victory,
    Endless,
    Expedition,
    Cross,
}

type ClearScreen = Or<(With<Overlay>, With<Gate>)>;
type CombatActors = Or<(
    With<Enemy>,
    With<GroundArea>,
    With<Totem>,
    With<Warning>,
    With<Lingering>,
)>;

/// Run once on the killing frame, before any remaining timed damage resolves.
pub(super) fn secure_arena(
    mut commands: Commands,
    actors: Query<(Entity, Option<&Enemy>), CombatActors>,
    mut hits: ResMut<PendingHits>,
    mut run: ResMut<Run>,
) {
    for (e, enemy) in &actors {
        if !enemy.is_some_and(|en| en.dead && en.boss) {
            commands.entity(e).try_despawn();
        }
    }
    run.retaliations.clear();
    run.projections.clear();
    run.returning.clear();
    hits.0.clear();
    run.hp = run.hp.max(1.);
}

fn remove_overlay(mut commands: Commands, roots: Query<Entity, ClearScreen>) {
    for e in &roots {
        commands.entity(e).try_despawn();
    }
}

// The mobile modal canvas is at least 1040 units wide within the insets.
// Keep the HUD scale unchanged behind the choice, and enlarge only this panel.
const CHOICE_WIDTH: f32 = 666.;
const CHOICE_HEIGHT: f32 = 398.;
const PHONE_ZOOM: f32 = 1.54;
const PHONE_BUTTON: f32 = 82.;

fn show_choice(
    mut commands: Commands,
    ui: Res<touch::TouchUi>,
    r: Res<Run>,
    a: Res<AccountSave>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    enemies: Query<Entity, CombatActors>,
    mut hits: ResMut<PendingHits>,
    hero: Query<Entity, With<Hero>>,
    mut fx: Fx,
) {
    let t = Theme::new(*lang, &fonts);
    for e in &enemies {
        commands.entity(e).try_despawn();
    }
    hits.0.clear();
    if let Ok(e) = hero.single() {
        fx.cast(e, 642, &[e], None);
    }
    let z = r.journey.zone;
    let next = ZONES.get(z + 1).filter(|_| r.daily.is_none());
    let phone = ui.mobile_layout();
    commands
        .spawn((
            Overlay,
            hud::ScreenPart::Popup,
            Interaction::default(),
            bevy::ui::FocusPolicy::Block,
            GlobalZIndex(850),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0., 0., 0., 0.67)),
        ))
        .with_children(|root| {
            root.spawn(frame(
                Node {
                    width: px(CHOICE_WIDTH),
                    height: px(if next.is_some() { CHOICE_HEIGHT } else { 339. }),
                    ..default()
                },
                GOLD,
                DARK,
            ))
            .insert(UiTransform::from_scale(Vec2::splat(if phone {
                PHONE_ZOOM
            } else {
                1.
            })))
            .with_children(|p| {
                t.center(
                    p,
                    at(24., 18., 616., 30.),
                    format!(
                        "{}   ·   {}",
                        lang.text(ZONES[z].name.0, ZONES[z].name.1),
                        r.daily
                            .as_ref()
                            .map(|d| d.title(*lang))
                            .unwrap_or_else(|| r.difficulty.label(*lang).into())
                    ),
                    18.,
                    GOLD,
                );
                t.center(
                    p,
                    at(20., 53., 626., 64.),
                    if r.journey.floor == 0 {
                        t.t("Region cleared", "区域通关").into()
                    } else {
                        format!(
                            "{} {}  ·  {}",
                            t.t("Floor", "无尽"),
                            r.journey.floor,
                            t.t("Cleared", "已通关")
                        )
                    },
                    40.,
                    GOLD,
                );
                t.center(
                    p,
                    at(20., 124., 626., 24.),
                    format!(
                        "{} {}   ·   +{} {}   ·   {} {}",
                        r.run_gold,
                        t.t("run gold", "局内金币"),
                        r.journey.marks,
                        t.t("marks", "印记"),
                        t.t("Settle now", "现在结算可得"),
                        format!(
                            "{} {}",
                            r.payout().total(),
                            t.t("expedition coins", "远征币")
                        )
                    ),
                    17.,
                    GREEN,
                );
                line(p, at(40., 165., 586., 1.), EDGE);
                let route = |p: &mut ChildSpawnerCommands,
                             button,
                             large,
                             action,
                             label: &str,
                             compact: &str,
                             active| {
                    if phone {
                        touch::large_button(p, t, large, action, compact, active);
                    } else {
                        t.button(p, button, action, label, active);
                    }
                };
                route(
                    p,
                    at(32., 188., 287., 56.),
                    at(24., 174., 299., PHONE_BUTTON),
                    Route::Victory,
                    t.t("1    Victory & extract", "1    胜利撤离 · 结算通关"),
                    t.t("Victory & extract", "胜利撤离"),
                    false,
                );
                let first = r.journey.floor == 0;
                route(
                    p,
                    at(345., 188., 287., 56.),
                    at(341., 174., 299., PHONE_BUTTON),
                    Route::Endless,
                    if first {
                        t.t("2    Continue into Endless", "2    继续挑战 · 进入无尽模式")
                    } else {
                        t.t("2    Next floor", "2    继续挑战 · 无尽下一层")
                    },
                    if first {
                        t.t("Start Endless", "原地无尽")
                    } else {
                        t.t("Next floor", "无尽下一层")
                    },
                    true,
                );
                t.center(
                    p,
                    at(22., 258., 622., if phone { 36. } else { 48. }),
                    if phone {
                        t.t(
                            "Keep your build and rewards when you continue.",
                            "继续挑战会保留本局构筑与收益。",
                        )
                    } else {
                        t.t(
                            "Keep your build. In Endless, press Esc to extract with all earnings.",
                            "保留本局构筑。无尽中按 Esc 随时撤离，带走全部收益。",
                        )
                    },
                    if phone { 18. } else { 15. },
                    PALE,
                );
                if let Some(dest) = next {
                    let name = lang.text(dest.name.0, dest.name.1);
                    let mode = if r.difficulty.playable(&a, z + 1) {
                        r.difficulty
                    } else {
                        default()
                    };
                    route(
                        p,
                        at(61., 324., 542., 44.),
                        at(24., 296., 616., PHONE_BUTTON),
                        Route::Expedition,
                        &format!(
                            "{}   ·   {name}   /   {}",
                            t.t("3    Open expedition gate", "3    开启远征传送门"),
                            mode.label(*lang)
                        ),
                        &format!(
                            "{} · {name} / {}",
                            t.t("Expedition", "远征传送门"),
                            mode.label(*lang)
                        ),
                        false,
                    );
                }
            });
        });
}

fn choose(
    keys: Res<ButtonInput<KeyCode>>,
    clicks: Res<GlueClicks>,
    buttons: Query<(Entity, &Route)>,
    mut r: ResMut<Run>,
    mut a: ResMut<AccountSave>,
    mut next: ResMut<NextState<Phase>>,
) {
    let action = buttons
        .iter()
        .find_map(|(e, b)| clicks.hit(e).then_some(*b))
        .or_else(|| {
            [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
                .iter()
                .position(|k| keys.just_pressed(*k))
                .map(|i| [Route::Victory, Route::Endless, Route::Expedition][i])
        });
    match action {
        Some(Route::Victory) => next.set(Phase::GameOver),
        Some(Route::Endless) => {
            next_floor(&mut r, &mut a);
            r.immune_t = r.immune_t.max(2.);
            next.set(Phase::Playing);
        }
        Some(Route::Expedition) if r.daily.is_none() && r.journey.zone + 1 < ZONES.len() => {
            next.set(Phase::Portal)
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn open_gate(
    mut commands: Commands,
    mut r: ResMut<Run>,
    hero: Query<&Transform, With<Hero>>,
    world: Ground,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    rig: Res<hero::CamRig>,
) {
    let Ok(h) = hero.single() else { return };
    let center = hero::arena(&data::MAPS[zones::map(r.journey.zone)]);
    let mut p = h.translation + Quat::from_rotation_y(rig.yaw) * Vec3::NEG_Z * 7.;
    if hero::reach(center, p) > data::MAPS[zones::map(r.journey.zone)].leash {
        p = h.translation + units::flat(center - h.translation).normalize_or_zero() * 7.;
    }
    p.y = world.terrain_height_under(p).unwrap_or(h.translation.y);
    // Face the player even if the entrance had to move away from the leash.
    // A normal two-second fade would still be hiding the gate as you reach it.
    let arrival = crate::entities::Arrival(-benilla_world::model_fade::APPEAR_FADE_SECS);
    let facing = Quat::from_rotation_y(units::yaw_toward(h.translation - p));
    let gate = units::spawn_object(&mut commands, r.guid(), PORTAL, 0.18, p);
    commands.entity(gate).insert((
        Gate,
        arrival,
        Transform::from_translation(p).with_rotation(facing),
    ));
    let glow = units::spawn_object(&mut commands, r.guid(), 426, 1.75, p + Vec3::Y * 1.6);
    commands.entity(glow).insert((Gate, arrival));
    let t = Theme::new(*lang, &fonts);
    let name = ZONES[r.journey.zone + 1].name;
    commands
        .spawn((
            Overlay,
            GlobalZIndex(760),
            Node {
                position_type: PositionType::Absolute,
                top: percent(72),
                width: percent(100),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn(frame(
                Node {
                    width: px(512),
                    height: px(104),
                    ..default()
                },
                GOLD,
                DARK,
            ))
            .with_children(|p| {
                t.center(
                    p,
                    at(8., 4., 494., 32.),
                    t.t(
                        "Walk through the gate   ·   Esc to return",
                        "走进传送门继续远征   ·   Esc 返回",
                    ),
                    16.,
                    PALE,
                );
                t.button(
                    p,
                    at(66., 44., 378., 44.),
                    Route::Cross,
                    format!("{}   {}", t.t("Enter", "前往"), lang.text(name.0, name.1)),
                    true,
                );
            });
        });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn travel(
    mut commands: Commands,
    mut r: ResMut<Run>,
    mut a: ResMut<AccountSave>,
    mut sel: ResMut<Selection>,
    mut pick: ResMut<DifficultyPick>,
    keys: Res<ButtonInput<KeyCode>>,
    clicks: Res<GlueClicks>,
    buttons: Query<(Entity, &Route)>,
    mut next: ResMut<NextState<Phase>>,
    hero: Query<&Transform, With<Hero>>,
    gates: Query<&Transform, With<Gate>>,
    old: Query<Entity, (With<RunEntity>, Without<Hero>, Without<Gate>)>,
    mut spawner: ResMut<Spawner>,
    mut clock: ResMut<Time<Virtual>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        next.set(Phase::Cleared);
        return;
    }
    let near = hero.single().is_ok_and(|h| {
        gates
            .iter()
            .any(|g| hero::reach(g.translation, h.translation) <= 2.2)
    });
    if !near
        && !keys.just_pressed(KeyCode::Enter)
        && !buttons
            .iter()
            .any(|(e, b)| *b == Route::Cross && clicks.hit(e))
    {
        return;
    }
    let z = r.journey.zone + 1;
    if z >= ZONES.len() || !zones::unlocked(&a, z) {
        return;
    }
    for e in &old {
        commands.entity(e).try_despawn();
    }
    *spawner = default();
    sel.map = zones::map(z);
    sel.stage = sel.map;
    sel.version += 1;
    a.active_map = sel.map;
    r.journey.completed_bonus = r.journey.completed_bonus.saturating_add(r.region_bonus());
    if !r.difficulty.playable(&a, z) {
        r.difficulty = default();
    }
    pick.0 = r.difficulty.key().into();
    clock.set_relative_speed(r.difficulty.speed());
    let rate = r.difficulty.drops();
    for k in ["gear_drop", "talent_xp"] {
        r.bonuses.nums.insert(k.into(), rate);
    }
    talents::start_region(&mut r);
    r.hunt = default();
    r.journey.zone = z;
    r.journey.floor = 0;
    r.journey.remaining = 0;
    r.journey.sent = false;
    r.journey.began = r.elapsed;
    r.journey.kill_start = r.kills;
    r.journey.boss_start = r.boss_kills;
    r.journey.cleared = false;
    r.journey.slaughter = 0.;
    r.won = false;
    r.bosses = 0;
    r.rings = 0;
    r.hp = r.stats().max_hp;
    r.immune_t = 3.;
    r.banners.clear();
    info!(
        "survivors: expedition to {} with {} skills via {}",
        ZONES[z].key,
        r.abilities.len(),
        if near { "walk" } else { "control" }
    );
    next.set(Phase::Playing);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_afk_income_bounded_log_conversion_and_once_only_settlement() {
        let mut r = Run {
            elapsed: 60_000.,
            kills: 200000,
            ..default()
        };
        r.coins(u64::MAX);
        r.coins(1);
        assert_eq!(r.payout(), Settlement::default());
        r.boss_kills = 1;
        assert_eq!(
            r.payout(),
            Settlement {
                progress: 12,
                endless: 0,
                converted: 18
            }
        );
        r.boss_kills = 5;
        r.journey.cleared = true;
        r.journey.regions = 1;
        let [a, b, c, d, e] = [0, 120, 240, 360, u64::MAX].map(|n| {
            r.run_gold = n;
            r.payout().converted
        });
        assert_eq!((a, b, c, d, e), (0, 41, 65, 83, 120));
        assert!(b - a > c - b && c - b > d - c);
        let mut wallet = AccountSave {
            gold: 19,
            ..default()
        };
        r.training = true;
        r.settle(&mut wallet);
        assert_eq!(wallet.gold, 19);
        r.training = false;
        r.settle(&mut wallet);
        r.settle(&mut wallet);
        assert_eq!(wallet.gold, 19 + 160 + 120);
        assert_eq!(r.settlement.unwrap().total(), 280);
        let mut new = Run {
            boss_kills: 1,
            ..default()
        };
        wallet.gold = u64::MAX - 2;
        new.settle(&mut wallet);
        assert_eq!(wallet.gold, u64::MAX);
    }
    #[test]
    fn heroic_rates_survive_a_lower_rank_portal_and_only_defeated_floors_pay() {
        use crate::survivors::difficulty::Difficulty;
        let mut r = Run {
            boss_kills: 5,
            ..default()
        };
        r.journey.cleared = true;
        r.journey.regions = 1;
        let rates: Vec<_> = Difficulty::all()
            .map(|d| {
                r.difficulty = d;
                r.payout().progress
            })
            .collect();
        assert_eq!(rates, [160, 200, 256, 320, 400, 520, 520]);
        r.journey.completed_bonus = r.region_bonus();
        r.journey.boss_start = 5;
        r.journey.cleared = false;
        r.difficulty = default();
        r.boss_kills += 1;
        assert_eq!(r.payout().progress, 532);
        r.journey.floor = 18;
        assert_eq!(r.payout().endless, 0);
        let earned = [1, 3, 4, 6, 7].map(|n| {
            r.journey.defeated_floors = n;
            r.payout().endless
        });
        assert_eq!(earned, [30, 90, 132, 216, 270]);
    }

    #[test]
    fn the_fork_after_loot_fits_the_mobile_safe_area_with_thumb_sized_buttons() {
        for (w, h) in [
            (568., 320.),
            (667., 375.),
            (874., 402.),
            (932., 430.),
            (1024., 768.),
        ] {
            let size = Vec2::new(w, h);
            let safe = touch::safe_area(size);
            let zoom = touch::modal_scale(size) * PHONE_ZOOM;
            assert!(CHOICE_WIDTH * zoom <= safe.width() && CHOICE_HEIGHT * zoom <= safe.height());
            assert!(PHONE_BUTTON * zoom >= 52.);
        }
    }

    #[test]
    fn cache_is_required_for_a_clear_and_continuation_preserves_the_run() {
        let mut a = AccountSave::default();
        let mut r = Run {
            elapsed: 610.,
            bosses: 5,
            boss_kills: 5,
            level: 39,
            ..default()
        };
        let mut event = BossChestOpened {
            map: zones::map(1),
            boss: ZONES[0].bosses[4].0,
            pos: Vec3::ZERO,
        };
        opened(&mut r, &mut a, &event);
        assert!(!r.won && !r.journey.cleared);
        assert_eq!(after_offers(&r), Phase::Playing);
        event.map = zones::map(0);
        event.boss = ZONES[0].bosses[3].0;
        opened(&mut r, &mut a, &event);
        assert_eq!((r.run_gold, a.gold, a.marks), (15, 0, 4));
        assert!(!r.won && !r.journey.cleared);
        event.boss = ZONES[0].bosses[4].0;
        opened(&mut r, &mut a, &event);
        assert_eq!((r.run_gold, a.gold, a.marks), (15, 0, 4));
        assert!(!r.won);
        claim_purse(&mut r, &mut a);
        finish_cache(&mut r, &mut a);
        assert!(r.won && r.journey.cleared && zones::unlocked(&a, 1));
        assert_eq!(after_offers(&r), Phase::Cleared);
        next_floor(&mut r, &mut a);
        assert_eq!((r.level, r.journey.floor, r.journey.floor_xp), (39, 1, 0));
        assert_eq!((r.run_gold, a.gold, a.marks), (70, 0, 16));
        opened(&mut r, &mut a, &event);
        assert_eq!(r.journey.regions, 1);
        assert_eq!(after_offers(&r), Phase::Playing);
        assert!(!r.won);
    }
    #[test]
    fn defeated_floors_pay_once_and_a_timeout_only_advances_the_wave() {
        let mut a = AccountSave::default();
        let mut r = Run::default();
        next_floor(&mut r, &mut a);
        let mut app = App::new();
        app.add_message::<Loot>()
            .insert_resource(a)
            .insert_resource(r)
            .add_systems(Update, rounds);
        let kill = Loot {
            pos: Vec3::ZERO,
            xp: 0,
            boss: true,
            elite: false,
            name: ZONES[0].bosses[4].0,
        };
        for (elapsed, killed, expected) in
            [(0., 1, 2), (90., 1, 3), (1., 1, 3), (2., 1, 4), (90., 0, 5)]
        {
            let mut r = app.world_mut().resource_mut::<Run>();
            r.journey.sent = true;
            r.elapsed = r.journey.floor_began + elapsed;
            for _ in 0..killed {
                app.world_mut().write_message(kill);
            }
            app.update();
            app.update();
            assert_eq!(app.world().resource::<Run>().journey.floor, expected);
        }
        let r = app.world().resource::<Run>();
        let a = app.world().resource::<AccountSave>();
        assert_eq!(r.journey.remaining, 2);
        assert_eq!(
            (r.journey.floor_xp, r.journey.defeated_floors, r.run_gold),
            (480, 3, 450)
        );
        assert_eq!(
            (a.shared_talent_points, a.talent_xp, a.gold, a.marks),
            (4, 80, 0, 42)
        );
        assert_eq!(
            AccountSave::from_json(&a.to_json().unwrap())
                .unwrap()
                .endless_best_floor,
            5
        );
    }
    #[test]
    fn last_kill_at_timeout_clears_the_arena_and_waits_for_the_player() {
        use crate::survivors::{
            abilities::tests::{battle, enemy},
            chest::{self, BossChest},
            enemies::{self, Rank},
        };
        let mut r = Run::default();
        r.journey.floor = 3;
        r.journey.sent = true;
        r.journey.remaining = 2;
        r.elapsed = FLOOR_SECONDS;
        let mut app = battle(r);
        let add = enemy(&mut app, Vec3::X, Rank::Elite);
        app.add_systems(
            Update,
            (
                enemies::drop_loot,
                secure_arena.run_if(chest::in_finale),
                rounds,
            )
                .chain(),
        );
        for i in [4, 3] {
            app.world_mut().write_message(Loot {
                pos: Vec3::ZERO,
                xp: 50,
                boss: true,
                elite: false,
                name: ZONES[0].bosses[i].0,
            });
        }
        app.update();
        assert!(app.world().get_entity(add).is_err());
        let r = app.world().resource::<Run>();
        assert_eq!(
            (r.journey.floor, r.journey.remaining, r.pending_levels),
            (3, 0, 0)
        );
        assert_eq!(r.finale, Some(chest::Finale::Approach));
        let chest = app
            .world_mut()
            .query::<&BossChest>()
            .single(app.world())
            .unwrap();
        assert!(chest.lord);
        assert_eq!(chest.boss, ZONES[0].bosses[4].0);
        assert_eq!(app.world().resource::<AccountSave>().gold, 0);
    }

    #[test]
    fn existing_elites_scale_with_the_floor_without_healing_lost_health() {
        use crate::survivors::enemies::{spawn_enemy, Rank};
        let mut app = App::new();
        let mut a = AccountSave::default();
        let mut r = Run {
            elapsed: 603.,
            ..default()
        };
        next_floor(&mut r, &mut a);
        r.journey.sent = true;
        let mob = spawn_enemy(
            &mut app.world_mut().commands(),
            &mut r,
            &data::roster(zones::map(0)).enemies[0],
            Vec3::ZERO,
            Vec3::Z,
            Rank::Elite,
        );
        app.world_mut().flush();
        let (hp, dmg, speed) = {
            let mut en = app.world_mut().get_mut::<Enemy>(mob).unwrap();
            en.bolster();
            en.hp = en.max_hp * 0.3;
            (en.max_hp, en.damage, en.speed)
        };
        r.elapsed += FLOOR_SECONDS;
        app.add_message::<Loot>()
            .insert_resource(a)
            .insert_resource(r)
            .add_systems(Update, rounds);
        app.update();
        let en = app.world().get::<Enemy>(mob).unwrap();
        assert_eq!(en.bolstered, 1);
        assert!((en.hp / en.max_hp - 0.3).abs() < 1e-5);
        assert!((en.max_hp / hp - 1.35).abs() < 1e-5);
        assert!((en.damage / dmg - 1.44 / 1.22).abs() < 1e-5);
        assert!((en.speed / speed - 1.08 / 1.04).abs() < 1e-5);
    }

    #[test]
    fn escape_preserves_earnings_inside_or_outside_the_hand() {
        for p in [Phase::LevelUp, Phase::Playing] {
            let mut app = App::new();
            let mut keys = ButtonInput::default();
            keys.press(KeyCode::Escape);
            let mut r = Run::default();
            r.journey.floor = 5;
            r.run_gold = 500;
            app.insert_resource(r)
                .insert_resource(keys)
                .insert_resource(State::new(p))
                .insert_resource(NextState::Pending(Phase::Playing))
                .add_systems(Update, extract);
            app.update();
            let r = app.world().resource::<Run>();
            assert!(r.won);
            assert_eq!(r.run_gold, 500);
            assert!(matches!(
                app.world().resource::<NextState<Phase>>(),
                NextState::Pending(Phase::GameOver)
            ));
        }
    }
}
