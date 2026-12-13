//! `GET /v1/search?q=&chain=&kind=&offset=&limit=`: the full-text search over
//! every live API and local tool (ADR-012 §4), the same code as MCP
//! `list_resources`. Free, no key, no raw event; the guard's search burst
//! rule bounds one address (ADR-033).

use fnchain_agents_core::search::{Index, MAX_LIMIT, Query, vocab};
use fnchain_shared_core::ApiError;
use serde_json::Value;
use worker::Request;

fn number(v: &str, name: &str) -> Result<usize, ApiError> {
    v.trim().parse().map_err(|_| {
        ApiError::invalid(name, format!("`{name}` must be a whole number, 0 or more."))
    })
}

/// The answer body, or the input error.
pub fn answer(req: &Request) -> Result<Value, ApiError> {
    let url = req
        .url()
        .map_err(|_| ApiError::invalid("url", "The URL could not be read."))?;
    let (mut q, mut chain, mut kind) = (String::new(), None, None);
    let (mut offset, mut limit) = (0, 0);
    for (k, v) in url.query_pairs() {
        match k.as_ref() {
            "q" | "query" => q = v.into_owned(),
            "chain" if !v.trim().is_empty() => {
                chain = Some(vocab::chain_id(&v).ok_or_else(|| {
                    ApiError::invalid(
                        "chain",
                        "`chain` is one of evm, solana, ton, sui, bitcoin or multi (names such as ethereum or btc work too).",
                    )
                })?)
            }
            "kind" if !v.trim().is_empty() => match v.as_ref() {
                "api" => kind = Some("api"),
                "local" => kind = Some("local"),
                _ => return Err(ApiError::invalid("kind", "`kind` is api or local.")),
            },
            "offset" => offset = number(&v, "offset")?,
            "limit" => limit = number(&v, "limit")?.min(MAX_LIMIT),
            _ => {}
        }
    }
    let found = Index::get().search(&Query {
        text: &q,
        chain,
        kind,
        offset,
        limit,
    });
    Ok(found.to_json(&q, chain))
}
