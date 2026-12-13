import { h2, json, ol, p, pick, ul, clip } from "../build";
import type { Post } from "../types";
import { failing, vec } from "../vectors";

const transfer = vec("evm.calldata.encode", "erc20-transfer-signature");
const router = vec("evm.calldata.encode", "router-swap-with-array");
const bad = failing("evm.calldata.encode", "amount-too-large");

export const post: Post = {
  slug: "abi-encode-calldata",
  title: "ABI-encode calldata from JSON",
  description: "Build EVM calldata from a function signature and JSON arguments with evm.calldata.encode. The ABI layout explained, with real examples. Tested examples.",
  summary:
    "evm.calldata.encode turns a function signature or JSON ABI plus JSON arguments into calldata, and returns the selector and canonical signature as well. The layout follows the Solidity contract ABI specification: a 4-byte selector, then 32-byte words for static types.",
  date: "2026-11-21",
  category: "Guides",
  tags: ["evm.calldata.encode", "ABI", "calldata"],
  related: ["decode-an-evm-transaction", "batch-calls-multicall3-and-safe-multisend", "rlp-explained"],
  sources: [
    { title: "Solidity contract ABI specification", url: "https://docs.soliditylang.org/en/latest/abi-spec.html" },
    { title: "ERC-20 token standard", url: "https://eips.ethereum.org/EIPS/eip-20" },
    { title: "Uniswap v2 router source: UniswapV2Router02.sol", url: "https://github.com/Uniswap/v2-periphery/blob/master/contracts/UniswapV2Router02.sol" },
    { title: "Fnchain API reference: evm.calldata.encode", url: "/docs/api/evm.calldata.encode" },
  ],
  body: [
    h2("What is calldata?"),
    p("Calldata is the byte string sent with a transaction to a contract. For a Solidity contract it follows the [contract ABI specification](https://docs.soliditylang.org/en/latest/abi-spec.html): four bytes that pick the function, then the arguments encoded in a fixed layout."),
    p("Building it by hand is error-prone. `evm.calldata.encode` does it from JSON, so an agent can prepare a call without an ABI library."),
    h2("How do I encode a call?"),
    p("Send a function signature and an array of arguments, one JSON value per input. Integers are strings, in decimal or `0x` hex. Addresses and bytes are `0x` hex. Booleans and strings are normal JSON. Tuples and arrays are JSON arrays."),
    json(transfer.input, "POST /v1/evm/calldata/encode"),
    json(transfer.output, "Response"),
    p("The response has the `calldata`, the `selector`, the canonical `signature` and a one-line `summary`. The call is 68 bytes: 4 for the selector and 32 each for the address and the amount."),
    h2("Where does the selector come from?"),
    p("The selector is the first four bytes of the Keccak-256 hash of the canonical signature, which is the function name plus the comma-separated parameter types with no spaces and no names. `transfer(address,uint256)` hashes to a selector starting `a9059cbb`, which is the one every ERC-20 token uses."),
    h2("What about arrays and dynamic types?"),
    p("Static values take one 32-byte word. Dynamic types, such as `address[]`, `bytes` and `string`, are encoded as an offset in the head and the data in the tail. This is the Uniswap v2 router call `swapExactTokensForTokens`, which has an array argument:"),
    json(router.input, "Request"),
    json({ ...pick(router.output, ["selector", "signature", "summary"]), calldata: clip(String(router.output.calldata), 138) }, "Response (calldata shortened)"),
    p("In the calldata, the third argument is `0xa0`. It is the offset to the array: 160 bytes after the start of the arguments, which is where the array begins. The array itself sits at the end, as a length of 2 followed by the two addresses. The router, not this API, decides what the call means. The API only encodes it."),
    h2("Can I use a full ABI instead of a signature?"),
    p("Yes. Send `abi` as a JSON ABI: an array, a single fragment or a compiler artifact with an `abi` key. If the ABI has more than one function, add `function` with the name, or the full signature when the name is overloaded. A human-readable form such as `function transfer(address to, uint256 amount)` also works in `signature`."),
    h2("What does it refuse?"),
    ul(
      "`evm.abi_args_mismatch`: the number or kind of arguments does not match the function.",
      "`evm.invalid_address`: an address is not 40 hex digits, or a mixed-case address fails its EIP-55 checksum.",
      "`evm.invalid_number`: a value does not fit its type. The test suite includes an integer that does not fit `uint8`.",
      "`evm.forbidden_secret`: a field has the shape of a private key. A 32-byte value in an address field is refused.",
    ),
    json({ signature: bad.input.signature, args: bad.input.args }, "A request that fails with " + bad.error),
    p("A failed call costs no credits."),
    h2("What do I do with the calldata?"),
    ol(
      "Put it in the `data` field of a transaction to the contract.",
      "Or pass it to [`evm.tx.batch`](/blog/batch-calls-multicall3-and-safe-multisend) as the `data` of one call in a batch.",
      "Or run it back through [`evm.tx.decode`](/blog/decode-an-evm-transaction) to check what you built.",
    ),
    p("The result is unsigned data. Fnchain never signs or sends it."),
    h2("What does each 32-byte word hold?"),
    p("Take the `transfer` call. The first four bytes are the selector `a9059cbb`. The next 32 bytes hold the address, left-padded with twelve zero bytes, so the 20-byte address ends the word. The last 32 bytes hold the amount as a big-endian integer: 1000 is `0x3e8`, so the word ends in `03e8`. That makes 4 + 32 + 32 = 68 bytes, the length in the response summary."),
    h2("What happens with dynamic types?"),
    p("A `bytes` or `string` argument is not placed in the head. The head holds an offset that points to where its length and content start, counted from the start of the arguments. The content is padded on the right to a multiple of 32 bytes. This is the layout in the Solidity ABI specification, and the reason a call with one dynamic argument is longer than the sum of its fields."),
  ],
};
