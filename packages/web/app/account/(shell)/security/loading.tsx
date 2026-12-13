import { PageHeadSkeleton, PanelSkeleton, SkInk, Skeleton, SkText, SkeletonRoot } from "@/components/Skeleton";

export default function SecurityLoading() {
  return (
    <SkeletonRoot>
      <PageHeadSkeleton title="Security" sub="How you sign in to Fnchain." />
      <PanelSkeleton pad maxWidth={720}>
        <h2 style={{ fontSize: 16 }}>Sign-in</h2>
        <dl className="spec"><div><dt>Email</dt><dd><SkText w={190} /></dd></div></dl>
        <p className="muted" style={{ fontSize: 14 }}>
          <SkInk>Sign in with an email link, Google, Apple or X. Each one opens this account when its verified email matches. There is no password to lose.</SkInk>
        </p>
      </PanelSkeleton>
      <section className="card panel stack" style={{ padding: 20, maxWidth: 720, gap: 14 }}>
        <div>
          <h2 style={{ fontSize: 16 }}>Passkeys</h2>
          <p className="muted" style={{ fontSize: 14 }}><SkInk>Sign in with Face ID, Touch ID, Windows Hello or a security key. Add one on each device you use.</SkInk></p>
        </div>
        <div className="stack" style={{ gap: 14 }}>
          <div><Skeleton w={114} h={32} r={8} /></div>
        </div>
      </section>
      <PanelSkeleton pad maxWidth={720}>
        <div>
          <h2 style={{ fontSize: 16 }}>This device</h2>
          <p className="muted" style={{ fontSize: 14 }}><SkInk>Sign out here. Apps you connected keep working until you disconnect them in the console.</SkInk></p>
        </div>
        <div><Skeleton w={77} h={32} r={8} /></div>
      </PanelSkeleton>
    </SkeletonRoot>
  );
}
