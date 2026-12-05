import { Skeleton, SkInk, SkeletonRoot } from "@/components/Skeleton";
import { rewards } from "@/lib/config";

// The draws board is dark in both themes, so its placeholders are dark too.
export default function DrawsLoading() {
  return (
    <div className="draws-page" data-theme="dark">
      <SkeletonRoot>
        <div className="wrap draws-top">
          <span className="draws-back">‹ Billing</span>
          <span style={{ flex: 1 }} />
          <Skeleton w={62} h={34} r={999} />
        </div>
        <div className="wrap draws-body">
          <div className="draws-board">
            <div className="draws-title">
              <span className="mark" aria-hidden="true" style={{ width: 32, height: 32, borderRadius: 9 }} />
              <h1 className="dh">Monthly<br /><span>draws</span></h1>
              <span className="draws-sub"><SkInk>Extra credits, free jobs and perk trials. Rewards apply to your account right away.</SkInk></span>
            </div>
            <div className="draws-cards">
              {rewards.map((r) => <div key={r.id} className="gslot"><span className="sk sk-pcard" aria-hidden="true" /></div>)}
            </div>
          </div>
        </div>
        <div className="draws-barwrap">
          <div className="draws-bar">
            <Skeleton w={89} h={24} r={6} style={{ margin: "0 12px 0 16px" }} />
            <Skeleton w={165} h={44} r={999} />
            <Skeleton w={118} h={24} r={6} style={{ margin: "0 8px" }} />
            <Skeleton w={100} h={48} r={999} />
            <Skeleton w={103} h={48} r={999} />
          </div>
        </div>
      </SkeletonRoot>
    </div>
  );
}
