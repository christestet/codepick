# Roadmap

Direction, not a promise: no dates, and the order may change.

## Now: Linux with GTK 3

Works today on Wayland and X11, developed and tested on GNOME. See the
[changelog](CHANGELOG.md) for what is there.

## Next: cross-platform

Codepick should run where people work, and look at home there: on macOS, on Windows and on
Linux desktops that do not use GTK.

### 1. One core for every front end

The core already decides, and the front end only shows. What is still missing:

- [ ] Move storage (settings, notes, “Understood”, notifications) from the GTK front end into the core
- [ ] Describe the JSON interface and give it a version, so that front ends can rely on it
- [ ] Move `resume.py` into the core, so that Python is no longer needed at run time
- [ ] Run the core tests on Linux, macOS and Windows automatically

### 2. macOS

- [ ] Native window, menu bar icon and global shortcut
- [ ] Terminals such as Terminal.app, iTerm2 and Ghostty
- [ ] Notifications and a signed package

### 3. Windows

- [ ] Native window, notification area icon and global shortcut
- [ ] Windows Terminal and PowerShell; starting agents uses a POSIX shell today
- [ ] Projects and agents inside WSL
- [ ] Installer

Blood, the language of the core, is experimental on Windows. If that does not hold up, the
core needs another way there.

### 4. More of Linux

- [ ] Quickshell for Hyprland and similar compositors
- [ ] Qt for KDE Plasma
- [ ] GTK 4 with libadwaita
- [ ] A terminal interface, also useful over SSH
- [ ] Packages such as AUR, Flatpak or AppImage

Whether each platform gets its own front end or several share one toolkit is still open.
It will be decided with small prototypes: start time, keyboard handling and how native it
feels count most.

## Later, maybe

- More coding agents and editors
- More languages
- Move notes and settings between computers

Ideas and objections are welcome as issues.
