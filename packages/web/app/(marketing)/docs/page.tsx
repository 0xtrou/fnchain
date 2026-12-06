import type { Metadata } from "next";
import { pageMetadata } from "@/lib/seo/metadata";
import Link from "next/link";
import { AgentTabs, type AgentTab } from "@/components/AgentTabs";
import { CopyButton } from "@/components/CopyButton";
import { DocsShell } from "@/components/DocsShell";
import { API_URL, MCP_URL } from "@/lib/site";
import { ProviderLogo } from "@/components/ProviderLogo";
import { McpfsSetup } from "@/components/McpfsSetup";

export const metadata: Metadata = pageMetadata({
  title: "Connect an agent",
  description: "Add the Snapfzz MCP server to Claude Code, Codex, ChatGPT and other MCP clients, or call the HTTP API with an API key.",
  path: "/docs",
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
  { name: "All agents", cmd: "npx snapfzz mcp install", note: "Finds the agents on this machine and adds the server to each." },
];

const oneClick = [
  { label: "Add to Claude", logo: "claude", note: "web, desktop, mobile", href: "https://claude.ai/customize/connectors?modal=add-custom-connector&connectorName=Snapfzz&connectorUrl=https%3A%2F%2Fmcp.snapfzz.com%2Fmcp" },
  { label: "Add to Grok Build", logo: "grok", note: "formerly Cursor", href: "cursor://anysphere.cursor-deeplink/mcp/install?name=snapfzz&config=eyJ1cmwiOiJodHRwczovL21jcC5zbmFwZnp6LmNvbS9tY3AifQ%3D%3D" },
  { label: "Add to VS Code", logo: "vscode", note: "Copilot", href: "https://vscode.dev/redirect?url=vscode%3Amcp%2Finstall%3F%257B%2522name%2522%253A%2522snapfzz%2522%252C%2522type%2522%253A%2522http%2522%252C%2522url%2522%253A%2522https%253A%252F%252Fmcp.snapfzz.com%252Fmcp%2522%257D" },
  { label: "Add to Goose", logo: "goose", note: "", href: "goose://extension?url=https%3A%2F%2Fmcp.snapfzz.com%2Fmcp&type=streamable_http&id=snapfzz&name=Snapfzz" },
];

const curl = `curl -s ${API_URL}/v1/evm/tx/decode \\
  -H "Authorization: Bearer $SNAPFZZ_API_KEY" \\
  -H "Content-Type: application/json" \\
  -d '{"tx":"0x02f8…"}'`;

export default function DocsPage() {
  return (
    <DocsShell
      active="/docs"
      toc={[
        { id: "url", label: "Server URL" },
        { id: "tools", label: "Tools" },
        { id: "one-click", label: "Add in one click" },
        { id: "command", label: "Add with a command" },
        { id: "api-key", label: "Use an API key instead" },
        { id: "cli", label: "CLI" },
        { id: "mcpfs", label: "Mount as a folder" },
        { id: "http", label: "HTTP and curl" },
      ]}
    >
      <div className="stack" style={{ gap: 10 }}>
        <span className="faint" style={{ fontSize: 13 }}>Get started</span>
        <h1 className="docs-h1">Connect an agent</h1>
        <p className="lead" style={{ fontSize: 17 }}>Add the Snapfzz MCP server to your agent. Sign in once in the browser and set a daily spend limit.</p>
      </div>

      <h2 id="url" className="docs-h2">Server URL</h2>
      <div className="row" style={{ gap: 8 }}>
        <input className="input mono" readOnly value={MCP_URL} aria-label="Server URL" style={{ height: 44 }} />
        <CopyButton text={MCP_URL} className="btn dark" style={{ height: 44 }} />
      </div>

      <h2 id="tools" className="docs-h2">Tools</h2>
      <p className="muted">The server has four tools. An agent finds what it needs, reads the schema and calls it.</p>
      <ol className="tool-list">
        <li><span className="mono">list_resources</span><span className="muted">Find resources by chain or topic.</span></li>
        <li><span className="mono">list_resource_actions</span><span className="muted">See what a resource can do.</span></li>
        <li><span className="mono">get_resource_action_schema</span><span className="muted">Read the input and output of an action.</span></li>
        <li><span className="mono">invoke_resource_action</span><span className="muted">Call it. Charged only when it succeeds.</span></li>
      </ol>

      <h2 id="one-click" className="docs-h2">Add in one click</h2>
      <div className="one-grid m-1col">
        {oneClick.map((o) => (
          <a key={o.label} className="one" href={o.href}>
            <span className="logo-tile">
              <ProviderLogo id={o.logo} size={18} />
            </span>
            {o.label}
            {o.note && <span className="faint" style={{ fontWeight: 400, marginLeft: "auto", fontSize: 13 }}>{o.note}</span>}
          </a>
        ))}
      </div>

      <h2 id="command" className="docs-h2">Add with a command</h2>
      <AgentTabs tabs={tabs} />
      <p className="muted">ChatGPT, Devin Desktop, Zed, Kiro and other apps: paste the server URL in the app&apos;s MCP settings. Sign-in opens on first use.</p>

      <h2 id="api-key" className="docs-h2">Use an API key instead</h2>
      <p className="muted">
        For CI or machines without a browser. Create a key under <Link href="/app/keys" style={{ textDecoration: "underline" }}>API keys</Link> and send it as a header.
      </p>
      <pre className="code">{`claude mcp add --transport http snapfzz \\\n  ${MCP_URL} \\\n  -H "Authorization: Bearer $SNAPFZZ_API_KEY"`}</pre>

      <h2 id="cli" className="docs-h2">CLI</h2>
      <p className="muted">The CLI installs the MCP server into every agent it finds on your machine.</p>
      <pre className="code">npx snapfzz mcp install</pre>

      <h2 id="mcpfs" className="docs-h2">
        Mount as a folder <span className="badge info" style={{ verticalAlign: "middle", marginLeft: 6 }}>Developer preview</span>
      </h2>
      <McpfsSetup />

      <h2 id="http" className="docs-h2">HTTP and curl</h2>
      <p className="muted">
        Every API is a plain JSON endpoint. Send your key as a bearer token. Responses carry <span className="mono">X-Request-Id</span>,{" "}
        <span className="mono">X-Credits-Used</span> and <span className="mono">X-Credits-Remaining</span>. A failed call is not charged.
      </p>
      <div className="code-wrap">
        <pre className="code">{curl}</pre>
        <CopyButton text={curl.replace(/\\\n\s+/g, " ")} className="btn sm code-copy" />
      </div>
      <p className="muted">
        Find routes in the <Link href="/docs/api" style={{ textDecoration: "underline" }}>API reference</Link> or the <Link href="/catalog" style={{ textDecoration: "underline" }}>catalog</Link>.
      </p>
    </DocsShell>
  );
}
