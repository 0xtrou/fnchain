//! The free public jackpot (DEC-070, ADR-046). Two pots of free credits: people
//! spin on the website, agents spin with the Snapfzz CLI. Every spin wins a
//! prize rolled by weight; a pot that holds less than the prize gives what is
//! left. The config is `packages/pricing/jackpot.json`; this module is pure so
//! the roll, the limits and the pot arithmetic are tested with plain
//! `cargo test`. The AccountDO serialises spins per account and D1 holds the
//! pots (see `snapfzz-billing-account`).

use crate::account::{DAY_MS, day_of};
use serde::{Deserialize, Serialize};
use snapfzz_shared_core::credits::Credits;
use snapfzz_shared_core::time::parse_rfc3339;
use std::sync::OnceLock;

const JACKPOT_JSON: &str = include_str!("../../../pricing/jackpot.json");

/// Where a spin comes from. It decides the pot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    /// A signed-in website session.
    Web,
    /// The Snapfzz CLI signed in with `snapfzz auth login` (an `agt_` connection).
    Cli,
}

impl Channel {
    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Web => "web",
            Channel::Cli => "cli",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pot {
    pub id: String,
    pub name: String,
    pub channel: Channel,
    pub credits: Credits,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prize {
    pub credits: Credits,
    pub weight: i64,
    /// A rarity id from `gacha.json`, so the prize is shown like a draw card.
    pub rarity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Jackpot {
    pub id: String,
    pub name: String,
    pub starts_at: String,
    pub ends_at: Option<String>,
    pub pots: Vec<Pot>,
    pub prizes: Vec<Prize>,
    pub daily_spins: i64,
    pub cooldown_minutes: i64,
    pub credit_expiry_hours: i64,
    pub ip_daily_spins: i64,
    pub recent_wins: i64,
}

/// Why an account cannot spin right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Too soon after the last spin.
    Cooldown { next_at: i64 },
    /// No spins left this UTC day.
    Daily { next_at: i64 },
}

/// What an account may do now, from the times of its earlier spins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Allowance {
    pub spins_left_today: i64,
    /// When the next spin is allowed; `None` means now.
    pub next_spin_at: Option<i64>,
    pub refusal: Option<Refusal>,
}

impl Jackpot {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn get() -> &'static Jackpot {
        static J: OnceLock<Jackpot> = OnceLock::new();
        J.get_or_init(|| {
            Jackpot::parse(JACKPOT_JSON).unwrap_or_else(|e| panic!("jackpot config: {e}"))
        })
    }

    pub fn pot(&self, id: &str) -> Option<&Pot> {
        self.pots.iter().find(|p| p.id == id)
    }

    pub fn pot_for(&self, channel: Channel) -> Option<&Pot> {
        self.pots.iter().find(|p| p.channel == channel)
    }

    /// The D1 row id of a pot: a new jackpot id starts new pots.
    pub fn pot_key(&self, pot_id: &str) -> String {
        format!("{}:{pot_id}", self.id)
    }

    pub fn starts_ms(&self) -> i64 {
        parse_rfc3339(&self.starts_at).unwrap_or(i64::MAX)
    }

    pub fn ends_ms(&self) -> Option<i64> {
        self.ends_at.as_deref().and_then(parse_rfc3339)
    }

    /// Whether spins are taken at `now` (the pots may still be empty).
    pub fn open_at(&self, now: i64) -> bool {
        now >= self.starts_ms() && self.ends_ms().is_none_or(|e| now < e)
    }

    pub fn cooldown_ms(&self) -> i64 {
        self.cooldown_minutes * 60_000
    }

    pub fn expiry_ms(&self) -> i64 {
        self.credit_expiry_hours * 3_600_000
    }

    /// The prize for a roll, by weight. `roll` comes from a CSPRNG; the bias of
    /// the modulo is below 2^-57 for weights that sum to 100.
    pub fn roll(&self, roll: u64) -> &Prize {
        let total: i64 = self.prizes.iter().map(|p| p.weight).sum();
        let mut x = (roll % total.max(1) as u64) as i64;
        for p in &self.prizes {
            if x < p.weight {
                return p;
            }
            x -= p.weight;
        }
        &self.prizes[self.prizes.len() - 1]
    }

    /// The limits for an account whose earlier spins happened at `spins` (Unix ms,
    /// any order). Failed spins are not in the list, so they cost nothing.
    pub fn allowance(&self, spins: &[i64], now: i64) -> Allowance {
        let today = day_of(now);
        let used = spins.iter().filter(|t| day_of(**t) == today).count() as i64;
        let left = (self.daily_spins - used).max(0);
        let cooldown_until = spins.iter().max().map(|t| t + self.cooldown_ms());
        let refusal = if left == 0 {
            let tomorrow = (today + 1) * DAY_MS;
            Some(Refusal::Daily {
                next_at: cooldown_until.map_or(tomorrow, |c| c.max(tomorrow)),
            })
        } else {
            cooldown_until
                .filter(|c| *c > now)
                .map(|c| Refusal::Cooldown { next_at: c })
        };
        let next_spin_at = refusal.map(|r| match r {
            Refusal::Cooldown { next_at } | Refusal::Daily { next_at } => next_at,
        });
        Allowance {
            spins_left_today: left,
            next_spin_at,
            refusal,
        }
    }
}

/// Millicredits a spin takes from a pot holding `remaining`: the prize, or what
/// is left. The D1 statement that decrements the pot computes the same value.
pub fn award(remaining: i64, prize: i64) -> i64 {
    prize.min(remaining).max(0)
}

/// What the spin batch found ([`sql`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpinOutcome {
    /// The spin took `awarded` millicredits; the pot holds `remaining`.
    Won { awarded: i64, remaining: i64 },
    /// The pot was empty: nothing was taken and no spin was used.
    PotEmpty,
    /// The address reached its daily cap: nothing was taken and no spin was used.
    IpLimit,
}

/// Read the last statement of the spin batch: the pot's remaining credits and
/// the spin row, which exists only when the spin won.
pub fn outcome(remaining: i64, status: Option<&str>, awarded: Option<i64>) -> SpinOutcome {
    match (status, awarded) {
        (Some("won"), Some(a)) if a > 0 => SpinOutcome::Won {
            awarded: a,
            remaining,
        },
        _ if remaining <= 0 => SpinOutcome::PotEmpty,
        _ => SpinOutcome::IpLimit,
    }
}

/// The D1 statements of a spin. The spin batch runs `SEED_POT`, `CLAIM`, `TAKE`,
/// `WIN`, `DROP` and `OUTCOME` as one transaction (D1 batch), so the address
/// cap, the pot decrement and the spin row change together or not at all, and
/// D1's single writer orders concurrent spins: a pot never goes below zero.
/// Every statement is a no-op when the spin already ran, so the batch can be
/// sent again with the same spin id and returns the same outcome.
/// `scripts/jackpot-sql.test.ts` runs them on SQLite with the migrations.
pub mod sql {
    /// Create the pot from the config the first time: `?1` key, `?2` total, `?3` now.
    pub const SEED_POT: &str = "INSERT OR IGNORE INTO jackpot_pot (id, total, remaining, updated_at) VALUES (?1, ?2, ?2, ?3)";
    /// Record the spin as pending unless its address is at the daily cap (`?12`).
    pub const CLAIM: &str = "INSERT OR IGNORE INTO jackpot_spin (id, account_id, pot_id, channel, connection_id, status, prize, ip_hash, day, winner, created_at, expires_at) \
         SELECT ?1, ?2, ?3, ?4, ?5, 'pending', ?6, ?7, ?8, ?9, ?10, ?11 \
         WHERE (SELECT COUNT(*) FROM jackpot_spin WHERE ip_hash = ?7 AND day = ?8) < ?12";
    /// Take the prize `?2`, or what is left, from pot `?1` for pending spin `?3`.
    pub const TAKE: &str = "UPDATE jackpot_pot SET last_award = MIN(remaining, ?2), remaining = remaining - MIN(remaining, ?2), last_spin = ?3, updated_at = ?4 \
         WHERE id = ?1 AND remaining > 0 AND EXISTS (SELECT 1 FROM jackpot_spin WHERE id = ?3 AND status = 'pending')";
    /// Mark spin `?1` won with what `TAKE` took from pot `?2`.
    pub const WIN: &str = "UPDATE jackpot_spin SET status = 'won', awarded = (SELECT last_award FROM jackpot_pot WHERE id = ?2 AND last_spin = ?1) \
         WHERE id = ?1 AND status = 'pending' AND EXISTS (SELECT 1 FROM jackpot_pot WHERE id = ?2 AND last_spin = ?1)";
    /// A spin that took nothing leaves no row, so it does not count against the address.
    pub const DROP: &str = "DELETE FROM jackpot_spin WHERE id = ?1 AND status = 'pending'";
    /// The pot after the batch and the spin row, if the spin won.
    pub const OUTCOME: &str = "SELECT p.remaining AS remaining, s.status AS status, s.awarded AS awarded \
         FROM jackpot_pot p LEFT JOIN jackpot_spin s ON s.id = ?1 WHERE p.id = ?2";
    /// The credits reached the account.
    pub const GRANTED: &str =
        "UPDATE jackpot_spin SET granted_at = ?2 WHERE id = ?1 AND granted_at IS NULL";
    /// Both pots for the public view.
    pub const POTS: &str = "SELECT id, total, remaining FROM jackpot_pot WHERE id IN (?1, ?2)";
    /// The latest wins for the public view.
    pub const RECENT: &str = "SELECT pot_id, awarded, winner, created_at FROM jackpot_spin WHERE created_at >= ?1 \
         ORDER BY created_at DESC LIMIT ?2";
    /// The caller's latest wins, for the credit countdown.
    pub const MINE: &str = "SELECT id, pot_id, prize, awarded, created_at, expires_at FROM jackpot_spin \
         WHERE account_id = ?1 AND created_at >= ?2 ORDER BY created_at DESC LIMIT 5";
}

/// The web app calls billing from its server, so billing sees the web app's
/// address, not the visitor's. The web app forwards the visitor's address in
/// `Snapfzz-Client-Ip`, signed in `Snapfzz-Client-Ip-Sig` with the shared
/// `CLIENT_IP_SECRET`: `<ms>.<hex HMAC-SHA256(secret, "<ms>.<ip>")>`.
pub const CLIENT_IP_HEADER: &str = "Snapfzz-Client-Ip";
pub const CLIENT_IP_SIG_HEADER: &str = "Snapfzz-Client-Ip-Sig";
/// A forwarded address is accepted for this long after it was signed.
pub const CLIENT_IP_MAX_AGE_MS: i64 = 300_000;

fn hmac_hex(secret: &str, data: &str) -> String {
    use hmac::{Hmac, Mac};
    match <Hmac<sha2::Sha256> as Mac>::new_from_slice(secret.as_bytes()) {
        Ok(mut m) => {
            m.update(data.as_bytes());
            hex::encode(m.finalize().into_bytes())
        }
        Err(_) => String::new(),
    }
}

/// The signature the web app sends for `ip` at `ms`.
pub fn client_ip_sig(secret: &str, ip: &str, ms: i64) -> String {
    format!("{ms}.{}", hmac_hex(secret, &format!("{ms}.{ip}")))
}

/// Whether a forwarded address was signed with `secret` in the last five minutes.
pub fn client_ip_ok(secret: &str, ip: &str, sig: &str, now: i64) -> bool {
    let Some((ms, mac)) = sig.split_once('.') else {
        return false;
    };
    let Ok(ms) = ms.parse::<i64>() else {
        return false;
    };
    if secret.is_empty()
        || ip.is_empty()
        || ip.len() > 64
        || (now - ms).abs() > CLIENT_IP_MAX_AGE_MS
    {
        return false;
    }
    let want = hmac_hex(secret, &format!("{ms}.{ip}"));
    want.len() == mac.len()
        && want
            .bytes()
            .zip(mac.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// An email for the public list of wins: first letter of the name and of the
/// domain, as `a•••@g•••`.
pub fn mask_email(email: &str) -> String {
    let first = |s: &str| s.chars().next().map_or('•', |c| c.to_ascii_lowercase());
    match email.split_once('@') {
        Some((name, domain)) => format!("{}•••@{}•••", first(name), first(domain)),
        None => format!("{}•••", first(email)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::SplitMix;

    const H: i64 = 3_600_000;
    const DAY: i64 = 20_000 * DAY_MS;

    fn j() -> &'static Jackpot {
        Jackpot::get()
    }

    #[test]
    fn config_loads_as_decided() {
        let j = j();
        assert_eq!(j.pot_for(Channel::Web).unwrap().id, "human");
        assert_eq!(j.pot_for(Channel::Cli).unwrap().id, "agent");
        let total: i64 = j.pots.iter().map(|p| p.credits.mc()).sum();
        assert_eq!(total, 100_000_000, "100,000 credits in all");
        assert_eq!(j.prizes.iter().map(|p| p.weight).sum::<i64>(), 100);
        assert_eq!(
            (j.daily_spins, j.cooldown_minutes, j.credit_expiry_hours),
            (2, 120, 4)
        );
        assert!(j.ip_daily_spins >= j.daily_spins);
        assert_eq!(j.pot_key("human"), format!("{}:human", j.id));
    }

    #[test]
    fn expected_value_is_about_125_credits() {
        let j = j();
        let ev: i64 = j
            .prizes
            .iter()
            .map(|p| p.credits.mc() * p.weight)
            .sum::<i64>()
            / 100;
        assert_eq!(ev, 125_000);
    }

    #[test]
    fn roll_follows_the_weights() {
        let j = j();
        let mut rng = SplitMix(7);
        let n = 1_000_000;
        let mut hits = vec![0i64; j.prizes.len()];
        for _ in 0..n {
            let p = j.roll(rng.next());
            let i = j
                .prizes
                .iter()
                .position(|x| x.credits == p.credits)
                .unwrap();
            hits[i] += 1;
        }
        for (p, h) in j.prizes.iter().zip(&hits) {
            let pct = *h as f64 * 100.0 / n as f64;
            assert!(
                (pct - p.weight as f64).abs() < 0.2,
                "{} credits: {pct}% vs {}%",
                p.credits,
                p.weight
            );
        }
    }

    #[test]
    fn roll_edges_map_to_the_first_and_last_prize() {
        let j = j();
        assert_eq!(j.roll(0).credits, j.prizes[0].credits);
        assert_eq!(j.roll(99).credits, j.prizes.last().unwrap().credits);
        assert_eq!(j.roll(100).credits, j.prizes[0].credits);
    }

    #[test]
    fn a_new_account_can_spin() {
        let a = j().allowance(&[], DAY + 5 * H);
        assert_eq!(
            a,
            Allowance {
                spins_left_today: 2,
                next_spin_at: None,
                refusal: None
            }
        );
    }

    #[test]
    fn cooldown_is_two_hours() {
        let j = j();
        let first = DAY + 5 * H;
        let a = j.allowance(&[first], first + H);
        assert_eq!(
            a.refusal,
            Some(Refusal::Cooldown {
                next_at: first + 2 * H
            })
        );
        assert_eq!(a.spins_left_today, 1);
        let b = j.allowance(&[first], first + 2 * H);
        assert_eq!(
            b.refusal, None,
            "allowed exactly at the end of the cooldown"
        );
    }

    #[test]
    fn two_spins_a_utc_day() {
        let j = j();
        let spins = [DAY + H, DAY + 4 * H];
        let a = j.allowance(&spins, DAY + 10 * H);
        assert_eq!(a.spins_left_today, 0);
        assert_eq!(
            a.refusal,
            Some(Refusal::Daily {
                next_at: DAY + DAY_MS
            })
        );
        // The next UTC day opens both spins again.
        let b = j.allowance(&spins, DAY + DAY_MS);
        assert_eq!((b.spins_left_today, b.refusal), (2, None));
    }

    #[test]
    fn the_cooldown_runs_across_midnight() {
        let j = j();
        let late = DAY + DAY_MS - 30 * 60_000;
        let a = j.allowance(&[DAY + H, late], DAY + DAY_MS - 60_000);
        assert_eq!(
            a.refusal,
            Some(Refusal::Daily {
                next_at: late + 2 * H
            })
        );
        let b = j.allowance(&[DAY + H, late], DAY + DAY_MS + 60_000);
        assert_eq!(
            b.refusal,
            Some(Refusal::Cooldown {
                next_at: late + 2 * H
            })
        );
        assert_eq!(b.spins_left_today, 2);
    }

    #[test]
    fn a_pot_gives_what_is_left() {
        assert_eq!(award(1_000_000, 250_000), 250_000);
        assert_eq!(award(120_000, 250_000), 120_000);
        assert_eq!(award(0, 50_000), 0);
        assert_eq!(award(-5, 50_000), 0);
    }

    #[test]
    fn pots_never_go_below_zero_however_the_rolls_fall() {
        let j = j();
        let mut rng = SplitMix(11);
        let mut remaining = j.pot("human").unwrap().credits.mc();
        let mut given = 0;
        let mut spins = 0;
        while remaining > 0 {
            let a = award(remaining, j.roll(rng.next()).credits.mc());
            assert!(a > 0);
            remaining -= a;
            given += a;
            spins += 1;
        }
        assert_eq!(given, j.pot("human").unwrap().credits.mc());
        assert!(
            spins > 300,
            "about 400 spins empty a 50,000 credit pot ({spins})"
        );
    }

    #[test]
    fn the_window_opens_at_the_start() {
        let j = j();
        assert!(!j.open_at(j.starts_ms() - 1));
        assert!(j.open_at(j.starts_ms()));
        assert_eq!(j.expiry_ms(), 4 * H);
        assert_eq!(j.cooldown_ms(), 2 * H);
    }

    #[test]
    fn outcomes_from_the_batch() {
        assert_eq!(
            outcome(900, Some("won"), Some(100)),
            SpinOutcome::Won {
                awarded: 100,
                remaining: 900
            }
        );
        assert_eq!(
            outcome(0, Some("won"), Some(40)),
            SpinOutcome::Won {
                awarded: 40,
                remaining: 0
            }
        );
        assert_eq!(outcome(0, None, None), SpinOutcome::PotEmpty);
        assert_eq!(outcome(5_000, None, None), SpinOutcome::IpLimit);
        assert_eq!(
            outcome(5_000, Some("pending"), Some(0)),
            SpinOutcome::IpLimit
        );
    }

    #[test]
    fn forwarded_addresses_need_a_fresh_signature() {
        let now = 1_700_000_000_000;
        let sig = client_ip_sig("s3cret", "203.0.113.7", now);
        // The same value is checked in packages/web/tests/jackpot.test.ts.
        assert_eq!(
            sig,
            "1700000000000.a70431bc64a47f9fc1e2de42999414b26c28a6a9cc5a927c1968df3c0bfc9512"
        );
        assert!(client_ip_ok("s3cret", "203.0.113.7", &sig, now + 1_000));
        assert!(
            !client_ip_ok("s3cret", "203.0.113.8", &sig, now),
            "another address"
        );
        assert!(
            !client_ip_ok("other", "203.0.113.7", &sig, now),
            "another secret"
        );
        assert!(
            !client_ip_ok("s3cret", "203.0.113.7", &sig, now + 301_000),
            "too old"
        );
        assert!(!client_ip_ok("", "203.0.113.7", &sig, now), "no secret");
        assert!(!client_ip_ok("s3cret", "203.0.113.7", "garbage", now));
    }

    #[test]
    fn emails_are_masked() {
        assert_eq!(mask_email("Alice@Gmail.com"), "a•••@g•••");
        assert_eq!(mask_email("x@y"), "x•••@y•••");
        assert_eq!(mask_email("@"), "••••@••••");
        assert_eq!(mask_email("nobody"), "n•••");
    }
}
