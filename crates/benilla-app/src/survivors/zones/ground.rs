//! The training squares and Stratholme's street are WMOs above the ADT. Rasterize just its
//! walkable street once from the local mesh. Ordinary maps use the native terrain.
use crate::survivors::{hero, Selection};
use benilla_world::world_point::WorldPoint;
use bevy::{ecs::system::SystemParam, prelude::*};

const STREET: &str = r"world\wmo\dungeon\ld_stratholme\stratholme_b.wmo";
fn building(stage: usize) -> Option<(&'static str, &'static str)> {
    match stage {
        22 => Some(("Stratholme", STREET)),
        23 => Some((
            "Azeroth",
            r"world\wmo\azeroth\buildings\stormwind\stormwind.wmo",
        )),
        24 => Some(("Kalimdor", r"world\wmo\kalimdor\ogrimmar\ogrimmar.wmo")),
        _ => None,
    }
}
const N: usize = 61;
const HALF: f32 = (N / 2) as f32;

#[derive(Resource, Default)]
pub(in crate::survivors) struct Street {
    grid: Vec<f32>,
    center: Vec3,
}
impl Street {
    pub(super) fn from_mpq(chain: &mut benilla_formats::Chain, center: Vec3) -> Option<Self> {
        let stage = crate::survivors::data::MAPS
            .iter()
            .position(|m| hero::arena(m) == center)?;
        let (dir, path) = building(stage)?;
        let tiles = benilla_formats::load_tiles_around(chain, dir, -center.z, -center.x, 0).ok()?;
        let building = tiles
            .iter()
            .flat_map(|(_, t)| &t.wmos)
            .find(|w| w.model.eq_ignore_ascii_case(path))?;
        let origin = benilla_assets::coords::wow_to_bevy(building.position);
        let rotation = benilla_assets::coords::placement_rotation(building.rotation);
        let mut grid = vec![f32::NEG_INFINITY; N * N];
        let offset = Vec3::new(HALF, 0., HALF);
        // Some of these stone faces are marked DETAIL; the walking BSP by itself has holes.
        for part in benilla_formats::load_wmo(chain, path).ok()? {
            for tri in part.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|i| {
                    origin
                        + rotation
                            * benilla_assets::coords::wow_to_bevy(part.positions[tri[i] as usize])
                        - center
                        + offset
                });
                let lo = a.min(b).min(c);
                let hi = a.max(b).max(c);
                if hi.x < 0.
                    || hi.z < 0.
                    || lo.x >= N as f32
                    || lo.z >= N as f32
                    || lo.y > 3.
                    || hi.y < -3.
                {
                    continue;
                }
                let u = b - a;
                let v = c - a;
                let det = u.x * v.z - u.z * v.x;
                if det.abs() < 0.001 {
                    continue;
                }
                for x in (lo.x.ceil() as usize)..=(hi.x as usize).min(N - 1) {
                    for z in (lo.z.ceil() as usize)..=(hi.z as usize).min(N - 1) {
                        let (dx, dz) = (x as f32 - a.x, z as f32 - a.z);
                        let s = (dx * v.z - dz * v.x) / det;
                        let t = (dz * u.x - dx * u.z) / det;
                        if s < -0.001 || t < -0.001 || s + t > 1.001 {
                            continue;
                        }
                        let y = a.y + s * u.y + t * v.y;
                        if y.abs() <= 3. {
                            grid[x * N + z] = grid[x * N + z].max(center.y + y);
                        }
                    }
                }
            }
        }
        Some(Self { grid, center })
    }

    pub(super) fn height(&self, p: Vec3) -> f32 {
        let q = p - self.center;
        let (x, z) = (
            (q.x + HALF).clamp(0., 2. * HALF - 1.),
            (q.z + HALF).clamp(0., 2. * HALF - 1.),
        );
        let idx = (x as usize) * N + z as usize;
        let at = |i: usize| {
            if self.grid[i].is_finite() {
                self.grid[i]
            } else {
                self.center.y
            }
        };
        let span = |i: usize| at(i) + (at(i + 1) - at(i)) * z.fract();
        span(idx) + (span(idx + N) - span(idx)) * x.fract()
    }
}

pub(in crate::survivors) fn prepare(
    sel: Res<Selection>,
    mut street: ResMut<Street>,
    assets: Option<Res<benilla_assets::WorldAssets>>,
) {
    if building(sel.stage).is_none()
        || (!street.grid.is_empty() && street.center == hero::arena(sel.stage_def()))
    {
        return;
    }
    let Some(assets) = assets else {
        return;
    };
    let Ok(mut chain) = assets.chain.lock() else {
        return;
    };
    let center = hero::arena(sel.stage_def());
    *street = Street::from_mpq(&mut chain, center).unwrap_or_else(|| Street {
        center,
        grid: vec![center.y; N * N],
    });
}

#[derive(SystemParam)]
pub(in crate::survivors) struct Ground<'w, 's> {
    world: WorldPoint<'w, 's>,
    street: Option<Res<'w, Street>>,
    stage: Option<Res<'w, Selection>>,
}

/// At a shared MCNK edge, tile arithmetic can select the chunk whose
/// interpolator rejects the exact endpoint. Only bridge a rounding gap when
/// *both* sides agree, preserving missing tiles, real terrain holes and cliffs.
pub(super) fn surface(p: Vec3, height: impl Fn(Vec3) -> Option<f32>) -> Option<f32> {
    height(p).or_else(|| {
        let epsilon = Vec3::new(0.003, 0., 0.003);
        let a = height(p - epsilon)?;
        let b = height(p + epsilon)?;
        ((a - b).abs() < 0.05).then_some((a + b) * 0.5)
    })
}

impl Ground<'_, '_> {
    pub(in crate::survivors) fn terrain_height_under(&self, p: Vec3) -> Option<f32> {
        if let Some(sel) = self.stage.as_ref().filter(|s| building(s.stage).is_some()) {
            let center = hero::arena(sel.stage_def());
            let floor = self
                .street
                .as_ref()
                .filter(|s| !s.grid.is_empty() && s.center == center)
                .map(|s| s.height(p));
            return floor.or(Some(center.y));
        }
        surface(p, |point| self.world.terrain_height_under(point))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::{
        abilities::{apply_hits, tests::battle, Hit},
        data,
        enemies::{Enemy, Loot},
        profile::AccountSave,
        training, Run,
    };

    #[test]
    fn both_training_plazas_hold_seven_grounded_immortal_targets() {
        let root = benilla_formats::wow_data_or_skip!();
        let mut chain = benilla_formats::open_chain(&root).unwrap();
        for stage in [23, 24] {
            let arena = &data::MAPS[stage];
            let center = hero::arena(arena);
            let street = Street::from_mpq(&mut chain, center).unwrap();
            let floor = street.grid[N / 2 * N + N / 2];
            assert!((floor - center.y).abs() < 0.25, "{}: {floor}", arena.name);
            let mut app = battle(Run {
                training: true,
                ..default()
            });
            app.insert_resource(Selection {
                map: stage,
                stage,
                ..default()
            })
            .insert_resource(street)
            .init_resource::<training::Session>()
            .add_systems(Update, (training::place, apply_hits).chain());
            app.update();
            let w = app.world_mut();
            let mut targets = w.query::<(Entity, &Transform, &Enemy)>();
            let mut blasts = Vec::new();
            let mut bosses = 0;
            for (e, t, en) in targets.iter(w) {
                let delta = t.translation - center;
                assert!(delta.length() <= arena.leash);
                let i = (delta.x + HALF).round() as usize * N + (delta.z + HALF).round() as usize;
                let ground = w.resource::<Street>();
                assert!(ground.grid[i].is_finite(), "{} {delta}", arena.name);
                assert_eq!(t.translation.y, ground.height(t.translation));
                bosses += usize::from(en.boss);
                blasts.push(Hit::direct(133, e, en.max_hp * 2., true));
            }
            assert_eq!((bosses, blasts.len()), (1, 7));
            let before = w.resource::<AccountSave>().to_json().unwrap();
            for blast in blasts {
                w.write_message(blast);
            }
            app.update();
            let w = app.world();
            assert_eq!(
                targets
                    .iter(w)
                    .filter(|(_, _, e)| !e.dead && e.hp == e.max_hp)
                    .count(),
                7
            );
            let r = w.resource::<Run>();
            assert_eq!((r.kills, r.by_spell[&133].hits), (0, 7));
            assert!(w.resource::<Messages<Loot>>().is_empty());
            assert_eq!(w.resource::<AccountSave>().to_json().unwrap(), before);
            eprintln!(
                "{} map={} ground={floor}, 1 boss + 6 targets",
                arena.name, arena.map
            );
        }
    }
}
