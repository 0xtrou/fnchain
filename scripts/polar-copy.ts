/**
 * Customer-facing words for Polar (scripts/polar-setup.ts): product descriptions, shown at checkout,
 * on receipts and in Polar's emails, and the thank-you note of each product's custom benefit, which
 * Polar puts in the purchase confirmation email, on the confirmation page and in the customer portal.
 * Polar's own email text cannot be changed; these are the parts we own.
 *
 * Tone (founder, 2026-12-05): humble, thankful, warm, a little marketing. Every number comes from
 * packages/pricing, and every promise is something the product does today.
 */

export interface CopyPlan {
  name: string;
  credits: string;
  perks: number;
  draws: number;
}

const PLATFORM = 'https://platform.snapfzz.com/app';
const DOCS = 'https://snapfzz.com/docs';
const count = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

export function planDescription(p: CopyPlan, yearly: { percentOff: number } | null): string {
  const billing = yearly ? `Billed once a year, ${yearly.percentOff}% below monthly.` : 'Billed monthly, cancel any time.';
  return (
    `Thank you for choosing Snapfzz ${p.name}. ${p.credits} credits every month for blockchain APIs your apps and ` +
    `agents call over HTTP or MCP, plus ${count(p.perks, 'perk', 'perks')} and ${count(p.draws, 'draw', 'draws')} a month. ` +
    `Only successful calls use credits. ${billing}`
  );
}

export function topupDescription(perThousand: string): string {
  return (
    `Prepaid Snapfzz credits at ${perThousand} per 1,000. They never expire, they are used after your plan's ` +
    'monthly credits, and only successful calls use them. Thank you for building with us.'
  );
}

/** Polar limits a benefit description to 42 characters. */
export const THANKS_TITLE = 'A thank-you from the Snapfzz team';

const SIGN_OFF = [
  'Your agent can tell us when something is wrong through the feedback link in every API response, and our replies appear under **Feedback** on your dashboard. We read every report.',
  '',
  'Thank you for trusting us with your work.',
  '',
  'The Snapfzz team',
];

export function planNote(p: CopyPlan): string {
  return [
    `**Thank you for choosing Snapfzz ${p.name}.**`,
    '',
    `It means a lot to us. Your ${p.credits} monthly credits are on your account, ready for your first call.`,
    '',
    `- Create an API key or connect your agent: [platform.snapfzz.com](${PLATFORM})`,
    `- Pick your ${count(p.perks, 'perk', 'perks')} under **Perks**, and open your ${count(p.draws, 'monthly draw', 'monthly draws')} under **Draws**.`,
    `- Every API, with examples: [snapfzz.com/docs](${DOCS})`,
    '',
    ...SIGN_OFF,
  ].join('\n');
}

export function topupNote(): string {
  return [
    '**Thank you for your top-up.**',
    '',
    'Your credits are on your account now. They never expire, and only successful calls use them.',
    '',
    `- See your balance and usage: [platform.snapfzz.com](${PLATFORM})`,
    `- Every API, with examples: [snapfzz.com/docs](${DOCS})`,
    '',
    ...SIGN_OFF,
  ].join('\n');
}
