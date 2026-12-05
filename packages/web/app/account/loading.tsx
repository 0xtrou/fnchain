import { ShellSkeleton } from "@/components/ShellSkeleton";
import { PageHeadSkeleton, PanelSkeleton, SkText } from "@/components/Skeleton";
import { accountGroups } from "@/lib/nav";

// Shown while the account layout loads the account, before we know which page it is.
export default function AccountLoading() {
  return (
    <ShellSkeleton groups={accountGroups}>
      <PageHeadSkeleton bare />
      <PanelSkeleton pad maxWidth={720}>
        <p><SkText w="40%" /></p>
        <p><SkText w="65%" /></p>
      </PanelSkeleton>
    </ShellSkeleton>
  );
}
