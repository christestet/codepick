#!/usr/bin/env python3
"""Stops if the documentation names keys or texts that the window does not have, or if the table
of keys in a guide lacks one. Keys come from actions.rs, texts from wording/."""
import re
import sys
from pathlib import Path

root = Path(__file__).resolve().parent.parent
source = root / "crates/desktop/src"
NAMES = {"Strg": "Ctrl", "Umschalt": "Shift", "comma": ",", "Komma": ",", "↑": "Up", "↓": "Down",
         "Escape": "Esc", "Pagedown": "PageDown", "Pageup": "PageUp"}
LANGUAGES = {
    "english": ("“([^”]+)”", "## Keys", ["README.md", "docs/index.md", "docs/install.md", "docs/guide.md"]),
    "german": ("„([^“]+)“", "## Tasten", ["README.de.md", "docs/index.de.md", "docs/install.de.md", "docs/guide.de.md"]),
}
# In quotes, but not from the window: what people ask in the READMEs, and a name of macOS.
OTHERS = {"What did I ask for last week?", "Why did I want it that way?", "Was wollte ich letzte Woche?",
          "Warum wollte ich das so?", "Programme", "Datenschutz & Sicherheit"}


def key(parts):
    return "+".join(NAMES.get(p, p) for p in (p if p in NAMES else p[:1].upper() + p[1:] for p in parts))


def bound():
    """Keys by the context they work in."""
    code = (source / "actions.rs").read_text("utf-8")
    constants = dict(re.findall(r'const (\w+): &str = secondary!\("([^"]+)"\)', code))
    found = {}
    for ctrl, plain, name, context in re.findall(
        r'KeyBinding::new\(\s*(?:secondary!\("([^"]+)"\)|"([^"]+)"|([A-Z_]+)),\s*\w+,\s*(\w+)', code
    ):
        ctrl = ctrl or constants.get(name, "")
        found.setdefault(context, set()).add(key((["ctrl"] if ctrl else []) + (ctrl or plain).split("-")))
    return found


def named(text):
    """Keys in a text, as <kbd>Ctrl</kbd> <kbd>B</kbd> or Ctrl+B."""
    keys = set()
    for run in re.findall(r"<kbd>[^<]+</kbd>(?:\s+<kbd>[^<]+</kbd>)*", text):
        parts = re.findall(r"<kbd>([^<]+)</kbd>", run)
        keys.update(map(key, [[p] for p in parts] if parts[0] in "↑↓" else [parts]))
    keys.update(key(k.split("+")) for k in re.findall(r"\b(?:Ctrl|Strg|Alt|Shift|Umschalt)\+[\w+]+", text))
    return keys


keys = bound()
everywhere = re.search(r'DEFAULT_SHORTCUT: &str = "([^"]+)"', (root / "crates/core/src/settings.rs").read_text("utf-8"))
window = keys["palette"] | keys["briefing"] | keys["None"]
# 1 to 9 come from a list; a lone Ctrl or ⌘ is about the key itself.
known = set().union(*keys.values()) | {key(everywhere[1].split("+")), "Ctrl", "⌘", "Ctrl+1", "9"}
wrong = []
for language, (quotes, heading, files) in LANGUAGES.items():
    wording = (source / f"wording/{language}.rs").read_text("utf-8")
    texts = set(re.findall(r'"((?:[^"\\]|\\.)*)"', wording)) | OTHERS
    for name in files:
        text = (root / name).read_text("utf-8")
        wrong += [f"{name}: no such key: {k}" for k in sorted(named(text) - known)]
        quoted = {" ".join(q.split()) for q in re.findall(quotes, text)}
        wrong += [f"{name}: no such text in the window: {q}" for q in sorted(quoted - texts)]
        if "guide" in name:
            table = text.split(f"\n{heading}\n")[1].split("\n#")[0]
            wrong += [f"{name}: missing under “{heading[3:]}”: {k}" for k in sorted(window - named(table))]
print("\n".join(wrong) or f"{len(known)} keys known, the documentation agrees with the window")
sys.exit(bool(wrong))
