# Roadmap

Direction, not a promise: no dates, and the order may change.

## Now: Linux, macOS and Windows

Codepick runs on Linux (Wayland and X11), macOS and Windows, one core and one window for all,
built with GPUI. See the [changelog](CHANGELOG.md) for what is there.

## Next

- [x] Packages (deb, rpm, Arch), the macOS disk image and a Windows archive on every release
- [x] A release pipeline for all platforms in GitHub Actions
- [ ] Summaries for more agents; transcripts are one file each in `crates/system/src/agents/`
- [x] Builds for ARM Linux
- [ ] A package in the AUR

### Windows

- [x] Native window, notification area icon and global shortcut
- [x] Windows Terminal and PowerShell
- [ ] Projects and agents inside WSL
- [ ] Installer

### More of Linux

- [ ] Quickshell for Hyprland and similar compositors
- [ ] A terminal interface, also useful over SSH

Whether each platform gets its own front end or several share one toolkit is still open.
It will be decided with small prototypes: start time, keyboard handling and how native it
feels count most.

## Later, maybe

- More coding agents and editors
- More languages
- Move notes and settings between computers

Ideas and objections are welcome as issues.
