//! Words people use for a chain or an id part that the API text may not
//! contain. `fnchain-docs` writes them into each document's `tags` field, and
//! the chain filter accepts the aliases.

/// Chain id and the names people use for it.
pub const CHAIN_ALIASES: &[(&str, &[&str])] = &[
    (
        "evm",
        &[
            "ethereum", "eth", "evm", "erc", "l2", "base", "arbitrum", "optimism", "polygon", "bsc",
        ],
    ),
    ("solana", &["solana", "sol", "spl"]),
    ("ton", &["ton", "toncoin", "telegram"]),
    ("sui", &["sui", "move"]),
    ("bitcoin", &["bitcoin", "btc", "utxo", "psbt"]),
    ("multi", &["multi", "multichain", "chain", "any"]),
];

/// Short id parts and the words they stand for.
pub const EXPANSIONS: &[(&str, &str)] = &[
    ("tx", "transaction transactions"),
    ("sig", "signature signatures signed"),
    ("aa", "account abstraction erc 4337 smart account"),
    ("userop", "user operation useroperation bundler"),
    ("lp", "liquidity provider position range"),
    ("amm", "swap pool automated market maker dex"),
    ("bls", "bls12 381 signature aggregate"),
    ("abi", "contract interface abi"),
    ("pnl", "profit loss trade share"),
    ("rlp", "encoding serialization"),
    ("ssz", "encoding serialization consensus"),
    ("vm", "virtual machine simulate simulation run"),
    ("calldata", "call data function input"),
    ("natspec", "documentation comments doc"),
    ("merkle", "tree proof airdrop allowlist"),
    ("codec", "encode decode"),
    ("fee", "gas cost fees"),
    ("l2", "layer 2 rollup"),
    ("liquidation", "lending health factor collateral"),
    ("route", "router routing best price"),
    ("chart", "candles candlestick ohlcv graph plot"),
    ("flow", "money flow diagram transfers sankey"),
    ("card", "image share social png"),
    ("invoice", "bill pdf payment request"),
    ("receipt", "pdf proof of payment"),
    ("statement", "pdf monthly report"),
    ("diagram", "mermaid graph visual"),
    ("sdk", "typescript client codegen"),
    ("openapi", "rest swagger spec"),
    ("decompile", "disassemble reverse bytecode"),
    ("compile", "solc solidity vyper build"),
    ("storage", "slot layout state"),
    ("salt", "create2 create3 vanity mine address"),
    ("vanity", "custom pretty address prefix"),
    ("zk", "zero knowledge proof prover"),
    ("logs", "events log export dataset"),
    ("hook", "uniswap v4 hooks permissions"),
    ("batch", "multicall bundle many calls"),
    ("quote", "price estimate output amount"),
    ("verify", "check validate verification"),
    ("proof", "merkle patricia account storage"),
];

/// The chain id for a chain name or alias (`Ethereum` gives `evm`).
pub fn chain_id(name: &str) -> Option<&'static str> {
    let n = name.trim().to_ascii_lowercase();
    CHAIN_ALIASES
        .iter()
        .find(|(id, names)| *id == n || names.contains(&n.as_str()))
        .map(|(id, _)| *id)
}

/// Tag words for a document: chain aliases and the expansions of its id parts.
pub fn tags(id: &str, chain: &str) -> String {
    let mut out: Vec<&str> = CHAIN_ALIASES
        .iter()
        .filter(|(c, _)| *c == chain)
        .flat_map(|(_, names)| names.iter().copied())
        .collect();
    for part in id.split(['.', '-']) {
        if let Some((_, words)) = EXPANSIONS.iter().find(|(p, _)| *p == part) {
            out.push(words);
        }
    }
    out.join(" ")
}
