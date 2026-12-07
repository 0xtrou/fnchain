import { legalDocs } from "@/lib/legal";
import { renderOg } from "@/lib/og";
import { legalCard } from "@/lib/seo/og-cards";

export const size = { width: 1200, height: 630 };
export const contentType = "image/png";
export const alt = "Snapfzz legal documents";
export const dynamicParams = false;

export function generateStaticParams() {
  return Object.keys(legalDocs).map((doc) => ({ doc }));
}

export default async function Image({ params }: { params: Promise<{ doc: string }> }) {
  const { doc } = await params;
  return renderOg(legalCard(doc));
}
