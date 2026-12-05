import { h2, json, ol, p, pick, ul, clip } from "../build";
import type { Post } from "../types";
import { failing, vec } from "../vectors";

const batch = vec("evm.tx.batch", "multicall3-aggregate3");
const secret = failing("evm.calldata.encode", "private-key-as-address");

export const post: Post = {
  slug: "why-every-api-returns-unsigned-transactions",
  title: "Why every API returns unsigned transactions",
  description: "Snapfzz never accepts, stores or logs private keys. APIs that build transactions return calldata and you sign it yourself. Here is how that works.",
  summary:
    "No Snapfzz endpoint accepts, generates, stores or logs a private key, seed phrase or mnemonic. Builders return unsigned calldata, and the request check refuses key-shaped input with the error evm.forbidden_secret. The platform does not broadcast transactions either.",
  date: "2026-11-18",
  category: "Engineering",
  tags: ["security", "non-custodial", "transactions"],
  related: ["functional-apis-not-data-products", "batch-calls-multicall3-and-safe-multisend", "errors-your-agent-can-act-on"],
  sources: [
    { title: "EIP-2718: typed transaction envelope", url: "https://eips.ethereum.org/EIPS/eip-2718" },
    { title: "Multicall3", url: "https://www.multicall3.com/" },
    { title: "ethereum.org: transactions", url: "https://ethereum.org/developers/docs/transactions/" },
    { title: "Snapfzz error: evm.forbidden_secret", url: "/docs/errors/evm.forbidden_secret" },
    { title: "Snapfzz API reference: evm.tx.batch", url: "/docs/api/evm.tx.batch" },
  ],
  body: [
    h2("Does Snapfzz ever see a private key?"),
    p("No, and the system is built so that it cannot. No endpoint accepts, generates, stores or logs a private key, a seed phrase or a mnemonic. An API that builds a transaction returns it unsigned. Signing happens on your side, with your wallet."),
    p("Holding keys or funds would turn a small API business into a custody business, with licensing duties and a much larger blast radius when something goes wrong. We chose to stay out of it."),
    h2("What does an unsigned transaction look like?"),
    p("It is the data a wallet needs to build and sign a transaction: the target contract, the calldata and the value. `evm.tx.batch` is the live example. It packs several calls into one Multicall3 call and returns this:"),
    json(
      {
        ...pick(batch.output, ["to", "selector", "call_count", "value", "summary"]),
        calldata: clip(String(batch.output.calldata), 74),
      },
      "Response of evm.tx.batch (calldata shortened)",
    ),
    p("Nothing in the response is secret and nothing in it is a signature. To use it you build a transaction with `to` as the recipient, the full `calldata` as data and `value` as the amount in wei. Then your wallet or signer adds the nonce, the gas settings and the signature, and you send it to a node."),
    h2("Who sends the transaction?"),
    p("You do. The platform does not broadcast transactions, and it never holds customer funds. Keeping the send step with you means a bug on our side cannot move your money."),
    h2("What if I send a key by mistake?"),
    p("Request validation looks for two shapes before an API does any work:"),
    ul(
      "A 32-byte hex value in a field that cannot be 32 bytes, such as an address or a signature. 32 bytes is the size of a private key.",
      "Text with the shape of a recovery phrase: 12 to 24 lowercase words, in a multiple of three, each three to eight letters.",
    ),
    p("Either one is refused with the error `evm.forbidden_secret`, HTTP status 403. The failed call costs no credits. This request is a golden vector that the test suite runs on every build:"),
    json(secret.input, "Request"),
    json({ error: { code: secret.error, type: "forbidden", message: "Input looks like a private key or recovery phrase", retryable: false } }, "Response (shortened)"),
    p("The check is a safety net, not a way to inspect data. It cannot tell a real key from 32 random bytes, so it refuses both. The [error page](/docs/errors/evm.forbidden_secret) says to move the funds if a real key was exposed."),
    h2("What does this cost us in features?"),
    p("Some convenience is out of scope: managed signing, relaying and broadcasting. If you want one call that builds and sends, Snapfzz is not it. If you want an agent that can prepare exactly the transaction you intend, and show it to you before anything is signed, this design helps. The agent only ever holds data that is safe to leak."),
    h2("What should an agent do with the result?"),
    ol(
      "Decode the unsigned transaction and check it says what the user asked for. `evm.tx.decode` does this for signed transactions and calldata.",
      "Show the summary to the person.",
      "Hand the transaction to a wallet that signs with the person's key.",
    ),
    p("Every response also carries a short `summary` string, so an agent can read the effect of a call without parsing the calldata."),
    h2("Why not accept a key when it would be easier?"),
    p("Because every place a key passes through is a place it can leak: request logs, error reports, support tickets, backups. A service that never receives keys cannot leak them, and does not need a policy for how long it keeps them. An agent that never holds one cannot be tricked into revealing it. The convenience of one-call signing is real, and we chose not to offer it."),
    h2("What does the person check before signing?"),
    p("The wallet shows the recipient, the amount and the network. Compare them with the `summary` from the decode API before approving. If they differ, do not sign: the transaction the agent prepared is not the one it described."),
  ],
};
