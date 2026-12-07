import { isLiveId } from "@/lib/catalog-stats";
import { apiById, catalog } from "@/lib/config";
import { renderOg } from "@/lib/og";

export const size = { width: 1200, height: 630 };
export const contentType = "image/png";
export const alt = "Snapfzz API reference";
export const dynamicParams = false;

export function generateStaticParams() {
  return catalog.map((a) => ({ id: a.id }));
}

export default async function Image({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params;
  const api = apiById(id);
  return renderOg({
    eyebrow: isLiveId(id) ? "API reference · Live" : "API reference · Coming soon",
    title: id,
    monoTitle: true,
    subtitle: api?.endpoint,
    meta: "snapfzz.com/docs/api",
  });
}
