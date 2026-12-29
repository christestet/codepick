# Codepick

[Deutsch](README.de.md)

Open local projects in several IDEs from the desktop menu or the keyboard, and see
where each one stands. GTK 3 uses the system theme under Wayland and X11. The
palette quits after a choice; only the optional panel icon keeps running.

## Installation

Unpack the archive into your home folder. In the codepick folder run

    python3 install.py --tray

On GNOME, enable “AppIndicator and KStatusNotifierItem Support” in Extension
Manager. Other panels need a StatusNotifierItem host. `--tray` enables autostart and
starts the icon now, `--no-tray` turns autostart off, and without either option the
current setting stays.

The included build is for current Linux x86_64 with glibc. It needs GTK 3, JSON-GLib,
SQLite, Python 3 and an editor in PATH. On CachyOS, if needed:

    sudo pacman -S --needed git gtk3 json-glib sqlite python xdg-utils librsvg libdbusmenu-glib

Bind a keyboard shortcut of your choice, such as Super+Alt+O, to the path the
installer prints. Codepick also shows up in the application search.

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
else falls back to English. To try one: `LANGUAGE=de codepick`. ARCHITECTURE.md
explains how to add a language.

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

## Data

Settings, notes, paths and opening times live unencrypted in
~/.local/share/codepick/projects.sqlite3 and stay local. Pins are shared with the
original plugin in ~/.config/omarchy/vscode-projects.json. Back up both to move.
The suggested file comes from the stored history of the VS Code family or the newest
change in Git; unsaved changes are not visible there.

`python3 install.py --index` publishes projects as desktop entries for the system
search, `--clear-index` removes them. `codepick --search "term"` prints matching paths.

## Development

`make` builds the core (Blood 0.0.26), the GTK front end (C) and the MIT-licensed Rust
helper from christestet/omarchy-vscode-projects 0.6.0. It needs pkg-config, headers for
GTK 3 and JSON-GLib, SQLite, a C compiler, gettext, Rust 1.98 or later, Blood,
libdbusmenu-glib, Python with PyGObject and librsvg. `make check` also needs Xvfb, xauth,
xdotool and desktop-file-utils and works in a temporary home.

Commits follow Conventional Commits, versions follow SemVer. The number lives only in
package.blood and appears at the bottom left and in `codepick --version`.

    git config core.hooksPath .githooks    # checks commit messages, once per clone
    python3 release.py --dry-run           # show the next version and changelog
    python3 release.py                     # version, CHANGELOG.md, commit and tag

Before 1.0, feat and breaking changes raise the minor number, everything else the patch.

To uninstall, quit the icon, run `python3 install.py --no-tray` and
`python3 install.py --clear-index`, then remove ~/.local/bin/codepick,
~/.local/lib/codepick and io.codepick.Launcher.desktop in the applications folder.
