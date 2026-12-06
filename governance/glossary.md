# Glossary

| Term | Vietnamese | Meaning |
|---|---|---|
| Functional API | API dạng hàm | Stateless input → output endpoint ([ADR-001](adrs/ADR-001-functional-apis-only.md)). |
| Credit | Credit | Usage unit, USD 0.01 at list price; debited per call by tier (ADR-029). Shown with up to three decimals. |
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
