import type { Metadata } from "next";
import { pageMetadata } from "@/lib/seo/metadata";
import { DocsShell } from "@/components/DocsShell";
import { McpfsSetup } from "@/components/McpfsSetup";

export const metadata: Metadata = pageMetadata({
  title: "Mount as a folder (mcpfs)",
  description: "Mount the Snapfzz MCP server as a read-only folder on Linux with OpenAI's mcpfs.",
  path: "/docs/mcpfs",
});

export default function McpfsPage() {
  return (
    <DocsShell active="/docs/mcpfs">
      <div className="stack" style={{ gap: 10 }}>
        <span className="faint" style={{ fontSize: 13 }}>Connect</span>
        <h1 className="docs-h1">
          mcpfs <span className="badge info" style={{ verticalAlign: "middle", marginLeft: 6, fontSize: 13 }}>Developer preview</span>
        </h1>
        <p className="lead" style={{ fontSize: 17 }}>Mount Snapfzz as a read-only folder. Read API pages with cat and run tools as commands.</p>
      </div>
      <h2 id="setup" className="docs-h2">Set up</h2>
      <McpfsSetup />
    </DocsShell>
  );
}
