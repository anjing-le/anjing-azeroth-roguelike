//! Exercise the real systems on a fixed virtual clock, without a renderer or save files.
use super::*;
use crate::{
    creature_anim::{CastEvent, PlaySeq, SpellGoTargets, SwingMessage},
    survivors::{
        enemies::Rank,
        profile::AccountSave,
        settings::SurvivorsSettings,
        talents::{self, Spec},
        Selection,
    },
};

pub(in crate::survivors) fn battle(r: Run) -> App {
    let mut app = App::new();
    let map = r.arena_index();
    let class = data::CLASSES
        .iter()
        .position(|c| c.id == r.class.id)
        .unwrap();
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_millis(50));
    benilla_world::world_point::init_world_point_resources(app.world_mut());
    app.init_resource::<SurvivorsSettings>()
        .init_resource::<AccountSave>()
        .init_resource::<enemies::Spawner>()
        .init_resource::<PlaySeq>()
        .init_resource::<PendingHits>()
        .add_message::<CastEvent>()
        .add_message::<SpellGoTargets>()
        .add_message::<SwingMessage>()
        .add_message::<crate::combat_text::CombatTextSpawn>()
        .add_message::<units::SideNumber>()
        .add_message::<Hit>()
        .add_message::<Loot>()
        .add_message::<FieldChanged>()
        .insert_resource(time)
        .insert_resource(Rng(0x51ed))
        .insert_resource(Selection {
            map,
            stage: map,
            class: Some(class),
            ..default()
        })
        .insert_resource(r);
    app.world_mut().spawn((
        Hero { vy: 0., air: 0. },
        Transform::default(),
        ObjectStore(benilla_protocol::messages::ObjectFields::from_pairs(&[(
            131, 49,
        )])),
        units::GearDisplays {
            class,
            body: 49,
            entries: [0; 19],
            enchant: [0; 3],
        },
    ));
    app
}

pub(in crate::survivors) fn enemy(app: &mut App, pos: Vec3, rank: Rank) -> Entity {
    let w = app.world_mut();
    let e = w.resource_scope(|w, mut r: Mut<Run>| {
        let def = &data::roster(r.arena_index()).enemies[0];
        enemies::spawn_enemy(&mut w.commands(), &mut r, def, pos, Vec3::ZERO, rank)
    });
    w.flush();
    let mut m = w.get_mut::<Enemy>(e).unwrap();
    m.hp = 10_000.;
    m.max_hp = m.hp;
    e
}

fn branch(spec: Spec, spells: &[&str]) -> Run {
    use crate::survivors::{draft, Owned};
    let mut r = Run {
        class: data::CLASSES
            .iter()
            .find(|c| draft::branches(c.id).contains(&spec))
            .unwrap(),
        abilities: spells
            .iter()
            .map(|key| Owned {
                affixes: Default::default(),
                def: data::ability(key),
                level: 1,
                cd: 0.,
            })
            .collect(),
        ..default()
    };
    talents::test_branch(&mut r.bonuses, spec);
    assert_eq!(r.primary(), spec);
    r
}

fn advance(app: &mut App, dt: f32) {
    app.world_mut()
        .resource_mut::<Time>()
        .advance_by(std::time::Duration::from_secs_f32(dt));
    app.world_mut().resource_mut::<Run>().elapsed += dt;
    app.update();
}

#[test]
fn pain_crits_spawn_a_settled_player_clone_that_tracks_and_strikes_once() {
    use crate::{
        aura_visual::{root_alpha, AuraNodes},
        creature_anim::SpellVisuals,
        entities::Arrival,
        net::NetEntity,
        survivors::{
            apparitions::{self, Flight},
            styles::{PAIN, SHADE},
        },
        ui_action::Spells,
    };
    use benilla_protocol::messages::ObjectFields;
    let path = benilla_formats::wow_data_or_skip!();
    let mut c = benilla_formats::open_chain(&path).unwrap();
    let mut r = branch(Spec::Shadow, &["shadow_word_pain", "devouring_plague"]);
    r.bonuses.crit = 1.;
    let mut app = battle(r);
    app.insert_resource(Spells {
        catalog: benilla_formats::load_spell_catalog(&mut c).unwrap(),
        forms: default(),
        ranges: default(),
        cast_times: default(),
        durations: default(),
        radii: default(),
    })
    .insert_resource(SpellVisuals(
        benilla_formats::load_spell_visual_catalog(&mut c).unwrap(),
    ))
    .add_systems(
        Update,
        (apparitions::travel, cast_abilities, apply_hits).chain(),
    );
    let target = enemy(&mut app, Vec3::X * 14., Rank::Normal);
    let w = app.world_mut();
    let mut player = w
        .query_filtered::<&mut ObjectStore, With<Hero>>()
        .single_mut(w)
        .unwrap();
    player.0.merge(ObjectFields::from_pairs(&[
        (260, 4001),
        (133, 10718),
        (48, 774),
    ]));
    for _ in 0..16 {
        advance(&mut app, 0.05);
    }
    let run = app.world().resource::<Run>();
    assert_eq!(run.by_spell[&PAIN].crits, 1);
    assert_eq!(run.projections.len(), 1);
    let expected = run.by_spell[&PAIN].total;
    let released = run.projections[0].1;
    // Other legacy spells may land on either side of Pain's tick.
    assert!(released >= expected as f32 * 0.82 * 2. - 0.001);
    assert!((released / 2. + run.shadow.stored - run.damage_done as f32 * 0.82).abs() < 0.001);
    let dot = app
        .world()
        .get::<Enemy>(target)
        .unwrap()
        .dots
        .iter()
        .find(|d| d.spell == PAIN)
        .unwrap();
    assert!((expected as f32 - dot.dps * 1.35).abs() < 0.001);
    assert!(app
        .world()
        .get::<Enemy>(target)
        .unwrap()
        .dots
        .iter()
        .any(|d| d.spell == 2944));
    advance(&mut app, 0.05);
    let w = app.world_mut();
    let ghost = w
        .query_filtered::<Entity, With<Flight>>()
        .single(w)
        .unwrap();
    let model = w.get::<NetEntity>(ghost).unwrap();
    assert_eq!(model.kind, benilla_protocol::EntityKind::Player);
    assert_eq!(model.display_id, Some(49));
    let fields = &w.get::<ObjectStore>(ghost).unwrap().0;
    assert_eq!(fields.player_visible_item_entry(0), Some(4001));
    assert_eq!(fields.unit_mount_display_id(), 0);
    assert_eq!(
        fields
            .unit_aura_ids()
            .filter(|id| *id != 0)
            .collect::<Vec<_>>(),
        [SHADE]
    );
    let nodes = w.get::<AuraNodes>(ghost).unwrap();
    assert_eq!(nodes.head_tint(), Some([39, 0, 66]));
    assert!((root_alpha(Some(nodes)) - 0.65).abs() < 0.001);
    assert!(
        w.resource::<Time>().elapsed_secs() - w.get::<Arrival>(ghost).unwrap().0
            >= benilla_world::model_fade::APPEAR_FADE_SECS
    );
    w.get_mut::<Transform>(target).unwrap().translation = Vec3::Z * 14.;
    advance(&mut app, 0.05);
    assert!(
        app.world()
            .get::<Transform>(ghost)
            .unwrap()
            .translation
            .distance(Vec3::Z * 3.4)
            < 0.001
    );
    for _ in 0..6 {
        advance(&mut app, 0.05);
    }
    assert!(app.world().get_entity(ghost).is_err());
    let run = app.world().resource::<Run>();
    assert_eq!(run.by_spell[&SHADE].hits, 1);
    assert_eq!(run.by_spell[&SHADE].total, f64::from(released));
}

#[test]
fn only_the_socketed_periodic_skill_gets_critical_ticks() {
    let mut r = branch(Spec::Destruction, &["corruption"]);
    r.bonuses.crit = 1.;
    r.abilities[0].affixes.crit = 3;
    let mut app = battle(r);
    app.add_systems(Update, apply_hits);
    let target = enemy(&mut app, Vec3::X, Rank::Normal);
    for spell in [172, 8921] {
        app.world_mut()
            .get_mut::<Enemy>(target)
            .unwrap()
            .add_dot(enemies::Dot {
                spell,
                dps: 10.,
                left: 4.,
                tick: 0.04,
                unit: 0.,
            });
    }
    advance(&mut app, 0.05);
    let r = app.world().resource::<Run>();
    assert_eq!(r.by_spell[&172].crits, 1);
    assert_eq!(r.by_spell[&8921].crits, 0);
}

#[test]
fn direct_and_tick_deaths_transfer_to_the_nearest_survivor_once_with_a_bounded_pool() {
    use crate::survivors::enemies::Dot;
    let mut app = battle(Run::default());
    app.add_systems(Update, apply_hits);
    let [a, b, orb, boss, far] =
        [0., 0.5, 1., 7.5, 15.1].map(|x| enemy(&mut app, Vec3::X * x, Rank::Normal));
    let w = app.world_mut();
    w.get_mut::<Enemy>(orb).unwrap().def = &enemies::ORB;
    w.get_mut::<Enemy>(boss).unwrap().boss = true;
    let cast = Dot {
        spell: 172,
        dps: 50.,
        unit: 0.,
        tick: 0.2,
        left: 1.,
    };
    for e in [a, b] {
        let mut en = w.get_mut::<Enemy>(e).unwrap();
        en.hp = 10.;
        en.add_dot(cast.clone());
    }
    w.get_mut::<Enemy>(b).unwrap().dots[0].tick = 0.01;
    w.get_mut::<Enemy>(boss).unwrap().add_dot(Dot {
        spell: 8921,
        ..cast.clone()
    });
    w.write_message(Hit::direct(133, a, 20., false));
    advance(&mut app, 0.05);
    let w = app.world_mut();
    assert_eq!(w.resource::<Run>().kills, 2);
    for e in [a, b, orb, far] {
        assert!(w.get::<Enemy>(e).unwrap().dots.is_empty());
    }
    let mut en = w.get_mut::<Enemy>(boss).unwrap();
    assert_eq!(en.dots.len(), 2);
    let inherited = en.dots[1].clone();
    assert_eq!(
        (
            inherited.spell,
            inherited.dps,
            inherited.left,
            inherited.unit
        ),
        (172, 100., 5., 50.)
    );
    assert_eq!(inherited.tick, 0.2);
    for _ in 0..64 {
        en.add_dot(inherited.clone());
    }
    assert_eq!(en.dots[1].dps, 400.);
    w.write_message(Hit::direct(133, boss, 10001., false));
    advance(&mut app, 0.05);
    assert!(app.world().get::<Enemy>(far).unwrap().dots.is_empty());
}

#[test]
fn shadow_evolves_in_one_slot_with_full_per_target_ticks_life_drain_and_two_crit_procs() {
    use crate::survivors::styles::{PAIN, TOUCH, TOUCH_DRAIN, TOUCH_POWER};
    let mut r = branch(Spec::Shadow, &["shadow_word_pain"]);
    r.hp = 1.;
    r.bonuses.crit = 1.;
    assert_eq!(r.pool()[0], "shadow_word_pain");
    assert!(!r.pool().contains(&"devouring_plague"));
    for def in data::ABILITIES
        .iter()
        .filter(|d| d.dot > 0. && d.duration > 0.)
    {
        assert!((4. ..=6.).contains(&def.duration), "{}", def.key);
    }
    let (mut count, mut dps) = (0, 0.);
    for rank in 1..=data::MAX_ABILITY_LEVEL {
        r.abilities[0].level = rank;
        let o = &r.abilities[0];
        let p = Params::for_owned(o, &r.stats(), &r.bonuses);
        assert!(p.dot > dps && p.count > count && (4. ..=6.).contains(&p.duration));
        assert_eq!(r.evolved_pain(o.def, rank), rank == data::MAX_ABILITY_LEVEL);
        (count, dps) = (p.count, p.dot);
    }
    let period = r.stats().combat.period();
    let mut app = battle(r);
    app.add_systems(Update, (cast_abilities, apply_hits).chain());
    let targets = [1., 2.].map(|x| enemy(&mut app, Vec3::X * x, Rank::Normal));
    for _ in 0..(period / 0.05).ceil() as u32 {
        advance(&mut app, 0.05);
    }
    for id in targets {
        let dots = &app.world().get::<Enemy>(id).unwrap().dots;
        assert_eq!(dots.len(), 2);
        assert_eq!(dots[0].dps, dps);
        assert_eq!(dots[1].dps, dps * TOUCH_POWER);
    }
    let r = app.world().resource::<Run>();
    assert_eq!(r.abilities.len(), 1);
    assert_eq!(r.by_spell[&PAIN].crits, 2);
    assert_eq!(r.by_spell[&TOUCH].crits, 2);
    assert_eq!(r.projections.len(), 4);
    assert!((r.hp - (1. + r.by_spell[&TOUCH].total as f32 * TOUCH_DRAIN)).abs() < 0.001);
}

#[test]
fn apparition_blast_hits_the_four_and_a_half_yard_boundary_without_recursive_damage() {
    use crate::survivors::{apparitions, styles::SHADE};
    let mut app = battle(branch(Spec::Shadow, &[]));
    app.add_systems(Update, (apparitions::travel, apply_hits).chain());
    let [center, edge, outside] =
        [1., 5.5, 5.51].map(|x| enemy(&mut app, Vec3::X * x, Rank::Normal));
    app.world_mut()
        .resource_mut::<Run>()
        .projections
        .push((center, 100.));
    for _ in 0..3 {
        advance(&mut app, 0.05);
    }
    let w = app.world();
    assert_eq!(w.get::<Enemy>(center).unwrap().hp, 9900.);
    assert_eq!(w.get::<Enemy>(edge).unwrap().hp, 9930.);
    assert_eq!(w.get::<Enemy>(outside).unwrap().hp, 10000.);
    let r = w.resource::<Run>();
    assert_eq!(r.by_spell[&SHADE].hits, 2);
    assert!(r.projections.is_empty() && r.shadow.stored == 0.);
}

#[test]
fn seeded_deaths_chain_only_through_infected_neighbours() {
    let mut app = battle(branch(Spec::Affliction, &[]));
    app.add_systems(Update, apply_hits);
    let ids = [1., 7., 13., 24.].map(|x| enemy(&mut app, Vec3::X * x, Rank::Normal));
    for id in ids {
        app.world_mut().get_mut::<Enemy>(id).unwrap().hp = 10.;
    }
    let mut initial = Hit::direct(172, ids[0], 10., false);
    initial.dot = 5.;
    initial.dot_dur = 3.;
    app.world_mut().write_message(initial);
    for expected in [1, 2, 3, 3] {
        advance(&mut app, 0.05);
        assert_eq!(app.world().resource::<Run>().kills, expected);
    }
    assert_eq!(app.world().get::<Enemy>(ids[3]).unwrap().hp, 10.);
    assert!(app.world().resource::<PendingHits>().0.is_empty());
}

#[test]
fn assassination_ticks_then_eviscerate_detonates_a_four_second_poison_pool() {
    use crate::survivors::styles::POISON;
    let mut app = battle(branch(Spec::Assassin, &[]));
    app.add_systems(Update, (tick_areas, apply_hits).chain());
    let e = enemy(&mut app, Vec3::X, Rank::Normal);
    for _ in 0..3 {
        app.world_mut()
            .write_message(Hit::direct(53, e, 10., false));
    }
    advance(&mut app, 0.35);
    // Three applications share a single tick timer and a single damage number.
    assert_eq!(app.world().resource::<Run>().by_spell[&POISON].hits, 1);
    app.world_mut()
        .write_message(Hit::direct(2098, e, 42., false));
    advance(&mut app, 0.05);
    let w = app.world_mut();
    assert!(w.resource::<Run>().by_spell[&2098].total > 42.);
    let pool = w.query::<&GroundArea>().single(w).unwrap();
    assert_eq!((pool.spell, pool.left), (28158, 4.));
    advance(&mut app, 0.25);
    assert!(app.world().resource::<Run>().by_spell[&28158].total > 0.);
    assert!(app
        .world()
        .get::<Enemy>(e)
        .unwrap()
        .dots
        .iter()
        .all(|d| d.spell != POISON));
    for _ in 0..15 {
        advance(&mut app, 0.25);
    }
    let w = app.world_mut();
    assert_eq!(w.query::<&GroundArea>().iter(w).count(), 0);
}

#[test]
fn eclipse_needs_both_dots_and_ignite_spreads_without_copying_itself() {
    use crate::survivors::styles::IGNITE;
    for (spells, star) in [
        (&["moonfire"][..], false),
        (&["moonfire", "insect_swarm"][..], true),
    ] {
        let mut app = battle(branch(Spec::Balance, spells));
        app.add_systems(Update, (cast_abilities, apply_hits).chain());
        let e = enemy(&mut app, Vec3::X, Rank::Normal);
        for _ in 0..6 {
            advance(&mut app, 0.2);
        }
        assert_eq!(
            app.world().resource::<Run>().by_spell.contains_key(&2912),
            star
        );
        assert_eq!(app.world().get::<Enemy>(e).unwrap().weaken < 1., star);
    }
    let mut app = battle(branch(Spec::Fire, &[]));
    app.add_systems(Update, apply_hits);
    let [a, b] = [1., 5.].map(|x| enemy(&mut app, Vec3::X * x, Rank::Normal));
    app.world_mut()
        .write_message(Hit::direct(11366, a, 100., true));
    advance(&mut app, 0.05);
    let pools = |app: &App, e| {
        app.world()
            .get::<Enemy>(e)
            .unwrap()
            .dots
            .iter()
            .filter(|d| d.spell == IGNITE)
            .map(|d| d.dps)
            .collect::<Vec<_>>()
    };
    assert_eq!(pools(&app, a), [70.]);
    app.world_mut()
        .write_message(Hit::direct(2136, a, 10., false));
    advance(&mut app, 0.05);
    let source = pools(&app, a);
    advance(&mut app, 0.05);
    assert_eq!(pools(&app, a), source);
    assert_eq!(pools(&app, b), [70.]);
}

#[test]
fn summoned_pairs_land_attack_link_and_shatter_on_their_own_timers() {
    use crate::net::NetEntity;
    for (spec, mut expected) in [
        (Spec::Beast, vec![161, 320]),
        (Spec::Demon, vec![68, 169, 1130, 5047]),
        (Spec::Tides, vec![69, 1070]),
        (Spec::Frost, vec![110]),
    ] {
        let mut app = battle(branch(spec, &[]));
        app.add_systems(
            Update,
            (talents::pulse, talents::summon_tick, apply_hits).chain(),
        );
        let target = enemy(&mut app, Vec3::X * 2., Rank::Normal);
        advance(&mut app, 0.05);
        let w = app.world_mut();
        let mut models = w
            .query_filtered::<(&NetEntity, &Transform), With<talents::Ally>>()
            .iter(w)
            .map(|(n, tf)| {
                let id = n.display_id.unwrap();
                if spec == Spec::Demon && matches!(id, 68 | 169) {
                    assert!(tf.translation.y > 13.);
                }
                id
            })
            .collect::<Vec<_>>();
        models.sort();
        expected.sort();
        assert_eq!(models, expected);
        for _ in 0..10 {
            advance(&mut app, 0.1);
        }
        let w = app.world();
        let r = w.resource::<Run>();
        let foe = w.get::<Enemy>(target).unwrap();
        assert!(foe.hp < foe.max_hp, "{spec:?}");
        match spec {
            Spec::Beast => {
                assert!(r.by_spell[&78].hits >= 2);
                assert!(foe.dots.iter().any(|d| d.spell == 78));
            }
            Spec::Demon => {
                assert_eq!(r.by_spell[&23056].hits, 2);
                assert!(foe.stun_t > 0.);
                assert_eq!(talents::modify_damage_taken(r, 10.), 8.);
            }
            Spec::Tides => {
                assert!(r.by_spell[&133].hits > 0 && r.by_spell[&8042].hits > 0);
                assert!(r.by_spell[&1535].hits >= 2);
            }
            Spec::Frost => {
                assert_eq!(r.by_spell[&116].hits, 2);
                assert!(foe.root_t > 0. && r.by_spell[&116].total > 26. * 2.15);
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn whirlwind_blade_rush_and_divine_storm_use_distinct_auto_attacks() {
    for spec in [Spec::Fury, Spec::Combat, Spec::Retribution] {
        let mut app = battle(branch(spec, &[]));
        app.add_systems(Update, (talents::pulse, apply_hits).chain());
        for i in 1..=4 {
            enemy(&mut app, Vec3::X * i as f32, Rank::Normal);
        }
        for _ in 0..6 {
            advance(&mut app, 0.5);
        }
        let r = app.world().resource::<Run>();
        match spec {
            Spec::Fury => assert_eq!(r.by_spell[&1680].hits, 24),
            Spec::Combat => {
                assert_eq!(r.by_spell[&13877].hits, 4);
                assert_eq!(r.by_spell[&1752].hits, 4);
            }
            Spec::Retribution => {
                assert_eq!(r.by_spell[&2812].hits, 4);
                assert!(r.by_spell[&24275].hits >= 3);
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn feral_changes_the_live_display_at_half_health() {
    let mut app = battle(branch(Spec::Feral, &["swipe"]));
    app.add_systems(Update, (talents::shape, cast_abilities, apply_hits).chain());
    let e = enemy(&mut app, Vec3::X, Rank::Normal);
    for (fraction, display) in [(1., 892), (0.49, 2281), (0.5, 892)] {
        let mut run = app.world_mut().resource_mut::<Run>();
        run.hp = run.stats().max_hp * fraction;
        advance(&mut app, 0.1);
        let w = app.world_mut();
        let actor = w
            .query_filtered::<&ObjectStore, With<Hero>>()
            .single(w)
            .unwrap();
        assert_eq!(actor.0.unit_displayid(), Some(display));
        assert!(w.get::<Enemy>(e).unwrap().hp < 10_000.);
    }
}
