# DEC-020 · Build the MVP on EVM first, with the full business flow

- Status: Decided
- Decided: 2026-12-05 by Founder ("giờ làm MVP đi, làm chuẩn cho chain EVM trước, sau đó mở rộng qua chain khác. lưu ý full luồng business phải chạy được. còn chain khác là mở rộng về sản phẩm, business model vẫn vậy").
- **Decision:**
  - The MVP ships the whole business flow end to end: sign-up, keys, plans and checkout, credits and metering, benefits, draws, usage, and pay links.
  - Its only product APIs are on EVM.
  - Other chains are later product additions on the same business model and platform.
  - The UI (landing page and dashboard) is built in parallel by a separate session against [`console-api.md`](../product/design/console-api.md).
- Decided by: Founder
- Depends on: DEC-015, DEC-016, DEC-019
- Supersedes: —
