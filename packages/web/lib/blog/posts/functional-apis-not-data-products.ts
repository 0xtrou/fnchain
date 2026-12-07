import { catalogStats, joinNames } from "../../catalog-stats";
import { code, h2, p, table, ul } from "../build";
import type { Post } from "../types";

export const post: Post = {
  slug: "functional-apis-not-data-products",
  title: "Functional APIs, not data products",
  description: "Snapfzz sells functions: an input goes in, an output comes out. Here is what that rules out, what it allows, and why we chose it. No private keys, ever.",
  summary:
    "Every Snapfzz API is a stateless function with a clear input and output. We do not sell labels, risk scores or detection verdicts. That keeps every API testable with fixed vectors and makes its price depend on compute, not on a dataset.",
  date: "2026-11-17",
  category: "Product",
  tags: ["product", "functional APIs", "design"],
  related: ["how-we-test-every-api-with-golden-vectors", "why-every-api-returns-unsigned-transactions"],
  sources: [
    { title: "Snapfzz API catalog", url: "/catalog" },
    { title: "Snapfzz API reference", url: "/docs/api" },
    { title: "Solidity ABI specification", url: "https://docs.soliditylang.org/en/latest/abi-spec.html" },
  ],
  body: () => {
    const s = catalogStats();
    return [
      h2("What is a functional API?"),
      p("A functional API takes an input and returns an output. Nothing else changes. Send the same bytes to `evm.calldata.encode` twice and you get the same calldata twice, because the function is the [Solidity ABI encoding](https://docs.soliditylang.org/en/latest/abi-spec.html) and nothing more."),
      p("The shape is the same as converting a PDF to an image: you know what goes in, you know what comes out, and the work scales with compute and logic. That is the whole product idea."),
      h2("What does Snapfzz not sell?"),
      p("Early plans for the catalog included products that look useful: flagging poisoned addresses, labelling wallets, scoring tokens for risk, listing known drainers. We dropped all of them. They depend on years of collected labels and constant curation, and their output is an opinion, not a function of the input."),
      ul(
        "No detection or labelling: no address labels, clusters or drainer lists.",
        "No risk scores or verdicts on whether something is safe.",
        "No stored datasets. An API may read chain state through a node, but it does not sell a database.",
      ),
      p("This is a product decision, recorded as an architecture decision in the repository. A proposal for a detection product would need a new decision that replaces it."),
      h2("What do we get from the constraint?"),
      ul(
        "Every API can be tested with fixed vectors. A known input has a known output, taken from a specification or a reference implementation. See [how we test every API](/blog/how-we-test-every-api-with-golden-vectors).",
        "Deterministic output. A pure API returns byte-identical output for identical input, so results can be cached and compared.",
        "No dataset to curate. Nobody has to keep labels fresh for the output to stay correct.",
        "A fair price. Cost follows compute, so the price follows compute too.",
      ),
      h2("Where does the value come from, then?"),
      p("Three places: correctness across many protocols (decoders, quotes, transaction builders), compute you do not want to run yourself, and one consistent interface across chains."),
      p("Correctness is less boring than it sounds. A transaction decoder has to handle five transaction types. A signature check has to handle two signature lengths and contract wallets. A swap quote has to round exactly like the router does, or the number is wrong in the last digit and your slippage check fails."),
      h2("What is live and what is planned?"),
      p(`The catalog lists ${s.total} APIs. ${s.live} are live, all on ${joinNames(s.liveChains.map((c) => c.name))}. The other ${s.planned} are planned. An API counts as live when it has a released version in the catalog.`),
      table(
        ["Chain", "Live", "Planned"],
        ...s.chains.map((c) => [c.name, String(c.live), String(c.planned)]),
        ["Chain-agnostic", String(s.multi.live), String(s.multi.planned)],
      ),
      p("The planned APIs follow the same rule. Each one has a clear input and a clear output, and none of them needs a label database."),
      h2("Can a function read the chain?"),
      p("Yes. A function may call a node to do its job. `evm.sig.verify` asks a wallet contract whether it accepts a signature when you send a `network`. It still returns an answer derived from its input and the chain state you pointed it at. It does not return a judgement about the signer."),
      code(`POST /v1/evm/sig/verify\n{ "kind": "hash", "hash": "0x…", "signature": "0x…", "address": "0x…", "network": "evm:1" }`, { lang: "http" }),
      h2("How do I find out what an API does?"),
      p("Each API has a page in the [API reference](/docs/api) with its route and tier. The [catalog](/catalog) lists every API, live or planned, with its compute tier."),
    h2("How does this show up in the price?"),
    p("A call is priced by its compute tier, not by the value of an answer. A decoder and a swap quote cost the same because they do the same amount of work, and a search that tries thousands of hashes costs more. [What a call costs](/blog/what-a-call-costs) lists the tiers."),
    h2("What do we still not build?"),
    p("Anything that needs a judgement about an address or a person. Those answers depend on a data set that someone has to keep current and defend, and a wrong one harms a real user. A function of its inputs is either correct or it is a bug."),
    ];
  },
};
