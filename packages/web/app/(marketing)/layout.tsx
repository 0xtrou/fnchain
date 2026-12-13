import { SaleBanner } from "@/components/SaleBanner";
import { SiteFooter } from "@/components/SiteFooter";
import { SiteNav } from "@/components/SiteNav";
import { saleVariants } from "@/lib/sale";
import { BILLING_ENABLED } from "@/lib/site";

// Prerendered (MEM-059): nothing here reads the request. The sale banner follows the visitor's clock and the
// nav's "Sign in" or "Dashboard" follows a hint cookie, both in the browser after load. Never import
// next/headers or call connection() in this layout or in a page under it: tests/static-marketing.test.ts fails on it.
export default function MarketingLayout({ children }: { children: React.ReactNode }) {
  return (
    <>
      {BILLING_ENABLED && <SaleBanner variants={saleVariants()} />}
      <SiteNav />
      <main>{children}</main>
      <SiteFooter />
    </>
  );
}
