//! One account shared by all classes. Data is replaced only after validation and an atomic write.
#[path = "save_code.rs"]
pub(super) mod save_code;

use super::data;
use crate::local_state;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
};

const FILE: &str = "survivors-save.json";
pub(super) const BACKUPS: usize = 5;
#[allow(dead_code)]
pub(super) const EXCHANGE: &str = "survivors-export.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Appearance {
    pub skin: u8,
    pub face: u8,
    pub hair_style: u8,
    pub hair_color: u8,
    pub facial_hair: u8,
}
impl Appearance {
    pub fn indices(self) -> [u8; 5] {
        [
            self.skin,
            self.face,
            self.hair_style,
            self.hair_color,
            self.facial_hair,
        ]
    }
    pub fn set(&mut self, values: [u8; 5]) {
        [
            self.skin,
            self.face,
            self.hair_style,
            self.hair_color,
            self.facial_hair,
        ] = values;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct CompanionSave {
    pub owned: HashSet<String>,
    pub active: Vec<String>,
}
impl Default for CompanionSave {
    fn default() -> Self {
        let mut c = Self {
            owned: default(),
            active: default(),
        };
        super::companion::normalize(&mut c);
        c
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preset {
    pub name: String,
    pub saved: bool,
    pub book: HashMap<String, u8>,
    pub choices: super::talents::Choices,
    pub gear: [Option<String>; 10],
    pub looks: [Option<String>; 10],
    pub helm: Option<String>,
    pub cloak: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct HeroProfile {
    pub presets: [Preset; 3],
    pub name: String,
    pub race: u8,
    pub sex: u8,
    pub appearance: Appearance,
    pub talent_loadouts: [HashMap<String, u8>; 3],
    pub choices: [super::talents::Choices; 3],
    pub active_loadout: usize,
    pub collected_gear: HashSet<String>,
    /// Highest earned grade by stable piece ID, including explicit white purchases.
    #[serde(default)]
    pub gear_quality: HashMap<String, u8>,
    pub equipped_gear: [Option<String>; 10],
    pub transmog_gear: [Option<String>; 10],
    pub cosmetic_helm: Option<String>,
    pub cosmetic_cloak: Option<String>,
}

impl HeroProfile {
    fn for_class(index: usize) -> Self {
        // Classic race defaults in CLASSES order. The live catalog validates imports again.
        let mut profile = Self {
            race: [1, 1, 3, 1, 1, 2, 1, 1, 4].get(index).copied().unwrap_or(1),
            ..default()
        };
        super::gear::normalize(index, &mut profile);
        profile
    }
    pub fn clamp_appearance(&mut self, catalog: &benilla_formats::CharCreateCatalog) -> [u8; 5] {
        let counts = catalog
            .ranges(self.race, self.sex)
            .map(|r| [r.skin, r.face, r.hair_style, r.hair_color, r.facial_hair])
            .unwrap_or([1; 5])
            .map(|n| n.max(1));
        let mut values = self.appearance.indices();
        for (i, v) in values.iter_mut().enumerate() {
            *v = (*v).min(counts[i] - 1);
        }
        self.appearance.set(values);
        counts
    }
}

#[derive(Resource, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct AccountSave {
    pub shared_talent_points: u32,
    pub talent_xp: u32,
    pub unlocked_zones: Vec<String>,
    pub max_heroic_by_zone: HashMap<String, u8>,
    pub endless_best_floor: u32,
    pub gold: u64,
    pub marks: u64,
    pub achievement_points: u32,
    pub achievements: HashSet<String>,
    pub perks: HashMap<String, u8>,
    pub companions: CompanionSave,
    pub mounts: super::mounts::Stable,
    pub daily_bests: HashMap<String, super::daily::Score>,
    pub unlocked_cosmetics: HashSet<String>,
    pub gear_misses: HashMap<String, u32>,
    pub codex_discovered: HashSet<String>,
    pub active_class: usize,
    pub heroes: Vec<HeroProfile>,
    pub active_map: usize,
}

impl Default for AccountSave {
    fn default() -> Self {
        Self {
            shared_talent_points: 0,
            talent_xp: 0,
            unlocked_zones: vec!["elwynn_forest".into()],
            max_heroic_by_zone: default(),
            endless_best_floor: 0,
            gold: 0,
            marks: 0,
            achievement_points: 0,
            achievements: default(),
            perks: default(),
            companions: default(),
            mounts: default(),
            daily_bests: default(),
            unlocked_cosmetics: default(),
            gear_misses: default(),
            codex_discovered: default(),
            active_class: 0,
            heroes: (0..data::CLASSES.len())
                .map(HeroProfile::for_class)
                .collect(),
            active_map: data::MAPS
                .iter()
                .position(|m| m.name == "Elwynn Forest")
                .unwrap_or_default(),
        }
    }
}

fn home() -> io::Result<PathBuf> {
    local_state::home().ok_or_else(|| io::Error::other("state storage unavailable"))
}
fn backup(dir: &Path, index: usize) -> PathBuf {
    dir.join(format!("survivors-save.backup-{}.json", index + 1))
}

#[allow(dead_code)] // JSON exchange and snapshots are also used by the in-game options panel.
impl AccountSave {
    pub fn hero(&self) -> &HeroProfile {
        &self.heroes[self.active_class]
    }
    pub fn hero_mut(&mut self) -> &mut HeroProfile {
        &mut self.heroes[self.active_class]
    }

    fn normalize(&mut self) {
        for (old, new) in [
            ("ungoro_crater", "zulfarrak"),
            ("feralas", "azshara"),
            ("scholomance", "stratholme"),
        ] {
            for key in &mut self.unlocked_zones {
                if key == old {
                    *key = new.into();
                }
            }
            if let Some(value) = self.max_heroic_by_zone.remove(old) {
                let n = self.max_heroic_by_zone.entry(new.into()).or_default();
                *n = (*n).max(value);
            }
            let prefix = format!("{old}:");
            let previous: Vec<_> = self
                .gear_misses
                .keys()
                .filter(|k| k.starts_with(&prefix))
                .cloned()
                .collect();
            for key in previous {
                let misses = self.gear_misses.remove(&key).unwrap_or_default();
                let n = self
                    .gear_misses
                    .entry(key.replacen(old, new, 1))
                    .or_default();
                *n = (*n).max(misses);
            }
        }
        super::companion::normalize(&mut self.companions);
        self.mounts.normalize();
        super::perks::normalize(self);
        self.shared_talent_points = self.shared_talent_points.min(51);
        self.max_heroic_by_zone
            .values_mut()
            .for_each(|v| *v = (*v).min(5));
        if !self.unlocked_zones.iter().any(|z| z == "elwynn_forest") {
            self.unlocked_zones.insert(0, "elwynn_forest".into());
        }
        self.heroes.truncate(data::CLASSES.len());
        while self.heroes.len() < data::CLASSES.len() {
            self.heroes.push(HeroProfile::for_class(self.heroes.len()));
        }
        if self.active_class >= self.heroes.len() {
            self.active_class = 0;
        }
        if self.active_map >= data::MAPS.len() {
            self.active_map = Self::default().active_map;
        }
        for (i, h) in self.heroes.iter_mut().enumerate() {
            if !(1..=8).contains(&h.race) {
                h.race = HeroProfile::for_class(i).race;
            }
            h.sex = h.sex.min(1);
            h.active_loadout = h.active_loadout.min(2);
            super::gear::normalize(i, h);
            h.name = h
                .name
                .chars()
                .filter(|c| !c.is_control())
                .take(12)
                .collect();
        }
        super::gear::migrate_qualities(self);
    }

    pub fn validate_looks(&mut self, catalog: &benilla_formats::CharCreateCatalog) {
        for (i, h) in self.heroes.iter_mut().enumerate() {
            if !catalog.allows(h.race, data::CLASSES[i].id) {
                h.race = HeroProfile::for_class(i).race;
            }
            h.clamp_appearance(catalog);
        }
    }

    pub fn from_json(text: &str) -> io::Result<Self> {
        let mut account: Self = serde_json::from_str(text)?;
        account.normalize();
        Ok(account)
    }
    pub fn to_json(&self) -> io::Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub(super) fn read(dir: &Path) -> io::Result<Self> {
        let main = dir.join(FILE);
        match local_state::read_to_string(&main).and_then(|s| Self::from_json(&s)) {
            Ok(a) => Ok(a),
            Err(err) => {
                for i in 0..BACKUPS {
                    if let Ok(a) = local_state::read_to_string(&backup(dir, i))
                        .and_then(|s| Self::from_json(&s))
                    {
                        warn!("survivors: recovered account from backup {}", i + 1);
                        return Ok(a);
                    }
                }
                Err(err)
            }
        }
    }
    pub fn load() -> Self {
        if let Some(dir) = local_state::home() {
            match Self::read(&dir) {
                Ok(account) => return account,
                Err(e) if e.kind() != io::ErrorKind::NotFound => {
                    warn!("survivors: could not load account: {e}")
                }
                _ => {
                    let mut a = Self::default();
                    if let Ok(s) = local_state::read_to_string(&dir.join("survivors-pick.txt")) {
                        a.migrate_pick(&s);
                    }
                    return a;
                }
            }
        }
        Self::default()
    }

    fn migrate_pick(&mut self, txt: &str) {
        let mut v = txt.split_whitespace();
        let (Some(c), Some(r), Some(s), Some(m)) = (
            v.next().and_then(|v| v.parse::<usize>().ok()),
            v.next().and_then(|v| v.parse::<u8>().ok()),
            v.next().and_then(|v| v.parse::<u8>().ok()),
            v.next().and_then(|v| v.parse::<usize>().ok()),
        ) else {
            return;
        };
        if c < self.heroes.len() && (1..=8).contains(&r) && s <= 1 && m < data::MAPS.len() {
            self.active_class = c;
            self.active_map = m;
            self.hero_mut().race = r;
            self.hero_mut().sex = s;
        }
    }

    pub(super) fn store(&self, dir: &Path) -> io::Result<()> {
        let main = dir.join(FILE);
        let text = self.to_json()?;
        match local_state::read_to_string(&main) {
            Ok(previous) => match Self::from_json(&previous) {
                Ok(old) if old == *self => return Ok(()),
                Ok(_) => {
                    for i in (1..BACKUPS).rev() {
                        match local_state::read_to_string(&backup(dir, i - 1)) {
                            Ok(past) => local_state::write_atomic(&backup(dir, i), &past)?,
                            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                            Err(e) => return Err(e),
                        }
                    }
                    local_state::write_atomic(&backup(dir, 0), &previous)?;
                }
                // Preserve the damaged file for manual recovery, never rotate it into a good slot.
                Err(_) => {
                    local_state::write_atomic(&dir.join("survivors-save.damaged.json"), &previous)?
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        local_state::write_atomic(&main, &text)
    }
    pub fn save(&self) -> io::Result<()> {
        self.store(&home()?)
    }
    pub fn export(&self) -> io::Result<()> {
        local_state::write_atomic(&home()?.join(EXCHANGE), &self.to_json()?)
    }
    #[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
    pub fn export_to(&self, path: &Path) -> io::Result<()> {
        // A user-selected directory is not our state folder. Never overwrite a
        // sibling .tmp file there with local_state::write_atomic.
        let json = self.to_json()?;
        if path.extension().is_none() {
            // Some Linux pickers don't append the filter's extension or check
            // for an existing file at this new path.
            use io::Write;
            return std::fs::File::create_new(path.with_extension("json"))?
                .write_all(json.as_bytes());
        }
        if !path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("json"))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected a .json file",
            ));
        }
        std::fs::write(path, json)
    }
    pub fn import(text: &str) -> io::Result<Self> {
        save_code::decode_account(text)
    }
    fn import_json(text: &str) -> io::Result<Self> {
        let value: serde_json::Value = serde_json::from_str(text)?;
        if !value
            .get("heroes")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|heroes| !heroes.is_empty())
        {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "missing heroes"));
        }
        Self::from_json(text)
    }
    pub fn import_file() -> io::Result<Self> {
        Self::import_from(&home()?.join(EXCHANGE))
    }
    pub fn import_from(path: &Path) -> io::Result<Self> {
        Self::import(&local_state::read_to_string(path)?)
    }
    pub fn restore(index: usize) -> io::Result<Self> {
        if index >= BACKUPS {
            return Err(io::Error::other("invalid backup number"));
        }
        Self::from_json(&local_state::read_to_string(&backup(&home()?, index))?)
    }
}

/// A pet can deliver several gold piles per frame. Only batch gold-only gains
/// during combat: an item, PRD roll, perk, level, pause or exit flushes at once.
#[derive(Default)]
pub(super) struct AutoSave {
    saved: Option<AccountSave>,
    deadline: Option<f64>,
}
impl AutoSave {
    fn due(&mut self, account: &AccountSave, now: f64, in_combat: bool) -> bool {
        let Some(old) = &mut self.saved else {
            return true;
        };
        if *old == *account {
            self.deadline = None;
            return false;
        }
        if in_combat && old.gold < account.gold {
            // Compare the rest of the snapshot without cloning the nine profiles.
            let gold = std::mem::replace(&mut old.gold, account.gold);
            let coins_only = *old == *account;
            old.gold = gold;
            if coins_only {
                return now >= *self.deadline.get_or_insert(now + 1.);
            }
        }
        true
    }
}
pub(super) fn persist(
    account: Res<AccountSave>,
    time: Res<Time<Real>>,
    phase: Res<State<super::Phase>>,
    next: Res<NextState<super::Phase>>,
    mut exits: MessageReader<AppExit>,
    mut state: Local<AutoSave>,
) {
    let quitting = exits.read().count() != 0;
    if !account.is_changed() && state.deadline.is_none() {
        return;
    }
    let playing = !quitting
        && *phase.get() == super::Phase::Playing
        && !matches!(&*next, NextState::Pending(_));
    let now = time.elapsed_secs_f64();
    if !account.is_changed() && playing && state.deadline.is_some_and(|d| now < d) {
        return;
    }
    if !state.due(&account, now, playing) || local_state::home().is_none() {
        return;
    }
    state.deadline = None;
    match account.save() {
        Ok(()) => state.saved = Some(account.clone()),
        Err(err) => warn!("survivors: could not save account: {err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_gold_can_wait_and_extraction_forces_it_to_disk() {
        let mut account = AccountSave::default();
        let mut state = AutoSave {
            saved: Some(account.clone()),
            ..default()
        };
        assert!(!state.due(&account, 1., true));
        account.gold = 9;
        assert!(!state.due(&account, 2., true));
        account.gold += 8;
        assert!(!state.due(&account, 2.7, true));
        assert!(state.due(&account, 2.7, false));
        assert!(state.due(&account, 3., true));
        assert_eq!(state.saved.as_ref().unwrap().gold, 0);
        state.deadline = None;
        account.gear_misses.insert("boss".into(), 1);
        assert!(state.due(&account, 3.1, true));
    }

    #[test]
    fn old_pick_only_migrates_if_well_formed() {
        let mut save = AccountSave::default();
        save.migrate_pick("6 7 1 2");
        assert_eq!(
            (
                save.active_class,
                save.hero().race,
                save.hero().sex,
                save.active_map
            ),
            (6, 7, 1, 2)
        );
        let expected = save.clone();
        save.migrate_pick("0 -1 4 19");
        assert_eq!(save, expected);
    }

    #[test]
    fn missing_fields_are_upgraded_and_bounds_repaired() {
        let a=AccountSave::from_json(r#"{"shared_talent_points":71,"active_class":999,"heroes":[{"name":"林","sex":3,"race":22,"active_loadout":8}],"unlocked_zones":[]}"#).unwrap();
        assert_eq!(a.heroes.len(), 9);
        assert_eq!(a.hero().name, "林");
        assert_eq!(a.hero().race, 1);
        assert_eq!(a.hero().sex, 1);
        assert_eq!(a.shared_talent_points, 51);
        assert_eq!(a.hero().active_loadout, 2);
        assert_eq!(a.unlocked_zones, ["elwynn_forest"]);
        assert!(AccountSave::import("{}").is_err());
        assert!(AccountSave::import("broken").is_err());
        assert_eq!(AccountSave::import(&a.to_json().unwrap()).unwrap(), a);
    }

    #[test]
    fn all_character_variants_use_real_appearance_ranges_and_starter_displays() {
        let data = benilla_formats::wow_data_or_skip!();
        let mut chain = benilla_formats::open_chain(&data).unwrap();
        let catalog = benilla_formats::CharCreateCatalog::load(&mut chain).unwrap();
        let items = benilla_formats::load_item_display_catalog(&mut chain).unwrap();
        let mut combinations = 0;
        for r in 1..=8 {
            for sex in 0..=1 {
                let mut profile = HeroProfile {
                    race: r,
                    sex,
                    ..default()
                };
                profile.appearance.set([255; 5]);
                let counts = profile.clamp_appearance(&catalog);
                assert_eq!(profile.appearance.indices(), counts.map(|n| n - 1));
                assert!(catalog.body_display(r, sex).is_some());
                for class in catalog.classes_for_race(r) {
                    combinations += 1;
                    for entry in catalog.start_outfit(r, class, sex) {
                        assert!(items.get(entry.display_id).is_some());
                    }
                }
            }
        }
        assert_eq!(combinations, 80);
        for (i, c) in data::CLASSES.iter().enumerate() {
            assert!(catalog.allows(HeroProfile::for_class(i).race, c.id));
            for &(_, display, ..) in c.weapons {
                assert!(items.get(display).is_some());
            }
        }
    }

    #[test]
    #[cfg(not(any(target_arch = "wasm32", target_os = "ios", target_os = "android")))]
    fn chosen_json_round_trip_never_touches_a_sibling_file() {
        let dir = std::env::temp_dir().join(format!("survivors-json-{}", rand::random::<u64>()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("存档 1.json");
        let sibling = path.with_extension("tmp");
        let account = AccountSave {
            gold: 711,
            ..default()
        };
        std::fs::write(&sibling, "keep").unwrap();
        account.export_to(&path).unwrap();
        assert_eq!(AccountSave::import_from(&path).unwrap(), account);
        assert_eq!(std::fs::read_to_string(&sibling).unwrap(), "keep");
        assert!(account.export_to(&path.with_extension("")).is_err());
        assert!(account.export_to(&sibling).is_err());
        account.export_to(&dir.join("second")).unwrap();
        assert_eq!(
            AccountSave::import_from(&dir.join("second.json")).unwrap(),
            account
        );
        std::fs::write(&path, "{}").unwrap();
        assert!(AccountSave::import_from(&path).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn previous_five_distinct_saves_survive_corruption() {
        let dir = std::env::temp_dir().join(format!(
            "survivors-backups-{}-{}",
            std::process::id(),
            rand::random::<u64>()
        ));
        std::fs::create_dir(&dir).unwrap();
        let mut a = AccountSave::default();
        for gold in 0..=7 {
            a.gold = gold;
            a.store(&dir).unwrap();
            a.store(&dir).unwrap();
        }
        for i in 0..5 {
            let prev =
                AccountSave::from_json(&local_state::read_to_string(&backup(&dir, i)).unwrap())
                    .unwrap();
            assert_eq!(prev.gold, 6 - i as u64);
        }
        assert!(!backup(&dir, 5).exists());
        local_state::write_atomic(&dir.join(FILE), "bad").unwrap();
        assert_eq!(AccountSave::read(&dir).unwrap().gold, 6);
        a.store(&dir).unwrap();
        assert_eq!(AccountSave::read(&dir).unwrap(), a);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
