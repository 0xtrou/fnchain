import type { Metadata } from "next";
import Link from "next/link";
import { DocsShell } from "@/components/DocsShell";
import { errorDocs } from "@/lib/errors-docs";

export const metadata: Metadata = { title: "Errors", description: "Every error code, what it means and what to do." };

export default function ErrorsIndex() {
  return (
    <DocsShell active="/docs/errors">
      <div className="stack" style={{ gap: 10 }}>
        <span className="faint" style={{ fontSize: 13 }}>Reference</span>
        <h1 className="docs-h1">Errors</h1>
        <p className="lead" style={{ fontSize: 17 }}>
          Every error has a <span className="mono">type</span> for handling and a <span className="mono">code</span> for the exact reason. Each links to what to do next. A failed call is never charged.
        </p>
      </div>
      <pre className="code">{`{\n  "error": {\n    "type": "invalid_input",\n    "code": "invalid_json",\n    "message": "…",\n    "fix": "…",\n    "docs": "https://platform.snapfzz.com/docs/errors/invalid_json",\n    "retryable": false,\n    "request_id": "req_…"\n  }\n}`}</pre>
      <div className="card" style={{ overflow: "hidden" }}>
        <div className="tbl-scroll">
          <table className="tbl">
            <thead><tr><th>Code</th><th>Type</th><th className="r">HTTP</th><th>Retry unchanged</th></tr></thead>
            <tbody>
              {errorDocs.map((e) => (
                <tr key={e.code}>
                  <td><Link href={`/docs/errors/${e.code}`} className="mono" style={{ fontWeight: 500 }}>{e.code}</Link><div className="sub">{e.title}</div></td>
                  <td><span className="mono muted">{e.type}</span></td>
                  <td className="r">{e.status}</td>
                  <td>{e.retryable ? "Yes" : "No"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>
    </DocsShell>
  );
}
