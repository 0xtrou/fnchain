import type { Metadata } from "next";
import { pageMetadata } from "@/lib/seo/metadata";
import { DocsLd } from "@/components/docs/DocsLd";
import { errorDescription } from "@/lib/seo/pages";
import { PAGE_UPDATED } from "@/lib/seo/dates";
import { formatIsoDay } from "@/lib/pricing";
import Link from "next/link";
import { notFound } from "next/navigation";
import { DocsShell } from "@/components/DocsShell";
import { errorByCode, errorDocs } from "@/lib/errors-docs";

type Params = { code: string };
// Only the pages built at deploy exist (MEM-059): anything else is a 404, never a render.
export const dynamicParams = false;

export function generateStaticParams(): Params[] {
  return errorDocs.map((e) => ({ code: e.code }));
}
export async function generateMetadata({ params }: { params: Promise<Params> }): Promise<Metadata> {
  const { code } = await params;
  const e = errorByCode(code);
  return pageMetadata({
    title: e?.code ?? "Error",
    description: e ? errorDescription(e) : "Fnchain error code.",
    path: `/docs/errors/${code}`,
    noindex: !e,
  });
}

export default async function ErrorPage({ params }: { params: Promise<Params> }) {
  const { code } = await params;
  const e = errorByCode(code);
  if (!e) notFound();
  return (
    <DocsShell active="/docs/errors">
      <DocsLd
        path={`/docs/errors/${e.code}`}
        title={e.code}
        description={errorDescription(e)}
        updated={PAGE_UPDATED["/docs/errors"] ?? ""}
        section="Error codes"
        trail={[{ name: "Docs", path: "/docs" }, { name: "Error codes", path: "/docs/errors" }]}
      />
      <div className="stack" style={{ gap: 10 }}>
        <Link href="/docs/errors" className="faint" style={{ fontSize: 13 }}>‹ Errors</Link>
        <h1 className="docs-h1 mono" style={{ fontSize: 28 }}>{e.code}</h1>
        <p className="lead" style={{ fontSize: 17 }}>{e.title}</p>
        <p className="faint" style={{ fontSize: 13 }}>
          Updated <time dateTime={PAGE_UPDATED["/docs/errors"]}>{formatIsoDay(PAGE_UPDATED["/docs/errors"] ?? "")}</time>
        </p>
      </div>
      <p>{e.description}</p>
      <h2 className="docs-h2">What to do</h2>
      <p>{e.fix}</p>
      <dl className="spec">
        <div><dt>Type</dt><dd className="mono">{e.type}</dd></div>
        <div><dt>HTTP status</dt><dd>{e.status}</dd></div>
        <div><dt>Retry unchanged</dt><dd>{e.retryable ? "Yes" : "No"}</dd></div>
        <div><dt>Credits charged</dt><dd>None</dd></div>
      </dl>
    </DocsShell>
  );
}
