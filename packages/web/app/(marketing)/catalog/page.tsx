import type { Metadata } from "next";
import { catalogStats } from "@/lib/catalog-stats";
import { pageMetadata } from "@/lib/seo/metadata";
import { CatalogBrowser, type CatalogRow } from "@/components/CatalogBrowser";
import { catalog } from "@/lib/config";
import { chainName, groupName, tierName } from "@/lib/labels";

const stats = catalogStats();
const live = new Set(stats.liveIds);
export const metadata: Metadata = pageMetadata({
  title: "API catalog",
  description: `${stats.live} live APIs and ${stats.planned} coming soon: route, compute tier and credits per call for each. Credits are charged only on success.`,
  path: "/catalog",
});

export default function CatalogPage() {
  const rows: CatalogRow[] = catalog.map((a) => ({
    id: a.id,
    endpoint: a.endpoint,
    summary: a.name,
    chainLabel: chainName(a.chain),
    groupLabel: groupName(a.group),
    tierLabel: tierName(a.credit_tier),
    status: a.local ? "CLI" : live.has(a.id) ? "Live" : "Coming soon",
    credits: a.credits_per_call,
    free: a.local !== undefined,
  }));
  return (
    <div className="wrap" style={{ paddingTop: 64, paddingBottom: 96, display: "flex", flexDirection: "column", gap: 32 }}>
      <div className="stack" style={{ gap: 10 }}>
        <h1 className="h1" style={{ fontSize: 48, lineHeight: "54px" }}>API catalog</h1>
        <p className="lead" style={{ maxWidth: 680 }}>
          {stats.live} APIs are live and {stats.planned} are coming soon. Each takes an input and returns an output. Credits are charged only when a call succeeds. Tools marked CLI run on your machine through the Snapfzz CLI and are free.
        </p>
      </div>
      <CatalogBrowser rows={rows} />
    </div>
  );
}
