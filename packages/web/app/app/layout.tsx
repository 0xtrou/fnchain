import type { Metadata } from "next";

export const metadata: Metadata = { title: { default: "Dashboard", template: "%s · Gumpbox API" }, robots: { index: false } };

export default function AppRootLayout({ children }: { children: React.ReactNode }) {
  return children;
}
