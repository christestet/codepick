#!/usr/bin/env python3
"""Derive the next SemVer from Conventional Commits, update the changelog, commit and tag."""
import argparse
import datetime
from pathlib import Path
import re
import subprocess
import sys

root = Path(__file__).resolve().parent
SECTIONS = {"feat": "Added", "fix": "Fixed", "perf": "Faster"}


def git(*args):
    return subprocess.check_output(["git", *args], cwd=root, text=True).strip()


def parse(message):
    head = re.match(r"(\w+)(?:\(([^)]*)\))?(!)?: (.+)", message)
    if not head:
        return None
    kind, scope, bang, subject = head.groups()
    return kind, scope, bool(bang) or "\nBREAKING CHANGE:" in message, subject


def bump(version, commits):
    major, minor, patch = map(int, version.split("."))
    breaking = any(c[2] for c in commits)
    if breaking and major:
        return f"{major + 1}.0.0"
    if breaking or any(c[0] == "feat" for c in commits):
        return f"{major}.{minor + 1}.0"
    return f"{major}.{minor}.{patch + 1}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--notes", metavar="VERSION", help="print the changelog of one version")
    args = parser.parse_args()
    if args.notes:
        text = (root / "CHANGELOG.md").read_text()
        found = re.search(rf"(?ms)^## {re.escape(args.notes)} .*?\n(.*?)(?=^## |\Z)", text)
        sys.exit("Unknown version") if not found else print(found[1].strip())
        return
    tag = git("describe", "--tags", "--abbrev=0", "--match", "v[0-9]*")
    log = git("log", "--format=%B%x00", f"{tag}..HEAD").split("\0")
    commits = [c for c in (parse(m.strip()) for m in log) if c]
    if not commits:
        sys.exit(f"Nothing new since {tag}")
    version = bump(tag[1:], commits)
    notes = [f"## {version} ({datetime.date.today()})", ""]
    if any(c[2] for c in commits):
        notes += ["### Breaking", "", *(f"- {c[3]}" for c in commits if c[2]), ""]
    for kind, title in SECTIONS.items():
        found = [f"- {'**' + c[1] + ':** ' if c[1] else ''}{c[3]}" for c in commits if c[0] == kind]
        if found:
            notes += [f"### {title}", "", *found, ""]
    text = "\n".join(notes)
    print(text)
    if args.dry_run:
        return
    if git("status", "--porcelain"):
        sys.exit("Commit all changes first")
    manifest = root / "package.blood"
    source, count = re.subn(r'version: "[^"]*"', f'version: "{version}"', manifest.read_text())
    if count != 1:
        sys.exit("package.blood needs exactly one version")
    manifest.write_text(source)
    changelog = root / "CHANGELOG.md"
    title = "# Changelog\n\n"
    old = changelog.read_text().removeprefix(title) if changelog.exists() else ""
    changelog.write_text(title + text + ("\n" + old if old else ""))
    git("add", "package.blood", "CHANGELOG.md")
    git("commit", "-m", f"chore(release): {version}")
    git("tag", "-a", f"v{version}", "-m", f"Codepick {version}")
    print(f"v{version} created. Publish it with: git push --follow-tags")


if __name__ == "__main__":
    main()
