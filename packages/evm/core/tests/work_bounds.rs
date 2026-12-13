//! Inputs that make the work grow faster than the price (security review of the
//! public API surface). Each runs on a 1 MiB stack, the size of a Worker's, so a
//! missing limit aborts the test process instead of passing.

use alloy_consensus::{Signed, TxEip7702, TxEnvelope};
use alloy_eips::eip2718::Encodable2718;
use alloy_eips::eip7702::Authorization;
use alloy_primitives::{Address, Signature, U256};
use fnchain_shared_engine::Ctx;
use serde_json::{Value, json};

fn call(id: &str, input: Value) -> Result<Value, String> {
    let id = id.to_string();
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(move || {
            futures::executor::block_on(fnchain_evm_core::engine().dispatch(
                &id,
                1,
                input,
                Ctx::pure(),
            ))
            .map(|(v, _)| v)
            .map_err(|e| e.code().to_string())
        })
        .expect("spawn")
        .join()
        .expect("the call must not overflow the stack")
}

fn tx7702(n: usize) -> String {
    let sig = Signature::test_signature();
    let auth = Authorization {
        chain_id: U256::from(1),
        address: Address::ZERO,
        nonce: 1,
    }
    .into_signed(sig);
    let tx = TxEip7702 {
        chain_id: 1,
        nonce: 0,
        gas_limit: 21000,
        max_fee_per_gas: 1,
        max_priority_fee_per_gas: 1,
        to: Address::ZERO,
        value: U256::ZERO,
        access_list: Default::default(),
        authorization_list: vec![auth; n],
        input: Default::default(),
    };
    let env = TxEnvelope::Eip7702(Signed::new_unhashed(tx, sig));
    format!("0x{}", alloy_primitives::hex::encode(env.encoded_2718()))
}

#[test]
fn authorization_lists_are_capped() {
    let max = fnchain_evm_core::tx::MAX_AUTHORIZATIONS;
    assert!(call("evm.tx.decode", json!({ "tx": tx7702(max) })).is_ok());
    assert_eq!(
        call("evm.tx.decode", json!({ "tx": tx7702(max + 1) })).unwrap_err(),
        "evm.too_many_authorizations"
    );
    // 5,000 recoveries took 1.7 s natively before the cap.
    assert_eq!(
        call("evm.tx.decode", json!({ "tx": tx7702(5000) })).unwrap_err(),
        "evm.too_many_authorizations"
    );
}

fn deep_abi(depth: usize) -> (Value, String) {
    let ty = format!("uint8{}", "[]".repeat(depth));
    let abi = json!([{ "type": "function", "name": "g", "inputs": [{ "name": "a", "type": ty }], "outputs": [] }]);
    let f = fnchain_evm_core::abi::functions_from_abi("abi", &abi);
    let sel = match f {
        Ok(mut f) => fnchain_evm_core::util::hex0x(f.remove(0).selector().as_slice()),
        Err(_) => "0x12345678".into(),
    };
    (abi, sel)
}

#[test]
fn deep_abi_types_are_refused_not_recursed_into() {
    for depth in [33usize, 3000, 5000, 100_000] {
        let (abi, sel) = deep_abi(depth);
        let data = format!("{sel}{}", "00".repeat(64));
        assert_eq!(
            call("evm.tx.decode", json!({ "calldata": data, "abi": abi })).unwrap_err(),
            "evm.type_too_complex",
            "depth {depth}"
        );
    }
    let (abi, sel) = deep_abi(32);
    let data = format!("{sel}{}", "00".repeat(64));
    assert_ne!(
        call("evm.tx.decode", json!({ "calldata": data, "abi": abi })).err(),
        Some("evm.type_too_complex".to_string())
    );
}

#[test]
fn deep_signatures_and_key_types_are_refused() {
    let sig = format!("f(uint8{})", "[]".repeat(100_000));
    assert_eq!(
        call(
            "evm.calldata.encode",
            json!({ "signature": sig, "args": [] })
        )
        .unwrap_err(),
        "evm.type_too_complex"
    );
    let key_type = format!("uint8{}", "[]".repeat(20_000));
    let step = json!({ "op": "mapping", "key_type": key_type, "key": "1" });
    assert_eq!(
        call(
            "evm.storage.slot",
            json!({ "base_slot": "0", "path": [step] })
        )
        .unwrap_err(),
        "evm.type_too_complex"
    );
}

#[test]
fn typed_data_type_graphs_are_bounded() {
    let sig = format!("0x{}", "11".repeat(65));
    let chain = |n: usize| {
        let mut t = serde_json::Map::new();
        for i in 0..n {
            let next = if i + 1 < n {
                format!("T{}", i + 1)
            } else {
                "uint8".into()
            };
            t.insert(format!("T{i}"), json!([{ "name": "a", "type": next }]));
        }
        json!({ "types": t, "primaryType": "T0", "domain": {}, "message": {} })
    };
    for n in [65usize, 1000, 20_000] {
        let r = call(
            "evm.sig.verify",
            json!({ "kind": "typed_data", "typed_data": chain(n), "signature": sig }),
        );
        assert_eq!(r.unwrap_err(), "evm.type_too_complex", "{n} types");
    }
    let arrays = format!("uint8{}", "[]".repeat(50_000));
    let td = json!({ "types": { "T": [{ "name": "a", "type": arrays }] }, "primaryType": "T", "domain": {}, "message": { "a": [] } });
    assert_eq!(
        call(
            "evm.sig.verify",
            json!({ "kind": "typed_data", "typed_data": td, "signature": sig })
        )
        .unwrap_err(),
        "evm.type_too_complex"
    );
}

#[test]
fn openapi_refuses_deep_types_and_huge_abis() {
    for depth in [40, 100_000] {
        let ty = format!("uint8{}", "[]".repeat(depth));
        let abi = json!([{ "type": "function", "name": "g", "stateMutability": "view",
            "inputs": [{ "name": "a", "type": ty }], "outputs": [] }]);
        assert_eq!(
            call("evm.abi.openapi", json!({ "abi": abi })).unwrap_err(),
            "evm.type_too_complex",
            "depth {depth}"
        );
    }
    let many: Vec<Value> = (0..501)
        .map(|i| json!({ "type": "function", "name": format!("f{i}"), "stateMutability": "view", "inputs": [], "outputs": [] }))
        .collect();
    assert_eq!(
        call("evm.abi.openapi", json!({ "abi": many })).unwrap_err(),
        "evm.type_too_complex"
    );
}

#[test]
fn proofs_are_capped() {
    let node = format!("0x{}", "00".repeat(64));
    let nodes = vec![node; 65];
    assert_eq!(
        call("evm.proof.verify", json!({
            "proof_type": "trie", "root": format!("0x{}", "11".repeat(32)), "key": "0x01", "proof": nodes
        }))
        .unwrap_err(),
        "invalid_input"
    );
    let many: Vec<Value> = (0..129)
        .map(|_| json!({ "key": "0x0", "proof": [] }))
        .collect();
    assert_eq!(
        call("evm.proof.verify", json!({
            "proof_type": "storage", "root": format!("0x{}", "11".repeat(32)), "storage_proofs": many
        }))
        .unwrap_err(),
        "invalid_input"
    );
}
