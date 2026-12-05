import { PageHeadSkeleton, PanelSkeleton, SkInk, Skeleton, SkeletonRoot } from "@/components/Skeleton";

export default function PreferencesLoading() {
  return (
    <SkeletonRoot>
      <PageHeadSkeleton title="Preferences" bare />
      <PanelSkeleton pad maxWidth={720}>
        <div>
          <h2 style={{ fontSize: 16 }}>Appearance</h2>
          <p className="muted" style={{ fontSize: 14 }}><SkInk>Light, dark, or follow your system. Saved in this browser.</SkInk></p>
        </div>
        <div className="seg-l"><Skeleton w={58} h={32} r={6} /><Skeleton w={54} h={32} r={6} /><Skeleton w={68} h={32} r={6} /></div>
      </PanelSkeleton>
    </SkeletonRoot>
  );
}
