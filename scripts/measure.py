#!/usr/bin/env python3
"""Measure final linked artifacts, using an independent, path-dependent consumer.

Build the workspace first. The experiment uses a temporary package and only
locked, locally available dependencies. No global Cargo configuration changes.
"""
import argparse
import gzip
import json
import os
import re
import sys
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
TARGET = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve()
HOST = ROOT / "crates/cellweft"
CORE = ROOT / "crates/core"

PACKAGE = """
[package]
name = "cw-consumer"
version = "0.0.0"
edition = "2024"
publish = false

[workspace]

[features]
headless = ["dep:cellweft-core", "dep:serde_json"]
host = ["dep:cellweft"]
clipboard = ["host", "cellweft/clipboard"]

[dependencies]
cellweft = {{ path = {host}, optional = true, default-features = false }}
cellweft-core = {{ path = {core}, optional = true }}
serde_json = {{ version = "1", optional = true }}

[profile.release]
lto = "thin"
strip = true
"""

# Embed distinct captions and IDs in each artifact. This measures the cost of
# additional fields, not one unchanged executable with a runtime switch.
SOURCE = r'''
#[cfg(any(feature="headless", feature="desktop"))]
use cellweft_core::*;
#[cfg(feature="host")]
use cellweft::*;

#[cfg(any(feature="headless", feature="host", feature="desktop"))]
fn app() -> Session {
    let mut fields = vec![
        Field::text("name", "标签", "晴", 20),
        Field::choice("lang", "语言", "zh", [("zh","中文"),("en","英语")]),
        Field::stepper("limit", "容量", 3, 1, 10, "份"),
        Field::switch("autosave", "自动保存", true),
        Field::button("check", "检查"),
    ];
    let extra: &[(&str, &str)] = &[
        // MORE
    ];
    for (id, label) in extra { fields.push(Field::switch(id, label, false)); }
    Session::new("probe","标记管理", fields).unwrap()
}

#[cfg(feature="host")]
fn main() { cellweft::run(app()).unwrap(); }

#[cfg(feature="desktop")]
fn main() { cellweft_egui::run(app(), None).unwrap(); }

#[cfg(feature="headless")]
fn main() {
    let mut state = app();
    if let Some(request) = std::env::args().nth(1) {
        let intent: Intent = serde_json::from_str(&request).unwrap();
        let _ = state.send(intent).unwrap();
    }
    println!("{}", serde_json::to_string(&state.screen(0)).unwrap());
}

#[cfg(not(any(feature="headless", feature="host", feature="desktop")))]
fn main() { println!("标记管理"); }
'''


def source(count):
    extra = "\n".join(f'        ("opt-{i:03}", "额外选项 {i:03}"),' for i in range(5, count))
    return SOURCE.replace("        // MORE", extra)


def run(cwd, *args):
    return subprocess.check_output(args, cwd=cwd, env={**os.environ, "CARGO_TARGET_DIR": str(TARGET)})


def site_sizes(directory):
    """One page, one copy of each static asset, independent gzip streams."""
    assets = [p.read_bytes() for p in directory.iterdir() if p.is_file()]
    return {
        "file_count": len(assets),
        "bytes": sum(map(len, assets)),
        "gzip_bytes": sum(len(gzip.compress(data, compresslevel=9, mtime=0)) for data in assets),
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--web", action="store_true", help="also build and bundle the independent consumer")
    parser.add_argument("--desktop", action="store_true", help="also link egui for 5, 100 and 1000 fields")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    results = {"compiler": run(ROOT, "rustc", "-Vv").decode().strip(), "sizes_bytes": {}}
    with tempfile.TemporaryDirectory(prefix="cw-consumer-") as tmp:
        project = Path(tmp)
        (project / "src").mkdir()
        cargo = PACKAGE.format(
            host=json.dumps(str(HOST), ensure_ascii=False), core=json.dumps(str(CORE), ensure_ascii=False)
        )
        if args.desktop:
            path = json.dumps(str(ROOT / "native/desktop"), ensure_ascii=False)
            cargo = cargo.replace("[features]", '[features]\ndesktop = ["dep:cellweft-core", "dep:cellweft-egui"]')
            cargo = cargo.replace("[dependencies]", f"[dependencies]\ncellweft-egui = {{ path = {path}, optional = true }}")
        else:
            cargo = cargo.replace("[features]", "[features]\ndesktop = []")
        (project / "Cargo.toml").write_text(cargo, encoding="utf-8")
        shutil.copy(ROOT / "Cargo.lock", project)
        main_rs = project / "src/main.rs"
        main_rs.write_text(source(5), encoding="utf-8")
        # Prune unused workspace members and add the temporary binary.
        run(project, "cargo", "metadata", "--offline", "--format-version=1")
        exe = TARGET / "release" / ("cw-consumer.exe" if os.name == "nt" else "cw-consumer")
        common_assets = None
        cases = [("", 0), ("headless", 5), ("host", 5)]
        for count in (5, 100, 1000):
            cases.append(("clipboard", count))
            if args.desktop:
                cases.append(("desktop", count))
        current_count = 5
        for feature, count in cases:
            if count > current_count:
                main_rs.write_text(source(count), encoding="utf-8")
                current_count = count
            flags = ["--features", feature] if feature else []
            run(project, "cargo", "build", "--release", "--locked", "--offline", *flags)
            tag = (feature or "empty") + "-" + str(count)
            results["sizes_bytes"][tag] = exe.stat().st_size
            if sys.platform == "darwin" and shutil.which("size"):
                segments = run(project, "size", "-m", exe).decode()
                totals = sum(int(x) for x in re.findall(r"Section \S+: (\d+)", segments))
                results.setdefault("macho_section_bytes", {})[tag] = totals
            if feature == "headless":
                screen = json.loads(run(project, exe, '{"op":"field","id":"limit","action":{"type":"increase"}}'))
                assert screen["form"]["nodes"][2]["control"]["value"] == 4
            elif feature in ("host", "clipboard"):
                screen = json.loads(run(project, exe, "--snapshot", "--memory"))
                assert len(screen["form"]["nodes"]) == count
                data = subprocess.check_output([exe, "--memory", "--linear"], input=b"go limit\n+\nsave\nq\n")
                assert "4 份" in data.decode()
            if args.web and feature == "clipboard":
                run(project, "cargo", "build", "--release", "--locked", "--offline", "--target",
                    "wasm32-unknown-unknown", "--config", 'profile.release.strip="none"', *flags)
                wasm = TARGET / "wasm32-unknown-unknown/release/cw-consumer.wasm"
                site = project / "site"
                run(project, ROOT / "scripts/bundle-web.sh", wasm, site, project / "Cargo.lock")
                assert (site / "index.html").is_file() and (site / "host.js").is_file()
                assets = {p.name: p.read_bytes() for p in site.iterdir()
                          if p.name not in ("cellweft.js", "cellweft_bg.wasm")}
                if common_assets is not None and assets != common_assets:
                    raise RuntimeError("Web host files changed during the experiment, rerun on a stable tree")
                common_assets = assets
                data = (site / "cellweft_bg.wasm").read_bytes()
                results["sizes_bytes"]["wasm-" + str(count)] = len(data)
                results["sizes_bytes"]["wasm-gzip-" + str(count)] = len(gzip.compress(data, compresslevel=9, mtime=0))
                results.setdefault("site", {})[str(count)] = site_sizes(site)
    text = json.dumps(results, indent=2, ensure_ascii=False)
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(text + "\n", encoding="utf-8")
    print(text)


if __name__ == "__main__":
    main()
