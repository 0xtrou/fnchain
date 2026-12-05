import Link from "next/link";

const nav: { group: string; items: { href: string; label: string }[] }[] = [
  {
    group: "Get started",
    items: [
      { href: "/docs", label: "Connect an agent" },
      { href: "/docs#cli", label: "CLI" },
      { href: "/docs#http", label: "HTTP and curl" },
    ],
  },
  {
    group: "API reference",
    items: [
      { href: "/docs/api", label: "All APIs" },
      { href: "/catalog", label: "Catalog browser" },
      { href: "/docs/errors", label: "Errors" },
      { href: "/llms.txt", label: "llms.txt" },
      { href: "/openapi.json", label: "OpenAPI" },
    ],
  },
  { group: "Account", items: [{ href: "/app/keys", label: "API keys" }, { href: "/pricing", label: "Credits and plans" }] },
];

export function DocsShell({ active, toc, children }: { active: string; toc?: { id: string; label: string }[]; children: React.ReactNode }) {
  return (
    <div className="wrap docs-wrap">
      <aside className="docs-side m-hide">
        {nav.map((g) => (
          <div key={g.group}>
            <div className="docs-grp">{g.group}</div>
            {g.items.map((i) => (
              <Link key={i.href} href={i.href} aria-current={i.href === active ? "page" : undefined}>
                {i.label}
              </Link>
            ))}
          </div>
        ))}
      </aside>
      <article className="docs-article">{children}</article>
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
