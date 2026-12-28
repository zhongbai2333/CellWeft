#!/usr/bin/env python3
"""Exercise notice generation for different target graphs. No cross compiler needed."""
from pathlib import Path
from tempfile import TemporaryDirectory
import notices


def generate(path, folder, target, flags=()):
    assert not notices.collect(path, notices.ROOT / folder, [target], flags)
    for name in ("LICENSE", "NOTICE"):
        assert (path / name).read_bytes() == (notices.ROOT / name).read_bytes()
    return (path / "THIRD-PARTY.txt").read_text(encoding="utf-8")


def main():
    with TemporaryDirectory() as tmp:
        base = Path(tmp)
        for target in ("aarch64-apple-darwin", "x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"):
            desktop = generate(base / ("desktop-" + target), "native", target,
                               ["--package=cellweft-egui"])
            terminal = generate(base / ("terminal-" + target), ".", target)
            for label in ("Noto Emoji Regular", "Ubuntu Light", "Hack Regular", "Emoji Icon Font"):
                assert label in desktop and label not in terminal, (target, label)
            assert "epaint_default_fonts " in desktop and "epaint_default_fonts " not in terminal
            assert "ratatui " in terminal and "crossterm " in terminal
        web = generate(base / "web", ".", "wasm32-unknown-unknown")
        assert "wasm-bindgen " in web
        assert "epaint_default_fonts " not in web and "crossterm " not in web
    print("Checked desktop, terminal and browser runtime attribution files")


if __name__ == "__main__":
    main()
