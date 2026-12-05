# Owner preferences

- **Language**: the owner writes in Vietnamese and is addressed as "anh" (the assistant calls itself "em"). Reply to the owner in Vietnamese. Repo docs, code and product copy are in English: the market is international (2026-12-05, ADR-0013).
- **AI-first** (2026-12-05): agents use the service; the UI is for humans to watch and pay. "Pay dễ dàng cho human, sử dụng dịch vụ dễ dàng cho agent." Every flow must work for an agent without a web page; every payment must be one step for a person (agent hands them a `pay_url`).
- **Agent-first** (2026-12-05): "easy for agent first". MCP, CLI and LLM search over the catalog come first; connecting an agent must be very simple (ADR-0012).
- **Wording**: follow the `gumpbox-wording` skill (gumpbox-hq `.claude/skills/gumpbox-wording`, DEC-037). The owner calls hype and filler "slop": no taglines, no marketing adjectives, short sentence-case labels.
- **Visual taste**: rejected the Gumpbox console design system (yellow, Binance-style) as "xấu, taste khác", then a dark terminal-style site as "kỳ cục". Wants a normal SaaS site with nav, legal pages, account, docs/guides, blog. Gave Tripo Studio (pricing page, mystery-box draw) as the reference for pricing and draws: annual/monthly toggle with discount badge, struck-through price, big price, credits shown as "≈ N calls", glowing reward tiles, a bottom bar with "Draws left · Draw ×1 · Draw ×10". Canvas in `docs/design/README.md`.
- **Style**: wants concrete recommendations, not surveys of options. Short answers. Ask only when blocked.
- **Product taste**:
  - Wants **functional APIs** (input → output) that scale with compute and logic. Rejects detection, labelling and data-moat products.
  - Wants things that are **wedges** and not easy for an "LLM wrapper" to copy.
  - Likes attractive packaging: plans with chosen benefits and gacha.
  - Dislikes extra rules, legal or game-theory text in the product UI ("rườm rà vừa limit"). Don't add disclaimers or restrictions unless asked.
- **Stack**: Rust backend, Next.js frontend, TypeScript for the rest. Cloudflare Workers is the home platform.
- **Payments**: no US company, so no direct Stripe. Use a merchant of record (Polar first).
- **Workflow**: hands the repo to other agents. Keep docs, memory and ADRs current so they can continue without the original conversation.
- 2026-12-05: Wants both light and dark mode. Logo must reuse the existing Gumpbox mark (gumpbox-hq `design-system/brand`, DEC-047), not a new invented one.
- 2026-12-05: Billing must never be a bottleneck: write every request raw, then an indexer crawls and aggregates events to bill correctly (ADR-0015). Each module is its own Worker; split write stores (accounts, indexing) and the read path (ADR-0014).
- 2026-12-05: A failed call never costs credits, whatever the cause (any non-2xx, including invalid input and timeouts). Failed jobs are refunded in full. x402 payments settle only on success (FR-CR-2).
- 2026-12-05: User and transactional data (important) lives in D1. Write-once chain data goes to S3-compatible storage (R2) to save money. The owner can provide one VPS (4 cores, 8 GB RAM) and likes `rclone mount`. Database files stay on local disk, never on the mount (ADR-0016).
