//! `evm.proof.verify` against proofs the anvil node produces for our storage contract.

use crate::{Lab, STORAGE};
use alloy_primitives::keccak256;
use serde_json::{Value, json};
use snapfzz_evm_core::util;

const SRC: &str = "eth_getProof and the block's stateRoot from a local anvil chain holding StorageFixture.sol (packages/evm/testdata/contracts); the proof input is the node's answer, unmodified unless the name says otherwise.";

fn dec_quantity(hex: &str) -> String {
    alloy_primitives::U256::from_str_radix(hex.trim_start_matches("0x"), 16)
        .expect("quantity")
        .to_string()
}

fn slot(n: u8) -> String {
    let mut w = [0u8; 32];
    w[31] = n;
    util::hex0x(&w)
}

/// The storage slot of `balances[who]` for the mapping at slot 2.
fn balance_slot(who: &str) -> String {
    let mut w = [0u8; 64];
    w[12..32].copy_from_slice(&util::hex_bytes("a", who).expect("addr"));
    w[63] = 2;
    util::hex0x(keccak256(w).as_slice())
}

pub fn run(lab: &Lab) {
    let block = lab
        .chain
        .ok("eth_getBlockByNumber", json!(["latest", false]));
    let number = block["number"].as_str().expect("number").to_string();
    let state_root = block["stateRoot"].as_str().expect("root").to_string();
    let slots = [slot(0), slot(1), balance_slot(&lab.accounts[1]), slot(99)];
    let proof = lab
        .chain
        .ok("eth_getProof", json!([STORAGE, slots, number]));
    let storage_proofs = |values: bool| -> Value {
        Value::Array(
            proof["storageProof"]
                .as_array()
                .expect("storageProof")
                .iter()
                .map(|s| {
                    let mut p = json!({ "key": s["key"], "proof": s["proof"] });
                    if values {
                        p["value"] = json!(dec_quantity(s["value"].as_str().expect("value")));
                    }
                    p
                })
                .collect(),
        )
    };
    let claimed = json!({
        "nonce": dec_quantity(proof["nonce"].as_str().expect("nonce")),
        "balance": dec_quantity(proof["balance"].as_str().expect("balance")),
        "storage_hash": proof["storageHash"],
        "code_hash": proof["codeHash"]
    });
    let block_dec = dec_quantity(&number);
    let account_input = |root: Option<&str>| {
        let mut v = json!({
            "proof_type": "account", "address": STORAGE,
            "account_proof": proof["accountProof"], "account": claimed,
            "storage_proofs": storage_proofs(true)
        });
        match root {
            Some(r) => v["root"] = json!(r),
            None => {
                v["network"] = json!("evm:1");
                v["block"] = json!(block_dec);
            }
        }
        v
    };

    // The state root is read from the node.
    let o = lab.ok(
        "evm.proof.verify",
        "chain-account-and-storage-root-from-node",
        account_input(None),
        SRC,
    );
    assert_eq!(o["valid"], true, "{o}");
    assert_eq!(
        (o["root_source"].as_str(), o["root"].as_str()),
        (Some("node"), Some(state_root.as_str()))
    );
    assert_eq!(o["block_number"], json!(block_dec));
    assert_eq!(o["account"]["exists"], true);
    assert_eq!(o["account"]["code_hash"], proof["codeHash"]);
    let words: Vec<&str> = o["storage"]
        .as_array()
        .expect("storage")
        .iter()
        .map(|s| s["value"].as_str().expect("v"))
        .collect();
    assert!(words[0].ends_with("2a"), "slot 0 holds 42");
    assert!(
        words[1].ends_with(&lab.accounts[0][2..].to_lowercase()),
        "slot 1 holds the owner"
    );
    assert!(words[2].ends_with("03e8"), "balances[account 1] is 1000");
    assert_eq!(
        o["storage"][3]["exists"], false,
        "slot 99 is empty and proven so"
    );

    // The root is given.
    let o = lab.ok(
        "evm.proof.verify",
        "chain-account-and-storage-root-given",
        account_input(Some(&state_root)),
        SRC,
    );
    assert_eq!(o["valid"], true);
    assert_eq!(o["root_source"], "input");

    // Without expectations the proof is reported, not judged.
    let mut input = account_input(Some(&state_root));
    input.as_object_mut().expect("object").remove("account");
    input["storage_proofs"] = storage_proofs(false);
    let o = lab.ok(
        "evm.proof.verify",
        "chain-account-proof-reports-what-it-proves",
        input,
        SRC,
    );
    assert_eq!(o["valid"], true);

    // Wrong expectations.
    let mut input = account_input(Some(&state_root));
    input["account"]["balance"] = json!("1");
    let o = lab.ok(
        "evm.proof.verify",
        "chain-account-balance-expectation-differs",
        input,
        &format!("{SRC} The expected balance was changed."),
    );
    assert_eq!(
        (o["valid"].as_bool(), o["reason"].as_str()),
        (Some(false), Some("The proof shows a different balance."))
    );
    let mut input = account_input(Some(&state_root));
    input["storage_proofs"][0]["value"] = json!("43");
    let o = lab.ok(
        "evm.proof.verify",
        "chain-storage-value-expectation-differs",
        input,
        &format!("{SRC} The expected slot value was changed."),
    );
    assert_eq!(o["valid"], false);
    assert_eq!(o["storage"][0]["valid"], false);

    // A proof for another root.
    let o = lab.ok(
        "evm.proof.verify",
        "chain-wrong-state-root",
        account_input(Some(&format!("0x{}", "11".repeat(32)))),
        &format!("{SRC} The root was replaced."),
    );
    assert_eq!(o["valid"], false);
    assert!(o.get("account").is_none());

    // A node changed in flight.
    let mut input = account_input(Some(&state_root));
    let last = input["account_proof"].as_array().expect("proof").len() - 1;
    let node = input["account_proof"][last]
        .as_str()
        .expect("node")
        .to_string();
    let flipped = format!(
        "{}{}",
        &node[..node.len() - 2],
        if node.ends_with("00") { "01" } else { "00" }
    );
    input["account_proof"][last] = json!(flipped);
    let o = lab.ok(
        "evm.proof.verify",
        "chain-account-proof-tampered",
        input,
        &format!("{SRC} The last proof node was altered."),
    );
    assert_eq!(o["valid"], false);

    // An account that is not in the state: an exclusion proof, read as an empty account.
    let ghost = "0x000000000000000000000000000000000000dead";
    let gp = lab.chain.ok("eth_getProof", json!([ghost, [], number]));
    let input = json!({
        "proof_type": "account", "address": ghost, "root": state_root,
        "account_proof": gp["accountProof"],
        "account": { "nonce": "0", "balance": "0", "storage_hash": gp["storageHash"], "code_hash": gp["codeHash"] }
    });
    let o = lab.ok("evm.proof.verify", "chain-account-exclusion", input, SRC);
    assert_eq!(
        (o["valid"].as_bool(), o["account"]["exists"].as_bool()),
        (Some(true), Some(false))
    );

    // Storage proofs alone, against the storage root.
    let input = json!({
        "proof_type": "storage", "root": proof["storageHash"], "storage_proofs": storage_proofs(true)
    });
    let o = lab.ok(
        "evm.proof.verify",
        "chain-storage-proof-against-storage-root",
        input,
        SRC,
    );
    assert_eq!(o["valid"], true);

    // The generic trie proof: the account leaf under the state root.
    let input = json!({
        "proof_type": "trie", "root": state_root, "key": STORAGE, "hash_key": true,
        "proof": proof["accountProof"]
    });
    let o = lab.ok(
        "evm.proof.verify",
        "chain-trie-proof-reports-the-leaf",
        input.clone(),
        SRC,
    );
    assert_eq!(
        (o["valid"].as_bool(), o["trie"]["found"].as_bool()),
        (Some(true), Some(true))
    );
    let mut absent = input;
    absent["expect_absent"] = json!(true);
    let o = lab.ok(
        "evm.proof.verify",
        "chain-trie-proof-expected-absent-but-present",
        absent,
        &format!("{SRC} `expect_absent` was added."),
    );
    assert_eq!(
        (o["valid"].as_bool(), o["reason"].as_str()),
        (Some(false), Some("The key is in the trie."))
    );
}
