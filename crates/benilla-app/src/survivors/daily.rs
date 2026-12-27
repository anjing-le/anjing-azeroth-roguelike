//! Today's map and modifiers use a separate stream from the player's run.
//! Save the original calendar date so crossing midnight never re-rolls a challenge.
use super::{
    difficulty::Rules, gear::loot_table::ZONES, i18n::Locale, profile::AccountSave, zones, Rng, Run,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

#[cfg(unix)]
pub(super) fn today() -> String {
    let now = benilla_ui::civil::unix_seconds();
    let stamp = now as libc::time_t;
    let mut local = std::mem::MaybeUninit::<libc::tm>::uninit();
    // SAFETY: localtime_r initializes the caller-owned tm on success only.
    if !unsafe { libc::localtime_r(&stamp, local.as_mut_ptr()) }.is_null() {
        let t = unsafe { local.assume_init() };
        return format!(
            "{:04}-{:02}-{:02}",
            t.tm_year + 1900,
            t.tm_mon + 1,
            t.tm_mday
        );
    }
    let t = benilla_ui::civil::from_unix(now);
    format!("{:04}-{:02}-{:02}", t.year, t.month, t.day)
}
#[cfg(windows)]
pub(super) fn today() -> String {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};
    let mut t = std::mem::MaybeUninit::<SYSTEMTIME>::uninit();
    // SAFETY: GetLocalTime always initializes the supplied SYSTEMTIME.
    let t = unsafe {
        GetLocalTime(t.as_mut_ptr());
        t.assume_init()
    };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}
#[cfg(target_arch = "wasm32")]
pub(super) fn today() -> String {
    let t = js_sys::Date::new_0();
    format!(
        "{:04}-{:02}-{:02}",
        t.get_full_year(),
        t.get_month() + 1,
        t.get_date()
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Affix {
    Fortified,
    Savage,
    Swift,
    Bolstering,
    Explosive,
    Relentless,
}
impl Affix {
    const ALL: [Self; 6] = [
        Self::Fortified,
        Self::Savage,
        Self::Swift,
        Self::Bolstering,
        Self::Explosive,
        Self::Relentless,
    ];
    fn apply(self, r: &mut Rules) {
        match self {
            Self::Fortified => r.hp *= 1.32,
            Self::Savage => r.damage *= 1.25,
            Self::Swift => r.speed *= 1.15,
            Self::Bolstering => r.bolstering = true,
            Self::Explosive => r.explosive = true,
            Self::Relentless => r.cd *= 0.72,
        }
    }
    pub fn name(self, l: Locale) -> &'static str {
        match self {
            Self::Fortified => l.text("Fortified", "坚韧"),
            Self::Savage => l.text("Savage", "凶残"),
            Self::Swift => l.text("Swift", "迅捷"),
            Self::Bolstering => l.text("Bolstering", "激励"),
            Self::Explosive => l.text("Explosive", "易爆"),
            Self::Relentless => l.text("Relentless", "无情"),
        }
    }
    pub fn hint(self, l: Locale) -> &'static str {
        match self {
            Self::Fortified => l.text("Enemies have 32% more health.", "敌人生命提高 32%"),
            Self::Savage => l.text("Enemies deal 25% more damage.", "敌人伤害提高 25%"),
            Self::Swift => l.text("Enemies move 15% faster.", "敌人移动速度提高 15%"),
            Self::Bolstering => l.text("Deaths empower nearby enemies.", "敌人死亡时强化周围同伴"),
            Self::Explosive => l.text(
                "Destroy explosive orbs before they detonate.",
                "及时击破会爆炸的法球",
            ),
            Self::Relentless => l.text("Boss cooldowns are 28% shorter.", "首领技能冷却缩短 28%"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Challenge {
    pub day: String,
    zone: usize,
    pub affixes: [Affix; 2],
}
impl Default for Challenge {
    fn default() -> Self {
        Self::for_day(today())
    }
}
impl Challenge {
    // Fixed byte order, constants and generator. Never use a randomized HashMap hasher.
    fn seed(day: &str) -> u64 {
        day.bytes()
            .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
            })
            .max(1)
    }
    pub fn for_day(day: String) -> Self {
        let mut rng = Rng(Self::seed(&day));
        let zone = rng.index(ZONES.len());
        let mut pool = Affix::ALL;
        for i in 0..2 {
            let k = i + rng.index(pool.len() - i);
            pool.swap(i, k);
        }
        Self {
            day,
            zone,
            affixes: [pool[0], pool[1]],
        }
    }
    pub fn start(&self, r: &mut Run, rng: &mut Rng) {
        r.daily = Some(self.clone());
        *rng = Rng(Self::seed(&self.day));
    }
    pub fn valid(&self, map: usize) -> bool {
        self.day.len() == 10
            && self.day.bytes().enumerate().all(|(i, b)| {
                if matches!(i, 4 | 7) {
                    b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            })
            && *self == Self::for_day(self.day.clone())
            && self.map() == map
    }
    pub fn map(&self) -> usize {
        zones::map(self.zone)
    }
    pub fn title(&self, l: Locale) -> String {
        format!(
            "{} · {} + {}",
            l.text("Daily", "每日"),
            self.affixes[0].name(l),
            self.affixes[1].name(l)
        )
    }
    pub fn apply(&self, r: &mut Rules) {
        for a in self.affixes {
            a.apply(r);
        }
    }
    pub fn best(&self, a: &AccountSave, l: Locale) -> String {
        let Some(s) = a.daily_bests.get(&self.day) else {
            return l.text("No score yet today", "今日暂无成绩").to_owned();
        };
        let status = if s.floor > 0 {
            format!("{} {}", l.text("Floor", "无尽"), s.floor)
        } else if s.cleared {
            l.text("Cleared", "通关").into()
        } else {
            format!("{} {}", s.bosses, l.text("bosses", "首领"))
        };
        format!(
            "{}   ·   {status}   ·   {} {}",
            l.text("Best", "最佳"),
            s.kills,
            l.text("kills", "击杀")
        )
    }
}

// Field order is the leaderboard's comparison order. Prefer reaching the
// final chest, then the highest floor, boss kills and finally total kills.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(super) struct Score {
    cleared: bool,
    floor: u32,
    bosses: u32,
    kills: u32,
}
fn submit(r: &Run, a: &mut AccountSave) {
    let Some(challenge) = &r.daily else {
        return;
    };
    let score = Score {
        cleared: r.journey.cleared,
        floor: r.journey.floor,
        bosses: r.boss_kills,
        kills: r.kills,
    };
    a.daily_bests
        .entry(challenge.day.clone())
        .and_modify(|s| *s = (*s).max(score))
        .or_insert(score);
}
pub(super) fn record(r: Res<Run>, mut a: ResMut<AccountSave>) {
    if r.daily.is_some() {
        submit(&r, &mut a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_day_is_reproducible_and_has_two_real_distinct_modifiers() {
        let mut maps = std::collections::HashSet::new();
        for i in 1..=31 {
            let challenge = Challenge::for_day(format!("2026-12-{i:02}"));
            maps.insert(challenge.map());
            assert!(challenge.valid(challenge.map()));
            assert_ne!(challenge.affixes[0], challenge.affixes[1]);
            let mut r = Run {
                daily: Some(challenge),
                ..default()
            };
            let k = r.rules();
            assert_eq!(
                [
                    k.hp > 1.,
                    k.damage > 1.,
                    k.speed > 1.,
                    k.bolstering,
                    k.explosive,
                    k.cd < 1.
                ]
                .into_iter()
                .filter(|b| *b)
                .count(),
                2
            );
            r.daily = None;
            assert_eq!(r.rules().hp, 1.);
        }
        assert!(maps.len() > 1);
    }
    #[test]
    fn daily_seeds_survive_a_restart_and_are_independent_of_prior_rolls() {
        use Affix::*;
        for (date, seed, zone, affixes) in [
            (
                "2024-02-29",
                0xb82e_8982_d744_d56c,
                11,
                [Relentless, Fortified],
            ),
            ("2026-12-27", 0x1861_a44c_1346_1647, 12, [Fortified, Swift]),
            ("2026-12-28", 0x1861_994c_1346_0396, 8, [Swift, Fortified]),
        ] {
            let day = Challenge::for_day(date.into());
            assert_eq!((day.zone, day.affixes), (zone, affixes));
            let mut run = Run::default();
            let mut rng = Rng(917);
            rng.next_u64();
            day.start(&mut run, &mut rng);
            assert_eq!(rng.0, seed);
            let json = serde_json::to_string(&run).unwrap();
            let after: Run = serde_json::from_str(&json).unwrap();
            let saved = after.daily.unwrap();
            assert_eq!(day, saved);
            assert!(saved.valid(zones::map(zone)));
            assert!(!saved.valid(zones::map((zone + 1) % ZONES.len())));
        }
    }
    #[test]
    fn scores_are_per_day_and_a_failed_retry_cannot_replace_a_clear() {
        let mut r = Run {
            daily: Some(Challenge::for_day("2026-12-27".into())),
            kills: 123,
            ..default()
        };
        let mut a = AccountSave::default();
        r.journey.cleared = true;
        submit(&r, &mut a);
        r.journey.cleared = false;
        r.kills = 500;
        submit(&r, &mut a);
        r.daily = Some(Challenge::for_day("2026-12-28".into()));
        submit(&r, &mut a);
        assert_eq!(a.daily_bests["2026-12-27"].kills, 123);
        assert_eq!(a.daily_bests["2026-12-28"].kills, 500);
    }
}
