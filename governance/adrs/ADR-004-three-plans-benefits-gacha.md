# ADR-004 · Exactly three plans, with chosen benefits and gacha

- Status: Accepted
- Date: 2026-12-03

## Context
The owner wants a small, attractive offer: three plans only, and buying a plan should feel rewarding. Buyers choose benefits and get gacha pulls.

## Decision
- Plans **LITE $29**, **PRO $149** (highlighted), **MAX $599** per month; annual −20%, +1 benefit slot, ×2 pulls. Values in `packages/pricing/plans.json`.
- Each month the subscriber picks benefits (1 / 3 / 5 slots) from `packages/pricing/benefits.json`; some benefits unlock only on PRO or MAX to drive upgrades.
- Each month the subscriber gets gacha pulls (1 / 3 / 10). Four rarities (62 / 28 / 8 / 2%), legendary hard pity at 50 pulls across months, monthly guarantee of Rare on PRO and Epic on MAX. A "+1 benefit slot" reward ties gacha to the benefit picker. Values in `packages/pricing/gacha.json`.
- Pulls are rolled on the server; the UI only animates them.
- The UI shows odds, guarantees and pity. **No extra rules or legal text panels** in the UI: the owner explicitly rejected that as noise.

## Consequences
- Perceived value is 1.5–2× the price at list values while real cost stays low (credits cost about 10% of list; most reward jobs cost cents of compute).
- All numbers are proposals to tune during beta through config.
