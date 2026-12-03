# CLAUDE.md

@AGENTS.md

## Claude Code specifics
- The playbooks in `.claude/skills/` are loaded as skills: use `add-api`, `add-chain`, `catalog-update`, `pricing-config`, `write-adr` and `update-memory` instead of improvising those workflows.
- Start each session by reading `memory/owner-preferences.md` and `memory/open-questions.md`; end it with the `update-memory` skill.
- For Cloudflare product limits or APIs, check current Cloudflare docs before relying on numbers in this repo; they change often. Record what you verify in `memory/learnings.md`.
- Reply to the owner in Vietnamese, short and concrete, with a recommendation rather than a list of options.
