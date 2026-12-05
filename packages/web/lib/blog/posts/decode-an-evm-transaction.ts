import { code, h2, json, p, pick, table, ul, clip } from "../build";
import type { Post } from "../types";
import { vec } from "../vectors";
import { API_URL } from "../../site";

const tx = vec("evm.tx.decode", "eip1559-erc20-transfer");
const legacy = vec("evm.tx.decode", "legacy-eip155-spec-example");
const abiCall = vec("evm.tx.decode", "calldata-with-abi");
const l2 = vec("evm.tx.decode", "legacy-chain-8453-plain-transfer");
const t = tx.output.transaction as Record<string, unknown>;
const lt = legacy.output.transaction as { signature: { v: string } };
const l2t = l2.output.transaction as { chain_id: string; signature: { v: string; y_parity: number } };

export const post: Post = {
  slug: "decode-an-evm-transaction",
  title: "Decode an EVM transaction",
  description: "Turn a raw EVM transaction or calldata into JSON: type, sender, fees and the decoded call. How evm.tx.decode works, with a real request and response.",
  summary:
    "evm.tx.decode reads a signed raw transaction of any of five types, recovers the sender from the signature and decodes the call. Without an ABI it recognizes ERC-20 transfer, approve and transferFrom. With an ABI it decodes any function.",
  date: "2026-11-20",
  category: "Guides",
  tags: ["evm.tx.decode", "transactions", "calldata", "EIP-1559"],
  related: ["abi-encode-calldata", "rlp-explained", "the-evm-networks-snapfzz-supports"],
  sources: [
    { title: "ethereum.org: transactions", url: "https://ethereum.org/developers/docs/transactions/" },
    { title: "EIP-2718: typed transaction envelope", url: "https://eips.ethereum.org/EIPS/eip-2718" },
    { title: "EIP-155: simple replay attack protection", url: "https://eips.ethereum.org/EIPS/eip-155" },
    { title: "EIP-1559: fee market change", url: "https://eips.ethereum.org/EIPS/eip-1559" },
    { title: "Solidity ABI specification: function selector", url: "https://docs.soliditylang.org/en/latest/abi-spec.html#function-selector" },
    { title: "ERC-20 token standard", url: "https://eips.ethereum.org/EIPS/eip-20" },
    { title: "Snapfzz API reference: evm.tx.decode", url: "/docs/api/evm.tx.decode" },
  ],
  body: [
    h2("What does evm.tx.decode do?"),
    p("It takes a signed raw transaction, the hex string you get from `eth_getRawTransactionByHash` or from a signer, and returns JSON. The JSON has the transaction hash, the sender recovered from the signature, the fee fields, the access list and the decoded call. It also accepts bare calldata without a transaction around it."),
    p("The route is `POST /v1/evm/tx/decode`. It costs one instant-tier call, and a failed decode is not charged."),
    h2("Which transaction types does it read?"),
    table(
      ["Type", "`type` in the output", "Defined in"],
      ["Legacy", "`legacy`", "Original format, replay protection from EIP-155"],
      ["Access list", "`eip2930`", "EIP-2930 on the EIP-2718 envelope"],
      ["Dynamic fee", "`eip1559`", "EIP-1559"],
      ["Blob", "`eip4844`", "EIP-4844"],
      ["Set code", "`eip7702`", "EIP-7702"],
    ),
    p("Typed transactions start with one type byte, as [EIP-2718](https://eips.ethereum.org/EIPS/eip-2718) describes. The output reports it as `type_id`, with 0 for legacy."),
    h2("What does a request and response look like?"),
    p("This is an EIP-1559 transaction that calls `transfer` on a token contract. It is a golden vector, so the response is exactly what the release gate checks:"),
    code(`curl -s ${API_URL}/v1/evm/tx/decode \\\n  -H "Authorization: Bearer $SNAPFZZ_API_KEY" \\\n  -H "Content-Type: application/json" \\\n  -d '{"tx":"${clip(String(tx.input.tx), 40)}"}'`, { lang: "bash", title: "Request (transaction shortened)" }),
    json(
      {
        summary: tx.output.summary,
        call: tx.output.call,
        transaction: {
          ...pick(t, ["type", "type_id", "chain_id", "hash", "from", "to", "nonce", "gas_limit", "max_fee_per_gas", "max_priority_fee_per_gas", "value"]),
          data: clip(String(t.data), 74),
        },
      },
      "Response (some fields left out)",
    ),
    p("Integers come back as decimal strings, so a large `value` never loses precision in a JSON parser. Addresses use the mixed-case checksum from EIP-55."),
    h2("How is the sender found?"),
    p("A signed transaction does not contain the sender's address. The API recovers it from the signature and the signing hash, which is what a node does. That is why decoding also needs a valid signature: a signature that does not recover fails with `evm.invalid_signature`."),
    h2("What is in the v field?"),
    p(`The \`signature\` object has \`r\`, \`s\`, \`y_parity\` and \`v\` as it appears on the wire. For a legacy transaction with replay protection, v is \`chain_id * 2 + 35 + y_parity\`. The EIP-155 example transaction on chain 1 has v = ${lt.signature.v}. A legacy transaction on chain ${l2t.chain_id} with y_parity ${l2t.signature.y_parity} has v = ${l2t.signature.v}. For typed transactions v is just the parity.`),
    p("A legacy transaction signed without EIP-155 has no chain id, and the output leaves `chain_id` out."),
    h2("How does it decode the call?"),
    p("The first four bytes of calldata are the function selector, the start of the Keccak-256 hash of the function signature, as the Solidity ABI specification defines it. For `transfer(address,uint256)` the selector is `0xa9059cbb`. The rest is the arguments, each padded to 32 bytes."),
    p("A selector alone does not say which function it is, so the API needs the signature from somewhere:"),
    ul(
      "With no ABI, it recognizes only the ERC-20 functions `transfer`, `approve` and `transferFrom`. The output says `matched_by: \"erc20\"`.",
      "With an `abi`, a JSON ABI as an array, one fragment or a build artifact with an `abi` key, it decodes calls to any contract. The output says `matched_by: \"abi\"`.",
      "If the selector matches nothing, `args` is empty and the selector is still reported.",
    ),
    p("The API does not look selectors up in a public signature database. If you have the contract's ABI, send it. This example decodes calldata with an ABI and no transaction:"),
    json({ ...pick(abiCall.input, ["calldata"]), abi: "[ …the transfer fragment… ]" }, "Request"),
    json(abiCall.output, "Response"),
    h2("Which errors can it return?"),
    ul(
      "`evm.invalid_hex`: the input is not 0x-prefixed hex with an even number of digits.",
      "`evm.tx_decode_failed`: the bytes are not a valid transaction. Trailing bytes after the transaction are rejected.",
      "`evm.invalid_signature`: the signature does not recover a sender.",
      "`evm.invalid_abi` and `evm.calldata_decode_failed`: the ABI is malformed or the calldata does not match it.",
    ),
    p("Send exactly one of `tx` or `calldata`. Sending both is an input error."),
    h2("Does it need a node?"),
    p("No. Decoding is pure computation on the bytes you send, so it works the same for every chain. The chain id comes from the transaction itself. See [the EVM networks Snapfzz supports](/blog/the-evm-networks-snapfzz-supports)."),
    h2("What should an agent check in the result?"),
    p("The recipient `to`, the `value`, the decoded function and its arguments, and the `chain_id`. A transfer to the right token with the wrong recipient looks fine until you read the arguments. The `summary` line puts these in one sentence for the person to confirm before anything is signed."),
  ],
};
