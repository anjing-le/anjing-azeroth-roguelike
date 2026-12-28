//! A reversible sandbox. The normal player rig, actual cast pipeline, talent
//! modifiers and damage accounting run against stationary, non-looting targets.
use super::{
    abilities::{GroundArea, PendingHits, Totem},
    apparitions::Flight,
    data::{self, EnemyDef},
    draft::Rarity,
    enemies::{self, Enemy, Rank},
    gear::{self, Relic},
    hero, hud,
    i18n::{HudFont, Locale},
    panel::*,
    talents::Ally,
    zones::ground::Ground,
    Owned, Phase, Run, RunBonuses, Selection,
};
use crate::glue::GlueClicks;
use bevy::{prelude::*, ui::FocusPolicy};
use std::collections::HashSet;

pub(super) static LORD: EnemyDef = EnemyDef {
    name: "Boss Target",
    display: 16074,
    scale: 1.55,
    level: 63,
    hp: 100_000_000.,
    speed: 0.,
    damage: 0.,
    xp: 0,
    big: true,
};
pub(super) static GROUP: EnemyDef = EnemyDef {
    name: "Training Target",
    display: 3019,
    scale: 1.,
    level: 60,
    hp: 100_000_000.,
    speed: 0.,
    damage: 0.,
    xp: 0,
    big: false,
};

#[derive(Resource, Default)]
pub(super) struct Session {
    initial: Option<RunBonuses>,
    group: usize,
    rebuild: bool,
    keys: Vec<&'static str>,
    items: HashSet<Relic>,
    quality: Rarity,
    applied: HashSet<Relic>,
    page: usize,
}

#[derive(Component, Clone, Copy)]
enum Action {
    Level(u8),
    Edit,
    Swap,
    Reset,
    Home,
    Skill(&'static str),
    Item(Relic),
    Grade(Rarity),
    Accept,
    Cancel,
    Clear,
    Page(usize),
}
#[derive(Component)]
struct Console;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Session>()
        .add_systems(
            Update,
            (
                click.after(hud::keys),
                paint.after(click).before(hud::fill_icons),
            )
                .run_if(in_state(Phase::Playing)),
        )
        .add_systems(OnEnter(Phase::Menu), cleanup);
}
fn cleanup(mut cmd: Commands, old: Query<Entity, With<Console>>, mut session: ResMut<Session>) {
    for e in &old {
        cmd.entity(e).despawn();
    }
    *session = default();
}
pub(super) fn place(
    mut cmd: Commands,
    mut r: ResMut<Run>,
    mut draft: ResMut<Session>,
    sel: Res<Selection>,
    world: Ground,
    old: Query<Entity, With<Enemy>>,
) {
    if !r.training {
        return;
    }
    if draft.initial.is_none() {
        r.bonuses.rerolls = 99;
        draft.initial = Some(r.bonuses.clone());
        draft.rebuild = true;
    }
    if !draft.rebuild {
        return;
    }
    draft.rebuild = false;
    for e in &old {
        cmd.entity(e).try_despawn();
    }
    let start = hero::arena(sel.map_def());
    for i in 0..7 {
        let boss = i == 0;
        if (draft.group == 1 && !boss) || (draft.group == 2 && boss) {
            continue;
        }
        let dx = if draft.group == 0 {
            if boss {
                -5.
            } else {
                4.
            }
        } else {
            0.
        };
        let offset = if boss {
            Vec3::new(dx, 0., -6.)
        } else {
            Vec3::new(
                dx + ((i - 1) % 3) as f32 * 1.9 - 1.9,
                0.,
                -5. - ((i - 1) / 3) as f32 * 2.,
            )
        };
        enemies::spawn_enemy(
            &mut cmd,
            &mut r,
            if boss { &LORD } else { &GROUP },
            enemies::ground(&world, start + offset, start.y),
            start,
            Rank::Practice(boss),
        );
    }
}

fn reset_meter(r: &mut Run) {
    r.by_spell.clear();
    r.damage_done = 0.;
    r.meter_began = r.elapsed;
}

fn configure(r: &mut Run, d: &mut Session) -> bool {
    let Some(start) = d.initial.as_ref() else {
        return false;
    };
    if d.keys.len() != 6 || d.keys.iter().any(|key| !r.class.pool.contains(key)) {
        return false;
    }
    r.bonuses = start.clone();
    r.abilities.clear();
    r.passives.clear();
    r.shadow = default();
    r.projections.clear();
    r.retaliations.clear();
    r.shield_t = 0.;
    r.shield = 0.;
    r.heal_t = 0.;
    r.heals.clear();
    r.thorns_t = 0.;
    r.immune_t = 0.;
    r.training_quality = d.quality;
    for &key in &d.keys {
        let o = Owned {
            affixes: Default::default(),
            def: data::ability(key),
            level: data::MAX_ABILITY_LEVEL,
            cd: 0.25,
        };
        r.bonuses
            .enhancements
            .insert(key.to_owned(), o.damage_mult() * (d.quality.factor() - 1.));
        r.abilities.push(o);
    }
    d.items
        .retain(|item| item.skill().is_none_or(|skill| d.keys.contains(&skill.key)));
    for item in &d.items {
        item.apply(r);
    }
    d.applied = d.items.clone();
    r.hp = r.stats().max_hp;
    r.version += 1;
    reset_meter(r);
    d.rebuild = true;
    true
}

type OldEffects = Or<(With<GroundArea>, With<Totem>, With<Ally>, With<Flight>)>;
#[allow(clippy::too_many_arguments)]
fn click(
    mut cmd: Commands,
    mut r: ResMut<Run>,
    mut d: ResMut<Session>,
    clicks: Res<GlueClicks>,
    actions: Query<(Entity, &Action)>,
    mut next: ResMut<NextState<Phase>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut clock: ResMut<Time<Virtual>>,
    effects: Query<Entity, OldEffects>,
    mut hits: ResMut<PendingHits>,
) {
    if !r.training {
        return;
    }
    let action = if r.training_panel && keys.just_pressed(KeyCode::Escape) {
        Action::Cancel
    } else if let Some((_, action)) = actions.iter().find(|(e, _)| clicks.hit(*e)) {
        *action
    } else {
        return;
    };
    match action {
        Action::Home => next.set(Phase::Menu),
        Action::Reset => reset_meter(&mut r),
        Action::Swap => {
            d.group = (d.group + 1) % 3;
            d.rebuild = true;
            reset_meter(&mut r);
            hits.0.clear();
        }
        Action::Level(n) => {
            for _ in 0..n {
                r.level_up();
            }
        }
        Action::Edit => {
            r.training_panel = true;
            clock.pause();
            d.quality = r.training_quality;
            d.keys = r.abilities.iter().map(|o| o.def.key).collect();
            d.items = d.applied.clone();
            d.page = 0;
        }
        Action::Page(p) => d.page = p,
        Action::Grade(q) => d.quality = q,
        Action::Skill(key) => {
            if let Some(idx) = d.keys.iter().position(|k| *k == key) {
                d.keys.remove(idx);
                d.items
                    .retain(|item| item.skill().is_none_or(|s| s.key != key));
            } else if d.keys.len() < 6 {
                d.keys.push(key);
            }
        }
        Action::Item(item) => {
            if !d.items.remove(&item) {
                d.items.insert(item);
            }
        }
        Action::Clear => {
            d.items.clear();
            d.keys.clear();
        }
        Action::Accept | Action::Cancel => {
            if matches!(action, Action::Accept) {
                if !configure(&mut r, &mut d) {
                    return;
                }
                hits.0.clear();
                for e in &effects {
                    cmd.entity(e).try_despawn();
                }
            }
            r.training_panel = false;
            clock.unpause();
            d.set_changed();
        }
    }
}

fn paint(
    mut cmd: Commands,
    r: Res<Run>,
    d: Res<Session>,
    old: Query<Entity, With<Console>>,
    roots: Query<Entity, With<hud::HudRoot>>,
    lang: Res<Locale>,
    fonts: Res<HudFont>,
    spells: Option<Res<crate::ui_action::Spells>>,
) {
    if !r.training || (!old.is_empty() && !d.is_changed() && !lang.is_changed()) {
        return;
    }
    let Ok(root) = roots.single() else {
        return;
    };
    for e in &old {
        cmd.entity(e).despawn();
    }
    let t = Theme::new(*lang, &fonts);
    if !r.training_panel {
        let targets = [
            t.t("All", "全部"),
            t.t("Boss", "单体"),
            t.t("Group", "群怪"),
        ][d.group];
        cmd.entity(root).with_children(|ui| {
            ui.spawn((
                Console,
                frame(at(12., 79., 222., 194.), EDGE, DARK),
                GlobalZIndex(21),
            ))
            .with_children(|b| {
                t.center(
                    b,
                    at(0., 4., 218., 28.),
                    t.t("Training", "木桩训练场"),
                    17.,
                    GOLD,
                );
                t.button(
                    b,
                    at(9., 36., 98., 30.),
                    Action::Level(1),
                    t.t("+1 level", "+1 级"),
                    false,
                );
                t.button(
                    b,
                    at(113., 36., 98., 30.),
                    Action::Level(10),
                    t.t("+10 levels", "+10 级"),
                    false,
                );
                t.button(
                    b,
                    at(9., 72., 202., 33.),
                    Action::Edit,
                    t.t("Quick build", "快捷自选 Build"),
                    true,
                );
                t.button(
                    b,
                    at(9., 110., 202., 33.),
                    Action::Swap,
                    format!("{}   {targets}", t.t("Targets", "切换木桩")),
                    false,
                );
                t.button(
                    b,
                    at(9., 149., 98., 33.),
                    Action::Reset,
                    t.t("Reset DPS", "重置 DPS"),
                    false,
                );
                t.button(
                    b,
                    at(113., 149., 98., 33.),
                    Action::Home,
                    t.t("Lobby", "返回大厅"),
                    false,
                );
            });
        });
        return;
    }
    let class = data::CLASSES
        .iter()
        .position(|c| c.id == r.class.id)
        .unwrap_or(0);
    let items: Vec<_> = gear::practice_pool(class)
        .into_iter()
        .filter(|item| item.skill().is_none_or(|s| d.keys.contains(&s.key)))
        .collect();
    let page = d.page.min(items.len().saturating_sub(1) / 20);
    cmd.entity(root).with_children(|ui| {
        ui.spawn((
            Console,
            GlobalZIndex(670),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            FocusPolicy::Block,
            Interaction::default(),
            BackgroundColor(Color::srgba(0., 0., 0., 0.8)),
        ))
        .with_children(|screen| {
            screen
                .spawn(frame(
                    Node {
                        width: px(778),
                        height: px(515),
                        ..default()
                    },
                    GOLD,
                    DARK,
                ))
                .with_children(|b| {
                    t.center(
                        b,
                        at(12., 7., 753., 30.),
                        t.t(
                            "Quick build   ·   Training only",
                            "快捷自选 Build    ·    仅在训练场生效",
                        ),
                        20.,
                        GOLD,
                    );
                    t.label(
                        b,
                        at(13., 45., 313., 26.),
                        format!("{}  {}/6", t.t("Max rank spells", "满级技能"), d.keys.len()),
                        16.,
                        if d.keys.len() == 6 { GREEN } else { GOLD },
                    );
                    t.label(
                        b,
                        at(349., 45., 285., 26.),
                        format!(
                            "{}   {}",
                            t.t("Relics and necklaces", "场内装备与专属项链"),
                            d.items.len()
                        ),
                        16.,
                        GOLD,
                    );
                    for i in 0..items.len().div_ceil(20) {
                        t.button(
                            b,
                            at(642. + i as f32 * 41., 42., 37., 30.),
                            Action::Page(i),
                            (i + 1).to_string(),
                            i == page,
                        );
                    }
                    line(b, at(333., 44., 1., 404.), EDGE);
                    for (i, &key) in r.class.pool.iter().enumerate() {
                        let spell = data::ability(key);
                        let x = 12. + 158. * (i % 2) as f32;
                        let y = 79. + 39. * (i / 2) as f32;
                        let active = d.keys.contains(&key);
                        b.spawn((
                            Button,
                            Action::Skill(key),
                            frame(
                                at(x, y, 154., 36.),
                                if active { GOLD } else { EDGE },
                                if active { SELECT } else { DIM },
                            ),
                        ))
                        .with_children(|row| {
                            row.spawn((
                                at(3., 3., 28., 28.),
                                ImageNode::default(),
                                hud::SpellIcon(spell.spell),
                                FocusPolicy::Pass,
                            ));
                            t.label(
                                row,
                                at(35., 0., 116., 33.),
                                hud::ability_name(spell, spells.as_deref(), *lang),
                                13.,
                                if active { GOLD } else { PALE },
                            );
                        });
                    }
                    t.label(
                        b,
                        at(13., 365., 309., 26.),
                        t.t("Upgrade quality", "升级品质"),
                        15.,
                        GOLD,
                    );
                    use Rarity::*;
                    for (i, q) in [Common, Uncommon, Rare, Epic, Legendary]
                        .into_iter()
                        .enumerate()
                    {
                        let active = d.quality == q;
                        b.spawn((
                            Button,
                            Action::Grade(q),
                            frame(
                                at(12. + 63. * i as f32, 397., 60., 44.),
                                q.color(),
                                if active { SELECT } else { DIM },
                            ),
                        ))
                        .with_children(|row| {
                            let label = if lang.zh() {
                                q.label(*lang).to_owned()
                            } else {
                                format!("×{}", q.factor())
                            };
                            t.center(row, at(0., 0., 58., 42.), label, 14., q.color());
                        });
                    }
                    for (i, item) in items.into_iter().skip(page * 20).take(20).enumerate() {
                        let x = 346. + 209. * (i % 2) as f32;
                        let y = 79. + 37. * (i / 2) as f32;
                        let active = d.items.contains(&item);
                        let name = item.skill().map_or_else(
                            || item.name(*lang).to_owned(),
                            |skill| {
                                format!(
                                    "{} · {}",
                                    t.t("Neck", "项链"),
                                    hud::ability_name(skill, spells.as_deref(), *lang)
                                )
                            },
                        );
                        b.spawn((
                            Button,
                            Action::Item(item),
                            frame(
                                at(x, y, 205., 33.),
                                if active { GOLD } else { EDGE },
                                if active { SELECT } else { DIM },
                            ),
                        ))
                        .with_children(|row| {
                            t.center(
                                row,
                                at(2., 0., 199., 31.),
                                name,
                                13.,
                                if active {
                                    GREEN
                                } else if item.skill().is_some() {
                                    Legendary.color()
                                } else {
                                    PALE
                                },
                            );
                        });
                    }
                    line(b, at(12., 454., 750., 1.), EDGE);
                    t.button(
                        b,
                        at(12., 464., 132., 38.),
                        Action::Clear,
                        t.t("Clear", "清空"),
                        false,
                    );
                    t.button(
                        b,
                        at(460., 464., 119., 38.),
                        Action::Cancel,
                        t.t("Cancel", "取消"),
                        false,
                    );
                    t.button(
                        b,
                        at(586., 464., 174., 38.),
                        Action::Accept,
                        if d.keys.len() == 6 {
                            t.t("Apply", "应用并重置统计")
                        } else {
                            t.t("Choose six spells", "需选满六个技能")
                        },
                        d.keys.len() == 6,
                    );
                });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn practice_rebuilds_all_classes_and_grades_without_carrying_items_or_damage() {
        use Rarity::*;
        for (index, class) in data::CLASSES.iter().enumerate() {
            let mut run = Run {
                class,
                training: true,
                elapsed: 42.,
                ..default()
            };
            let mut session = Session {
                initial: Some(run.bonuses.clone()),
                keys: class.pool[..6].to_vec(),
                ..default()
            };
            let pool = gear::practice_pool(index);
            let general = *pool.iter().find(|i| i.skill().is_none()).unwrap();
            let necklace = |key| {
                *pool
                    .iter()
                    .find(|i| i.skill().is_some_and(|d| d.key == key))
                    .unwrap()
            };
            let learned = necklace(class.pool[0]);
            let missing = necklace(class.pool[6]);
            for grade in [Common, Uncommon, Rare, Epic, Legendary] {
                session.quality = grade;
                session.items = HashSet::from([general, learned, missing]);
                run.record_damage(1, 150., true);
                assert!(configure(&mut run, &mut session));
                assert_eq!(run.training_quality, grade);
                assert_eq!(session.applied, HashSet::from([general, learned]));
                assert!(!general.apply(&mut run));
                assert!(run
                    .bonuses
                    .gear
                    .tooltip(data::ability(class.pool[0]), Locale::En)
                    .is_some());
                assert_eq!(run.abilities.len(), 6);
                for o in &run.abilities {
                    assert_eq!(o.level, data::MAX_ABILITY_LEVEL);
                    assert_eq!(
                        run.bonuses.extra(o.def.key),
                        o.damage_mult() * (grade.factor() - 1.)
                    );
                }
                assert_eq!(run.hp, run.stats().max_hp);
                assert_eq!((run.damage_done, run.meter_began), (0., run.elapsed));
                assert!(run.by_spell.is_empty());
                session.items.clear();
                assert!(configure(&mut run, &mut session));
                assert!(run
                    .bonuses
                    .gear
                    .tooltip(data::ability(class.pool[0]), Locale::En)
                    .is_none());
                assert!(general.apply(&mut run));
            }
            session.keys.pop();
            run.record_damage(1, 150., false);
            assert!(!configure(&mut run, &mut session));
            assert_eq!((run.abilities.len(), run.damage_done), (6, 150.));
        }
    }
}
