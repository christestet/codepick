# Contributing

Issues and ideas are welcome. For larger changes, please open an issue first.

## Build and test

The easy way needs only Docker. It builds, tests and packs everything into `dist/`, exactly
as GitHub does:

    packaging/build.sh
    packaging/try.sh debian:12          # installs the result in a fresh system

To work on the code, install the tools. On Arch or CachyOS:

    sudo pacman -S --needed base-devel git clang lld gtk3 json-glib sqlite python python-gobject \
      librsvg libdbusmenu-glib xdg-utils gettext rust \
      xorg-server-xvfb xorg-xauth xdotool desktop-file-utils

plus [Blood 0.0.26](https://github.com/anomalyco/blood/releases) in PATH and Rust 1.98 or
later. For other systems, `packaging/Dockerfile` lists the Debian packages.

    make                         # builds into build/, run build/codepick from there
    make check                   # all tests
    python3 install.py --tray    # installs your build into your home folder

Tests use temporary home folders and invisible displays. Your own projects and settings are
not touched. GitHub runs the same checks for every pull request.

The prototype for macOS and Linux in `crates/` has its own setup and tests, see
[docs/desktop.md](docs/desktop.md).

## Commits and versions

Commits follow [Conventional Commits](https://www.conventionalcommits.org), versions follow
[SemVer](https://semver.org). The version lives only in `package.blood`.

    git config core.hooksPath .githooks    # checks commit messages, once per clone
    python3 release.py --dry-run           # shows the next version and changelog
    python3 release.py                     # version, CHANGELOG.md, commit and tag

Before 1.0, `feat` and breaking changes raise the minor number, everything else the patch.

Pushing the tag is the release: `git push --follow-tags`. GitHub builds, tests, installs
the packages in fresh systems and only then publishes them.

## Texts and translations

Texts in the program are English and wrapped in `_()`. After changing one, run
`make po-update` and complete `po/de.po`; `make check-po` finds what is missing. New
languages: see [ARCHITECTURE.md](ARCHITECTURE.md#languages).

## Pictures

    docs/demo/record.sh light docs/images
    docs/demo/record.sh dark docs/images

take the README pictures again, in a private GNOME session with invented projects. Never
use pictures of your real projects.
