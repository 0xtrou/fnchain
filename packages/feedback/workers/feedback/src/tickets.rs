//! Ticket endpoints (ADR-032): the account's conversations (`/v1/feedback/tickets`) and the
//! team's, which Odoo calls with the admin token (`/v1/admin/feedback/tickets`).

use fnchain_feedback_core::DOMAIN;
use fnchain_feedback_core::errors::ADMIN_UNAUTHORIZED;
use fnchain_feedback_core::tickets::{
    self, Author, CountRow, Facet, ListQuery, MAX_MESSAGES, MessageRow, Order, Param, TICKET_COLS,
    TicketRow,
};
use fnchain_shared_core::{ApiError, ids};
use fnchain_shared_edge as edge;
use fnchain_shared_edge::d1::{self, P};
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{D1Database, Env, Request};

#[derive(Deserialize)]
struct Reply {
    body: String,
    /// Who on the team wrote it. Stored for the audit trail, never shown to the account.
    #[serde(default)]
    author: Option<String>,
}

#[derive(Deserialize)]
struct SetStatus {
    status: String,
}

fn db(env: &Env) -> Result<D1Database, ApiError> {
    env.d1("CORE").map_err(edge::internal("d1 binding CORE"))
}

fn query(req: &Request) -> Result<ListQuery, ApiError> {
    let url = req.url().map_err(edge::internal("url"))?;
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    ListQuery::parse(|name| {
        pairs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    })
}

fn params(p: &[Param]) -> Vec<P<'_>> {
    p.iter()
        .map(|x| match x {
            Param::S(s) => P::S(s),
            Param::I(i) => P::I(*i),
        })
        .collect()
}

/// A constant-time check of the admin token.
pub fn require_admin(req: &Request, env: &Env) -> Result<(), ApiError> {
    let expected =
        edge::secret(env, "FNCHAIN_ADMIN_TOKEN").map_err(|_| ApiError::of(&ADMIN_UNAUTHORIZED))?;
    let given = edge::bearer(req).unwrap_or_default();
    let same = !expected.is_empty()
        && given.len() == expected.len()
        && given
            .bytes()
            .zip(expected.bytes())
            .fold(0u8, |a, (x, y)| a | (x ^ y))
            == 0;
    if same {
        Ok(())
    } else {
        Err(ApiError::of(&ADMIN_UNAUTHORIZED))
    }
}

/// `GET /v1/feedback/tickets`: the account's tickets with the counts for the filter chips.
pub async fn list(req: &Request, env: &Env, account: &str) -> Result<Value, ApiError> {
    let q = query(req)?;
    let db = db(env)?;
    let (sql, p) = q.list_sql(Some(account), Order::Recent);
    let rows: Vec<TicketRow> = d1::all(&db, &sql, &params(&p)).await?;
    let (sql, p) = q.count_sql(account, Facet::Status);
    let by_status: Vec<CountRow> = d1::all(&db, &sql, &params(&p)).await?;
    let (sql, p) = q.count_sql(account, Facet::Kind);
    let by_kind: Vec<CountRow> = d1::all(&db, &sql, &params(&p)).await?;
    Ok(tickets::list_json(
        &rows,
        q.limit,
        Order::Recent,
        Some(&by_status),
        Some(&by_kind),
    ))
}

/// `GET /v1/admin/feedback/tickets`: every account's tickets, oldest change first.
pub async fn admin_list(req: &Request, env: &Env) -> Result<Value, ApiError> {
    require_admin(req, env)?;
    let q = query(req)?;
    let (sql, p) = q.list_sql(None, Order::Changed);
    let rows: Vec<TicketRow> = d1::all(&db(env)?, &sql, &params(&p)).await?;
    Ok(tickets::list_json(
        &rows,
        q.limit,
        Order::Changed,
        None,
        None,
    ))
}

/// The ticket row, of this account when `account` is given.
async fn load(db: &D1Database, id: &str, account: Option<&str>) -> Result<TicketRow, ApiError> {
    let row: Option<TicketRow> = d1::first(
        db,
        &format!(
            "SELECT {TICKET_COLS} FROM feedback \
             WHERE id = ? AND account_id IS NOT NULL AND (? IS NULL OR account_id = ?)"
        ),
        &[id.into(), account.into(), account.into()],
    )
    .await?;
    row.ok_or_else(tickets::not_found)
}

async fn conversation(db: &D1Database, row: &TicketRow) -> Result<Value, ApiError> {
    let rest: Vec<MessageRow> = d1::all(
        db,
        "SELECT id, author, body, created_at FROM feedback_messages \
         WHERE feedback_id = ? ORDER BY created_at, id",
        &[(&row.id).into()],
    )
    .await?;
    Ok(row.conversation(&rest))
}

/// `GET .../tickets/{id}`: the ticket and its messages.
pub async fn get(env: &Env, id: &str, account: Option<&str>) -> Result<Value, ApiError> {
    let db = db(env)?;
    let row = load(&db, id, account).await?;
    conversation(&db, &row).await
}

/// Add a message and move the ticket in one transaction.
async fn add_message(
    env: &Env,
    id: &str,
    account: Option<&str>,
    author: Author,
    author_ref: Option<&str>,
    body: &str,
) -> Result<Value, ApiError> {
    let db = db(env)?;
    let row = load(&db, id, account).await?;
    let count: Option<CountRow> = d1::first(
        &db,
        "SELECT 'n' AS key, COUNT(*) AS n FROM feedback_messages WHERE feedback_id = ?",
        &[id.into()],
    )
    .await?;
    if count.is_some_and(|c| c.n >= MAX_MESSAGES) {
        return Err(tickets::full());
    }
    let now = edge::now_ms();
    let msg_id = ids::id("msg", &edge::random::<16>()?);
    let team_at = if author == Author::Team {
        now
    } else {
        row.last_team_at
    };
    let insert = d1::stmt(
        &db,
        "INSERT INTO feedback_messages (id, feedback_id, author, author_ref, body, created_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
        &[
            (&msg_id).into(),
            id.into(),
            author.as_str().into(),
            author_ref.into(),
            body.into(),
            now.into(),
        ],
    )?;
    let update = d1::stmt(
        &db,
        "UPDATE feedback SET ticket_status = ?, last_message_at = ?, last_author = ?, \
         last_preview = ?, last_team_at = ?, updated_at = ? WHERE id = ?",
        &[
            tickets::status_after_reply(author).into(),
            now.into(),
            author.as_str().into(),
            tickets::preview(body).as_str().into(),
            team_at.into(),
            now.into(),
            id.into(),
        ],
    )?;
    d1::batch(&db, vec![insert, update]).await?;
    edge::log(
        DOMAIN,
        "message",
        json!({ "feedback_id": id, "author": author.as_str(), "message_id": msg_id }),
    );
    let row = load(&db, id, account).await?;
    conversation(&db, &row).await
}

/// `POST /v1/feedback/tickets/{id}/messages`: a reply from the account. It opens the ticket again.
pub async fn account_reply(
    req: &mut Request,
    env: &Env,
    id: &str,
    account: &str,
) -> Result<Value, ApiError> {
    let r: Reply = edge::read_small_json(req).await?;
    let body = tickets::account_message(&r.body)?;
    add_message(env, id, Some(account), Author::Account, None, &body).await
}

/// `POST /v1/admin/feedback/tickets/{id}/messages`: a reply from the team. It marks the ticket answered.
pub async fn team_reply(req: &mut Request, env: &Env, id: &str) -> Result<Value, ApiError> {
    require_admin(req, env)?;
    let r: Reply = edge::read_small_json(req).await?;
    let body = tickets::team_message(&r.body)?;
    let who = r
        .author
        .as_deref()
        .map(|a| a.chars().take(100).collect::<String>());
    add_message(env, id, None, Author::Team, who.as_deref(), &body).await
}

async fn set_status(
    env: &Env,
    id: &str,
    account: Option<&str>,
    status: &str,
) -> Result<Value, ApiError> {
    let db = db(env)?;
    let row = load(&db, id, account).await?;
    if row.ticket_status != status {
        d1::run(
            &db,
            "UPDATE feedback SET ticket_status = ?, updated_at = ? WHERE id = ?",
            &[status.into(), edge::now_ms().into(), id.into()],
        )
        .await?;
    }
    let row = load(&db, id, account).await?;
    conversation(&db, &row).await
}

/// `POST /v1/feedback/tickets/{id}/status` `{status}`: close a ticket or open it again.
pub async fn account_status(
    req: &mut Request,
    env: &Env,
    id: &str,
    account: &str,
) -> Result<Value, ApiError> {
    let s: SetStatus = edge::read_small_json(req).await?;
    set_status(env, id, Some(account), tickets::account_status(&s.status)?).await
}

/// `POST /v1/admin/feedback/tickets/{id}/close`.
pub async fn team_close(req: &Request, env: &Env, id: &str) -> Result<Value, ApiError> {
    require_admin(req, env)?;
    set_status(env, id, None, "closed").await
}

/// `POST /v1/feedback/tickets/{id}/read`: the account has seen the team's replies.
pub async fn mark_read(env: &Env, id: &str, account: &str) -> Result<Value, ApiError> {
    let db = db(env)?;
    load(&db, id, Some(account)).await?;
    d1::run(
        &db,
        "UPDATE feedback SET account_read_at = max(?, last_team_at) WHERE id = ? AND account_id = ?",
        &[edge::now_ms().into(), id.into(), account.into()],
    )
    .await?;
    Ok(json!({ "ok": true }))
}
