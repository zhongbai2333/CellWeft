"""Bundle shelf-check for direct, offline file:// use. Run after bundle-web.sh."""
import argparse
import base64
from pathlib import Path


def encode(path):
    return base64.b64encode(path.read_bytes()).decode("ascii")


def once(text, needle, replacement):
    if text.count(needle) != 1:
        raise ValueError(f"Unexpected web template. Check {needle!r} before packaging.")
    return text.replace(needle, replacement)


def build(site):
    html = (site / "index.html").read_text(encoding="utf8")
    css = (site / "styles.css").read_text(encoding="utf8")
    host = (site / "host.js").read_text(encoding="utf8")
    for name in ("cellweft.js", "grid.js"):
        url = "data:text/javascript;base64," + encode(site / name)
        host = once(host, f"from './{name}'", f"from '{url}'")
    wasm = encode(site / "cellweft_bg.wasm")
    host = once(
        host, "await init();",
        "await init({module_or_path:Uint8Array.from(atob('" + wasm + "'), c=>c.charCodeAt(0))});",
    )
    if "</script" in host.lower() or "</style" in css.lower():
        raise ValueError("Unexpected closing tag in source")
    html = once(html, '<link rel="stylesheet" href="./styles.css">', f"<style>{css}</style>")
    html = once(html, '<script type="module" src="./host.js"></script>',
                f'<script type="module">{host}</script>')
    if '<body data-navigation="history">' not in html:
        html = once(html, "<body>", '<body data-navigation="history">')
    return once(html, "<title>CellWeft</title>", "<title>书目检索 · 离线样板</title>")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("site", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    page = build(args.site)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(page, encoding="utf8")
