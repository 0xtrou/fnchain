import { code, h2, p, table, ul } from "../build";
import type { Post } from "../types";
import { evmMainnets, evmNetworks, evmTestnets, networkKey } from "../../networks";
import { catalogStats } from "../../catalog-stats";

export const post: Post = {
  slug: "the-evm-networks-fnchain-supports",
  title: "The EVM networks Fnchain supports",
  description: "The EVM networks Fnchain accepts, with chain ids, and which APIs need a node. Most live APIs do their work on the data you send. Chain ids included.",
  summary:
    "Fnchain accepts twelve EVM mainnets and three test networks, written as evm:<chain id>. Only evm.sig.verify needs a node, and only for EIP-1271 checks on contract wallets. Decoding, encoding and math APIs work on the data you send, on any chain.",
  date: "2026-11-29",
  category: "Guides",
  tags: ["networks", "chain ids", "EVM", "evm.sig.verify"],
  related: ["verify-ethereum-signatures", "decode-an-evm-transaction", "batch-calls-multicall3-and-safe-multisend"],
  sources: [
    { title: "EIP-155: chain id and replay protection", url: "https://eips.ethereum.org/EIPS/eip-155" },
    { title: "Ethereum Lists: chains registry", url: "https://github.com/ethereum-lists/chains" },
    { title: "Chainlist", url: "https://chainlist.org/" },
    { title: "Fnchain API reference: evm.sig.verify", url: "/docs/api/evm.sig.verify" },
  ],
  body: () => {
    const live = catalogStats().liveIds;
    return [
      h2("Which EVM networks does Fnchain support?"),
      p(`${evmMainnets.length} mainnets and ${evmTestnets.length} test networks. A network is written as \`evm:\` followed by its chain id, for example \`evm:8453\` for Base. The chain id is the number defined for replay protection in [EIP-155](https://eips.ethereum.org/EIPS/eip-155).`),
      table(["Network", "Chain id", "Value of `network`", "Type"], ...evmNetworks.map((n) => [n.name, String(n.id), `\`${networkKey(n)}\``, n.testnet ? "Test network" : "Mainnet"])),
      p("The list is kept in one place in the code and a test checks that the site and the Worker agree. The chain ids come from the public [chain registry](https://github.com/ethereum-lists/chains)."),
      h2("When does an API need a network?"),
      p(`Of the ${live.length} live APIs, one reads chain state. The rest compute on what you send:`),
      table(
        ["API", "Needs a node?", "Why"],
        ["`evm.tx.decode`", "No", "Reads bytes. The chain id comes from the transaction."],
        ["`evm.calldata.encode`", "No", "ABI encoding of the arguments you send."],
        ["`evm.codec.rlp-ssz`", "No", "RLP encoding and decoding."],
        ["`evm.storage.slot`", "No", "Computes a slot. You read it from your own node."],
        ["`evm.tx.batch`", "No", "Packs calls. It does not check what is deployed on a chain."],
        ["`evm.amm.quote`", "No", "Math on the reserves you send."],
        ["`evm.liquidation.price`", "No", "Math on the position you send."],
        ["`evm.uniswap-v4.hook-salt`", "No", "CREATE2 arithmetic on the hash you send."],
        ["`evm.sig.verify`", "Only for contract wallets", "Calls `isValidSignature` (EIP-1271) when you send `network`."],
      ),
      p("So for most calls you do not pick a network at all. A transaction from any EVM chain decodes the same way, including chains that are not on this list."),
      h2("How strict is the network value?"),
      p("It is compared exactly as sent. `evm:1` works. `EVM:1`, `evm:01`, `evm-1`, `evm:1 ` and `evm.1` do not. A value that is not in the list is an input error. The strict match is on purpose: the name is turned into the name of a node setting, and exact matching means a caller cannot choose a different setting by spelling."),
      code(`{ "kind": "hash", "hash": "0x…", "signature": "0x…", "address": "0x…", "network": "evm:8453" }`, { lang: "json", title: "Request body of evm.sig.verify on Base" }),
      h2("What about chains that are not on the list?"),
      ul(
        "Decoding, encoding, codecs and the math APIs still work. They never ask for a network.",
        "`evm.sig.verify` can still check ordinary signatures from any account. Only the EIP-1271 check needs a listed network.",
        "A new network is added to the list when its node is configured. Every API response carries a one-time feedback URL, and a request for a network can go there.",
      ),
      h2("What do the other chains look like?"),
      p("Solana, TON, Sui and Bitcoin are being added as separate chain modules. Their networks will be listed when their APIs are live. The home page shows the current count."),
      h2("Do test keys use test networks?"),
      p("No, the two are separate. A test API key (`fnchain_test_`) has its own monthly balance and calls the same APIs. The `network` value says which chain a node call goes to. See [what a call costs](/blog/what-a-call-costs)."),
      h2("What is a chain id?"),
      p("A chain id is a number that identifies one network. Transactions can include it so that a signature made for one network is not valid on another. That is the replay protection in EIP-155. The `chain_id` field in the output of `evm.tx.decode` is this number, read from the signed transaction."),
      h2("How does a chain id relate to the network value?"),
      p("They carry the same number. The `network` value is the chain id with `evm:` in front, so the network of a transaction with `chain_id` 8453 is `evm:8453`. If you decoded a transaction and need to verify a contract-wallet signature on the same chain, build the value that way."),
    ];
  },
};
