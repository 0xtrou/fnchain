import { renderOg } from "@/lib/og";

export const size = { width: 1200, height: 630 };
export const contentType = "image/png";
export const alt = "Snapfzz pricing";

export default function Image() {
  return renderOg({ eyebrow: "Pricing", title: "Plans and credits", subtitle: "Three plans. Pay per call in credits. A failed call costs nothing.", meta: "snapfzz.com/pricing" });
}
