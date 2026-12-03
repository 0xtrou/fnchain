---
name: write-adr
description: Record an architecture or product decision as an ADR in docs/decisions. Use when a choice changes stack, platform, pricing model, scope or conventions, or when the owner decides something new.
---

# Write an ADR

1. Next number: highest file in `docs/decisions/` + 1, zero-padded to 4 digits.
2. File `docs/decisions/NNNN-short-kebab-title.md`:
   ```md
   # NNNN. Title

   - Status: Proposed | Accepted | Superseded by NNNN
   - Date: YYYY-MM-DD

   ## Context
   What forces the decision. Facts, constraints, what the owner said.

   ## Decision
   What we do, concretely.

   ## Consequences
   What becomes easier, harder, or must happen next.
   ```
3. Add a row to the table in `docs/decisions/README.md`.
4. If it replaces an older ADR, set the old one to `Superseded by NNNN` (never delete ADRs).
5. Mark `Accepted` only when the owner agreed; otherwise `Proposed`, with the question added to `memory/open-questions.md`.
6. Update the SRS if a requirement changes.
