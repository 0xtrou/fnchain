# Owner preferences

- **Language**: the owner writes in Vietnamese and is addressed as "anh" (the assistant calls itself "em"). Reply to the owner in Vietnamese. Repo docs and code are in English; user-facing product copy is Vietnamese-first with English.
- **Style**: wants concrete recommendations, not surveys of options. Short answers. Ask only when blocked.
- **Product taste**:
  - Wants **functional APIs** (input → output) that scale with compute and logic. Rejects detection, labelling and data-moat products.
  - Wants things that are **wedges** and not easy for an "LLM wrapper" to copy.
  - Likes attractive packaging: plans with chosen benefits and gacha.
  - Dislikes extra rules, legal or game-theory text in the product UI ("rườm rà vừa limit"). Don't add disclaimers or restrictions unless asked.
- **Stack**: Rust backend, Next.js frontend, TypeScript for the rest. Cloudflare Workers is the home platform.
- **Payments**: no US company, so no direct Stripe. Use a merchant of record (Polar first).
- **Workflow**: hands the repo to other agents. Keep docs, memory and ADRs current so they can continue without the original conversation.
