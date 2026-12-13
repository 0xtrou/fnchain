//! Who gets the free grants: the monthly test credits and the free jackpot (DEC-070, DEC-072).
//!
//! Anyone can sign in and buy. The free grants go once per mailbox, and not to an address at a
//! disposable email provider:
//! - [`canonical_email`] folds the forms of one mailbox together: the `+tag` is dropped, and for
//!   Gmail the dots too (`a.b+x@googlemail.com` is `ab@gmail.com`). The oldest account of a
//!   canonical address keeps the grants; the others are `same_mailbox`.
//! - [`is_disposable`] checks the domain and each parent domain against the vendored list in
//!   `data/disposable-domains.json` (refresh it with `bun run identity:disposable`).
//!
//! The SQL in `migrations/0011_email_canonical.sql` backfills the same canonical form for the
//! accounts that existed before; `vectors/canonical-email.json` holds the cases both must agree on.

use serde::Deserialize;
use std::sync::OnceLock;

/// Gmail ignores dots in the local part, and `googlemail.com` is the same mailbox.
const GMAIL: [&str; 2] = ["gmail.com", "googlemail.com"];

/// The one form of a mailbox, from an address that `normalize_email` already accepted
/// (lower case, one `@`).
pub fn canonical_email(email: &str) -> String {
    let Some((local, domain)) = email.rsplit_once('@') else {
        return email.to_string();
    };
    let local = local.split_once('+').map_or(local, |(l, _)| l);
    if GMAIL.contains(&domain) {
        format!("{}@gmail.com", local.replace('.', ""))
    } else {
        format!("{local}@{domain}")
    }
}

#[derive(Deserialize)]
struct List {
    domains: Vec<String>,
}

/// The vendored list, sorted, read once per isolate.
fn list() -> &'static [String] {
    static LIST: OnceLock<Vec<String>> = OnceLock::new();
    LIST.get_or_init(|| {
        serde_json::from_str::<List>(include_str!("../data/disposable-domains.json"))
            .map(|l| l.domains)
            .unwrap_or_default()
    })
}

/// Whether the address is at a disposable email provider: its domain or a parent domain is on
/// the list (`x.mailinator.com` counts as `mailinator.com`).
pub fn is_disposable(email: &str) -> bool {
    let Some((_, mut domain)) = email.rsplit_once('@') else {
        return false;
    };
    let list = list();
    loop {
        if list.binary_search_by(|d| d.as_str().cmp(domain)).is_ok() {
            return true;
        }
        match domain.split_once('.') {
            Some((_, parent)) if parent.contains('.') => domain = parent,
            _ => return false,
        }
    }
}

/// Why an account gets no free grants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    /// The address is at a disposable email provider.
    DisposableEmail,
    /// An older account has the same canonical address.
    SameMailbox,
}

impl Block {
    pub fn as_str(self) -> &'static str {
        match self {
            Block::DisposableEmail => "disposable_email",
            Block::SameMailbox => "same_mailbox",
        }
    }
}

/// The verdict for one account. `first_of_mailbox` is the id of the oldest account with the same
/// canonical address (the account itself when it is the first).
pub fn verdict(email: &str, account_id: &str, first_of_mailbox: Option<&str>) -> Option<Block> {
    if is_disposable(email) {
        Some(Block::DisposableEmail)
    } else if first_of_mailbox.is_some_and(|first| first != account_id) {
        Some(Block::SameMailbox)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn plus_tags_and_gmail_dots_fold_into_one_mailbox() {
        let v: Value =
            serde_json::from_str(include_str!("../../vectors/canonical-email.json")).unwrap();
        let cases = v["cases"].as_array().unwrap();
        assert!(cases.len() >= 8);
        for c in cases {
            let (email, want) = (
                c["email"].as_str().unwrap(),
                c["canonical"].as_str().unwrap(),
            );
            assert_eq!(canonical_email(email), want, "{email}");
        }
    }

    #[test]
    fn the_vendored_list_is_sorted_lower_case_and_has_no_mailbox_providers() {
        let raw: Value =
            serde_json::from_str(include_str!("../data/disposable-domains.json")).unwrap();
        assert!(raw["source"].as_str().unwrap().starts_with("https://"));
        assert!(raw["fetched_at"].as_str().unwrap().len() == 10);
        let l = list();
        assert!(l.len() > 1000, "{}", l.len());
        assert_eq!(raw["count"].as_u64(), Some(l.len() as u64));
        assert!(l.windows(2).all(|w| w[0] < w[1]), "sorted and unique");
        assert!(
            l.iter()
                .all(|d| d.contains('.') && *d == d.to_ascii_lowercase())
        );
        for real in [
            "gmail.com",
            "outlook.com",
            "proton.me",
            "icloud.com",
            "privaterelay.appleid.com",
            "localhost.localdomain",
        ] {
            assert!(!is_disposable(&format!("a@{real}")), "{real}");
        }
    }

    #[test]
    fn disposable_domains_and_their_subdomains_are_caught() {
        assert!(is_disposable("x@mailinator.com"));
        assert!(is_disposable("x@eu.mailinator.com"));
        assert!(is_disposable("x@a.b.mailinator.com"));
        assert!(!is_disposable("x@mailinator.com.mail.localhost"));
        assert!(!is_disposable("x@com"));
        assert!(!is_disposable("no-at-sign"));
    }

    #[test]
    fn only_the_first_account_of_a_real_mailbox_gets_the_grants() {
        assert_eq!(verdict("a@gmail.com", "acc_1", Some("acc_1")), None);
        assert_eq!(verdict("a@gmail.com", "acc_1", None), None);
        assert_eq!(
            verdict("a.@gmail.com", "acc_2", Some("acc_1")),
            Some(Block::SameMailbox)
        );
        assert_eq!(
            verdict("a@mailinator.com", "acc_1", Some("acc_1")),
            Some(Block::DisposableEmail)
        );
        assert_eq!(Block::SameMailbox.as_str(), "same_mailbox");
    }
}
