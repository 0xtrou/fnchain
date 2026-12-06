import type { Metadata } from "next";
import Link from "next/link";
import { pageMetadata } from "@/lib/seo/metadata";
import { CopyButton } from "@/components/CopyButton";
import { DocsShell } from "@/components/DocsShell";
import { MCP_URL } from "@/lib/site";
import { InstallPrompt } from "@/components/InstallPrompt";

export const metadata: Metadata = pageMetadata({
  title: "Connect an agent",
  description: "Connect to Snapfzz with MCP, HTTP, mcpfs or the CLI.",
  path: "/docs",
});

const ways = [
  { href: "/docs/mcp", title: "MCP", badge: null, text: "Add the server to Claude, Codex, ChatGPT, VS Code and other agents. Sign in once in the browser." },
  { href: "/docs/cli", title: "CLI", badge: "Coming soon", text: "Sign in, search and call APIs from the terminal, and add the MCP server to every agent at once." },
  { href: "/docs/mcpfs", title: "mcpfs", badge: "Developer preview", text: "Mount Snapfzz as a read-only folder on Linux. Read API pages with cat, run tools as commands." },
  { href: "/docs/http", title: "HTTP", badge: null, text: "Call any API as a plain JSON endpoint with an API key. Works from any language." },
];

export default function DocsPage() {
  return (
    <DocsShell active="/docs">
      <div className="stack" style={{ gap: 10 }}>
        <span className="faint" style={{ fontSize: 13 }}>Get started</span>
        <h1 className="docs-h1">Connect an agent</h1>
        <p className="lead" style={{ fontSize: 17 }}>Choose how your agent or app connects. All options use the same APIs and credits.</p>
      </div>

      <InstallPrompt />

      <div className="way-grid m-1col">
        {ways.map((w) => (
          <Link key={w.href} href={w.href} className="way">
            <span className="way-title">
              {w.title}
              {w.badge && <span className={`badge${w.badge === "Developer preview" ? " info" : ""}`}>{w.badge}</span>}
            </span>
            <span className="muted">{w.text}</span>
          </Link>
        ))}
      </div>

      <h2 id="url" className="docs-h2">MCP server URL</h2>
      <div className="row" style={{ gap: 8 }}>
        <input className="input mono" readOnly value={MCP_URL} aria-label="Server URL" style={{ height: 44 }} />
        <CopyButton text={MCP_URL} className="btn dark" style={{ height: 44 }} />
      </div>
    </DocsShell>
  );
}
