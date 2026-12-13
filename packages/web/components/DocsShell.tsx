import Link from "next/link";
import { CHAIN_ORDER, catalogStats } from "@/lib/catalog-stats";
import { apiById, catalog } from "@/lib/config";
import { chainName } from "@/lib/labels";
import { DocsSearch } from "@/components/DocsSearch";
import { STATUS_URL } from "@/lib/site";

/** `newTab`: another site, opened in a new tab. */
type Item = { href: string; label: string; badge?: string; count?: number; external?: boolean; newTab?: boolean };
type Group = { group: string; items: Item[] };

const CHAINS = [...CHAIN_ORDER, "multi"];

/** API reference by chain; the count is the chain's live APIs. */
function apiChains(): Item[] {
  const live = new Set(catalogStats().liveIds);
  return CHAINS.filter((c) => catalog.some((a) => a.chain === c)).map((c) => ({
    href: `/docs/api/${c}`,
    label: chainName(c),
    count: catalog.filter((a) => a.chain === c && live.has(a.id)).length,
  }));
}

/** The menu item a page belongs to: an API page belongs to its chain. */
function activeHref(active: string): string {
  const id = active.startsWith("/docs/api/") ? active.slice("/docs/api/".length) : null;
  const chain = id ? apiById(id)?.chain : undefined;
  return chain ? `/docs/api/${chain}` : active;
}

function nav(): Group[] {
  return [
    { group: "Get started", items: [{ href: "/docs", label: "Overview" }] },
    {
      group: "Connect",
      items: [
        { href: "/docs/mcp", label: "MCP" },
        { href: "/docs/http", label: "HTTP" },
        { href: "/docs/mcpfs", label: "mcpfs", badge: "Preview" },
        { href: "/docs/cli", label: "CLI" },
        { href: "/docs/self-host", label: "Self-host" },
      ],
    },
    { group: "API reference", items: [{ href: "/docs/api", label: "All APIs" }, ...apiChains()] },
    {
      group: "Resources",
      items: [
        { href: "/docs/errors", label: "Error codes" },
        { href: "/openapi.json", label: "OpenAPI spec", external: true },
        { href: "/llms.txt", label: "llms.txt", external: true },
        { href: "/llms-full.txt", label: "llms-full.txt", external: true },
        ...(STATUS_URL ? [{ href: STATUS_URL, label: "Status", external: true, newTab: true }] : []),
      ],
    },
  ];
}

function NavLinks({ active }: { active: string }) {
  const current = activeHref(active);
  return nav().map((g) => (
    <div key={g.group} className="docs-nav-group">
      <div className="docs-grp">{g.group}</div>
      {g.items.map((i) => {
        const body = (
          <>
            <span className="docs-nav-label">{i.label}</span>
            {i.badge && <span className="docs-nav-badge">{i.badge}</span>}
            {i.count ? <span className="docs-nav-count">{i.count}</span> : null}
            {i.external && <span className="docs-nav-ext" aria-hidden>↗</span>}
          </>
        );
        return i.external ? (
          <a key={i.href} href={i.href} {...(i.newTab ? { target: "_blank", rel: "noopener" } : {})}>{body}</a>
        ) : (
          <Link key={i.href} href={i.href} aria-current={i.href === current ? "page" : undefined}>{body}</Link>
        );
      })}
    </div>
  ));
}

export function DocsShell({ active, toc, wide, children }: { active: string; toc?: { id: string; label: string }[]; wide?: boolean; children: React.ReactNode }) {
  return (
    <div className="wrap docs-wrap">
      <aside className="docs-side m-hide" aria-label="Docs">
        <DocsSearch />
        <NavLinks active={active} />
      </aside>
      <div className="docs-search-m">
        <DocsSearch />
      </div>
      <details className="docs-side-m">
        <summary>Docs menu</summary>
        <div className="docs-side">
          <NavLinks active={active} />
        </div>
      </details>
      <article className={wide ? "docs-article wide" : "docs-article"}>{children}</article>
      {toc && (
        <nav className="docs-toc m-hide" aria-label="On this page">
          <b>On this page</b>
          {toc.map((t) => (
            <a key={t.id} href={`#${t.id}`}>
              {t.label}
            </a>
          ))}
        </nav>
      )}
    </div>
  );
}
