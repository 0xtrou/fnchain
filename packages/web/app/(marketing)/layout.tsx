import { cookies } from "next/headers";
import { SaleBanner } from "@/components/SaleBanner";
import { SiteFooter } from "@/components/SiteFooter";
import { SiteNav } from "@/components/SiteNav";
import { SESSION_COOKIE } from "@/lib/api/session";
import { currentSale } from "@/lib/sale";

export default async function MarketingLayout({ children }: { children: React.ReactNode }) {
  const { sale } = await currentSale();
  const signedIn = (await cookies()).has(SESSION_COOKIE);
  return (
    <>
      <SaleBanner sale={sale} />
      <SiteNav signedIn={signedIn} />
      <main>{children}</main>
      <SiteFooter />
    </>
  );
}
