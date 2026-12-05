# DEC-028 · One-time feedback URL on every API response

- Status: Decided
- Decided: 2026-12-05 by Founder ("mỗi api response sẽ có feedback/báo lỗi riêng url, để agent có thể submit vào đó (onetime sessioned url, cơ chế này mới, agent có thể feedback ngay)").
- **Decision:** every response carries a signed, one-time feedback URL tied to that request. Agents submit bug reports and feedback to it directly. Details: [ADR-026](../adrs/ADR-026-one-time-feedback-urls.md).
- Decided by: Founder
- Depends on: DEC-020, DEC-027
- Supersedes: —
