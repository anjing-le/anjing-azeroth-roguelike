//! Combat quantities are fractions unless explicitly named as flat damage.
pub(super) const MIN_INTERVAL: f32 = 0.2;
pub(super) const REDUCTION_LIMIT: f32 = 0.80;

#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Combat {
    pub flat: f32,
    pub crit_bonus: f32,
    pub reduction: f32,
    pub reflect: f32,
    pub periodic_speed: f32,
    pub periodic_damage: f32,
    pub periodic_crit: bool,
    pub pain_crit: bool,
    pub elite_damage: f32,
    pub leech: f32,
    pub repeat: f32,
    pub extra_targets: usize,
    pub independent: f32,
    pub summon: f32,
    pub cooldown_cut: f32,
    pub focus: bool,
    pub vulnerability: f32,
    pub vital_power: f32,
    pub duration: f32,
}

impl Combat {
    pub fn against(self, elite: bool) -> f32 {
        if elite {
            1. + self.elite_damage
        } else {
            1.
        }
    }
    pub fn period(self) -> f32 {
        1. / (1. + self.periodic_speed)
    }
    pub fn critical(self, chance: f32) -> f32 {
        2. + self.crit_bonus + (chance - 1.).max(0.)
    }
    pub fn roll(
        self,
        sample: f32,
        chance: f32,
        damage: f32,
        periodic_pain: Option<bool>,
    ) -> (f32, bool) {
        let multiplier = match periodic_pain {
            None => self.critical(chance),
            Some(true) if self.pain_crit => 1.35,
            Some(_) if self.periodic_crit => self.critical(chance).min(1.5),
            _ => return (damage, false),
        };
        if sample < chance.min(1.) {
            (damage * multiplier, true)
        } else {
            (damage, false)
        }
    }
    /// All sources of fixed mitigation share one cap. Immunity and finite shields are separate.
    pub fn mitigate(self, raw: f32, after_talents: f32, armor: f32) -> (f32, f32) {
        let uncapped = after_talents - raw * self.reduction - armor;
        let floor = raw * (1. - REDUCTION_LIMIT);
        (uncapped.max(floor), (floor - uncapped).max(0.))
    }
}

/// Keep throughput continuous even when no more casts can fit in a second.
pub(super) fn cadence(base: f32, haste: f32) -> (f32, f32) {
    if base <= 0. {
        return (MIN_INTERVAL, 1.);
    }
    let raw = base / (1. + haste.max(0.));
    (raw.max(MIN_INTERVAL), (MIN_INTERVAL / raw).max(1.))
}

#[derive(Clone, Copy, Default, Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Vulnerability {
    pub stacks: u8,
    pub next: f32,
    pub until: f32,
}
impl Vulnerability {
    pub fn hit(&mut self, now: f32, rate: f32) -> f32 {
        if rate <= 0. {
            return 1.;
        }
        if self.until < now {
            self.stacks = 0;
        }
        if self.stacks == 0 || now + 0.0001 >= self.next {
            self.next = now + 1.;
            self.stacks = (self.stacks + 1).min(10);
        }
        self.until = now + 2.2;
        1. + rate * f32::from(self.stacks)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::{abilities::Params, data, Owned, Run};
    #[test]
    fn every_cast_keeps_cooldown_and_throughput_past_the_haste_floor() {
        let run = Run::default();
        for def in data::ABILITIES {
            for level in [1, data::MAX_ABILITY_LEVEL] {
                let o = Owned {
                    affixes: Default::default(),
                    def,
                    level,
                    cd: 0.,
                };
                let base = o.base_cooldown() * 0.9;
                for haste in [0., 0.65, 1., 5., 100.] {
                    let mut s = run.stats();
                    s.haste = haste;
                    s.combat.cooldown_cut = 0.1;
                    let cast = Params::for_owned(&o, &s, &run.bonuses);
                    let raw = base / (1. + haste);
                    assert_eq!(cast.cooldown, raw.max(0.2), "{}", def.key);
                    // Time compression raises DPS, not the per-cast damage budget.
                    let compression = (o.duration() / 6.).max(1.);
                    for (actual, original) in
                        [(cast.dmg, def.damage), (cast.dot, def.dot * compression)]
                    {
                        let expected = original * o.damage_mult() * (1. + haste) / base;
                        assert!(
                            (actual / cast.cooldown - expected).abs() <= 1e-5 * expected.max(1.),
                            "{}",
                            def.key
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn simultaneous_damage_ticks_only_build_one_stack_per_second() {
        let mut v = Vulnerability::default();
        for i in 0..31 {
            v.hit(i as f32 / 10., 0.05);
        }
        assert_eq!(v.stacks, 4);
        for i in 4..40 {
            v.hit(i as f32, 0.12);
        }
        assert_eq!(v.stacks, 10);
        assert!((v.hit(40., 0.12) - 2.2).abs() < 0.0001);
        assert_eq!(v.hit(44., 0.05), 1.05);
    }
    #[test]
    fn uncapped_haste_conserves_throughput() {
        assert_eq!(cadence(2., 1.), (1., 1.));
        assert_eq!(cadence(0., 3.), (0.2, 1.));
        for haste in [0., 0.65, 1., 3., 5., 20., 100.] {
            let (time, mult) = cadence(0.8, haste);
            assert!(time >= 0.2 && mult >= 1.);
            assert!((mult / time - (1. + haste) / 0.8).abs() < 0.0001);
        }
    }
    #[test]
    fn direct_and_periodic_crit_are_independent() {
        let mut m = Combat::default();
        assert_eq!(m.roll(0.75, 0.60, 10., None), (10., false));
        assert_eq!(m.roll(0.99, 1.25, 10., None), (22.5, true));
        assert_eq!(m.roll(0., 1.25, 10., Some(false)), (10., false));
        m.pain_crit = true;
        m.periodic_crit = true;
        m.crit_bonus = 0.80;
        assert_eq!(m.roll(0.1, 1.50, 10., Some(true)), (13.5, true));
        assert_eq!(m.roll(0.1, 1.50, 10., Some(false)), (15., true));
        assert_eq!(m.roll(0.1, 1.50, 10., None), (33., true));
    }
    #[test]
    fn only_excess_mitigation_is_recycled() {
        let guard = Combat {
            reduction: 0.25,
            ..Default::default()
        };
        assert_eq!(guard.mitigate(100., 100., 5.), (70., 0.));
        let (damage, overflow) = guard.mitigate(100., 60., 30.);
        assert!((damage - 20.).abs() < 0.0001 && (overflow - 15.).abs() < 0.0001);
    }
}
