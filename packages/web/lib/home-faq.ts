import { catalogStats, joinNames } from "./catalog-stats";

/** Questions shown on the home page and published as FAQPage data. Counts come from the catalog. */
export function homeFaq(): { question: string; answer: string }[] {
  const s = catalogStats();
  const liveNames = joinNames(s.liveChains.map((c) => c.name));
  const buildingNames = joinNames(s.buildingChains.map((c) => c.name));
  return [
    {
      question: "What is Fnchain?",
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
      question: "Is there a hosted service?",
      answer: "No. Fnchain is open-source software under the MIT licence. You run it yourself on your own Cloudflare account, and on a VPS if you want the optional engine host. There are no sales and no support promise.",
    },
    {
      question: "What does a call cost?",
      answer: "Nothing to us. A self-hosted deployment runs with billing off by default, so every call is free and unmetered; your own Cloudflare usage is the only cost. Usage is still recorded so you can see it.",
    },
    {
      question: "How do agents connect?",
      answer: "Add your deployment's MCP server URL to Claude, Claude Code, ChatGPT, Codex or any MCP client. You sign in once and can set a daily limit for that agent. You can also call the HTTP API with an API key.",
    },
    {
      question: "How do I run it?",
      answer: "Clone the repository, copy deploy/example.json to deploy/local.json, fill in your Cloudflare resource ids and hosts, and run bun scripts/deploy.ts. The self-host guide in the repository walks through each step.",
    },
  ];
}
