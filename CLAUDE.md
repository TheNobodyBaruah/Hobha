# Hobha

The spec is `docs/PRD.md`. It is long: read the sections a milestone refers to, not the whole file.

## How we work

- Do one milestone at a time (PRD section 13). At the end of a phase, stop and report what works,
  how to run it, what you could not verify, and what the owner needs to decide.
- If the PRD is unclear or contradicts itself, ask instead of choosing a reading.
- The owner is learning Rust, and it is their first programming language. Explain each new Rust idea
  in a few sentences on its own terms, without comparing it to other languages. Prefer clear code to
  clever code.
- Put requirement IDs in commit messages and test names, for example
  `elm_04_eliminated_agent_cannot_speak`.
- Write the test first for PRD sections 7.5 (tools and permissions), 7.9 (elimination) and
  11 (security).
- Automated tests use `hobha-testkit`, never a paid model or service.
- Record each new dependency or decision, with the reason, in `docs/DECISIONS.md`.

## Checks

    cargo fmt --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
    npm --prefix ui run check
    npm --prefix ui test

A Stop hook runs all of these when code has changed, so while working run only the tests for the part
you are changing. When you report, show the output of the checks that prove the work is done.

## Things the code does not show

- Shell commands run in a sandbox where each command has its own `localhost`. A test that connects to
  a database or server started by another command fails there even when the code is right.
- `git` runs outside that sandbox, but only as its own command. Joined to another program with `&&` or
  a pipe it runs inside, where `git add -A` fails on placeholder files.
- `ui/src/generated/` is written by `ts-rs`. Change the Rust type and regenerate.
- A migration that has been committed is never edited. Add a new one.
- The owner's computer runs Windows with WSL. Builds here are Linux builds, so they do not prove
  anything about the main targets, Windows and macOS.
