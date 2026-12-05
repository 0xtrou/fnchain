export type Post = { slug: string; title: string; date: string; category: "Product" | "Engineering" | "Changelog"; summary: string; body: string[] };

export const posts: Post[] = [
  {
    slug: "introducing-the-snapfzz-mcp-server",
    title: "Introducing the Snapfzz MCP server",
    date: "2026-12-05",
    category: "Product",
    summary: "Connect Claude, ChatGPT, Codex or any MCP client with one URL. Your agent searches 99 blockchain APIs and calls the one it needs.",
    body: [
      "Add one URL to your agent. It signs in once, then searches the catalog in plain language and calls the API it needs.",
      "Every call is metered in credits and charged only when it succeeds. You see each call in the dashboard, and when credits run low your agent sends you a payment link.",
      "This post is a placeholder. The full write-up is coming.",
    ],
  },
  {
    slug: "why-every-api-returns-unsigned-transactions",
    title: "Why every API returns unsigned transactions",
    date: "2026-12-04",
    category: "Engineering",
    summary: "We never hold keys. Here is how build, optimize and fee APIs hand the signing step back to your wallet.",
    body: ["We never ask for, store or use private keys. APIs return unsigned transactions and your wallet signs them.", "This post is a placeholder. The full write-up is coming."],
  },
  {
    slug: "finding-the-right-api-from-a-sentence",
    title: "Finding the right API from a sentence",
    date: "2026-12-03",
    category: "Engineering",
    summary: "How search combines keyword ranking with multilingual embeddings so agents load three tools instead of 99.",
    body: ["Agents load three tools: search, describe and call. Search finds the API from a sentence.", "This post is a placeholder. The full write-up is coming."],
  },
  {
    slug: "december-2026",
    title: "December 2026",
    date: "2026-12-01",
    category: "Changelog",
    summary: "CLI, payment links in errors, daily spend limits per agent.",
    body: ["CLI, payment links in errors and daily spend limits per agent.", "This post is a placeholder. The full changelog is coming."],
  },
  {
    slug: "pay-per-call-with-x402",
    title: "Pay per call with x402",
    date: "2026-11-28",
    category: "Product",
    summary: "Agents without an account can pay in USDC for each call.",
    body: ["Agents without an account can pay in USDC for each call on instant and light APIs.", "This post is a placeholder. The full write-up is coming."],
  },
];

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
export function postDate(iso: string): string {
  const d = new Date(`${iso}T00:00:00Z`);
  return `${d.getUTCDate()} ${MONTHS[d.getUTCMonth()]} ${d.getUTCFullYear()}`;
}
