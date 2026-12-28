//! Milestone hooks share the normal missile, damage, control, aura and death paths.
//! All clocks use run time, so a menu or a card deal cannot advance a proc.
use super::{
    trees::{
        Spec::{self, *},
        TREES,
    },
    *,
};
use crate::creature_anim::{move_flags, MovementState};
use crate::survivors::zones::ground::Ground;
use crate::survivors::{
    abilities::{Hit, Params, PendingHits},
    data::{AbilityDef, Effect, Kind},
    enemies::Enemy,
    hero::Hero,
    math::Combat as CombatStats,
    styles,
    units::{self, flat, Fx, UnitSpec},
    Rng, Stats,
};

#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub(in crate::survivors) struct Build {
    pub(in crate::survivors) points: [u8; 27],
    pub(super) lead: u8,
    pub(super) paid: u32,
    school: [f32; 27],
    /// One timer per threshold, for the three branches of the active class.
    next: [f32; 9],
    casts: u32,
    themed: u32,
    streak: u8,
    pyro: bool,
    discharge: bool,
    rage: f32,
    flurry: f32,
    haste_until: f32,
    haste_amount: f32,
    focused: f32,
    divine: f32,
    mighty: f32,
    art: f32,
    saved: bool,
    summoned: bool,
    storm_left: u8,
    storm_next: f32,
}

fn belongs(spec: Spec, key: &str) -> bool {
    TREES[spec as usize].spells.contains(&key)
}
impl Build {
    pub(super) fn empower(&mut self, spec: Spec, n: f32) {
        self.school[spec as usize] += n;
    }
    fn has(&self, spec: Spec, threshold: u8) -> bool {
        self.points[spec as usize] >= threshold
    }
    pub(in crate::survivors) fn empowered_shades(&self) -> bool {
        self.has(Shadow, 20)
    }
    fn due(&mut self, s: Spec, n: u8, now: f32, cooldown: f32) -> bool {
        if !self.has(s, n) {
            return false;
        }
        let index = (s as usize % 3) * 3 + usize::from(n / 10 - 1);
        if self.next[index] > now {
            return false;
        }
        self.next[index] = now + cooldown;
        true
    }
    fn periodic(&self, combat: &mut CombatStats) {
        combat.pain_crit |= self.has(Shadow, 1);
        combat.periodic_crit |= self.has(Affliction, 30);
        if self.has(Shadow, 20) {
            combat.periodic_speed += 0.3;
        }
        if styles::frostfire(&self.points) {
            combat.periodic_crit = true;
            combat.periodic_speed += 0.25;
        }
    }
    pub(in crate::survivors) fn stats(&self, s: &mut Stats, now: f32, hp: f32) {
        self.periodic(&mut s.combat);
        if self.has(Shadow, 20) {
            s.crit += 0.15;
        }
        if self.rage > now {
            s.might *= 1.30;
        }
        if self.flurry > now {
            s.haste += 0.20;
        }
        if self.haste_until > now {
            s.haste += self.haste_amount;
        }
        if self.focused > now {
            s.crit += 0.35;
        }
        if self.divine > now {
            s.crit = s.crit.max(1.);
        }
        if self.mighty > now {
            s.might *= 1.5;
            if self.has(Arcane, 30) {
                s.haste += 0.15;
            }
        }
        if self.has(Feral, 30) && hp >= s.max_hp * 0.5 {
            s.might *= 1.25;
            s.speed *= 1.25;
        }
        if self.has(Life, 30) {
            s.regen += s.max_hp * 0.02;
        }
    }
    pub(in crate::survivors) fn auras(&self, spells: &mut Vec<u32>) {
        if self.has(Shadow, 30) {
            spells.push(15473);
        }
    }
    pub(in crate::survivors) fn seed(&self) -> bool {
        self.has(Affliction, 30)
    }
    pub(in crate::survivors) fn totem_period(&self, t: f32) -> f32 {
        if self.has(Tides, 30) {
            t * 0.5
        } else {
            t
        }
    }
    pub(in crate::survivors) fn splash(&self, h: &mut Hit) {
        if self.lead < 10 || h.secondary {
            return;
        }
        let Some(d) = data::ABILITIES.iter().find(|a| a.spell == h.spell) else {
            return;
        };
        let radius: f32 = match d.kind {
            Kind::Melee if self.has(Arms, 20) => 4.,
            Kind::Melee if self.has(Combat, 10) => 3.,
            Kind::Bolt if self.has(Survival, 20) => 3.,
            Kind::Bolt | Kind::Strike
                if self.has(Destruction, 10)
                    && (d.key == "shadow_bolt" || belongs(Destruction, d.key)) =>
            {
                4.
            }
            _ if self.has(Affliction, 20) && belongs(Affliction, d.key) => 3.,
            _ => 0.,
        };
        h.splash = h.splash.max(radius);
    }
}

pub(super) fn passives(b: &mut RunBonuses) {
    let t = &mut b.talents;
    if t.has(Guard, 20) {
        b.armor += 3.;
    }
    if t.has(Guard, 30) {
        b.max_hp += 0.35;
    }
    if t.has(Enhance, 10) {
        b.armor += 2.;
    }
    if t.has(Shadow, 30) {
        t.empower(Shadow, 0.5);
    }
    if t.has(Life, 30) {
        b.max_hp += 0.25;
    }
}

pub(in crate::survivors) fn modify_cast(b: &RunBonuses, d: &AbilityDef, p: &mut Params) {
    let t = &b.talents;
    if t.lead == 0 {
        return;
    }
    if let Some(tree) = TREES.iter().find(|s| s.spells.contains(&d.key)) {
        let k = 1. + t.school[tree.spec as usize];
        p.dmg *= k;
        p.dot *= k;
        if matches!(d.kind, Kind::Immune) {
            p.duration *= k;
        }
        if tree.spec == Frost && t.has(Frost, 20) {
            if d.key == "frostbolt" {
                p.count += 2;
            }
            p.radius *= 1.25;
        }
    }
    if t.has(Tides, 10) && d.kind == Kind::Totem {
        p.duration *= 1.35;
    }
}

fn reduce_cd(r: &mut Run, secs: f32, longest: bool) {
    if longest {
        if let Some(o) = r.abilities.iter_mut().max_by(|a, b| a.cd.total_cmp(&b.cd)) {
            o.cd = (o.cd - secs).max(0.);
        }
    } else {
        for o in &mut r.abilities {
            o.cd = (o.cd - secs).max(0.);
        }
    }
}
pub(in crate::survivors) fn after_cast(r: &mut Run, d: &AbilityDef) {
    let t = &mut r.bonuses.talents;
    if t.lead < 10 {
        return;
    }
    t.casts = t.casts.wrapping_add(1);
    if t.has(Fire, 20) && belongs(Fire, d.key) {
        t.themed += 1;
        if t.themed >= 5 {
            t.pyro = true;
            t.themed = 0;
        }
    }
    if (t.has(Elemental, 10) && belongs(Elemental, d.key))
        || (t.has(Affliction, 10) && belongs(Affliction, d.key))
    {
        t.themed += 1;
        if t.themed >= 3 {
            t.discharge = true;
            t.themed = 0;
        }
    }
    if t.casts.is_multiple_of(4) {
        if t.has(Enhance, 30) {
            t.discharge = true;
        }
        if t.has(Arcane, 10) {
            reduce_cd(r, 1., false);
        } else if t.has(Balance, 10) {
            reduce_cd(r, f32::INFINITY, true);
        }
    }
}

pub(in crate::survivors) fn modify_damage_taken(r: &Run, mut dmg: f32) -> f32 {
    let t = &r.bonuses.talents;
    if t.has(Guard, 20) {
        dmg *= 0.85;
    }
    if t.has(Bulwark, 20) && r.hp < r.stats().max_hp * 0.4 {
        dmg *= 0.55;
    }
    if t.has(Feral, 30) && r.hp < r.stats().max_hp * 0.5 {
        dmg *= 0.6;
    }
    if t.has(Demon, 10) {
        dmg *= 0.8;
    }
    dmg
}
pub(in crate::survivors) fn on_wound(r: &mut Run, dmg: f32, broken: bool) {
    if broken && r.bonuses.talents.has(Discipline, 20) {
        let max = r.stats().max_hp;
        r.hp = (r.hp + 0.08 * max).min(max);
        reduce_cd(r, 2., false);
    }
    let t = &mut r.bonuses.talents;
    if dmg > 0. && t.has(Fury, 10) {
        t.rage = r.elapsed + 4.;
    }
    if r.hp <= 0. && !t.saved && (t.has(Subtlety, 10) || t.has(Tides, 20)) {
        t.saved = true;
        let ratio = if t.has(Tides, 20) { 0.5 } else { 0.2 };
        r.hp = r.stats().max_hp * ratio;
        r.immune_t = 3.;
    }
}

pub(in crate::survivors) fn impact(
    r: &mut Run,
    h: &mut Hit,
    e: &mut Enemy,
    distance: f32,
    rng: &mut Rng,
) {
    let now = r.elapsed;
    let t = &mut r.bonuses.talents;
    if e.exposed_until > now {
        h.damage *= 1.2;
        h.dot *= 1.2;
    }
    if t.lead < 10 {
        return;
    }
    let key = data::ABILITIES
        .iter()
        .find(|d| d.spell == h.spell)
        .map_or("", |d| d.key);
    let bleeding = !e.dots.is_empty();
    if t.has(Arms, 30) && e.hp < e.max_hp * 0.35 {
        h.damage *= 2.;
    }
    if t.has(Enhance, 10) && distance <= 8. {
        h.damage *= 1.25;
    }
    if t.has(Assassin, 20) && bleeding {
        h.damage *= 1.6;
    }
    if t.has(Destruction, 20) && bleeding {
        h.damage *= 1.8;
    }
    if t.has(Retribution, 10) && h.damage > 0. && rng.f32() < 0.30 {
        h.damage *= 1.7;
    }
    if t.has(Elemental, 20) && h.crit {
        h.damage *= 1.4;
    }
    if t.has(Frost, 10) && belongs(Frost, key) {
        if e.root_t > 0. {
            h.damage *= 1.6;
        }
        if rng.f32() < 0.25 {
            e.root_t = e.root_t.max(if e.boss { 0.6 } else { 2. });
            h.mark = 122;
            h.mark_dur = e.root_t;
        }
    }
    if t.has(Survival, 10) && rng.f32() < 0.18 {
        e.root_t = e.root_t.max(if e.boss { 0.6 } else { 2. });
    }
    if t.has(Arms, 30)
        || (t.has(Shadow, 10) && belongs(Shadow, key))
        || (t.has(Enhance, 20) && (key.ends_with("_shock") || key == "lightning_shield"))
    {
        e.exposed_until = now + 5.;
    }
    if h.damage > 0. {
        let (frac, secs) = if t.has(Fire, 10) && belongs(Fire, key) {
            (if h.crit { 0.35 } else { 0.15 }, 4.)
        } else if t.has(Arms, 10) && h.crit {
            (0.20, 4.)
        } else if t.has(Marksman, 10) && h.crit {
            (0.25, 4.)
        } else if t.has(Assassin, 10) {
            (0.22, 4.)
        } else if t.has(Holy, 20) && belongs(Holy, key) {
            (0.25, 4.)
        } else if t.has(Feral, 10) && distance <= 8. {
            (0.3, 4.)
        } else {
            (0., 0.)
        };
        let poison = t.has(Assassin, 10);
        if frac > 0. && !(poison && h.secondary) {
            // The first tick uses the same period as subsequent ticks. Proc durations
            // originate here, outside Params::for_owned, and receive Dusk once.
            let mut combat = r.bonuses.combat;
            t.periodic(&mut combat);
            let (spell, factor) = if t.has(Fire, 10) && belongs(Fire, key) {
                (styles::IGNITE, if h.spell == 11366 { 2. } else { 1. })
            } else if poison {
                (styles::POISON, 1. / 3.)
            } else {
                (h.spell, 1.)
            };
            e.add_dot(enemies::Dot {
                spell,
                unit: 0.,
                dps: h.damage * frac * factor,
                left: secs * (1. + combat.duration),
                tick: combat.period() / if poison { 3. } else { 1. },
            });
        }
        if h.crit && (t.has(Fury, 20) || t.has(Feral, 20)) {
            t.flurry = now + 4.;
        }
        if t.has(Fire, 20) && !h.secondary {
            t.streak = if h.crit { t.streak + 1 } else { 0 };
            if t.streak >= 2 {
                t.pyro = true;
                t.streak = 0;
            }
        }
        let ward = t.has(Discipline, 10) && h.crit;
        let drain = if t.has(Shadow, 30) {
            0.04
        } else if t.has(Feral, 20) && bleeding {
            0.08
        } else {
            0.
        };
        if t.has(Retribution, 20) && h.crit && t.art <= now {
            t.art = now + 1.;
            reduce_cd(r, 2., true);
        }
        if ward || drain > 0. {
            let cap = r.stats().max_hp;
            if ward {
                r.shield = (r.shield + 0.2 * h.damage.min(e.hp))
                    .min(0.3 * cap)
                    .max(r.shield);
                r.shield_t = r.shield_t.max(6.);
            }
            r.hp = (r.hp + drain * h.damage.min(e.hp)).min(cap);
        }
    }
}

#[derive(Component)]
pub(in crate::survivors) struct Ally {
    spec: Spec,
    slot: usize,
    spell: u32,
    next: f32,
    damage: f32,
    delay: f32,
    landing: Option<f32>,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(in crate::survivors) struct SavedAlly {
    slot: usize,
    next: f32,
    landing: Option<f32>,
    pub(in crate::survivors) at: [f32; 3],
}
impl Ally {
    pub(in crate::survivors) fn saved(&self, p: Vec3) -> SavedAlly {
        SavedAlly {
            slot: self.slot,
            next: self.next,
            landing: self.landing,
            at: p.to_array(),
        }
    }
}
impl SavedAlly {
    pub(in crate::survivors) fn spawn(self, cmd: &mut Commands, r: &mut Run) {
        let Some((spec, display, spell, damage, delay)) =
            allies(&r.bonuses.talents).get(self.slot).copied()
        else {
            return;
        };
        let who = units::spawn_unit(
            cmd,
            &UnitSpec {
                serial: r.guid(),
                display,
                scale: if matches!(display, 68 | 169) {
                    1.15
                } else {
                    0.75
                },
                level: 60,
                faction: units::FACTION_FRIENDLY,
                bytes0: 0,
                weapons: &[],
                sheath: 0,
            },
            self.at.into(),
            0.,
        );
        cmd.entity(who).insert(Ally {
            spec,
            slot: self.slot,
            spell,
            next: self.next,
            damage,
            delay,
            landing: self.landing,
        });
    }
}
/// Follower models are real local CreatureDisplayInfo records. Use the scripted unit path,
/// keeping their attacks separate from the cosmetic pickup pets.
pub(super) fn allies(t: &Build) -> Vec<(Spec, u32, u32, f32, f32)> {
    let mut group = Vec::new();
    if t.has(Frost, 30) {
        group.push((Frost, 110, 116, 26., 1.4));
    }
    if t.has(Beast, 10) {
        group.push((
            Beast,
            161,
            78,
            18.,
            if t.has(Beast, 20) { 0.7 } else { 1.4 },
        ));
    }
    if t.has(Beast, 20) {
        group.push((Beast, 320, 78, 22., 0.86));
    }
    if t.has(Tides, 10) {
        group.push((Tides, 1070, 133, 19., 1.7));
    }
    if t.has(Tides, 30) {
        group.push((Tides, 69, 8042, 29., 1.3));
    }
    if t.has(Demon, 10) {
        group.push((Demon, 1130, 6789, 15., 1.5));
    }
    if t.has(Demon, 20) {
        group.extend([(Demon, 169, 78, 35., 1.4), (Demon, 5047, 78, 14., 1.4)]);
    }
    if t.has(Demon, 30) {
        group.push((Demon, 68, 686, 48., 1.6));
    }
    if t.has(Balance, 30) {
        group.extend([(Balance, 864, 5176, 15., 1.5); 3]);
    }
    group
}

#[allow(clippy::too_many_arguments)]
pub(in crate::survivors) fn pulse(
    mut cmds: Commands,
    mut r: ResMut<Run>,
    hero: Query<(Entity, &Transform), With<Hero>>,
    enemies: Query<(Entity, &Transform, &Enemy)>,
    mut fx: Fx,
    mut hits: MessageWriter<Hit>,
    mut pending: ResMut<PendingHits>,
) {
    if r.bonuses.talents.lead < 10 || r.dead_t.is_some() || r.hp <= 0. {
        return;
    }
    let Ok((me, tf)) = hero.single() else { return };
    let pos = tf.translation;
    let now = r.elapsed;
    if !r.bonuses.talents.summoned {
        r.bonuses.talents.summoned = true;
        for (slot, (spec, display, spell, damage, delay)) in
            allies(&r.bonuses.talents).into_iter().enumerate()
        {
            let heavy = matches!(display, 68 | 169);
            let who = units::spawn_unit(
                &mut cmds,
                &UnitSpec {
                    serial: r.guid(),
                    display,
                    scale: if heavy { 1.15 } else { 0.75 },
                    level: 60,
                    faction: units::FACTION_FRIENDLY,
                    bytes0: 0,
                    weapons: &[],
                    sheath: 0,
                },
                if heavy { pos + Vec3::Y * 14. } else { pos },
                0.,
            );
            cmds.entity(who).insert(Ally {
                spec,
                slot,
                spell,
                landing: heavy.then_some(now + 0.8),
                next: now + 0.3,
                damage,
                delay,
            });
        }
    }
    let stats = r.stats();
    let cap = stats.max_hp;
    let mut heal = 0.;
    let mut reset = false;
    let mut prep = false;
    let hp = r.hp;
    let t = &mut r.bonuses.talents;
    if t.due(Arcane, 20, now, 14.) {
        reset = true;
        t.focused = now + 4.;
    }
    if t.due(Arcane, 30, now, 16.) {
        t.mighty = now + 6.;
    }
    if t.due(Beast, 30, now, 15.) {
        t.rage = now + 6.;
    }
    if t.due(Light, 10, now, 10.) {
        t.divine = now + 3.;
        heal += 0.1;
    }
    if t.due(Elemental, 30, now, 10.) {
        reset = true;
        t.divine = now + 3.;
    }
    if t.due(Marksman, 20, now, 12.) {
        t.haste_until = now + 5.;
        t.haste_amount = 0.30;
    }
    if t.due(Combat, 20, now, 14.) {
        t.haste_until = now + 6.;
        t.haste_amount = 0.35;
    }
    if t.due(Subtlety, 20, now, 12.) {
        prep = true;
    }
    if hp < cap * 0.6 && t.due(Life, 10, now, 10.) {
        heal += 0.20;
    }
    let ward = t.due(Guard, 30, now, 12.);
    let light = t.due(Light, 30, now, 16.);
    let dance = t.due(Subtlety, 30, now, 12.);
    if dance {
        t.mighty = now + 5.;
    }
    let tranquility = t.due(Life, 20, now, 14.);
    if reset {
        reduce_cd(&mut r, f32::INFINITY, true);
    }
    if prep {
        r.mobile.cd = 0.;
        reduce_cd(&mut r, 2., false);
    }
    if dance {
        r.vanish(3.);
        fx.cast(me, 1856, &[me], None);
    }
    if ward {
        r.shield = r.shield.max(cap * 0.2);
        r.shield_t = r.shield_t.max(12.);
        fx.impact(me, 17);
    }
    if light {
        heal += 0.25;
        r.immune_t = r.immune_t.max(2.);
        fx.impact(me, 642);
    }
    if tranquility {
        r.heal_rate = r.heal_rate.max(cap * 0.05);
        r.heal_t = r.heal_t.max(5.);
        fx.impact(me, 774);
    }

    // Periodic offense waits for a target, unlike self buffs.
    let mut foes: Vec<_> = enemies
        .iter()
        .filter(|(_, _, e)| !e.dead)
        .map(|(e, tf, foe)| (e, tf.translation, foe, hero::reach(pos, tf.translation)))
        .filter(|(_, _, _, dist)| *dist <= 30.)
        .collect();
    foes.sort_unstable_by(|a, b| a.3.total_cmp(&b.3));
    if !foes.is_empty() {
        let strongest = *foes
            .iter()
            .max_by(|a, b| a.2.hp.total_cmp(&b.2.hp))
            .unwrap();
        let weakest = *foes
            .iter()
            .min_by(|a, b| (a.2.hp / a.2.max_hp).total_cmp(&(b.2.hp / b.2.max_hp)))
            .unwrap();
        let t = &mut r.bonuses.talents;
        let mut fire =
            |spell: u32, target: Entity, base: f32, effect: Effect, splash: f32, delay: f32| {
                let mut h = Hit::direct(spell, target, stats.skill_damage(base), false);
                h.secondary = true;
                h.effect = effect;
                h.splash = splash;
                h.color = units::COLOR_SPELL;
                if spell == 1978 {
                    h.dot = stats.skill_damage(12.);
                    h.dot_dur = 6. * (1. + stats.combat.duration);
                }
                if delay == 0. {
                    hits.write(h);
                } else {
                    pending.0.push((now + delay, h));
                }
            };
        if t.pyro {
            t.pyro = false;
            fx.cast(me, 11366, &[strongest.0], None);
            fire(11366, strongest.0, 100., Effect::None, 3., 0.25);
        }
        let near = foes[0].3;
        if t.discharge {
            t.discharge = false;
            if t.has(Affliction, 10) {
                fx.cast(me, 686, &[strongest.0], None);
                fire(686, strongest.0, 55., Effect::None, 0., 0.2);
            } else if t.has(Elemental, 10) {
                for f in foes.iter().take(3) {
                    fx.cast(me, 403, &[f.0], None);
                    fire(403, f.0, 26., Effect::None, 0., 0.2);
                }
            } else if t.has(Enhance, 30) {
                for f in foes.iter().take_while(|f| f.3 <= 13.).take(12) {
                    fx.impact(f.0, 421);
                    fire(421, f.0, 46., Effect::Stun(1.), 0., 0.);
                }
            }
        }
        if near < 9. && t.due(Fury, 30, now, 10.) {
            t.storm_left = 6;
            t.storm_next = now;
        }
        if t.storm_left > 0 && t.storm_next <= now {
            t.storm_next = now + 0.5;
            t.storm_left -= 1;
            fx.cast(me, 1680, &[], None);
            for f in foes.iter().take_while(|f| f.3 <= 9.) {
                fire(1680, f.0, 26., Effect::None, 0., 0.);
            }
        }
        if near <= 10. && t.due(Guard, 10, now, 7.) {
            fx.cast(me, 6343, &[], None);
            for f in foes.iter().take_while(|f| f.3 <= 10.) {
                fire(6343, f.0, 32., Effect::Stun(1.5), 0., 0.);
            }
        }
        if t.due(Light, 20, now, 6.) {
            heal += 0.05;
            for f in foes.iter().take(3) {
                fx.impact(f.0, 25912);
                fire(25912, f.0, 30., Effect::None, 0., 0.);
            }
        }
        if t.due(Bulwark, 30, now, 4.) {
            for f in foes.iter().take(4) {
                fx.impact(f.0, 853);
                fire(853, f.0, 38., Effect::Weaken(0.65, 3.), 0., 0.);
            }
        }
        if near <= 10. && t.due(Retribution, 30, now, 5.) {
            fx.cast(me, 2812, &[], None);
            for (i, f) in foes.iter().take(3).enumerate() {
                fx.cast(me, 24275, &[f.0], None);
                fire(24275, f.0, 38., Effect::None, 2., 0.12 * (i + 1) as f32);
            }
            for f in foes.iter().take_while(|f| f.3 <= 10.) {
                fire(2812, f.0, 54., Effect::Drain(0.08), 0., 0.);
            }
        }
        if t.due(Marksman, 30, now, 3.) {
            fx.cast(me, 19434, &[weakest.0], None);
            fire(
                19434,
                weakest.0,
                if weakest.2.hp < weakest.2.max_hp * 0.3 {
                    260.
                } else {
                    65.
                },
                Effect::None,
                0.,
                0.1,
            );
        }
        if t.due(Survival, 30, now, 6.) {
            for f in foes.iter().take(3) {
                fx.impact(f.0, 1978);
                fire(1978, f.0, 18., Effect::Stun(3.), 0., 0.);
            }
        }
        if t.has(Assassin, 30)
            && foes.iter().any(|f| !f.2.dots.is_empty())
            && t.due(Assassin, 30, now, 4.)
        {
            for f in foes.iter().filter(|f| !f.2.dots.is_empty()).take(12) {
                fx.impact(f.0, 1943);
                fire(1943, f.0, 36., Effect::None, 3., 0.);
            }
        }
        let spree = near < 12. && t.due(Combat, 30, now, 8.);
        if spree {
            let line = flat(strongest.1 - pos).normalize_or(Vec3::X);
            fx.cast(me, 13877, &[strongest.0], None);
            for f in &foes {
                let off = flat(f.1 - pos);
                let along = off.dot(line);
                if (0.0..=20.).contains(&along) && (off - line * along).length() < 2.2 {
                    fire(13877, f.0, 55., Effect::None, 0., along / 36.);
                }
            }
            for (i, f) in foes.iter().take_while(|f| f.3 <= 12.).take(5).enumerate() {
                fx.impact(f.0, 1752);
                fire(1752, f.0, 85., Effect::None, 0., i as f32 * 0.07);
            }
        }
        if t.due(Discipline, 30, now, 5.) {
            fx.cast(me, 585, &[strongest.0], None);
            for i in 0..3 {
                fire(
                    585,
                    strongest.0,
                    35.,
                    Effect::Drain(0.15),
                    0.,
                    i as f32 * 0.35,
                );
            }
        }
        if t.due(Holy, 10, now, 6.) {
            heal += 0.06;
            fx.cast(me, 15237, &[], None);
            for f in foes.iter().take_while(|f| f.3 <= 9.) {
                fire(15237, f.0, 27., Effect::None, 0., 0.);
            }
        }
        if t.due(Holy, 30, now, 5.) {
            let mut high = foes.clone();
            high.sort_unstable_by(|a, b| b.2.hp.total_cmp(&a.2.hp));
            for f in high.iter().take(3) {
                fx.impact(f.0, 14914);
                fire(14914, f.0, 51., Effect::Stun(2.), 0., 0.);
            }
        }
        if t.due(Balance, 20, now, 6.) {
            for f in foes.iter().take(8) {
                fx.impact(f.0, 2912);
                fire(2912, f.0, 36., Effect::None, 0., 0.);
            }
        }
        let flames = t.due(Fire, 30, now, 8.);
        let consecrate = near <= 10. && t.due(Bulwark, 10, now, 8.);
        let rain = t.due(Destruction, 30, now, 9.);
        if spree {
            r.immune_t = r.immune_t.max(1.);
        }
        if flames {
            fire(2120, foes[0].0, 45., Effect::Stun(2.), 5., 0.);
            crate::survivors::abilities::trigger_area(
                &mut cmds,
                &mut r,
                &mut fx,
                me,
                "flamestrike",
                foes[0].1,
                4.,
            );
        }
        if consecrate {
            crate::survivors::abilities::trigger_area(
                &mut cmds,
                &mut r,
                &mut fx,
                me,
                "consecration",
                pos,
                5.,
            );
        }
        if rain {
            crate::survivors::abilities::trigger_area(
                &mut cmds,
                &mut r,
                &mut fx,
                me,
                "rain_of_fire",
                strongest.1,
                6.,
            );
        }
    }
    if heal > 0. {
        let amount = (cap - r.hp).min(heal * cap);
        if amount > 0. {
            r.hp += amount;
            fx.number(me, amount, false, units::COLOR_HEAL);
        }
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(in crate::survivors) fn summon_tick(
    time: Res<Time>,
    r: Res<Run>,
    world: Ground,
    hero: Query<&Transform, (With<Hero>, Without<Ally>)>,
    enemies: Query<(Entity, &Transform, &Enemy), Without<Ally>>,
    mut allies: Query<(Entity, &mut Ally, &mut Transform, &mut MovementState)>,
    mut pending: ResMut<PendingHits>,
    mut fx: Fx,
    mut hits: MessageWriter<Hit>,
) {
    if allies.is_empty() || r.dead_t.is_some() {
        return;
    }
    let Ok(tf) = hero.single() else { return };
    let pos = tf.translation;
    let t = &r.bonuses.talents;
    let stats = r.stats();
    let power = |base| stats.skill_damage(base) * (1. + stats.combat.summon);
    let active_totems = allies.iter().filter(|(_, a, ..)| a.spec == Tides).count();
    for (e, mut a, mut body, mut movement) in &mut allies {
        let target = enemies
            .iter()
            .filter(|(_, _, n)| !n.dead)
            .map(|(id, p, _)| (id, p.translation, hero::reach(p.translation, pos)))
            .filter(|f| f.2 <= 24.)
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some(land) = a.landing {
            let at = target.map_or(pos, |f| f.1);
            if land > r.elapsed {
                let frac = (land - r.elapsed) / 0.8;
                body.translation = at + Vec3::Y * 14. * frac * frac;
                continue;
            }
            a.landing = None;
            body.translation = at;
            fx.cast(e, 23056, &[], Some(at));
            if let Some((target, ..)) = target {
                let mut meteor = Hit::direct(23056, target, power(70.), false);
                meteor.splash = 7.;
                meteor.secondary = true;
                meteor.effect = Effect::Stun(1.5);
                hits.write(meteor);
            }
        }
        let melee = a.spell == 78 || a.spec == Balance;
        let angle = 2.4 * a.slot as f32;
        let anchor = pos + Vec3::new(angle.cos(), 0., angle.sin()) * 3.1;
        let goal = if a.spec == Tides {
            if hero::reach(body.translation, pos) > 12. || body.translation == pos {
                anchor
            } else {
                body.translation
            }
        } else if melee {
            target.map_or(anchor, |f| f.1)
        } else {
            anchor
        };
        let d = flat(goal - body.translation);
        let follow_gap = if melee && target.is_some() { 1.4 } else { 0.35 };
        let speed = if d.length() > follow_gap {
            if a.spec == Beast && d.length() > 4. {
                33.
            } else {
                12.
            }
        } else {
            0.
        };
        if d.length() > 38. || a.spec == Tides {
            body.translation = if a.spec == Tides { goal } else { anchor };
        } else {
            body.translation += d.normalize_or_zero() * (time.delta_secs() * speed).min(d.length());
        }
        body.translation.y = world
            .terrain_height_under(body.translation)
            .unwrap_or(pos.y);
        movement.speed = speed;
        movement.flags = if speed > 0. { move_flags::FORWARD } else { 0 };
        if speed > 0. {
            body.rotation = Quat::from_rotation_y(units::yaw_toward(d));
        }
        let Some((victim, p, _)) = target else {
            continue;
        };
        if a.next > r.elapsed || (melee && hero::reach(p, body.translation) > 3.2) {
            continue;
        }
        let (interval, scale) = crate::survivors::math::cadence(a.delay, stats.haste);
        a.next = r.elapsed + interval;
        body.rotation = Quat::from_rotation_y(units::yaw_toward(p - body.translation));
        let damage = power(a.damage)
            * scale
            * if a.spec == Demon && t.has(Demon, 30) {
                1.6
            } else {
                1.
            };
        let mut h = Hit::direct(a.spell, victim, damage, false);
        h.secondary = true;
        match a.spec {
            Frost => {
                h.effect = Effect::Root(1.);
                h.splash = 4.;
                h.mark = 116;
                h.mark_dur = 1.;
                // The first bolt freezes. The second lands during the freeze and shatters it.
                let mut shatter = h.clone();
                shatter.effect = Effect::None;
                shatter.mark = 0;
                shatter.damage *= 1.15;
                pending.0.push((r.elapsed + 0.18, shatter));
                fx.cast(e, 116, &[victim], None);
            }
            Tides if active_totems >= 2 => {
                h.splash = 5.;
                let mut blast = Hit::direct(1535, victim, damage * 0.7, false);
                blast.splash = 5.;
                blast.secondary = true;
                pending.0.push((r.elapsed + 0.15, blast));
                fx.cast(e, 1535, &[], Some(p));
            }
            Beast => {
                if t.has(Beast, 20) {
                    h.dot = damage * 0.25;
                    h.dot_dur = 4. * (1. + stats.combat.duration);
                }
                if t.has(Beast, 30) {
                    h.splash = 4.;
                }
            }
            Demon if a.spell == 6789 => h.effect = Effect::Drain(0.12),
            Demon if t.has(Demon, 20) => {
                h.splash = 4.;
                h.effect = Effect::Drain(0.03);
            }
            _ => {}
        }
        if melee {
            fx.swing(e, victim, damage);
        } else {
            fx.cast(e, a.spell, &[victim], None);
        }
        hits.write(h);
    }
}

/// UNIT_FIELD_DISPLAYID is watched by the ordinary model/animation swap system.
pub(in crate::survivors) fn shape(
    r: Res<Run>,
    mut heroes: Query<&mut crate::net::ObjectStore, With<Hero>>,
) {
    let t = &r.bonuses.talents;
    let display = if t.has(Feral, 30) || r.primary() == Feral {
        if r.hp >= r.stats().max_hp * 0.5 {
            892
        } else {
            2281
        }
    } else if t.has(Life, 30) {
        864
    } else {
        return;
    };
    if let Ok(mut store) = heroes.single_mut() {
        if store.0.unit_displayid() != Some(display) {
            store
                .0
                .merge(benilla_protocol::messages::ObjectFields::from_pairs(&[(
                    131,
                    display as u32,
                )]));
        }
    }
}
