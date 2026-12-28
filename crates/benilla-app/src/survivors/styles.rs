//! One style per branch, plus frostfire for an even split. Same order as Spec.
use super::talents::Spec::{self, *};

pub(super) struct Style {
    pub main: Spec,
    pub off: Spec,
    pub name: (&'static str, &'static str),
}
#[rustfmt::skip]
pub(super) const STYLES:&[Style;28]=&[
    Style{main:Arcane, off:Fire, name:("Arcane Barrage","奥术连发")},
    Style{main:Fire, off:Arcane, name:("Wildfire","连锁点燃")},
    Style{main:Frost, off:Arcane, name:("Shatter","双箭碎冰")},
    Style{main:Arms, off:Fury, name:("Mortal Wounds","重伤横扫")},
    Style{main:Fury, off:Arms, name:("Bladestorm","狂暴风车")},
    Style{main:Guard, off:Fury, name:("Shockwave","铁壁震击")},
    Style{main:Light, off:Retribution, name:("Daybreak","神圣震击")},
    Style{main:Bulwark, off:Light, name:("Hallowed Ground","庇护奉献")},
    Style{main:Retribution, off:Bulwark, name:("Divine Storm","圣光飞锤")},
    Style{main:Beast, off:Marksman, name:("Twin Fangs","双兽扑咬")},
    Style{main:Marksman, off:Survival, name:("Kill Shot","穿刺狙杀")},
    Style{main:Survival, off:Beast, name:("Trap Master","陷阱伏击")},
    Style{main:Assassin, off:Combat, name:("Venom","剧毒引爆")},
    Style{main:Combat, off:Assassin, name:("Blade Rush","连斩剑气")},
    Style{main:Subtlety, off:Assassin, name:("Shadow Dance","暗影之舞")},
    Style{main:Discipline, off:Holy, name:("Penance","真言苦修")},
    Style{main:Holy, off:Discipline, name:("Radiance","圣光新星")},
    Style{main:Shadow, off:Discipline, name:("Apparitions","幻灵洪流")},
    Style{main:Elemental, off:Tides, name:("Overload","元素过载")},
    Style{main:Enhance, off:Elemental, name:("Stormstrike","风暴打击")},
    Style{main:Tides, off:Elemental, name:("Totem Network","图腾阵地")},
    Style{main:Affliction, off:Destruction, name:("Seeds","腐蚀之种")},
    Style{main:Demon, off:Affliction, name:("Infernal Pact","恶魔契约")},
    Style{main:Destruction, off:Demon, name:("Hellfire","暗影烈焰")},
    Style{main:Balance, off:Life, name:("Starfall","双蚀星落")},
    Style{main:Feral, off:Balance, name:("Claw and Fang","熊豹双形")},
    Style{main:Life, off:Balance, name:("Ancient Grove","生命古树")},
    Style{main:Fire, off:Frost, name:("Frostfire","霜火交织")},
];
pub(super) fn frostfire(points: &[u8; 27]) -> bool {
    points[Fire as usize] >= 20 && points[Frost as usize] >= 20
}
pub(super) fn for_spec(main: Spec, points: &[u8; 27]) -> &'static Style {
    &STYLES[if frostfire(points) { 27 } else { main as usize }]
}

pub(super) const SHADE: u32 = 15473;
pub(super) const PAIN: u32 = 589;
/// The fusion is a Survivors mechanic. Use vanilla Vampiric Embrace for
/// its icon and damage ledger, never a later expansion's spell.
pub(super) const TOUCH: u32 = 15286;
pub(super) const SHADOW_BLAST: u32 = 27812;
pub(super) const TOUCH_POWER: f32 = 1.2;
pub(super) const TOUCH_DRAIN: f32 = 0.06;
pub(super) const SHADOW_COLOR: u32 = 0xFFBF_85FF;

pub(super) fn shadow_dot(spell: u32) -> bool {
    matches!(spell, PAIN | TOUCH)
}
pub(super) const POISON: u32 = 2818;
pub(super) const IGNITE: u32 = 12654;

/// Pain releases stored shadow damage only on a crit. Only original effective hits
/// feed it, so secondary impacts can never amplify their own next generation.
#[derive(Default, Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(super) struct Shadow {
    pub stored: f32,
}
impl Shadow {
    pub fn absorb(&mut self, spell: u32, dealt: f32) {
        if spell != SHADE {
            self.stored += dealt * 0.82;
        }
    }
    pub fn release(&mut self, spell: u32, critical: bool, empowered: bool) -> Option<f32> {
        (shadow_dot(spell) && critical)
            .then(|| std::mem::take(&mut self.stored) * if empowered { 2. } else { 1.25 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unique_styles_and_frostfire_split() {
        assert_eq!(
            STYLES
                .iter()
                .map(|s| s.name.0)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            28
        );
        for (i, s) in STYLES[..27].iter().enumerate() {
            assert_eq!(i, s.main as usize);
            assert_eq!(i / 3, s.off as usize / 3);
            assert_ne!(s.main, s.off);
        }
        let mut p = [0; 27];
        p[Fire as usize] = 20;
        p[Frost as usize] = 20;
        assert_eq!(for_spec(Fire, &p).name.1, "霜火交织");
    }
    #[test]
    fn every_pain_crit_emits_exactly_one_non_recursive_apparition() {
        let mut shadow = Shadow::default();
        let (mut base, mut mirror, mut count) = (0., 0., 0);
        for i in 1..=1000 {
            shadow.absorb(2944, 10.);
            assert!(shadow.release(2944, true, true).is_none());
            let dmg = if i % 4 == 0 { 13.5 } else { 10. };
            base += 10. + dmg;
            shadow.absorb(PAIN, dmg);
            if let Some(hit) = shadow.release(PAIN, i % 4 == 0, true) {
                count += 1;
                mirror += hit;
                shadow.absorb(SHADE, hit);
            }
        }
        assert_eq!(count, 250);
        assert!((0.60..=0.64).contains(&(mirror / (base + mirror))));
        shadow.absorb(TOUCH, 100.);
        assert_eq!(shadow.release(TOUCH, true, true), Some(164.));
    }
}
