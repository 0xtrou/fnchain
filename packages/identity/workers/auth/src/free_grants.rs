//! Free grants once per mailbox, none for disposable addresses (DEC-072). The rules are in
//! `fnchain_identity_core::free_grants`; this reads and writes `account.email_canonical`.
//!
//! The verdict is worked out when it is needed (test key creation, `/internal/principal` for the
//! jackpot), so a refreshed list or a new account of the same mailbox counts at once.

use crate::AccountRow;
use fnchain_identity_core::errors::{DISPOSABLE_EMAIL, SAME_MAILBOX};
use fnchain_identity_core::free_grants::{Block, canonical_email, verdict};
use fnchain_shared_core::ApiError;
use fnchain_shared_edge as edge;
use serde::Deserialize;
use worker::D1Database;

/// Store the canonical address of an account that has none yet: a new account, or one created
/// by a Worker that ran before migration 0011 was deployed.
pub async fn remember(db: &D1Database, account: &AccountRow) -> Result<(), ApiError> {
    edge::d1::run(
        db,
        "UPDATE account SET email_canonical = ?2 WHERE id = ?1 AND email_canonical IS NULL",
        &[
            (&account.id).into(),
            (&canonical_email(&account.email)).into(),
        ],
    )
    .await?;
    Ok(())
}

/// Why this account gets no free grants, or `None` when it gets them.
pub async fn block(db: &D1Database, account: &AccountRow) -> Result<Option<Block>, ApiError> {
    #[derive(Deserialize)]
    struct First {
        id: String,
    }
    let canonical = canonical_email(&account.email);
    let first: Option<First> = edge::d1::first(
        db,
        "SELECT id FROM account WHERE email_canonical = ?1 ORDER BY created_at, id LIMIT 1",
        &[(&canonical).into()],
    )
    .await?;
    Ok(verdict(
        &account.email,
        &account.id,
        first.as_ref().map(|f| f.id.as_str()),
    ))
}

/// The registered error for an action that needs the free grants.
pub fn refusal(b: Block) -> ApiError {
    match b {
        Block::DisposableEmail => ApiError::of(&DISPOSABLE_EMAIL),
        Block::SameMailbox => ApiError::of(&SAME_MAILBOX),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_block_has_its_own_registered_code() {
        assert_eq!(
            refusal(Block::DisposableEmail).code(),
            "identity.disposable_email"
        );
        assert_eq!(refusal(Block::SameMailbox).code(), "identity.same_mailbox");
        assert_eq!(refusal(Block::SameMailbox).status(), 403);
    }
}
