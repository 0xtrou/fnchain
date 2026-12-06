//! HTML to PDF through Cloudflare Browser Run (the PDF quick action over REST).
//!
//! Needs two secrets on the Worker: `CLOUDFLARE_ACCOUNT_ID` and
//! `BROWSER_RUN_TOKEN` ( a Cloudflare API token with the `Browser Run - Edit`
//! permission). The call is one POST, so it costs one Browser Run request.

use crate::secret;
use futures::future::LocalBoxFuture;
use serde_json::json;
use snapfzz_shared_core::ApiError;
use snapfzz_shared_engine::Pdf;
use worker::{Env, Fetch, Headers, Method, RequestInit, Url};

/// Largest PDF the Worker accepts back, in bytes.
pub const MAX_PDF: usize = 8 * 1024 * 1024;

pub struct EdgePdf {
    env: Env,
}

impl EdgePdf {
    pub fn new(env: Env) -> Self {
        EdgePdf { env }
    }
}

impl Pdf for EdgePdf {
    fn render(&self, html: String) -> LocalBoxFuture<'static, Result<Vec<u8>, ApiError>> {
        let env = self.env.clone();
        Box::pin(async move {
            let account = secret(&env, "CLOUDFLARE_ACCOUNT_ID")?;
            let token = secret(&env, "BROWSER_RUN_TOKEN")?;
            let body = json!({
                "html": html,
                "pdfOptions": { "format": "a4", "printBackground": true, "preferCSSPageSize": true, "timeout": 30000 },
                "gotoOptions": { "waitUntil": "load", "timeout": 30000 },
            })
            .to_string();
            let h = Headers::new();
            h.set("Authorization", &format!("Bearer {token}"))
                .and_then(|_| h.set("Content-Type", "application/json"))
                .map_err(|e| ApiError::internal(e.to_string()))?;
            let mut init = RequestInit::new();
            init.with_method(Method::Post)
                .with_headers(h)
                .with_body(Some(body.into()));
            let url =
                format!("https://api.cloudflare.com/client/v4/accounts/{account}/browser-run/pdf");
            let u = Url::parse(&url).map_err(|e| ApiError::internal(e.to_string()))?;
            let req = worker::Request::new_with_init(u.as_str(), &init)
                .map_err(|e| ApiError::internal(e.to_string()))?;
            let mut res = Fetch::Request(req)
                .send()
                .await
                .map_err(|e| ApiError::upstream(e.to_string()))?;
            let status = res.status_code();
            if status != 200 {
                return Err(ApiError::upstream(format!("browser answered {status}")));
            }
            let bytes = res
                .bytes()
                .await
                .map_err(|e| ApiError::upstream(e.to_string()))?;
            if bytes.len() > MAX_PDF || !bytes.starts_with(b"%PDF") {
                return Err(ApiError::upstream("browser sent an unexpected PDF"));
            }
            Ok(bytes)
        })
    }
}
