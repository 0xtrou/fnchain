//! `evm.uniswap-v4.hook-salt`: a CREATE2 salt that puts a hook contract at an
//! address whose low 14 bits are exactly the permission flags it needs
//! (Uniswap v4 `Hooks.sol`).

use crate::{abi, errors, util};
use alloy_primitives::{Address, B256, U256, keccak256};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_engine::Api;

/// Bits of an address that carry hook permissions.
pub const FLAG_MASK: u16 = (1 << 14) - 1;
/// Salts tried when `max_iterations` is not set.
pub const DEFAULT_ITERATIONS: u64 = 40_000;
/// Most salts tried in one call.
pub const MAX_ITERATIONS: u64 = 200_000;
/// Largest init code, as in EIP-3860 (2 * 24576 bytes). Hashing it is the only
/// per-call cost that grows with the input, so this bounds it.
pub const MAX_INIT_CODE_BYTES: usize = 49_152;

/// Hook permission names and bits, as in `Hooks.sol`.
pub const FLAGS: [(&str, u16); 14] = [
    ("beforeInitialize", 1 << 13),
    ("afterInitialize", 1 << 12),
    ("beforeAddLiquidity", 1 << 11),
    ("afterAddLiquidity", 1 << 10),
    ("beforeRemoveLiquidity", 1 << 9),
    ("afterRemoveLiquidity", 1 << 8),
    ("beforeSwap", 1 << 7),
    ("afterSwap", 1 << 6),
    ("beforeDonate", 1 << 5),
    ("afterDonate", 1 << 4),
    ("beforeSwapReturnDelta", 1 << 3),
    ("afterSwapReturnDelta", 1 << 2),
    ("afterAddLiquidityReturnDelta", 1 << 1),
    ("afterRemoveLiquidityReturnDelta", 1),
];

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SaltInput {
    /// Account that sends the CREATE2 (the factory or the CREATE2 deployer proxy).
    pub deployer: String,
    /// keccak256 of the init code (creation bytecode plus constructor arguments), 0x hex. Send this or `init_code`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub init_code_hash: Option<String>,
    /// The init code itself, 0x hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub init_code: Option<String>,
    /// Permissions the hook uses, by `Hooks.sol` name, for example `beforeSwap`.
    pub flags: Vec<String>,
    /// First salt to try, a number. Default 0. Use `next_salt` from a failed search to continue.
    #[serde(default)]
    pub start_salt: Option<String>,
    /// Salts to try. Default 40000, at most 200000. Each has a 1 in 16384 chance.
    #[serde(default)]
    pub max_iterations: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SaltOutput {
    /// The salt as 32 bytes, 0x hex, for the CREATE2 call.
    pub salt: String,
    /// The salt as a number (decimal string).
    pub salt_number: String,
    /// The hook address the salt gives (EIP-55).
    pub address: String,
    /// The flag bits of that address, as hex.
    pub flag_bits: String,
    /// Salts tried, including the one that matched.
    pub iterations: u64,
    pub init_code_hash: String,
    pub summary: String,
}

fn flag_bits(names: &[String]) -> ApiResult<u16> {
    let mut bits = 0u16;
    for n in names {
        let Some((_, b)) = FLAGS.iter().find(|(name, _)| name == n) else {
            return Err(
                ApiError::new(&errors::INVALID_HOOK_FLAGS, format!("Unknown flag `{n}`."))
                    .with_field("flags"),
            );
        };
        bits |= b;
    }
    // Return-delta flags only work with their base permission.
    let pairs = [
        ("beforeSwapReturnDelta", "beforeSwap"),
        ("afterSwapReturnDelta", "afterSwap"),
        ("afterAddLiquidityReturnDelta", "afterAddLiquidity"),
        ("afterRemoveLiquidityReturnDelta", "afterRemoveLiquidity"),
    ];
    for (delta, base) in pairs {
        if names.iter().any(|n| n == delta) && !names.iter().any(|n| n == base) {
            return Err(ApiError::new(
                &errors::INVALID_HOOK_FLAGS,
                format!("`{delta}` needs `{base}`."),
            )
            .with_field("flags"));
        }
    }
    Ok(bits)
}

/// The salt to address mapping, `CREATE2` of EIP-1014.
fn hook_address(deployer: &Address, salt: &U256, code_hash: &B256) -> Address {
    deployer.create2(B256::from(salt.to_be_bytes::<32>()), code_hash)
}

pub fn salt(input: SaltInput) -> ApiResult<SaltOutput> {
    if input.flags.len() > FLAGS.len() {
        return Err(ApiError::invalid(
            "flags",
            format!("At most {} flags, one per permission.", FLAGS.len()),
        ));
    }
    if input
        .init_code
        .as_deref()
        .is_some_and(|c| c.len() > 2 + 2 * MAX_INIT_CODE_BYTES)
    {
        return Err(ApiError::invalid(
            "init_code",
            format!(
                "Init code is at most {MAX_INIT_CODE_BYTES} bytes (EIP-3860). Send `init_code_hash` instead."
            ),
        ));
    }
    let deployer = util::address("deployer", &input.deployer)?;
    let code_hash = match (&input.init_code_hash, &input.init_code) {
        (Some(h), None) => util::b256("init_code_hash", h)?,
        (None, Some(c)) => keccak256(util::hex_bytes("init_code", c)?),
        _ => {
            return Err(ApiError::invalid(
                "init_code_hash",
                "Send exactly one of `init_code_hash` or `init_code`.",
            ));
        }
    };
    let want = flag_bits(&input.flags)?;
    let start = match &input.start_salt {
        Some(s) => util::u256("start_salt", s)?,
        None => U256::ZERO,
    };
    let max = input.max_iterations.unwrap_or(DEFAULT_ITERATIONS);
    if max == 0 || max > MAX_ITERATIONS {
        return Err(ApiError::invalid(
            "max_iterations",
            format!("Use between 1 and {MAX_ITERATIONS} iterations."),
        ));
    }
    for i in 0..max {
        let s = start.checked_add(U256::from(i)).ok_or_else(|| {
            ApiError::new(&errors::INVALID_NUMBER, "Salt overflows 256 bits.")
                .with_field("start_salt")
        })?;
        let addr = hook_address(&deployer, &s, &code_hash);
        let low = u16::from_be_bytes([addr.0[18], addr.0[19]]) & FLAG_MASK;
        if low == want {
            return Ok(SaltOutput {
                salt: util::hex0x(&s.to_be_bytes::<32>()),
                salt_number: s.to_string(),
                address: abi::checksum(&addr),
                flag_bits: format!("0x{want:04x}"),
                iterations: i + 1,
                init_code_hash: util::hex0x(code_hash.as_slice()),
                summary: format!(
                    "Salt {s} gives {} after {} tries.",
                    abi::checksum(&addr),
                    i + 1
                ),
            });
        }
    }
    let next = start.saturating_add(U256::from(max));
    Err(ApiError::new(
        &errors::SALT_NOT_FOUND,
        format!("No salt found in {max} tries. Continue with start_salt \"{next}\"."),
    )
    .with_field("max_iterations"))
}

/// `evm.uniswap-v4.hook-salt` 1.0.0.
pub fn salt_v1() -> Api {
    Api::builder::<SaltInput, SaltOutput>("evm.uniswap-v4.hook-salt", "1.0.0")
        .summary("Find a CREATE2 salt for a Uniswap v4 hook")
        .description("Searches salts from `start_salt` until the CREATE2 address has exactly the permission bits you list in its low 14 bits, as Uniswap v4 requires. Flag-only searches are cheap; each try has a 1 in 16384 chance, so a failed search returns the salt to continue from.")
        .errors(&[
            &errors::INVALID_ADDRESS,
            &errors::INVALID_HEX,
            &errors::INVALID_NUMBER,
            &errors::INVALID_HOOK_FLAGS,
            &errors::SALT_NOT_FOUND,
            &errors::FORBIDDEN_SECRET,
        ])
        .vectors(include_str!("../../vectors/evm.uniswap-v4.hook-salt.v1.json"))
        .handler(salt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create2_matches_the_eip_1014_example() {
        // EIP-1014 example 1: deployer 0, salt 0, init code 0x00.
        let a = hook_address(&Address::ZERO, &U256::ZERO, &keccak256([0u8]));
        assert_eq!(
            a.to_checksum(None),
            "0x4D1A2e2bB4F88F0250f26Ffff098B0b30B26BF38"
        );
    }

    fn input(extra: serde_json::Value) -> SaltInput {
        let mut v = serde_json::json!({
            "deployer": "0x4e59b44847b379578588920cA78FbF26c0B4956C",
            "init_code_hash": format!("0x{}", "ab".repeat(32)),
            "flags": ["beforeSwap"],
        });
        v.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        serde_json::from_value(v).unwrap()
    }

    /// L7: what grows with the input is bounded.
    #[test]
    fn inputs_that_grow_the_work_are_capped() {
        let many: Vec<&str> = vec!["beforeSwap"; 15];
        let e = salt(input(serde_json::json!({ "flags": many }))).unwrap_err();
        assert_eq!(e.field.as_deref(), Some("flags"));
        let big = format!("0x{}", "00".repeat(MAX_INIT_CODE_BYTES + 1));
        let e = salt(input(
            serde_json::json!({ "init_code_hash": null, "init_code": big }),
        ))
        .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("init_code"));
        let e = salt(input(
            serde_json::json!({ "max_iterations": MAX_ITERATIONS + 1 }),
        ))
        .unwrap_err();
        assert_eq!(e.field.as_deref(), Some("max_iterations"));
        let ok = format!("0x{}", "00".repeat(MAX_INIT_CODE_BYTES));
        let r = salt(input(
            serde_json::json!({ "init_code_hash": null, "init_code": ok, "max_iterations": 10 }),
        ));
        assert!(r.is_ok() || r.unwrap_err().code() == "evm.salt_not_found");
    }

    #[test]
    fn delta_flags_need_their_base() {
        assert!(flag_bits(&["beforeSwapReturnDelta".into()]).is_err());
        assert_eq!(
            flag_bits(&["beforeSwap".into(), "beforeSwapReturnDelta".into()]).unwrap(),
            (1 << 7) | (1 << 3)
        );
    }
}
