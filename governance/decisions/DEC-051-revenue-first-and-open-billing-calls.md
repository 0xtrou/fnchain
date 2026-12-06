# DEC-051 · Revenue first in marketing and sales; the open billing questions settled

- Status: Decided
- Date: 2026-12-06
- Decided by: founder ("đối với marketing và sales: thoải mái nhất có thể để lấy revenue, còn lại em quyết what best nhé"); items 2 to 4 chosen by the agent under that mandate
- Supersedes: none
- Depends on: DEC-050, the pentest of 2026-12-05

## Decision
1. **Marketing and sales are as permissive as possible.** Promotions stay open to returning customers: a customer whose plan lapsed may take the year-end offer again. New offers default to the widest audience the provider allows.
2. **Monthly free-call perks are not pickable** until the APIs they name ship and a per-period grant exists (`BenefitEffect::implemented` excludes `monthly_free_calls`). They stay listed, as other unimplemented perks are.
3. **`evm.sig.verify` with `network` stays at its tier.** The node cost per call is far below the price of the call and calls are bounded by the per-account rate limit.
4. **`evm.uniswap-v4.hook-salt` stays free when no salt is found**, as every failed call is (ADR-015). The CPU is bounded by the search limit and the account rate limit.

## Consequences
- No perk is sold that grants nothing.
- Items 3 and 4 are revisited if the usage data shows abuse.
