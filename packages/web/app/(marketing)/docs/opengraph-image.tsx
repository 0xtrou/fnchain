import { renderOg } from "@/lib/og";

export const size = { width: 1200, height: 630 };
export const contentType = "image/png";
export const alt = "Snapfzz documentation";

export default function Image() {
  return renderOg({ eyebrow: "Documentation", title: "Docs for the Snapfzz APIs", subtitle: "Quickstart, API reference and error codes. Generated from the code.", meta: "snapfzz.com/docs" });
}
