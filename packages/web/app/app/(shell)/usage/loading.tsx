import { BarsSkeleton, FigsSkeleton, PanelSkeleton, SkText, Skeleton, SkeletonRoot, TableCardSkeleton } from "@/components/Skeleton";

export default function UsageLoading() {
  return (
    <SkeletonRoot>
      <div className="page-head">
        <div><h1>Usage</h1><p className="muted">Appears about a minute after the call.</p></div>
        <div className="row" style={{ gap: 12, flexWrap: "wrap" }}>
          <div className="tabs-link"><Skeleton w={50} h={32} r={999} /><Skeleton w={51} h={32} r={999} /></div>
          <div className="tabs-link"><Skeleton w={64} h={32} r={999} /><Skeleton w={74} h={32} r={999} /><Skeleton w={74} h={32} r={999} /></div>
        </div>
      </div>
      <FigsSkeleton
        label="Totals"
        figs={[{ label: "Credits used" }, { label: "Calls" }, { label: "Failed calls", note: "0.5% · no credits used" }, { label: "Average per day", note: "credits" }]}
      />
      <PanelSkeleton title={<>Credits used <span className="muted" style={{ fontWeight: 400 }}>· per day, last 30 days</span></>}>
        <BarsSkeleton />
      </PanelSkeleton>
      <div className="two-col">
        <TableCardSkeleton title="By API" sub="Where the credits went" rows={6} cols={[{ h: "API", kind: "mono", w: 120 }, { h: "Calls", r: true, w: 44 }, { h: "Credits", kind: "meter" }]} />
        <TableCardSkeleton title="By key" sub="Credits used by each key" rows={3} cols={[{ h: "Key", w: 90 }, { h: "Calls", r: true, w: 44 }, { h: "Credits", kind: "meter" }]} />
      </div>
      <TableCardSkeleton title="By day" sub="Last 14 days" rows={14} cols={[{ h: "Date", w: 100 }, { h: "Calls", r: true, w: 44 }, { h: "Failed", r: true, w: 32 }, { h: "Credits", r: true, w: 56 }]} />
      <TableCardSkeleton
        title="Recent calls"
        sub={<>Last <SkText w={16} /> calls</>}
        rows={8}
        cols={[{ h: "Time", w: 150, sub: 190 }, { h: "API", kind: "mono", w: 120 }, { h: "Key", w: 90 }, { h: "Status", kind: "badge" }, { h: "Credits", r: true, w: 36 }, { h: "Latency", r: true, w: 50 }]}
      />
    </SkeletonRoot>
  );
}
