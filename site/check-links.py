#!/usr/bin/env python3
"""Stops if a page of the built documentation links to a page, file or heading that is not there."""
import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit


class Page(HTMLParser):
    def __init__(self, text):
        super().__init__()
        self.ids, self.links = set(), []
        self.feed(text)

    def handle_starttag(self, _, attrs):
        for name, value in attrs:
            if name == "id":
                self.ids.add(value)
            elif name in ("href", "src") and value:
                self.links.append(value)


root = Path(sys.argv[1]).resolve()
# 404.html is served at any address and uses absolute ones.
pages = {p: Page(p.read_text("utf-8")) for p in root.rglob("*.html") if p.name not in ("404.html", "toc.html")}
if not pages:
    sys.exit(f"no pages in {root}")
broken = []
for path, page in pages.items():
    for link in page.links:
        parts = urlsplit(link)
        if parts.scheme or parts.netloc:
            continue
        target = (path.parent / unquote(parts.path)).resolve() if parts.path else path
        if target.is_dir():
            target /= "index.html"
        anchor = unquote(parts.fragment)
        if not target.exists() or (anchor and target in pages and anchor not in pages[target].ids):
            broken.append(f"{path.relative_to(root)}: {link}")
print("\n".join(sorted(set(broken))) or f"{len(pages)} pages, all links lead somewhere")
sys.exit(bool(broken))
