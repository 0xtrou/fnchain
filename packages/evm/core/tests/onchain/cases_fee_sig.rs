//! `evm.sig.verify` (EIP-1271) and `evm.fee.l2` against our wallet and oracle contracts.

use crate::{Lab, WALLET, call_data};
use alloy_primitives::{U256, eip191_hash_message};
use fnchain_evm_core::{abi, util};
use serde_json::{Value, json};

const MAGIC: &str = "0x1626ba7e00000000000000000000000000000000000000000000000000000000";
const WALLET_SRC: &str = "Wallet1271.sol (packages/evm/testdata/contracts) on a local anvil chain, owner = anvil dev account 0; signatures made with the node's personal_sign. The recorded eth_call answers are the node's.";
const ORACLE_SRC: &str = "L1FeeOracleMock.sol / NodeInterfaceMock.sol (packages/evm/testdata/contracts) on a local anvil chain; node answers recorded. Expected fees are computed in the test from the mock's formula.";

fn sign(lab: &Lab, message: &str, account: &str) -> String {
    lab.chain
        .ok(
            "personal_sign",
            json!([util::hex0x(message.as_bytes()), account]),
        )
        .as_str()
        .expect("signature")
        .to_string()
}

/// The 64-byte EIP-2098 form of a 65-byte signature.
fn compact(sig: &str) -> String {
    let b = util::hex_bytes("sig", sig).expect("hex");
    let parity = if b[64] >= 27 { b[64] - 27 } else { b[64] } & 1;
    let mut out = b[..64].to_vec();
    out[32] |= parity << 7;
    util::hex0x(&out)
}

pub fn run(lab: &Lab) {
    sig_cases(lab);
    fee_cases(lab);
}

fn sig_cases(lab: &Lab) {
    let msg = "Sign in to Fnchain";
    let digest = util::hex0x(eip191_hash_message(msg.as_bytes()).as_slice());
    let owner_sig = sign(lab, msg, &lab.accounts[0]);
    let other_sig = sign(lab, msg, &lab.accounts[1]);
    let owner = abi::checksum(&util::address("a", &lab.accounts[0]).expect("addr"));
    let other = abi::checksum(&util::address("a", &lab.accounts[1]).expect("addr"));
    let base = |sig: &str| json!({ "kind": "personal_message", "message": msg, "signature": sig, "address": WALLET, "network": "evm:1" });

    // The wallet's own answer, straight from the chain.
    let direct = |sig: &str| {
        lab.chain.call(
            "eth_call",
            json!([{ "to": WALLET, "data": call_data("isValidSignature(bytes32,bytes)", json!([digest, sig])) }, "latest"]),
        )
    };
    assert_eq!(direct(&owner_sig).expect("call"), MAGIC);

    let o = lab.ok(
        "evm.sig.verify",
        "chain-1271-wallet-accepts-its-owner",
        base(&owner_sig),
        WALLET_SRC,
    );
    assert_eq!(
        (
            o["valid"].as_bool(),
            o["scheme"].as_str(),
            o["signer"].as_str()
        ),
        (Some(true), Some("eip1271"), Some(owner.as_str()))
    );
    assert_eq!(o["hash"], digest);

    let o = lab.ok(
        "evm.sig.verify",
        "chain-1271-wallet-rejects-another-signer",
        base(&other_sig),
        WALLET_SRC,
    );
    assert_eq!(
        (o["valid"].as_bool(), o["signer"].as_str()),
        (Some(false), Some(other.as_str()))
    );
    assert_ne!(direct(&other_sig).expect("call"), MAGIC);

    // The wallet reverts on a 64-byte signature, which is "not valid", not an error.
    let short = compact(&owner_sig);
    assert!(
        direct(&short).is_err(),
        "the wallet must revert on a short signature"
    );
    let o = lab.ok(
        "evm.sig.verify",
        "chain-1271-wallet-reverts-on-a-compact-signature",
        base(&short),
        WALLET_SRC,
    );
    assert_eq!(o["valid"], false);

    // An owner signature checked against an EOA that is not the owner uses ecrecover only when there is no network.
    let mut eoa = base(&owner_sig);
    eoa["address"] = json!(lab.accounts[1]);
    let o = lab.ok("evm.sig.verify", "chain-1271-ecrecover-mismatch-asks-the-account", eoa, "A plain account has no code, so eth_call returns 0x and the signature is not accepted. Node answers recorded from a local anvil chain.");
    assert_eq!(o["valid"], false);
}

fn l1_fee(data: &[u8]) -> U256 {
    let gas: u64 = 188
        + data
            .iter()
            .map(|b| if *b == 0 { 4 } else { 16 })
            .sum::<u64>();
    U256::from(gas) * U256::from(30_000_000_000u64)
}

fn dec(v: &Value) -> U256 {
    v.as_str().expect("string").parse().expect("integer")
}

fn fee_cases(lab: &Lab) {
    let transfer = call_data(
        "transfer(address,uint256)",
        json!([lab.accounts[1], "1000000"]),
    );
    let data = util::hex_bytes("d", &transfer).expect("hex");
    let tx = format!("0x02e5{}", &transfer[2..]);
    let tx_bytes = util::hex_bytes("t", &tx).expect("hex");
    let price = U256::from_str_radix(
        lab.chain
            .ok("eth_gasPrice", json!([]))
            .as_str()
            .expect("s")
            .trim_start_matches("0x"),
        16,
    )
    .expect("price");
    let estimate = |from: Option<&str>| {
        let mut call = json!({ "to": lab.accounts[2].clone(), "data": transfer });
        if let Some(f) = from {
            call["from"] = json!(f);
        }
        let est = lab.chain.ok("eth_estimateGas", json!([call]));
        U256::from_str_radix(est.as_str().expect("s").trim_start_matches("0x"), 16).expect("gas")
    };
    let to = abi::checksum(&util::address("a", &lab.accounts[2]).expect("addr"));

    // OP stack, gas estimated by the node.
    let input = json!({ "network": "evm:10", "data": transfer, "to": to, "unsigned_tx": tx });
    let o = lab.ok(
        "evm.fee.l2",
        "chain-optimism-transfer-estimates-execution",
        input,
        ORACLE_SRC,
    );
    let gas = estimate(None);
    assert_eq!(dec(&o["l1_data_fee_wei"]), l1_fee(&tx_bytes));
    assert_eq!(dec(&o["l2_gas_price_wei"]), price);
    assert_eq!(dec(&o["l2_gas_limit"]), gas);
    assert_eq!(dec(&o["l2_execution_fee_wei"]), gas * price);
    assert_eq!(dec(&o["total_fee_wei"]), l1_fee(&tx_bytes) + gas * price);
    assert_eq!(
        (o["stack"].as_str(), o["includes_execution"].as_bool()),
        (Some("op_stack"), Some(true))
    );

    // Without `unsigned_tx` the calldata alone is priced.
    let input = json!({ "network": "evm:8453", "data": transfer, "gas_limit": "100000", "to": to });
    let o = lab.ok(
        "evm.fee.l2",
        "chain-base-known-gas-limit-prices-calldata",
        input,
        ORACLE_SRC,
    );
    assert_eq!(dec(&o["l1_data_fee_wei"]), l1_fee(&data));
    assert_eq!(
        dec(&o["l2_execution_fee_wei"]),
        U256::from(100_000u64) * price
    );

    // Scroll uses the same getL1Fee on its own oracle.
    let input = json!({ "network": "evm:534352", "data": transfer, "gas_limit": "21000" });
    let o = lab.ok("evm.fee.l2", "chain-scroll-oracle", input, ORACLE_SRC);
    assert_eq!(
        (o["stack"].as_str(), dec(&o["l1_data_fee_wei"])),
        (Some("scroll"), l1_fee(&data))
    );

    // Arbitrum: NodeInterface gives the L1 component in gas units.
    let units = U256::from(2000 + 3 * data.len() as u64);
    let base_fee = U256::from(100_000_000u64);
    let input =
        json!({ "network": "evm:42161", "data": transfer, "to": to, "from": lab.accounts[0] });
    let o = lab.ok(
        "evm.fee.l2",
        "chain-arbitrum-l1-component",
        input,
        ORACLE_SRC,
    );
    assert_eq!(dec(&o["l1_gas_units"]), units);
    assert_eq!(dec(&o["l1_data_fee_wei"]), units * base_fee);
    let gas = estimate(Some(&lab.accounts[0])) - units;
    assert_eq!(dec(&o["l2_gas_limit"]), gas);
    assert_eq!(o["stack"], "arbitrum");

    // A deployment on Arbitrum adds 500 units.
    let input = json!({ "network": "evm:42161", "data": "0x6000", "gas_limit": "1000000" });
    let o = lab.ok("evm.fee.l2", "chain-arbitrum-deployment", input, ORACLE_SRC);
    assert_eq!(dec(&o["l1_gas_units"]), U256::from(2000 + 3 * 2 + 500));

    // Nothing to estimate execution from: only the L1 fee.
    let input = json!({ "network": "evm:84532", "data": "0x" });
    let o = lab.ok(
        "evm.fee.l2",
        "chain-op-testnet-l1-fee-only",
        input,
        ORACLE_SRC,
    );
    assert_eq!(
        (o["includes_execution"].as_bool(), dec(&o["total_fee_wei"])),
        (Some(false), l1_fee(&[]))
    );
    assert!(o.get("l2_execution_fee_wei").is_none());
}
