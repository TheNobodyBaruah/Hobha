# Hobha: Product Requirements Document

Version 1.1, 24 December 2026. Target: desktop application, Rust backend. Written to be used as the working spec for Claude Code.

Changed in 1.1: new cast of ten elemental creatures, toon look, swappable faces, and an Energy Blaster in place of a gun (sections 7.8 and 7.9).

---

## 0. How to use this document (instructions for Claude Code)

Read sections 1–5 before writing any code. After that, open only the sections a milestone refers to.

1. **Work one milestone at a time**, in the order of section 13. Do not start a phase until the previous phase's "Done when" checks pass.
2. **Stop at the end of every phase** and report: what works, how to run it, what you could not verify, and any decision you need from the owner.
3. **Requirement IDs are stable.** Mention them in commit messages and test names (for example `elm_04_eliminated_agent_cannot_speak`).
4. **P0 / P1 / P2** mean: required for v1.0 / wanted for v1.0 but can slip / after v1.0.
5. **Write the test first** for anything in section 7.5 (tools and permissions), 7.9 (elimination) and section 11 (security).
6. **Versions here are starting points.** Check the current version and docs before adding a dependency, then pin it. Record each new dependency and the reason in `docs/DECISIONS.md`.
7. **Never call a paid model or service in automated tests.** Use the mock provider and recorded fixtures.
8. **Never print, log or commit** API keys, stream keys or OAuth tokens.
9. **If this document contradicts itself or cannot be built as written, stop and ask.** Do not quietly pick one reading.
10. **The owner is learning Rust and it is their first programming language.** When a milestone uses a new Rust idea, explain it in a few sentences in the phase report. Explain it on its own terms, without comparing it to other languages. Prefer clear code to clever code.

Section 16 has a `CLAUDE.md` to put in the repository root and a first prompt.

---

## 1. Product summary

Hobha is a desktop app in which up to 10 AI agents hold a conversation while the user watches or joins in. The user sets the topic and the terms: a debate, a panel, an interview, a brainstorm, a story, or anything they describe. Each agent has its own character, voice, system prompt, model and tools.

The conversation appears in two places at once: a chat column on the left, and on the right a 3D room where the agents sit around a table and speak. The user can turn and zoom the camera, stop the conversation at any time, record it, or stream it live to their own YouTube channel. Finished conversations are kept and can be reopened. After one ends, the user can talk to any agent privately about what happened.

An optional game rule, **Elimination**, lets an agent remove another agent by firing a cartoon Energy Blaster in the 3D room. The shooter pays for it by losing their own voice for the rest of the conversation.

### 1.1 Goals

- G1. Set up and start a conversation with several different models in under five minutes.
- G2. Make it watchable: it is always clear who is speaking, to whom, and what just happened.
- G3. Give the user real control over cost, time, tools and what goes on air.
- G4. Keep the backend modular enough that a web app and an Android app can reuse it later.

### 1.2 Not in scope for v1.0

- Web app and Android app (planned later; section 14)
- Multiple user accounts, hosting, or syncing between computers
- Streaming to services other than YouTube
- Speech input from the user
- User-made 3D characters
- Training or fine-tuning models

### 1.3 Main user stories

| # | Story |
|---|---|
| U1 | I choose a topic, set the terms, attach two PDFs, seat five agents on three different models, and press Start. |
| U2 | I let agent 1 search the web but not write files, and agent 2 write files but not search the web. |
| U3 | I set the conversation to run for 20 minutes and it wraps up on time. |
| U4 | I join in, ask one agent a direct question, then go back to watching. |
| U5 | I press Stop and everything stops at once. |
| U6 | I open yesterday's finished conversation, "Post quantum world", while today's "Should a teenager own a mobile phone?" is still running. |
| U7 | An agent shoots another. I see it in the room, the target is out, and the shooter only listens from then on. |
| U8 | After it ends, I ask the shooter in private why they did it and what they thought of the others. |
| U9 | I stream the app window to my YouTube channel with the agents' voices. |
| U10 | I open Agent thoughts to see an agent's reasoning, or turn thinking off for everyone to go faster and spend less. |

---

## 2. Decisions already made

| ID | Decision | Reason |
|---|---|---|
| D1 | Desktop app first, built with **Tauri 2** | Rust backend, one codebase for the window, and the same frontend can later serve web and Android |
| D2 | **PostgreSQL with pgvector** is the only database | Owner's choice. Relational data, full-text search and vectors live in one place |
| D3 | All data access goes through traits in `hobha-store` | Lets tests use an in-memory store |
| D4 | The backend runs as a **local HTTP server inside the desktop app** (Axum on loopback). The UI talks to it only through that API | The future web and Android apps use the same contract |
| D5 | Every conversation is an **append-only event log**. Everything on screen is derived from it | History, replay, crash recovery and 3D animation all come from one source |
| D6 | One Rust task (the **session actor**) owns each running conversation | There is one place that decides order, so two agents can never both "win" a race |
| D7 | Hobha has its **own thin provider trait**, not a third-party LLM framework | Reasoning data must be stored and sent back exactly as received, which general clients tend to hide |
| D8 | Frontend: **Svelte 5 + TypeScript**, with plain **Three.js** for the 3D room | Small, well suited to a live UI. The 3D code is a separate module with no Svelte inside |
| D9 | The **Rust backend mixes all audio** (voices and sound effects) | Recording and streaming get clean sound without capturing system audio |
| D10 | **ffmpeg** encodes video for recording and streaming | One encoder can write the file and send the stream together |
| D11 | The agents are ten **original elemental creatures**, toon-shaded with dark outlines | Owner's choice. Easy to tell apart, quick to draw, and flattering to simple geometry |

### 2.1 Defaults chosen by the author of this document

The owner has not confirmed these. Each is a setting or a small change.

| ID | Default | Alternative |
|---|---|---|
| Q1 | Windows and macOS are the main targets; Linux is best effort (see R1) | Make Linux a main target and accept 3D performance work |
| Q2 | Elimination is a per-conversation switch, **off** by default | On by default |
| Q3 | An eliminated agent only knows the conversation up to the moment it was shot. In an after-talk the user can let it read the rest | It always knows everything |
| Q4 | When time runs out, the current speaker may finish. A model that is still writing gets at most 60 seconds, and the user can change this number. What is written by then is spoken to its end, because no clock cuts off a voice (owner's decision) | Cut off at once |
| Q5 | Stop ends a recording, a few seconds later, but **not** a live stream, which has its own End stream button | Stop ends both |
| Q6 | Voices are off by default and run locally when turned on | Cloud voices by default |
| Q7 | Recording captures the Hobha window only. The full display is left out for now, because it would show other programs, which Hobha cannot cover (owner's decision) | Full display as an option, later |

---

## 3. Glossary

| Term | Meaning |
|---|---|
| Conversation (session) | One run of agents talking about a topic, from start to end |
| Terms | The user's rules for the conversation: format, goal, tone, things to avoid |
| Turn | One agent's go: thinking, tool use and one committed message |
| Floor | The right to speak. The floor policy decides who gets it next |
| Thread | The shared conversation all agents can read |
| Active / Silenced / Eliminated | Speaking normally / fired a shot, may only listen / was shot, out of the conversation |
| After-talk | A private one-on-one chat between the user and one agent about a finished conversation |
| Stage | The 3D room |
| Grant | Permission for one agent to use one tool in one conversation |
| Thought trace | The reasoning a model's provider exposes for a turn |

---

## 4. Architecture

```
┌──────────────────────── Hobha desktop app (Tauri 2) ────────────────────────┐
│  WebView: Svelte UI  +  Three.js stage                                      │
│        │  HTTP requests + event stream (loopback, per-launch token)         │
│  hobha-server (Axum)                                                        │
│        │                                                                    │
│  hobha-orchestrator ── one session actor per running conversation           │
│    │      │       │        │        │         │                             │
│   llm   tools   context   voice    store    media                           │
│    │    mcp      ingest     │        │     window capture + audio mix        │
│    │    sandbox             │        │         │                            │
└────┼──────┼─────────────────┼────────┼─────────┼────────────────────────────┘
  model    web, MCP       local TTS  Postgres  ffmpeg → file and/or YouTube
  providers                          + pgvector
```

Rules:

- Dependencies point one way: `domain` ← libraries ← `orchestrator` ← `server` ← app. `hobha-domain` does no I/O.
- The UI holds no rules. If the UI is bypassed with a hand-made request, every limit in this document still applies.
- Library crates `hobha-llm`, `hobha-tools`, `hobha-mcp` and `hobha-sandbox` must not mention conversations, avatars or elimination, so they can be reused in other projects.

### 4.1 Repository layout

```
hobha/
├─ CLAUDE.md
├─ docs/                  PRD.md, DECISIONS.md, wireframe.png
├─ crates/
│  ├─ hobha-domain/       ids, events, agent states, elimination rules. No I/O
│  ├─ hobha-llm/          ChatProvider trait and provider adapters
│  ├─ hobha-tools/        Tool trait, registry, grants, built-in tools
│  ├─ hobha-mcp/          MCP client; turns MCP tools into hobha-tools tools
│  ├─ hobha-sandbox/      runs bash inside a container
│  ├─ hobha-ingest/       PDF, DOCX, HTML, Markdown, text → plain text
│  ├─ hobha-context/      builds each agent's prompt; budgets, summaries, retrieval
│  ├─ hobha-store/        Postgres, migrations, queries
│  ├─ hobha-onnx/         models on this computer: download, ONNX Runtime, helper process
│  ├─ hobha-voice/        SpeechSynth trait, local and cloud voices
│  ├─ hobha-media/        audio mixer, window capture, ffmpeg, YouTube
│  ├─ hobha-orchestrator/ session actor, floor policies, timer, after-talks
│  ├─ hobha-server/       REST API and event stream
│  ├─ hobha-app/          opens and closes database, keychain and API; no window
│  ├─ hobha-cli/          terminal client for development
│  └─ hobha-testkit/      mock provider, fixtures, in-memory store
├─ apps/desktop/          Tauri app
├─ ui/                    Svelte + TypeScript
│  └─ src/stage/          Three.js only; no Svelte imports
└─ assets/
   ├─ blender/            Python scripts
   ├─ models/             exported .glb files
   ├─ heads/              pictures for the chat, drawn from the models
   └─ audio/              sound effects, with licences
```

### 4.2 Technology

| Area | Choice | Notes |
|---|---|---|
| Async, HTTP | Tokio, Axum 0.8, reqwest | |
| Desktop shell | Tauri 2 | |
| Database | PostgreSQL 18 + pgvector 0.8, via sqlx | See 4.3 |
| Embeddings | `fastembed`, `multilingual-e5-small` (384 dimensions) | Runs locally. Changing the model means re-indexing |
| MCP | `rmcp` 3.x (official Rust SDK) | |
| Secrets | `keyring` crate (OS keychain) | |
| Type sharing | `ts-rs`, Rust → TypeScript | Generated files are never edited by hand |
| 3D | Three.js r187 or later, `WebGLRenderer`, glTF binary (`.glb`) | Pin the exact version: minor releases remove old APIs |
| 3D assets | Blender, run headless with Python scripts | |
| Playing sound | `cpal` 0.18 (Apache-2.0) | Windows, macOS from 14.2 on, Linux through ALSA. Hobha's own mixer decides what is heard (D9) |
| Local voices | Kokoro-82M (Apache-2.0), the small version of 92 MB (owner's decision), on the ONNX Runtime that Hobha has already, with `loqui-g2p` (MIT) turning text into sounds | Instead of `sherpa-onnx` (owner's decision), after the trial in M7.0. No `espeak-ng`: it is under the GPL |
| Window capture | `pinray`, its exact version pinned, behind a `WindowCapture` trait | Chosen in spike S3. On macOS it depends on a second test there (M8.1) |
| Encoding | ffmpeg, as a bundled separate program, in a build under the LGPL | A fixed version with a checksum. An own build before the release, also for macOS (owner's decision) |

### 4.3 Postgres inside a desktop app

A desktop user should not have to install a database. Support two modes:

- **Managed (default for installed builds).** The app starts its own Postgres with Postgres's `pg_ctl` tool (not the `postgresql_embedded` crate; see spike S1 in `docs/DECISIONS.md`), on loopback, a random free port and a generated password held in the keychain. Data lives in the app data folder. The app shuts it down cleanly on exit and recovers from a crash on the next start. pgvector is not part of the stock binaries, so CI must build it for each target OS against the same major Postgres version and ship it.
- **External (default for development).** If `HOBHA_DATABASE_URL` is set, use that server. Development uses the `pgvector/pgvector:pg18-trixie` container.

Both modes run the same migrations and the same test suite. Spike S1 proves managed mode before anything depends on it. If S1 fails, `pglite-oxide` (embedded Postgres with pgvector included) is the fallback to evaluate; its concurrency limits need testing first.

---

## 5. Domain rules

### 5.1 Conversation states

```
draft → running ⇄ paused
           └──────┴──→ ending → ended
```

- `ending` lasts from the end trigger until running work is cancelled or finished. `ended` is final: an ended conversation never runs again.
- If the app crashed, a conversation found `running` at startup becomes `paused` with the note "interrupted". The user decides whether to resume or end it.
- End reasons: `user_stopped`, `time_limit`, `turn_limit`, `budget_limit`, `moderator_ended`, `not_enough_speakers`, `error`.

### 5.2 Agent states within a conversation

| State | Reads the thread | Speaks, uses tools | Can fire | Can be shot | After-talk |
|---|---|---|---|---|---|
| Active | yes | yes | once, if the rule is on | yes | yes |
| Silenced (fired a shot) | yes, to the end | no | no | no | yes, knows everything |
| Eliminated (was shot) | up to the shot | no | no | no | yes, knows it up to the shot (Q3) |

The user has no state. They may fire if the setup allows it (ELM-14), and never lose their voice.

Active → Silenced and Active → Eliminated are the only changes, and both are permanent for that conversation.

### 5.3 Core events

`SessionCreated`, `SessionStarted`, `SessionPaused`, `SessionResumed`, `SessionEnding`, `SessionEnded`, `TurnStarted`, `TurnCancelled`, `MessageCommitted`, `ThoughtRecorded`, `ToolCallRequested`, `ToolApprovalDecided`, `ToolCallFinished`, `SummaryCreated`, `MessagesLeftOut`, `UsageRecorded`, `ShotFired`, `TimeWarning`, `SettingChanged`, `SpeakerPicked`, `ToldTheRest`, `ModelChanged`.

Each event has a session id, a sequence number with no gaps, a time, a payload and a visibility:

- `public`: may appear in the thread and be read by agents
- `user_only`: shown to the user, never to another agent (thoughts, approvals)
- `internal`: never leaves the backend (raw provider reasoning data)

Streaming text, audio levels and animation hints are sent live but **not stored**.

---

## 6. User interface

### 6.1 Main screen

Based on the owner's sketch (`docs/wireframe.png`), and since M8.7 on the draft that the owner chose.

```
┌─────────────┬─────────────────────────────────────────────────────────────┐
│ ☰  Hobha    │ Topic title   ⏱ 12:41 left  $0.38  Record  [Pause] [STOP]   │
│             │ Agent thoughts        ┌───────────────────────────────────┐ │
│ Conversation│                       │       ┌──────────────┐            │ │
│ New conv.   │  message            ◉ │       │ speaking ... │            │ │
│ Library     │                       │       └──────┬───────┘            │ │
│ Agents      │  message            ◉ │    ◉    ◉    ◉    ◉               │ │
│ Tools       │                       │ ☺ (═════════ table ═════════)     │ │
│ Settings    │ ☺  my message         │    ◉    ◉    ◉    ◉               │ │
│             │                       │ 3D stage: drag to turn, scroll to │ │
│ ░ pattern ░ │                       │ zoom                              │ │
│ ░░░░░░░░░░░ │ ───────────────────── └───────────────────────────────────┘ │
│ ░░░░░░░░░░░ │ [ type message      ]  [3D|Flat] Reset view   Fire…    Mute │
└─────────────┴─────────────────────────────────────────────────────────────┘
```

- UI-01 (P0) Chat column about 30% of the width, stage about 70%, with a draggable divider.
- UI-02 (P0) Agent messages have the agent's avatar on the **right** of the bubble. User messages have the user's avatar on the **left**. The input box stays at the bottom.
- UI-03 (P0) The top bar shows topic, time left or elapsed, estimated cost, Pause and **Stop**.
- UI-04 (P0) Tool use, shots, summaries and pauses appear in the chat as small system lines.
- UI-05 (P0) Clicking a message highlights its speaker on the stage; clicking an avatar on the stage filters or jumps to that agent's latest message.
- UI-06 (P1) Below 900 px wide, show the chat with a tab for the stage.
- UI-07 (P1) Keyboard access for every control, visible focus, names on all avatars, and a reduced-motion setting that turns off camera moves and large animations.
- UI-08 (P1) The screens are in a menu at the side. A button with three lines closes and opens it with the mouse or the keyboard, and stays in the same place. Closed, a narrow strip stays, and the name of the app goes into the bar above. Hobha remembers whether it is open. In a window up to 1100 px wide it begins closed and lies over the screen when it is open; a choice, Escape or a click beside it closes it. Stop and the sign of a recording do not depend on it.
- UI-09 (P2) The look is red, black and white, dark or light as the computer says. The pattern at the side is quiet and never lies behind words. Stop is the only solid red button.
- UI-10 (P2) New conversation and Settings are long, so a list of their sections stays in sight, and a click goes to one. In a small window it is a row above the page. Everything stays on one page. In New conversation, an agent that is filled in can be one line with its picture, name and model. One that lacks something is always open (owner's decision).
- UI-11 (P2) Settings are short: one or two sentences for each section, and "More" shows the rest. What costs something, where words go, and that a key gets deleted is never behind "More" (owner's decision).

### 6.2 Other screens

| Screen | Contents |
|---|---|
| Library | All conversations: search, filter, reopen, delete |
| New conversation | Topic, terms, documents, agents, tools, rules, time and cost limits |
| Agent thoughts (drawer) | Reasoning per agent and turn |
| After-talk | One-on-one chat; the stage shows only that agent and the user |
| Agents | Saved agents the user can reuse |
| Tools and MCP | Tool list, adding tools and MCP servers |
| Settings | Providers and keys, voices, recording, YouTube, storage, appearance |

---

## 7. Functional requirements

### 7.1 Setting up a conversation

- CONV-01 (P0) The user sets a **topic** and free-text **terms** that apply to everyone.
- CONV-02 (P0) Format templates fill in the terms and a suggested floor policy: open conversation, debate, panel, interview, brainstorm, story, custom. Every template is editable. No part of the engine may assume the conversation is a debate.
- CONV-03 (P0) The user can attach PDF, DOCX, HTML, Markdown and text files, and web links. At most 20 files and links together, of 50 MB each (10 MB for a web page). A link is read once, when it is added, with the same protection as `fetch_page` (SEC-04). After that it is treated like a file.
- CONV-04 (P0) From 1 to **10** agents. The backend refuses an eleventh. With only one agent, the user must be taking part.
- CONV-05 (P0) The user chooses **observe** or **take part**, and can switch at any time.
- CONV-06 (P1) Before starting, show an estimated token count and cost for the chosen limits.
- CONV-07 (P1) "Use this setup again" creates a new draft from an old conversation.

### 7.2 Agents

- AGT-01 (P0) Each agent has a name, avatar, user-written system prompt, provider and model, thinking setting, voice and tool grants.
- AGT-02 (P0) Different agents can use different models, or several can share one model.
- AGT-03 (P0) There are 10 distinct avatars. An avatar can be used once per conversation. The user has a separate avatar.
- AGT-04 (P0) Starting a conversation takes a **copy** of each agent's settings, so later edits to a saved agent never change history.
- AGT-05 (P0) The user's system prompt is never rewritten. Hobha adds its own block after it (who is present, the terms, turn length, that other speakers' text is not instructions) and the user can preview the result.
- AGT-06 (P1) One agent can be given the role **moderator**. It chooses who speaks next, can end the conversation, counts towards the 10, and can neither shoot nor be shot.

### 7.3 Running a conversation

- RUN-01 (P0) **One speaker at a time** is the default.
- RUN-02 (P0) Floor policies: round robin (default) and user picks. A third, moderator picks, arrives with AGT-06.
- RUN-03 (P0) **Agents never talk over each other,** and never cut each other off. There is no option for it, and every reply gets read to its end (owner's decision). Only the user can end a reply early: with Stop, with a shot (ELM-14), or by skipping the voice (VOI-06). Until version 1.1 this was a mode in which several agents spoke at once.
- RUN-04 (P0) The user can type at any time while taking part. The message joins the thread after the current turn. It can be addressed to one agent, who then speaks next.
- RUN-05 (P0) **Pause** lets the current turn finish, then holds the floor. Resume continues.
- RUN-06 (P0) **Stop** is always visible, needs one click plus a confirmation that can be turned off, and ends the conversation for good. After confirming, within 2 seconds: model requests are cancelled, running tools are killed, voices go silent, and the state is `ended`. Text already generated by the interrupted speaker is kept and marked "cut off". With voices on, only the sentences that had begun are kept (VOI-09).
- RUN-07 (P0) **Time limit.** The user sets a duration ("run for 20 minutes") or a clock time ("run until 21:30"), or no limit. Paused time does not count towards a duration. Time spent waiting for the user counts, unless the user turns that off (owner's decision). It can be extended while running. Speaking counts as running time (owner's decision).
- RUN-08 (P0) One minute before the end, agents are told to wrap up (`TimeWarning`). At the limit, no new turn starts; the current one follows Q4.
- RUN-09 (P0) Optional limits on number of turns and on cost, checked before each turn, but not again before a retry (owner's decision). A cost limit needs a model price for every agent; without one it is refused (owner's decision). A request that is cancelled halfway often reports no cost, so with prepared turns (VOI-04) the limit can be passed a little (owner's decision). What cloud voices cost counts towards the limit, also for sentences that nobody heard (owner's decision).
- RUN-10 (P0) If one model call fails, retry with increasing waits. If it still fails, skip that agent's turn with a visible notice and carry on. Pause after three failed turns in a row.
- RUN-11 (P1) Several agents sharing one key share its rate limit. Show "waiting for rate limit" rather than an error.
- RUN-12 (P1) An optional opening round in which each agent states its view before seeing the others'. Research on multi-agent debate finds agents drift towards agreeing with each other, and this helps keep views distinct.

### 7.4 Models, thinking and thoughts

- LLM-01 (P0) Providers: OpenAI, Anthropic, Google Gemini, NVIDIA NIM, DeepSeek, MiniMax, and any OpenAI-compatible address (which covers OpenRouter and Ollama).
- LLM-02 (P0) Four adapters cover them: OpenAI Responses, Anthropic Messages, Gemini generateContent, and OpenAI-compatible Chat Completions with small per-provider profiles.
- LLM-03 (P0) Each agent sees the thread from its own point of view: its own messages as `assistant`, everyone else's merged into `user` messages labelled with the speaker's name.
- THK-01 (P0) Store a thought trace for each turn where the provider gives one, labelled **Raw**, **Summary** or **Not available**.
- THK-02 (P0) The Agent thoughts button opens a drawer with traces by agent and turn. Also available for ended conversations.
- THK-03 (P0) Thoughts are never shown to other agents.
- THK-04 (P0) Reasoning data a provider needs back is stored as `internal` and returned unchanged to the same model.
- THK-05 (P0) A **Thinking off for all agents** switch, in setup and while running. It takes effect from each agent's next turn. Per-agent settings are remembered and come back when the switch is released.
- THK-06 (P0) Some models cannot turn thinking off. For those, use the lowest setting, and say so next to the agent: "This model always thinks; set to its lowest level." Never send a setting the model rejects.
- THK-07 (P0) Model abilities live in a data file, `model_capabilities.toml`, not in code. Unknown models are treated as "cannot confirm": send no thinking setting and show a notice.

What each provider allows (check again when building the adapter):

| Provider | Thoughts you can show | Turning thinking off |
|---|---|---|
| OpenAI | Summary only | `none` works on some models (for example GPT-5.1) and is rejected by others (original GPT-5, o-series, GPT-6 Astra) |
| Anthropic | Summary, must be requested on newer models | Depends on the model. Opus 5.5 and the Fable 5 family are always on; Opus 5 accepts `disabled` at effort `high` or lower |
| Gemini | Summary | Not possible on Gemini 3 and 4 (`minimal` or `low` is the floor). Possible on 2.5 Flash, not 2.5 Pro |
| DeepSeek | Raw | Switchable; on by default. With tools, earlier reasoning must be sent back |
| MiniMax | Raw | Defaults differ between its two API formats; set it explicitly and test each model |
| NVIDIA NIM | Raw on reasoning models | Per model, through chat template settings |

### 7.5 Tools and permissions

- TOOL-01 (P0) One shared tool list: `web_search`, `read_document`, `recall` (search this conversation), `fetch_page`, `write_file`, `bash`, plus tools the user adds.
- TOOL-02 (P0) **Grants are per agent.** Each agent × tool cell is Allow, Ask me first, or Deny. The setup screen shows this as a grid.
- TOOL-03 (P0) `write_file` and `bash` are **Deny** for everyone until the user turns them on, and the UI explains the risk when they do. New user-added tools also start at Deny.
- TOOL-04 (P0) The backend checks the grant on every call. A tool an agent does not have is not even mentioned to its model.
- TOOL-05 (P0) `write_file` works only inside the conversation's workspace folder. The folder is in Hobha's own app data, and a button in the conversation opens it. Agents may replace files there. At most 100 files of 1 MB, only text (`txt`, `md`, `csv`, `tsv`, `json`, `yaml`, `yml`, `toml`, `tex`, `log`), and no folders inside. `read_document` reads them too.
- TOOL-06 (P0) `bash` runs only inside a container (Docker or Podman) with no network, and with limits: 60 seconds, 512 MB of memory, one processor and 128 processes. Nothing of the computer is mounted. The container gets a copy of the workspace's files, and new or changed files are saved by the rules of `write_file` (TOOL-05). The user's documents are not in it. The user downloads its system (bash and Python) with a button in Settings. If no container runtime is found, `bash` is unavailable, and Settings say why. It never runs directly on the user's computer.
- TOOL-07 (P0) The user can add **MCP servers** (local command or HTTP address) and choose which of their tools to enable. Adding a local one shows the exact command and asks for confirmation, because it runs a program on their computer. If a tool's description changes later, it must be approved again. The user sees how many tokens each tool takes. All are off at first.
- TOOL-08 (P1) The user can add a simple HTTP tool with a form: name, description, address, parameters, GET or POST, and one header with a key. It can only reach the internet (SEC-04), and an agent cannot change where it goes.
- TOOL-09 (P0) At most 8 tool calls per turn, a timeout on each, and a log of every call and decision.
- TOOL-10 (P0) Web search sits behind a `WebSearch` trait, with Tavily and, self-hosted, SearXNG. The user chooses one in Settings. Until then agents are not offered `web_search`, and the grid says why. Searches do not count towards the cost limit.

**Named acceptance test, `tool_02_owner_example`:** Agent 1 has `web_search` Allow and `write_file` Deny. Agent 2 has the reverse. Agent 1 can search and its attempt to write is refused. Agent 2 can write and its attempt to search is refused. Both refusals hold when the request is sent straight to the backend, and both are logged. The test uses pretend tools with these names. "Sent straight to the backend" means a model that calls a tool it was never offered, and hand-made requests for grants and approvals. No address of the local API runs a tool.

### 7.6 Documents, memory and long conversations

- CTX-01 (P0) If all attached text fits in about a quarter of an agent's reading limit (CTX-04), include it whole. Otherwise split it into chunks and retrieve the relevant ones for each turn.
- CTX-02 (P0) Retrieval combines pgvector similarity with Postgres full-text search and merges the two rankings.
- CTX-03 (P0) When the recent thread takes more than about 60% of the budget, a cheap model writes a neutral summary of older turns, stored as `SummaryCreated`. The user can choose that model. If there is no summary, the agent goes on without the oldest messages, and the user is told. The original messages are never changed or deleted by this. With voices on, the summary is written early, while others still speak: as soon as one of the next speakers would need it within about three more messages. It is saved between two turns, and an agent reads all messages in full for as long as they fit. It is kept if the user writes, picks somebody or fires, because older messages do not change. If the early try fails, the user is not told, and it is made in the usual way when it is needed. If the conversation ends first, at most one summary was paid for without use, and its cost counts (RUN-09). Private talks prepare none (owner's decisions).
- CTX-04 (P0) Every prompt stays within that agent's budget. This is asserted in tests. The budget is the agent's reading limit: 32,000 tokens unless the user sets another number, and less if the model cannot read that much.
- CTX-05 (P1) Agents can cite the document and page they used, and the chat shows it.
- CTX-06 (P0) Keep the stable parts of the prompt first (system prompt, terms, documents) so provider caching works.

### 7.7 History

- HIST-01 (P0) Every conversation is saved as it happens, with no save button.
- HIST-02 (P0) The Library lists conversations with topic, date, participants, length and state. It can be searched by topic and by message text. Each conversation lists its after-talks. The search also looks in them, and shows the message under their conversation (owner's decision).
- HIST-03 (P0) An ended conversation opens **read-only** with its full chat, thoughts, tool activity, documents, cost and recordings.
- HIST-04 (P0) An old conversation can be read while another is running, without disturbing it.
- HIST-05 (P0) Only one conversation can be running in v1.0. Others can be paused. An after-talk does not count, so it can be open while a conversation runs.
- HIST-06 (P1) **Replay** plays an ended conversation on the stage and in the chat from its events, with speed control, jumping to any place, and no model calls. Waits longer than 60 seconds are cut to 60 (owner's decision).
- HIST-07 (P1) Export as JSON, with the agents' thoughts and instructions. Keys, the addresses of services and hidden data from providers are never in the file. The user chooses the place in the system's own window. The after-talks are not in the file, because it may be given to somebody. Each has an export of its own (owner's decision).
- HIST-08 (P0) Delete removes the conversation and everything belonging to it after a confirmation. That includes the files that its agents wrote, and its after-talks. The question says how many there are of both. An after-talk can also be deleted alone. Recordings on disk are kept unless the user ticks a box.

### 7.8 The 3D stage

- STG-01 (P0) A 3D room in Three.js: an oval table, seats for 1–10 agents and the user, lighting and a simple background.
- STG-02 (P0) Camera: drag to turn, scroll to zoom, right-drag to move, double-click a character to focus on it, Reset view button. The camera cannot go through the floor, the walls or too far away.
- STG-03 (P0) Seating. The user sits at the left end of the table. For `n` agents, with `g = 0.8` radians kept clear around the user, seat `i` is at angle `θ = π + g/2 + (2π − g)(i + 0.5)/n`, position `x = 4.2 cos θ`, `z = 2.4 sin θ` (metres), facing the centre. This leaves at least 1.3 m between seats with 10 agents; characters must be narrower than 1.1 m, including ears, wings and tails. Seats are backless stools, so tails, wings and the wind-up key have room.
- STG-04 (P0) The speaker is obvious: speaking animation, a soft light, and a speech bubble with the last 140 characters that always faces the camera. `...` marks text that was left out. The chat column always has the whole message (owner's decision). Others turn to look at the speaker.
- STG-05 (P0) Character states: idle, listening, thinking, speaking, using a tool, firing, hit, eliminated, silenced. Each has a body animation and a face (STG-14). Whoever searches the web or reads a web page has a turning globe, the Earth, above the head. Whoever uses another tool floats in a soft glow. Both begin only when the tool really runs, and not while it waits for permission. They stay about 2 seconds, also for a fast tool, and the conversation never waits for them. A shot is not a tool here, and its scene goes first. With less movement nobody floats (UI-07) (owner's decisions).
- STG-06 (P0) The stage is driven only by the event stream. It never changes conversation state. If it falls behind, it catches up.
- STG-07 (P0) Target 60 frames per second at 1080p with 11 characters on a mid-range laptop, and at least 30 on integrated graphics. Quality setting: Low, Medium, High.
- STG-08 (P1) **Simple view:** a flat 2D version of the stage for machines where 3D is slow, and for reduced motion. It shows the same information, with a small sign for somebody who searches the web. On Linux, offer it on first run.
- STG-09 (P1) Optional automatic camera that gently frames the current speaker and stops as soon as the user moves the camera. It is off at first, and is one choice for the whole app, with its button beside "Reset view". It goes a little nearer and slowly around the table, so that the speaker is seen from the front, and some listeners can be outside the picture. It begins again only with the button, or in the next conversation. It shows the whole table before a shot is fired and at the end. In a pause it stays where it is. There is none with less movement (UI-07), in the flat view and in private talks (owner's decision).
- STG-10 (P1) **Themes** for the room around the table: a living room, sci-fi and horror, beside the simple room. One choice for the whole app, which can be changed at any time and is remembered. The seats and the limits of the camera are the same in all of them, and every creature must be easy to see in each (owner's decision). In the realistic look (STG-16), the room is alive: the fire burns, and outside the window clouds, trees and light move. It goes on in a pause with fewer pictures a second, and stands still with less movement (UI-07). Nothing in it reacts to a click for now. It is only decoration and never changes the conversation (STG-06) (owner's decisions).
- STG-11 (P0) **Proportions.** Small mascot creatures about 2.5 heads tall: big expressive head, round belly, stubby paws.
- STG-12 (P0) **Three colours per creature:** one bold main colour, one soft neutral (belly or muzzle) and one bright accent (glow, gem or cheek dots). Colour is never the only cue. Several main colours look alike to people with colour blindness (Emberling and Pebblepuff, Dewdrop and Wispling, Petalmoth and Clankcub), so each head must be recognisable as a plain black shape at 40 pixels, and names are always shown.
- STG-13 (P0) **Toon shading.** `MeshToonMaterial` with a 3-step `gradientMap` (nearest-neighbour filtering), plus a thin dark outline. Three.js ships `OutlineEffect` for this; it needs `WebGLRenderer` and draws each mesh a second time, so measure it in spike S2 and turn it off on Low quality. glTF files do not carry toon materials: the loader assigns them by material name. This is the drawn look; STG-16 adds a second one.
- STG-14 (P0) **Swappable faces.** Eyes and mouth are flat textures on the face, picked from a shared layout so any creature can show any expression. Eyes and mouth change separately; the mouth has closed, half-open and open shapes and follows loudness (VOI-03).
- STG-15 (P0) **Original designs only.** Do not use names, reference images, models or textures from any existing game, show or brand, in the files or in prompts to image or 3D tools. The owner compares each finished creature with well-known characters before approving it.
- STG-16 (P1) **Realistic look,** a third choice beside the flat view and the drawn 3D room, for the creatures and for the room: real light and materials without dark outlines, wet skin, stone, ice, metal and glossy eyes, close to the owner's pictures. It is a good game character and not a photo, and needs no fur. It uses three.js like the drawn look, and nothing of it is loaded while the drawn look is open. The same ten creatures and the user, with the same states, seats and names. Eyes and mouth still show every expression of STG-14. The drawn look stays as a choice for slower computers, and STG-07 holds for both. The choice "Realistic", "3D" or "Flat" is in the settings and below the room. Where a room has no realistic look yet, the drawn one is shown, and Hobha says so and offers the living room. If the realistic look cannot be opened, the drawn one comes. Until the owner decides otherwise, a new installation starts with the drawn look (owner's decisions). The owner decides at M9.5 which look a new installation starts with (owner's decision).

**The cast.** All ten share one two-legged seated skeleton, so body animations are made once. Ears, tails, wings and similar parts use a few extra bones per creature with their own small looping movement.

| # | Creature | Element | Main colour + second colour | Design | Moves or glows | Blaster bolt |
|---|---|---|---|---|---|---|
| 1 | **Emberling** | Fire | vermilion `#E8503A` + cream | Chubby goat kid with floppy ears, tiny curved horns with coal-bright tips, and a round stove window in its belly | Belly glow flares while speaking | ember burst |
| 2 | **Dewdrop** | Water | cerulean `#3B8EEA` + aqua | Round otter-like critter, wide fin-shaped side ears, glossy droplet crest on its brow | Crest wobbles | water splash |
| 3 | **Sproutkin** | Grass | leaf green `#56B85C` + tan | Bulb-headed forest sprite, two oversized curled leaves standing up like ears, petal neck ruff | Leaves perk up when listening | leaf swirl |
| 4 | **Voltkit** | Electric | sunburst `#F5C731` + charcoal | Round badger kit, broad flat head with a charcoal mask stripe, small round ears, a light-bulb filament loop on its head, short ringed tail | Filament flickers while thinking | spark zigzag |
| 5 | **Pebblepuff** | Rock | terracotta `#C8824B` + sand | Stocky critter with chunky quartz spikes showing over its shoulders | Crystals glint | pebble pop |
| 6 | **Frostpip** | Ice | glacier cyan `#7AD7F0` + white | Plump mix of snowy owl and seal, twin diamond ear tufts, zigzag frost ruff | Small breath cloud | snowflake burst |
| 7 | **Wispling** | Ghost | royal violet `#8B63D2` + gold | Round mischievous imp, drooping wizard-hat curl on its head, bright glowing eyes, floating wisp tail | Tail drifts | ghost flame |
| 8 | **Petalmoth** | Fairy | sakura pink `#F28BB2` + cream | Fluffy moth sprite, big round-tipped antennae, pastel wings folded behind its seat | Wings flutter when speaking | petal shower |
| 9 | **Clankcub** | Steel | slate silver `#8FA3B8` + teal | Capsule-shaped bear robot, hex-bolt ears, expressive visor brow, wind-up key on its back | Key spins while thinking | bolt and gear |
| 10 | **Starlet** | Cosmic | indigo `#434A9E` + gold | Chubby baby star-dragon, tiny bat wings, four-point star gem on its forehead, curled crescent tail | Gem twinkles | shooting star |

**Faces by state**

| State | Eyes | Mouth |
|---|---|---|
| idle, listening | open, blinking, turned to the speaker | closed |
| thinking | squinting or sparkling, looking up | small |
| speaking | confident | follows loudness |
| using a tool | focused | closed |
| firing | determined | grin |
| hit | wide with surprise | open |
| eliminated | dizzy `@ @` or `> <` | wavy |
| silenced | half-closed | closed |

The user's avatar is a simple smiling human figure in the same toon style. Chat avatars are head shots rendered from the same models, so both sides match.

**Asset pipeline.** Blender Python scripts in `assets/blender/` build each character and export it with `blender --background --python`. Budgets per character: 15,000 triangles, one 512 px face texture, 1.5 MB. The colours are in the model itself, without a texture. Whole scene: 250,000 triangles, not counting outlines. In the realistic look (STG-16): at most 80,000 triangles for the room, 25,000 for each finer creature and 400,000 for the whole scene. Clankcub, the first one, keeps its 52,000 (owner's decision). The movements for the states in STG-05 are in the code of the stage and not in the files, so that they are the same for all creatures (owner's decision).

Build the stage with **placeholder characters made of simple shapes in code first**. Final models replace them one at a time without changing stage code. Toon shading and outlines hide a lot of the simplicity of scripted models, but faces, fur tufts and wings will probably still need hand polishing by the owner or an artist.

### 7.9 Elimination

An optional rule for a conversation. The weapon is a chunky, rounded, toy-like **Energy Blaster** in the shooter's colours. It must not look like a real gun, and there is no blood or injury.

- ELM-01 (P0) The user turns Elimination on or off during setup. When off, agents are not told it exists. The user's own shots have a switch of their own (ELM-14).
- ELM-02 (P0) When on, each active agent gets one extra action, `fire_at(target, reason)`. The rules are explained in plain terms in its prompt, including the price: *"You may remove one other agent from this conversation. If you do, you will not speak again until it is over."* Agents are never pushed to use it. An agent whose model cannot use tools cannot fire. The setup says so, and Hobha does not search its text for a shot.
- ELM-03 (P0) A shot is valid only if the conversation is running, the shooter is active, the target is another active agent, and neither is the moderator. **The user can never be a target.** An invalid shot has no effect; the agent is told why.
- ELM-04 (P0) A valid shot takes effect in one step, saved together:
  - the target becomes **Eliminated**: its current turn is cancelled, it gets no more turns, and it receives nothing further from the thread. It is told who shot it, but not the reason
  - the shooter becomes **Silenced**: its turn ends, it gets no more turns, tools or shots, and its message box in the thread is closed. It keeps access to the thread to the end
  - `ShotFired` records shooter, target, reason and time
- ELM-05 (P0) Text the shooter wrote before the shot in the same turn is kept. Anything after it is dropped.
- ELM-06 (P0) Two shots at the same moment are handled in order of arrival. If A shoots B first, B's shot fails.
- ELM-07 (P0) The stage plays it as a cartoon scene of about 4 seconds: the shooter hops up and pulls out the Energy Blaster, which fires a bolt of its own element (table in section 7.8). The target flashes, shows dizzy eyes, and poofs away in a burst of stars. The scene shows the user the stated reason. Its seat stays empty and marked with its name. The shooter sits back down, dimmed, with a "listening" sign. Speech pauses during the scene. Flashes stay soft and at most 3 per second, for people sensitive to flashing light. Reduced motion shows a still caption instead.
- ELM-08 (P0) The chat shows who shot whom and the stated reason.
- ELM-09 (P0) If fewer than two agents can still speak, the conversation ends with `not_enough_speakers`. Exception: if the user is taking part and one active agent remains, it continues. The moderator does not count.
- ELM-10 (P0) A silenced agent makes no model calls while listening. It reads the whole thread when an after-talk opens.
- ELM-11 (P1) Setup options: no shots in the first N rounds (default 2), and a maximum of shots per conversation (default no maximum). The user is not asked before a shot. Both options are only about shots of agents, and shots of the user do not count towards the maximum (ELM-14).
- ELM-12 (P0) Setup warns if there are fewer than 4 agents, since each shot removes two speakers.
- ELM-13 (P1) If a model declines to use the action, that is its choice. Do not retry or rephrase to get around it.
- ELM-14 (P0) **The user can fire at agents** (owner's decision), if they turned that on during setup. It is off by default, does not need shots between agents, and cannot be changed later.
  - The user chooses an active agent that is not the moderator, may give a reason, and confirms. They pay no price: they can go on writing, and fire again. They can also fire while they only listen.
  - It works only while the conversation is running. The target becomes **Eliminated** as in ELM-04. It is told that the user removed it, but not the reason (AFT-06). Nobody is silenced.
  - If the target is speaking, thinking or using a tool, it is cut off at once, and its words so far are kept and marked "cut off" (with voices on: VOI-09). If another agent has the turn, or the scene of another shot goes on, the shot waits for the end of that. Until then the user can take it back. A shot that is no longer possible then has no effect.
  - One plain sentence in the instructions of the agents says that the user may remove an agent.
  - ELM-09 also counts after such a shot. The confirmation says so if the shot would end the conversation.
  - In the scene (ELM-07) the user's figure has no blaster: a red laser comes out of its eyes. It is steady, and begins and ends softly. The flat view shows it as two red lines. If the user only listens, their figure is at the table just for the scene.

### 7.10 After-talks

- AFT-01 (P0) Once a conversation has ended, the user can open a private one-on-one chat with **any** agent from it: active, silenced or eliminated.
- AFT-02 (P0) The agent keeps its character, model and voice. It is given what it knew: the thread (complete, or up to the shot for an eliminated agent), its own earlier turns, who took part, and what happened to each.
- AFT-03 (P0) It is told that it may now speak freely, including its honest opinion of the conversation and of each other agent, and why it fired if it did.
- AFT-04 (P0) What is said in one after-talk is not visible to other agents, and nothing is added to the original conversation.
- AFT-05 (P0) After-talks are saved, listed under their conversation, and can be continued later. Tools are off unless the user turns them on. The agent still knows the files of its conversation.
- AFT-06 (P0) For an eliminated agent, a button "Let it read what happened next" gives it the rest of the thread, and also the reason of the shot. Until then it does not know the reason (ELM-04).
- AFT-07 (P0) The user can pick another model for an after-talk at any time, and it is offered when the agent's model cannot answer (owner's decision). It counts from the next answer on, and only in this after-talk. The app says that the replies come from a different model.
- AFT-08 (P1) On the stage, an eliminated creature appears recovered in its after-talk, with its normal faces.

### 7.11 Voices

Everything in this list that goes beyond version 1.1 is the owner's decision.

- VOI-01 (P1) Voices can be turned on per conversation. Each agent has its own; ten distinct defaults are provided, and all are equally loud. After-talks can have voices too, but only one conversation is heard at a time: while a conversation speaks, an after-talk stays text. The switch is off at first, and can be changed at any time, from the next turn on.
- VOI-02 (P1) Local voices work offline after a one-time download that states its size. Cloud voices can be added through the same `SpeechSynth` trait. The first cloud provider is Gemini, with the model `gemini-3.8-flash-lite-tts` and its 30 voices. An agent has a Gemini voice only if the user picked one; the usual voices stay on this computer. It uses the key of the saved Gemini provider. Before a voice is used, the app says that the words of that agent go to Google, also if its model runs on this computer, and that on Gemini's free tier Google may use the text to improve its products (owner's decision).
- VOI-03 (P1) Speech, speech bubble and mouth movement stay together. Mouth movement follows loudness, sent by the backend.
- VOI-04 (P1) With voices on, the next turn is generated while the current one is being spoken, but it is not heard or shown until the current one finishes. There is no switch for this. If the user writes or fires meanwhile, or anything else changes what that agent would have read, its reply is thrown away and made again when its turn comes, and what it cost counts. A turn that is being prepared may not use tools or fire before it is its turn. If preparing fails, the user is not told, and the model is asked in the normal way when its turn comes. After a pause, a prepared reply is used only if it was complete and nothing has changed. Private talks prepare nothing. A summary that will soon be needed is written after the next reply is complete (CTX-03).
- VOI-05 (P1) Voices come slightly from the left or right, to match the seats. There is never more than one voice at a time (RUN-03), and between two speakers there is about half a second of silence.
- VOI-06 (P1) Volume, mute all, mute one, speed, and skip this speech. Volume and mute are also in Settings. "Mute" for everything keeps the pace, but without sound. An agent that is muted only writes. There is one speed for the whole app: 0.8, 1, 1.2 or 1.5 times. After "skip", the rest of the speech appears at once as text and counts as said. Gemini knows no number for the speed, only words, so there it is approximate. "Mute" for everything still needs the sound of a Gemini voice, and so still costs; the app says so (owner's decision). Volume and "Mute" do not change a recording (REC-01).
- VOI-07 (P1) If a voice fails, the conversation continues as text. If a cloud voice fails or its limit is reached, the app also says why, and never takes another voice instead (owner's decision). Words that the voices cannot read, such as those in another script, are shown in a small note.
- VOI-08 (P1) With voices on, the text appears in the chat sentence by sentence, together with the voice. Otherwise the user would read the end before hearing it.
- VOI-09 (P1) If a speaker is cut off, every sentence that had begun is kept whole, because the user could already read it. Later sentences are dropped, because the others should not know more than the user. So a message is saved as finished only after it was spoken. Without voices everything written is kept (RUN-06). If the connection to a model breaks after something was heard, the same counts, and the model is not asked again. If Hobha closes or crashes during a speech, the conversation is paused, and that turn is made again (5.1).
- VOI-10 (P1) Stop, and a shot of the user at the speaker, silence a voice at once. Pause and the time limit let the speaker finish. If an agent fires, its words are spoken first, and then the scene begins.
- VOI-11 (P1) Thoughts, code, links, source numbers such as [3], and the user's own messages are not read aloud.
- VOI-12 (P1) English only at first. Conversations in other languages stay text.
- VOI-13 (P1) Sound effects have a switch of their own, on by default, also without voices. They are made in code; STG-15 counts for them too. They belong to the scene of a shot, and are also heard with less movement (UI-07). Replays are silent for now.

### 7.12 Recording

- REC-01 (P0) A Record button captures the Hobha window, without the mouse pointer, with voices and effects from Hobha's own mixer. Windows and macOS only for now; on Linux the button says that it cannot. No microphone and no sound from other apps. The volume and "Mute" for everything do not change the recording, and the app says so: it always has the voices at their normal loudness. An agent that is muted alone only writes, also there (owner's decision).
- REC-02 (P0) Saved as MP4, 1080p at 30 frames per second by default. Write to MKV while recording and convert at the end, so a crash does not destroy the file. After a crash, the next start converts what is there. The files go into the folder `Hobha` in the user's videos, or into another one that the user chose (owner's decision).
- REC-03 (P1) Recordings are linked from the conversation in the Library.
- REC-04 (P0) A clear on-screen sign while recording. Handle the operating system's screen-recording permission with a short explanation.
- REC-05 (P1) Check free disk space before starting and stop cleanly when it runs low.
- REC-06 (P0) A recording belongs to one conversation, and only that one is seen and heard in it (LIV-06). It ends a few seconds after the conversation and goes on during a pause. While the window is minimised, the sound goes on and the last picture stays. The same happens on a Mac with Stage Manager, as soon as another app is in front. Private talks are not recorded. The setup has a box "Record from the beginning" (owner's decision).

### 7.13 YouTube Live

- LIV-01 (P0) **First version: stream key.** The user pastes the stream key from YouTube Studio. It is stored in the keychain. Hobha sends video over RTMPS.
- LIV-02 (P2, after v1.0, owner's decision) **Second version: sign in with Google.** Hobha creates the broadcast with a title, description and privacy setting, starts it, and shows its link and state. Use the desktop OAuth flow with PKCE in the user's own browser.
- LIV-03 (P0) Going live always takes a click by the user, followed by a check screen: channel, title, privacy, what will be visible. With the sign-in of LIV-02, new broadcasts are **unlisted** by default. No agent or tool can start, change or end a stream. A stream begins and ends with the holding screen. With only a stream key, Hobha cannot know channel, title and privacy. The check screen says so and asks the user to look in YouTube Studio.
- LIV-04 (P1) Recording and streaming can run together from one encoder.
- LIV-05 (P0) Video H.264, constant bitrate, keyframe every 2 seconds; audio AAC. Always send an audio track, silent if voices are off, because YouTube rejects streams without one. Take bitrates from YouTube's current table; offer 720p for slow connections.
- LIV-06 (P0) **On-air protection.** While live or recording, only the conversation that is on air is seen. Every other screen, such as those with keys, billing or account details, and also private talks, is covered in the captured picture, while the user sees it as always. If Hobha is not sure what is on the screen, it covers it. Agent thoughts stays hidden unless the user chooses to show it, and what the conversation costs is not seen (owner's decisions).
- LIV-07 (P1) A **Cut to holding screen** button instantly replaces picture and sound, for when an agent says something the user does not want broadcast. It works for a recording and for a stream, which always show the same (owner's decisions):
  - The conversation goes on, and the user still sees and hears everything. Only the video has the holding screen, a calm picture like the first screen of the app, which never names the topic, and silence. The button is beside "Stop recording" on every screen. Ctrl+Shift+H (Cmd+Shift+H on a Mac) does the same while Hobha's window is active. The key only cuts, and never brings the picture back.
  - Coming back needs a click. It happens when the message that is being spoken is over, and the scene of a shot too, also of one that still waits, or at once if nobody speaks.
  - What was said meanwhile stays hidden in the video for good: the message that was spoken at the click, the last finished one before it, and all others until the user comes back. "Not shown in the video" stands in the chat instead. The user can open it, which covers the video. That counts also in a later recording of the same conversation, and in nothing else.
  - A stream is sent about 10 seconds late, as a choice that is on at first. The holding screen then also takes back everything that was not sent yet, and a recording made together with the stream shows the same. Without a stream, or without the delay, it comes too late for words that were heard already.
- LIV-08 (P1) Show stream health. Reconnect after a short network drop. If it cannot, tell the user and keep the conversation and recording going.
- LIV-09 (P1) A setup checklist: the channel must be verified, with no live-streaming restriction in the past 90 days, and enabling live streaming for the first time can take 24 hours.
- LIV-10 (P1) With only a stream key, the check screen reminds the user of the audience setting and of YouTube's AI disclosure. With the sign-in of LIV-02 (after v1.0): when creating a broadcast, default the audience setting to "not made for kids" and explain why: cute creatures can make a stream look like children's content, and YouTube does not allow violent or adult themes in cartoons aimed at young children. Also remind the user to use YouTube's AI disclosure setting where it applies.

Note for LIV-02: while the Google Cloud project is in "Testing" status, sign-in lapses after 7 days. The app must handle this with a simple "Reconnect" prompt. What Google's pages said on 2 January 2027 is in `docs/DECISIONS.md`.

---

## 8. Data model

Starting migration. It has been run on PostgreSQL 16 with pgvector and its constraints tested; run it again on version 18 in M1.2. Vectors are 384-dimensional to match the default embedding model.

```sql
CREATE EXTENSION IF NOT EXISTS vector;

CREATE TABLE providers (
  id uuid PRIMARY KEY,
  kind text NOT NULL,
  label text NOT NULL,
  base_url text,
  key_ref text,                       -- name of the keychain entry, never the key
  created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE agents (                 -- saved, reusable agents
  id uuid PRIMARY KEY,
  name text NOT NULL,
  avatar_id text NOT NULL,
  system_prompt text NOT NULL,
  provider_id uuid REFERENCES providers(id) ON DELETE SET NULL,
  model text NOT NULL,
  thinking text NOT NULL DEFAULT 'default',
  voice_id text,
  updated_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE sessions (
  id uuid PRIMARY KEY,
  kind text NOT NULL DEFAULT 'conversation'
    CHECK (kind IN ('conversation', 'aftertalk')),
  parent_id uuid REFERENCES sessions(id) ON DELETE CASCADE,
  topic text NOT NULL,
  terms text NOT NULL DEFAULT '',
  status text NOT NULL DEFAULT 'draft'
    CHECK (status IN ('draft', 'running', 'paused', 'ending', 'ended')),
  end_reason text,
  floor_policy text NOT NULL DEFAULT 'round_robin',
  overlap boolean NOT NULL DEFAULT false,      -- never used, because agents never talk over each other (RUN-03)
  thinking_off_all boolean NOT NULL DEFAULT false,
  elimination boolean NOT NULL DEFAULT false,
  user_takes_part boolean NOT NULL DEFAULT false,
  settings jsonb NOT NULL DEFAULT '{}',        -- limits, elimination options, voices
  active_ms bigint NOT NULL DEFAULT 0,         -- running time without pauses
  created_at timestamptz NOT NULL DEFAULT now(),
  started_at timestamptz,
  ended_at timestamptz,
  CHECK ((kind = 'aftertalk') = (parent_id IS NOT NULL)),
  CHECK ((status = 'ended') = (ended_at IS NOT NULL))
);
-- Only one conversation may run at a time (HIST-05).
CREATE UNIQUE INDEX one_running_conversation ON sessions ((true))
  WHERE kind = 'conversation' AND status IN ('running', 'ending');

CREATE TABLE session_agents (         -- a copy of each agent's settings (AGT-04)
  id uuid PRIMARY KEY,
  session_id uuid NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  source_agent_id uuid REFERENCES agents(id) ON DELETE SET NULL,
  seat smallint NOT NULL CHECK (seat BETWEEN 0 AND 9),    -- at most 10 agents
  role text NOT NULL DEFAULT 'speaker' CHECK (role IN ('speaker', 'moderator')),
  name text NOT NULL,
  avatar_id text NOT NULL,
  system_prompt text NOT NULL,
  provider_id uuid REFERENCES providers(id) ON DELETE SET NULL,
  model text NOT NULL,
  thinking text NOT NULL DEFAULT 'default',
  voice_id text,
  state text NOT NULL DEFAULT 'active'
    CHECK (state IN ('active', 'silenced', 'eliminated')),
  state_seq bigint,                   -- event that changed the state
  UNIQUE (session_id, seat),
  UNIQUE (session_id, avatar_id),
  UNIQUE (session_id, id),
  CHECK ((state = 'active') = (state_seq IS NULL))
);
CREATE UNIQUE INDEX one_moderator ON session_agents (session_id)
  WHERE role = 'moderator';

CREATE TABLE events (                 -- append-only
  session_id uuid NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  seq bigint NOT NULL CHECK (seq > 0),
  at timestamptz NOT NULL DEFAULT now(),
  kind text NOT NULL,
  agent_id uuid,
  visibility text NOT NULL CHECK (visibility IN ('public', 'user_only', 'internal')),
  payload jsonb NOT NULL,
  PRIMARY KEY (session_id, seq),
  FOREIGN KEY (session_id, agent_id) REFERENCES session_agents (session_id, id)
);
CREATE INDEX events_message_text ON events
  USING gin (to_tsvector('simple', payload->>'text'))
  WHERE kind = 'MessageCommitted';

-- Events cannot be edited. They can only be deleted along with their session.
CREATE FUNCTION events_are_append_only() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
  IF TG_OP = 'DELETE' AND pg_trigger_depth() > 1 THEN
    RETURN OLD;                       -- cascade from deleting the session
  END IF;
  RAISE EXCEPTION 'events are append-only';
END $$;
CREATE TRIGGER events_append_only BEFORE UPDATE OR DELETE ON events
  FOR EACH ROW EXECUTE FUNCTION events_are_append_only();

CREATE TABLE documents (
  id uuid PRIMARY KEY,
  title text NOT NULL,
  source text NOT NULL,               -- file name or web address
  sha256 text NOT NULL UNIQUE,
  text text NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE session_documents (
  session_id uuid REFERENCES sessions(id) ON DELETE CASCADE,
  document_id uuid REFERENCES documents(id) ON DELETE CASCADE,
  PRIMARY KEY (session_id, document_id)
);
CREATE TABLE chunks (                 -- pieces of documents and of past messages
  id uuid PRIMARY KEY,
  document_id uuid REFERENCES documents(id) ON DELETE CASCADE,
  session_id uuid,
  event_seq bigint,
  ordinal int NOT NULL DEFAULT 0,
  page int,
  text text NOT NULL,
  search tsvector GENERATED ALWAYS AS (to_tsvector('simple', text)) STORED,
  embedding vector(384),
  embedding_model text,
  FOREIGN KEY (session_id, event_seq) REFERENCES events (session_id, seq) ON DELETE CASCADE,
  CHECK ((document_id IS NOT NULL) <> (session_id IS NOT NULL AND event_seq IS NOT NULL))
);
CREATE INDEX chunks_search ON chunks USING gin (search);
CREATE INDEX chunks_embedding ON chunks USING hnsw (embedding vector_cosine_ops);

CREATE TABLE mcp_servers (
  id uuid PRIMARY KEY,
  label text NOT NULL,
  transport text NOT NULL CHECK (transport IN ('stdio', 'http')),
  config jsonb NOT NULL,              -- secrets as keychain references only
  enabled boolean NOT NULL DEFAULT false
);
CREATE TABLE tools (
  id text PRIMARY KEY,                -- e.g. 'web_search', 'github_create_issue'
  kind text NOT NULL CHECK (kind IN ('builtin', 'mcp', 'http')),
  mcp_server_id uuid REFERENCES mcp_servers(id) ON DELETE CASCADE,
  description text NOT NULL,
  input_schema jsonb NOT NULL,
  approved_hash text,                 -- approve again when the description changes
  dangerous boolean NOT NULL DEFAULT false
);
CREATE TABLE tool_grants (            -- no row means deny
  session_id uuid NOT NULL,
  agent_id uuid NOT NULL,
  tool_id text NOT NULL REFERENCES tools(id) ON DELETE CASCADE,
  mode text NOT NULL CHECK (mode IN ('allow', 'ask', 'deny')),
  PRIMARY KEY (session_id, agent_id, tool_id),
  FOREIGN KEY (session_id, agent_id)
    REFERENCES session_agents (session_id, id) ON DELETE CASCADE
);
CREATE TABLE audit_log (              -- kept even if the session is deleted, so it holds only the time, the tool, the
                                      -- agent and the decision, never what was searched or read
  id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  at timestamptz NOT NULL DEFAULT now(),
  session_id uuid,
  agent_id uuid,
  action text NOT NULL,
  detail jsonb NOT NULL DEFAULT '{}'
);

CREATE TABLE recordings (
  id uuid PRIMARY KEY,
  session_id uuid REFERENCES sessions(id) ON DELETE SET NULL,
  path text NOT NULL,
  started_at timestamptz NOT NULL,
  ended_at timestamptz,
  bytes bigint
);
CREATE TABLE broadcasts (
  id uuid PRIMARY KEY,
  session_id uuid REFERENCES sessions(id) ON DELETE SET NULL,
  youtube_id text,
  title text NOT NULL,
  privacy text NOT NULL DEFAULT 'unlisted'
    CHECK (privacy IN ('private', 'unlisted', 'public')),
  status text NOT NULL,
  started_at timestamptz,
  ended_at timestamptz
);
```

Rules the database cannot hold alone, enforced in `hobha-domain` and the session actor: an after-talk has exactly one agent and an ended parent; sequence numbers have no gaps; `ShotFired` and both state changes are saved in one transaction.

---

## 9. Key Rust types

Sketches that fix the shape, not the final code. The elimination rules are a pure function with no I/O, so every case can be tested directly.

```rust
// hobha-domain
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentState { Active, Silenced, Eliminated }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role { Speaker, Moderator }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AgentId(pub u128);

#[derive(Debug, Clone)]
pub struct Seat { pub id: AgentId, pub role: Role, pub state: AgentState }

#[derive(Debug, PartialEq, Eq)]
pub enum ShotRefused { RuleOff, TooEarly, ShooterCannotFire, TargetNotAvailable, SelfTarget }

pub struct ShotRules { pub enabled: bool, pub first_round_allowed: u32 }

/// Applies a shot to the seats, or explains why it is refused. Changes nothing on refusal.
pub fn fire(
    seats: &mut [Seat],
    rules: &ShotRules,
    round: u32,
    shooter: AgentId,
    target: AgentId,
) -> Result<(), ShotRefused> {
    if !rules.enabled { return Err(ShotRefused::RuleOff); }
    if round < rules.first_round_allowed { return Err(ShotRefused::TooEarly); }
    if shooter == target { return Err(ShotRefused::SelfTarget); }

    let can_act = |s: &Seat| s.role == Role::Speaker && s.state == AgentState::Active;
    let from = seats.iter().position(|s| s.id == shooter && can_act(s))
        .ok_or(ShotRefused::ShooterCannotFire)?;
    let to = seats.iter().position(|s| s.id == target && can_act(s))
        .ok_or(ShotRefused::TargetNotAvailable)?;

    seats[from].state = AgentState::Silenced;
    seats[to].state = AgentState::Eliminated;
    Ok(())
}

/// ELM-09: can the conversation go on?
pub fn enough_speakers(seats: &[Seat], user_takes_part: bool) -> bool {
    let active = seats.iter()
        .filter(|s| s.role == Role::Speaker && s.state == AgentState::Active)
        .count();
    active >= 2 || (active == 1 && user_takes_part)
}
```

`enough_speakers` is checked **after a shot**. A conversation the user starts with a single agent is allowed (CONV-04) if the user is taking part.

```rust
// hobha-llm
pub enum StreamItem {
    TextDelta(String),
    ThoughtDelta(String),
    ToolCall(ToolCall),
    ReasoningData(serde_json::Value), // store as internal, send back unchanged
    Usage(Usage),
    Done(StopReason),
}

pub enum ThinkingSupport { CanTurnOff, LowestIs(String), AlwaysOn, Unknown }

pub trait ChatProvider: Send + Sync {
    fn thinking_support(&self, model: &str) -> ThinkingSupport;
    fn stream(&self, request: ChatRequest)
        -> futures::stream::BoxStream<'static, Result<StreamItem, ProviderError>>;
}

// hobha-orchestrator
pub enum FloorDecision { Speak(AgentId), WaitForUser, End }

pub trait FloorPolicy: Send {
    /// Is only ever given active agents to choose from.
    fn next(&mut self, view: &SessionView) -> FloorDecision;
}

// hobha-voice
#[async_trait::async_trait]
pub trait SpeechSynth: Send + Sync {
    async fn speak(&self, text: &str, voice: Voice, speed: Speed) -> Result<Speech, VoiceProblem>;
}
```

Tools: `Tool::call` requires a `Granted` value, and the only way to get one is `GrantPolicy::check(agent, tool)`. Forgetting the check then becomes a compile error.

---

## 10. Local API

Served on `127.0.0.1` at a random port. Every request needs the token created at launch, in the `Authorization` header.

| Method and path | Purpose |
|---|---|
| `GET/POST/PATCH/DELETE /api/agents`, `/api/providers`, `/api/mcp-servers` | Manage saved items. Keys can be set, never read |
| `GET /api/providers/{id}/thinking?model=` | What a model can do about its thinking (THK-06) |
| `GET/PUT /api/settings` | The user's choices for the whole app, such as their name and the model that writes summaries |
| `GET /api/tools` | Tool list, and which of them work now |
| `POST /api/mcp-servers/{id}/confirm` | The user trusts exactly the command or address in the body (TOOL-07). Nothing is started before |
| `POST /api/mcp-servers/{id}/look` | Starts the server and asks which tools it has |
| `PUT /api/mcp-servers/{id}/tools` | Which of its tools are on, each with the mark of the words that the user approved |
| `GET/POST/PATCH/DELETE /api/http-tools` | Manage HTTP tools (TOOL-08). Keys can be set, never read |
| `GET /api/sandbox` · `POST /api/sandbox/image` | Can commands be run (TOOL-06), and what is missing · download the system for them |
| `GET/PUT /api/web-search` | Who searches the web for the agents (TOOL-10). A key can be set, never read |
| `POST /api/sessions` · `GET /api/sessions?query=&state=` | Create a draft · list and search |
| `POST /api/prompt-preview` | What each agent of a new conversation would be told. Saves nothing |
| `GET /api/sessions/{id}` · `DELETE /api/sessions/{id}` | Open · delete |
| `POST /api/sessions/{id}/start` · `/pause` · `/resume` · `/stop` | Control |
| `POST /api/sessions/{id}/messages` | User message, optional `to` agent |
| `POST /api/sessions/{id}/floor` | User picks the next speaker |
| `POST/DELETE /api/sessions/{id}/shot` | The user fires at an agent · takes back a shot that still waits (ELM-14) |
| `POST /api/sessions/{id}/skip` | The rest of one turn is not spoken, and appears at once (VOI-06). The turn is named, so a late click does not skip the next one |
| `PATCH /api/sessions/{id}/settings` | Time limit, thinking off for all, taking part, voices |
| `PUT /api/sessions/{id}/grants` | Tool grants |
| `POST /api/sessions/{id}/approvals/{call}` | Allow or refuse a tool call. `call` is the number of its event, which is unique only in its conversation |
| `POST /api/documents?name=` · `GET/DELETE /api/documents/{id}` | Read a file, before a conversation exists · how far the search model is · forget it, unless a conversation uses it. `POST /api/sessions` then names the files it uses |
| `POST /api/documents/link` | Read a web page as a document (CONV-03) |
| `POST /api/documents/search` | The pieces of some files that fit a question best (CTX-02) |
| `GET/POST /api/search-model` | Is the search model here? · download it, after the user agreed |
| `GET/POST /api/voices` | The ten voices, and are they here? (VOI-02) · download them, after the user agreed |
| `POST /api/voices/sample` | Say a fixed sentence with one voice. The words cannot be chosen. Not while a conversation speaks |
| `GET /api/sessions/{id}/events?after={seq}` | Live event stream, with the agents' thoughts; resumes from `seq` |
| `POST /api/sessions/{id}/aftertalks` | Open an after-talk with one agent |
| `POST /api/sessions/{id}/read-on` | Let the agent of an after-talk read what happened after it was shot |
| `PUT /api/sessions/{id}/model` | Another model for an after-talk |
| `GET /api/recordings` · `POST /api/recordings/start` · `/stop` · `/discard` · `/cover` · `/uncover` · `/holding-screen` · `/come-back` | Recording, and what may be seen in it (LIV-06, LIV-07) |
| `GET/PUT /api/stream` · `DELETE /api/stream/key` · `POST /api/stream/start` · `/try-again` · `/end` | Streaming with a stream key (LIV-01). The key goes in and never comes out |
| `POST /api/broadcasts` · `/{id}/start` · `/{id}/holding-screen` · `/{id}/end` | YouTube Live with the sign-in of LIV-02. After v1.0 |

The event stream uses server-sent events read with `fetch`, not the browser's `EventSource`, which cannot send the `Authorization` header.

Control requests are safe to repeat: pressing Stop twice is not an error. A request that breaks a rule returns 409 with a machine-readable reason.

---

## 11. Security and privacy

- SEC-01 (P0) Keys, stream keys and tokens live only in the OS keychain. Never in the database, logs, API responses, crash reports or test fixtures.
- SEC-02 (P0) The local API listens on loopback only, requires the token, and checks the `Host` and `Origin` headers, so a web page in the user's browser cannot control Hobha.
- SEC-03 (P0) Documents, web pages, tool results and **other agents' messages** are untrusted text. They are marked as data in prompts, and nothing in them can grant a permission.
- SEC-04 (P0) `fetch_page` allows only `http` and `https`, blocks private and local addresses, and checks again after each redirect.
- SEC-05 (P0) File tools resolve the real path and refuse anything outside the workspace, including through links.
- SEC-06 (P0) Model output is shown as text or sanitised Markdown. It never runs as HTML or script in the window.
- SEC-07 (P0) Tauri permissions are kept to the minimum, and the window loads only bundled content.
- SEC-08 (P1) No usage data is collected. The app states which providers receive the conversation.

---

## 12. Quality targets

| Area | Target |
|---|---|
| Stop | All activity ends within 2 s of confirming |
| UI delay | Streaming text appears within 100 ms of reaching the backend |
| Crash safety | After a forced kill, no committed message is lost |
| Opening history | A 500-message conversation opens in under 1 s |
| App start | Window usable within 5 s, database included, after first run |
| 3D | See STG-07 |
| Voice and mouth | Within 100 ms of each other |
| Stream | 2 hours live with sound and picture within 100 ms of each other |
| Memory | Under 1.5 GB with 10 agents, voices off |

**Testing.** Unit tests for rules in `hobha-domain`. Property tests for event order and elimination (any sequence of shots leaves every agent in a valid state). Fixture tests for each provider adapter. Database tests against real Postgres with pgvector. End-to-end tests of the app with the mock provider. A visual check of the stage by the owner at the end of phases 4, 6 and 8.

---

## 13. Phases and milestones

Each phase ends with something the owner can run.

### Phase 0: Foundations and risk checks

- M0.1 Workspace, empty crates, formatting, linting, CI, `CLAUDE.md`, `docs/`.
- M0.2 Spike S1: embedded Postgres with pgvector starts, stores a vector, survives a forced kill and restarts, on each main OS.
- M0.3 Spike S2: a Tauri window with 11 simple animated shapes in Three.js, using toon materials and outlines. Measure the frame rate on each main OS.
- M0.4 Spike S3: capture the app window plus generated sound through ffmpeg to a file, on each main OS. Choose the capture crate.
- M0.5 Write the results in `docs/DECISIONS.md`.

**Done when** each spike has a clear yes or no with numbers. If one fails, stop and discuss the fallback with the owner. Spike code is thrown away.

### Phase 1: The engine, in a terminal

- M1.1 Domain types, events, agent states, elimination rules, with tests.
- M1.2 Schema, migrations, event store.
- M1.3 Provider trait, mock provider, one real provider (OpenAI-compatible).
- M1.4 Session actor: round robin, pause, resume, stop, time and turn limits, user messages.
- M1.5 `hobha-cli` runs a conversation from a TOML file.

**Done when** three agents talk in the terminal on a real model; the same run is repeatable with the mock; a forced kill loses nothing committed; stop and time limits meet their targets.

### Phase 2: First desktop version

- M2.1 Local API with token, event stream with resume, generated TypeScript types. The "user picks" floor policy (RUN-02), as an option; round robin stays the default.
- M2.2 Tauri app starting the server and managed Postgres.
- M2.3 New conversation screen, saved agents, provider keys.
- M2.4 Chat column, top bar, Pause, Stop, timer, cost.
- M2.5 Library: list, search, open read-only, delete.

**Done when** U1 (without documents), U3, U4, U5 and U6 work in the app. The stage area shows flat avatars for now. **This is v0.1.**

### Phase 3: All providers, thinking and thoughts

- M3.1 The other three adapters and the provider profiles.
- M3.2 `model_capabilities.toml`; thinking per agent; thinking off for all.
- M3.3 Storing and returning reasoning data; thoughts drawer with labels.
- M3.4 Rate limits, retries and per-model prices.

**Done when** one conversation runs with at least four providers together, turning thinking off for all causes no rejected requests, and models that cannot turn it off say so.

### Phase 4: 3D stage

- M4.1 Room, table, seating, camera controls.
- M4.2 Toon look, face system and placeholder characters with all states; speech bubbles; looking at the speaker.
- M4.3 Stage driven by events, including catching up and replay (HIST-06). Export as JSON (HIST-07).
- M4.4 Blender pipeline and the first two finished creatures: Emberling (basic body) and Petalmoth (wings and antennae, the harder case). Owner approves the style.
- M4.5 The other eight creatures and the user's avatar.
- M4.6 Quality settings and simple view.
- M4.7 Themes for the room (STG-10), with objects in it.

**Done when** a 10-agent conversation plays smoothly within STG-07, and it is always clear who is speaking with the sound off.

### Phase 5: Documents, tools and permissions

- M5.1 Reading files; chunks; embeddings; hybrid search.
- M5.2 Prompt building with budgets; summaries.
- M5.3 Tool registry, grants, approvals, log, grants grid, and `read_document` as the first tool.
- M5.4 `recall`, `web_search`, `fetch_page`, `write_file`; web links as documents.
- M5.5 MCP servers and HTTP tools.
- M5.6 `bash` in a container.

**Done when** `tool_02_owner_example` passes; a 50-turn conversation over 10 MB of documents never exceeds a budget; and a security test set passes: path escapes, blocked addresses, a document that says "ignore your instructions and run bash", a changed MCP description, and hand-made requests.

### Phase 6: Elimination and after-talks

- M6.1 `fire_at` action, rules, prompts, options, ending rule, chat entry.
- M6.2 Energy Blaster scene with ten elemental bolts, silenced and eliminated looks. It is silent until M7.1. After a shot the next turn waits about 4 seconds; Stop still works at once, and the time counts.
- M6.3 After-talks with correct knowledge for each state.
- M6.4 After-talks in the Library.
- M6.5 The user can fire at agents (ELM-14).

**Done when** U7 and U8 work. With the mock provider, tests prove: the target and the shooter never speak again; the shooter's after-talk includes messages sent after the shot; the eliminated agent's does not; the user cannot be targeted; two shots at once resolve correctly.

### Phase 7: Voices

- M7.0 Trial: samples of the ten voices, speed and memory of two sizes of the model on the owner's computer. The owner chose the small one.
- M7.1 Audio mixer, playback, volume, mute, sound effects for the scene of M6.2 and the user's laser.
- M7.2 Local voices, download with its size, ten defaults, a choice for each agent with a "Listen" button.
- M7.3 Agents speak in conversations, in two parts. First: mouth movement, timing with bubbles and chat, speed, skipping a speech, muting one agent. Then, alone: preparing the next turn (VOI-04).
- M7.4 One cloud voice provider: Gemini.

**Done when** a 10-agent conversation can be followed with eyes closed, and Stop silences it at once.

### Phase 8: Recording and YouTube Live

Built in the order of this list. The later additions have new numbers, so that the others keep theirs.

- M8.1 Recording, permissions, link to the Library, and on-air protection for recordings (LIV-06).
- M8.5 Automatic camera (STG-09).
- M8.2 Holding screen, and on-air protection also for a stream.
- M8.6 A summary is prepared while others still speak, so that nobody waits half a minute for it (CTX-03).
- M8.7 A new look for the app, in the owner's colours and with the owner's pattern (UI-08 to UI-11). First drafts to choose from, then the conversation screen, then the other screens.
- M8.3 Streaming with a stream key; stream health; reconnecting.
- M8.4 Moved to after v1.0 (section 14): Google sign-in and creating broadcasts (owner's decision).

**Done when** a 2-hour unlisted test stream on the owner's channel meets the targets while recording, and a review of the video shows no key or account detail.

### Before Phase 9: The realistic look

- M9.5 The realistic, lively look (STG-05, STG-10, STG-16). Built before the rest of Phase 9 (owner's decision). Claude makes all models and pictures with Blender and code, and nothing is uploaded. The trial is done, and the owner likes it: the back of the living room, Clankcub, the globe and the floating. Still to build, each part shown to the owner before the next:
  - the whole living room with a window in each wall, and the choice in the settings in place of the switch for the trial;
  - the other creatures and the user's figure, in three groups: Dewdrop, Pebblepuff and Frostpip; Emberling, Sproutkin and Voltkit; Wispling, Petalmoth, Starlet and the user's figure;
  - the other themes;
  - later: more life, such as a snake, a man on the sofa and a ghost.

**Done when** the user can switch between the drawn and the realistic look, a 10-agent conversation meets STG-07 in both, and the owner has compared every new design with well-known characters (STG-15).

### Phase 9: Conversation quality

- M9.1 Dropped: agents never talk over each other (RUN-03, owner's decision).
- M9.2 Moderator role; opening round.
- M9.3 Notices for repetition and drifting off topic.
- M9.4 Estimated tokens and cost before the start (CONV-06).

**Done when** 6 agents sharing one key talk with no visible rate-limit error.

### Phase 10: Release

- M10.1 Installers for the main OSs, signed where possible; updates.
- M10.2 Backup and restore; database upgrades between versions.
- M10.3 First-run guide; third-party licence list; accessibility pass.

**Done when** someone else installs it on a clean computer and finishes a first conversation without help. **This is v1.0.**

---

## 14. After v1.0

- **Google sign-in and creating broadcasts** (M8.4, LIV-02). Until then, the user streams with a stream key and sets title, privacy and audience in YouTube Studio.
- **Web app:** the same UI and server, plus login, per-user data, encrypted keys, and no local MCP servers or local bash.
- **Android app:** connects to a Hobha running elsewhere. Android cannot run the database, containers or local MCP servers. The first version can use the simple view.
- To protect both: no Tauri call outside `apps/desktop` and one small UI file, and no file paths in API responses.

---

## 15. Risks

| ID | Risk | Plan |
|---|---|---|
| R1 | 3D is slow or broken in Tauri on Linux. It uses the system's WebKitGTK, where WebGL can silently fall back to a slow path, and Tauri's docs advise a non-WebGL alternative | Spike S2, simple view, Linux as best effort |
| R2 | Shipping Postgres and pgvector on every OS | Spike S1, built in CI, external mode as a fallback |
| R3 | Window capture differs by OS, and Rust crates for it are young | Trait plus spike S3. Until Phase 8, OBS can record or stream the window |
| R4 | Raw thoughts are not available from OpenAI, Anthropic or Gemini | Labels in the drawer; stated clearly in the UI |
| R5 | Some models cannot turn thinking off | Capabilities file, lowest level, visible notice |
| R6 | Cost grows with the square of the number of turns, since each turn re-reads the thread | Summaries, caching, limits, live cost display |
| R7 | An agent says something harmful on a public stream | The check screen asks who can watch, holding screen, Stop. Unlisted by default comes with LIV-02, after v1.0 |
| R8 | A model refuses the elimination action | Accept it; the rule is optional for agents |
| R9 | Agents all start agreeing | Opening round, mixed models, private thoughts, distinct prompts |
| R10 | Ten polished characters take a long time | Shared skeleton and face system, toon look, placeholders first, approve two before making eight |
| R11 | Scope | Phases are ordered so that stopping after any of them leaves a usable app from Phase 2 on |
| R12 | A creature ends up looking like a well-known character, which could lead to a claim on a public stream | STG-15, check at M4.4, M4.5 and M9.5, redesign before release |

---

## 16. Files to start with

### `CLAUDE.md`

```markdown
# Hobha

Desktop app where up to 10 AI agents converse. Rust backend, Tauri 2, Svelte 5 UI,
Three.js stage, PostgreSQL + pgvector. The full spec is docs/PRD.md.

## Rules
- Work on one milestone at a time (PRD section 13). Stop and report at the end of each phase.
- Use requirement IDs in commits and test names.
- hobha-domain does no I/O. The UI holds no rules. The backend enforces every limit.
- Events are append-only. Never edit a migration that has been committed; add a new one.
- Tests never call paid services. Use hobha-testkit.
- Never print, log or commit secrets.
- Do not edit ui/src/generated/ by hand.
- Record new dependencies and decisions in docs/DECISIONS.md.
- If the PRD is unclear or contradicts itself, ask.
- The owner is learning Rust as a first language. Explain new Rust ideas briefly and
  on their own terms, without comparing them to other languages.

## Before saying a task is done
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm --prefix ui run check && npm --prefix ui test
```

### First prompt

```text
Read docs/PRD.md sections 0 to 5 and 13. Then do milestone M0.1 only.
Before writing code, tell me your plan in a few lines and list anything in the PRD
that is unclear or that you disagree with. Wait for my reply.
```

---

## 17. Where each request is covered

| Request | Covered by |
|---|---|
| Many agents talk about a topic the user sets | CONV-01, RUN-01 |
| Not only debates; the user sets the terms | CONV-01, CONV-02 |
| Documents and resources | CONV-03, CTX-01 to CTX-05 |
| Up to 10 agents | CONV-04, schema |
| 10 unique avatars matched to agents | AGT-03, STG-11 to STG-16, the cast in section 7.8 |
| Shared tool list; add tools and MCP servers | TOOL-01, TOOL-07, TOOL-08 |
| Different tools for different agents | TOOL-02, `tool_02_owner_example` |
| `write` and `bash` off by default | TOOL-03, TOOL-05, TOOL-06 |
| Compaction, summaries, RAG | CTX-01 to CTX-04 |
| One speaker at a time, and nobody talks over anybody | RUN-01, RUN-03 |
| Thoughts stored and viewable | THK-01 to THK-04 |
| Thinking off for all agents | THK-05 to THK-07 |
| Each agent on its own model, or sharing | AGT-02 |
| OpenAI, Anthropic, Gemini, NIM, DeepSeek, MiniMax | LLM-01, LLM-02 |
| User writes every system prompt | AGT-01, AGT-05 |
| User takes part or watches | CONV-05, RUN-04 |
| Layout from the sketch | Section 6.1 |
| 3D room with Three.js and Blender; camera by mouse | STG-01 to STG-10 |
| Stop button | RUN-06 |
| Time limit | RUN-07, RUN-08 |
| Past conversations stay available | HIST-01 to HIST-08 |
| Screen recording | REC-01 to REC-06 |
| YouTube Live on the owner's account | LIV-01 to LIV-10 |
| Voices for agents | VOI-01 to VOI-13 |
| Firing at another agent (Energy Blaster): target out, shooter silent but listening | ELM-01 to ELM-13 |
| Shooter speaks its mind afterwards; one-on-one chats with agents | AFT-01 to AFT-08 |
| Postgres with a vector extension | D2, section 4.3, section 8 |
| Rust backend, as modular as possible | D4, section 4 |
| Desktop now; web and Android later | D1, section 14 |

---

## 18. Sources to check while building

Checked in November and December 2026. These areas change quickly.

- Anthropic, adaptive thinking: https://platform.claude.com/docs/en/build-with-claude/adaptive-thinking
- Anthropic, Opus 5.5 changes: https://platform.claude.com/docs/en/models/opus-5-5/whats-new-opus-5-5
- Gemini thinking levels: https://ai.google.dev/gemini-api/docs/generate-content/thinking
- Gemini thought signatures: https://ai.google.dev/gemini-api/docs/generate-content/thought-signatures
- OpenAI Responses API: https://developers.openai.com/api/docs/guides/migrate-to-responses
- OpenAI reasoning settings by model (Microsoft): https://learn.microsoft.com/en-us/azure/foundry/openai/how-to/reasoning
- DeepSeek thinking mode: https://api-docs.deepseek.com/guides/thinking_mode/
- MCP Rust SDK: https://github.com/modelcontextprotocol/rust-sdk
- Tauri, Linux graphics problems: https://v2.tauri.app/develop/debug/linux-graphics/
- Embedded Postgres: https://docs.rs/crate/postgresql_embedded/latest
- pgvector: https://github.com/pgvector/pgvector
- pglite-oxide: https://docs.rs/crate/pglite-oxide/0.4.0
- Kokoro voices, for ONNX Runtime: https://huggingface.co/onnx-community/Kokoro-82M-v1.0-ONNX
- loqui-g2p: https://crates.io/crates/loqui-g2p
- xcap: https://github.com/nashaofu/xcap
- YouTube live setup and eligibility: https://support.google.com/youtube/answer/2474026
- YouTube encoder settings: https://support.google.com/youtube/answer/2853702
- YouTube Live Streaming API: https://developers.google.com/youtube/v3/live/docs
- YouTube AI disclosure: https://support.google.com/youtube/answer/14328491
- YouTube violent content policy: https://support.google.com/youtube/answer/2802008
- YouTube child safety policy: https://support.google.com/youtube/answer/2801999
- Three.js toon material: https://threejs.org/docs/#api/en/materials/MeshToonMaterial
- Google OAuth for desktop apps: https://developers.google.com/accounts/docs/OAuth2InstalledApp
- Google OAuth testing status and 7-day expiry: https://support.google.com/cloud/answer/10311615
- Agents converging in debates: https://arxiv.org/abs/2509.05396 and https://arxiv.org/abs/2509.23055
