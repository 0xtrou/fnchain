import { CopyButton } from "@/components/CopyButton";
import { MCPFS_REPO, mcpfsSteps } from "@/lib/mcpfs";

/** mcpfs setup (ADR-034): one copyable code block per command. */
export function McpfsSetup() {
  return (
    <div className="stack" style={{ gap: 12 }}>
      <p className="muted">
        <a href={MCPFS_REPO} style={{ textDecoration: "underline" }}>mcpfs</a> mounts the MCP server as a read-only folder on Linux.
        Tools become commands, and API pages and the Snapfzz skill become files. It is a developer demo from OpenAI. Calls cost the
        same credits as any other call, and each call times out after 5 seconds.
      </p>
      {mcpfsSteps().map((s) => (
        <div key={s.label} className="stack" style={{ gap: 6 }}>
          <span style={{ fontSize: 13, fontWeight: 500 }}>{s.label}</span>
          <div className="code-wrap">
            <pre className="code">{s.cmd}</pre>
            <CopyButton text={s.cmd} className="btn sm code-copy" />
          </div>
        </div>
      ))}
    </div>
  );
}
