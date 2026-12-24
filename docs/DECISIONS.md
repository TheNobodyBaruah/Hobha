# Decisions

Newest first. Each entry says what was decided and why.

## 2026-12-24: Spike S1, embedded Postgres (M0.2)

The code is on the branch `m0.2-spike-postgres`. It uses Postgres 18.7.0 from
`theseus-rs/postgresql-binaries` and pgvector 0.8.7, which builds against it with no changes.

**Result: yes on Windows, macOS and Linux.** After a forced kill during writes, every confirmed row was
still there and vector search worked, in every round of the final version. Power loss was not tested.

| | Windows | Linux (WSL2) | macOS (GitHub, Apple Silicon) |
|---|---|---|---|
| First start, creating the database | 8 to 15 s | 1.1 to 1.3 s | 1.0 to 1.1 s |
| Normal start | 0.4 to 0.5 s | 0.13 s | 0.13 to 0.15 s |
| Start after Postgres was killed | 0.7 to 0.9 s | 0.4 to 0.6 s | 0.2 s |
| Size unpacked (compressed) | 129 MB (50) | 117 MB (41) | 265 MB (89) |

Windows and Linux were timed on the owner's computer, and the same test also passed on GitHub's
machines. Intel Macs were not tested.

What the real app must do:

- **Start Postgres with `pg_ctl`, not with `postgresql_embedded` 0.22.** The owner approved this
  change to PRD 4.3.
  The crate always passes `-F`, which turns off the protection against power loss. It also keeps
  the log inside the data folder, which made recovery on Windows take 33 s. Neither can be changed
  through its settings, although `-c fsync=on` does override the first.
- **Expect Postgres to outlive a killed app.** The next start has to find it and stop it.
- **Do not trust `postmaster.pid` or "started".** A process killed a moment ago can still look alive,
  and Postgres can refuse connections (code `57P03`) while it recovers. Retry both.
- **Build pgvector with `OPTFLAGS=`**, or it may use instructions other people's processors lack.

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
