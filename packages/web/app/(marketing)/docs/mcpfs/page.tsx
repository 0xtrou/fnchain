import type { Metadata } from "next";
import { pageMetadata } from "@/lib/seo/metadata";
import Link from "next/link";
import { DocsShell } from "@/components/DocsShell";
import { McpfsSetup } from "@/components/McpfsSetup";
import { DocsHead, SetupFacts } from "@/components/docs/Setup";
import { MCPFS_REPO } from "@/lib/mcpfs";

export const metadata: Metadata = pageMetadata({
  title: "Mount as a folder (mcpfs)",
  description: "Mount the Snapfzz MCP server as a read-only folder on Linux with OpenAI's mcpfs.",
  path: "/docs/mcpfs",
});

export default function McpfsPage() {
  return (
    <DocsShell
      active="/docs/mcpfs"
      toc={[
        { id: "install", label: "1. Install mcpfs" },
        { id: "mount", label: "2. Mount Snapfzz" },
        { id: "explore", label: "3. Find and read APIs" },
        { id: "unmount", label: "4. Unmount" },
        { id: "limits", label: "Limits" },
      ]}
    >
      <DocsHead eyebrow="Connect" title="mcpfs" badge={{ label: "Developer preview", tone: "info" }}>
        Mount Snapfzz as a read-only folder for agents that work through a shell. API pages become files and tools become commands.
      </DocsHead>

      <SetupFacts
        items={[
          ["Best for", "Shell-based agents on Linux"],
          ["Auth", "API key"],
          ["Requires", "Linux, FUSE 3, Rust"],
          ["Maintained by", <a key="r" href={MCPFS_REPO} style={{ textDecoration: "underline" }}>OpenAI</a>],
        ]}
      />

      <McpfsSetup />

      <h2 id="limits" className="docs-h2">Limits</h2>
      <p className="muted">
        mcpfs is a developer demo, so it can change without notice. Each call times out after 5 seconds and uses the same credits as any other call. For production, use{" "}
        <Link href="/docs/mcp" style={{ textDecoration: "underline" }}>MCP</Link> or <Link href="/docs/http" style={{ textDecoration: "underline" }}>HTTP</Link>.
      </p>
    </DocsShell>
  );
}
