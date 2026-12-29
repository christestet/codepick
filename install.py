#!/usr/bin/env python3
"""Install locally or refresh an opt-in XDG application index."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

home = Path.home()
apps = Path(os.getenv("XDG_DATA_HOME") or home / ".local/share") / "applications"
dest = home / ".local/lib/codepick"
link = home / ".local/bin/codepick"
parser = argparse.ArgumentParser()
parser.add_argument("--index", action="store_true", help="Export local projects to desktop search")
parser.add_argument("--clear-index", action="store_true")
parser.add_argument("--tray", action="store_true", help="Start the panel icon and enable it at login")
parser.add_argument("--no-tray", action="store_true", help="Disable the panel icon at login")
args = parser.parse_args()


def desktop(path, title, command, extra=""):
    title = " ".join(title.split()).replace("\\", "\\\\")
    data = f"""[Desktop Entry]
Type=Application
Name={title}
Exec={command}
Icon={dest / 'codepick.svg'}
Terminal=false
Categories=Development;
Keywords=VSCode;Projects;Agents;Terminal;
Keywords[de]=VSCode;Projekte;Agenten;Terminal;
{extra}X-Codepick=true
"""
    if path.exists() and "X-Codepick=true" not in path.read_text().splitlines():
        raise SystemExit(f"Unmanaged file: {path}")
    with tempfile.NamedTemporaryFile(mode="w", dir=path.parent, delete=False) as temp:
        temp.write(data)
    os.replace(temp.name, path)


def quote(value):
    # Desktop Entry applies string escapes before argument unquoting.
    if any(ord(c) < 32 for c in value):
        raise ValueError("Invalid control character")
    value = "".join("\\" + c if c in '\\"$\x60' else c for c in value)
    return '"' + value.replace("\\", "\\\\").replace("%", "%%") + '"'


apps.mkdir(parents=True, exist_ok=True)
if not args.clear_index:
    dest.mkdir(parents=True, exist_ok=True)
    link.parent.mkdir(parents=True, exist_ok=True)
    if os.path.lexists(link) and link.resolve() != dest / "codepick":
        raise SystemExit(f"Already exists: {link}")
    for name in ("codepick", "resume.py", "vsc-recent-projects", "codepick-core", "codepick-tray", "style.css", "codepick.svg"):
        source = Path(__file__).resolve().parent / "build" / name
        with tempfile.NamedTemporaryFile(dir=dest, delete=False) as temp:
            temp.write(source.read_bytes())
        os.chmod(temp.name, 0o644 if '.' in name else 0o755)
        os.replace(temp.name, dest / name)
    catalogs = Path(__file__).resolve().parent / "build/locale"
    shutil.copytree(catalogs, dest / "locale", dirs_exist_ok=True)
    if not link.exists():
        link.symlink_to(dest / "codepick")
    desktop(apps / "io.codepick.Launcher.desktop", "Codepick", quote(str(link)),
            "Comment=Open projects and see where they stand\nComment[de]=Projekte öffnen und ihren Stand sehen\nX-GNOME-UsesNotifications=true\n")
    print(link)
    autostart = Path(os.getenv("XDG_CONFIG_HOME") or home / ".config") / "autostart/io.codepick.Tray.desktop"
    if args.no_tray:
        if autostart.exists() and "X-Codepick=true" in autostart.read_text().splitlines():
            autostart.unlink()
    elif args.tray:
        tray = dest / "codepick-tray"
        subprocess.run([tray, "--check"], check=True)
        autostart.parent.mkdir(parents=True, exist_ok=True)
        desktop(autostart, "Codepick Tray", quote(str(tray)))
        subprocess.Popen([tray], start_new_session=True, stdin=subprocess.DEVNULL,
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

if args.index or args.clear_index:
    keep = set()
    if not args.clear_index:
        paths = subprocess.check_output([dest / "codepick", "--catalog"]).decode().split("\0")
        for path in paths:
            if not os.path.isabs(path) or not os.path.exists(path) or any(ord(c) < 32 for c in path):
                continue
            key = hashlib.sha256(path.encode()).hexdigest()[:24]
            out = apps / f"io.codepick.Project-{key}.desktop"
            desktop(out, Path(path).name + " · " + Path(path).parent.name, quote(str(link)) + " --open " + quote(path))
            keep.add(out)
    for old in apps.glob("io.codepick.Project-*.desktop"):
        if old not in keep and "X-Codepick=true" in old.read_text().splitlines():
            old.unlink()
    print(len(keep), "projects indexed")



