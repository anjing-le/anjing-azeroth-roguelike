//! Warcraft Survivors: a third-person survival mode on the benilla world, started by
//! [`crate::run_survivors`]. There is no server: the hero, the enemies and the spells are local
//! entities dressed by the same attach, animation and spell-visual systems a streamed unit gets,
//! on a battleground picked at the menu ([`data::MAPS`]), with the player controller and FrameXML
//! off ([`crate::run_mode::CaptureMode`]).

mod abilities;
mod action_bar;
mod alerts;
mod apparitions;
mod auto;
mod cards;
mod chest;
mod combat_text;
mod companion;
mod cues;
mod daily;
mod data;
mod difficulty;
mod draft;
mod endgame;
mod enemies;
mod events;
mod fill;
mod gear;
mod grade;
mod hero;
mod hud;
mod hud_layout;
mod i18n;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod install;
mod journal;
mod math;
mod menu;
mod minimap;
mod mobility;
mod mounts;
mod panel;
mod perks;
mod player_frame;
mod poster;
mod privacy;
mod profile;
mod rare;
mod resume;
mod settings;
mod skin;
mod styles;
mod talents;
mod touch;
mod training;
mod units;
mod zones;

use benilla_world::schedule::WorldStage;
use bevy::prelude::*;

use data::{AbilityDef, ClassDef, PassiveDef, Stat};

/// Set by [`crate::run_survivors`] before the app builds. wasm32 has no process environment, so
/// the flag lives here; `WOW_SURVIVORS` (`?survivors=1` / `__wenilla_env.survivors` on the web)
/// still turns it on from outside.
pub(crate) static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn active() -> bool {
    ACTIVE.load(std::sync::atomic::Ordering::Relaxed)
        || crate::webenv::var("WOW_SURVIVORS").is_some()
}

pub(crate) struct SurvivorsPlugin;

impl Plugin for SurvivorsPlugin {
    fn build(&self, app: &mut App) {
        #[cfg(not(target_arch = "wasm32"))]
        app.add_systems(PostStartup, cues::optional_audio);
        // Present before `OnEnter(InWorld)`, where the UI lifecycle decides not to load FrameXML.
        app.insert_resource(crate::run_mode::CaptureMode)
            .add_plugins(grade::plugin)
            .add_plugins(skin::plugin)
            .add_plugins(action_bar::plugin)
            .add_plugins(journal::plugin)
            .add_plugins(hud_layout::plugin)
            .add_plugins(player_frame::plugin)
            .init_resource::<mobility::Help>()
            .add_systems(Update, mobility::inspect.before(hud::icon_tooltip))
            .init_state::<Phase>()
            .init_resource::<Rng>()
            .insert_resource(i18n::Locale::load())
            .init_resource::<Selection>()
            .init_resource::<zones::ground::Street>()
            .add_systems(PreUpdate, zones::ground::prepare)
            .insert_resource(profile::AccountSave::load())
            .add_plugins(gear::plugin)
            .add_plugins(perks::plugin)
            .add_plugins(poster::plugin)
            .add_plugins(endgame::plugin)
            .add_plugins(chest::plugin)
            .add_systems(OnEnter(Phase::Cleared), daily::record)
            .add_systems(OnEnter(Phase::GameOver), daily::record)
            .add_plugins(training::plugin)
            .add_plugins(resume::plugin)
            .add_plugins(privacy::plugin)
            .add_plugins(mounts::plugin)
            .add_systems(
                Update,
                rare::refresh
                    .after(hero::hero_vitals)
                    .after(hud::refresh_hud),
            )
            .add_systems(PostUpdate, (cues::level_pillar,cues::drain).chain())
            .add_systems(
                Update,
                (alerts::auto_pause, alerts::show, alerts::vignette)
                    .after(hero::hero_vitals)
                    .after(hud::refresh_hud),
            )
            .add_systems(
                Update,
                events::buffs
                    .after(hud::refresh_hud)
                    .before(hud::fill_icons),
            )
            .init_resource::<settings::UiFocus>()
            .add_plugins(menu::plugin)
            .add_plugins(talents::plugin)
            .configure_sets(
                OnEnter(Phase::Playing),
                RunSetup.run_if(|run: Res<Run>| run.fresh),
            )
            .add_systems(
                OnEnter(Phase::Playing),
                (difficulty::setup, hero::reset_camera).in_set(RunSetup),
            )
            .add_systems(OnEnter(Phase::Menu), difficulty::reset_speed)
            .add_systems(OnEnter(Phase::Playing), finish_setup.after(RunSetup))
            .init_resource::<Run>()
            .insert_resource(settings::SurvivorsSettings::load())
            .add_plugins(touch::plugin)
            .add_message::<chest::BossChestOpened>()
            .init_resource::<hero::CamRig>()
            .init_resource::<hero::AimPoint>()
            .init_resource::<abilities::PendingHits>()
            .init_resource::<enemies::Spawner>()
            .init_resource::<hud::Offer>()
            .init_resource::<cards::PendingPick>()
            .add_message::<abilities::Hit>()
            .add_message::<combat_text::Number>()
            .add_systems(
                Update,
                combat_text::draw
                    .after(hero::hero_vitals)
                    .after(hud::apply_ui_scale),
            )
            .add_message::<enemies::Loot>()
            .add_plugins(bevy::ui_render::UiMaterialPlugin::<hud::SweepUiMaterial>::default())
            .add_plugins(bevy::ui_render::UiMaterialPlugin::<fill::FillMaterial>::default())
            .add_systems(Startup, hud::setup_hud)
            .add_systems(
                Last,
                (profile::persist, settings::persist, zones::combat::tint),
            )
            .add_systems(Update, hero::daylight)
            .add_systems(
                Update,
                (
                    hero::drop_stray_buttons,
                    hero::camera_input,
                    hero::aim_cursor,
                    mobility::cast_mobility,
                    hero::drive_hero,
                    mounts::travel,
                    hero::place_camera,
                    hero::clear_sight,
                )
                    .chain()
                    .run_if(privacy::visible)
                    .in_set(WorldStage::Input),
            )
            .add_systems(
                Update,
                (
                    (
                        (training::place, events::run, chest::spawn_world_chests, enemies::spawn_enemies).chain(),
                        enemies::move_enemies,
                        (zones::combat::wind_up, zones::combat::resolve).chain(),
                        (apparitions::travel, abilities::cast_abilities).chain(),
                        talents::pulse,
                        talents::summon_tick,
                        abilities::tick_areas,
                        abilities::apply_hits,
                        enemies::drop_loot,
                        endgame::secure_arena.run_if(chest::in_finale),
                        (
                            zones::combat::bolster,
                            zones::combat::explosive,
                            zones::combat::clear_glow,
                        )
                            .chain(),
                        enemies::tick_marks,
                    )
                        .chain()
                        .run_if(not(chest::in_finale)),
                    (companion::fetch, enemies::collect_gems)
                        .chain()
                        .run_if(not(chest::in_finale)),
                    chest::advance,
                    chest::open_nearby,
                    chest::loot_pose,
                    endgame::credit_cache,
                    endgame::rounds,
                    chest::present_rewards,
                    hero::hero_vitals.run_if(not(chest::in_finale)),
                )
                    .chain()
                    .after(WorldStage::Input)
                    .run_if(in_state(Phase::Playing))
                    .run_if(|r: Res<Run>| !r.training_panel)
                    .run_if(privacy::visible)
                    // Entering a battleground raises its loading screen: the run waits behind it.
                    .run_if(|l: Res<crate::loading_screen::LoadingScreen>| !l.covering()),
            )
            .add_systems(
                Update,
                (enemies::reap_dead, enemies::still_gems, chest::glow).after(WorldStage::Input),
            )
            .add_systems(
                Update,
                (
                    hero::follow_map,
                    hud::buttons,
                    hud::keys,
                    hud::refresh_menu,
                    hud::menu_preview,
                    hud::offer_title,
                    (cards::deal_cards, cards::controls),
                    cards::choose_card,
                    cards::animate_cards.run_if(privacy::visible),
                    (hud::refresh_hud, hud::refresh_extras).chain(),
                    zones::ui::refresh,
                    hud::refresh_results,
                    hud::fill_icons,
                    hud::update_cooldown_sweeps,
                    hud::refresh_mobility,
                    hud::show_panels,
                )
                    .chain()
                    .after(WorldStage::Input),
            )
            .add_systems(
                Update,
                (
                    i18n::sync,
                    hud::apply_ui_scale,
                    hud::fill_art,
                    hud::icon_tooltip,
                    hud::hero_plate,
                    chest::pin_position,
                    chest::cast_bar,
                    zones::ui::warnings,
                    minimap::map_buttons,
                    minimap::zone_text,
                    minimap::compose,
                )
                    .chain()
                    .after(hud::show_panels),
            )
            .add_systems(OnEnter(Phase::Playing), unpause)
            .add_systems(OnEnter(Phase::LevelUp), (pause, hud::roll_offer))
            .add_systems(OnEnter(Phase::Paused), pause)
            .add_systems(OnEnter(Phase::GameOver), unpause)
            .add_systems(OnEnter(Phase::Menu), (unpause, reset_run));
        if let Some(auto) = auto::from_env() {
            app.insert_resource(auto)
                .add_systems(
                    PreUpdate,
                    (
                        auto::locale_smoke,
                        auto::tour,
                        auto::gear_smoke,
                        auto::trial::interact,
                    )
                        .after(bevy::ui::UiSystems::Focus)
                        .before(crate::glue::glue_clicks),
                )
                .add_systems(
                    Update,
                    auto::drive.after(hud::keys).before(hud::refresh_menu),
                )
                .add_systems(
                    Update,
                    (auto::plan, auto::trial::camera).before(WorldStage::Input),
                )
                .add_systems(
                    Update,
                    auto::fitting_smoke
                        .after(auto::drive)
                        .before(hud::menu_preview),
                )
                .add_systems(
                    Update,
                    (auto::chest_smoke, auto::trial::stage)
                        .after(enemies::spawn_enemies)
                        .before(enemies::move_enemies)
                        .run_if(in_state(Phase::Playing)),
                );
        }
    }
}

/// The screen the mode is on.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(super) enum Phase {
    #[default]
    Menu,
    Playing,
    LevelUp,
    Paused,
    Cleared,
    Portal,
    GameOver,
}

/// Everything spawned for a run, despawned when the next begins.
#[derive(Component)]
pub(super) struct RunEntity;

/// The class, look and battleground picked at the menu; the battleground holds for the run.
#[derive(Resource, Default)]
pub(super) struct Selection {
    pub class: Option<usize>,
    /// `(display, race, sex)`, one for each playable race and sex for this class.
    pub looks: Vec<(u32, u8, u8)>,
    pub look: Option<usize>,
    /// An index into [`data::MAPS`].
    pub map: usize,
    /// The battleground the world is standing in: the last one entered (or the saved pick at
    /// boot). Picking another at the menu changes only `map`, so the menu hero stays put and no
    /// loading screen rises until Enter World.
    pub stage: usize,
    /// Bumped on every change, so the menu rebuilds once.
    pub version: u32,
}

impl Selection {
    fn restore(&mut self, account: &profile::AccountSave, catalog: &crate::entities::CharCreate) {
        let hero = account.hero();
        self.class = Some(account.active_class);
        self.map = account.active_map;
        self.looks = hud::looks_for(&data::CLASSES[account.active_class], catalog);
        self.look = self
            .looks
            .iter()
            .position(|&(_, r, s)| (r, s) == (hero.race, hero.sex));
        self.version += 1;
    }

    pub fn class_def(&self) -> Option<&'static ClassDef> {
        self.class.map(|i| &data::CLASSES[i])
    }

    pub fn map_def(&self) -> &'static data::MapDef {
        &data::MAPS[self.map.min(data::MAPS.len() - 1)]
    }

    pub fn stage_def(&self) -> &'static data::MapDef {
        &data::MAPS[self.stage.min(data::MAPS.len() - 1)]
    }
}

/// An ability the hero has, with its own cooldown.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Owned {
    #[serde(with = "resume::ability")]
    pub def: &'static AbilityDef,
    pub level: u8,
    pub cd: f32,
    #[serde(default)]
    affixes: draft::Affixes,
}

impl Owned {
    const DURATION_PER_RANK: f32 = 0.03;
    /// Gentle baseline per upgrade. Real spikes come from rolled quality affixes,
    /// talents and gear rather than explosive automatic scaling every level.
    fn power_per_rank(&self) -> f32 {
        if self.def.damage == 0. && self.def.dot == 0. {
            0.04
        } else {
            0.08
        }
    }
    pub fn damage_mult(&self) -> f32 {
        1.0 + self.power_per_rank() * f32::from(self.level.saturating_sub(1))
    }
    fn base_cooldown(&self) -> f32 {
        self.def.cooldown
    }
    #[cfg(test)]
    pub fn cooldown(&self, stats: &Stats) -> f32 {
        math::cadence(self.base_cooldown(), stats.haste).0
    }
    pub fn count(&self) -> u32 {
        let n = self.def.count + u32::from(self.affixes.targets);
        if self.def.spell == styles::PAIN {
            return n + u32::from(self.level.saturating_sub(1).min(4));
        }
        n
    }
    pub fn radius(&self, stats: &Stats) -> f32 {
        self.def.radius * stats.area * (1. + draft::Affixes::percent(self.affixes.area))
    }
    pub fn duration(&self) -> f32 {
        self.def.duration * (1.0 + Self::DURATION_PER_RANK * f32::from(self.level.saturating_sub(1)))
    }
}

/// The hero's derived numbers, from the base and the passives.
#[derive(Clone, Copy)]
pub(super) struct Stats {
    combat: math::Combat,
    pub might: f32,
    pub max_hp: f32,
    pub speed: f32,
    pub regen: f32,
    pub haste: f32,
    pub area: f32,
    pub magnet: f32,
    pub growth: f32,
    pub armor: f32,
    pub crit: f32,
}

impl Stats {
    /// Fixed base damage from a proc or summon. Damage copied from an earlier
    /// hit already contains both modifiers and must not be scaled again.
    fn skill_damage(&self, base: f32) -> f32 {
        if base > 0. {
            (base + self.combat.flat) * self.might
        } else {
            0.
        }
    }
}

pub(super) const BASE_HP: f32 = 120.0;
pub(super) const BASE_SPEED: f32 = 7.0;
pub(super) const BASE_MAGNET: f32 = 4.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Notice {
    Approaching(&'static str),
    Surrounded,
    Floor(u32),
    Slaughter,
    Frenzy,
    FinalCache,
    CacheNeedsGold(u64),
    Explosive,
    Achievement(usize),
    Mount(usize),
    Rare(usize),
    Slain(&'static str),
    Learn(&'static str),
    Opened(&'static str),
    Talent(u32),
    Gear(gear::Piece, u8),
    Relic(gear::Relic),
}

/// Persistent systems contribute to this once per new run in RunSetup, **not** on each resume.
/// Percent bonuses are fractions (0.1 = 10%). Regeneration and armor are flat.
#[derive(Default, Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct RunBonuses {
    combat: math::Combat,
    talents: talents::Build,
    defense: talents::Defense,
    gear: gear::Loadout,
    pub might: f32,
    pub max_hp: f32,
    pub speed: f32,
    pub regen: f32,
    pub haste: f32,
    pub area: f32,
    pub magnet: f32,
    pub growth: f32,
    pub armor: f32,
    pub crit: f32,
    enhancements: std::collections::HashMap<String, f32>,
    echoes: std::collections::HashMap<u32, f32>,
    dry_cards: u8,
    paid_rolls: u8,
    luck: f32,
    pub rerolls: u32,
    pub banishes: u32,
    banished: std::collections::HashSet<hud::Power>,
    pub skips: u32,
    pub first_four: bool,
    pub flags: std::collections::HashSet<String>,
    pub nums: std::collections::HashMap<String, f32>,
}

impl RunBonuses {
    fn extra(&self, key: &str) -> f32 {
        self.enhancements.get(key).copied().unwrap_or_default()
    }
    fn apply(&self, s: &mut Stats) {
        s.might *= 1. + self.might;
        s.max_hp *= 1. + self.max_hp;
        s.speed *= 1. + self.speed;
        s.regen += self.regen;
        s.haste += self.haste;
        s.area += self.area;
        s.magnet *= 1. + self.magnet;
        s.growth *= 1. + self.growth;
        s.armor += self.armor;
        s.crit += self.crit;
    }
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct RunSetup;

fn finish_setup(mut run: ResMut<Run>) {
    if run.fresh {
        debug!(
            "survivors: new run with {} rerolls, {} banishes, {} skips, {} flags and {} modifiers",
            run.bonuses.rerolls,
            run.bonuses.banishes,
            run.bonuses.skips,
            run.bonuses.flags.len(),
            run.bonuses.nums.len()
        );
        let starters = talents::starting_spells(&run.bonuses, run.pool()[0]);
        if !starters.is_empty() {
            run.abilities.clear();
            for key in starters.into_iter().take(data::MAX_ABILITIES) {
                run.abilities.push(Owned {
                    affixes: Default::default(),
                    def: data::ability(key),
                    level: 1,
                    cd: 0.4,
                });
            }
        }
        run.hp = run.stats().max_hp * run.starting_health;
        run.awaiting_move = !run.training && run.elapsed == 0.0;
        run.chat_log.clear();
        run.chat_text.clear();
        run.chat_ver = run.chat_ver.wrapping_add(1);
        run.fresh = false;
    }
}

/// Effective damage against live enemies. Overkill, blocked hits and dead targets are excluded.
#[derive(Default, Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(super) struct DamageStat {
    pub total: f64,
    pub crits: u32,
    pub hits: u32,
}

/// One run's state.
#[derive(Resource, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Run {
    journey: endgame::Journey,
    #[serde(default)]
    finale: Option<chest::Finale>,
    #[serde(default)]
    daily: Option<daily::Challenge>,
    difficulty: difficulty::Difficulty,
    #[serde(with = "resume::class")]
    pub class: &'static ClassDef,
    pub race: u8,
    pub elapsed: f32,
    pub kills: u32,
    pub level: u32,
    pub xp: f32,
    pub hp: f32,
    pub abilities: Vec<Owned>,
    #[serde(with = "resume::passives")]
    pub passives: Vec<(&'static PassiveDef, u8)>,
    // Excess mitigation retaliates immediately and empowers subsequent casts for four seconds.
    counter: (f32, f32),
    #[serde(skip)]
    retaliations: Vec<(Entity, f32)>,
    pub shield: f32,
    pub shield_t: f32,
    pub immune_t: f32,
    pub thorns: f32,
    pub thorns_t: f32,
    pub thorns_spell: u32,
    pub heal_rate: f32,
    pub heal_t: f32,
    /// Temporary self-buffs from Buff abilities: `(amount, expires_at)`.
    #[serde(default)]
    pub buff_might: (f32, f32),
    #[serde(default)]
    pub buff_haste: (f32, f32),
    #[serde(default)]
    pub buff_summon: (f32, f32),
    /// Spell, health per second, time left. Different heal-over-time casts coexist.
    pub heals: Vec<(u32, f32, f32)>,
    /// The class mobility's cooldown and running effect.
    mobile: mobility::MobilityState,
    pub pending_levels: u32,
    pub pending_chests: u32,
    #[serde(default)]
    pub pending_relic_chests: u32,
    #[serde(default)]
    pub world_chests_spawned: bool,
    #[serde(default)]
    pub world_chests_left: u32,
    #[serde(default)]
    pub world_chests_opened: u32,
    #[serde(skip)]
    pub cache_notice_at: f32,
    #[serde(default)]
    pub level_might: f32,
    #[serde(default)]
    pub level_hp: f32,
    #[serde(default)]
    pub level_regen: f32,
    pub hold_levels: bool,
    /// Early automatic drafts are spaced out. Manual banking can always override.
    #[serde(default)]
    pub auto_level_at: f32,
    pub boss_kills: u32,
    // Old snapshots already credited every pickup to AccountSave.gold.
    // Starting the new wallet at zero prevents doubling legacy income.
    #[serde(default)]
    pub run_gold: u64,
    #[serde(skip)]
    settlement: Option<endgame::Settlement>,
    pub blessing_damage: f32,
    pub blessing_health: f32,
    pub bosses: u32,
    pub rings: u32,
    pub won: bool,
    /// Seconds since the hero fell, while the death plays out.
    pub dead_t: Option<f32>,
    #[serde(skip)]
    pub next_guid: u64,
    shadow: styles::Shadow,
    #[serde(skip)]
    projections: Vec<(Entity, f32)>,
    #[serde(skip)]
    returning: Vec<(Entity, f32, Vec3, f32)>,
    events: events::State,
    #[serde(default)]
    ride: mounts::Ride,
    #[serde(default)]
    hunt: rare::Hunt,
    #[serde(skip)]
    sounds: cues::Feedback,
    #[serde(skip)]
    pub training: bool,
    avatar: Option<Box<resume::Avatar>>,
    #[serde(skip)]
    pub training_panel: bool,
    #[serde(skip)]
    training_quality: draft::Rarity,
    pub meter_began: f32,
    pub damage_done: f64,
    pub by_spell: std::collections::HashMap<u32, DamageStat>,
    pub bonuses: RunBonuses,
    #[serde(skip)]
    fresh: bool,
    starting_health: f32,
    pub picks: u32,
    /// Bumped whenever abilities or passives change, so the HUD rebuilds the icon rows once.
    pub version: u32,
    #[serde(default)]
    pub awaiting_move: bool,
    #[serde(skip)]
    pub chat_log: std::collections::VecDeque<Notice>,
    #[serde(skip)]
    pub chat_text: std::collections::VecDeque<(String, Color)>,
    #[serde(skip)]
    pub chat_ver: u32,
    #[serde(skip)]
    pub banners: std::collections::VecDeque<(Notice, f32)>,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            journey: default(),
            finale: None,
            daily: None,
            difficulty: default(),
            class: &data::CLASSES[0],
            race: 0,
            elapsed: 0.0,
            kills: 0,
            level: 1,
            xp: 0.0,
            hp: BASE_HP,
            abilities: Vec::new(),
            passives: Vec::new(),
            counter: default(),
            retaliations: default(),
            shield: 0.0,
            shield_t: 0.0,
            immune_t: 0.0,
            thorns: 0.0,
            thorns_t: 0.0,
            thorns_spell: 0,
            heal_rate: 0.0,
            heal_t: 0.0,
            buff_might: (0.0, 0.0),
            buff_haste: (0.0, 0.0),
            buff_summon: (0.0, 0.0),
            heals: Vec::new(),
            mobile: mobility::MobilityState::default(),
            pending_levels: 0,
            pending_chests: 0,
            pending_relic_chests: 0,
            world_chests_spawned: false,
            world_chests_left: 0,
            world_chests_opened: 0,
            cache_notice_at: 0.0,
            level_might: 0.0,
            level_hp: 0.0,
            level_regen: 0.0,
            hold_levels: false,
            auto_level_at: 0.,
            boss_kills: 0,
            run_gold: 0,
            settlement: None,
            blessing_damage: 0.0,
            blessing_health: 0.0,
            bosses: 0,
            rings: 0,
            won: false,
            dead_t: None,
            next_guid: 1,
            shadow: default(),
            projections: default(),
            returning: default(),
            events: default(),
            ride: default(),
            hunt: default(),
            sounds: default(),
            training: false,
            avatar: None,
            training_panel: false,
            training_quality: default(),
            meter_began: 0.,
            damage_done: 0.0,
            by_spell: default(),
            bonuses: default(),
            fresh: false,
            starting_health: 1.,
            picks: 0,
            version: 0,
            awaiting_move: false,
            chat_log: default(),
            chat_text: default(),
            chat_ver: 0,
            banners: default(),
        }
    }
}

impl Run {
    fn evolved_pain(&self, def: &AbilityDef, rank: u8) -> bool {
        def.spell == styles::PAIN
            && rank >= data::MAX_ABILITY_LEVEL
            && self.primary() == talents::Spec::Shadow
    }

    fn primary(&self) -> talents::Spec {
        draft::main_spec(
            self.class.id,
            self.class.start,
            &self.bonuses.talents.points,
        )
    }
    fn style(&self) -> &'static styles::Style {
        styles::for_spec(self.primary(), &self.bonuses.talents.points)
    }
    fn pool(&self) -> &'static [&'static str; 8] {
        draft::pool(self.primary())
    }
    fn affixes(&self, spell: u32) -> draft::Affixes {
        let key = if spell == styles::TOUCH {
            styles::PAIN
        } else {
            spell
        };
        self.abilities
            .iter()
            .find(|o| o.def.spell == key)
            .map(|o| o.affixes)
            .unwrap_or_default()
    }
    fn luck(&self, chest: bool) -> draft::Luck {
        let dwarf = if self.race == 3 { 0.10 } else { 0. };
        draft::Luck::new(
            self.elapsed,
            self.difficulty.rank(),
            self.journey.floor,
            self.bonuses.luck + dwarf,
            chest,
        )
    }
    pub fn stats(&self) -> Stats {
        let mut s = Stats {
            combat: self.bonuses.combat,
            might: 1.0,
            max_hp: BASE_HP,
            speed: BASE_SPEED,
            regen: 0.0,
            haste: 0.0,
            area: 1.0,
            magnet: BASE_MAGNET,
            growth: 1.0,
            armor: 0.0,
            crit: 0.05,
        };
        // Tanky classes start tougher, cloth starts quicker.
        match self.class.id {
            1 | 2 => s.max_hp += 40.0,
            7 | 11 | 3 | 4 => s.max_hp += 15.0,
            _ => s.speed += 0.5,
        }
        for &(p, level) in &self.passives {
            let v = p.per_level * (f32::from(level) + self.bonuses.extra(p.key));
            match p.stat {
                Stat::Might => s.might += v,
                Stat::MaxHp => s.max_hp *= 1.0 + v,
                Stat::Speed => s.speed *= 1.0 + v,
                Stat::Regen => s.regen += v,
                Stat::Haste => s.haste += v,
                Stat::Area => s.area += v,
                Stat::Magnet => s.magnet *= 1.0 + v,
                Stat::Growth => s.growth += v,
                Stat::Armor => s.armor += v,
                Stat::Crit => s.crit += v,
            }
        }
        // Base per-level hero growth (1:1 Azeroth Survivors: +3% dmg, +11 HP, +0.08 HP/s per level).
        s.might += self.level_might;
        s.max_hp += self.level_hp;
        s.regen += self.level_regen;
        self.bonuses.apply(&mut s);
        if self.counter.1 > self.elapsed {
            s.combat.flat += self.counter.0;
        }
        self.bonuses.talents.stats(&mut s, self.elapsed, self.hp);
        if self.buff_might.1 > self.elapsed {
            s.might *= 1. + self.buff_might.0;
        }
        if self.buff_haste.1 > self.elapsed {
            s.haste += self.buff_haste.0;
        }
        if self.buff_summon.1 > self.elapsed {
            s.combat.summon += self.buff_summon.0;
        }
        s.combat.pain_crit |= self.primary() == talents::Spec::Shadow;
        self.events.buff(&mut s, self.elapsed);
        s.might *= (1.0 + self.blessing_damage) * (1. + s.combat.independent);
        s.max_hp *= 1.0 + self.blessing_health;
        s.combat.flat += s.combat.vital_power * (s.max_hp + s.armor);
        s
    }

    fn record_damage(&mut self, spell: u32, amount: f32, crit: bool) {
        if amount <= 0. {
            return;
        }
        if self.class.id == 5 && self.primary() == talents::Spec::Shadow {
            self.shadow.absorb(spell, amount);
        }
        let hit = self.by_spell.entry(spell).or_default();
        hit.total += f64::from(amount);
        hit.hits += 1;
        hit.crits += u32::from(crit);
        self.damage_done += f64::from(amount);
        if crit || amount > 450. {
            self.events.impact(self.elapsed, amount > 450.);
        }
    }

    pub fn push_chat(&mut self, notice: Notice) {
        if self.chat_log.len() >= 6 {
            self.chat_log.pop_front();
        }
        self.chat_log.push_back(notice);
        self.chat_ver = self.chat_ver.wrapping_add(1);
    }

    pub fn push_chat_line(&mut self, line: impl Into<String>, color: Color) {
        if self.chat_text.len() >= 6 {
            self.chat_text.pop_front();
        }
        self.chat_text.push_back((line.into(), color));
        self.chat_ver = self.chat_ver.wrapping_add(1);
    }

    pub fn announce(&mut self, notice: Notice, seconds: f32) {
        self.sounds.drop(notice);
        self.banners.push_back((notice, seconds));
        self.push_chat(notice);
    }

    pub fn level_up(&mut self) {
        self.sounds.level = true;
        self.level += 1;
        self.pending_levels += 1;
        self.level_might += 0.03;
        self.level_hp += 11.0;
        self.level_regen += 0.08;
        let cap = self.stats().max_hp;
        self.hp = (self.hp + 11.0).min(cap);
        self.push_chat_line(
            "你获得了 +3% 伤害、+11 最大生命值和每秒 +0.08 生命值。",
            Color::srgb(0.96, 0.92, 0.46),
        );
        if self.level == mobility::LEARN_LEVEL {
            if let Some(m) = mobility::for_class(self.class.id) {
                self.announce(Notice::Learn(m.name), 4.0);
            }
        }
    }

    pub fn guid(&mut self) -> u64 {
        self.next_guid += 1;
        self.next_guid
    }
}

/// xorshift64*: the mode's dice, seeded from the clock.
#[derive(Resource)]
pub(super) struct Rng(u64);

impl Default for Rng {
    fn default() -> Self {
        let seed = web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self(seed | 1)
    }
}

impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform in `[0, 1)`.
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
    pub fn index(&mut self, len: usize) -> usize {
        (self.next_u64() % len.max(1) as u64) as usize
    }
}

fn pause(mut time: ResMut<Time<Virtual>>) {
    time.pause();
}

fn unpause(mut time: ResMut<Time<Virtual>>) {
    time.unpause();
}

/// Back at the menu: everything the last run spawned goes, and the run starts over.
fn reset_run(
    mut commands: Commands,
    spawned: Query<Entity, With<RunEntity>>,
    account: Res<profile::AccountSave>,
    mut run: ResMut<Run>,
    mut pending: ResMut<abilities::PendingHits>,
    mut spawner: ResMut<enemies::Spawner>,
    mut selection: ResMut<Selection>,
) {
    for e in &spawned {
        commands.entity(e).despawn();
    }
    // Guids stay unique across runs: caches keyed by guid may outlive a despawn by a frame.
    if run.training || run.daily.is_some() {
        selection.map = account.active_map;
        selection.stage = selection.map;
    }
    let next_guid = run.next_guid;
    *run = Run {
        next_guid,
        ..Run::default()
    };
    pending.0.clear();
    *spawner = enemies::Spawner::default();
    // The preview hero is respawned for the look still picked.
    selection.version += 1;
}

#[cfg(test)]
mod run_tests {
    use super::*;
    #[test]
    fn damage_by_spell_and_total_agree() {
        let mut r = Run::default();
        r.record_damage(1, 25., true);
        r.record_damage(1, 4.5, false);
        r.record_damage(2, 8., true);
        r.record_damage(2, -1., true);
        assert_eq!(r.damage_done, 37.5);
        assert_eq!(r.by_spell[&1].crits, 1);
        assert_eq!(r.by_spell[&2].crits, 1);
        assert_eq!(
            r.by_spell.values().map(|s| s.total).sum::<f64>(),
            r.damage_done
        );
    }

    #[test]
    fn starting_bonuses_apply_once_and_the_fourth_card_only_on_first_pick() {
        let mut app = App::new();
        let run = Run {
            fresh: true,
            ..default()
        };
        app.insert_resource(run)
            .configure_sets(Update, RunSetup.run_if(|r: Res<Run>| r.fresh))
            .add_systems(
                Update,
                (|mut r: ResMut<Run>| {
                    r.bonuses.max_hp += 0.5;
                    r.bonuses.first_four = true;
                })
                .in_set(RunSetup),
            )
            .add_systems(Update, finish_setup.after(RunSetup));
        app.update();
        app.update();
        let mut run = app.world_mut().resource_mut::<Run>();
        assert_eq!(run.hp, 240.);
        run.pending_levels = 2;
        let mut offer = hud::Offer::default();
        let mut rng = Rng(42);
        offer.roll(&mut run, &mut rng);
        assert_eq!(offer.len(), 4);
        hud::pick(3, &mut run, &mut offer, &mut rng, &mut NextState::default());
        assert_eq!(offer.len(), 3);
    }
}
