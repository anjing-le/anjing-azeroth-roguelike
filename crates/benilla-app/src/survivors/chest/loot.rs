//! The pending manifest is part of the run. A click consumes one specific row,
//! never a list index that could refer to a new item after another click.
use super::Finale;
use crate::survivors::{
    data, endgame,
    gear::{self, loot_table, Piece, Relic},
    mounts,
    profile::AccountSave,
    Notice, Rng, Run,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(in crate::survivors) enum Prize {
    Coins,
    Gear(Piece),
    Relic(Relic),
    Mount(usize),
}

pub(super) fn roll(r: &Run, a: &mut AccountSave, rng: &mut Rng) -> Vec<Prize> {
    let mut items = Vec::new();
    if r.journey.hall.is_none() {
        items.extend(
            loot_table::roll_items(r, a, rng, r.journey.zone, 4)
                .into_iter()
                .map(Prize::Gear),
        );
    }
    items.extend(mounts::rewards(r, a).map(Prize::Mount));
    items.extend(
        gear::boss_relics(r, a, rng)
            .into_iter()
            .flatten()
            .map(Prize::Relic),
    );
    items.push(Prize::Coins);
    items
}

impl Run {
    pub(super) fn pending_loot(&self) -> Option<&[Prize]> {
        match &self.finale {
            Some(Finale::Picking(rows)) => Some(rows),
            _ => None,
        }
    }

    pub(in crate::survivors) fn valid_loot(&self) -> bool {
        let Some(rows) = self.pending_loot() else {
            return true;
        };
        let Some(class) = data::CLASSES.iter().position(|c| c.id == self.class.id) else {
            return false;
        };
        !rows.is_empty()
            && rows.iter().enumerate().all(|(i, prize)| {
                !rows[..i].contains(prize)
                    && match *prize {
                        Prize::Coins => true,
                        Prize::Gear(p) => {
                            self.journey.hall.is_none()
                                && self.journey.zone < loot_table::ZONES.len()
                                && loot_table::drops(class, self.journey.zone, 4)
                                    .any(|item| item == p)
                        }
                        Prize::Relic(relic) => {
                            relic.valid()
                                && relic.skill().is_none_or(|d| {
                                    self.abilities.iter().any(|o| o.def.key == d.key)
                                })
                        }
                        Prize::Mount(index) => mounts::eligible(index, self),
                    }
            })
    }
}

impl Prize {
    /// None means a stale click. Some(true) is the only path to the fork.
    pub(super) fn claim(self, r: &mut Run, a: &mut AccountSave) -> Option<bool> {
        let Some(Finale::Picking(rows)) = &mut r.finale else {
            return None;
        };
        let i = rows.iter().position(|&p| p == self)?;
        rows.remove(i);
        let last = rows.is_empty();
        let sound = match self {
            Self::Coins => {
                endgame::claim_purse(r, a);
                None
            }
            Self::Gear(p) => match p.collect(a, r.difficulty.rank()) {
                gear::Acquisition::Duplicate(coins) => {
                    r.coins(coins);
                    None
                }
                _ => Some(p.rank(a)),
            },
            Self::Relic(relic) => {
                relic.collect(r, a);
                Some(if relic.skill().is_some() { 5 } else { 3 })
            }
            Self::Mount(i) => {
                if a.mounts.grant(i) {
                    r.announce(Notice::Mount(i), 2.);
                }
                Some(5)
            }
        };
        r.sounds.pickup(sound);
        if last {
            r.finale = None;
            super::heal(r);
            endgame::finish_cache(r, a);
        }
        Some(last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::{zones, Owned};
    fn staged() -> (Run, AccountSave) {
        let mut r = Run::default();
        r.abilities.push(Owned {
            affixes: Default::default(),
            def: data::ability(r.class.start),
            cd: 0.,
            level: 1,
        });
        r.bonuses.nums.insert("gear_drop".into(), 100.);
        let mut a = AccountSave::default();
        let manifest = roll(&r, &mut a, &mut Rng(9321));
        r.finale = Some(Finale::Picking(manifest));
        (r, a)
    }

    #[test]
    fn pending_items_are_not_grants_and_only_the_last_click_clears() {
        let (mut r, mut a) = staged();
        let initial = r.pending_loot().unwrap().to_vec();
        assert!(initial.iter().any(|p| matches!(p, Prize::Gear(_))));
        assert!(initial.iter().any(|p| matches!(p, Prize::Mount(_))));
        assert_eq!(
            initial
                .iter()
                .filter(|p| matches!(p, Prize::Relic(_)))
                .count(),
            2
        );
        assert!(r.valid_loot());
        assert!(a.hero().collected_gear.is_empty() && a.codex_discovered.is_empty());
        assert!(!a.mounts.owns(4));
        assert_eq!(a.gold, 0);
        let mut pending = initial.clone();
        while let Some(p) = pending.pop() {
            let last = pending.is_empty();
            assert_eq!(p.claim(&mut r, &mut a), Some(last));
            assert_eq!((a.gold, r.run_gold), (0, 55));
            let saved = a.to_json().unwrap();
            r = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
            a = AccountSave::from_json(&saved).unwrap();
            let before = a.clone();
            assert_eq!(p.claim(&mut r, &mut a), None);
            assert_eq!(a, before);
            assert!(r.valid_loot());
            assert_eq!(r.pending_loot().unwrap_or_default(), pending.as_slice());
            assert_eq!(r.won, last);
            assert_eq!(zones::unlocked(&a, 1), last);
        }
        assert_eq!(a.hero().collected_gear.len(), 1);
        assert_eq!(a.codex_discovered.len(), 2);
        assert!(a.mounts.owns(4));
        assert_eq!(r.journey.regions, 1);
    }

    #[test]
    fn invalid_duplicate_or_foreign_chest_rows_cannot_be_resumed() {
        let (mut r, _) = staged();
        for rows in [
            vec![],
            vec![Prize::Coins, Prize::Coins],
            vec![Prize::Mount(999)],
            vec![Prize::Gear(Piece {
                class: 99,
                slot: 9,
                tier: 9,
            })],
        ] {
            r.finale = Some(Finale::Picking(rows));
            assert!(!r.valid_loot());
        }
    }

    #[test]
    fn endless_purse_pays_once_before_either_exit() {
        let (mut r, mut a) = staged();
        r.journey.floor = 3;
        r.journey.cleared = true;
        r.finale = Some(Finale::Picking(vec![Prize::Coins]));
        assert_eq!(Prize::Coins.claim(&mut r, &mut a), Some(true));
        assert_eq!(
            (a.gold, r.run_gold, a.marks, r.journey.floor_xp),
            (0, 230, 28, 180)
        );
        endgame::next_floor(&mut r, &mut a);
        assert_eq!(
            (a.gold, r.run_gold, a.marks, r.journey.floor_xp),
            (0, 230, 28, 180)
        );
        assert_eq!(r.journey.floor, 4);
        assert!(!r.won);
    }
}
