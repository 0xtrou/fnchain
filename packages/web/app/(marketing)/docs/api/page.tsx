import type { Metadata } from "next";
import Link from "next/link";
import { CHAIN_ORDER, catalogStats } from "@/lib/catalog-stats";
import { pageMetadata } from "@/lib/seo/metadata";
import { DocsShell } from "@/components/DocsShell";
import { catalog } from "@/lib/config";
import { chainName, groupName } from "@/lib/labels";

const stats = catalogStats();
const live = new Set(stats.liveIds);
const CHAINS = [...CHAIN_ORDER, "multi"];

export const metadata: Metadata = pageMetadata({
  title: "API reference",
  description: `${stats.live} live APIs and ${stats.planned} planned, by chain. Live APIs have a schema and a test request.`,
  path: "/docs/api",
});

export default function ApiIndex() {
  return (
    <DocsShell active="/docs/api">
      <div className="stack" style={{ gap: 10 }}>
        <span className="faint" style={{ fontSize: 13 }}>API reference</span>
        <h1 className="docs-h1">All APIs</h1>
        <p className="lead" style={{ fontSize: 17 }}>{stats.live} live and {stats.planned} planned APIs, by chain.</p>
      </div>
      {CHAINS.map((c) => {
        const list = catalog.filter((a) => a.chain === c).sort((a, b) => Number(live.has(b.id)) - Number(live.has(a.id)) || a.id.localeCompare(b.id));
        if (!list.length) return null;
        const liveCount = list.filter((a) => live.has(a.id)).length;
        return (
          <section key={c} className="stack" style={{ gap: 8 }}>
            <h2 className="docs-h2" id={c}>
              {chainName(c)} <span className="faint" style={{ fontSize: 14, fontWeight: 400 }}>{liveCount} live · {list.length - liveCount} planned</span>
            </h2>
            <ul className="api-list">
              {list.map((a) => (
                <li key={a.id}>
                  <Link href={`/docs/api/${a.id}`} className="mono">{a.id}</Link>
                  <span className="api-list-meta">
                    <span className="faint">{groupName(a.group)}</span>
                    {live.has(a.id) ? <span className="badge ok">Live</span> : <span className="badge">Planned</span>}
                  </span>
                </li>
              ))}
            </ul>
          </section>
        );
      })}
    </DocsShell>
  );
}
