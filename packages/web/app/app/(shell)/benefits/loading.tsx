import { BenefitSkeleton, PageHeadSkeleton, Skeleton, SkInk, SkText, SkeletonRoot } from "@/components/Skeleton";
import { benefits } from "@/lib/config";
import { benefitDescription, benefitName } from "@/lib/labels";

export default function BenefitsLoading() {
  return (
    <SkeletonRoot>
      <PageHeadSkeleton title="Perks" sub="Pick the perks that fit your plan. Higher plans unlock more." />
      <section className="card perk-hud">
        <div className="perk-count">
          <span className="fl">Perk slots</span>
          <span className="fv"><SkText w={80} /></span>
          <span className="fc"><SkInk>Slots come with your plan.</SkInk></span>
        </div>
        <div className="perk-pips" aria-hidden="true">
          {[0, 1, 2].map((i) => <Skeleton key={i} w={40} h={40} r={12} />)}
        </div>
        <Skeleton w={110} h={32} r={8} />
      </section>
      <ul className="benefit-grid" style={{ listStyle: "none", margin: 0, padding: 0 }}>
        {benefits.map((b) => <BenefitSkeleton key={b.id} name={benefitName(b.id)} description={benefitDescription(b.id)} />)}
      </ul>
    </SkeletonRoot>
  );
}
