---
name: update-memory
description: Update the project memory in governance/ (MEM notes, context.md, DEC records) at the end of a work session or after learning something the next agent needs. Use before finishing any substantial task.
---

# Update project memory

Records never carry deployment identities (real domains, account or resource ids, product ids, analytics keys, personal emails): Fnchain is self-hosted (DEC-079, ADR-054). Write `YOUR_DOMAIN`, `<placeholder>` or a relative path instead.

Before you finish:
1. **Learned a fact** (library quirk, measured cost or latency, platform limit, a failure and its fix)?
   - Write `governance/memory/MEM-###-slug.md`, one fact or lesson per note:
     ```md
     # MEM-### · Title

     - Date: YYYY-MM-DD (source).
     - Fact or what happened, with numbers and links.
     - Guard or how to use it (for a lesson).
     - Related: ADR-###, DEC-###, MEM-###.
     ```
   - A fact that changed gets a new MEM that says which MEM it replaces. Don't edit old notes.
2. **Founder stated a preference or decided something?**
   - Update the "Founder preferences" or "State" section of `governance/context.md`.
   - Record a decision as a DEC (see `write-adr`).
3. **Hit a question only the founder can answer?**
   - Add a DEC with `Status: Open`.
   - Add it to the open-decisions table in `governance/context.md`.
4. **Changed direction?** Add a line to `governance/archive/project-history.md`.
5. Refresh `Last updated` and the chain heads in `governance/context.md`.

Keep entries short and factual, link to records instead of copying them, and never store secrets, keys, customer data or personal contact details.
