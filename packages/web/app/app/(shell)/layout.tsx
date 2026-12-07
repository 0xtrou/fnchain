import { AnalyticsIdentity } from "@/components/AnalyticsIdentity";
import { SideNav } from "@/components/SideNav";
import { withSession } from "@/lib/api";
import { planById } from "@/lib/config";
import { consoleGroups } from "@/lib/nav";

export default async function ShellLayout({ children }: { children: React.ReactNode }) {
  const { me, billing } = await withSession(async (api, t) => ({ me: await api.me(t), billing: await api.billing(t) }));
  const planId = billing.subscription?.plan_id;
  const plan = planId ? planById(planId).name[0] + planById(planId).name.slice(1).toLowerCase() : null;
  return (
    <div className="app-shell">
      <AnalyticsIdentity accountId={me.account.id} planId={planId ?? null} createdAt={me.account.created_at} />
      <SideNav title={me.account.email} sub={plan} groups={consoleGroups} label="Console" />
      <div className="app-main">{children}</div>
    </div>
  );
}
