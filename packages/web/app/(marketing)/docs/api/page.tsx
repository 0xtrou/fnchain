import type { Metadata } from "next";
import Link from "next/link";
import { catalogStats } from "@/lib/catalog-stats";
import { pageMetadata } from "@/lib/seo/metadata";
import { DocsShell } from "@/components/DocsShell";
import { catalogGroups } from "@/lib/config";
import { chainName } from "@/lib/labels";
import { DocsHead } from "@/components/docs/Setup";
import { REFERENCE_CHAINS, chainCounts } from "@/components/docs/ChainReference";

const stats = catalogStats();

export const metadata: Metadata = pageMetadata({
  title: "API reference",
  description: `${stats.live} live APIs and ${stats.planned} coming soon, by chain. Live APIs have a schema and a test request.`,
  path: "/docs/api",
});

export default function ApiIndex() {
  return (
    <DocsShell active="/docs/api">
      <DocsHead eyebrow="API reference" title="All APIs">
        {stats.live} live and {stats.planned} coming soon. Choose a chain to see its APIs by what they are used for. Live APIs have a schema and a test request.
      </DocsHead>
      <div className="chain-grid">
        {REFERENCE_CHAINS.map((c) => {
          const { list, liveCount, planned } = chainCounts(c);
          if (!list.length) return null;
          const groups = catalogGroups.filter((g) => list.some((a) => a.group === g.id)).map((g) => g.name);
          return (
            <Link key={c} href={`/docs/api/${c}`} className="way">
              <span className="way-title">{c === "multi" ? "Multi-chain" : chainName(c)}</span>
              <span style={{ fontSize: 13 }}>{liveCount} live · {planned} coming soon</span>
              <span className="muted" style={{ fontSize: 13 }}>{groups.slice(0, 4).join(", ")}{groups.length > 4 ? ` and ${groups.length - 4} more` : ""}</span>
            </Link>
          );
        })}
      </div>
    </DocsShell>
  );
}
