import { renderOg } from "@/lib/og";
import { ogCard } from "@/lib/seo/og-cards";

export const size = { width: 1200, height: 630 };
export const contentType = "image/png";
export const alt = "Connect Snapfzz with MCP";

export default function Image() {
  return renderOg(ogCard("/docs/mcp"));
}
