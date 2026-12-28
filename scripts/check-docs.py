#!/usr/bin/env python3
"""Check relative links and heading references in the published guides offline."""
from pathlib import Path
import re
import sys
from unicodedata import category
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]


def slug(heading):
    text = re.sub(r"[*\x60\[\]]", "", heading).lower()
    return "".join("-" if c == " " else c for c in text
                   if c in "-_ " or category(c)[0] in "LN")


def headings(path):
    return {slug(text) for text in re.findall(
        r"^#+ +(.+?)\s*$", path.read_text(encoding="utf-8"), re.M
    )}


def main():
    sources = [*ROOT.glob("*.md"), *(ROOT / "docs").glob("*.md"),
               *(ROOT / "integration").rglob("*.md")]
    checked = 0
    errors = []
    for source in sorted(sources):
        if {"target", "node_modules", "dist"}.intersection(source.relative_to(ROOT).parts):
            continue
        content = re.sub(r"\x60{3}[\s\S]*?\x60{3}", "", source.read_text(encoding="utf-8"))
        for link in re.findall(r"!?\[[^\n\]]*?\]\(([^)\n]+)\)", content):
            url = urlsplit(link)
            if url.scheme in {"http", "https", "mailto", "tel"}:
                continue
            target = (source.parent / unquote(url.path)).resolve() if url.path else source
            context = f"{source.relative_to(ROOT)}: {link}"
            if not target.is_relative_to(ROOT) or not target.exists():
                errors.append(f"Missing local target in {context}")
            elif url.fragment and target.is_file() and target.suffix == ".md":
                if unquote(url.fragment) not in headings(target):
                    errors.append(f"Missing section in {context}")
            checked += 1
    if errors:
        sys.exit("\n".join(errors))
    print(f"Checked {checked} local documentation links and fragments")


if __name__ == "__main__":
    main()
