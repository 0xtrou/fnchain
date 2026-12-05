import type { Metadata, Viewport } from "next";
import { GeistMono } from "geist/font/mono";
import { GeistSans } from "geist/font/sans";
import "./styles/base.css";
import "./styles/marketing.css";
import "./styles/dashboard.css";
import "./styles/draws.css";
import "./styles/motion.css";
import "./styles/skeleton.css";
import "./styles/sheet.css";

export const metadata: Metadata = {
  title: { default: "Snapfzz API", template: "%s · Snapfzz API" },
  description:
    "Blockchain APIs for developers and AI agents. Decode, build, quote, verify and render on-chain data across EVM, Solana, TON, Sui and Bitcoin. Unsigned transactions only, no private keys.",
  icons: { icon: "/brand/snapfzz-api-32.png", apple: "/brand/snapfzz-api-180.png" },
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
      <body>{children}</body>
    </html>
  );
}
