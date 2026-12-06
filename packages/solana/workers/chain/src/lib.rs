//! `snapfzz-solana-chain`: the Solana engine behind the gateway (ADR-027, internal-contracts §4).

use worker::{Context, Env, Request, Response, event};

#[event(fetch)]
async fn fetch(req: Request, env: Env, _: Context) -> worker::Result<Response> {
    snapfzz_shared_edge::serve::serve(&snapfzz_solana_core::engine(), req, env).await
}
