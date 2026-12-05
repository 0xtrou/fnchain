import type { Metadata } from "next";
import { catalogStats } from "@/lib/catalog-stats";
import { pageMetadata } from "@/lib/seo/metadata";
import { CatalogBrowser, type CatalogRow } from "@/components/CatalogBrowser";
import { catalog, catalogGroups } from "@/lib/config";
import { chainName, groupName, tierName } from "@/lib/labels";

const stats = catalogStats();
export const metadata: Metadata = pageMetadata({
  title: "API catalog",
  description: `${stats.live} live APIs and ${stats.planned} planned: route, compute tier and credits per call for each. Credits are charged only on success.`,
  path: "/catalog",
});

export default function CatalogPage() {
  const rows: CatalogRow[] = catalog.map((a) => ({
    id: a.id,
    endpoint: a.endpoint,
    // apis.json has only Vietnamese names (name_vi).
    summary: a.name_vi,
    chain: a.chain,
    chainLabel: chainName(a.chain),
    group: a.group,
    groupLabel: groupName(a.group),
    tier: a.credit_tier,
    tierLabel: tierName(a.credit_tier),
    credits: a.credits_per_call,
  }));
  const used = (key: "chain" | "group" | "tier") => [...new Set(catalog.map((a) => (key === "tier" ? a.credit_tier : a[key])))];
  return (
    <div className="wrap" style={{ paddingTop: 64, paddingBottom: 96, display: "flex", flexDirection: "column", gap: 32 }}>
      <div className="stack" style={{ gap: 10 }}>
        <h1 className="h1" style={{ fontSize: 48, lineHeight: "54px" }}>API catalog</h1>
        <p className="lead" style={{ maxWidth: 680 }}>
          {stats.live} APIs are live and {stats.planned} are planned. Each takes an input and returns an output. Credits are charged only when a call succeeds.
        </p>
      </div>
      <CatalogBrowser
        rows={rows}
        chains={used("chain").map((id) => ({ id, label: chainName(id) }))}
        groups={catalogGroups.filter((g) => used("group").includes(g.id)).map((g) => ({ id: g.id, label: groupName(g.id) }))}
        tiers={used("tier").map((id) => ({ id, label: tierName(id) }))}
      />
    </div>
  );
}
