import Link from "next/link";
import { CookieSettingsLink } from "@/components/AnalyticsProvider";
import { analyticsSettings } from "@/lib/analytics/settings";
import { STATUS_URL } from "@/lib/site";

export function SiteFooter() {
  return (
    <footer className="site-footer">
      <div className="wrap footer-inner">
        <div className="footer-grid m-2col">
          <div className="m-span stack" style={{ gap: 12 }}>
            <span className="logo">
              <span className="mark" aria-hidden="true" />
              Snapfzz
            </span>
            <span className="muted" style={{ fontSize: 14, maxWidth: 240 }}>
              Blockchain APIs for developers and agents.
            </span>
          </div>
          <div className="fcol">
            <b>Product</b>
            <Link href="/catalog">APIs</Link>
            <Link href="/docs">MCP server</Link>
            <Link href="/pricing">Pricing</Link>
          </div>
          <div className="fcol">
            <b>Developers</b>
            <Link href="/docs">Docs</Link>
            <Link href="/docs/api">API reference</Link>
            <Link href="/docs/http">HTTP</Link>
          </div>
          <div className="fcol">
            <b>Company</b>
            <Link href="/blog">Blog</Link>
            <a href={STATUS_URL} target="_blank" rel="noopener">Status</a>
            <a href="https://x.com/_solo_engineer" target="_blank" rel="noopener noreferrer">X (@_solo_engineer)</a>
            <Link href="/signin" prefetch={false}>Sign in</Link>
          </div>
          <div className="fcol">
            <b>Legal</b>
            <Link href="/legal/terms">Terms of service</Link>
            <Link href="/legal/privacy">Privacy policy</Link>
            <Link href="/legal/disclaimer">Disclaimer and permitted use</Link>
            <CookieSettingsLink enabled={analyticsSettings() !== null} />
          </div>
        </div>
        <div className="footer-base">
          <span>© 2026 Snapfzz</span>
        </div>
      </div>
    </footer>
  );
}
