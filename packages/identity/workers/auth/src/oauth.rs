//! OAuth authorization server for MCP apps (agent-connect-oauth.md §3,
//! console-api.md §3.1): metadata, client registration (DCR and client metadata
//! documents), and the consent endpoints the web app calls.

use crate::{db, session_account};
use fnchain_identity_core::errors::{
    AUTH_CODE_TTL_MS, MAX_DAILY_LIMIT_USD_CENTS, OAUTH_CLIENT_UNREACHABLE, OAUTH_INVALID_CLIENT,
};
use fnchain_identity_core::oauth as o;
use fnchain_identity_core::token_hash;
use fnchain_shared_core::{ApiError, codes, ids};
use fnchain_shared_edge::{self as edge, d1::P};
use serde::Deserialize;
use serde_json::{Value, json};
use worker::{Env, Request};

/// How long a fetched client metadata document is trusted.
const CIMD_TTL_MS: i64 = 60 * 60 * 1000;
/// Largest client metadata document we read.
const CIMD_MAX_BYTES: usize = 64 * 1024;
/// How long we wait for a client metadata document.
const CIMD_TIMEOUT_MS: u64 = 3_000;
/// Most client metadata documents fetched per hour, platform wide. Fetches
/// only happen when a signed-in person starts an authorization.
const MAX_CIMD_FETCH_PER_HOUR: i64 = 120;
/// Most dynamic registrations per hour, platform wide.
const MAX_DCR_PER_HOUR: i64 = 200;
/// Most dynamic registrations per hour from one address.
const MAX_DCR_PER_IP_PER_HOUR: i64 = 10;

pub fn issuer(env: &Env) -> String {
    edge::var(env, "OAUTH_ISSUER").unwrap_or_else(|| "http://127.0.0.1:8788".into())
}

/// The one resource tokens are issued for: the MCP server URL (RFC 8707).
pub fn resource(env: &Env) -> String {
    edge::var(env, "MCP_RESOURCE").unwrap_or_else(|| "http://127.0.0.1:8792/mcp".into())
}

pub fn web_origin(env: &Env) -> String {
    edge::var(env, "WEB_ORIGIN").unwrap_or_else(|| "http://127.0.0.1:3000".into())
}

/// RFC 8414 document.
pub fn metadata(env: &Env) -> Value {
    let iss = issuer(env);
    json!({
        "issuer": iss,
        "authorization_endpoint": format!("{}/oauth/authorize", web_origin(env)),
        "token_endpoint": format!("{iss}/oauth/token"),
        "registration_endpoint": format!("{iss}/oauth/register"),
        "device_authorization_endpoint": format!("{iss}/oauth/device_authorization"),
        "revocation_endpoint": format!("{iss}/oauth/revoke"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "refresh_token", fnchain_identity_core::device::GRANT_TYPE],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
        "revocation_endpoint_auth_methods_supported": ["none"],
        "scopes_supported": o::SCOPES_SUPPORTED,
        "client_id_metadata_document_supported": true,
        "authorization_response_iss_parameter_supported": true,
    })
}

/// A client we can issue codes to.
pub struct Client {
    pub id: String,
    pub name: String,
    pub redirect_uris: Vec<String>,
    /// True when the client id is an https URL whose host serves the document.
    /// That says where the app is hosted, not who runs it: consent shows the
    /// host, and a self-registered (`dcr`) app is shown as unverified.
    pub verified: bool,
    /// `dcr`, `cimd` or `first_party` (the Fnchain CLI).
    pub kind: String,
}

#[derive(Deserialize)]
struct ClientRow {
    id: String,
    kind: String,
    name: String,
    redirect_uris: String,
    fetched_at: i64,
}

impl ClientRow {
    fn into_client(self) -> Client {
        Client {
            verified: self.kind == "cimd",
            kind: self.kind,
            id: self.id,
            name: self.name,
            redirect_uris: serde_json::from_str(&self.redirect_uris).unwrap_or_default(),
        }
    }
}

async fn stored_client(env: &Env, id: &str) -> Result<Option<ClientRow>, ApiError> {
    edge::d1::first(
        &db(env)?,
        "SELECT id, kind, name, redirect_uris, fetched_at FROM oauth_client WHERE id = ?1",
        &[id.into()],
    )
    .await
}

async fn fetch_cimd(env: &Env, client_id: &str) -> Result<Client, ApiError> {
    let unreachable = |m: &str| ApiError::new(&OAUTH_CLIENT_UNREACHABLE, m.to_string());
    // Every fetch is a request we make for a stranger's URL: bounded in number,
    // time and size, and redirects are not followed.
    #[derive(Deserialize)]
    struct Count {
        n: i64,
    }
    let recent: Option<Count> = edge::d1::first(
        &db(env)?,
        "SELECT COUNT(*) AS n FROM oauth_client WHERE kind = 'cimd' AND fetched_at > ?1",
        &[(edge::now_ms() - 3_600_000).into()],
    )
    .await?;
    if recent.map_or(0, |c| c.n) >= MAX_CIMD_FETCH_PER_HOUR {
        return Err(ApiError::of(&codes::RATE_LIMITED).with("retry_after_s", 600));
    }
    let (status, bytes) = edge::https_get_limited(
        client_id,
        "application/json",
        CIMD_MAX_BYTES,
        CIMD_TIMEOUT_MS,
    )
    .await
    .map_err(|_| {
        unreachable("The client metadata document did not answer in time, or is too large.")
    })?;
    if status != 200 {
        return Err(unreachable("The client metadata document is missing."));
    }
    let doc: Value = serde_json::from_slice(&bytes)
        .map_err(|_| unreachable("The client metadata document is not JSON."))?;
    let mut meta = o::parse_cimd(client_id, &doc)?;
    meta.name = o::cimd_display_name(&meta.name, client_id);
    let uris = serde_json::to_string(&meta.redirect_uris).map_err(edge::internal("json"))?;
    edge::d1::run(
        &db(env)?,
        "INSERT INTO oauth_client (id, kind, name, redirect_uris, created_at, fetched_at) VALUES (?1, 'cimd', ?2, ?3, ?4, ?4) \
         ON CONFLICT(id) DO UPDATE SET name = ?2, redirect_uris = ?3, fetched_at = ?4",
        &[client_id.into(), (&meta.name).into(), (&uris).into(), edge::now_ms().into()],
    )
    .await?;
    Ok(Client {
        id: client_id.into(),
        name: meta.name,
        redirect_uris: meta.redirect_uris,
        verified: true,
        kind: "cimd".into(),
    })
}

/// A client that is already known, for the token endpoint. It never fetches
/// anything and never writes: the endpoint has no sign-in, so a stranger must
/// not be able to make us fetch a URL or store a row (M3). A client metadata
/// URL is known once a signed-in person has started an authorization with it.
pub async fn known_client(env: &Env, client_id: &str) -> Result<Client, ApiError> {
    if client_id == o::CLI_CLIENT_ID {
        return Ok(cli_client());
    }
    if client_id.is_empty() || client_id.len() > 300 {
        return Err(ApiError::of(&OAUTH_INVALID_CLIENT));
    }
    stored_client(env, client_id)
        .await?
        .map(ClientRow::into_client)
        .ok_or_else(|| ApiError::of(&OAUTH_INVALID_CLIENT))
}

/// Resolve a `client_id` for an authorization request, which has a signed-in
/// person behind it: a registered client, or an https client metadata URL
/// (fetched and cached for an hour; a stale copy is used when the fetch fails).
pub async fn client(env: &Env, client_id: &str) -> Result<Client, ApiError> {
    let unknown = || ApiError::of(&OAUTH_INVALID_CLIENT);
    if client_id.is_empty() || client_id.len() > 300 {
        return Err(unknown());
    }
    if client_id == o::CLI_CLIENT_ID {
        return Ok(cli_client());
    }
    let stored = stored_client(env, client_id).await?;
    if !client_id.starts_with("https://") {
        return stored
            .filter(|r| r.kind == "dcr")
            .map(ClientRow::into_client)
            .ok_or_else(unknown);
    }
    if let Some(r) = &stored
        && edge::now_ms() - r.fetched_at < CIMD_TTL_MS
    {
        return stored.map(ClientRow::into_client).ok_or_else(unknown);
    }
    if !o::cimd_url_ok(client_id) {
        return Err(unknown());
    }
    match fetch_cimd(env, client_id).await {
        Ok(c) => Ok(c),
        Err(e) => stored.map(ClientRow::into_client).ok_or(e),
    }
}

/// `POST /oauth/register` (RFC 7591), public clients only.
pub async fn register(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let doc: Value = edge::read_small_json(req).await?;
    let mut meta = o::parse_client_metadata(&doc)?;
    // A self-registered app picks its own name, so the name is held to rules (M4).
    meta.name = o::dcr_name(&doc)?;
    if let Some(ip) = edge::client_ip(req)
        && let Err(retry) =
            edge::rate_limit(env, "dcr-ip", &ip, MAX_DCR_PER_IP_PER_HOUR, 3600).await
    {
        return Err(ApiError::of(&codes::RATE_LIMITED).with("retry_after_s", retry));
    }
    #[derive(Deserialize)]
    struct Count {
        n: i64,
    }
    let now = edge::now_ms();
    let recent: Option<Count> = edge::d1::first(
        &db(env)?,
        "SELECT COUNT(*) AS n FROM oauth_client WHERE kind = 'dcr' AND created_at > ?1",
        &[(now - 3_600_000).into()],
    )
    .await?;
    if recent.map_or(0, |c| c.n) >= MAX_DCR_PER_HOUR {
        return Err(ApiError::of(&codes::RATE_LIMITED).with("retry_after_s", 600));
    }
    let id = ids::id("cli", &edge::random::<16>()?);
    let uris = serde_json::to_string(&meta.redirect_uris).map_err(edge::internal("json"))?;
    edge::d1::run(
        &db(env)?,
        "INSERT INTO oauth_client (id, kind, name, redirect_uris, created_at, fetched_at) VALUES (?1, 'dcr', ?2, ?3, ?4, ?4)",
        &[(&id).into(), (&meta.name).into(), (&uris).into(), now.into()],
    )
    .await?;
    Ok(json!({
        "client_id": id, "client_id_issued_at": now / 1000, "client_name": meta.name,
        "redirect_uris": meta.redirect_uris, "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"], "token_endpoint_auth_method": "none",
    }))
}

/// Parameters of an authorization request, as the web app passes them through.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct AuthParams {
    pub client_id: String,
    pub redirect_uri: String,
    pub scope: String,
    pub state: Option<String>,
    pub code_challenge: String,
    pub code_challenge_method: String,
    pub response_type: Option<String>,
    pub resource: Option<String>,
}

/// The built-in first-party CLI client (ADR-036).
pub(crate) fn cli_client() -> Client {
    Client {
        id: o::CLI_CLIENT_ID.into(),
        name: o::CLI_CLIENT_NAME.into(),
        redirect_uris: vec![o::CLI_REDIRECT_URI.into()],
        verified: true,
        kind: "first_party".into(),
    }
}

/// Everything checked about an authorization request.
pub(crate) struct Checked {
    pub(crate) client: Client,
    pub(crate) scopes: Vec<&'static str>,
}

async fn check(env: &Env, p: &AuthParams) -> Result<Checked, ApiError> {
    if p.response_type.as_deref().is_some_and(|t| t != "code") {
        return Err(ApiError::invalid(
            "response_type",
            "Only response_type=code is supported.",
        ));
    }
    let client = client(env, &p.client_id)
        .await
        .map_err(|e| match e.code() {
            "identity.oauth_invalid_client" => {
                ApiError::invalid("client_id", "This app is not registered.")
            }
            _ => e.with_field("client_id"),
        })?;
    if !o::redirect_allowed(&client.redirect_uris, &p.redirect_uri) {
        return Err(ApiError::invalid(
            "redirect_uri",
            "This redirect address is not allowed for the app.",
        ));
    }
    if p.code_challenge_method != "S256" {
        return Err(ApiError::invalid(
            "code_challenge_method",
            "Use code_challenge_method=S256.",
        ));
    }
    if !o::valid_challenge(&p.code_challenge) {
        return Err(ApiError::invalid(
            "code_challenge",
            "code_challenge is not a valid S256 challenge.",
        ));
    }
    if p.resource.as_deref().is_some_and(|r| r != resource(env)) {
        return Err(ApiError::invalid(
            "resource",
            "Tokens are only issued for the Fnchain MCP server.",
        ));
    }
    let scopes = o::parse_scopes(&p.scope)?;
    if !o::scopes_allowed(&scopes, &client.id) {
        return Err(ApiError::new(
            &fnchain_identity_core::errors::OAUTH_INVALID_SCOPE,
            "Only the Fnchain CLI can ask for the console scope.",
        )
        .with_field("scope"));
    }
    Ok(Checked { client, scopes })
}

/// `GET /v1/oauth/authorize-info?{params}`
pub async fn authorize_info(req: &Request, env: &Env) -> Result<Value, ApiError> {
    session_account(req, env).await?;
    let url = req.url().map_err(edge::internal("url"))?;
    let map: serde_json::Map<String, Value> = url
        .query_pairs()
        .map(|(k, v)| (k.to_string(), Value::String(v.to_string())))
        .collect();
    let p: AuthParams = serde_json::from_value(Value::Object(map))?;
    let c = check(env, &p).await?;
    let scopes: Vec<&o::ScopeInfo> = o::SCOPES
        .iter()
        .filter(|s| c.scopes.contains(&s.id))
        .collect();
    // An app that registered itself, or any app we know only by its own words,
    // is not vouched for by us: the consent page says so.
    let warning = if c.client.verified {
        None
    } else {
        Some(
            "This app registered itself. Fnchain has not checked who runs it. Continue only if you started this connection.",
        )
    };
    Ok(json!({
        "client_id": c.client.id, "client_name": c.client.name, "verified": c.client.verified,
        "client_kind": c.client.kind, "warning": warning,
        "redirect_host": o::redirect_host(&p.redirect_uri), "scopes": scopes,
    }))
}

#[derive(Deserialize)]
struct Decision {
    #[serde(flatten)]
    params: AuthParams,
    decision: String,
    #[serde(default)]
    daily_limit_usd_cents: Option<i64>,
}

/// Validate a daily limit in USD cents: none, or 1 to the maximum.
pub fn check_limit(v: Option<i64>) -> Result<Option<i64>, ApiError> {
    match v {
        Some(c) if !(1..=MAX_DAILY_LIMIT_USD_CENTS).contains(&c) => Err(ApiError::invalid(
            "daily_limit_usd_cents",
            "The daily limit must be at least $0.01, or empty for no limit.",
        )),
        other => Ok(other),
    }
}

/// `POST /v1/oauth/authorize`
pub async fn authorize(req: &mut Request, env: &Env) -> Result<Value, ApiError> {
    let a = session_account(req, env).await?;
    let d: Decision = edge::read_small_json(req).await?;
    let p = &d.params;
    let c = check(env, p).await?;
    let iss = issuer(env);
    let mut out: Vec<(&str, &str)> = Vec::new();
    if let Some(s) = p.state.as_deref() {
        out.push(("state", s));
    }
    match d.decision.as_str() {
        "deny" => {
            out.insert(0, ("error", "access_denied"));
            out.push(("iss", &iss));
            Ok(json!({ "redirect_url": o::with_query(&p.redirect_uri, &out) }))
        }
        "allow" => {
            let limit = check_limit(d.daily_limit_usd_cents)?;
            let grant_id = upsert_grant(env, &a.id, &c, limit).await?;
            let code = o::new_code(&edge::random::<32>()?);
            let now = edge::now_ms();
            edge::d1::run(
                &db(env)?,
                "INSERT INTO oauth_code (hash, grant_id, client_id, redirect_uri, scopes, code_challenge, created_at, expires_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                &[
                    (&token_hash(&code)).into(),
                    (&grant_id).into(),
                    (&c.client.id).into(),
                    (&p.redirect_uri).into(),
                    (&c.scopes.join(" ")).into(),
                    (&p.code_challenge).into(),
                    now.into(),
                    (now + AUTH_CODE_TTL_MS).into(),
                ],
            )
            .await?;
            out.insert(0, ("code", &code));
            out.push(("iss", &iss));
            Ok(json!({ "redirect_url": o::with_query(&p.redirect_uri, &out) }))
        }
        _ => Err(ApiError::invalid(
            "decision",
            "Decision must be allow or deny.",
        )),
    }
}

/// One active grant per account and client: connecting again updates it.
pub(crate) async fn upsert_grant(
    env: &Env,
    account_id: &str,
    c: &Checked,
    limit: Option<i64>,
) -> Result<String, ApiError> {
    #[derive(Deserialize)]
    struct G {
        id: String,
    }
    let scopes = c.scopes.join(" ");
    let existing: Option<G> = edge::d1::first(
        &db(env)?,
        "SELECT id FROM agent_grant WHERE account_id = ?1 AND client_id = ?2 AND revoked_at IS NULL",
        &[account_id.into(), (&c.client.id).into()],
    )
    .await?;
    if let Some(g) = existing {
        edge::d1::run(
            &db(env)?,
            "UPDATE agent_grant SET scopes = ?2, daily_limit_usd_cents = ?3, client_name = ?4 WHERE id = ?1",
            &[(&g.id).into(), (&scopes).into(), limit.into(), (&c.client.name).into()],
        )
        .await?;
        // Tokens already out are cut to the new scopes at once, not after the cache lifetime.
        crate::token::recache_grant(env, &g.id).await?;
        return Ok(g.id);
    }
    let id = ids::id("agt", &edge::random::<12>()?);
    edge::d1::run(
        &db(env)?,
        "INSERT INTO agent_grant (id, account_id, client_id, client_name, scopes, daily_limit_usd_cents, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        &[
            (&id).into(),
            P::S(account_id),
            (&c.client.id).into(),
            (&c.client.name).into(),
            (&scopes).into(),
            limit.into(),
            edge::now_ms().into(),
        ],
    )
    .await?;
    Ok(id)
}
