//! Local ItemDisplayInfo rows. Names, drop tables and effects are Survivors data.
//! Weapons use their own indices after the seven armor families in the save.
use super::{sets::TIERS, Name, Piece, RunBonuses};
use crate::survivors::{profile::HeroProfile, units::GearVisual};
use Kind::*;
use Power::*;

#[derive(Clone, Copy, Debug)]
enum Kind {
    Greatsword,
    Maul,
    Blade,
    Shield,
    Bow,
    Crossbow,
    Dagger,
    Twins,
    Hammer,
    Staff,
}
#[derive(Clone, Copy, Debug)]
enum Power {
    Rend,
    Frenzy,
    Chain,
    Grace,
    Aegis,
    Harvest,
    Pack,
    Snipe,
    Forked,
    Venom,
    Plague,
    Echoing,
    Ignition,
    Shatter,
    Lunar,
}

pub(super) struct Artifact {
    pub name: Name,
    pub display: u32,
    kind: Kind,
    pub origin: usize,
    power: Power,
}

#[rustfmt::skip]
pub(super) const ALL:[Artifact;27]=[
    Artifact{ name:("Ashkandi","阿什坎迪，兄弟会之剑"), display:31999, kind:Greatsword, origin:9, power:Rend },
    Artifact{ name:("Might of Menethil","米奈希尔之力"), display:35251, kind:Maul, origin:12, power:Frenzy },
    Artifact{ name:("Thunderfury","雷霆之怒，逐风者的祝福之剑"), display:30606, kind:Blade, origin:4, power:Chain },
    Artifact{ name:("The Untamed Blade","狂野之刃"), display:32000, kind:Greatsword, origin:2, power:Grace },
    Artifact{ name:("Red Dragonscale Protector","红龙防护者"), display:31851, kind:Shield, origin:9, power:Aegis },
    Artifact{ name:("Corrupted Ashbringer","堕落的灰烬使者"), display:35097, kind:Greatsword, origin:10, power:Harvest },
    Artifact{ name:("Rhok'delar","伦鲁迪洛尔，上古守护者的长弓"), display:31338, kind:Bow, origin:0, power:Pack },
    Artifact{ name:("Ashjre'thul","埃瑟利苏尔，惩戒之弩"), display:32763, kind:Crossbow, origin:9, power:Snipe },
    Artifact{ name:("Nerubian Slavemaker","蛛魔制奴者"), display:35462, kind:Crossbow, origin:12, power:Forked },
    Artifact{ name:("Perdition's Blade","毁灭之刃"), display:33626, kind:Dagger, origin:4, power:Venom },
    Artifact{ name:("Warblades of the Hakkari","哈卡莱双刃"), display:32580, kind:Twins, origin:6, power:Frenzy },
    Artifact{ name:("Kingsfall","帝陨"), display:35712, kind:Dagger, origin:12, power:Harvest },
    Artifact{ name:("Benediction","祈福"), display:31347, kind:Staff, origin:7, power:Aegis },
    Artifact{ name:("Soulseeker","搜魂者"), display:35242, kind:Staff, origin:12, power:Grace },
    Artifact{ name:("Anathema","咒逐"), display:31346, kind:Staff, origin:1, power:Plague },
    Artifact{ name:("Lok'amir il Romathis","洛卡米尔，伊洛曼希斯"), display:31863, kind:Hammer, origin:9, power:Chain },
    Artifact{ name:("Sulfuras","萨弗拉斯，炎魔拉格纳罗斯之手"), display:29698, kind:Maul, origin:4, power:Rend },
    Artifact{ name:("Staff of the Ruins","废墟法杖"), display:34135, kind:Staff, origin:11, power:Pack },
    Artifact{ name:("Atiesh","埃提耶什，守护者的传说之杖"), display:35631, kind:Staff, origin:12, power:Echoing },
    Artifact{ name:("Staff of Dominance","统御法杖"), display:31249, kind:Staff, origin:3, power:Ignition },
    Artifact{ name:("Staff of the Shadow Flame","暗影烈焰法杖"), display:31964, kind:Staff, origin:9, power:Shatter },
    Artifact{ name:("Brimstone Staff","硫磺法杖"), display:35241, kind:Staff, origin:12, power:Plague },
    Artifact{ name:("Harbinger of Doom","末日先驱"), display:35246, kind:Dagger, origin:10, power:Pack },
    Artifact{ name:("Staff of the Qiraji Prophets","其拉预言者法杖"), display:33420, kind:Staff, origin:11, power:Ignition },
    Artifact{ name:("Staff of the Green Dragon","翡翠龙杖"), display:30971, kind:Staff, origin:5, power:Lunar },
    Artifact{ name:("End of Dreams","梦境之末"), display:35642, kind:Hammer, origin:12, power:Rend },
    Artifact{ name:("Staff of Rampant Growth","猛烈生长法杖"), display:32587, kind:Staff, origin:8, power:Grace },
];

pub(super) fn pieces(class: usize) -> impl Iterator<Item = Piece> {
    (0..3).map(move |i| Piece {
        class,
        tier: TIERS + i,
        slot: 9,
    })
}

impl Piece {
    pub(in crate::survivors) fn signature(self) -> bool {
        self.weapon().is_some()
    }
    pub(super) fn weapon(self) -> Option<&'static Artifact> {
        if self.slot != 9 || self.tier < TIERS || self.tier >= TIERS + 3 {
            return None;
        }
        ALL.get(self.class * 3 + self.tier - TIERS)
    }
}
pub(in crate::survivors) fn offhand(h: &HeroProfile, class: usize) -> Option<GearVisual> {
    let key = h.transmog_gear[9]
        .as_ref()
        .or(h.equipped_gear[9].as_ref())?;
    let artifact = Piece::decode(class, key)?.weapon()?;
    matches!(artifact.kind, Twins).then_some(GearVisual {
        display: 32581,
        inventory_type: 22,
        class: 2,
        subclass: 7,
        sheath: 3,
        material: 1,
    })
}

impl Artifact {
    pub fn visual(&self) -> GearVisual {
        let (subclass, inventory_type, sheath, material) = match self.kind {
            Greatsword => (8, 17, 1, 1),
            Maul => (5, 17, 1, 1),
            Blade | Twins => (7, 13, 3, 1),
            Shield => (6, 14, 4, 1),
            Bow => (2, 15, 0, 2),
            Crossbow => (18, 15, 0, 2),
            Dagger => (15, 13, 3, 1),
            Hammer => (4, 13, 3, 1),
            Staff => (10, 17, 2, 2),
        };
        GearVisual {
            display: self.display,
            inventory_type,
            class: if matches!(self.kind, Shield) { 4 } else { 2 },
            subclass,
            sheath,
            material,
        }
    }
    pub fn description(&self) -> Name {
        match self.power {
            Rend => (
                "Health & armor to power, then leech",
                "血甲转基础伤，终阶吸血",
            ),
            Frenzy => ("Haste and a chance to strike twice", "急速与二次释放"),
            Chain => ("Extra targets and repeat casts", "额外目标与二次释放"),
            Grace => ("Area and regeneration, then leech", "范围与秒回，终阶吸血"),
            Aegis => ("Mitigation and reflection", "减伤与反伤"),
            Harvest => (
                "Elite damage, +4% luck per tier, then leech",
                "精英与首领增伤，每阶幸运 +4%，终阶吸血",
            ),
            Pack => ("Faster, stronger summons", "召唤物攻速与伤害"),
            Snipe => ("Critical chance and damage", "暴击与暴击伤害"),
            Forked => ("Extra targets and area", "弹道分裂与范围"),
            Venom => (
                "Faster ticks, then periodic crits",
                "毒伤跳速，终阶持续伤害可暴击",
            ),
            Plague => (
                "Periodic damage, then critical ticks",
                "持续增伤，终阶持续伤害可暴击",
            ),
            Echoing => ("Double cast, then haste", "二次释放，终阶急速"),
            Ignition => ("Critical damage and burn power", "暴伤与持续伤害"),
            Shatter => ("Extra critical chance and elite damage", "暴击与首领增伤"),
            Lunar => ("Extra targets and periodic damage", "额外目标与持续增伤"),
        }
    }
    pub fn apply(&self, b: &mut RunBonuses, heroic: u8) {
        let rank = if heroic >= 5 {
            3.
        } else if heroic >= 2 {
            2.
        } else {
            1.
        };
        let ult = heroic >= 5;
        let m = &mut b.combat;
        match self.power {
            Rend => {
                m.vital_power += 0.035 * rank;
                if ult {
                    m.leech += 0.005;
                }
            }
            Frenzy => {
                b.haste += 0.08 * rank;
                m.repeat += 0.05 * rank;
            }
            Chain => {
                m.extra_targets += 1 + usize::from(ult);
                m.repeat += 0.06 * rank;
            }
            Grace => {
                b.area += 0.12 * rank;
                b.regen += rank;
                if ult {
                    m.leech += 0.007;
                }
            }
            Aegis => {
                m.reduction += 0.05 * rank;
                m.reflect += 0.5 * rank;
            }
            Harvest => {
                m.elite_damage += 0.20 * rank;
                b.luck += 0.04 * rank;
                if ult {
                    m.leech += 0.012;
                }
            }
            Pack => {
                m.summon += 0.22 * rank;
                b.haste += 0.06 * rank;
            }
            Snipe => {
                b.crit += 0.07 * rank;
                m.crit_bonus += 0.15 * rank;
            }
            Forked => {
                m.extra_targets += rank as usize;
                b.area += 0.08 * rank;
            }
            Venom => {
                m.periodic_speed += 0.16 * rank;
                m.periodic_crit |= ult;
            }
            Plague => {
                m.periodic_damage += 0.20 * rank;
                m.periodic_crit |= ult;
            }
            Echoing => {
                m.repeat += 0.12 * rank;
                if ult {
                    b.haste += 0.15;
                }
            }
            Ignition => {
                m.crit_bonus += 0.18 * rank;
                m.periodic_damage += 0.12 * rank;
            }
            Shatter => {
                b.crit += 0.06 * rank;
                m.elite_damage += 0.13 * rank;
            }
            Lunar => {
                m.extra_targets += 1 + usize::from(ult);
                m.periodic_damage += 0.14 * rank;
            }
        }
    }
}
