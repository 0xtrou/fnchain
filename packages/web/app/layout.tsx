import type { Metadata, Viewport } from "next";
import { GeistMono } from "geist/font/mono";
import { GeistSans } from "geist/font/sans";
import { AnalyticsProvider } from "@/components/AnalyticsProvider";
import { analyticsSettings } from "@/lib/analytics/settings";
import { SITE_URL } from "@/lib/site";
import { SITE_DESCRIPTION } from "@/lib/seo/metadata";
import "./styles/base.css";
import "./styles/marketing.css";
import "./styles/dashboard.css";
import "./styles/draws.css";
import "./styles/rarity-card.css";
import "./styles/jackpot.css";
import "./styles/motion.css";
import "./styles/skeleton.css";
import "./styles/sheet.css";
import "./styles/chains.css";
import "./styles/blog.css";
import "./styles/blog-home.css";
import "./styles/status.css";
import "./styles/home.css";
import "./styles/bleed.css";
import "./styles/logs.css";
import "./styles/feedback.css";
import "./styles/auth.css";
import "./styles/consent.css";

export const metadata: Metadata = {
  metadataBase: new URL(SITE_URL),
  title: { default: "Snapfzz", template: "%s · Snapfzz" },
  description: SITE_DESCRIPTION,
  applicationName: "Snapfzz",
  alternates: { canonical: "/" },
  icons: {
    icon: [
      { url: "/brand/snapfzz-api-32.png", sizes: "32x32", type: "image/png" },
      { url: "/brand/snapfzz-api.svg", type: "image/svg+xml" },
    ],
    apple: "/brand/snapfzz-api-180.png",
  },
  openGraph: { type: "website", siteName: "Snapfzz", locale: "en_US", url: SITE_URL, title: "Snapfzz", description: SITE_DESCRIPTION },
  twitter: { card: "summary_large_image", site: "@_solo_engineer", title: "Snapfzz", description: SITE_DESCRIPTION },
};

export const viewport: Viewport = {
  width: "device-width",
  initialScale: 1,
  themeColor: [
    { media: "(prefers-color-scheme: light)", color: "#ffffff" },
    { media: "(prefers-color-scheme: dark)", color: "#0a0a0a" },
  ],
};

// Runs before first paint: the saved choice wins, otherwise the system setting.
const themeScript = `try{var t=localStorage.getItem("snapfzz-theme");if(t!=="light"&&t!=="dark"){t=matchMedia("(prefers-color-scheme: dark)").matches?"dark":"light"}document.documentElement.dataset.theme=t}catch(e){}`;

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={`${GeistSans.variable} ${GeistMono.variable}`} suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: themeScript }} />
      </head>
      <body>
        {children}
        <AnalyticsProvider settings={analyticsSettings()} />
      </body>
    </html>
  );
}
