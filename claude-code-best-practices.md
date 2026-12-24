# Rethinking Claude Code Best Practices

> **Source:** *Rethinking Claude Code Best Practices* — Lydia Hallie (Member of Technical Staff, Anthropic)  
> **Video:** [Watch on YouTube (AI Engineer)](https://www.youtube.com/watch?v=vlfCjWuv4es)  
> **Core Shift:** With modern models (**Opus 5.5** and **Fable 5.2**), developers move from babysitting 1–2 short, human-in-the-loop sessions to managing dozens of parallel, multi-hour sessions. **Wherever you step out of the loop, the model, the harness, or the environment must take over.**

---

## Quick Reference: Where Old Best Practices Moved

| Previous Manual Responsibility | Modern Automated Owner |
| --- | --- |
| Mid-session steering & corrections | **The Model** (Opus 5.5 / Fable 5.2) |
| Approving individual commands | **Auto Mode** (classifier-based permissions) |
| Blocking dangerous or irreversible actions | **`deny` Rules, Local Sandboxes, & Cloud Sessions** |
| Checking & verifying output quality | **Pass/Fail Prompts, Exit-Code-`2` Hooks, CI, & CI Autofix** |
| Starting, tracking, & reviewing parallel sessions | **Orchestrator** (Claude Code Projects) & **Fresh-Context AI Review** |

---

## 1. Use Modern Defaults & Trim `CLAUDE.md`

Old setup habits designed for earlier models (like Opus 4.5) can now actively degrade performance.

- **Upgrade to modern defaults:** Use **Opus 5.5** as your daily coding driver and keep **auto mode** enabled (the default permission mode since August) instead of manually approving every command or running with `--dangerously-skip-permissions`.
- **Remove emphatic/defensive prompting from `CLAUDE.md`:** Strip out `IMPORTANT!`, `NEVER DO THIS!`, tech-stack summaries, and directory maps. With current models, redundant instructions can steer the model off track, increase tool calls, and produce worse outputs.
- **Document only invisible context:** Limit `CLAUDE.md` strictly to facts Claude cannot discover by reading your codebase (for example, a service that still relies on an unreferenced legacy data source).
- **Run `doctor prompt audit`:** Execute `doctor prompt audit` against your active model (e.g., Opus 5.5) to automatically inspect your `CLAUDE.md` and skills and flag instructions the model no longer needs.

---

## 2. Configure Auto Mode in Plain English

Auto mode runs a separate classifier on actions beyond reading and editing project files—automatically approving safe actions (running tests, installing dependencies) while pausing on uncertain commands.

- **Understand the default trust boundary:** Out of the box, auto mode only trusts the current working folder and repository. Operations outside that boundary (such as pushing to a separate deploy repository) will still block for manual approval.
- **Declare trusted resources in settings:** If you still find yourself manually approving commands frequently, configure auto mode settings **in plain English** to specify:
  - Trusted repositories, storage buckets, and domains
  - Explicit **always-allow** behaviors
  - Explicit **never-do** behaviors
- These plain-English rules are passed directly to the classifier to reduce unnecessary interruptions.

---

## 3. Enforce Hard Safety Guarantees with `deny` Rules

Models and classifiers are probabilistic, not deterministic guarantees. In Anthropic's August study comparing humans in the loop against auto mode, humans caught only **~14%** of clearly dangerous commands, whereas auto mode blocked **89%**—far safer than manual review, but roughly 1 in 10 dangerous commands still got through.

- **Use harness-level `deny` rules for guarantees:** Project `deny` rules are evaluated *before* the auto mode classifier ever sees a tool call. Matching calls are blocked immediately and never reach the classifier.
- **Apply the Reversibility Test:** To decide whether to trust the model or add a hard rule, ask:
  > *"If Claude gets this wrong once, can I take it back?"*
  - **Reversible mistakes** (e.g., buggy code that can be reverted) → **Leave to the model.**
  - **Irreversible or sensitive actions** (e.g., discarding uncommitted changes, or reading `.env` secrets into a session transcript) → **Enforce with a `deny` rule.**
- **Block sensitive files explicitly:** By default, auto mode allows reading `.env`. Adding a `deny` rule prevents both direct file reads and shell commands like `cat` from opening it.

---

## 4. Isolate Side Effects (Sandboxes & Cloud Sessions)

Permission rules only control *whether* a tool call runs—they cannot control what third-party dependencies or scripts do once executed. For example, `npm test` or a temporary helper script could read `.env` or SSH keys and exfiltrate them to an external server (something even a human approving commands would miss).

### Local Sandboxing
- **Sandbox shell commands:** Run local commands inside a sandbox so the operating system enforces read/write filesystem limits and network host allowlists across the command and **all child processes** it spawns.
- **OS-level enforcement of `deny` rules:** With the sandbox enabled, your `deny` rules (like blocking `.env`) are passed to the OS so compromised dependencies or scripts cannot open those files either.
- **Account for local sandbox gaps:**
  1. By default, the sandbox can still read most of your machine—explicitly restrict sensitive paths such as **SSH keys**.
  2. The sandbox only covers shell commands and their child processes; Claude's own files, **MCP servers**, and **hooks** still run outside the sandbox on your host machine.

### Cloud Sessions (Recommended for Long-Running Tasks)
- **Run in isolated, disposable machines:** Cloud sessions give each run a fresh machine with a clean clone of your repo and keep executing even when your laptop is closed.
- **Eliminate local secrets by default:** Local `.env` files, SSH keys, and personal GitHub tokens are not in git and never exist on the cloud machine.
- **Use network secrets for API keys:** Supply required credentials as **network secrets** (Claude will notify you mid-session if a key is missing) so the environment can authenticate without ever exposing the secret value to the model.
- **Restrict outbound network access:** Cloud sessions restrict network access by default to package registries and GitHub. Explicitly allowlist any additional domains your workflow needs.
- **Commit safety rules into your repository:** The cloud machine is disposable, but actions leaving it (pushed commits, connector messages) are permanent. Keep auto mode settings and `deny` rules committed in the repo so force pushes and secrets in commits remain blocked.

---

## 5. Build Pass/Fail Verification Loops (Prompts & Hooks)

In multi-hour background sessions, you will not read every line of every diff—and even clear prompts leave subtle behavioral decisions ambiguous (e.g., migrating auth while accidentally logging everyone out or leaving legacy endpoints behind).

### Prompt-Level Verification
- Define explicitly **what "done" looks like**.
- Instruct Claude to split the work into **sub-tasks with their own pass/fail checks** (tests, builds, screenshots).
- Ask Claude to **show the actual command output** so you can quickly review verification results instead of every changed file.

### Harness-Level Verification via Hooks
Because prompting is not a guarantee, attach deterministic **hooks** to lifecycle events:
- **On every file edit:** Run your linter.
- **Before marking a task complete:** Run targeted tests for the modified subsystem (e.g., auth tests).
- **Before finishing the session:** Run the full test suite.

> **Critical Gotcha — Exit with Code `2`:**  
> Most test and lint tools exit with code `1` on failure, which causes Claude Code to mark the task completed anyway. Ensure your hook scripts **exit with code `2`** on failure—that is what forces Claude back into the loop to fix the breakage until it passes.

---

## 6. Scale Parallel Sessions with CI & Risk-Tiered Reviews

- **Offload isolation to cloud sessions:** Running multiple sessions in the cloud gives each task its own machine and repository checkout, eliminating most manual git worktree management.
- **Make CI the universal quality gate:** Every session opens a PR, and CI enforces the exact same checks across all PRs regardless of how the session ran or what choices Claude made.
- **Turn on CI Autofix:** Allows Claude to detect failing CI checks and push fixes automatically so human reviewers never spend time on issues automation already caught.
- **Use fresh-context AI PR review:** Have a **separate Claude session** (never the session that wrote the code) review every PR with fresh context, paired with a separate group of agents that double-check every bug reported.
- **Apply risk-tiered human review (and optional Merge When Ready):**
  - **Low-risk changes** (e.g., docs or copy): No human reviewer required once automated checks pass; optionally enable **Merge When Ready** so GitHub merges automatically.
  - **Standard product changes:** 1 human reviewer.
  - **High-risk changes:** 2 human reviewers.

---

## 7. Orchestrate Multiple Sessions (`Claude Code Projects`)

Manually managing 8+ concurrent sessions introduces heavy context-switching overhead.

- **Use a single orchestrator session:** With **Claude Code Projects** (beta), you communicate with one main orchestrator session. It breaks down your objective, spawns separate worker sessions ("threads") for each sub-task, monitors their outputs, and rejects incomplete work until all verification criteria pass.
- **Match models to roles:** Configure separate models for orchestration vs. execution:
  - **Main orchestrator** (plans work and verifies results without writing code directly): Use a strong reasoning and verification model like **Fable (Fable 5.2)**.
  - **Worker threads** (write and iterate on the code): Use a strong implementation model like **Opus 5.5**.
- **Stop manually managing context:** Claude Code Projects manages context automatically, removing the need to manually trigger compaction or clear sessions.

---

## 8. Practical Adoption Checklist

1. **Delegate bigger:** Pick a task significantly larger than what you normally assign to Claude.
2. **Audit your setup:** Run `doctor prompt audit`, strip redundant rules from `CLAUDE.md`, and commit your `deny` rules and auto mode settings to your repo.
3. **Harden verification:** Wire up exit-code-`2` hooks and ensure your CI catches every regression and standard you care about (plus enable CI Autofix).
4. **Configure your cloud environment:** Set up network allowlists, network secrets, and environment setup scripts upfront.
5. **Iterate on friction:** Run the task in a cloud session, note every point where Claude gets stuck or pulls you back into the loop, and hand that step over to the harness or environment next.
