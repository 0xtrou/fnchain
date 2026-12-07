//! `evm.aa.userop` against our EntryPoint test doubles, and `evm.abi.openapi`
//! with the ABIs of our contracts.

use crate::{EP06, EP07, Lab, WALLET, contract_abi};
use alloy_primitives::U256;
use serde_json::{Value, json};
use snapfzz_evm_core::util;

const EP_SRC: &str = "EntryPointV06.sol / EntryPointV07.sol (packages/evm/testdata/contracts) on a local anvil chain with chain id 1, placed at the canonical EntryPoint addresses; userOpHash and getNonce answered by the contract, which implements the ERC-4337 hash rules independently of the Rust code. Gas prices recorded from the node. The bundler reply comes from a stand-in in the test harness.";

fn q(v: &Value, k: &str) -> U256 {
    let s = v[k].as_str().unwrap_or("0x0");
    U256::from_str_radix(s.trim_start_matches("0x"), 16).expect("quantity")
}

fn hex_of(v: &Value, k: &str) -> Vec<u8> {
    util::hex_bytes(k, v[k].as_str().unwrap_or("0x")).expect("hex")
}

fn w32(hi: U256, lo: U256) -> String {
    util::hex0x(&((hi << 128usize) | lo).to_be_bytes::<32>())
}

/// What the EntryPoint contract says the hash of `op` is.
fn contract_hash(lab: &Lab, version: &str, op: &Value) -> String {
    let sender = op["sender"].clone();
    let (to, sig, args) = if version == "0.6" {
        (
            EP06.as_str(),
            "getUserOpHash((address,uint256,bytes,bytes,uint256,uint256,uint256,uint256,uint256,bytes,bytes))",
            json!([[
                sender,
                q(op, "nonce").to_string(),
                op["initCode"],
                op["callData"],
                q(op, "callGasLimit").to_string(),
                q(op, "verificationGasLimit").to_string(),
                q(op, "preVerificationGas").to_string(),
                q(op, "maxFeePerGas").to_string(),
                q(op, "maxPriorityFeePerGas").to_string(),
                op["paymasterAndData"],
                op["signature"]
            ]]),
        )
    } else {
        let init = match op["factory"].as_str() {
            Some(f) => [
                util::hex_bytes("f", f).expect("hex"),
                hex_of(op, "factoryData"),
            ]
            .concat(),
            None => Vec::new(),
        };
        let pm = match op["paymaster"].as_str() {
            Some(p) => [
                util::hex_bytes("p", p).expect("hex"),
                q(op, "paymasterVerificationGasLimit").to_be_bytes::<32>()[16..].to_vec(),
                q(op, "paymasterPostOpGasLimit").to_be_bytes::<32>()[16..].to_vec(),
                hex_of(op, "paymasterData"),
            ]
            .concat(),
            None => Vec::new(),
        };
        (
            EP07.as_str(),
            "getUserOpHash((address,uint256,bytes,bytes,bytes32,uint256,bytes32,bytes,bytes))",
            json!([[
                sender,
                q(op, "nonce").to_string(),
                util::hex0x(&init),
                op["callData"],
                w32(q(op, "verificationGasLimit"), q(op, "callGasLimit")),
                q(op, "preVerificationGas").to_string(),
                w32(q(op, "maxPriorityFeePerGas"), q(op, "maxFeePerGas")),
                util::hex0x(&pm),
                op["signature"]
            ]]),
        )
    };
    lab.view(to, sig, args)
}

fn userop(lab: &Lab, name: &str, input: Value) -> Value {
    let version = input["version"].as_str().expect("version").to_string();
    let o = lab.ok("evm.aa.userop", name, input, EP_SRC);
    assert_eq!(
        o["user_op_hash"],
        json!(contract_hash(lab, &version, &o["user_op"])),
        "{name}"
    );
    o
}

pub fn run(lab: &Lab) {
    userop_cases(lab);
    openapi_cases(lab);
}

fn userop_cases(lab: &Lab) {
    let sender = "0x1111111111111111111111111111111111111111";
    let gas = json!({
        "call_gas_limit": "100000", "verification_gas_limit": "200000", "pre_verification_gas": "50000",
        "max_fee_per_gas": "2000000000", "max_priority_fee_per_gas": "1000000000"
    });
    let with = |extra: Value| {
        let mut op = json!({ "sender": sender, "nonce": "7", "call_data": "0xb61d27f60000" });
        for part in [gas.clone(), extra] {
            for (k, v) in part.as_object().expect("object") {
                op[k] = v.clone();
            }
        }
        op
    };

    let o = userop(
        lab,
        "chain-v06-hash-matches-the-entry-point",
        json!({ "version": "0.6", "network": "evm:1", "user_op": with(json!({})) }),
    );
    assert_eq!(
        (o["entry_point"].as_str(), o["chain_id"].as_str()),
        (
            Some("0x5FF137D4b0FDCD49DcA30c7CF57E578a026d2789"),
            Some("1")
        )
    );
    assert_eq!(o["user_op"]["nonce"], "0x7");

    // Init code, paymaster and a signature: the signature is not part of the hash.
    let rich = with(json!({
        "init_code": format!("0x{}{}", "22".repeat(20), "c0ffee"),
        "paymaster_and_data": format!("0x{}{}", "33".repeat(20), "0102"),
        "signature": "0xaabbcc"
    }));
    let o = userop(
        lab,
        "chain-v06-init-code-and-paymaster",
        json!({ "version": "0.6", "network": "evm:1", "user_op": rich }),
    );
    let unsigned = {
        let mut r = with(
            json!({ "init_code": format!("0x{}{}", "22".repeat(20), "c0ffee"), "paymaster_and_data": format!("0x{}{}", "33".repeat(20), "0102") }),
        );
        r["signature"] = json!("0x");
        let (res, _) = lab.run(
            "evm.aa.userop",
            json!({ "version": "0.6", "network": "evm:1", "user_op": r }),
        );
        res.expect("unsigned")
    };
    assert_eq!(o["user_op_hash"], unsigned["user_op_hash"]);

    let o = userop(
        lab,
        "chain-v07-hash-matches-the-entry-point",
        json!({ "version": "0.7", "network": "evm:1", "user_op": with(json!({})) }),
    );
    assert_eq!(
        o["entry_point"],
        "0x0000000071727De22E5E9d8BAf0edAc6f37da032"
    );
    assert_eq!(
        o["packed_user_op"]["gasFees"],
        json!(w32(
            U256::from(1_000_000_000u64),
            U256::from(2_000_000_000u64)
        ))
    );
    assert_eq!(
        o["packed_user_op"]["accountGasLimits"],
        json!(w32(U256::from(200_000u64), U256::from(100_000u64)))
    );

    let full07 = with(json!({
        "factory": "0x4444444444444444444444444444444444444444", "factory_data": "0xdeadbeef",
        "paymaster": "0x5555555555555555555555555555555555555555",
        "paymaster_verification_gas_limit": "30000", "paymaster_post_op_gas_limit": "20000",
        "paymaster_data": "0x0badf00d", "signature": "0x1234"
    }));
    let o = userop(
        lab,
        "chain-v07-factory-and-paymaster",
        json!({ "version": "0.7", "network": "evm:1", "user_op": full07 }),
    );
    assert_eq!(o["user_op"]["paymasterVerificationGasLimit"], "0x7530");

    // A chain that is not in the network list: the hash needs only the chain id, the contract only block.chainid.
    let o = lab.ok(
        "evm.aa.userop",
        "chain-v07-explicit-chain-id",
        json!({ "version": "0.7", "chain_id": "1", "user_op": with(json!({})) }),
        EP_SRC,
    );
    assert_eq!(
        o["user_op_hash"],
        json!(contract_hash(lab, "0.7", &o["user_op"]))
    );

    // The nonce, from the EntryPoint.
    let account = "0x2222222222222222222222222222222222222222";
    lab.send(
        &EP06,
        "setNonce(address,uint192,uint256)",
        json!([account, "0", "5"]),
    );
    lab.send(
        &EP06,
        "setNonce(address,uint192,uint256)",
        json!([account, "7", "3"]),
    );
    lab.send(
        &EP07,
        "setNonce(address,uint192,uint256)",
        json!([account, "0", "9"]),
    );
    let mut op = with(json!({}));
    op["sender"] = json!(account);
    op.as_object_mut().expect("object").remove("nonce");
    let o = userop(
        lab,
        "chain-v06-fill-nonce",
        json!({ "version": "0.6", "network": "evm:1", "fill": ["nonce"], "user_op": op.clone() }),
    );
    assert_eq!(
        (o["user_op"]["nonce"].as_str(), o["filled"][0].as_str()),
        (Some("0x5"), Some("nonce"))
    );
    let o = userop(
        lab,
        "chain-v06-fill-nonce-with-key",
        json!({ "version": "0.6", "network": "evm:1", "fill": ["nonce"], "nonce_key": "7", "user_op": op.clone() }),
    );
    assert_eq!(
        q(&o["user_op"], "nonce"),
        (U256::from(7u64) << 64) | U256::from(3u64)
    );
    let o = userop(
        lab,
        "chain-v07-fill-nonce",
        json!({ "version": "0.7", "network": "evm:1", "fill": ["nonce"], "user_op": op }),
    );
    assert_eq!(o["user_op"]["nonce"], "0x9");

    // Fees from the node.
    let price = lab.chain.ok("eth_gasPrice", json!([]));
    let tip = lab.chain.ok("eth_maxPriorityFeePerGas", json!([]));
    let mut op = with(json!({}));
    for k in ["max_fee_per_gas", "max_priority_fee_per_gas"] {
        op.as_object_mut().expect("object").remove(k);
    }
    let o = userop(
        lab,
        "chain-v06-fill-fees",
        json!({ "version": "0.6", "network": "evm:1", "fill": ["fees"], "user_op": op }),
    );
    assert_eq!(
        (
            &o["user_op"]["maxFeePerGas"],
            &o["user_op"]["maxPriorityFeePerGas"]
        ),
        (&price, &tip)
    );

    // Everything from the chain: nonce, fees and gas from the bundler.
    let bare = json!({ "sender": account, "call_data": "0xb61d27f60000" });
    let o = userop(
        lab,
        "chain-v06-fill-everything",
        json!({ "version": "0.6", "network": "evm:1", "fill": ["nonce", "fees", "gas"], "user_op": bare.clone() }),
    );
    assert_eq!(
        (
            o["user_op"]["callGasLimit"].as_str(),
            o["user_op"]["verificationGasLimit"].as_str(),
            o["user_op"]["preVerificationGas"].as_str()
        ),
        (Some("0x7a120"), Some("0x186a0"), Some("0xb2f0"))
    );
    assert_eq!(o["filled"].as_array().expect("filled").len(), 6);
    let mut pm = bare;
    pm["paymaster"] = json!("0x5555555555555555555555555555555555555555");
    pm["paymaster_data"] = json!("0x01");
    let o = userop(
        lab,
        "chain-v07-fill-everything-with-paymaster",
        json!({ "version": "0.7", "network": "evm:1", "fill": ["nonce", "fees", "gas"], "user_op": pm }),
    );
    assert_eq!(o["user_op"]["paymasterPostOpGasLimit"], "0x4e20");
}

fn openapi_cases(lab: &Lab) {
    let src_compiled = "The ABI of a contract we wrote (packages/evm/testdata/contracts), as forge compiles it; the document structure follows OpenAPI 3.1.";
    let wallet = contract_abi("Wallet1271");
    let o = lab.ok(
        "evm.abi.openapi",
        "gen-compiled-wallet-abi",
        json!({ "abi": wallet, "title": "Wallet" }),
        src_compiled,
    );
    let ids: Vec<&str> = o["endpoints"]
        .as_array()
        .expect("endpoints")
        .iter()
        .map(|e| e["operation_id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, ["isValidSignature", "owner", "setOwner"]);
    assert_eq!(
        o["openapi"]["paths"]["/read/isValidSignature"]["post"]["tags"][0],
        "read"
    );
    assert_eq!(
        o["openapi"]["paths"]["/write/setOwner"]["post"]["tags"][0],
        "write"
    );

    let o = lab.ok(
        "evm.abi.openapi",
        "gen-compiled-entry-point-abi-with-a-struct",
        json!({ "abi": contract_abi("EntryPointV06") }),
        src_compiled,
    );
    let op = &o["openapi"]["paths"]["/read/getUserOpHash"]["post"];
    let props = &op["requestBody"]["content"]["application/json"]["schema"]["properties"]["op"]["properties"];
    assert_eq!(props["callGasLimit"]["pattern"], "^[0-9]+$");
    assert_eq!(props["sender"]["pattern"], "^0x[0-9a-fA-F]{40}$");

    let hand = json!([
        { "type": "function", "name": "transfer", "stateMutability": "nonpayable",
          "inputs": [{ "name": "to", "type": "address" }, { "name": "amount", "type": "uint256" }],
          "outputs": [{ "name": "", "type": "bool" }] },
        { "type": "function", "name": "transfer", "stateMutability": "nonpayable",
          "inputs": [{ "name": "to", "type": "address" }, { "name": "amount", "type": "uint256" }, { "name": "memo", "type": "bytes" }],
          "outputs": [] },
        { "type": "function", "name": "deposit", "stateMutability": "payable", "inputs": [], "outputs": [] },
        { "type": "function", "name": "balances", "stateMutability": "view",
          "inputs": [{ "name": "who", "type": "address[]" }, { "name": "ids", "type": "uint8[2]" }],
          "outputs": [{ "name": "amounts", "type": "int256[]" }, { "name": "", "type": "bytes4" }] },
        { "type": "function", "name": "swap", "stateMutability": "nonpayable",
          "inputs": [{ "name": "steps", "type": "tuple[]", "components": [{ "name": "pool", "type": "address" }, { "name": "zeroForOne", "type": "bool" }] }],
          "outputs": [] },
        { "type": "event", "name": "Transfer", "anonymous": false,
          "inputs": [{ "name": "from", "type": "address", "indexed": true }, { "name": "to", "type": "address", "indexed": true }, { "name": "value", "type": "uint256", "indexed": false }] },
        { "type": "constructor", "inputs": [] }
    ]);
    let o = lab.ok("evm.abi.openapi", "gen-overloads-payable-arrays-tuples-and-events", json!({ "abi": hand, "server_url": "https://api.example.com/token", "version": "2.1.0" }), "Hand-written ABI covering overloads, payable, arrays, fixed arrays, tuple arrays and events; the document structure follows OpenAPI 3.1.");
    let ids: Vec<&str> = o["endpoints"]
        .as_array()
        .expect("endpoints")
        .iter()
        .map(|e| e["operation_id"].as_str().expect("id"))
        .collect();
    assert!(
        ids.contains(&"transfer_a9059cbb")
            && ids
                .iter()
                .any(|i| i.starts_with("transfer_") && *i != "transfer_a9059cbb")
    );
    assert_eq!(o["event_count"], 1);
    assert_eq!(
        o["openapi"]["x-events"][0]["topic0"],
        "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef"
    );

    // One eth_getCode call tells a contract from a plain account.
    let o = lab.ok(
        "evm.abi.openapi",
        "chain-contract-check-finds-code",
        json!({ "abi": wallet, "address": WALLET, "network": "evm:1", "check_contract": true }),
        "eth_getCode recorded from a local anvil chain holding Wallet1271.sol.",
    );
    assert_eq!(o["contract"]["is_contract"], true);
    let o = lab.ok("evm.abi.openapi", "chain-contract-check-finds-no-code", json!({ "abi": wallet, "address": lab.accounts[3], "network": "evm:1", "check_contract": true }), "eth_getCode recorded from a local anvil chain for a plain account.");
    assert_eq!(o["contract"]["is_contract"], false);
}
