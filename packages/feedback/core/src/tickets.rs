//! Feedback tickets (ADR-032): a report plus the messages that follow it. Pure:
//! this builds the SQL and the JSON, and the Worker runs them.

use crate::{Kind, MAX_TEXT, errors, text};
use fnchain_shared_core::{ApiError, time};
use serde::Deserialize;
use serde_json::{Value, json};

pub const STATUSES: [&str; 3] = ["open", "answered", "closed"];
/// Messages after the report, per ticket.
pub const MAX_MESSAGES: i64 = 200;
const PREVIEW_CHARS: usize = 140;
const MAX_QUERY: usize = 100;

/// Columns of a ticket row. `status` is the HTTP status of the reported response.
pub const TICKET_COLS: &str = "id, request_id, account_id, api_id, api_version, status AS http_status, \
kind, message, expected, agent, created_at, ticket_status, last_message_at, last_author, \
last_preview, last_team_at, account_read_at, updated_at";

/// A bound SQL value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Param {
    S(String),
    I(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Author {
    Account,
    Team,
}

impl Author {
    pub fn as_str(self) -> &'static str {
        match self {
            Author::Account => "account",
            Author::Team => "team",
        }
    }
}

/// How a list is ordered and paged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// The account's view: latest conversation first.
    Recent,
    /// The team's sync: oldest change first, so a cursor never skips a row.
    Changed,
}

/// Parsed query of a ticket list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListQuery {
    pub status: Option<String>,
    pub kind: Option<String>,
    pub api: Option<String>,
    pub q: Option<String>,
    /// Admin only.
    pub account: Option<String>,
    /// Admin only: unix ms.
    pub updated_since: Option<i64>,
    pub cursor: Option<(i64, String)>,
    pub limit: i64,
}

fn clean(raw: Option<String>) -> Option<String> {
    raw.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

impl ListQuery {
    /// Read `status`, `kind`, `api`, `q`, `account`, `updated_since`, `cursor` and `limit`.
    pub fn parse(get: impl Fn(&str) -> Option<String>) -> Result<Self, ApiError> {
        let status = clean(get("status"));
        if let Some(s) = &status
            && !STATUSES.contains(&s.as_str())
        {
            return Err(ApiError::invalid(
                "status",
                format!("`status` is one of: {}.", STATUSES.join(", ")),
            ));
        }
        let kind = clean(get("kind"));
        if let Some(k) = &kind
            && !Kind::ALL.iter().any(|x| x.as_str() == k)
        {
            let all: Vec<&str> = Kind::ALL.iter().map(|k| k.as_str()).collect();
            return Err(ApiError::invalid(
                "kind",
                format!("`kind` is one of: {}.", all.join(", ")),
            ));
        }
        let q = clean(get("q"));
        if q.as_ref().is_some_and(|q| q.chars().count() > MAX_QUERY) {
            return Err(ApiError::invalid(
                "q",
                format!("`q` is at most {MAX_QUERY} characters."),
            ));
        }
        let updated_since = match clean(get("updated_since")) {
            Some(s) => Some(
                time::parse_rfc3339(&s)
                    .ok_or_else(|| ApiError::invalid("updated_since", "Use an RFC 3339 time."))?,
            ),
            None => None,
        };
        let cursor = match clean(get("cursor")) {
            Some(c) => Some(parse_cursor(&c)?),
            None => None,
        };
        Ok(Self {
            status,
            kind,
            api: clean(get("api")),
            q,
            account: clean(get("account_id")),
            updated_since,
            cursor,
            limit: crate::page_limit(get("limit").as_deref()),
        })
    }
}

fn parse_cursor(raw: &str) -> Result<(i64, String), ApiError> {
    raw.split_once(':')
        .and_then(|(t, id)| Some((t.parse::<i64>().ok()?, id.to_string())))
        .filter(|(_, id)| !id.is_empty())
        .ok_or_else(|| ApiError::invalid("cursor", "`cursor` is not valid."))
}

/// The cursor of the next page: the sort time and id of the last row.
pub fn cursor_of(at: i64, id: &str) -> String {
    format!("{at}:{id}")
}

/// A `LIKE` pattern that matches the text anywhere, with `%`, `_` and `\` literal.
fn like(q: &str) -> String {
    let mut out = String::from("%");
    for c in q.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    out
}

/// Which facet a count query leaves unfiltered, so the chips show what each choice would give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facet {
    None,
    Status,
    Kind,
}

impl ListQuery {
    fn filters(&self, account: Option<&str>, skip: Facet) -> (Vec<String>, Vec<Param>) {
        let mut w: Vec<String> = Vec::new();
        let mut p: Vec<Param> = Vec::new();
        let account = account.or(self.account.as_deref());
        if let Some(a) = account {
            w.push("account_id = ?".into());
            p.push(Param::S(a.into()));
        } else {
            w.push("account_id IS NOT NULL".into());
        }
        if let (Some(s), true) = (&self.status, skip != Facet::Status) {
            w.push("ticket_status = ?".into());
            p.push(Param::S(s.clone()));
        }
        if let (Some(k), true) = (&self.kind, skip != Facet::Kind) {
            w.push("kind = ?".into());
            p.push(Param::S(k.clone()));
        }
        if let Some(a) = &self.api {
            w.push("api_id = ?".into());
            p.push(Param::S(a.clone()));
        }
        if let Some(q) = &self.q {
            w.push(
                "(message LIKE ?1 ESCAPE '\\' OR last_preview LIKE ?1 ESCAPE '\\' \
                 OR api_id LIKE ?1 ESCAPE '\\' OR request_id LIKE ?1 ESCAPE '\\')"
                    .replace("?1", "?"),
            );
            let pat = like(q);
            p.extend(std::iter::repeat_n(Param::S(pat), 4));
        }
        if let Some(t) = self.updated_since {
            w.push("updated_at >= ?".into());
            p.push(Param::I(t));
        }
        (w, p)
    }

    /// The page query. It asks for one row more than `limit`, to know whether a next page exists.
    pub fn list_sql(&self, account: Option<&str>, order: Order) -> (String, Vec<Param>) {
        let (mut w, mut p) = self.filters(account, Facet::None);
        let (col, dir, cmp) = match order {
            Order::Recent => ("last_message_at", "DESC", "<"),
            Order::Changed => ("updated_at", "ASC", ">"),
        };
        if let Some((t, id)) = &self.cursor {
            w.push(format!("({col} {cmp} ? OR ({col} = ? AND id {cmp} ?))"));
            p.extend([Param::I(*t), Param::I(*t), Param::S(id.clone())]);
        }
        p.push(Param::I(self.limit + 1));
        let sql = format!(
            "SELECT {TICKET_COLS} FROM feedback WHERE {} ORDER BY {col} {dir}, id {dir} LIMIT ?",
            w.join(" AND ")
        );
        (sql, p)
    }

    /// Counts per `ticket_status` or `kind`, with every filter except the facet itself.
    pub fn count_sql(&self, account: &str, facet: Facet) -> (String, Vec<Param>) {
        let col = if facet == Facet::Status {
            "ticket_status"
        } else {
            "kind"
        };
        let (w, p) = self.filters(Some(account), facet);
        let sql = format!(
            "SELECT {col} AS key, COUNT(*) AS n FROM feedback WHERE {} GROUP BY {col}",
            w.join(" AND ")
        );
        (sql, p)
    }
}

/// A ticket row as the Worker reads it.
#[derive(Debug, Clone, Deserialize)]
pub struct TicketRow {
    pub id: String,
    pub request_id: String,
    pub account_id: Option<String>,
    pub api_id: Option<String>,
    pub api_version: i64,
    pub http_status: i64,
    pub kind: String,
    pub message: String,
    pub expected: Option<String>,
    pub agent: Option<String>,
    pub created_at: i64,
    pub ticket_status: String,
    pub last_message_at: i64,
    pub last_author: String,
    pub last_preview: String,
    pub last_team_at: i64,
    pub account_read_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MessageRow {
    pub id: String,
    pub author: String,
    pub body: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CountRow {
    pub key: String,
    pub n: i64,
}

impl TicketRow {
    pub fn unread(&self) -> bool {
        self.last_team_at > self.account_read_at
    }

    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "request_id": self.request_id,
            "api_id": self.api_id,
            "api_version": self.api_version,
            "http_status": self.http_status,
            "kind": self.kind,
            "status": self.ticket_status,
            "agent": self.agent,
            "created_at": time::rfc3339(self.created_at),
            "last_message_at": time::rfc3339(self.last_message_at),
            "last_author": self.last_author,
            "preview": self.last_preview,
            "unread": self.unread(),
        })
    }

    /// The ticket with its conversation. The report is the first message, written by the agent.
    pub fn conversation(&self, rest: &[MessageRow]) -> Value {
        let mut messages = vec![json!({
            "id": self.id,
            "author": "agent",
            "body": self.message,
            "expected": self.expected,
            "created_at": time::rfc3339(self.created_at),
        })];
        messages.extend(rest.iter().map(|m| {
            json!({
                "id": m.id,
                "author": m.author,
                "body": m.body,
                "expected": Value::Null,
                "created_at": time::rfc3339(m.created_at),
            })
        }));
        let mut ticket = self.to_json();
        if let Value::Object(t) = &mut ticket {
            t.insert("account_id".into(), json!(self.account_id));
        }
        json!({ "ticket": ticket, "messages": messages })
    }
}

/// The list answer: tickets, the next cursor, and counts for the filter chips.
pub fn list_json(
    rows: &[TicketRow],
    limit: i64,
    order: Order,
    status_counts: Option<&[CountRow]>,
    kind_counts: Option<&[CountRow]>,
) -> Value {
    let page = &rows[..rows.len().min(limit as usize)];
    let next = (rows.len() as i64 > limit)
        .then(|| page.last())
        .flatten()
        .map(|r| match order {
            Order::Recent => cursor_of(r.last_message_at, &r.id),
            Order::Changed => cursor_of(r.updated_at, &r.id),
        });
    let mut out = json!({
        "tickets": page.iter().map(TicketRow::to_json).collect::<Vec<_>>(),
        "next_cursor": next,
    });
    if let (Some(s), Some(k), Value::Object(o)) = (status_counts, kind_counts, &mut out) {
        o.insert(
            "counts".into(),
            json!({ "status": counts(s), "kind": counts(k) }),
        );
    }
    out
}

fn counts(rows: &[CountRow]) -> Value {
    Value::Object(rows.iter().map(|r| (r.key.clone(), json!(r.n))).collect())
}

/// A reply from the account: same limit and secret check as a report.
pub fn account_message(body: &str) -> Result<String, ApiError> {
    Ok(text("body", body, MAX_TEXT, true)?.unwrap_or_default())
}

/// A reply from the team: length only, the team is trusted not to paste keys.
pub fn team_message(body: &str) -> Result<String, ApiError> {
    let t = body.trim();
    if t.is_empty() {
        return Err(ApiError::invalid("body", "`body` is required."));
    }
    if t.chars().count() > MAX_TEXT {
        return Err(ApiError::invalid(
            "body",
            format!("`body` is at most {MAX_TEXT} characters."),
        ));
    }
    Ok(t.to_string())
}

/// The one-line text shown under a ticket in the list.
pub fn preview(body: &str) -> String {
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    flat.chars().take(PREVIEW_CHARS).collect()
}

/// A reply opens the ticket again if it was closed, and a team reply marks it answered.
pub fn status_after_reply(author: Author) -> &'static str {
    match author {
        Author::Account => "open",
        Author::Team => "answered",
    }
}

/// The status an account may set by hand: close it, or open it again.
pub fn account_status(raw: &str) -> Result<&'static str, ApiError> {
    match raw {
        "open" => Ok("open"),
        "closed" => Ok("closed"),
        _ => Err(ApiError::invalid(
            "status",
            "`status` is `open` or `closed`.",
        )),
    }
}

/// Used by the Worker when a ticket has too many messages.
pub fn full() -> ApiError {
    ApiError::of(&errors::TICKET_FULL)
}

/// Used by the Worker when a ticket is not the account's.
pub fn not_found() -> ApiError {
    ApiError::of(&errors::TICKET_NOT_FOUND)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn get(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |k| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        }
    }

    fn row(id: &str, at: i64) -> TicketRow {
        TicketRow {
            id: id.into(),
            request_id: "req_1".into(),
            account_id: Some("acc_1".into()),
            api_id: Some("evm.tx.batch".into()),
            api_version: 1,
            http_status: 200,
            kind: "bug".into(),
            message: "wrong chain id".into(),
            expected: Some("1".into()),
            agent: None,
            created_at: 10,
            ticket_status: "open".into(),
            last_message_at: at,
            last_author: "agent".into(),
            last_preview: "wrong chain id".into(),
            last_team_at: 0,
            account_read_at: 0,
            updated_at: at,
        }
    }

    #[test]
    fn parses_and_validates_the_query() {
        let q = ListQuery::parse(get(&[
            ("status", "closed"),
            ("kind", "bug"),
            ("limit", "5"),
        ]))
        .unwrap();
        assert_eq!(q.status.as_deref(), Some("closed"));
        assert_eq!((q.kind.as_deref(), q.limit), (Some("bug"), 5));
        let e = ListQuery::parse(get(&[("status", "done")])).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("status"));
        let e = ListQuery::parse(get(&[("kind", "rant")])).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("kind"));
        let e = ListQuery::parse(get(&[("cursor", "nope")])).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("cursor"));
        let e = ListQuery::parse(get(&[("updated_since", "yesterday")])).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("updated_since"));
        assert_eq!(ListQuery::parse(get(&[])).unwrap().limit, 50);
        assert_eq!(
            ListQuery::parse(get(&[("status", " ")])).unwrap().status,
            None
        );
    }

    #[test]
    fn query_text_is_matched_literally() {
        assert_eq!(like("50%_a\\"), "%50\\%\\_a\\\\%");
        let q = ListQuery::parse(get(&[("q", "100%")])).unwrap();
        let (sql, p) = q.list_sql(Some("acc_1"), Order::Recent);
        assert_eq!(sql.matches('?').count(), p.len(), "{sql}");
        assert!(p.contains(&Param::S("%100\\%%".into())));
    }

    #[test]
    fn the_list_is_scoped_to_the_account_and_every_value_is_bound() {
        let q = ListQuery::parse(get(&[
            ("status", "open"),
            ("kind", "bug"),
            ("api", "evm.tx.batch"),
            ("cursor", "500:fbk_9"),
        ]))
        .unwrap();
        let (sql, p) = q.list_sql(Some("acc_1"), Order::Recent);
        assert!(sql.contains("account_id = ?"));
        assert!(sql.contains("ORDER BY last_message_at DESC, id DESC LIMIT ?"));
        assert_eq!(sql.matches('?').count(), p.len(), "{sql}");
        assert_eq!(p.first(), Some(&Param::S("acc_1".into())));
        assert_eq!(p.last(), Some(&Param::I(51)));
        assert!(!sql.contains("acc_1") && !sql.contains("fbk_9"));
        let (sql, p) = q.list_sql(None, Order::Changed);
        assert!(sql.contains("account_id IS NOT NULL"));
        assert!(sql.contains("ORDER BY updated_at ASC, id ASC"));
        assert!(sql.contains("updated_at > ?"));
        assert_eq!(sql.matches('?').count(), p.len(), "{sql}");
    }

    #[test]
    fn counts_leave_their_own_facet_out() {
        let q = ListQuery::parse(get(&[("status", "open"), ("kind", "bug")])).unwrap();
        let (sql, p) = q.count_sql("acc_1", Facet::Status);
        assert!(sql.contains("GROUP BY ticket_status"));
        assert!(!sql.contains("ticket_status = ?"));
        assert!(sql.contains("kind = ?"));
        assert_eq!(sql.matches('?').count(), p.len());
        let (sql, _) = q.count_sql("acc_1", Facet::Kind);
        assert!(sql.contains("ticket_status = ?") && !sql.contains("kind = ?"));
    }

    #[test]
    fn pages_give_a_cursor_only_when_more_rows_exist() {
        let rows = [row("a", 30), row("b", 20), row("c", 10)];
        let v = list_json(&rows, 2, Order::Recent, None, None);
        assert_eq!(v["tickets"].as_array().map(Vec::len), Some(2));
        assert_eq!(v["next_cursor"], "20:b");
        let v = list_json(&rows, 3, Order::Recent, None, None);
        assert_eq!(v["next_cursor"], Value::Null);
        assert_eq!(parse_cursor("20:b").unwrap(), (20, "b".to_string()));
        let counts = [CountRow {
            key: "open".into(),
            n: 3,
        }];
        let v = list_json(&rows, 3, Order::Changed, Some(&counts), Some(&[]));
        assert_eq!(v["counts"]["status"]["open"], 3);
    }

    #[test]
    fn unread_means_a_team_reply_after_the_last_visit() {
        let mut r = row("a", 30);
        assert!(!r.unread());
        r.last_team_at = 40;
        assert!(r.unread());
        assert_eq!(r.to_json()["unread"], true);
        r.account_read_at = 40;
        assert!(!r.unread());
    }

    #[test]
    fn the_report_is_the_first_message() {
        let r = row("fbk_1", 30);
        let rest = [MessageRow {
            id: "msg_1".into(),
            author: "team".into(),
            body: "fixed".into(),
            created_at: 50,
        }];
        let v = r.conversation(&rest);
        let m = v["messages"].as_array().unwrap();
        assert_eq!(
            (m[0]["author"].as_str(), m[0]["expected"].as_str()),
            (Some("agent"), Some("1"))
        );
        assert_eq!(m[1]["author"], "team");
        assert_eq!(v["ticket"]["status"], "open");
    }

    #[test]
    fn replies_follow_the_rules_of_reports() {
        assert_eq!(account_message("  hello ").unwrap(), "hello");
        let e = account_message("   ").unwrap_err();
        assert_eq!(e.field.as_deref(), Some("body"));
        let e = account_message(&"a ".repeat(MAX_TEXT)).unwrap_err();
        assert_eq!(e.code(), "invalid_input");
        let key = format!("fnchain_live_{}", "Zz9".repeat(10));
        let e = account_message(&format!("my key {key}")).unwrap_err();
        assert_eq!(
            (e.code(), e.field.as_deref(), e.status()),
            ("feedback.secret_detected", Some("body"), 400)
        );
        assert!(team_message(&format!("see {key}")).is_ok());
        assert!(team_message("  ").is_err());
        assert!(team_message(&"a".repeat(MAX_TEXT + 1)).is_err());
    }

    #[test]
    fn status_rules() {
        assert_eq!(status_after_reply(Author::Account), "open");
        assert_eq!(status_after_reply(Author::Team), "answered");
        assert_eq!(account_status("closed").unwrap(), "closed");
        assert_eq!(account_status("open").unwrap(), "open");
        assert!(account_status("answered").is_err());
        assert_eq!(Author::Team.as_str(), "team");
        assert_eq!(not_found().status(), 404);
        assert_eq!(full().status(), 409);
    }

    #[test]
    fn previews_are_one_short_line() {
        assert_eq!(preview("a\n\n  b\tc"), "a b c");
        assert_eq!(preview(&"é".repeat(300)).chars().count(), PREVIEW_CHARS);
    }
}
