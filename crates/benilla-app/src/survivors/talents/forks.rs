//! Recommended 7x3 talent routing plus backward-compatible save/defense types.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::survivors) struct Choices {
    pub utility: [bool; 4],
    pub single: [bool; 3],
}

#[derive(Clone, Copy)]
pub(super) struct OptionDef {
    #[allow(dead_code)]
    pub icon: u32,
    pub name: (&'static str, &'static str),
    #[allow(dead_code)]
    pub effect: (&'static str, &'static str),
}

#[rustfmt::skip]
pub(super) const OPTIONS:[[OptionDef;2];5]=[
    [
        OptionDef{icon:871,name:("Ironwall","铁壁承伤"),effect:("+25% maximum health and 4 armor.","最大生命提高 25%，护甲提高 4。")},
        OptionDef{icon:2983,name:("Gale","疾风拉扯"),effect:("+18% speed and 15% chance to dodge melee attacks.","移动速度提高 18%，有 15% 几率闪避近战攻击。")},
    ],
    [
        OptionDef{icon:23881,name:("Siphon","杀戮汲取"),effect:("Heal for 1% of effective damage dealt, including periodic damage.","按有效伤害的 1% 恢复生命，含持续伤害。")},
        OptionDef{icon:17,name:("Arcane Ward","秘法壁垒"),effect:("Regenerate 1.5 HP/s. Gain a shield for 12% of max HP every 12s.","每秒恢复 1.5 生命。每 12 秒获得 12% 最大生命的护盾。")},
    ],
    [
        OptionDef{icon:12042,name:("Cascade","极速蔓延"),effect:("+12% haste and +15% radius.","急速提高 12%，范围半径提高 15%。")},
        OptionDef{icon:19434,name:("Deadeye","致命专注"),effect:("+10% critical chance and +30% critical damage.","暴击率提高 10%，暴击伤害提高 30%。")},
    ],
    [
        OptionDef{icon:642,name:("Last Stand","濒死免死"),effect:("Survive fatal damage, become immune for 3s and repel nearby enemies. 60s cooldown.","承受致命伤害时保留 1 点生命，免疫 3 秒并震退周围敌人，冷却 60 秒。")},
        OptionDef{icon:20230,name:("Reprisal","泰坦反震"),effect:("Reduce incoming damage by 12% and reflect 50% of incoming damage.","常驻减伤 12%，反弹来袭伤害的 50%。")},
    ],
    [
        OptionDef{icon:1449,name:("Cleave","清杂"),effect:("At 10 points in this tree gain +12% radius.","本系投入 10 点后，所有技能范围半径提高 12%。")},
        OptionDef{icon:5308,name:("Boss","首领"),effect:("At 10 points in this tree gain +15% elite and boss damage.","本系投入 10 点后，对精英与首领伤害提高 15%。")},
    ],
];

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(in crate::survivors) struct Defense {
    pub dodge: f32,
    ward: bool,
    pub next_ward: f32,
    rescue: bool,
    pub next_rescue: f32,
    pub repel: bool,
}

pub(in crate::survivors) fn rescue(r: &mut Run) {
    let guard = &mut r.bonuses.defense;
    if r.hp <= 0. && guard.rescue && r.elapsed >= guard.next_rescue {
        r.hp = 1.;
        r.immune_t = r.immune_t.max(3.);
        guard.next_rescue = r.elapsed + 60.;
        guard.repel = true;
    }
}

pub(in crate::survivors) fn ward(r: &mut Run, health: f32) {
    let guard = &mut r.bonuses.defense;
    if guard.ward && r.elapsed >= guard.next_ward {
        guard.next_ward = r.elapsed + 12.;
        if r.shield_t <= 0. {
            r.shield = 0.;
        }
        r.shield = (r.shield + 0.12 * health).max(r.shield);
        r.shield_t = r.shield_t.max(12.);
    }
}

fn route_priority(n: &nodes::TalentNode, current: u8) -> (u8, u8, u8, std::cmp::Reverse<&'static str>) {
    let mile = u8::from(n.milestone);
    let tier = if n.milestone { 10 } else { 7 - n.row };
    (mile, tier, current, std::cmp::Reverse(n.id))
}

/// An ordered, legal route through our 7x3 talent catalog. Always hits 10/20/30 milestones
/// first in the primary tree, then builds the secondary tree cleanly within the budget.
pub(in crate::survivors) fn route(
    _catalog: &TalentCatalog,
    primary: Spec,
    secondary: Spec,
    budget: u32,
) -> Ranks {
    route_custom(primary, secondary, budget)
}

pub(super) fn route_custom(primary: Spec, secondary: Spec, budget: u32) -> Ranks {
    let caps = if primary == Spec::Fire && secondary == Spec::Frost {
        [20, 20, 51]
    } else {
        [31, 20, 51]
    };
    let mut result = Ranks::new();
    let mut remaining = budget.min(LIMIT);
    for (spec, cap) in [(primary, caps[0]), (secondary, caps[1]), (primary, caps[2])] {
        if remaining == 0 {
            break;
        }
        let mut spent_here = tree_points(spec, &result);
        while remaining > 0 && spent_here < cap {
            let pick = nodes::tree_nodes(spec)
                .filter(|n| {
                    let cur = rank(&result, n.id);
                    cur < n.max_rank && eligible(n, &result)
                })
                .max_by_key(|n| route_priority(n, rank(&result, n.id)));
            let Some(chosen) = pick else { break };
            *result.entry(chosen.id.to_owned()).or_default() += 1;
            remaining -= 1;
            spent_here += 1;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlighted_routes_are_spendable_at_every_budget() {
        let p = benilla_formats::wow_data_or_skip!();
        let mut c = benilla_formats::open_chain(&p).unwrap();
        let catalog = benilla_formats::load_talent_catalog(&mut c).unwrap();
        for style in crate::survivors::styles::STYLES {
            let class = data::CLASSES
                .iter()
                .find(|c| crate::survivors::draft::branches(c.id).contains(&style.main))
                .unwrap()
                .id;
            for budget in [0, 5, 11, 21, 31, 51] {
                let book = route(&catalog, style.main, style.off, budget);
                assert_eq!(repair(class, budget, &book), book);
                assert!(spent(&book) <= budget);
            }
        }
    }
}
