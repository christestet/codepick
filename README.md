<div align="center">

<img src="codepick.svg" width="88" alt="">

# Codepick

**Open any project from the keyboard, and know where you left off.**

[Deutsch](README.de.md) · [Guide](docs/guide.md) · [Roadmap](ROADMAP.md) · [Architecture](ARCHITECTURE.md) · [Changelog](CHANGELOG.md)

![License: MIT](https://img.shields.io/badge/license-MIT-5b5bd6)
![Platform: Linux](https://img.shields.io/badge/platform-Linux-5b5bd6)
![Languages: English, German](https://img.shields.io/badge/languages-en%20%7C%20de-5b5bd6)

<img src="docs/images/demo.gif" alt="Searching a project, reading its briefing and browsing past agent sessions" width="820">

</div>

## Why Codepick exists

Coding agents write code faster than anyone can take it in. After a few days, and with
several projects open at once, the questions are always the same: What was I doing here?
What did the agent change, and why? Is it still waiting for my answer?

The gap between what is in the code and what people understand of it is called
[cognitive debt](https://margaretstorey.com/blog/2026/02/09/cognitive-debt/). Clean diffs
and green tests [hide it well](https://addyosmani.com/blog/comprehension-debt/). What gets
lost first is the reason behind a change.

The answers usually exist already, scattered over Git, editor history and the transcripts
of your agents. Codepick puts them together at the moment you need them: when you
go back into a project.

| The problem | What Codepick does |
|---|---|
| Projects are spread over editors, folders and terminals | one list, one shortcut, any editor or agent |
| You come back and have lost the thread | a briefing: goal, state, reasons, open points, next step |
| An agent has been waiting for an hour | the list shows it, and a notification tells you |
| Agent commits pile up unread | they count as new until you say “Understood” |
| “What did I ask for last week?” | past sessions of Claude Code, Codex and OpenCode, ready to continue |

There is nothing to maintain. Codepick derives the state of a project itself; notes are
optional. It does not measure whether you understood something. It only makes it easier.

## What it looks like

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/palette-dark.png">
  <img src="docs/images/palette-light.png" alt="The project list with state, agent activity and shortcuts" width="640">
</picture>

**The briefing** says what happened, why, and what comes next, and asks a few questions
to check your own understanding.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/briefing-dark.png">
  <img src="docs/images/briefing-light.png" alt="Briefing with next step, goal, state, changes, reasons and open points" width="600">
</picture>

**Past agent sessions** with your requests, the result, commits and edited files.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/sessions-dark.png">
  <img src="docs/images/sessions-light.png" alt="Past agent sessions of a project" width="760">
</picture>

**You decide what takes part.** Only Zed and no agent, or only Claude and Vim: agents,
editors, terminal, search folders, shortcuts and notifications are all in the settings.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-tools-dark.png">
  <img src="docs/images/settings-tools-light.png" alt="Settings for agents and editors" width="560">
</picture>

## What it works with

- **Agents**: Claude Code, Codex, OpenCode
- **Editors**: VS Code and its family, Cursor, Windsurf, Zed, JetBrains IDEs, Sublime Text,
  Kate, Emacs, Vim, Neovim, Helix, micro, nano, or any program of your choice
- **Terminals**: Ghostty, kitty, Alacritty, WezTerm, foot, Ptyxis, GNOME Terminal,
  Konsole, XTerm
- **Desktops**: Linux with GTK 3, on Wayland and X11. Developed and tested on GNOME.
  macOS, Windows and more Linux toolkits are [the next big step](ROADMAP.md).

## Installation

For Linux on x86_64 with glibc 2.36 or newer, such as Debian 12, Ubuntu 24.04, current Fedora
or Arch.

**Any distribution**, into your home folder and without root:

    curl -fsSL https://github.com/christestet/codepick/releases/latest/download/install.sh | sh

Run the same line again to update. The script checks the download against its checksum,
tells you if a library is missing and sets up the panel icon (`sh -s -- --no-tray` leaves it
out). You can [read it first](install.sh).

**As a package** from the [latest release](https://github.com/christestet/codepick/releases/latest):

| System | Install |
|---|---|
| Debian, Ubuntu | `sudo apt install ./codepick_*_amd64.deb` |
| Fedora | `sudo dnf install ./codepick-*.x86_64.rpm` |
| Arch, CachyOS | `sudo pacman -U codepick-*-x86_64.pkg.tar.zst` |

With a package, switch the panel icon on under Settings → Notifications. It opens Codepick and
sends the notifications. GNOME shows it with the extension “AppIndicator and
KStatusNotifierItem Support”.

Then open **Codepick**, press **Ctrl+comma** and set a system-wide shortcut under
“Shortcuts”. Outside GNOME, bind a key to `codepick` in your desktop.

To build it yourself, see [CONTRIBUTING.md](CONTRIBUTING.md#build-and-test).

## First steps

| Key | Action |
|---|---|
| Type, then Enter | find and open a project |
| Ctrl+B | briefing |
| Ctrl+S | past agent sessions |
| Alt+Enter, Alt+Shift+Enter | start your agent, continue its last session |
| Ctrl+K | everything else |
| Ctrl+comma | settings |

All shortcuts can be changed. The [guide](docs/guide.md) covers the rest.

## Privacy

- Codepick has no account, no telemetry and no server. Notes, paths and settings stay in a
  local SQLite file, unencrypted.
- Git and the transcripts of your agents are only read, never changed.
- Text leaves your computer only when you press “Summarize” or switch on automatic
  briefings. Then your own Claude Code or Codex receives commit texts, file names and
  session excerpts. Known key formats are masked, which is no guarantee.
  [What exactly is sent, and how to see it beforehand](docs/guide.md#what-the-ai-receives).

## Roadmap

The next big step is **cross-platform**: macOS and Windows, and on Linux more than GTK. The
core already knows nothing about GTK and speaks JSON, which is the foundation for that.
See [ROADMAP.md](ROADMAP.md).

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) explains building, testing and translating. Please
report security problems as described in [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). The helper in `backend/` comes from omarchy-vscode-projects, the
predecessor of Codepick, which is no longer online.
Product names belong to their owners; Codepick is not affiliated with them.
