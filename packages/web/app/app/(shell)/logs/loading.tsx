import { ColGroup, LOG_COLUMNS, LogRowsSkeleton, LogsToolbarSkeleton, tableStyle, frozenClass } from "@/components/LogsParts";
import { PageHeadSkeleton, SkeletonRoot } from "@/components/Skeleton";

export default function LogsLoading() {
  return (
    <SkeletonRoot>
      <PageHeadSkeleton title="Logs" sub="Every request with its request and response. Kept 365 days. Appears about a minute after the call." />
      <section className="lg-card" aria-label="Requests">
        <LogsToolbarSkeleton />
        <div className="lg-wrap">
          <table className="lg-table" style={tableStyle}>
            <ColGroup />
            <thead>
              <tr>
                {LOG_COLUMNS.map((c) => (
                  <th key={c.id} className={`${c.right ? "r" : ""} ${frozenClass(c)}`.trim()}>
                    {c.id === "actions" ? <span className="sr">{c.label}</span> : c.label}
                  </th>
                ))}
              </tr>
            </thead>
            <LogRowsSkeleton rows={10} />
          </table>
        </div>
      </section>
    </SkeletonRoot>
  );
}
