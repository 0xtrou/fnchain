import { catalogStats } from "@/lib/catalog-stats";
import { renderOg } from "@/lib/og";

export const size = { width: 1200, height: 630 };
export const contentType = "image/png";
export const alt = "Snapfzz API catalog";

export default function Image() {
  const s = catalogStats();
  return renderOg({
    eyebrow: "API catalog",
    title: "Every API, live or coming soon",
    subtitle: `${s.live} live and ${s.planned} coming soon, with the chain, tier and price of each.`,
    meta: "snapfzz.com/catalog",
  });
}
