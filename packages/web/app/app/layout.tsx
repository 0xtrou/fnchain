import type { Metadata } from "next";
import { privateMetadata } from "@/lib/seo/metadata";

export const metadata: Metadata = privateMetadata("Dashboard", "%s · Fnchain");

export default function AppRootLayout({ children }: { children: React.ReactNode }) {
  return children;
}
