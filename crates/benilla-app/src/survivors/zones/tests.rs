use super::*;
use crate::survivors::{companion, endgame, enemies, i18n::Locale};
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
    assert_eq!(lobby.zones.len(), 15);
    assert!(lobby.zones[0].unlocked);
    assert!(lobby.zones[1..].iter().all(|z| !z.unlocked));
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
fn normal_clear_is_not_a_missing_record_and_heroics_are_per_region() {
    let mut a = AccountSave::default();
    let modes: Vec<_> = Difficulty::all().collect();
    assert_eq!(modes.len(), 7);
    assert!(modes[0].playable(&a, 0));
    assert!(!modes[1].playable(&a, 0));
    for z in 0..ZONES.len() {
        assert!(!modes[1].playable(&a, z));
        for i in 0..=5 {
            assert!(modes[i].playable(&a, z));
            assert!(!modes[i + 1].playable(&a, z));
            clear(&mut a, z, modes[i]);
            clear(&mut a, z, modes[0]);
            assert_eq!(a.max_heroic_by_zone[ZONES[z].key], i as u8);
        }
        assert_eq!(a.unlocked_zones.len(), (z + 2).min(ZONES.len()));
        a.active_class = (z + 1) % 9;
        a = AccountSave::from_json(&a.to_json().unwrap()).unwrap();
    }
    for z in 0..ZONES.len() {
        assert!(modes.iter().all(|d| d.playable(&a, z)));
    }
    assert_eq!(modes[6].speed(), 1.5);
    assert_eq!(Difficulty::from_key("unknown"), modes[0]);
}

#[test]
fn numerical_and_mechanical_breakpoints_are_independent() {
    for (i, d) in Difficulty::all().take(6).enumerate() {
        let k = d.rules(0);
        assert_eq!(k.hp, [1., 1.79, 1.97, 2.18, 2.44, 2.72][i]);
        assert_eq!(k.damage, [1., 1.65, 1.76, 1.89, 2.02, 2.16][i]);
        assert_eq!(k.advanced, i >= 1);
        assert_eq!(k.frenzy, 0.5);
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
            assert_eq!(b.frenzy > 0.5, f >= 5);
            assert_eq!(b.cd < 0.75, f >= 5);
        }
    }
}

#[test]
fn outdoor_ground_and_every_mob_are_present_in_the_local_client() {
    let path = benilla_formats::wow_data_or_skip!();
    let mut c = open_chain(&path).unwrap();
    let areas = [
        87, 799, 3277, 1176, 3358, 1225, 2177, 85, 3057, 254, 2017, 2737, 2277,
    ];
    let maps = load_map_catalog(&mut c).unwrap();
    let creatures = load_creature_catalog(&mut c).unwrap();
    let mut models = HashSet::new();
    for (i, area) in areas.into_iter().enumerate() {
        let def = &data::MAPS[map(i)];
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
                    || terrain_height_at(&tile.chunks, p).unwrap(),
                    |s| s.height(benilla_assets::coords::wow_to_bevy(p)),
                ),
                area_id_at(&tile.chunks, p).unwrap(),
            )
        };
        let (height, id) = ground(def.center);
        assert_eq!(id, area, "{}", def.name);
        assert!((h - height).abs() < 0.25, "{} {h} {height}", def.name);
        for j in 0..16 {
            let (s, co) = (std::f32::consts::TAU * j as f32 / 16.).sin_cos();
            let p = [x + 12. * s, y + 12. * co, h];
            assert!((ground(p).0 - h).abs() < 6., "{} {p:?}", def.name);
        }
        let roster = data::roster(map(i));
        for en in roster.bosses.iter().chain(&roster.enemies) {
            models.insert(en.display);
        }
    }
    models.extend([
        enemies::ORB.display,
        companion::PETS[0].display,
        companion::PETS[1].display,
    ]);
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
        "survivors: validated 13 outdoor ADT centres, 208 ground samples, {} creature displays, {} textures",
        models.len(), textures.len()
    );
}
#[test]
fn portal_telegraphs_pickups_and_spell_icons_are_local() {
    let path = benilla_formats::wow_data_or_skip!();
    let mut c = open_chain(&path).unwrap();
    c.read(&format!("{}.blp", ui::STROKE)).unwrap();
    let objects = load_gameobject_catalog(&mut c).unwrap();
    for id in [
        endgame::PORTAL,
        combat::RING,
        combat::PURPLE,
        combat::RED,
        2614,
        426,
        259,
    ] {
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
