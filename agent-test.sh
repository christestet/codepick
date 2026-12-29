#!/usr/bin/env bash
# Automatic state, briefing and terminal agents, with fake programs and a temporary home.
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export HOME=$tmp XDG_CONFIG_HOME=$tmp/.config XDG_DATA_HOME=$tmp/.local/share XDG_CACHE_HOME=$tmp/cache
export LANG=C.UTF-8 PATH="$tmp/bin:$PATH"
unset CLAUDE_CONFIG_DIR CODEX_HOME
app=$tmp/Atlas
mkdir -p "$tmp/bin" "$app" "$tmp/.config/Code/User/globalStorage"
printf '{"entries":[{"folderUri":"%s"}]}' "$app" > "$tmp/.config/Code/User/globalStorage/storage.json"
cat > "$tmp/bin/ghostty" <<'SH'
#!/bin/sh
printf '%s\n' "$@" > "$HOME/terminal"
SH
cat > "$tmp/bin/claude" <<'SH'
#!/bin/sh
cat > "$HOME/prompt"
printf '%s\n' "$@" > "$HOME/claude-args"
echo '```json'
echo '{"goal":"Suche bauen","state":"Rangfolge steht","changed":["Index"],"why":"Tempo","open":["Tests"],"next":"Randfälle testen","check":["Wie sortiert die Suche?"]}'
echo '```'
SH
cp "$tmp/bin/ghostty" "$tmp/bin/codex"
chmod +x "$tmp"/bin/*
git -C "$app" init -q -b main
commit() { git -C "$app" -c user.email=t@example.invalid -c user.name=Test commit -q -m "$1"; }
echo null > "$app/start"
git -C "$app" add start
commit 'chore: Anfang'
echo eins > "$app/a"
git -C "$app" add a
commit $'feat: Suche\n\nWeil die Liste zu lang wurde.\n\nCo-Authored-By: Claude <noreply@anthropic.com>'
python3 - "$app" <<'PY'
import json,re,sys
from datetime import datetime,timezone
from pathlib import Path
app=sys.argv[1]
now=datetime.now(timezone.utc).isoformat().replace("+00:00","Z")
folder=Path.home()/".claude/projects"/re.sub("[^A-Za-z0-9]","-",app)
folder.mkdir(parents=True)
rows=[{"type":"user","cwd":app,"timestamp":now,"message":{"role":"user","content":"Baue die Suche, Schlüssel sk-geheim1234567890"}},
 {"type":"assistant","cwd":app,"timestamp":now,"message":{"role":"assistant","content":[{"type":"text","text":"Fertig.\nSoll ich die Randfälle testen?"}]}},
 {"type":"ai-title","aiTitle":"Suche mit Rangfolge"}]
(folder/"11111111-2222-3333-4444-555555555555.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
# Same slug, other folder: must not leak into this project.
(folder/"foreign.jsonl").write_text(json.dumps({"type":"user","cwd":"/elsewhere","timestamp":now,"message":{"role":"user","content":"fremd"}})+"\n")
PY
core=$PWD/build/codepick-core
"$core" context "$app" | python3 -c '
import json,sys
c=json.load(sys.stdin)
assert c["level"]=="question" and len(c["sessions"])==1 and c["headline"]=="Suche mit Rangfolge",c
assert [k["agent"] for k in c["repo"]["commits"]]==[True,False],c["repo"]
assert c["repo"]["commits"][0]["why"]=="Weil die Liste zu lang wurde.",c["repo"]'
if "$core" plan "$app" --agent unknown >/dev/null; then exit 1; fi
test "$(build/codepick --version)" = "Codepick $(sed -n 's/^ *version: "\(.*\)"/\1/p' package.blood)"
python3 install.py >/dev/null
NO_AT_BRIDGE=1 GIO_USE_VFS=local GSETTINGS_BACKEND=memory GDK_BACKEND=x11 G_DEBUG=fatal-criticals dbus-run-session -- xvfb-run -a -s "-screen 0 1280x900x24" bash -eu <<'UI'
app=$HOME/Atlas
palette() {
  "$HOME/.local/bin/codepick" &
  pid=$!
  win=$(timeout 8 xdotool search --sync --onlyvisible --name '^Codepick$' | head -1)
  xdotool windowfocus "$win"
  sleep .7
}
dialog() { timeout 5 xdotool search --sync --onlyvisible --name '^Briefing$' | head -1; }
shot() { if [[ -n ${PREVIEW:-} ]]; then import -window "$1" "$PREVIEW-$2.png"; fi; }
db() { python3 -c 'import os,sqlite3,sys;print(sqlite3.connect(os.environ["XDG_DATA_HOME"]+"/codepick/projects.sqlite3").execute(sys.argv[1]).fetchone()[0])' "$1"; }
palette
shot "$win" palette
xdotool key ctrl+b
box=$(dialog)
xdotool windowfocus "$box" key alt+a
for _ in {1..40}; do compgen -G "$XDG_DATA_HOME/codepick/briefs/*.json" >/dev/null && break; sleep .1; done
sleep .4
shot "$box" briefing
xdotool windowfocus "$box" key alt+v
sleep .5
test "$(db 'select seen from facts')" = "$(git -C "$app" rev-parse HEAD)"
xdotool windowfocus "$win" key ctrl+Return
wait "$pid"
sleep .2
cp "$HOME/terminal" "$HOME/fresh"
palette
xdotool key ctrl+shift+Return
wait "$pid"
sleep .2
palette
old=$pid
# A second start replaces the first window instead of vanishing behind it.
"$HOME/.local/bin/codepick" &
pid=$!
for _ in {1..40}; do kill -0 "$old" 2>/dev/null || break; sleep .1; done
if kill -0 "$old" 2>/dev/null; then echo 'old window still running'; exit 1; fi
wait "$old"
kill -0 "$pid"
win=$(timeout 8 xdotool search --sync --onlyvisible --name '^Codepick$' | head -1)
xdotool windowfocus "$win"
sleep .7
xdotool key ctrl+g
sleep .4
shot root menu
xdotool key Escape
sleep .2
xdotool key Escape
wait "$pid"
UI
grep -qx -- "--working-directory=$app" "$tmp/fresh"
test "$(tail -1 "$tmp/fresh")" = "$tmp/bin/claude"
test "$(tail -2 "$tmp/terminal")" = "$(printf '%s\n' --resume 11111111-2222-3333-4444-555555555555)"
grep -q 'Weil die Liste zu lang wurde' "$tmp/prompt"
if grep -q 'geheim1234567890\|fremd' "$tmp/prompt"; then exit 1; fi
grep -qx -- '--safe-mode' "$tmp/claude-args"
# Understood: the agent commit no longer counts, the next one does.
state() { "$core" context "$app" --seen "$(git -C "$app" rev-parse "$1")" | python3 -c 'import json,sys;print(len(json.load(sys.stdin)["repo"]["commits"]))'; }
test "$(state HEAD)" = 0
test "$(state HEAD~1)" = 1
test "$(build/codepick --search 'randfälle')" = "$app"
python3 - <<'PY'
import os,sqlite3
db=sqlite3.connect(os.environ["XDG_DATA_HOME"]+"/codepick/projects.sqlite3")
db.execute("UPDATE projects SET ide='agent:codex'")
db.commit()
PY
build/codepick --open "$app"
sleep .2
test "$(tail -1 "$tmp/terminal")" = "$tmp/bin/codex"
echo 'State, briefing and terminal agents OK'
