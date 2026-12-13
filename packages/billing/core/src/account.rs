//! The state machine inside one AccountDO (internal-contracts §3): reserve,
//! commit, release, grant and settings. Pure and synchronous, so the Worker
//! only has to load it, call it and save it, and tests can run it natively.

use crate::entitlements::{FreeCounter, Settings, price_call};
use crate::period::month_bounds;
use crate::wallet::Spend;
use crate::wallet::{Bucket, Wallet};
use fnchain_shared_core::pricing::{BenefitEffect, Pricing};
use serde::{Deserialize, Serialize};

/// A reservation not committed within this time is released by the alarm.
pub const RESERVATION_TTL_MS: i64 = 60_000;
/// The longest hold a caller may ask for: a job's credits wait for it this long.
pub const MAX_HOLD_MS: i64 = 3 * 3_600_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Account {
    /// A test balance: refilled each calendar month from `plans.json` `test_mode`.
    pub test: bool,
    pub wallet: Wallet,
    pub settings: Settings,
    pub free: Vec<FreeCounter>,
    /// End of the current test period.
    pub test_period_end: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReserveRequest {
    pub request_id: String,
    pub api_id: String,
    #[serde(default)]
    pub api_version: u32,
    pub key_id: String,
    pub list_credits: i64,
    /// The calling connection's daily limit in credits (OAuth tokens only).
    #[serde(default)]
    pub daily_limit_credits: Option<i64>,
    /// How long to hold, in ms (a job holds until it ends). Default and floor: `RESERVATION_TTL_MS`.
    #[serde(default)]
    pub hold_ms: Option<i64>,
    /// Pay in credits even when a free-call counter would cover the call.
    #[serde(default)]
    pub no_free: bool,
}

/// A day, for the per-connection daily limit. Days are UTC.
pub const DAY_MS: i64 = 86_400_000;

/// The UTC day number of a time.
pub fn day_of(now_ms: i64) -> i64 {
    now_ms.div_euclid(DAY_MS)
}

/// Milliseconds until the next UTC midnight.
pub fn ms_to_next_day(now_ms: i64) -> i64 {
    DAY_MS - now_ms.rem_euclid(DAY_MS)
}

/// Whether a connection may spend `price` more credits today: what it has
/// spent plus what is held for calls in flight plus this call must stay within
/// `limit`. Integers only; a sum that overflows is over the limit. A call that
/// costs nothing always passes.
pub fn within_daily_limit(limit: i64, spent: i64, held: i64, price: i64) -> bool {
    price <= 0
        || spent
            .checked_add(held)
            .and_then(|s| s.checked_add(price))
            .is_some_and(|total| total <= limit.max(0))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reservation {
    pub id: String,
    pub api_id: String,
    pub key_id: String,
    /// Credits this call costs after benefits (may be 0).
    pub credits: i64,
    pub spend: Spend,
    /// Free counter that pays for this call, put back on release.
    pub free_ref: Option<String>,
    pub expires_at: i64,
}

impl Reservation {
    /// Hold the credits `hold_ms` from `now` (within the same bounds as a new hold). A hold is
    /// only ever made longer: a job that starts a long run first makes sure its credits are
    /// still held, so a queue that waited past the first hold never runs for free.
    pub fn extend(&mut self, now: i64, hold_ms: i64) {
        let until = now + hold_ms.clamp(RESERVATION_TTL_MS, MAX_HOLD_MS);
        self.expires_at = self.expires_at.max(until);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReserveError {
    ForbiddenTier {
        tier: String,
    },
    /// Plan credits and prepaid top-ups do not cover the call (DEC-050).
    Insufficient {
        required: i64,
        remaining: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub delta: i64,
    pub bucket: String,
    pub reason: String,
    #[serde(rename = "ref")]
    pub ref_: String,
    #[serde(default)]
    pub expires_at: Option<i64>,
    /// Marks a period renewal: the monthly bucket is replaced by `delta`.
    #[serde(default)]
    pub renew: Option<Renew>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Renew {
    pub period_start: i64,
    pub period_end: i64,
    /// Unused plan credits move into a lot that lasts until this time
    /// (rollover benefit, or a plan change).
    #[serde(default)]
    pub carry_until: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrantOutcome {
    pub applied: i64,
    pub remaining: i64,
    pub rolled_over: i64,
}

impl Account {
    pub fn new_live(p: &Pricing) -> Account {
        Account {
            test: false,
            wallet: Wallet::default(),
            settings: Settings::free(p),
            free: Vec::new(),
            test_period_end: None,
        }
    }

    /// The `{account}:test` balance, seeded from `plans.json` `test_mode`.
    pub fn new_test(p: &Pricing, now: i64) -> Account {
        let (_, end) = month_bounds(now);
        Account {
            test: true,
            wallet: Wallet {
                monthly: p.test_mode.credits_month.mc(),
                ..Wallet::default()
            },
            settings: Settings::test(p),
            free: Vec::new(),
            test_period_end: Some(end),
        }
    }

    /// Housekeeping before every call: refill a test balance when its month
    /// ended, drop expired lots and free counters.
    pub fn maintain(&mut self, p: &Pricing, now: i64) {
        if self.test
            && let Some(end) = self.test_period_end
            && now >= end
        {
            let (_, next) = month_bounds(now);
            self.wallet.renew(p.test_mode.credits_month.mc(), None, now);
            self.test_period_end = Some(next);
        }
        self.wallet.expire(now);
        self.free.retain(|c| c.until.is_none_or(|u| u > now));
    }

    /// Whether jobs of this account run first: its plan has the priority queue (MAX), or
    /// the `priority_queue` benefit is on (picked in a slot, or won as a trial and not yet over).
    pub fn priority(&self, p: &Pricing, now: i64) -> bool {
        let plan_has = self
            .settings
            .plan_id
            .as_deref()
            .and_then(|id| p.plan(id))
            .is_some_and(|pl| pl.priority_queue);
        plan_has
            || self
                .settings
                .benefits
                .iter()
                .filter(|a| a.until.is_none_or(|u| u > now))
                .filter_map(|a| p.benefit(&a.id))
                .any(|b| matches!(b.effect, BenefitEffect::PriorityQueue))
    }

    pub fn remaining(&self, now: i64) -> i64 {
        self.wallet.available(now)
    }

    /// Price the call, check the tier, hold the credits.
    pub fn reserve(
        &mut self,
        p: &Pricing,
        tier: &str,
        req: &ReserveRequest,
        now: i64,
    ) -> Result<Reservation, ReserveError> {
        self.maintain(p, now);
        if !self.settings.tiers_allowed.iter().any(|t| t == tier) {
            return Err(ReserveError::ForbiddenTier {
                tier: tier.to_string(),
            });
        }
        let no_counters: &[FreeCounter] = &[];
        let price = price_call(
            p,
            &self.settings,
            if req.no_free { no_counters } else { &self.free },
            &req.api_id,
            tier,
            req.list_credits,
            now,
        );
        let remaining = self.remaining(now);
        let spend =
            self.wallet
                .spend(price.credits, now)
                .map_err(|e| ReserveError::Insufficient {
                    required: e.required,
                    remaining,
                })?;
        if let Some(r) = &price.free_ref
            && let Some(c) = self.free.iter_mut().find(|c| c.ref_ == *r)
        {
            c.remaining -= 1;
        }
        Ok(Reservation {
            id: reservation_id(&req.request_id),
            api_id: req.api_id.clone(),
            key_id: req.key_id.clone(),
            credits: price.credits,
            spend,
            free_ref: price.free_ref,
            expires_at: now
                + req
                    .hold_ms
                    .unwrap_or(RESERVATION_TTL_MS)
                    .clamp(RESERVATION_TTL_MS, MAX_HOLD_MS),
        })
    }

    /// Hold nothing: the reservation a self-hosted deployment with billing off makes
    /// (`BILLING_ENABLED` unset, ADR-054). Every tier is allowed and the call costs
    /// 0 credits; the raw event is still written, so usage stays visible.
    pub fn reserve_unmetered(&self, req: &ReserveRequest, now: i64) -> Reservation {
        Reservation {
            id: reservation_id(&req.request_id),
            api_id: req.api_id.clone(),
            key_id: req.key_id.clone(),
            credits: 0,
            spend: Spend::default(),
            free_ref: None,
            expires_at: now
                + req
                    .hold_ms
                    .unwrap_or(RESERVATION_TTL_MS)
                    .clamp(RESERVATION_TTL_MS, MAX_HOLD_MS),
        }
    }

    /// Finish a reservation. Only a 2xx status costs credits (FR-CR-2);
    /// anything else puts everything back. Returns the credits charged.
    pub fn commit(&mut self, r: &Reservation, status: u16, now: i64) -> i64 {
        if (200..300).contains(&status) {
            r.credits
        } else {
            self.release(r, now);
            0
        }
    }

    pub fn release(&mut self, r: &Reservation, now: i64) {
        self.wallet.refund(&r.spend, now);
        if let Some(f) = &r.free_ref
            && let Some(c) = self.free.iter_mut().find(|c| c.ref_ == *f)
        {
            c.remaining += 1;
        }
    }

    /// Apply a grant. The caller has already checked the ref is new.
    pub fn grant(&mut self, g: &Grant, bucket: Bucket, now: i64) -> GrantOutcome {
        if let Some(r) = &g.renew {
            let out = self.wallet.renew(g.delta.max(0), r.carry_until, now);
            self.settings.period_start = Some(r.period_start);
            self.settings.period_end = Some(r.period_end);
            return GrantOutcome {
                applied: g.delta,
                remaining: self.remaining(now),
                rolled_over: out.rolled_over,
            };
        }
        let applied = self
            .wallet
            .apply(bucket, g.delta, g.expires_at, &g.reason, now);
        GrantOutcome {
            applied,
            remaining: self.remaining(now),
            rolled_over: 0,
        }
    }

    /// Replace the settings and add free grants not seen before.
    pub fn apply_settings(&mut self, s: Settings, now: i64) {
        for g in &s.free_grants {
            if !self.free.iter().any(|c| c.ref_ == g.ref_) {
                self.free.push(FreeCounter {
                    ref_: g.ref_.clone(),
                    scope: g.scope.clone(),
                    remaining: g.calls,
                    until: g.until,
                });
            }
        }
        // A test balance keeps its own limits whatever billing pushes.
        if !self.test {
            self.settings = s;
        }
        self.free.retain(|c| c.until.is_none_or(|u| u > now));
    }
}

pub fn reservation_id(request_id: &str) -> String {
    format!(
        "rsv_{}",
        request_id.strip_prefix("req_").unwrap_or(request_id)
    )
}

/// Token bucket for requests per second. Burst is twice the rate. Lives in
/// memory: an evicted object starts with a full bucket.
#[derive(Debug, Clone, Default)]
pub struct RateBucket {
    milli_tokens: i64,
    last_ms: i64,
    primed: bool,
}

impl RateBucket {
    /// Take one token, or say after how many seconds to retry.
    pub fn take(&mut self, rps: i64, now_ms: i64) -> Result<(), i64> {
        let rps = rps.max(1);
        let cap = 2 * rps * 1000;
        if !self.primed {
            self.milli_tokens = cap;
            self.primed = true;
        } else {
            let elapsed = (now_ms - self.last_ms).max(0);
            self.milli_tokens = (self.milli_tokens + elapsed * rps).min(cap);
        }
        self.last_ms = now_ms;
        if self.milli_tokens >= 1000 {
            self.milli_tokens -= 1000;
            Ok(())
        } else {
            let missing = 1000 - self.milli_tokens;
            let wait_ms = (missing + rps - 1) / rps;
            Err(((wait_ms + 999) / 1000).max(1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daily_limit_arithmetic() {
        assert!(
            within_daily_limit(100, 90, 0, 10),
            "exactly at the limit is fine"
        );
        assert!(!within_daily_limit(100, 90, 0, 11));
        assert!(!within_daily_limit(100, 60, 30, 11), "held calls count");
        assert!(
            within_daily_limit(100, 100, 0, 0),
            "a free call passes at the limit"
        );
        assert!(
            !within_daily_limit(0, 0, 0, 1),
            "a zero limit blocks paid calls"
        );
        assert!(!within_daily_limit(i64::MAX, i64::MAX, 1, 1), "no overflow");
        assert_eq!(day_of(86_399_999), 0);
        assert_eq!(day_of(86_400_000), 1);
        assert_eq!(ms_to_next_day(86_400_000 - 5), 5);
        assert_eq!(ms_to_next_day(86_400_000), DAY_MS);
    }
    use crate::entitlements::{SubscriptionView, build_settings};

    fn pro(p: &Pricing, selected: &[&str]) -> Account {
        let sub = SubscriptionView {
            plan_id: "pro".into(),
            billing: "month".into(),
            status: "active".into(),
            period_start: 0,
            period_end: 10_000_000,
            upgrade: None,
        };
        let sel: Vec<String> = selected.iter().map(|s| s.to_string()).collect();
        let mut a = Account::new_live(p);
        a.apply_settings(build_settings(p, 0, Some(&sub), &sel, &[], &[]), 0);
        a.wallet.monthly = 100;
        a
    }
    fn req(id: &str, api: &str, list: i64) -> ReserveRequest {
        ReserveRequest {
            request_id: id.into(),
            api_id: api.into(),
            api_version: 1,
            key_id: "key_1".into(),
            list_credits: list,
            daily_limit_credits: None,
            hold_ms: None,
            no_free: false,
        }
    }

    #[test]
    fn an_extended_hold_only_grows_and_stays_within_the_cap() {
        let p = Pricing::get();
        let mut a = pro(p, &[]);
        let mut r = a
            .reserve(p, "light", &req("req_h", "evm.abi.encode", 5), 0)
            .unwrap();
        assert_eq!(r.expires_at, RESERVATION_TTL_MS);
        r.extend(1_000, 30 * 60_000);
        assert_eq!(r.expires_at, 1_000 + 30 * 60_000);
        r.extend(2_000, RESERVATION_TTL_MS);
        assert_eq!(r.expires_at, 1_000 + 30 * 60_000, "never shorter");
        r.extend(0, i64::MAX);
        assert_eq!(r.expires_at, MAX_HOLD_MS, "capped");
    }

    #[test]
    fn unmetered_reserve_holds_nothing_and_costs_nothing() {
        let p = Pricing::get();
        let mut a = pro(p, &[]);
        let r = a.reserve_unmetered(&req("req_u", "evm.abi.encode", 5), 0);
        assert_eq!((r.credits, r.id.as_str()), (0, "rsv_u"));
        assert_eq!(a.commit(&r, 200, 0), 0);
        assert_eq!(a.remaining(0), 100);
    }

    #[test]
    fn reserve_commit_release() {
        let p = Pricing::get();
        let mut a = pro(p, &[]);
        let r = a
            .reserve(p, "light", &req("req_a", "evm.abi.encode", 5), 0)
            .unwrap();
        assert_eq!((r.credits, a.remaining(0), r.id.as_str()), (5, 95, "rsv_a"));
        assert_eq!(a.commit(&r, 200, 0), 5);
        assert_eq!(a.remaining(0), 95);
        let r = a
            .reserve(p, "light", &req("req_b", "evm.abi.encode", 5), 0)
            .unwrap();
        a.release(&r, 0);
        assert_eq!(a.remaining(0), 95);
        // A failing status released at commit time costs nothing (FR-CR-2).
        let r = a
            .reserve(p, "light", &req("req_c", "evm.abi.encode", 5), 0)
            .unwrap();
        assert_eq!(a.commit(&r, 502, 0), 0);
        assert_eq!(a.remaining(0), 95);
    }

    #[test]
    fn a_timed_out_call_is_released_exactly_once_and_never_charged() {
        let p = Pricing::get();
        let mut a = pro(p, &[]);
        let before = a.remaining(0);
        let r = a
            .reserve(p, "light", &req("req_t", "evm.abi.encode", 5), 0)
            .unwrap();
        assert_eq!(a.remaining(0), before - 5, "held while the call runs");
        // The gateway settles a call with no upstream status as a release (L6).
        a.release(&r, 0);
        assert_eq!(a.remaining(0), before, "released in full, to the credit");
        // The Durable Object deletes the reservation row in the same step, so the
        // alarm cannot find it again and a late commit gets reservation_not_found.
        // A second release of the same row would over-credit; the row guard is
        // what prevents it.
    }

    #[test]
    fn insufficient_credits_reports_what_is_missing() {
        let p = Pricing::get();
        let mut a = pro(p, &[]);
        a.wallet.monthly = 3;
        let e = a
            .reserve(p, "light", &req("req_a", "evm.abi.encode", 5), 0)
            .unwrap_err();
        assert_eq!(
            e,
            ReserveError::Insufficient {
                required: 5,
                remaining: 3
            }
        );
        assert_eq!(a.remaining(0), 3, "a refused reserve holds nothing");
    }

    #[test]
    fn calls_stop_when_plan_and_prepaid_run_out() {
        let p = Pricing::get();
        let mut a = pro(p, &[]);
        a.wallet.monthly = 5;
        a.wallet.prepaid = 5;
        a.reserve(p, "light", &req("req_a", "evm.abi.encode", 5), 0)
            .unwrap();
        a.reserve(p, "light", &req("req_b", "evm.abi.encode", 5), 0)
            .unwrap();
        let e = a
            .reserve(p, "light", &req("req_c", "evm.abi.encode", 5), 0)
            .unwrap_err();
        assert_eq!(
            e,
            ReserveError::Insufficient {
                required: 5,
                remaining: 0
            }
        );
        assert_eq!((a.wallet.monthly, a.wallet.prepaid), (0, 0), "nothing owed");
    }

    #[test]
    fn tier_gate_for_lite_and_test_balances() {
        let p = Pricing::get();
        let mut t = Account::new_test(p, 0);
        assert_eq!(t.wallet.monthly, 100_000);
        let e = t
            .reserve(p, "heavy", &req("req_a", "x", 50), 0)
            .unwrap_err();
        assert_eq!(
            e,
            ReserveError::ForbiddenTier {
                tier: "heavy".into()
            }
        );
        assert!(t.reserve(p, "document", &req("req_b", "x", 20), 0).is_ok());
        // A test balance ignores settings pushed for the live account.
        let live = build_settings(p, 0, None, &[], &[], &[]);
        t.apply_settings(live, 0);
        assert_eq!(t.settings.rps, 10);
    }

    #[test]
    fn test_balance_refills_each_month() {
        let p = Pricing::get();
        let mut t = Account::new_test(p, 0);
        t.wallet.monthly = 4;
        let (_, end) = month_bounds(0);
        t.maintain(p, end - 1);
        assert_eq!(t.wallet.monthly, 4);
        t.maintain(p, end);
        assert_eq!(t.wallet.monthly, 100_000);
        assert_eq!(t.test_period_end, Some(month_bounds(end).1));
    }

    #[test]
    fn free_calls_are_held_and_put_back() {
        let p = Pricing::get();
        let mut a = pro(p, &[]);
        let mut s = a.settings.clone();
        s.free_grants.push(crate::entitlements::FreeGrant {
            ref_: "g1".into(),
            scope: "tier:document".into(),
            calls: 1,
            until: None,
        });
        a.apply_settings(s.clone(), 0);
        a.apply_settings(s, 0); // same ref again: no second counter
        assert_eq!(a.free.len(), 1);
        let r = a
            .reserve(p, "document", &req("req_a", "multi.doc.pdf", 20), 0)
            .unwrap();
        assert_eq!(
            (r.credits, a.free[0].remaining, a.remaining(0)),
            (0, 0, 100)
        );
        let r2 = a
            .reserve(p, "document", &req("req_b", "multi.doc.pdf", 20), 0)
            .unwrap();
        assert_eq!((r2.credits, a.remaining(0)), (20, 80));
        a.release(&r, 0);
        assert_eq!(a.free[0].remaining, 1);
    }

    #[test]
    fn priority_comes_from_the_max_plan_the_benefit_or_a_trial() {
        let p = Pricing::get();
        let now = 10;
        let mut a = pro(p, &[]);
        assert!(!a.priority(p, now), "PRO has no priority by itself");
        let mut s = a.settings.clone();
        s.benefits.push(crate::entitlements::ActiveBenefit {
            id: "priority_queue".into(),
            until: Some(100),
        });
        a.apply_settings(s, now);
        assert!(a.priority(p, now), "a trial switches it on");
        assert!(!a.priority(p, 100), "and off when it ends");
        let mut max = pro(p, &[]);
        let mut s = max.settings.clone();
        s.plan_id = Some("max".into());
        max.apply_settings(s, now);
        assert!(
            max.priority(p, now),
            "MAX jobs go to the priority queue (FR-JOB-7)"
        );
    }

    #[test]
    fn a_hold_is_as_long_as_asked_within_bounds_and_no_free_pays_in_credits() {
        let p = Pricing::get();
        let mut a = pro(p, &[]);
        let mut s = a.settings.clone();
        s.free_grants.push(crate::entitlements::FreeGrant {
            ref_: "g1".into(),
            scope: "api:evm.merkle.distribution".into(),
            calls: 1,
            until: None,
        });
        a.apply_settings(s, 0);
        let mut q = req("req_a", "evm.merkle.distribution", 50);
        q.no_free = true;
        q.hold_ms = Some(MAX_HOLD_MS * 10);
        let r = a.reserve(p, "heavy", &q, 0).unwrap();
        assert_eq!(
            (r.credits, r.free_ref.is_none(), a.free[0].remaining),
            (50, true, 1)
        );
        assert_eq!(r.expires_at, MAX_HOLD_MS, "capped");
        let mut q = req("req_b", "evm.merkle.distribution", 50);
        q.hold_ms = Some(1);
        let r = a.reserve(p, "heavy", &q, 0).unwrap();
        assert_eq!(
            (r.credits, r.expires_at),
            (0, RESERVATION_TTL_MS),
            "a free call, and the floor"
        );
    }

    #[test]
    fn wallet_x2_applies_at_reserve() {
        let p = Pricing::get();
        let mut a = pro(p, &["wallet_x2"]);
        let r = a
            .reserve(p, "light", &req("req_a", "multi.tx.build", 5), 0)
            .unwrap();
        assert_eq!(r.credits, 3);
    }

    #[test]
    fn renewal_grant_resets_the_period() {
        let p = Pricing::get();
        let mut a = pro(p, &[]);
        let g = Grant {
            delta: 20_000_000,
            bucket: "monthly".into(),
            reason: "renewal".into(),
            ref_: "renew:1".into(),
            expires_at: None,
            renew: Some(Renew {
                period_start: 10,
                period_end: 20,
                carry_until: Some(1_000_000),
            }),
        };
        let out = a.grant(&g, Bucket::Monthly, 5);
        assert_eq!(out.rolled_over, 100);
        assert_eq!(out.remaining, 20_000_100);
        assert_eq!(a.settings.period_end, Some(20));
    }

    #[test]
    fn a_lapse_keeps_top_ups_and_owes_nothing() {
        let p = Pricing::get();
        let mut a = pro(p, &[]);
        a.wallet.prepaid = 40;
        // Spend the plan and part of the top-ups, then the plan lapses.
        a.reserve(p, "light", &req("req_a", "evm.abi.encode", 5), 0)
            .unwrap();
        let lapse = Grant {
            delta: 0,
            bucket: "monthly".into(),
            reason: "expiry".into(),
            ref_: "lapse:1".into(),
            expires_at: None,
            renew: Some(Renew {
                period_start: 10,
                period_end: 10,
                carry_until: None,
            }),
        };
        let out = a.grant(&lapse, Bucket::Monthly, 10);
        assert_eq!(
            out,
            GrantOutcome {
                applied: 0,
                remaining: 40,
                rolled_over: 0
            },
            "only the top-ups are left, and the outcome carries nothing to invoice"
        );
        assert_eq!((a.wallet.monthly, a.wallet.prepaid), (0, 40));
    }

    #[test]
    fn rate_bucket_bursts_then_waits() {
        let mut b = RateBucket::default();
        // 10 rps: burst 20.
        for i in 0..20 {
            assert!(b.take(10, 0).is_ok(), "{i}");
        }
        assert_eq!(b.take(10, 0), Err(1));
        // 100 ms later one token is back.
        assert!(b.take(10, 100).is_ok());
        assert!(b.take(10, 100).is_err());
        // After a long pause the bucket is full again, never above the burst.
        for _ in 0..20 {
            assert!(b.take(10, 60_000).is_ok());
        }
        assert!(b.take(10, 60_000).is_err());
        // A slow rate waits whole seconds.
        let mut slow = RateBucket::default();
        for _ in 0..2 {
            assert!(slow.take(1, 0).is_ok());
        }
        assert_eq!(slow.take(1, 0), Err(1));
    }
}
