import type { Metadata } from "next";
import Link from "next/link";
import { withSession } from "@/lib/api";
import { actionLabel, STATUS_LABELS } from "@/lib/approvals";
import { formatIsoDay } from "@/lib/pricing";

export const metadata: Metadata = { title: "Approvals" };

export default async function ApprovalsPage() {
  const { approvals } = await withSession((api, t) => api.listApprovals(t), "/app/approvals");
  return (
    <>
      <div className="page-head">
        <div><h1>Approvals</h1><p>Sensitive changes asked for from the Snapfzz CLI. Nothing changes until you approve.</p></div>
        <Link className="btn sm" href="/docs/cli">About the CLI</Link>
      </div>
      <section className="card">
        {approvals.length ? (
          <div className="tbl-wrap">
            <table className="tbl">
              <thead><tr><th>Change</th><th>Details</th><th>Status</th><th>Asked</th></tr></thead>
              <tbody>
                {approvals.map((a) => {
                  const s = STATUS_LABELS[a.status];
                  return (
                    <tr key={a.id}>
                      <td><Link href={`/app/approvals/${a.id}`}>{actionLabel(a)}</Link></td>
                      <td className="wrap-cell">{a.summary}</td>
                      <td><span className={`badge ${s.tone}`}>{s.label}</span></td>
                      <td className="num">{formatIsoDay(a.created_at)}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        ) : (
          <p className="muted" style={{ padding: 24 }}>No requests yet. When the CLI asks to create a key, change your plan or make another sensitive change, it shows up here.</p>
        )}
      </section>
    </>
  );
}
