import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { LEGAL_UPDATED, legalDocs, legalNav, type Block } from "@/lib/legal";
import { pageMetadata } from "@/lib/seo/metadata";

type Params = { doc: string };
// Only the pages built at deploy exist (MEM-059): anything else is a 404, never a render.
export const dynamicParams = false;

export function generateStaticParams(): Params[] {
  return Object.keys(legalDocs).map((doc) => ({ doc }));
}
export async function generateMetadata({ params }: { params: Promise<Params> }): Promise<Metadata> {
  const { doc } = await params;
  // The legal text is not final, so these pages stay out of search results and the sitemap.
  return pageMetadata({ title: legalDocs[doc]?.title ?? "Legal", description: "Snapfzz legal documents.", path: `/legal/${doc}`, noindex: true });
}

function Blocks({ blocks }: { blocks: Block[] }) {
  return (
    <>
      {blocks.map((b, i) =>
        typeof b === "string" ? (
          <p key={i} className="muted">{b}</p>
        ) : (
          <ul key={i} className="muted" style={{ paddingLeft: 20, display: "grid", gap: 6 }}>
            {b.list.map((li) => <li key={li}>{li}</li>)}
          </ul>
        ),
      )}
    </>
  );
}

export default async function LegalPage({ params }: { params: Promise<Params> }) {
  const { doc } = await params;
  const d = legalDocs[doc];
  if (!d) notFound();
  return (
    <div className="wrap docs-wrap" style={{ maxWidth: 1100, paddingTop: 56, gap: 56 }}>
      <aside className="docs-side m-hide">
        <b style={{ display: "block", fontSize: 12, fontWeight: 600, padding: "0 10px 6px" }}>Legal</b>
        {legalNav.map((n) => (
          <Link key={n.slug} href={`/legal/${n.slug}`} aria-current={doc === n.slug ? "page" : undefined}>{n.label}</Link>
        ))}
      </aside>
      <article className="lg">
        <h1 style={{ fontSize: 40, lineHeight: "48px", fontWeight: 600, letterSpacing: "-0.025em" }}>{d.title}</h1>
        <p className="muted" style={{ marginTop: 8 }}>Last updated {LEGAL_UPDATED}. This is a draft: items in brackets are for counsel to complete.</p>
        {d.intro ? <p className="muted">{d.intro}</p> : null}
        {d.sections.map((s) => (
          <section key={s.title} id={s.id}>
            <h2>{s.title}</h2>
            {s.body ? <Blocks blocks={s.body} /> : null}
            {s.placeholder ? <span className="ph">[{s.placeholder}]</span> : null}
          </section>
        ))}
      </article>
    </div>
  );
}
