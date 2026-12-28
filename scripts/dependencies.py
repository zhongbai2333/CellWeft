#!/usr/bin/env python3
"""Render the workspace dependency inventory from committed lockfiles."""
import argparse
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def render(native=False):
    workspace = ROOT / "native" if native else ROOT
    info = subprocess.check_output(["cargo", "metadata", "--locked", "--all-features", "--format-version", "1"], cwd=workspace)
    packages = [p for p in json.loads(info)["packages"] if p["source"] is not None]
    lines = [
        "# 原生宿主第三方依赖清单" if native else "# 第三方依赖清单",
        "",
        "本页由 `python3 scripts/dependencies.py" + (" --native" if native else "") + "` 读取工作区锁文件生成。使用 `--check` 检查漂移。",
        "保留依赖作者填写的许可表达式。清单涵盖可选功能、各目标平台和开发工具，具体产物按构建目标裁剪。",
        "CellWeft 自有代码采用 [Apache-2.0](../LICENSE)。上游代码和资源保留其原有条款。参阅[上游依赖和分发](LICENSING.md)。",
        "",
        f"## Rust 依赖（{len(packages)} 项）",
        "",
        "| 包 | 版本 | 声明的许可 |",
        "|---|---|---|",
    ]
    for pkg in sorted(packages, key=lambda p: (p["name"], p["version"])):
        name, version = pkg["name"], pkg["version"]
        license_id = pkg["license"] or "待核对"
        lines.append(f"| [{name}](https://crates.io/crates/{name}/{version}) | {version} | `{license_id}` |")
    if native:
        lines.extend([
            "", "## 平台组件", "",
            "以上为 native/Cargo.lock 对应的 Rust 包。Android 还使用 Gradle、Kotlin 和 AndroidX。",
            "具体版本见[构建工具](../native/android/build.gradle)、[界面库](../native/android/cellweft/build.gradle)和[应用工程](../native/android/app/build.gradle)。",
            "在 native/android 中运行 `./gradlew :app:dependencies --configuration releaseRuntimeClasspath` 查看解析后的运行依赖。",
            "iOS [Swift 包](../native/ios/Package.swift)只使用 Apple 平台框架和本地构建的 Rust 静态库。",
        ])
        return "\n".join(lines) + "\n"
    browser = json.loads((ROOT / "scripts/package-lock.json").read_text(encoding="utf-8"))
    lines.extend([
        "", "## 浏览器测试工具", "",
        "下列依赖仅用于本地验收。静态站点只引入项目自己的页面资源与 wasm-bindgen 生成的绑定。",
        "", "| 包 | 版本 | 声明的许可 |", "|---|---|---|",
    ])
    for location, pkg in sorted(browser["packages"].items()):
        if location:
            name = location.removeprefix("node_modules/")
            version = pkg["version"]
            lines.append(f"| [{name}](https://www.npmjs.com/package/{name}/v/{version}) | {version} | `{pkg.get('license','待核对')}` |")
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--native", "--gui", action="store_true", help="inspect the separate native workspace")
    args = parser.parse_args()
    output = ROOT / "docs" / ("NATIVE-DEPENDENCIES.md" if args.native else "DEPENDENCIES.md")
    expected = render(args.native)
    if args.check:
        if output.read_text(encoding="utf-8") != expected:
            raise SystemExit("Update inventory with python3 scripts/dependencies.py" + (" --native" if args.native else ""))
    else:
        output.write_text(expected, encoding="utf-8")


if __name__ == "__main__":
    main()
