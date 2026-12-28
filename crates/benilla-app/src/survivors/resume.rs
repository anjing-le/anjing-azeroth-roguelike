//! A paused combat snapshot, independent of the account ledger. Only IDs into immutable
//! catalogues and locally remapped combat targets cross a process boundary.
mod wire;
use super::{
    abilities::{GroundArea, Hit, PendingHits, Totem},
    apparitions::Flight,
    chest, data,
    difficulty::Difficulty,
    enemies::{self, Enemy, Gem, Rank, Spawner},
    events, gear,
    hero::{CamRig, Hero},
    hud::{self, UiAction},
    i18n::{HudFont, Locale},
    menu::{DifficultyPick, MenuAction},
    panel::*,
    profile::{AccountSave, HeroProfile},
    settings::{SurvivorsSettings, UiFocus},
    talents::{Ally, SavedAlly},
    units,
    zones::{
        self,
        combat::{self, Boss, Dash, Explosive, Warning},
        ground::Ground,
    },
    Phase, Rng, Run, RunSetup, Selection,
};
use crate::local_state;
use bevy::{ecs::system::SystemParam, prelude::*};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io, path::PathBuf};
pub(in crate::survivors) use wire::*;

const SCHEMA: u32 = 1;
fn path() -> io::Result<PathBuf> {
    local_state::home()
        .map(|home| home.join("survivors-resume.json"))
        .ok_or_else(|| io::Error::other("no local storage"))
}

/// Rebuild the offline item templates from saved equipment. Renderer handles (and
/// especially synthetic item IDs) cannot be carried into another process.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Avatar {
    pub profile: HeroProfile,
    pub enchant: [u32; 3],
    class: usize,
}
impl Avatar {
    pub fn new(a: &AccountSave) -> Self {
        Self {
            profile: a.hero().clone(),
            enchant: gear::enchants(a),
            class: a.active_class,
        }
    }
}
#[derive(Serialize, Deserialize)]
struct Mob {
    key: u64,
    at: [f32; 3],
    yaw: f32,
    enemy: Enemy,
    boss: Option<Boss>,
    dash: Option<Dash>,
    fuse: Option<f32>,
}
// v0.4 checkpoints could suspend a flying XP wisp. It exists only on the wire:
// consume the value once on restore and never recreate an entity for it.
#[derive(Deserialize)]
enum OldKind {
    Xp(u32),
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum SavedPickup {
    Item(Gem),
    #[serde(skip_serializing)]
    Legacy {
        kind: OldKind,
    },
}

impl SavedPickup {
    fn restore(self, run: &mut Run) -> Option<Gem> {
        match self {
            Self::Item(g) => Some(g),
            Self::Legacy {
                kind: OldKind::Xp(n),
            } => {
                run.credit_xp(n);
                None
            }
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Snapshot {
    schema: u32,
    map: usize,
    // WoW coordinates, matching MapDef::center. Older saves only stored
    // absolute Bevy positions, including those from the original two arenas.
    #[serde(default)]
    origin: Option<[f32; 3]>,
    #[serde(default)]
    jump: [f32; 2],
    run: Run,
    // The account was durably flushed before writing this snapshot. Its gold
    // is authoritative (lobby purchases while away must survive a resume).
    gold: u64,
    gear_misses: HashMap<String, u32>,
    rng: u64,
    player: [f32; 3],
    yaw: f32,
    camera: CamRig,
    spawner: Spawner,
    mobs: Vec<Mob>,
    warnings: Vec<Warning>,
    gems: Vec<([f32; 3], SavedPickup)>,
    chests: Vec<([f32; 3], String)>,
    shrines: Vec<([f32; 3], events::Pickup)>,
    hits: Vec<(f32, Hit)>,
    retaliation: Vec<(u64, f32)>,
    projections: Vec<(u64, f32)>,
    flights: Vec<(u64, f32, [f32; 3], f32)>,
    allies: Vec<SavedAlly>,
    areas: Vec<([f32; 3], GroundArea)>,
    totems: Vec<([f32; 3], Totem)>,
}

impl Snapshot {
    fn decode(json: &str) -> io::Result<Self> {
        let save: Self = serde_json::from_str(json)?;
        if !save.valid() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid or incompatible suspended adventure",
            ));
        }
        Ok(save)
    }
    fn valid(&self) -> bool {
        let r = &self.run;
        let Some(avatar) = &r.avatar else {
            return false;
        };
        self.schema == SCHEMA
            && self.rng != 0
            && !r.training
            && r.hp > 0.
            && r.dead_t.is_none()
            && (1..=8).contains(&r.race)
            && avatar.profile.race == r.race
            && avatar.profile.sex <= 1
            && data::CLASSES
                .get(avatar.class)
                .is_some_and(|c| c.id == r.class.id)
            && Difficulty::all().any(|d| d == r.difficulty)
            && self.map < data::MAPS.len()
            && r.daily
                .as_ref()
                .is_none_or(|d| d.valid(self.map) && r.difficulty == Difficulty::default())
            && zones::progress_zone(self.map) == Some(r.journey.zone)
            && r.journey.hall == zones::hall(self.map).then_some(self.map)
            && r.level > 0
            && r.elapsed >= 0.
            && (1..=data::MAX_ABILITIES).contains(&r.abilities.len())
            && r.abilities.iter().all(|o| {
                (1..=data::MAX_ABILITY_LEVEL).contains(&o.level) && o.affixes.valid(o.level)
            })
            && r.passives.len() <= data::MAX_PASSIVES
            && r.passives
                .iter()
                .all(|(_, n)| (1..=data::MAX_PASSIVE_LEVEL).contains(n))
            && r.bonuses.gear.valid()
            && r.valid_loot()
            && (r.finale.is_none()
                || self
                    .chests
                    .iter()
                    .filter(|(_, name)| chest::lord(self.map) == Some(name.as_str()))
                    .count()
                    == 1)
            && self
                .chests
                .iter()
                .all(|(_, boss)| boss_name(self.map, boss).is_some())
            && self.mobs.iter().all(|m| {
                !m.enemy.dead
                    && m.enemy.hp > 0.
                    && m.enemy.boss == m.boss.is_some()
                    && m.enemy.orb() == m.fuse.is_some()
            })
    }
    /// Keep the formation and pending attacks together when a map's playable
    /// disk moves. Do not re-ground ordinary saves: air time and shots matter.
    fn rebase(&mut self, height: impl Fn(Vec3) -> Option<f32>) {
        let arena = &data::MAPS[self.map];
        let old = self
            .origin
            .replace(arena.center)
            .unwrap_or(match arena.name {
                "Zul'Farrak" => [1885., 1262., 9.2],
                "The Dark Portal" => [-11826., -3179., -28.9],
                _ => arena.center,
            });
        if old == arena.center {
            return;
        }
        let center = units::wow_to_bevy(arena.center);
        let delta = center - units::wow_to_bevy(old);
        let translate = |p: Vec3| enemies::inside(arena, p + delta, 0.);
        let seat = |p: &mut [f32; 3], lift: f32| {
            let mut moved = translate((*p).into());
            moved.y = height(moved).unwrap_or(center.y) + lift;
            *p = moved.to_array();
        };
        seat(&mut self.player, self.jump[1]);
        for m in &mut self.mobs {
            seat(&mut m.at, if m.enemy.orb() { 0.9 } else { 0. });
            if let Some(dash) = &mut m.dash {
                dash.from = translate(dash.from);
                dash.to = translate(dash.to);
            }
        }
        for warning in &mut self.warnings {
            warning.at = translate(warning.at);
        }
        for (p, g) in &mut self.gems {
            seat(
                p,
                if matches!(
                    g,
                    SavedPickup::Item(Gem {
                        kind: enemies::GemKind::Gold(_),
                        ..
                    })
                ) {
                    0.08
                } else {
                    0.5
                },
            );
        }
        for (p, _) in &mut self.chests {
            seat(p, 0.);
        }
        for (p, _) in &mut self.shrines {
            seat(p, 0.);
        }
        for (p, _) in &mut self.areas {
            seat(p, 0.);
        }
        for (p, _) in &mut self.totems {
            seat(p, 0.);
        }
        for ally in &mut self.allies {
            seat(&mut ally.at, 0.);
        }
        for (_, hit) in &mut self.hits {
            if let Some(p) = &mut hit.saved_center {
                *p = translate((*p).into()).to_array();
            }
        }
        for (_, _, p, _) in &mut self.flights {
            *p = translate((*p).into()).to_array();
        }
    }
    fn commit(self, a: &AccountSave) -> io::Result<Self> {
        let json = serde_json::to_string(&self)?;
        // Refuse partial snapshots (including non-finite timers) before replacing
        // the last usable file or leaving the paused screen.
        let saved = Self::decode(&json)?;
        a.save()?;
        local_state::write_atomic(&path()?, &json)?;
        Ok(saved)
    }
}
fn boss_name(map: usize, name: &str) -> Option<&'static str> {
    data::roster(map)
        .bosses
        .iter()
        .find(|b| b.name == name)
        .map(|b| b.name)
}

#[derive(Resource, Default)]
pub(super) struct Store {
    saved: Option<Box<Snapshot>>,
    requested: bool,
}
impl Store {
    fn load() -> Self {
        let saved = match path()
            .and_then(|p| local_state::read_to_string(&p))
            .and_then(|s| Snapshot::decode(&s))
        {
            Ok(snapshot) => Some(Box::new(snapshot)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => {
                warn!("survivors: cannot load suspended adventure: {e}");
                None
            }
        };
        Self {
            saved,
            requested: false,
        }
    }
    pub fn clear(&mut self) {
        self.saved = None;
        self.requested = false;
        if let Err(e) = path().and_then(|p| local_state::remove_file(&p)) {
            warn!("survivors: cannot clear suspended adventure: {e}");
        }
    }
    pub fn request(
        &mut self,
        cat: &crate::entities::CharCreate,
        account: &mut AccountSave,
        sel: &mut Selection,
        pick: &mut DifficultyPick,
        r: &mut Run,
    ) -> bool {
        let Some(saved) = self.saved.as_ref() else {
            return false;
        };
        let Some(avatar) = saved.run.avatar.as_ref() else {
            return false;
        };
        if cat
            .0
            .body_display(avatar.profile.race, avatar.profile.sex)
            .is_none()
        {
            return false;
        }
        account.active_class = avatar.class;
        if saved.run.daily.is_none() {
            account.active_map = saved.map;
            pick.0 = saved.run.difficulty.key().into();
        }
        sel.restore(account, cat);
        sel.map = saved.map;
        sel.stage = saved.map;
        // menu_preview runs later in this frame, before the state transition.
        r.avatar = Some(avatar.clone());
        self.requested = true;
        true
    }
}

#[derive(Component)]
pub(super) struct Slot;
#[derive(Component)]
pub(super) struct ErrorLabel;

pub(super) fn plugin(app: &mut App) {
    app.insert_resource(Store::load())
        .add_systems(
            Update,
            lobby.after(hud::fill_icons).run_if(in_state(Phase::Menu)),
        )
        .add_systems(
            Update,
            suspend.after(hud::keys).run_if(in_state(Phase::Paused)),
        )
        .add_systems(
            OnEnter(Phase::Playing),
            (
                fresh.before(RunSetup),
                restore.pipe(consume_restored).after(super::finish_setup),
            ),
        )
        .add_systems(OnEnter(Phase::GameOver), settle);
}
fn fresh(run: Res<Run>, mut store: ResMut<Store>) {
    if run.fresh && !run.training {
        store.clear();
    }
}
fn settle(run: Res<Run>, mut store: ResMut<Store>) {
    if !run.training {
        store.clear();
    }
}
fn lobby(
    mut cmd: Commands,
    store: Res<Store>,
    roots: Query<(Entity, Ref<Slot>)>,
    lang: Res<Locale>,
    font: Res<HudFont>,
) {
    for (e, slot) in &roots {
        if !slot.is_added() && !store.is_changed() && !lang.is_changed() {
            continue;
        }
        cmd.entity(e).despawn_related::<Children>();
        let Some(save) = store.saved.as_ref() else {
            continue;
        };
        let t = Theme::new(*lang, &font);
        let sec = save.run.elapsed as u32;
        let floor = save.run.journey.floor;
        let stage = if floor > 0 {
            format!("{} {floor}", t.t("Floor", "层数"))
        } else if save.run.daily.is_some() {
            t.t("Daily", "每日").into()
        } else {
            save.run.difficulty.label(*lang).to_owned()
        };
        let detail = format!(
            "{}   {:02}:{:02}   {}",
            lang.map(&data::MAPS[save.map]),
            sec / 60,
            sec % 60,
            stage
        );
        cmd.entity(e).with_children(|p| {
            p.spawn((
                Button,
                MenuAction::Continue,
                frame(at(0., 0., 242., 59.), GOLD, Color::srgb(0.28, 0.044, 0.025)),
            ))
            .with_children(|b| {
                t.center(
                    b,
                    at(0., 2., 240., 28.),
                    t.t("Continue adventure", "继续上次冒险"),
                    19.,
                    GOLD,
                );
                t.center(b, at(0., 29., 240., 24.), detail, 13., PALE);
            });
        });
    }
}
#[allow(clippy::type_complexity)]
#[derive(SystemParam)]
struct Field<'w, 's> {
    hero: Query<'w, 's, (&'static Transform, &'static Hero)>,
    mobs: Query<
        'w,
        's,
        (
            Entity,
            &'static Transform,
            &'static Enemy,
            Option<&'static Boss>,
            Option<&'static Dash>,
            Option<&'static Explosive>,
        ),
    >,
    gems: Query<'w, 's, (&'static Transform, &'static Gem)>,
    chests: Query<'w, 's, (&'static Transform, &'static chest::BossChest)>,
    shrines: Query<'w, 's, (&'static Transform, &'static events::Pickup)>,
    warnings: Query<'w, 's, &'static Warning>,
    flights: Query<'w, 's, (&'static Transform, &'static Flight)>,
    allies: Query<'w, 's, (&'static Transform, &'static Ally)>,
    areas: Query<'w, 's, (&'static Transform, &'static GroundArea)>,
    totems: Query<'w, 's, (&'static Transform, &'static Totem)>,
    rng: Res<'w, Rng>,
    camera: Res<'w, CamRig>,
    spawner: Res<'w, Spawner>,
    hits: Res<'w, PendingHits>,
}
fn yaw(t: &Transform) -> f32 {
    units::yaw_toward(t.rotation * Vec3::NEG_Z)
}
impl Field<'_, '_> {
    fn capture(&self, r: &Run, a: &AccountSave) -> io::Result<Snapshot> {
        let (tf, body) = self
            .hero
            .single()
            .map_err(|_| io::Error::other("missing player"))?;
        Ok(Snapshot {
            schema: SCHEMA,
            map: r.arena_index(),
            origin: Some(data::MAPS[r.arena_index()].center),
            jump: [body.vy, body.air],
            run: r.clone(),
            gold: a.gold,
            gear_misses: a.gear_misses.clone(),
            rng: self.rng.0,
            player: tf.translation.to_array(),
            yaw: yaw(tf),
            camera: self.camera.clone(),
            spawner: self.spawner.clone(),
            mobs: self
                .mobs
                .iter()
                .filter(|(_, _, e, ..)| !e.dead)
                .map(|(id, t, e, b, d, x)| Mob {
                    key: id.to_bits(),
                    at: t.translation.to_array(),
                    yaw: yaw(t),
                    enemy: e.clone(),
                    boss: b.cloned(),
                    dash: d.cloned(),
                    fuse: x.map(|v| v.0),
                })
                .collect(),
            warnings: self.warnings.iter().cloned().collect(),
            gems: self
                .gems
                .iter()
                .map(|(t, g)| (t.translation.to_array(), SavedPickup::Item(g.clone())))
                .collect(),
            chests: self
                .chests
                .iter()
                .map(|(t, c)| (t.translation.to_array(), c.boss.to_owned()))
                .collect(),
            shrines: self
                .shrines
                .iter()
                .map(|(t, p)| ((t.translation - Vec3::Y * 0.32).to_array(), *p))
                .collect(),
            hits: self
                .hits
                .0
                .iter()
                .cloned()
                .map(|(at, mut h)| {
                    // Only living enemies are recreated. Preserve a dying target's
                    // position until impact, including splash added by gear/talents.
                    if let Ok((_, t, enemy, ..)) = self.mobs.get(h.target) {
                        if enemy.dead {
                            h.saved_center = Some(t.translation.to_array());
                        }
                    }
                    (at, h)
                })
                .collect(),
            retaliation: r
                .retaliations
                .iter()
                .map(|(e, v)| (e.to_bits(), *v))
                .collect(),
            projections: r
                .projections
                .iter()
                .map(|(e, v)| (e.to_bits(), *v))
                .collect(),
            flights: self
                .flights
                .iter()
                .map(|(t, f)| {
                    (
                        f.target.to_bits(),
                        f.power,
                        t.translation.to_array(),
                        f.expires,
                    )
                })
                // A second suspend can precede the first travel tick.
                .chain(
                    r.returning
                        .iter()
                        .map(|(e, p, at, t)| (e.to_bits(), *p, at.to_array(), *t)),
                )
                .collect(),
            allies: self
                .allies
                .iter()
                .map(|(t, a)| a.saved(t.translation))
                .collect(),
            areas: self
                .areas
                .iter()
                .map(|(t, a)| (t.translation.to_array(), a.clone()))
                .collect(),
            totems: self
                .totems
                .iter()
                .map(|(t, a)| (t.translation.to_array(), a.clone()))
                .collect(),
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn suspend(
    run: Res<Run>,
    account: Res<AccountSave>,
    focus: Res<UiFocus>,
    lang: Res<Locale>,
    phase: Res<State<Phase>>,
    field: Field,
    mut store: ResMut<Store>,
    mut next: ResMut<NextState<Phase>>,
    touch: Res<super::touch::TouchUi>,
    clicks: Res<crate::glue::GlueClicks>,
    mut actions: Query<(Entity, &UiAction, Ref<Interaction>, &mut Node)>,
    mut errors: Query<(&mut Text, &mut Node), (With<ErrorLabel>, Without<UiAction>)>,
) {
    for (id, action, pressed, mut node) in &mut actions {
        if *action != UiAction::Suspend {
            continue;
        }
        let valid = !run.training && run.dead_t.is_none() && run.hp > 0.;
        if phase.is_changed() {
            node.display = if valid { Display::Flex } else { Display::None };
            for (_, mut n) in &mut errors {
                n.display = Display::None;
            }
        }
        if !valid || focus.modal || !pressed.is_changed() || !touch.activated(id, &pressed, &clicks)
        {
            continue;
        }
        match field
            .capture(&run, &account)
            .and_then(|s| s.commit(&account))
        {
            Ok(s) => {
                store.saved = Some(Box::new(s));
                next.set(Phase::Menu);
            }
            Err(e) => {
                warn!("survivors: cannot suspend: {e}");
                next.set(Phase::Paused);
                for (mut label, mut n) in &mut errors {
                    label.0 = lang
                        .text(
                            "Could not save. Still paused.",
                            "保存失败，游戏仍暂停。请检查存储空间。",
                        )
                        .into();
                    n.display = Display::Flex;
                }
            }
        }
    }
}

fn remap_hits(hits: Vec<(f32, Hit)>, target: impl Fn(u64) -> Option<Entity>) -> Vec<(f32, Hit)> {
    hits.into_iter()
        .filter_map(|(at, mut h)| {
            h.target = match h.saved_center {
                Some(_) => Entity::PLACEHOLDER,
                None => target(h.target.to_bits())?,
            };
            Some((at, h))
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn restore(
    mut cmd: Commands,
    mut store: ResMut<Store>,
    mut run: ResMut<Run>,
    mut rng: ResMut<Rng>,
    mut camera: ResMut<CamRig>,
    mut spawner: ResMut<Spawner>,
    mut pending: ResMut<PendingHits>,
    mut player: Query<(&mut Transform, &mut Hero)>,
    mut time: ResMut<Time<Virtual>>,
    world: Ground,
    prefs: Res<SurvivorsSettings>,
    mut next: ResMut<NextState<Phase>>,
) -> bool {
    if !store.requested {
        return false;
    }
    store.requested = false;
    let Ok((mut hero, mut body)) = player.single_mut() else {
        next.set(Phase::Menu);
        return false;
    };
    let Some(mut save) = store.saved.take() else {
        next.set(Phase::Menu);
        return false;
    };
    save.rebase(|p| world.terrain_height_under(p));
    [body.vy, body.air] = save.jump;
    let serial = run.next_guid;
    *run = save.run;
    // A v0.3 checkpoint may already contain the unopened regional cache.
    if run.finale.is_none()
        && !run.journey.cleared
        && run.journey.floor == 0
        && save
            .chests
            .iter()
            .any(|(_, name)| chest::lord(save.map) == Some(name.as_str()))
    {
        run.finale = Some(chest::Finale::Approach);
    }
    if run.finale.is_some() {
        save.mobs.clear();
        save.warnings.clear();
        save.totems.clear();
        save.areas.clear();
        save.projections.clear();
        save.flights.clear();
    }
    run.next_guid = serial;
    run.version = run.version.wrapping_add(1);
    time.set_relative_speed(run.difficulty.speed());
    *camera = save.camera;
    *spawner = save.spawner;
    rng.0 = save.rng;
    hero.translation = Vec3::from_array(save.player);
    hero.rotation = Quat::from_rotation_y(save.yaw);
    let mut ids = HashMap::with_capacity(save.mobs.len());
    for mut m in save.mobs {
        // Collapse pre-v0.5 independent stacks before any old timer can fire.
        for dot in std::mem::take(&mut m.enemy.dots) {
            m.enemy.add_dot(dot);
        }
        let pos = Vec3::from_array(m.at);
        let rank = if let Some(b) = &m.boss {
            if b.lord {
                Rank::Lord
            } else {
                Rank::Boss
            }
        } else if m.enemy.orb() {
            Rank::Orb
        } else if m.enemy.elite {
            Rank::Elite
        } else {
            Rank::Normal
        };
        let e = enemies::spawn_enemy(&mut cmd, &mut run, m.enemy.def, pos, hero.translation, rank);
        cmd.entity(e).insert((
            m.enemy,
            Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(m.yaw)),
        ));
        if let Some(b) = m.boss {
            cmd.entity(e).insert(b);
        }
        if let Some(d) = m.dash {
            cmd.entity(e).insert(d);
        }
        if let Some(f) = m.fuse {
            combat::arm_orb(&mut cmd, &mut run, e, pos - Vec3::Y * 0.9, f);
        }
        ids.insert(m.key, (e, pos));
    }
    for mut w in save.warnings {
        if let Some(&(id, from)) = ids.get(&w.owner.to_bits()) {
            w.owner = id;
            w.place(&mut cmd, &mut run, &world, from);
        }
    }
    let target = |key| ids.get(&key).map(|(id, _)| *id);
    pending.0 = remap_hits(save.hits, target);
    let map_pair = |(id, value)| Some((target(id)?, value));
    run.retaliations = save.retaliation.into_iter().filter_map(map_pair).collect();
    // Both queued and flying apparitions seek a new victim if the old one died.
    let seek = |id| target(id).unwrap_or(Entity::PLACEHOLDER);
    run.projections = save
        .projections
        .into_iter()
        .map(|(id, power)| (seek(id), power))
        .collect();
    run.returning = save
        .flights
        .into_iter()
        .map(|(id, p, at, t)| (seek(id), p, at.into(), t))
        .collect();
    for (at, g) in save.gems {
        if let Some(g) = g.restore(&mut run) {
            enemies::spawn_pickup(&mut cmd, run.guid(), at.into(), g);
        }
    }
    for (at, name) in save.chests {
        if let Some(b) = boss_name(save.map, &name) {
            chest::spawn(&mut cmd, &mut run, at.into(), b);
        }
    }
    for (at, p) in save.shrines {
        p.spawn(&mut cmd, &mut run, at.into());
    }
    for a in save.allies {
        a.spawn(&mut cmd, &mut run);
    }
    for (at, area) in save.areas {
        area.restore(&mut cmd, &mut run, at.into(), !prefs.disable_spell_fx);
    }
    for (at, totem) in save.totems {
        totem.restore(&mut cmd, &mut run, at.into());
    }
    true
}

/// Consume the checkpoint only after the scene has been reconstructed.
fn consume_restored(In(restored): In<bool>, mut store: ResMut<Store>) {
    if restored {
        store.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_ground_xp_is_credited_once_and_real_pickups_keep_their_flight() {
        let mut run = Run::default();
        let old = r#"{"kind":{"Xp":17},"pulled":true,"speed":15.0}"#;
        let g: SavedPickup = serde_json::from_str(old).unwrap();
        assert!(g.restore(&mut run).is_none());
        let credit = 17. * data::XP_RATE * run.stats().growth;
        assert_eq!(run.xp, credit);
        let gold = old.replace("Xp", "Gold");
        let g: SavedPickup = serde_json::from_str(&gold).unwrap();
        assert_eq!(serde_json::to_string(&g).unwrap(), gold);
        let g = g.restore(&mut run).unwrap();
        assert!(g.pulled && matches!(g.kind, enemies::GemKind::Gold(17)));
        assert_eq!(run.xp, credit);
    }

    #[test]
    fn saved_affixes_keep_cast_numbers_and_an_old_skill_defaults_to_zero() {
        use crate::survivors::{abilities::Params, draft::Affixes, Owned};
        let mut r = Run::default();
        let affixes = Affixes {
            power: 28,
            targets: 3,
            haste: 18,
            area: 22,
            crit: 10,
        };
        r.abilities.push(Owned {
            def: data::ability("chain_lightning"),
            level: 4,
            cd: 0.17,
            affixes,
        });
        let numbers = |r: &Run| {
            let p = Params::for_owned(&r.abilities[0], &r.stats(), &r.bonuses);
            (p.dmg, p.count, p.cooldown, p.radius)
        };
        let mut value = serde_json::to_value(&r).unwrap();
        let saved: Run = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(numbers(&r), numbers(&saved));
        assert_eq!(saved.abilities[0].affixes, affixes);
        assert_eq!(saved.abilities[0].cd, 0.17);
        value["abilities"][0]
            .as_object_mut()
            .unwrap()
            .remove("affixes");
        let legacy: Run = serde_json::from_value(value).unwrap();
        assert_eq!(legacy.abilities[0].affixes, Affixes::default());
        let (a, b, c, d) = numbers(&saved);
        let (w, x, y, z) = numbers(&legacy);
        assert!(a > w && b == x + 3 && c < y && d > z);
        assert!(!Affixes {
            targets: 20,
            ..affixes
        }
        .valid(4));
    }

    #[test]
    fn run_roundtrip_keeps_stacks_draft_and_learned_ranks() {
        let mut run = Run::default();
        run.bonuses.dry_cards = 11;
        run.bonuses.paid_rolls = 2;
        run.bonuses
            .banished
            .insert(hud::Power::Passive(data::PASSIVES[1].key));
        run.abilities.push(super::super::Owned {
            affixes: Default::default(),
            def: data::ability(run.class.start),
            level: 4,
            cd: 0.27,
        });
        run.passives.push((&data::PASSIVES[0], 3));
        run.journey.floor = 4;
        run.pending_levels = 3;
        run.pending_chests = 1;
        run.hp = 23.;
        run.fresh = true;
        let text = serde_json::to_string(&run).unwrap();
        let old: Run = serde_json::from_str(&text).unwrap();
        assert!(!old.fresh);
        assert_eq!(old.hp, 23.);
        assert_eq!(old.abilities[0].def.key, old.class.start);
        assert_eq!((old.abilities[0].level, old.abilities[0].cd), (4, 0.27));
        assert_eq!(old.passives[0].1, 3);
        assert_eq!(old.bonuses.banished, run.bonuses.banished);
        assert_eq!((old.bonuses.dry_cards, old.bonuses.paid_rolls), (11, 2));
        assert_eq!(
            (old.journey.floor, old.pending_levels, old.pending_chests),
            (4, 3, 1)
        );
    }
    #[test]
    fn checkpoint_pairs_a_partial_manifest_with_exactly_one_native_lord_chest() {
        use bevy::ecs::system::RunSystemOnce;
        use chest::{Finale, Prize};
        let a = AccountSave::default();
        let mut r = Run {
            race: a.hero().race,
            avatar: Some(Box::new(Avatar::new(&a))),
            finale: Some(Finale::Picking(vec![Prize::Mount(4)])),
            ..default()
        };
        r.abilities.push(super::super::Owned {
            affixes: Default::default(),
            def: data::ability(r.class.start),
            level: 1,
            cd: 0.,
        });
        let boss = chest::lord(r.arena_index()).unwrap();
        let mut w = World::new();
        w.insert_resource(Rng(731));
        w.init_resource::<CamRig>();
        w.init_resource::<Spawner>();
        w.init_resource::<PendingHits>();
        w.spawn((Hero { air: 0., vy: 0. }, Transform::default()));
        chest::spawn(&mut w.commands(), &mut r, Vec3::X, boss);
        w.flush();
        let mut save = w
            .run_system_once(move |field: Field| field.capture(&r, &a).unwrap())
            .unwrap();
        assert_eq!(save.chests.len(), 1);
        for phase in [
            Finale::Unlocking(std::time::Duration::from_millis(825)),
            Finale::Opening(std::time::Duration::from_millis(250)),
            Finale::Picking(vec![Prize::Mount(4)]),
        ] {
            save.run.finale = Some(phase);
            let text = serde_json::to_string(&save).unwrap();
            assert_eq!(Snapshot::decode(&text).unwrap().run.finale, save.run.finale);
        }
        save.chests.clear();
        assert!(Snapshot::decode(&serde_json::to_string(&save).unwrap()).is_err());
    }

    #[test]
    fn old_arenas_move_once_and_new_checkpoints_preserve_airborne_players() {
        use bevy::ecs::system::RunSystemOnce;
        for (index, coordinates) in [(3, [1885., 1262., 9.2]), (1, [-11826., -3179., -28.9])] {
            let mut w = World::new();
            w.insert_resource(Rng(764));
            w.init_resource::<CamRig>();
            w.init_resource::<Spawner>();
            w.init_resource::<PendingHits>();
            let old = units::wow_to_bevy(coordinates);
            let new = units::wow_to_bevy(data::MAPS[index].center);
            let offset = Vec3::new(4., 1., 7.);
            w.spawn((
                Hero { air: 1., vy: -2. },
                Transform::from_translation(old + offset),
            ));
            let saved = w
                .run_system_once(move |field: Field| {
                    let a = AccountSave::default();
                    let mut run = Run {
                        race: a.hero().race,
                        avatar: Some(Box::new(Avatar::new(&a))),
                        ..default()
                    };
                    run.journey.zone = zones::progress_zone(index).unwrap();
                    run.journey.hall = zones::hall(index).then_some(index);
                    run.abilities.push(super::super::Owned {
                        affixes: Default::default(),
                        def: data::ability(run.class.start),
                        level: 3,
                        cd: 0.5,
                    });
                    field.capture(&run, &a).unwrap()
                })
                .unwrap();
            let json = serde_json::to_string(&saved).unwrap();
            let mut current = Snapshot::decode(&json).unwrap();
            current.rebase(|_| panic!("unchanged map must not sample a new floor"));
            assert_eq!(current.jump, [-2., 1.]);
            assert_eq!(current.player, saved.player);

            let mut legacy = serde_json::to_value(saved).unwrap();
            legacy.as_object_mut().unwrap().remove("origin");
            legacy.as_object_mut().unwrap().remove("jump");
            let mut save = Snapshot::decode(&legacy.to_string()).unwrap();
            save.chests.push((
                (old + Vec3::X * 44.).to_array(),
                data::roster(index).bosses[0].name.to_owned(),
            ));
            save.shrines.push((old.to_array(), events::Pickup::Haste));
            save.rebase(|_| Some(new.y));
            assert!(Vec3::from_array(save.player).abs_diff_eq(new + Vec3::new(4., 0., 7.), 0.002));
            assert!(Vec3::from_array(save.shrines[0].0).abs_diff_eq(new, 0.002));
            assert!(
                Vec3::from_array(save.chests[0].0).distance(new) <= data::MAPS[index].leash + 0.002
            );
            assert_eq!(save.rng, 764);
            save.rebase(|_| panic!("migration must not be applied twice"));
        }
    }

    #[test]
    fn resume_preserves_blast_centers_and_retargets_both_kinds_of_apparition() {
        use crate::survivors::{
            abilities::{
                apply_hits,
                tests::{battle, enemy},
            },
            apparitions::travel,
            styles::SHADE,
            Owned,
        };
        use bevy::ecs::system::RunSystemOnce;

        let a = AccountSave::default();
        let mut r = Run {
            race: a.hero().race,
            avatar: Some(Box::new(Avatar::new(&a))),
            ..default()
        };
        r.abilities.push(Owned {
            affixes: Default::default(),
            def: data::ability(r.class.start),
            level: 1,
            cd: 1.,
        });
        let mut app = battle(r);
        app.init_resource::<CamRig>();
        let dead = enemy(&mut app, Vec3::X, Rank::Normal);
        let _near = enemy(&mut app, Vec3::X * 2., Rank::Normal);
        let far = enemy(&mut app, Vec3::X * 9., Rank::Normal);
        {
            let w = app.world_mut();
            let mut m = w.get_mut::<Enemy>(dead).unwrap();
            m.dead = true;
            m.hp = 0.;
            let mut burst = Hit::direct(133, dead, 100., false);
            burst.splash = 3.;
            w.resource_mut::<PendingHits>().0 =
                vec![(0., burst), (0., Hit::direct(116, far, 10., false))];
            let mut r = w.resource_mut::<Run>();
            r.projections.push((dead, 19.));
            r.returning.push((dead, 11., Vec3::X, 1.));
        }
        // Save twice without letting even one combat tick run. No filesystem IO.
        for _ in 0..2 {
            let saved = app
                .world_mut()
                .run_system_once(|f: Field, r: Res<Run>, a: Res<AccountSave>| {
                    f.capture(&r, &a).unwrap()
                })
                .unwrap();
            assert_eq!(
                (
                    saved.mobs.len(),
                    saved.flights.len(),
                    saved.projections.len()
                ),
                (2, 1, 1)
            );
            let json = serde_json::to_string(&saved).unwrap();
            app = battle(Run::default());
            app.init_resource::<CamRig>()
                .init_resource::<Time<Virtual>>()
                .init_resource::<NextState<Phase>>()
                .insert_resource(Store {
                    saved: Some(Box::new(Snapshot::decode(&json).unwrap())),
                    requested: true,
                });
            let w = app.world_mut();
            assert!(w.run_system_once(restore).unwrap());
            assert!(!w.run_system_once(restore).unwrap());
            assert_eq!(w.resource::<PendingHits>().0.len(), 2);
            assert_eq!(
                w.resource::<PendingHits>().0[0].1.target,
                Entity::PLACEHOLDER
            );
            assert_eq!(w.resource::<Run>().projections[0].0, Entity::PLACEHOLDER);
        }
        app.add_systems(Update, (travel, apply_hits).chain());
        for _ in 0..4 {
            app.update();
        }
        let w = app.world_mut();
        let mut hp: Vec<_> = w.query::<&Enemy>().iter(w).map(|m| m.hp).collect();
        hp.sort_by(f32::total_cmp);
        // 70 splash and two independent shades nearby. Only the original bolt lands at range.
        assert_eq!(hp, [9900., 9990.]);
        assert_eq!(w.resource::<Run>().by_spell[&SHADE].hits, 2);
        assert_eq!(w.resource::<Run>().kills, 0);
    }

    #[test]
    fn removed_spells_never_fall_through_to_another_class() {
        assert!(serde_json::from_str::<super::super::Owned>(
            r#"{"def":"no_such_spell","level":1,"cd":0}"#
        )
        .is_err());
        assert!(serde_json::from_str::<hud::Power>(r#"{"Passive":"no_such_talent"}"#).is_err());
    }
}
