# Decisions

Newest first. Each entry says what was decided and why.

## 2026-12-24: Claude Code setup

- `CLAUDE.md` is shorter than the version in PRD section 16. It leaves out the technology summary,
  which is in the PRD, and rules that are now enforced by settings or hooks.
- `.claude/settings.json` blocks reading secret files, discarding uncommitted work, force pushes and
  publishing packages. It also runs shell commands in a sandbox.
- Hooks in `.claude/hooks/` format Rust files after each edit, protect generated files and committed
  migrations, and run the full checks before Claude finishes. They need `python3`.
- In the sandbox settings, `git` runs outside the sandbox, because `git add -A` fails inside it. The
  `denyRead` list repeats the secret file names for subfolders, because the `Read(...)` rules did not
  stop scripts from opening a `.env` below the top folder. It covers two levels down, and three under
  `apps/`. A secret file deeper than that needs its own entry.
