import { AppSide } from "@/components/AppSide";
import { withSession } from "@/lib/api";
import { planById } from "@/lib/config";

export default async function ShellLayout({ children }: { children: React.ReactNode }) {
  const { me, billing } = await withSession(async (api, t) => ({ me: await api.me(t), billing: await api.billing(t) }));
  const planId = billing.subscription?.plan_id;
  const plan = planId ? planById(planId).name[0] + planById(planId).name.slice(1).toLowerCase() : null;
  return (
    <div className="app-shell">
      <AppSide email={me.account.email} plan={plan} />
      <div className="app-main">{children}</div>
    </div>
  );
}
