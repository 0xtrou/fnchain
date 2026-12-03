---
name: update-memory
description: Update the project memory in memory/ at the end of a work session or after learning something the next agent needs. Use before finishing any substantial task.
---

# Update project memory

Before you finish:
1. **Learned a fact** (library quirk, measured cost or latency, platform limit)? Append to `memory/learnings.md`: `YYYY-MM-DD — fact (source)`.
2. **Owner stated a preference or rejected something?** Update `memory/owner-preferences.md`.
3. **Hit a question only the owner can answer?** Add it to `memory/open-questions.md` with an id; move answered ones to "Resolved" and write an ADR.
4. **Changed direction?** Add a line to `memory/project-history.md`.

Keep entries short and factual, link to files instead of copying them, and never store secrets, keys, customer data or personal contact details.
