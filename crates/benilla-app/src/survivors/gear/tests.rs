use super::*;
use crate::survivors::{
    abilities::tests::{battle, enemy},
    difficulty::Difficulty,
    enemies::{Dot, Rank},
    hero, talents, zones, Owned,
};
use benilla_formats::{equip_blits, equip_region_candidates, BlitSource, Chain, ItemDisplay};
use loot_table::{Entry, ZONES};

impl Entry {
    fn roll(self, a: &mut AccountSave, mult: f32, draw: f64) -> bool {
        self.success(a, mult, draw) && matches!(self.piece.collect(a, 0), Acquisition::New)
    }
}

fn paths(d: &ItemDisplay, slot: usize, c: &mut Chain) -> bool {
    let matches = |s: &str| c.contains(s);
    let object = |dir: &str, i: usize| {
        let base = format!(r"Item\ObjectComponents\{dir}\");
        let Some(texture) = &d.model_texture[i] else {
            return false;
        };
        if !matches(&format!("{base}{texture}.blp")) {
            return false;
        }
        if dir == "Cape" {
            return d.geoset_groups[0] > 0;
        }
        let Some(model) = &d.model[i] else {
            return false;
        };
        if dir != "Head" {
            return matches(&format!("{base}{model}"));
        }
        let name = model.trim_end_matches(".m2");
        ["Hu", "Or", "Dw", "Ni", "Sc", "Ta", "Gn", "Tr"]
            .iter()
            .all(|r| {
                ["M", "F"]
                    .iter()
                    .all(|g| matches(&format!("{base}{name}_{r}{g}.m2")))
            })
    };
    match slot {
        0 => object("Head", 0),
        1 => object("Shoulder", 0) && object("Shoulder", 1),
        2 => object("Cape", 0),
        9 => object("Weapon", 0),
        _ => {
            let mut set = [None; 8];
            set[[1, 5, 6, 2, 3, 4][slot - 3]] = Some(d);
            let plan = equip_blits(&set, None, false);
            !plan.is_empty()
                && plan.iter().all(|e| {
                    if let BlitSource::Worn { texture, .. } = e.source {
                        (0..2).all(|sex| {
                            equip_region_candidates(e.layer, texture, sex)
                                .iter()
                                .any(|s| matches(s))
                        })
                    } else {
                        false
                    }
                })
        }
    }
}

#[test]
fn art_matches_every_wearable_slot_for_both_sexes_and_all_eight_races() {
    let data = benilla_formats::wow_data_or_skip!();
    let mut c = benilla_formats::open_chain(&data).unwrap();
    let items = benilla_formats::load_item_display_catalog(&mut c).unwrap();
    let spells = benilla_formats::load_spell_catalog(&mut c).unwrap();
    let catalog = sets::catalog();
    let mut keys = HashSet::new();
    for class in 0..9 {
        for tier in 0..7 {
            let mut displays = HashSet::new();
            for slot in 0..10 {
                let piece = Piece { class, tier, slot };
                assert!(keys.insert(piece.key()));
                assert_eq!(Some(piece), Piece::decode(class, &piece.key()));
                assert!(displays.insert(piece.visual(1).display));
                for race in [1, 2] {
                    let v = piece.visual(race);
                    let mut h = crate::survivors::profile::HeroProfile { race, ..default() };
                    h.equipped_gear[slot] = Some(piece.key());
                    assert_eq!(catalog.visual(&h, slot), Some(v));
                    let row = items.get(v.display).unwrap();
                    assert!(paths(row, slot, &mut c), "{piece:?} {v:?}");
                    assert!(c
                        .read(&format!("{}.blp", row.icon.as_ref().unwrap()))
                        .is_ok());
                }
            }
        }
    }
    assert_eq!(keys.len(), 630);
    for look in &crate::survivors::perks::LOOKS {
        let row = items.get(look.display).unwrap();
        assert!(paths(row, look.slot, &mut c), "{}", look.key);
        c.read(&format!("{}.blp", row.icon.as_ref().unwrap()))
            .unwrap();
    }
    for i in 0..codex::TOTAL {
        let r = Relic(i);
        let path = if let Some(d) = r.skill() {
            let row = spells.get(d.spell).unwrap();
            assert!(row.visual > 0, "{}", d.key);
            row.icon.as_ref().unwrap()
        } else {
            items
                .get(r.display().unwrap())
                .unwrap()
                .icon
                .as_ref()
                .unwrap()
        };
        assert!(c.read(&format!("{path}.blp")).is_ok(), "{path}");
    }
}

#[test]
fn every_artifact_including_the_hakkari_offhand_resolves_in_the_client() {
    let data = benilla_formats::wow_data_or_skip!();
    let mut chain = benilla_formats::open_chain(&data).unwrap();
    let items = benilla_formats::load_item_display_catalog(&mut chain).unwrap();
    let enchant = benilla_formats::load_enchant_catalog(&mut chain).unwrap();
    let visuals = benilla_formats::load_item_visual_catalog(&mut chain).unwrap();
    let mut displays = HashSet::new();
    let mut glows = HashSet::new();
    for (class, def) in data::CLASSES.iter().enumerate() {
        for p in weapons::pieces(class) {
            let mut a = AccountSave {
                active_class: class,
                ..default()
            };
            a.hero_mut().collected_gear.insert(p.key());
            p.equip(a.hero_mut(), false);
            let off = offhand(a.hero(), class);
            if def.id == 4 && p.tier == sets::TIERS + 1 {
                assert_eq!(p.visual(1).display, 32580);
                assert_eq!(off.unwrap().display, 32581);
            } else {
                assert!(off.is_none());
            }
            for v in std::iter::once(p.visual(1)).chain(off) {
                assert!(displays.insert(v.display));
                let row = items.get(v.display).unwrap();
                let dir = if v.inventory_type == 14 {
                    "Shield"
                } else {
                    "Weapon"
                };
                let path = format!(r"Item\ObjectComponents\{dir}\");
                let model = format!("{path}{}", row.model[0].as_ref().unwrap());
                assert!(
                    !benilla_formats::load_m2_mesh(&mut chain, &model)
                        .unwrap()
                        .is_empty(),
                    "{p:?}: {model}"
                );
                for blp in [
                    format!("{path}{}.blp", row.model_texture[0].as_ref().unwrap()),
                    format!("{}.blp", row.icon.as_ref().unwrap()),
                ] {
                    let (w, h, _) =
                        benilla_formats::blp_to_rgba(&chain.read(&blp).unwrap()).unwrap();
                    assert!(w > 0 && h > 0, "{p:?}: {blp}");
                }
            }
            for d in Difficulty::all().take(6) {
                zones::clear(&mut a, p.source().0, d);
                let ids = enchants(&a);
                assert_eq!(ids != [0; 3], d.rank() >= 3);
                for id in ids.into_iter().filter(|id| *id > 0) {
                    glows.insert(id);
                }
            }
        }
    }
    assert_eq!(displays.len(), 28);
    assert_eq!(glows, HashSet::from([803, 1900, 2504]));
    for id in glows {
        let effects = visuals.effects(enchant.visual(id).unwrap()).unwrap();
        let path = effects
            .iter()
            .flatten()
            .next()
            .unwrap()
            .replace(".mdx", ".m2");
        assert!(chain.read(&path).is_ok(), "enchant {id}: {path}");
    }
}

#[test]
fn prd_converges_and_pity_is_keyed_by_boss_item_and_character() {
    use loot_table::{chance, coefficient, stationary_rate};
    assert!((coefficient(0.2) - 0.05570404295).abs() < 1e-8);
    let mut rng = Rng(781325);
    for rate in [0.2, 0.25, 0.30, 0.4, 0.5, 0.6, 0.64, 0.84, 1.] {
        let c = coefficient(rate);
        assert!((stationary_rate(c) - rate).abs() < 1e-10);
        let (mut misses, mut n, mut longest) = (0, 0, 0);
        for _ in 0..500_000 {
            if f64::from(rng.f32()) < chance(c, misses) {
                n += 1;
                misses = 0;
            } else {
                misses += 1;
                longest = longest.max(misses);
            }
        }
        let observed = n as f64 / 500_000.;
        eprintln!("target={rate} c={c:.6} observed={observed:.6} longest miss streak={longest}");
        assert!((observed - rate).abs() < 0.002);
        assert!(longest < (1.0_f64 / c).ceil() as u32);
    }
    let mut a = AccountSave::default();
    let e = Entry {
        piece: Piece {
            tier: 6,
            slot: 9,
            class: 0,
        },
        zone: 12,
        boss: 4,
    };
    let base = e.next(&a, 1.);
    assert!(!e.roll(&mut a, 1., 0.99));
    a = AccountSave::from_json(&a.to_json().unwrap()).unwrap();
    assert_eq!(e.next(&a, 1.), base * 2.);
    for other in [
        Entry { boss: 3, ..e },
        Entry {
            piece: Piece {
                class: 1,
                ..e.piece
            },
            ..e
        },
        Entry {
            piece: Piece { slot: 1, ..e.piece },
            ..e
        },
    ] {
        assert_eq!(other.next(&a, 1.), base);
    }
    assert!(e.roll(&mut a, 1., 0.));
    assert_eq!(e.next(&a, 1.), base);
    assert!(e.piece.owned(a.hero()));
    assert!(!e.roll(&mut a, 1., 0.));
    assert_eq!((a.gold, e.piece.duplicate_gold()), (0, 30));
    a.perks.insert("sharp_eye".into(), 3);
    assert!((e.target(&a, 1.7) - 0.40).abs() < 1e-6);
    assert!(e.next(&a, 1.) > base);
}

#[test]
fn every_slot_can_be_found_and_a_failed_drop_is_not_a_collection() {
    let mut a = AccountSave::default();
    for class in 0..9 {
        for tier in 0..7 {
            for slot in 0..10 {
                let p = Piece { class, tier, slot };
                let (zone, boss) = loot_table::sources(tier, slot).next().unwrap();
                let entry = Entry {
                    piece: p,
                    zone,
                    boss,
                };
                assert_eq!(ZONES[zone].tier, tier);
                assert!(!entry.roll(&mut a, 1., 0.999));
                assert!(!p.owned(&a.heroes[class]));
                assert!(entry.roll(&mut a, 1., 0.));
            }
        }
        for weapon in weapons::pieces(class) {
            let (zone, boss) = weapon.source();
            assert_eq!(boss, 4);
            assert!(loot_table::drops(class, zone, boss).any(|p| p == weapon));
            assert!(Entry {
                piece: weapon,
                zone,
                boss
            }
            .roll(&mut a, 1., 0.));
        }
        assert_eq!(a.heroes[class].collected_gear.len(), 73);
    }
    assert!(a.gear_misses.is_empty());
}

#[test]
fn promotions_follow_only_the_piece_origin_and_never_regress() {
    for class in 0..data::CLASSES.len() {
        let mut a = AccountSave {
            active_class: class,
            ..default()
        };
        let all = (0..sets::TIERS)
            .flat_map(|tier| (0..10).map(move |slot| Piece { class, tier, slot }))
            .chain(weapons::pieces(class))
            .collect::<Vec<_>>();
        a.hero_mut()
            .collected_gear
            .extend(all.iter().copied().map(Piece::key));
        for z in 0..ZONES.len() {
            for d in Difficulty::all().take(6) {
                zones::clear(&mut a, z, d);
                for &piece in &all {
                    let expected = match piece.source().0.cmp(&z) {
                        std::cmp::Ordering::Less => 5,
                        std::cmp::Ordering::Equal => d.rank(),
                        std::cmp::Ordering::Greater => 0,
                    };
                    let expected = piece.grade(expected);
                    assert_eq!(piece.rank(&a), expected, "{piece:?} zone={z}");
                    assert_eq!(
                        piece.tint(&a),
                        sets::color([0, 1, 2, 3, 3, 6][expected as usize])
                    );
                }
            }
            zones::clear(&mut a, z, Difficulty::default());
        }
        assert_eq!(a.hero().collected_gear.len(), 73);
        assert!(all
            .iter()
            .all(|p| p.rank(&a) == if p.signature() { 5 } else { 3 }));
        for artifact in weapons::pieces(class).filter_map(Piece::weapon) {
            let effect = |rank| {
                let mut b = RunBonuses::default();
                artifact.apply(&mut b, rank);
                serde_json::to_value(b).unwrap()
            };
            assert_ne!(
                effect(0),
                serde_json::to_value(RunBonuses::default()).unwrap()
            );
            assert_eq!(effect(0), effect(1));
            assert_ne!(effect(1), effect(2));
            assert_eq!(effect(2), effect(4));
            assert_ne!(effect(4), effect(5));
        }
    }
}

#[test]
fn every_boss_has_a_disjoint_pool_and_only_27_signatures_go_orange() {
    let mut orange = HashSet::new();
    for class in 0..data::CLASSES.len() {
        let mut owned = HashSet::new();
        for zone in 0..ZONES.len() {
            for boss in 0..5 {
                let mut count = 0;
                for p in loot_table::drops(class, zone, boss) {
                    assert_eq!(p.source(), (zone, boss));
                    assert!(owned.insert(p.key()));
                    if boss < 4 {
                        assert!(p.slot < 9 && !p.signature());
                    } else {
                        assert!(matches!(p.slot, 1 | 9));
                    }
                    let grades = [0, 1, 2, 3, 4, 5].map(|d| p.grade(d));
                    if p.signature() {
                        assert_eq!(grades, [0, 1, 2, 3, 3, 5]);
                        assert_eq!(boss, 4);
                        orange.insert(p.key());
                    } else {
                        assert_eq!(grades, [0, 1, 2, 3, 3, 3]);
                    }
                    count += 1;
                }
                assert!(count > 0);
            }
        }
        assert_eq!(owned.len(), 73);
    }
    assert_eq!(orange.len(), 27);
    assert_eq!(sets::rank_name(4), sets::rank_name(3));
}

#[test]
fn white_purchase_and_legacy_collections_take_distinct_migration_paths() {
    let mut a = AccountSave::default();
    let weapon = weapons::pieces(0).next().unwrap();
    let zone = weapon.source().0;
    let armor = loot_table::drops(0, zone, 0).next().unwrap();
    let later = loot_table::drops(0, zone, 1).next().unwrap();
    a.max_heroic_by_zone.insert(ZONES[zone].key.into(), 5);
    a.hero_mut()
        .collected_gear
        .extend([armor.key(), weapon.key()]);
    let mut legacy = serde_json::to_value(&a).unwrap();
    legacy["heroes"][0]
        .as_object_mut()
        .unwrap()
        .remove("gear_quality");
    let mut a = AccountSave::from_json(&legacy.to_string()).unwrap();
    assert_eq!((armor.rank(&a), weapon.rank(&a)), (3, 5));
    assert_eq!(a.hero().gear_quality.len(), 2);
    assert_eq!(later.collect(&mut a, 0), Acquisition::New);
    let mut a = AccountSave::from_json(&a.to_json().unwrap()).unwrap();
    assert_eq!(later.rank(&a), 0);
    zones::clear(&mut a, zone, Difficulty::default());
    assert_eq!(later.rank(&a), 0);
    assert_eq!(later.collect(&mut a, 2), Acquisition::Upgrade(0));
    assert_eq!((later.rank(&a), a.gold), (2, 0));
    assert_eq!(
        later.collect(&mut a, 1),
        Acquisition::Duplicate(later.duplicate_gold())
    );
    assert_eq!(later.rank(&a), 2);
    assert_eq!(later.collect(&mut a, 5), Acquisition::Upgrade(2));
    assert_eq!(
        later.collect(&mut a, 4),
        Acquisition::Duplicate(later.duplicate_gold())
    );
    assert_eq!(later.rank(&a), 3);
    assert_eq!(a.gold, 0);
    assert_eq!(a.hero().collected_gear.len(), 3);
    let mut a = AccountSave::from_json(&a.to_json().unwrap()).unwrap();
    assert_eq!(weapon.collect(&mut a, 5), Acquisition::Duplicate(300));
    assert_eq!(weapon.rank(&a), 5);
}

#[test]
fn a_process_roll_upgrades_only_its_bound_part_at_this_runs_rank() {
    let mut a = AccountSave::default();
    let mut r = Run {
        difficulty: Difficulty::all().nth(2).unwrap(),
        ..default()
    };
    r.bonuses.nums.insert("gear_drop".into(), 100.);
    let mut rng = Rng(9999);
    let mut found = vec![];
    let here = chest::BossChestOpened {
        boss: ZONES[0].bosses[2].0,
        map: zones::map(0),
        pos: Vec3::ZERO,
    };
    loot_table::open(&mut r, &mut a, &mut rng, &here, &mut found);
    assert_eq!(found.len(), 1);
    let p = found[0];
    assert_eq!(p.source(), (0, 2));
    assert_eq!(p.rank(&a), 2);
    assert!(a.max_heroic_by_zone.is_empty());
    assert!(loot_table::roll_items(&r, &mut a, &mut rng, 1, 4).is_empty());
    r.difficulty = Difficulty::all().nth(5).unwrap();
    loot_table::open(&mut r, &mut a, &mut rng, &here, &mut found);
    assert_eq!(p.rank(&a), 3);
    assert_eq!(a.gold, 0);
    assert_eq!(found, vec![p, p]);
    loot_table::open(&mut r, &mut a, &mut rng, &here, &mut found);
    assert_eq!((a.gold, r.run_gold), (0, p.duplicate_gold()));
    assert_eq!(a.hero().collected_gear.len(), 1);
}

#[test]
fn independent_transmog_and_equipment_survive_import() {
    let mut a = AccountSave::default();
    let h = a.hero_mut();
    let catalog = sets::catalog();
    let p = Piece {
        tier: 0,
        slot: 1,
        class: 0,
    };
    let rare = Piece { tier: 2, ..p };
    let fancy = Piece { tier: 6, ..p };
    rare.equip(h, false);
    assert!(h.equipped_gear[1].is_none());
    h.collected_gear.extend([p.key(), rare.key(), fancy.key()]);
    p.equip(h, false);
    fancy.equip(h, true);
    rare.equip(h, false);
    assert_eq!(catalog.visual(h, 1), Some(fancy.visual(h.race)));
    assert_eq!(sets::counts(0, h), [0, 0, 1, 0, 0, 0, 0]);
    h.equipped_gear[0] = Some(rare.key());
    let mut a = AccountSave::from_json(&a.to_json().unwrap()).unwrap();
    assert!(a.hero().equipped_gear[0].is_none());
    fancy.equip(a.hero_mut(), true);
    assert_eq!(catalog.visual(a.hero(), 1), Some(rare.visual(1)));
}

fn dummy() -> Enemy {
    Enemy {
        def: &data::roster(0).enemies[0],
        hp: 30.,
        max_hp: 100.,
        speed: 1.,
        damage: 10.,
        radius: 0.8,
        xp: 10,
        boss: false,
        elite: true,
        attack_cd: 0.,
        slow: 1.,
        slow_t: 0.,
        root_t: 0.,
        stun_t: 0.,
        fear_t: 0.,
        weaken: 1.,
        weaken_t: 0.,
        dots: vec![],
        exposed_until: 0.,
        sheep_until: 0.,
        hunters_mark: false,
        faerie_fire: false,
        vulnerability: default(),
        bolstered: 0,
        dead: false,
    }
}

fn cast(r: Run) -> (Run, Vec<Hit>, usize) {
    let mut app = battle(r);
    app.insert_resource(Rng(31415))
        .add_systems(Update, abilities::cast_abilities);
    for i in 0..6 {
        app.world_mut()
            .spawn((dummy(), Transform::from_xyz(0.5 * i as f32, 0., 1.)));
    }
    app.update();
    let w = app.world_mut();
    let mut hits = w
        .resource_mut::<Messages<Hit>>()
        .drain()
        .collect::<Vec<_>>();
    hits.extend(w.resource_mut::<PendingHits>().0.drain(..).map(|p| p.1));
    let areas = w.query::<&abilities::GroundArea>().iter(w).count();
    (w.remove_resource::<Run>().unwrap(), hits, areas)
}

#[test]
fn wilds_armor_and_harvest_artifact_contribute_to_card_luck() {
    let mut run = wearing(0, &[1], 5);
    let initial = run.luck(false).bonus;
    assert!((initial - 0.08).abs() < 0.001);
    let artifact = (0..data::CLASSES.len())
        .flat_map(weapons::pieces)
        .filter_map(Piece::weapon)
        .find(|w| w.name.0 == "Kingsfall")
        .unwrap();
    artifact.apply(&mut run.bonuses, 5);
    assert!((run.luck(false).bonus - initial - 0.12).abs() < 0.001);
}

fn wearing(class: usize, families: &[usize], rank: u8) -> Run {
    let mut a = AccountSave {
        active_class: class,
        ..default()
    };
    for (slots, &tier) in solver::ARMOR.chunks(4).zip(families) {
        for &slot in slots {
            let p = Piece { class, tier, slot };
            a.hero_mut().collected_gear.insert(p.key());
            p.equip(a.hero_mut(), false);
        }
    }
    for zone in &ZONES {
        a.max_heroic_by_zone.insert(zone.key.into(), rank);
    }
    let mut r = Run {
        class: &data::CLASSES[class],
        ..default()
    };
    sets::apply(&mut r.bonuses, &a);
    r
}

fn close(got: f32, want: f32) {
    assert!(
        (got - want).abs() <= 1e-5 * want.abs().max(1.),
        "got {got}, expected {want}"
    );
}

#[test]
fn all_four_plus_four_pairs_reach_full_budget_at_epic_and_stay_there() {
    for tier in 0..7 {
        for other in 0..7 {
            if tier == other {
                continue;
            }
            for rank in 0..=5 {
                let r = wearing(0, &[tier, other], rank);
                let b = &r.bonuses;
                let m = b.combat;
                let scale = f32::from(rank.min(3)) / 3.;
                // Warrior plate, three heavy slots and five other slots.
                let value = 0.01 * (1. + f32::from(rank.min(3)));
                close(b.armor, 8. * 0.35);
                match tier {
                    0 => {
                        close(m.cooldown_cut, 0.10);
                        close(m.repeat, 0.12 + 0.13 * scale);
                    }
                    1 => {
                        close(b.speed, 0.15);
                        assert!(m.focus);
                        assert_eq!(m.extra_targets, if rank >= 3 { 2 } else { 1 });
                    }
                    2 => {
                        close(b.area, 0.2);
                        close(m.vulnerability, 0.05 + 0.07 * scale);
                    }
                    3 => {
                        close(b.crit, 0.1);
                        close(m.crit_bonus, 0.35 + 0.45 * scale);
                    }
                    4 => {
                        close(b.max_hp, 0.25 + 9.5 * value);
                        for rate in [m.reduction, m.reflect, m.vital_power] {
                            close(rate, 0.15 + 0.15 * scale);
                        }
                    }
                    5 => {
                        close(m.periodic_speed, 0.2);
                        close(m.duration, 0.2);
                        close(m.periodic_damage, 0.3 + 0.4 * scale);
                        assert!(m.leech > 0.);
                    }
                    _ => {
                        close(b.might, 0.15 + 6.5 * value);
                        close(m.elite_damage, 0.25 + 0.35 * scale);
                    }
                }
            }
        }
    }
}

#[test]
fn journey_repeats_a_blackwing_overcrit_without_resetting_the_timer() {
    for (rank, expected, crit_bonus) in [(0, 1, 0.35), (5, 2, 0.8)] {
        let mut r = wearing(2, &[0, 3], rank);
        r.bonuses.crit += 1.1;
        let def = data::ability("arcane_shot");
        let damage = def.damage * r.stats().might * (2. + 0.25 + crit_bonus);
        r.abilities.push(Owned {
            affixes: Default::default(),
            def,
            level: 1,
            cd: 0.,
        });
        let mut app = battle(r);
        enemy(&mut app, Vec3::X, Rank::Boss);
        // The repeat roll is 17.2%, between the normal and heroic V thresholds.
        app.insert_resource(Rng(10)).add_systems(
            Update,
            (abilities::cast_abilities, abilities::apply_hits).chain(),
        );
        app.update();
        let r = app.world().resource::<Run>();
        close(r.abilities[0].cd, def.cooldown * 0.9);
        app.world_mut().resource_mut::<Run>().elapsed = 0.125;
        app.update();
        let r = app.world().resource::<Run>();
        let hits = &r.by_spell[&def.spell];
        assert_eq!((hits.hits, hits.crits), (expected, expected));
        close(hits.total as f32, damage * expected as f32);
        close(r.abilities[0].cd, def.cooldown * 0.9 - 0.05);
        assert!(r.bonuses.echoes.is_empty());
    }
}

#[test]
fn wilds_spare_shots_hit_only_a_lone_boss_for_forty_five_percent() {
    for rank in [0, 5] {
        for (target, adds) in [
            (Rank::Boss, false),
            (Rank::Normal, false),
            (Rank::Boss, true),
        ] {
            let mut r = wearing(2, &[1], rank);
            r.bonuses.crit = -0.05;
            let def = data::ability("multi_shot");
            let primary = def.damage * r.stats().might;
            r.abilities.push(Owned {
                affixes: Default::default(),
                def,
                level: 1,
                cd: 0.,
            });
            let mut app = battle(r);
            let boss = enemy(&mut app, Vec3::X, target);
            if adds {
                enemy(&mut app, Vec3::Z, Rank::Normal);
            }
            app.add_systems(
                Update,
                (abilities::cast_abilities, abilities::apply_hits).chain(),
            );
            app.update();
            let queued = &app.world().resource::<PendingHits>().0;
            let extra = if target == Rank::Boss && !adds {
                if rank == 0 {
                    3
                } else {
                    4
                }
            } else {
                0
            };
            assert_eq!(queued.len(), extra);
            for (_, hit) in queued {
                assert!(hit.secondary && hit.target == boss);
                close(hit.damage, primary * 0.45);
            }
            app.world_mut().resource_mut::<Run>().elapsed = 0.5;
            app.update();
            let hits = &app.world().resource::<Run>().by_spell[&def.spell];
            assert_eq!(hits.hits, 1 + u32::from(adds) + extra as u32);
            close(
                hits.total as f32,
                primary * (1. + f32::from(adds) + extra as f32 * 0.45),
            );
        }
    }
}

#[test]
fn wilds_high_haste_dots_do_not_evict_each_other_before_the_first_tick() {
    let mut r = wearing(4, &[1], 5);
    talents::test_branch(&mut r.bonuses, talents::Spec::Shadow);
    r.bonuses.haste = 50.;
    r.bonuses.crit = 1.;
    for key in ["shadow_word_pain", "devouring_plague"] {
        let o = Owned {
            affixes: Default::default(),
            def: data::ability(key),
            level: 8,
            cd: 0.,
        };
        let p = Params::for_owned(&o, &r.stats(), &r.bonuses);
        assert_eq!(p.cooldown, 0.2);
        if key == "shadow_word_pain" {
            assert_eq!(p.count, 9);
        }
        r.abilities.push(o);
    }
    let mut app = battle(r);
    let target = enemy(&mut app, Vec3::X, Rank::Boss);
    app.world_mut().get_mut::<Enemy>(target).unwrap().hp = 1_000_000.;
    app.add_systems(
        Update,
        (abilities::cast_abilities, abilities::apply_hits).chain(),
    );
    for frame in 0..25 {
        app.world_mut().resource_mut::<Run>().elapsed = 0.05 * frame as f32;
        app.update();
    }
    let r = app.world().resource::<Run>();
    for o in &r.abilities {
        assert!(r.by_spell[&o.def.spell].total > 0., "{}", o.def.key);
    }
    let pain = &r.by_spell[&data::ability("shadow_word_pain").spell];
    assert_eq!(pain.crits, pain.hits);
    assert!(pain.crits > 0);
}

#[test]
fn molten_direct_and_periodic_damage_share_one_stack_per_second() {
    let r = wearing(0, &[2], 5);
    let mut app = battle(r);
    let target = enemy(&mut app, Vec3::X, Rank::Boss);
    app.add_systems(Update, abilities::apply_hits);
    for second in (0..12).chain([15]) {
        let w = app.world_mut();
        let before = w.resource::<Run>().damage_done;
        w.resource_mut::<Run>().elapsed = second as f32;
        w.get_mut::<Enemy>(target).unwrap().add_dot(Dot {
            unit: 0.,
            spell: 172,
            dps: 100.,
            tick: 0.05,
            left: 0.05,
        });
        w.write_message(Hit::direct(133, target, 100., false));
        app.update();
        let stacks = if second == 15 {
            1
        } else {
            (second + 1).min(10)
        };
        assert_eq!(
            app.world()
                .get::<Enemy>(target)
                .unwrap()
                .vulnerability
                .stacks,
            stacks
        );
        close(
            (app.world().resource::<Run>().damage_done - before) as f32,
            200. * (1. + stacks as f32 * 0.12),
        );
    }
}

#[test]
fn warlord_converts_health_and_armor_and_recycles_only_excess_reduction() {
    let mut r = wearing(0, &[4], 5);
    r.bonuses.armor = 15.;
    r.bonuses.combat.reduction += 0.5;
    let initial = r.stats();
    let flat = (initial.max_hp + initial.armor) * 0.30;
    close(initial.combat.flat, flat);
    let source = Entity::PLACEHOLDER;
    close(hero::hurt_hero(&mut r, source, 100.), 20.);
    assert_eq!(r.retaliations.len(), 1);
    close(r.retaliations[0].1, 30. + 15.);
    for key in ["cleave", "corruption"] {
        let def = data::ability(key);
        let o = Owned {
            affixes: Default::default(),
            def,
            level: 1,
            cd: 0.,
        };
        let p = Params::for_owned(&o, &r.stats(), &r.bonuses);
        close(
            p.dmg + p.dot,
            (def.damage + def.dot + (flat + 15.) * def.dot_flat) * initial.might,
        );
    }
    r.elapsed += 4.;
    close(r.stats().combat.flat, flat);
}

#[test]
fn triggered_hunter_sting_and_necklace_wave_inherit_armor_sets_once() {
    let mut r = wearing(2, &[4, 5], 5);
    talents::test_branch(&mut r.bonuses, talents::Spec::Survival);
    let def = data::ability("immolation_trap");
    r.abilities.push(Owned {
        affixes: Default::default(),
        def,
        level: 1,
        cd: 0.,
    });
    r.bonuses.gear.mutations.insert(def.spell, Wave);
    let s = r.stats();
    let flat = 0.30 * (s.max_hp + s.armor);
    let mut app = battle(r);
    enemy(&mut app, Vec3::X, Rank::Boss);
    app.add_systems(Update, (talents::pulse, abilities::cast_abilities).chain());
    app.update();
    let hits = app
        .world_mut()
        .resource_mut::<Messages<Hit>>()
        .drain()
        .collect::<Vec<_>>();
    let wave = hits
        .iter()
        .find(|h| h.spell == def.spell && h.secondary)
        .unwrap();
    close(wave.damage, (50. + flat) * s.might);
}

#[test]
fn dusk_and_naxx_boost_periodic_damage_and_leech_only_effective_hits() {
    for rank in [Rank::Normal, Rank::Elite, Rank::Boss] {
        let mut r = wearing(0, &[5, 6], 5);
        r.hp = 15.;
        r.bonuses.crit = 1.;
        let o = Owned {
            affixes: Default::default(),
            def: data::ability("corruption"),
            level: 1,
            cd: 0.,
        };
        let p = Params::for_owned(&o, &r.stats(), &r.bonuses);
        close(p.duration, 6.);
        close(r.stats().combat.period(), 1. / 1.2);
        let mut app = battle(r);
        let target = enemy(&mut app, Vec3::X, rank);
        app.add_systems(Update, abilities::apply_hits);
        app.world_mut()
            .get_mut::<Enemy>(target)
            .unwrap()
            .add_dot(Dot {
                unit: 0.,
                spell: o.def.spell,
                dps: 100.,
                tick: 0.05,
                left: 1.,
            });
        app.update();
        let r = app.world().resource::<Run>();
        let power = 170. * if rank == Rank::Normal { 1. } else { 1.6 };
        close(r.damage_done as f32, power);
        close(r.hp, 15. + power * 0.012);
        assert_eq!(r.by_spell[&o.def.spell].crits, 0);
    }
}

#[test]
fn dusk_also_scales_first_tick_and_duration_of_talent_and_necklace_dots() {
    use talents::Spec::{Arms, Assassin, Fire, Frost};
    for (class, branch, key, seconds, frequency) in [
        (0, Arms, "mortal_strike", 4., 1.),
        (3, Assassin, "sinister_strike", 4., 3.),
        (6, Fire, "fireball", 4., 1.),
    ] {
        let mut r = wearing(class, &[5], 5);
        talents::test_branch(&mut r.bonuses, branch);
        if branch == Fire {
            r.bonuses.talents.points[Frost as usize] = 20;
        }
        let spell = data::ability(key).spell;
        let mut en = dummy();
        let mut h = Hit::direct(spell, Entity::PLACEHOLDER, 10., true);
        talents::impact(&mut r, &mut h, &mut en, Vec3::X * 2., 2., &mut Rng(9));
        assert_eq!(en.dots.len(), 1);
        close(en.dots[0].left, seconds * 1.2);
        close(en.dots[0].tick, r.stats().combat.period() / frequency);
        if branch == Fire {
            assert!(r.stats().combat.periodic_crit);
            close(en.dots[0].tick, 1. / 1.45);
            r.bonuses.gear.mutations.insert(spell, Brand);
            impact(&mut r, &mut h, &mut en, 2.);
            close(h.dot_dur, 4.8);
        }
    }
}

#[test]
fn pain_crit_stays_fixed_and_other_dots_require_an_unlock_in_combat() {
    for (shadow, rank, pain, plague) in [
        (false, 0, 100., 100.),
        (true, 4, 135., 100.),
        (true, 5, 135., 150.),
    ] {
        let mut a = AccountSave {
            active_class: 4,
            ..default()
        };
        let weapon = weapons::pieces(4).nth(2).unwrap();
        a.hero_mut().collected_gear.insert(weapon.key());
        weapon.equip(a.hero_mut(), false);
        a.max_heroic_by_zone
            .insert(ZONES[weapon.source().0].key.into(), rank);
        let mut r = Run {
            class: &data::CLASSES[4],
            ..default()
        };
        if shadow {
            talents::test_branch(&mut r.bonuses, talents::Spec::Shadow);
        }
        sets::apply(&mut r.bonuses, &a);
        r.bonuses.crit += 1.5;
        r.bonuses.combat.crit_bonus += 0.8;
        let scale = 1. + r.stats().combat.periodic_damage;
        let mut app = battle(r);
        let e = enemy(&mut app, Vec3::X, Rank::Boss);
        app.add_systems(Update, abilities::apply_hits);
        for spell in [589, 2944] {
            app.world_mut().get_mut::<Enemy>(e).unwrap().add_dot(Dot {
                unit: 0.,
                spell,
                dps: 100.,
                left: 1.,
                tick: 0.05,
            });
        }
        app.update();
        let r = app.world().resource::<Run>();
        close(r.by_spell[&589].total as f32, pain * scale);
        close(r.by_spell[&2944].total as f32, plague * scale);
        assert_eq!(r.by_spell[&589].crits, u32::from(shadow));
        assert_eq!(r.by_spell[&2944].crits, u32::from(rank == 5));
    }
}

#[test]
fn each_of_102_necklaces_transforms_its_own_spell() {
    let mut seen = HashSet::new();
    let mut a = AccountSave::default();
    for (c, cls) in data::CLASSES.iter().enumerate() {
        let items = codex::category(0, c);
        assert!((10..=13).contains(&items.len()));
        assert_eq!(items.len(), cls.pool.len());
        for item in items {
            let d = item.skill().unwrap();
            assert!(seen.insert(d.spell), "{}", d.key);
            let mut r = Run {
                hp: 20.,
                class: cls,
                ..default()
            };
            r.abilities.push(Owned {
                affixes: Default::default(),
                def: d,
                level: 1,
                cd: 0.,
            });
            item.gain(&mut r, &mut a);
            assert_eq!(r.bonuses.gear.mutations.len(), 1);
            let (mut r, hits, areas) = cast(r);
            let m = r.bonuses.gear.mutations[&d.spell];
            let base_cd = r.abilities[0].cooldown(&r.stats());
            assert!(
                r.abilities[0].cd > 0. || m == Radiance,
                "failed to cast {}",
                d.key
            );
            let mut h = Hit::direct(d.spell, Entity::PLACEHOLDER, 18., false);
            let mut pending = PendingHits::default();
            r.bonuses.gear.spread(&mut h, &mut pending, 0.);
            let mut enemy = dummy();
            impact(&mut r, &mut h, &mut enemy, 2.);
            let changed = match m {
                Echo => pending.0.len() == 1 && pending.0[0].1.secondary,
                Fork => h.splash >= 3. && hits.len() >= 3,
                Reap => h.damage >= 36.,
                Ice => enemy.root_t > 0. && h.splash >= 3.,
                Brand => h.dot > 0. && h.splash > 0.,
                Leech => r.hp > 20.,
                Rapid => r.abilities[0].cd < base_cd,
                Hex => enemy.fear_t > 0. && enemy.exposed_until > 0.,
                Guard => r.shield > 0. && hits.iter().any(|h| h.secondary),
                Grace => r.immune_t > 0. && hits.iter().any(|h| h.secondary),
                Radiance => r.shield > 0. && r.abilities[0].cd == 0.,
                Wave => hits.iter().any(|h| h.secondary && h.damage >= 50.),
                Fire | Blizzard | Storm => {
                    areas
                        > usize::from(matches!(
                            d.kind,
                            data::Kind::Ground | data::Kind::GroundSelf
                        ))
                }
            };
            assert!(changed, "{} {m:?}", d.key);
        }
    }
    assert_eq!(seen.len(), 104);
    assert_eq!(a.codex_discovered.len(), 104);
}

#[test]
fn necklaces_never_roll_unlearned_spells_and_fall_back_to_general_relics() {
    for class in data::CLASSES {
        for spec in crate::survivors::draft::branches(class.id) {
            let mut r = Run { class, ..default() };
            let mut a = AccountSave::default();
            let mut rng = Rng(117);
            let mut learned = HashSet::new();
            for key in &crate::survivors::draft::pool(spec)[..6] {
                let def = data::ability(key);
                r.abilities.push(Owned {
                    affixes: Default::default(),
                    def,
                    level: 1,
                    cd: 0.,
                });
                learned.insert(def.spell);
            }
            for _ in 0..6 {
                let relic = draw(&mut r, &mut a, &mut rng, true).unwrap();
                assert!(learned.remove(&relic.skill().unwrap().spell));
            }
            for _ in 0..39 {
                assert!(draw(&mut r, &mut a, &mut rng, true)
                    .unwrap()
                    .skill()
                    .is_none());
            }
            assert!(draw(&mut r, &mut a, &mut rng, true).is_none());
        }
    }
}

#[test]
fn common_relics_stack_once_per_run_and_only_discovery_persists() {
    let mut a = AccountSave::default();
    let mut all = HashSet::new();
    for (group, size) in [(1, 9), (2, 14), (3, 16)] {
        let group = codex::category(group, 0);
        assert_eq!(group.len(), size);
        for item in group {
            assert!(all.insert(item.key()));
            let mut run = Run::default();
            let signature = |r: &Run| {
                let s = r.stats();
                [
                    s.might,
                    s.max_hp,
                    s.speed,
                    s.regen,
                    s.haste,
                    s.area,
                    s.magnet,
                    s.growth,
                    s.armor,
                    s.crit,
                    s.combat.repeat,
                    s.combat.crit_bonus,
                    s.combat.extra_targets as f32,
                    s.combat.elite_damage,
                    r.bonuses.luck,
                ]
            };
            let base = signature(&run);
            item.gain(&mut run, &mut a);
            let result = signature(&run);
            assert_eq!(
                base.iter().zip(result).filter(|(x, y)| **x != *y).count(),
                2
            );
            item.gain(&mut run, &mut a);
            assert_eq!(result, signature(&run));
            assert_eq!(base, signature(&Run::default()));
        }
    }
    assert_eq!(
        AccountSave::from_json(&a.to_json().unwrap())
            .unwrap()
            .codex_discovered,
        all
    );
    assert_eq!(all.len(), 39);
}

#[test]
fn one_open_event_rolls_only_once_and_prefers_a_learned_spell() {
    let mut r = Run::default();
    let def = data::ability(r.class.start);
    r.abilities.push(Owned {
        affixes: Default::default(),
        def,
        level: 1,
        cd: 0.,
    });
    let mut app = App::new();
    app.insert_resource(r)
        .insert_resource(AccountSave::default())
        .insert_resource(Rng(1))
        .add_message::<chest::BossChestOpened>()
        .add_systems(Update, rewards);
    app.world_mut().write_message(chest::BossChestOpened {
        boss: "Hogger",
        map: 5,
        pos: Vec3::ZERO,
    });
    app.update();
    let save = app.world().resource::<AccountSave>().clone();
    let r = app.world().resource::<Run>();
    assert!(r.bonuses.gear.mutations.contains_key(&def.spell));
    assert_eq!(r.bonuses.gear.relics.len(), 2);
    assert_eq!(save.codex_discovered.len(), 2);
    assert_eq!(save.gear_misses.len() + save.hero().collected_gear.len(), 1);
    app.update();
    assert_eq!(*app.world().resource::<AccountSave>(), save);
}

#[test]
fn simultaneous_chests_show_each_receipt_once_and_in_order() {
    let mut app = App::new();
    let mut a = AccountSave::default();
    for (boss, slot) in [(0, 4), (1, 8)] {
        a.gear_misses
            .insert(format!("elwynn_forest:{boss}:set.1.0.{slot}"), 2);
    }
    let mut r = Run {
        pending_chests: 2,
        pending_levels: 1,
        ..default()
    };
    r.abilities.push(Owned {
        affixes: Default::default(),
        def: data::ability("cleave"),
        level: 1,
        cd: 0.,
    });
    app.insert_resource(r)
        .insert_resource(a)
        .insert_resource(Rng(12345))
        .add_message::<chest::BossChestOpened>()
        .add_systems(Update, rewards);
    for (boss, _) in &ZONES[0].bosses[0..2] {
        app.world_mut().write_message(chest::BossChestOpened {
            boss,
            map: 5,
            pos: Vec3::ZERO,
        });
    }
    app.update();
    let mut r = app.world_mut().remove_resource::<Run>().unwrap();
    let mut offer = hud::Offer::default();
    let mut rng = Rng(5);
    let mut next = NextState::default();
    offer.roll(&mut r, &mut rng);
    assert_eq!(offer.kind, hud::OfferKind::LevelUp);
    hud::pick(0, &mut r, &mut offer, &mut rng, &mut next);
    for slot in ["手腕", "脚部"] {
        assert_eq!(offer.kind, hud::OfferKind::BossChest);
        assert!(r.bonuses.gear.receipt(Locale::Zh, 1, None).contains(slot));
        hud::pick(0, &mut r, &mut offer, &mut rng, &mut next);
    }
    assert!(r.bonuses.gear.receipts.is_empty());
    assert!(r.bonuses.gear.relics.len() >= 4);
    assert_eq!(r.pending_chests, 0);
}

#[test]
fn in_run_jewelry_slots_enforce_two_rings_two_trinkets_and_single_replaceable_amulet() {
    let mut r = Run::default();
    r.abilities.push(Owned {
        affixes: Default::default(),
        def: data::ability(r.class.start),
        level: 1,
        cd: 0.,
    });
    let rings = codex::category(1, 0);
    let trinkets = codex::category(2, 0);
    let amulets = codex::category(3, 0);
    let class_amulet = codex::category(0, 0)[0];
    assert_eq!(rings[0].name(Locale::En), "Heavy Dark Iron Ring");
    assert_eq!(trinkets[4].name(Locale::En), "Hand of Justice");
    assert_eq!(amulets[0].name(Locale::En), "Onyxia Tooth Pendant");

    // Fill 2 ring slots and 2 trinket slots.
    assert_eq!(rings[0].upgrade(&mut r, 1.0), (1, None));
    assert_eq!(rings[1].upgrade(&mut r, 1.0), (1, None));
    assert_eq!(trinkets[0].upgrade(&mut r, 1.0), (1, None));
    assert_eq!(trinkets[1].upgrade(&mut r, 1.0), (1, None));
    assert_eq!(r.bonuses.gear.ring_count(), MAX_RINGS);
    assert_eq!(r.bonuses.gear.trinket_count(), MAX_TRINKETS);

    // Once 2 rings and 2 trinkets are worn, chest drafts never offer a 3rd ring or 3rd trinket.
    let mut rng = Rng(42);
    for _ in 0..40 {
        let picks = chest_relic_choices(&r, &mut rng);
        assert_eq!(picks.len(), 3);
        for p in picks {
            match p.slot() {
                RelicSlot::Ring => assert!(p == rings[0] || p == rings[1]),
                RelicSlot::Trinket => assert!(p == trinkets[0] || p == trinkets[1]),
                RelicSlot::Amulet => {}
            }
        }
    }

    // Equip general amulet -> empower it -> replace with a different general amulet -> replace with Legendary class amulet.
    let base_elite = r.bonuses.combat.elite_damage;
    let base_speed = r.bonuses.speed;
    assert_eq!(amulets[0].upgrade(&mut r, 1.3), (1, None));
    assert_eq!(r.bonuses.gear.worn_amulet(), Some(amulets[0]));
    assert!(r.bonuses.combat.elite_damage > base_elite);

    assert_eq!(amulets[0].upgrade(&mut r, 1.5), (2, None));
    assert_eq!(r.bonuses.gear.relic_rank(amulets[0]), 2);

    // Swapping to amulets[1] cleanly removes amulets[0]'s elite bonus!
    assert_eq!(amulets[1].upgrade(&mut r, 1.15), (1, Some(amulets[0])));
    assert_eq!(r.bonuses.gear.worn_amulet(), Some(amulets[1]));
    assert!(!r.bonuses.gear.relics.contains(&amulets[0]));
    assert!((r.bonuses.combat.elite_damage - base_elite).abs() < 1e-4);
    assert!(r.bonuses.speed > base_speed);

    // Swapping to a Legendary Class Amulet removes amulets[1]'s speed bonus and installs the spell mutation.
    assert_eq!(class_amulet.upgrade(&mut r, 1.8), (1, Some(amulets[1])));
    assert_eq!(r.bonuses.gear.worn_amulet(), Some(class_amulet));
    assert!((r.bonuses.speed - base_speed).abs() < 1e-4);
    assert!(r
        .bonuses
        .gear
        .mutations
        .contains_key(&class_amulet.skill().unwrap().spell));
}
