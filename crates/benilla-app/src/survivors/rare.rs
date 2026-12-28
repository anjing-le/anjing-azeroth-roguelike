//! Silver dragon elites are additional encounters, never bosses. Each kill
//! credits gold immediately and queues one independent, unskippable upgrade.
use super::{
    data::{EnemyDef, MapDef},
    draft::Rarity,
    enemies::{self, Enemy, Rank},
    hero::{self, Hero},
    hud,
    i18n::Locale,
    minimap::RareStar,
    panel::at,
    zones::ground::Ground,
    Notice, Rng, Run,
};
use bevy::{prelude::*, ui::FocusPolicy};
use serde::{Deserialize, Serialize};

const GOLD: u64 = 250;
const SILVER: Color = Color::srgb(0.83, 0.93, 1.);
const fn beast(name: &'static str, display: u32, scale: f32, speed: f32) -> EnemyDef {
    EnemyDef {
        name,
        display,
        scale,
        level: 60,
        hp: 580.,
        damage: 21.,
        speed,
        xp: 28,
        big: true,
    }
}
pub(super) static RARES: [EnemyDef; 4] = [
    beast("Ivorymane", 1934, 1.48, 5.65),
    beast("Winterhide", 913, 1.58, 4.45),
    beast("Stormscale", 2703, 1.35, 5.95),
    beast("Moonfang", 720, 1.52, 5.65),
];
const ZH: [&str; 4] = ["雪鬃", "冬皮", "风暴之鳞", "月牙"];
pub(super) const ICONS: [u32; 4] = [16827, 6807, 24844, 17253];
pub(super) fn index(name: &str) -> Option<usize> {
    RARES.iter().position(|e| e.name == name)
}
pub(super) fn name(i: usize, l: Locale) -> &'static str {
    l.text(RARES[i].name, ZH[i])
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Hunt {
    schedule: Option<Vec<(f32, usize)>>,
    pub pending: u32,
}
impl Hunt {
    fn due(&mut self, now: f32, rng: &mut Rng) -> Option<usize> {
        // LIFO queue in reverse time order. Leave both windows clear of boss arrivals.
        let schedule = self.schedule.get_or_insert_with(|| {
            let mut waves = Vec::with_capacity(2);
            let first = rng.index(RARES.len());
            if rng.f32() < 0.55 {
                let second = (first + 1 + rng.index(RARES.len() - 1)) % RARES.len();
                waves.push((rng.range(370., 427.), second));
            }
            waves.push((rng.range(118., 184.), first));
            waves
        });
        if schedule.last().is_some_and(|(at, _)| now >= *at) {
            return schedule
                .pop()
                .map(|(_, id)| id)
                .filter(|&i| i < RARES.len());
        }
        None
    }
}

pub(super) fn encounter(
    cmd: &mut Commands,
    r: &mut Run,
    rng: &mut Rng,
    world: &Ground,
    map: &MapDef,
    h: Vec3,
) {
    if r.training || r.journey.floor > 0 || r.journey.cleared || r.clock() >= 600. {
        return;
    }
    let Some(i) = r.hunt.due(r.clock(), rng) else {
        return;
    };
    let p = enemies::around(
        world,
        map,
        h,
        rng.range(0., std::f32::consts::TAU),
        rng.range(24., 32.),
    );
    enemies::spawn_enemy(cmd, r, &RARES[i], p, h, Rank::Elite);
    r.banners.push_front((Notice::Rare(i), 3.));
}

pub(super) fn reward(r: &mut Run) {
    if r.training {
        return;
    }
    r.coins(GOLD);
    r.hunt.pending = r.hunt.pending.saturating_add(1);
}
pub(super) fn grade(r: &mut Run, rng: &mut Rng) -> Rarity {
    // This independent guarantee must not consume normal level-up pity.
    let luck = r.luck(false);
    let chance = (0.20 * (1. + luck.time + luck.danger + luck.bonus)).clamp(0.2, 0.6);
    let grade = if rng.f32() < chance {
        Rarity::Legendary
    } else {
        Rarity::Epic
    };
    r.sounds.roll(grade);
    grade
}
pub(super) fn subtitle(l: Locale) -> String {
    if l.zh() {
        format!("金币 +{GOLD}    ·    必得史诗或传说强化")
    } else {
        format!("+{GOLD} gold    ·    Guaranteed epic or legendary upgrade")
    }
}

#[derive(Component)]
pub(super) enum Cell {
    Root(usize),
    Hp(usize),
    Name(usize),
    Vitals(usize),
}
pub(super) fn spawn(root: &mut ChildSpawnerCommands, font: &Handle<Font>) {
    // The classic 256 x 128 target atlas carries its silver dragon around the
    // portrait on the right. All points here are in the original texture space.
    for (i, icon) in ICONS.into_iter().enumerate() {
        root.spawn((
            Cell::Root(i),
            Node {
                display: Display::None,
                ..at(0., 86., 216., 100.)
            },
            FocusPolicy::Pass,
        ))
        .with_children(|p| {
            p.spawn((
                at(2., 20., 124., 44.),
                BackgroundColor(Color::srgba(0.015, 0.022, 0.035, 0.92)),
                FocusPolicy::Pass,
            ));
            p.spawn((
                Node {
                    border_radius: BorderRadius::MAX,
                    ..at(130., 18., 53., 53.)
                },
                hud::SpellIcon(icon),
                ImageNode {
                    color: Color::NONE,
                    ..default()
                },
                FocusPolicy::Pass,
            ));
            p.spawn((
                Cell::Hp(i),
                at(3., 24., 120., 18.),
                BackgroundColor(Color::srgb(0.055, 0.30, 0.29)),
                FocusPolicy::Pass,
            ));
            p.spawn((
                at(0., 0., 216., 100.),
                ImageNode {
                    color: Color::NONE,
                    ..default()
                },
                hud::UiArt::crop(
                    r"Interface\TargetingFrame\UI-TargetingFrame-Rare",
                    [24. / 256., 240. / 256., 0., 100. / 128.],
                ),
                FocusPolicy::Pass,
            ));
            for (cell, top) in [(Cell::Name(i), 24.), (Cell::Vitals(i), 44.)] {
                p.spawn((
                    Node {
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..at(3., top, 118., 20.)
                    },
                    FocusPolicy::Pass,
                ))
                .with_children(|b| {
                    b.spawn((
                        cell,
                        hud::PhoneText(13., 16.),
                        hud::centered_bundle(font, "", 13., SILVER),
                        FocusPolicy::Pass,
                    ));
                });
            }
        });
    }
}
pub(super) fn refresh(
    l: Res<Locale>,
    player: Query<&Transform, With<Hero>>,
    foes: Query<(&Transform, &Enemy), With<RareStar>>,
    mut cells: Query<(&Cell, &mut Node, Option<&mut Text>, &mut UiTransform)>,
) {
    let Some(origin) = player.single().ok().map(|h| h.translation) else {
        return;
    };
    let mut rows = [None; RARES.len()];
    for (tf, en) in &foes {
        if en.dead {
            continue;
        }
        if let Some(i) = index(en.def.name) {
            rows[i] = Some((
                (en.hp / en.max_hp).clamp(0., 1.),
                hero::reach(origin, tf.translation).round() as u32,
            ));
        }
    }
    let n = rows.iter().flatten().count().max(2) as f32;
    for (cell, mut node, mut label, mut tf) in &mut cells {
        let i = match *cell {
            Cell::Root(i) | Cell::Hp(i) | Cell::Name(i) | Cell::Vitals(i) => i,
        };
        if matches!(cell, Cell::Root(_)) {
            let display = if rows[i].is_some() {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != display {
                node.display = display;
            }
            let pitch = 168. / n;
            let scale = (pitch - 3.) / 100.;
            tf.set_if_neq(UiTransform::from_scale(Vec2::splat(scale)));
            let pos =
                px(85. + rows[..i].iter().flatten().count() as f32 * pitch + (scale - 1.) * 50.);
            if node.top != pos {
                node.top = pos;
            }
            continue;
        }
        let Some((frac, dist)) = rows[i] else {
            continue;
        };
        let content = match cell {
            Cell::Hp(_) => {
                if node.width != px(120. * frac) {
                    node.width = px(120. * frac);
                }
                continue;
            }
            Cell::Name(_) => name(i, *l).to_owned(),
            Cell::Vitals(_) => format!("{:.0}%    {dist} {}", 100. * frac, l.text("yd", "码")),
            _ => continue,
        };
        if let Some(t) = label.as_mut() {
            if t.0 != content {
                t.0 = content;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::abilities::{apply_hits, tests::battle, Hit};
    use crate::survivors::profile::AccountSave;

    #[test]
    fn silver_star_kill_pays_once_and_offers_only_epic_or_legendary() {
        let mut app = battle(Run {
            elapsed: 184.,
            ..default()
        });
        app.add_systems(
            Update,
            (enemies::spawn_enemies, apply_hits, enemies::drop_loot).chain(),
        );
        app.update();
        let w = app.world_mut();
        let (id, rare) = w
            .query_filtered::<(Entity, &Enemy), With<RareStar>>()
            .single(w)
            .unwrap();
        assert!(rare.elite && !rare.boss && index(rare.def.name).is_some());
        let gold = w.resource::<AccountSave>().gold;
        // Two lethal hits on the same frame must not duplicate the reward.
        for _ in 0..2 {
            w.write_message(Hit::direct(53, id, 1e7, false));
        }
        app.update();
        let w = app.world_mut();
        assert_eq!(w.resource::<AccountSave>().gold, gold);
        let mut r = w.resource_mut::<Run>();
        assert_eq!((r.run_gold, r.hunt.pending, r.kills), (GOLD, 1, 1));
        let mut rng = Rng(911);
        let mut offer = hud::Offer::default();
        offer.roll(&mut r, &mut rng);
        assert_eq!(offer.kind, hud::OfferKind::SilverRare);
        assert!(matches!(offer.grade(0), Rarity::Epic | Rarity::Legendary));
    }

    #[test]
    fn rare_windows_are_disjoint_and_never_repeat_the_same_elite() {
        for seed in 1..128 {
            let mut rng = Rng(seed);
            let mut hunt = Hunt::default();
            assert_eq!(hunt.due(117., &mut rng), None);
            let first = hunt.due(184., &mut rng).expect("guaranteed first wave");
            assert_eq!(hunt.due(369., &mut rng), None);
            if let Some(second) = hunt.due(427., &mut rng) {
                assert_ne!(first, second);
            }
            assert_eq!(hunt.due(599., &mut rng), None);
        }
    }

    #[test]
    fn silver_card_does_not_consume_a_banked_level_a_chest_or_pity() {
        let mut r = Run {
            pending_levels: 2,
            hold_levels: true,
            pending_chests: 1,
            ..default()
        };
        r.bonuses.dry_cards = 4;
        let before = r.run_gold;
        let mut rng = Rng(483);
        reward(&mut r);
        assert_eq!(r.run_gold, before + GOLD);
        let mut offer = hud::Offer::default();
        offer.roll(&mut r, &mut rng);
        assert_eq!(offer.kind, hud::OfferKind::SilverRare);
        assert_eq!(offer.len(), 1);
        assert!(offer.grade(0) >= Rarity::Epic);
        assert_eq!(r.bonuses.dry_cards, 4);
        hud::finish_offer(&mut r, &mut offer, &mut rng, &mut NextState::default());
        assert_eq!(offer.kind, hud::OfferKind::BossChest);
        assert_eq!(
            (r.pending_levels, r.pending_chests, r.hunt.pending),
            (2, 1, 0)
        );
    }
}
