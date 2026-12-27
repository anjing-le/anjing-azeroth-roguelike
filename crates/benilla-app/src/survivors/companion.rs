//! Friendly looters. A pet only attracts XP and coins. The regular pickup system
//! remains the sole owner of the balances, level queue, and despawns.
use super::{
    enemies::{Gem, GemKind},
    hero::{self, Hero},
    perks,
    profile::{AccountSave, CompanionSave},
    units::{self, flat, UnitSpec},
    Run,
};
use crate::creature_anim::{move_flags, MovementState};
use benilla_world::world_point::WorldPoint;
use bevy::prelude::*;

pub(super) struct Companion {
    pub key: &'static str,
    pub name: (&'static str, &'static str),
    pub display: u32,
    scale: f32,
    pub marks: u64,
}
pub(super) const PETS: [Companion; 2] = [
    Companion {
        key: "squirrel",
        name: ("Mechanical Squirrel", "机械松鼠"),
        display: 7937,
        scale: 2.25,
        marks: 0,
    },
    Companion {
        key: "whelp",
        name: ("Azure Whelpling", "蓝龙宝宝"),
        display: 6293,
        scale: 0.54,
        marks: 20,
    },
];

pub(super) fn normalize(c: &mut CompanionSave) {
    // Grant the starter once. An empty active list after dismissal must stay empty.
    if c.owned.insert(PETS[0].key.into()) {
        c.active.insert(0, PETS[0].key.into());
    }
    let mut seen = [false; 2];
    c.active.retain(|id| {
        let Some(i) = PETS.iter().position(|p| p.key == id) else {
            return false;
        };
        c.owned.contains(id) && !std::mem::replace(&mut seen[i], true)
    });
}

#[derive(Component)]
pub(super) struct Pet(usize);

#[derive(Debug, Clone, Copy)]
struct Fetch {
    range: f32,
    speed: f32,
    extra: u32,
    sweep: f32,
}
impl Fetch {
    fn from(a: &AccountSave) -> Self {
        let n = |key| f32::from(perks::rank(a, key));
        Self {
            range: 16. + 4. * n("long_leash"),
            speed: 11. + 2. * n("swift_paws"),
            extra: u32::from(perks::rank(a, "gold_finder")),
            sweep: 1. + 1.25 * n("orb_shepherd"),
        }
    }
    fn pickup(self, kind: GemKind, distance: f32) -> Option<GemKind> {
        match kind {
            GemKind::Gold(n) if distance <= 1.1 => {
                Some(GemKind::Gold(n.saturating_add(self.extra)))
            }
            GemKind::Xp(_) if distance <= self.sweep => Some(kind),
            _ => None,
        }
    }
}
fn anchor(h: &Transform, i: usize) -> Vec3 {
    h.translation + h.rotation * Vec3::new(if i == 0 { -1.55 } else { 1.55 }, 0., 1.85)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn fetch(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<Run>,
    a: Res<AccountSave>,
    world: WorldPoint,
    hero: Query<&Transform, (With<Hero>, Without<Pet>)>,
    mut pets: Query<(&Pet, &mut Transform, &mut MovementState)>,
    mut gems: Query<(Entity, &Transform, &mut Gem), Without<Pet>>,
) {
    let Ok(h) = hero.single() else { return };
    if run.dead_t.is_some() || a.companions.active.is_empty() {
        return;
    }
    let stats = Fetch::from(&a);
    let magnet = run.stats().magnet;
    let pos = h.translation;
    // A portal removes the old region's actors. Recreate each active companion once.
    for (i, p) in PETS.iter().enumerate() {
        if !a.companions.active.iter().any(|s| s == p.key)
            || pets.iter().any(|(pet, ..)| pet.0 == i)
        {
            continue;
        }
        let id = units::spawn_unit(
            &mut commands,
            &UnitSpec {
                serial: run.guid(),
                display: p.display,
                scale: p.scale,
                level: 1,
                faction: units::FACTION_FRIENDLY,
                bytes0: 1 << 8,
                weapons: &[],
                sheath: 0,
            },
            anchor(h, i),
            0.,
        );
        commands.entity(id).insert(Pet(i));
    }
    let mut reserved = None;
    for (pet, mut tf, mut motion) in &mut pets {
        let home = anchor(h, pet.0);
        if hero::reach(tf.translation, pos) > stats.range + 12. {
            tf.translation = home;
        }
        let target = gems
            .iter()
            .filter(|(e, _, g)| {
                Some(*e) != reserved
                    && !g.pulled
                    && matches!(g.kind, GemKind::Xp(_) | GemKind::Gold(_))
            })
            .filter_map(|(e, loc, _)| {
                let from_player = hero::reach(loc.translation, pos);
                (from_player > magnet && from_player <= stats.range).then(|| {
                    (
                        e,
                        loc.translation,
                        hero::reach(loc.translation, tf.translation),
                    )
                })
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        reserved = target.map(|t| t.0);
        let goal = target.map_or(home, |t| t.1);
        let d = flat(goal - tf.translation);
        let speed = if d.length() > 0.4 { stats.speed } else { 0. };
        tf.translation += d.normalize_or_zero() * (speed * time.delta_secs()).min(d.length());
        tf.translation.y = world.terrain_height_under(tf.translation).unwrap_or(pos.y);
        motion.speed = speed;
        motion.flags = if speed > 0. { move_flags::FORWARD } else { 0 };
        if speed > 0. {
            tf.rotation = Quat::from_rotation_y(units::yaw_toward(d));
        }
        for (_, loc, mut gem) in &mut gems {
            if gem.pulled || hero::reach(loc.translation, pos) <= magnet {
                continue;
            }
            let Some(loot) = stats.pickup(gem.kind, hero::reach(loc.translation, tf.translation))
            else {
                continue;
            };
            gem.kind = loot;
            gem.pulled = true;
            run.journey.pet_pickups = run.journey.pet_pickups.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn starter_migrates_once_and_dismissal_survives_import() {
        let mut c = CompanionSave {
            owned: default(),
            active: vec!["whelp".into(), "squirrel".into()],
        };
        normalize(&mut c);
        assert_eq!(c.active, ["squirrel"]);
        c.active.clear();
        let a = AccountSave {
            companions: c,
            ..default()
        };
        let mut b = AccountSave::from_json(&a.to_json().unwrap()).unwrap();
        assert!(b.companions.active.is_empty());
        b.companions.active = vec![
            "whelp".into(),
            "whelp".into(),
            "squirrel".into(),
            "other".into(),
        ];
        b.companions.owned.insert("whelp".into());
        normalize(&mut b.companions);
        assert_eq!(b.companions.active, ["whelp", "squirrel"]);
    }
    #[test]
    fn perks_expand_search_speed_yield_and_only_the_orb_radius() {
        let mut a = AccountSave::default();
        let base = Fetch::from(&a);
        assert!(base.pickup(GemKind::Xp(3), 2.).is_none());
        for key in ["long_leash", "swift_paws", "gold_finder", "orb_shepherd"] {
            a.perks.insert(key.into(), 3);
        }
        let boosted = Fetch::from(&a);
        assert_eq!((boosted.range, boosted.speed), (28., 17.));
        assert!(matches!(
            boosted.pickup(GemKind::Xp(3), 4.),
            Some(GemKind::Xp(3))
        ));
        assert!(matches!(
            boosted.pickup(GemKind::Gold(5), 1.),
            Some(GemKind::Gold(8))
        ));
        assert!(boosted.pickup(GemKind::Gold(4), 2.).is_none());
        assert!(boosted.pickup(GemKind::Heal(20.), 0.).is_none());
        assert!(boosted.pickup(GemKind::Relic(true), 0.).is_none());
    }
}
