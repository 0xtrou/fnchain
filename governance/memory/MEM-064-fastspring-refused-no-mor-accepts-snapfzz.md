# MEM-064 · FastSpring refused Snapfzz: no merchant of record we applied to accepts it

- Date: 2026-12-08.
- Source: the founder ("FastSpring cũng từ chối rồi", 2026-12-08). MoonPay Commerce pages read the same day: [MoonPay Commerce](https://moonpay.com/business/commerce), [What is MoonPay Commerce](https://support.moonpay.com/en/articles/466261-what-is-moonpay-commerce), [MoonPay Commerce FAQs](https://support.moonpay.com/en/articles/466267-moonpay-commerce-faqs).
- Related: ADR-011, DEC-001, DEC-077, MEM-062 (FastSpring was pending there), MEM-047.

## What happened
- FastSpring refused the merchant-of-record application. With Polar's refusal and Dodo's published policy (MEM-062), no merchant of record we tried takes Snapfzz.
- The founder is considering MoonPay Commerce instead (DEC-077, open).

## What MoonPay Commerce is (read 2026-12-08)
- A payment service provider for crypto payments: checkouts, pay links, subscriptions. Settlement in crypto (USDC among others), or auto-converted to USD, EUR or GBP in supported regions.
- Card buyers go through MoonPay's on-ramp: they pay by card, the merchant receives crypto.
- Its FAQ calls every transaction a direct peer-to-peer payment, and refunds go through the merchant. None of the pages read say it acts as merchant of record or collects sales tax or VAT.

## Guard
- Do not treat MoonPay Commerce as a merchant of record. Unless MoonPay confirms otherwise in writing, sales tax, VAT, refunds and accounting are Snapfzz's own, as for the direct stablecoins of ADR-011.
- Present Snapfzz as what it is, a blockchain API service, and get written answers on onboarding, merchant-of-record status and payouts to Vietnam before building the integration.
- Billing stays behind the `PaymentProvider` trait (ADR-011); nothing in the code changes until DEC-077 is decided.
