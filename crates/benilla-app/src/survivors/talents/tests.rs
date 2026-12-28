use super::Spec::*;
use super::*;
use crate::survivors::{
    abilities::{GroundArea, Hit, Params, PendingHits},
    enemies::{Dot, Enemy},
    styles, Rng,
};

fn spend_tree(spec: Spec, points: u32) -> Ranks {
    let mut result = Ranks::new();
    while spent(&result) < points {
        let pick = nodes::tree_nodes(spec)
            .filter(|n| rank(&result, n.id) < n.max_rank && eligible(n, &result))
            .max_by_key(|n| (u8::from(n.milestone), 7 - n.row, std::cmp::Reverse(n.id)));
        let Some(n) = pick else { break };
        *result.entry(n.id.to_owned()).or_default() += 1;
    }
    assert_eq!(spent(&result), points, "{spec:?} could not spend {points}");
    result
}

#[test]
fn all_350_custom_nodes_and_1121_icons_are_valid_and_reachable() {
    let data = benilla_formats::wow_data_or_skip!();
    let mut chain = benilla_formats::open_chain(&data).unwrap();
    let spells = benilla_formats::load_spell_catalog(&mut chain).unwrap();

    let mut ids = std::collections::HashSet::new();
    for c in data::CLASSES {
        let specs = crate::survivors::draft::branches(c.id);
        assert_eq!(specs.len(), 3);
        for key in c.pool {
            assert_eq!(
                specs
                    .iter()
                    .filter(|&&s| TREES[s as usize].spells.contains(key))
                    .count(),
                1,
                "{key}"
            );
        }
        for spec in specs {
            let tree = &TREES[spec as usize];
            for part in ["TopLeft", "TopRight", "BottomLeft", "BottomRight"] {
                let path = format!(r"Interface\TalentFrame\{}-{part}.blp", tree.background);
                assert!(chain.read(&path).is_ok(), "{path}");
            }
            let list: Vec<_> = nodes::tree_nodes(spec).collect();
            assert!((9..=14).contains(&list.len()), "{spec:?}: {}", list.len());
            let mut cells = std::collections::HashSet::new();
            for n in &list {
                assert!(ids.insert(n.id), "dup id {}", n.id);
                assert!(cells.insert((n.row, n.col)), "overlap {:?} ({},{})", spec, n.row, n.col);
                assert!(n.row <= 6 && n.col <= 2, "bounds {}", n.id);
                assert!(!n.name.1.is_ascii(), "zh name {}", n.id);
                let row = spells
                    .get(n.icon)
                    .unwrap_or_else(|| panic!("missing icon spell {} on {}", n.icon, n.id));
                let ic = row
                    .icon
                    .as_ref()
                    .unwrap_or_else(|| panic!("no icon path {} on {}", n.icon, n.id));
                assert!(chain.read(&format!("{ic}.blp")).is_ok(), "{ic}");
                if let Some((pid, _)) = n.prereq {
                    assert!(nodes::by_id(pid).is_some(), "bad prereq {pid}");
                }
                if let Some(mid) = n.mutex {
                    assert!(nodes::by_id(mid).is_some(), "bad mutex {mid}");
                }
            }
            let capstone = list.iter().find(|n| n.row == 6).unwrap();
            let mut locked = Ranks::new();
            assert_eq!(
                change(c.id, 51, &mut locked, capstone.id, true),
                Err(Rejected::Locked)
            );
            for pts in [10, 20, 31] {
                let plan = spend_tree(spec, pts);
                assert_eq!(repair(c.id, 51, &plan), plan);
                let mut r = Run { class: c, ..default() };
                compile(&mut r.bonuses, c.id, 51, &plan);
                assert_eq!(r.bonuses.talents.points[spec as usize], pts as u8);
            }
        }
    }
    assert_eq!(ids.len(), nodes::ALL.len());
    for spell in [15473, 586, 774, 642, 17] {
        assert!(spells.get(spell).unwrap().visual > 0);
    }
    let models = benilla_formats::load_creature_catalog(&mut chain).unwrap();
    for id in [110, 161, 320, 850, 1130, 4449, 5047, 169, 68, 864, 892, 2281] {
        let path = models
            .model(id)
            .unwrap()
            .model_path
            .to_ascii_lowercase()
            .replace(".mdx", ".m2");
        assert!(chain.read(&path).unwrap().starts_with(b"MD20"), "{path}");
    }
}

#[test]
fn only_the_primary_decks_five_core_spells_get_bonus_weight_even_in_ties() {
    for class in data::CLASSES {
        let branches = crate::survivors::draft::branches(class.id);
        for mask in 0..8 {
            let mut r = Run { class, ..default() };
            for (i, branch) in branches.into_iter().enumerate() {
                if mask & (1 << i) != 0 {
                    r.bonuses.talents.points[branch as usize] = 10;
                }
            }
            let primary = r.primary();
            if mask != 0 {
                assert_eq!(r.bonuses.talents.points[primary as usize], 10);
            }
            for key in class.pool {
                let core = mask != 0 && r.pool()[..5].contains(key);
                assert_eq!(weight(&r, key) > 1., core, "{primary:?} {mask} {key}");
            }
        }
    }
}

#[test]
fn plans_are_independent_and_mutex_and_refunds_validate_cleanly() {
    let mut a = AccountSave {
        shared_talent_points: 51,
        active_class: 6,
        ..default()
    };
    let p = &mut a.hero_mut().talent_loadouts[0];
    for _ in 0..5 {
        change(8, 51, p, "mag_fir_01", true).unwrap();
    }
    change(8, 51, p, "mag_fir_03", true).unwrap();
    assert_eq!(
        change(8, 51, p, "mag_fir_01", false),
        Err(Rejected::Dependency)
    );
    change(8, 51, p, "mag_fir_03", false).unwrap();
    change(8, 51, p, "mag_fir_01", false).unwrap();
    assert_eq!(spent(p), 4);
    assert_eq!(change(8, 4, p, "mag_fir_01", true), Err(Rejected::Budget));

    // Verify Druid Bear vs Cat mutex
    let mut druid = spend_tree(Feral, 30);
    change(11, 51, &mut druid, "dru_fer_30a", true).unwrap();
    assert_eq!(
        change(11, 51, &mut druid, "dru_fer_30b", true),
        Err(Rejected::Locked)
    );

    // Legacy numeric Talent.dbc keys are cleanly stripped by repair
    let mut legacy = Ranks::new();
    legacy.insert("26".into(), 5);
    legacy.insert("mag_arc_01".into(), 5);
    let clean = repair(8, 51, &legacy);
    assert_eq!(spent(&clean), 5);
    assert!(!clean.contains_key("26"));
}

#[test]
fn progress_is_incremental_capped_and_shared_at_the_requested_pace() {
    for (kills, bosses, won) in [(40, 1, false), (50, 3, false), (90, 5, true)] {
        let mut a = AccountSave::default();
        let mut first = 0;
        let mut last = 0;
        for game in 1..20 {
            let mut r = Run {
                kills,
                boss_kills: bosses,
                ..default()
            };
            credit(&mut r, &mut a, false);
            r.won = won;
            credit(&mut r, &mut a, true);
            let before = a.clone();
            credit(&mut r, &mut a, true);
            assert_eq!(a, before);
            a.active_class = game % 9;
            if first == 0 && a.shared_talent_points >= 10 {
                first = game;
            }
            if last == 0 && a.shared_talent_points >= 30 {
                last = game;
            }
        }
        assert!((2..=3).contains(&first));
        assert!((5..=8).contains(&last));
        assert_eq!((a.shared_talent_points, a.talent_xp), (51, 0));
    }
}

#[test]
fn mage_starting_spells_and_key_milestones_match_azeroth_survivors() {
    let mut b = RunBonuses::default();
    assert_eq!(starting_spells(&b, "fireball"), vec!["fireball"]);
    b.talents.nodes.insert("mag_arc_30".into(), 1);
    assert_eq!(starting_spells(&b, "fireball"), vec!["arcane_missiles"]);
    let mut b2 = RunBonuses::default();
    b2.talents.nodes.insert("mag_frs_30".into(), 1);
    assert_eq!(starting_spells(&b2, "fireball"), vec!["frostbolt"]);
    let mut b3 = RunBonuses::default();
    b3.talents.nodes.insert("mag_fir_30".into(), 1);
    assert_eq!(starting_spells(&b3, "fireball"), vec!["fireball", "pyroblast"]);
}

fn dummy() -> Enemy {
    Enemy {
        def: &data::roster(0).enemies[0],
        hp: 20.,
        max_hp: 100.,
        speed: 1.,
        damage: 5.,
        radius: 0.6,
        xp: 1,
        boss: false,
        elite: false,
        attack_cd: 0.,
        slow: 1.,
        slow_t: 0.,
        root_t: 0.,
        stun_t: 0.,
        fear_t: 0.,
        weaken: 1.,
        weaken_t: 0.,
        dots: vec![Dot {
            unit: 0.,
            spell: 116,
            dps: 1.,
            left: 2.,
            tick: 1.,
        }],
        exposed_until: 0.,
        sheep_until: 0.,
        hunters_mark: false,
        faerie_fire: false,
        vulnerability: default(),
        bolstered: 0,
        dead: false,
    }
}

fn pulse_once(r: Run) -> (Run, Vec<Hit>, usize, usize) {
    use crate::creature_anim::{CastEvent, PlaySeq, SpellGoTargets, SwingMessage};
    let mut app = App::new();
    app.init_resource::<crate::survivors::settings::SurvivorsSettings>()
        .init_resource::<PlaySeq>()
        .init_resource::<PendingHits>()
        .add_message::<CastEvent>()
        .add_message::<SpellGoTargets>()
        .add_message::<SwingMessage>()
        .add_message::<crate::survivors::combat_text::Number>()
        .add_message::<Hit>()
        .insert_resource(r)
        .add_systems(Update, pulse);
    app.world_mut()
        .spawn((hero::Hero { vy: 0., air: 0. }, Transform::default()));
    for i in 1..=5 {
        app.world_mut()
            .spawn((dummy(), Transform::from_xyz(i as f32, 0., 0.)));
    }
    app.update();
    let w = app.world_mut();
    let mut hits = w
        .resource_mut::<Messages<Hit>>()
        .drain()
        .collect::<Vec<_>>();
    hits.extend(w.resource_mut::<PendingHits>().0.drain(..).map(|p| p.1));
    (
        w.remove_resource::<Run>().unwrap(),
        hits,
        w.query::<&GroundArea>().iter(w).count(),
        w.query::<&effects::Ally>().iter(w).count(),
    )
}

#[test]
fn milestone_combat_procs_and_summons_fire_cleanly() {
    let mut rng = Rng(143);
    // Arcane 10pt Clearcasting triggers free Arcane Explosion (spell 12536 proc)
    let mut r = Run { elapsed: 2., ..default() };
    r.bonuses.talents.lead = 10;
    r.bonuses.talents.nodes.insert("mag_arc_10".into(), 1);
    for _ in 0..10 {
        after_cast(&mut r, data::ability("fireball"));
    }
    let (_, hits, _, _) = pulse_once(r);
    assert!(hits.iter().any(|h| h.spell == 12536));

    // Fire 10pt Ignite + 20pt Hot Streak (4 Fire crits -> free Pyroblast)
    let mut r = Run { elapsed: 2., ..default() };
    r.bonuses.talents.lead = 20;
    r.bonuses.talents.nodes.insert("mag_fir_10".into(), 1);
    r.bonuses.talents.nodes.insert("mag_fir_20".into(), 1);
    let mut en = dummy();
    for _ in 0..4 {
        let mut h = Hit::direct(133, Entity::PLACEHOLDER, 20., true);
        impact(&mut r, &mut h, &mut en, Vec3::X * 5., 5., &mut rng);
    }
    assert!(en.dots.iter().any(|d| d.spell == styles::IGNITE));
    let (_, hits, _, _) = pulse_once(r);
    assert!(hits.iter().any(|h| h.spell == 11366));

    // Frost 30pt summons Water Elemental + free Frost Nova
    let mut r = Run { elapsed: 10., ..default() };
    test_branch(&mut r.bonuses, Frost);
    let (_, hits, _, allies) = pulse_once(r);
    assert_eq!(allies, 1);
    assert!(hits.iter().any(|h| h.spell == 122));

    // Warrior Fury 30pt Bladestorm deals Whirlwind
    let mut r = Run { elapsed: 5., ..default() };
    test_branch(&mut r.bonuses, Fury);
    let (_, hits, _, _) = pulse_once(r);
    assert!(hits.iter().any(|h| h.spell == 1680));

    // Druid Balance 30pt summons 2 Treants + Starfall
    let mut r = Run { elapsed: 5., ..default() };
    test_branch(&mut r.bonuses, Balance);
    let (_, hits, _, allies) = pulse_once(r);
    assert_eq!(allies, 2);
    assert!(hits.iter().any(|h| h.spell == 2912));

    // Modify cast applies school and spell bonuses cleanly
    let mut b = RunBonuses::default();
    b.talents.lead = 10;
    b.talents.nodes.insert("mag_arc_20".into(), 1);
    nodes::by_id("mag_arc_20").unwrap().apply(&mut b, 1);
    let mut p = Params {
        dmg: 10.,
        dot: 0.,
        count: 3,
        radius: 0.,
        duration: 0.,
        cooldown: 2.,
    };
    modify_cast(&b, data::ability("arcane_missiles"), &mut p);
    assert_eq!(p.count, 5);
}

#[test]
fn all_nine_classes_signature_builds_and_spell_procs_fire_cleanly() {
    use crate::survivors::Owned;
    let mut rng = Rng(1337);

    // 1. Mage Polymorph: hitting a sheeped enemy detonates for 15% max HP Arcane AoE (118)
    let mut r = Run { elapsed: 5., ..default() };
    let mut en = dummy();
    en.sheep_until = 15.;
    let mut h = Hit::direct(133, Entity::PLACEHOLDER, 20., false);
    impact(&mut r, &mut h, &mut en, Vec3::X * 2., 2., &mut rng);
    assert_eq!(en.sheep_until, 0.);
    let (_, hits, _, _) = pulse_once(r);
    assert!(hits.iter().any(|h| h.spell == 118));

    // 2. Rogue Seal Fate: 3 crits (= 6 CP >= 5) trigger free Eviscerate (2098) + Ghostly Strike shield
    let mut r = Run { elapsed: 5., ..default() };
    r.abilities.push(Owned {
        affixes: default(),
        def: data::ability("seal_fate"),
        level: 1,
        cd: 0.,
    });
    let mut en = dummy();
    for _ in 0..3 {
        let mut h = Hit::direct(14278, Entity::PLACEHOLDER, 20., true);
        impact(&mut r, &mut h, &mut en, Vec3::X * 2., 2., &mut rng);
    }
    assert!(r.shield > 0.);
    let (_, hits, _, _) = pulse_once(r);
    assert!(hits.iter().any(|h| h.spell == 2098));

    // 3. Hunter's Mark (+20% dmg + death blast 1130) & Warlock Soul Fire (5 shards -> 6353)
    let mut r = Run { elapsed: 5., ..default() };
    r.abilities.push(Owned {
        affixes: default(),
        def: data::ability("soul_fire"),
        level: 1,
        cd: 0.,
    });
    let mut en = dummy();
    let mut mark_hit = Hit::direct(1130, Entity::PLACEHOLDER, 10., false);
    impact(&mut r, &mut mark_hit, &mut en, Vec3::X * 2., 2., &mut rng);
    assert!(en.hunters_mark);
    let mut next_hit = Hit::direct(20736, Entity::PLACEHOLDER, 100., false);
    impact(&mut r, &mut next_hit, &mut en, Vec3::X * 2., 2., &mut rng);
    assert!((next_hit.damage - 120.).abs() < 0.01);
    for step in 0..5 {
        r.elapsed = 10. + step as f32 * 1.5;
        on_kill(&mut r, Vec3::X * 2., 200., false, step == 0, &mut rng);
    }
    let (_, hits, _, _) = pulse_once(r);
    assert!(hits.iter().any(|h| h.spell == 1130));
    assert!(hits.iter().any(|h| h.spell == 6353));

    // 4. Shaman Elemental Fury (+3 Chain Lightning targets) & Enhancement Sweeping Storms (+3 Stormstrike)
    let mut b = RunBonuses::default();
    b.talents.lead = 30;
    b.talents.nodes.insert("sha_ele_20".into(), 1);
    b.talents.nodes.insert("sha_enh_13".into(), 3);
    let mut p_cl = Params { dmg: 10., dot: 0., count: 3, radius: 10., duration: 0., cooldown: 3. };
    modify_cast(&b, data::ability("chain_lightning"), &mut p_cl);
    assert_eq!(p_cl.count, 6);
    let mut p_ss = Params { dmg: 10., dot: 0., count: 1, radius: 0., duration: 0., cooldown: 6. };
    modify_cast(&b, data::ability("stormstrike"), &mut p_ss);
    assert_eq!(p_ss.count, 4);

    // 5. Warlock Destruction Conflagrate detonates Immolated target (348)
    let mut r = Run { elapsed: 5., ..default() };
    r.bonuses.talents.lead = 20;
    r.bonuses.talents.nodes.insert("wlk_dst_20".into(), 1);
    let mut en = dummy();
    en.dots.push(Dot { spell: 348, dps: 10., unit: 10., left: 4., tick: 1. });
    let mut h = Hit::direct(686, Entity::PLACEHOLDER, 100., false);
    impact(&mut r, &mut h, &mut en, Vec3::X * 2., 2., &mut rng);
    let (_, hits, _, _) = pulse_once(r);
    assert!(hits.iter().any(|h| h.spell == 348));

    // 6. Druid Faerie Fire marks enemy and arcs 80% damage to nearby foes (770)
    let mut r = Run { elapsed: 5., ..default() };
    let mut en = dummy();
    let mut ff = Hit::direct(770, Entity::PLACEHOLDER, 10., false);
    impact(&mut r, &mut ff, &mut en, Vec3::X * 2., 2., &mut rng);
    assert!(en.faerie_fire);
    let mut wrath = Hit::direct(5176, Entity::PLACEHOLDER, 50., false);
    impact(&mut r, &mut wrath, &mut en, Vec3::X * 2., 2., &mut rng);
    let (_, hits, _, _) = pulse_once(r);
    assert!(hits.iter().any(|h| h.spell == 770));
}
