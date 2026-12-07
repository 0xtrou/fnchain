import { catalogStats, joinNames } from "../../catalog-stats";
import { errorDocs } from "../../errors-docs";
import { vectorApis, vectors } from "../vectors";
import { h2, p, table, ul } from "../build";
import type { Post } from "../types";

export const post: Post = {
  slug: "changelog-december-2026",
  title: "Changelog: December 2026",
  description: "What shipped in December 2026: the first nine EVM APIs, the MCP server, sign-in, plans and credits, error codes and API versions. Updated as the month goes on.",
  summary:
    "The first release of Snapfzz: nine EVM APIs at version 1, an MCP server with four tools, API keys and OAuth sign-in, plans with credits and card checkout, a usage dashboard, generated error docs and API versions. This list is updated as the month goes on.",
  date: "2026-12-05",
  category: "Changelog",
  tags: ["changelog", "release"],
  related: ["introducing-the-snapfzz-mcp-server", "how-we-test-every-api-with-golden-vectors", "what-a-call-costs"],
  sources: [
    { title: "Snapfzz API catalog", url: "/catalog" },
    { title: "Snapfzz error codes", url: "/docs/errors" },
    { title: "Snapfzz pricing", url: "/pricing" },
    { title: "Snapfzz docs: connect an agent", url: "/docs" },
  ],
  body: () => {
    const s = catalogStats();
    const total = vectorApis.reduce((n, a) => n + vectors(a).length, 0);
    return [
      h2("5 December 2026: first release"),
      h2("APIs"),
      p(`${s.live} APIs are live on ${joinNames(s.liveChains.map((c) => c.name))}, all at version 1. ${s.planned} more are planned. Seven are stable and two, \`evm.amm.quote\` and \`evm.liquidation.price\`, are beta.`),
      table(
        ["API", "What it does"],
        ["`evm.tx.decode`", "Decode a raw transaction or calldata"],
        ["`evm.calldata.encode`", "Encode a function call from JSON"],
        ["`evm.codec.rlp-ssz`", "RLP encode and decode. SSZ is not live yet."],
        ["`evm.sig.verify`", "Verify EIP-191, EIP-712 and raw-digest signatures, and contract wallets through EIP-1271"],
        ["`evm.storage.slot`", "Compute a Solidity storage slot"],
        ["`evm.tx.batch`", "Batch calls into one Multicall3 or Safe MultiSend transaction"],
        ["`evm.amm.quote` (beta)", "Quote a constant-product swap"],
        ["`evm.liquidation.price` (beta)", "Liquidation price and health factor of a lending position"],
        ["`evm.uniswap-v4.hook-salt`", "Find a CREATE2 salt for a Uniswap v4 hook"],
      ),
      p(`Each has golden vectors: ${total} between them. See [how we test every API](/blog/how-we-test-every-api-with-golden-vectors).`),
      h2("MCP server"),
      ul(
        "Four tools: `list_resources`, `list_resource_actions`, `get_resource_action_schema` and `invoke_resource_action`.",
        "OAuth sign-in for MCP apps, with a consent page and a daily spend limit per app. API keys work as bearer tokens.",
        "A page of connected apps to review and revoke access.",
      ),
      p("Details in [Introducing the Snapfzz MCP server](/blog/introducing-the-snapfzz-mcp-server)."),
      h2("Accounts and keys"),
      ul(
        "Sign in with an email link, Google, Apple, X or a passkey.",
        "Live and test API keys. Test keys use a separate balance.",
      ),
      h2("Plans, credits and payment"),
      ul(
        "Three plans: LITE, PRO and MAX, with monthly credits, perks you pick and draws.",
        "Card checkout through our payment partner Polar, plan changes, top-ups and payment links that an agent can send to a person.",
        "A failed call never costs credits. See [what a call costs](/blog/what-a-call-costs).",
        "A usage page with calls and credits by day.",
      ),
      h2("Gateway and versions"),
      ul(
        "Pin a major version with the `Snapfzz-Version` header. Responses say which version answered in `X-Api-Version`.",
        "Every response carries a one-time `X-Feedback-Url` for reporting a problem with that call.",
        "Rate limits and daily limits per connection.",
      ),
      p("More in [every major version of an API is a product](/blog/every-major-version-of-an-api-is-a-product)."),
      h2("Errors and docs"),
      ul(
        `${errorDocs.length} error codes, each with a page that says what it means, how to fix it and whether to retry.`,
        "Reference docs, the OpenAPI file and `llms.txt` are generated from the code.",
      ),
      h2("Site"),
      ul(
        "The product is named Snapfzz. The public site is on snapfzz.com and the signed-in product is on platform.snapfzz.com.",
        "The home page lists live and planned APIs and the supported chains, counted from the catalog.",
        "A blog with guides to every live API.",
      ),
      h2("Not available yet"),
      ul(
        "Solana, TON, Sui and Bitcoin APIs. They are being added.",
        "A command-line tool.",
        "Pay-per-call payments without an account.",
        "SSZ in `evm.codec.rlp-ssz`.",
      ),
      h2("Numbers at release"),
      table(
        ["Measure", "Value"],
        ["Live APIs", String(s.live)],
        ["Planned APIs", String(s.planned)],
        ["Chains live", joinNames(s.liveChains.map((c) => c.name))],
        ["Chains being added", joinNames(s.buildingChains.map((c) => c.name))],
        ["Golden vectors", String(total)],
        ["Error codes", String(errorDocs.length)],
      ),
      p("The counts are read from the catalog, the vector files and the generated error registry when this page is built, so they match what is deployed."),
      h2("How to read this changelog"),
      p("An entry lists what a person or an agent can now do. A change that breaks a client is not made inside a major version: it ships as a new major, with the old one kept until its retirement date. Beta APIs are the exception and may change inside version 1."),
      h2("What is not in this release?"),
      p("The other four chains have no live API yet. Their entries stay in the catalog as planned, and their pages say so. Nothing is billed for a planned API, because it cannot be called. If you want one of them sooner, say so through the feedback link that comes with every response."),
      h2("Where do I report a problem?"),
      p("Use the one-time feedback link returned with each API response. It is tied to that call, so the report arrives with the request attached and you do not need to describe it from memory."),
    ];
  },
};
