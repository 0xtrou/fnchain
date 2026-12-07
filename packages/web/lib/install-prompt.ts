// The prompt a person pastes into their agent to add the Snapfzz MCP server (home hero, /docs, /docs/mcp).
// It names the exact commands for the common agents, the API-key route for machines without a browser,
// and llms.txt for everything else, so the agent does not have to guess (tests/agent-docs.test.ts).
import { MCP_URL, SITE_URL } from "@/lib/site";

export function installPrompt(mcpUrl: string = MCP_URL, site: string = SITE_URL): string {
  return [
    "Add the Snapfzz MCP server to this agent, then check that it works.",
    `- URL: ${mcpUrl} (name snapfzz, remote, streamable HTTP). Sign-in is OAuth in the browser; no API key needed.`,
    `- Claude Code: claude mcp add --transport http snapfzz ${mcpUrl}, then /mcp to sign in.`,
    `- Codex: codex mcp add snapfzz --url ${mcpUrl}, then codex mcp login snapfzz.`,
    `- Any other agent: use its own command or settings for a remote MCP server. Steps for each: ${site}/docs/mcp`,
    "- No browser on this machine (CI, a server): send the header Authorization: Bearer $SNAPFZZ_API_KEY instead of signing in. Keys: https://platform.snapfzz.com/app/keys",
    'Then start the sign-in so I can approve it, and call list_resources with a query such as "decode a transaction" to check the connection.',
    `How Snapfzz works (auth, errors, credits, versions, every API): ${site}/llms.txt`,
  ].join("\n");
}
