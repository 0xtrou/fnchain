# DEC-077 · Payments after every merchant of record refused: MoonPay Commerce?

- Status: Open
- Raised: 2026-12-08
- **Question:** Polar, FastSpring and Dodo Payments do not take Snapfzz (MEM-062, MEM-064). Do we take payments through MoonPay Commerce, a crypto payment provider that is not a merchant of record?
- **Notes:**
  - Recommended: MoonPay Commerce as the main channel, for customers who already hold stablecoins, behind the `PaymentProvider` trait of ADR-011.
  - Before integrating, get written answers from MoonPay: does it onboard a blockchain API SaaS; is it a merchant of record (its FAQ says payments are peer-to-peer, so likely not); does it pay out to a Vietnamese merchant.
  - Without a merchant of record, sales tax, VAT, refunds and accounting are Snapfzz's own.
  - Card buyers pass through MoonPay's on-ramp, which adds a step for small plan prices.
- **Depends on:** ADR-011, DEC-001.
- **Needed by:** Before the first paid plan (Phase 1).
- Decided by: — (Founder)
- To decide: write a new DEC that supersedes this one and DEC-001, then an ADR that supersedes ADR-011.
