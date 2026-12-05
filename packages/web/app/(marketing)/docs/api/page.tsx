import type { Metadata } from "next";
import Link from "next/link";
import { DocsShell } from "@/components/DocsShell";
import { catalog, catalogGroups } from "@/lib/config";
import { groupName } from "@/lib/labels";

export const metadata: Metadata = { title: "API reference" };

export default function ApiIndex() {
  return (
    <DocsShell active="/docs/api">
      <div className="stack" style={{ gap: 10 }}>
        <span className="faint" style={{ fontSize: 13 }}>API reference</span>
        <h1 className="docs-h1">All APIs</h1>
        <p className="lead" style={{ fontSize: 17 }}>{catalog.length} APIs by group. Pick one for its route and a curl example.</p>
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
