use super::*;
use crate::survivors::{hero, units, Owned};
use benilla_formats::{equip_blits, equip_region_candidates, BlitSource, Chain, ItemDisplay};
use loot_table::{Entry, ZONES};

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
    assert_eq!(a.gold, 30);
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
        vulnerability: default(),
        bolstered: 0,
        dead: false,
    }
}

fn get_app() -> App {
    use crate::creature_anim::{CastEvent, PlaySeq, SpellGoTargets, SwingMessage};
    let mut app = App::new();
    app.init_resource::<crate::survivors::settings::SurvivorsSettings>()
        .init_resource::<PlaySeq>()
        .init_resource::<PendingHits>()
        .init_resource::<Time>()
        .insert_resource(Rng(31415))
        .add_message::<CastEvent>()
        .add_message::<SpellGoTargets>()
        .add_message::<SwingMessage>()
        .add_message::<crate::combat_text::CombatTextSpawn>()
        .add_message::<units::SideNumber>()
        .add_message::<Hit>()
        .add_systems(Update, abilities::cast_abilities);
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_millis(30));
    app.world_mut()
        .spawn((hero::Hero { vy: 0., air: 0. }, Transform::default()));
    for i in 0..6 {
        app.world_mut()
            .spawn((dummy(), Transform::from_xyz(0.5 * i as f32, 0., 1.)));
    }
    app
}

fn cast(r: Run) -> (Run, Vec<Hit>, usize) {
    let mut app = get_app();
    app.insert_resource(r);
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
fn eight_armor_slots_stack_two_pairs_of_bonuses_and_promote_by_origin() {
    for tier in 0..7 {
        let mut a = AccountSave::default();
        let second = (tier + 1) % 7;
        for (i, slot) in solver::ARMOR.into_iter().chain([2, 9]).enumerate() {
            let part = Piece {
                class: 0,
                tier: if i < 4 { tier } else { second },
                slot,
            };
            a.hero_mut().collected_gear.insert(part.key());
            part.equip(a.hero_mut(), false);
            assert_eq!(part.rank(&a), 0);
        }
        let n = sets::counts(0, a.hero());
        assert_eq!((n[tier], n[second]), (4, 4));
        let mut b = RunBonuses::default();
        sets::apply(&mut b, &a);
        for zone in ZONES.iter() {
            a.max_heroic_by_zone.insert(zone.key.into(), 5);
        }
        let mut top = RunBonuses::default();
        sets::apply(&mut top, &a);
        let m = &b.combat;
        let high = &top.combat;
        assert!(top.might > b.might);
        assert!(match tier {
            0 => m.cooldown_cut >= 0.1 && high.repeat > m.repeat,
            1 => m.focus && high.extra_targets > m.extra_targets,
            2 => b.area >= 0.2 && high.vulnerability > m.vulnerability,
            3 => b.crit >= 0.1 && high.crit_bonus > m.crit_bonus,
            4 => b.max_hp >= 0.25 && high.vital_power > m.vital_power,
            5 => m.periodic_speed >= 0.2 && high.periodic_damage > m.periodic_damage,
            _ => b.might >= 0.15 && high.elite_damage > m.elite_damage,
        });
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
    assert_eq!(seen.len(), 102);
    assert_eq!(a.codex_discovered.len(), 102);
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
    assert_eq!(r.bonuses.gear.relics.len(), 4);
    assert_eq!(r.pending_chests, 0);
}
