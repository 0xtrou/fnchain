import type { Metadata } from "next";
import Link from "next/link";
import { notFound } from "next/navigation";
import { pageMetadata } from "@/lib/seo/metadata";

type Section = { title: string; text?: string; placeholder?: string };
const docs: Record<string, { title: string; sections: Section[] }> = {
  terms: {
    title: "Terms of service",
    sections: [
      { title: "1. Who we are", placeholder: "Legal entity, registered address and contact email, from counsel" },
      { title: "2. Your account and API keys", placeholder: "Account rules, key security, agent access you grant, from counsel" },
      { title: "3. Plans, credits and payment", placeholder: "Billing through our merchant of record, renewals, prepaid credits and top-ups, refunds, from counsel" },
      { title: "4. Non-custodial service", text: "We never ask for, store or use private keys, seed phrases or mnemonics. APIs return unsigned transactions. You sign and send them yourself." },
      { title: "5. Acceptable use", placeholder: "Prohibited uses and enforcement, from counsel" },
      { title: "6. Availability and SLA", placeholder: "Uptime commitments per plan and service credits, from counsel" },
      { title: "7. Liability", placeholder: "Limitation of liability and disclaimers, from counsel" },
      { title: "8. Changes to these terms", placeholder: "Notice period and how we tell you, from counsel" },
    ],
  },
  privacy: {
    title: "Privacy policy",
    sections: [
      { title: "1. Who we are", placeholder: "Data controller and contact email, from counsel" },
      { title: "2. What we collect", text: "Your email address, the API calls your keys make (API, time, status and credits) and billing records. We do not collect private keys, seed phrases or mnemonics." },
      { title: "3. How we use it", placeholder: "Purposes and legal bases, from counsel" },
      { title: "4. Who we share it with", placeholder: "Subprocessors, including the merchant of record, from counsel" },
      { title: "5. Retention", placeholder: "How long each kind of data is kept, from counsel" },
      { title: "6. Your rights", placeholder: "Access, deletion and how to ask, from counsel" },
    ],
  },
};

type Params = { doc: string };
export function generateStaticParams(): Params[] {
  return Object.keys(docs).map((doc) => ({ doc }));
}
export async function generateMetadata({ params }: { params: Promise<Params> }): Promise<Metadata> {
  const { doc } = await params;
  // The legal text is not final, so these pages stay out of search results and the sitemap.
  return pageMetadata({ title: docs[doc]?.title ?? "Legal", description: "Snapfzz legal documents.", path: `/legal/${doc}`, noindex: true });
}

export default async function LegalPage({ params }: { params: Promise<Params> }) {
  const { doc } = await params;
  const d = docs[doc];
  if (!d) notFound();
  return (
    <div className="wrap docs-wrap" style={{ maxWidth: 1100, paddingTop: 56, gap: 56 }}>
      <aside className="docs-side m-hide">
        <b style={{ display: "block", fontSize: 12, fontWeight: 600, padding: "0 10px 6px" }}>Legal</b>
        <Link href="/legal/terms" aria-current={doc === "terms" ? "page" : undefined}>Terms of service</Link>
        <Link href="/legal/privacy" aria-current={doc === "privacy" ? "page" : undefined}>Privacy policy</Link>
      </aside>
      <article className="lg">
        <h1 style={{ fontSize: 40, lineHeight: "48px", fontWeight: 600, letterSpacing: "-0.025em" }}>{d.title}</h1>
        <p className="muted" style={{ marginTop: 8 }}>Last updated [date]</p>
        {d.sections.map((s) => (
          <section key={s.title}>
            <h2>{s.title}</h2>
            {s.text ? <p className="muted">{s.text}</p> : <span className="ph">[{s.placeholder}]</span>}
          </section>
        ))}
      </article>
    </div>
  );
}
