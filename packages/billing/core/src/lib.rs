//! Billing logic for the `billing` domain (ADR-019): plans, credits, benefits
//! and draws. Pure Rust with no `worker` dependency, so all of it is tested
//! with plain `cargo test`. The Worker in `workers/billing` only turns it into
//! HTTP and storage.
//!
//! - [`quote`]: plan and top-up prices from `packages/pricing`.
//! - [`wallet`]: balance buckets and spend order.
//! - [`entitlements`]: settings for the AccountDO and the price of one call.
//! - [`account`]: the AccountDO state machine (reserve, commit, release, grant).
//! - [`period`]: renewal and rollover.
//! - [`plan_change`]: upgrades now with proration, downgrades at the next cycle (ADR-047).
//! - [`gacha`] and [`rewards`]: draws and what their rewards do.
//! - [`jackpot`]: the free public jackpot (DEC-070): config, roll, limits.
//! - [`selection`]: benefit picks and pay suggestions.
//! - [`paylink`], [`polar`], [`refund`]: signed pay links, payment webhooks and refunds.
//! - [`view`]: the console API's JSON shapes.
//! - [`tasks`]: the periodic tasks the single cron trigger runs (DEC-035).

pub mod account;
pub mod entitlements;
pub mod errors;
pub mod gacha;
pub mod jackpot;
pub mod paylink;
pub mod period;
pub mod plan_change;
pub mod polar;
pub mod quote;
pub mod refund;
pub mod rewards;
pub mod selection;
pub mod tasks;
pub mod view;
pub mod wallet;

/// Seeded pseudo-random numbers for tests (SplitMix64). Production randomness
/// comes from the Worker's CSPRNG and is passed in.
#[cfg(test)]
pub(crate) mod testutil {
    pub struct SplitMix(pub u64);

    impl SplitMix {
        #[allow(clippy::should_implement_trait)]
        pub fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        }
        pub fn below(&mut self, n: u64) -> u64 {
            self.next() % n.max(1)
        }
    }
}
