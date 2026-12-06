import { BarsSkeleton, FigsSkeleton, PageHeadSkeleton, PanelSkeleton, Skeleton, SkText, SkeletonRoot, TableCardSkeleton } from "@/components/Skeleton";

export default function OverviewLoading() {
  return (
    <SkeletonRoot>
      <PageHeadSkeleton title="Overview" sub={<>Last 30 days · from <SkText w={48} /></>} actions={[134, 95]} />
      <FigsSkeleton
        figs={[
          { label: "Credits used", note: "▲ 29% from 621,259 before" },
          { label: "Credits left", note: "of 20,000 a month · renews 1 Jan 2027" },
          { label: "Calls", note: "▲ 33% from 111,623 before" },
          { label: "Failed calls", note: "715 calls · no credits used" },
        ]}
      />
      <PanelSkeleton
        title={<>Credits used <span className="muted" style={{ fontWeight: 400 }}>· per day, last 30 days</span></>}
        note={<span className="muted" style={{ fontSize: 13 }}><SkText w={72} /></span>}
      >
        <BarsSkeleton />
      </PanelSkeleton>
      <div className="two-col">
        <TableCardSkeleton
          title="API keys"
          sub="Credits used by each key"
          action={106}
          rows={2}
          cols={[{ h: "Key", w: 90, sub: 110 }, { h: "Calls", r: true, w: 44 }, { h: "Share of credits", kind: "meter" }]}
        />
        <section className="card" style={{ minWidth: 0 }}>
          <div className="tbl-head">
            <div><h2>Recent calls</h2><p>Last <SkText w={14} /> calls from all keys</p></div>
            <Skeleton w={74} h={32} r={8} />
          </div>
          <ul className="calls">
            {[0, 1, 2, 3, 4].map((i) => (
              <li key={i}>
                <div className="top"><span className="mono"><SkText w={110} /></span><span className="faint" style={{ fontSize: 12 }}><SkText w={150} /></span></div>
                <div className="muted" style={{ fontSize: 14 }}><SkText w={120} /></div>
              </li>
            ))}
          </ul>
        </section>
      </div>
    </SkeletonRoot>
  );
}
