//! Edge glue of the security domain (ADR-033). Every public Worker calls
//! [`guard`] first; the gateway and the MCP Worker call [`key_miss`] when the
//! key cache misses and [`refuse_account`] after a key lookup; identity calls
//! [`refuse_email`] and [`refuse_account`] on sign-in.
//!
//! Bindings a Worker needs: KV `KEYS` (reads the snapshot), service `SECURITY`
//! and secret `INTERNAL_SECRET` (reports watch events). Without them the guard
//! fails open: no bans, nothing recorded, severe signatures still refused.

use futures::FutureExt;
use futures::future::{Either, select};
use serde_json::json;
use snapfzz_security_core::burst::Rule;
use snapfzz_security_core::event::SecurityEvent;
use snapfzz_security_core::fingerprint::{Network, Tls};
use snapfzz_security_core::guard::{self, Action, Ctx, Inbound, State, Verdict};
use snapfzz_security_core::snapshot::{self, BanList, Cache, Lookup, Plan};
use snapfzz_security_core::{DOMAIN, errors};
use snapfzz_shared_core::{ApiError, codes};
use snapfzz_shared_edge as edge;
use std::cell::RefCell;
use std::rc::Rc;
use worker::js_sys::Reflect;
use worker::wasm_bindgen::JsValue;
use worker::{Context, Env, Method, Request, Response};

pub use snapfzz_security_core::Surface;
pub use snapfzz_security_core::burst::KEY_MISS;

/// Path of the ingest on the security Worker.
pub const EVENTS_PATH: &str = "/internal/security/events";

thread_local! {
    static SNAPSHOT: RefCell<Cache> = RefCell::new(Cache::default());
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// A missing key is an empty list (nothing banned yet), not a failure.
async fn load(env: &Env) -> Result<BanList, String> {
    let kv = env.kv("KEYS").map_err(|e| e.to_string())?;
    match kv
        .get(snapshot::KV_KEY)
        .text()
        .await
        .map_err(|e| e.to_string())?
    {
        None => Ok(BanList::default()),
        Some(t) => serde_json::from_str(&t).map_err(|e| e.to_string()),
    }
}

async fn refresh(env: Env) {
    let result = load(&env).await;
    let now = edge::now_ms();
    SNAPSHOT.with(|s| match result {
        Ok(list) => s.borrow_mut().loaded(list, now),
        Err(e) => {
            s.borrow_mut().failed(now);
            edge::log(DOMAIN, "snapshot_failed", json!({ "message": e }));
        }
    });
}

/// The ban lookup for this request. With `ctx` (the guard), a stale copy is
/// refreshed in the background and a cold isolate waits at most the cold
/// deadline. Without it (checks after the guard ran), a stale copy is used as
/// it is and a cold isolate waits for the load.
pub async fn bans(env: &Env, ctx: Option<&Context>) -> Rc<Lookup> {
    let now = edge::now_ms();
    let plan = SNAPSHOT.with(|s| s.borrow().plan(now));
    match (plan, ctx) {
        (Plan::Fresh, _)
        | (Plan::Stale { refresh: false }, _)
        | (Plan::Cold { load: false }, _) => {}
        (Plan::Stale { refresh: true }, Some(ctx)) => {
            SNAPSHOT.with(|s| s.borrow_mut().start());
            ctx.wait_until(refresh(env.clone()));
        }
        (Plan::Stale { refresh: true }, None) => {}
        (Plan::Cold { load: true }, Some(ctx)) => {
            SNAPSHOT.with(|s| s.borrow_mut().start());
            let job = refresh(env.clone()).boxed_local().shared();
            ctx.wait_until(job.clone());
            let deadline =
                worker::Delay::from(std::time::Duration::from_millis(snapshot::COLD_DEADLINE_MS));
            futures::pin_mut!(deadline);
            if let Either::Right(_) = select(job, deadline).await {
                edge::log(DOMAIN, "snapshot_slow", json!({}));
            }
        }
        (Plan::Cold { load: true }, None) => {
            SNAPSHOT.with(|s| s.borrow_mut().start());
            refresh(env.clone()).await;
        }
    }
    SNAPSHOT.with(|s| s.borrow().current())
}

fn cf_string(cf: &JsValue, key: &str) -> String {
    Reflect::get(cf, &JsValue::from_str(key))
        .ok()
        .and_then(|v| v.as_string().or_else(|| v.as_f64().map(|n| n.to_string())))
        .unwrap_or_default()
}

/// The guard's view of a request.
pub fn inbound(req: &Request) -> Inbound {
    let cf = Reflect::get(req.inner(), &JsValue::from_str("cf")).unwrap_or(JsValue::UNDEFINED);
    let has_cf = cf.is_object();
    let opt = |k: &str| {
        let v = cf_string(&cf, k);
        (!v.is_empty()).then_some(v)
    };
    Inbound {
        method: req.method().to_string(),
        url: req.inner().url(),
        ip: edge::client_ip(req),
        headers: req.headers().entries().collect(),
        tls: if has_cf {
            Tls {
                version: cf_string(&cf, "tlsVersion"),
                cipher: cf_string(&cf, "tlsCipher"),
                client_ciphers_sha1: cf_string(&cf, "tlsClientCiphersSha1"),
                client_extensions_sha1: cf_string(&cf, "tlsClientExtensionsSha1"),
                client_hello_length: cf_string(&cf, "tlsClientHelloLength"),
                http_protocol: cf_string(&cf, "httpProtocol"),
            }
        } else {
            Tls::default()
        },
        network: if has_cf {
            Network {
                asn: opt("asn").and_then(|a| a.parse().ok()),
                as_organization: opt("asOrganization"),
                country: opt("country"),
                city: opt("city"),
                colo: opt("colo"),
            }
        } else {
            Network::default()
        },
    }
}

fn new_event_id() -> String {
    let r: [u8; 12] = edge::random().unwrap_or([0; 12]);
    format!("sev_{}", hex::encode(r))
}

fn run(
    f: impl FnOnce(&mut State, &mut Ctx) -> Verdict,
    surface: Surface,
    bans: &Lookup,
) -> Verdict {
    let mut id = new_event_id;
    let mut ctx = Ctx {
        surface,
        bans,
        now: edge::now_ms(),
        new_id: &mut id,
    };
    STATE.with(|s| f(&mut s.borrow_mut(), &mut ctx))
}

/// Send events to the security Worker. Best effort: evidence may be lost,
/// traffic never is.
pub async fn report(env: Env, events: Vec<SecurityEvent>) {
    if events.is_empty() {
        return;
    }
    let body = match serde_json::to_value(&events) {
        Ok(b) => b,
        Err(_) => return,
    };
    let sent = edge::call(
        &env,
        edge::InternalCall {
            binding: "SECURITY",
            method: Method::Post,
            path: EVENTS_PATH.into(),
            body: Some(json!({ "events": body })),
            headers: vec![],
        },
    )
    .await;
    let failed = match sent {
        Ok(r) if r.ok() => None,
        Ok(r) => Some(format!("status {}", r.status)),
        Err(e) => Some(e.message),
    };
    if let Some(m) = failed {
        edge::log(DOMAIN, "report_failed", json!({ "message": m }));
    }
}

/// The refusal as an error in the FR-GW-5 shape, or `None` to pass.
pub fn error_for(action: Action) -> Option<ApiError> {
    match action {
        Action::Pass => None,
        Action::Refuse404 => Some(ApiError::of(&codes::ROUTE_NOT_FOUND)),
        Action::Refuse403 => Some(ApiError::of(&errors::REFUSED)),
        Action::Banned403 => Some(ApiError::of(&errors::BANNED)),
        Action::Limit429 { retry_after_s } => {
            Some(ApiError::of(&errors::TOO_MANY_REQUESTS).with("retry_after_s", retry_after_s))
        }
    }
}

fn log_refusal(surface: Surface, action: Action, v: &Verdict) {
    edge::log(
        DOMAIN,
        "refused",
        json!({ "surface": surface.as_str(), "action": format!("{action:?}"),
                "signature": v.event.as_ref().map(|e| e.signature_id.as_str()) }),
    );
}

/// Run the guard for one request: the refusal response, or `None` to go on.
/// Call it first in the Worker's `fetch`. Never fails: a Worker without the
/// bindings, a snapshot that does not load and a report that does not arrive
/// all fail open.
pub async fn guard(req: &Request, env: &Env, ctx: &Context, surface: Surface) -> Option<Response> {
    let bans = bans(env, Some(ctx)).await;
    let inbound = inbound(req);
    let verdict = run(|s, c| guard::decide(&inbound, s, c), surface, &bans);
    let err = error_for(verdict.action)?;
    log_refusal(surface, verdict.action, &verdict);
    if let Some(e) = verdict.event {
        ctx.wait_until(report(env.clone(), vec![e]));
    }
    let rid = edge::request_id(req);
    edge::error(&err, DOMAIN, &rid).ok()
}

/// One hit of `rule` (the key-miss limit) for the request's address. Called
/// when the key cache missed, before identity is asked. The first refusal in a
/// window is reported inline: it happens once per address and window.
pub async fn limit(
    req: &Request,
    env: &Env,
    surface: Surface,
    rule: &Rule,
) -> Result<(), ApiError> {
    let bans = SNAPSHOT.with(|s| s.borrow().current());
    let inbound = inbound(req);
    let verdict = run(|s, c| guard::hit(&inbound, rule, s, c), surface, &bans);
    let Some(err) = error_for(verdict.action) else {
        return Ok(());
    };
    log_refusal(surface, verdict.action, &verdict);
    if let Some(e) = verdict.event {
        report(env.clone(), vec![e]).await;
    }
    Err(err)
}

/// [`limit`] with the key-miss rule.
pub async fn key_miss(req: &Request, env: &Env, surface: Surface) -> Result<(), ApiError> {
    limit(req, env, surface, &KEY_MISS).await
}

/// `security.banned` when the account is banned.
pub async fn refuse_account(env: &Env, account_id: &str) -> Result<(), ApiError> {
    if bans(env, None).await.has_account(account_id) {
        edge::log(
            DOMAIN,
            "refused",
            json!({ "action": "account", "account_id": account_id }),
        );
        return Err(ApiError::of(&errors::BANNED));
    }
    Ok(())
}

/// `security.banned` when the email, its domain or a parent domain is banned.
pub async fn refuse_email(env: &Env, email: &str) -> Result<(), ApiError> {
    if bans(env, None).await.has_email(email) {
        edge::log(DOMAIN, "refused", json!({ "action": "email" }));
        return Err(ApiError::of(&errors::BANNED));
    }
    Ok(())
}
