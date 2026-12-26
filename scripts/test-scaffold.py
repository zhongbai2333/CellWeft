#!/usr/bin/env python3
"""Exercise an independent consumer, including non-ASCII paths and spaces."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SCAFFOLD = ROOT / "scripts/new-app.py"


def main():
    env = os.environ.copy()
    target = Path(env.get("CARGO_TARGET_DIR", ROOT / "native/target")).resolve()
    env.update(CARGO_TARGET_DIR=str(target), CARGO_PROFILE_DEV_DEBUG="0")
    with tempfile.TemporaryDirectory(prefix="cellweft-") as scratch:
        parent = Path(scratch)
        if os.name == "posix":
            real = parent / "physical" / "folder"
            real.mkdir(parents=True)
            parent = parent / "alias"
            parent.symlink_to(real, target_is_directory=True)
        app = parent / "独立 应用"
        create = [sys.executable, str(SCAFFOLD), str(app), "--id"]
        for bad in ("", "42", "a/b", "Hello", "a" * 33, "build", "deps", "examples",
                    "incremental", "con", "nul", "lpt1", "com9"):
            assert subprocess.run([*create, bad], capture_output=True).returncode != 0
            assert not app.exists()
        subprocess.run([*create, "folio"], check=True)
        assert subprocess.run([*create, "other"], capture_output=True).returncode != 0
        for name in ("native/android/app/src/main/AndroidManifest.xml",
                     "native/android/app/src/main/res/xml/data_extraction_rules.xml",
                     "native/android/gradle/wrapper/gradle-wrapper.jar",
                     "native/ios/CellWeftDemo.xcodeproj/project.pbxproj", "cw"):
            assert (app / name).is_file(), name
        assert 'dev.cellweft.appfolio' in (app / "native/android/app/build.gradle").read_text()
        assert 'dev.cellweft.appfolio' in (app / "native/ios/CellWeftDemo.xcodeproj/project.pbxproj").read_text()
        assert 'dev.cellweft.appfolio' in (app / "src/desktop.rs").read_text()

        def run(*args):
            try:
                return subprocess.check_output(args, cwd=app, env=env)
            except subprocess.CalledProcessError as error:
                print(error.output.decode(errors="replace"), file=sys.stderr)
                raise

        run("cargo", "fmt", "--", "--check")
        if os.name == "posix":
            data = run("./cw", "terminal", "--memory", "--snapshot")
        else:
            data = run("cargo", "run", "--bin", "folio", "--", "--memory", "--snapshot")
        screen = json.loads(data)
        assert screen["id"] == "folio" and screen["brand"] == "folio"
        assert screen["layout"]["columns"] == 2
        assert [f["id"] for f in screen["form"]["nodes"]] == ["scale", "wrap", "label", "align"]
        for mode in ("desktop", "mobile"):
            run("cargo", "check", "--locked", "--no-default-features", "--features", mode)
        # Exercise packaging preflight without requiring a cross linker or a display.
        output = app / "dist"
        output.mkdir()
        sentinel = output / "folio"
        sentinel.write_text("existing", encoding="utf-8")
        if os.name == "posix":
            packager = ["./cw", "package"]
            assert b"--memory" in run("./cw", "desktop", "--help")
        else:
            packager = [sys.executable, str(ROOT / "scripts/package-desktop.py"), "--project", "."]
        run(*packager, "--help")
        collision = subprocess.run([*packager, "--target", "x86_64-unknown-linux-gnu"],
                                   cwd=app, env=env, capture_output=True)
        assert collision.returncode == 2 and b"folio" in collision.stderr, collision.stderr
        assert sentinel.read_text(encoding="utf-8") == "existing"
        for mode in ("terminal", "desktop", "mobile"):
            names = run("cargo", "tree", "--locked", "--no-default-features", "--features", mode,
                        "--edges", "normal", "--prefix", "none").decode()
            packages = {line.split()[0] for line in names.splitlines() if line}
            assert ("eframe" in packages) == (mode == "desktop")
            assert ("crossterm" in packages) == (mode == "terminal")
            assert ("cellweft-bridge" in packages) == (mode == "mobile")

        # Compile the public snippets verbatim in the same user project.
        examples = app / "examples"
        examples.mkdir()
        for filename in ("README.md", "docs/GUIDE.md"):
            doc = (ROOT / filename).read_text(encoding="utf-8")
            snippets = re.findall(r"```rust\n(.*?)\n```", doc, flags=re.DOTALL)
            assert snippets, filename
            for index, source in enumerate(snippets):
                name = Path(filename).stem.lower() + str(index)
                if "pub fn page()" in source:
                    source += "\nfn main() { cellweft::run(page()).unwrap(); }"
                (examples / f"{name}.rs").write_text(source + "\n", encoding="utf-8")
                data = run("cargo", "run", "--locked", "--example", name, "--", "--memory", "--snapshot")
                assert json.loads(data)["form"]["nodes"], name
    print("passed consumer generation, layout, build, dependency isolation and public snippets")


if __name__ == "__main__":
    main()
