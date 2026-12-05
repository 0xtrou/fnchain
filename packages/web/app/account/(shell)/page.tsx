import type { Metadata } from "next";
import Link from "next/link";
import { ProfileForm } from "@/components/ProfileForm";
import { withSession } from "@/lib/api";
import { planById } from "@/lib/config";
import { formatIsoDay } from "@/lib/pricing";

export const metadata: Metadata = { title: "Profile" };

export default async function ProfilePage() {
  const { me, billing } = await withSession(async (api, t) => ({ me: await api.me(t), billing: await api.billing(t) }), "/account");
  const a = me.account;
  const sub = billing.subscription;
  const plan = sub ? planById(sub.plan_id) : null;
  return (
    <>
      <div className="page-head"><div><h1>Profile</h1><p>Member since {formatIsoDay(a.created_at)}</p></div></div>
      <section className="card panel" style={{ padding: 20, maxWidth: 720 }}>
        <h2 style={{ fontSize: 16 }}>Your details</h2>
        <ProfileForm name={a.name} email={a.email} />
      </section>
      <section className="card panel" style={{ padding: 20, maxWidth: 720 }}>
        <div className="panel-head">
          <h2 style={{ fontSize: 16 }}>Plan</h2>
          <Link href="/app/billing" className="muted" style={{ fontSize: 13 }}>Open billing in the console</Link>
        </div>
        <p>{plan ? `${plan.name[0] + plan.name.slice(1).toLowerCase()}, billed ${sub?.billing === "year" ? "yearly" : "monthly"}` : "No plan"}</p>
      </section>
    </>
  );
}
