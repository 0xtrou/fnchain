import type { Metadata } from "next";
import Link from "next/link";
import { ApprovalDecision } from "@/components/ApprovalDecision";
import { withSession } from "@/lib/api";
import { actionLabel, payloadRows, STATUS_LABELS } from "@/lib/approvals";
import { formatIsoDay } from "@/lib/pricing";

export const metadata: Metadata = { title: "Approve a change" };

const NEXT_STEP: Record<string, string> = {
  approved: "Approved. The CLI carries on by itself within 10 minutes.",
  used: "Done. The CLI made this change.",
  denied: "Denied. Nothing changed.",
  cancelled: "The CLI cancelled this request. Nothing changed.",
  expired: "This request expired. Nothing changed. Run the command again if you still want it.",
};

export default async function ApprovalPage({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  const { approval: a } = await withSession((api, t) => api.getApproval(t, id), `/app/approvals/${id}`);
  const status = STATUS_LABELS[a.status];
  const rows = payloadRows(a);
  return (
    <>
      <div className="page-head">
        <div><h1>{actionLabel(a)}</h1><p>Asked from {a.connection.name ?? "the Snapfzz CLI"} on {formatIsoDay(a.created_at)}.</p></div>
        <Link className="btn sm" href="/app/approvals">All requests</Link>
      </div>
      <section className="card panel" style={{ padding: 24, maxWidth: 640 }}>
        <div className="row" style={{ gap: 10, alignItems: "center" }}>
          <span className={`badge ${status.tone}`}>{status.label}</span>
          <span className="faint mono" style={{ fontSize: 13 }}>{a.id}</span>
        </div>
        <p style={{ fontSize: 17, margin: "16px 0" }}>{a.summary}</p>
        {rows.length > 0 && (
          <dl className="facts" style={{ gridTemplateColumns: "repeat(2, minmax(0, 1fr))" }}>
            {rows.map(([k, v]) => (
              <div key={k}><dt>{k}</dt><dd className="mono">{v}</dd></div>
            ))}
          </dl>
        )}
        {a.status === "pending" ? (
          <>
            <p className="notice" role="note" style={{ margin: "16px 0" }}>
              Approve only if you ran this command yourself. The CLI can then make exactly this change, once, within 10 minutes.
            </p>
            <ApprovalDecision id={a.id} />
          </>
        ) : (
          <p className="muted" style={{ marginTop: 16 }}>{NEXT_STEP[a.status]}</p>
        )}
      </section>
    </>
  );
}
