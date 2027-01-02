#!/usr/bin/env python3
"""Prints every library that is linked into codepick-desktop, with its license.

Usage: notices.py TARGET, such as aarch64-apple-darwin"""
import json
import subprocess
import sys
from pathlib import Path

command = ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", sys.argv[1]]
data = json.loads(subprocess.run(command, check=True, capture_output=True, text=True).stdout)
packages = {package["id"]: package for package in data["packages"]}
nodes = {node["id"]: node for node in data["resolve"]["nodes"]}

# Some bring the sources of another project, whose license is not at their top.
BROUGHT = {"libsqlite3-sys": ["sqlcipher/LICENSE"], "openssl-src": ["openssl/LICENSE.txt"]}

# Only what ends up in the program, not what builds or tests it.
linked, waiting = set(), [i for i, p in packages.items() if p["name"] == "codepick-desktop"]
while waiting:
    current = waiting.pop()
    if current in linked:
        continue
    linked.add(current)
    for dependency in nodes[current]["deps"]:
        if any(kind["kind"] is None for kind in dependency["dep_kinds"]):
            waiting.append(dependency["pkg"])
        # A build dependency by its kind, but it is what gets linked.
        elif packages[dependency["pkg"]]["name"] == "openssl-src":
            waiting.append(dependency["pkg"])

libraries = [packages[i] for i in linked if packages[i]["source"]]
print("Codepick contains the following projects.")
for library in sorted(libraries, key=lambda library: (library["name"], library["version"])):
    if not (library["license"] or library["license_file"]):
        sys.exit(f"{library['name']} names no license")
    print(f"\n==== {library['name']} {library['version']} ({library['license']}) ====")
    print(library["repository"] or f"https://crates.io/crates/{library['name']}")
    folder = Path(library["manifest_path"]).parent
    for name in BROUGHT.get(library["name"], []):
        print(f"\n{(folder / name).read_text(errors='replace').strip()}")
    for file in sorted(folder.iterdir()):
        if file.is_file() and file.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")):
            print(f"\n{file.read_text(errors='replace').strip()}")
print(f"{len(libraries)} libraries", file=sys.stderr)
