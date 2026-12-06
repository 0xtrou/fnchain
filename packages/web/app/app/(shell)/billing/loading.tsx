import { ChipsSkeleton, PageHeadSkeleton, PanelSkeleton, SkInk, Skeleton, SkText, SkeletonRoot, TableCardSkeleton } from "@/components/Skeleton";

export default function BillingLoading() {
  return (
    <SkeletonRoot>
      <PageHeadSkeleton title="Billing" bare />
      <div className="cols-auto">
        <PanelSkeleton pad title="Plan" note={<span className="muted" style={{ fontSize: 13 }}>Compare plans</span>}>
          <div><span className="big-fig"><SkText w={72} /></span> <SkText w={190} /></div>
          <div className="muted" style={{ fontSize: 14 }}><SkText w={150} /></div>
          <div className="stack" style={{ gap: 6 }}>
            <div className="row" style={{ justifyContent: "space-between", fontSize: 13, gap: 8, flexWrap: "wrap" }}>
              <span className="muted">Monthly credits</span>
              <span className="num"><SkText w={140} /></span>
            </div>
            <div className="bar-track" />
          </div>
          <div><Skeleton w={98} h={32} r={8} /></div>
        </PanelSkeleton>
        <PanelSkeleton pad title="When credits run out">
          <p className="muted" style={{ fontSize: 14 }}><SkInk>Calls use monthly credits first, then top-ups. When both are used up, calls stop and nothing more is charged. Top up or change plan to continue.</SkInk></p>
        </PanelSkeleton>
      </div>

      <PanelSkeleton pad title="Credits">
        <div className="credit-figs">
          <div><span className="fl">Monthly</span><span className="cv num"><SkText w={110} /></span></div>
          <div><span className="fl">Bonus</span><span className="cv num"><SkText w={80} /></span></div>
          <div><span className="fl">Prepaid</span><span className="cv num"><SkText w={80} /></span><span className="fc">never expire</span></div>
          <div><span className="fl">Total</span><span className="cv num"><SkText w={110} /></span></div>
        </div>
      </PanelSkeleton>

      <div className="cols-auto" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(min(380px, 100%), 1fr))" }}>
        <section className="card panel" style={{ padding: 20 }}>
          <div>
            <h2>Change plan</h2>
            <p className="muted" style={{ fontSize: 13 }}><SkInk>Move to another plan or billing period. You see the price before you pay.</SkInk></p>
          </div>
          <div className="form-actions"><Skeleton w={116} h={40} r={8} /></div>
        </section>
        <section className="card panel" style={{ padding: 20 }}>
          <div>
            <h2>Add credits</h2>
            <p className="muted" style={{ fontSize: 13 }}><SkInk>Prepaid credits never expire. You see the price at checkout.</SkInk></p>
          </div>
          <div className="form-actions"><Skeleton w={109} h={40} r={8} /></div>
        </section>
      </div>

      <PanelSkeleton pad title={<>Perks <span className="muted" style={{ fontWeight: 400 }}>· <SkText w={36} /></span></>} note={<span className="muted" style={{ fontSize: 13 }}>Change perks</span>}>
        <ChipsSkeleton widths={[110, 132, 96, 120]} />
        <div className="row" style={{ justifyContent: "space-between", gap: 12, borderTop: "1px solid var(--line)", paddingTop: 14, flexWrap: "wrap" }}>
          <div>
            <b style={{ fontWeight: 500 }}>Draws</b>
            <div className="muted" style={{ fontSize: 14 }}><SkText w={260} /></div>
          </div>
          <Skeleton w={104} h={32} r={8} />
        </div>
      </PanelSkeleton>

      <TableCardSkeleton
        title="Orders"
        sub="Billed by our merchant of record"
        rows={2}
        cols={[{ h: "Date", w: 100 }, { h: "Description", w: 170, sub: 120 }, { h: "Amount", r: true, w: 64 }, { h: "Status", kind: "badge" }]}
      />
    </SkeletonRoot>
  );
}
