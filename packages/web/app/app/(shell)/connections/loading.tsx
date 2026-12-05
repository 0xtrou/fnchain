import { ConnRowSkeleton, PageHeadSkeleton, SkInk, Skeleton, SkeletonRoot } from "@/components/Skeleton";

export default function ConnectionsLoading() {
  return (
    <SkeletonRoot>
      <PageHeadSkeleton title="Connected apps" sub="Apps you approved with OAuth. Each has its own daily spend limit." actions={[122]} />
      <section className="card panel" style={{ padding: 20 }}>
        <h2>Server URL</h2>
        <div className="row" style={{ gap: 8 }}>
          <div style={{ flex: 1 }}><Skeleton h={40} r={8} /></div>
          <Skeleton w={68} h={40} r={8} />
        </div>
        <p className="muted" style={{ fontSize: 13 }}><SkInk>Paste it in the app&apos;s MCP settings. Sign-in opens on first use.</SkInk></p>
      </section>
      <section className="card">
        <div className="tbl-head"><div><h2>Connected apps</h2><p><SkInk>Apps that sign in with OAuth and call APIs on your behalf.</SkInk></p></div></div>
        <ul className="conn-list">
          <ConnRowSkeleton />
          <ConnRowSkeleton />
        </ul>
      </section>
    </SkeletonRoot>
  );
}
