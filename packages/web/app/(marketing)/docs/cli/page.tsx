import type { Metadata } from "next";
import Link from "next/link";
import { pageMetadata } from "@/lib/seo/metadata";
import { DocsShell } from "@/components/DocsShell";
import { DocsHead, RefTable, SetupFacts } from "@/components/docs/Setup";

export const metadata: Metadata = pageMetadata({
  title: "CLI",
  description: "The Snapfzz command-line tool: sign in, call APIs and add the MCP server to every agent on your machine.",
  path: "/docs/cli",
  noindex: true,
});

export default function CliPage() {
  return (
    <DocsShell
      active="/docs/cli"
      toc={[
        { id: "commands", label: "Planned commands" },
        { id: "today", label: "Connect today" },
      ]}
    >
      <DocsHead eyebrow="Connect" title="CLI" badge={{ label: "Coming soon" }}>
        One command-line tool to sign in, call APIs and set up MCP in every agent on your machine.
      </DocsHead>

      <SetupFacts
        items={[
          ["Best for", "Terminals and shell scripts"],
          ["Auth", "Browser sign-in or API key"],
          ["Output", "Text, or JSON with --json"],
          ["Status", "Not published yet"],
        ]}
      />

      <h2 id="commands" className="docs-h2">Planned commands</h2>
      <RefTable
        head={["Command", "What it is for"]}
        rows={[
          ["snapfzz login", "Sign in from the terminal."],
          ["snapfzz mcp install", "Add the MCP server to every agent it finds."],
          ["snapfzz search <words>", "Find an API."],
          ["snapfzz describe <api-id>", "Show an API's input and output."],
          ["snapfzz call <api-id> <json>", "Call an API."],
          ["snapfzz usage", "See credits used and left."],
        ]}
      />

      <h2 id="today" className="docs-h2">Connect today</h2>
      <p className="muted">
        Until the CLI is published, connect agents with <Link href="/docs/mcp" style={{ textDecoration: "underline" }}>MCP</Link> and your own code with{" "}
        <Link href="/docs/http" style={{ textDecoration: "underline" }}>HTTP</Link>.
      </p>
    </DocsShell>
  );
}
