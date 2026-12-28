//! Optional field encounters. Everything follows virtual run time, including
//! the escape deadline. Magnets attract coins, healing and relics, never chests or shrines.
use super::{
    data::EnemyDef,
    enemies::{self, Enemy, Gem, Rank},
    hero::{self, Hero},
    hud,
    panel::*,
    settings::SurvivorsSettings,
    units,
    zones::ground::Ground,
    Phase, Rng, Run, Selection,
};
use bevy::{prelude::*, ui::FocusPolicy};
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct State {
    pub next: f32,
    pub rage_until: f32,
    pub speed_until: f32,
    pub escape: f32,
    pub count: u32,
    #[serde(skip)]
    pub shake: (f32, f32),
}
impl State {
    pub fn buff(&self, s: &mut super::Stats, now: f32) {
        if self.rage_until > now {
            s.might *= 1.5;
            s.crit += 0.20;
        }
        if self.speed_until > now {
            s.combat.cooldown_cut = 1. - (1. - s.combat.cooldown_cut) * 0.65;
        }
    }
    pub fn impact(&mut self, now: f32, heavy: bool) {
        let strength = if heavy { 0.095 } else { 0.042 };
        if now >= self.shake.0 + 0.28 || strength > self.shake.1 || self.shake.1 == 0. {
            self.shake = (now, strength);
        }
    }
}

#[derive(Component, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Pickup {
    Magnet,
    Rage,
    Haste,
}
impl Pickup {
    pub fn display(self) -> u32 {
        match self {
            Self::Magnet => 5991,
            Self::Rage => 5995,
            Self::Haste => 5931,
        }
    }
    pub fn spawn(self, cmd: &mut Commands, r: &mut Run, p: Vec3) {
        let e = units::spawn_object(cmd, r.guid(), self.display(), 1.55, p + Vec3::Y * 0.32);
        cmd.entity(e).insert(self);
    }
}
pub(super) static THIEF: EnemyDef = EnemyDef {
    name: "Treasure Goblin",
    display: 8009,
    scale: 1.7,
    level: 48,
    hp: 185.,
    speed: 4.7,
    damage: 0.,
    xp: 50,
    big: false,
};

#[allow(clippy::too_many_arguments)]
pub(super) fn run(
    mut cmd: Commands,
    mut r: ResMut<Run>,
    mut rng: ResMut<Rng>,
    sel: Res<Selection>,
    world: Ground,
    hero: Query<&Transform, With<Hero>>,
    spots: Query<(Entity, &Transform, &Pickup)>,
    mut loot: Query<&mut Gem>,
    enemies: Query<(Entity, &Enemy)>,
) {
    if r.training || r.dead_t.is_some() {
        return;
    }
    let Ok(h) = hero.single() else {
        return;
    };
    let now = r.elapsed;
    if r.events.next <= 0. {
        r.events.next = now + rng.range(90., 120.);
    }
    if now >= r.events.next {
        r.events.next = now + rng.range(90., 120.);
        let p = enemies::around(
            &world,
            sel.map_def(),
            h.translation,
            rng.range(0., std::f32::consts::TAU),
            rng.range(22., 32.),
        );
        // Cycle without replacement; randomize the initial encounter.
        if r.events.count == 0 {
            r.events.count = 1 + rng.index(4) as u32;
        }
        match r.events.count % 4 {
            0 => Pickup::Magnet.spawn(&mut cmd, &mut r, p),
            1 => Pickup::Rage.spawn(&mut cmd, &mut r, p),
            2 => Pickup::Haste.spawn(&mut cmd, &mut r, p),
            _ => {
                r.events.escape = now + 25.;
                enemies::spawn_enemy(&mut cmd, &mut r, &THIEF, p, h.translation, Rank::Elite);
            }
        }
        r.events.count = r.events.count.wrapping_add(1);
    }
    if r.events.escape > 0. && now >= r.events.escape {
        for (id, e) in &enemies {
            if !e.dead && e.def.name == THIEF.name {
                cmd.entity(id).try_despawn();
            }
        }
        r.events.escape = 0.;
    }
    for (id, t, kind) in &spots {
        if hero::reach(t.translation, h.translation) > 2.4 {
            continue;
        }
        cmd.entity(id).try_despawn();
        match kind {
            Pickup::Magnet => {
                for mut g in &mut loot {
                    g.pulled = true;
                }
            }
            Pickup::Rage => r.events.rage_until = now + 15.,
            Pickup::Haste => r.events.speed_until = now + 15.,
        }
    }
}

#[derive(Component)]
pub(super) struct BuffBar;

pub(super) fn buffs(
    mut cmd: Commands,
    phase: Res<bevy::prelude::State<Phase>>,
    r: Res<Run>,
    prefs: Res<SurvivorsSettings>,
    root: Query<Entity, With<super::action_bar::Rack>>,
    bars: Query<Entity, With<BuffBar>>,
    font: Res<super::i18n::HudFont>,
    lang: Res<super::i18n::Locale>,
    mut prev: Local<[u16; 7]>,
) {
    let mut states = [
        (8599, r.events.rage_until - r.elapsed),
        (12042, r.events.speed_until - r.elapsed),
        (17, if r.shield > 0. { r.shield_t } else { 0. }),
        (642, r.immune_t),
        (20230, r.thorns_t),
        (774, r.heals.iter().map(|h| h.2).fold(r.heal_t, f32::max)),
        (
            871,
            r.immune_t
                .min((r.bonuses.defense.next_rescue - r.elapsed - 57.).max(0.)),
        ),
    ];
    if !prefs.show_auras || *phase.get() != Phase::Playing {
        states.fill((0, 0.));
    }
    let values = states.map(|(_, t)| t.ceil() as u16);
    if *prev == values && !lang.is_changed() {
        return;
    }
    let Ok(root) = root.single() else {
        return;
    };
    *prev = values;
    for e in &bars {
        cmd.entity(e).despawn();
    }
    let n = values.iter().filter(|s| **s > 0).count();
    if n == 0 {
        return;
    }
    let theme = Theme::new(*lang, &font);
    let width = n as f32 * 38.;
    cmd.entity(root).with_children(|ui| {
        ui.spawn((
            BuffBar,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(88),
                left: px(137.),
                margin: UiRect::left(px(-width * 0.5)),
                width: px(width),
                height: px(36),
                ..default()
            },
            FocusPolicy::Pass,
        ))
        .with_children(|bar| {
            for (i, ((spell, _), sec)) in states
                .into_iter()
                .zip(values)
                .filter(|(_, v)| *v > 0)
                .enumerate()
            {
                let x = 38. * i as f32;
                bar.spawn((
                    at(x, 0., 32., 32.),
                    ImageNode::default(),
                    hud::SpellIcon(spell),
                    FocusPolicy::Pass,
                ));
                bar.spawn((
                    at(x, 17., 32., 15.),
                    BackgroundColor(Color::srgba(0., 0., 0., 0.77)),
                    FocusPolicy::Pass,
                ));
                theme.center(
                    bar,
                    at(x, 17., 32., 15.),
                    format!("{sec}s"),
                    12.,
                    if sec <= 3 { GOLD } else { Color::WHITE },
                );
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::{
        abilities::{apply_hits, tests::battle, Hit},
        enemies::Loot,
        profile::AccountSave,
    };

    fn field(r: Run) -> App {
        let center = hero::arena(&crate::survivors::data::MAPS[r.arena_index()]);
        let mut app = battle(r);
        let w = app.world_mut();
        w.query_filtered::<&mut Transform, With<Hero>>()
            .single_mut(w)
            .unwrap()
            .translation = center;
        use enemies::GemKind::*;
        for (i, kind) in [Gold(4), Heal(30.), Relic(false)].into_iter().enumerate() {
            enemies::spawn_gem(
                &mut w.commands(),
                500 + i as u64,
                center + Vec3::X * 80.,
                kind,
            );
        }
        w.flush();
        app.add_systems(Update, (run, apply_hits, enemies::drop_loot).chain());
        app.update();
        app
    }

    #[test]
    fn four_encounters_cycle_once_and_rewards_follow_real_pickups_and_kills() {
        let mut app = field(Run::default());
        let mut seen = [false; 4];
        let mut last = 0.;
        for _ in 0..4 {
            let mut r = app.world_mut().resource_mut::<Run>();
            let now = r.events.next;
            assert!((90.0..=120.0).contains(&(now - last)));
            last = now;
            r.elapsed = now;
            app.update();
            let w = app.world_mut();
            let spot = w
                .query::<(&Transform, &Pickup)>()
                .single(w)
                .ok()
                .map(|(t, k)| (t.translation, *k));
            if let Some((p, kind)) = spot {
                seen[kind as usize] = true;
                let before = w.resource::<Run>().stats();
                w.query_filtered::<&mut Transform, With<Hero>>()
                    .single_mut(w)
                    .unwrap()
                    .translation = p;
                app.update();
                let w = app.world_mut();
                assert_eq!(w.query::<&Pickup>().iter(w).count(), 0);
                match kind {
                    Pickup::Magnet => {
                        let mut gems = w.query::<&Gem>();
                        assert!(gems.iter(w).count() >= 3 && gems.iter(w).all(|g| g.pulled));
                    }
                    Pickup::Rage | Pickup::Haste => {
                        let mut r = w.resource_mut::<Run>();
                        r.elapsed = now + 14.99;
                        let during = r.stats();
                        if kind == Pickup::Rage {
                            assert_eq!(during.might, before.might * 1.5);
                            assert_eq!(during.crit, before.crit + 0.2);
                        } else {
                            assert_eq!(
                                during.combat.cooldown_cut,
                                1. - (1. - before.combat.cooldown_cut) * 0.65
                            );
                        }
                        r.elapsed = now + 15.;
                        let after = r.stats();
                        assert_eq!(
                            (after.might, after.crit, after.combat.cooldown_cut),
                            (before.might, before.crit, before.combat.cooldown_cut)
                        );
                    }
                }
            } else {
                seen[3] = true;
                let (id, m) = w.query::<(Entity, &Enemy)>().single(w).unwrap();
                assert!(m.elite && m.def.name == THIEF.name);
                assert_eq!(w.resource::<Run>().events.escape, now + 25.);
                let before = w.resource::<AccountSave>().gold;
                w.write_message(Hit::direct(53, id, 1e7, false));
                app.update();
                let a = app.world().resource::<AccountSave>();
                assert_eq!(a.gold, before);
                assert_eq!(app.world().resource::<Run>().run_gold, 175);
                assert_eq!(a.codex_discovered.len(), 1);
                assert_eq!(app.world().resource::<Run>().events.escape, 0.);
            }
        }
        assert_eq!(seen, [true; 4]);
    }

    #[test]
    fn direct_xp_does_not_wait_for_a_pickup_or_a_boss_chest() {
        use crate::survivors::{data, zones};
        let mut app = battle(Run::default());
        app.add_systems(Update, enemies::drop_loot);
        let w = app.world_mut();
        let boss = data::roster(zones::map(0)).bosses.last().unwrap().name;
        for (name, xp, elite, boss) in [
            ("mob", 1, false, false),
            ("elite", 3, true, false),
            (boss, 10, false, true),
        ] {
            w.write_message(Loot {
                pos: Vec3::X * 45.,
                xp,
                elite,
                boss,
                name,
            });
        }
        app.update();
        let w = app.world_mut();
        let r = w.resource::<Run>();
        assert_eq!(r.xp, 14. * data::XP_RATE * r.stats().growth);
        assert_eq!((r.boss_kills, r.pending_levels), (1, 0));
        assert!(r.finale.is_some());
        assert!(w
            .query::<&Gem>()
            .iter(w)
            .any(|g| matches!(g.kind, enemies::GemKind::Gold(_))));
    }

    #[test]
    fn escaped_thief_gives_no_reward_and_training_never_spawns_it() {
        for training in [true, false] {
            let mut r = Run {
                training,
                elapsed: 1.,
                ..default()
            };
            r.events.count = 3;
            r.events.next = 1.;
            let mut app = field(r);
            let w = app.world_mut();
            let mut q = w.query::<&Enemy>();
            let before = w.resource::<AccountSave>().gold;
            assert_eq!(q.iter(w).count(), usize::from(!training));
            w.resource_mut::<Run>().elapsed = 26.;
            app.update();
            assert_eq!(q.iter(app.world()).count(), 0);
            let a = app.world().resource::<AccountSave>();
            assert_eq!(a.gold, before);
            assert!(a.codex_discovered.is_empty());
        }
    }
}
