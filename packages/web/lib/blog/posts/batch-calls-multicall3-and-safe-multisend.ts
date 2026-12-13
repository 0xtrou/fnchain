import { h2, json, p, pick, table, ul, clip } from "../build";
import type { Post } from "../types";
import { vec } from "../vectors";

const mc = vec("evm.tx.batch", "multicall3-aggregate3");
const mcv = vec("evm.tx.batch", "multicall3-aggregate3value");
const safe = vec("evm.tx.batch", "safe-multisend");
const short = (o: Record<string, unknown>) => ({ ...pick(o, ["to", "selector", "call_count", "value", "summary"]), calldata: clip(String(o.calldata), 74) });

export const post: Post = {
  slug: "batch-calls-multicall3-and-safe-multisend",
  title: "Batch calls with Multicall3 and Safe MultiSend",
  description: "Pack up to 256 calls into one unsigned transaction with evm.tx.batch. What Multicall3 aggregate3 and Safe multiSend do, and what to watch for.",
  summary:
    "evm.tx.batch packs up to 256 calls into calldata for Multicall3 aggregate3, aggregate3Value, or Safe multiSend. It returns unsigned calldata and the total value in wei. It does not sign, send or simulate anything.",
  date: "2026-11-25",
  category: "Guides",
  tags: ["evm.tx.batch", "Multicall3", "Safe", "transactions"],
  related: ["abi-encode-calldata", "why-every-api-returns-unsigned-transactions", "decode-an-evm-transaction"],
  sources: [
    { title: "Multicall3", url: "https://www.multicall3.com/" },
    { title: "Multicall3 source repository", url: "https://github.com/mds1/multicall3" },
    { title: "Safe MultiSend.sol", url: "https://github.com/safe-global/safe-smart-account/blob/main/contracts/libraries/MultiSend.sol" },
    { title: "Solidity ABI specification", url: "https://docs.soliditylang.org/en/latest/abi-spec.html" },
    { title: "Fnchain API reference: evm.tx.batch", url: "/docs/api/evm.tx.batch" },
  ],
  body: [
    h2("What does evm.tx.batch do?"),
    p("It takes a list of calls, each with a target `to`, optional `data` and optional `value` in wei, and packs them into the calldata of a single call. You choose the batch format with `format`:"),
    table(
      ["`format`", "Function", "Sent to"],
      ["`multicall3`", "`aggregate3`, or `aggregate3Value` when any call has a value", "The Multicall3 contract"],
      ["`safe_multisend`", "`multiSend(bytes)` with a packed transaction list", "A Safe's MultiSend contract, by delegatecall"],
    ),
    p("A batch has between 1 and 256 calls. The response is unsigned: calldata, the selector and the total value your transaction needs to carry."),
    h2("How does the Multicall3 format work?"),
    p("Multicall3 is a contract that runs a list of calls in order. `aggregate3` takes a list of `(target, allowFailure, callData)`. With `allow_failure` set on a call, a revert in that call does not revert the batch. Without it, one revert undoes everything."),
    p("The response includes the Multicall3 address in `to`. This request reads a token balance and a total supply in one call, and lets the second call fail:"),
    json(
      { format: mc.input.format, calls: [{ to: (mc.input.calls as { to: string }[])[0]?.to, data: clip(String((mc.input.calls as { data: string }[])[0]?.data), 30) }, "…second call with allow_failure: true"] },
      "Request (shortened)",
    ),
    json(short(mc.output), "Response (calldata shortened)"),
    p("`0x82ad56cb` is the selector of `aggregate3((address,bool,bytes)[])`."),
    h2("What changes when a call sends ether?"),
    p("Multicall3 has a second function for that, `aggregate3Value`, where each call also has a `value`. The API switches to it when any call has a `value` and sums the values:"),
    json(short(mcv.output), "Response (calldata shortened)"),
    p("The outer transaction has to carry that total, `1000000000000000000` wei in this example. The `value` field of the response is the number to use."),
    h2("How does the Safe format work?"),
    p("A Safe batches through its MultiSend contract. The argument is a packed list where each entry is the operation (1 byte), the target (20 bytes), the value (32 bytes), the data length (32 bytes) and the data. This API always uses the `CALL` operation."),
    json(short(safe.output), "Response for two calls (calldata shortened)"),
    p("There is no `to` in this response. A Safe executes `multiSend` on its MultiSend contract through a delegatecall, and which MultiSend contract to use depends on the Safe's version and chain. Check the deployment list in the Safe repository, then have the Safe execute a transaction to that address with this calldata."),
    h2("What should I watch for?"),
    ul(
      "With Multicall3, each target sees Multicall3 as `msg.sender`, not you. A call that depends on who the caller is, such as a transfer of tokens from your own balance, behaves differently than it would sent directly.",
      "With `allow_failure` unset, the whole batch is atomic: one revert reverts it all. With it set, you must read the results and handle partial failure yourself.",
      "The API does not simulate. It builds the bytes. Run the transaction through your own simulation or `eth_call` before signing.",
      "Gas grows with the number of calls. 256 is a limit on the input, not a promise that 256 calls fit in a block.",
    ),
    h2("Is Multicall3 on my network?"),
    p("Multicall3 is deployed at the same address, `0xcA11bde05977b3631167028862bE2a173976CA11`, on many networks. The API does not check that it exists on yours. Look your network up on [multicall3.com](https://www.multicall3.com/) before you send. The networks Fnchain serves are listed in [this post](/blog/the-evm-networks-fnchain-supports)."),
    h2("How do I build the calls?"),
    p("Use [`evm.calldata.encode`](/blog/abi-encode-calldata) to make the `data` for each call from JSON, then pass them here. To check the result before signing, send the batch calldata to [`evm.tx.decode`](/blog/decode-an-evm-transaction) with the Multicall3 ABI."),
    p("The input is validated: bad addresses, bad hex and a total value that does not fit in 256 bits are refused, and a failed call is free."),
    h2("In what order do the calls run?"),
    p("In the order you list them. A later call can depend on an earlier one, for example an approval followed by the call that spends it, as long as the sender of the batch is allowed to make both. With Multicall3 the caller seen by each target is the Multicall3 contract, so an approval has to come from an account that can approve on its own behalf. The API does not reorder or merge calls."),
  ],
};
