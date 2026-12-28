use super::Spec::*;
use super::*;
use crate::survivors::{
    abilities::{GroundArea, Hit, Params, PendingHits},
    enemies::{Dot, Enemy},
    units, Owned, Rng,
};

fn floor_book(nodes: &[Talent], points: u32) -> Ranks {
    let mut result = Ranks::new();
    for row in 0..=6 {
        for n in nodes.iter().filter(|n| n.row == row) {
            if eligible(nodes, n, &result) {
                let r = n.max_rank().min(points - spent(&result));
                if r > 0 {
                    result.insert(n.id.to_string(), r as u8);
                }
            }
        }
    }
    assert_eq!(spent(&result), points);
    result
}
#[test]
fn magnet_talent_grants_pickup_and_card_luck_per_rank() {
    let mut b = RunBonuses::default();
    let (_, boost) = nodes::node(1701).unwrap();
    boost.apply(&mut b, Spec::Assassin, 2);
    assert_eq!((b.magnet, b.luck), (0.16, 0.06));
    assert!(boost.description(Locale::Zh, 2).contains("幸运 +6%"));
}

#[test]
fn all_local_trees_are_complete_and_reachable() {
    let data = benilla_formats::wow_data_or_skip!();
    let mut chain = benilla_formats::open_chain(&data).unwrap();
    let ts = benilla_formats::load_talent_catalog(&mut chain).unwrap();
    let spells = benilla_formats::load_spell_catalog(&mut chain).unwrap();
    let mut count = 0;
    for c in data::CLASSES {
        let tabs = ts.tabs_for_class(1, c.id);
        assert_eq!(tabs.len(), 3);
        for key in c.pool {
            assert_eq!(
                tabs.iter()
                    .filter(|t| branch(t.id).unwrap().spells.contains(key))
                    .count(),
                1,
                "{key}"
            );
        }
        for tab in tabs {
            let tree = branch(tab.id).unwrap();
            assert_eq!(TREES[tree.spec as usize].tab, tab.id);
            for part in ["TopLeft", "TopRight", "BottomLeft", "BottomRight"] {
                let path = format!(r"Interface\TalentFrame\{}-{part}.blp", tab.background);
                assert!(chain.read(&path).is_ok(), "{path}");
            }
            let talents = ts.talents_in_tab(tab.id);
            for n in talents {
                count += 1;
                let (zh, boost) =
                    nodes::node(n.id).unwrap_or_else(|| panic!("unmapped talent {}", n.id));
                assert!(!zh.is_ascii());
                assert!(!boost.description(Locale::En, 1).is_empty());
                for &spell in n.ranks.iter().filter(|&&s| s > 0) {
                    let ic = spells.get(spell).unwrap().icon.as_ref().unwrap();
                    assert!(chain.read(&format!("{ic}.blp")).is_ok(), "{ic}");
                }
            }
            let mut locked = Ranks::new();
            let last = talents.iter().find(|t| t.row == 6).unwrap();
            assert_eq!(
                change(&ts, c.id, 51, &mut locked, tab.id, last.id, true),
                Err(Rejected::Locked)
            );
            for points in [10, 20, 30] {
                let plan = floor_book(talents, points);
                assert_eq!(repair(&ts, c.id, 51, &plan), plan);
                let mut r = Run {
                    class: c,
                    ..default()
                };
                compile(&mut r.bonuses, &ts, c.id, 51, &plan);
                assert_eq!(r.bonuses.talents.points[tree.spec as usize], points as u8);
                for key in tree.spells {
                    assert!(c.pool.contains(key));
                    assert!(weight(&r, key) > 1.);
                }
            }
        }
    }
    assert_eq!(count, 432);
    for spell in [15473, 586, 774, 642, 17] {
        assert!(spells.get(spell).unwrap().visual > 0);
    }
    let models = benilla_formats::load_creature_catalog(&mut chain).unwrap();
    for id in [
        110, 161, 146, 1070, 69, 1130, 4449, 5047, 130, 864, 892, 2281,
    ] {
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
        // Empty, each single lead, all pairwise ties, and the three-way tie.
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
fn plans_are_independent_and_refunds_validate_the_whole_tree() {
    let path = benilla_formats::wow_data_or_skip!();
    let mut c = benilla_formats::open_chain(&path).unwrap();
    let ts = benilla_formats::load_talent_catalog(&mut c).unwrap();
    let mut a = AccountSave {
        shared_talent_points: 51,
        active_class: 6,
        ..default()
    };
    let p = &mut a.hero_mut().talent_loadouts[0];
    for _ in 0..5 {
        change(&ts, 8, 51, p, 41, 26, true).unwrap();
    }
    change(&ts, 8, 51, p, 41, 34, true).unwrap();
    assert_eq!(
        change(&ts, 8, 51, p, 41, 26, false),
        Err(Rejected::Dependency)
    );
    change(&ts, 8, 51, p, 41, 34, false).unwrap();
    change(&ts, 8, 51, p, 41, 26, false).unwrap();
    assert_eq!(spent(p), 4);
    assert_eq!(change(&ts, 8, 4, p, 41, 26, true), Err(Rejected::Budget));
    let mut bad = Ranks::new();
    for t in ts.tabs_for_class(1, 8) {
        for n in ts.talents_in_tab(t.id) {
            bad.insert(n.id.to_string(), 255);
        }
    }
    bad.insert("invalid".into(), 255);
    let valid = repair(&ts, 8, 51, &bad);
    assert_eq!(spent(&valid), 51);
    assert!(!valid.contains_key("invalid"));
    assert!(repair(&ts, 1, 51, &valid).is_empty());
    a.hero_mut().talent_loadouts[2] = valid;
    a.hero_mut().active_loadout = 2;
    let a = AccountSave::from_json(&a.to_json().unwrap()).unwrap();
    assert_eq!(a.hero().active_loadout, 2);
    assert_eq!(a.hero().talent_loadouts.each_ref().map(spent), [4, 0, 51]);
    assert_eq!(a.heroes[0].talent_loadouts.each_ref().map(spent), [0; 3]);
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

fn run(s: Spec, level: u8) -> Run {
    let d = data::ability(TREES[s as usize].spells[0]);
    let mut r = Run {
        hp: 65.,
        elapsed: 1.,
        ..default()
    };
    r.bonuses.talents.lead = level;
    r.bonuses.talents.points[s as usize] = level;
    effects::passives(&mut r.bonuses);
    r.abilities.push(Owned {
        affixes: Default::default(),
        def: d,
        level: 1,
        cd: 8.,
    });
    r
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
        .add_message::<crate::combat_text::CombatTextSpawn>()
        .add_message::<units::SideNumber>()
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
fn all_twenty_seven_specializations_drive_their_combat_mechanics() {
    let mut rng = Rng(143);
    for tree in TREES {
        let s = tree.spec;
        for level in [10, 20, 30] {
            let mut r = run(s, level);
            let def = r.abilities[0].def;
            r.mobile.cd = 10.;
            for _ in 0..5 {
                after_cast(&mut r, def);
            }
            let mut enemy = dummy();
            let mut hit = Hit::direct(def.spell, Entity::PLACEHOLDER, 10., true);
            r.bonuses.talents.splash(&mut hit);
            impact(&mut r, &mut hit, &mut enemy, 3., &mut rng);
            let mut params = Params {
                dmg: 10.,
                dot: 5.,
                count: 1,
                radius: 4.,
                duration: 3.,
                cooldown: 4.,
            };
            modify_cast(&r.bonuses, def, &mut params);
            let (r, all, areas, allies) = pulse_once(r);
            let deals = |id| all.iter().any(|h| h.spell == id && h.damage > 0.);
            let stats = r.stats();
            let ok = match (s, level) {
                (Arcane, 10) => r.abilities[0].cd == 7.,
                (Arcane, 20) => stats.crit > 0.3 && r.abilities[0].cd == 0.,
                (Arcane, 30) => stats.might >= 1.5,
                (Fire, 10) => enemy.dots.len() == 2,
                (Fire, 20) => deals(11366),
                (Fire, 30) => areas == 1 && deals(2120),
                (Frost, 10) => {
                    let mut r = r;
                    enemy.root_t = 2.;
                    impact(&mut r, &mut hit, &mut enemy, 2., &mut rng);
                    hit.damage >= 16.
                }
                (Frost, 20) => params.count == 3,
                (Frost, 30) => allies == 1,
                (Arms, 10) => enemy.dots.len() == 2,
                (Arms, 20) => hit.splash >= 4.,
                (Arms, 30) => hit.damage == 20. && enemy.exposed_until > 0.,
                (Fury, 10) => {
                    let mut r = r;
                    on_wound(&mut r, 3., false);
                    r.stats().might >= 1.3
                }
                (Fury, 20) => stats.haste > 0.,
                (Fury, 30) => deals(1680),
                (Guard, 10) => deals(6343),
                (Guard, 20) => stats.armor == 3. && modify_damage_taken(&r, 100.) == 85.,
                (Guard, 30) => r.shield > 0. && stats.max_hp > 160.,
                (Light, 10) => stats.crit >= 1. && r.hp > 65.,
                (Light, 20) => deals(25912),
                (Light, 30) => r.immune_t > 0.,
                (Bulwark, 10) => areas == 1,
                (Bulwark, 20) => {
                    let mut r = r;
                    r.hp = 1.;
                    modify_damage_taken(&r, 100.) < 56.
                }
                (Bulwark, 30) => deals(853),
                (Retribution, 10) | (Survival, 10) => {
                    let mut r = r;
                    (0..60).any(|_| {
                        impact(&mut r, &mut hit, &mut enemy, 2., &mut rng);
                        hit.damage > 10. || enemy.root_t > 0.
                    })
                }
                (Retribution, 20) => r.abilities[0].cd < 8.,
                (Retribution, 30) => deals(2812),
                (Beast, 10) => allies == 1,
                (Beast, 20) => effects::allies(&r.bonuses.talents)[0].4 < 1.,
                (Beast, 30) => stats.might >= 1.3,
                (Marksman, 10) => enemy.dots.len() > 1,
                (Marksman, 20) => stats.haste >= 0.3,
                (Marksman, 30) => deals(19434),
                (Survival, 20) => {
                    let mut x = Hit::direct(3044, Entity::PLACEHOLDER, 4., false);
                    r.bonuses.talents.splash(&mut x);
                    x.splash >= 3.
                }
                (Survival, 30) => deals(1978),
                (Assassin, 10) => enemy.dots.len() > 1,
                (Assassin, 20) => hit.damage >= 16.,
                (Assassin, 30) => deals(1943),
                (Combat, 10) => {
                    let mut x = Hit::direct(1752, Entity::PLACEHOLDER, 4., false);
                    r.bonuses.talents.splash(&mut x);
                    x.splash >= 3.
                }
                (Combat, 20) => stats.haste > 0.3,
                (Combat, 30) => deals(1752),
                (Subtlety, 10) | (Tides, 20) => {
                    let mut r = r;
                    r.hp = -1.;
                    on_wound(&mut r, 10., false);
                    let saved = r.hp > 0.;
                    r.hp = -1.;
                    on_wound(&mut r, 10., false);
                    saved && r.hp < 0.
                }
                (Subtlety, 20) => r.mobile.cd == 0.,
                (Subtlety, 30) => r.mobile.vanish_t > 0.,
                (Discipline, 10) => r.shield > 0.,
                (Discipline, 20) => {
                    let mut r = r;
                    on_wound(&mut r, 0., true);
                    r.hp > 65.
                }
                (Discipline, 30) => all.len() == 3 && deals(585),
                (Holy, 10) => deals(15237),
                (Holy, 20) => enemy.dots.len() > 1,
                (Holy, 30) => deals(14914),
                (Shadow, 10) => enemy.exposed_until > 0.,
                (Shadow, 20) => {
                    allies == 0 && stats.combat.pain_crit && stats.combat.periodic_speed >= 0.3
                }
                (Shadow, 30) => params.dmg == 15. && r.hp > 65.,
                (Elemental, 10) => deals(403),
                (Elemental, 20) => hit.damage >= 14.,
                (Elemental, 30) => stats.crit >= 1.,
                (Enhance, 10) => hit.damage > 10.,
                (Enhance, 20) => enemy.exposed_until > 0.,
                (Enhance, 30) => deals(421),
                (Tides, 10) => allies == 1 && params.duration > 3.,
                (Tides, 30) => allies == 2 && r.bonuses.talents.totem_period(1.) == 0.5,
                (Affliction, 10) => deals(686),
                (Affliction, 20) => hit.splash == 3.,
                (Affliction, 30) => r.bonuses.talents.seed(),
                (Demon, 10) => allies == 1 && modify_damage_taken(&r, 10.) == 8.,
                (Demon, 20) => allies == 3,
                (Demon, 30) => allies == 4,
                (Destruction, 10) => hit.splash == 4.,
                (Destruction, 20) => hit.damage == 18.,
                (Destruction, 30) => areas == 1,
                (Balance, 10) => r.abilities[0].cd == 0.,
                (Balance, 20) => deals(2912),
                (Balance, 30) => allies == 3,
                (Feral, 10) => enemy.dots.len() > 1,
                (Feral, 20) => r.hp > 65. && stats.haste > 0.,
                (Feral, 30) => {
                    let mut r = r;
                    r.hp = 140.;
                    r.stats().speed > stats.speed
                        && modify_damage_taken(&Run { hp: 5., ..r }, 10.) < 7.
                }
                (Life, 10) => r.hp > 65.,
                (Life, 20) => r.heal_t > 0.,
                (Life, 30) => stats.regen > 0. && stats.max_hp > 160.,
                _ => false,
            };
            assert!(ok, "{s:?} tier {level}");
        }
    }
}
