import { catalogStats } from "@/lib/catalog-stats";
import { renderOg } from "@/lib/og";

export const size = { width: 1200, height: 630 };
export const contentType = "image/png";
export const alt = "Snapfzz: blockchain APIs for developers and agents";

export default function Image() {
  const s = catalogStats();
  return renderOg({
    eyebrow: "Blockchain APIs",
    title: "Decode, build, quote and verify on-chain",
    subtitle: "Unsigned transactions only, no private keys.",
    chips: ["EVM live", `${s.live} live APIs`, "MCP server"],
    meta: "MCP and HTTP",
  });
}
