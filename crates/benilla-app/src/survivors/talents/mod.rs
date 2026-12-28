//! The original grid is read from the player's MPQ. Points are an account-wide budget:
//! spending one in a loadout consumes nothing in any other loadout or class.
mod effects;
mod forks;
pub(super) use forks::{rescue, route, ward, Choices, Defense};
mod nodes;
mod trees;
mod ui;

use super::{
    data, enemies, hero, hud, i18n::Locale, profile::AccountSave, Phase, Run, RunBonuses, RunSetup,
};
use crate::ui_talent::Talents;
use benilla_formats::{Talent, TalentCatalog};
use bevy::prelude::*;
use std::collections::HashMap;
pub(super) use trees::Spec;
use trees::{Branch, TREES};

#[cfg(test)]
pub(super) use effects::shape;
pub(super) use effects::{
    after_cast, impact, modify_cast, modify_damage_taken, on_wound, pulse, summon_tick, Ally,
    Build, SavedAlly,
};
#[cfg(test)]
pub(super) fn test_branch(b: &mut RunBonuses, spec: Spec) {
    b.talents.points[spec as usize] = 30;
    b.talents.lead = 30;
    effects::passives(b);
}
const LIMIT: u32 = 51;
const COST: u32 = 100;
type Ranks = HashMap<String, u8>;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(ui::plugin)
        .add_systems(OnEnter(Phase::Playing), equip.in_set(RunSetup))
        .add_systems(
            Update,
            (
                effects::shape
                    .after(hero::hero_vitals)
                    .run_if(in_state(Phase::Playing)),
                validate_accounts.before(hud::menu_preview),
                progress
                    .after(enemies::drop_loot)
                    .before(hero::hero_vitals)
                    .run_if(in_state(Phase::Playing)),
            ),
        )
        .add_systems(OnEnter(Phase::Cleared), settle)
        .add_systems(OnEnter(Phase::GameOver), settle);
}

pub(super) fn allocation(ts: &TalentCatalog, class: u8, book: &Ranks) -> [u8; 27] {
    let mut points = [0; 27];
    for tab in ts.tabs_for_class(1, class) {
        let Some(tree) = branch(tab.id) else { continue };
        points[tree.spec as usize] = ts
            .talents_in_tab(tree.tab)
            .iter()
            .map(|n| rank(book, n.id))
            .fold(0u8, u8::saturating_add);
    }
    points
}

pub(super) fn option_name(row: usize, right: bool) -> (&'static str, &'static str) {
    forks::OPTIONS[row][usize::from(right)].name
}

/// Read-only combat view. Thresholds come from the compiled talent points,
/// never a second allocation against the current account budget.
pub(super) fn report(spec: Spec, points: u8, lang: Locale) -> Vec<(String, Color)> {
    use super::panel::{GOLD, GREEN, PALE};
    let tree = &TREES[spec as usize];
    let name = if lang.zh() {
        tree.zh.into()
    } else {
        format!("{spec:?}")
    };
    let mut rows = vec![(
        format!("{name}  ·  {points} {}", lang.text("points", "点")),
        GOLD,
    )];
    for (need, m) in [10, 20, 30].into_iter().zip(&tree.milestones) {
        let ok = points >= need;
        let gray = Color::srgb_u8(136, 136, 136);
        rows.push((
            format!(
                "({}/{need})  {}",
                points.min(need),
                lang.text(m.name.0, m.name.1)
            ),
            if ok { GREEN } else { gray },
        ));
        rows.push((
            lang.text(m.effect.0, m.effect.1).to_owned(),
            if ok { PALE } else { gray },
        ));
    }
    rows
}

fn branch(tab: u32) -> Option<&'static Branch> {
    TREES.iter().find(|b| b.tab == tab)
}

fn rank(book: &Ranks, id: u32) -> u8 {
    book.get(&id.to_string()).copied().unwrap_or(0)
}
fn spent(book: &Ranks) -> u32 {
    book.values().map(|&r| u32::from(r)).sum()
}

fn eligible(nodes: &[Talent], n: &Talent, book: &Ranks) -> bool {
    let lower: u32 = nodes
        .iter()
        .filter(|t| t.row < n.row)
        .map(|t| u32::from(rank(book, t.id)))
        .sum();
    lower >= n.row * 5
        && (n.prereq_talent == 0 || u32::from(rank(book, n.prereq_talent)) > n.prereq_rank)
}

/// Rebuild in prerequisite order. Unknown, out-of-class, unreachable or over-budget points
/// from an imported save cannot enter the fight or strand the UI at a negative balance.
fn repair(catalog: &TalentCatalog, class: u8, budget: u32, book: &Ranks) -> Ranks {
    let mut out = Ranks::new();
    let mut left = budget.min(LIMIT);
    if book.is_empty() {
        return out;
    }
    for tab in catalog.tabs_for_class(1, class) {
        if branch(tab.id).is_none() {
            continue;
        }
        let tree = catalog.talents_in_tab(tab.id);
        for row in 0..7 {
            for t in tree.iter().filter(|t| t.row == row) {
                let value = u32::from(rank(book, t.id)).min(t.max_rank()).min(left);
                if value > 0 && eligible(tree, t, &out) {
                    out.insert(t.id.to_string(), value as u8);
                    left -= value;
                    if left == 0 {
                        return out;
                    }
                }
            }
        }
    }
    out
}

fn validate_accounts(
    mut a: ResMut<AccountSave>,
    talents: Option<Res<Talents>>,
    phase: Res<State<Phase>>,
) {
    let Some(ts) = talents else { return };
    if *phase.get() != Phase::Menu || !(phase.is_changed() || ts.is_added() || a.is_changed()) {
        return;
    }
    let budget = a.shared_talent_points;
    for i in 0..a.heroes.len() {
        for k in 0..3 {
            let original = &a.heroes[i].talent_loadouts[k];
            if !original.is_empty() {
                let clean = repair(&ts.catalog, data::CLASSES[i].id, budget, original);
                if *original != clean {
                    a.heroes[i].talent_loadouts[k] = clean;
                }
            }
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Rejected {
    Locked,
    Full,
    Budget,
    Dependency,
    Empty,
}
fn change(
    ts: &TalentCatalog,
    class: u8,
    budget: u32,
    book: &mut Ranks,
    tab: u32,
    id: u32,
    add: bool,
) -> Result<(), Rejected> {
    let tree = ts.talents_in_tab(tab);
    let n = ts.talent(tab, id).ok_or(Rejected::Locked)?;
    let old = rank(book, id);
    if add {
        if u32::from(old) >= n.max_rank() {
            return Err(Rejected::Full);
        }
        if !eligible(tree, n, book) {
            return Err(Rejected::Locked);
        }
        if spent(book) >= budget.min(LIMIT) {
            return Err(Rejected::Budget);
        }
    } else if old == 0 {
        return Err(Rejected::Empty);
    }
    let mut next = book.clone();
    if !add && old == 1 {
        next.remove(&id.to_string());
    } else {
        next.insert(id.to_string(), if add { old + 1 } else { old - 1 });
    }
    if repair(ts, class, budget, &next) != next {
        return Err(Rejected::Dependency);
    }
    *book = next;
    Ok(())
}

fn compile(b: &mut RunBonuses, ts: &TalentCatalog, class: u8, budget: u32, book: &Ranks) {
    let clean = repair(ts, class, budget, book);
    for tab in ts.tabs_for_class(1, class) {
        let Some(tree) = branch(tab.id) else { continue };
        let spec = tree.spec;
        for n in ts.talents_in_tab(tab.id) {
            let r = rank(&clean, n.id);
            if r == 0 {
                continue;
            }
            b.talents.points[spec as usize] += r;
            if let Some((_, boost)) = nodes::node(n.id) {
                boost.apply(b, spec, r);
            }
        }
    }
    b.talents.lead = b.talents.points.iter().copied().max().unwrap_or_default();
    effects::passives(b);
}

fn equip(mut run: ResMut<Run>, a: Res<AccountSave>, talents: Option<Res<Talents>>) {
    let Some(ts) = talents else { return };
    let class = run.class.id;
    let Some(index) = data::CLASSES.iter().position(|c| c.id == class) else {
        return;
    };
    let h = &a.heroes[index];
    compile(
        &mut run.bonuses,
        &ts.catalog,
        class,
        a.shared_talent_points,
        &h.talent_loadouts[h.active_loadout],
    );
    forks::equip(&mut run.bonuses, class, h.choices[h.active_loadout]);
}

/// The five core cards follow the same primary (including ties) as the starter.
/// Spell schools are separate: a core card can belong to another school.
pub(super) fn weight(run: &Run, key: &str) -> f32 {
    let spec = run.primary();
    let points = run.bonuses.talents.points[spec as usize];
    if points > 0 && super::draft::pool(spec)[..5].contains(&key) {
        1.6 + f32::from(points.min(30)) * 0.03
    } else {
        1.
    }
}

/// Credit whole points immediately. Unspent fractions carry to the next character.
pub(super) fn award(a: &mut AccountSave, xp: u32) -> u32 {
    let old = a.shared_talent_points;
    let total = a.talent_xp.saturating_add(xp);
    a.shared_talent_points = (old + total / COST).min(LIMIT);
    a.talent_xp = if a.shared_talent_points == LIMIT {
        0
    } else {
        total % COST
    };
    a.shared_talent_points - old
}
fn earned(kills: u32, bosses: u32, won: bool) -> u32 {
    u32::from(kills >= 10) * 200 + kills.min(50) * 4 + bosses.min(5) * 30 + u32::from(won) * 50
}
pub(super) fn start_region(r: &mut Run) {
    r.bonuses.talents.paid = 0;
}

fn credit(r: &mut Run, a: &mut AccountSave, finalize: bool) {
    let count = r.kills.saturating_sub(r.journey.kill_start);
    let kills = if finalize { count } else { count / 10 * 10 };
    let base = earned(
        kills,
        r.boss_kills.saturating_sub(r.journey.boss_start),
        r.journey.cleared || r.won,
    );
    let total =
        (base as f32 * r.bonuses.nums.get("talent_xp").copied().unwrap_or(1.)).round() as u32;
    let delta = total.saturating_sub(r.bonuses.talents.paid);
    if delta != 0 && a.shared_talent_points < LIMIT {
        let n = award(a, delta);
        if n > 0 {
            r.announce(super::Notice::Talent(n), 2.);
        }
        r.bonuses.talents.paid = total;
    }
}
fn progress(mut r: ResMut<Run>, mut a: ResMut<AccountSave>) {
    if r.training {
        return;
    }
    let before = r.bonuses.talents.paid;
    credit(&mut r, a.bypass_change_detection(), false);
    if before != r.bonuses.talents.paid {
        a.set_changed();
    }
}
fn settle(mut r: ResMut<Run>, mut a: ResMut<AccountSave>) {
    credit(&mut r, &mut a, true);
}

#[cfg(test)]
mod tests;
