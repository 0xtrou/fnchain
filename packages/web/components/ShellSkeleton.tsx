import type { ReactNode } from "react";
import type { NavGroup } from "./SideNav";
import { SkInk, Skeleton, SkText, SkeletonRoot } from "./Skeleton";

/** The sidebar and page frame of SideNav, while the layout loads the account. Same classes, so the frame does not move. */
export function ShellSkeleton({ groups, children }: { groups: NavGroup[]; children: ReactNode }) {
  return (
    <div className="app-shell">
      <aside className="app-side" aria-hidden="true">
        <div className="app-side-top">
          <span className="logo" style={{ padding: "4px 10px 12px" }}>
            <span className="mark" />
            Snapfzz API
          </span>
          <span style={{ flex: 1 }} className="m-only" />
          <span className="theme-toggle"><Skeleton w={14} h={14} r={4} /></span>
          <span className="theme-toggle m-only"><Skeleton w={14} h={14} r={4} /></span>
        </div>
        <div className="app-acct m-hide">
          <b><SkText w={150} /></b>
          <span className="faint"> · <SkText w={28} /></span>
        </div>
        <nav className="app-nav">
          {groups.map((g, gi) => (
            <div key={g.label ?? gi} className="nav-group">
              {g.label && <div className="nav-grp-label">{g.label}</div>}
              {g.items.map((i) => (
                <a key={i.href}>
                  <Skeleton w={16} h={16} r={4} />
                  <SkInk>{i.label}</SkInk>
                </a>
              ))}
            </div>
          ))}
          <div className="nav-group nav-signout"><span className="linkbtn"><SkInk>Sign out</SkInk></span></div>
        </nav>
        <span style={{ flex: 1 }} className="m-hide" />
        <div className="app-foot m-hide"><span className="theme-toggle"><Skeleton w={14} h={14} r={4} /></span></div>
      </aside>
      <div className="app-main"><SkeletonRoot>{children}</SkeletonRoot></div>
    </div>
  );
}
