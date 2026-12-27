//! Independent passive selections for each of the three saved point allocations.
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
    pub icon: u32,
    pub name: (&'static str, &'static str),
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

pub(super) fn equip(b: &mut RunBonuses, class: u8, c: Choices) {
    if c.utility[0] {
        b.speed += 0.18;
        b.defense.dodge = 0.15;
    } else {
        b.max_hp += 0.25;
        b.armor += 4.;
    }
    if c.utility[1] {
        b.defense.ward = true;
        b.regen += 1.5;
    } else {
        b.combat.leech += 0.01;
    }
    if c.utility[2] {
        b.crit += 0.1;
        b.combat.crit_bonus += 0.30;
    } else {
        b.haste += 0.12;
        b.area += 0.15;
    }
    if c.utility[3] {
        b.combat.reduction += 0.12;
        b.combat.reflect += 0.50;
    } else {
        b.defense.rescue = true;
    }
    for (i, s) in crate::survivors::draft::branches(class)
        .into_iter()
        .enumerate()
    {
        if b.talents.points[s as usize] >= 10 {
            if c.single[i] {
                b.combat.elite_damage += 0.15;
            } else {
                b.area += 0.12;
            }
        }
    }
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

fn route_priority(n: &Talent, current: u8) -> impl Ord {
    use nodes::Boost::*;
    let priority = match nodes::node(n.id).map(|e| e.1) {
        Some(School) => 5,
        Some(Power | Haste | Crit) => 4,
        Some(Area | Health | Armor) => 3,
        _ => 1,
    };
    (n.row, priority, current, std::cmp::Reverse(n.id))
}

/// An ordered, legal route through the actual DBC rows. At each step pick a node
/// that is already reachable. This is shared by the guide and loadout preview.
pub(in crate::survivors) fn route(
    catalog: &TalentCatalog,
    primary: Spec,
    secondary: Spec,
    budget: u32,
) -> Ranks {
    let caps = if primary == Spec::Fire && secondary == Spec::Frost {
        [20, 20, 11]
    } else {
        [31, 20, 51]
    };
    let mut result = Ranks::new();
    let mut remaining = budget.min(LIMIT);
    for (spec, cap) in [(primary, caps[0]), (secondary, caps[1]), (primary, caps[2])] {
        if remaining == 0 {
            break;
        }
        let Some(tree) = TREES.iter().find(|t| t.spec == spec) else {
            continue;
        };
        let nodes = catalog.talents_in_tab(tree.tab);
        // Retain existing ranks when Frostfire returns to its first tree. The
        // DBC's prerequisite arrows never leave the current tab. Count points
        // in lower rows once instead of formatting a key per node per trial.
        let mut lower = [0u32; 7];
        let mut ranks = Vec::with_capacity(nodes.len());
        for n in nodes {
            let have = rank(&result, n.id);
            ranks.push(have);
            for total in lower.iter_mut().skip(n.row as usize + 1) {
                *total += u32::from(have);
            }
        }
        for _ in 0..remaining.min(cap) {
            let Some((i, n)) = nodes
                .iter()
                .enumerate()
                .filter(|&(i, n)| {
                    u32::from(ranks[i]) < n.max_rank()
                        && lower.get(n.row as usize).is_some_and(|&v| v >= 5 * n.row)
                        && (n.prereq_talent == 0
                            || nodes.iter().zip(&ranks).any(|(p, &have)| {
                                p.id == n.prereq_talent && u32::from(have) > n.prereq_rank
                            }))
                })
                .max_by_key(|&(i, n)| route_priority(n, ranks[i]))
            else {
                break;
            };
            ranks[i] += 1;
            for total in lower.iter_mut().skip(n.row as usize + 1) {
                *total += 1;
            }
            remaining -= 1;
        }
        for (n, have) in nodes.iter().zip(ranks) {
            if have > 0 {
                result.insert(n.id.to_string(), have);
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_choice_changes_combat_and_defense_timers_are_independent() {
        let mut r = Run::default();
        let a = &mut r.bonuses;
        a.talents.points[Spec::Arms as usize] = 10;
        equip(a, 1, Choices::default());
        assert!(
            a.armor > 0. && a.max_hp > 0. && a.haste > 0. && a.area > 0.25 && a.combat.leech > 0.
        );
        r.hp = -100.;
        rescue(&mut r);
        assert_eq!(r.immune_t, 3.);
        assert!(r.bonuses.defense.repel);
        r.hp = -5.;
        r.elapsed = 59.;
        rescue(&mut r);
        assert!(r.hp < 0.);
        r.elapsed = 60.;
        rescue(&mut r);
        assert_eq!(r.hp, 1.);
        let mut r = Run::default();
        let b = &mut r.bonuses;
        b.talents.points[Spec::Arms as usize] = 10;
        equip(
            b,
            1,
            Choices {
                utility: [true; 4],
                single: [true; 3],
            },
        );
        assert!(
            b.speed > 0.
                && b.defense.dodge > 0.
                && b.regen > 0.
                && b.crit > 0.
                && b.combat.crit_bonus > 0.
        );
        assert!(b.combat.reduction > 0. && b.combat.reflect > 0. && b.combat.elite_damage > 0.);
        ward(&mut r, 100.);
        ward(&mut r, 100.);
        assert_eq!(r.shield, 12.);
        r.shield = 0.;
        r.elapsed = 12.;
        ward(&mut r, 100.);
        assert_eq!(r.shield, 12.);
    }
    #[test]
    fn highlighted_routes_are_spendable_at_every_budget() {
        let p = benilla_formats::wow_data_or_skip!();
        let mut c = benilla_formats::open_chain(&p).unwrap();
        let catalog = benilla_formats::load_talent_catalog(&mut c).unwrap();
        for style in crate::survivors::styles::STYLES {
            let class = data::CLASSES
                .iter()
                .find(|c| crate::survivors::draft::branches(c.id).contains(&style.main))
                .unwrap();
            let mut manual = Ranks::new();
            for budget in 0..=LIMIT {
                // Compare every ranked node with the ordinary manual eligibility
                // rules, including the third leg of the split Fire/Frost route.
                if budget > 0 {
                    let off = if style.main == Spec::Fire && style.off == Spec::Frost {
                        (21..=40).contains(&budget)
                    } else {
                        budget > 31
                    };
                    let spec = if off { style.off } else { style.main };
                    let tab = TREES.iter().find(|t| t.spec == spec).unwrap().tab;
                    let nodes = catalog.talents_in_tab(tab);
                    let n = nodes
                        .iter()
                        .filter(|n| {
                            u32::from(rank(&manual, n.id)) < n.max_rank()
                                && eligible(nodes, n, &manual)
                        })
                        .max_by_key(|n| route_priority(n, rank(&manual, n.id)))
                        .unwrap();
                    *manual.entry(n.id.to_string()).or_default() += 1;
                }
                let book = route(&catalog, style.main, style.off, budget);
                assert_eq!(book, manual, "{:?} at {budget}", style.main);
                assert_eq!(spent(&book), budget);
                assert_eq!(repair(&catalog, class.id, budget, &book), book);
            }
        }
    }
}
