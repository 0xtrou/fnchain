import { JackpotExperience } from "@/components/JackpotExperience";
import type { RarityView } from "@/components/DrawsExperience";
import { JsonLd } from "@/components/JsonLd";
import { backend, sessionToken } from "@/lib/api";
import { rarities } from "@/lib/config";
import { rarityName } from "@/lib/labels";
import { jackpotFaq } from "@/lib/seo/faq";
import { breadcrumbs, faqPage, webPage } from "@/lib/seo/jsonld";
import { metaFor, seoPage } from "@/lib/seo/pages";
import { BILLING_ENABLED,PLATFORM_URL, SITE_URL } from "@/lib/site";
import { notFound } from "next/navigation";

export const metadata = metaFor("/jackpot");

export const dynamic = "force-dynamic";

// Public: signed out it shows the pots and recent wins; signed in it adds your spins and the Spin button.
// It is served on the product host with the session cookie (middleware APP_PREFIXES).
export default async function JackpotPage() {
  // Billing is off by default on a self-hosted deployment (ADR-054).
  if (!BILLING_ENABLED) notFound();
  const token = await sessionToken();
  const status = await backend().jackpot(token);
  // A server component renders once per request, so reading the clock here is the request time
  // that the client countdowns start from, not a value that changes between renders.
  // eslint-disable-next-line react-hooks/purity
  const serverNow = Date.now();
  const rarityViews: RarityView[] = rarities.map((r) => ({ id: r.id, name: rarityName(r.id), weight: r.weight, color: r.color }));
  const page = seoPage("/jackpot");
  const faq = jackpotFaq();
  return (
    <>
      <JsonLd
        data={[
          webPage({ path: page.path, name: "Fnchain free jackpot", description: page.description, modified: page.updated, origin: PLATFORM_URL }),
          faqPage(faq),
          breadcrumbs([{ name: "Fnchain", path: SITE_URL }, { name: "Free jackpot", path: page.path }], PLATFORM_URL),
        ]}
      />
      <section className="wrap jackpot-wrap">
        <JackpotExperience initial={status} rarities={rarityViews} signedIn={status.you !== null} serverNow={serverNow} />
      </section>
      <section className="wrap jp-about" aria-labelledby="jp-about-title">
        <h2 id="jp-about-title">About the free jackpot</h2>
        <p>{page.summary}</p>
        <div className="faq">
          {faq.map((q) => (
            <details key={q.question}>
              <summary>{q.question}</summary>
              <p>{q.answer}</p>
            </details>
          ))}
        </div>
      </section>
    </>
  );
}
