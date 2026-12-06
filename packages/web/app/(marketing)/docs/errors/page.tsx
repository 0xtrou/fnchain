import type { Metadata } from "next";
import { pageMetadata } from "@/lib/seo/metadata";
import Link from "next/link";
import { DocsShell } from "@/components/DocsShell";
import { errorDocs } from "@/lib/errors-docs";

const byStatus = [...errorDocs].sort((a, b) => a.status - b.status);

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
            <p>{errorDocs.length} codes, by HTTP status</p>
          </div>
        </div>
        <div className="tbl-scroll">
          <table className="tbl">
            <thead>
              <tr>
                <th>Code</th>
                <th>Meaning</th>
                <th>Type</th>
                <th className="r">Status</th>
                <th title="Whether sending the same request again can succeed">Retry</th>
              </tr>
            </thead>
            <tbody>
              {byStatus.map((e) => (
                <tr key={e.code} className="row-link">
                  <td><Link href={`/docs/errors/${e.code}`} className="mono row-target" style={{ fontWeight: 500 }}>{e.code}</Link></td>
                  <td className="wrap-cell muted">{e.title}</td>
                  <td><span className="mono faint">{e.type}</span></td>
                  <td className="r">{e.status}</td>
                  <td>{e.retryable ? <span className="badge ok">Yes</span> : <span className="faint">No</span>}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </DocsShell>
  );
}
