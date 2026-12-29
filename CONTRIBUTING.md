# Contributing

Issues and ideas are welcome. For larger changes, please open an issue first.

## Build and test

The [README](README.md#installation) lists what the build needs. `make` builds everything
into `build/`; `build/codepick` runs from there without installing.

    make check

runs all tests in temporary home folders and on invisible displays. It also needs Xvfb,
xauth, xdotool and desktop-file-utils. Your own projects and settings are not touched.
There is no automatic check on GitHub yet, so please run it before a pull request.

## Commits and versions

Commits follow [Conventional Commits](https://www.conventionalcommits.org), versions follow
[SemVer](https://semver.org). The version lives only in `package.blood`.

    git config core.hooksPath .githooks    # checks commit messages, once per clone
    python3 release.py --dry-run           # shows the next version and changelog
    python3 release.py                     # version, CHANGELOG.md, commit and tag

Before 1.0, `feat` and breaking changes raise the minor number, everything else the patch.

## Texts and translations

Texts in the program are English and wrapped in `_()`. After changing one, run
`make po-update` and complete `po/de.po`; `make check-po` finds what is missing. New
languages: see [ARCHITECTURE.md](ARCHITECTURE.md#languages).

## Pictures

    docs/demo/record.sh light docs/images
    docs/demo/record.sh dark docs/images

take the README pictures again, in a private GNOME session with invented projects. Never
use pictures of your real projects.
