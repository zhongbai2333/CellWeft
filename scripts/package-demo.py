#!/usr/bin/env python3
"""Assemble a local demo from existing native and Web builds on macOS/Linux."""
import argparse
from pathlib import Path
import platform
import shutil
import sys

ROOT = Path(__file__).resolve().parents[1]
MAC = sys.platform == "darwin"
DEFAULT = ROOT / "dist" / ("CellWeft-" + ("macOS" if MAC else "Linux") + "-" + platform.machine())
LAUNCHERS = {
    "01-终端": "app/target/release/cellweft-settings --memory",
    "02-触摸终端": "app/target/release/cellweft-settings --memory --touch",
    "03-线性模式": "app/target/release/cellweft-settings --memory --accessible",
    "04-Web表单": "python3 app/scripts/preview.py",
    "05-Web字符视图": "python3 app/scripts/preview.py --grid",
    "06-个人资料": "app/target/release/cellweft-profile --memory",
    "07-排版工作台": "app/target/release/cellweft-studio --memory",
    "08-Web排版工作台": "python3 app/scripts/preview.py --studio",
}
GUIDE = """CellWeft 本机试用

在 macOS 上双击启动文件，Linux 上从终端运行对应的 .sh。
01 和 02 用方向键移动和调整，回车编辑，/ 查找，v 预览，F6 转线性模式，q 退出。
触摸终端要求终端模拟器能转发鼠标按下、移动和抬起事件。
03 输入 ? 查看帮助，输入 list 列出项目，输入 q 退出。
04 和 05 选择其中一个打开即可，右上角切换视图可保留草稿。需要 Python 3 和现代浏览器。
Web 预览仅在本机 8080 端口运行，结束时回到终端按 Ctrl+C。端口占用可加 --port 0。
06 使用 guest 可体验检查失败，再换成 meadow_2 重试。
07 和 08 使用同一份布局。改变窗口宽度可以在单列和双列之间切换。

终端示例默认仅保存到会话。网页会把保存内容写入浏览器当前来源的本地存储。
本目录仅用于本机开发验证，含本机平台的终端程序与静态页面。桌面与移动应用单独构建。
"""


def main():
    parser = argparse.ArgumentParser(description="组装本机离线示例，请先构建 release 和 Web")
    parser.add_argument("output", type=Path, default=DEFAULT, nargs="?")
    args = parser.parse_args()
    if not (MAC or sys.platform.startswith("linux")):
        parser.error("此脚本用于 macOS 或 Linux 上的本机预览")
    files = ["scripts/preview.py"] + ["target/release/cellweft-" + name for name in ("settings", "profile", "studio")]
    assets = ["index.html", "styles.css", "cellweft.js", "cellweft_bg.wasm"]
    assets += [p.name for p in sorted((ROOT / "web").glob("*.js"))]
    files += ["target/site/" + prefix + name for prefix in ("", "profile/", "studio/") for name in assets]
    for name in files:
        if not (ROOT / name).is_file():
            parser.error(f"缺少 {name}，请先执行 cargo build --release --workspace 和 ./scripts/build-web.sh")
    if args.output.exists():
        parser.error(f"目录已存在，请指定新的输出目录 {args.output}")
    args.output.mkdir(parents=True)
    for name in files:
        destination = args.output / "app" / name
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / name, destination)
    for label, command in LAUNCHERS.items():
        path = args.output / (label + (".command" if MAC else ".sh"))
        path.write_text('#!/bin/sh\nset -eu\ncd "$(dirname "$0")"\nexec ' + command + ' "$@"\n', encoding="utf-8")
        path.chmod(0o755)
    (args.output / "使用说明.txt").write_text(GUIDE, encoding="utf-8")
    print(args.output)


if __name__ == "__main__":
    main()
