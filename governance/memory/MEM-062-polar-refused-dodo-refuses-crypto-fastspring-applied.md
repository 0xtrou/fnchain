# MEM-062 · Polar refused Snapfzz, Dodo's policy refuses crypto-related offerings, FastSpring is applied to

- Date: 2026-12-08.
- Source: the founder (the refusal by Polar, the application to FastSpring); the public policies read the same day: [Polar Acceptable Use Policy](https://polar.sh/legal/acceptable-use-policy), [Dodo Payments Merchant Acceptance Policy](https://docs.dodopayments.com/miscellaneous/merchant-acceptance), [FastSpring Terms of Service for Vendors](https://fastspring.com/terms-use/seller-terms-service/) and [FastSpring, manage your products](https://developer.fastspring.com/docs/manage-your-products).
- Related: ADR-011 (Proposed: Polar primary, Dodo backup), DEC-001 (Open), MEM-047, MEM-036, MEM-019.

## What happened
- Polar refused Snapfzz because it does not serve blockchain products (the founder, 2026-12-08). Its Acceptable Use Policy lists "NFTs and Crypto assets" under Prohibited Products and says "Polar serves software companies (including B2B SaaS, Consumer Software, and Games)". The words "blockchain" and "cryptocurrency" are not in the policy.
- The founder sent the merchant-of-record application to FastSpring the same day. There is no answer yet.
- The billing code and the Polar sandbox checks (MEM-047) still work. No real payment can complete.

## What the published policies say (read 2026-12-08)

| Provider | On crypto products | Source |
|---|---|---|
| Polar | "NFTs and Crypto assets" is a prohibited product, in a bullet on financial services. | Acceptable Use Policy |
| Dodo Payments | Under "Businesses We Can't Support", Virtual asset services: "Crypto-related offerings, Digital wallets, NFTs, DeFi, crypto exchanges, or token launches aren't permitted." | Merchant Acceptance Policy |
| FastSpring | The prohibited products are adult material, tobacco, pharmaceuticals, gambling, hate or violent content, third-party payment processing and unlawful activity. The words crypto, blockchain, token, NFT and Web3 are not in the vendor terms. Onboarding can still be refused (section 4.1). | Vendor terms, section 4.5; developer docs |

- FastSpring is Bright Market, LLC d/b/a FastSpring, with FastSpring BV and a Canadian entity (SalesRight Technologies ULC d/b/a FastSpring), at 801 Garden St. #201, Santa Barbara, CA 93101. Its terms carry the copyright line 2006 to 2026.

## Guard
- Dodo Payments is not a safe backup for a blockchain product: ADR-011 names it, and its own policy refuses crypto-related offerings. ADR-011 and DEC-001 need a new decision once FastSpring answers.
- Present Snapfzz to a payment provider as what it is, a blockchain API service. The provider reviews the business and can refuse the onboarding.
- The billing integration stays on Polar until that decision. Nothing in the code changes by itself.
