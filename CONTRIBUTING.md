# Contributing

Issues and ideas are welcome. For larger changes, please open an issue first.

## Build and test

Everything is Rust. To work on the code, install the tools. On Arch or CachyOS:

    sudo pacman -S --needed base-devel git clang cmake pkg-config rust \
      sqlite freetype2 libxkbcommon libxkbcommon-x11 libxcb wayland vulkan-icd-loader

For Debian and Ubuntu, `packaging/desktop/Dockerfile` lists the packages. Then:

    cargo run -p codepick-desktop        # the window
    make check                           # format, lints, all tests

`make check-backend` tests the editor history in `backend/` on its own. Tests use
temporary home folders and invisible displays. Your own projects and settings are not
touched. GitHub runs the same checks for every pull request, also on macOS and Windows.

Linux packages (deb, rpm, Arch) and the macOS app build with Docker:

    make packages                        # deb, rpm and Arch, in target/packages
    make app                             # macOS: target/Codepick.app

## Documentation

<https://christestet.github.io/codepick/> is built from `docs/` with
[mdBook](https://rust-lang.github.io/mdBook/) and published with every change on `main`. To see it
while you write:

    mdbook serve site --open

`make check-docs` compares the keys and the quoted texts of the window in the guide and the READMEs with the code.
GitHub does the same, also when only the code changes. So put “…” around texts of the window
only. After a change of the layout, `make pictures` draws the pictures
and the film anew (macOS, with ffmpeg).

## Commits and versions

Commits follow [Conventional Commits](https://www.conventionalcommits.org), versions follow
[SemVer](https://semver.org). The version lives only in `Cargo.toml`.

    git config core.hooksPath .githooks    # checks commit messages, once per clone

Before 1.0, `feat` and breaking changes raise the minor number, everything else the patch.

## Texts and translations

Texts in the program are English, one file per language in
`crates/desktop/src/wording/`. After changing a text, complete the same one in
`wording/german.rs`; the compiler finds what is missing. New languages: copy
`english.rs`, translate it, and add it to `LANGUAGES` in `wording.rs`. See
[ARCHITECTURE.md](ARCHITECTURE.md#settings-and-wording).
