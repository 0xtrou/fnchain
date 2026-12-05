//! `gbx-evm-chain`: the EVM engine behind the gateway (ADR-027, internal-contracts §4).

use worker::{Context, Env, Request, Response, event};

#[event(fetch)]
async fn fetch(req: Request, env: Env, _: Context) -> worker::Result<Response> {
    gbx_shared_edge::serve::serve(&gbx_evm_core::engine(), req, env).await
}
