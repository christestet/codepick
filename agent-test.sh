#!/usr/bin/env bash
# Automatic state, briefing and terminal agents, with fake programs and a temporary home.
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export HOME=$tmp XDG_CONFIG_HOME=$tmp/.config XDG_DATA_HOME=$tmp/.local/share XDG_CACHE_HOME=$tmp/cache
export LC_ALL=C.UTF-8 PATH="$tmp/bin:$PATH"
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
cp "$tmp/bin/ghostty" "$tmp/bin/opencode"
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
from datetime import datetime,timedelta,timezone
from pathlib import Path
app=sys.argv[1]
def stamp(t): return t.isoformat().replace("+00:00","Z")
now=stamp(datetime.now(timezone.utc))
begin=stamp(datetime.now(timezone.utc)-timedelta(minutes=5)) # the commits above belong to this session
folder=Path.home()/".claude/projects"/re.sub("[^A-Za-z0-9]","-",app)
folder.mkdir(parents=True)
rows=[{"type":"user","cwd":app,"timestamp":begin,"message":{"role":"user","content":"Baue die Suche, Schlüssel sk-geheim1234567890"}},
 {"type":"assistant","cwd":app,"timestamp":now,"message":{"role":"assistant","content":[{"type":"text","text":"Fertig.\nSoll ich die Randfälle testen?"}]}},
 {"type":"ai-title","aiTitle":"Suche mit Rangfolge"}]
(folder/"11111111-2222-3333-4444-555555555555.jsonl").write_text("".join(json.dumps(r)+"\n" for r in rows))
(folder/"22222222-2222-3333-4444-555555555555.jsonl").write_text("".join(json.dumps(r)+"\n" for r in [
 {"type":"user","cwd":app,"timestamp":"2026-01-02T10:00:00Z","message":{"role":"user","content":"Lege das Projekt an"}},
 {"type":"assistant","cwd":app,"timestamp":"2026-01-02T10:01:00Z","message":{"role":"assistant","content":[{"type":"tool_use","name":"Write","input":{"file_path":app+"/start"}}]}},
 {"type":"user","isMeta":True,"cwd":app,"timestamp":"2026-01-02T10:02:00Z","message":{"role":"user","content":"kein Auftrag"}},
 {"type":"user","cwd":app,"timestamp":"2026-01-02T10:03:00Z","message":{"role":"user","content":"Danke, weiter mit der Suche"}},
 {"type":"assistant","cwd":app,"timestamp":"2026-01-02T10:04:00Z","message":{"role":"assistant","content":[{"type":"text","text":"Angelegt."}]}}]))
day=Path.home()/".codex/sessions/2026/01/03"
day.mkdir(parents=True)
def message(role,kind,text): return {"timestamp":"2026-01-03T10:00:00Z","type":"response_item","payload":{"type":"message","role":role,"content":[{"type":kind,"text":text}]}}
(day/"rollout-a.jsonl").write_text("".join(json.dumps(r)+"\n" for r in [
 {"type":"session_meta","payload":{"id":"codex-1","cwd":app,"thread_source":"user"}},
 message("user","input_text","<environment_context>x</environment_context>"),
 message("user","input_text","Schreibe Tests"),
 {"type":"response_item","payload":{"type":"custom_tool_call","input":"*** Begin Patch\n*** Add File: tests/a.py\n+x"}},
 message("assistant","output_text","Tests geschrieben.")]))
import sqlite3
store=Path.home()/".local/share/opencode"
store.mkdir(parents=True)
db=sqlite3.connect(store/"opencode.db")
db.execute("pragma journal_mode=wal")
db.executescript("""create table session_v2(id text primary key,parent_id text,directory text,title text,time_created integer,time_updated integer);
create table session_message(id text primary key,session_id text,type text,seq integer,data text);
create table session_part(message_id text,session_id text,ordinal integer,type text,time_created integer,data text);""")
db.execute("insert into session_v2 values('ses_1',null,?,'Farben',1767600000000,1767600600000)",(app,))
db.execute("insert into session_v2 values('ses_2','ses_1',?,'Unteragent',1767600000000,1767600600000)",(app,))
db.execute("insert into session_message values('m1','ses_1','user',1,?)",(json.dumps({"text":"Mach es blau"}),))
db.execute("insert into session_message values('m2','ses_1','assistant',2,?)",(json.dumps({"snapshot":{"files":["style.css"]}}),))
db.execute("insert into session_part values('m2','ses_1',0,'text',1,?)",(json.dumps({"type":"text","text":"Ist jetzt blau."}),))
db.commit()
db.close()
# Same slug, other folder: must not leak into this project.
(folder/"foreign.jsonl").write_text(json.dumps({"type":"user","cwd":"/elsewhere","timestamp":now,"message":{"role":"user","content":"fremd"}})+"\n")
PY
core=$PWD/build/codepick-core
"$core" context "$app" | python3 -c '
import json,sys
c=json.load(sys.stdin)
assert c["level"]=="question" and c["waiting"]=="claude" and len(c["sessions"])==3 and c["headline"]=="Suche mit Rangfolge",c
assert [k["agent"] for k in c["repo"]["commits"]]==[True,False],c["repo"]
assert c["repo"]["commits"][0]["why"]=="Weil die Liste zu lang wurde.",c["repo"]'
"$core" sessions "$app" | python3 -c '
import json,sys
ss=json.load(sys.stdin)["sessions"]
assert [s["agent"] for s in ss]==["claude","opencode","codex","claude"],ss
new,blue,tests,old=ss
assert new["commits"]==["feat: Suche","chore: Anfang"] and new["question"],new
assert blue["title"]=="Farben" and blue["asks"]==["Mach es blau"] and blue["files"]==["style.css"] and blue["reply"]=="Ist jetzt blau.",blue
assert tests["asks"]==["Schreibe Tests"] and tests["files"]==["tests/a.py"],tests
assert old["asks"]==["Lege das Projekt an","Danke, weiter mit der Suche"] and old["turns"]==2 and old["files"]==["start"] and not old["commits"],old
'
if "$core" plan "$app" --agent unknown >/dev/null; then exit 1; fi
test "$(build/codepick --version)" = "Codepick $(sed -n 's/^ *version: "\(.*\)"/\1/p' package.blood)"
python3 install.py >/dev/null
NO_AT_BRIDGE=1 GIO_USE_VFS=local GSETTINGS_BACKEND=memory GDK_BACKEND=x11 G_DEBUG=fatal-criticals dbus-run-session -- xvfb-run -a -n 130 -s "-screen 0 1280x900x24" bash -eu <<'UI'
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
xdotool windowfocus "$box" key ctrl+r
for _ in {1..40}; do compgen -G "$XDG_DATA_HOME/codepick/briefs/*.json" >/dev/null && break; sleep .1; done
sleep .4
shot "$box" briefing
xdotool windowfocus "$box" key ctrl+u
sleep .5
test "$(db 'select seen from facts')" = "$(git -C "$app" rev-parse HEAD)"
xdotool windowfocus "$win" key alt+Return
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
cp "$HOME/terminal" "$HOME/resumed"
xdotool key ctrl+s
box=$(timeout 5 xdotool search --sync --onlyvisible --name '^Agent sessions$' | head -1)
xdotool windowfocus "$box"
sleep .3
shot "$box" sessions
xdotool key Down
sleep .2
xdotool key Return
wait "$pid"
sleep .2
cp "$HOME/terminal" "$HOME/opencode-run"
mv "$HOME/resumed" "$HOME/terminal"
# The system language decides. Skipped where no German locale is installed.
if locale -a | grep -qix 'de_DE.utf-\?8'; then
  export LC_ALL=de_DE.UTF-8
  palette
  shot "$win" palette-de
  xdotool key ctrl+s
  box=$(timeout 5 xdotool search --sync --onlyvisible --name '^Agenten-Sitzungen$' | head -1)
  xdotool windowfocus "$box"
  sleep .3
  shot "$box" sessions-de
  xdotool key Escape
  sleep .2
  xdotool windowfocus "$win" key Escape
  wait "$pid"
fi
UI
test "$(tail -2 "$tmp/opencode-run")" = "$(printf '%s\n' --session ses_1)"
grep -q 'write every value in English' "$tmp/prompt"
grep -q 'User request: Mach es blau' "$tmp/prompt"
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
