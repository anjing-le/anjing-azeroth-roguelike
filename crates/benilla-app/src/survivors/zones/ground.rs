//! Stratholme's square is an outdoor WMO above the ADT. Rasterize just its
//! walkable street once from the local mesh. Ordinary maps use the native terrain.
use crate::survivors::{hero, Selection};
use benilla_world::world_point::WorldPoint;
use bevy::{ecs::system::SystemParam, prelude::*};

const STREET: &str = r"world\wmo\dungeon\ld_stratholme\stratholme_b.wmo";
const N: usize = 61;
const HALF: f32 = (N / 2) as f32;

#[derive(Resource, Default)]
pub(in crate::survivors) struct Street {
    grid: Vec<f32>,
    center: Vec3,
}
impl Street {
    pub(super) fn from_mpq(chain: &mut benilla_formats::Chain, center: Vec3) -> Option<Self> {
        let tiles =
            benilla_formats::load_tiles_around(chain, "Stratholme", -center.z, -center.x, 0)
                .ok()?;
        let building = tiles
            .iter()
            .flat_map(|(_, t)| &t.wmos)
            .find(|w| w.model.eq_ignore_ascii_case(STREET))?;
        let origin = benilla_assets::coords::wow_to_bevy(building.position);
        let rotation = benilla_assets::coords::placement_rotation(building.rotation);
        let mut grid = vec![f32::NEG_INFINITY; N * N];
        let offset = Vec3::new(HALF, 0., HALF);
        // Some of these stone faces are marked DETAIL; the walking BSP by itself has holes.
        for part in benilla_formats::load_wmo(chain, STREET).ok()? {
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
    if sel.stage_def().map != 329 || !street.grid.is_empty() {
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
    map: Option<Res<'w, benilla_world::world_map::CurrentMap>>,
}
impl Ground<'_, '_> {
    pub(in crate::survivors) fn terrain_height_under(&self, p: Vec3) -> Option<f32> {
        if self.map.as_ref().is_some_and(|m| m.0 == 329) {
            let floor = self
                .street
                .as_ref()
                .filter(|s| !s.grid.is_empty())
                .map(|s| s.height(p));
            return floor.or(Some(crate::survivors::data::MAPS[22].center[2]));
        }
        self.world.terrain_height_under(p)
    }
}
