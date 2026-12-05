import type { Metadata } from "next";

export const metadata: Metadata = { title: { default: "Account", template: "%s · Account" }, robots: { index: false } };

export default function AccountRootLayout({ children }: { children: React.ReactNode }) {
  return children;
}
