//! `evm.aa.userop`: build an ERC-4337 UserOperation, pack it for EntryPoint
//! v0.6 or v0.7 and compute its `userOpHash`. Nothing is signed: the hash is
//! what the account's owner signs, and `signature` stays whatever the caller
//! sent (default `0x`). With `fill`, the nonce comes from the EntryPoint
//! (`getNonce`), fees from the node, and gas limits from the bundler.

use crate::{abi, errors, node, util};
use alloy_primitives::{Address, B256, U256, keccak256};
use fnchain_contracts::evm;
use fnchain_shared_core::{ApiError, ApiResult};
use fnchain_shared_engine::{Api, Ctx};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

/// EntryPoint v0.6, the same address on every chain (packages/contracts/evm/entrypoint-v0.6).
pub const ENTRY_POINT_V06: Address = match evm::ENTRYPOINT_V0_6.everywhere {
    Some(a) => a,
    None => panic!("entrypoint-v0.6/meta.json needs a \"*\" address"),
};
/// EntryPoint v0.7, the same address on every chain (packages/contracts/evm/entrypoint-v0.7).
pub const ENTRY_POINT_V07: Address = match evm::ENTRYPOINT_V0_7.everywhere {
    Some(a) => a,
    None => panic!("entrypoint-v0.7/meta.json needs a \"*\" address"),
};

const MAX_CALL_DATA: usize = 131_072;

/// The UserOperation fields. v0.6 uses `init_code` and `paymaster_and_data`; v0.7 uses `factory`, `factory_data` and the `paymaster_*` fields.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UserOpFields {
    /// The smart account, 20 bytes.
    pub sender: String,
    /// Full nonce (key and sequence), decimal or 0x hex. Or leave it out and put `nonce` in `fill`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nonce: Option<String>,
    /// What the account runs, 0x hex. `0x` is allowed.
    pub call_data: String,
    /// v0.6: factory address and its call data, 0x hex. Default `0x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub init_code: Option<String>,
    /// v0.7: the account factory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub factory: Option<String>,
    /// v0.7: the factory call data, 0x hex.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub factory_data: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call_gas_limit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification_gas_limit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_verification_gas: Option<String>,
    /// Wei per gas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_fee_per_gas: Option<String>,
    /// Wei per gas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_priority_fee_per_gas: Option<String>,
    /// v0.6: paymaster address followed by its data, 0x hex. Default `0x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paymaster_and_data: Option<String>,
    /// v0.7: the paymaster.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paymaster: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paymaster_verification_gas_limit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paymaster_post_op_gas_limit: Option<String>,
    /// v0.7: data for the paymaster, 0x hex. Default `0x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paymaster_data: Option<String>,
    /// The signature, if you already have one. It is not part of the hash. Default `0x`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UserOpInput {
    /// EntryPoint version: `0.6` or `0.7`.
    pub version: String,
    /// The network, for example `evm:8453`. Gives the chain id, and is needed for `fill`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub network: Option<String>,
    /// The chain id, when the chain is not in the network list. Must agree with `network` when both are sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_id: Option<String>,
    /// The EntryPoint address. Default: the canonical one for `version`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_point: Option<String>,
    pub user_op: UserOpFields,
    /// What to read from the chain: `nonce` (EntryPoint `getNonce`), `fees` (node gas price and tip) and `gas` (the bundler's `eth_estimateUserOperationGas`). Only fields you left out are filled.
    #[serde(default)]
    pub fill: Vec<String>,
    /// The 192-bit nonce key used when `nonce` is filled. Default 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nonce_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct UserOpOutput {
    pub version: String,
    pub entry_point: String,
    pub chain_id: String,
    /// The unsigned UserOperation in the bundler JSON format (camelCase, hex quantities), ready for `eth_sendUserOperation` once signed.
    pub user_op: Value,
    /// The operation as the EntryPoint packs it. v0.7: `accountGasLimits`, `gasFees` and `paymasterAndData` are packed. v0.6: the same as `user_op`.
    pub packed_user_op: Value,
    /// What the owner signs: keccak256(abi.encode(keccak256(pack(userOp)), entryPoint, chainId)), 32 bytes hex.
    pub user_op_hash: String,
    /// Fields that were read from the chain.
    pub filled: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Version {
    V06,
    V07,
}

/// The operation with its numbers parsed; `None` is "not given yet".
#[derive(Debug, Clone, Default)]
struct Op {
    sender: Address,
    nonce: Option<U256>,
    call_data: Vec<u8>,
    signature: Vec<u8>,
    init_code: Vec<u8>,
    factory: Option<Address>,
    factory_data: Vec<u8>,
    call_gas: Option<U256>,
    verification_gas: Option<U256>,
    pre_verification_gas: Option<U256>,
    max_fee: Option<U256>,
    max_priority: Option<U256>,
    paymaster_and_data: Vec<u8>,
    paymaster: Option<Address>,
    pm_verification_gas: Option<U256>,
    pm_post_op_gas: Option<U256>,
    paymaster_data: Vec<u8>,
}

fn invalid_op(field: &str, msg: impl Into<String>) -> ApiError {
    ApiError::new(&errors::INVALID_USER_OP, msg).with_field(field)
}

fn bytes_opt(field: &str, v: &Option<String>) -> ApiResult<Vec<u8>> {
    match v {
        Some(s) => {
            let b = util::hex_bytes(field, s)?;
            if b.len() > MAX_CALL_DATA {
                return Err(ApiError::invalid(
                    field,
                    format!("At most {MAX_CALL_DATA} bytes."),
                ));
            }
            Ok(b)
        }
        None => Ok(Vec::new()),
    }
}

fn num_opt(field: &str, v: &Option<String>) -> ApiResult<Option<U256>> {
    v.as_deref().map(|s| util::u256(field, s)).transpose()
}

fn addr_opt(field: &str, v: &Option<String>) -> ApiResult<Option<Address>> {
    v.as_deref().map(|s| util::address(field, s)).transpose()
}

fn parse_op(version: Version, f: &UserOpFields) -> ApiResult<Op> {
    let v7_fields: &[(&str, bool)] = &[
        ("user_op.factory", f.factory.is_some()),
        ("user_op.factory_data", f.factory_data.is_some()),
        ("user_op.paymaster", f.paymaster.is_some()),
        (
            "user_op.paymaster_verification_gas_limit",
            f.paymaster_verification_gas_limit.is_some(),
        ),
        (
            "user_op.paymaster_post_op_gas_limit",
            f.paymaster_post_op_gas_limit.is_some(),
        ),
        ("user_op.paymaster_data", f.paymaster_data.is_some()),
    ];
    let v6_fields: &[(&str, bool)] = &[
        ("user_op.init_code", f.init_code.is_some()),
        ("user_op.paymaster_and_data", f.paymaster_and_data.is_some()),
    ];
    let (foreign, own) = match version {
        Version::V06 => (v7_fields, "v0.6 uses `init_code` and `paymaster_and_data`"),
        Version::V07 => (
            v6_fields,
            "v0.7 uses `factory`, `factory_data` and the `paymaster_*` fields",
        ),
    };
    if let Some((name, _)) = foreign.iter().find(|(_, set)| *set) {
        return Err(invalid_op(
            name,
            format!("This field belongs to the other EntryPoint version: {own}."),
        ));
    }
    let op = Op {
        sender: util::address("user_op.sender", &f.sender)?,
        nonce: num_opt("user_op.nonce", &f.nonce)?,
        call_data: util::hex_bytes("user_op.call_data", &f.call_data)?,
        signature: bytes_opt("user_op.signature", &f.signature)?,
        init_code: bytes_opt("user_op.init_code", &f.init_code)?,
        factory: addr_opt("user_op.factory", &f.factory)?,
        factory_data: bytes_opt("user_op.factory_data", &f.factory_data)?,
        call_gas: num_opt("user_op.call_gas_limit", &f.call_gas_limit)?,
        verification_gas: num_opt("user_op.verification_gas_limit", &f.verification_gas_limit)?,
        pre_verification_gas: num_opt("user_op.pre_verification_gas", &f.pre_verification_gas)?,
        max_fee: num_opt("user_op.max_fee_per_gas", &f.max_fee_per_gas)?,
        max_priority: num_opt(
            "user_op.max_priority_fee_per_gas",
            &f.max_priority_fee_per_gas,
        )?,
        paymaster_and_data: bytes_opt("user_op.paymaster_and_data", &f.paymaster_and_data)?,
        paymaster: addr_opt("user_op.paymaster", &f.paymaster)?,
        pm_verification_gas: num_opt(
            "user_op.paymaster_verification_gas_limit",
            &f.paymaster_verification_gas_limit,
        )?,
        pm_post_op_gas: num_opt(
            "user_op.paymaster_post_op_gas_limit",
            &f.paymaster_post_op_gas_limit,
        )?,
        paymaster_data: bytes_opt("user_op.paymaster_data", &f.paymaster_data)?,
    };
    if op.call_data.len() > MAX_CALL_DATA {
        return Err(ApiError::invalid(
            "user_op.call_data",
            "Call data is too large.",
        ));
    }
    if version == Version::V06 && !op.init_code.is_empty() && op.init_code.len() < 20 {
        return Err(invalid_op(
            "user_op.init_code",
            "`init_code` is a 20-byte factory address followed by its call data.",
        ));
    }
    if version == Version::V06
        && !op.paymaster_and_data.is_empty()
        && op.paymaster_and_data.len() < 20
    {
        return Err(invalid_op(
            "user_op.paymaster_and_data",
            "`paymaster_and_data` is a 20-byte paymaster address followed by its data.",
        ));
    }
    if version == Version::V07 {
        if op.factory.is_none() && f.factory_data.is_some() {
            return Err(invalid_op(
                "user_op.factory_data",
                "`factory_data` needs `factory`.",
            ));
        }
        if op.paymaster.is_none()
            && (f.paymaster_data.is_some()
                || op.pm_verification_gas.is_some()
                || op.pm_post_op_gas.is_some())
        {
            return Err(invalid_op(
                "user_op.paymaster",
                "The `paymaster_*` fields need `paymaster`.",
            ));
        }
    }
    Ok(op)
}

fn quantity(v: U256) -> Value {
    json!(node::qty_hex(v))
}

fn pack_u128(field: &str, a: U256, b: U256) -> ApiResult<[u8; 32]> {
    let mut out = [0u8; 32];
    for (i, (name, v)) in [(field, a), (field, b)].into_iter().enumerate() {
        if v > U256::from(u128::MAX) {
            return Err(ApiError::new(
                &errors::INVALID_USER_OP,
                "In v0.7 gas limits and fees are packed in 128 bits each.",
            )
            .with_field(name));
        }
        out[i * 16..(i + 1) * 16].copy_from_slice(&v.to_be_bytes::<32>()[16..]);
    }
    Ok(out)
}

/// Paymaster bytes as the v0.7 EntryPoint reads them.
fn pack_paymaster(op: &Op) -> ApiResult<Vec<u8>> {
    let Some(pm) = op.paymaster else {
        return Ok(Vec::new());
    };
    let limits = pack_u128(
        "user_op.paymaster_verification_gas_limit",
        op.pm_verification_gas.unwrap_or_default(),
        op.pm_post_op_gas.unwrap_or_default(),
    )?;
    Ok([pm.as_slice(), &limits, &op.paymaster_data].concat())
}

fn word(v: U256) -> [u8; 32] {
    v.to_be_bytes()
}

fn addr_word(a: &Address) -> [u8; 32] {
    let mut w = [0u8; 32];
    w[12..].copy_from_slice(a.as_slice());
    w
}

/// Packed form and the hash of the packed form (before entry point and chain id).
struct Packed {
    json: Value,
    inner: B256,
}

fn pack(version: Version, op: &Op) -> ApiResult<Packed> {
    let req = |v: Option<U256>| v.unwrap_or_default();
    let nonce = req(op.nonce);
    match version {
        Version::V06 => {
            let words: Vec<[u8; 32]> = vec![
                addr_word(&op.sender),
                word(nonce),
                keccak256(&op.init_code).0,
                keccak256(&op.call_data).0,
                word(req(op.call_gas)),
                word(req(op.verification_gas)),
                word(req(op.pre_verification_gas)),
                word(req(op.max_fee)),
                word(req(op.max_priority)),
                keccak256(&op.paymaster_and_data).0,
            ];
            Ok(Packed {
                json: Value::Null,
                inner: keccak256(words.concat()),
            })
        }
        Version::V07 => {
            let init = match op.factory {
                Some(f) => [f.as_slice(), &op.factory_data].concat(),
                None => Vec::new(),
            };
            let limits = pack_u128(
                "user_op.verification_gas_limit",
                req(op.verification_gas),
                req(op.call_gas),
            )?;
            let fees = pack_u128(
                "user_op.max_fee_per_gas",
                req(op.max_priority),
                req(op.max_fee),
            )?;
            let pm = pack_paymaster(op)?;
            let words: Vec<[u8; 32]> = vec![
                addr_word(&op.sender),
                word(nonce),
                keccak256(&init).0,
                keccak256(&op.call_data).0,
                limits,
                word(req(op.pre_verification_gas)),
                fees,
                keccak256(&pm).0,
            ];
            let json = json!({
                "sender": abi::checksum(&op.sender),
                "nonce": quantity(nonce),
                "initCode": util::hex0x(&init),
                "callData": util::hex0x(&op.call_data),
                "accountGasLimits": util::hex0x(&limits),
                "preVerificationGas": quantity(req(op.pre_verification_gas)),
                "gasFees": util::hex0x(&fees),
                "paymasterAndData": util::hex0x(&pm),
                "signature": util::hex0x(&op.signature),
            });
            Ok(Packed {
                json,
                inner: keccak256(words.concat()),
            })
        }
    }
}

/// The operation as a bundler takes it (camelCase, hex quantities).
fn bundler_json(version: Version, op: &Op) -> Value {
    let q = |v: Option<U256>| quantity(v.unwrap_or_default());
    let mut m = Map::new();
    m.insert("sender".into(), json!(abi::checksum(&op.sender)));
    m.insert("nonce".into(), q(op.nonce));
    match version {
        Version::V06 => {
            m.insert("initCode".into(), json!(util::hex0x(&op.init_code)));
        }
        Version::V07 => {
            if let Some(f) = op.factory {
                m.insert("factory".into(), json!(abi::checksum(&f)));
                m.insert("factoryData".into(), json!(util::hex0x(&op.factory_data)));
            }
        }
    }
    m.insert("callData".into(), json!(util::hex0x(&op.call_data)));
    m.insert("callGasLimit".into(), q(op.call_gas));
    m.insert("verificationGasLimit".into(), q(op.verification_gas));
    m.insert("preVerificationGas".into(), q(op.pre_verification_gas));
    m.insert("maxFeePerGas".into(), q(op.max_fee));
    m.insert("maxPriorityFeePerGas".into(), q(op.max_priority));
    match version {
        Version::V06 => {
            m.insert(
                "paymasterAndData".into(),
                json!(util::hex0x(&op.paymaster_and_data)),
            );
        }
        Version::V07 => {
            if let Some(p) = op.paymaster {
                m.insert("paymaster".into(), json!(abi::checksum(&p)));
                m.insert(
                    "paymasterVerificationGasLimit".into(),
                    q(op.pm_verification_gas),
                );
                m.insert("paymasterPostOpGasLimit".into(), q(op.pm_post_op_gas));
                m.insert(
                    "paymasterData".into(),
                    json!(util::hex0x(&op.paymaster_data)),
                );
            }
        }
    }
    m.insert("signature".into(), json!(util::hex0x(&op.signature)));
    Value::Object(m)
}

fn chain_id_of(input: &UserOpInput) -> ApiResult<u64> {
    let from_network = match input.network.as_deref() {
        Some(n) => {
            node::check_network("network", n)?;
            n.strip_prefix("evm:").and_then(|s| s.parse::<u64>().ok())
        }
        None => None,
    };
    let given = input
        .chain_id
        .as_deref()
        .map(|c| util::u64_of("chain_id", c))
        .transpose()?;
    match (from_network, given) {
        (Some(a), Some(b)) if a != b => Err(ApiError::invalid(
            "chain_id",
            "`chain_id` does not match `network`.",
        )),
        (Some(a), _) | (None, Some(a)) => Ok(a),
        (None, None) => Err(ApiError::invalid(
            "network",
            "Send `network`, or `chain_id` for a chain that is not in the network list.",
        )),
    }
}

async fn fill_nonce(
    ctx: &Ctx,
    network: &str,
    entry_point: &Address,
    op: &Op,
    key: U256,
) -> ApiResult<U256> {
    let f = abi::contract_function(&evm::ENTRYPOINT_V0_7, "getNonce(address,uint192)")?;
    let args = [json!(abi::checksum(&op.sender)), json!(key.to_string())];
    let call = abi::encode_call(&f, &args, "args")?;
    let params =
        json!([{ "to": abi::checksum(entry_point), "data": util::hex0x(&call) }, "latest"]);
    let out = node::data("eth_call", &ctx.rpc(network, "eth_call", params).await?)?;
    node::word("eth_call", &out, 0)
}

async fn fill_fees(ctx: &Ctx, network: &str, op: &mut Op) -> ApiResult<()> {
    let price = node::quantity(
        "eth_gasPrice",
        &ctx.rpc(network, "eth_gasPrice", json!([])).await?,
    )?;
    if op.max_priority.is_none() {
        let tip = node::quantity(
            "eth_maxPriorityFeePerGas",
            &ctx.rpc(network, "eth_maxPriorityFeePerGas", json!([]))
                .await?,
        )?;
        op.max_priority = Some(tip);
    }
    if op.max_fee.is_none() {
        op.max_fee = Some(price.max(op.max_priority.unwrap_or_default()));
    }
    Ok(())
}

async fn fill_gas(
    ctx: &Ctx,
    network: &str,
    version: Version,
    entry_point: &Address,
    op: &mut Op,
) -> ApiResult<()> {
    let bundler = format!("bundler:{network}");
    let params = json!([bundler_json(version, op), abi::checksum(entry_point)]);
    let est = ctx
        .rpc(&bundler, "eth_estimateUserOperationGas", params)
        .await?;
    let read = |name: &str| -> ApiResult<Option<U256>> {
        est.get(name)
            .map(|v| node::quantity("eth_estimateUserOperationGas", v))
            .transpose()
    };
    let fill = |slot: &mut Option<U256>, v: Option<U256>| {
        if slot.is_none() {
            *slot = v;
        }
    };
    fill(&mut op.call_gas, read("callGasLimit")?);
    fill(&mut op.verification_gas, read("verificationGasLimit")?);
    fill(&mut op.pre_verification_gas, read("preVerificationGas")?);
    if op.paymaster.is_some() {
        fill(
            &mut op.pm_verification_gas,
            read("paymasterVerificationGasLimit")?,
        );
        fill(&mut op.pm_post_op_gas, read("paymasterPostOpGasLimit")?);
    }
    Ok(())
}

fn missing(version: Version, op: &Op) -> Vec<&'static str> {
    let mut m = Vec::new();
    for (name, v) in [
        ("nonce", op.nonce),
        ("call_gas_limit", op.call_gas),
        ("verification_gas_limit", op.verification_gas),
        ("pre_verification_gas", op.pre_verification_gas),
        ("max_fee_per_gas", op.max_fee),
        ("max_priority_fee_per_gas", op.max_priority),
    ] {
        if v.is_none() {
            m.push(name);
        }
    }
    if version == Version::V07 && op.paymaster.is_some() {
        if op.pm_verification_gas.is_none() {
            m.push("paymaster_verification_gas_limit");
        }
        if op.pm_post_op_gas.is_none() {
            m.push("paymaster_post_op_gas_limit");
        }
    }
    m
}

pub async fn userop(input: UserOpInput, ctx: Ctx) -> ApiResult<UserOpOutput> {
    let version = match input.version.as_str() {
        "0.6" => Version::V06,
        "0.7" => Version::V07,
        _ => {
            return Err(ApiError::invalid(
                "version",
                "Supported EntryPoint versions: `0.6` and `0.7`.",
            ));
        }
    };
    for f in &input.fill {
        if !matches!(f.as_str(), "nonce" | "fees" | "gas") {
            return Err(ApiError::invalid(
                "fill",
                "`fill` takes `nonce`, `fees` and `gas`.",
            ));
        }
    }
    let wants = |what: &str| input.fill.iter().any(|f| f == what);
    let chain_id = chain_id_of(&input)?;
    let entry_point = match input.entry_point.as_deref() {
        Some(a) => util::address("entry_point", a)?,
        None if version == Version::V06 => ENTRY_POINT_V06,
        None => ENTRY_POINT_V07,
    };
    let mut op = parse_op(version, &input.user_op)?;
    let mut filled = Vec::new();
    if !input.fill.is_empty() && input.network.is_none() {
        return Err(ApiError::invalid(
            "network",
            "`fill` reads the chain, so it needs `network`.",
        ));
    }
    let net = input.network.as_deref().unwrap_or_default();

    if op.nonce.is_none() && wants("nonce") {
        let key = match input.nonce_key.as_deref() {
            Some(k) => util::u256("nonce_key", k)?,
            None => U256::ZERO,
        };
        if key.bit_len() > 192 {
            return Err(ApiError::invalid("nonce_key", "The nonce key is 192 bits."));
        }
        op.nonce = Some(fill_nonce(&ctx, net, &entry_point, &op, key).await?);
        filled.push("nonce".to_string());
    }
    if (op.max_fee.is_none() || op.max_priority.is_none()) && wants("fees") {
        let had = (op.max_fee.is_some(), op.max_priority.is_some());
        fill_fees(&ctx, net, &mut op).await?;
        if !had.0 {
            filled.push("max_fee_per_gas".into());
        }
        if !had.1 {
            filled.push("max_priority_fee_per_gas".into());
        }
    }
    let gas_missing = !missing(version, &op)
        .iter()
        .all(|m| matches!(*m, "nonce" | "max_fee_per_gas" | "max_priority_fee_per_gas"));
    if gas_missing && wants("gas") {
        let before = missing(version, &op);
        fill_gas(&ctx, net, version, &entry_point, &mut op).await?;
        let after = missing(version, &op);
        filled.extend(
            before
                .into_iter()
                .filter(|n| !after.contains(n))
                .map(String::from),
        );
    }
    let still = missing(version, &op);
    if !still.is_empty() {
        return Err(invalid_op(
            &format!("user_op.{}", still[0]),
            format!(
                "Missing: {}. Send the value, or list it in `fill` (nonce, fees, gas) so it is read from the chain.",
                still.join(", ")
            ),
        ));
    }
    if version == Version::V07 && op.paymaster.is_some() {
        // Checked above through `missing`; the packing needs the limits to exist.
        pack_paymaster(&op)?;
    }
    let packed = pack(version, &op)?;
    let hash = keccak256(
        [
            packed.inner.0,
            addr_word(&entry_point),
            word(U256::from(chain_id)),
        ]
        .concat(),
    );
    let user_op = bundler_json(version, &op);
    let packed_user_op = match version {
        Version::V06 => user_op.clone(),
        Version::V07 => packed.json,
    };
    let hash_hex = util::hex0x(hash.as_slice());
    Ok(UserOpOutput {
        version: input.version.clone(),
        entry_point: abi::checksum(&entry_point),
        chain_id: chain_id.to_string(),
        user_op,
        packed_user_op,
        user_op_hash: hash_hex.clone(),
        summary: format!(
            "UserOperation hash {hash_hex} for EntryPoint v{} on chain {chain_id}. Unsigned: sign this hash with the account owner's key.",
            input.version
        ),
        filled,
    })
}

/// `evm.aa.userop` 1.0.0.
pub fn userop_v1() -> Api {
    Api::builder::<UserOpInput, UserOpOutput>("evm.aa.userop", "1.0.0")
        .summary("Pack an ERC-4337 UserOperation and compute its hash")
        .description("Builds an unsigned ERC-4337 UserOperation for EntryPoint v0.6 or v0.7, packs it the way the EntryPoint does and computes the userOpHash for the EntryPoint and chain id. With `fill` it reads the nonce from the EntryPoint, fees from the node and gas limits from your bundler. Never signs: sign `user_op_hash` with the account's owner key, put the result in `signature` and send it to a bundler. Pure without `fill`.")
        .errors(&[
            &errors::INVALID_USER_OP,
            &errors::INVALID_HEX,
            &errors::INVALID_ADDRESS,
            &errors::INVALID_NUMBER,
            &errors::BAD_NODE_RESPONSE,
            &errors::FORBIDDEN_SECRET,
            &errors::ABI_ARGS_MISMATCH,
            &errors::INVALID_ABI,
        ])
        .vectors(include_str!("../../vectors/evm.aa.userop.v1.json"))
        .handler_async(userop)
}
