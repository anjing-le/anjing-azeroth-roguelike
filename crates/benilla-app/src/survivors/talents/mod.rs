//! Complete 9-class, 27-tree (7x3 custom grid) talent system matching Azeroth Survivors.
//! Points are an account-wide budget (up to 51): spending one in a loadout consumes nothing
//! in any other loadout or class.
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
use benilla_formats::TalentCatalog;
use bevy::prelude::*;
use std::collections::HashMap;
pub(super) use trees::Spec;
use trees::{Branch, TREES};

#[cfg(test)]
pub(super) use effects::shape;
pub(super) use effects::{
    after_cast, impact, modify_cast, modify_damage_taken, on_dot_tick, on_kill, on_wound, pulse,
    starting_spells, summon_tick, Ally, Build, SavedAlly,
};

#[cfg(test)]
pub(super) fn test_branch(b: &mut RunBonuses, spec: Spec) {
    b.talents.points[spec as usize] = 30;
    b.talents.lead = 30;
    for m in &TREES[spec as usize].milestones {
        b.talents.nodes.insert(m.id.to_owned(), 1);
    }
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

pub(super) fn allocation(_ts: &TalentCatalog, class: u8, book: &Ranks) -> [u8; 27] {
    let mut points = [0u8; 27];
    for spec in crate::survivors::draft::branches(class) {
        points[spec as usize] = nodes::tree_nodes(spec)
            .map(|n| rank(book, n.id))
            .fold(0u8, u8::saturating_add);
    }
    points
}

pub(super) fn option_name(row: usize, right: bool) -> (&'static str, &'static str) {
    forks::OPTIONS[row][usize::from(right)].name
}

/// Read-only combat view. Thresholds come from the compiled talent points.
pub(super) fn report(spec: Spec, points: u8, lang: Locale) -> Vec<(String, Color)> {
    use super::panel::{GOLD, GREEN, PALE};
    let tree = &TREES[spec as usize];
    let name = lang.text(tree.en, tree.zh);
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

#[allow(dead_code)]
fn branch(tab: u32) -> Option<&'static Branch> {
    TREES.iter().find(|b| b.tab == tab)
}

fn rank(book: &Ranks, id: &str) -> u8 {
    book.get(id).copied().unwrap_or(0)
}

fn spent(book: &Ranks) -> u32 {
    book.values().map(|&r| u32::from(r)).sum()
}

fn tree_points(spec: Spec, book: &Ranks) -> u32 {
    nodes::tree_nodes(spec)
        .map(|n| u32::from(rank(book, n.id)))
        .sum()
}

fn eligible(n: &nodes::TalentNode, book: &Ranks) -> bool {
    let lower: u32 = nodes::tree_nodes(n.spec)
        .filter(|t| t.row < n.row)
        .map(|t| u32::from(rank(book, t.id)))
        .sum();
    if lower < u32::from(n.row) * 5 {
        return false;
    }
    if let Some(other) = n.mutex {
        if rank(book, other) > 0 {
            return false;
        }
    }
    match (n.prereq, n.prereq_alt) {
        (Some((pid, pr)), Some((aid, ar))) => rank(book, pid) >= pr || rank(book, aid) >= ar,
        (Some((pid, pr)), None) => rank(book, pid) >= pr,
        _ => true,
    }
}

/// Rebuild in prerequisite order. Unknown, legacy numeric, out-of-class, unreachable,
/// mutex-conflicting or over-budget points are cleanly dropped.
pub(super) fn repair(class: u8, budget: u32, book: &Ranks) -> Ranks {
    let mut out = Ranks::new();
    let mut left = budget.min(LIMIT);
    if book.is_empty() {
        return out;
    }
    for spec in crate::survivors::draft::branches(class) {
        for row in 0..7u8 {
            for t in nodes::tree_nodes(spec).filter(|t| t.row == row) {
                let value = u32::from(rank(book, t.id))
                    .min(u32::from(t.max_rank))
                    .min(left);
                if value > 0 && eligible(t, &out) {
                    out.insert(t.id.to_owned(), value as u8);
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

fn validate_accounts(mut a: ResMut<AccountSave>, phase: Res<State<Phase>>) {
    if *phase.get() != Phase::Menu || !(phase.is_changed() || a.is_changed()) {
        return;
    }
    let budget = a.shared_talent_points;
    for i in 0..a.heroes.len() {
        for k in 0..3 {
            let original = &a.heroes[i].talent_loadouts[k];
            if !original.is_empty() {
                let clean = repair(data::CLASSES[i].id, budget, original);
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

fn change(class: u8, budget: u32, book: &mut Ranks, id: &str, add: bool) -> Result<(), Rejected> {
    let n = nodes::by_id(id).ok_or(Rejected::Locked)?;
    if !crate::survivors::draft::branches(class).contains(&n.spec) {
        return Err(Rejected::Locked);
    }
    let old = rank(book, id);
    if add {
        if old >= n.max_rank {
            return Err(Rejected::Full);
        }
        if !eligible(n, book) {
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
        next.remove(id);
    } else {
        next.insert(id.to_owned(), if add { old + 1 } else { old - 1 });
    }
    if repair(class, budget, &next) != next {
        return Err(Rejected::Dependency);
    }
    *book = next;
    Ok(())
}

fn compile(b: &mut RunBonuses, class: u8, budget: u32, book: &Ranks) {
    let clean = repair(class, budget, book);
    for spec in crate::survivors::draft::branches(class) {
        for n in nodes::tree_nodes(spec) {
            let r = rank(&clean, n.id);
            if r == 0 {
                continue;
            }
            b.talents.points[spec as usize] += r;
            b.talents.nodes.insert(n.id.to_owned(), r);
            n.apply(b, r);
        }
    }
    b.talents.lead = b.talents.points.iter().copied().max().unwrap_or_default();
    effects::passives(b);
}

fn equip(mut run: ResMut<Run>, a: Res<AccountSave>, _talents: Option<Res<Talents>>) {
    let class = run.class.id;
    let Some(index) = data::CLASSES.iter().position(|c| c.id == class) else {
        return;
    };
    let h = &a.heroes[index];
    compile(
        &mut run.bonuses,
        class,
        a.shared_talent_points,
        &h.talent_loadouts[h.active_loadout],
    );
}

/// The five core cards follow the same primary (including ties) as the starter.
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
