//! Class defenses activate automatically under pressure, without steering the hero.

use bevy::prelude::*;

use super::enemies::Enemy;
use super::hero::{self, Hero};
use super::units::Fx;
use super::{Phase, Run};

pub(super) const LEARN_LEVEL: u32 = 5;

#[derive(Resource, Default)]
pub(super) struct Help(pub f32);

/// F or tapping the slot pins its description briefly. Defences remain automatic.
pub(super) fn inspect(
    phase: Res<State<Phase>>,
    run: Res<Run>,
    keys: Res<ButtonInput<KeyCode>>,
    clicks: Res<crate::glue::GlueClicks>,
    button: Query<Entity, With<super::hud::MobilitySlot>>,
    mut help: ResMut<Help>,
) {
    if *phase.get() != Phase::Playing
        || run.training_panel
        || run.picking_loot()
        || run.mobility().is_none()
    {
        help.0 = 0.;
    } else if keys.just_pressed(KeyCode::KeyF) || button.iter().any(|e| clicks.hit(e)) {
        help.0 = if help.0 > run.elapsed {
            0.
        } else {
            run.elapsed + 3.
        };
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Move {
    Stun(f32),
    Freeze(f32),
    /// Run faster by this factor for `secs`.
    Haste(f32),
    /// Break contact once and reduce incoming damage for `secs`.
    Vanish(f32),
    /// Haste, and every enemy within this many yards flees in fear.
    Scatter(f32),
}

pub(super) struct Mobility {
    pub spell: u32,
    pub name: &'static str,
    pub kind: Move,
    pub cooldown: f32,
    pub secs: f32,
    pub desc: &'static str,
}

/// One per class, indexed by class id.
pub(super) fn for_class(class: u8) -> Option<&'static Mobility> {
    MOBILITY.iter().find(|(c, _)| *c == class).map(|(_, m)| m)
}

static MOBILITY: &[(u8, Mobility)] = &[
    (
        1,
        Mobility {
            spell: 12809,
            name: "Concussion Blow",
            kind: Move::Stun(6.0),
            cooldown: 8.0,
            secs: 1.5,
            desc: "Stun the closest attacker within 6 yards for 1.5 sec.",
        },
    ),
    (
        2,
        Mobility {
            spell: 1044,
            name: "Blessing of Freedom",
            kind: Move::Haste(1.6),
            cooldown: 15.0,
            secs: 5.0,
            desc: "Nothing can hold you: run 60% faster for 5 sec.",
        },
    ),
    (
        3,
        Mobility {
            spell: 5118,
            name: "Aspect of the Cheetah",
            kind: Move::Haste(1.7),
            cooldown: 14.0,
            secs: 5.0,
            desc: "Run 70% faster for 5 sec.",
        },
    ),
    (
        4,
        Mobility {
            spell: 2983,
            name: "Sprint",
            kind: Move::Haste(1.8),
            cooldown: 15.0,
            secs: 4.0,
            desc: "Run 80% faster for 4 sec.",
        },
    ),
    (
        5,
        Mobility {
            spell: 586,
            name: "Fade",
            kind: Move::Vanish(1.4),
            cooldown: 18.0,
            secs: 4.0,
            desc: "Push back and slow nearby enemies. Take 70% less damage and run 40% faster for 4 sec.",
        },
    ),
    (
        7,
        Mobility {
            spell: 2645,
            name: "Ghost Wolf",
            kind: Move::Haste(1.6),
            cooldown: 15.0,
            secs: 6.0,
            desc: "Take the form of a ghost wolf, running 60% faster for 6 sec.",
        },
    ),
    (
        8,
        Mobility {
            spell: 122,
            name: "Frost Nova",
            kind: Move::Freeze(8.0),
            cooldown: 10.0,
            secs: 2.5,
            desc: "Freeze enemies within 8 yards for 2.5 sec.",
        },
    ),
    (
        9,
        Mobility {
            spell: 5484,
            name: "Howl of Terror",
            kind: Move::Scatter(12.0),
            cooldown: 20.0,
            secs: 4.0,
            desc: "Howl, sending every enemy within 12 yards fleeing in terror for 4 sec.",
        },
    ),
    (
        11,
        Mobility {
            spell: 1850,
            name: "Dash",
            kind: Move::Haste(1.8),
            cooldown: 15.0,
            secs: 4.0,
            desc: "Run 80% faster for 4 sec.",
        },
    ),
];

/// The mobility's run state, on [`Run`]: cooldown left, and the haste or vanish still running.
#[derive(Default, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(super) struct MobilityState {
    pub cd: f32,
    pub haste: f32,
    pub haste_t: f32,
    pub vanish_t: f32,
    #[serde(default)]
    pub push_back: bool,
}

impl Run {
    pub(super) fn vanish(&mut self, secs: f32) {
        self.mobile.vanish_t = self.mobile.vanish_t.max(secs);
        self.mobile.push_back = true;
    }

    /// The class's mobility once the hero is level enough.
    pub(super) fn mobility(&self) -> Option<&'static Mobility> {
        (self.level >= LEARN_LEVEL)
            .then(|| for_class(self.class.id))
            .flatten()
    }

    /// The run speed's multiplier from a haste still running.
    pub(super) fn haste_mult(&self) -> f32 {
        let haste = if self.mobile.haste_t > 0.0 {
            self.mobile.haste
        } else {
            1.0
        };
        if self.mobile.vanish_t > 0. {
            haste.max(1.4)
        } else {
            haste
        }
    }
}

pub(super) fn cast_mobility(
    time: Res<Time>,
    phase: Res<State<Phase>>,
    mut run: ResMut<Run>,
    hero: Query<(Entity, &Transform), With<Hero>>,
    mut enemies: Query<(Entity, &Transform, &mut Enemy), Without<Hero>>,
    mut fx: Fx,
) {
    if *phase.get() != Phase::Playing
        || run.finale.is_some()
        || run.dead_t.is_some()
        || time.delta_secs() <= 0.
    {
        return;
    }
    let dt = time.delta_secs();
    let m = &mut run.mobile;
    m.cd = (m.cd - dt).max(0.0);
    m.haste_t = (m.haste_t - dt).max(0.0);
    m.vanish_t = (m.vanish_t - dt).max(0.0);
    let Some(def) = run.mobility() else { return };
    if run.mobile.cd > 0. {
        return;
    }
    let Ok((me, tf)) = hero.single() else { return };
    let pos = tf.translation;
    let mut near = 0;
    let mut closest = None;
    let mut dist = f32::MAX;
    for (id, t, en) in &enemies {
        if en.dead || en.orb() {
            continue;
        }
        let d = hero::reach(pos, t.translation);
        if d <= 6. {
            near += 1;
        }
        if d < dist {
            dist = d;
            closest = Some(id);
        }
    }
    if near < 3 && dist > 2.5 && !(dist < 6. && run.hp < run.stats().max_hp * 0.50) {
        return;
    }
    match def.kind {
        Move::Stun(reach) => {
            if dist > reach {
                return;
            }
            let Some(target) = closest else { return };
            if let Ok((_, _, mut en)) = enemies.get_mut(target) {
                en.stun_t = en
                    .stun_t
                    .max(if en.boss { def.secs * 0.3 } else { def.secs });
                fx.cast(me, def.spell, &[target], None);
            }
        }
        Move::Freeze(radius) => {
            fx.cast(me, def.spell, &[], Some(pos));
            for (_, t, mut en) in &mut enemies {
                if !en.dead && hero::reach(pos, t.translation) <= radius {
                    en.root_t = en
                        .root_t
                        .max(if en.boss { def.secs * 0.3 } else { def.secs });
                }
            }
        }
        Move::Haste(x) => {
            fx.cast(me, def.spell, &[me], None);
            run.mobile.haste = x;
            run.mobile.haste_t = def.secs;
        }
        Move::Vanish(x) => {
            fx.cast(me, def.spell, &[me], None);
            run.mobile.haste = x;
            run.mobile.haste_t = def.secs;
            run.vanish(def.secs);
        }
        Move::Scatter(r) => {
            fx.cast(me, def.spell, &[me], None);
            for (_, t, mut en) in &mut enemies {
                if !en.dead && !en.boss && hero::reach(pos, t.translation) <= r {
                    en.fear_t = en.fear_t.max(def.secs);
                }
            }
        }
    }
    run.mobile.cd = def.cooldown;
}
