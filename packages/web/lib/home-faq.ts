import { catalogStats, countWord, joinNames } from "./catalog-stats";

/** Questions shown on the home page and published as FAQPage data. Counts come from the catalog. */
export function homeFaq(): { question: string; answer: string }[] {
  const s = catalogStats();
  const liveNames = joinNames(s.liveChains.map((c) => c.name));
  const buildingNames = joinNames(s.buildingChains.map((c) => c.name));
  return [
    {
      question: "What is Snapfzz?",
      answer: `Snapfzz is a set of ready-made blockchain APIs for developers and AI agents. Each API takes an input and returns an output, for example decoding a transaction or verifying a signature. ${s.live} are live today and ${s.planned} more are planned.`,
    },
    {
      question: "Which chains are supported?",
      answer: `${liveNames} ${s.liveChains.length === 1 ? "is" : "are"} live. ${buildingNames} ${s.buildingChains.length === 1 ? "is" : "are"} being added, which makes ${countWord(s.buildingChains.length)} more.`,
    },
    {
      question: "How do agents connect?",
      answer: "Add the Snapfzz MCP server URL to Claude, Claude Code, ChatGPT, Codex or any MCP client. You sign in once and set a daily spend limit for that agent. You can also call the HTTP API with an API key.",
    },
    {
      question: "Does Snapfzz hold private keys?",
      answer: "No. The APIs never accept, store or log private keys, seed phrases or mnemonics. APIs that build transactions return them unsigned, and you sign with your own wallet.",
    },
    {
      question: "What happens when a call fails?",
      answer: "Nothing is charged. Credits are taken only when a call succeeds.",
    },
  ];
}
