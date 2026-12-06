// Credits (ADR-029). One credit is USD 0.01 at list price; the app counts integer millicredits
// (1 credit = 1000 mc), like the backend. The wire and the config carry credits: decimal strings
// with at most three decimals ("0.005", "2999.995") or whole numbers (3000). No floats.

/** Millicredits in one credit. */
export const MC_PER_CREDIT = 1000;

const DECIMAL = /^(-?)(\d+)(?:\.(\d{1,3}))?$/;

/** A credit amount ("0.005", "3000", or a whole number 3000) as integer millicredits. */
export function toMc(credits: string | number): number {
  if (typeof credits === "number") {
    if (!Number.isSafeInteger(credits)) throw new Error(`not a whole number of credits: ${credits}`);
    return credits * MC_PER_CREDIT;
  }
  const m = DECIMAL.exec(credits);
  if (!m) throw new Error(`not a credit amount: ${JSON.stringify(credits)}`);
  const mc = Number(m[2]) * MC_PER_CREDIT + Number((m[3] ?? "").padEnd(3, "0"));
  return m[1] ? -mc : mc;
}

/** `toMc` for nullable values. */
export const toMcOrNull = (c: string | number | null | undefined): number | null => (c === null || c === undefined ? null : toMc(c));

/** Millicredits as the plain credit string the API takes and sends: 1 → "0.001", 3000000 → "3000". */
export function creditString(mc: number): string {
  const sign = mc < 0 ? "-" : "";
  const abs = Math.abs(Math.trunc(mc));
  const frac = String(abs % MC_PER_CREDIT).padStart(3, "0").replace(/0+$/, "");
  return `${sign}${Math.floor(abs / MC_PER_CREDIT)}${frac ? `.${frac}` : ""}`;
}

/** Millicredits for people: thousands separators, up to three decimals ("2,999.995", "0.001"). */
export function formatCredits(mc: number): string {
  const [whole = "0", frac] = creditString(mc).split(".");
  const grouped = whole.replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return frac ? `${grouped}.${frac}` : grouped;
}

/** The list price of `mc` millicredits in USD, exact: 1 mc at 1 cent a credit is "$0.00001". */
export function usdForMc(mc: number, centsPerCredit: number): string {
  // 1 mc at 1 cent a credit is 1/1000 cent, or 1/100000 dollar.
  const units = Math.abs(mc) * centsPerCredit;
  const dollars = Math.floor(units / 100_000);
  let frac = String(units % 100_000).padStart(5, "0").replace(/0+$/, "");
  if (frac.length < 2) frac = frac.padEnd(2, "0");
  return `${mc < 0 ? "-" : ""}$${dollars}.${frac}`;
}

/** "1 credit", "0.005 credits", "3,000 credits". */
export function creditsLabel(mc: number): string {
  return `${formatCredits(mc)} ${mc === MC_PER_CREDIT ? "credit" : "credits"}`;
}
