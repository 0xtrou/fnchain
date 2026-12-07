import type { Metadata } from "next";
import { privateMetadata } from "@/lib/seo/metadata";

export const metadata: Metadata = privateMetadata("Account", "%s · Account");

export default function AccountRootLayout({ children }: { children: React.ReactNode }) {
  return children;
}
