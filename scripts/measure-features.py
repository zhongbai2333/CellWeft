#!/usr/bin/env python3
"""Measure independent consumers, including a full-feature build with no opt-in calls."""
import argparse
import gzip
import json
import os
from pathlib import Path
import shutil
import tempfile

from measure import HOST, ROOT, TARGET, run, site_sizes

SOURCE = r'''
use cellweft::prelude::*;

#[cfg(feature="components")]
struct Star;
#[cfg(feature="components")]
impl Widget for Star {
    fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
        let on = matches!(ctx.value(), Some(Value::Flag(true)));
        p.text(0, 0, if on { "[*] 收藏" } else { "[ ] 收藏" }, Tone::Accent);
    }
}

fn main() {
    let field = Field::switch("star", "收藏", false);
    #[cfg(feature="components")]
    let field = control(field, Star);
    let body = stack(blocks![
        Field::text("name", "标签", "晴", 20),
        Field::choice("lang", "语言", "zh", [("zh","中文"),("en","英语")]),
        Field::stepper("limit", "容量", 3, 1, 10, "份"),
        field,
        Field::button("check", "检查"),
    ]);
    #[cfg(feature="widgets")]
    let body = tab_view("pane", "视图", "main", [
        ("main", "设置", body),
        ("extra", "状态", stack(blocks![
            progress("进度", 70),
            table("place", "位置", "east", ["方向", "数量"],
                  [Row::new("east", ["东", "12"]), Row::new("west", ["西", "20"])]),
        ])),
    ]);
    #[cfg(feature="art")]
    let body = stack(blocks![
        artwork().wide(banner("SEA").canvas()).compact("SEA").alt("海"),
        ascii_art("   |\\\n___|_\\_").tint("|", Tone::Warning).alt("帆船"),
        body,
    ]);
    #[cfg(feature="motion")]
    let body = stack(blocks![
        drawing(1, "", |_, p| {
            p.animate(Animation::new(800).repeat(Repeat::PingPong), |p, s| {
                let x = (s.progress * f32::from(p.width().saturating_sub(1))) as u16;
                p.text(x, 0, "*", Tone::Accent);
            });
        }),
        body,
    ]);
    #[cfg(not(feature="composition"))]
    let app = Session::page("probe", "标记管理", body);
    #[cfg(feature="composition")]
    let app = {
        #[cfg(feature="reading")]
        let summary = readout("容量", "份", |s| s.form().number("limit").unwrap());
        #[cfg(not(feature="reading"))]
        let summary = lead("本地标记");
        Composition::monitor(
            flow(0, blocks![summary, note("保存在本机")]),
            section("设置", [body]),
        ).build("probe", "标记管理")
    };
    let app = app.unwrap();
    #[cfg(feature="overlays")]
    let app = {
        let mut app = app.overlays(OverlayStyle::default()).on_button(|id, _| match id {
            "check" => Response::Popup(Popup::new("检查").command("继续", "finish")),
            _ => Response::Toast(Toast::success("已检查")),
        });
        app.startup(Splash::new("标记管理").status("检查本机数据"),
                    Background::new("检查", || Update::Done("就绪".into()))).unwrap();
        app
    };
    cellweft::run(app).unwrap();
}
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--web", action="store_true")
    parser.add_argument("--out", type=Path)
    args = parser.parse_args()
    results = {"compiler": run(ROOT, "rustc", "-Vv").decode().strip(), "cases": {}}
    groups = ("components", "widgets", "art", "motion", "overlays")
    lines = [f'{f} = ["cellweft/{f}"]' for f in groups if f != "overlays"]
    # Keep the same custom switch on both sides of the overlays comparison.
    lines.append('overlays = ["components", "cellweft/overlays"]')
    lines.extend(['unused = ["cellweft/full"]', "full = " + json.dumps(groups)])
    # Local switches on this test binary only. Composition is part of core.
    lines.extend(['composition = []', 'reading = ["composition", "cellweft/art"]'])
    with tempfile.TemporaryDirectory(prefix="cw-feature-") as tmp:
        project = Path(tmp)
        (project / "src").mkdir()
        (project / "src/main.rs").write_text(SOURCE, encoding="utf-8")
        (project / "Cargo.toml").write_text(f"""
[package]
name = "cw-feature"
version = "0.0.0"
edition = "2024"
publish = false
[workspace]
[dependencies]
cellweft = {{path = {json.dumps(str(HOST), ensure_ascii=False)}, default-features = false}}
[profile.release]
lto = "thin"
strip = true
[features]
""" + "\n".join(lines) + "\n", encoding="utf-8")
        shutil.copy(ROOT / "Cargo.lock", project)
        run(project, "cargo", "metadata", "--offline", "--format-version=1")
        exe = TARGET / "release" / ("cw-feature.exe" if os.name == "nt" else "cw-feature")
        for flags in ("", "composition", "reading", *groups, "unused", "full"):
            build = ["cargo", "build", "--release", "--offline", "--locked", "--features", flags]
            run(project, *build)
            screen = json.loads(run(project, exe, "--memory", "--snapshot"))
            count = len(screen["form"]["nodes"])
            assert count >= 5
            if flags in ("overlays", "full"):
                assert screen["dialog"]["kind"] == "splash"
            if flags in ("composition", "reading"):
                scene = json.loads(run(project, exe, "--memory", "--scene", "108x40"))
                assert count == 5 and [n["level"] for n in scene["nodes"] if n["role"] == "heading"] == [1, 2]
                if flags == "reading":
                    assert any(n["label"] == "容量  3份" and n["h"] == 4 for n in scene["nodes"])
            sizes = {"native": exe.stat().st_size}
            if args.web:
                run(project, *build, "--target", "wasm32-unknown-unknown",
                    "--config", 'profile.release.strip="none"')
                wasm = TARGET / "wasm32-unknown-unknown/release/cw-feature.wasm"
                site = project / "site"
                run(project, ROOT / "scripts/bundle-web.sh", wasm, site, project / "Cargo.lock")
                data = (site / "cellweft_bg.wasm").read_bytes()
                sizes.update(wasm=len(data), wasm_gzip=len(gzip.compress(data, 9, mtime=0)),
                             site_gzip=site_sizes(site)["gzip_bytes"])
            results["cases"][flags or "base"] = sizes
    report = json.dumps(results, ensure_ascii=False, indent=2)
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(report + "\n", encoding="utf-8")
    print(report)


if __name__ == "__main__":
    main()
