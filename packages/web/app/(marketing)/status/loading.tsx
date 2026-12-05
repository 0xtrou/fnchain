import { SkInk, SkText, Skeleton, SkeletonRoot } from "@/components/Skeleton";

const NAMES = ["Website", "Console", "API", "MCP server", "Sign-in", "Billing", "Usage"];
const WINDOWS = ["Last 24 hours", "Last 7 days", "Last 30 days", "Last 90 days"];

/** The status page's layout with its real labels; only measured values are bars. */
export default function StatusLoading() {
  return (
    <div className="wrap st-page">
      <SkeletonRoot label="Loading status">
        <header className="st-head">
          <h1 className="h1 st-title">Status</h1>
          <p className="lead">
            <SkInk>Each part of Snapfzz is checked once a minute at its public address. Every number on this page comes from those checks.</SkInk>
          </p>
        </header>
        <section className="card st-banner unknown">
          <Skeleton w={14} h={14} circle />
          <div className="stack">
            <b className="st-banner-title"><SkText w={220} /></b>
            <span className="muted"><SkText w={320} /></span>
          </div>
        </section>
        <section className="card st-figs">
          {WINDOWS.map((w) => (
            <div className="st-fig" key={w}>
              <span className="st-fl">{w}</span>
              <span className="st-fv"><SkText w="55%" /></span>
              <span className="st-fc"><SkText w="70%" /></span>
            </div>
          ))}
        </section>
        <section className="card st-list">
          <div className="st-list-head">
            <h2>Components</h2>
          </div>
          <ul className="st-comps">
            {NAMES.map((n) => (
              <li className="st-comp" key={n}>
                <div className="st-comp-top">
                  <div className="st-comp-name">
                    <b>{n}</b>
                    <Skeleton w={84} h={22} r={999} />
                  </div>
                  <div className="st-comp-nums"><SkText w={180} /></div>
                </div>
                <div className="st-bars" aria-hidden="true">
                  {Array.from({ length: 90 }, (_, i) => <Skeleton key={i} className="st-bar" />)}
                </div>
                <div className="st-axis faint">
                  <span>
                    <span className="m-hide">90 days ago</span>
                    <span className="m-only">30 days ago</span>
                  </span>
                  <span className="st-axis-mid"><SkText w={200} /></span>
                  <span>Today</span>
                </div>
              </li>
            ))}
          </ul>
        </section>
      </SkeletonRoot>
    </div>
  );
}
