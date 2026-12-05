import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { isLiveId } from "@/lib/catalog-stats";
import { pageMetadata } from "@/lib/seo/metadata";
import { CopyButton } from "@/components/CopyButton";
import { DocsShell } from "@/components/DocsShell";
import { apiById, catalog, creditReferenceUsdCents } from "@/lib/config";
import { toMc, usdForMc } from "@/lib/credits";
import { chainName, groupName, tierName } from "@/lib/labels";
import { API_URL } from "@/lib/site";

type Params = { id: string };

export function generateStaticParams(): Params[] {
  return catalog.map((a) => ({ id: a.id }));
}

export async function generateMetadata({ params }: { params: Promise<Params> }): Promise<Metadata> {
  const { id } = await params;
  const api = apiById(id);
  const live = isLiveId(id);
  return pageMetadata({
    title: api?.id ?? "API",
    description: api
      ? `${api.id}: ${live ? "live" : "planned"} ${chainName(api.chain)} API. Route ${api.endpoint}, ${tierName(api.credit_tier)} tier.`.slice(0, 155)
      : "Snapfzz API reference.",
    path: `/docs/api/${id}`,
    noindex: !api || !live,
  });
}

export default async function ApiPage({ params }: { params: Promise<Params> }) {
  const { id } = await params;
  const api = apiById(id);
  if (!api) notFound();
  const [method = "POST", rawPath = ""] = api.endpoint.split(" ");
  const sampleChain = api.chain === "multi" ? "evm" : api.chain;
  const path = rawPath.replace("{chain}", sampleChain);
  const curl = `curl -s -X ${method} ${API_URL}${path} \\\n  -H "Authorization: Bearer $SNAPFZZ_API_KEY" \\\n  -H "Content-Type: application/json" \\\n  -d '{ ... }'`;
  const credits = api.credits_per_call;
  return (
    <DocsShell active="/docs/api">
      <div className="stack" style={{ gap: 10 }}>
        <Link href="/docs/api" className="faint" style={{ fontSize: 13 }}>‹ API reference</Link>
        <h1 className="docs-h1 mono" style={{ fontSize: 28, wordBreak: "break-all" }}>{api.id}</h1>
        <p className="lead" style={{ fontSize: 17 }}>{api.name_vi}</p>
      </div>
      <dl className="spec">
        <div><dt>Route</dt><dd className="mono">{api.endpoint}</dd></div>
        <div><dt>Chain</dt><dd>{chainName(api.chain)}</dd></div>
        <div><dt>Group</dt><dd>{groupName(api.group)}</dd></div>
        <div><dt>Tier</dt><dd>{tierName(api.credit_tier)}</dd></div>
        <div>
          <dt>Credits per call</dt>
          <dd>{credits === null ? "Quoted per job" : `${credits} (${usdForMc(toMc(credits), creditReferenceUsdCents)})`}</dd>
        </div>
      </dl>
      <h2 className="docs-h2">Input and output</h2>
      <p className="muted mono" style={{ fontSize: 13 }}>{api.io_vi}</p>
      <h2 className="docs-h2">Example</h2>
      <div className="code-wrap">
        <pre className="code">{curl}</pre>
        <CopyButton text={curl.replace(/\\\n\s+/g, " ")} className="btn sm code-copy" />
      </div>
      <p className="muted">The request and response schema for this API is not published yet.</p>
    </DocsShell>
  );
}
