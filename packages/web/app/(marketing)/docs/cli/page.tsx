import type { Metadata } from "next";
import Link from "next/link";
import { pageMetadata } from "@/lib/seo/metadata";
import { DocsShell } from "@/components/DocsShell";

export const metadata: Metadata = pageMetadata({
  title: "CLI",
  description: "The Snapfzz command-line tool: sign in, call APIs and add the MCP server to every agent on your machine.",
  path: "/docs/cli",
  noindex: true,
});

const commands: [string, string][] = [
  ["snapfzz login", "Sign in from the terminal."],
  ["snapfzz search <words>", "Find an API."],
  ["snapfzz describe <api-id>", "Show its input and output."],
  ["snapfzz call <api-id> <json>", "Call an API."],
  ["snapfzz usage", "See credits used and left."],
  ["snapfzz mcp install", "Add the MCP server to every agent it finds."],
];

export default function CliPage() {
  return (
    <DocsShell active="/docs/cli">
      <div className="stack" style={{ gap: 10 }}>
        <span className="faint" style={{ fontSize: 13 }}>Connect</span>
        <h1 className="docs-h1">
          CLI <span className="badge" style={{ verticalAlign: "middle", marginLeft: 6, fontSize: 13 }}>Coming soon</span>
        </h1>
        <p className="lead" style={{ fontSize: 17 }}>One command-line tool for people and scripts. Every command takes --json.</p>
      </div>
      <h2 id="commands" className="docs-h2">Commands</h2>
      <ol className="tool-list">
        {commands.map(([cmd, what]) => (
          <li key={cmd}><span className="mono">{cmd}</span><span className="muted">{what}</span></li>
        ))}
      </ol>
      <p className="muted">
        The CLI is not published yet. You can connect today with <Link href="/docs/mcp" style={{ textDecoration: "underline" }}>MCP</Link> or{" "}
        <Link href="/docs/http" style={{ textDecoration: "underline" }}>HTTP</Link>.
      </p>
    </DocsShell>
  );
}
