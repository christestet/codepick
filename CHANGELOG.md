# Changelog

## 0.10.0 (2027-01-02)

### Added

- **Decisions.** Cmd+J or Ctrl+J shows what agents asked in a project and what you answered,
  and what is still open. They are kept when agents delete their sessions, in a file encrypted
  with SQLCipher whose key is in the keychain of your system. The settings turn it off.
- **Installing with one line** on Linux and macOS, and packages for Debian, Fedora, Arch (also
  for ARM), macOS and Windows with each release.
- An **SBOM** (CycloneDX) for each system with each release.
- Sessions of **Freehand** are shown and can be continued. Which files it changed is not known,
  as it only uses its shell.
- **Codepick runs on Windows.** Agents start in Windows Terminal or the Windows console, with
  the PowerShell that every Windows has. The shortcut, the icon, notifications and starting at
  login work as elsewhere. There is a zip file, but no installer yet.

### Fixed

- On macOS, an open window did not notice at once that an agent asks for permission.

## 0.9.0 (2026-12-30)

### Added

- **`codepick`, a command for programs** ([docs/cli.md](docs/cli.md)). Through the hooks of Claude
  Code, Codex and OpenCode, the window shows when an agent asks for permission, and the
  notification comes after one minute. `codepick status` shows where the projects stand,
  with `--json` for panels and scripts.
- On GNOME with Wayland, the menu of the icon and the settings name the keys that you bound to
  Codepick there.

### Changed

- Notifications look at four projects at once.

### Fixed

- GNOME showed no icon after `make install` until the next login.

## 0.8.0 (2026-12-30)

### Changed

- **Codepick is now all Rust.** The GTK front end, the Blood core and the Python helpers
  are gone; the window built with GPUI (`crates/desktop`) is the one app, on Linux and
  macOS. Its packages are named `codepick-desktop`.
- **Where you left off** now comes from the editor history in Rust (`backend/`), not from
  `resume.py`: the file the cursor stood on, its line, or Git's newest change.
- The version lives in `Cargo.toml`; the window, the packages and the macOS app read it
  from there.

## 0.7.0 (2026-12-29)

### Added

- **install:** packages for Debian, Fedora and Arch, install script and uninstall
- **settings:** start the panel icon at login

## 0.6.0 (2026-12-29)

### Added

- find projects in chosen folders and agent sessions

## 0.5.0 (2026-12-29)

### Added

- settings for tools, shortcuts and notifications

## 0.4.0 (2026-12-29)

### Added

- **ui:** calmer layout and shortcuts that survive Mac-style remapping

## 0.3.0 (2026-12-29)

### Added

- **ui:** browse past agent sessions and follow the system language
- **core:** read full session history of Claude Code, Codex and OpenCode

## 0.2.1 (2026-12-29)

### Fixed

- **ui:** let a new start replace a stale window

## 0.2.0 (2026-12-29)

### Added

- **ui:** show automatic state, briefings and terminal agents
- **core:** derive project state from git and agent sessions

### Fixed

- **core:** capture git output and attribute sessions precisely
