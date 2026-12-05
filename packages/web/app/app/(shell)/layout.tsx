import { SideNav, type NavGroup } from "@/components/SideNav";
import { withSession } from "@/lib/api";
import { planById } from "@/lib/config";

const groups: NavGroup[] = [
  { items: [{ href: "/app", label: "Overview", icon: "overview", exact: true }] },
  {
    label: "Build",
    items: [
      { href: "/app/keys", label: "API keys", icon: "key" },
      { href: "/app/connections", label: "Connected apps", icon: "apps" },
      { href: "/app/usage", label: "Usage", icon: "usage" },
    ],
  },
  {
    label: "Billing",
    items: [
      { href: "/app/billing", label: "Plan and credits", icon: "card" },
      { href: "/app/benefits", label: "Perks", icon: "perks" },
      { href: "/app/draws", label: "Draws", icon: "draws" },
    ],
  },
  {
    label: "Resources",
    items: [
      { href: "/docs", label: "Docs", icon: "book" },
      { href: "/account", label: "Account settings", icon: "user" },
    ],
  },
];

export default async function ShellLayout({ children }: { children: React.ReactNode }) {
  const { me, billing } = await withSession(async (api, t) => ({ me: await api.me(t), billing: await api.billing(t) }));
  const planId = billing.subscription?.plan_id;
  const plan = planId ? planById(planId).name[0] + planById(planId).name.slice(1).toLowerCase() : null;
  return (
    <div className="app-shell">
      <SideNav title={me.account.email} sub={plan} groups={groups} label="Console" />
      <div className="app-main">{children}</div>
    </div>
  );
}
