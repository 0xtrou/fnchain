import { notFound } from "next/navigation";
import { errorByCode, errorDocs } from "@/lib/errors-docs";
import { renderOg } from "@/lib/og";
import { errorCard } from "@/lib/seo/og-cards";

export const size = { width: 1200, height: 630 };
export const contentType = "image/png";
export const alt = "Snapfzz error code";
export const dynamicParams = false;

export function generateStaticParams() {
  return errorDocs.map((e) => ({ code: e.code }));
}

export default async function Image({ params }: { params: Promise<{ code: string }> }) {
  const { code } = await params;
  const e = errorByCode(code);
  if (!e) notFound();
  return renderOg(errorCard(e));
}
