//! `evm.bls.aggregate`: BLS12-381 signature aggregation and verification as
//! used by Ethereum consensus (public keys in G1, 48 bytes; signatures in G2,
//! 96 bytes; the proof-of-possession ciphersuite
//! `BLS_SIG_BLS12381G2_XMD:SHA-256_SSWU_RO_POP_`). Only public data goes in.
//! Signing is not offered: it needs a secret key (ADR-006).

use crate::{errors, util};
use bls12_381::hash_to_curve::{ExpandMsgXmd, HashToCurve};
use bls12_381::{
    G1Affine, G1Projective, G2Affine, G2Prepared, G2Projective, Gt, multi_miller_loop,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::Api;

/// Domain separation tag of Ethereum's BLS signatures.
pub const ETH_DST: &str = "BLS_SIG_BLS12381G2_XMD:SHA-256_SSWU_RO_POP_";
/// Most signatures, public keys or messages in one call.
pub const MAX_ITEMS: usize = 512;
/// Longest message in bytes.
pub const MAX_MESSAGE: usize = 64 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AggregateInput {
    /// Signatures to add up: 96-byte compressed G2 points as 0x hex. 1 to 512.
    pub signatures: Vec<String>,
    /// Public keys of the signers: 48-byte compressed G1 points as 0x hex. With `public_keys` and a message the aggregate is verified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_keys: Option<Vec<String>>,
    /// One message every signer signed (0x hex, up to 64 KiB): FastAggregateVerify. Needs `public_keys`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// One message per public key, in order: AggregateVerify. Needs `public_keys` of the same length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub messages: Option<Vec<String>>,
    /// Domain separation tag, up to 255 characters. Default is Ethereum's `BLS_SIG_BLS12381G2_XMD:SHA-256_SSWU_RO_POP_`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dst: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AggregateOutput {
    /// Sum of the signatures, 96 bytes of 0x hex.
    pub aggregate_signature: String,
    /// Sum of the public keys, 48 bytes of 0x hex. Only when `public_keys` was sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aggregate_public_key: Option<String>,
    /// Whether the aggregate signature is valid for the keys and message(s). Only when a message was sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valid: Option<bool>,
    /// `fast_aggregate_verify` (one message) or `aggregate_verify` (one message per key). Only when verified.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheme: Option<String>,
    pub signature_count: u32,
    pub summary: String,
}

fn bad_point(field: &str, msg: &str) -> ApiError {
    ApiError::new(&errors::INVALID_BLS_POINT, msg).with_field(field)
}

fn limit(field: &str, n: usize) -> ApiResult<()> {
    if n == 0 || n > MAX_ITEMS {
        return Err(ApiError::invalid(
            field,
            format!("Send between 1 and {MAX_ITEMS} items ({n} sent)."),
        ));
    }
    Ok(())
}

fn signature(field: &str, s: &str) -> ApiResult<G2Affine> {
    let bytes: [u8; 96] = util::hex_fixed(field, s, 96)?
        .try_into()
        .map_err(|_| bad_point(field, "A signature is 96 bytes."))?;
    Option::from(G2Affine::from_compressed(&bytes)).ok_or_else(|| {
        bad_point(
            field,
            "Not a valid signature: the bytes are not a compressed G2 point in the right subgroup.",
        )
    })
}

fn public_key(field: &str, s: &str) -> ApiResult<G1Affine> {
    let bytes: [u8; 48] = util::hex_fixed(field, s, 48)?
        .try_into()
        .map_err(|_| bad_point(field, "A public key is 48 bytes."))?;
    let p: G1Affine = Option::from(G1Affine::from_compressed(&bytes)).ok_or_else(|| {
        bad_point(
            field,
            "Not a valid public key: the bytes are not a compressed G1 point in the right subgroup.",
        )
    })?;
    if bool::from(p.is_identity()) {
        return Err(bad_point(
            field,
            "A public key cannot be the point at infinity.",
        ));
    }
    Ok(p)
}

fn hash(msg: &[u8], dst: &[u8]) -> G2Affine {
    G2Affine::from(<G2Projective as HashToCurve<ExpandMsgXmd<Sha256>>>::hash_to_curve([msg], dst))
}

/// Whether the product of pairings of `(pk_i, h_i)` equals `e(g1, sig)`.
fn pairing_holds(pairs: &[(G1Affine, G2Affine)], sig: &G2Affine) -> bool {
    let neg_g1 = -G1Affine::generator();
    let prepared: Vec<(G1Affine, G2Prepared)> = pairs
        .iter()
        .map(|(p, h)| (*p, G2Prepared::from(*h)))
        .chain(std::iter::once((neg_g1, G2Prepared::from(*sig))))
        .collect();
    let terms: Vec<(&G1Affine, &G2Prepared)> = prepared.iter().map(|(p, h)| (p, h)).collect();
    multi_miller_loop(&terms).final_exponentiation() == Gt::identity()
}

fn message(field: &str, s: &str) -> ApiResult<Vec<u8>> {
    let m = util::hex_bytes(field, s)?;
    if m.len() > MAX_MESSAGE {
        return Err(ApiError::invalid(
            field,
            format!("A message is at most {MAX_MESSAGE} bytes."),
        ));
    }
    Ok(m)
}

pub fn aggregate(input: AggregateInput) -> ApiResult<AggregateOutput> {
    limit("signatures", input.signatures.len())?;
    let dst = input.dst.as_deref().unwrap_or(ETH_DST).as_bytes();
    if dst.is_empty() || dst.len() > 255 {
        return Err(ApiError::invalid("dst", "A tag is 1 to 255 bytes."));
    }
    let mut sig = G2Projective::identity();
    for (i, s) in input.signatures.iter().enumerate() {
        sig += G2Projective::from(signature(&format!("signatures[{i}]"), s)?);
    }
    let agg_sig = G2Affine::from(sig);

    let mut out = AggregateOutput {
        aggregate_signature: util::hex0x(&agg_sig.to_compressed()),
        aggregate_public_key: None,
        valid: None,
        scheme: None,
        signature_count: input.signatures.len() as u32,
        summary: String::new(),
    };
    out.summary = format!("Aggregated {} signatures.", input.signatures.len());

    let wants_check = input.message.is_some() || input.messages.is_some();
    let Some(keys) = &input.public_keys else {
        if wants_check {
            return Err(ApiError::invalid(
                "public_keys",
                "Send `public_keys` to verify against a message.",
            ));
        }
        return Ok(out);
    };
    limit("public_keys", keys.len())?;
    let pks = keys
        .iter()
        .enumerate()
        .map(|(i, k)| public_key(&format!("public_keys[{i}]"), k))
        .collect::<ApiResult<Vec<_>>>()?;
    let sum = pks.iter().fold(G1Projective::identity(), |a, p| a + p);
    out.aggregate_public_key = Some(util::hex0x(&G1Affine::from(sum).to_compressed()));

    match (&input.message, &input.messages) {
        (Some(_), Some(_)) => {
            return Err(ApiError::invalid(
                "messages",
                "Send `message` or `messages`, not both.",
            ));
        }
        (Some(m), None) => {
            let m = message("message", m)?;
            let pair = [(G1Affine::from(sum), hash(&m, dst))];
            out.valid = Some(pairing_holds(&pair, &agg_sig));
            out.scheme = Some("fast_aggregate_verify".into());
        }
        (None, Some(ms)) => {
            if ms.len() != pks.len() {
                return Err(ApiError::invalid(
                    "messages",
                    "Send one message per public key.",
                ));
            }
            let mut pairs = Vec::with_capacity(ms.len());
            for (i, (pk, m)) in pks.iter().zip(ms).enumerate() {
                pairs.push((*pk, hash(&message(&format!("messages[{i}]"), m)?, dst)));
            }
            out.valid = Some(pairing_holds(&pairs, &agg_sig));
            out.scheme = Some("aggregate_verify".into());
        }
        (None, None) => {}
    }
    if let Some(v) = out.valid {
        out.summary = format!(
            "Aggregated {} signatures; the aggregate is {}.",
            input.signatures.len(),
            if v { "valid" } else { "not valid" }
        );
    }
    Ok(out)
}

/// `evm.bls.aggregate` 1.0.0.
pub fn aggregate_v1() -> Api {
    Api::builder::<AggregateInput, AggregateOutput>("evm.bls.aggregate", "1.0.0")
        .summary("Aggregate BLS12-381 signatures and verify them")
        .description("Adds up BLS12-381 signatures (and, when you send them, public keys) the way Ethereum consensus does: keys are 48-byte G1 points, signatures 96-byte G2 points, the ciphersuite is BLS_SIG_BLS12381G2_XMD:SHA-256_SSWU_RO_POP_. With public keys and one message it runs FastAggregateVerify; with one message per key it runs AggregateVerify. Points are checked to be on the curve and in the right subgroup; a public key at infinity is refused. Proof of possession of each key is the caller's to check. Public data only: nothing here signs.")
        .errors(&[
            &errors::INVALID_BLS_POINT,
            &errors::INVALID_HEX,
        ])
        .vectors(include_str!("../../vectors/evm.bls.aggregate.v1.json"))
        .handler(aggregate)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIG: &str = "0xb6ed936746e01f8ecf281f020953fbf1f01debd5657c4a383940b020b26507f6076334f91e2366c96e9ab279fb5158090352ea1c5b0c9274504f4f0e7053af24802e51e4568d164fe986834f41e55c8e850ce1f98458c0cfc9ab380b55285a55";
    const PK: &str = "0xa491d1b0ecd9bb917989f0e74f0dea0422eac4a873e5e2644f368dffb9a6e20fd6e10c1b77654d067c0618f6e5a7f79a";

    fn input() -> AggregateInput {
        AggregateInput {
            signatures: vec![SIG.into()],
            public_keys: Some(vec![PK.into()]),
            message: Some(format!("0x{}", "00".repeat(32))),
            messages: None,
            dst: None,
        }
    }

    #[test]
    fn one_signature_verifies() {
        let out = aggregate(input()).unwrap();
        assert_eq!(out.valid, Some(true));
        assert_eq!(out.aggregate_signature, SIG);
    }

    #[test]
    fn wrong_message_or_dst_fails_verification() {
        let mut i = input();
        i.message = Some(format!("0x{}", "01".repeat(32)));
        assert_eq!(aggregate(i).unwrap().valid, Some(false));
        let mut i = input();
        i.dst = Some("OTHER_TAG".into());
        assert_eq!(aggregate(i).unwrap().valid, Some(false));
    }

    #[test]
    fn rejects_misuse() {
        let code = |i: AggregateInput| aggregate(i).unwrap_err().code();
        let mut i = input();
        i.public_keys = None;
        assert_eq!(code(i), "invalid_input");
        let mut i = input();
        i.messages = Some(vec!["0x00".into()]);
        assert_eq!(code(i), "invalid_input");
        let mut i = input();
        i.message = None;
        i.messages = Some(vec![]);
        assert_eq!(code(i), "invalid_input");
        let mut i = input();
        i.signatures = vec![];
        assert_eq!(code(i), "invalid_input");
        let mut i = input();
        i.signatures = vec!["0x00".into()];
        assert_eq!(code(i), "evm.invalid_hex");
        let mut i = input();
        i.signatures = vec![format!("0x{}", "11".repeat(96))];
        assert_eq!(code(i), "evm.invalid_bls_point");
        let mut i = input();
        i.dst = Some(String::new());
        assert_eq!(code(i), "invalid_input");
    }
}
