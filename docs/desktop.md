# The desktop app

Codepick in Rust with [GPUI](https://gpui.rs), for macOS, Linux and Windows.

```
crates/core      what a project, its state and an error are; search. No files, no processes, no window.
crates/system    the adapters: Git, the VS Code history, starting editors, asking agents, notes
crates/desktop   the window, the keys, the log
crates/cli       `codepick` for agents and panels, see cli.md
```

Each crate may only use the ones above it, and `cli` and `desktop` not each other. `core/src/ports.rs` holds the interfaces between them, `services()` in `system/src/lib.rs` is the only place that plugs the real adapters in. The tests plug in others.

The shortcut and the icon in `system` are behind its feature `desktop`, so that a program without a window does not link them.

Inside `system`, everything about one coding agent is one file in `agents/`, see [below](#coding-agents).

Inside `desktop`:

| File | Job |
| --- | --- |
| `store.rs` | the projects and everything that happens to them, all slow work in the background |
| `settings.rs` | what the user chose, and the shortcut that goes with it |
| `presence.rs` | when the window is there, and what calls it |
| `watch.rs` | looks at the projects now and then and shows notifications |
| `palette.rs`, `palette/` | the window: search field, list, menu, and the pages that take the place of the list |
| `actions.rs` | all keys. The key caps in the window are read from here |
| `wording.rs`, `wording/` | every text on screen, a file for each language |
| `theme.rs`, `ui/` | colours, sizes and small building blocks |
| `trace.rs`, `logging.rs`, `doctor.rs` | finding errors, see below |

## Setup

Rust 1.101 or newer (`rustup update stable`).

**Windows** needs the C++ build tools of Visual Studio with a Windows SDK. SQLite is built along, as Windows has none. OpenSSL is too, for the encrypted decisions, and needs Perl (`winget install StrawberryPerl.StrawberryPerl`). The Perl of Git Bash is not enough.

**macOS** needs the full Xcode, because GPUI compiles its Metal shaders during the build:

```sh
sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
sudo xcodebuild -license accept
xcodebuild -downloadComponent MetalToolchain     # newer Xcode versions ship it separately
xcrun --sdk macosx metal --version               # must print a version
```

If the download fails, run `xcodebuild -runFirstLaunch` first. Without the toolchain, `--features runtime-shaders` compiles the shaders at every start. ([GPUI's own instructions](https://gpui.rs/docs/platforms/macos/#system-dependencies))

**Debian and Ubuntu**

```sh
sudo apt install clang cmake pkg-config libsqlite3-dev libfontconfig-dev libfreetype-dev \
  libwayland-dev libx11-xcb-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev
```

Then, on both:

```sh
cargo run -p codepick-desktop
make check-desktop        # format, lints, all tests, and pictures of the window
make app                  # macOS: target/Codepick.app, needed for notifications
make dmg                  # macOS: the same as a disk image, in target/packages
make packages             # deb, rpm and Arch, in target/packages; needs only Docker
```

## From an error to its cause

1. **The window names it.** Every failure ends in a number: `VS Code is missing · #7`.
2. **The log has the story.** All lines of that action carry `"op":7`, also those from background threads: what started it, which command ran, why it failed, how long it took.

   ```sh
   jq -c 'select(any(.spans[]?; .op == 7))' ~/Library/Logs/Codepick/*.jsonl
   ```

   On Linux the folder is `~/.local/state/codepick`, on Windows `%LOCALAPPDATA%\Codepick\logs`. Numbers start again with every start of the app, which logs `starting`. Files are kept for seven days and never leave the computer. They contain paths, but no search texts, commit messages or conversations.
   The lines with `"message":"key"` before it are the steps that led there, as names of actions.
3. **More detail.** `CODEPICK_LOG=codepick_system=debug` also logs every Git call, every transcript that was read and what was understood of it.
4. **Without a window.** `codepick-desktop --doctor` runs the real services once and prints what each one found. It exits with 1 if there was a problem, and is the thing to ask for in a bug report.
5. **Summaries.** `codepick-desktop --try-summary` has the agent summarize an invented project and says what went wrong. It uses a little of the agent's quota.
6. **Crashes** are logged with `"code":"panic"` and a backtrace.
7. **Keep it fixed.** Repeat the case in a test, see it fail, then fix it.

## Rules that keep this working

- An error is a variant of `core::Error` with a stable `code()`. No strings as errors, no `unwrap` outside tests; Clippy checks that.
- What fails is either returned or logged. "Not a repository" is `Ok(None)`, "could not look" is an `Err`.
- Whatever leaves the window is an `Operation` (`trace.rs`). It is started in `store.rs` or `settings.rs`, not in views.
- Views neither read files nor start processes nor block.
- Times and other surroundings come in as arguments, so that tests can choose them.

## Coding agents

They change often, and new ones appear. So nothing outside of `crates/system/src/agents/` names one, and each is one file with an `Adapter`: name, command, how to continue a session, where its data is, and a reader that turns it into a `Session`.

**A new agent**

1. Copy the adapter that is closest: `claude.rs` (a file for each session in a folder for each project), `codex.rs` (files by date) `opencode.rs` (a database) or `freehand.rs` (a folder for each session).
2. Add it to `ADAPTERS` in `agents.rs`.
3. Say in `summarize` how it answers one request from standard input without tools, project files, the user's settings or a trace in its sessions. If it cannot do all of that, `None`.
4. Write its `sample`: the given conversation in the agent's own format, taken from a real file with the contents replaced. The contract tests in `agents/tests.rs` then run for it by themselves.

**A changed format** shows itself. A reader counts for each part of a conversation what it understood. If a part is there and none of it was understood, the window says so, and log and `--doctor` name the part and the version of the agent: `unknown format of: answers (agent version 2.1.0)`. To fix it:

1. Look at the field names in the file the message names.
2. Add a test with the new form, see it fail.
3. Read the new form next to the old one. Old files stay around.

An agent waits for an answer if its last text ends with a question, or if it asked with a tool (`QUESTIONS` in each adapter) and there is no result yet.

## Decisions

Cmd+J or Ctrl+J shows what agents asked in the selected project: what is open, and what the user answered. The briefing shows the last three of its sessions.

A decision is what the user said right after an answer that ended with a question, or the answer to a question put with a tool. “Shall I commit?” “Yes” is none. The rules are in `core/src/decision.rs`. Nobody has to write anything down, and no AI is asked. So it is an approximation: a user who ignores the question and says something else has “answered” too.

Agents delete their transcripts after a while, so decisions are kept in `decisions.db` next to `projects.sqlite3`, when the page is opened and with each regular look for notifications. Known forms of keys are masked before.

- The file is encrypted as a whole with SQLCipher. Its random key is in the keychain of the system (service `io.codepick.Desktop`), and is read once for each run.
- Without the keychain nothing is kept, and never in plain text. The page then shows what the transcripts still have, and says so.
- If the key is lost, so are the decisions. No new key is made as long as the file is there; delete it to begin anew. That is also how to forget everything that was kept.
- Only the window has it (feature `desktop` of `codepick-system`). `codepick hook` runs inside of agents and must not wait for a keychain.
- macOS knows a program by its signature. Ours is made without a certificate, so macOS may ask again after an update whether Codepick may read the key.

Cmd+N or Ctrl+N begins a session in the selected project with the preferred agent from the settings, with Shift another one for once. That is its plain command without arguments. If the preferred agent cannot summarize, the first one that can does it; the settings say who.

Agents run in the first terminal found, see `terminals.rs`. The settings choose another. iTerm is only used if chosen there, as it asks for a confirmation each time.

## In the background

Closing the window (Esc, or opening a project) leaves Codepick running, so that it is back at once and a summary under way is not lost. “Quit Codepick” (Cmd+Q, Ctrl+Q) ends it.

What brings the window back:

- **Ctrl+Alt+O**, on macOS, Windows and X11, or the keys chosen in the settings. If the window is in front, the same keys close it.
- **Starting the program again.** The new process asks the one that runs for its window and ends (`system/src/instance.rs`). If it is another build, for example after an update, the old one ends and the new one takes over; a summary under way is lost then.
- On macOS, its icon in the Dock.
- **Its icon** in the menu bar, panel or notification area, see below.
- **A notification**, which leads to the session, briefing or note it is about.

**Wayland** does not let programs listen for keys everywhere. Bind a key to `codepick-desktop` in the settings of the desktop instead, for Hyprland `bind = CTRL ALT, O, exec, codepick-desktop`. The desktop's activation token is passed on, so that the window can take the focus.

The keys only work while Codepick runs. “Start at login” in the settings takes care of that: it writes a file that starts `codepick-desktop --background`, which opens no window (`system/src/autostart.rs`; `~/Library/LaunchAgents` on macOS, `~/.config/autostart` on Linux). On Windows it is an entry in the registry, which the Task Manager can turn off as well (`autostart_windows.rs`). The entry names the program where it is now, so turn it off and on again after moving it.

If Codepick cannot find out whether it runs already, it opens a window all the same and ends with it; the log says why (`instance_unclear`). `--doctor` shows the shortcut and whether one runs. PowerShell shows nothing of a program with a window unless it passes it on: `codepick-desktop --doctor | Out-String`.

## Icon and notifications

The icon has a menu: search, settings, quit, each with its keys. For search these are the ones from the settings, and only if they work. On Wayland the desktop has them: GNOME is asked which keys call `codepick-desktop` (`system/src/desktop_keys.rs`), each time the window opens; for other desktops none are shown. In a Linux panel a click opens the window at once. The settings turn it off. On Linux it is a StatusNotifierItem over D-Bus (`system/src/tray.rs`), which KDE and Waybar show; GNOME needs an extension for it. No GTK is involved. Without a session bus there is none, and the log says `tray_unavailable`.

Codepick looks at all projects one minute after its start and then every ten minutes, and tells four things:

| Notification | When | Again |
| --- | --- | --- |
| An agent is waiting | its question is older than ten minutes and younger than a day; one minute if it asks for permission and [its hook](cli.md#agents-that-ask-for-permission) says so | for the next question |
| A summary is ready | it is younger than a day and was not on screen yet | for the next summary |
| Much has changed | five agent commits or 300 lines not confirmed, and ten minutes without activity | after a day, if there are new commits |
| A note may be outdated | it is older than a week, and since then there were five commits, or a session more than a week later | after two weeks |

At most one for a project and three at a time; the others follow at the next look. The first look at a project only takes stock, so a new Codepick does not report old things. The rules are in `core/src/notices.rs`. What was told is in the table `notices` of the GTK app, so of the two only one tells it. If that cannot be stored, nothing is told.

**macOS** shows notifications only for apps, so `cargo run` has none: use `make app`. The app is signed for this Mac only. macOS asks for permission at the first notification and may not show that one, which is why Codepick begins with a greeting. `--doctor` says whether notifications are possible.

On Wayland, a window that opens from a notification or the menu of the icon may come without the focus: only a click on the icon itself passes on an activation token.

`CODEPICK_NOTICE_SECONDS=5` looks every five seconds, for trying it out.

**A new kind**: a `Kind` and an `About` with its rule in `core/src/notices.rs`, a setting, its text in `wording/`, and where it leads in `watch.rs`.

## Settings

Cmd+, or Ctrl+, opens them. A choice counts at once and without a restart, but only if it could be saved.

They are in the table `settings` of the GTK app (`projects.sqlite3`), so agent, terminal and the agents left out are the same in both. The shortcut (`shortcut_everywhere`), the language (`language`) and the icon (`menu_icon`) are Codepick's own. Whether it starts at login is not stored: the file for it is the answer.

macOS knows such shortcuts by the place of a key, not by its letter. `Ctrl+Alt+Z@KeyY` is Z on a German keyboard, which is where Y is on a US one; the window shows only the part before the `@`.

For trying something out, variables win over what is stored until something else is chosen in the window:

| Variable | Setting |
| --- | --- |
| `CODEPICK_SHORTCUT` | keys such as `Cmd+Shift+P`, or `none` |
| `CODEPICK_SUMMARIZER` | id of the preferred agent |
| `CODEPICK_TERMINAL` | id of the terminal |
| `CODEPICK_LANGUAGE` | code of the language, such as `de` |
| `CODEPICK_WITHOUT` | ids of agents to leave out, separated by commas |

**A new setting**: a field and a `Change` in `core/src/settings.rs`, a row in `palette/settings.rs`. Adapters read it from `Choices` each time they need it.

## Languages

English and German. The window follows the system: the first of its languages that there is, else English. The settings choose another, which counts at once, also for the menu of the icon. Agents write new summaries in the same language; the ones there are stay as they are. For trying it out: `CODEPICK_LANGUAGE=de`.

Log, `--doctor` and the reasons that come from other programs stay in English, so that bug reports can be read by everyone.

**A new text**: into `wording/english.rs`. The compiler then names every language it is missing in. One with something to fill in is a function, because other languages may need another order or plural.

**A new language**: copy `wording/german.rs`, translate, add it to `LANGUAGES` in `wording.rs` and to `CFBundleLocalizations` in `packaging/macos.sh`. Then look at the pictures: long words need room.

The GTK app keeps its own catalogs in `po/`. Use its words, so that both say the same.

## Finding projects

Besides what VS Code remembers, the list has a section “Found”: Git projects nobody had to open first. They come from two places, both in the settings:

- **Where agents worked**, on by default. A worktree leads to the project it belongs to. Temporary and hidden folders do not count.
- **Folders the user chose**, up to three levels deep. Nothing else on the disk is searched. Links are not followed, and `node_modules`, `target` and the like are skipped.

**By hand**, Cmd+D or Ctrl+D adds any folder, also one without Git. It stays in the list until it is hidden, and adding a hidden one brings it back. This is a row in the table `projects`, as in the GTK app.

The search (`system/src/discovery.rs`) runs in the background at the start and whenever the window is called. Its result is kept, so the list is complete at once the next time. “Hide from the list” takes a project out, the settings bring it back.

Rules and tables (`found`, `hidden`, the settings `roots` and `from_sessions`) are those of the GTK app, so both show the same.

## Notes

Cmd+M or Ctrl+M opens the note on the selected project: one line for what Git and sessions do not show, and a status. Both stand in the list, and the search finds them. A note is never sent to an agent.

They are in the table `projects` of the GTK app, so both show the same. What the GTK app keeps in the same row, such as the editor, stays as it is. The rules are in `core/src/memo.rs`; in the code a note of the user is a `Memo`, because `Note` is everything Codepick remembers about a project.

A project that ever had a note stays in the list until it is hidden, even if no editor remembers it any more, and counts as one the user works on, not as merely found. If the note cannot be read, the page does not open: saving would overwrite it.

## What Enter opens

The first of these that is there (`Opener::choose` in `core/src/editor.rs`):

1. what was chosen for the project, with Cmd+E or Ctrl+E,
2. what was chosen for all projects, in the settings,
3. the editor the project was last seen in,
4. the first installed editor. Without any, Enter asks once and keeps the answer for all projects. Vim and nano that came with macOS do not count here, only if chosen.

An agent can be chosen as well; Enter then begins a session. A choice that is no longer installed is not replaced in silence: opening says what is missing. Both choices are those of the GTK app (`ide` in the tables `projects` and `settings`). "Own program …" takes the name or the full path of any program, on macOS also of an app, without arguments; it is looked up before it is saved (`Launcher::find`). Only the GTK app can leave out editors (`ides_off`).

**A new editor** is one entry in `EDITORS`. On macOS its command inside the app is used if there is one, for a new window, otherwise macOS opens the project with the app. Terminal editors run in the terminal from the settings.

## The briefing

`core/src/briefing.rs` has the rules: what is told to an agent (`material`), the request, how its answer is read, and when a summary is outdated (`mark`).

- **Nothing leaves the computer until the user presses “Summarize” or turns on “Summarize by itself”.** `Summarizer` is the only port that sends anything, and `ProjectStore::summarize` its only caller in the window.
- **By itself** is off until turned on in the settings, which say what is sent to whom. Then each time the window opens, up to two projects are summarized: active within a week, no current summary, and not tried in the last 30 minutes, also not by the GTK app. Never by a timer or at login, and never projects that were merely found. The rule is `to_renew`, the setting `auto_brief`.
- Sent are: name of the project, branch, names of uncommitted files, commit texts, and excerpts of the last three sessions (requests, edited files, last answer). No contents of files are read for it, but a session may quote some. Known forms of keys are masked, which is no guarantee.
- The agent runs in an empty temporary folder, Claude Code without tools, Codex in its read-only sandbox. After three minutes it is stopped.
- The first installed agent that can do this is asked, or the one chosen in the settings.
- “Understood” remembers the commit shown, not one that was added meanwhile. If that commit is gone after a rebase, the last 14 days count again.
- The log has the agent, the sizes and the time, never the texts.

Summaries and understood commits are kept where the GTK app keeps them and in the same form (`system/src/notes.rs`), so both apps can be used side by side: `~/.local/share/codepick`, on macOS `~/Library/Application Support/codepick`, on Windows `%LOCALAPPDATA%\codepick`.

A summary goes on if the user leaves its page or closes the window, but not after quitting.

## Adding something

1. Facts and rules go to `core`, with a test there.
2. If it needs the system: a method on a port, the adapter in `system` with a test against real files.
3. An `Operation` in `store.rs`.
4. An action with its key in `actions.rs`, its text in `wording/`, then the view.
   A new page is a file in `palette/` built from the parts in `page.rs`, and a variant of `PageView`.
5. A test in `palette/tests.rs` that presses the keys.

## Tests

| Where | What it proves |
| --- | --- |
| `core` | rules, without any surroundings |
| `system` | adapters with real repositories and files in temporary folders |
| `desktop/src/palette/tests.rs` | the window with real keys and fake services |
| `desktop/tests/doctor.rs` | the real program from end to end, with its log |
| `palette/tests/pictures.rs` | how it looks: `cargo test -p codepick-desktop pictures -- --ignored` draws to `target/pictures`. Look at them after every change of the layout |

## Packages

The packages are named `codepick-desktop` and have the desktop entry "Codepick Preview". They also bring [`codepick`](cli.md), so they replace the packages of the GTK app, which had a program of that name. Everything is in `packaging/desktop/`, apart from `packaging/macos.sh`, and is built for the processor of the computer that builds it.

- **Linux**: `build.sh` builds in Debian 12, so that the program also runs on newer systems, and `package.sh` packs. `try.sh fedora:latest` installs the package in a fresh system, without what it only recommends, and opens the window there. Wayland and Vulkan are loaded while running, so `ldd` does not name them: `nfpm.yaml` has to.
- **macOS**: `dmg.sh` puts `Codepick.app` into a disk image. The app is signed without a certificate, so other Macs refuse a download from the browser until the user allows it in the system settings under Privacy & Security. Passing it on properly needs an Apple developer account: a "Developer ID Application" certificate, signing with `--options runtime --timestamp`, and `notarytool`.
- **Windows**: `packaging/windows.sh` packs both programs into a zip file.
- **Without a package manager**: `packaging/install.sh` puts Codepick into the home folder on Linux and macOS, updates and removes it. It takes the `.tar.gz` files that the scripts above make along. `packaging/try-install.sh` tries all of that in an empty home folder. What `curl` loads gets no mark from macOS, so the app opens without a question.
- **Licenses**: `notices.py` collects those of all libraries that are linked in. A library without one stops the build.
- **Parts**: `sbom.py` lists them for each system as a CycloneDX file (`codepick-*.cdx.json`), with versions, licenses and checksums, also SQLite, SQLCipher and OpenSSL, which come along as C sources. Both scripts ask `linked.py` what is linked in.

**On GitHub**, `packages.yml` builds and tries all of them for each pull request. They hang on the run as artifacts for two weeks.

**A release**

1. Set the version in `Cargo.toml` and build once, so that `Cargo.lock` has it too. `make pictures` draws the pictures of the documentation with it. Turn “Unreleased” in `CHANGELOG.md` into `## X.Y.Z (date)`.
2. When that is on `main` and green, `git tag -a vX.Y.Z -m "Codepick X.Y.Z"` and `git push origin vX.Y.Z`.
3. `release.yml` builds everything and publishes it with `install.sh`, `SHA256SUMS`, an SBOM for each system and that part of the changelog. It stops if tag, version and changelog do not agree.

Started by hand, `release.yml` builds without publishing.

## What costs time and memory

- **Git** is the expensive part, with a few processes for each project. `ProjectStore::reload` looks at everything again and is meant for the moment the window is called. After a change of Codepick itself, such as a pin or a note, `relist` is enough: it only looks at projects it does not know yet.
- **Transcripts** can be longer than all else in memory, so `records::read` holds one line at a time.
- `--measure-start` prints how long the window and the list take.

## Still missing compared to the GTK app

Leaving out editors.

## Windows

- **Terminals** get PowerShell instead of a POSIX shell, with the agent as its first command (`powershell` in `system/src/terminals.rs`). Windows Terminal takes a semicolon for the start of another tab, so each is escaped.
- **Paths** come from `dunce::canonicalize`. The one of the standard library puts `\\?\` in front, which Git, editors and people do not understand. VS Code writes drives in lower case; `local_path` in `backend/` makes them equal.
- **Programs** are `.exe` or `.cmd` files. Many agents are scripts, so stopping one takes everything it has started with it (`stop` in `system/src/process.rs`).
- **Icon and name** of the program are in `crates/desktop/windows`. After a change of `codepick.svg`, make `codepick.ico` anew.

An installer and projects inside WSL are missing.
