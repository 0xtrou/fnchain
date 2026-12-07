"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useState } from "react";
import { logout } from "@/app/app/actions";
import { Menu } from "./Icons";
import { ThemeToggle } from "./ThemeToggle";

export type IconName = "overview" | "key" | "apps" | "usage" | "card" | "perks" | "draws" | "jackpot" | "book" | "user" | "shield" | "sliders" | "back" | "feedback" | "status";
/** `external`: another site, opened in a new tab. */
export type NavItem = { href: string; label: string; icon: IconName; exact?: boolean; external?: boolean };
export type NavGroup = { label?: string; items: NavItem[] };

const paths: Record<IconName, string> = {
  overview: "M4 4h7v7H4zM13 4h7v4h-7zM13 10h7v10h-7zM4 13h7v7H4z",
  key: "M14.5 9.5a4 4 0 1 1-1.2 2.8L4 21v-3l2-2v-2h2l2-2 1.3-1.3",
  apps: "M10 13a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 11a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1",
  usage: "M4 20V10M10 20V4M16 20v-8M22 20H2",
  card: "M3 6h18v12H3zM3 10h18M7 15h3",
  perks: "M12 3l2.6 5.6 6.1.7-4.5 4.2 1.2 6L12 16.5 6.6 19.5l1.2-6L3.3 9.3l6.1-.7z",
  draws: "M5 5h14v14H5zM9 9h.01M15 9h.01M12 12h.01M9 15h.01M15 15h.01",
  jackpot: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm0 4v10M9 9.5c0-1 1.3-1.8 3-1.8s3 .8 3 1.8-1.3 1.6-3 1.6-3 .8-3 1.9 1.3 1.8 3 1.8 3-.8 3-1.8",
  book: "M5 4h10a4 4 0 0 1 4 4v12H9a4 4 0 0 1-4-4zM5 16a4 4 0 0 1 4-4h10",
  user: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM4 21a8 8 0 0 1 16 0",
  shield: "M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6zM9 12l2 2 4-4",
  sliders: "M4 7h10M18 7h2M4 17h2M10 17h10M14 5v4M8 15v4",
  back: "M15 5l-7 7 7 7",
  feedback: "M4 5h16v11H9l-5 4zM8 9h8M8 12h5",
  status: "M3 12h4l3-7 4 14 3-7h4",
};

function Icon({ name }: { name: IconName }) {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className="nav-ico">
      <path d={paths[name]} />
    </svg>
  );
}

const accountLinks: { href: string; label: string; icon: IconName }[] = [
  { href: "/account", label: "Profile", icon: "user" },
  { href: "/account/security", label: "Security", icon: "shield" },
  { href: "/account/preferences", label: "Preferences", icon: "sliders" },
  { href: "/app/billing", label: "Plan and credits", icon: "card" },
];

export function SideNav({ title, sub, groups, signOut = true, label }: { title: string; sub?: string | null; groups: NavGroup[]; signOut?: boolean; label: string }) {
  const pathname = usePathname();
  const [open, setOpen] = useState(false);
  return (
    <aside className="app-side">
      <div className="app-side-top">
        <Link href="/" className="logo" style={{ padding: "4px 10px 12px" }}>
          <span className="mark" aria-hidden="true" />
          Snapfzz
        </Link>
        <span style={{ flex: 1 }} className="m-only" />
        <ThemeToggle />
        <button type="button" className="theme-toggle m-only" aria-label="Menu" aria-expanded={open} aria-controls="side-nav" onClick={() => setOpen((v) => !v)}>
          <Menu />
        </button>
      </div>
      <nav id="side-nav" aria-label={label} className={open ? "app-nav open" : "app-nav"}>
        {groups.map((g, gi) => (
          <div key={g.label ?? gi} className="nav-group" role="group" aria-label={g.label}>
            {g.label && <div className="nav-grp-label">{g.label}</div>}
            {g.items.map((i) => {
              if (i.external)
                return (
                  <a key={i.href} href={i.href} target="_blank" rel="noopener" onClick={() => setOpen(false)}>
                    <Icon name={i.icon} />
                    {i.label}
                  </a>
                );
              const cur = i.exact ? pathname === i.href : pathname === i.href || pathname.startsWith(`${i.href}/`);
              return (
                <Link key={i.href} href={i.href} aria-current={cur ? "page" : undefined} onClick={() => setOpen(false)}>
                  <Icon name={i.icon} />
                  {i.label}
                </Link>
              );
            })}
          </div>
        ))}
        <div className="nav-group m-only">
          <Link href="/account" onClick={() => setOpen(false)}>
            <Icon name="user" />
            Account
          </Link>
        </div>
        {signOut && (
          <form action={logout} className="nav-group nav-signout m-only">
            <button type="submit" className="linkbtn">Sign out</button>
          </form>
        )}
      </nav>
      <span style={{ flex: 1 }} className="m-hide" />
      <div className="app-foot m-hide">
        <div className="acct-menu">
          <Link href="/account" className="acct-chip" aria-haspopup="menu" title={sub ? `${title} · ${sub}` : title}>
            <span className="acct-avatar" aria-hidden="true">{title.slice(0, 1).toUpperCase()}</span>
            <span className="acct-txt">
              <b>{title}</b>
              {sub && <span>{sub}</span>}
            </span>
          </Link>
          <div className="acct-pop" role="menu" aria-label="Account">
            <div className="acct-pop-head">
              <b>{title}</b>
              {sub && <span>{sub}</span>}
            </div>
            {accountLinks.map((l) => (
              <Link key={l.href} href={l.href} role="menuitem">
                <Icon name={l.icon} />
                {l.label}
              </Link>
            ))}
            {signOut && (
              <form action={logout} className="acct-pop-sep">
                <button type="submit" role="menuitem">
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" className="nav-ico"><path d="M15 4h4v16h-4M10 8l-4 4 4 4M6 12h11" /></svg>
                  Sign out
                </button>
              </form>
            )}
          </div>
        </div>
        <div className="acct-actions">
          <ThemeToggle />
        </div>
      </div>
    </aside>
  );
}
