//! The chain networks a Worker may reach through `RPC_<NETWORK>` (L8).
//!
//! A network name comes from API input (`evm.sig.verify` takes `network`). It
//! is looked up in this list before it is turned into the name of a secret, so
//! a caller cannot pick another secret by spelling, and `evm:1`, `EVM-1` and
//! `evm.1` cannot all reach `RPC_EVM_1`. Add a network here when its node URL
//! is configured; a new chain adds its networks with its package (add-chain).

/// Networks a node URL may be configured for, as `<chain>:<id>`.
pub const NETWORKS: [&str; 16] = [
    "evm:1",
    "evm:10",
    "evm:56",
    "evm:100",
    "evm:137",
    "evm:324",
    "evm:8453",
    "evm:42161",
    "evm:43114",
    "evm:59144",
    "evm:81457",
    "evm:534352",
    "evm:11155111",
    "evm:84532",
    "evm:421614",
    "solana:mainnet",
];

/// Whether `network` is exactly one of [`NETWORKS`]. No case folding, no
/// trimming: the name is compared as sent.
pub fn is_allowed(network: &str) -> bool {
    NETWORKS.contains(&network)
}

/// The secret that holds the node URL: `evm:1` is `RPC_EVM_1`. `None` for a
/// network that is not in the list.
pub fn rpc_var(network: &str) -> Option<String> {
    is_allowed(network).then(|| format!("RPC_{}", network.to_ascii_uppercase().replace(':', "_")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_networks_map_to_a_secret() {
        assert_eq!(rpc_var("evm:1").as_deref(), Some("RPC_EVM_1"));
        assert_eq!(rpc_var("evm:8453").as_deref(), Some("RPC_EVM_8453"));
        assert_eq!(
            rpc_var("solana:mainnet").as_deref(),
            Some("RPC_SOLANA_MAINNET")
        );
        for bad in [
            "",
            "EVM:1",
            "evm:01",
            "evm-1",
            "evm.1",
            "evm:1 ",
            " evm:1",
            "evm:1\n",
            "evm:999999",
            "internal_secret",
            "../x",
            "evm:1:2",
            "solana:devnet",
            "solana:mainnet ",
            "evm:1/../../x",
        ] {
            assert_eq!(rpc_var(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_list_has_no_duplicates_and_maps_to_distinct_secrets() {
        let vars: std::collections::BTreeSet<String> =
            NETWORKS.iter().filter_map(|n| rpc_var(n)).collect();
        assert_eq!(vars.len(), NETWORKS.len());
        assert!(NETWORKS.iter().all(|n| {
            n.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == ':')
        }));
    }
}
