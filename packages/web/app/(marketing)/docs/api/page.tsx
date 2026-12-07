import Link from "next/link";
import { DocsLd } from "@/components/docs/DocsLd";
import { metaFor, seoPage } from "@/lib/seo/pages";
import { DocsShell } from "@/components/DocsShell";
import { catalogGroups } from "@/lib/config";
import { chainName } from "@/lib/labels";
import { DocsHead } from "@/components/docs/Setup";
import { REFERENCE_CHAINS, chainCounts } from "@/components/docs/ChainReference";

export const metadata = metaFor("/docs/api");

export default function ApiIndex() {
  const page = seoPage("/docs/api");
  return (
    <DocsShell active="/docs/api">
      <DocsLd path="/docs/api" title={page.title} description={page.description} updated={page.updated} section="Reference" />
      <DocsHead eyebrow="API reference" title="All APIs" updated={page.updated}>
        {page.summary}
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
