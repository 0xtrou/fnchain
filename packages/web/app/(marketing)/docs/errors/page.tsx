import { DocsLd } from "@/components/docs/DocsLd";
import { metaFor, seoPage } from "@/lib/seo/pages";
import { formatIsoDay } from "@/lib/pricing";
import { DocsShell } from "@/components/DocsShell";
import { ErrorsTable } from "@/components/ErrorsTable";
import { errorDocs } from "@/lib/errors-docs";
import { STATUS_URL } from "@/lib/site";

const rows = [...errorDocs]
  .sort((a, b) => a.status - b.status)
  .map((e) => ({ code: e.code, title: e.title, type: e.type, status: e.status, retry: e.retryable ? ("Yes" as const) : ("No" as const) }));

export const metadata = metaFor("/docs/errors");

export default function ErrorsIndex() {
  const page = seoPage("/docs/errors");
  return (
    <DocsShell active="/docs/errors" wide>
      <DocsLd path="/docs/errors" title={page.title} description={page.description} updated={page.updated} section="Reference" />
      <div className="stack" style={{ gap: 10 }}>
        <span className="faint" style={{ fontSize: 13 }}>Reference</span>
        <h1 className="docs-h1">Errors</h1>
        <p className="lead" style={{ fontSize: 17 }}>{page.summary}</p>
        <p className="faint" style={{ fontSize: 13 }}>
          Updated <time dateTime={page.updated}>{formatIsoDay(page.updated)}</time>
        </p>
        <p className="muted">
          Retry only when <span className="mono">retryable</span> is true, with backoff.
          {STATUS_URL && (
            <>
              {" "}If calls keep failing for several minutes, check the <a href={STATUS_URL} target="_blank" rel="noopener">status page</a>.
            </>
          )}
        </p>
      </div>
      <div className="card" style={{ overflow: "hidden" }}>
        <div className="tbl-head">
          <div>
            <h2>Error codes</h2>
            <p>{errorDocs.length} codes</p>
          </div>
        </div>
        <ErrorsTable rows={rows} />
      </div>
    </DocsShell>
  );
}
