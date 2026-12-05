import { ShellSkeleton } from "@/components/ShellSkeleton";
import { PageHeadSkeleton, PanelSkeleton, SkText } from "@/components/Skeleton";
import { consoleGroups } from "@/lib/nav";

// Shown while the console layout loads the account, before we know which page it is.
export default function ConsoleLoading() {
  return (
    <ShellSkeleton groups={consoleGroups}>
      <PageHeadSkeleton bare />
      <PanelSkeleton pad>
        <p><SkText w="40%" /></p>
        <p><SkText w="65%" /></p>
        <p><SkText w="30%" /></p>
      </PanelSkeleton>
    </ShellSkeleton>
  );
}
