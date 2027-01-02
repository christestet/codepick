# Guide

[Deutsch](guide.de.md)

This guide names the keys of Linux and Windows. On macOS, press <kbd>⌘</kbd> instead of
<kbd>Ctrl</kbd>.

## The project list

Codepick finds out the state of every project by itself. Each row shows what needs attention:

- an agent waits for an answer or asks for permission,
- there are new agent commits you have not confirmed,
- there are uncommitted changes, or commits not pushed.

Below the list stands the next step of the selected project, or what happened there last.

Type to search names, paths, editors, notes and state. Several words narrow it down, and
abbreviations work: `cpo` finds `customer-portal`. <kbd>Enter</kbd> opens the project.

Projects come from the VS Code family, from the sessions of your agents, and from folders you
choose in the settings. Those nobody has opened yet stand last, under “Found”.
<kbd>Ctrl</kbd> <kbd>D</kbd> adds any folder by hand, and <kbd>Ctrl</kbd> <kbd>Shift</kbd>
<kbd>H</kbd> hides a project until the settings bring it back.

## The briefing

<kbd>Ctrl</kbd> <kbd>B</kbd> shows where the selected project stands: new commits, the last
sessions and what you decided in them. It also names the file you were in, if an editor of the
VS Code family remembers it, or else the newest change known to Git.

<img class="on-light" src="images/briefing-light.png" alt="A briefing with next step, goal, state, changes, reasons, open points and a question" width="720"><img class="on-dark" src="images/briefing-dark.png" alt="A briefing with next step, goal, state, changes, reasons, open points and a question" width="720">

**Summarize** (<kbd>Ctrl</kbd> <kbd>R</kbd>) lets Claude Code or Codex turn these facts into
what you see in the picture. Questions at the end let you check your own understanding. This
sends data to the agent, see [what the AI receives](#what-the-ai-receives).

**Understood** (<kbd>Ctrl</kbd> <kbd>U</kbd>) remembers the commit shown. From then on, only
newer work counts as new. Before the first time, the last 14 days count, up to 100 commits.

Codepick recognises agent commits by their author or a `Co-Authored-By` line. All others count
as written by a person.

### What the AI receives

Nothing, until you press “Summarize” or turn on “Summarize by itself” in the settings. Then
your own Claude Code or Codex receives:

- the name of the project and the branch,
- names of uncommitted files, and commit texts,
- excerpts of the last three sessions: your requests, edited files and the last answer.

Codepick does not read the contents of files for this, but a session may quote some. An excerpt
of a Codex session can reach Claude this way, and the other way round. Known forms of keys are
masked, which is no guarantee. Notes are never sent.

Claude Code runs without tools, Codex in its read-only sandbox, both in an empty folder.

“Summarize by itself” is off at first. When on, each time the window opens it renews at most two
projects that were active within a week, and tries each at most every 30 minutes. Projects that
were merely found are left out.

## Agent sessions

<kbd>Ctrl</kbd> <kbd>S</kbd> shows past sessions of Claude Code, Codex, OpenCode and Freehand
in this project: your requests, the result, the commits made meanwhile and the edited files.
<kbd>Enter</kbd> continues the selected one in your terminal.

<img class="on-light" src="images/sessions-light.png" alt="Past sessions of a project, one of them with requests, result and commits" width="720"><img class="on-dark" src="images/sessions-dark.png" alt="Past sessions of a project, one of them with requests, result and commits" width="720">

<kbd>Ctrl</kbd> <kbd>N</kbd> begins a new session with your preferred agent,
<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd> lets you pick another one.

Codepick only reads the sessions. It matches commits to them by time, and files that an agent
changes through shell commands are not listed.

## Decisions

<kbd>Ctrl</kbd> <kbd>J</kbd> shows what agents asked you in this project: what is still open,
and what you answered. You do not have to write anything down, and no AI is involved.

<img class="on-light" src="images/decisions-light.png" alt="An open question of an agent, and an earlier one with the answer" width="720"><img class="on-dark" src="images/decisions-dark.png" alt="An open question of an agent, and an earlier one with the answer" width="720">

A decision is what you said right after an agent ended with a question. A mere yes to
the question whether to commit does not count. This is an approximation: if you ignored the question and
wrote something else, that stands there as the answer.

Agents delete their sessions after a while. Codepick keeps the decisions,
[encrypted](#your-data). “Remember decisions” in the settings turns that off.

## Notes

<kbd>Ctrl</kbd> <kbd>M</kbd> opens a line for what Git and sessions do not show, and a status
such as “Blocked”. Both stand in the list, and the search finds them.

## What Enter opens

Codepick takes the first of these that there is:

1. what you chose for this project with <kbd>Ctrl</kbd> <kbd>E</kbd>,
2. what you chose for all projects in the settings,
3. the editor the project was last seen in,
4. the first editor installed.

An agent can be chosen too; <kbd>Enter</kbd> then begins a session. “Own program …” takes the
name or the full path of any program, without arguments.

## Keys

| Key | Action |
|---|---|
| <kbd>↑</kbd> <kbd>↓</kbd> | choose a project |
| <kbd>Enter</kbd> | open it |
| <kbd>Shift</kbd> <kbd>Enter</kbd> | open it in a new window |
| <kbd>Ctrl</kbd> <kbd>1</kbd> to <kbd>9</kbd> | open that result |
| <kbd>Ctrl</kbd> <kbd>B</kbd> | briefing |
| <kbd>Ctrl</kbd> <kbd>S</kbd> | agent sessions |
| <kbd>Ctrl</kbd> <kbd>J</kbd> | decisions |
| <kbd>Ctrl</kbd> <kbd>N</kbd> | new session with your preferred agent |
| <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>N</kbd> | new session with another agent |
| <kbd>Ctrl</kbd> <kbd>M</kbd> | note and status |
| <kbd>Ctrl</kbd> <kbd>E</kbd> | choose what Enter opens |
| <kbd>Ctrl</kbd> <kbd>P</kbd> | pin or unpin |
| <kbd>Ctrl</kbd> <kbd>O</kbd> | show in the file manager |
| <kbd>Ctrl</kbd> <kbd>C</kbd> | copy the path |
| <kbd>Ctrl</kbd> <kbd>D</kbd> | add a folder |
| <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>H</kbd> | hide from the list |
| <kbd>Ctrl</kbd> <kbd>K</kbd> | all actions |
| <kbd>Ctrl</kbd> <kbd>L</kbd> | back to the search |
| <kbd>Ctrl</kbd> <kbd>,</kbd> | settings |
| <kbd>Esc</kbd> | close the page or the window; Codepick stays in the background |
| <kbd>Ctrl</kbd> <kbd>Q</kbd> | quit Codepick |

In the briefing, <kbd>Ctrl</kbd> <kbd>R</kbd> summarizes and <kbd>Ctrl</kbd> <kbd>U</kbd> says
“Understood”. On macOS, <kbd>Cmd</kbd> <kbd>W</kbd> closes the window from any page.

### From any program

<kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>O</kbd> opens and closes the window from anywhere, also on
macOS, as long as Codepick runs. The settings change these keys; the ones inside the window are
fixed. “Start at login” makes sure that it runs.

Wayland does not let programs listen for keys everywhere. There, bind a key to
`codepick-desktop` in the settings of your desktop. For Hyprland:

```ini
bind = CTRL ALT, O, exec, codepick-desktop
```

## Settings

<kbd>Ctrl</kbd> <kbd>,</kbd> opens them. Changes apply at once.

<img class="on-light" src="images/settings-light.png" alt="The settings, with the shortcut, language, what Enter opens and notifications" width="720"><img class="on-dark" src="images/settings-dark.png" alt="The settings, with the shortcut, language, what Enter opens and notifications" width="720">

- **General**: the shortcut, starting at login, the icon, the language, and what
  <kbd>Enter</kbd> opens.
- **Notifications**: all of them, or each kind by itself.
- **Find projects**: whether those count in which agents worked, and which folders to search,
  three levels deep. Nothing else on your disk is searched.
- **Coding agents**: the preferred one, “Summarize by itself”, “Remember decisions”, and the
  terminal agents run in. If you turn off the sessions of an agent, they are not read, and it
  is not offered.
- **Hidden projects** can be shown again here.

## Notifications

Codepick looks at your projects every ten minutes while it runs, also without a window:

| Notification | When |
|---|---|
| An agent is waiting | its question is ten minutes old, or one minute if it asks for permission and [its hook](cli.md#agents-that-ask-for-permission) is set up |
| Agents changed much | five agent commits or 300 lines you have not confirmed, at most once a day |
| A summary is ready | you have not seen it yet |
| A note may be outdated | it is older than a week and much happened since, at most every two weeks |

A click leads to the session, briefing or note. You get at most one for each project and three
at a time. The first look at a project only takes stock.

On macOS, notifications need `Codepick.app`. On GNOME, the icon in the panel needs an extension
for such icons; notifications work without it.

## Your data

| System | Folder |
|---|---|
| Linux | `~/.local/share/codepick` |
| macOS | `~/Library/Application Support/codepick` |
| Windows | `%LOCALAPPDATA%\codepick` |

- `projects.sqlite3` holds settings, notes, summaries and paths. It is not encrypted.
- `decisions.db` holds what agents asked and you answered, encrypted with SQLCipher. The key is
  in the keychain of your system. Without a keychain, nothing is kept. To forget all decisions,
  quit Codepick and delete this file.

The encryption protects backups and copies, not against programs that run as you. Git and the
sessions of your agents are only read, never changed.

[Removing Codepick](install.md) leaves this folder in place. Delete it yourself if you no longer
need it.
