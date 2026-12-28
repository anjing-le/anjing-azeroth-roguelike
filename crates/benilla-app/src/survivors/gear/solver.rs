//! Exact packing on eight armor slots. After one family has been processed its
//! only effect on later choices is the occupied slot mask and the score.
pub(super) const ARMOR: [usize; 8] = [0, 1, 3, 6, 7, 8, 4, 5];
pub(super) const EMPTY: u8 = u8::MAX;
pub(super) type Stock = [[Option<u8>; 8]; 7];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Plan {
    pub slots: [u8; 8],
    pub score: i32,
}
const NONE: Plan = Plan {
    slots: [EMPTY; 8],
    score: -1,
};

/// First maximize complete pairs, then four-piece effects, then affinity and
/// owned item quality. Unmatched singles may fill holes but a 3/3/2 split is illegal.
fn value(tier: usize, mask: usize, stock: &Stock, weights: &[u8; 7]) -> i32 {
    let n = mask.count_ones() as i32;
    let mut quality = 0;
    for i in 0..8 {
        if mask & (1 << i) != 0 {
            quality += i32::from(stock[tier][i].unwrap_or_default().min(super::sets::EPIC));
        }
    }
    (n / 2) * 100_000
        + i32::from(n == 4) * 10_000
        + (n / 2) * i32::from(weights[tier]) * 100
        + quality * 4
        + n
}

pub(super) fn best(stock: &Stock, weights: [u8; 7]) -> Plan {
    let mut dp = [NONE; 256];
    dp[0].score = 0;
    for tier in 0..7 {
        let mut owned = 0usize;
        for i in 0..8 {
            if stock[tier][i].is_some() {
                owned |= 1 << i;
            }
        }
        if owned == 0 {
            continue;
        }
        let mut next = dp;
        let mut take = owned;
        while take != 0 {
            if matches!(take.count_ones(), 1 | 2 | 4) {
                let gain = value(tier, take, stock, &weights);
                // Visit only disjoint predecessors. Never use two subsets of the same tier.
                let free = 255 ^ take;
                let mut before = free;
                loop {
                    let mut plan = dp[before];
                    let out = &mut next[before | take];
                    if plan.score >= 0 && plan.score + gain > out.score {
                        plan.score += gain;
                        let mut bits = take;
                        while bits != 0 {
                            plan.slots[bits.trailing_zeros() as usize] = tier as u8;
                            bits &= bits - 1;
                        }
                        *out = plan;
                    }
                    if before == 0 {
                        break;
                    }
                    before = (before - 1) & free;
                }
            }
            take = (take - 1) & owned;
        }
        dp = next;
    }
    dp.into_iter().max_by_key(|p| p.score).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn counts(plan: Plan) -> Vec<usize> {
        let mut out: Vec<_> = (0..7)
            .map(|t| plan.slots.iter().filter(|&&p| p == t).count())
            .filter(|&v| v > 0)
            .collect();
        out.sort_unstable();
        out
    }
    #[test]
    fn all_and_partial_sets_have_no_wasted_triples() {
        let w = [6, 4, 8, 9, 2, 3, 5];
        let full = [[Some(super::super::sets::EPIC); 8]; 7];
        let pick = best(&full, w);
        assert_eq!(counts(pick), vec![4, 4]);
        assert!(pick.slots.iter().all(|s| [2, 3].contains(s)));
        for (items, want) in [
            ([0x0f, 0x30, 0, 0, 0, 0, 0], vec![2, 4]),
            ([3, 12, 48, 192, 0, 0, 0], vec![2, 2, 2, 2]),
            ([7, 56, 192, 0, 0, 0, 0], vec![2, 2, 2]),
            ([7, 56, 192, 0x24, 0, 0, 0], vec![2, 2, 2, 2]),
        ] {
            let stock =
                items.map(|bits| std::array::from_fn(|s| (bits & (1 << s) != 0).then_some(3)));
            assert_eq!(counts(best(&stock, w)), want);
        }
        assert_eq!(best(&[[None; 8]; 7], w).slots, [EMPTY; 8]);
    }
    #[test]
    fn matches_recursive_search_on_sparse_inventories() {
        fn brute(i: usize, stock: &Stock, mask: &mut [usize; 7]) -> i32 {
            if i == 8 {
                if mask.iter().any(|x| matches!(x.count_ones(), 3 | 5..)) {
                    return -1;
                }
                return (0..7).map(|t| value(t, mask[t], stock, &[3; 7])).sum();
            }
            let mut high = brute(i + 1, stock, mask);
            for t in 0..7 {
                if stock[t][i].is_none() {
                    continue;
                }
                mask[t] |= 1 << i;
                high = high.max(brute(i + 1, stock, mask));
                mask[t] ^= 1 << i;
            }
            high
        }
        for seed in 0..20 {
            let stock: Stock = std::array::from_fn(|t| {
                std::array::from_fn(|i| {
                    ((t * 11 + i * 13 + seed * 7 + t * i) % 13 < 4)
                        .then_some(((seed + i + t) % 6) as u8)
                })
            });
            assert_eq!(brute(0, &stock, &mut [0; 7]), best(&stock, [3; 7]).score);
        }
    }
    #[test]
    fn time_full_matrix() {
        let start = std::time::Instant::now();
        for _ in 0..200 {
            std::hint::black_box(best(
                std::hint::black_box(&[[Some(super::super::sets::EPIC); 8]; 7]),
                [3, 4, 8, 7, 2, 6, 5],
            ));
        }
        eprintln!("full inventory mean {:?}", start.elapsed() / 200);
    }
}
