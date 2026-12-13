---
name: write-adr
description: Record an architecture or product decision as an ADR in governance/adrs, or a founder decision or open question as a DEC in governance/decisions. Use when a choice changes stack, platform, pricing model, scope or conventions, or when the founder decides something new.
---

# Record a decision (ADR or DEC)

Same chains as Gumpbox/gumpbox-hq ([ADR-018](../../../governance/adrs/ADR-018-repo-layout-mirrors-gumpbox-hq.md)). Records are never rewritten: a change is a new record that supersedes the old one.

## Which record
- **DEC** (`governance/decisions/`): what the founder decided, or a question only the founder can answer (`Status: Open`).
- **ADR** (`governance/adrs/`): how the platform is built because of it (stack, architecture, data, conventions).
- A founder decision that changes the platform gets both: the DEC with the founder's words, and the ADR that applies it.

## Number
Next number = highest existing + 1, counting `main` and every open PR:
```bash
repo=$(git remote get-url origin | sed -E 's#.*github.com[:/]##; s#\.git$##')
gh api "repos/$repo/pulls?state=open" --jq '.[].number'   # then check each PR's files
```

## ADR: `governance/adrs/ADR-###-short-kebab-title.md`
```md
# ADR-### · Title

- Status: Proposed | Accepted | Superseded by ADR-###
- Date: YYYY-MM-DD
- Supersedes: ADR-### (optional)

## Context
What forces the decision: facts with sources, constraints, what the founder said.

## Decision
What we do, concretely.

## Consequences
What becomes easier, harder, or must happen next.
```
- Add a row to `governance/adrs/README.md`.
- `Accepted` only when the founder agreed. Otherwise `Proposed`, with an Open DEC asking for approval.
- Update the SRS (`governance/product/specs/SRS.md`) and design docs if a requirement changes.

## DEC: `governance/decisions/DEC-###-short-kebab-title.md`
```md
# DEC-### · Title

- Status: Open | Decided | Superseded
- Decided: YYYY-MM-DD by Founder ("their words")      (Decided only)
- **Question:** …                                       (Open)
- **Decision:**                                          (Decided)
  - …
- Decided by: Founder
- Depends on: ADR-###, DEC-###
- Supersedes: DEC-### (when it decides an Open DEC)
```
- Deciding an Open DEC means a new Decided DEC that supersedes it. Never edit the Open one.
- Update the open-decisions table in `governance/context.md`.

## Then
- Update the skill this decision changes, in the same PR.
- Commit: `docs(adr): add ADR-### <title>` or `docs(dec): add DEC-### <title>`.
