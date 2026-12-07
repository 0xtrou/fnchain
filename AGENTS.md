# AGENTS.md

All rules for agents working in this repo are in [`CLAUDE.md`](./CLAUDE.md). Read it in full before doing anything, and follow it. It applies to every agent (Claude, Codex, or any other).

This file only points to `CLAUDE.md`. Keep the rules there so there is one copy (same as Gumpbox/gumpbox-hq, [ADR-018](governance/adrs/ADR-018-repo-layout-mirrors-gumpbox-hq.md)).

The rules most often missed: open a pull request for every change and never push to `main` (DEC-069), and don't wait for CI. Run `bun run gate` and every test the change needs in your own container (DEC-071). Details are in `CLAUDE.md` rule 14.
