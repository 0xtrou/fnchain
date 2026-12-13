/**
 * Customer-facing words for Polar (scripts/polar-setup.ts): product descriptions, shown at checkout,
 * on receipts and in Polar's emails, and the note of each product's custom benefit, which Polar
 * puts in the purchase confirmation email, on the confirmation page and in the customer portal.
 * Polar's own email text cannot be changed; these are the parts we own.
 *
 * Tone (founder, 2026-12-05): calm, humble, thankful, appreciative, gently marketing; no urgency.
 * The description says what the product is; the note says thank you. Neither repeats the other.
 * Every number comes from packages/pricing.
 */

export interface CopyPlan {
  name: string;
  credits: string;
  perks: number;
  draws: number;
}

/** The deployment's own hosts, from its deploy config (ADR-054): the console and the public site. */
export interface Hosts {
  platform: string;
  site: string;
}
const host = (origin: string) => origin.replace(/^https?:\/\//, '');
const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

export function planDescription(p: CopyPlan, yearly: { percentOff: number } | null): string {
  const billing = yearly ? `Billed yearly, ${yearly.percentOff}% less than monthly.` : 'Billed monthly, cancel any time.';
  return (
    `${p.credits} credits a month for blockchain APIs, over HTTP or MCP, with ` +
    `${count(p.perks, 'perk', 'perks')} and ${count(p.draws, 'draw', 'draws')} each month. ` +
    `Only successful calls use credits. ${billing}`
  );
}

export function topupDescription(perThousand: string): string {
  return `Prepaid Fnchain credits, ${perThousand} per 1,000. They do not expire, and only successful calls use them.`;
}

/** Polar limits a benefit description to 42 characters. */
export const THANKS_TITLE = 'A note from the Fnchain team';

const SIGN_OFF = [
  'If anything is unclear or falls short, the feedback link in each API response comes straight to us. We read every message, and we are always glad to hear from you.',
  '',
  'With thanks,  ',
  'The Fnchain team',
];

export function planNote(h: Hosts): string {
  return [
    'Thank you for choosing Fnchain.',
    '',
    'There are many ways to build, and we are grateful you chose to build with us. Your plan is ready whenever you are.',
    '',
    `When you have a moment, you can create an API key or connect your agent at [${host(h.platform)}](${h.platform}/app). Every API is described, with examples, at [${host(h.site)}/docs](${h.site}/docs).`,
    '',
    ...SIGN_OFF,
  ].join('\n');
}

export function topupNote(h: Hosts): string {
  return [
    'Thank you for your top-up.',
    '',
    `Your credits are on your account now, ready whenever you need them. You can see your balance at [${host(h.platform)}](${h.platform}/app).`,
    '',
    ...SIGN_OFF,
  ].join('\n');
}
