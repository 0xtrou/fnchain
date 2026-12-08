//! The full-text search over the generated `search.json`: recall for every
//! live API and local tool, natural requests, typos and plurals, paging and
//! the answer when nothing matches.

use snapfzz_agents_core::search::{Index, Query, text};

fn idx() -> &'static Index {
    Index::get()
}

fn find(q: &str) -> Vec<String> {
    let f = idx().search(&Query {
        text: q,
        limit: 100,
        ..Default::default()
    });
    f.all.iter().map(|h| h.doc.id.clone()).collect()
}

fn top(q: &str, n: usize) -> Vec<String> {
    find(q).into_iter().take(n).collect()
}

#[test]
fn the_index_holds_every_live_api_and_local_tool() {
    let mcp: serde_json::Value =
        serde_json::from_str(include_str!("../../../docs/generated/mcp.json")).unwrap();
    let live: Vec<String> = mcp["resources"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|r| r["actions"].as_array().unwrap().iter())
        .map(|a| a["api_id"].as_str().unwrap().to_string())
        .collect();
    assert!(!live.is_empty());
    for id in &live {
        assert!(
            idx().docs.iter().any(|d| &d.id == id && d.kind == "api"),
            "{id} is not indexed"
        );
    }
    assert!(idx().docs.iter().any(|d| d.kind == "local"));
}

#[test]
fn recall_is_complete_for_id_name_and_every_summary_word() {
    for d in &idx().docs {
        let by_id = find(&d.id);
        assert_eq!(
            by_id.first(),
            Some(&d.id),
            "id `{}` is not the first hit",
            d.id
        );
        assert!(
            find(&d.fields.name).contains(&d.id),
            "name of {} misses it",
            d.id
        );
        assert!(
            find(&d.summary).contains(&d.id),
            "summary of {} misses it",
            d.id
        );
        for w in text::words(&d.summary) {
            assert!(
                find(&w).contains(&d.id),
                "summary word `{w}` misses {}",
                d.id
            );
        }
        for w in text::words(&d.fields.name) {
            assert!(find(&w).contains(&d.id), "name word `{w}` misses {}", d.id);
        }
    }
}

#[test]
fn natural_requests_rank_the_right_api_in_the_top_three() {
    let cases = [
        ("decode this tx", "evm.tx.decode"),
        ("decode a raw ethereum transaction", "evm.tx.decode"),
        ("liquidation price", "evm.liquidation.price"),
        ("batch calls into one transaction", "evm.tx.batch"),
        ("multicall", "evm.tx.batch"),
        ("render a chart", "multi.chart.render"),
        ("candlestick image from ohlcv", "multi.chart.render"),
        ("quote a swap", "evm.amm.quote"),
        ("verify a signature", "evm.sig.verify"),
        ("encode a function call", "evm.calldata.encode"),
        ("compile solidity", "evm.source.compile"),
        ("storage slot of a mapping", "evm.storage.slot"),
        ("merkle airdrop proofs", "evm.merkle.distribution"),
        ("pdf invoice", "multi.invoice.render"),
        ("l2 gas fee", "evm.fee.l2"),
        ("erc-4337 user operation hash", "evm.aa.userop"),
        ("typescript client from abi", "evm.abi.sdk"),
        ("vanity address", "multi.vanity.address"),
        ("create2 salt", "evm.create2.salt"),
        ("uniswap v4 hook address", "evm.uniswap-v4.hook-salt"),
        ("simulate evm bytecode", "evm.vm.execute"),
        ("concentrated liquidity range", "evm.lp.optimize"),
    ];
    let mut misses = Vec::new();
    for (q, want) in cases {
        let got = top(q, 3);
        if !got.iter().any(|g| g == want) {
            misses.push(format!("{q:?}: want {want}, got {got:?}"));
        }
    }
    assert!(misses.is_empty(), "{}", misses.join("\n"));
}

#[test]
fn typos_plurals_case_and_accents() {
    for (q, want) in [
        ("liquidaton price", "evm.liquidation.price"),
        ("signatrue verify", "evm.sig.verify"),
        ("transactions decoding", "evm.tx.decode"),
        ("SIGNATURES", "evm.sig.verify"),
        ("décode transaction", "evm.tx.decode"),
        ("decomp", "evm.bytecode.decompile"),
        ("merkel distribution", "evm.merkle.distribution"),
        ("evm.tx.decode", "evm.tx.decode"),
        ("evm_tx_decode", "evm.tx.decode"),
    ] {
        let got = top(q, 3);
        assert!(
            got.iter().any(|g| g == want),
            "{q:?}: want {want}, got {got:?}"
        );
    }
}

#[test]
fn empty_and_star_list_everything_with_paging() {
    let n = idx().docs.len();
    for q in ["", "  ", "*"] {
        let f = idx().search(&Query {
            text: q,
            limit: 5,
            ..Default::default()
        });
        assert_eq!(f.total, n);
        assert_eq!(f.hits.len(), 5.min(n));
        assert_eq!(f.next_offset(), (n > 5).then_some(5));
        assert!(f.paging()["note"].is_string() || n <= 5);
    }
    let last = idx().search(&Query {
        text: "*",
        offset: n - 1,
        limit: 5,
        ..Default::default()
    });
    assert_eq!(last.hits.len(), 1);
    assert_eq!(last.next_offset(), None);
}

#[test]
fn broad_queries_are_paged_not_cut() {
    let f = idx().search(&Query {
        text: "evm",
        limit: 3,
        ..Default::default()
    });
    assert!(f.total > 3, "total {}", f.total);
    assert_eq!(f.hits.len(), 3);
    assert_eq!(f.all.len(), f.total);
    assert_eq!(f.next_offset(), Some(3));
}

#[test]
fn no_match_gives_suggestions_and_a_hint() {
    let f = idx().search(&Query {
        text: "decodd transacton zzqx",
        ..Default::default()
    });
    // Two words still match with one typo each.
    assert!(f.total > 0);
    let f = idx().search(&Query {
        text: "zzqxw",
        ..Default::default()
    });
    assert_eq!(f.total, 0);
    assert!(f.hint.as_deref().unwrap_or("").contains("Nothing matches"));
    // `"no"` is a stop word and 2-char tokens do not prefix-expand (`no*` -> node/nonce/not).
    let f = idx().search(&Query {
        text: "zzz_no_xyz",
        ..Default::default()
    });
    assert_eq!(f.total, 0);
    assert!(f.hint.as_deref().unwrap_or("").contains("Nothing matches"));
    for short in ["tx", "lp", "aa", "l2", "v4"] {
        assert!(
            !find(short).is_empty(),
            "exact 2-char token `{short}` should still match"
        );
    }
    let f = idx().search(&Query {
        text: "chrat",
        ..Default::default()
    });
    assert!(f.total > 0 || !f.suggestions.is_empty());
}

#[test]
fn chain_filter_takes_aliases_and_results_are_deterministic() {
    let eth = idx().search(&Query {
        text: "decode",
        chain: Some("Ethereum"),
        limit: 100,
        ..Default::default()
    });
    assert!(eth.total > 0);
    assert!(eth.all.iter().all(|h| h.doc.chain == "evm"));
    let local = idx().search(&Query {
        text: "salt",
        kind: Some("local"),
        limit: 100,
        ..Default::default()
    });
    assert!(local.all.iter().all(|h| h.doc.kind == "local"));
    assert_eq!(find("swap price quote"), find("swap price quote"));
    let unknown = idx().search(&Query {
        text: "decode",
        chain: Some("dogecoin"),
        ..Default::default()
    });
    assert_eq!(unknown.total, 0);
    assert!(unknown.hint.is_some());
}
