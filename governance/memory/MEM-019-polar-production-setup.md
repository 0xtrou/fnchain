# MEM-019 · Polar production setup for Snapfzz

- Date: 2026-12-05.
- Source: `bun scripts/polar-setup.ts` against the Polar API, using the founder's `SNAPFZZ_POLAR_API_KEY` (an organization token for the `snapfzz` organization, not Gumpbox's).
- Related: FR-BL-1, ADR-010, DEC-034, `packages/billing/README.md`, `deploy/production.json`.

- **One product per plan and period.** Each is a recurring fixed-price product. The yearly price is 12 × monthly less the annual discount, with the same rounding as `quote_plan` (LITE $29 / $278.40, PRO $149 / $1,430.40, MAX $599 / $5,750.40).
- **Top-ups use one pay-what-you-want product.** The checkout sets `amount`. Its minimum and maximum follow the `topup` limits in `plans.json` ($12 to $6,000).
- **A promotion is a percentage of the monthly list price, but Polar applies a discount to the product's price.** The yearly discount is therefore the remainder after the 20% annual price: year-end-2026 yearly 55% becomes 43.75% off the yearly product. The monthly 35% applies for 3 months (`repeating`). The amounts match the quote to the cent.
- **Objects carry `metadata.snapfzz_key`,** so the script updates instead of duplicating. Run it again after any change to `packages/pricing`; it writes the ids into the billing Worker vars.
- **Webhook:** `https://billing.snapfzz.com/v1/webhooks/polar`, raw format, with the `order.paid` and `subscription.*` events the handler reads. Its `whsec_` secret was put on the Worker directly and is not stored anywhere else. Rotate it in Polar and set it again if it is lost.
- **Not covered by Polar yet:** a gacha "next invoice" discount (`pending_discount_bps`) lowers the quote, but checkout sends no matching Polar discount, so the person is charged the full price.
