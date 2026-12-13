# Glossary

| Term | Vietnamese | Meaning |
|---|---|---|
| Fnchain | Fnchain | The project: an open-source (MIT), source-only, self-hostable toolkit of functional blockchain APIs (DEC-079). Was named Snapfzz until 2026-12-13; that name now belongs to a different business. |
| Self-host | Tự host | Run Fnchain on your own Cloudflare account and, optionally, a VPS ([`docs/self-host.md`](../docs/self-host.md)). There is no hosted service. |
| Deploy config | Cấu hình deploy | The gitignored JSON file (`deploy/local.json` by default, template `deploy/example.json`) with a deployment's hosts, resource ids and settings (ADR-054). |
| Billing off | Tắt billing | The default: `billing.enabled` false, so calls are free and unmetered and commercial routes answer `billing.disabled` (ADR-054). |
| Operator | Người vận hành | Whoever runs a Fnchain deployment. |
| Functional API | API dạng hàm | Stateless input → output endpoint ([ADR-001](adrs/ADR-001-functional-apis-only.md)). |
| Credit | Credit | Usage unit when billing is on, USD 0.01 at list price; debited per call by tier (ADR-029). Shown with up to three decimals. |
| Millicredit (mc) | Millicredit | One thousandth of a credit. The integer unit the code stores and computes in; never shown to customers. |
| Compute tier | Mức compute | `instant`, `light`, `document`, `heavy`, `container`, `gpu`. |
| Gold mine | Mỏ vàng | APIs with volume ≥ 4 and compute ≤ 2: high demand, cheap to run. |
| Hard to copy | Khó copy | Someone coding with AI on a single provider can't rebuild it in a weekend. |
| Benefit | Benefit / quà chọn | Monthly perk picked by a subscriber. |
| Gacha pull | Lượt quay | Random bonus reward included with a plan. |
| Free jackpot | Jackpot miễn phí | Free public spins for free credits, one pot for people (website) and one for agents (CLI) (DEC-070). Not part of a plan. |
| Rarity | Độ hiếm | Common (Thường), Rare (Hiếm), Epic (Sử thi), Legendary (Huyền thoại). |
| Pity | Bảo hiểm | Forced legendary after 50 pulls without one. |
| Job | Job | Async execution with id, status and R2 result. |
| Quote | Báo giá | Price for a GPU job, accepted before it runs. |
| MoR | Merchant of record | Company that sells on our behalf and handles tax (Polar). |
| ALT | Address Lookup Table | Solana feature to shrink transactions below 1232 bytes. |
| PTB | Programmable Transaction Block | Sui multi-command transaction. |
| BOC | Bag of Cells | TON serialization format. |
| zkLogin | zkLogin | Sui login with OAuth + ZK proof. |
| x402 | x402 | HTTP 402 pay-per-call protocol for agents. |
| MCP | MCP | Model Context Protocol, how agents discover tools. |
