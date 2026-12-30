# Guide

[Deutsch](guide.de.md) · [Back to the README](../README.md)

> This guide describes the released versions up to 0.8 with their command line. The Rust
> app in `crates/` works the same in its window; its keys and pages are in
> [desktop.md](desktop.md).

## Getting back into a project

Codepick derives the state of every project itself. There is nothing to maintain.

- Each row shows what needs attention: an agent waiting for an answer, new agent
  commits, uncommitted changes, commits not pushed.
- **Ctrl+B opens the briefing**: goal, state, changes, reasons, open points and
  questions to test your understanding, plus new commits and sessions. “Understood”
  remembers the commit shown; from then on only newer work counts.
- **Ctrl+S shows past agent sessions** of Claude Code, Codex and OpenCode: your
  requests in order, the result, commits made during that time and edited files.
  Any of the last 20 sessions can be continued from there.
- “Summarize” lets Claude Code (Haiku) or Codex condense the facts. Optionally this
  happens on opening, for at most two active projects and every 30 minutes per
  project. It is off by default.

Sources are Git and the agents' local session data, which Codepick only reads.
Commits are matched to sessions by time. Files an agent changes through shell commands
are missing from the file list. Agent commits are recognised by author or
Co-Authored-By; others count as human. Before the first “Understood” the last
14 days apply, up to 100 commits.

### What the AI receives

Only with “Summarize” or automatic updates: project name, branch, file names, commit
texts and excerpts of the last three sessions (requests, edited files, last answer).
File contents are not read separately. A Codex session can reach Claude this way and
vice versa. Known key formats are masked, which is no guarantee. To see it beforehand:

    ~/.local/lib/codepick/codepick-core material PATH

Automatic updates leave out projects that were merely found.

Claude runs without tools, Codex in its read-only sandbox.

## Coding agents in the terminal

- Alt+Enter starts your agent in the project folder, Alt+Shift+Enter continues the
  last session (Ctrl works as well). Ctrl+G chooses agent, session and terminal.
- Ctrl+E can make an agent the Enter action of a project.
- Agents: Claude Code, Codex and OpenCode, also outside PATH in folders such as
  ~/.local/bin and ~/.opencode/bin.
- Terminals: Ghostty, kitty, Alacritty, WezTerm, foot, Ptyxis, GNOME Terminal, Konsole,
  XTerm and xdg-terminal-exec. The shell stays open after the agent quits.

## Keys

These are the defaults, the settings change them.

| Key | Action |
|---|---|
| Type, ↑ ↓ | search names, paths, notes and state; choose |
| Enter, Shift+Enter | open, open in a new window |
| Ctrl+1 … Ctrl+9 | open that result (Alt works as well) |
| Alt+Enter, Alt+Shift+Enter | start agent, continue its last session |
| Ctrl+B, Ctrl+S, Ctrl+G | briefing, sessions, agent menu |
| Ctrl+R | open the suggested file |
| Ctrl+E, Ctrl+M | choose the editor, edit note and status |
| Ctrl+D, Ctrl+P | add a folder, pin |
| Ctrl+O, Ctrl+T, Ctrl+C | file manager, terminal, copy path |
| Ctrl+K, Ctrl+L, Ctrl+comma, Esc | actions, focus search, settings, close |
| In the briefing: Ctrl+R, Ctrl+U, Ctrl+S | summarize, understood, all sessions |
| In the sessions: ↑ ↓, Enter | choose, continue |

With Toshy or similar Mac-style remappers, Cmd arrives as Ctrl. Option+letter types
special characters there, which is why nothing depends on Alt+letter.

## Settings

Open them with the gear in the palette, Ctrl+comma, the menu of the panel icon or
`codepick --settings`. Changes apply at once; every page can be reset.

- **Tools**: which agents and editors take part, what Enter opens, which agent and
  terminal are preferred. Everything found is on at first, and newly installed tools
  join by themselves. For Zed without any agent, switch all agents off and choose Zed.
  An agent that is off is not offered and its sessions are not read.
- **Projects**: which folders to search for Git projects, up to three levels deep. Usual
  names such as ~/Work or ~/dev are suggested, nothing is searched until you agree.
  Projects your agents worked in are added as well; that can be switched off. Finds
  are listed last, under “Found”. “Hide from the list” in the actions removes one,
  this page brings it back.
- **Shortcuts**: click one, press the new keys. Esc cancels, Backspace removes it, the
  arrow next to it restores the default. On GNOME the system-wide shortcut that opens
  Codepick can be set here too; it is stored in the GNOME settings.
- **Notifications**: see below.

## Notifications

The panel icon checks every ten minutes and reports, each kind switchable:

| Notification | When | A click opens |
|---|---|---|
| An agent is waiting for you | its last answer was a question, for ten minutes | the session |
| Much has changed | 5 agent commits or 300 lines since “Understood”, at most daily | the briefing |
| A new briefing is ready | written while you were not watching | the briefing |
| A note may be outdated | older than a week, then 5 commits or agent work a week later; at most every two weeks | the note |

Everything is told once, at most one thing per project and three per check. The first
look at each project only takes stock. Without the panel icon there are no notifications. Only the
40 projects at the top of the list are checked.

## Language

Codepick follows the system language. German and English are available; everything
else falls back to English. To try one: `LANGUAGE=de codepick`. [ARCHITECTURE.md](../ARCHITECTURE.md)
explains how to add a language.

## Data

Settings, notes, paths and opening times live unencrypted in
~/.local/share/codepick/projects.sqlite3 and stay local. Pins are shared with the
original plugin in ~/.config/omarchy/vscode-projects.json. Back up both to move to another computer.
The suggested file comes from the stored history of the VS Code family or the newest
change in Git; unsaved changes are not visible there.

`python3 ~/.local/lib/codepick/install.py --index` publishes projects as desktop entries for the system
search, `--clear-index` removes them. `codepick --search "term"` prints matching paths.

## Removing Codepick

Installed with the script:

    python3 ~/.local/lib/codepick/install.py --uninstall

Installed as a package: remove `codepick` with your package manager. Your notes and settings
stay in ~/.local/share/codepick until you delete them.
