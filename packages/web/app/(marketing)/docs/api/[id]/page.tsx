import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { isLiveId } from "@/lib/catalog-stats";
import { pageMetadata } from "@/lib/seo/metadata";
import { apiDates, apiDescription, chainDescription } from "@/lib/seo/pages";
import { breadcrumbs, techArticle } from "@/lib/seo/jsonld";
import { JsonLd } from "@/components/JsonLd";
import { CopyButton } from "@/components/CopyButton";
import { DocsShell } from "@/components/DocsShell";
import { apiById, catalog, creditReferenceUsdCents } from "@/lib/config";
import { toMc, usdForMc } from "@/lib/credits";
import { formatIsoDay } from "@/lib/pricing";
import { chainName, groupName, tierName } from "@/lib/labels";
import { API_URL } from "@/lib/site";
import { ApiPlayground } from "@/components/ApiPlayground";
import { specFor } from "@/lib/openapi";
import { ChainReference, REFERENCE_CHAINS, chainCounts, isReferenceChain } from "@/components/docs/ChainReference";

type Params = { id: string };

// Only the pages built at deploy exist (MEM-059): anything else is a 404, never a render.
export const dynamicParams = false;

export function generateStaticParams(): Params[] {
  return [...REFERENCE_CHAINS.filter((c) => chainCounts(c).list.length).map((id) => ({ id })), ...catalog.map((a) => ({ id: a.id }))];
}

export async function generateMetadata({ params }: { params: Promise<Params> }): Promise<Metadata> {
  const { id } = await params;
  if (isReferenceChain(id)) {
    const c = chainCounts(id);
    const name = id === "multi" ? "Multi-chain" : chainName(id);
    return pageMetadata({ title: `${name} APIs`, description: chainDescription(name, c.liveCount, c.planned), path: `/docs/api/${id}` });
  }
  const api = apiById(id);
  const live = isLiveId(id);
  return pageMetadata({
    title: api?.id ?? "API",
    description: api ? apiDescription(api, live) : "Fnchain API reference.",
    path: `/docs/api/${id}`,
    noindex: !api || (!live && !api.local),
  });
}

export default async function ApiPage({ params }: { params: Promise<Params> }) {
  const { id } = await params;
  if (isReferenceChain(id)) {
    if (!chainCounts(id).list.length) notFound();
    return (
      <DocsShell active={`/docs/api/${id}`}>
        <ChainReference chain={id} />
      </DocsShell>
    );
  }
  const api = apiById(id);
  if (!api) notFound();
  const [method = "POST", rawPath = ""] = api.endpoint.split(" ");
  const sampleChain = api.chain === "multi" ? "evm" : api.chain;
  const path = rawPath.replace("{chain}", sampleChain);
  const curl = `curl -s -X ${method} ${API_URL}${path} \\\n  -H "Authorization: Bearer $FNCHAIN_API_KEY" \\\n  -H "Content-Type: application/json" \\\n  -d '{ ... }'`;
  const credits = api.credits_per_call;
  const spec = specFor(api.id);
  const indexable = spec !== null || api.local !== undefined;
  const dates = apiDates(api.id);
  const crumbs = [{ name: "Home", path: "/" }, { name: "Docs", path: "/docs" }, { name: "API reference", path: "/docs/api" }, { name: `${api.chain === "multi" ? "Multi-chain" : chainName(api.chain)} APIs`, path: `/docs/api/${api.chain}` }, { name: api.id, path: `/docs/api/${api.id}` }];
  return (
    <DocsShell active={`/docs/api/${api.id}`} wide={spec !== null}>
      {indexable && (
        <JsonLd
          data={[
            techArticle({ path: `/docs/api/${api.id}`, title: api.id, description: apiDescription(api, spec !== null), published: dates.published, modified: dates.modified, section: "API reference", type: "APIReference" }),
            breadcrumbs(crumbs),
          ]}
        />
      )}
      <div className="stack" style={{ gap: 10 }}>
        <Link href={`/docs/api/${api.chain}`} className="faint" style={{ fontSize: 13 }}>‹ {api.chain === "multi" ? "Multi-chain" : chainName(api.chain)} APIs</Link>
        <h1 className="docs-h1 mono" style={{ fontSize: 28, wordBreak: "break-all" }}>
          {api.id}{" "}
          <span className={`badge${spec || api.local ? " ok" : ""}`} style={{ verticalAlign: "middle", fontSize: 13, fontFamily: "var(--font-sans)" }}>{api.local ? "CLI" : spec ? "Live" : "Coming soon"}</span>
        </h1>
        <p className="lead" style={{ fontSize: 17 }}>{api.name}</p>
        <p className="muted mono" style={{ fontSize: 13 }}>{api.io}</p>
        {indexable && (
          <p className="faint" style={{ fontSize: 13 }}>
            Updated <time dateTime={dates.modified}>{formatIsoDay(dates.modified)}</time>
          </p>
        )}
      </div>
      <dl className="spec spec-row">
        <div><dt>Route</dt><dd className="mono">{api.endpoint}</dd></div>
        <div><dt>Chain</dt><dd>{chainName(api.chain)}</dd></div>
        <div><dt>Group</dt><dd>{groupName(api.group)}</dd></div>
        <div><dt>Tier</dt><dd>{tierName(api.credit_tier)}</dd></div>
        <div>
          <dt>Credits per call</dt>
          <dd>{api.local ? "Free, runs in the CLI" : credits === null ? "Quoted per job" : `${credits} (${usdForMc(toMc(credits), creditReferenceUsdCents)})`}</dd>
        </div>
      </dl>
      {api.local ? (
        <>
          <h2 className="docs-h2">Run it in the CLI</h2>
          <p className="muted">This tool runs on your machine. It is free, needs no API key and sends nothing to Fnchain.</p>
          <dl className="spec spec-row">
            <div><dt>Input</dt><dd>{api.local.input}</dd></div>
            <div><dt>Output</dt><dd>{api.local.output}</dd></div>
          </dl>
          <div className="code-wrap">
            <pre className="code">{api.local.example}</pre>
            <CopyButton text={api.local.example} className="btn sm code-copy" />
          </div>
        </>
      ) : spec ? (
        <>
          <p className="muted">
            Send a test request with your <Link href="/app/keys" style={{ textDecoration: "underline" }}>API key</Link>. Successful requests use credits.
          </p>
          <ApiPlayground spec={spec} />
        </>
      ) : (
        <>
          <h2 className="docs-h2">Example</h2>
          <div className="code-wrap">
            <pre className="code">{curl}</pre>
            <CopyButton text={curl.replace(/\\\n\s+/g, " ")} className="btn sm code-copy" />
          </div>
          <p className="muted">This API is coming soon. Its schema and playground appear here when it goes live.</p>
        </>
      )}
    </DocsShell>
  );
}
