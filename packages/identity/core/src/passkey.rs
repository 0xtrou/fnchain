//! WebAuthn checks for passkey sign-in (pure). Registration accepts any
//! attestation format and ignores its statement (we use `none`); keys are
//! ES256 (COSE alg -7, P-256). Assertions are checked as in WebAuthn level 2
//! section 7.2, except the user-verification flag, which we do not require.

use crate::cbor::{self, Value};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};

/// Challenges live 5 minutes and work once.
pub const CHALLENGE_TTL_MS: i64 = 5 * 60 * 1000;
/// Browser prompt timeout we ask for.
pub const TIMEOUT_MS: i64 = 60_000;
/// COSE algorithm id for ES256.
pub const ALG_ES256: i64 = -7;

const FLAG_UP: u8 = 0x01;
const FLAG_UV: u8 = 0x04;
const FLAG_AT: u8 = 0x40;

/// Why a check failed. Workers map these to one registered error code each
/// for sign-in (so clients learn nothing about which check failed) and to a
/// readable message for registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    BadClientData,
    WrongType,
    WrongChallenge,
    WrongOrigin,
    BadAuthData,
    BadRpIdHash,
    UserNotPresent,
    UserNotVerified,
    BadPublicKey,
    UnsupportedAlg,
    BadSignature,
    CounterReplay,
}

impl Reason {
    pub fn message(self) -> &'static str {
        match self {
            Reason::BadClientData => "The client data is not valid.",
            Reason::WrongType => "The client data has the wrong type.",
            Reason::WrongChallenge => "The challenge does not match.",
            Reason::WrongOrigin => "The request came from another origin.",
            Reason::BadAuthData => "The authenticator data is not valid.",
            Reason::BadRpIdHash => "The authenticator data is for another site.",
            Reason::UserNotPresent => "The authenticator did not confirm user presence.",
            Reason::UserNotVerified => {
                "The authenticator did not verify the user (PIN, fingerprint or face)."
            }
            Reason::BadPublicKey => "The public key is not valid.",
            Reason::UnsupportedAlg => "Only ES256 (P-256) passkeys are supported.",
            Reason::BadSignature => "The signature is not valid.",
            Reason::CounterReplay => "The signature counter did not increase.",
        }
    }
}

/// The relying party: `id` is the host, `origin` the exact origin.
#[derive(Debug, Clone, Copy)]
pub struct Rp<'a> {
    pub id: &'a str,
    pub origin: &'a str,
}

/// `https://platform.snapfzz.com` -> `platform.snapfzz.com`;
/// `http://localhost:3000` -> `localhost`.
pub fn rp_id_from_origin(origin: &str) -> Option<String> {
    let rest = origin.split_once("://")?.1;
    let host = rest.split('/').next()?;
    let host = if host.starts_with('[') {
        host.split_once(']')?.0.trim_start_matches('[')
    } else {
        host.split(':').next()?
    };
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

#[derive(Debug, Deserialize)]
pub struct ClientData {
    #[serde(rename = "type")]
    pub kind: String,
    pub challenge: String,
    pub origin: String,
    #[serde(rename = "crossOrigin", default)]
    pub cross_origin: Option<bool>,
}

pub fn parse_client_data(json: &[u8]) -> Result<ClientData, Reason> {
    serde_json::from_slice(json).map_err(|_| Reason::BadClientData)
}

fn check_client_data(json: &[u8], kind: &str, challenge: &str, rp: &Rp<'_>) -> Result<(), Reason> {
    let cd = parse_client_data(json)?;
    if cd.kind != kind {
        return Err(Reason::WrongType);
    }
    if cd.challenge != challenge {
        return Err(Reason::WrongChallenge);
    }
    if cd.origin != rp.origin || cd.cross_origin == Some(true) {
        return Err(Reason::WrongOrigin);
    }
    Ok(())
}

/// A parsed authenticator data header: flags and counter, plus what follows.
struct AuthData<'a> {
    flags: u8,
    counter: u32,
    rest: &'a [u8],
}

fn parse_auth_data<'a>(data: &'a [u8], rp: &Rp<'_>) -> Result<AuthData<'a>, Reason> {
    if data.len() < 37 {
        return Err(Reason::BadAuthData);
    }
    if data[..32] != Sha256::digest(rp.id.as_bytes())[..] {
        return Err(Reason::BadRpIdHash);
    }
    let flags = data[32];
    if flags & FLAG_UP == 0 {
        return Err(Reason::UserNotPresent);
    }
    let counter = u32::from_be_bytes([data[33], data[34], data[35], data[36]]);
    Ok(AuthData {
        flags,
        counter,
        rest: &data[37..],
    })
}

/// A credential read from a registration response.
#[derive(Debug, PartialEq, Eq)]
pub struct NewCredential {
    pub credential_id: Vec<u8>,
    /// SEC1 uncompressed P-256 point (65 bytes).
    pub public_key: Vec<u8>,
    pub alg: i64,
    pub sign_count: u32,
}

/// Check a `webauthn.create` response and extract the credential.
pub fn verify_registration(
    rp: &Rp<'_>,
    challenge: &str,
    client_data_json: &[u8],
    attestation_object: &[u8],
) -> Result<NewCredential, Reason> {
    check_client_data(client_data_json, "webauthn.create", challenge, rp)?;
    let (att, _) = cbor::parse(attestation_object).ok_or(Reason::BadAuthData)?;
    let auth = att
        .map_get_text("authData")
        .and_then(Value::as_bytes)
        .ok_or(Reason::BadAuthData)?;
    let ad = parse_auth_data(auth, rp)?;
    if ad.flags & FLAG_AT == 0 || ad.rest.len() < 18 {
        return Err(Reason::BadAuthData);
    }
    let id_len = u16::from_be_bytes([ad.rest[16], ad.rest[17]]) as usize;
    let id_end = 18 + id_len;
    if id_len == 0 || id_len > 1023 || ad.rest.len() < id_end {
        return Err(Reason::BadAuthData);
    }
    let credential_id = ad.rest[18..id_end].to_vec();
    let (key, _) = cbor::parse(&ad.rest[id_end..]).ok_or(Reason::BadPublicKey)?;
    let public_key = es256_public_key(&key)?;
    Ok(NewCredential {
        credential_id,
        public_key,
        alg: ALG_ES256,
        sign_count: ad.counter,
    })
}

/// SEC1 bytes of an ES256 COSE key (kty EC2, crv P-256), checked to be on the curve.
fn es256_public_key(key: &Value) -> Result<Vec<u8>, Reason> {
    let int = |k: i128| key.map_get_int(k).and_then(Value::as_int);
    if int(3) != Some(ALG_ES256 as i128) {
        return Err(Reason::UnsupportedAlg);
    }
    if int(1) != Some(2) || int(-1) != Some(1) {
        return Err(Reason::BadPublicKey);
    }
    let coord = |k: i128| {
        key.map_get_int(k)
            .and_then(Value::as_bytes)
            .filter(|b| b.len() == 32)
            .ok_or(Reason::BadPublicKey)
    };
    let mut sec1 = Vec::with_capacity(65);
    sec1.push(0x04);
    sec1.extend_from_slice(coord(-2)?);
    sec1.extend_from_slice(coord(-3)?);
    VerifyingKey::from_sec1_bytes(&sec1).map_err(|_| Reason::BadPublicKey)?;
    Ok(sec1)
}

/// Check a `webauthn.get` response against the stored key and counter.
/// Returns the new counter to store.
pub fn verify_assertion(
    rp: &Rp<'_>,
    challenge: &str,
    public_key: &[u8],
    stored_count: u32,
    client_data_json: &[u8],
    authenticator_data: &[u8],
    signature: &[u8],
) -> Result<u32, Reason> {
    check_client_data(client_data_json, "webauthn.get", challenge, rp)?;
    let ad = parse_auth_data(authenticator_data, rp)?;
    // A passkey is the only factor at sign-in, so the device must have checked
    // the person (PIN, fingerprint or face), not only that someone touched it.
    if ad.flags & FLAG_UV == 0 {
        return Err(Reason::UserNotVerified);
    }
    let key = VerifyingKey::from_sec1_bytes(public_key).map_err(|_| Reason::BadPublicKey)?;
    let sig = Signature::from_der(signature).map_err(|_| Reason::BadSignature)?;
    let mut signed = authenticator_data.to_vec();
    signed.extend_from_slice(&Sha256::digest(client_data_json));
    key.verify(&signed, &sig)
        .map_err(|_| Reason::BadSignature)?;
    // Authenticators without a counter always send 0.
    if (ad.counter != 0 || stored_count != 0) && ad.counter <= stored_count {
        return Err(Reason::CounterReplay);
    }
    Ok(ad.counter)
}

/// base64url (no padding) of bytes, as used on the wire.
pub fn b64(bytes: &[u8]) -> String {
    B64.encode(bytes)
}

/// Decode base64url without padding.
pub fn unb64(s: &str) -> Option<Vec<u8>> {
    B64.decode(s).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::SigningKey;
    use p256::ecdsa::signature::Signer;

    const ORIGIN: &str = "https://platform.snapfzz.com";
    const RP_ID: &str = "platform.snapfzz.com";
    const CHALLENGE: &str = "Y2hhbGxlbmdlLWNoYWxsZW5nZS1jaGFsbGVuZ2UtMTI";

    fn rp() -> Rp<'static> {
        Rp {
            id: RP_ID,
            origin: ORIGIN,
        }
    }

    fn key() -> SigningKey {
        SigningKey::from_bytes(&[7u8; 32].into()).unwrap()
    }

    fn client_data(kind: &str, challenge: &str, origin: &str) -> Vec<u8> {
        format!(r#"{{"type":"{kind}","challenge":"{challenge}","origin":"{origin}","crossOrigin":false}}"#)
            .into_bytes()
    }

    fn auth_data(rp_id: &str, flags: u8, counter: u32) -> Vec<u8> {
        let mut d = Sha256::digest(rp_id.as_bytes()).to_vec();
        d.push(flags);
        d.extend_from_slice(&counter.to_be_bytes());
        d
    }

    /// Returns (client_data, auth_data, DER signature).
    fn assertion(flags: u8, counter: u32) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let cd = client_data("webauthn.get", CHALLENGE, ORIGIN);
        let ad = auth_data(RP_ID, flags, counter);
        (cd.clone(), ad.clone(), sign(&ad, &cd))
    }

    fn sign(ad: &[u8], cd: &[u8]) -> Vec<u8> {
        let mut m = ad.to_vec();
        m.extend_from_slice(&Sha256::digest(cd));
        let s: Signature = key().sign(&m);
        s.to_der().as_bytes().to_vec()
    }

    fn pubkey() -> Vec<u8> {
        key()
            .verifying_key()
            .to_encoded_point(false)
            .as_bytes()
            .to_vec()
    }

    fn check(cd: &[u8], ad: &[u8], sig: &[u8], stored: u32) -> Result<u32, Reason> {
        verify_assertion(&rp(), CHALLENGE, &pubkey(), stored, cd, ad, sig)
    }

    #[test]
    fn assertion_ok() {
        let (cd, ad, sig) = assertion(0x05, 5);
        assert_eq!(check(&cd, &ad, &sig, 4), Ok(5));
    }

    #[test]
    fn assertion_zero_counter_authenticators() {
        let (cd, ad, sig) = assertion(0x05, 0);
        assert_eq!(check(&cd, &ad, &sig, 0), Ok(0));
    }

    #[test]
    fn assertion_wrong_origin() {
        let cd = client_data("webauthn.get", CHALLENGE, "https://evil.example");
        let ad = auth_data(RP_ID, 1, 1);
        assert_eq!(
            check(&cd, &ad, &sign(&ad, &cd), 0),
            Err(Reason::WrongOrigin)
        );
    }

    #[test]
    fn assertion_cross_origin() {
        let cd = format!(
            r#"{{"type":"webauthn.get","challenge":"{CHALLENGE}","origin":"{ORIGIN}","crossOrigin":true}}"#
        )
        .into_bytes();
        let ad = auth_data(RP_ID, 1, 1);
        assert_eq!(
            check(&cd, &ad, &sign(&ad, &cd), 0),
            Err(Reason::WrongOrigin)
        );
    }

    #[test]
    fn assertion_wrong_challenge() {
        let cd = client_data("webauthn.get", "b3RoZXI", ORIGIN);
        let ad = auth_data(RP_ID, 1, 1);
        assert_eq!(
            check(&cd, &ad, &sign(&ad, &cd), 0),
            Err(Reason::WrongChallenge)
        );
    }

    #[test]
    fn assertion_wrong_type() {
        let cd = client_data("webauthn.create", CHALLENGE, ORIGIN);
        let ad = auth_data(RP_ID, 1, 1);
        assert_eq!(check(&cd, &ad, &sign(&ad, &cd), 0), Err(Reason::WrongType));
    }

    #[test]
    fn assertion_bad_signature() {
        let (cd, ad, mut sig) = assertion(0x05, 1);
        let n = sig.len() - 1;
        sig[n] ^= 0x01;
        assert_eq!(check(&cd, &ad, &sig, 0), Err(Reason::BadSignature));
        let (cd, ad, _) = assertion(0x05, 1);
        assert_eq!(check(&cd, &ad, b"junk", 0), Err(Reason::BadSignature));
        // Signed over other data.
        let (_, _, other) = assertion(0x05, 2);
        assert_eq!(check(&cd, &ad, &other, 0), Err(Reason::BadSignature));
    }

    #[test]
    fn assertion_other_key() {
        let (cd, ad, sig) = assertion(0x05, 1);
        let other = SigningKey::from_bytes(&[9u8; 32].into()).unwrap();
        let pk = other.verifying_key().to_encoded_point(false);
        let r = verify_assertion(&rp(), CHALLENGE, pk.as_bytes(), 0, &cd, &ad, &sig);
        assert_eq!(r, Err(Reason::BadSignature));
    }

    #[test]
    fn assertion_bad_rp_id_hash() {
        let cd = client_data("webauthn.get", CHALLENGE, ORIGIN);
        let ad = auth_data("other.example", 1, 1);
        assert_eq!(
            check(&cd, &ad, &sign(&ad, &cd), 0),
            Err(Reason::BadRpIdHash)
        );
    }

    #[test]
    fn assertion_up_missing() {
        let (cd, ad, sig) = assertion(0x04, 1);
        assert_eq!(check(&cd, &ad, &sig, 0), Err(Reason::UserNotPresent));
    }

    #[test]
    fn assertion_needs_user_verification() {
        let (cd, ad, sig) = assertion(0x01, 1);
        assert_eq!(check(&cd, &ad, &sig, 0), Err(Reason::UserNotVerified));
        let (cd, ad, sig) = assertion(0x05, 1);
        assert_eq!(check(&cd, &ad, &sig, 0), Ok(1));
    }

    #[test]
    fn assertion_short_auth_data() {
        let cd = client_data("webauthn.get", CHALLENGE, ORIGIN);
        assert_eq!(check(&cd, &[0u8; 10], b"x", 0), Err(Reason::BadAuthData));
    }

    #[test]
    fn assertion_counter_replay() {
        let (cd, ad, sig) = assertion(0x05, 5);
        assert_eq!(check(&cd, &ad, &sig, 5), Err(Reason::CounterReplay));
        assert_eq!(check(&cd, &ad, &sig, 9), Err(Reason::CounterReplay));
        // A counter that was non-zero must not drop to zero.
        let (cd, ad, sig) = assertion(0x05, 0);
        assert_eq!(check(&cd, &ad, &sig, 3), Err(Reason::CounterReplay));
    }

    fn cose_key(alg: i8, crv: u8, x: &[u8], y: &[u8]) -> Vec<u8> {
        let mut k = vec![0xa5, 0x01, 0x02, 0x03, alg as u8, 0x20, crv, 0x21, 0x58, 32];
        k.extend_from_slice(x);
        k.extend_from_slice(&[0x22, 0x58, 32]);
        k.extend_from_slice(y);
        k
    }

    fn attestation(flags: u8, cred_id: &[u8], cose: &[u8], rp_id: &str) -> Vec<u8> {
        let mut ad = auth_data(rp_id, flags, 0);
        ad.extend_from_slice(&[0u8; 16]);
        ad.extend_from_slice(&(cred_id.len() as u16).to_be_bytes());
        ad.extend_from_slice(cred_id);
        ad.extend_from_slice(cose);
        let mut o = vec![0xa3, 0x63];
        o.extend_from_slice(b"fmt");
        o.push(0x64);
        o.extend_from_slice(b"none");
        o.push(0x67);
        o.extend_from_slice(b"attStmt");
        o.push(0xa0);
        o.push(0x68);
        o.extend_from_slice(b"authData");
        o.push(0x59);
        o.extend_from_slice(&(ad.len() as u16).to_be_bytes());
        o.extend_from_slice(&ad);
        o
    }

    fn xy() -> (Vec<u8>, Vec<u8>) {
        let pk = pubkey();
        (pk[1..33].to_vec(), pk[33..65].to_vec())
    }

    fn register(att: &[u8]) -> Result<NewCredential, Reason> {
        let cd = client_data("webauthn.create", CHALLENGE, ORIGIN);
        verify_registration(&rp(), CHALLENGE, &cd, att)
    }

    #[test]
    fn registration_ok() {
        let (x, y) = xy();
        let att = attestation(0x45, b"cred-1", &cose_key(0x26, 1, &x, &y), RP_ID);
        let c = register(&att).unwrap();
        assert_eq!(c.credential_id, b"cred-1");
        assert_eq!(c.public_key, pubkey());
        assert_eq!(c.alg, ALG_ES256);
        assert_eq!(c.sign_count, 0);
    }

    #[test]
    fn registration_then_sign_in() {
        let (x, y) = xy();
        let att = attestation(0x45, b"cred-1", &cose_key(0x26, 1, &x, &y), RP_ID);
        let c = register(&att).unwrap();
        let (cd, ad, sig) = assertion(0x05, 1);
        let r = verify_assertion(
            &rp(),
            CHALLENGE,
            &c.public_key,
            c.sign_count,
            &cd,
            &ad,
            &sig,
        );
        assert_eq!(r, Ok(1));
    }

    #[test]
    fn registration_rejects() {
        let (x, y) = xy();
        let good = cose_key(0x26, 1, &x, &y);
        // RS256 (-257) is a 3-byte negative int; not supported.
        let mut rs = vec![0xa5, 0x01, 0x03, 0x03, 0x39, 0x01, 0x00];
        rs.extend_from_slice(&good[5..]);
        assert_eq!(
            register(&attestation(0x45, b"c", &rs, RP_ID)),
            Err(Reason::UnsupportedAlg)
        );
        assert_eq!(
            register(&attestation(0x45, b"c", &cose_key(0x26, 2, &x, &y), RP_ID)),
            Err(Reason::BadPublicKey)
        );
        // Point not on the curve.
        let bad_y = vec![1u8; 32];
        assert_eq!(
            register(&attestation(
                0x45,
                b"c",
                &cose_key(0x26, 1, &x, &bad_y),
                RP_ID
            )),
            Err(Reason::BadPublicKey)
        );
        assert_eq!(
            register(&attestation(0x45, b"c", &good, "other.example")),
            Err(Reason::BadRpIdHash)
        );
        assert_eq!(
            register(&attestation(0x44, b"c", &good, RP_ID)),
            Err(Reason::UserNotPresent)
        );
        // No attested credential data.
        assert_eq!(
            register(&attestation(0x01, b"c", &good, RP_ID)),
            Err(Reason::BadAuthData)
        );
        assert_eq!(register(b"nope"), Err(Reason::BadAuthData));
        let att = attestation(0x45, b"c", &good, RP_ID);
        let bad_type = client_data("webauthn.get", CHALLENGE, ORIGIN);
        assert_eq!(
            verify_registration(&rp(), CHALLENGE, &bad_type, &att),
            Err(Reason::WrongType)
        );
        let bad_origin = client_data("webauthn.create", CHALLENGE, "http://localhost:3000");
        assert_eq!(
            verify_registration(&rp(), CHALLENGE, &bad_origin, &att),
            Err(Reason::WrongOrigin)
        );
        let bad_challenge = client_data("webauthn.create", "other", ORIGIN);
        assert_eq!(
            verify_registration(&rp(), CHALLENGE, &bad_challenge, &att),
            Err(Reason::WrongChallenge)
        );
        assert_eq!(
            verify_registration(&rp(), CHALLENGE, b"{", &att),
            Err(Reason::BadClientData)
        );
    }

    #[test]
    fn rp_ids() {
        assert_eq!(
            rp_id_from_origin("https://platform.snapfzz.com").as_deref(),
            Some("platform.snapfzz.com")
        );
        assert_eq!(
            rp_id_from_origin("http://localhost:3000").as_deref(),
            Some("localhost")
        );
        assert_eq!(
            rp_id_from_origin("http://127.0.0.1:3000/").as_deref(),
            Some("127.0.0.1")
        );
        assert_eq!(rp_id_from_origin("nonsense"), None);
    }

    #[test]
    fn b64_round_trip() {
        assert_eq!(unb64(&b64(&[1, 2, 3, 255])), Some(vec![1, 2, 3, 255]));
        assert_eq!(unb64("a=="), None);
    }
}
