//! Boss loot stays where the boss died. Only the chests already opened count as offers.
use super::{
    cards::{self, Rarity},
    data,
    hero::{self, Hero},
    hud::Choice,
    settings::{self, SurvivorsSettings},
    units::{self, Fx},
    Notice, Phase, Rng, Run, Selection,
};
use bevy::prelude::*;

mod loot;
#[cfg(test)]
pub(super) use loot::Prize;
mod ritual;
mod window;
pub(super) use ritual::{advance, boss_drop, cast_bar, in_finale, loot_pose, lord, Finale};
pub(super) use window::plugin;

const OPEN_RANGE: f32 = 2.2;
const DISPLAY: u32 = 259;
const LIGHT: u32 = 426;
const GOLD_BEAM: u32 = 3272; // UtherShrineLightBeam
const LORD_RANGE: f32 = 3.35;

const WORLD_CHEST_COUNT: u32 = 20;
const WORLD_OPEN_RANGE: f32 = 2.6;

#[derive(Component)]
pub(super) struct WorldChest {
    marker: Entity,
}

#[derive(Component)]
pub(super) struct BossChest {
    pub boss: &'static str,
    pub lord: bool,
    marker: Entity,
    pin: Entity,
}

#[derive(Component)]
pub(super) struct Gilded;

#[derive(Component)]
pub(super) struct Beacon(Vec3);

#[derive(Component)]
pub(super) struct ChestPin(Vec3, bool);
const PIN_ICON: &str = r"Interface\Icons\INV_Misc_OrnateBox";

/// Even a large dying creature cannot occlude the pickup cue.
pub(super) fn pin_position(
    time: Res<Time>,
    run: Res<Run>,
    phase: Res<State<Phase>>,
    scale: Res<UiScale>,
    camera: Query<(&Camera, &Transform), With<benilla_world::view::WorldCamera>>,
    mut pins: Query<(&ChestPin, &mut Node, &mut Visibility)>,
) {
    let Ok((cam, tf)) = camera.single() else {
        return;
    };
    for (pin, mut node, mut vis) in &mut pins {
        *vis = Visibility::Hidden;
        if *phase.get() != Phase::Playing || run.opening_chest() {
            continue;
        }
        let Ok(pos) = cam.world_to_viewport(&GlobalTransform::from(*tf), pin.0) else {
            continue;
        };
        let edge = if pin.1 { 52. / scale.0.min(1.) } else { 30. };
        node.width = px(edge);
        node.height = px(edge);
        node.left = px(pos.x / scale.0 - edge * 0.5);
        node.top = px(pos.y / scale.0 - edge * 2. + (time.elapsed_secs() * 3.2).sin() * 4.);
        *vis = Visibility::Inherited;
    }
}

/// Read once with MessageReader<BossChestOpened> in a loot plugin, before the card is picked.
#[derive(Message, Debug, Clone)]
pub(super) struct BossChestOpened {
    pub boss: &'static str,
    pub map: usize,
    pub pos: Vec3,
}

pub(super) fn on_boss_chest_opened(
    events: &mut MessageWriter<BossChestOpened>,
    boss: &'static str,
    map: usize,
    pos: Vec3,
) {
    events.write(BossChestOpened { boss, map, pos });
}

pub(super) fn spawn(commands: &mut Commands, run: &mut Run, pos: Vec3, boss: &'static str) {
    let lord = run.finale.is_some() && self::lord(run.arena_index()) == Some(boss);
    let (chest, marker) = if lord {
        let chest = units::spawn_chest(commands, run.guid(), DISPLAY, 2.1, pos);
        let marker = units::spawn_object(commands, run.guid(), GOLD_BEAM, 0.56, pos);
        commands.entity(chest).insert(Gilded);
        commands.entity(marker).insert(Gilded);
        if matches!(run.finale, Some(Finale::Opening(_) | Finale::Picking(_))) {
            commands
                .entity(chest)
                .insert(crate::go_anim::LocalLid::Opened);
            commands.entity(marker).try_despawn();
        }
        (chest, marker)
    } else {
        let at = pos + Vec3::Y * 2.7;
        let marker = units::spawn_object(commands, run.guid(), LIGHT, 2.0, at);
        commands.entity(marker).insert(Beacon(at));
        (
            units::spawn_object(commands, run.guid(), DISPLAY, 1.45, pos),
            marker,
        )
    };
    let pin = commands
        .spawn((
            super::RunEntity,
            ChestPin(pos, lord),
            GlobalZIndex(395),
            Interaction::default(),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Px(30.),
                height: Val::Px(30.),
                border: UiRect::all(Val::Px(2.)),
                border_radius: BorderRadius::all(Val::Px(5.)),
                ..default()
            },
            ImageNode::default(),
            super::hud::UiArt::crop(PIN_ICON, [0.0, 1.0, 0.0, 1.0]),
            BorderColor::all(super::hud::GOLD_TONE),
            BoxShadow::new(
                super::hud::GOLD_TONE,
                Val::ZERO,
                Val::ZERO,
                Val::Px(2.),
                Val::Px(12.),
            ),
            Visibility::Hidden,
        ))
        .id();
    commands.entity(chest).insert(BossChest {
        boss,
        lord,
        marker,
        pin,
    });
}

pub(super) fn glow(time: Res<Time>, mut lights: Query<(&Beacon, &mut Transform)>) {
    for (p, mut tf) in &mut lights {
        tf.translation = p.0 + Vec3::Y * (time.elapsed_secs() * 3.2).sin() * 0.32;
    }
}

fn heal(run: &mut Run) -> f32 {
    let before = run.hp;
    let cap = run.stats().max_hp;
    run.hp = (before + cap * 0.5).min(cap);
    run.hp - before
}

/// Tiered gold cost for opening world equipment caches: 30, 55, 80, 105...
pub(super) fn world_chest_cost(opened: u32) -> u64 {
    30 + u64::from(opened) * 25
}

/// Scatter 20 ornate world chests across the arena when a real run starts (1:1 Azeroth Survivors).
pub(super) fn spawn_world_chests(
    mut commands: Commands,
    mut run: ResMut<Run>,
    mut rng: ResMut<Rng>,
    selection: Res<Selection>,
    world: super::zones::ground::Ground,
) {
    if run.training || run.world_chests_spawned || run.dead_t.is_some() {
        return;
    }
    run.world_chests_spawned = true;
    let map = selection.stage_def();
    let center = hero::arena(map);
    let max_r = (map.leash * 0.88).max(16.);
    let min_r = 9.0f32.min(max_r * 0.4);
    let mut placed: Vec<Vec3> = Vec::new();
    for _ in 0..WORLD_CHEST_COUNT * 12 {
        if placed.len() >= WORLD_CHEST_COUNT as usize {
            break;
        }
        let angle = rng.range(0., std::f32::consts::TAU);
        let dist = min_r + (max_r - min_r) * rng.f32().sqrt();
        let mut p = center + Vec3::new(angle.cos() * dist, 0., angle.sin() * dist);
        if placed.iter().any(|o| hero::reach(*o, p) < 6.5) {
            continue;
        }
        let Some(h) = world.terrain_height_under(p) else {
            continue;
        };
        p.y = h;
        let marker = units::spawn_object(&mut commands, run.guid(), LIGHT, 1.35, p + Vec3::Y * 2.1);
        commands.entity(marker).insert(Beacon(p + Vec3::Y * 2.1));
        let chest = units::spawn_object(&mut commands, run.guid(), DISPLAY, 1.05, p);
        commands.entity(chest).insert(WorldChest { marker });
        placed.push(p);
    }
    run.world_chests_left = placed.len() as u32;
}

pub(super) fn open_nearby(
    mut commands: Commands,
    mut run: ResMut<Run>,
    settings: Res<SurvivorsSettings>,
    rig: Res<hero::CamRig>,
    aim: Res<hero::AimPoint>,
    selection: Res<Selection>,
    hero: Query<(Entity, &Transform), With<Hero>>,
    chests: Query<(Entity, &Transform, &BossChest)>,
    world_chests: Query<(Entity, &Transform, &WorldChest), Without<BossChest>>,
    pins: Query<&Interaction, With<ChestPin>>,
    mut fx: Fx,
    mut opened: MessageWriter<BossChestOpened>,
) {
    let Ok((player, tf)) = hero.single() else {
        return;
    };
    if run.dead_t.is_some() || run.hp <= 0.0 || run.opening_chest() {
        return;
    }
    let clicked = settings.click_to_open_chest;
    // World chests grant in-run gear/relic upgrades and strictly require run gold.
    if !run.awaiting_move && run.finale.is_none() {
        for (entity, t, wc) in &world_chests {
            let range = hero::reach(tf.translation, t.translation);
            if range > WORLD_OPEN_RANGE {
                continue;
            }
            if clicked
                && !(rig.click && aim.0.is_some_and(|p| hero::reach(p, t.translation) <= 2.4))
            {
                continue;
            }
            let cost = world_chest_cost(run.world_chests_opened);
            if run.run_gold < cost {
                if run.elapsed >= run.cache_notice_at {
                    let have = run.run_gold;
                    run.announce(Notice::CacheNeedsGold(cost), 1.8);
                    run.push_chat_line(
                        format!("该宝箱需要 {cost} 金币（当前 {have} 金币）。"),
                        Color::srgb(1.0, 0.45, 0.35),
                    );
                    run.cache_notice_at = run.elapsed + 1.8;
                }
                break;
            }
            run.run_gold -= cost;
            run.world_chests_opened += 1;
            commands.entity(entity).despawn();
            commands.entity(wc.marker).despawn();
            run.world_chests_left = run.world_chests_left.saturating_sub(1);
            run.pending_relic_chests += 1;
            run.sounds.chest = true;
            fx.impact(player, 774);
            run.push_chat_line(
                format!("花费 {cost} 金币开启战场宝箱，请选择一件装备强化！"),
                Color::srgb(1.0, 0.85, 0.28),
            );
            break;
        }
    }
    let mut targets: Vec<_> = chests
        .iter()
        .filter_map(|(e, t, c)| {
            let range = hero::reach(tf.translation, t.translation);
            if c.lord {
                // A deliberate click on the chest or its beacon also works
                // with the optional manual chest preference turned on.
                let aimed = rig.click
                    && (pins.get(c.pin).is_ok_and(|i| *i != Interaction::None)
                        || aim.0.is_some_and(|p| hero::reach(p, t.translation) <= 2.1));
                return ((range <= LORD_RANGE && !clicked) || aimed).then_some((
                    -2.,
                    e,
                    t.translation,
                    c,
                ));
            }
            if run.finale.is_some() || range > OPEN_RANGE || (clicked && !rig.click) {
                return None;
            }
            let d = if clicked && pins.get(c.pin).is_ok_and(|i| *i != Interaction::None) {
                -1.0
            } else if clicked {
                hero::reach(aim.0?, t.translation)
            } else {
                0.0
            };
            (d <= 1.6).then_some((d, e, t.translation, c))
        })
        .collect();
    if clicked {
        targets.sort_by(|a, b| a.0.total_cmp(&b.0));
        targets.truncate(1);
    }
    for (_, entity, pos, chest) in targets {
        if chest.lord {
            ritual::start(&mut run);
            break;
        }
        commands.entity(entity).despawn();
        commands.entity(chest.marker).despawn();
        commands.entity(chest.pin).despawn();
        let gained = heal(&mut run);
        if gained > 0.0 {
            fx.number(player, gained, false, units::COLOR_HEAL);
        }
        fx.impact(player, 774);
        // An instant melee pickup must not leave a "come collect it" prompt.
        run.banners.retain(|(n, _)| *n != Notice::Slain(chest.boss));
        run.banners.push_front((Notice::Opened(chest.boss), 2.0));
        run.sounds.chest = true;
        run.pending_chests += 1;
        on_boss_chest_opened(&mut opened, chest.boss, selection.map, pos);
    }
}

/// Simultaneous levels are always dealt first unless the player explicitly banks them.
pub(super) fn present_rewards(
    mut run: ResMut<Run>,
    settings: Res<SurvivorsSettings>,
    keys: Res<ButtonInput<KeyCode>>,
    mut next: ResMut<NextState<Phase>>,
) {
    if run.dead_t.is_some() || run.hp <= 0.0 || run.finale.is_some() || run.won {
        return;
    }
    let manual = keys.just_pressed(settings::key(settings.key_banked_levelup));
    if manual || run.training {
        run.auto_level_at = 0.;
    }
    run.hold_levels =
        !run.training && !manual && (settings.bank_level_ups || run.elapsed < run.auto_level_at);
    if !run.training && !manual && !run.hold_levels && run.pending_levels > 0 && run.picks < 19 {
        run.auto_level_at = run.elapsed + 15.;
    }
    if run.hunt.pending > 0
        || run.pending_chests > 0
        || run.pending_relic_chests > 0
        || (run.pending_levels > 0 && !run.hold_levels)
    {
        next.set(Phase::LevelUp);
    }
}

pub(super) fn rarity(choice: Choice, run: &Run) -> Rarity {
    match choice {
        Choice::Blessing(_) => Rarity::Legendary,
        Choice::NewAbility(def) if cards::spell_tier(def, run) == Rarity::Epic => Rarity::Legendary,
        _ => Rarity::Epic,
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Blessing {
    Lord,
    Might,
    Fortitude,
}

pub(super) fn bless(run: &mut Run, gift: Blessing) {
    let (damage, health) = match gift {
        Blessing::Lord => (0.10, 0.15),
        Blessing::Might => (0.20, 0.0),
        Blessing::Fortitude => (0.0, 0.30),
    };
    run.blessing_damage += damage;
    run.blessing_health += health;
    run.hp = run.stats().max_hp;
}

#[allow(dead_code)]
fn take(pool: &mut Vec<Choice>, rng: &mut Rng) -> Option<Choice> {
    if pool.is_empty() {
        return None;
    }
    Some(pool.swap_remove(rng.index(pool.len())))
}

/// First sample different categories, then fill from any remaining legal upgrades.
#[allow(dead_code)]
pub(super) fn rewards(run: &Run, rng: &mut Rng) -> Vec<Choice> {
    let mut spells = Vec::new();
    let mut learn = Vec::new();
    let mut talents = Vec::new();
    for (i, o) in run.abilities.iter().enumerate() {
        if o.level < u8::MAX {
            spells.push(Choice::Upgrade(i, o.level.saturating_add(1)));
        }
    }
    if run.abilities.len() < data::MAX_ABILITIES {
        for key in run.pool() {
            let def = data::ability(key);
            if !run.abilities.iter().any(|o| o.def.key == *key)
                && matches!(cards::spell_tier(def, run), Rarity::Rare | Rarity::Epic)
            {
                learn.push(Choice::NewAbility(def));
            }
        }
    }
    for (i, (_, level)) in run.passives.iter().enumerate() {
        if *level < u8::MAX {
            talents.push(Choice::UpPassive(i, level.saturating_add(1)));
        }
    }
    let mut out = Vec::with_capacity(3);
    for pool in [&mut spells, &mut learn, &mut talents] {
        pool.retain(|c| c.allowed(run));
        if let Some(choice) = take(pool, rng) {
            out.push(choice);
        }
    }
    if out.len() < 3 {
        spells.extend(learn);
        spells.extend(talents);
        spells.push(Choice::Blessing(Blessing::Lord));
        while out.len() < 3 {
            let Some(choice) = take(&mut spells, rng) else {
                break;
            };
            out.push(choice);
        }
    }
    // A fully mastered build still gets three distinct choices, without adding a seventh slot.
    for gift in [Blessing::Might, Blessing::Fortitude] {
        if out.len() < 3 {
            out.push(Choice::Blessing(gift));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::{
        hud::{self, Offer, OfferKind},
        Owned, RunEntity,
    };
    use super::*;

    fn build() -> Run {
        let mut run = Run::default();
        run.abilities.push(Owned {
            affixes: Default::default(),
            def: data::ability(run.class.start),
            level: 1,
            cd: 0.,
        });
        run
    }

    #[test]
    fn automatic_early_drafts_are_spaced_but_manual_and_chest_rewards_are_immediate() {
        let mut run = build();
        for _ in 0..4 {
            run.level_up();
        }
        let mut app = App::new();
        app.insert_resource(run)
            .init_resource::<SurvivorsSettings>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<NextState<Phase>>()
            .add_systems(Update, present_rewards);
        app.update();
        let mut rng = Rng(21);
        let mut offer = Offer::default();
        {
            let mut r = app.world_mut().resource_mut::<Run>();
            offer.roll(&mut r, &mut rng);
            let mut next = NextState::default();
            hud::pick(0, &mut r, &mut offer, &mut rng, &mut next);
            assert!(matches!(next, NextState::Pending(Phase::Playing)));
            assert_eq!((offer.len(), r.pending_levels), (0, 3));
            r.pending_chests = 1;
            r.elapsed = 14.99;
        }
        app.update();
        {
            let mut r = app.world_mut().resource_mut::<Run>();
            offer.roll(&mut r, &mut rng);
            assert_eq!(offer.kind, OfferKind::BossChest);
            r.pending_chests = 0;
            r.elapsed = 15.;
        }
        app.update();
        let mut r = app.world_mut().resource_mut::<Run>();
        offer.roll(&mut r, &mut rng);
        assert_eq!(offer.kind, OfferKind::LevelUp);
        hud::pick(0, &mut r, &mut offer, &mut rng, &mut NextState::default());
        assert!(r.hold_levels);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyL);
        app.update();
        let mut r = app.world_mut().resource_mut::<Run>();
        assert!(!r.hold_levels);
        offer.roll(&mut r, &mut rng);
        hud::pick(0, &mut r, &mut offer, &mut rng, &mut NextState::default());
        assert_eq!((r.pending_levels, offer.len()), (1, 3));
    }

    #[test]
    fn simultaneous_xp_and_boss_picks_never_spend_chests() {
        let mut run = build();
        run.level = 3;
        run.pending_chests = 2;
        for _ in 0..3 {
            run.level_up();
        }
        assert_eq!(run.level, 6);
        assert_eq!(run.banners.len(), 1);
        let mut offer = Offer::default();
        let mut next = NextState::default();
        let mut rng = Rng(1);
        offer.roll(&mut run, &mut rng);
        for i in 0..5 {
            assert_eq!(
                offer.kind,
                if i < 3 {
                    OfferKind::LevelUp
                } else {
                    OfferKind::BossChest
                }
            );
            assert_eq!(offer.len(), 3);
            hud::pick(0, &mut run, &mut offer, &mut rng, &mut next);
        }
        assert_eq!(
            (run.pending_levels, run.pending_chests, offer.len()),
            (0, 0, 0)
        );
        assert!(matches!(next, NextState::Pending(Phase::Playing)));
    }

    #[test]
    fn banked_levels_survive_a_chest_and_ranks_cap() {
        let mut run = build();
        run.abilities[0].level = 7;
        run.passives.push((&data::PASSIVES[0], 4));
        run.level_up();
        run.hold_levels = true;
        run.pending_chests = 1;
        let mut offer = Offer::default();
        let mut rng = Rng(7);
        offer.roll(&mut run, &mut rng);
        assert_eq!(offer.kind, OfferKind::BossChest);
        assert!(offer.choices().iter().all(|c| matches!(c, Choice::Relic(_))));
        hud::pick(0, &mut run, &mut offer, &mut rng, &mut NextState::default());
        assert_eq!(run.abilities[0].level, 7);
        assert_eq!((run.pending_levels, run.pending_chests), (1, 0));
        run.hold_levels = false;
        offer.roll(&mut run, &mut rng);
        assert_eq!(offer.kind, OfferKind::LevelUp);
        assert!(offer
            .choices()
            .iter()
            .all(|c| matches!(c, Choice::NewAbility(_) | Choice::Upgrade(_, _))));
    }

    #[test]
    fn mastery_still_gives_three_valid_rewards_and_healing_caps() {
        let mut run = build();
        run.abilities = run
            .class
            .pool
            .iter()
            .take(data::MAX_ABILITIES)
            .map(|key| Owned {
                affixes: Default::default(),
                def: data::ability(key),
                level: 8,
                cd: 0.,
            })
            .collect();
        run.passives = data::PASSIVES
            .iter()
            .take(data::MAX_PASSIVES)
            .map(|p| (p, 5))
            .collect();
        // Abilities and passives are uncapped beyond rank 8/5; at u8::MAX chest falls back to Lord blessing.
        let uncapped = rewards(&run, &mut Rng(5));
        assert_eq!(uncapped.len(), 3);
        assert!(matches!(uncapped[0], Choice::Upgrade(_, _) | Choice::UpPassive(_, _)));
        for o in &mut run.abilities {
            o.level = u8::MAX;
        }
        for (_, lvl) in &mut run.passives {
            *lvl = u8::MAX;
        }
        let choices = rewards(&run, &mut Rng(5));
        assert_eq!(choices.len(), 3);
        assert!(matches!(choices[0], Choice::Blessing(Blessing::Lord)));
        let base = run.stats();
        run.hp = 1.0;
        assert_eq!(heal(&mut run), base.max_hp * 0.5);
        assert!(heal(&mut run) < base.max_hp * 0.5);
        bless(&mut run, Blessing::Lord);
        assert_eq!(run.stats().might, base.might * 1.10);
        assert_eq!(run.hp, base.max_hp * 1.15);
    }

    #[test]
    fn chest_and_light_are_run_entities_but_never_gems() {
        let mut world = World::new();
        spawn(&mut world.commands(), &mut Run::default(), Vec3::X, "boss");
        world.flush();
        assert_eq!(world.query::<&RunEntity>().iter(&world).count(), 3);
        assert_eq!(
            world
                .query::<&super::super::enemies::Gem>()
                .iter(&world)
                .count(),
            0
        );
        assert_eq!(
            world
                .query_filtered::<&Transform, With<BossChest>>()
                .single(&world)
                .unwrap()
                .translation,
            Vec3::X
        );
    }

    #[test]
    fn manual_pickup_needs_both_reach_and_a_click_and_only_fires_once() {
        use crate::creature_anim::{CastEvent, PlaySeq, SpellGoTargets, SwingMessage};
        let mut app = App::new();
        let mut run = build();
        run.hp = 20.;
        let max = run.stats().max_hp;
        let at = Vec3::X * OPEN_RANGE;
        let mut prefs = SurvivorsSettings::default();
        prefs.click_to_open_chest = true;
        app.insert_resource(prefs)
            .init_resource::<Selection>()
            .init_resource::<hero::CamRig>()
            .insert_resource(hero::AimPoint(Some(at)))
            .init_resource::<PlaySeq>()
            .add_message::<CastEvent>()
            .add_message::<SpellGoTargets>()
            .add_message::<SwingMessage>()
            .add_message::<crate::survivors::combat_text::Number>()
            .add_message::<BossChestOpened>()
            .add_systems(Update, open_nearby);
        let player = app
            .world_mut()
            .spawn((Hero { vy: 0., air: 0. }, Transform::from_xyz(-0.1, 0., 0.)))
            .id();
        run.announce(Notice::Slain("test"), 2.5);
        spawn(&mut app.world_mut().commands(), &mut run, at, "test");
        app.insert_resource(run);
        app.world_mut().resource_mut::<hero::CamRig>().click = true;
        app.update();
        assert_eq!(app.world().resource::<Run>().pending_chests, 0);
        app.world_mut()
            .get_mut::<Transform>(player)
            .unwrap()
            .translation = Vec3::ZERO;
        app.world_mut().resource_mut::<hero::CamRig>().click = false;
        app.update();
        assert_eq!(app.world().resource::<Run>().pending_chests, 0);
        app.world_mut().resource_mut::<hero::CamRig>().click = true;
        app.update();
        assert_eq!(app.world().resource::<Messages<BossChestOpened>>().len(), 1);
        app.update();
        let r = app.world().resource::<Run>();
        assert_eq!((r.pending_chests, r.hp), (1, 20. + max * 0.5));
        assert_eq!(r.banners.len(), 1);
        assert_eq!(r.banners[0].0, Notice::Opened("test"));
        assert_eq!(
            app.world_mut()
                .query::<&RunEntity>()
                .iter(app.world())
                .count(),
            0
        );
    }

    #[test]
    fn chest_assets_resolve_in_the_local_chain() {
        let data = benilla_formats::wow_data_or_skip!();
        let mut chain = benilla_formats::open_chain(&data).unwrap();
        let models = benilla_formats::load_gameobject_catalog(&mut chain).unwrap();
        assert!(models
            .model_path(DISPLAY)
            .unwrap()
            .ends_with("TreasureChest01.mdx"));
        for id in [DISPLAY, LIGHT, GOLD_BEAM] {
            let path = models.model_path(id).unwrap().replace(".mdx", ".m2");
            assert!(chain.read(&path).unwrap().starts_with(b"MD20"));
        }
        let path = models.model_path(DISPLAY).unwrap().replace(".mdx", ".m2");
        let clips = benilla_formats::parse_m2_animations(&chain.read(&path).unwrap());
        for (anim, ms) in [(0x94, 666), (0x95, 100)] {
            let clip = clips.iter().find(|c| c.anim_id == anim).unwrap();
            assert_eq!(clip.end_ms - clip.start_ms, ms);
        }
        assert!(chain.read(&format!("{PIN_ICON}.blp")).is_ok());
        let spells = benilla_formats::load_spell_catalog(&mut chain).unwrap();
        use crate::survivors::{hud::describe_card, i18n::Locale};
        for gift in [Blessing::Lord, Blessing::Might, Blessing::Fortitude] {
            let card = describe_card(
                Choice::Blessing(gift),
                Default::default(),
                &Run::default(),
                None,
                Locale::En,
            );
            let icon = spells.get(card.spell).unwrap().icon.as_ref().unwrap();
            assert!(icon.starts_with(r"Interface\Icons\INV_"));
            benilla_formats::blp_to_rgba(&chain.read(&format!("{icon}.blp")).unwrap()).unwrap();
        }
    }

    #[test]
    fn world_chests_require_tiered_gold_and_keep_skills_separate_from_gear() {
        use crate::creature_anim::{CastEvent, PlaySeq, SpellGoTargets, SwingMessage};
        assert_eq!(world_chest_cost(0), 30);
        assert_eq!(world_chest_cost(1), 55);
        assert_eq!(world_chest_cost(2), 80);

        let mut app = App::new();
        let mut run = build();
        run.awaiting_move = false;
        run.run_gold = 29;
        run.world_chests_left = 1;
        app.insert_resource(run)
            .init_resource::<SurvivorsSettings>()
            .init_resource::<hero::CamRig>()
            .init_resource::<hero::AimPoint>()
            .init_resource::<Selection>()
            .init_resource::<PlaySeq>()
            .add_message::<BossChestOpened>()
            .add_message::<crate::survivors::combat_text::Number>()
            .add_message::<CastEvent>()
            .add_message::<SpellGoTargets>()
            .add_message::<SwingMessage>()
            .add_systems(Update, open_nearby);
        app.world_mut()
            .spawn((Hero { vy: 0., air: 0. }, Transform::default()));
        let marker = app.world_mut().spawn(Transform::default()).id();
        let wc = app
            .world_mut()
            .spawn((WorldChest { marker }, Transform::from_xyz(1.0, 0.0, 0.0)))
            .id();

        // Not enough gold: chest stays untouched and no gear offer is queued.
        app.update();
        assert!(app.world().get_entity(wc).is_ok());
        assert_eq!(app.world().resource::<Run>().pending_relic_chests, 0);
        assert_eq!(app.world().resource::<Run>().world_chests_opened, 0);
        assert_eq!(app.world().resource::<Run>().run_gold, 29);

        // Once gold reaches 30: deducts 30 gold, increments opened counter, queues pure gear offer.
        app.world_mut().resource_mut::<Run>().run_gold = 35;
        app.update();
        assert!(app.world().get_entity(wc).is_err());
        assert_eq!(app.world().resource::<Run>().run_gold, 5);
        assert_eq!(app.world().resource::<Run>().world_chests_opened, 1);
        assert_eq!(app.world().resource::<Run>().pending_relic_chests, 1);

        // Verify strict separation across LevelUp (pure skills) vs WorldChest/BossChest/SilverRare (pure gear).
        let mut r = build();
        let mut rng = Rng(42);
        let mut offer = Offer::default();

        r.pending_levels = 1;
        offer.roll(&mut r, &mut rng);
        assert_eq!(offer.kind, OfferKind::LevelUp);
        assert!(!offer.choices().is_empty());
        assert!(offer
            .choices()
            .iter()
            .all(|c| matches!(c, Choice::NewAbility(_) | Choice::Upgrade(_, _))));

        r.pending_levels = 0;
        r.pending_relic_chests = 1;
        offer.roll(&mut r, &mut rng);
        assert_eq!(offer.kind, OfferKind::WorldChest);
        assert_eq!(offer.choices().len(), 3);
        assert!(offer.choices().iter().all(|c| matches!(c, Choice::Relic(_))));

        r.pending_relic_chests = 0;
        r.pending_chests = 1;
        offer.roll(&mut r, &mut rng);
        assert_eq!(offer.kind, OfferKind::BossChest);
        assert_eq!(offer.choices().len(), 3);
        assert!(offer.choices().iter().all(|c| matches!(c, Choice::Relic(_))));

        r.pending_chests = 0;
        r.hunt.pending = 1;
        offer.roll(&mut r, &mut rng);
        assert_eq!(offer.kind, OfferKind::SilverRare);
        assert_eq!(offer.choices().len(), 1);
        assert!(matches!(offer.choices()[0], Choice::Relic(_)));
    }
}
