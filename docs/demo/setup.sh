#!/usr/bin/env bash
# Builds a home folder with invented projects and agent sessions for screenshots.
# Usage: docs/demo/setup.sh NEW-FOLDER
set -euo pipefail
repo=$(cd "$(dirname "$0")/../.." && pwd)
[[ ! -e $1 ]] || { echo "$1 exists already" >&2; exit 1; }
mkdir -p "$1"
HOME=$(cd "$1" && pwd)
export HOME XDG_CONFIG_HOME=$HOME/.config XDG_DATA_HOME=$HOME/.local/share XDG_CACHE_HOME=$HOME/.cache
unset CLAUDE_CONFIG_DIR CODEX_HOME
mkdir -p "$HOME/bin" "$XDG_CONFIG_HOME/Code/User/globalStorage"
for t in code zeditor ghostty codex opencode; do printf '#!/bin/sh\n' > "$HOME/bin/$t"; done
# Answers like the real agent would, without a network or an account.
cat > "$HOME/bin/claude" <<'SH'
#!/bin/sh
cat >/dev/null
cat <<'JSON'
{"goal":"Make the project search feel instant and put the best match first.","state":"Ranking and the index work, 14 tests pass. Typing mistakes are not handled yet.","changed":["Index is built once at start instead of on every key","Matches at the start of a word rank highest","Umlauts and case no longer matter"],"why":"The list became too slow with many projects.","open":["Tolerate typing mistakes?","Measure with 1,000 projects"],"next":"Decide on typing mistakes, then merge the branch.","check":["Why is the index built at start?","What happens with an empty search?"]}
JSON
SH
chmod +x "$HOME"/bin/*
export PATH=$HOME/bin:$PATH
# Commits get an age in minutes, so that the list looks like a real week.
age=0
g() { GIT_AUTHOR_DATE="$(date +%s) +0000" GIT_COMMITTER_DATE="$(($(date +%s) - age * 60)) +0000" git -C "$1" -c user.name=Mia -c user.email=mia@example.invalid "${@:2}"; }
mk() { local d=$HOME/$1; mkdir -p "$d/src"; g "$d" init -q -b "$2"; echo a > "$d/src/main.rs"; g "$d" add .; g "$d" commit -qm "$3"; }
age=200 mk Work/atlas-studio feature/search 'feat(search): rank matches by relevance'
age=95 mk Work/signal main 'fix: reconnect after sleep'
age=1500 mk Projects/field-notes main 'docs: describe sync'
age=2900 mk Work/customer-portal release/2026-12 'chore: bump dependencies'
age=4400 mk Projects/weather-station main 'feat: read the rain sensor'
age=11000 mk Projects/dotfiles main 'chore: tidy zsh aliases'
age=7300 mk Work/api-gateway main 'perf: cache tokens'
age=5800 mk Projects/book-shelf main 'feat: scan ISBN codes'
age=25
atlas=$HOME/Work/atlas-studio
for i in 'build the index once at start' 'ignore case and umlauts' 'cover empty input with tests'; do
  seq 1 $((${#i} * 3)) > "$atlas/src/${i%% *}.rs"
  g "$atlas" add .
  g "$atlas" commit -qm "feat(search): $i" -m 'The list became too slow with many projects.' -m 'Co-Authored-By: Claude <noreply@anthropic.com>'
done
echo x >> "$HOME/Projects/field-notes/src/main.rs"; echo y > "$HOME/Projects/field-notes/draft.md"
python3 - <<'P'
import json, os, re, time
from pathlib import Path
home = Path.home(); app = str(home / "Work/atlas-studio"); now = time.time()
iso = lambda t: time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(t))
recent = ["Work/atlas-studio", "Work/signal", "Projects/field-notes", "Work/customer-portal", "Projects/weather-station"]
(home / ".config/Code/User/globalStorage/storage.json").write_text(json.dumps({"entries": [{"folderUri": f"file://{home / n}"} for n in recent]}))
folder = home / ".claude/projects" / re.sub(r"[^A-Za-z0-9]", "-", app); folder.mkdir(parents=True)
def talk(name, title, t, asks, reply, files):
    rows = [{"type": "ai-title", "aiTitle": title}]
    rows += [{"type": "user", "cwd": app, "timestamp": iso(t + k * 60), "message": {"role": "user", "content": a}} for k, a in enumerate(asks)]
    edits = [{"type": "tool_use", "name": "Edit", "input": {"file_path": f"{app}/{x}"}} for x in files]
    rows.append({"type": "assistant", "cwd": app, "timestamp": iso(t + len(asks) * 60), "message": {"role": "assistant", "content": edits + [{"type": "text", "text": reply}]}})
    f = folder / f"{name}.jsonl"
    f.write_text("".join(json.dumps(r) + "\n" for r in rows)); os.utime(f, (t + 300, t + 300))
talk("a", "Rank the search by relevance", now - 1500, ["Build a fast search for the project list. Matches at the start of a word come first.", "Please ignore case and umlauts too", "Add tests for empty input"], "The search is in place and 14 tests pass.\n\nShould it tolerate typing mistakes as well?", ["src/index.rs", "src/rank.rs", "tests/rank.rs"])
talk("b", "Load projects from the editor history", now - 90000, ["Read the folders VS Code opened last", "Skip folders that no longer exist"], "The history is read at start. Missing folders are skipped.", ["src/history.rs"])
for n, (title, ask) in enumerate([("Follow the system theme", "Use the colors of the system"), ("Make the installer safer", "Never overwrite files of the user"), ("Measure and shorten the start", "Find out what takes so long"), ("Fix renaming of projects", "Renaming loses the note")]):
    talk(f"c{n}", title, now - (3 + n) * 86400, [ask], "Done.", [])
P
for n in Work/atlas-studio Work/signal; do "$repo/build/vsc-recent-projects" pin --path "$HOME/$n" --editor code --kind folder >/dev/null; done
"$repo/build/codepick-core" brief "$atlas" --agent claude --language English >/dev/null
"$repo/build/codepick" --search '' >/dev/null
python3 - <<'P'
import os, sqlite3
db = sqlite3.connect(os.environ["XDG_DATA_HOME"] + "/codepick/projects.sqlite3")
db.execute("INSERT INTO settings VALUES('roots',?)", (f"{os.environ['HOME']}/Work\n{os.environ['HOME']}/Projects",))
db.commit()
P
"$repo/build/codepick" --due >/dev/null
echo "$HOME"
