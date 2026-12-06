import type { Metadata } from "next";
import Link from "next/link";
import { pageMetadata } from "@/lib/seo/metadata";
import { DocsShell } from "@/components/DocsShell";
import { InstallPrompt } from "@/components/InstallPrompt";

export const metadata: Metadata = pageMetadata({
  title: "Connect an agent",
  description: "Connect to Snapfzz with MCP, HTTP, mcpfs or the CLI.",
  path: "/docs",
});

const ways = [
  { href: "/docs/mcp", title: "MCP", badge: null, best: "AI agents and chat apps", text: "Claude, Codex, ChatGPT, VS Code and other agents. Sign in once in the browser." },
  { href: "/docs/http", title: "HTTP", badge: null, best: "Backends, scripts and bots", text: "Call any API as a JSON endpoint with an API key, from any language." },
  { href: "/docs/mcpfs", title: "mcpfs", badge: "Developer preview", best: "Shell-based agents on Linux", text: "Mount Snapfzz as a read-only folder. API pages are files, tools are commands." },
  { href: "/docs/cli", title: "CLI", badge: "Coming soon", best: "Terminals and shell scripts", text: "Sign in, find and call APIs, and set up MCP in every agent at once." },
];

export default function DocsPage() {
  return (
    <DocsShell active="/docs" toc={[{ id: "quick", label: "Quick start" }, { id: "methods", label: "Choose a method" }]}>
      <div className="stack" style={{ gap: 10 }}>
        <span className="faint" style={{ fontSize: 13 }}>Get started</span>
        <h1 className="docs-h1">Connect an agent</h1>
        <p className="lead" style={{ fontSize: 17 }}>Choose how your agent or app connects. All options use the same APIs and credits.</p>
      </div>

      <h2 id="quick" className="docs-h2">Quick start</h2>
      <p className="muted">Paste this into your agent. It adds the MCP server, opens the sign-in and checks the connection.</p>
      <InstallPrompt />

      <h2 id="methods" className="docs-h2">Choose a method</h2>
      <p className="muted">All methods use the same APIs and credits. Pick the one that matches where your code runs.</p>
      <div className="way-grid m-1col">
        {ways.map((w) => (
          <Link key={w.href} href={w.href} className="way">
            <span className="way-title">
              {w.title}
              {w.badge && <span className={`badge${w.badge === "Developer preview" ? " info" : ""}`}>{w.badge}</span>}
            </span>
            <span style={{ fontSize: 13, fontWeight: 500 }}>Best for {w.best.toLowerCase()}</span>
            <span className="muted">{w.text}</span>
          </Link>
        ))}
      </div>
    </DocsShell>
  );
}
