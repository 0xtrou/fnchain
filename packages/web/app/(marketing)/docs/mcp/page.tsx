import type { Metadata } from "next";
import { pageMetadata } from "@/lib/seo/metadata";
import Link from "next/link";
import { AgentTabs, type AgentTab } from "@/components/AgentTabs";
import { DocsShell } from "@/components/DocsShell";
import { MCP_URL } from "@/lib/site";
import { ProviderLogo } from "@/components/ProviderLogo";
import { InstallPrompt } from "@/components/InstallPrompt";
import { CodeBlock, DocsHead, RefTable, SetupFacts, Step } from "@/components/docs/Setup";

export const metadata: Metadata = pageMetadata({
  title: "Connect with MCP",
  description: "Add the Snapfzz MCP server to Claude, Claude Code, Codex, ChatGPT, VS Code and other MCP clients.",
  path: "/docs/mcp",
});

const u = MCP_URL;
const tabs: AgentTab[] = [
  { name: "Claude Code", cmd: `claude mcp add --transport http snapfzz ${u}`, note: "Then run /mcp to sign in." },
  { name: "Codex", cmd: `codex mcp add snapfzz --url ${u}\ncodex mcp login snapfzz`, note: "Works in the Codex CLI and IDE extension." },
  { name: "Gemini CLI", cmd: `gemini mcp add --transport http snapfzz ${u}`, note: "Then run /mcp auth snapfzz." },
  { name: "opencode", cmd: `opencode mcp add snapfzz --url ${u}`, note: "Sign-in opens on first use." },
  { name: "Droid", cmd: `droid mcp add snapfzz ${u} --type http\ndroid mcp auth snapfzz`, note: "Factory Droid CLI." },
  { name: "Amp", cmd: `amp mcp add snapfzz ${u}`, note: "Sign-in opens on first use." },
  { name: "Cline", cmd: `cline mcp add snapfzz ${u} --transport http`, note: "Then choose Authorize in the MCP panel." },
];

const oneClick = [
  { label: "Claude", logo: "claude", note: "Web, desktop and mobile", href: "https://claude.ai/customize/connectors?modal=add-custom-connector&connectorName=Snapfzz&connectorUrl=https%3A%2F%2Fmcp.snapfzz.com%2Fmcp" },
  { label: "Grok Build", logo: "grok", note: "Formerly Cursor", href: "cursor://anysphere.cursor-deeplink/mcp/install?name=snapfzz&config=eyJ1cmwiOiJodHRwczovL21jcC5zbmFwZnp6LmNvbS9tY3AifQ%3D%3D" },
  { label: "VS Code", logo: "vscode", note: "GitHub Copilot", href: "https://vscode.dev/redirect?url=vscode%3Amcp%2Finstall%3F%257B%2522name%2522%253A%2522snapfzz%2522%252C%2522type%2522%253A%2522http%2522%252C%2522url%2522%253A%2522https%253A%252F%252Fmcp.snapfzz.com%252Fmcp%2522%257D" },
  { label: "Goose", logo: "goose", note: "Desktop", href: "goose://extension?url=https%3A%2F%2Fmcp.snapfzz.com%2Fmcp&type=streamable_http&id=snapfzz&name=Snapfzz" },
];

const keyCmd = `claude mcp add --transport http snapfzz \\\n  ${MCP_URL} \\\n  -H "Authorization: Bearer $SNAPFZZ_API_KEY"`;

export default function McpPage() {
  return (
    <DocsShell
      active="/docs/mcp"
      toc={[
        { id: "add", label: "1. Add the server" },
        { id: "sign-in", label: "2. Sign in" },
        { id: "check", label: "3. Check the connection" },
        { id: "api-key", label: "Use an API key" },
        { id: "tools", label: "Tools reference" },
      ]}
    >
      <DocsHead eyebrow="Connect" title="MCP">
        Give an AI agent access to every Snapfzz API through one MCP server. The agent finds the API it needs, reads its schema and calls it.
      </DocsHead>

      <SetupFacts
        items={[
          ["Best for", "AI agents and chat apps"],
          ["Sign-in", "OAuth in the browser"],
          ["Server URL", <span key="u" className="mono" style={{ fontSize: 13 }}>{MCP_URL.split("/").map((part, i) => (i === 0 ? part : <span key={i}>/<wbr />{part}</span>))}</span>],
          ["Transport", "Streamable HTTP"],
        ]}
      />

      <div className="dsteps">
        <Step n={1} id="add" title="Add the server" purpose="Pick the way that matches your agent. The fastest is to paste the prompt below and let the agent set itself up.">
          <InstallPrompt />
          <h3 className="sub-h">One click</h3>
          <div className="one-grid m-1col">
            {oneClick.map((o) => (
              <a key={o.label} className="one" href={o.href}>
                <span className="logo-tile"><ProviderLogo id={o.logo} size={18} /></span>
                Add to {o.label}
                <span className="faint" style={{ fontWeight: 400, marginLeft: "auto", fontSize: 13 }}>{o.note}</span>
              </a>
            ))}
          </div>
          <h3 className="sub-h">Terminal agents</h3>
          <AgentTabs tabs={tabs} />
          <h3 className="sub-h">Other apps</h3>
          <p className="muted">ChatGPT, Devin Desktop, Zed, Kiro and other apps: add a remote MCP server in the app&apos;s settings with this URL.</p>
          <CodeBlock code={MCP_URL} />
        </Step>

        <Step n={2} id="sign-in" title="Sign in and set a limit" purpose="The first call opens Snapfzz in your browser. Approve the agent and set a daily credit limit for it. You can change the limit or remove the agent later.">
          <p className="muted">
            Connected agents are listed under <Link href="/app/connections" style={{ textDecoration: "underline" }}>Connections</Link>.
          </p>
        </Step>

        <Step n={3} id="check" title="Check the connection" purpose="Ask the agent to list what it can do. A list of chains and topics means the connection works.">
          <CodeBlock code="List the Snapfzz resources you can use." />
        </Step>
      </div>

      <h2 id="api-key" className="docs-h2">Use an API key</h2>
      <p className="muted">
        For CI and servers that cannot open a browser. Create a key under <Link href="/app/keys" style={{ textDecoration: "underline" }}>API keys</Link> and send it as a header instead of signing in.
      </p>
      <CodeBlock code={keyCmd} copy={keyCmd.replace(/\\\n\s+/g, " ")} />

      <h2 id="tools" className="docs-h2">Tools reference</h2>
      <p className="muted">The server has four tools. Agents use them in this order.</p>
      <RefTable
        head={["Tool", "What it does"]}
        rows={[
          ["list_resources", "Full-text search over every live API with a query (ids, names, descriptions, input fields, chain names; plurals and typos are fine), or every resource without it. Paged, with a total."],
          ["list_resource_actions", "Lists what a resource can do, with credits and versions."],
          ["get_resource_action_schema", "Returns the input and output schema of an action and a tested example."],
          ["invoke_resource_action", "Calls the action. Uses credits only when it succeeds. Errors carry the code, the field, a fix and the docs link."],
        ]}
      />
    </DocsShell>
  );
}
