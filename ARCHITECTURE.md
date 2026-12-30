# Architecture

    Front end (today GTK 3, src/*.c, src/*.h)
        │ starts processes, reads JSON
        ├── codepick-core         Blood  src/core/   state, briefing, agents, start plan
        ├── vsc-recent-projects   Rust   backend/    project list and pins
        └── resume.py             Python             editor history and cursor line

The core decides, the front end shows. `codepick-core` knows neither GTK nor a database of
its own. Calls: `tools`, `discover`, `context`, `overview`, `sessions`, `brief`, `material`,
`plan`. A new agent or terminal is one entry in `src/core/tools.blood`. To read the sessions
of another agent, add a reader in `src/core/sessions.blood`.

## Sessions

They are only read, never written: Claude Code and Codex as JSONL, OpenCode from its SQLite
file through the Blood package `bsqlite`. None of these formats is a promised interface, so
anything unreadable is skipped. Commits are matched by time, from the start of a session
until 15 minutes after its end. That is an approximation.

## Finding projects

`codepick-core discover` receives the search folders (setting `roots`) as lines and returns
Git projects, with `--sessions` also those from sessions of enabled agents. An agent's
worktree leads to the project it belongs to; places below /tmp and hidden folders do not
count there. The result is kept in `found`, so the next start shows it at once while a new
search runs in the background. `hidden` holds what the user removed from the list.

## Settings and notifications

Settings live in the table `settings`. What is stored is what was switched off (`agents_off`,
`ides_off`), so new tools join by themselves. The core learns about disabled agents through
`CODEPICK_WITHOUT`. Shortcuts are one table in `src/keys.h`; key presses, key caps, menus and
settings all read it. A change is stored as `key.<id>`, `-` means switched off.

`codepick --due` decides what is worth telling, claims it in `notices` and prints it as a
GVariant text `a(sssss)`: title, body, call, path, button. The panel icon runs this
regularly, sends the notification and opens `codepick --briefing|--sessions|--edit PATH`
on a click. That way it needs no database itself.

## Languages

Source texts are English, translations are GNU gettext catalogs in `po/`. The core returns
only facts and error codes, the wording happens in the front end. The prompt for the AI is
English and names the target language.

To add a language, for example French: put `fr` into `po/LINGUAS`, run
`msginit -l fr -i po/codepick.pot -o po/fr.po`, translate, run `make check-po`. After
changing texts, `make po-update` collects them into all catalogs. The entry “English” with
the context “language for AI briefings” becomes the English name of your language, such
as “French”.

## Why it works this way: cognitive debt

Cognitive debt is the growing gap between what is in the code and what people understand of
it. Agents widen it, because code appears faster than understanding.

| Finding | What follows |
|---|---|
| What gets lost first is the why ([Storey](https://margaretstorey.com/blog/2026/02/09/cognitive-debt/)) | reasons come from commit texts and sessions; if there is none, the briefing says so |
| Clean diffs and green tests feign understanding ([Osmani](https://addyosmani.com/blog/comprehension-debt/)) | unconfirmed agent commits are counted visibly, “Understood” is a deliberate act |
| AI helps when it supports understanding ([Ahmad](https://arxiv.org/html/2604.13277)) | questions to check yourself, not only a summary |

“Understood” is what you say about yourself. Codepick does not measure understanding.

## Platforms

Runs and is tested on Linux. What is missing for macOS, Windows and other Linux toolkits is
in [ROADMAP.md](ROADMAP.md). `crates/` holds a prototype for macOS and Linux in Rust and GPUI, described
in [docs/desktop.md](docs/desktop.md).
