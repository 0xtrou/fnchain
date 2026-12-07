import { renderOg } from "@/lib/og";
import { ogCard } from "@/lib/seo/og-cards";

export const size = { width: 1200, height: 630 };
export const contentType = "image/png";
export const alt = "Snapfzz pricing: three plans and credits per call";

export default function Image() {
  return renderOg(ogCard("/pricing"));
}
