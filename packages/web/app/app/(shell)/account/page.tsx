import type { Metadata } from "next";
import Link from "next/link";
import { logout } from "@/app/app/actions";
import { ProfileForm } from "@/components/ProfileForm";
import { withSession } from "@/lib/api";
import { planById, testMode } from "@/lib/config";
import { formatIsoDay, formatNumber } from "@/lib/pricing";

export const metadata: Metadata = { title: "Account" };

export default async function AccountPage() {
  const { me, billing, keys } = await withSession(async (api, t) => {
    const [me, billing, keys] = await Promise.all([api.me(t), api.billing(t), api.listKeys(t)]);
    return { me, billing, keys };
  }, "/app/account");
  const a = me.account;
  const sub = billing.subscription;
  const activeKeys = keys.keys.filter((k) => !k.revoked_at);
  return (
    <>
      <div className="page-head"><div><h1>Account</h1><p>Member since {formatIsoDay(a.created_at)}</p></div></div>

      <section className="card panel" style={{ padding: 20, maxWidth: 720 }}>
        <h2 style={{ fontSize: 16 }}>Profile</h2>
        <ProfileForm name={a.name} email={a.email} />
      </section>

      <section className="card panel" style={{ padding: 20, maxWidth: 720 }}>
        <h2 style={{ fontSize: 16 }}>Plan and keys</h2>
        <dl className="spec">
          <div><dt>Plan</dt><dd>{sub ? `${planById(sub.plan_id).name[0] + planById(sub.plan_id).name.slice(1).toLowerCase()}, ${sub.billing === "year" ? "yearly" : "monthly"}` : "No plan"} · <Link href="/app/billing" style={{ textDecoration: "underline" }}>Billing</Link></dd></div>
          <div><dt>Active keys</dt><dd>{activeKeys.length} · <Link href="/app/keys" style={{ textDecoration: "underline" }}>API keys</Link></dd></div>
          <div><dt>Test balance</dt><dd>{formatNumber(billing.test_balance.total)} of {formatNumber(testMode.credits_month)} credits, refilled every month</dd></div>
        </dl>
      </section>

      <section className="card panel" style={{ padding: 20, maxWidth: 720 }}>
        <div>
          <h2 style={{ fontSize: 16 }}>Session</h2>
          <p className="muted" style={{ fontSize: 14 }}>You are signed in as {a.email}.</p>
        </div>
        <form action={logout}><button type="submit" className="btn sm">Sign out</button></form>
      </section>
    </>
  );
}
