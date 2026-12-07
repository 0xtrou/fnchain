import { JACKPOT_ALT, renderJackpotOg } from "@/lib/og-jackpot";

export const size = { width: 1200, height: 630 };
export const contentType = "image/png";
export const alt = JACKPOT_ALT;

export default function Image() {
  return renderJackpotOg();
}
