import { catalogStats, joinNames } from "./catalog-stats";

/** Questions shown on the home page and published as FAQPage data. Counts come from the catalog. */
export function homeFaq(): { question: string; answer: string }[] {
  const s = catalogStats();
  const liveNames = joinNames(s.liveChains.map((c) => c.name));
  const buildingNames = joinNames(s.buildingChains.map((c) => c.name));
  return [
    {
      question: "What is Snapfzz?",
      answer: "A set of small blockchain APIs. Each takes JSON and returns JSON: decode a transaction, encode a call, verify a signature, quote a swap. Agents reach them through MCP, and apps call them over HTTP.",
    },
    {
      question: "Which chains are live?",
      answer: `${liveNames}, with ${s.live} APIs. ${buildingNames} ${s.buildingChains.length === 1 ? "is" : "are"} in the catalog and not live yet.`,
    },
    {
      question: "Do you ever hold keys or funds?",
      answer: "No. We never accept, store or log private keys, seed phrases or mnemonics. APIs that build transactions return them unsigned, and you sign with your own wallet.",
    },
    {
      question: "What does a failed call cost?",
      answer: "Nothing. Credits are charged only when a call succeeds.",
    },
    {
      question: "How does my agent pay?",
      answer: "When credits run low, the agent gives you a payment link. You pay by card in one step, and the agent's next call works.",
    },
    {
      question: "How do agents connect?",
      answer: "Add the MCP server URL to Claude, Claude Code, ChatGPT, Codex or any MCP client. You sign in once and set a daily spend limit for that agent. You can also call the HTTP API with an API key.",
    },
    {
      question: "Where do I see uptime?",
      answer: "On the public status page at stats.uptimerobot.com/xfs3ddVM46. UptimeRobot checks the API, sign-in, billing, usage, MCP, containers, the site and the console every 5 minutes.",
    },
  ];
}
