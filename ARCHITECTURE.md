# Architecture

    Front ends: the window (crates/desktop, GPUI) and `codepick` for programs (crates/cli)
        │ traits in crates/core/src/ports.rs
        ├── codepick-core    Rust   facts: projects, state, briefings, agents, search
        ├── codepick-system  Rust   adapters: Git, editor history, editors, agents, notes
        └── backend          Rust   the VS Code family: project list, pins, editor history

Everything is Rust. The core decides, the front end shows. `codepick-core` knows neither
the window nor the computer: no files, no processes, no clock. Whatever has to touch the
computer is a trait in `ports`, implemented by `codepick-system`. `Services` in the core holds
them all and puts their answers together; `services()` in `codepick-system` is the only place
that plugs the real adapters in. A new agent or editor is one file in
`crates/system/src/agents/` or an entry in `crates/core/src/editor.rs`.

Details of the window, its adapters and its error trails are in
[docs/desktop.md](docs/desktop.md).

## The file to continue in

`EditorHistory` in the core, implemented through `backend`: the workspace storage of the
VS Code family says which file the cursor stood on and in which line; if nothing is stored
there, Git's newest change answers instead. Nothing is written into the editor.

## Sessions

They are only read, never written: Claude Code and Codex as JSONL, OpenCode from its
SQLite file, Freehand from the journal in the folder of each session. None of these formats is a promised interface, so anything unreadable is
skipped. Commits are matched by time, from the start of a session until 15 minutes after
its end. That is an approximation.

What no transcript shows, agents say themselves: `codepick hook` stores that a session asks
for permission, and `AgentTranscripts` adds it to that session until its transcript goes on.
See [docs/cli.md](docs/cli.md).

What the user answered when an agent asked is taken from the same transcripts and outlives
them in `decisions.db`, the only encrypted file. Its key is in the keychain of the system, so
only the window opens it. See [docs/desktop.md](docs/desktop.md#decisions).

## Finding projects

The catalog asks the history of the installed editors, the shared pins, and a search
through the folders the user chose (setting `roots`). An agent's worktree leads to the
project it belongs to; places below /tmp and hidden folders do not count there. The
result is kept, so the next start shows it at once while a new search runs in the
background. `hidden` holds what the user removed from the list.

## Settings and wording

Settings live in a local SQLite file. What is stored is what was switched off
(`agents_off`, `editors_off`), so new tools join by themselves. Every sentence the window
shows is in `crates/desktop/src/wording/`, one file per language; the core returns only
facts. To add a language, copy `wording/english.rs`, translate it, and add it to
`LANGUAGES` in `wording.rs` — the compiler finds what is missing.

## Why it works this way: cognitive debt

Cognitive debt is the growing gap between what is in the code and what people understand of
it. Agents widen it, because code appears faster than understanding.

| Finding | What follows |
|---|---|
| What gets lost first is the why ([Storey](https://margaretstorey.com/blog/2026/02/09/cognitive-debt/)) | reasons come from commit texts and sessions; if there is none, the briefing says so |
| Clean diffs and green tests feign understanding ([Osmani](https://addyosmani.com/blog/comprehension-debt/)) | unconfirmed agent commits are counted visibly, “Understood” is a deliberate act |
| AI helps when it supports understanding ([Ahmad](https://arxiv.org/html/2604.13277)) | questions to check yourself, not only a summary |

“Understood” is what you say about yourself. Codepick does not measure understanding.

## Platforms

Runs and is tested on Linux (Wayland and X11), macOS and Windows. What is missing on Windows
and for other toolkits is in [ROADMAP.md](ROADMAP.md).
