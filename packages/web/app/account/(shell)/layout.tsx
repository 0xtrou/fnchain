import { AnalyticsIdentity } from "@/components/AnalyticsIdentity";
import { SideNav } from "@/components/SideNav";
import { withSession } from "@/lib/api";
import { accountGroups } from "@/lib/nav";

export default async function AccountLayout({ children }: { children: React.ReactNode }) {
  const { me } = await withSession(async (api, t) => ({ me: await api.me(t) }), "/account");
  return (
    <div className="app-shell">
      <AnalyticsIdentity accountId={me.account.id} createdAt={me.account.created_at} />
      <SideNav title={me.account.email} sub="Account" groups={accountGroups} label="Account" />
      <div className="app-main">{children}</div>
    </div>
  );
}
