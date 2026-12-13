//! Sign-in email through an HTTP email API with the Resend request shape
//! (`POST {EMAIL_API_URL}` with `{ from, to, subject, text }`). Production uses
//! Resend (DEC-033).

use fnchain_shared_core::ApiError;
use fnchain_shared_edge as edge;
use serde_json::json;
use worker::{Env, Method};

pub async fn send_sign_in(env: &Env, to: &str, link: &str) -> Result<(), ApiError> {
    let url =
        edge::var(env, "EMAIL_API_URL").unwrap_or_else(|| "https://api.resend.com/emails".into());
    let key = edge::secret(env, "EMAIL_API_KEY")?;
    // The sender is the operator's own address (deploy config, ADR-054); there is no default.
    let from = edge::var(env, "EMAIL_FROM")
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| ApiError::internal("EMAIL_FROM is not set"))?;
    let body = json!({
        "from": from,
        "to": [to],
        "subject": "Sign in to Fnchain",
        "text": format!("Open this link to sign in. It works once and expires in 15 minutes.\n\n{link}\n\nIf you did not ask for it, ignore this email."),
    });
    let (status, _) = edge::https(
        Method::Post,
        &url,
        &[
            ("Authorization", format!("Bearer {key}")),
            ("Content-Type", "application/json".into()),
        ],
        Some(body.to_string()),
    )
    .await?;
    if !(200..300).contains(&status) {
        return Err(ApiError::upstream(format!(
            "email provider answered {status}"
        )));
    }
    Ok(())
}
