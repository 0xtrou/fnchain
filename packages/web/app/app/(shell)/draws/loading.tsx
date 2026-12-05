import { GachaGridSkeleton, PageHeadSkeleton, Skeleton, SkText, SkeletonRoot } from "@/components/Skeleton";
import { rewards } from "@/lib/config";

export default function DrawsLoading() {
  return (
    <SkeletonRoot>
      <PageHeadSkeleton title="Draws" sub="Extra credits, free jobs and perk trials. Rewards apply to your account right away." actions={[57]} />
      <GachaGridSkeleton count={rewards.length} label="Rewards" />
      <div className="card draws-hud">
        <div className="hud-left"><span className="fl">Draws left</span><span className="fv"><SkText w={40} /></span></div>
        <div className="hud-pity">
          <div className="hud-pity-top"><span className="fl">Legendary pity</span><span className="fc"><SkText w={52} /></span></div>
          <Skeleton h={8} r={9} />
        </div>
        <div className="hud-actions" aria-hidden="true">
          <span className="btn sk-btn">Get more draws</span>
          <span className="btn sk-btn">Draw ×1</span>
          <span className="btn sk-btn">Draw ×2</span>
        </div>
      </div>
    </SkeletonRoot>
  );
}
