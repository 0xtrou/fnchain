import { KvSkeleton, PageHeadSkeleton, PanelSkeleton, Skeleton, SkText, SkeletonRoot } from "@/components/Skeleton";

export default function ProfileLoading() {
  return (
    <SkeletonRoot>
      <PageHeadSkeleton title="Profile" sub={<>Member since <SkText w={84} /></>} />
      <PanelSkeleton pad maxWidth={720}>
        <h2 style={{ fontSize: 16 }}>Your details</h2>
        <KvSkeleton labels={["Name", "Email"]} />
        <div className="form-actions"><Skeleton w={92} h={32} r={8} /></div>
      </PanelSkeleton>
      <PanelSkeleton pad maxWidth={720} title={<span style={{ fontSize: 16 }}>Plan</span>} note={<span className="muted" style={{ fontSize: 13 }}>Open billing in the console</span>}>
        <p><SkText w={200} /></p>
      </PanelSkeleton>
    </SkeletonRoot>
  );
}
