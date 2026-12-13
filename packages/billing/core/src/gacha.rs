//! Draws (FR-GA-1 to FR-GA-4). The server rolls: the caller passes 16 bytes
//! from a CSPRNG, so this module stays pure and testable with seeded input.
//! Odds, pity and guarantees come from `packages/pricing/gacha.json`.

use fnchain_shared_core::pricing::{Gacha, Pricing};
use fnchain_shared_core::{ApiError, ApiResult, codes};
use serde::{Deserialize, Serialize};

/// Draw counters of one account.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawState {
    /// Pulls since the last legendary, across periods.
    pub pity: i64,
    /// Pulls left over from the previous period. They last one more period.
    pub pulls_carried: i64,
    /// Pulls granted in this period.
    pub pulls_current: i64,
    /// Best rarity rank dropped in this period, if any pull was made.
    pub period_best: Option<usize>,
}

impl DrawState {
    pub fn available(&self) -> i64 {
        self.pulls_carried + self.pulls_current
    }

    /// Start a new period: what is left of this period's pulls carries over
    /// one period, older carried pulls expire, and the period's best resets.
    pub fn new_period(&mut self, grant: i64) {
        self.pulls_carried = self.pulls_current;
        self.pulls_current = grant;
        self.period_best = None;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullResult {
    pub rarity: String,
    pub reward_id: String,
    pub pity_before: i64,
    pub pity_after: i64,
    /// Pity or the monthly guarantee decided the rarity.
    pub guaranteed: bool,
}

fn u64_at(b: &[u8; 16], at: usize) -> u64 {
    let mut x = [0u8; 8];
    x.copy_from_slice(&b[at..at + 8]);
    u64::from_be_bytes(x)
}

/// Rarity for a roll, by the configured weights. Bias from the modulo is below 2^-57.
pub fn roll_rarity(g: &Gacha, roll: u64) -> usize {
    let total: i64 = g.rarities.iter().map(|r| r.weight).sum();
    let mut x = (roll % total.max(1) as u64) as i64;
    for (i, r) in g.rarities.iter().enumerate() {
        if x < r.weight {
            return i;
        }
        x -= r.weight;
    }
    g.rarities.len().saturating_sub(1)
}

/// One pull. `guarantee` is the rarity the plan guarantees each period.
pub fn pull(
    p: &Pricing,
    st: &mut DrawState,
    guarantee: Option<&str>,
    random: [u8; 16],
) -> ApiResult<PullResult> {
    let g = &p.gacha;
    if st.available() <= 0 {
        return Err(ApiError::of(&codes::NO_PULLS_LEFT));
    }
    // Carried pulls go first; the period's guarantee rides on its own last pull.
    let last_of_period = if st.pulls_carried > 0 {
        st.pulls_carried -= 1;
        false
    } else {
        st.pulls_current -= 1;
        st.pulls_current == 0
    };

    let mut rank = roll_rarity(g, u64_at(&random, 0));
    let mut guaranteed = false;
    let legendary = g.rarities.len() - 1;
    if st.pity + 1 >= g.pity.legendary_hard_pity && rank != legendary {
        rank = legendary;
        guaranteed = true;
    }
    let best = st.period_best.map_or(rank, |b| b.max(rank));
    if last_of_period
        && let Some(want) = guarantee.and_then(|id| p.rarity_rank(id))
        && best < want
    {
        rank = want;
        guaranteed = true;
    }
    st.period_best = Some(st.period_best.map_or(rank, |b| b.max(rank)));

    let rarity = &g.rarities[rank];
    let pool: Vec<_> = g.rewards.iter().filter(|r| r.rarity == rarity.id).collect();
    if pool.is_empty() {
        return Err(ApiError::internal(format!(
            "no rewards for rarity {}",
            rarity.id
        )));
    }
    let reward = pool[(u64_at(&random, 8) % pool.len() as u64) as usize];

    let pity_before = st.pity;
    st.pity = if rank == legendary { 0 } else { st.pity + 1 };
    Ok(PullResult {
        rarity: rarity.id.clone(),
        reward_id: reward.id.clone(),
        pity_before,
        pity_after: st.pity,
        guaranteed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::SplitMix;

    fn bytes(rng: &mut SplitMix) -> [u8; 16] {
        let mut b = [0u8; 16];
        b[..8].copy_from_slice(&rng.next().to_be_bytes());
        b[8..].copy_from_slice(&rng.next().to_be_bytes());
        b
    }

    fn state(pulls: i64) -> DrawState {
        DrawState {
            pulls_current: pulls,
            ..DrawState::default()
        }
    }

    const N: u64 = 1_000_000;

    /// The odds a player sees are the weights in config: one million seeded
    /// rolls land within 0.2 percentage points of each.
    #[test]
    fn rarity_odds_match_the_weights() {
        let p = Pricing::get();
        let mut rng = SplitMix(0x5eed_0001);
        let mut counts = vec![0u64; p.gacha.rarities.len()];
        for _ in 0..N {
            counts[roll_rarity(&p.gacha, rng.next())] += 1;
        }
        for (r, c) in p.gacha.rarities.iter().zip(&counts) {
            let pct = *c as f64 * 100.0 / N as f64;
            assert!(
                (pct - r.weight as f64).abs() <= 0.2,
                "{}: {pct:.3}% vs {}%",
                r.id,
                r.weight
            );
        }
    }

    /// The same through the full pull path, with pity and guarantee out of the
    /// way (a config with no hard pity), including a uniform pick of rewards.
    #[test]
    fn pull_path_matches_the_weights_without_pity() {
        let mut p = Pricing::get().clone();
        p.gacha.pity.legendary_hard_pity = i64::MAX;
        let mut rng = SplitMix(0x5eed_0002);
        let mut counts = vec![0u64; p.gacha.rarities.len()];
        let mut rewards = std::collections::BTreeMap::<String, u64>::new();
        let mut st = state(N as i64);
        for _ in 0..N {
            let r = pull(&p, &mut st, None, bytes(&mut rng)).unwrap();
            counts[p.rarity_rank(&r.rarity).unwrap()] += 1;
            *rewards.entry(r.reward_id).or_default() += 1;
            assert!(!r.guaranteed);
        }
        for (r, c) in p.gacha.rarities.iter().zip(&counts) {
            let pct = *c as f64 * 100.0 / N as f64;
            assert!(
                (pct - r.weight as f64).abs() <= 0.2,
                "{}: {pct:.3}% vs {}%",
                r.id,
                r.weight
            );
        }
        // Every reward of a rarity is equally likely.
        for r in &p.gacha.rarities {
            let pool: Vec<_> = p
                .gacha
                .rewards
                .iter()
                .filter(|x| x.rarity == r.id)
                .collect();
            let expect = r.weight as f64 / pool.len() as f64;
            for rw in pool {
                let pct = *rewards.get(&rw.id).unwrap_or(&0) as f64 * 100.0 / N as f64;
                assert!(
                    (pct - expect).abs() <= 0.2,
                    "{}: {pct:.3}% vs {expect:.3}%",
                    rw.id
                );
            }
        }
    }

    /// With the real config the hard pity lifts the legendary rate to the
    /// truncated-geometric value, and no streak ever passes the pity.
    #[test]
    fn hard_pity_bounds_the_streak_and_sets_the_legendary_rate() {
        let p = Pricing::get();
        let hard = p.gacha.pity.legendary_hard_pity;
        let q = 1.0 - p.gacha.rarities.last().unwrap().weight as f64 / 100.0;
        let expected_rate = (1.0 - q) / (1.0 - q.powi(hard as i32));
        let mut rng = SplitMix(0x5eed_0003);
        let mut st = state(N as i64);
        let (mut legendary, mut streak, mut longest) = (0u64, 0i64, 0i64);
        for _ in 0..N {
            let r = pull(p, &mut st, None, bytes(&mut rng)).unwrap();
            if r.rarity == "legendary" {
                legendary += 1;
                streak = 0;
            } else {
                streak += 1;
                longest = longest.max(streak);
            }
        }
        assert!(longest < hard, "{longest}");
        let rate = legendary as f64 / N as f64;
        assert!(
            (rate - expected_rate).abs() <= 0.002,
            "{rate:.4} vs {expected_rate:.4}"
        );
    }

    #[test]
    fn the_hard_pity_pull_is_legendary_and_resets() {
        let p = Pricing::get();
        let mut st = state(5);
        st.pity = p.gacha.pity.legendary_hard_pity - 1;
        let r = pull(p, &mut st, None, [0; 16]).unwrap();
        assert_eq!(r.rarity, "legendary");
        assert!(r.guaranteed);
        assert_eq!((r.pity_before, r.pity_after), (49, 0));
        let r = pull(p, &mut st, None, [0; 16]).unwrap();
        assert_eq!(
            (r.pity_before, r.pity_after, r.rarity.as_str()),
            (0, 1, "common")
        );
    }

    #[test]
    fn monthly_guarantee_upgrades_only_the_last_pull_of_a_dry_period() {
        let p = Pricing::get();
        // All-zero roll is common. PRO guarantees rare: the last of 3 pulls upgrades.
        let mut st = state(3);
        let a = pull(p, &mut st, Some("rare"), [0; 16]).unwrap();
        let b = pull(p, &mut st, Some("rare"), [0; 16]).unwrap();
        let c = pull(p, &mut st, Some("rare"), [0; 16]).unwrap();
        assert_eq!(
            (a.rarity.as_str(), b.rarity.as_str(), c.rarity.as_str()),
            ("common", "common", "rare")
        );
        assert!((!a.guaranteed) && (!b.guaranteed) && c.guaranteed);
        // A period that already dropped a rare is left alone.
        let mut st = state(2);
        let mut hit = [0u8; 16];
        hit[7] = 62; // roll 62 -> rare
        let first = pull(p, &mut st, Some("rare"), hit).unwrap();
        assert_eq!(first.rarity, "rare");
        let last = pull(p, &mut st, Some("rare"), [0; 16]).unwrap();
        assert_eq!((last.rarity.as_str(), last.guaranteed), ("common", false));
        // A one-pull plan with an epic guarantee: that pull is epic.
        let mut st = state(1);
        assert_eq!(
            pull(p, &mut st, Some("epic"), [0; 16]).unwrap().rarity,
            "epic"
        );
        // No guarantee on LITE.
        let mut st = state(1);
        assert_eq!(pull(p, &mut st, None, [0; 16]).unwrap().rarity, "common");
    }

    #[test]
    fn carried_pulls_go_first_and_do_not_trigger_the_guarantee() {
        let p = Pricing::get();
        let mut st = DrawState {
            pulls_carried: 1,
            pulls_current: 1,
            ..DrawState::default()
        };
        let first = pull(p, &mut st, Some("epic"), [0; 16]).unwrap();
        assert_eq!((first.rarity.as_str(), first.guaranteed), ("common", false));
        assert_eq!((st.pulls_carried, st.pulls_current), (0, 1));
        let last = pull(p, &mut st, Some("epic"), [0; 16]).unwrap();
        assert_eq!(last.rarity, "epic");
    }

    #[test]
    fn no_pulls_left() {
        let mut st = state(0);
        let e = pull(Pricing::get(), &mut st, None, [0; 16]).unwrap_err();
        assert_eq!(e.code(), "no_pulls_left");
    }

    #[test]
    fn unused_pulls_carry_over_one_period_only() {
        let mut st = state(3);
        st.new_period(3);
        assert_eq!((st.pulls_carried, st.pulls_current), (3, 3));
        st.new_period(3);
        assert_eq!(
            (st.pulls_carried, st.pulls_current),
            (3, 3),
            "the first carried 3 expired"
        );
        st.pulls_current = 0;
        st.new_period(3);
        assert_eq!(st.pulls_carried, 0);
    }
}
