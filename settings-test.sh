#!/usr/bin/env bash
# Settings (tools, shortcuts) and notifications, with fake programs and a private bus.
set -euo pipefail
tmp=$(mktemp -d)
agent=$(mktemp -d -p "$PWD/build") # sessions below /tmp never count
trap 'rm -rf -- "$tmp" "$agent"' EXIT
export HOME=$tmp XDG_CONFIG_HOME=$tmp/.config XDG_DATA_HOME=$tmp/.local/share XDG_CACHE_HOME=$tmp/cache
export LC_ALL=C.UTF-8 PATH="$tmp/bin:$PATH" NO_AT_BRIDGE=1 GIO_USE_VFS=local GSETTINGS_BACKEND=memory GDK_BACKEND=x11
unset CLAUDE_CONFIG_DIR CODEX_HOME XDG_CURRENT_DESKTOP WAYLAND_DISPLAY
export app=$tmp/Atlas
mkdir -p "$tmp/bin" "$app" "$tmp/.config/Code/User/globalStorage"
printf '{"entries":[{"folderUri":"%s"}]}' "$app" > "$tmp/.config/Code/User/globalStorage/storage.json"
for x in claude codex opencode ghostty code zed vim; do
  printf '#!/bin/sh\nprintf "%%s\\n" "${0##*/}" "$@" > "$HOME/ran"\n' > "$tmp/bin/$x"
done
chmod +x "$tmp"/bin/*
sql() { python3 -c 'import os,sqlite3,sys
db=sqlite3.connect(os.environ["XDG_DATA_HOME"]+"/codepick/projects.sqlite3",timeout=5)
r=db.execute(sys.argv[1]).fetchone(); db.commit(); print("" if r is None else r[0])' "$1"; }
ran() { for _ in {1..30}; do [[ -s $HOME/ran ]] && break; sleep .1; done; tr '\n' ' ' < "$HOME/ran"; rm -f "$HOME/ran"; }
is() { [[ $1 == "$2" ]] || { echo "expected <$2>, got <$1>" >&2; exit 1; }; }
export core=$PWD/build/codepick-core pick=$PWD/build/codepick
git -C "$app" init -q -b main
commit() { echo "$1" >> "$app/f"; git -C "$app" add f; git -C "$app" -c user.email=t@example.invalid -c user.name=Test commit -q -m "$1" -m 'Co-Authored-By: Claude <noreply@anthropic.com>'; }
commit one

tools() {
  "$pick" --search '' >/dev/null
  # Default: everything found takes part.
  "$core" tools | python3 -c 'import json,sys;assert [a["id"] for a in json.load(sys.stdin)["agents"]]==["claude","codex","opencode"]'
  "$pick" --open "$app"; [[ $(ran) == "code "* ]]
  # Only Zed and no agent.
  sql "INSERT INTO settings VALUES('ide','zed'),('agents_off','claude,codex,opencode')"
  "$pick" --open "$app"; is "$(ran)" "zed $app "
  # A project's own choice wins, unless it is switched off.
  sql "INSERT OR REPLACE INTO projects(path,ide) VALUES('$app','agent:codex')"
  "$pick" --open "$app"; is "$(ran)" "zed $app "
  sql "UPDATE settings SET value='claude' WHERE key='agents_off'"
  "$pick" --open "$app"; [[ $(ran) == "ghostty "*"/bin/codex " ]]
  # Vim runs in the chosen terminal.
  sql "UPDATE projects SET ide='vim'"
  "$pick" --open "$app"; is "$(ran)" "ghostty --working-directory=$app -e $tmp/bin/vim $app "
  sql "INSERT INTO settings VALUES('ides_off','vim,zed')"
  "$pick" --open "$app"; [[ $(ran) == "code "* ]]
  sql "DELETE FROM settings"; sql "DELETE FROM projects"
  CODEPICK_WITHOUT=claude,opencode "$core" tools | python3 -c 'import json,sys;assert [a["id"] for a in json.load(sys.stdin)["agents"]]==["codex"]'
}
projects() {
  local repos=$HOME/Repos
  mkdir -p "$repos"/{a/inner,b/c/d,b/c/deep/er,node_modules/x,.hidden/y} "$agent/.claude/worktrees/w" "$HOME/.claude/projects/w"
  for x in a a/inner b/c/d b/c/deep/er node_modules/x .hidden/y; do git -C "$repos/$x" init -q; done
  ln -s "$repos" "$repos/loop"
  git -C "$agent" init -q; echo 'gitdir: x' > "$agent/.claude/worktrees/w/.git"
  printf '{"type":"user","cwd":"%s","message":{"role":"user","content":"x"}}\n' "$agent/.claude/worktrees/w" > "$HOME/.claude/projects/w/1.jsonl"
  found() { printf '%s\n' "$1" | "$core" discover ${2:-} | python3 -c 'import json,sys;print(*sorted(p["path"] for p in json.load(sys.stdin)["projects"]))'; }
  # Three levels, no dependencies, hidden folders, links or projects inside projects.
  is "$(found "$repos")" "$repos/a $repos/b/c/d"
  is "$(found "")" ""
  # An agent's worktree leads to its project; an agent that is off adds nothing.
  # A clone in a temporary or hidden folder never counts, so nothing is found there.
  if [[ $agent == /tmp/* || $agent == /var/tmp/* || $agent == */.* ]]; then is "$(found "" --sessions)" ""
  else is "$(found "" --sessions)" "$agent"; fi
  is "$(CODEPICK_WITHOUT=claude found "" --sessions)" ""
  rm -r "$HOME/.claude"
  # Found projects come last, once, and can be hidden.
  sql "INSERT INTO found VALUES('$repos/a',5),('$repos/b/c/d',9),('$app',7),('$HOME/gone',8)"
  is "$("$pick" --search '' | tr '\n' ' ')" "$app $repos/b/c/d $repos/a "
  sql "INSERT INTO hidden VALUES('$repos/b/c/d')"
  is "$("$pick" --search '' | tr '\n' ' ')" "$app $repos/a "
  sql "DELETE FROM hidden"; sql "DELETE FROM found"
}
window() {
  "$pick" --settings "$1" & pid=$!
  win=$(timeout 8 xdotool search --sync --onlyvisible --name '^Settings$' | tail -1)
  xdotool windowfocus "$win"; sleep .6
}
leave() { xdotool key Escape; wait "$pid"; }
shot() { if [[ -n ${PREVIEW:-} ]]; then import -window root "$PREVIEW-$1.png"; fi; }
gui() {
  # The first control has the focus, the fourth switches the first agent off.
  window tools; xdotool key Tab Tab Tab space; sleep .4; shot tools; leave
  is "$(sql "SELECT value FROM settings WHERE key='agents_off'")" claude
  window tools; xdotool key Tab Tab Tab space; sleep .4; leave
  is "$(sql "SELECT value FROM settings WHERE key='agents_off'")" ""
  # The panel icon at login: a file in autostart, gone again when switched off.
  local login=$XDG_CONFIG_HOME/autostart/io.codepick.Tray.desktop
  window notices; xdotool key Tab space; sleep .3; shot notices; leave
  grep -qF "Exec=\"$(dirname "$pick")/codepick-tray\"" "$login"
  desktop-file-validate "$login"
  window notices; xdotool key Tab space; sleep .3; leave
  [[ ! -e $login ]]
  # Fourth shortcut: "Open with …". A taken one and a bare letter are refused.
  local key="SELECT value FROM settings WHERE key='key.open-with'"
  window keys; xdotool key Tab Tab Tab space; sleep .2
  xdotool key x; xdotool key ctrl+b; sleep .3; shot keys; is "$(sql "$key")" ""
  xdotool key ctrl+shift+y; sleep .3; is "$(sql "$key")" "<Primary><Shift>y"
  leave
  "$pick" & pid=$!
  win=$(timeout 8 xdotool search --sync --onlyvisible --name '^Codepick$' | tail -1)
  xdotool windowfocus "$win"; sleep .6
  xdotool key ctrl+e; sleep .5
  if xdotool search --onlyvisible --name '^Edit project$'; then echo 'old key still works'; exit 1; fi
  xdotool key ctrl+shift+y
  box=$(timeout 5 xdotool search --sync --onlyvisible --name '^Edit project$' | tail -1)
  xdotool windowfocus "$box"; sleep .2; xdotool key Escape; sleep .3
  # Settings open from the palette as well.
  xdotool windowfocus "$win" key ctrl+comma
  box=$(timeout 5 xdotool search --sync --onlyvisible --name '^Settings$' | tail -1)
  xdotool windowfocus "$box"; sleep .2; xdotool key Escape; sleep .3
  xdotool windowfocus "$win" key Escape; wait "$pid"
  # Accept the suggested folder; new projects in it appear by themselves.
  mkdir -p "$HOME/Projects/one"; git -C "$HOME/Projects/one" init -q
  window projects; xdotool key space; sleep .6; shot projects; leave
  is "$(sql "SELECT value FROM settings WHERE key='roots'")" "$HOME/Projects"
  is "$(sql "SELECT group_concat(path) FROM found")" "$HOME/Projects/one"
  sql "INSERT INTO settings VALUES('key.hide','<Primary>h')"
  mkdir "$HOME/Projects/two"; git -C "$HOME/Projects/two" init -q
  "$pick" & pid=$!
  win=$(timeout 8 xdotool search --sync --onlyvisible --name '^Codepick$' | tail -1)
  xdotool windowfocus "$win"; sleep .9; shot found
  is "$(sql "SELECT count(*) FROM found")" 2
  # The last row exists only if the open window took the new project in.
  xdotool key Up; sleep .2; xdotool key ctrl+h; sleep .5
  is "$(sql "SELECT count(*) FROM hidden WHERE path LIKE '%/Projects/%'")" 1
  xdotool windowfocus "$win" key Escape; wait "$pid"
  sql "DELETE FROM hidden"; sql "DELETE FROM found"
  sql "DELETE FROM settings WHERE key IN ('roots','key.hide')"
  # Back to the default with the button next to it.
  window keys; xdotool key Tab Tab Tab Tab space; sleep .3; leave
  is "$(sql "$key")" ""
}
notices() {
  cat > "$tmp/service.py" <<'PY'
import os
from gi.repository import Gio,GLib
xml="""<node><interface name='org.freedesktop.Notifications'>
<method name='Notify'><arg type='s' direction='in'/><arg type='u' direction='in'/><arg type='s' direction='in'/><arg type='s' direction='in'/><arg type='s' direction='in'/><arg type='as' direction='in'/><arg type='a{sv}' direction='in'/><arg type='i' direction='in'/><arg type='u' direction='out'/></method>
</interface></node>"""
n=0
def call(bus,sender,path,iface,name,args,invocation):
    global n
    n+=1; i=n
    invocation.return_value(GLib.Variant("(u)",(i,)))
    with open(os.environ["HOME"]+"/notes","a") as f: f.write(args[3]+" | "+args[4]+"\n")
    def click():
        bus.emit_signal(None,path,iface,"ActivationToken",GLib.Variant("(us)",(i,"token")))
        bus.emit_signal(None,path,iface,"ActionInvoked",GLib.Variant("(us)",(i,"default")))
    if os.path.exists(os.environ["HOME"]+"/click"): os.remove(os.environ["HOME"]+"/click"); GLib.timeout_add(300,click)
def got(bus,name): bus.register_object("/org/freedesktop/Notifications",Gio.DBusNodeInfo.new_for_xml(xml).interfaces[0],call)
Gio.bus_own_name(Gio.BusType.SESSION,"org.freedesktop.Notifications",0,got,None,None)
GLib.MainLoop().run()
PY
  /usr/bin/python3 "$tmp/service.py" & service=$!
  is "$("$pick" --due)" "@a(sssss) []" # The first run only takes stock.
  for i in 1 2 3 4 5; do commit "step $i"; done
  python3 - <<'PY'
import os
from pathlib import Path
import time
# Quiet since eleven minutes: neither the commits nor the note are news of this second.
os.system("cd \"$app\" && GIT_COMMITTER_DATE=$(( $(date +%s) - 660 )) git -c user.email=t@example.invalid -c user.name=Test commit -q --amend --no-edit")
PY
  touch "$HOME/click"
  CODEPICK_NOTICE_SECONDS=1 build/codepick-tray & tray=$!
  gdbus wait --session -t 5 io.codepick.Tray
  # Clicking the notice leads to the briefing.
  box=$(timeout 10 xdotool search --sync --onlyvisible --name '^Briefing$' | tail -1)
  test -n "$box"; sleep .4; shot notice; sleep 1.5
  is "$(cat "$HOME/notes")" 'Much has changed in Atlas | 6 agent commits you have not confirmed yet.'
  xdotool windowfocus "$box" key Escape; sleep .3
  # The menu of the panel icon has the settings.
  id=$(gdbus call --session -d io.codepick.Tray -o /Menu -m com.canonical.dbusmenu.GetLayout 0 2 '[]' | grep -oP "\((?:int32 )?\K\d+(?=, \{[^}]*Settings)" | tail -1)
  gdbus call --session -d io.codepick.Tray -o /Menu -m com.canonical.dbusmenu.Event "$id" clicked '<0>' 0 >/dev/null
  timeout 8 xdotool search --sync --onlyvisible --name '^Settings$' >/dev/null
  kill "$tray" "$service"
  # An old note, and switched off nothing is said.
  sql "DELETE FROM notices WHERE kind!='since'"
  sql "INSERT OR REPLACE INTO projects(path,note,updated) VALUES('$app','Ship it',strftime('%s','now')-20*86400)"
  sql "INSERT OR REPLACE INTO settings VALUES('notify_review','0')"
  [[ $("$pick" --due) == *"Is your note on Atlas still right?"*"“Ship it”"*"'--edit'"* ]]
  is "$("$pick" --due)" "@a(sssss) []"
  sql "DELETE FROM notices WHERE kind!='since'"; sql "INSERT OR REPLACE INTO settings VALUES('notify','0')"
  is "$("$pick" --due)" ""
}
export agent
export tmp
tools
projects
declare -f > "$tmp/functions" # xvfb-run may use a shell that drops exported functions
# One after the other: both use the same project and settings.
dbus-run-session -- xvfb-run -a -n 170 -s '-screen 0 1280x900x24' bash -euo pipefail -c '. "$tmp/functions"; gui'
dbus-run-session -- xvfb-run -a -n 190 -s '-screen 0 1280x900x24' bash -euo pipefail -c '. "$tmp/functions"; notices'
echo 'Settings and notifications OK'
