//! Sign-in with Google, Apple and X. Pure: building authorize URLs, checking
//! ID tokens (RS256 against the provider's JWKS) and signing Apple's client
//! secret. Network, storage, randomness and time live in the auth Worker.
//!
//! A provider only vouches for an email. Everything after that is the same as
//! the magic link: the Worker issues a one-time token and the web app calls
//! `POST /v1/auth/verify`.

use crate::normalize_email;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use p256::ecdsa::{Signature as EcSignature, SigningKey, signature::Signer};
use p256::pkcs8::DecodePrivateKey;
use rsa::pkcs1v15::{Signature as RsaSignature, VerifyingKey};
use rsa::signature::Verifier;
use rsa::{BigUint, RsaPublicKey};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fmt;

/// State, verifier and nonce live 10 minutes and work once.
pub const STATE_TTL_MS: i64 = 10 * 60 * 1000;
/// How long a fetched JWKS is reused.
pub const JWKS_TTL_S: u64 = 3600;
/// Apple client secrets are valid for 5 minutes (Apple allows up to 6 months).
pub const APPLE_SECRET_TTL_S: i64 = 300;

pub const GOOGLE_JWKS_URL: &str = "https://www.googleapis.com/oauth2/v3/certs";
pub const APPLE_JWKS_URL: &str = "https://appleid.apple.com/auth/keys";
pub const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
pub const APPLE_TOKEN_URL: &str = "https://appleid.apple.com/auth/token";
pub const X_TOKEN_URL: &str = "https://api.x.com/2/oauth2/token";
pub const X_ME_URL: &str = "https://api.x.com/2/users/me?user.fields=confirmed_email";
const APPLE_ISS: &str = "https://appleid.apple.com";

/// A sign-in failure. The message is short and safe to show to the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SocialError(pub &'static str);

impl fmt::Display for SocialError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for SocialError {}

fn fail<T>(msg: &'static str) -> Result<T, SocialError> {
    Err(SocialError(msg))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Google,
    Apple,
    X,
}

impl Provider {
    pub const ALL: [Provider; 3] = [Provider::Google, Provider::Apple, Provider::X];

    pub fn parse(s: &str) -> Option<Provider> {
        match s {
            "google" => Some(Provider::Google),
            "apple" => Some(Provider::Apple),
            "x" => Some(Provider::X),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Provider::Google => "google",
            Provider::Apple => "apple",
            Provider::X => "x",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Provider::Google => "Google",
            Provider::Apple => "Apple",
            Provider::X => "X",
        }
    }

    /// Google and Apple return an ID token that carries the nonce.
    pub fn uses_nonce(self) -> bool {
        !matches!(self, Provider::X)
    }

    /// Apple's token endpoint does not document PKCE, so it gets state and
    /// nonce only. Google and X get PKCE S256.
    pub fn uses_pkce(self) -> bool {
        !matches!(self, Provider::Apple)
    }

    /// Names of the Worker secrets that must all be set.
    pub fn secrets(self) -> &'static [&'static str] {
        match self {
            Provider::Google => &["GOOGLE_CLIENT_ID", "GOOGLE_CLIENT_SECRET"],
            Provider::Apple => &[
                "APPLE_CLIENT_ID",
                "APPLE_TEAM_ID",
                "APPLE_KEY_ID",
                "APPLE_PRIVATE_KEY",
            ],
            Provider::X => &["X_CLIENT_ID", "X_CLIENT_SECRET"],
        }
    }

    fn authorize_base(self) -> &'static str {
        match self {
            Provider::Google => "https://accounts.google.com/o/oauth2/v2/auth",
            Provider::Apple => "https://appleid.apple.com/auth/authorize",
            Provider::X => "https://x.com/i/oauth2/authorize",
        }
    }

    fn scope(self) -> &'static str {
        match self {
            Provider::Google => "openid email",
            Provider::Apple => "name email",
            Provider::X => "users.read tweet.read users.email",
        }
    }
}

/// `{issuer}/v1/auth/social/{provider}/callback`, the URI to register with
/// each provider.
pub fn redirect_uri(issuer: &str, p: Provider) -> String {
    format!(
        "{}/v1/auth/social/{}/callback",
        issuer.trim_end_matches('/'),
        p.as_str()
    )
}

/// Percent-encoding for query values (RFC 3986 unreserved stay as they are).
pub fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// PKCE S256 challenge for a verifier.
pub fn pkce_challenge(verifier: &str) -> String {
    B64.encode(Sha256::digest(verifier.as_bytes()))
}

pub struct AuthorizeParams<'a> {
    pub client_id: &'a str,
    pub redirect_uri: &'a str,
    pub state: &'a str,
    pub nonce: &'a str,
    pub code_challenge: &'a str,
}

/// The provider's authorize URL.
pub fn authorize_url(p: Provider, a: &AuthorizeParams<'_>) -> String {
    let mut q: Vec<(&str, &str)> = vec![
        ("response_type", "code"),
        ("client_id", a.client_id),
        ("redirect_uri", a.redirect_uri),
        ("scope", p.scope()),
        ("state", a.state),
    ];
    if p.uses_nonce() {
        q.push(("nonce", a.nonce));
    }
    if p.uses_pkce() {
        q.push(("code_challenge", a.code_challenge));
        q.push(("code_challenge_method", "S256"));
    }
    match p {
        Provider::Google => q.push(("prompt", "select_account")),
        Provider::Apple => q.push(("response_mode", "form_post")),
        Provider::X => {}
    }
    let query: Vec<String> = q
        .iter()
        .map(|(k, v)| format!("{k}={}", urlencode(v)))
        .collect();
    format!("{}?{}", p.authorize_base(), query.join("&"))
}

/// Form body for the token endpoint (`application/x-www-form-urlencoded`).
/// `client_secret` is `None` for X, which authenticates with Basic auth.
pub fn token_form(
    code: &str,
    client_id: &str,
    client_secret: Option<&str>,
    redirect_uri: &str,
    verifier: Option<&str>,
) -> String {
    let mut f = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("client_id", client_id),
        ("redirect_uri", redirect_uri),
    ];
    if let Some(s) = client_secret {
        f.push(("client_secret", s));
    }
    if let Some(v) = verifier {
        f.push(("code_verifier", v));
    }
    f.iter()
        .map(|(k, v)| format!("{k}={}", urlencode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// `Authorization` header value for X's confidential client.
pub fn basic_auth(id: &str, secret: &str) -> String {
    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(format!("{id}:{secret}"))
    )
}

/// Decode `application/x-www-form-urlencoded` (Apple's `form_post` callback).
pub fn parse_form(body: &str) -> Vec<(String, String)> {
    body.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (url_decode(k), url_decode(v))
        })
        .collect()
}

fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() && hex_pair(&b[i + 1..i + 3]).is_some() => {
                out.push(hex_pair(&b[i + 1..i + 3]).unwrap_or(b'%'));
                i += 2;
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_pair(h: &[u8]) -> Option<u8> {
    let s = std::str::from_utf8(h).ok()?;
    u8::from_str_radix(s, 16).ok()
}

/// One RSA key from a JWKS.
#[derive(Debug, Clone, Deserialize)]
pub struct Jwk {
    pub kid: String,
    #[serde(default)]
    pub kty: String,
    pub n: String,
    pub e: String,
}

/// The RS256 keys of a JWKS document. Other key types are skipped.
pub fn parse_jwks(body: &str) -> Result<Vec<Jwk>, SocialError> {
    #[derive(Deserialize)]
    struct Doc {
        keys: Vec<Value>,
    }
    let doc: Doc =
        serde_json::from_str(body).map_err(|_| SocialError("Sign-in keys unreadable"))?;
    Ok(doc
        .keys
        .into_iter()
        .filter_map(|k| serde_json::from_value::<Jwk>(k).ok())
        .filter(|k| k.kty == "RSA")
        .collect())
}

/// A JWT split into its parts. The signature is not checked yet.
pub struct Jwt<'a> {
    pub header: Value,
    pub claims: Value,
    signing_input: &'a str,
    signature: Vec<u8>,
}

pub fn parse_jwt(token: &str) -> Result<Jwt<'_>, SocialError> {
    let bad = SocialError("Sign-in token malformed");
    let mut it = token.split('.');
    let (h, p, s) = match (it.next(), it.next(), it.next(), it.next()) {
        (Some(h), Some(p), Some(s), None) => (h, p, s),
        _ => return Err(bad),
    };
    let dec = |part: &str| B64.decode(part).map_err(|_| bad.clone());
    let header = serde_json::from_slice(&dec(h)?).map_err(|_| bad.clone())?;
    let claims = serde_json::from_slice(&dec(p)?).map_err(|_| bad.clone())?;
    let signing_input = &token[..h.len() + 1 + p.len()];
    Ok(Jwt {
        header,
        claims,
        signing_input,
        signature: dec(s)?,
    })
}

/// Check the RS256 signature with the key named by the header's `kid`.
pub fn verify_rs256(jwt: &Jwt<'_>, keys: &[Jwk]) -> Result<(), SocialError> {
    if jwt.header.get("alg").and_then(Value::as_str) != Some("RS256") {
        return fail("Sign-in token uses an unsupported algorithm");
    }
    let kid = jwt.header.get("kid").and_then(Value::as_str).unwrap_or("");
    let key = keys
        .iter()
        .find(|k| k.kid == kid)
        .ok_or(SocialError("Sign-in key not found"))?;
    let bad = SocialError("Sign-in key unreadable");
    let n = B64.decode(&key.n).map_err(|_| bad.clone())?;
    let e = B64.decode(&key.e).map_err(|_| bad.clone())?;
    let public = RsaPublicKey::new(BigUint::from_bytes_be(&n), BigUint::from_bytes_be(&e))
        .map_err(|_| bad.clone())?;
    let sig = RsaSignature::try_from(jwt.signature.as_slice())
        .map_err(|_| SocialError("Sign-in signature is not valid"))?;
    VerifyingKey::<Sha256>::new(public)
        .verify(jwt.signing_input.as_bytes(), &sig)
        .map_err(|_| SocialError("Sign-in signature is not valid"))
}

/// Whether a JWKS needs a refetch: the token names a key we do not have.
pub fn jwk_missing(jwt: &Jwt<'_>, keys: &[Jwk]) -> bool {
    let kid = jwt.header.get("kid").and_then(Value::as_str).unwrap_or("");
    !keys.iter().any(|k| k.kid == kid)
}

/// Who the provider says the person is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub subject: String,
    /// Normalized, verified.
    pub email: String,
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s == "true",
        _ => false,
    }
}

fn aud_matches(aud: Option<&Value>, client_id: &str) -> bool {
    match aud {
        Some(Value::String(s)) => s == client_id,
        Some(Value::Array(a)) => a.iter().any(|v| v.as_str() == Some(client_id)),
        _ => false,
    }
}

/// Check the claims of a Google or Apple ID token: issuer, audience, expiry,
/// nonce and a verified email.
pub fn validate_claims(
    p: Provider,
    claims: &Value,
    client_id: &str,
    nonce: &str,
    now_s: i64,
) -> Result<Identity, SocialError> {
    let iss = claims.get("iss").and_then(Value::as_str).unwrap_or("");
    let iss_ok = match p {
        Provider::Google => iss == "https://accounts.google.com" || iss == "accounts.google.com",
        Provider::Apple => iss == APPLE_ISS,
        Provider::X => false,
    };
    if !iss_ok {
        return fail("Sign-in token is from the wrong issuer");
    }
    if !aud_matches(claims.get("aud"), client_id) {
        return fail("Sign-in token is for another app");
    }
    match claims.get("exp").and_then(Value::as_i64) {
        Some(exp) if exp > now_s => {}
        _ => return fail("Sign-in token expired"),
    }
    if nonce.is_empty() || claims.get("nonce").and_then(Value::as_str) != Some(nonce) {
        return fail("Sign-in token does not match this request");
    }
    let subject = claims.get("sub").and_then(Value::as_str).unwrap_or("");
    if subject.is_empty() {
        return fail("Sign-in token has no subject");
    }
    let email = claims.get("email").and_then(Value::as_str).unwrap_or("");
    if email.is_empty() {
        return fail("The provider did not share an email address");
    }
    // The provider must say the email is verified. A missing flag is not a yes:
    // an account is joined to an existing one by email, so this is the check
    // that keeps a stranger from taking over an address.
    if !truthy(claims.get("email_verified")) {
        return fail("The email address is not verified with the provider");
    }
    let email =
        normalize_email(email).map_err(|_| SocialError("The email address is not valid"))?;
    Ok(Identity {
        subject: subject.to_string(),
        email,
    })
}

/// Full check of a Google or Apple ID token against already fetched keys.
pub fn verify_id_token(
    p: Provider,
    token: &str,
    keys: &[Jwk],
    client_id: &str,
    nonce: &str,
    now_s: i64,
) -> Result<Identity, SocialError> {
    let jwt = parse_jwt(token)?;
    verify_rs256(&jwt, keys)?;
    validate_claims(p, &jwt.claims, client_id, nonce, now_s)
}

/// The identity from X's `GET /2/users/me?user.fields=confirmed_email`.
pub fn x_identity(body: &str) -> Result<Identity, SocialError> {
    let v: Value = serde_json::from_str(body).map_err(|_| SocialError("X answered unreadably"))?;
    let data = v.get("data").unwrap_or(&Value::Null);
    let subject = data.get("id").and_then(Value::as_str).unwrap_or("");
    if subject.is_empty() {
        return fail("X did not return an account");
    }
    let email = data
        .get("confirmed_email")
        .and_then(Value::as_str)
        .unwrap_or("");
    if email.is_empty() {
        return fail("Your X account has no confirmed email address");
    }
    let email =
        normalize_email(email).map_err(|_| SocialError("The email address is not valid"))?;
    Ok(Identity {
        subject: subject.to_string(),
        email,
    })
}

/// Apple's client secret: an ES256 JWT signed with the team's p8 key.
pub fn apple_client_secret(
    team_id: &str,
    key_id: &str,
    client_id: &str,
    private_key_pem: &str,
    now_s: i64,
) -> Result<String, SocialError> {
    let pem = private_key_pem.replace("\\n", "\n");
    let key = SigningKey::from_pkcs8_pem(pem.trim())
        .map_err(|_| SocialError("Apple sign-in is not configured correctly"))?;
    let header = json!({ "alg": "ES256", "kid": key_id, "typ": "JWT" });
    let claims = json!({
        "iss": team_id, "iat": now_s, "exp": now_s + APPLE_SECRET_TTL_S,
        "aud": APPLE_ISS, "sub": client_id,
    });
    let input = format!(
        "{}.{}",
        B64.encode(header.to_string()),
        B64.encode(claims.to_string())
    );
    let sig: EcSignature = key.sign(input.as_bytes());
    Ok(format!("{input}.{}", B64.encode(sig.to_bytes())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::VerifyingKey as EcVerifyingKey;
    use p256::pkcs8::{EncodePrivateKey, LineEnding};

    // A throwaway 2048-bit test key signed the token below (no private key is
    // kept). kid k1, aud cid, nonce n0nce, email A@Mail.Localhost, exp year 2100.
    const TEST_N: &str = "kQ7XmVj1Cs9JCoZrmqwlmxhvWynVrZ9b_73CJTPq8CWeY1VpZHlyeLOMuwepQ4gl-m1wMGpwpCBRLSyd9DV61Dboer0KECoa5yDgusA5oWlCuhXf9w54MaOj_c4CugikcOCm0VAuqF26iGmS-3RPWScyRZo37xKMvUJfvP0IhrwjEKXy8cNbM6my7kn2ys1ZMOzBnV7WoZlpeMh8jxEDQUTdyHF9al2B7D84j69TkrETWomy2Yu_OCeMgncgQxh06vCMa0rKSn-uzgPNfiYmusrb__pIwoJAPd2GqC4GQUdsmNulhCJKahvD1OKshOE5shbSfcrzueJSWZSULGKVsw";
    const TEST_JWT: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIiwidHlwIjoiSldUIn0.eyJpc3MiOiJodHRwczovL2FjY291bnRzLmdvb2dsZS5jb20iLCJhdWQiOiJjaWQiLCJzdWIiOiIxMjMiLCJleHAiOjQxMDI0NDQ4MDAsIm5vbmNlIjoibjBuY2UiLCJlbWFpbCI6IkFATWFpbC5Mb2NhbGhvc3QiLCJlbWFpbF92ZXJpZmllZCI6dHJ1ZX0.IjxNS8fS14aNnLH0VRn3uKdac3hkovLTjjop4imJ23L7vMk8xvBHf7SZa7thNk1QuVKyBuc5BX6N3_iW3srgW-AQc3nCseD0gGozd2I9bx6z9lYWr5nqSGAuZryRRW83derXV61bfR7zpNS0_sDV0nrh_eskp27beqh_11GMYGIjbUjPjv1SIj9R4xBSq0MJbZKu7pzsloLB5wuQvTN4JvQfalrz-0Zj6LkSFwfuEUrktA886kCsCwaKM7kl5IiiNfsdgXGZ5Mvrqnrgp2qKzeDbhoBjNp3pDzbrXOMI3rm2zLLAZw6CqWLQxHtOKYZ7WPBns5VGrfcynOP8xzgE9g";
    const NOW: i64 = 1_800_000_000;

    fn keys() -> Vec<Jwk> {
        vec![Jwk {
            kid: "k1".into(),
            kty: "RSA".into(),
            n: TEST_N.into(),
            e: "AQAB".into(),
        }]
    }

    fn claims() -> Value {
        json!({
            "iss": "https://accounts.google.com", "aud": "cid", "sub": "123",
            "exp": NOW + 60, "nonce": "n0nce", "email": "A@Mail.Localhost", "email_verified": true,
        })
    }

    fn check(c: &Value) -> Result<Identity, SocialError> {
        validate_claims(Provider::Google, c, "cid", "n0nce", NOW)
    }

    #[test]
    fn authorize_urls() {
        let a = AuthorizeParams {
            client_id: "cid",
            redirect_uri: "https://auth.localhost/v1/auth/social/google/callback",
            state: "st",
            nonce: "no",
            code_challenge: "ch",
        };
        let g = authorize_url(Provider::Google, &a);
        assert!(g.starts_with(
            "https://accounts.google.com/o/oauth2/v2/auth?response_type=code&client_id=cid"
        ));
        assert!(g.contains(
            "redirect_uri=https%3A%2F%2Fauth.localhost%2Fv1%2Fauth%2Fsocial%2Fgoogle%2Fcallback"
        ));
        assert!(g.contains("scope=openid%20email"));
        assert!(
            g.contains("nonce=no") && g.contains("code_challenge=ch&code_challenge_method=S256")
        );
        let ap = authorize_url(Provider::Apple, &a);
        assert!(ap.contains("response_mode=form_post") && ap.contains("scope=name%20email"));
        assert!(!ap.contains("code_challenge"));
        let x = authorize_url(Provider::X, &a);
        assert!(x.starts_with("https://x.com/i/oauth2/authorize?"));
        assert!(x.contains("scope=users.read%20tweet.read%20users.email"));
        assert!(!x.contains("nonce="));
    }

    #[test]
    fn redirect_and_pkce() {
        assert_eq!(
            redirect_uri("https://auth.x.com/", Provider::Apple),
            "https://auth.x.com/v1/auth/social/apple/callback"
        );
        // RFC 7636 appendix B.
        assert_eq!(
            pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn forms() {
        assert_eq!(
            token_form("a b", "c", Some("s&"), "https://r", Some("v")),
            "grant_type=authorization_code&code=a%20b&client_id=c&redirect_uri=https%3A%2F%2Fr&client_secret=s%26&code_verifier=v"
        );
        let f = parse_form("code=a%2Bb&state=x+y&user=%7B%22n%22%3A1%7D&empty=");
        assert_eq!(f[0], ("code".into(), "a+b".into()));
        assert_eq!(f[1], ("state".into(), "x y".into()));
        assert_eq!(f[2].1, "{\"n\":1}");
        assert_eq!(url_decode("100%"), "100%");
        assert_eq!(basic_auth("a", "b"), "Basic YTpi");
    }

    #[test]
    fn good_claims() {
        let id = check(&claims()).unwrap();
        assert_eq!(id.subject, "123");
        assert_eq!(id.email, "a@mail.localhost");
        let mut c = claims();
        c["iss"] = "accounts.google.com".into();
        c["aud"] = json!(["other", "cid"]);
        c["email_verified"] = "true".into();
        assert!(check(&c).is_ok());
    }

    #[test]
    fn bad_claims() {
        let cases: [(&str, Value); 6] = [
            ("iss", "https://evil.invalid".into()),
            ("aud", "other".into()),
            ("exp", json!(NOW)),
            ("nonce", "other".into()),
            ("email_verified", false.into()),
            ("email", "".into()),
        ];
        for (k, v) in cases {
            let mut c = claims();
            c[k] = v;
            assert!(check(&c).is_err(), "{k} should fail");
        }
        let mut c = claims();
        c.as_object_mut().unwrap().remove("email_verified");
        assert!(check(&c).is_err());
        assert!(validate_claims(Provider::Google, &claims(), "cid", "", NOW).is_err());
    }

    #[test]
    fn apple_claims() {
        let c = json!({
            "iss": "https://appleid.apple.com", "aud": "com.fnchain.web", "sub": "001.x",
            "exp": NOW + 60, "nonce": "n", "email": "p@privaterelay.appleid.com", "email_verified": "true",
        });
        let id = validate_claims(Provider::Apple, &c, "com.fnchain.web", "n", NOW).unwrap();
        assert_eq!(id.email, "p@privaterelay.appleid.com");
        let mut bad = c.clone();
        bad["iss"] = "https://accounts.google.com".into();
        assert!(validate_claims(Provider::Apple, &bad, "com.fnchain.web", "n", NOW).is_err());
        let mut unflagged = c.clone();
        unflagged.as_object_mut().unwrap().remove("email_verified");
        assert!(validate_claims(Provider::Apple, &unflagged, "com.fnchain.web", "n", NOW).is_err());
        unflagged["email_verified"] = false.into();
        assert!(validate_claims(Provider::Apple, &unflagged, "com.fnchain.web", "n", NOW).is_err());
        let mut no_email = c;
        no_email.as_object_mut().unwrap().remove("email");
        assert!(validate_claims(Provider::Apple, &no_email, "com.fnchain.web", "n", NOW).is_err());
    }

    #[test]
    fn signature() {
        let id = verify_id_token(Provider::Google, TEST_JWT, &keys(), "cid", "n0nce", NOW).unwrap();
        assert_eq!(id.email, "a@mail.localhost");
        // Payload changed, signature kept.
        let mut parts: Vec<&str> = TEST_JWT.split('.').collect();
        let forged = B64.encode(claims().to_string());
        parts[1] = &forged;
        let forged_jwt = parts.join(".");
        assert!(
            verify_id_token(Provider::Google, &forged_jwt, &keys(), "cid", "n0nce", NOW).is_err()
        );
        // Unknown key, wrong algorithm, junk.
        let mut other = keys();
        other[0].kid = "k2".into();
        assert!(verify_id_token(Provider::Google, TEST_JWT, &other, "cid", "n0nce", NOW).is_err());
        assert!(jwk_missing(&parse_jwt(TEST_JWT).unwrap(), &other));
        assert!(verify_id_token(Provider::Google, "a.b", &keys(), "cid", "n0nce", NOW).is_err());
        let none = format!(
            "{}.{}.",
            B64.encode(r#"{"alg":"none","kid":"k1"}"#),
            B64.encode("{}")
        );
        assert!(verify_id_token(Provider::Google, &none, &keys(), "cid", "n0nce", NOW).is_err());
        // Expired.
        assert!(
            verify_id_token(
                Provider::Google,
                TEST_JWT,
                &keys(),
                "cid",
                "n0nce",
                4_200_000_000
            )
            .is_err()
        );
    }

    #[test]
    fn jwks_parse() {
        let body = format!(
            r#"{{"keys":[{{"kid":"k1","kty":"RSA","n":"{TEST_N}","e":"AQAB","alg":"RS256","use":"sig"}},{{"kid":"e","kty":"EC","crv":"P-256"}}]}}"#
        );
        let k = parse_jwks(&body).unwrap();
        assert_eq!(k.len(), 1);
        assert_eq!(k[0].kid, "k1");
        assert!(parse_jwks("nope").is_err());
    }

    #[test]
    fn x_users_me() {
        let ok = x_identity(r#"{"data":{"id":"42","username":"u","confirmed_email":"Me@X.com"}}"#)
            .unwrap();
        assert_eq!((ok.subject.as_str(), ok.email.as_str()), ("42", "me@x.com"));
        assert!(x_identity(r#"{"data":{"id":"42","username":"u"}}"#).is_err());
        assert!(x_identity(r#"{"data":{"confirmed_email":"a@b.com"}}"#).is_err());
        assert!(x_identity("{}").is_err());
    }

    #[test]
    fn apple_secret_shape() {
        let sk = SigningKey::from_slice(&[7u8; 32]).unwrap();
        let pem = sk.to_pkcs8_pem(LineEnding::LF).unwrap();
        let escaped = pem.replace('\n', "\\n");
        let jwt = apple_client_secret("TEAM123456", "KEY1234567", "com.fnchain.web", &escaped, NOW)
            .unwrap();
        let parts: Vec<&str> = jwt.split('.').collect();
        assert_eq!(parts.len(), 3);
        let h: Value = serde_json::from_slice(&B64.decode(parts[0]).unwrap()).unwrap();
        let c: Value = serde_json::from_slice(&B64.decode(parts[1]).unwrap()).unwrap();
        assert_eq!(
            h,
            json!({ "alg": "ES256", "kid": "KEY1234567", "typ": "JWT" })
        );
        assert_eq!(c["iss"], "TEAM123456");
        assert_eq!(c["sub"], "com.fnchain.web");
        assert_eq!(c["aud"], "https://appleid.apple.com");
        assert_eq!(c["exp"], NOW + APPLE_SECRET_TTL_S);
        let raw = B64.decode(parts[2]).unwrap();
        assert_eq!(raw.len(), 64);
        let sig = EcSignature::from_slice(&raw).unwrap();
        let vk = EcVerifyingKey::from(&sk);
        assert!(
            vk.verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &sig)
                .is_ok()
        );
        assert!(apple_client_secret("T", "K", "c", "not a key", NOW).is_err());
    }
}
