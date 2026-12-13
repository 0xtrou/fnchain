"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import { useState } from "react";
import { Menu } from "./Icons";
import { Logo } from "./Logo";
import { useSignedIn } from "@/lib/use-signed-in";
import { ThemeToggle } from "./ThemeToggle";
import { BILLING_ENABLED, GITHUB_URL } from "@/lib/site";

// Pricing shows only on a deployment with billing on (ADR-054).
const links = [
  { href: "/#product", label: "Product", match: (p: string) => p === "/" },
  { href: "/docs", label: "Docs", match: (p: string) => p.startsWith("/docs") && !p.startsWith("/docs/self-host") },
  { href: "/docs/self-host", label: "Self-host", match: (p: string) => p.startsWith("/docs/self-host") },
  ...(BILLING_ENABLED ? [{ href: "/pricing", label: "Pricing", match: (p: string) => p.startsWith("/pricing") }] : []),
  { href: "/catalog", label: "Catalog", match: (p: string) => p.startsWith("/catalog") },
  { href: "/blog", label: "Blog", match: (p: string) => p.startsWith("/blog") },
];

export function SiteNav() {
  const signedIn = useSignedIn();
  const pathname = usePathname();
  const [open, setOpen] = useState(false);
  return (
    <header className="site-nav">
      <div className="wrap site-nav-row">
        <Logo />
        <nav aria-label="Main" className="m-hide nav-links">
          {links.map((l) => (
            <Link key={l.href} href={l.href} aria-current={l.match(pathname) && l.href !== "/#product" ? "page" : undefined}>
              {l.label}
            </Link>
          ))}
        </nav>
        <span style={{ flex: 1 }} />
        <ThemeToggle />
        {signedIn ? (
          <Link className="btn sm" href="/app">
            Dashboard
          </Link>
        ) : (
          <>
            <Link href="/signin" prefetch={false} className="m-hide nav-signin">
              Sign in
            </Link>
            <a className="btn dark sm" href={GITHUB_URL} target="_blank" rel="noopener noreferrer">
              View on GitHub
            </a>
          </>
        )}
        <button
          type="button"
          className="theme-toggle m-only"
          aria-label="Menu"
          aria-expanded={open}
          aria-controls="mobile-menu"
          onClick={() => setOpen((v) => !v)}
        >
          <Menu />
        </button>
      </div>
      {open && (
        <nav id="mobile-menu" aria-label="Mobile" className="wrap mobile-menu m-only" style={{ flexDirection: "column" }}>
          {links.map((l) => (
            <Link key={l.href} href={l.href} onClick={() => setOpen(false)}>
              {l.label}
            </Link>
          ))}
          {!signedIn && (
            <Link href="/signin" prefetch={false} onClick={() => setOpen(false)}>
              Sign in
            </Link>
          )}
        </nav>
      )}
    </header>
  );
}
