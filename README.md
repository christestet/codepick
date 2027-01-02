<div align="center">

<img src="codepick.svg" width="88" alt="">

# Codepick

**Open any project from the keyboard, and know where you left off.**

[Deutsch](README.de.md) · [Documentation](https://christestet.github.io/codepick/) · [Roadmap](ROADMAP.md) · [Architecture](ARCHITECTURE.md) · [Changelog](CHANGELOG.md)

![License: MIT](https://img.shields.io/badge/license-MIT-5b5bd6)
![Platform: Linux, macOS, Windows](https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20%7C%20Windows-5b5bd6)
![Languages: English, German](https://img.shields.io/badge/languages-en%20%7C%20de-5b5bd6)

<img src="docs/images/demo.gif" alt="Searching a project, reading its briefing, past agent sessions and decisions" width="640">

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
| “What did I ask for last week?” | past sessions of Claude Code, Codex, OpenCode and Freehand, ready to continue |
| “Why did I want it that way?” | what agents asked you and what you answered, kept when they delete their sessions |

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
editor, terminal, search folders, shortcut and notifications are all in the settings.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-dark.png">
  <img src="docs/images/settings-light.png" alt="Settings with the shortcut, language and notifications" width="560">
</picture>

## What it works with

- **Agents**: Claude Code, Codex, OpenCode, Freehand
- **Editors**: VS Code and its family, Cursor, Windsurf, Zed, JetBrains IDEs, Sublime Text,
  Kate, Emacs, Vim, Neovim, Helix, micro, nano, or any program of your choice
- **Terminals**: Ghostty, kitty, Alacritty, WezTerm, foot, Ptyxis, GNOME Terminal,
  Konsole, XTerm, Windows Terminal
- **Desktops**: Linux on Wayland and X11, macOS and Windows 11. Developed and tested on GNOME.

## Installation

<!-- The documentation shows this part too, so its links are whole addresses. -->
<!-- ANCHOR: install -->
On Linux and on Macs with Apple silicon, without root:

    curl -fsSL https://github.com/christestet/codepick/releases/latest/download/install.sh | sh

The same line updates it. To remove it, which keeps notes, settings and decisions:

    curl -fsSL https://github.com/christestet/codepick/releases/latest/download/install.sh | sh -s -- --uninstall

Or download it from the [releases](https://github.com/christestet/codepick/releases/latest):

| System | File | Install |
|---|---|---|
| Debian, Ubuntu | `.deb` | `sudo apt install ./codepick-desktop_*.deb` |
| Fedora | `.rpm` | `sudo dnf install ./codepick-desktop-*.rpm` |
| Arch, CachyOS | `.pkg.tar.zst` | `sudo pacman -U codepick-desktop-*.pkg.tar.zst` |
| macOS | `.dmg` | drag Codepick into Applications, then allow it under Privacy & Security |
| Windows 11 | `.zip` | unpack it and start `codepick-desktop.exe`; there is no installer yet |

Each release brings a list of its parts for each system (`.cdx.json`, an SBOM in CycloneDX format).

The app is not signed with a paid certificate. That is why macOS and Windows warn about a file
from the browser. Windows may also need the
[Visual C++ runtime](https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist).

To build it yourself, with Rust: `cargo install --path crates/desktop`, `make app` for a
`Codepick.app`, or `make packages` for the Linux packages. What each system needs for that is in
[The desktop app](https://christestet.github.io/codepick/desktop.html#setup).

Then start **Codepick**, press **Ctrl+comma** and set a system-wide shortcut under
“General”. On Wayland, bind a key to `codepick-desktop` in your desktop instead.
<!-- ANCHOR_END: install -->

To work on the code, see [CONTRIBUTING.md](CONTRIBUTING.md#build-and-test).

## First steps

| Key | Action |
|---|---|
| Type, then Enter | find and open a project |
| Ctrl+B | briefing |
| Ctrl+S | past agent sessions |
| Ctrl+J | what you decided when agents asked |
| Ctrl+N | new session with your agent |
| Ctrl+K | everything else |
| Ctrl+comma | settings |

On macOS, press Cmd instead of Ctrl. The [guide](https://christestet.github.io/codepick/guide.html) covers the rest.

## Privacy

- Codepick has no account, no telemetry and no server. Notes, paths and settings stay in a
  local SQLite file, unencrypted.
- What agents asked and you answered is kept in a file of its own, encrypted with SQLCipher.
  The key is in the keychain of your system; without one, nothing is kept. This protects
  backups and copies, not against programs that run as you. The transcripts of the agents
  themselves stay as readable as the agents leave them. The settings turn it off.
- Git and the transcripts of your agents are only read, never changed.
- Text leaves your computer only when you press “Summarize” or switch on automatic
  briefings. Then your own Claude Code or Codex receives commit texts, file names and
  session excerpts. Known key formats are masked, which is no guarantee.
  [What exactly is sent](https://christestet.github.io/codepick/guide.html#what-the-ai-receives).

## Roadmap

The next big step is **an installer for Windows**.
See [ROADMAP.md](ROADMAP.md).

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) explains building, testing and translating. Please
report security problems as described in [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). The helper in `backend/` comes from omarchy-vscode-projects, the
predecessor of Codepick, which is no longer online.
Product names belong to their owners; Codepick is not affiliated with them.
