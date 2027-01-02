#!/usr/bin/env python3
"""Prints the parts of both programs as a CycloneDX SBOM.

Usage: sbom.py TARGET, such as aarch64-apple-darwin"""
import json
import re
import sys
from datetime import datetime, timezone
from pathlib import Path

from linked import PROGRAMS, linked

target = sys.argv[1]
packages, uses = linked(target)
# By hand, as the Python of macOS cannot read TOML.
entry = re.compile(r'name = "(.+)"\nversion = "(.+)"\nsource = ".+"\nchecksum = "(.+)"')
checksums = {(name, number): checksum for name, number, checksum in entry.findall(Path("Cargo.lock").read_text(encoding="utf-8"))}


def reference(package):
    return f"pkg:cargo/{package['name']}@{package['version']}"


def component(package):
    part = {
        "type": "application" if package["name"] in PROGRAMS else "library",
        "bom-ref": reference(package),
        "name": package["name"],
        "version": package["version"],
        "purl": reference(package),
    }
    if package["license"]:
        # Older ones write a slash for "or".
        part["licenses"] = [{"expression": re.sub(r"\s*/\s*", " OR ", package["license"])}]
    if checksum := checksums.get((package["name"], package["version"])):
        part["hashes"] = [{"alg": "SHA-256", "content": checksum}]
    if package["repository"]:
        part["externalReferences"] = [{"type": "vcs", "url": package["repository"]}]
    return part


def brought(package):
    """Sources in C that a library brings along, as they have weaknesses of their own."""
    folder = Path(package["manifest_path"]).parent
    if package["name"] == "libsqlite3-sys":
        source = (folder / "sqlcipher/sqlite3.c").read_text(encoding="utf-8", errors="replace")
        sqlite = re.search(r'#define SQLITE_VERSION\s+"([\d.]+)"', source)[1]
        cipher = re.search(r"#define CIPHER_VERSION_NUMBER (\S+)", source)[1]
        yield "sqlcipher", cipher, f"pkg:github/sqlcipher/sqlcipher@v{cipher}", "BSD-3-Clause", None
        yield "sqlite", sqlite, f"pkg:generic/sqlite@{sqlite}", "blessing", f"cpe:2.3:a:sqlite:sqlite:{sqlite}:*:*:*:*:*:*:*"
    if package["name"] == "openssl-src":
        version = package["version"].split("+")[1]
        yield "openssl", version, f"pkg:generic/openssl@{version}", "Apache-2.0", f"cpe:2.3:a:openssl:openssl:{version}:*:*:*:*:*:*:*"


components, dependencies = [], []
for package in sorted(packages.values(), key=reference):
    components.append(component(package))
    needed = [reference(packages[used]) for used in uses[package["id"]]]
    for name, version, purl, license, cpe in brought(package):
        components.append({"type": "library", "bom-ref": purl, "name": name, "version": version, "purl": purl,
                           "licenses": [{"license": {"id": license}}], **({"cpe": cpe} if cpe else {})})
        needed.append(purl)
    dependencies.append({"ref": reference(package), "dependsOn": sorted(needed)})

version = next(p["version"] for p in packages.values() if p["name"] == PROGRAMS[0])
whole = f"pkg:github/christestet/codepick@v{version}"
programs = [reference(p) for p in packages.values() if p["name"] in PROGRAMS]
dependencies.append({"ref": whole, "dependsOn": sorted(programs)})
json.dump({
    "bomFormat": "CycloneDX",
    "specVersion": "1.6",
    "version": 1,
    "metadata": {
        "timestamp": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "authors": [{"name": "christestet"}],
        "component": {"type": "application", "bom-ref": whole, "name": "codepick", "version": version, "purl": whole,
                      "licenses": [{"license": {"id": "MIT"}}]},
        "properties": [{"name": "codepick:target", "value": target}],
    },
    "components": components,
    "dependencies": dependencies,
}, sys.stdout, indent=1)
print()
print(f"{len(components)} parts", file=sys.stderr)
