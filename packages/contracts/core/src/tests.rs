//! The package against the values that were hard-coded in fnchain-evm-core
//! before ADR-051, and against itself.

use super::evm::*;
use super::*;
use alloy_primitives::{U256, address, keccak256};

fn selector(sig: &str) -> [u8; 4] {
    let h = keccak256(sig.as_bytes());
    [h[0], h[1], h[2], h[3]]
}

fn func(c: &Contract, sig: &str) -> &'static Function {
    c.function(sig)
        .unwrap_or_else(|| panic!("{} has no {sig}", c.id))
}

#[test]
fn addresses_match_the_old_constants() {
    assert_eq!(
        MULTICALL3.everywhere,
        Some(address!("cA11bde05977b3631167028862bE2a173976CA11"))
    );
    assert_eq!(
        ENTRYPOINT_V0_6.everywhere,
        Some(address!("5FF137D4b0FDCD49DcA30c7CF57E578a026d2789"))
    );
    assert_eq!(
        ENTRYPOINT_V0_7.everywhere,
        Some(address!("0000000071727De22E5E9d8BAF0edAc6f37da032"))
    );
    let op = address!("420000000000000000000000000000000000000F");
    for c in ["10", "8453", "81457", "84532"] {
        assert_eq!(OP_GAS_PRICE_ORACLE.address(c), Some(op), "{c}");
    }
    assert_eq!(
        SCROLL_L1_GAS_PRICE_ORACLE.address("534352"),
        Some(address!("5300000000000000000000000000000000000002"))
    );
    let arb = address!("00000000000000000000000000000000000000C8");
    for c in ["42161", "421614"] {
        assert_eq!(ARBITRUM_NODE_INTERFACE.address(c), Some(arb), "{c}");
    }
    assert_eq!(OP_GAS_PRICE_ORACLE.address("1"), None);
    assert_eq!(MULTICALL3.address("1"), MULTICALL3.everywhere);
    assert_ne!(MULTICALL3.address("324"), MULTICALL3.everywhere);
}

#[test]
fn selectors_match_the_old_signatures() {
    for (c, sig) in [
        (&MULTICALL3, "aggregate3((address,bool,bytes)[])"),
        (
            &MULTICALL3,
            "aggregate3Value((address,bool,uint256,bytes)[])",
        ),
        (&SAFE_MULTISEND, "multiSend(bytes)"),
        (&ENTRYPOINT_V0_6, "getNonce(address,uint192)"),
        (&ENTRYPOINT_V0_7, "getNonce(address,uint192)"),
        (&OP_GAS_PRICE_ORACLE, "getL1Fee(bytes)"),
        (&SCROLL_L1_GAS_PRICE_ORACLE, "getL1Fee(bytes)"),
        (
            &ARBITRUM_NODE_INTERFACE,
            "gasEstimateL1Component(address,bool,bytes)",
        ),
        (&ERC1271, "isValidSignature(bytes32,bytes)"),
        (&ERC20, "transfer(address,uint256)"),
        (&ERC20, "approve(address,uint256)"),
        (&ERC20, "transferFrom(address,address,uint256)"),
    ] {
        assert_eq!(func(c, sig).selector, selector(sig), "{} {sig}", c.id);
    }
    // The EIP-1271 magic value that was hard-coded in sig.rs.
    assert_eq!(
        func(&ERC1271, "isValidSignature(bytes32,bytes)").selector,
        [0x16, 0x26, 0xba, 0x7e]
    );
    assert_eq!(
        func(&ERC20, "transfer(address,uint256)").selector,
        [0xa9, 0x05, 0x9c, 0xbb]
    );
}

#[test]
fn every_selector_and_topic_is_the_hash_of_its_signature() {
    for c in ALL {
        for f in c.functions {
            assert_eq!(
                f.selector,
                selector(f.signature),
                "{} {}",
                c.id,
                f.signature
            );
            let parsed: alloy_json_abi::Function = serde_json::from_str(f.json).expect("fragment");
            assert_eq!(parsed.signature(), f.signature);
        }
        for e in c.events {
            assert_eq!(
                e.topic,
                keccak256(e.signature.as_bytes()).0,
                "{}",
                e.signature
            );
        }
        for e in c.errors {
            assert_eq!(e.selector, selector(e.signature), "{}", e.signature);
        }
        let abi: alloy_json_abi::JsonAbi = serde_json::from_str(c.abi).expect("abi");
        assert_eq!(abi.functions().count(), c.functions.len(), "{}", c.id);
    }
}

#[test]
fn hook_flags_match_the_old_table_and_hooks_sol() {
    let old: [(&str, u16); 14] = [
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
    assert_eq!(UNISWAP_V4_HOOKS_PERMISSION_FLAGS, old);

    // Hooks.sol lists the Permissions fields and the *_FLAG constants in the same order.
    let src = include_str!("../../evm/uniswap-v4-hooks/source/Hooks.sol");
    let body = src
        .split("struct Permissions {")
        .nth(1)
        .and_then(|s| s.split('}').next())
        .expect("Permissions struct");
    let fields: Vec<&str> = body
        .lines()
        .filter_map(|l| l.trim().strip_prefix("bool "))
        .map(|l| l.trim_end_matches(';'))
        .collect();
    let bits: Vec<u16> = src
        .lines()
        .filter(|l| l.contains("_FLAG = 1 << "))
        .map(|l| {
            let n = l.rsplit("<< ").next().expect("shift").trim_end_matches(';');
            1u16 << n.trim().parse::<u16>().expect("bit")
        })
        .collect();
    let from_source: Vec<(&str, u16)> = fields.into_iter().zip(bits).collect();
    assert_eq!(from_source, old.to_vec());
}

#[test]
fn proxy_slots_are_their_preimage_hashes() {
    let old = [
        (
            "eip1967.implementation",
            "0x360894a13ba1a3210667c828492db98dca3e2076cc3735a920a3ca505d382bbc",
        ),
        (
            "eip1967.admin",
            "0xb53127684a568b3173ae13b9f8a6016e243e63b6e8ee1178d6a717850b5d6103",
        ),
        (
            "eip1967.beacon",
            "0xa3f0ad74e5423aebfd80d3ef4346578335a9a72aeaee59ff6cb3582b35133d50",
        ),
        (
            "eip1822.proxiable",
            "0xc5f16f0fcc639fa48a6947836d9850f504798523bf8c9a3a87d5876cf622bcf7",
        ),
    ];
    let got: Vec<(&str, &str)> = KNOWN_SLOTS.iter().map(|s| (s.name, s.slot)).collect();
    assert_eq!(got, old.to_vec());
    for s in KNOWN_SLOTS {
        let mut h = U256::from_be_bytes(keccak256(s.preimage.as_bytes()).0);
        if s.minus_one {
            h -= U256::from(1);
        }
        assert_eq!(format!("{h:#066x}"), s.slot, "{}", s.name);
    }
}

#[test]
fn known_signatures_keep_their_order_and_count() {
    assert_eq!(KNOWN_FUNCTIONS.len(), 53);
    assert_eq!(KNOWN_EVENTS.len(), 18);
    assert_eq!(KNOWN_FUNCTIONS[0].signature, "name()");
    assert_eq!(KNOWN_FUNCTIONS[52].signature, "withdraw(uint256)");
    assert_eq!(
        KNOWN_EVENTS[0].signature,
        "Transfer(address,address,uint256)"
    );
    assert_eq!(
        KNOWN_EVENTS[17].signature,
        "Withdraw(address,address,address,uint256,uint256)"
    );
}
