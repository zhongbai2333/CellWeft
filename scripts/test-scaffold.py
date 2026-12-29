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
        assert subprocess.run([*create, "folio", "--features", "imaginary"], capture_output=True).returncode != 0
        assert not app.exists()
        subprocess.run([*create, "folio"], check=True)
        assert subprocess.run([*create, "other"], capture_output=True).returncode != 0
        for name in ("native/android/app/src/main/AndroidManifest.xml",
                     "native/android/app/src/main/res/xml/data_extraction_rules.xml",
                     "native/android/gradle/wrapper/gradle-wrapper.jar",
                     "native/ios/CellWeftDemo.xcodeproj/project.pbxproj", "cw",
                     "native/android/gradle/wrapper/NOTICE", "third-party/CellWeft/LICENSE",
                     "third-party/CellWeft/NOTICE"):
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
        assert screen["page_layout"]["kind"] == "workspace"
        if os.name == "posix":
            scene = json.loads(run("./cw", "scene", "190x40"))
            assert scene["cols"] == 190 and scene["panes"]["navigation"] and scene["panes"]["preview"]
            assert "阅读预览" in run("./cw", "render", "190x40").decode()
            compact = json.loads(run("./cw", "scene", "36x32", "--touch"))
            assert not compact["panes"]["navigation"] and not compact["panes"]["preview"]
            table = run("./cw", "check-layout", "36x32", "190x40").decode().splitlines()
            assert len(table) == 5, table
            outline = run("./cw", "check-layout", "--touch", "--outline", "36x32", "190x40").decode()
            assert outline.count("  H1 ") == 2 and outline.count("  H2 ") >= 4, outline
            assert "焦点" in outline and "阅读预览" in outline, outline
            assert table[2].split()[0:5] == ["36x32", "触摸", "-", "34", "-"], table
            assert table[3].split()[0:3] == ["190x40", "键鼠", "22"], table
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
            help_text = run("./cw", "desktop", "--help")
            assert b"--memory" in help_text and b"--no-motion" in help_text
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
        for filename in ("README.md", "README.en.md", "docs/GUIDE.md", "docs/LAYOUT.md", "docs/COMPOSITION.md"):
            doc = (ROOT / filename).read_text(encoding="utf-8")
            snippets = re.findall(r"```rust\n(.*?)\n```", doc, flags=re.DOTALL)
            assert snippets, filename
            for index, source in enumerate(snippets):
                name = Path(filename).stem.lower().replace(".", "_") + str(index)
                if "pub fn page()" in source:
                    source += "\nfn main() { cellweft::run(page()).unwrap(); }"
                (examples / f"{name}.rs").write_text(source + "\n", encoding="utf-8")
                data = run("cargo", "run", "--locked", "--example", name, "--", "--memory", "--snapshot")
                assert json.loads(data)["form"]["nodes"], name
                if name == "layout0":
                    for width, columns, live, nav in (
                        (80, False, False, False), (81, True, False, False),
                        (121, True, False, False), (122, True, True, False),
                        (146, True, True, False), (147, True, True, True),
                    ):
                        frame = run("cargo", "run", "--locked", "--example", name, "--", "--memory",
                                    "--no-touch", "--scene", f"{width}x40")
                        detail = json.loads(frame)
                        regions = {node["id"]: node for node in detail["nodes"]}
                        assert (regions["field:indent"]["y"] == regions["field:title"]["y"]) == columns
                        assert bool(detail["panes"]["preview"]) == live, width
                        assert bool(detail["panes"]["navigation"]) == nav, width
        # Validate independently generated templates, not just examples
        # compiled with the framework workspace's unified feature set.
        minimal = parent / "compact"
        subprocess.run([sys.executable, str(SCAFFOLD), str(minimal), "--features", "widgets,art,overlays"], check=True)
        assert 'features = ["art", "overlays", "widgets"]' in (minimal / "Cargo.toml").read_text()
        assert 'features = ["full"]' not in (app / "Cargo.toml").read_text()
        assert "--at-ms" not in (minimal / "README.md").read_text(encoding="utf-8")
        app = minimal
        run("cargo", "generate-lockfile")
        run("cargo", "check", "--locked")
        tree = run("cargo", "tree", "--locked", "--edges", "features", "--invert", "cellweft-core")
        for name in ("art", "components", "widgets", "overlays"):
            assert f'cellweft-core feature "{name}"'.encode() in tree, tree
        assert b'cellweft-core feature "motion"' not in tree
        app = parent / "日志 导出"
        subprocess.run([sys.executable, str(SCAFFOLD), str(app), "--id", "journal",
                        "--template", "flow"], check=True)
        run("cargo", "fmt", "--", "--check")
        assert 'features = ["motion"]' in (app / "Cargo.toml").read_text()
        assert "CELLWEFT_WEB_NAVIGATION=history" in (app / "cw").read_text()
        assert 'buttons["field:open"]' in (app / "native/ios/UITests/CellWeftUITests.swift").read_text()
        out = json.loads(run("cargo", "run", "--bin", "journal", "--", "--memory", "--snapshot"))
        assert out["id"] == "journal" and out["page"] == "dock"
        assert [node["id"] for node in out["form"]["nodes"]] == ["open"], out["form"]
        program = target / "debug" / ("journal.exe" if os.name == "nt" else "journal")
        commands = ["run", "go advanced", "run", "go hours", "set 7", "back", "go export",
                    "run", "go return", "run", "tasks", "1", "2", "back", "history", "back", "q"]
        transcript = subprocess.check_output([program, "--memory", "--linear"], cwd=app,
                                             input="\n".join(commands) + "\n", encoding="utf-8", timeout=12)
        for required in ("昨夜记录", "日志 7 h", "取消", "任务管理", "最近任务记录"):
            assert required in transcript, (required, transcript)
        assert "\x1b" not in transcript
        assert b"cellweft-catalog" not in run("cargo", "tree", "--locked")
        for mode in ("desktop", "mobile"):
            run("cargo", "check", "--locked", "--no-default-features", "--features", mode)
        if os.name == "posix":
            run("./cw", "check-layout", "32x20", "160x44")
        app = parent / "交接单"
        subprocess.run([sys.executable, str(SCAFFOLD), str(app), "--id", "shift",
                        "--template", "layers"], check=True)
        run("cargo", "fmt", "--", "--check")
        assert 'features = ["motion", "overlays"]' in (app / "Cargo.toml").read_text()
        assert 'buttons["field:review"]' in (app / "native/ios/UITests/CellWeftUITests.swift").read_text()
        out = json.loads(run("cargo", "run", "--bin", "shift", "--", "--memory", "--snapshot"))
        assert out["id"] == "shift" and out["dialog"]["kind"] == "splash", out
        assert b"cellweft-catalog" not in run("cargo", "tree", "--locked")
        examples = app / "examples"
        examples.mkdir()
        book = (ROOT / "docs/OVERLAYS.md").read_text(encoding="utf-8")
        snippets = re.findall(r"```rust\n(.*?)\n```", book, flags=re.DOTALL)
        program = "\n".join(snippets) + """
fn main() {
    let mut app = page();
    start(&mut app);
    assert!(app.splash_visible());
    app.send(Intent::Back).unwrap();
    saved(&mut app);
    assert_eq!(app.notice().text, "草稿已保存");
    cellweft::run(app).unwrap();
}
"""
        (examples / "overlays.rs").write_text(program, encoding="utf-8")
        view = json.loads(run("cargo", "run", "--locked", "--example", "overlays",
                              "--", "--memory", "--scene", "80x25"))
        assert view["scope"] == "main" and view["flash"]["remaining_ms"] == 2800, view
        for mode in ("desktop", "mobile"):
            run("cargo", "check", "--locked", "--no-default-features", "--features", mode)
        app = parent / "观测站"
        subprocess.run([sys.executable, str(SCAFFOLD), str(app), "--id", "beacon",
                        "--template", "gallery"], check=True)
        run("cargo", "fmt", "--", "--check")
        assert "--at-ms" in (app / "README.md").read_text(encoding="utf-8")
        out = json.loads(run("cargo", "run", "--bin", "beacon", "--", "--memory", "--snapshot"))
        assert out["id"] == "beacon" and out["form"]["nodes"][0]["id"] == "view"
        assert b"cellweft-catalog" not in run("cargo", "tree", "--locked")
        for mode in ("desktop", "mobile"):
            run("cargo", "check", "--locked", "--no-default-features", "--features", mode)
        if os.name == "posix":
            frame = json.loads(run("./cw", "scene", "150x44", "--at-ms", "750"))
            assert frame["layers"] and frame["cols"] == 150
            still = json.loads(run("./cw", "scene", "150x44", "--at-ms", "750", "--no-motion"))
            assert not still.get("next_ms")
            run("./cw", "check-layout", "--at-ms", "750", "32x20", "160x44")
        examples = app / "examples"
        examples.mkdir()
        snippets = []
        for book in ("COMPONENTS", "INTERACTION", "NAVIGATION"):
            source = (ROOT / "docs" / (book + ".md")).read_text(encoding="utf-8")
            programs = re.findall(r"```rust\n(.*?)\n```", source, flags=re.DOTALL)
            assert programs, book
            snippets.extend(programs)
        for index, source in enumerate(snippets):
            name = "widget" + str(index)
            (examples / f"{name}.rs").write_text(source + "\n", encoding="utf-8")
            data = run("cargo", "run", "--locked", "--example", name, "--", "--memory", "--scene", "90x30")
            assert json.loads(data)["nodes"], name
    print("passed minimal, flow, layers and gallery apps, layout, dependency isolation and public snippets")


if __name__ == "__main__":
    main()
