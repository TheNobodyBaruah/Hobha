# Decisions

Newest first. Each entry says what was decided and why.

## 2026-12-24: Workspace and CI (M0.1)

- **Platforms.** The owner wants Hobha built for Windows, macOS and Linux, so CI checks all three on
  every push. Work on the owner's computer can cover Windows and Linux (Ubuntu in WSL2), not macOS.
- **macOS results that need a real Mac are marked "not verified for now".** The owner has a Mac and
  will test on it after the app is built. Until then this covers spikes S2 and S3 on macOS, so
  Phase 0 can finish without them. CI still checks macOS on every push.
- **Slow 3D on Linux is acceptable** to the owner (PRD risk R1), so a low frame rate there does not
  fail spike S2.
- **Rust 1.98.1 is pinned** in `rust-toolchain.toml`, so a new Rust release cannot change the result
  of the checks. To upgrade, change `channel` there and `rust-version` in `Cargo.toml`.
- **`ui/` and `apps/desktop` are added in Phase 2.** Until then the two `npm` checks have nothing to
  run on.
- **The crates do not depend on each other yet.** PRD section 4 leaves open whether `hobha-llm`,
  `hobha-tools`, `hobha-mcp` and `hobha-sandbox` may use `hobha-domain`. Settle it before M1.3.
- **Lints.** `unsafe` code is refused unless a crate allows it with a stated reason, and a forgotten
  `dbg!` fails the checks.
- **`publish = false`** stops any crate from being uploaded to crates.io by accident.
- **New dependency, CI only: `actions/checkout` v7.0.1.** It copies the repository onto the CI
  machine. It is pinned by commit because a version tag can be moved to different code.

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
