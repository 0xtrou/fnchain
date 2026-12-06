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
        <div><h1>Approvals</h1><p>Changes the CLI asked for. Nothing happens until you approve.</p></div>
        <Link className="btn sm" href="/docs/cli">About the CLI</Link>
      </div>
      <section className="card">
        {approvals.length ? (
          <ul className="appr-list">
            {approvals.map((a) => {
              const s = STATUS_LABELS[a.status];
              return (
                <li key={a.id}>
                  <div className="appr-main">
                    <Link href={`/app/approvals/${a.id}`}>{actionLabel(a)}</Link>
                    <span>{a.summary}</span>
                  </div>
                  <div className="appr-side">
                    <span className={`badge ${s.tone}`}>{s.label}</span>
                    <span className="num">{formatIsoDay(a.created_at)}</span>
                  </div>
                </li>
              );
            })}
          </ul>
        ) : (
          <p className="muted" style={{ padding: 24 }}>No requests yet. When the CLI asks for a sensitive change, it shows up here.</p>
        )}
      </section>
    </>
  );
}
