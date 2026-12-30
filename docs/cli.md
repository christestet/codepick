# The command line

`codepick` is for places without the window, which is `codepick-desktop`. Agents tell Codepick
through it what no transcript shows. Panels, scripts and you in a terminal, also over SSH, read
where the projects stand.

A command is here only if the window cannot do its job. So there is none to open, search or
summarize projects. There is also none for “Understood”: that is what *you* say, and an agent
could confirm its own work with it.

It links neither GPUI nor anything else of a desktop, so it also runs over SSH. It works on
the same files as the window, whether that runs or not.

## Agents that ask for permission

Codepick reads from the transcript when an agent ends with a question. If it asks whether it
may run a command, the transcript just stops. Its hook tells:

- The list shows “Claude Code asks for permission”.
- The notification comes after one minute instead of ten, if Codepick runs in the background.

Only the session and the time are kept, not what the agent wants to do. `codepick hook` never
fails and never answers, so the agent goes on as without it.

Codepick does not change the settings of your agents. Add this yourself:

**Claude Code**, in `~/.claude/settings.json`:

```json
{
  "hooks": {
    "PermissionRequest": [{ "hooks": [{ "type": "command", "command": "codepick hook claude" }] }],
    "SessionEnd": [{ "hooks": [{ "type": "command", "command": "codepick hook claude" }] }]
  }
}
```

**Codex**, in `~/.codex/hooks.json`. Codex asks once whether you trust the hooks:

```json
{
  "hooks": {
    "PermissionRequest": [{ "hooks": [{ "type": "command", "command": "codepick hook codex" }] }],
    "SessionEnd": [{ "hooks": [{ "type": "command", "command": "codepick hook codex" }] }]
  }
}
```

**OpenCode** (version 2), as `~/.config/opencode/plugins/codepick.js`:

```js
import { spawn } from "node:child_process"

export default {
  id: "codepick",
  setup(ctx) {
    const stop = new AbortController()
    const types = ["permission.asked", "permission.replied"]
    void (async () => {
      for await (const event of ctx.event.subscribe({ types, signal: stop.signal })) {
        const hook = spawn("codepick", ["hook", "opencode"], { stdio: ["pipe", "ignore", "ignore"] })
        hook.on("error", () => {})
        hook.stdin.on("error", () => {})
        hook.stdin.end(JSON.stringify(event))
      }
    })().catch(() => {})
    return () => stop.abort()
  },
}
```

If `codepick` is not in the `PATH` of the agent, write its full path.

### How it knows that you have answered

Agents run no hook when you say no. So a request counts until the transcript goes on, which it
does after a yes and after a no. From this follow the limits:

- **Codex** writes nothing when you say yes, only when the command has ended. During a long
  command it still seems to ask.
- **Agents started by an agent** are left out, as the transcript of the session does not tell
  when they go on.

## Where the projects stand

`codepick status` prints one line for each project, in the order of the window and in its
language:

```
3 projects · 1 waits for you · 1 to review

● atlas   just now     Claude Code asks for permission · main · 2 uncommitted changes
● signal  2 hours ago  main · 1 new agent commit
  notes   5 days ago   main · everything committed
```

Colors are left out in a pipe and with `NO_COLOR`. This form may change; programs take the JSON.

`codepick status --json` prints one line of JSON, for Waybar, Quickshell or a script:

```json
{
  "version": 1,
  "at": 1798629875,
  "waiting": 1,
  "review": 0,
  "projects": [
    {
      "name": "atlas",
      "path": "/home/me/atlas",
      "pinned": true,
      "active": 1798629871,
      "waits": { "agent": "claude", "for": "permission", "since": 1798629871 },
      "git": { "level": "dirty", "branch": "main", "dirty": 2, "ahead": 0, "unseen": 0, "more": false }
    }
  ],
  "problems": []
}
```

| Field | Meaning |
| --- | --- |
| `version` | within one version, fields are only added |
| `at`, `active`, `since` | seconds since 1970; `active` is 0 if there was no commit or session |
| `waiting`, `review` | number of projects in which an agent waits, or with agent commits you have not confirmed |
| `waits` | `null`, or which agent waits for an `answer` or for `permission` |
| `git` | `null` without a repository; `level` is `review`, `dirty`, `unpushed` or `clean` |
| `unseen`, `more` | agent commits not confirmed, and whether there are even more |
| `problems` | what could not be read, with a stable `code`; the rest is right all the same |

It has no notes, nothing from a conversation and no commit texts, as an agent may run it too.

It starts a few Git processes for each project, so ask every half minute rather than every
second. It does not search for new projects; the window does.

```sh
codepick status --json | jq '.waiting'
```

## Adding something

A command belongs here if it is needed where there is no window. Facts and rules
go to `core`, what an agent tells its hooks into its file in `crates/system/src/agents/`
(`signal`). A failure ends with 1, never with 2: agents take 2 from a hook as a “no” to what
they want to do.
