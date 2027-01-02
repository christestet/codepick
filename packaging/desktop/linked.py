"""What ends up in the programs, for the license notices and the list of parts (SBOM)."""
import json
import re
import subprocess

PROGRAMS = ["codepick-desktop", "codepick-cli"]


def cargo(*arguments):
    return subprocess.run(["cargo", *arguments], check=True, capture_output=True, text=True, encoding="utf-8").stdout


def linked(target):
    """The packages linked for this target, by id, and the ids each of them uses."""
    data = json.loads(cargo("metadata", "--locked", "--format-version", "1", "--filter-platform", target))
    # Metadata mixes the features of all systems, the tree does not. What only builds or tests is left out.
    names = set()
    for program in PROGRAMS:
        tree = cargo("tree", "--locked", "-p", program, "--target", target, "-e", "normal,no-proc-macro",
                     "--prefix", "none", "-f", "{p}")
        names.update(re.findall(r"^(\S+) v(\S+)", tree, re.MULTILINE))
    # A build dependency by its kind, but its OpenSSL is what gets linked.
    if any(name == "openssl-sys" for name, _ in names):
        names.update((p["name"], p["version"]) for p in data["packages"] if p["name"] == "openssl-src")
    packages = {p["id"]: p for p in data["packages"] if (p["name"], p["version"]) in names}
    uses = {node["id"]: sorted(set(node["dependencies"]) & packages.keys())
            for node in data["resolve"]["nodes"] if node["id"] in packages}
    return packages, uses
