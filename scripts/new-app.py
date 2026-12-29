#!/usr/bin/env python3
"""Create a standalone consumer. The generated hosts reference this checkout."""
import argparse
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import tempfile

ROOT = Path(__file__).resolve().parents[1]
NATIVE = ROOT / "native"

CARGO = """[package]
name = "cw-@id"
version = "0.1.0"
edition = "2024"
rust-version = "1.90"
publish = false

[workspace]
resolver = "3"

[lib]
name = "cellweft_mobile"

[[bin]]
name = "@id"
path = "src/terminal.rs"
required-features = ["terminal"]

[[bin]]
name = "@id-desktop"
path = "src/desktop.rs"
required-features = ["desktop"]

[features]
default = ["terminal"]
terminal = ["dep:cellweft"]
desktop = ["dep:cellweft-egui"]
mobile = ["dep:cellweft-bridge"]

[profile.release]
lto = "thin"
strip = "debuginfo"

[dependencies]
"""

PAGE = '''//! Edit this function to change all hosts.
use cellweft_core::prelude::*;

pub fn page() -> Session {
    let content = columns([
        section(
            "显示",
            [
                Field::slider("scale", "缩放", 100, 75, 150, "%"),
                Field::switch("wrap", "自动换行", true),
            ],
        ),
        section(
            "偏好",
            [
                Field::text("label", "名称", "清晨", 30),
                Field::segmented(
                    "align",
                    "对齐",
                    "start",
                    [("start", "靠左"), ("end", "靠右")],
                ),
            ],
        ),
    ]);
    Composition::workbench(content)
        .build("@id", "阅读偏好")
        .expect("valid page")
        .brand("@id")
        .subtitle("调整显示偏好，预览并保存本地设置。")
        .toolbar(Toolbar::Full)
        .style(Style::default().switches(SwitchStyle::OnOff))
        .rich_panel("阅读预览", |values| {
            let Value::Text(label) = &values["label"] else {
                unreachable!()
            };
            let Value::Number(scale) = values["scale"] else {
                unreachable!()
            };
            let align = if matches!(&values["align"], Value::Text(v) if v == "end") {
                Align::End
            } else {
                Align::Start
            };
            let wrap = if values["wrap"] == Value::Flag(true) {
                "自动换行"
            } else {
                "手动换行"
            };
            [
                paragraph(label).align(align).bold().tone(Tone::Positive),
                paragraph(format!("{scale}% · {wrap}")),
            ]
        })
}

#[cfg(feature = "mobile")]
fn application(id: &str) -> Option<Session> {
    (id == "@id").then(page)
}

#[cfg(feature = "mobile")]
cellweft_bridge::export!(application);
'''

RUNNER = r'''#!/bin/sh
set -eu
CDPATH='' cd -P -- "$(dirname "$0")"
kit=$(CDPATH='' cd -P -- @kit && pwd)
export CW_APP_ROOT=$PWD
case "${CARGO_TARGET_DIR:-}" in
    "") CARGO_TARGET_DIR=$PWD/target ;;
    /*) ;;
    *) CARGO_TARGET_DIR=$PWD/$CARGO_TARGET_DIR ;;
esac
export CARGO_TARGET_DIR
mode=${1:-terminal}
if [ "$#" -gt 0 ]; then shift; fi
if [ ! -f Cargo.lock ]; then cargo generate-lockfile; fi
case "$mode" in
    terminal) exec cargo run --locked --bin @id -- "$@" ;;
    check-layout) exec python3 "$kit/scripts/check-layout.py" --bin @id "$@" ;;
    render|scene)
        size=${1:-160x40}
        if [ "$#" -gt 0 ]; then shift; fi
        exec cargo run --quiet --locked --bin @id -- --memory "--$mode" "$size" "$@" ;;
    desktop) exec cargo run --locked --no-default-features --features desktop --bin @id-desktop -- "$@" ;;
    package) exec python3 "$kit/scripts/package-desktop.py" --project "$PWD" "$@" ;;
    web)
        CARGO_PROFILE_RELEASE_STRIP=none cargo build --locked --release --target wasm32-unknown-unknown --bin @id
        "$kit/scripts/bundle-web.sh" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/@id.wasm" "$PWD/target/site" "$PWD/Cargo.lock"
        echo "python3 scripts/preview.py"
        ;;
    android) exec "$kit/scripts/build-android.sh" "$@" ;;
    ios)
        "$kit/scripts/build-ios.sh"
        echo "Open native/ios/CellWeftDemo.xcodeproj"
        ;;
    *) echo "Usage: ./cw terminal|render|scene|check-layout|desktop|package|web|android|ios" >&2; exit 2 ;;
esac
'''

GUIDE = """# @id

只需修改 [src/lib.rs](src/lib.rs) 中的页面。终端和 Web 使用同一个入口，桌面单独开启 egui，移动端共用导出的 Rust 工厂。

```sh
./cw terminal --memory
./cw terminal --accessible --memory
./cw render 160x40
./cw scene 40x32 --touch
./cw check-layout --outline
./cw desktop --memory
./cw package
./cw web
python3 scripts/preview.py
./cw android
./cw ios
```

首次运行生成 Cargo.lock，建议提交到应用自己的仓库。编译器和 SDK 要求见 [CellWeft 平台说明](@source/docs/PLATFORMS.md)。

修改 `src/lib.rs` 中的 `page()` 一次即可更新所有宿主。`./cw render` 输出终端首帧，`./cw scene` 输出当前视口的样式、分栏和操作区域。`./cw check-layout` 一次检查多个尺寸并列出各栏宽度。加 `--outline` 查看标题层级、读数和操作顺序。三种检查都使用内存。先选[页面构图](@source/docs/COMPOSITION.md)，再调整间距。布局策略、断点、样式与迁移示例见[布局与样式](@source/docs/LAYOUT.md)。
桌面入口支持 --no-motion、--memory 和 --state FILE。打包输出到 dist，可用 ./cw package 目录名 另选目录。macOS 可加 --universal。
Android 的工程位于 native/android，iOS 构建完成后打开 native/ios/CellWeftDemo.xcodeproj。
移动端工程是可自由修改的外壳。应用名、标识、签名和图标由你决定。
请保留此项目与 CellWeft 源码的相对位置，生成的工程通过本地路径依赖框架。
"""

def relative(target, base):
    return Path(os.path.relpath(target, base)).as_posix()


def generate(out, dest, name, features, template):
    def write(path, source):
        file = out / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(source.replace("@id", name), encoding="utf-8")

    def copy(path):
        (out / path).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / path, out / path)

    manifest = CARGO
    for package, path in [
        ("cellweft-core", "crates/core"), ("cellweft", "crates/cellweft"),
        ("cellweft-egui", "native/desktop"), ("cellweft-bridge", "native/bridge"),
    ]:
        dep = json.dumps(relative(ROOT / path, dest), ensure_ascii=False)
        optional = "" if package == "cellweft-core" else ", optional = true"
        options = f", features = {json.dumps(features)}" if package == "cellweft-core" and features else ""
        manifest += f"{package} = {{ path = {dep}{optional}{options} }}\n"
    write("Cargo.toml", manifest)
    if template == "gallery":
        gallery = ROOT / "examples/catalog/src/gallery"
        # The sources belong to the new project. It does not depend on the catalog.
        for file in gallery.iterdir():
            if file.suffix in (".txt", ".rs"):
                body = file.read_text(encoding="utf-8").replace('Session::page("gallery",', 'Session::page("@id",')
                write(Path("src/gallery") / file.name, body)
        exports = PAGE[PAGE.index('#[cfg(feature = "mobile")]'):]
        write("src/lib.rs", """//! The page, assets and custom widget are in src/gallery.
mod gallery;
use cellweft_core::Session;

pub fn page() -> Session {
    gallery::gallery()
}

""" + exports)
    elif template in ("flow", "layers"):
        example = (ROOT / "examples/catalog/src" / f"{template}.rs").read_text(encoding="utf-8")
        example = example.replace(f'pub fn {template}()', 'pub fn page()')
        example = example.replace(f'"{template}",', '"@id",', 1)
        exports = PAGE[PAGE.index('#[cfg(feature = "mobile")]'):]
        write("src/lib.rs", example.rstrip() + "\n\n" + exports)
    else:
        write("src/lib.rs", PAGE)
    write("src/terminal.rs", '''fn main() -> Result<(), Box<dyn std::error::Error>> {
    cellweft::run(cellweft_mobile::page())
}
''')
    write("src/desktop.rs", '''#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let session = cellweft_mobile::page();
    let mut args = std::env::args_os().skip(1);
    let mut storage = None;
    let mut reduced = false;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--no-motion") if !reduced => reduced = true,
            Some("--memory") if storage.is_none() => storage = Some(None),
            Some("--state") if storage.is_none() => {
                storage = Some(Some(args.next().ok_or("缺少文件路径")?.into()))
            }
            Some("--help" | "-h") => {
                println!("@id [--no-motion] [--memory | --state FILE]");
                return Ok(());
            }
            _ => return Err("未知或重复的参数，请使用 --help 查看用法".into()),
        }
    }
    let file = match storage {
        Some(path) => path,
        None => Some(cellweft_egui::default_file(session.id())?),
    };
    let mut window = cellweft_egui::Desktop::new(session, file);
    window.set_reduced_motion(reduced);
    window.launch("dev.cellweft.app@id")?;
    Ok(())
}
''')
    kit = relative(ROOT, dest)
    runner = RUNNER.replace("@kit", shlex.quote(kit))
    if template == "flow":
        runner = runner.replace('        "$kit/scripts/bundle-web.sh"',
                                '        CELLWEFT_WEB_NAVIGATION=history "$kit/scripts/bundle-web.sh"')
    write("cw", runner)
    (out / "cw").chmod(0o755)
    copy("scripts/preview.py")
    copy(".gitattributes")
    # Keep the framework's terms separate from the application's own license.
    for notice in ("LICENSE", "NOTICE"):
        copy_to = out / "third-party/CellWeft" / notice
        copy_to.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / notice, copy_to)
    guide = GUIDE + "\n框架条款见 [CellWeft](third-party/CellWeft/LICENSE) 和 [NOTICE](third-party/CellWeft/NOTICE)。发布前另核对应用依赖与素材。\n"
    if template == "gallery":
        guide = guide.replace("[src/lib.rs](src/lib.rs)", "[src/gallery/mod.rs](src/gallery/mod.rs)")
        guide = guide.replace("`src/lib.rs` 中的 `page()`", "`src/gallery/mod.rs` 中的 `gallery()`")
    if template == "flow":
        guide += "\n先打开昨夜记录，按需展开选项，启动模拟导出后返回。运行中可查看队列或取消，结束后可查看导出记录。"
        guide += "页面、返回焦点、恢复和后台工作的接口见[交互系统](@source/docs/NAVIGATION.md)。"
        guide += "独立 Web 页面已开启浏览器前进和后退。嵌入已有路由时可从 `cw` 删除 `CELLWEFT_WEB_NAVIGATION=history`。\n"
    if template == "layers":
        guide += "\n可以跳过模拟加载，选择提醒位置，打开交接单后确认或返回。用“试发提醒”查看横幅合并。"
        guide += "替换业务逻辑时参考[开屏、覆盖层与横幅](@source/docs/OVERLAYS.md)。\n"
    if features:
        guide += "\n本工程开启了 " + "、".join(features) + "。可在 Cargo.toml 里调整 cellweft-core 的 features。\n"
        if "motion" in features or "full" in features:
            guide += "用 `./cw scene 100x32 --at-ms 600` 检查指定时间的画面。"
        guide += "见[控件与字符画](@source/docs/COMPONENTS.md)。\n"
    write("README.md", guide.replace("@source", kit.replace(" ", "%20")))
    write(".gitignore", (ROOT / ".gitignore").read_text() + "/native/ios/GeneratedKit/\n")

    # Only the application shells belong to the new app. Compose code is
    # compiled from the shared module, Swift sources are refreshed by build-ios.
    uid = "dev.cellweft.app" + name
    android = Path("native/android")
    for path in ["build.gradle", "gradle.properties", "gradlew", "gradlew.bat",
                 "gradle/wrapper/gradle-wrapper.jar", "gradle/wrapper/gradle-wrapper.properties", "gradle/wrapper/NOTICE",
                 "app/src/main/res/drawable/cellweft.xml", "app/src/main/res/xml/data_extraction_rules.xml"]:
        copy(android / path)
    lib = relative(NATIVE / "android/cellweft", dest / android).replace("'", "\\'")
    settings = (ROOT / android / "settings.gradle").read_text()
    write(android / "settings.gradle", settings + f"project(':cellweft').projectDir = file('{lib}')\n")
    app = android / "app"
    gradle = (ROOT / app / "build.gradle").read_text().replace("dev.cellweft.demo", uid)
    write(app / "build.gradle", "".join(line for line in gradle.splitlines(True)
          if not line.lstrip().startswith(("testInstrumentationRunner", "androidTestImplementation", "debugImplementation"))))
    xml = (ROOT / app / "src/main/AndroidManifest.xml").read_text()
    write(app / "src/main/AndroidManifest.xml", xml.replace('android:label="CellWeft"', 'android:label="@id"'))
    activity = (ROOT / app / "src/main/java/dev/cellweft/demo/MainActivity.kt").read_text()
    activity = re.sub(r"        val page = .*", '        val page = "@id"', activity)
    write(app / "src/main/java" / uid.replace(".", "/") / "MainActivity.kt",
          activity.replace("dev.cellweft.demo", uid))
    ios = Path("native/ios")
    project = ios / "CellWeftDemo.xcodeproj"
    copy(project / "xcshareddata/xcschemes/CellWeftDemo.xcscheme")
    for asset in (ROOT / ios / "Demo/Assets.xcassets").rglob("*"):
        if asset.is_file() and asset.suffix in (".json", ".png"):
            copy(asset.relative_to(ROOT))
    pbx = (ROOT / project / "project.pbxproj").read_text()
    write(project / "project.pbxproj", pbx.replace("dev.cellweft.demo", uid)
          .replace('relativePath = ".";', 'relativePath = "GeneratedKit";')
          .replace("DisplayName = CellWeft;", "DisplayName = @id;"))
    write(ios / "Demo/CellWeftDemo.swift", '''import SwiftUI
import CellWeft

@main
struct Application: App {
    var body: some Scene {
        WindowGroup { CellWeftView(page: "@id") }
    }
}
''')
    write(ios / "UITests/CellWeftUITests.swift", '''import XCTest

final class CellWeftUITests: XCTestCase {
    @MainActor
    func testPage() {
        let app = XCUIApplication()
        app.launch()
        XCTAssertTrue(app.buttons["@first"].waitForExistence(timeout: 12))
    }
}
'''.replace("@first", {"flow": "field:open", "layers": "field:review"}.get(template, "save")))


def main():
    parser = argparse.ArgumentParser(description="生成独立的 CellWeft 多端应用，使用本机框架源码")
    parser.add_argument("path", type=Path, help="新项目目录，不允许覆盖已有目录")
    parser.add_argument("--id", default="reader", help="小写字母开头的应用标识")
    parser.add_argument("--template", choices=["settings", "flow", "layers", "gallery"], default="settings",
                        help="默认轻量设置页。flow 展示多页导航和独立任务。layers 演示开屏、覆盖层和横幅。gallery 包含控件、字符画和动效")
    parser.add_argument("--features", default="", help="可选功能，多个名称以逗号分隔")
    args = parser.parse_args()
    features = sorted({f.strip() for f in args.features.split(",") if f.strip()})
    if set(features) - {"components", "widgets", "art", "motion", "overlays", "full"}:
        parser.error("--features 仅支持 components、widgets、art、motion、overlays、full")
    if args.template == "gallery" or "full" in features:
        features = ["full"]
    elif args.template == "layers":
        features = sorted(set(features) | {"overlays", "motion"})
    elif args.template == "flow":
        features = sorted(set(features) | {"motion"})
    if not re.fullmatch("[a-z][a-z0-9]{0,31}", args.id):
        parser.error("--id 需要 1 到 32 个小写字母或数字，以字母开头")
    if args.id in {"build", "deps", "examples", "incremental"}:
        parser.error(f"Cargo 会将 {args.id} 用作构建目录，请换一个 --id")
    if re.fullmatch(r"con|prn|aux|nul|(?:com|lpt)[1-9]", args.id):
        parser.error(f"Windows 保留了文件名 {args.id}，请换一个 --id")
    dest = args.path.expanduser().absolute()
    if dest.exists() or dest.is_symlink():
        parser.error(f"目录已存在，未做修改 {dest}")
    dest.parent.mkdir(parents=True, exist_ok=True)
    # Cargo resolves path dependencies from the physical directory. Bind the
    # template to that same directory even when its parent is a symlink.
    dest = dest.parent.resolve() / dest.name
    with tempfile.TemporaryDirectory(dir=dest.parent) as temp:
        stage = Path(temp) / "app"
        generate(stage, dest, args.id, features, args.template)
        stage.rename(dest)
    entry = "src/gallery/mod.rs" if args.template == "gallery" else "src/lib.rs"
    print(f"已创建 {dest}\n编辑 {entry}，在项目目录执行 ./cw desktop")


if __name__ == "__main__":
    main()
