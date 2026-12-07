import Link from "next/link";
import { catalogGroups } from "@/lib/config";
import { chainName, tierName } from "@/lib/labels";
import { DocsHead } from "@/components/docs/Setup";
import { DocsLd } from "@/components/docs/DocsLd";
import { chainDescription } from "@/lib/seo/pages";
import { PAGE_UPDATED } from "@/lib/seo/dates";
import { chainCounts } from "@/lib/reference-chains";

export { REFERENCE_CHAINS, chainCounts, isReferenceChain } from "@/lib/reference-chains";

/** One chain's APIs, in sections by what they are used for (catalog groups). */
export function ChainReference({ chain }: { chain: string }) {
  const { list, live, liveCount, planned } = chainCounts(chain);
  const groups = catalogGroups
    .map((g) => ({ g, apis: list.filter((a) => a.group === g.id).sort((a, b) => Number(live.has(b.id)) - Number(live.has(a.id)) || a.id.localeCompare(b.id)) }))
    .filter((x) => x.apis.length);
  const title = chain === "multi" ? "Multi-chain" : chainName(chain);
  const updated = PAGE_UPDATED["/docs/api"] ?? "";
  return (
    <>
      <DocsLd
        path={`/docs/api/${chain}`}
        title={`${title} APIs`}
        description={chainDescription(title, liveCount, planned)}
        updated={updated}
        section="API reference"
        trail={[{ name: "Docs", path: "/docs" }, { name: "API reference", path: "/docs/api" }]}
      />
      <DocsHead eyebrow="API reference" title={title} updated={updated}>
        Snapfzz has {liveCount} live and {planned} planned {title} APIs{chain === "multi" ? ", which work across chains or need no chain" : ""}. Each live API has an input schema, a tested example and a test request.
      </DocsHead>
      {groups.map(({ g, apis }) => (
        <section key={g.id} className="stack" style={{ gap: 10 }}>
          <div className="stack" style={{ gap: 4 }}>
            <h2 id={g.id} className="docs-h2" style={{ marginTop: 8 }}>{g.name}</h2>
            <p className="muted">{g.summary}</p>
          </div>
          <ul className="api-list">
            {apis.map((a) => (
              <li key={a.id}>
                <span className="stack" style={{ gap: 2, minWidth: 0 }}>
                  <Link href={`/docs/api/${a.id}`} className="mono" style={{ fontWeight: 500 }}>{a.id}</Link>
                  <span className="muted">{a.name}</span>
                </span>
                <span className="api-list-meta">
                  <span className="faint">{tierName(a.credit_tier)}</span>
                  {live.has(a.id) ? <span className="badge ok">Live</span> : <span className="badge">Coming soon</span>}
                </span>
              </li>
            ))}
          </ul>
        </section>
      ))}
    </>
  );
}
