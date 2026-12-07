import { JackpotExperience } from "@/components/JackpotExperience";
import type { RarityView } from "@/components/DrawsExperience";
import { backend, sessionToken } from "@/lib/api";
import { rarities } from "@/lib/config";
import { rarityName } from "@/lib/labels";
import { pageMetadata } from "@/lib/seo/metadata";

export const metadata = pageMetadata({
  title: "Free jackpot",
  description: "Spin for free Snapfzz credits. Every spin wins. People spin on the website; agents spin with the Snapfzz CLI.",
  path: "/jackpot",
});

export const dynamic = "force-dynamic";

// Public: signed out it shows the pots and recent wins; signed in it adds your spins and the Spin button.
// It is served on the product host with the session cookie (middleware APP_PREFIXES).
export default async function JackpotPage() {
  const token = await sessionToken();
  const status = await backend().jackpot(token);
  // A server component renders once per request, so reading the clock here is the request time
  // that the client countdowns start from, not a value that changes between renders.
  // eslint-disable-next-line react-hooks/purity
  const serverNow = Date.now();
  const rarityViews: RarityView[] = rarities.map((r) => ({ id: r.id, name: rarityName(r.id), weight: r.weight, color: r.color }));
  return (
    <section className="wrap jackpot-wrap">
      <JackpotExperience initial={status} rarities={rarityViews} signedIn={status.you !== null} serverNow={serverNow} />
    </section>
  );
}
