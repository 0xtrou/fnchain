// The prompt a person pastes into their agent to add the Snapfzz MCP server (home hero, /docs).
import { MCP_URL, SITE_URL } from "@/lib/site";

export function installPrompt(mcpUrl: string = MCP_URL, site: string = SITE_URL): string {
  return [
    "Add the Snapfzz MCP server to this agent.",
    `- URL: ${mcpUrl}`,
    "- Name: snapfzz",
    "- Transport: remote, streamable HTTP. Sign-in is OAuth in the browser, no API key needed.",
    `Use this agent's own command or settings for a remote MCP server. Setup for each agent is at ${site}/docs/mcp.`,
    "Then start the sign-in so I can approve it, and call list_resources to check the connection.",
  ].join("\n");
}
