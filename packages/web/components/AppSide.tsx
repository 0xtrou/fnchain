"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useState } from "react";
import { logout } from "@/app/app/actions";
import { Menu } from "./Icons";
import { ThemeToggle } from "./ThemeToggle";

const items = [
  { href: "/app", label: "Overview", exact: true },
  { href: "/app/keys", label: "API keys" },
  { href: "/app/usage", label: "Usage" },
  { href: "/app/billing", label: "Billing" },
  { href: "/app/benefits", label: "Perks" },
  { href: "/app/draws", label: "Draws" },
  { href: "/app/account", label: "Account" },
];

export function AppSide({ email, plan }: { email: string; plan: string | null }) {
  const pathname = usePathname();
  const [open, setOpen] = useState(false);
  const nav = (
    <>
      {items.map((i) => {
        const cur = i.exact ? pathname === i.href : pathname.startsWith(i.href);
        return (
          <Link key={i.href} href={i.href} aria-current={cur ? "page" : undefined} onClick={() => setOpen(false)}>
            {i.label}
          </Link>
        );
      })}
    </>
  );
  return (
    <aside className="app-side">
      <div className="app-side-top">
        <Link href="/" className="logo" style={{ padding: "4px 10px 12px" }}>
          <span className="mark" aria-hidden="true" />
          Gumpbox API
        </Link>
        <span style={{ flex: 1 }} className="m-only" />
        <ThemeToggle />
        <button type="button" className="theme-toggle m-only" aria-label="Menu" aria-expanded={open} aria-controls="app-nav" onClick={() => setOpen((v) => !v)}>
          <Menu />
        </button>
      </div>
      <div className="app-acct m-hide">
        <b>{email}</b>
        {plan && <span className="faint"> · {plan}</span>}
      </div>
      <nav id="app-nav" aria-label="Dashboard" className={open ? "app-nav open" : "app-nav"}>
        {nav}
        <Link href="/docs" onClick={() => setOpen(false)} className="app-nav-extra">
          Docs
        </Link>
        <form action={logout} className="app-nav-extra">
          <button type="submit" className="linkbtn">Sign out</button>
        </form>
      </nav>
      <span style={{ flex: 1 }} className="m-hide" />
      <div className="app-foot m-hide">
        <ThemeToggle />
      </div>
    </aside>
  );
}
