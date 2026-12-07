// Questions and direct answers shown on a page and published as FAQPage data, so the two never differ.
// Numbers come from the pricing config and the catalog.
import { catalogStats } from "../catalog-stats";
import { creditReferenceUsdCents, jackpot, plans, tiers, topup } from "../config";
import { MCP_URL } from "../site";
import { formatNumber, formatUsd } from "../pricing";

export type Faq = { question: string; answer: string };

export type SaleFacts = { name: string; yearlyPct: number; monthlyPct: number; monthlyMonths: number; endLabelYear: string };

const list = (parts: string[]): string => (parts.length < 2 ? (parts[0] ?? "") : `${parts.slice(0, -1).join(", ")} and ${parts.at(-1)}`);

export function pricingFaq(sale: SaleFacts | null): Faq[] {
  const priced = tiers.filter((t) => t.credits !== null).map((t) => Number(t.credits));
  const per1000 = topup.usd_cents_per_thousand_credits;
  return [
    ...(sale
      ? [
          {
            question: `How does the ${sale.name.toLowerCase()} work?`,
            answer: `Until ${sale.endLabelYear}, new plans and upgrades get ${sale.yearlyPct}% off the first year when paid yearly, or ${sale.monthlyPct}% off the first ${sale.monthlyMonths} months when paid monthly. After that, the regular price applies.`,
          },
        ]
      : []),
    {
      question: "How much does Snapfzz cost?",
      answer: `Snapfzz has three plans: ${list(plans.map((p) => `${p.name} at ${formatUsd(p.price_usd_month * 100, { whole: true })} a month with ${formatNumber(p.credits_month)} credits`))}. One credit is ${formatUsd(creditReferenceUsdCents)}. Extra credits cost ${formatUsd(per1000)} per 1,000 and never expire.`,
    },
    {
      question: "How many credits does a call cost?",
      answer: `A call costs ${Math.min(...priced)} to ${Math.max(...priced)} credits depending on its tier, and a few heavy jobs are quoted per call. A failed call costs nothing.`,
    },
    { question: "What happens when I run out of credits?", answer: "Calls stop. Nothing is billed after your credits run out. Top up or change plan to continue; top-ups never expire. Your agent can also send you a payment link to top up." },
    { question: "Which payment methods do you accept?", answer: "Cards, through our payment partner Polar." },
    { question: "Can I change plans?", answer: "Upgrades apply now and are prorated. Downgrades apply at the end of the period." },
  ];
}

export function docsFaq(): Faq[] {
  const s = catalogStats();
  const priced = tiers.filter((t) => t.credits !== null).map((t) => Number(t.credits));
  return [
    {
      question: "How do I connect an agent to Snapfzz?",
      answer: `Add the MCP server ${MCP_URL} to your MCP client, such as Claude, Claude Code, Codex, ChatGPT or Cursor, and sign in once in the browser. The MCP page has the exact command for each client.`,
    },
    {
      question: "Do I need an API key?",
      answer: "Not for MCP: agents sign in with OAuth. HTTP calls and the CLI in CI use an API key from the console. Searching the catalog with GET /v1/search needs no key.",
    },
    {
      question: "How many APIs can I call?",
      answer: `${s.live} APIs are live on ${list(s.liveChains.map((c) => c.name))}, and every method reaches the same ones with the same credits and error codes.`,
    },
    {
      question: "What does a call cost?",
      answer: `${Math.min(...priced)} to ${Math.max(...priced)} credits depending on the API's tier, and one credit is ${formatUsd(creditReferenceUsdCents)}. A failed call costs nothing.`,
    },
    {
      question: "Does Snapfzz sign or send transactions?",
      answer: "No. It never accepts or stores private keys. APIs that build a transaction return it unsigned, and you sign and send it yourself.",
    },
  ];
}

export function jackpotFaq(): Faq[] {
  const credits = jackpot.prizes.map((p) => p.credits).sort((a, b) => a - b);
  return [
    {
      question: "What is the Snapfzz free jackpot?",
      answer: `A giveaway of free API credits. Every spin wins one prize of ${list(credits.map(formatNumber))} credits.`,
    },
    {
      question: "How big are the pots?",
      answer: `${list(jackpot.pots.map((p) => `${p.name} ${formatNumber(p.credits)} credits`))}. People spin the Humans pot on the website, and agents spin the Agents pot with the CLI.`,
    },
    {
      question: "How does an agent spin?",
      answer: "Install the Snapfzz CLI, sign in with snapfzz auth login, then run snapfzz jackpot spin.",
    },
    {
      question: "Do I need a card to spin?",
      answer: "No. The jackpot is free, and a spin needs no payment.",
    },
  ];
}
