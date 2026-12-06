# MEM-038 · GPU provider and salt mining research (2026-12-06)

- Date: 2026-12-06. Source: web search and provider pages, read the same day. Related: DEC-003, DEC-059, ADR-040.
- **Treat every price as a snapshot.** Trackers disagree and some pages are months old.
- **RTX 4090 per hour:**
  - RunPod pods: Community USD 0.34, Secure USD 0.89; Serverless USD 1.34 (runpod.io/pricing, updated 2026-12-03).
  - Vast.ai: a live marketplace, about USD 0.13 to 0.47 on demand in trackers, about USD 0.15 for interruptible bids.
  - TensorDock: USD 0.37 on demand, USD 0.20 spot (its own page); its API and crypto payment were not found.
  - Salad: about USD 0.44 at high priority after a November 2026 increase (tracker).
  - Modal has no 4090: L40S about USD 2 an hour, per-second billing, USD 30 of free compute a month on Starter, pay as you go.
- **Billing and payment:** RunPod, Vast.ai and TensorDock bill per second. Vast.ai takes cards (Stripe) and crypto (BitPay, Crypto.com); unspent card credits are refundable, spent credits are not. A third-party review says RunPod asks for KYC on the first crypto payment. KYC and country limits for a solo founder outside the US were not confirmed for any provider.
- **API shapes:** RunPod `POST https://api.runpod.ai/v2/{endpoint}/run`. Vast.ai: search offers at `GET /api/v0/bundles/`, create with `PUT /api/v0/asks/{id}/`, stop billing with `DELETE /api/v0/instances/{id}/`. A forgotten instance keeps billing, so any hosted design needs a watchdog.
- **Miners:** `create2crunch` is MIT and uses OpenCL, with leading-zero-byte filters. Salty (akshatmittal) states no licence. Profanity forks: licence unconfirmed, and the original had a broken 32-bit seed. No miner found supports CREATE3.
- **Hash rate is unmeasured.** The only figure found is about 1.25 billion attempts a second on an RTX 3070. The working assumption for an RTX 4090 was 3 billion a second, which could be off by 2x. At that rate the average time is about 6 minutes for 5 leading zero bytes, about 26 hours for 6, and about 280 days for 7.
- **Market:** pre-made vanity wallets (EOA) are sold (VanityStore, vanityaddresses.com; prices not verified). For CREATE2 salts only free tools turned up.
- **Why it matters:** the search has no state, so interruptible machines would have been the cheapest hosted option. The founder chose local and free instead (DEC-059).
