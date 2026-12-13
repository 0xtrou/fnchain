import Link from "next/link";
import { CookieSettingsLink } from "@/components/AnalyticsProvider";
import { analyticsSettings } from "@/lib/analytics/settings";
import { BILLING_ENABLED, GITHUB_URL, STATUS_URL } from "@/lib/site";

export function SiteFooter() {
  return (
    <footer className="site-footer">
      <div className="wrap footer-inner">
        <div className="footer-grid m-2col">
          <div className="m-span stack" style={{ gap: 12 }}>
            <span className="logo">
              <span className="mark" aria-hidden="true" />
              Fnchain
            </span>
            <span className="muted" style={{ fontSize: 14, maxWidth: 240 }}>
              Open-source functional blockchain APIs you host yourself. MIT licensed.
            </span>
          </div>
          <div className="fcol">
            <b>Product</b>
            <Link href="/catalog">APIs</Link>
            <Link href="/docs">MCP server</Link>
            {BILLING_ENABLED && <Link href="/pricing">Pricing</Link>}
          </div>
          <div className="fcol">
            <b>Developers</b>
            <Link href="/docs">Docs</Link>
            <Link href="/docs/self-host">Self-host</Link>
            <Link href="/docs/api">API reference</Link>
            <Link href="/docs/http">HTTP</Link>
          </div>
          <div className="fcol">
            <b>Project</b>
            <a href={GITHUB_URL} target="_blank" rel="noopener noreferrer">GitHub</a>
            <Link href="/blog">Blog</Link>
            {STATUS_URL && <a href={STATUS_URL} target="_blank" rel="noopener">Status</a>}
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
          <span>© 2026 Fnchain contributors · MIT licence</span>
        </div>
      </div>
    </footer>
  );
}
