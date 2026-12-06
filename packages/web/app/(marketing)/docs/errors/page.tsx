import type { Metadata } from "next";
import { pageMetadata } from "@/lib/seo/metadata";
import Link from "next/link";
import { DocsShell } from "@/components/DocsShell";
import { Suspense } from "react";
import { ErrorsTable } from "@/components/ErrorsTable";
import { errorDocs } from "@/lib/errors-docs";

const rows = [...errorDocs]
  .sort((a, b) => a.status - b.status)
  .map((e) => ({ code: e.code, title: e.title, type: e.type, status: e.status, retry: e.retryable ? ("Yes" as const) : ("No" as const) }));

export const metadata: Metadata = pageMetadata({
  title: "Error codes",
  description: "Every Snapfzz error code, what it means, whether to retry and what to do. Failed calls use no credits.",
  path: "/docs/errors",
});

export default function ErrorsIndex() {
  return (
    <DocsShell active="/docs/errors" wide>
      <div className="stack" style={{ gap: 10 }}>
        <span className="faint" style={{ fontSize: 13 }}>Reference</span>
        <h1 className="docs-h1">Errors</h1>
        <p className="lead" style={{ fontSize: 17 }}>
          Every error has a <span className="mono">type</span> for handling and a <span className="mono">code</span> for the exact reason. Each links to what to do next. Failed calls use no credits.
        </p>
      </div>
      <pre className="code">{`{\n  "error": {\n    "type": "invalid_input",\n    "code": "invalid_json",\n    "message": "…",\n    "fix": "…",\n    "docs": "https://snapfzz.com/docs/errors/invalid_json",\n    "retryable": false,\n    "request_id": "req_…"\n  }\n}`}</pre>
      <div className="card" style={{ overflow: "hidden" }}>
        <div className="tbl-head">
          <div>
            <h2>Error codes</h2>
            <p>{errorDocs.length} codes</p>
          </div>
        </div>
        <Suspense fallback={null}>
          <ErrorsTable rows={rows} />
        </Suspense>
      </div>
    </DocsShell>
  );
}
