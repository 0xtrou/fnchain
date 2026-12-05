import { BenefitSkeleton, PageHeadSkeleton, Skeleton, SkText, SkeletonRoot } from "@/components/Skeleton";
import { benefits } from "@/lib/config";
import { benefitDescription, benefitName } from "@/lib/labels";

export default function BenefitsLoading() {
  return (
    <SkeletonRoot>
      <PageHeadSkeleton title="Perks" sub="Pick the perks that fit your plan. Higher plans unlock more." />
      <div className="row" style={{ justifyContent: "space-between", gap: 12, flexWrap: "wrap" }}>
        <p className="muted" style={{ fontSize: 14 }}><SkText w={90} /> picked</p>
        <Skeleton w={110} h={32} r={8} />
      </div>
      <ul className="benefit-grid" style={{ listStyle: "none", margin: 0, padding: 0 }}>
        {benefits.map((b) => <BenefitSkeleton key={b.id} name={benefitName(b.id)} description={benefitDescription(b.id)} />)}
      </ul>
    </SkeletonRoot>
  );
}
