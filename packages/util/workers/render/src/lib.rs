//! `snapfzz-util-render`: the util engine behind the gateway (ADR-027, internal-contracts §4).
//! Document APIs get a browser: Browser Run turns their HTML into a PDF.

use snapfzz_shared_edge::browser::EdgePdf;
use std::rc::Rc;
use worker::{Context, Env, Request, Response, event};

#[event(fetch)]
async fn fetch(req: Request, env: Env, _: Context) -> worker::Result<Response> {
    snapfzz_shared_edge::serve::serve_with(&snapfzz_util_core::engine(), req, env, |ctx, env| {
        ctx.with_pdf(Rc::new(EdgePdf::new(env.clone())))
    })
    .await
}
