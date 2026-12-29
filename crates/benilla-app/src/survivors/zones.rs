//! The campaign order and chest identity live in the same table. Map indices are
//! deliberately separate: pre-campaign profiles contain the original MAPS indices.
pub(super) mod combat;
pub(super) mod ground;
pub(super) mod ui;
use super::{
    data::{self, EnemyDef},
    difficulty::Difficulty,
    gear::loot_table::{self, TIMES, ZONES},
    menu::{LobbyCatalog, LobbyZone},
    profile::AccountSave,
    Selection,
};
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Skill {
    Rain,
    Rift,
    Charge,
    Guard,
}

struct Arena {
    /// Local time, in minutes. Stored independently of the user's system clock.
    minute: u32,
    /// CreatureDisplayInfo and world scale. Units consume absolute scale, not again
    /// multiplied by the DBC default. Named encounters share the classic models.
    models: [(u32, f32); 5],
    /// Signature and heroic variant, always distinct.
    skills: [Skill; 2],
}
use Skill::*;
#[rustfmt::skip]
const ARENAS: [Arena; ZONES.len()] = [
    // Elwynn Forest
    Arena {minute: 540, models: [(384, 2.05), (2541, 2.35), (610, 1.70), (2026, 2.12), (2029, 3.00)], skills: [Charge, Guard]},
    // Duskwood
    Arena {minute: 1190, models: [(963, 1.95), (518, 2.05), (1061, 1.55), (11412, 2.90), (2353, 3.00)], skills: [Rift, Rain]},
    // Warsong Gulch
    Arena {minute: 989, models: [(1912, 1.12), (14152, 1.26), (11658, 1.50), (14556, 1.54), (12449, 0.72)], skills: [Rain, Charge]},
    // Un'Goro Crater
    Arena {minute: 771, models: [(11319, 1.55), (8129, 1.95), (9050, 1.65), (5240, 0.87), (5305, 1.12)], skills: [Charge, Rain]},
    // Arathi Basin
    Arena {minute: 675, models: [(4582, 1.52), (4634, 1.55), (2608, 2.50), (3263, 2.70), (3284, 3.00)], skills: [Guard, Charge]},
    // Feralas
    Arena {minute: 448, models: [(2879, 1.75), (14416, 2.10), (14383, 0.62), (14173, 1.18), (14424, 2.34)], skills: [Guard, Rift]},
    // Gurubashi Arena
    Arena {minute: 963, models: [(15218, 1.75), (15217, 1.60), (11288, 1.80), (11311, 1.89), (15295, 2.65)], skills: [Rift, Guard]},
    // Scarlet Monastery
    Arena {minute: 1020, models: [(2040, 2.15), (2045, 2.30), (2041, 2.50), (2042, 2.60), (2043, 3.15)], skills: [Guard, Rain]},
    // Alterac Valley
    Arena {minute: 513, models: [(13989, 1.65), (12929, 0.84), (13444, 1.82), (10317, 0.81), (11460, 0.43)], skills: [Rain, Rift]},
    // Blackrock Mountain
    Arena {minute: 1090, models: [(8756, 2.64), (9668, 2.13), (8807, 3.25), (12029, 1.92), (11380, 0.43)], skills: [Rain, Guard]},
    // Scholomance
    Arena {minute: 1295, models: [(11071, 1.58), (7919, 1.45), (11135, 2.60), (11070, 2.72), (11072, 3.00)], skills: [Rift, Charge]},
    // Gates of Ahn'Qiraj
    Arena {minute: 832, models: [(15742, 1.66), (15376, 1.05), (15739, 0.57), (15432, 0.73), (15786, 0.96)], skills: [Rift, Rain]},
    // Naxxramas
    Arena {minute: 109, models: [(15931, 0.56), (16590, 2.35), (16174, 1.64), (16033, 0.45), (15945, 2.23)], skills: [Rift, Guard]},
];

pub(super) fn bosses(zone: usize) -> Vec<EnemyDef> {
    let base = [11, 26, 29, 52, 35, 40, 45, 41, 51, 55, 58, 60, 60][zone];
    ZONES[zone]
        .bosses
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let (display, scale) = ARENAS[zone].models[i];
            EnemyDef {
                name: n.0,
                display,
                scale,
                level: (base + i as u32).min(63),
                hp: [600., 1850., 4400., 8800., 23800.][i],
                speed: [4.35, 4.55, 4.75, 4.95, 5.3][i],
                damage: [15., 24., 32., 42., 65.][i],
                xp: [45, 90, 145, 220, 350][i],
                big: true,
            }
        })
        .collect()
}
pub(super) fn index(map: usize) -> Option<usize> {
    data::MAPS.get(map).and_then(|m| loot_table::zone(m.name))
}
pub(super) fn map(zone: usize) -> usize {
    data::MAPS
        .iter()
        .position(|m| m.name == ZONES[zone].name.0)
        .expect("campaign map")
}
pub(super) const ONYXIA_LAIR: usize = 25;
pub(super) const HALLS: [usize; 3] = [1, 14, ONYXIA_LAIR];
pub(super) fn hall(map: usize) -> bool {
    HALLS.contains(&map)
}
pub(super) fn progress_zone(selected: usize) -> Option<usize> {
    if selected == ONYXIA_LAIR {
        Some(9)
    } else if hall(selected) {
        Some(ZONES.len() - 1)
    } else {
        index(selected)
    }
}
pub(super) fn halls_open(a: &AccountSave) -> bool {
    a.max_heroic_by_zone.contains_key("naxxramas")
}
pub(super) fn hall_open(a: &AccountSave, map: usize) -> bool {
    if map == ONYXIA_LAIR {
        a.max_heroic_by_zone.contains_key("blackrock_mountain") || halls_open(a)
    } else {
        halls_open(a)
    }
}
pub(super) fn minute(stage: usize) -> u32 {
    if hall(stage) {
        return match stage {
            1 => 1120,
            ONYXIA_LAIR => 1045,
            _ => 415,
        };
    }
    index(stage).map_or(780, |z| ARENAS[z].minute)
}
pub(super) fn skills(zone: usize) -> [Skill; 2] {
    ARENAS[zone].skills
}
pub(super) fn unlocked(a: &AccountSave, zone: usize) -> bool {
    zone == 0 || a.unlocked_zones.iter().any(|k| k == ZONES[zone].key)
}
/// Only campaign keys count. Unknown entries in imported accounts, daily
/// challenges and endless arenas cannot bypass progression.
pub(super) fn highest_heroic(a: &AccountSave) -> u8 {
    ZONES
        .iter()
        .filter_map(|z| a.max_heroic_by_zone.get(z.key).copied())
        .max()
        .unwrap_or(0)
        .min(5)
}
pub(super) fn clear(a: &mut AccountSave, zone: usize, d: Difficulty) {
    let key = ZONES[zone].key;
    super::gear::promote(a, zone, d.rank());
    let record = a.max_heroic_by_zone.entry(key.into()).or_default();
    *record = (*record).max(d.rank());
    if zone + 1 < ZONES.len() && !unlocked(a, zone + 1) {
        a.unlocked_zones.push(ZONES[zone + 1].key.into());
    }
}
pub(super) fn catalog(a: &AccountSave, selected: usize) -> LobbyCatalog {
    let zone = progress_zone(selected)
        .filter(|z| unlocked(a, *z))
        .unwrap_or_default();
    LobbyCatalog {
        zones: ZONES
            .iter()
            .enumerate()
            .map(|(i, z)| LobbyZone {
                map: map(i),
                unlocked: unlocked(a, i),
                timeline: TIMES
                    .into_iter()
                    .zip(z.bosses.iter().map(|b| b.0))
                    .collect(),
            })
            .chain(HALLS.into_iter().map(|map| LobbyZone {
                map,
                unlocked: hall_open(a, map),
                timeline: vec![],
            }))
            .collect(),
        difficulties: Difficulty::all()
            .map(|d| {
                let mut row = d.row(a, zone);
                if hall(selected) {
                    row.cleared = false;
                }
                row
            })
            .collect(),
    }
}

pub(super) fn refresh(a: Res<AccountSave>, sel: Res<Selection>, mut rows: ResMut<LobbyCatalog>) {
    if !a.is_changed() && !sel.is_changed() && !rows.zones.is_empty() {
        return;
    }
    let next = catalog(
        &a,
        if sel.class.is_none() {
            a.active_map
        } else {
            sel.map
        },
    );
    if *rows != next {
        *rows = next;
    }
}

pub(super) fn due(elapsed: f32) -> u32 {
    TIMES.partition_point(|&beat| elapsed >= beat as f32) as u32
}

pub(super) fn rings(elapsed: f32) -> u32 {
    [45., 150., 270., 390., 525.].partition_point(|&beat| elapsed >= beat) as u32
}

#[cfg(test)]
mod tests;
