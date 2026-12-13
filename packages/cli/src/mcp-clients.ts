// How each MCP client adds the Fnchain server, for `fnchain mcp request <client>`. The CLI only prints
// these; it never writes another agent's config (ADR-036). Same commands as the site's /docs/mcp page.

export type Client = {
  id: string;
  name: string;
  /** Other words that pick this client. */
  aliases: string[];
  /** A command to run, when the client has one. */
  command?: (url: string) => string;
  /** The same with an API key header instead of OAuth (CI, servers). */
  keyCommand?: (url: string) => string;
  /** A config file and the JSON to put in it, when that is the way. */
  config?: { file: string; json: (url: string) => unknown };
  /** What to do after, or the steps when there is no command. */
  then: string;
};

const KEY = "$FNCHAIN_API_KEY";

export const CLIENTS: Client[] = [
  {
    id: "claude-code",
    name: "Claude Code",
    aliases: ["claude-code", "claudecode", "cc"],
    command: (u) => `claude mcp add --transport http fnchain ${u}`,
    keyCommand: (u) => `claude mcp add --transport http fnchain ${u} -H "Authorization: Bearer ${KEY}"`,
    then: "Run /mcp in Claude Code and choose fnchain to sign in.",
  },
  {
    id: "codex",
    name: "Codex",
    aliases: ["codex", "openai-codex"],
    command: (u) => `codex mcp add fnchain --url ${u} && codex mcp login fnchain`,
    keyCommand: (u) => `codex mcp add fnchain --url ${u} --bearer-token-env-var FNCHAIN_API_KEY`,
    then: "The login opens the sign-in in your browser.",
  },
  {
    id: "cursor",
    name: "Cursor",
    aliases: ["cursor", "grok-build", "grok"],
    config: { file: "~/.cursor/mcp.json (or .cursor/mcp.json in the project)", json: (u) => ({ mcpServers: { fnchain: { url: u } } }) },
    then: "Open Settings, MCP, and choose Needs login next to fnchain.",
  },
  {
    id: "gemini",
    name: "Gemini CLI",
    aliases: ["gemini", "gemini-cli"],
    command: (u) => `gemini mcp add --transport http fnchain ${u}`,
    keyCommand: (u) => `gemini mcp add --transport http fnchain ${u} -H "Authorization: Bearer ${KEY}"`,
    then: "Run /mcp auth fnchain in Gemini CLI.",
  },
  {
    id: "vscode",
    name: "VS Code (GitHub Copilot)",
    aliases: ["vscode", "vs-code", "code", "copilot"],
    command: (u) => `code --add-mcp '${JSON.stringify({ name: "fnchain", type: "http", url: u })}'`,
    then: "Start the server from the MCP list in VS Code and sign in when asked.",
  },
  {
    id: "opencode",
    name: "opencode",
    aliases: ["opencode"],
    command: (u) => `opencode mcp add fnchain --url ${u}`,
    then: "The sign-in opens on first use.",
  },
  {
    id: "droid",
    name: "Factory Droid",
    aliases: ["droid", "factory"],
    command: (u) => `droid mcp add fnchain ${u} --type http && droid mcp auth fnchain`,
    then: "The auth step opens the sign-in.",
  },
  {
    id: "amp",
    name: "Amp",
    aliases: ["amp"],
    command: (u) => `amp mcp add fnchain ${u}`,
    then: "The sign-in opens on first use.",
  },
  {
    id: "cline",
    name: "Cline",
    aliases: ["cline"],
    command: (u) => `cline mcp add fnchain ${u} --transport http`,
    then: "Choose Authorize in the MCP panel.",
  },
  {
    id: "claude",
    name: "Claude (web, desktop, mobile)",
    aliases: ["claude", "claude-desktop", "claude-ai"],
    then: "Settings, Connectors, Add custom connector: name Fnchain, URL above. Then choose Connect and sign in.",
  },
  {
    id: "chatgpt",
    name: "ChatGPT",
    aliases: ["chatgpt", "openai"],
    then: "Settings, Apps and connectors, turn on developer mode, then create a connector with the URL above and sign in.",
  },
];

export function findClient(name: string): Client | undefined {
  const n = name.trim().toLowerCase().replace(/\s+/g, "-");
  return CLIENTS.find((c) => c.id === n || c.aliases.includes(n));
}

/** One client's setup as data, for `--json` and for the text. */
export function setup(c: Client, url: string, withKey: boolean) {
  const command = withKey && c.keyCommand ? c.keyCommand(url) : c.command?.(url);
  const header = withKey && !c.keyCommand ? `Authorization: Bearer ${KEY}` : undefined;
  return {
    client: c.id,
    name: c.name,
    ...(command ? { command } : {}),
    ...(c.config ? { config_file: c.config.file, config: c.config.json(url) } : {}),
    ...(header ? { header } : {}),
    then: withKey && c.keyCommand ? "No sign-in needed: calls use the key in FNCHAIN_API_KEY." : c.then,
  };
}
