//! Balance buckets and the order credits are spent in (FR-CR-5, FR-CR-6):
//! monthly plan credits, then bonus lots (draws, rollover; soonest expiry
//! first), then prepaid top-ups, then overage inside the cap.

use serde::{Deserialize, Serialize};

/// A parcel of bonus credits. Lots expire; plan credits and top-ups are not lots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lot {
    pub id: u64,
    pub credits: i64,
    /// Unix ms, or `None` when the lot never expires.
    pub expires_at: Option<i64>,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bucket {
    Monthly,
    Bonus,
    Prepaid,
}

impl Bucket {
    pub fn parse(s: &str) -> Option<Bucket> {
        match s {
            "monthly" => Some(Bucket::Monthly),
            "bonus" => Some(Bucket::Bonus),
            "prepaid" => Some(Bucket::Prepaid),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Bucket::Monthly => "monthly",
            Bucket::Bonus => "bonus",
            Bucket::Prepaid => "prepaid",
        }
    }
}

/// How much overage a spend may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OveragePolicy {
    /// The plan has no overage, or the cap is zero.
    None,
    /// Overage up to this many credits in the period.
    Capped(i64),
    Unlimited,
}

/// Where a spend took its credits from, so a release puts them back exactly.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spend {
    pub monthly: i64,
    pub lots: Vec<SpendLot>,
    pub prepaid: i64,
    pub overage: i64,
    /// The wallet's period counter when the spend was made. A spend of an
    /// earlier period does not put its plan credits or overage back.
    #[serde(default)]
    pub epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpendLot {
    pub id: u64,
    pub credits: i64,
    pub expires_at: Option<i64>,
}

impl Spend {
    pub fn total(&self) -> i64 {
        self.monthly
            + self.lots.iter().map(|l| l.credits).sum::<i64>()
            + self.prepaid
            + self.overage
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpendError {
    /// Not enough credits, and no overage is allowed.
    Insufficient { available: i64, required: i64 },
    /// Overage is allowed but the cap would be passed.
    CapReached { cap: i64, used: i64, required: i64 },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wallet {
    pub monthly: i64,
    pub lots: Vec<Lot>,
    pub prepaid: i64,
    pub overage_used: i64,
    pub next_lot_id: u64,
    /// Counts renewals. Plan credits and overage belong to one period only.
    #[serde(default)]
    pub epoch: u64,
    /// Where the last renewal carried unused plan credits until, if it did.
    #[serde(default)]
    pub carry_until: Option<i64>,
}

/// What a renewal changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renewed {
    /// Overage used in the period that ended; billed on its invoice.
    pub overage_used: i64,
    /// Plan credits left unused at renewal.
    pub leftover: i64,
    /// Part of the leftover that moved into a rollover lot.
    pub rolled_over: i64,
}

impl Wallet {
    /// Drop expired lots. Returns the credits that expired.
    pub fn expire(&mut self, now: i64) -> i64 {
        let mut gone = 0;
        self.lots.retain(|l| {
            let dead = l.expires_at.is_some_and(|e| e <= now);
            if dead {
                gone += l.credits;
            }
            !dead
        });
        gone
    }

    pub fn bonus(&self, now: i64) -> i64 {
        self.lots
            .iter()
            .filter(|l| l.expires_at.is_none_or(|e| e > now))
            .map(|l| l.credits)
            .sum()
    }

    /// Credits that can be spent without overage.
    pub fn available(&self, now: i64) -> i64 {
        self.monthly + self.bonus(now) + self.prepaid
    }

    fn lot_order(&self, now: i64) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..self.lots.len())
            .filter(|&i| self.lots[i].expires_at.is_none_or(|e| e > now))
            .collect();
        // Soonest expiry first; lots that never expire last; ties by age.
        idx.sort_by_key(|&i| (self.lots[i].expires_at.unwrap_or(i64::MAX), self.lots[i].id));
        idx
    }

    pub fn spend(
        &mut self,
        credits: i64,
        now: i64,
        policy: OveragePolicy,
    ) -> Result<Spend, SpendError> {
        let mut out = Spend {
            epoch: self.epoch,
            ..Spend::default()
        };
        if credits <= 0 {
            return Ok(out);
        }
        self.expire(now);
        let available = self.available(now);
        let overage_needed = (credits - available).max(0);
        if overage_needed > 0 {
            match policy {
                OveragePolicy::None => {
                    return Err(SpendError::Insufficient {
                        available,
                        required: credits,
                    });
                }
                OveragePolicy::Capped(cap) => {
                    if cap <= 0 {
                        return Err(SpendError::Insufficient {
                            available,
                            required: credits,
                        });
                    }
                    if self.overage_used + overage_needed > cap {
                        return Err(SpendError::CapReached {
                            cap,
                            used: self.overage_used,
                            required: credits,
                        });
                    }
                }
                OveragePolicy::Unlimited => {}
            }
        }
        let mut left = credits;
        let take = |from: &mut i64, left: &mut i64| -> i64 {
            let n = (*from).min(*left);
            *from -= n;
            *left -= n;
            n
        };
        out.monthly = take(&mut self.monthly, &mut left);
        for i in self.lot_order(now) {
            if left == 0 {
                break;
            }
            let lot = &mut self.lots[i];
            let n = take(&mut lot.credits, &mut left);
            if n > 0 {
                out.lots.push(SpendLot {
                    id: lot.id,
                    credits: n,
                    expires_at: lot.expires_at,
                });
            }
        }
        self.lots.retain(|l| l.credits > 0);
        out.prepaid = take(&mut self.prepaid, &mut left);
        out.overage = left;
        self.overage_used += left;
        Ok(out)
    }

    /// Put a spend back (release of a failed or expired reservation).
    ///
    /// Plan credits and overage belong to the period they were spent in. If a
    /// renewal came in between, the new period already has its own full grant
    /// and a fresh overage counter, so putting the old amounts back would hand
    /// out the old period's credits again (or erase new overage). Those plan
    /// credits go where a renewal would have put them: into the rollover lot
    /// when the last renewal carried one, otherwise they lapse with the period.
    pub fn refund(&mut self, s: &Spend, now: i64) {
        if s.epoch == self.epoch {
            self.monthly += s.monthly;
            self.overage_used = (self.overage_used - s.overage).max(0);
        } else if s.monthly > 0
            && let Some(until) = self.carry_until.filter(|u| *u > now)
        {
            self.next_lot_id += 1;
            self.lots.push(Lot {
                id: self.next_lot_id,
                credits: s.monthly,
                expires_at: Some(until),
                source: "rollover".into(),
            });
        }
        self.prepaid += s.prepaid;
        for sl in &s.lots {
            if let Some(l) = self.lots.iter_mut().find(|l| l.id == sl.id) {
                l.credits += sl.credits;
            } else if sl.expires_at.is_none_or(|e| e > now) {
                self.lots.push(Lot {
                    id: sl.id,
                    credits: sl.credits,
                    expires_at: sl.expires_at,
                    source: "refund".into(),
                });
            }
        }
    }

    /// Add credits to a bucket, or remove them with a negative `delta` (never
    /// below zero). Returns the change that was applied.
    pub fn apply(
        &mut self,
        bucket: Bucket,
        delta: i64,
        expires_at: Option<i64>,
        source: &str,
        now: i64,
    ) -> i64 {
        match (bucket, delta >= 0) {
            (Bucket::Monthly, true) => {
                self.monthly += delta;
                delta
            }
            (Bucket::Prepaid, true) => {
                self.prepaid += delta;
                delta
            }
            (Bucket::Bonus, true) => {
                if delta > 0 {
                    self.next_lot_id += 1;
                    self.lots.push(Lot {
                        id: self.next_lot_id,
                        credits: delta,
                        expires_at,
                        source: source.to_string(),
                    });
                }
                delta
            }
            (Bucket::Monthly, false) => {
                let n = (-delta).min(self.monthly);
                self.monthly -= n;
                -n
            }
            (Bucket::Prepaid, false) => {
                let n = (-delta).min(self.prepaid);
                self.prepaid -= n;
                -n
            }
            (Bucket::Bonus, false) => {
                let mut left = -delta;
                for i in self.lot_order(now) {
                    let n = self.lots[i].credits.min(left);
                    self.lots[i].credits -= n;
                    left -= n;
                    if left == 0 {
                        break;
                    }
                }
                self.lots.retain(|l| l.credits > 0);
                -(-delta - left)
            }
        }
    }

    /// Start a new plan period: unused plan credits go into a rollover lot
    /// when `carry_until` is in the future (the rollover benefit, or a plan
    /// change), then the monthly bucket is set to `new_monthly` and the overage
    /// counter resets.
    pub fn renew(&mut self, new_monthly: i64, carry_until: Option<i64>, now: i64) -> Renewed {
        self.expire(now);
        let leftover = self.monthly;
        let mut rolled_over = 0;
        if let Some(until) = carry_until
            && until > now
            && leftover > 0
        {
            self.next_lot_id += 1;
            self.lots.push(Lot {
                id: self.next_lot_id,
                credits: leftover,
                expires_at: Some(until),
                source: "rollover".into(),
            });
            rolled_over = leftover;
        }
        let overage_used = self.overage_used;
        self.monthly = new_monthly;
        self.overage_used = 0;
        self.epoch += 1;
        self.carry_until = carry_until;
        Renewed {
            overage_used,
            leftover,
            rolled_over,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::SplitMix;

    fn wallet() -> Wallet {
        let mut w = Wallet {
            monthly: 100,
            prepaid: 50,
            ..Wallet::default()
        };
        w.apply(Bucket::Bonus, 30, Some(2_000), "late", 0);
        w.apply(Bucket::Bonus, 20, Some(1_000), "early", 0);
        w.apply(Bucket::Bonus, 10, None, "forever", 0);
        w
    }

    #[test]
    fn spend_order_is_monthly_bonus_prepaid_overage() {
        let mut w = wallet();
        let s = w.spend(100, 0, OveragePolicy::None).unwrap();
        assert_eq!((s.monthly, s.prepaid, s.overage), (100, 0, 0));
        // Next 60: bonus lots, soonest expiry first, never-expiring last.
        let s = w.spend(60, 0, OveragePolicy::None).unwrap();
        assert_eq!(
            s.lots.iter().map(|l| l.credits).collect::<Vec<_>>(),
            vec![20, 30, 10]
        );
        assert_eq!(s.prepaid, 0);
        let s = w.spend(50, 0, OveragePolicy::None).unwrap();
        assert_eq!(s.prepaid, 50);
        assert_eq!(w.available(0), 0);
        let s = w.spend(7, 0, OveragePolicy::Unlimited).unwrap();
        assert_eq!((s.overage, w.overage_used), (7, 7));
    }

    #[test]
    fn partial_spend_across_buckets() {
        let mut w = wallet();
        let s = w.spend(125, 0, OveragePolicy::None).unwrap();
        assert_eq!(s.monthly, 100);
        assert_eq!(
            s.lots.iter().map(|l| (l.id, l.credits)).collect::<Vec<_>>(),
            vec![(2, 20), (1, 5)]
        );
        assert_eq!(s.total(), 125);
        assert_eq!(w.available(0), 210 - 125);
    }

    #[test]
    fn expired_lots_are_not_spent() {
        let mut w = wallet();
        let s = w.spend(150, 1_500, OveragePolicy::None);
        // monthly 100 + lot 30 (expires 2000) + forever 10 + prepaid 50 = 190 left after the early lot expired.
        let s = s.unwrap();
        assert_eq!(s.monthly, 100);
        assert_eq!(s.lots.iter().map(|l| l.credits).sum::<i64>(), 40);
        assert_eq!(s.prepaid, 10);
        assert_eq!(w.available(1_500), 40);
    }

    #[test]
    fn cap_rules() {
        let mut w = Wallet {
            monthly: 10,
            ..Wallet::default()
        };
        assert_eq!(
            w.spend(11, 0, OveragePolicy::None),
            Err(SpendError::Insufficient {
                available: 10,
                required: 11
            })
        );
        assert_eq!(
            w.spend(11, 0, OveragePolicy::Capped(0)),
            Err(SpendError::Insufficient {
                available: 10,
                required: 11
            })
        );
        let s = w.spend(15, 0, OveragePolicy::Capped(5)).unwrap();
        assert_eq!(s.overage, 5);
        assert_eq!(
            w.spend(1, 0, OveragePolicy::Capped(5)),
            Err(SpendError::CapReached {
                cap: 5,
                used: 5,
                required: 1
            })
        );
        // Nothing changes on a refused spend.
        assert_eq!((w.monthly, w.overage_used), (0, 5));
    }

    #[test]
    fn refund_restores_exactly_even_if_a_lot_was_emptied() {
        let mut w = wallet();
        let before = w.clone();
        let s = w.spend(210, 0, OveragePolicy::None).unwrap();
        assert!(w.lots.is_empty());
        w.refund(&s, 0);
        assert_eq!(w.available(0), 210);
        assert_eq!(w.monthly, before.monthly);
        assert_eq!(w.prepaid, before.prepaid);
        let mut ids: Vec<_> = w.lots.iter().map(|l| (l.id, l.credits)).collect();
        ids.sort();
        assert_eq!(ids, vec![(1, 30), (2, 20), (3, 10)]);
        // A lot that expired meanwhile is dropped, not resurrected.
        let mut w = wallet();
        let s = w.spend(210, 0, OveragePolicy::None).unwrap();
        w.refund(&s, 1_500);
        assert_eq!(w.available(1_500), 210 - 20);
    }

    #[test]
    fn spend_and_release_never_create_or_lose_credits() {
        let mut rng = SplitMix(7);
        for round in 0..200 {
            let mut w = Wallet {
                monthly: rng.below(500) as i64,
                prepaid: rng.below(500) as i64,
                ..Wallet::default()
            };
            for i in 0..rng.below(4) {
                w.apply(
                    Bucket::Bonus,
                    1 + rng.below(200) as i64,
                    Some(100 + 100 * i as i64),
                    "t",
                    0,
                );
            }
            let start = w.available(0);
            let mut held: Vec<Spend> = Vec::new();
            for _ in 0..40 {
                if rng.below(3) == 0 && !held.is_empty() {
                    let s = held.swap_remove(rng.below(held.len() as u64) as usize);
                    w.refund(&s, 0);
                } else {
                    let want = 1 + rng.below(120) as i64;
                    let before = w.available(0);
                    match w.spend(want, 0, OveragePolicy::None) {
                        Ok(s) => {
                            assert_eq!(s.total(), want, "round {round}");
                            assert_eq!(w.available(0), before - want);
                            held.push(s);
                        }
                        Err(_) => assert!(want > before),
                    }
                }
                let held_total: i64 = held.iter().map(Spend::total).sum();
                assert_eq!(w.available(0) + held_total, start, "round {round}");
            }
        }
    }

    #[test]
    fn negative_grants_stop_at_zero() {
        let mut w = wallet();
        assert_eq!(w.apply(Bucket::Prepaid, -80, None, "refund", 0), -50);
        assert_eq!(w.apply(Bucket::Bonus, -35, None, "admin", 0), -35);
        assert_eq!(w.bonus(0), 25);
        assert_eq!(w.apply(Bucket::Monthly, -1_000, None, "admin", 0), -100);
    }

    #[test]
    fn renewal_and_rollover() {
        let mut w = Wallet {
            monthly: 40,
            overage_used: 9,
            ..Wallet::default()
        };
        let r = w.renew(1_000, None, 10);
        assert_eq!(
            r,
            Renewed {
                overage_used: 9,
                leftover: 40,
                rolled_over: 0
            }
        );
        assert_eq!((w.monthly, w.overage_used, w.lots.len()), (1_000, 0, 0));
        w.monthly = 300;
        let r = w.renew(1_000, Some(5_000), 10);
        assert_eq!(r.rolled_over, 300);
        assert_eq!(w.lots[0].expires_at, Some(5_000));
        assert_eq!(w.available(10), 1_300);
        // The rollover lot is gone after its three months.
        assert_eq!(w.available(5_000), 1_000);
        // A carry date in the past rolls nothing.
        let mut w = Wallet {
            monthly: 5,
            ..Wallet::default()
        };
        assert_eq!(w.renew(10, Some(5), 10).rolled_over, 0);
    }

    #[test]
    fn a_release_after_a_renewal_does_not_refill_the_new_period() {
        let mut w = Wallet {
            monthly: 100,
            ..Wallet::default()
        };
        // Everything is held by calls still running when the period renews.
        let held = w.spend(100, 0, OveragePolicy::None).unwrap();
        w.renew(100, None, 10);
        assert_eq!(w.available(10), 100);
        w.refund(&held, 10);
        assert_eq!(
            w.available(10),
            100,
            "the old period's credits do not come back"
        );
    }

    #[test]
    fn a_late_release_rolls_over_like_the_renewal_would_have() {
        let mut w = Wallet {
            monthly: 100,
            ..Wallet::default()
        };
        let held = w.spend(60, 0, OveragePolicy::None).unwrap();
        w.renew(100, Some(5_000), 10);
        assert_eq!(w.available(10), 140, "40 unused rolled over");
        w.refund(&held, 10);
        assert_eq!(w.available(10), 200, "the 60 that were held roll over too");
        assert_eq!(
            w.available(5_000),
            100,
            "the rollover lot ends with its time"
        );
    }

    #[test]
    fn a_late_release_does_not_erase_overage_of_the_new_period() {
        let mut w = Wallet::default();
        let held = w.spend(50, 0, OveragePolicy::Unlimited).unwrap();
        assert_eq!(w.overage_used, 50);
        w.renew(0, None, 10);
        w.spend(30, 10, OveragePolicy::Unlimited).unwrap();
        w.refund(&held, 10);
        assert_eq!(w.overage_used, 30);
    }

    #[test]
    fn a_release_in_the_same_period_restores_everything() {
        let mut w = Wallet {
            monthly: 10,
            prepaid: 10,
            ..Wallet::default()
        };
        w.renew(10, None, 5);
        let held = w.spend(20, 6, OveragePolicy::None).unwrap();
        w.refund(&held, 6);
        assert_eq!((w.monthly, w.prepaid), (10, 10));
    }
}
