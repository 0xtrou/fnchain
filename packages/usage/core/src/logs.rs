//! The audit log read side (ADR-031): filters, sort and keyset cursor of
//! `GET /v1/logs`, the SQL over `usage_call`, and the response bodies. Pure:
//! the read Worker only runs the statements and reads R2.

use crate::{CALL_RETENTION_MS, errors};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use snapfzz_shared_core::credits::credits_str;
use snapfzz_shared_core::event::{Channel, Mode};
use snapfzz_shared_core::{ApiError, time};

pub const DEFAULT_LIMIT: i64 = 50;
pub const MAX_LIMIT: i64 = 100;
/// Most values one filter takes. D1 binds at most 100 parameters to a statement,
/// and the API and key filters are the long ones: 40 + 40 plus the fixed ones
/// (account, times, modes, channels, search, cursor, limit) stay under it.
const MAX_VALUES: usize = 40;
/// Most bound parameters in one statement of the log (D1 limit).
pub const MAX_PARAMS: usize = 100;
/// Longest search text.
const MAX_SEARCH: usize = 200;

fn bad(field: &str, message: &str) -> ApiError {
    ApiError::new(&errors::INVALID_FILTER, message.to_string()).with_field(field)
}

/// Columns the table can be sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Ts,
    LatencyMs,
    Credits,
    Status,
    ApiId,
    RequestId,
    Method,
    Path,
    Key,
    Channel,
    Mode,
}

impl Sort {
    const ALL: [(&'static str, Sort, &'static str, bool); 11] = [
        ("ts", Sort::Ts, "ts", true),
        ("latency_ms", Sort::LatencyMs, "latency_ms", true),
        ("credits", Sort::Credits, "credits", true),
        ("status", Sort::Status, "status", true),
        ("api_id", Sort::ApiId, "api_id", false),
        ("request_id", Sort::RequestId, "event_id", false),
        ("method", Sort::Method, "method", false),
        ("path", Sort::Path, "path", false),
        ("key", Sort::Key, "key_id", false),
        ("channel", Sort::Channel, "channel", false),
        ("mode", Sort::Mode, "mode", false),
    ];

    pub fn parse(s: &str) -> Option<Sort> {
        Sort::ALL.iter().find(|r| r.0 == s).map(|r| r.1)
    }
    pub fn as_str(self) -> &'static str {
        Sort::ALL.iter().find(|r| r.1 == self).map_or("ts", |r| r.0)
    }
    /// The column, from a fixed list: never client text.
    fn column(self) -> &'static str {
        Sort::ALL.iter().find(|r| r.1 == self).map_or("ts", |r| r.2)
    }
    fn numeric(self) -> bool {
        Sort::ALL.iter().any(|r| r.1 == self && r.3)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Asc,
    Desc,
}

impl Dir {
    fn parse(s: &str) -> Option<Dir> {
        match s {
            "asc" => Some(Dir::Asc),
            "desc" => Some(Dir::Desc),
            _ => None,
        }
    }
    fn as_str(self) -> &'static str {
        match self {
            Dir::Asc => "asc",
            Dir::Desc => "desc",
        }
    }
    fn sql(self) -> &'static str {
        match self {
            Dir::Asc => "ASC",
            Dir::Desc => "DESC",
        }
    }
}

/// A status filter: a class (`4xx`) or one code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusSel {
    Class(u16),
    Exact(u16),
}

impl StatusSel {
    fn parse(s: &str) -> Option<StatusSel> {
        let b = s.as_bytes();
        if b.len() == 3 && b[1..] == *b"xx" && (b'1'..=b'5').contains(&b[0]) {
            return Some(StatusSel::Class(u16::from(b[0] - b'0')));
        }
        s.parse::<u16>()
            .ok()
            .filter(|n| (100..=599).contains(n))
            .map(StatusSel::Exact)
    }
    fn sql(self) -> String {
        match self {
            StatusSel::Class(c) => {
                format!("(status >= {} AND status < {})", c * 100, c * 100 + 100)
            }
            StatusSel::Exact(n) => format!("status = {n}"),
        }
    }
}

/// Where a page starts: after this row of the current sort.
#[derive(Debug, Clone, PartialEq)]
pub struct Cursor {
    sort: Sort,
    dir: Dir,
    value: Value,
    id: String,
}

impl Cursor {
    pub fn encode(&self) -> String {
        let body = json!({ "s": self.sort.as_str(), "d": self.dir.as_str(), "v": self.value, "id": self.id });
        URL_SAFE_NO_PAD.encode(body.to_string())
    }

    fn decode(s: &str, sort: Sort, dir: Dir) -> Result<Cursor, ApiError> {
        let invalid = || ApiError::of(&errors::INVALID_CURSOR).with_field("cursor");
        let raw = URL_SAFE_NO_PAD.decode(s).map_err(|_| invalid())?;
        let v: Value = serde_json::from_slice(&raw).map_err(|_| invalid())?;
        let same = v["s"].as_str() == Some(sort.as_str()) && v["d"].as_str() == Some(dir.as_str());
        let value = v["v"].clone();
        let typed = if sort.numeric() {
            value.is_i64()
        } else {
            value.is_string()
        };
        let id = v["id"]
            .as_str()
            .filter(|i| crate::audit::valid_request_id(i));
        match (same && typed, id) {
            (true, Some(id)) => Ok(Cursor {
                sort,
                dir,
                value,
                id: id.to_string(),
            }),
            _ => Err(invalid()),
        }
    }
}

/// What the table is asking for.
#[derive(Debug, Clone, PartialEq)]
pub struct LogQuery {
    pub modes: Vec<Mode>,
    pub q: Option<String>,
    pub apis: Vec<String>,
    pub statuses: Vec<StatusSel>,
    pub keys: Vec<String>,
    pub channels: Vec<Channel>,
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub sort: Sort,
    pub dir: Dir,
    pub cursor: Option<Cursor>,
    pub limit: i64,
}

fn values(params: &[(String, String)], name: &str) -> Result<Vec<String>, ApiError> {
    let mut out: Vec<String> = Vec::new();
    for v in params
        .iter()
        .filter(|(k, _)| k == name)
        .flat_map(|(_, v)| v.split(','))
        .map(str::trim)
        .filter(|v| !v.is_empty())
    {
        // Repeats add nothing to an `IN` list, only bound parameters.
        if !out.iter().any(|o| o == v) {
            out.push(v.to_string());
        }
        if out.len() > MAX_VALUES {
            break;
        }
    }
    if out.len() > MAX_VALUES {
        return Err(bad(name, "Too many values."));
    }
    Ok(out)
}

fn one<'a>(params: &'a [(String, String)], name: &str) -> Option<&'a str> {
    params
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
        .filter(|v| !v.is_empty())
}

fn ids(params: &[(String, String)], name: &str, extra: &[char]) -> Result<Vec<String>, ApiError> {
    let v = values(params, name)?;
    for id in &v {
        let ok = id.len() <= 80
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || extra.contains(&c));
        if !ok {
            return Err(bad(name, "Value has characters the field does not allow."));
        }
    }
    Ok(v)
}

fn instant(params: &[(String, String)], name: &str) -> Result<Option<i64>, ApiError> {
    let Some(s) = one(params, name) else {
        return Ok(None);
    };
    let ms = s
        .parse::<i64>()
        .ok()
        .filter(|n| *n >= 0)
        .or_else(|| time::parse_rfc3339(s));
    ms.map(Some)
        .ok_or_else(|| bad(name, "Use Unix milliseconds or an RFC 3339 time."))
}

impl LogQuery {
    pub fn parse(params: &[(String, String)]) -> Result<LogQuery, ApiError> {
        let modes = values(params, "mode")?
            .iter()
            .map(|m| Mode::parse(m).ok_or_else(|| bad("mode", "mode must be live or test.")))
            .collect::<Result<Vec<_>, _>>()?;
        let channels = values(params, "channel")?
            .iter()
            .map(|c| match c.as_str() {
                "http" => Ok(Channel::Http),
                "mcp" => Ok(Channel::Mcp),
                "x402" => Ok(Channel::X402),
                _ => Err(bad("channel", "channel must be http, mcp or x402.")),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let statuses = values(params, "status")?
            .iter()
            .map(|s| {
                StatusSel::parse(s).ok_or_else(|| {
                    bad(
                        "status",
                        "status must be 2xx, 4xx, 5xx or a code from 100 to 599.",
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        let sort = match one(params, "sort") {
            None => Sort::Ts,
            Some(s) => {
                Sort::parse(s).ok_or_else(|| bad("sort", "sort is not a column of the log."))?
            }
        };
        let dir = match one(params, "dir") {
            None => Dir::Desc,
            Some(d) => Dir::parse(d).ok_or_else(|| bad("dir", "dir must be asc or desc."))?,
        };
        let limit = match one(params, "limit") {
            None => DEFAULT_LIMIT,
            Some(l) => l
                .parse()
                .ok()
                .filter(|l| (1..=MAX_LIMIT).contains(l))
                .ok_or_else(|| bad("limit", "limit must be 1 to 100."))?,
        };
        let q = match one(params, "q") {
            None => None,
            Some(q) if q.chars().count() <= MAX_SEARCH => Some(q.to_string()),
            Some(_) => return Err(bad("q", "q is at most 200 characters.")),
        };
        let cursor = one(params, "cursor")
            .map(|c| Cursor::decode(c, sort, dir))
            .transpose()?;
        let (from, to) = (instant(params, "from")?, instant(params, "to")?);
        if matches!((from, to), (Some(f), Some(t)) if f >= t) {
            return Err(bad("to", "to must be after from."));
        }
        Ok(LogQuery {
            modes,
            q,
            apis: ids(params, "api", &['.'])?,
            statuses,
            keys: ids(params, "key", &[])?,
            channels,
            from,
            to,
            sort,
            dir,
            cursor,
            limit,
        })
    }
}

/// A bound value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arg {
    S(String),
    I(i64),
}

/// A statement and its numbered parameters (`?1`, `?2`, …).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sql {
    pub text: String,
    pub args: Vec<Arg>,
}

/// The facets of the table: which values a filter can take, with counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facet {
    Api,
    Status,
    Key,
    Channel,
    Mode,
}

impl Facet {
    pub const ALL: [Facet; 5] = [
        Facet::Api,
        Facet::Status,
        Facet::Key,
        Facet::Channel,
        Facet::Mode,
    ];

    fn expr(self) -> &'static str {
        match self {
            Facet::Api => "api_id",
            Facet::Status => "status / 100",
            Facet::Key => "key_id",
            Facet::Channel => "channel",
            Facet::Mode => "mode",
        }
    }
}

struct Where {
    parts: Vec<String>,
    args: Vec<Arg>,
}

impl Where {
    fn arg(&mut self, a: Arg) -> String {
        self.args.push(a);
        format!("?{}", self.args.len())
    }
    fn in_list(&mut self, column: &str, items: impl IntoIterator<Item = String>) {
        let marks: Vec<String> = items.into_iter().map(|i| self.arg(Arg::S(i))).collect();
        if !marks.is_empty() {
            self.parts
                .push(format!("{column} IN ({})", marks.join(", ")));
        }
    }
}

/// `%`, `_` and `\` in a search text match themselves.
fn like_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

const COLUMNS: &str = "ts, event_id AS request_id, mode, method, path, api_id, api_version, key_id, status, error_code, credits, latency_ms, channel, has_exchange";

impl LogQuery {
    /// The conditions of this query, without the one of `skip` (a facet's
    /// counts ignore its own filter, so the other options stay visible).
    fn filters(&self, account: &str, now_ms: i64, skip: Option<Facet>) -> Where {
        let mut w = Where {
            parts: Vec::new(),
            args: Vec::new(),
        };
        let a = w.arg(Arg::S(account.to_string()));
        w.parts.push(format!("account_id = {a}"));
        let floor = now_ms - CALL_RETENTION_MS;
        let from = w.arg(Arg::I(self.from.map_or(floor, |f| f.max(floor))));
        w.parts.push(format!("ts >= {from}"));
        if let Some(to) = self.to {
            let to = w.arg(Arg::I(to));
            w.parts.push(format!("ts < {to}"));
        }
        if skip != Some(Facet::Mode) {
            w.in_list("mode", self.modes.iter().map(|m| m.as_str().to_string()));
        }
        if let Some(q) = &self.q {
            let esc = like_escape(q);
            let id = w.arg(Arg::S(format!("{esc}%")));
            let path = w.arg(Arg::S(format!("%{esc}%")));
            w.parts.push(format!(
                "(event_id LIKE {id} ESCAPE '\\' OR path LIKE {path} ESCAPE '\\')"
            ));
        }
        if skip != Some(Facet::Api) {
            w.in_list("api_id", self.apis.iter().cloned());
        }
        if skip != Some(Facet::Status) && !self.statuses.is_empty() {
            let any: Vec<String> = self.statuses.iter().map(|s| s.sql()).collect();
            w.parts.push(format!("({})", any.join(" OR ")));
        }
        if skip != Some(Facet::Key) {
            w.in_list("key_id", self.keys.iter().cloned());
        }
        if skip != Some(Facet::Channel) {
            let names = self.channels.iter().map(|c| c.as_str().to_string());
            w.in_list("channel", names);
        }
        // Last, so the placeholders above keep their numbers. A call is readable
        // for the `keep_days` the account had when it was made (86400000 ms = 1 day).
        let now = w.arg(Arg::I(now_ms));
        w.parts.push(format!("ts + keep_days * 86400000 >= {now}"));
        w
    }

    fn sql(&self, select: &str, tail: &str, w: Where) -> Sql {
        Sql {
            text: format!(
                "SELECT {select} FROM usage_call WHERE {}{tail}",
                w.parts.join(" AND ")
            ),
            args: w.args,
        }
    }

    /// One page: `limit + 1` rows, so the caller knows whether there is more.
    pub fn rows_sql(&self, account: &str, now_ms: i64) -> Sql {
        let mut w = self.filters(account, now_ms, None);
        let col = self.sort.column();
        if let Some(c) = &self.cursor {
            let v = w.arg(match &c.value {
                Value::String(s) => Arg::S(s.clone()),
                v => Arg::I(v.as_i64().unwrap_or(0)),
            });
            let id = w.arg(Arg::S(c.id.clone()));
            let op = if self.dir == Dir::Asc { ">" } else { "<" };
            w.parts.push(format!(
                "({col} {op} {v} OR ({col} = {v} AND event_id {op} {id}))"
            ));
        }
        let limit = w.arg(Arg::I(self.limit + 1));
        let dir = self.dir.sql();
        self.sql(
            COLUMNS,
            &format!(" ORDER BY {col} {dir}, event_id {dir} LIMIT {limit}"),
            w,
        )
    }

    /// How many rows match all filters.
    pub fn count_sql(&self, account: &str, now_ms: i64) -> Sql {
        self.sql("COUNT(*) AS count", "", self.filters(account, now_ms, None))
    }

    /// Values and counts of one facet under the other filters.
    pub fn facet_sql(&self, facet: Facet, account: &str, now_ms: i64) -> Sql {
        let w = self.filters(account, now_ms, Some(facet));
        self.sql(
            &format!("{} AS value, COUNT(*) AS count", facet.expr()),
            " GROUP BY value ORDER BY count DESC, value LIMIT 200",
            w,
        )
    }
}

/// One row of the account by request id, for the detail page. The account id
/// is part of the statement, so another account's request reads as not found.
pub fn detail_sql(account: &str, request_id: &str, now_ms: i64) -> Sql {
    Sql {
        text: format!(
            "SELECT {COLUMNS} FROM usage_call WHERE account_id = ?1 AND event_id = ?2 AND ts + keep_days * 86400000 >= ?3"
        ),
        args: vec![
            Arg::S(account.to_string()),
            Arg::S(request_id.to_string()),
            Arg::I(now_ms),
        ],
    }
}

/// A row of the index, as the database returns it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LogRow {
    pub ts: i64,
    pub request_id: String,
    pub mode: String,
    pub method: String,
    pub path: String,
    pub api_id: String,
    pub api_version: i64,
    pub key_id: String,
    pub status: i64,
    pub error_code: Option<String>,
    pub credits: i64,
    pub latency_ms: i64,
    pub channel: String,
    pub has_exchange: i64,
}

impl LogRow {
    fn sort_value(&self, sort: Sort) -> Value {
        match sort {
            Sort::Ts => json!(self.ts),
            Sort::LatencyMs => json!(self.latency_ms),
            Sort::Credits => json!(self.credits),
            Sort::Status => json!(self.status),
            Sort::ApiId => json!(self.api_id),
            Sort::RequestId => json!(self.request_id),
            Sort::Method => json!(self.method),
            Sort::Path => json!(self.path),
            Sort::Key => json!(self.key_id),
            Sort::Channel => json!(self.channel),
            Sort::Mode => json!(self.mode),
        }
    }

    pub fn to_json(&self) -> Value {
        json!({
            "request_id": self.request_id, "ts": time::rfc3339(self.ts), "mode": self.mode,
            "method": self.method, "path": self.path, "api_id": self.api_id,
            "api_version": self.api_version, "key_id": self.key_id, "status": self.status,
            "error_code": self.error_code, "credits": credits_str(self.credits),
            "latency_ms": self.latency_ms, "channel": self.channel,
            "has_exchange": self.has_exchange != 0,
        })
    }
}

/// The rows to return and the cursor of the next page, from the `limit + 1`
/// rows that were read.
pub fn page(mut rows: Vec<LogRow>, q: &LogQuery) -> (Vec<LogRow>, Option<String>) {
    let more = rows.len() as i64 > q.limit;
    rows.truncate(q.limit as usize);
    let next = rows.last().filter(|_| more).map(|r| {
        Cursor {
            sort: q.sort,
            dir: q.dir,
            value: r.sort_value(q.sort),
            id: r.request_id.clone(),
        }
        .encode()
    });
    (rows, next)
}

/// A value of a facet and how many rows have it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct FacetRow {
    pub value: Value,
    pub count: i64,
}

/// `[{ value, count }]`; status classes read `2xx`, `4xx`.
pub fn facet_json(facet: Facet, rows: &[FacetRow]) -> Value {
    let list: Vec<Value> = rows
        .iter()
        .map(|r| {
            let value = match (facet, r.value.as_i64()) {
                (Facet::Status, Some(c)) => json!(format!("{c}xx")),
                _ => r.value.clone(),
            };
            json!({ "value": value, "count": r.count })
        })
        .collect();
    Value::Array(list)
}

/// The longest window among the account's calls that are still readable. It is
/// what the Logs page says it keeps; an account with no calls gets the base.
pub fn retention_sql(account: &str, now_ms: i64) -> Sql {
    Sql {
        text: "SELECT MAX(keep_days) AS days FROM usage_call WHERE account_id = ?1 AND ts >= ?2 AND ts + keep_days * 86400000 >= ?3".to_string(),
        args: vec![
            Arg::S(account.to_string()),
            Arg::I(now_ms - CALL_RETENTION_MS),
            Arg::I(now_ms),
        ],
    }
}

/// `GET /v1/logs` body. `retention_days` is the account's own window.
pub fn list_json(
    rows: &[LogRow],
    next: Option<String>,
    total: i64,
    facets: &[(Facet, Vec<FacetRow>)],
    retention_days: i64,
) -> Value {
    let mut f = Map::new();
    for (facet, r) in facets {
        let name = match facet {
            Facet::Api => "api",
            Facet::Status => "status",
            Facet::Key => "key",
            Facet::Channel => "channel",
            Facet::Mode => "mode",
        };
        f.insert(name.into(), facet_json(*facet, r));
    }
    json!({
        "rows": rows.iter().map(LogRow::to_json).collect::<Vec<_>>(),
        "next_cursor": next,
        "total": total,
        "facets": f,
        "retention_days": retention_days,
    })
}

/// `GET /v1/logs/{id}` body: the index row, joined with the stored object when
/// there is one. `object` is the audit object without the account id.
pub fn detail_json(row: &LogRow, object: Option<&Value>) -> Value {
    let mut log = row.to_json();
    if let (Some(o), Some(m)) = (object, log.as_object_mut()) {
        for k in ["tier", "colo", "pricing_version"] {
            if let Some(v) = o.get(k) {
                m.insert(k.into(), v.clone());
            }
        }
    }
    json!({
        "log": log,
        "request": object.map_or(Value::Null, |o| o["request"].clone()),
        "response": object.map_or(Value::Null, |o| o["response"].clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn row(id: &str, ts: i64, latency: i64) -> LogRow {
        LogRow {
            ts,
            request_id: id.into(),
            mode: "live".into(),
            method: "POST".into(),
            path: "/v1/evm/tx/decode".into(),
            api_id: "evm.tx.decode".into(),
            api_version: 1,
            key_id: "key_1".into(),
            status: 200,
            error_code: None,
            credits: 1,
            latency_ms: latency,
            channel: "http".into(),
            has_exchange: 1,
        }
    }

    const NOW: i64 = 1_800_000_000_000;

    #[test]
    fn defaults() {
        let q = LogQuery::parse(&[]).unwrap();
        assert_eq!((q.sort, q.dir, q.limit), (Sort::Ts, Dir::Desc, 50));
        assert!(q.modes.is_empty() && q.cursor.is_none() && q.q.is_none());
    }

    #[test]
    fn parses_every_filter() {
        let q = LogQuery::parse(&p(&[
            ("mode", "live,test"),
            ("q", "req_1"),
            ("api", "evm.tx.decode,evm.abi.encode"),
            ("status", "4xx"),
            ("status", "500"),
            ("key", "key_1"),
            ("channel", "mcp"),
            ("from", "1000"),
            ("to", "2026-12-05T00:00:00Z"),
            ("sort", "latency_ms"),
            ("dir", "asc"),
            ("limit", "10"),
        ]))
        .unwrap();
        assert_eq!(q.modes, [Mode::Live, Mode::Test]);
        assert_eq!(q.apis.len(), 2);
        assert_eq!(q.statuses, [StatusSel::Class(4), StatusSel::Exact(500)]);
        assert_eq!(q.channels, [Channel::Mcp]);
        assert_eq!(
            (q.from, q.sort, q.dir, q.limit),
            (Some(1000), Sort::LatencyMs, Dir::Asc, 10)
        );
        assert_eq!(q.to, time::parse_rfc3339("2026-12-05T00:00:00Z"));
    }

    #[test]
    fn rejects_what_it_does_not_know() {
        for (k, v) in [
            ("mode", "prod"),
            ("status", "9xx"),
            ("status", "99"),
            ("status", "2xx; DROP TABLE usage_call"),
            ("channel", "ftp"),
            ("sort", "password"),
            ("dir", "up"),
            ("limit", "0"),
            ("limit", "101"),
            ("api", "a b"),
            ("key", "k'--"),
            ("from", "yesterday"),
        ] {
            let e = LogQuery::parse(&p(&[(k, v)])).unwrap_err();
            assert_eq!(e.code(), "usage.invalid_filter", "{k}={v}");
        }
        let e = LogQuery::parse(&p(&[("from", "5"), ("to", "5")])).unwrap_err();
        assert_eq!(e.code(), "usage.invalid_filter");
        let long = "x".repeat(201);
        assert!(LogQuery::parse(&p(&[("q", &long)])).is_err());
        let many = (0..=MAX_VALUES)
            .map(|i| format!("a{i}"))
            .collect::<Vec<_>>()
            .join(",");
        assert!(LogQuery::parse(&p(&[("api", &many)])).is_err());
    }

    #[test]
    fn default_page_reads_the_account_newest_first() {
        let q = LogQuery::parse(&[]).unwrap();
        let s = q.rows_sql("acc_1", NOW);
        assert!(
            s.text
                .contains("WHERE account_id = ?1 AND ts >= ?2 AND ts + keep_days * 86400000 >= ?3 ORDER BY ts DESC, event_id DESC LIMIT ?4"),
            "{}",
            s.text
        );
        assert_eq!(
            s.args,
            [
                Arg::S("acc_1".into()),
                Arg::I(NOW - CALL_RETENTION_MS),
                Arg::I(NOW),
                Arg::I(51)
            ]
        );
    }

    #[test]
    fn filters_become_parameters_and_the_floor_holds() {
        let q = LogQuery::parse(&p(&[
            ("api", "evm.tx.decode"),
            ("status", "5xx"),
            ("q", "50%_off"),
            ("from", "1"),
        ]))
        .unwrap();
        let s = q.rows_sql("acc_1", NOW);
        assert!(s.text.contains("api_id IN (?5)"));
        assert!(s.text.contains("(status >= 500 AND status < 600)"));
        assert!(s.args.contains(&Arg::S("50\\%\\_off%".into())));
        assert!(s.args.contains(&Arg::S("%50\\%\\_off%".into())));
        assert_eq!(
            s.args[1],
            Arg::I(NOW - CALL_RETENTION_MS),
            "from is not below retention"
        );
        // No client text in the statement itself.
        assert!(!s.text.contains("evm.tx.decode") && !s.text.contains("off"));
    }

    #[test]
    fn facets_ignore_their_own_filter() {
        let q = LogQuery::parse(&p(&[
            ("api", "evm.tx.decode"),
            ("channel", "mcp"),
            ("status", "4xx"),
        ]))
        .unwrap();
        let api = q.facet_sql(Facet::Api, "a", NOW);
        assert!(
            !api.text.contains("api_id IN")
                && api.text.contains("channel IN")
                && api.text.contains("status >= 400")
        );
        assert!(
            api.text
                .starts_with("SELECT api_id AS value, COUNT(*) AS count")
        );
        let status = q.facet_sql(Facet::Status, "a", NOW);
        assert!(!status.text.contains("status >=") && status.text.contains("api_id IN"));
        assert!(status.text.contains("status / 100 AS value"));
        let total = q.count_sql("a", NOW);
        assert!(total.text.contains("api_id IN") && total.text.contains("channel IN"));
    }

    #[test]
    fn cursor_round_trips_and_binds_to_the_sort() {
        let q = LogQuery::parse(&p(&[("limit", "2")])).unwrap();
        let rows = vec![
            row("req_c", 30, 1),
            row("req_b", 20, 1),
            row("req_a", 10, 1),
        ];
        let (rows, next) = page(rows, &q);
        assert_eq!(rows.len(), 2);
        let next = next.expect("more rows");
        let q2 = LogQuery::parse(&p(&[("limit", "2"), ("cursor", &next)])).unwrap();
        let s = q2.rows_sql("a", NOW);
        assert!(
            s.text.contains("(ts < ?4 OR (ts = ?4 AND event_id < ?5))"),
            "{}",
            s.text
        );
        assert_eq!(s.args[2], Arg::I(NOW), "the window comes before the cursor");
        assert_eq!(s.args[3], Arg::I(20));
        assert_eq!(s.args[4], Arg::S("req_b".into()));
        for bad in [
            LogQuery::parse(&p(&[("cursor", &next), ("sort", "latency_ms")])),
            LogQuery::parse(&p(&[("cursor", &next), ("dir", "asc")])),
            LogQuery::parse(&p(&[("cursor", "not base64!")])),
            LogQuery::parse(&p(&[("cursor", &URL_SAFE_NO_PAD.encode("{}"))])),
        ] {
            assert_eq!(bad.unwrap_err().code(), "usage.invalid_cursor");
        }
    }

    #[test]
    fn text_sort_cursor_uses_text_and_asc_flips_the_comparison() {
        let q = LogQuery::parse(&p(&[("sort", "api_id"), ("dir", "asc"), ("limit", "1")])).unwrap();
        let (_, next) = page(vec![row("req_a", 1, 1), row("req_b", 2, 1)], &q);
        let q2 = LogQuery::parse(&p(&[
            ("sort", "api_id"),
            ("dir", "asc"),
            ("cursor", &next.unwrap()),
        ]))
        .unwrap();
        let s = q2.rows_sql("a", NOW);
        assert!(s.text.contains(
            "(api_id > ?4 OR (api_id = ?4 AND event_id > ?5)) ORDER BY api_id ASC, event_id ASC"
        ));
        assert_eq!(s.args[3], Arg::S("evm.tx.decode".into()));
    }

    #[test]
    fn detail_statement_is_scoped_to_the_account() {
        let s = detail_sql("acc_1", "req_1", NOW);
        assert!(s.text.ends_with(
            "WHERE account_id = ?1 AND event_id = ?2 AND ts + keep_days * 86400000 >= ?3"
        ));
        assert_eq!(
            s.args,
            [Arg::S("acc_1".into()), Arg::S("req_1".into()), Arg::I(NOW)]
        );
    }

    #[test]
    fn last_page_has_no_cursor() {
        let q = LogQuery::parse(&p(&[("limit", "5")])).unwrap();
        let (rows, next) = page(vec![row("req_a", 1, 1)], &q);
        assert_eq!((rows.len(), next), (1, None));
    }

    #[test]
    fn bodies() {
        let r = row("req_a", 1_800_000_000_000, 5);
        let facets = vec![(
            Facet::Status,
            vec![
                FacetRow {
                    value: json!(2),
                    count: 9,
                },
                FacetRow {
                    value: json!(4),
                    count: 1,
                },
            ],
        )];
        let body = list_json(std::slice::from_ref(&r), None, 10, &facets, 30);
        assert_eq!(body["rows"][0]["credits"], "0.001");
        assert_eq!(body["rows"][0]["has_exchange"], true);
        assert_eq!(
            body["facets"]["status"][0],
            json!({ "value": "2xx", "count": 9 })
        );
        assert_eq!(body["total"], 10);
        assert_eq!(body["retention_days"], 30);
        let d = detail_json(
            &r,
            Some(
                &json!({ "tier": "instant", "request": { "method": "POST" }, "response": { "status": 200 } }),
            ),
        );
        assert_eq!(d["log"]["tier"], "instant");
        assert_eq!(d["request"]["method"], "POST");
        let none = detail_json(&r, None);
        assert!(none["request"].is_null() && none["response"].is_null());
    }

    #[test]
    fn the_heaviest_query_binds_fewer_parameters_than_d1_allows() {
        let list = |prefix: &str, n: usize| {
            (0..n)
                .map(|i| format!("{prefix}{i}"))
                .collect::<Vec<_>>()
                .join(",")
        };
        let first = LogQuery::parse(&p(&[("limit", "1")])).unwrap();
        let rows = vec![row("req_a", 5, 1), row("req_b", 4, 1)];
        let cursor = page(rows, &first).1.unwrap();
        let apis = list("a.b.c", MAX_VALUES);
        let keys = list("key_", MAX_VALUES);
        let q = LogQuery::parse(&p(&[
            ("mode", "live,test,live,test"),
            ("channel", "http,mcp,x402,http"),
            ("api", &apis),
            ("key", &keys),
            ("q", "x"),
            ("from", "1"),
            ("to", "2000000000000"),
            ("cursor", &cursor),
            ("limit", "1"),
        ]))
        .unwrap();
        assert_eq!(q.modes.len(), 2, "repeats are dropped");
        let sql = q.rows_sql("acc_1", 2_000_000_000_000);
        assert!(
            sql.args.len() <= MAX_PARAMS,
            "{} parameters",
            sql.args.len()
        );
        let too_many = list("a.b.c", MAX_VALUES + 1);
        assert!(LogQuery::parse(&p(&[("api", &too_many)])).is_err());
    }
}
