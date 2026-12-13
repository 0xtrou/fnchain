//! `fnchain-solana-chain`: the Solana engine behind the gateway (ADR-027, internal-contracts §4).

use worker::{Context, Env, Request, Response, event};

#[event(fetch)]
async fn fetch(req: Request, env: Env, _: Context) -> worker::Result<Response> {
    fnchain_shared_edge::serve::serve(&fnchain_solana_core::engine(), req, env).await
}
