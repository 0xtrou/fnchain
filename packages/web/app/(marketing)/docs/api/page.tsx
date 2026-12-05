import type { Metadata } from "next";
import { catalogStats } from "@/lib/catalog-stats";
import { pageMetadata } from "@/lib/seo/metadata";
import Link from "next/link";
import { DocsShell } from "@/components/DocsShell";
import { catalog, catalogGroups } from "@/lib/config";
import { groupName } from "@/lib/labels";

const stats = catalogStats();
export const metadata: Metadata = pageMetadata({
  title: "API reference",
  description: `${stats.live} live APIs and ${stats.planned} planned, grouped by area. Each page has the route and a curl example.`,
  path: "/docs/api",
});

export default function ApiIndex() {
  return (
    <DocsShell active="/docs/api">
      <div className="stack" style={{ gap: 10 }}>
        <span className="faint" style={{ fontSize: 13 }}>API reference</span>
        <h1 className="docs-h1">All APIs</h1>
        <p className="lead" style={{ fontSize: 17 }}>{stats.live} live and {stats.planned} planned APIs by group. Pick one for its route and a curl example.</p>
      </div>
      {catalogGroups.map((g) => {
        const list = catalog.filter((a) => a.group === g.id);
        if (!list.length) return null;
        return (
          <section key={g.id} className="stack" style={{ gap: 8 }}>
            <h2 className="docs-h2" id={g.id}>{groupName(g.id)}</h2>
            <ul className="api-list">
              {list.map((a) => (
                <li key={a.id}>
                  <Link href={`/docs/api/${a.id}`} className="mono">{a.id}</Link>
                  <span className="mono faint">{a.endpoint}</span>
                </li>
              ))}
            </ul>
          </section>
        );
      })}
    </DocsShell>
  );
}
