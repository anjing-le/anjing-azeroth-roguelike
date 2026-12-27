//! Equipment has persistent ownership. Only equipped pieces, never their look overrides,
//! enter the new run. Relics are the inverse: the discovery persists, the power does not.
mod codex;
pub(super) mod loot_table;
mod sets;
#[cfg(test)]
mod tests;
mod ui;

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
pub(super) use codex::{draw, Relic};
pub(super) use sets::{color as quality, normalize, Piece};
use std::collections::{HashMap, HashSet};
pub(super) use ui::Action as GearAction;

pub(super) type Name = (&'static str, &'static str);
fn text(lang: Locale, s: Name) -> &'static str {
    lang.text(s.0, s.1)
}

#[derive(Clone, Debug, Default)]
pub(super) struct Loadout {
    four: [bool; 7],
    six: Option<usize>,
    casts: u32,
    mend_ready: f32,
    leech_left: f32,
    leech_reset: f32,
    mutations: HashMap<u32, Mutation>,
    relics: HashSet<Relic>,
    receipts: std::collections::VecDeque<Receipt>,
}

#[derive(Default, Clone, Debug)]
struct Receipt {
    items: Vec<Piece>,
    relics: Vec<Relic>,
    gold: u64,
}

pub(super) fn plugin(app: &mut App) {
    app.insert_resource(sets::catalog())
        .add_plugins(ui::plugin)
        .add_systems(OnEnter(Phase::Playing), equip.in_set(RunSetup))
        .add_systems(
            Update,
            rewards
                .after(chest::open_nearby)
                .before(chest::present_rewards)
                .run_if(in_state(Phase::Playing)),
        );
}
fn equip(mut run: ResMut<Run>, a: Res<AccountSave>) {
    sets::apply(&mut run.bonuses, a.active_class, a.hero());
}
fn rewards(
    mut run: ResMut<Run>,
    mut a: ResMut<AccountSave>,
    mut rng: ResMut<Rng>,
    mut opened: MessageReader<chest::BossChestOpened>,
) {
    for event in opened.read() {
        let mut receipt = Receipt::default();
        let before = a.gold;
        loot_table::open(&mut run, &mut a, &mut rng, event, &mut receipt.items);
        receipt.gold = a.gold.saturating_sub(before);
        run.journey.gold = run.journey.gold.saturating_add(receipt.gold);
        for necklace in [true, false] {
            if let Some(relic) = draw(&mut run, &mut a, &mut rng, necklace) {
                receipt.relics.push(relic);
            }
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
                p.cooldown = (p.cooldown * 0.5).max(0.15);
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
    fn finisher(&mut self) -> Option<usize> {
        let tier = self.six?;
        self.casts += 1;
        if self.casts < [8, 7, 6, 6, 5, 5, 4][tier] {
            return None;
        }
        self.casts = 0;
        Some(tier)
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
    let finish = run.bonuses.gear.finisher();
    if power.is_none() && finish.is_none() {
        return;
    }
    let mult = run.stats().might;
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
                ..Hit::direct(spell, e, damage * mult, false)
            });
        }
    };
    if let Some(t) = finish {
        let effect = [
            Effect::Slow(0.55, 1.5),
            Effect::Root(1.5),
            Effect::None,
            Effect::Fear(2.),
            Effect::Stun(1.5),
            Effect::Weaken(0.55, 3.),
            Effect::Execute(0.35),
        ][t];
        let key = [
            "thunder_clap",
            "frost_nova",
            "blast_wave",
            "psychic_scream",
            "holy_wrath",
            "holy_nova",
            "arcane_explosion",
        ][t];
        if t == 5 {
            ward(run, 0.12)
        }
        pulse(
            data::ability(key).spell,
            8. + t as f32,
            28. + t as f32 * 14.,
            effect,
        );
    }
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

pub(super) fn impact(run: &mut Run, h: &mut Hit, en: &mut Enemy, dist: f32) {
    let now = run.elapsed;
    let gear = &mut run.bonuses.gear;
    let mut heal = 0.;
    if gear.four[0] && now >= gear.mend_ready {
        gear.mend_ready = now + 3.;
        heal += 3.;
    }
    if gear.four[1] && dist <= 5. {
        h.damage *= 1.2;
        h.dot *= 1.2;
    }
    if gear.four[2] && h.crit {
        burn(h, 3.);
    }
    if gear.four[3] && (en.stun_t > 0. || en.root_t > 0. || en.slow_t > 0. || en.fear_t > 0.) {
        h.damage *= 1.30;
        h.dot *= 1.30;
    }
    if gear.four[4] && en.boss {
        h.damage *= 1.35;
        h.dot *= 1.35;
    }
    if gear.four[5] {
        if now >= gear.leech_reset {
            gear.leech_reset = now + 1.;
            gear.leech_left = 6.;
        }
        let leech = (h.damage.min(en.hp) * 0.08).min(gear.leech_left);
        heal += leech;
        gear.leech_left -= leech;
    }
    if gear.four[6] && en.hp <= 0.5 * en.max_hp {
        h.damage *= 1.4;
        h.dot *= 1.4;
    }
    match gear.mutations.get(&h.spell) {
        Some(Brand) => burn(h, 4.),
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
