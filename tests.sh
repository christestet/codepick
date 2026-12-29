#!/usr/bin/env bash
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export HOME=$tmp XDG_CONFIG_HOME=$tmp/.config XDG_DATA_HOME=$tmp/.local/share XDG_CACHE_HOME=$tmp/cache
export PATH="$tmp/bin:$PATH" LC_ALL=C.UTF-8
mkdir -p "$tmp/bin" "$tmp/Bücher App" "$tmp/Codepick"
cat > "$tmp/bin/code" <<'SCRIPT'
#!/bin/sh
printf '%s\n' "$@" > "$HOME/opened"
SCRIPT
chmod +x "$tmp/bin/code"
mkdir -p "$tmp/.config/Code/User/globalStorage"
mkdir -p "$tmp/Work/Atlas Studio" "$tmp/Projects/Notes" "$tmp/Work/Signal"
printf '{"entries":[{"folderUri":"%s/Bücher App"},{"folderUri":"%s/Work/Atlas Studio"},{"folderUri":"%s/Projects/Notes"},{"folderUri":"%s/Work/Signal"}]}' "$tmp" "$tmp" "$tmp" "$tmp" > "$tmp/.config/Code/User/globalStorage/storage.json"
for name in 'Bücher App' Codepick; do
  build/vsc-recent-projects pin --path "$tmp/$name" --editor code --kind folder
done
mkdir -p "$tmp/Codepick/src"
cd "$tmp/Codepick"
git init -q -b feature/search
printf 'fn main() {}\n' > src/search.rs
git add src/search.rs
git -c user.email=test@example.invalid -c user.name=Tests commit -qm 'Treffer nach Relevanz sortiert'
printf '// test\n' >> src/search.rs
cd - >/dev/null
git -C "$tmp/Work/Signal" init -q -b "a-very-long-branch-name-that-would-otherwise-stretch-the-window-far-beyond-its-width"
touch "$tmp/Work/Signal/new"
python3 - <<'PY'
from pathlib import Path
import sqlite3,json,os
from resume import context
root=Path.home()/"Codepick"
file=root/"src/search.rs"
before=context(root,"code")
assert before["file"]==str(file) and before["name"]=="src/search.rs" and before["source"]=="" and before["seen"]>0,before
folder=Path(os.environ["XDG_CONFIG_HOME"])/"Code/User/workspaceStorage/example"
folder.mkdir(parents=True)
(folder/"workspace.json").write_text(json.dumps({"folder":root.as_uri()}))
db=sqlite3.connect(folder/"state.vscdb")
db.execute("create table ItemTable (key text primary key, value text)")
db.executemany("insert into ItemTable values (?,?)",[
("history.entries",json.dumps([{"editor":{"resource":(root.parent/"bin/code").as_uri()}},{"editor":{"resource":file.as_uri()}}])),
("memento/workbench.editors.files.textFileEditor",json.dumps({"textEditorViewState":[[file.as_uri(),{"0":{"cursorState":[{"position":{"lineNumber":42}}]}}]]}))])
db.commit()
db.close()
after=context(root,"code")
assert after["file"]==str(file) and after["line"]==42,after
print("Git fallback and editor history OK")
PY
test "$(build/codepick --search büh)" = "$tmp/Bücher App"
python3 install.py --index
desktop-file-validate "$XDG_DATA_HOME"/applications/*.desktop
test "$(find "$XDG_DATA_HOME/applications" -name '*Project*' | wc -l)" = 5
python3 install.py --clear-index
test "$(find "$XDG_DATA_HOME/applications" -name '*Project*' | wc -l)" = 0
NO_AT_BRIDGE=1 GIO_USE_VFS=local GSETTINGS_BACKEND=memory GDK_BACKEND=x11 G_DEBUG=fatal-criticals dbus-run-session -- xvfb-run -a -n 110 -s "-screen 0 1280x800x24" bash -eu <<'UI'
"$HOME/.local/bin/codepick" &
pid=$!
win=$(timeout 8 xdotool search --sync --onlyvisible --name '^Codepick$' | head -1)
xdotool windowfocus "$win"
xdotool mousemove 10 10
if [[ -n ${PREVIEW:-} ]]; then sleep .4; import -window "$win" "$PREVIEW"; fi
# Selecting a project must not resize the window. Five steps lead back to the first.
for _ in 1 2 3 4 5; do xdotool key Down; sleep .3; xdotool getwindowgeometry "$win" | grep Geometry; done | sort -u > "$HOME/sizes"
test "$(wc -l < "$HOME/sizes")" = 1
xdotool key ctrl+l
xdotool key ctrl+m
sleep .35
dialog=$(timeout 3 xdotool search --onlyvisible --name '^Edit project$' |head -1)
xdotool windowfocus "$dialog"
xdotool type --delay 25 "Suchtest"
xdotool key Return
sleep .3
xdotool windowfocus "$win"
test "$("$HOME/.local/bin/codepick" --search Suchtest)" = "$HOME/Codepick"
xdotool key Down Up ctrl+k
sleep .25
xdotool key Escape
sleep .15
xdotool type --delay 25 xyz
sleep .1
xdotool key ctrl+l BackSpace
xdotool type --delay 25 app
sleep .2
xdotool key ctrl+p
sleep .2
grep -q 'Bücher App' "$XDG_CONFIG_HOME/omarchy/vscode-projects.json" && exit 1
xdotool key ctrl+p
sleep .2
grep -q 'Bücher App' "$XDG_CONFIG_HOME/omarchy/vscode-projects.json"
sleep .3
grep -E 'VmRSS|RssAnon' "/proc/$pid/status"
xdotool key shift+Return
wait "$pid"
sleep .25
test "$(cat "$HOME/opened")" = "$(printf '%s\n' --new-window "$HOME/Bücher App")"
"$HOME/.local/bin/codepick" &
pid=$!
win=$(timeout 6 xdotool search --sync --onlyvisible --name '^Codepick$'|head -1)
xdotool windowfocus "$win"
xdotool type --delay 20 Suchtest
sleep .8
xdotool key ctrl+r
wait "$pid"
UI
sleep .2
test "$(cat "$tmp/opened")" = "$(printf '%s\n' --reuse-window --goto "$tmp/Codepick/src/search.rs:42")"
python3 - <<'PY'
import os,sqlite3
from pathlib import Path
db=sqlite3.connect(Path(os.environ["XDG_DATA_HOME"])/"codepick/projects.sqlite3")
db.execute("UPDATE projects SET ide='zed' WHERE note='Suchtest'")
db.commit()
PY
cp "$tmp/bin/code" "$tmp/bin/zed"
build/codepick --open "$tmp/Codepick"
sleep .2
test "$(cat "$tmp/opened")" = "$tmp/Codepick"
NO_AT_BRIDGE=1 GIO_USE_VFS=local GSETTINGS_BACKEND=memory GDK_BACKEND=x11 dbus-run-session -- xvfb-run -a -n 110 bash -eu <<'UI'
want=$("$HOME/.local/bin/codepick" --search '' | sed -n 2p)
"$HOME/.local/bin/codepick" &
pid=$!
win=$(timeout 8 xdotool search --sync --onlyvisible --name '^Codepick$' | head -1)
xdotool windowfocus "$win"
sleep .3
xdotool key ctrl+2
wait "$pid"
sleep .2
test "$(tail -1 "$HOME/opened")" = "$want"
UI
echo "Resume, note search and IDE selection OK"
echo 'GUI and index OK'



