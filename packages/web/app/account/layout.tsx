import type { Metadata } from "next";
import { SideNav, type NavGroup } from "@/components/SideNav";
import { withSession } from "@/lib/api";

export const metadata: Metadata = { title: { default: "Account", template: "%s · Account" }, robots: { index: false } };

const groups: NavGroup[] = [
  { items: [{ href: "/app", label: "Back to console", icon: "back" }] },
  {
    label: "Account",
    items: [
      { href: "/account", label: "Profile", icon: "user", exact: true },
      { href: "/account/security", label: "Security", icon: "shield" },
      { href: "/account/preferences", label: "Preferences", icon: "sliders" },
    ],
  },
];

export default async function AccountLayout({ children }: { children: React.ReactNode }) {
  const { me } = await withSession(async (api, t) => ({ me: await api.me(t) }), "/account");
  return (
    <div className="app-shell">
      <SideNav title={me.account.email} sub="Account" groups={groups} label="Account" />
      <div className="app-main">{children}</div>
    </div>
  );
}
