use super::*;
use crate::survivors::{companion, endgame, enemies, events, i18n::Locale, mounts, rare, training};
use benilla_formats::{
    area_id_at, blp_to_rgba, impassable_at, load_creature_catalog, load_gameobject_catalog,
    load_m2_mesh, load_map_catalog, load_spell_catalog, load_tiles_around, open_chain,
    terrain_height_at, world_to_tile,
};
use std::collections::HashSet;

#[test]
fn one_campaign_drives_menu_timing_enemies_and_drops() {
    let a = AccountSave::default();
    let lobby = catalog(&a, map(0));
    assert_eq!(lobby.zones.len(), 16);
    assert!(lobby.zones[0].unlocked);
    assert!(lobby.zones[1..].iter().all(|z| !z.unlocked));
    let mut brm = AccountSave::default();
    clear(&mut brm, 9, Difficulty::default());
    assert!(hall_open(&brm, ONYXIA_LAIR));
    assert!(!hall_open(&brm, HALLS[0]));
    assert_eq!(TIMES, [90, 210, 330, 450, 600]);
    for (i, time) in TIMES.into_iter().enumerate() {
        assert_eq!(due(time as f32 - 0.01), i as u32);
        assert_eq!(due(time as f32), i as u32 + 1);
    }
    assert_eq!(due(10_000.), 5);
    assert_eq!(
        (data::target_alive(0.), data::target_alive(600.)),
        (36, 240)
    );
    assert_eq!(rings(600.), 5);
    let mut ids = HashSet::new();
    let mut minutes = HashSet::new();
    for (i, row) in lobby.zones.iter().take(ZONES.len()).enumerate() {
        assert_eq!(index(row.map), Some(i));
        let roster = data::roster(row.map);
        assert!(ids.insert(row.map));
        assert!(minutes.insert(minute(row.map)));
        assert_ne!(skills(i)[0], skills(i)[1]);
        assert_eq!(row.timeline.len(), 5);
        assert_eq!(ZONES[i].name.1, Locale::Zh.map(&data::MAPS[row.map]));
        assert_eq!(roster.bosses.len(), 5);
        for (k, boss) in roster.bosses.iter().enumerate() {
            assert_eq!(row.timeline[k], (TIMES[k], boss.name));
            assert_eq!(boss.name, ZONES[i].bosses[k].0);
            assert_eq!(
                crate::survivors::i18n::boss(boss.name),
                ZONES[i].bosses[k].1
            );
        }
        assert!(roster.bosses[4].hp > 2. * roster.bosses[3].hp);
        assert!(roster.bosses[4].damage > roster.bosses[3].damage);
        for beat in 0..=600 {
            assert!(data::wave_pool(beat as f32, roster.enemies.len())
                .iter()
                .all(|s| *s < roster.enemies.len()));
        }
    }
}

#[test]
fn heroic_progress_is_shared_without_spending_local_clears_or_skipping_map_gates() {
    let mut a = AccountSave::default();
    let modes: Vec<_> = Difficulty::all().collect();
    assert_eq!(modes.len(), 7);
    assert!(modes[0].playable(&a, 0));
    assert!(!modes[0].cleared(&a, 0));
    assert!(!modes[1].playable(&a, 0));
    a.max_heroic_by_zone.insert("unknown_old_area".into(), 5);
    assert!(!modes[1].playable(&a, 0));
    clear(&mut a, 0, modes[0]);
    assert!(modes[1].playable(&a, 0));
    assert!(!modes[1].playable(&a, 1));
    for i in 1..=5 {
        assert!(modes[i].playable(&a, 0));
        assert!(!modes[i + 1].playable(&a, 0));
        clear(&mut a, 0, modes[i]);
        clear(&mut a, 0, modes[0]);
        assert_eq!(highest_heroic(&a), i as u8);
        assert!(modes[i].playable(&a, 1));
        assert!(!modes[i + 1].playable(&a, 1));
        assert!(!modes[i].cleared(&a, 1));
        assert!(!modes[i].playable(&a, 2));
    }
    for z in 1..ZONES.len() {
        a.active_class = (z + 1) % 9;
        assert!(modes[5].playable(&a, z));
        assert!(!modes[6].playable(&a, z));
        assert!(!modes[0].cleared(&a, z));
        clear(&mut a, z, modes[5]);
        a = AccountSave::from_json(&a.to_json().unwrap()).unwrap();
        assert_eq!(a.unlocked_zones.len(), (z + 2).min(ZONES.len()));
        let rows = catalog(&a, map(z)).difficulties;
        assert!(rows[..6].iter().all(|d| d.unlocked && d.cleared));
        assert!(!rows[6].cleared);
    }
    for z in 0..ZONES.len() {
        assert!(modes.iter().all(|d| d.playable(&a, z)));
    }
    assert_eq!(modes[6].speed(), 1.5);
    assert_eq!(Difficulty::from_key("unknown"), modes[0]);
}

#[test]
fn skipping_to_heroic_three_promotes_only_owned_items_from_that_zone() {
    use crate::survivors::gear::{loot_table::drops, Acquisition};
    let mut a = AccountSave::default();
    let modes: Vec<_> = Difficulty::all().collect();
    clear(&mut a, 0, modes[0]);
    clear(&mut a, 1, modes[3]);
    let gear = drops(0, 0, 0).next().unwrap();
    let away = drops(0, 1, 1).next().unwrap();
    assert_eq!(gear.collect(&mut a, 0), Acquisition::New);
    assert_eq!(away.collect(&mut a, 0), Acquisition::New);
    assert!(modes[3].playable(&a, 0));
    assert!(!modes[3].cleared(&a, 0));
    assert!(!modes[4].playable(&a, 0));
    assert_eq!(gear.rank(&a), 0);
    clear(&mut a, 0, modes[3]);
    assert_eq!((gear.rank(&a), away.rank(&a)), (3, 0));
    assert_eq!(a.hero().collected_gear.len(), 2);
    assert!(modes[..4].iter().all(|d| d.cleared(&a, 0)));
    assert!(modes[4].playable(&a, 0) && !modes[4].cleared(&a, 0));
    assert!(!modes[4].playable(&a, 2));
}

#[test]
fn numerical_and_mechanical_breakpoints_are_independent() {
    for (i, d) in Difficulty::all().take(6).enumerate() {
        let k = d.rules(0);
        assert_eq!(k.hp, [1., 1.79, 1.97, 2.18, 2.44, 2.72][i]);
        assert_eq!(k.damage, [1., 1.65, 1.76, 1.89, 2.02, 2.16][i]);
        assert_eq!(k.advanced, i >= 1);
        assert_eq!(k.frenzy, if i == 0 { 0.4 } else { 0.5 });
        assert_eq!(k.bolstering, i >= 3);
        assert_eq!(k.cd, if i >= 3 { 0.75 } else { 1. });
        assert_eq!(k.area > 1., i >= 3);
        assert_eq!(k.explosive, i == 5);
        assert_eq!(k.pressure, i == 5);
        assert_eq!(d.drops(), [1., 1.3, 1.4, 1.5, 1.6, 1.7][i]);
        assert_eq!(d.marks(), [1., 1.25, 1.50, 1.80, 2.15, 2.5][i]);
        for f in 1..=20 {
            let b = d.rules(f);
            let prev = d.rules(f - 1);
            assert!((b.hp / prev.hp - 1.35).abs() < 1e-5);
            assert!((b.damage / k.damage - 1. - 0.22 * f as f32).abs() < 1e-5);
            assert!((b.speed - 1. - 0.04 * f.min(15) as f32).abs() < 1e-5);
            assert!(b.advanced && b.bolstering);
            assert_eq!(b.explosive, f >= 3);
            assert_eq!(b.frenzy, 0.7);
            assert_eq!(b.cd < 0.75, f >= 5);
        }
    }
}

#[test]
fn campaign_and_endless_halls_have_walkable_ground_in_the_local_client() {
    let path = benilla_formats::wow_data_or_skip!();
    let mut c = open_chain(&path).unwrap();
    let areas = [
        87, 799, 3277, 490, 3358, 357, 2177, 85, 3057, 254, 2298, 2737, 2277,
    ];
    let maps = load_map_catalog(&mut c).unwrap();
    let mut samples = 0;
    for (stage, area) in (0..ZONES.len())
        .map(map)
        .zip(areas)
        .chain(HALLS.into_iter().zip([72, 616, 511]))
    {
        let def = &data::MAPS[stage];
        let [x, y, h] = def.center;
        let tiles = load_tiles_around(&mut c, maps.directory(def.map).unwrap(), x, y, 1).unwrap();
        let street = (def.map == 329).then(|| {
            super::ground::Street::from_mpq(&mut c, crate::survivors::hero::arena(def)).unwrap()
        });
        let ground = |p: [f32; 3]| {
            let k = world_to_tile(p[0], p[1]);
            let tile = &tiles.iter().find(|(pos, _)| *pos == k).unwrap().1;
            assert_eq!(
                impassable_at(&tile.chunks, p),
                Some(false),
                "{} {p:?}",
                def.name
            );
            (
                street.as_ref().map_or_else(
                    || {
                        use benilla_assets::coords::{bevy_to_wow, wow_to_bevy};
                        super::ground::surface(wow_to_bevy(p), |point| {
                            let raw = bevy_to_wow(point);
                            let k = world_to_tile(raw[0], raw[1]);
                            let (_, tile) = tiles.iter().find(|(key, _)| *key == k)?;
                            terrain_height_at(&tile.chunks, raw)
                        })
                        .unwrap_or_else(|| panic!("{} no ground at {p:?}", def.name))
                    },
                    |s| s.height(benilla_assets::coords::wow_to_bevy(p)),
                ),
                area_id_at(&tile.chunks, p).unwrap(),
            )
        };
        let (height, id) = ground(def.center);
        assert_eq!(id, area, "{}", def.name);
        assert!((h - height).abs() < 0.25, "{} {h} {height}", def.name);
        eprintln!(
            "{} map={} area={id} x={x} y={y} ground={height}",
            def.name, def.map
        );
        let full =
            HALLS.contains(&stage) || matches!(def.map, 209 | 329) || matches!(area, 1225 | 2177);
        if area == 616 {
            assert!((ground([5500., -3696., h]).0 - 1594.4839).abs() < 0.01);
        }
        let rays = if full { 128 } else { 64 };
        let rings = if full { (def.leash * 2.) as usize } else { 1 };
        for j in 0..rays {
            let (s, co) = (std::f32::consts::TAU * j as f32 / rays as f32).sin_cos();
            for ring in 1..=rings {
                let distance = if full { ring as f32 * 0.5 } else { 12. };
                let p = [x + distance * s, y + distance * co, h];
                assert!((ground(p).0 - h).abs() < 6., "{} {p:?}", def.name);
                samples += 1;
            }
        }
    }
    eprintln!("survivors: 13 campaign + 2 halls, {samples} ground samples");
}

#[test]
fn height_seam_fallback_rejects_holes_and_cliffs() {
    let p = Vec3::ZERO;
    assert!(ground::surface(p, |_| None).is_none());
    assert!(ground::surface(p, |q| (q.x > 0.).then_some(1.)).is_none());
    assert!(ground::surface(p, |q| (q.x != 0.).then_some(q.x.signum())).is_none());
}

#[test]
fn creature_models_and_skins_decode_for_rosters_and_special_encounters() {
    let path = benilla_formats::wow_data_or_skip!();
    let mut c = open_chain(&path).unwrap();
    let creatures = load_creature_catalog(&mut c).unwrap();
    let mut models = HashSet::new();
    for i in 0..data::MAPS.len() {
        let roster = data::roster(i);
        for en in roster.bosses.iter().chain(&roster.enemies) {
            models.insert(en.display);
        }
    }
    models.extend([
        enemies::ORB.display,
        events::THIEF.display,
        training::LORD.display,
        training::GROUP.display,
    ]);
    models.extend(companion::PETS.iter().map(|p| p.display));
    models.extend(rare::RARES.iter().map(|e| e.display));
    models.extend(mounts::displays());
    models.extend(
        data::ABILITIES
            .iter()
            .map(|d| d.totem.0)
            .filter(|&id| id != 0),
    );
    models.extend([110, 161, 320, 1070, 69, 1130, 169, 5047, 68, 864, 892, 2281]);
    let npc_count = models.len();
    // Shadow apparitions clone the player's actual player rig, not a generic NPC.
    let heroes = benilla_formats::CharCreateCatalog::load(&mut c).unwrap();
    let mut bodies = HashSet::new();
    let mut playable = 0;
    for race in 1..=8 {
        for sex in 0..=1 {
            bodies.insert(heroes.body_display(race, sex).unwrap());
            playable += data::CLASSES
                .iter()
                .filter(|class| heroes.allows(race, class.id))
                .count();
        }
    }
    assert_eq!((bodies.len(), playable), (16, 80));
    models.extend(bodies);
    let mut textures = HashSet::new();
    for &id in &models {
        let row = creatures
            .model(id)
            .unwrap_or_else(|| panic!("missing display {id}"));
        let mesh = load_m2_mesh(&mut c, &row.model_path)
            .unwrap_or_else(|err| panic!("display {id} {err}"));
        assert!(mesh.iter().any(|m| !m.positions.is_empty()), "display {id}");
        // A valid M2 alone does not ensure a drawable actor. E.g. display 194
        // names a skin absent from the 1.12.1 chain. Resolve Monster1..3 like
        // the renderer does, as well as literal textures and baked NPC bodies.
        let (dir, _) = row.model_path.rsplit_once(['\\', '/']).unwrap();
        for part in mesh {
            if let Some(t) = part.texture {
                textures.insert(t);
            } else if let Some(k) = part.skin_slot {
                if let Some(skin) = &row.textures[k as usize] {
                    textures.insert(format!(r"{dir}\{skin}.blp"));
                }
            }
        }
        if let Some(baked) = row.npc_appearance.and_then(|a| a.bake_name) {
            textures.insert(format!(r"Textures\BakedNpcTextures\{baked}"));
        }
    }
    for path in &textures {
        let bytes = c.read(path).unwrap_or_else(|err| panic!("{path}: {err}"));
        blp_to_rgba(&bytes).unwrap_or_else(|err| panic!("{path}: {err}"));
    }
    eprintln!(
        "survivors: {npc_count} displays including 8 mounts, 4 silver rares and a goblin, 16 player rigs, {} unique displays and {} textures",
        models.len(), textures.len()
    );
}
#[test]
fn portal_telegraphs_pickups_and_spell_icons_are_local() {
    let path = benilla_formats::wow_data_or_skip!();
    let mut c = open_chain(&path).unwrap();
    c.read(&format!("{}.blp", ui::STROKE)).unwrap();
    let objects = load_gameobject_catalog(&mut c).unwrap();
    use enemies::GemKind::*;
    let mut ids = HashSet::from([
        endgame::PORTAL,
        combat::RING,
        combat::PURPLE,
        combat::RED,
        426,
        259,
    ]);
    let (pile, scale) = enemies::look_for(Gold(1));
    assert!(objects
        .model_path(pile)
        .unwrap()
        .to_ascii_lowercase()
        .ends_with("goldpilesmall01.mdx"));
    assert!(scale > 0. && scale < 0.5);
    ids.extend([Gold(1), Heal(1.), Relic(true)].map(|k| enemies::look_for(k).0));
    ids.extend(
        [
            events::Pickup::Magnet,
            events::Pickup::Rage,
            events::Pickup::Haste,
        ]
        .map(events::Pickup::display),
    );
    assert_eq!(ids.len(), 12);
    for id in ids {
        let path = objects.model_path(id).unwrap();
        let model = format!("{}.m2", path.rsplit_once('.').unwrap().0);
        let parts = load_m2_mesh(&mut c, &model).unwrap();
        assert!(
            parts.iter().any(|p| !p.positions.is_empty()),
            "{id} {model}"
        );
        for file in parts.into_iter().filter_map(|p| p.texture) {
            let bytes = c
                .read(&file)
                .unwrap_or_else(|err| panic!("{id} {file}: {err}"));
            blp_to_rgba(&bytes).unwrap_or_else(|err| panic!("{file}: {err}"));
        }
    }
    let spells = load_spell_catalog(&mut c).unwrap();
    for id in [
        combat::ENRAGE,
        combat::NOVA,
        1856,
        Rain.spell(),
        Rift.spell(),
        Charge.spell(),
        Guard.spell(),
        642,
        27812,
        2120,
        4055,
        10696,
    ] {
        let row = spells.get(id).unwrap();
        assert!(row.visual > 0);
        c.read(&format!("{}.blp", row.icon.as_ref().unwrap()))
            .unwrap();
    }
}

#[test]
fn arena_disks_clear_wmo_walls_and_the_pyramid_roof() {
    use benilla_assets::coords::{placement_rotation, wow_to_bevy};
    use benilla_formats::load_wmo_collision_tris;
    let path = benilla_formats::wow_data_or_skip!();
    let mut c = open_chain(&path).unwrap();
    let maps = load_map_catalog(&mut c).unwrap();
    // ADT alone reports sand even under the pyramid and valley floor under the city.
    for (stage, map_id, model) in [
        (map(6), 0, "stranglegladiatorarena.wmo"),
        (HALLS[0], 0, "darkportal.wmo"),
    ] {
        let def = &data::MAPS[stage];
        assert_eq!(def.map, map_id);
        let center = wow_to_bevy(def.center);
        let tiles = load_tiles_around(
            &mut c,
            maps.directory(map_id).unwrap(),
            -center.z,
            -center.x,
            1,
        )
        .unwrap();
        let object = tiles
            .iter()
            .flat_map(|(_, tile)| &tile.wmos)
            .find(|o| o.model.to_ascii_lowercase().ends_with(model))
            .unwrap();
        let origin = wow_to_bevy(object.position) - center;
        let rotation = placement_rotation(object.rotation);
        let mesh = load_wmo_collision_tris(&mut c, &object.model).unwrap();
        let mut nearest = f32::INFINITY;
        let mut street = false;
        for tri in mesh.indices.chunks_exact(3) {
            let [a, b, d] =
                [0, 1, 2].map(|i| origin + rotation * wow_to_bevy(mesh.positions[tri[i] as usize]));
            let normal = (b - a).cross(d - a).normalize_or_zero();
            if normal.y.abs() >= 0.7 {
                let p = Vec3::Y * (normal.dot(a) / normal.y);
                if [(a, b), (b, d), (d, a)]
                    .iter()
                    .all(|&(u, v)| (v - u).cross(p - u).dot(normal) >= -0.001)
                {
                    if map_id == 329 && p.y.abs() < 0.25 {
                        street = true;
                    }
                    if map_id == 209 {
                        assert!(p.y < 0.25, "pyramid roof above spawn by {} yards", p.y);
                    }
                }
                continue;
            }
            // Slice actual collision faces at torso height and find the closest
            // point of each resulting wall segment, including long triangles.
            for level in [0.5, 1., 1.5, 2.] {
                let mut crossings = [(a, b), (b, d), (d, a)]
                    .into_iter()
                    .filter(|(u, v)| (u.y < level) != (v.y < level))
                    .map(|(u, v)| u.lerp(v, (level - u.y) / (v.y - u.y)).xz());
                if let (Some(a), Some(b)) = (crossings.next(), crossings.next()) {
                    let ab = b - a;
                    let k = (-a.dot(ab) / ab.length_squared().max(1e-8)).clamp(0., 1.);
                    nearest = nearest.min((a + ab * k).length());
                }
            }
        }
        assert!(
            nearest.is_finite() && nearest > def.leash,
            "{model}: {nearest} vs {}",
            def.leash
        );
        assert!(
            map_id != 329 || street,
            "missing WMO street directly under spawn"
        );
        eprintln!(
            "{}: nearest WMO wall {:.2} yd / arena {} yd",
            def.name, nearest, def.leash
        );
    }
}
