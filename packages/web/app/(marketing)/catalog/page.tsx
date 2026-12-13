import { catalogStats } from "@/lib/catalog-stats";
import { JsonLd } from "@/components/JsonLd";
import { breadcrumbs, webPage } from "@/lib/seo/jsonld";
import { metaFor, seoPage } from "@/lib/seo/pages";
import { formatIsoDay } from "@/lib/pricing";
import { CatalogBrowser, type CatalogRow } from "@/components/CatalogBrowser";
import { catalog } from "@/lib/config";
import { chainName, groupName, tierName } from "@/lib/labels";

const stats = catalogStats();
const live = new Set(stats.liveIds);
export const metadata = metaFor("/catalog");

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
  const page = seoPage("/catalog");
  const liveApis = catalog.filter((a) => live.has(a.id)).map((a) => ({ name: a.id, path: `/docs/api/${a.id}` }));
  return (
    <div className="wrap" style={{ paddingTop: 64, paddingBottom: 96, display: "flex", flexDirection: "column", gap: 32 }}>
      <JsonLd
        data={[
          webPage({ path: page.path, name: "Fnchain API catalog", description: page.description, modified: page.updated, type: "CollectionPage", items: liveApis }),
          breadcrumbs([{ name: "Home", path: "/" }, { name: "API catalog", path: "/catalog" }]),
        ]}
      />
      <div className="stack" style={{ gap: 10 }}>
        <h1 className="h1" style={{ fontSize: 48, lineHeight: "54px" }}>API catalog</h1>
        <p className="lead" style={{ maxWidth: 680 }}>
          {page.summary} Tools marked CLI run on your machine through the Fnchain CLI and are free.
        </p>
        <p className="faint" style={{ fontSize: 13 }}>
          Updated <time dateTime={page.updated}>{formatIsoDay(page.updated)}</time>
        </p>
      </div>
      <CatalogBrowser rows={rows} />
    </div>
  );
}
