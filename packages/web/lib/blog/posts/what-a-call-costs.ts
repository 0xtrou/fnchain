import { creditText, creditUsd, everyPlanCoversLiveApis, planFacts, tierFacts } from "../pricing-facts";
import { h2, p, table, ul } from "../build";
import type { Post } from "../types";

export const post: Post = {
  slug: "what-a-call-costs",
  title: "What a call costs: credits, tiers, free failures",
  description: "How Snapfzz prices a call: credits by compute tier, what a plan includes, and why a failed call never costs anything.",
  summary:
    "Each call costs credits set by its compute tier. Credits are charged only when a call succeeds: the gateway holds the price first, keeps it on a successful response and gives it back on any other. The numbers on this page are read from the pricing configuration.",
  date: "2026-12-03",
  category: "Product",
  tags: ["pricing", "credits", "billing"],
  related: ["errors-your-agent-can-act-on", "connect-claude-code-codex-chatgpt-and-other-mcp-clients"],
  sources: [
    { title: "Snapfzz pricing", url: "/pricing" },
    { title: "Snapfzz API catalog", url: "/catalog" },
    { title: "Snapfzz error: insufficient_credits", url: "/docs/errors/insufficient_credits" },
    { title: "Snapfzz error: spending_cap_reached", url: "/docs/errors/spending_cap_reached" },
  ],
  body: () => {
    const tiers = tierFacts();
    const plans = planFacts();
    const instant = tiers.find((t) => t.id === "instant");
    return [
      h2("How are calls priced?"),
      p(`Every API belongs to a compute tier, and a tier has a price in credits. A credit is worth ${creditUsd()} at list price. The tier follows the work an API does: a decoder that runs in milliseconds is in the instant tier, a search that tries thousands of hashes is in the light tier.`),
      table(
        ["Tier", "Credits per call", "List price per call", "Live APIs in the tier"],
        ...tiers.map((t) => [t.label, t.credits, t.quoted ? "Quoted per job" : t.usd, String(t.liveApis)]),
      ),
      p(`${tiers.filter((t) => t.liveApis === 0).map((t) => t.label).join(", ")} ${tiers.filter((t) => t.liveApis === 0).length === 1 ? "tier has" : "tiers have"} no live API yet. Their prices are in the configuration and apply when an API in them ships.`),
      p("The price belongs to a version of an API. Each major version has its own tier in the catalog, so a new version can be priced differently from the old one without surprising anyone who pinned the old one."),
      h2("What do the plans include?"),
      table(
        ["Plan", "Price", "Credits each month", "Instant calls each month", "Overage", "Tiers"],
        ...plans.map((x) => [x.name, x.price, x.credits, x.instantCalls, x.overage, x.tiers]),
      ),
      p(`The instant-call column is the monthly credits divided by ${instant ? creditText(Math.round(Number(instant.credits) * 1000)) : "the tier price"} credits per call. It is the most calls you could make if every call were in the instant tier. ${
        everyPlanCoversLiveApis()
          ? "Every live API is in a tier that all three plans allow."
          : "Some live APIs are in tiers that not every plan allows."
      } Heavier tiers are only on the plans that list them. See [pricing](/pricing) for perks, draws and the yearly option.`),
      h2("When is a call charged?"),
      p("Only when it succeeds. The gateway handles a request in this order:"),
      ul(
        "It checks the key and works out the price from the API version's tier.",
        "It reserves that many credits from the account.",
        "It sends the call to the API.",
        "On a 2xx answer it commits the credits. On any other answer, or if the API does not answer within 30 seconds, it releases them.",
      ),
      p("So a bad input, an unknown route, a missing version, a node that is down, and an internal error all cost nothing. Requests that fail before the account is known, such as a missing or invalid key, have no account to charge. Submitting feedback through a response's feedback URL is free as well."),
      h2("How do I see what I spent?"),
      p("Every response from the gateway carries `X-Request-Id`, `X-Credits-Used` and, once the account has been reached, `X-Credits-Remaining`. The dashboard shows usage by day. Because balances settle from raw per-request events, `X-Credits-Remaining` is approximate."),
      h2("What happens when credits run out?"),
      p("The next call fails with `insufficient_credits` and HTTP status 402. The error carries a `pay_url`. A person can open it to upgrade or top up in one step, and the next call works once the payment is done. An agent can hand the link to its user. See [errors your agent can act on](/blog/errors-your-agent-can-act-on)."),
      p("On a plan with overage, calls continue past the monthly credits at the overage rate, up to a spending cap you set. At the cap, calls fail with `spending_cap_reached`."),
      h2("Can I limit what an agent spends?"),
      p("Yes. When you connect an MCP app, you choose a daily spend limit for that app: $1, $5, $25 or no limit. Calls stop when the limit is reached, with the error `billing.daily_limit_reached`, which is retryable. You can change the limit later under connected apps."),
      h2("What do test keys cost?"),
      p("Test keys (`snapfzz_test_`) call the same APIs against a separate balance that is refilled every month. They do not touch your live credits."),
    ];
  },
};
