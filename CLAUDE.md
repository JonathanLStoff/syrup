# SYRUP — Claude Code Instructions

All repository rules live in `AGENTS.md` (single source of truth):

@AGENTS.md

## Claude Code Notes

- Issue tracker skills live in `.claude/skills/issue*` (refreshed via `issuectl skill install --force`).
- Frontmatter edits to `issues/*/item.md` are guarded by `.agents/hooks/issuectl_guard.py`.
