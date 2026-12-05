# DEC-027 · API versions are products; at most three live majors

- Status: Decided
- Decided: 2026-12-05 by Founder:
  - "Tất cả các api phải có version em nhé";
  - "Version như sản phẩm, và có thể có giá riêng từng sản phẩm đấy… Giá riêng docs riêng support date riêng";
  - "chỉ có tối đa 3 version chạy 1 lúc";
  - "Version ở đây là major 1.0.0, 2.0.0, 3.0.0";
  - "Còn patch và minor vẫn được update bình thường (backward compatible)".
- **Decision:** each major version of an API has its own price, docs and support dates. At most three majors of one API are live at once. Minor and patch releases stay backward compatible inside a major. Details: [ADR-025](../adrs/ADR-025-api-versions-as-products.md).
- Decided by: Founder
- Depends on: DEC-021
- Supersedes: —
