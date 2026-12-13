import { code, h2, json, p, ul } from "../build";
import type { Post } from "../types";
import { vec } from "../vectors";

const bal = vec("evm.storage.slot", "erc20-balance-of-owner");
const allow = vec("evm.storage.slot", "erc20-allowance-nested");
const arr = vec("evm.storage.slot", "dynamic-array-element");
const fixed = vec("evm.storage.slot", "fixed-array-element");

export const post: Post = {
  slug: "find-any-storage-slot",
  title: "Find any Solidity storage slot",
  description: "Compute the storage slot of a mapping entry, array element or struct member with evm.storage.slot, following the Solidity storage layout rules.",
  summary:
    "evm.storage.slot walks a path from a variable's declared slot through mapping keys, array indexes and struct members, and returns the slot to pass to eth_getStorageAt. It follows the Solidity storage layout: mappings hash the key with the slot, and dynamic arrays start at keccak256 of the slot.",
  date: "2026-11-23",
  category: "Guides",
  tags: ["evm.storage.slot", "Solidity", "storage layout"],
  related: ["decode-an-evm-transaction", "abi-encode-calldata"],
  sources: [
    { title: "Solidity docs: layout of state variables in storage", url: "https://docs.soliditylang.org/en/latest/internals/layout_in_storage.html" },
    { title: "Ethereum JSON-RPC: eth_getStorageAt", url: "https://ethereum.org/developers/docs/apis/json-rpc/#eth_getstorageat" },
    { title: "Fnchain API reference: evm.storage.slot", url: "/docs/api/evm.storage.slot" },
  ],
  body: [
    h2("Why compute a storage slot?"),
    p("A contract keeps its state in 32-byte slots. The JSON-RPC method `eth_getStorageAt` reads one slot of one contract, but it needs the slot number. For a plain variable that is its position in the source. For a mapping entry or an array element, the slot is a hash, and you have to compute it."),
    p("This is how you read a token balance when the contract has no getter, or check state in a fork or a test. `evm.storage.slot` does the arithmetic."),
    h2("What are the layout rules?"),
    p("They come from the [Solidity storage layout documentation](https://docs.soliditylang.org/en/latest/internals/layout_in_storage.html). The API implements these:"),
    ul(
      "Mapping: the value for key `k` of a mapping declared at slot `p` is at `keccak256(h(k) . p)`. For value types, `h(k)` is the key padded to 32 bytes. For `string` and `bytes` keys, the key is hashed as is, without padding.",
      "Dynamic array: the slot `p` holds the length, and the elements start at `keccak256(p)`. Element `i` is at `keccak256(p) + i * element_slots`.",
      "Fixed array: the elements are laid out from slot `p`, so element `i` is at `p + i * element_slots`.",
      "Struct: members follow in order, so a member is at the struct's slot plus its offset in slots.",
    ),
    h2("How do I ask for a slot?"),
    p("Send the declared slot as `base_slot` and a `path` of steps. Each step has an `op`: `mapping`, `dynamic_array`, `fixed_array` or `struct`. An empty path returns the base slot."),
    p("A token with `mapping(address => uint256) balances` declared at slot 0 keeps the balance of an address at this slot:"),
    json(bal.input, "POST /v1/evm/storage/slot"),
    json(bal.output, "Response"),
    p("Then you read it from a node. This call is yours, not Fnchain's: the API only computes the slot."),
    code(`eth_getStorageAt(<token address>, "${String(bal.output.slot)}", "latest")`, { lang: "text" }),
    h2("What about nested mappings?"),
    p("An allowance table, `mapping(address => mapping(address => uint256))` at slot 1, takes two mapping steps. The response lists the slot after every step, which helps when you debug a layout:"),
    json(allow.input, "Request"),
    json(allow.output, "Response"),
    h2("How do arrays work?"),
    p("For a `uint256[]` at slot 3, element 2 lives at `keccak256(3) + 2`:"),
    json({ request: arr.input, response: arr.output }),
    p("For a fixed array `uint256[4]` at slot 7, element 3 is simply slot 10, which is 0x0a:"),
    json({ request: fixed.input, response: fixed.output }),
    p("If an element is larger than one slot, such as a struct of three words, set `element_slots` on the step. The API refuses an index so large that `index * element_slots` overflows 256 bits."),
    h2("What does it not do?"),
    ul(
      "Packed variables. Several small values can share one slot, and the position inside the slot is a byte offset. This API returns slot numbers only. Get the byte offsets from the compiler's storage layout output.",
      "Reading the chain. It does not call a node and does not need a network. It never sees contract state.",
      "Finding the base slot. You get it from the source or from the compiler's storage layout. Upgradeable contracts and proxies may keep state at other locations, so check the layout of the contract you read.",
    ),
    h2("Which errors can it return?"),
    p("`evm.invalid_number` for a bad slot or index, `evm.invalid_hex` and `evm.invalid_address` for a bad key, `evm.invalid_abi` for an unknown key type, and `evm.forbidden_secret` if a field looks like a private key. A failed call costs no credits."),
    p("The call is an instant-tier call. It is deterministic, so you can cache the result for a given contract layout."),
    h2("Can I check a result by hand?"),
    p("Yes. For the balance example, concatenate the address left-padded to 32 bytes with the slot number, 0, padded to 32 bytes. That is 64 bytes. The Keccak-256 hash of them is the slot. The same rule applies at each level of a nested mapping, with the previous result as the new slot. The golden vectors for this API were cross-checked against an independent implementation, and each says so in its source field."),
  ],
};
