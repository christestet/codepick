#!/usr/bin/env python3
"""Read one project's local work context. No network, shell or file contents."""
import json
import os
from pathlib import Path
import resource
import signal
import sqlite3
import subprocess
import sys
import time
from urllib.parse import urlparse, unquote

def local(value):
    if isinstance(value, dict):
        return Path(value["path"]) if value.get("scheme") == "file" else None
    if isinstance(value, str):
        u = urlparse(value)
        if u.scheme == "file" and not u.netloc:
            return Path(unquote(u.path))
    return None

def inside(root, file):
    if file and file.is_absolute() and file.is_file():
        resolved = file.resolve()
        if resolved.is_relative_to(root) and ".git" not in resolved.relative_to(root).parts:
            return resolved
    return None

def history(project, root, profile):
    base = Path(os.environ.get("XDG_CONFIG_HOME") or Path.home()/".config")
    profiles = ["Code","Code - OSS","Code - Insiders","VSCodium","Cursor","Windsurf"]
    pref = dict(zip(["code","code-oss","code-insiders","codium","cursor","windsurf"],profiles)).get(profile)
    if pref:
        profiles.remove(pref)
        profiles.insert(0,pref)
    for app in profiles:
        folder = base/app/"User/workspaceStorage"
        if not folder.is_dir():
            continue
        for item in sorted(folder.glob("*/workspace.json"), key=lambda f:f.stat().st_mtime,reverse=True)[:500]:
            try:
                if item.stat().st_size>32768:
                    continue
                meta=json.loads(item.read_bytes())
                ws=local(meta.get("folder") or meta.get("workspace"))
                if not ws or ws.resolve()!=project:
                    continue
                dbfile=item.parent/"state.vscdb"
                db=sqlite3.connect(dbfile.absolute().as_uri()+"?mode=ro&immutable=1",uri=True)
                try:
                    db.setlimit(sqlite3.SQLITE_LIMIT_LENGTH,4_000_000)
                    values=dict(db.execute("SELECT key,value FROM ItemTable WHERE key IN ('history.entries','memento/workbench.editors.files.textFileEditor')"))
                finally:
                    db.close()
                views=dict(json.loads(values.get("memento/workbench.editors.files.textFileEditor","{}")).get("textEditorViewState",[]))
                for row in json.loads(values.get("history.entries","[]"))[:80]:
                    path=inside(root,local(row.get("editor",{}).get("resource")))
                    if not path:
                        continue
                    line=0
                    for group in views.get(path.as_uri(),{}).values():
                        cursors=group.get("cursorState",[])
                        if cursors:
                            line=int(cursors[0].get("position",{}).get("lineNumber",0))
                            break
                    return path, max(0,min(line,10000000)), "VS Code" if app=="Code" else app, dbfile.stat().st_mtime
            except (OSError,ValueError,TypeError,AttributeError,sqlite3.Error,KeyError,RuntimeError):
                continue
    return None,0,"",0

def git(root,*args):
    env={k:v for k,v in os.environ.items() if not k.startswith("GIT_")}
    env.update(GIT_OPTIONAL_LOCKS="0",GIT_TERMINAL_PROMPT="0",GIT_NO_LAZY_FETCH="1")
    return subprocess.check_output(["git","--no-pager","-c","core.fsmonitor=false","-c","core.untrackedCache=false",*args],
         cwd=root,env=env,stderr=subprocess.DEVNULL,timeout=.75).decode(errors="replace")

def context(project,editor):
    project=project.resolve()
    root=project if project.is_dir() else project.parent
    file,line,source,seen=history(project,root,editor)
    summary=[]
    commit=""
    try:
        top=Path(git(root,"rev-parse","--show-toplevel").rstrip("\n"))
        changes=git(root,"status","--porcelain=v1","-z","--branch","--ignore-submodules=all","--untracked-files=normal","--",".").split("\0")
        branch=changes.pop(0).removeprefix("## ").split("...")[0]
        if branch:
            summary.append(branch)
        dirty=[]
        pending=iter(changes)
        for record in pending:
            if len(record)<4:
                continue
            if 'R' in record[:2] or 'C' in record[:2]:
                next(pending,None)
            dirty.append(top/record[3:])
        summary.append(f"{len(dirty)} Änderungen" if len(dirty)!=1 else "1 Änderung")
        if not file or editor not in ("code","code-oss","code-insiders","codium","cursor","windsurf"):
            files=[p for p in (inside(root,p) for p in dirty[:200]) if p]
            if files:
                latest=max(files,key=lambda p:p.stat().st_mtime)
                if not file or latest.stat().st_mtime>seen:
                    file,source,line,seen=latest,"Geändert",0,latest.stat().st_mtime
        commit=git(root,"log","-1","--format=%s","--",".").strip()[:160]
    except (OSError,subprocess.SubprocessError,RuntimeError):
        pass
    if commit:
        summary.append("Commit: "+commit)
    title=""
    if file:
        stamp=time.strftime("%d.%m. %H:%M" if time.localtime(seen).tm_year==time.localtime().tm_year else "%d.%m.%Y",time.localtime(seen))
        title=f"{file.relative_to(root)}"+(f"  ·  Zeile {line}" if line else "")+f"   ·   {source} {stamp}"
    return {"title":title,"summary":"   ·   ".join(summary),"file":str(file or ""),"line":line}

if __name__=="__main__":
    resource.setrlimit(resource.RLIMIT_AS,(192*1024**2,192*1024**2))
    signal.alarm(4)
    print(json.dumps(context(Path(sys.argv[1]),sys.argv[2])))

