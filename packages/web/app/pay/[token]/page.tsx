import type { Metadata } from "next";
import { privateMetadata } from "@/lib/seo/metadata";
import Link from "next/link";
import { PayButton } from "@/components/PayButton";
import { Logo } from "@/components/Logo";
import { ThemeToggle } from "@/components/ThemeToggle";
import { backend } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import type { PayLink } from "@/lib/api/types";
import { planById } from "@/lib/config";
import { formatCredits } from "@/lib/credits";
import { formatNumber, formatUsd, formatDay, formatTimeUtc } from "@/lib/pricing";
import { notFound } from "next/navigation";
import { BILLING_ENABLED } from "@/lib/site";

export const metadata: Metadata = privateMetadata("Payment");

export default async function PayPage({ params, searchParams }: { params: Promise<{ token: string }>; searchParams: Promise<{ paid?: string }> }) {
  // Billing is off by default on a self-hosted deployment (ADR-054).
  if (!BILLING_ENABLED) notFound();
  const { token } = await params;
  const { paid } = await searchParams;
  let link: PayLink | null = null;
  let message = "This payment link has expired. Ask your agent for a new one.";
  try {
    link = await backend().payLink(token);
  } catch (e) {
    if (isApiError(e) && e.status !== 404) message = e.message;
  }

  return (
    <div className="center-page">
      <div className="center-top">
        <Logo />
        <ThemeToggle />
      </div>
      <div className="card center-card wide">
        {!link ? (
          <>
            <h1 style={{ fontSize: 24, lineHeight: "32px", fontWeight: 600 }}>Link expired</h1>
            <p className="muted">{message}</p>
          </>
        ) : paid ? (
          <>
            <h1 style={{ fontSize: 24, lineHeight: "32px", fontWeight: 600 }}>Payment received</h1>
            <p className="muted">Your agent continues once the payment clears. You can close this page.</p>
            <Link className="btn" href="/app">Open dashboard</Link>
          </>
        ) : (
          <PayDetails link={link} token={token} />
        )}
      </div>
    </div>
  );
}

function PayDetails({ link, token }: { link: PayLink; token: string }) {
  const upgrade = link.kind === "upgrade";
  const plan = upgrade && link.plan_id ? planById(link.plan_id) : null;
  const title = upgrade ? `Upgrade to ${plan ? plan.name[0] + plan.name.slice(1).toLowerCase() : "a new plan"}` : "Add credits";
  const what = upgrade && plan ? `${formatNumber(plan.credits_month)} credits a month` : `${formatCredits(link.credits ?? 0)} credits, no expiry`;
  const amount = formatUsd(link.amount_usd_cents);
  const expires = new Date(link.expires_at);
  return (
    <>
      <div className="stack" style={{ gap: 4 }}>
        <h1 style={{ fontSize: 24, lineHeight: "32px", fontWeight: 600 }}>{title}</h1>
        <p className="muted" style={{ fontSize: 14 }}>Account {link.account_email_hint}</p>
      </div>
      <div className="notice">
        <span className="faint" style={{ fontSize: 12, display: "block" }}>Requested by your agent</span>
        {what}
      </div>
      <dl className="pay-total">
        <dt>Total today</dt>
        <dd className="num">{amount}{upgrade && <span className="muted" style={{ fontWeight: 400 }}> /month</span>}</dd>
      </dl>
      <PayButton token={token} label={`Pay ${amount}`} />
      <p className="muted" style={{ fontSize: 13, textAlign: "center" }}>
        You pay on the next page. This link works until {formatDay(expires)}, {formatTimeUtc(link.expires_at)}.
      </p>
    </>
  );
}
