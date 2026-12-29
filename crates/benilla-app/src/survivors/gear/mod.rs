//! Equipment has persistent ownership. Only equipped pieces, never their look overrides,
//! enter the new run. Relics are the inverse: the discovery persists, the power does not.
mod codex;
pub(super) mod loot_table;
mod planner;
mod quartermaster;
pub(super) use quartermaster::tomes_button;
mod sets;
pub(in crate::survivors) use sets::apply as apply_preview;
mod solver;
#[cfg(test)]
mod tests;
mod ui;
pub(super) use planner::{active_sets, recommend_button};
mod weapons;
pub(super) use weapons::offhand;

use super::{
    abilities::{self, Hit, Params, PendingHits},
    chest,
    data::{self, AbilityDef, Effect},
    enemies::Enemy,
    hud,
    i18n::Locale,
    profile::AccountSave,
    units::Fx,
    Notice, Phase, Rng, Run, RunBonuses, RunSetup,
};
use bevy::prelude::*;
use codex::Mutation::{self, *};
pub(super) use codex::{
    boss_relics, chest_relic_choices, draw, Relic, RelicSlot, MAX_AMULETS, MAX_RINGS, MAX_TRINKETS,
};
pub(super) use ui::Icons;
/// The run snapshot reflects what was worn at the pull, even after a lobby edit.
/// Slot 9 is independent of the eight armor pieces, as in sets::apply.
pub(super) fn battle_gear(r: &Run, l: Locale) -> (String, String) {
    let none = || {
        (
            l.text("No armor set", "无套装").into(),
            l.text("Starting weapon", "初始武器").into(),
        )
    };
    let Some(avatar) = r.avatar.as_ref() else {
        return none();
    };
    let Some(class) = data::CLASSES.iter().position(|c| c.id == r.class.id) else {
        return none();
    };
    let h = &avatar.profile;
    let mut sets = sets::counts(class, h)
        .into_iter()
        .enumerate()
        .filter(|(_, n)| *n > 0)
        .collect::<Vec<_>>();
    sets.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let armor = if sets.is_empty() {
        none().0
    } else {
        sets.iter()
            .map(|(tier, n)| format!("{} ×{n}", text(l, sets::TIER_NAMES[*tier])))
            .collect::<Vec<_>>()
            .join("   +   ")
    };
    let weapon = h.equipped_gear[9]
        .as_deref()
        .and_then(|k| Piece::decode(class, k))
        .filter(|p| p.slot == 9 && p.owned(h))
        .map(|p| p.label(l, h.race))
        .unwrap_or_else(|| none().1);
    (armor, weapon)
}

/// Use the exact loadout captured at the pull, including a resumed run. The
/// lobby may have switched presets, profiles or armour looks in the meantime.
pub(super) fn equipment(r: &Run, l: Locale) -> Vec<(String, Color)> {
    use super::panel::{GOLD, GREEN, MUTE, PALE};
    let Some(hero) = r.avatar.as_ref().map(|a| &a.profile) else {
        return Vec::new();
    };
    let Some(class) = data::CLASSES.iter().position(|c| c.id == r.class.id) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for (index, count) in sets::counts(class, hero)
        .into_iter()
        .enumerate()
        .filter(|(_, n)| *n > 0)
    {
        rows.push((text(l, sets::TIER_NAMES[index]).to_owned(), GOLD));
        for (threshold, bonus) in [2, 4].into_iter().zip(sets::BONUSES[index]) {
            let color = if count >= threshold {
                GREEN
            } else {
                Color::srgb_u8(136, 136, 136)
            };
            rows.push((
                format!("({}/{threshold})  {}", count.min(threshold), text(l, bonus)),
                color,
            ));
        }
    }
    for (slot, key) in hero.equipped_gear.iter().enumerate() {
        let piece = key
            .as_deref()
            .and_then(|k| Piece::decode(class, k))
            .filter(|p| p.slot == slot && p.owned(hero));
        rows.push(if let Some(piece) = piece {
            (piece.label(l, hero.race), PALE)
        } else {
            (format!("{}   –", text(l, sets::SLOT_NAMES[slot])), MUTE)
        });
    }
    rows
}
pub(super) fn run_relics(run: &Run) -> Vec<Relic> {
    let mut relics = run.bonuses.gear.relics.iter().copied().collect::<Vec<_>>();
    relics.sort_unstable_by_key(|r| r.0);
    relics
}

pub(super) fn practice_pool(class: usize) -> Vec<Relic> {
    (0..4)
        .flat_map(|group| codex::category(group, class))
        .collect()
}
pub(super) use sets::{
    color as quality, migrate_qualities, normalize, promote, rank_name, rarity, Acquisition, Piece,
};
use std::collections::{HashMap, HashSet};
pub(super) use ui::Action as GearAction;

pub(super) type Name = (&'static str, &'static str);
fn text(lang: Locale, s: Name) -> &'static str {
    lang.text(s.0, s.1)
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Loadout {
    mutations: HashMap<u32, Mutation>,
    relics: HashSet<Relic>,
    #[serde(default)]
    relic_ranks: HashMap<Relic, u8>,
    #[serde(default)]
    relic_factors: HashMap<Relic, f32>,
    #[serde(default)]
    relic_targets: HashMap<Relic, usize>,
    #[serde(default)]
    sigil_bonus: HashMap<Relic, f32>,
    #[serde(default)]
    worn_amulet: Option<Relic>,
    receipts: std::collections::VecDeque<Receipt>,
}

impl Loadout {
    pub(in crate::survivors) fn relic_list(&self) -> Vec<Relic> {
        let mut out: Vec<Relic> = self.relics.iter().copied().collect();
        out.sort_unstable_by_key(|r| (r.slot(), r.0));
        out
    }
    pub(in crate::survivors) fn relic_count(&self) -> usize {
        self.relics.len()
    }
    pub(in crate::survivors) fn relic_rank(&self, r: Relic) -> u8 {
        self.relic_ranks
            .get(&r)
            .copied()
            .unwrap_or_else(|| u8::from(self.relics.contains(&r)))
    }
    pub(in crate::survivors) fn relic_factor(&self, r: Relic) -> f32 {
        self.relic_factors
            .get(&r)
            .copied()
            .filter(|&v| v > 0.)
            .unwrap_or_else(|| f32::from(self.relic_rank(r).max(1)))
    }
    pub(in crate::survivors) fn ring_count(&self) -> usize {
        self.relics
            .iter()
            .filter(|r| r.slot() == RelicSlot::Ring)
            .count()
    }
    pub(in crate::survivors) fn trinket_count(&self) -> usize {
        self.relics
            .iter()
            .filter(|r| r.slot() == RelicSlot::Trinket)
            .count()
    }
    pub(in crate::survivors) fn worn_amulet(&self) -> Option<Relic> {
        self.worn_amulet
            .filter(|r| self.relics.contains(r))
            .or_else(|| {
                self.relics
                    .iter()
                    .copied()
                    .find(|r| r.slot() == RelicSlot::Amulet)
            })
    }
}

#[derive(Default, Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Receipt {
    items: Vec<Piece>,
    relics: Vec<Relic>,
    gold: u64,
}

pub(super) fn plugin(app: &mut App) {
    app.insert_resource(sets::catalog())
        .add_plugins((ui::plugin, planner::plugin, quartermaster::plugin))
        .add_systems(OnEnter(Phase::Playing), equip.in_set(RunSetup))
        .add_systems(
            Update,
            (
                rewards
                    .after(chest::open_nearby)
                    .before(chest::present_rewards)
                    .run_if(in_state(Phase::Playing)),
                sync_codex.run_if(in_state(Phase::Playing).or(in_state(Phase::LevelUp))),
            ),
        );
}
fn sync_codex(run: Res<Run>, mut a: ResMut<AccountSave>, mut seen: Local<usize>) {
    let n = run.bonuses.gear.relic_count();
    if n != *seen {
        *seen = n;
        for r in run.bonuses.gear.relic_list() {
            a.codex_discovered.insert(r.key());
        }
    }
}
fn equip(mut run: ResMut<Run>, a: Res<AccountSave>) {
    sets::apply(&mut run.bonuses, &a);
}
fn rewards(
    mut run: ResMut<Run>,
    mut a: ResMut<AccountSave>,
    mut rng: ResMut<Rng>,
    mut opened: MessageReader<chest::BossChestOpened>,
) {
    for event in opened.read() {
        if chest::lord(event.map) == Some(event.boss) {
            continue;
        }
        let mut receipt = Receipt::default();
        let before = run.run_gold;
        loot_table::open(&mut run, &mut a, &mut rng, event, &mut receipt.items);
        receipt.gold = run.run_gold.saturating_sub(before);
        for relic in boss_relics(&run, &a, &mut rng).into_iter().flatten() {
            relic.gain(&mut run, &mut a);
            receipt.relics.push(relic);
        }
        run.bonuses.gear.receipts.push_back(receipt);
        info!(
            "survivors: chest {} at {:?}, collection={}, active relics={}",
            event.boss,
            event.pos,
            a.hero().collected_gear.len(),
            run.bonuses.gear.relics.len()
        );
    }
}

impl Loadout {
    pub(super) fn valid(&self) -> bool {
        self.relics.iter().all(|r| r.0 < codex::TOTAL)
            && self.receipts.iter().all(|receipt| {
                receipt.relics.iter().all(|r| r.0 < codex::TOTAL)
                    && receipt.items.iter().all(|p| {
                        p.class < super::data::CLASSES.len()
                            && Piece::decode(p.class, &p.key()) == Some(*p)
                    })
            })
    }
    pub(super) fn claim(&mut self) {
        self.receipts.pop_front();
    }
    pub(super) fn receipt(
        &self,
        lang: Locale,
        race: u8,
        spells: Option<&crate::ui_action::Spells>,
    ) -> String {
        let mut items = Vec::new();
        if let Some(r) = self.receipts.front() {
            items.extend(r.items.iter().map(|p| p.label(lang, race)));
            if r.gold > 0 {
                items.push(format!("+{} {}", r.gold, lang.text("gold", "金币")));
            }
            for relic in &r.relics {
                let mut name = relic.name(lang).to_owned();
                if let Some(d) = relic.skill() {
                    name.push_str(&format!(" ({})", hud::ability_name(d, spells, lang)));
                }
                items.push(name);
            }
        }
        let instruction = lang.text("Choose a reward", "选择一件战利品");
        if items.is_empty() {
            instruction.into()
        } else {
            format!(
                "{}   {}\n{instruction}",
                lang.text("Looted", "已获得"),
                items.join("   ·   ")
            )
        }
    }
    pub(super) fn tooltip(&self, d: &AbilityDef, lang: Locale) -> Option<String> {
        let item = self
            .relics
            .iter()
            .find(|r| r.skill().is_some_and(|s| s.spell == d.spell))?;
        Some(format!("{} · {}", item.name(lang), item.effect(lang)))
    }
    pub(super) fn modify(&self, d: &AbilityDef, p: &mut Params) {
        match self.mutations.get(&d.spell) {
            Some(Fork) => {
                p.count += 2;
                p.radius = p.radius.max(3.);
            }
            Some(Leech) => {
                p.count += 1;
                p.radius *= 1.25;
            }
            Some(Rapid) => {
                p.radius *= 1.4;
                p.cooldown *= 0.5;
            }
            _ => {}
        }
    }
    pub(super) fn spread(&self, h: &mut Hit, pending: &mut PendingHits, now: f32) {
        if h.secondary {
            return;
        }
        match self.mutations.get(&h.spell) {
            Some(Fork) => h.splash = h.splash.max(3.),
            Some(Hex | Brand | Ice) => h.splash = h.splash.max(4.),
            Some(Echo) => {
                let mut echo = h.clone();
                echo.secondary = true;
                echo.damage *= 0.8;
                echo.dot *= 0.8;
                pending.0.push((now + 0.32, echo));
            }
            _ => {}
        }
    }
}

fn ward(run: &mut Run, scale: f32) {
    let max = run.stats().max_hp;
    let carry = if run.shield_t > 0. { run.shield } else { 0. };
    run.shield = carry + (max * scale).min((max - carry).max(0.));
    run.shield_t = run.shield_t.max(5.);
}

/// Cast-side transformations are dispatched only for successful casts. Secondary hits,
/// damage ticks and the generated areas do not recurse into this path.
#[allow(clippy::too_many_arguments)]
pub(super) fn after_cast(
    run: &mut Run,
    d: &AbilityDef,
    me: Entity,
    pos: Vec3,
    targets: impl Iterator<Item = (Entity, Vec3, f32)> + Clone,
    commands: &mut Commands,
    fx: &mut Fx,
    hits: &mut MessageWriter<Hit>,
) {
    let power = run.bonuses.gear.mutations.get(&d.spell).copied();
    if power.is_none() {
        return;
    }
    let stats = run.stats();
    let mut pulse = |spell: u32, radius: f32, damage: f32, effect: Effect| {
        let foes: Vec<_> = targets
            .clone()
            .filter(|t| t.2 <= radius)
            .map(|t| t.0)
            .collect();
        if !foes.is_empty() {
            fx.cast(me, spell, &foes, None);
        }
        for e in foes {
            hits.write(Hit {
                secondary: true,
                effect,
                color: super::units::COLOR_SPELL,
                ..Hit::direct(spell, e, stats.skill_damage(damage), false)
            });
        }
    };
    match power {
        Some(Guard) => {
            ward(run, 0.15);
            pulse(d.spell, 8., 42., Effect::Stun(1.5));
        }
        Some(Wave) => pulse(d.spell, 9., 50., Effect::None),
        Some(Grace) => {
            run.immune_t = run.immune_t.max(1.);
            pulse(data::ability("holy_nova").spell, 10., 60., Effect::None);
        }
        Some(Radiance) => {
            ward(run, 0.20);
            if let Some(first) = run.abilities.first_mut() {
                first.cd = 0.;
            }
        }
        Some(Storm | Blizzard | Fire) => {
            let at = targets.clone().next().map_or(pos, |t| t.1);
            let (key, center, seconds) = match power {
                Some(Storm) => ("hurricane", pos, 3.),
                Some(Blizzard) => ("blizzard", at, 4.),
                _ => ("rain_of_fire", at, 3.),
            };
            abilities::trigger_area(commands, run, fx, me, key, center, seconds);
        }
        _ => {}
    }
}

fn burn(h: &mut Hit, time: f32) {
    h.dot += 0.22 * h.damage + 0.35 * h.dot;
    h.dot_dur = h.dot_dur.max(time);
}

pub(super) fn impact(run: &mut Run, h: &mut Hit, en: &mut Enemy, _dist: f32) {
    let now = run.elapsed;
    let gear = &run.bonuses.gear;
    let mut heal = 0.;
    match gear.mutations.get(&h.spell) {
        Some(Brand) => burn(h, 4. * (1. + run.bonuses.combat.duration)),
        Some(Ice) => en.root_t = en.root_t.max(if en.boss { 0.45 } else { 1.5 }),
        Some(Hex) => {
            if !en.boss {
                en.fear_t = en.fear_t.max(3.);
            }
            en.exposed_until = en.exposed_until.max(now + 3.);
        }
        Some(Reap) => {
            if en.hp <= 0.5 * en.max_hp {
                h.damage *= 2.;
            }
            if !en.boss && en.hp <= 0.4 * en.max_hp {
                h.damage = h.damage.max(en.hp);
            }
        }
        Some(Leech) => heal += h.damage.min(en.hp) * 0.12,
        _ => {}
    }
    if heal > 0. {
        run.hp = (run.hp + heal).min(run.stats().max_hp);
    }
}

/// PLAYER_VISIBLE_ITEM enchant slot zero feeds the regular DBC item-glow resolver.
pub(super) fn enchants(a: &AccountSave) -> [u32; 3] {
    let profile = a.hero();
    let Some(p) = profile.equipped_gear[9]
        .as_ref()
        .and_then(|k| Piece::decode(a.active_class, k))
    else {
        return [0; 3];
    };
    if p.rank(a) < sets::EPIC {
        return [0; 3];
    }
    let v = profile.transmog_gear[9]
        .as_ref()
        .and_then(|k| Piece::decode(a.active_class, k))
        .unwrap_or(p)
        .visual(profile.race);
    let id = if p.signature() && p.rank(a) == sets::LEGENDARY {
        803
    } else if v.subclass == 10 {
        2504
    } else {
        1900
    };
    match v.inventory_type {
        15 => [0, 0, id],
        14 => [0, id, 0],
        _ if offhand(profile, a.active_class).is_some() => [id, id, 0],
        _ => [id, 0, 0],
    }
}
