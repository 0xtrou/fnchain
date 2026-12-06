import type { Metadata } from "next";
import Link from "next/link";
import { ConnectionsManager } from "@/components/ConnectionsManager";
import { withSession } from "@/lib/api";
import { OAUTH_SCOPES } from "@/lib/oauth";
import { now } from "@/lib/env";
import { MCP_URL } from "@/lib/site";
import { CopyButton } from "@/components/CopyButton";
import { McpfsSetup } from "@/components/McpfsSetup";

export const metadata: Metadata = { title: "Connected apps" };

export default async function ConnectionsPage() {
  const { connections } = await withSession((api, t) => api.listConnections(t), "/app/connections");
  const scopes = Object.fromEntries(OAUTH_SCOPES.map((s) => [s.id, s.label]));
  return (
    <>
      <div className="page-head">
        <div><h1>Connected apps</h1><p>Apps you approved with OAuth. Each has its own daily spend limit.</p></div>
        <Link className="btn sm" href="/docs">How to connect</Link>
      </div>
      <section className="card panel" style={{ padding: 20 }}>
        <h2>Server URL</h2>
        <div className="row" style={{ gap: 8 }}>
          <input className="input mono" readOnly value={MCP_URL} aria-label="Server URL" />
          <CopyButton text={MCP_URL} className="btn dark" style={{ height: 40 }} />
        </div>
        <p className="muted" style={{ fontSize: 13 }}>Paste it in the app&apos;s MCP settings. Sign-in opens on first use.</p>
      </section>
      <ConnectionsManager connections={connections} scopes={scopes} nowMs={now().getTime()} />
      <section className="card panel" style={{ padding: 20 }}>
        <div className="row" style={{ gap: 8, alignItems: "center", flexWrap: "wrap" }}>
          <h2>Mount as a folder</h2>
          <span className="badge info">Developer preview</span>
        </div>
        <details>
          <summary className="muted" style={{ cursor: "pointer", fontSize: 13 }}>Show the mcpfs setup for Linux</summary>
          <div style={{ marginTop: 12 }}><McpfsSetup /></div>
        </details>
      </section>
    </>
  );
}
