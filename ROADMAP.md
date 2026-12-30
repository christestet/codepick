# Roadmap

Direction, not a promise: no dates, and the order may change.

## Now: Linux and macOS

Codepick runs on Linux (Wayland and X11) and macOS, one core and one window for both,
built with GPUI. See the [changelog](CHANGELOG.md) for what is there.

## Next

- [ ] Publish packages (deb, rpm, Arch) and the macOS disk image on every release
- [ ] A release pipeline for both platforms in GitHub Actions
- [ ] Summaries for more agents; transcripts are one file each in `crates/system/src/agents/`
- [ ] Builds for ARM Linux, and a package in the AUR

### Windows

- [ ] Native window, notification area icon and global shortcut
- [ ] Windows Terminal and PowerShell; starting agents uses a POSIX shell today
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
