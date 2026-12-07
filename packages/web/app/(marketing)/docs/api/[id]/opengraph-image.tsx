import { REFERENCE_CHAINS, chainCounts, isReferenceChain } from "@/components/docs/ChainReference";
import { apiById, catalog } from "@/lib/config";
import { renderOg } from "@/lib/og";
import { apiCard, chainCard } from "@/lib/seo/og-cards";

export const size = { width: 1200, height: 630 };
export const contentType = "image/png";
export const alt = "Snapfzz API reference";
export const dynamicParams = false;

export function generateStaticParams() {
  return [...REFERENCE_CHAINS.filter((c) => chainCounts(c).list.length).map((id) => ({ id })), ...catalog.map((a) => ({ id: a.id }))];
}

export default async function Image({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  return renderOg(isReferenceChain(id) ? chainCard(id) : apiCard(apiById(id), id));
}
