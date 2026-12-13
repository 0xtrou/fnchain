import type { Metadata } from "next";
import Link from "next/link";
import { ApprovalDecision } from "@/components/ApprovalDecision";
import { AuthDetails } from "@/components/AuthCard";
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
        <div><h1>{actionLabel(a)}</h1><p>From {a.connection.name ?? "the Fnchain CLI"} · {formatIsoDay(a.created_at)}</p></div>
        <Link className="btn sm" href="/app/approvals">All requests</Link>
      </div>
      <section className="card auth-card appr-card">
        <div className="auth-head">
          <span className={`badge ${status.tone}`}>{status.label}</span>
          <p className="appr-summary">{a.summary}</p>
        </div>
        {rows.length > 0 && (
          <dl className="appr-facts">
            {rows.map(([k, v]) => (
              <div key={k}><dt>{k}</dt><dd className="mono">{v}</dd></div>
            ))}
          </dl>
        )}
        {a.status === "pending" ? (
          <>
            <p className="auth-note appr-note" role="note">Approve only if you ran this command yourself.</p>
            <ApprovalDecision id={a.id} />
          </>
        ) : (
          <p className="auth-note appr-note">{NEXT_STEP[a.status]}</p>
        )}
        <AuthDetails>
          <ul>
            <li>An approval lets the CLI make exactly this change, once, within 10 minutes.</li>
            <li>Request <span className="mono">{a.id}</span></li>
          </ul>
        </AuthDetails>
      </section>
    </>
  );
}
