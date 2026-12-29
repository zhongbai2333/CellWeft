#!/usr/bin/env python3
"""Package the catalog or a generated consumer without copying Cargo dependencies."""
import argparse
import json
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

import notices

ROOT = Path(__file__).resolve().parents[1]
UNIVERSAL = ["aarch64-apple-darwin", "x86_64-apple-darwin"]


def bundle(path, name, identifier, version, icon, binaries, work, licenses):
    contents = path / "Contents"
    binary = contents / "MacOS" / name
    resources = contents / "Resources"
    icons = work / "App.iconset"
    for folder in (binary.parent, resources, icons):
        folder.mkdir(parents=True)
    licenses.rename(resources / "Licenses")
    if len(binaries) == 1:
        shutil.copyfile(binaries[0], binary)
    else:
        subprocess.run(["xcrun", "lipo", "-create", *binaries, "-output", binary], check=True)
    binary.chmod(0o755)
    for size in (16, 32, 128, 256, 512):
        for scale, suffix in ((1, ""), (2, "@2x")):
            pixels = str(size * scale)
            image = icons / f"icon_{size}x{size}{suffix}.png"
            subprocess.run(["sips", "-z", pixels, pixels, icon, "--out", image],
                           check=True, stdout=subprocess.DEVNULL)
    subprocess.run(["iconutil", "--convert", "icns", "-o", resources / f"{name}.icns", icons], check=True)
    info = dict(CFBundleIdentifier=identifier, CFBundleName=name, CFBundleDisplayName=name,
                CFBundleExecutable=name, CFBundleIconFile=f"{name}.icns", CFBundlePackageType="APPL",
                CFBundleShortVersionString=re.split(r"[-+]", version)[0], CFBundleVersion="1",
                CFBundleDevelopmentRegion="zh-Hans", LSMinimumSystemVersion="11.0",
                NSHighResolutionCapable=True)
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    subprocess.run(["codesign", "--force", "--timestamp=none", "--sign", "-", path], check=True)
    subprocess.run(["codesign", "--verify", "--strict", "--deep", path], check=True)


def build(folder, selection, target):
    # Read Cargo's actual output, including configured target-dir overrides.
    # Only strip the final executable. Preserve debug info in the build
    # cache and in static libraries consumed by foreign toolchains.
    flags = [] if os.getenv("CARGO_PROFILE_RELEASE_STRIP") else ["--", "-C", "strip=symbols"]
    output = subprocess.check_output(
        ["cargo", "rustc", "--locked", "--release", "--target", target,
         "--message-format=json-render-diagnostics", *selection, *flags], cwd=folder)
    executables = [item["executable"] for item in map(json.loads, output.splitlines())
                   if item.get("reason") == "compiler-artifact" and item.get("executable")]
    if len(executables) != 1:
        raise SystemExit(f"Expected one desktop executable, got {executables}")
    return Path(executables[0])


def main():
    parser = argparse.ArgumentParser(description="为 CellWeft 演示或独立应用打包桌面程序")
    parser.add_argument("--project", type=Path, help="由 new-app.py 生成的项目目录")
    target = parser.add_mutually_exclusive_group()
    target.add_argument("--universal", action="store_true", help="macOS 双架构通用包")
    target.add_argument("--target", help="已配置编译器和链接器的 Rust 桌面目标")
    parser.add_argument("--demo", choices=["studio", "gallery", "flow", "layers"], help="桌面示例的默认页面")
    parser.add_argument("output", nargs="?", type=Path, help="输出目录，默认为项目下的 dist")
    args = parser.parse_args()
    if args.project and args.demo:
        parser.error("--demo 仅用于框架示例")
    project = args.project.resolve() if args.project else ROOT
    folder = project if args.project else ROOT / "native"
    if not (folder / "Cargo.toml").is_file():
        parser.error(f"未找到项目 {folder}")
    if args.project and not (folder / "Cargo.lock").exists():
        subprocess.run(["cargo", "generate-lockfile"], cwd=folder, check=True)
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"], cwd=folder))
    if args.project:
        package = next((p for p in meta["packages"]
                        if Path(p["manifest_path"]).resolve() == folder / "Cargo.toml"), None)
        if not package or not re.fullmatch(r"cw-[a-z][a-z0-9]{0,31}", package["name"]):
            parser.error("请指定 new-app.py 生成的项目目录")
        name = package["name"][3:]
        identifier = "dev.cellweft.app" + name
        selection = ["--no-default-features", "--features", "desktop", "--bin", name + "-desktop"]
    else:
        package = next(p for p in meta["packages"] if p["name"] == "cellweft-egui")
        name, identifier = "CellWeft", "dev.cellweft.desktop"
        selection = ["-p", "cellweft-egui", "--example", args.demo or "studio"]

    triple = args.target or os.getenv("CARGO_BUILD_TARGET")
    if not triple:
        rustc = subprocess.check_output([os.getenv("RUSTC", "rustc"), "-vV"], text=True)
        triple = next(line.split()[1] for line in rustc.splitlines() if line.startswith("host: "))
    targets = UNIVERSAL if args.universal else [triple]
    if targets[0].endswith("-apple-darwin"):
        if sys.platform != "darwin":
            parser.error("打包 macOS 应用需要 Mac 和 Xcode")
        suffix = ".app"
    elif "-windows-" in triple:
        suffix = ".exe"
    elif re.search(r"-linux-(?:gnu|musl)", triple):
        suffix = ""
    else:
        parser.error(f"不支持的桌面目标 {triple}")
    target_dir = (args.output or project / "dist").resolve()
    target_dir.mkdir(parents=True, exist_ok=True)
    dest = target_dir / (name + suffix)
    if os.path.lexists(dest):
        parser.error(f"已存在，未覆盖 {dest}")
    with TemporaryDirectory(dir=target_dir, prefix=".desktop-") as tmp:
        work = Path(tmp)
        result = work / dest.name
        binaries = [build(folder, selection, target) for target in targets]
        licenses = work / (name + "-licenses")
        license_flags = ["--no-default-features", "--features=desktop"] if args.project else ["--package=cellweft-egui"]
        if notices.collect(licenses, folder, targets, license_flags):
            parser.error("请先补齐缺少的依赖许可文本，再重新打包")
        if suffix == ".app":
            icon = project / "native/ios/Demo/Assets.xcassets/AppIcon.appiconset/CellWeft.png"
            bundle(result, name, identifier, package["version"], icon, binaries, work, licenses)
        else:
            shutil.copy2(binaries[0], result)
        if os.path.lexists(dest):
            parser.error(f"已存在，未覆盖 {dest}")
        if suffix != ".app":
            companion = dest.parent / licenses.name
            if os.path.lexists(companion):
                parser.error(f"已存在，未覆盖 {companion}")
            licenses.rename(companion)
        result.rename(dest)
    print(dest)


if __name__ == "__main__":
    try:
        main()
    except (subprocess.CalledProcessError, OSError) as exc:
        raise SystemExit(str(exc)) from exc
