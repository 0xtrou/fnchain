import { PageHeadSkeleton, Skeleton, SkeletonRoot, SkText } from "@/components/Skeleton";

// Same classes as the page, so nothing moves when the tickets arrive. Phones start on the list.
export default function FeedbackLoading() {
  return (
    <SkeletonRoot label="Loading feedback">
      <div className="fb-page" data-view="list">
        <PageHeadSkeleton title="Feedback" sub="What your agents reported, and the answers from the Snapfzz team." />
        <div className="card fb">
          <section className="fb-list">
            <div className="fb-tools">
              <Skeleton h={40} r={8} />
              <div className="fb-chips">{[52, 70, 88, 76].map((w, i) => <Skeleton key={i} w={w} h={28} r={999} />)}</div>
              <div className="fb-chips">{[84, 56, 64, 96, 72].map((w, i) => <Skeleton key={i} w={w} h={28} r={999} />)}</div>
            </div>
            <ul className="fb-rows">
              {[0, 1, 2, 3, 4, 5, 6].map((i) => (
                <li key={i}>
                  <div className="fb-row">
                    <span className="fb-row-top"><Skeleton w={64} h={20} r={6} /><span className="fb-api"><SkText w={110 + ((i * 23) % 40)} /></span><span className="fb-time"><SkText w={32} /></span></span>
                    <span className="fb-row-bottom"><span className="fb-preview"><SkText w={`${55 + ((i * 17) % 35)}%`} /></span></span>
                  </div>
                </li>
              ))}
            </ul>
          </section>
          <section className="fb-thread">
            <header className="fb-head">
              <div className="fb-head-main">
                <div className="fb-head-title"><Skeleton w={72} h={20} r={6} /><SkText w={120} /></div>
                <div className="fb-head-sub"><SkText w={240} /></div>
              </div>
              <Skeleton w={72} h={22} r={999} />
              <Skeleton w={32} h={32} r={6} />
            </header>
            <div className="fb-msgs">
              <div className="fb-group">
                <div className="fb-msg"><Skeleton w={72} h={16} r={4} /><Skeleton w={380} h={86} r={14} style={{ maxWidth: "100%" }} /></div>
                <div className="fb-msg"><Skeleton w={84} h={16} r={4} /><Skeleton w={320} h={66} r={14} style={{ maxWidth: "100%" }} /></div>
                <div className="fb-msg mine"><Skeleton w={220} h={42} r={14} style={{ maxWidth: "100%" }} /></div>
              </div>
            </div>
            <div className="fb-composer"><div className="fb-compose-row"><Skeleton h={40} r={8} style={{ flex: 1 }} /><Skeleton w={40} h={40} r={8} /></div></div>
          </section>
        </div>
      </div>
    </SkeletonRoot>
  );
}
