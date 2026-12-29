#!/usr/bin/env python3
"""Assemble a local demo from existing native and Web builds on macOS/Linux."""
import argparse
from pathlib import Path
import platform
import shutil
import sys

import notices

ROOT = Path(__file__).resolve().parents[1]
MAC = sys.platform == "darwin"
DEFAULT = ROOT / "dist" / ("CellWeft-" + ("macOS" if MAC else "Linux") + "-" + platform.machine())
LAUNCHERS = {
    "01-终端": "app/target/release/cellweft-settings --memory",
    "02-触摸终端": "app/target/release/cellweft-settings --memory --touch",
    "03-线性模式": "app/target/release/cellweft-settings --memory --accessible",
    "04-Web阅读样式": "python3 app/scripts/preview.py",
    "05-Web资料": "python3 app/scripts/preview.py --profile",
    "06-个人资料": "app/target/release/cellweft-profile --memory",
    "07-排版工作台": "app/target/release/cellweft-studio --memory",
    "08-Web排版工作台": "python3 app/scripts/preview.py --studio",
    "09-潮汐观测站": "app/target/release/cellweft-gallery --memory",
    "10-Web潮汐观测站": "python3 app/scripts/preview.py --gallery",
}
TASKS = {
    "11-值守概览": "app/target/release/examples/monitor --memory",
    "12-调节灯光": "app/target/release/examples/adjust --memory",
    "13-Web值守概览": "python3 app/scripts/preview.py --monitor",
    "14-Web调节灯光": "python3 app/scripts/preview.py --adjust",
    "15-日志导出": "app/target/release/examples/flow --memory",
    "16-Web日志导出": "python3 app/scripts/preview.py --flow",
    "17-灯塔交接": "app/target/release/examples/layers --memory",
    "18-Web灯塔交接": "python3 app/scripts/preview.py --layers",
}
GUIDE = """CellWeft 本机试用

在 macOS 上双击启动文件，Linux 上从终端运行对应的 .sh。
01 和 02 用方向键移动和调整，回车编辑，/ 查找，v 预览，F6 转线性模式，q 退出。
触摸终端要求终端模拟器能转发鼠标按下、移动和抬起事件。
03 输入 ? 查看帮助，输入 list 列出项目，输入 q 退出。
04 和 05 分别打开阅读样式和个人资料，使用同一套字符界面。需要 Python 3 和现代浏览器。
Web 预览仅在本机 8080 端口运行，结束时回到终端按 Ctrl+C。端口占用可加 --port 0。
06 使用 guest 可体验检查失败，再换成 meadow_2 重试。
07 和 08 使用同一份布局。宽屏并排显示编辑和预览，再加宽会出现分组导航。
缩窄窗口后可以通过预览按钮或按 v 继续查看内容，编辑历史保留。
09 和 10 可切换观测、站点、航记和工坊，点按灯塔暂停扫光。\n在 app 目录可执行 target/release/cellweft-studio --memory --render 160x40 查看首帧。

终端示例默认仅保存到会话。网页会把保存内容写入浏览器当前来源的本地存储。
本目录仅用于本机开发验证，含本机平台的终端程序与静态页面。桌面与移动应用单独构建。
"""


def main():
    parser = argparse.ArgumentParser(description="组装本机离线示例，请先构建 release 和 Web")
    parser.add_argument("output", type=Path, default=DEFAULT, nargs="?")
    parser.add_argument("--tasks", action="store_true", help="附带值守、调节、日志导出与灯塔交接的终端和 Web 示例")
    args = parser.parse_args()
    if not (MAC or sys.platform.startswith("linux")):
        parser.error("此脚本用于 macOS 或 Linux 上的本机预览")
    files = ["scripts/preview.py"] + ["target/release/cellweft-" + name for name in ("settings", "profile", "studio", "gallery")]
    assets = ["index.html", "styles.css", "cellweft.js", "cellweft_bg.wasm"]
    assets += [p.name for p in sorted((ROOT / "web").glob("*.js"))]
    pages = ["", "profile/", "studio/", "gallery/"]
    launchers = LAUNCHERS.copy()
    guide = GUIDE
    if args.tasks:
        tasks = ("monitor", "adjust", "flow", "layers")
        pages += [name + "/" for name in tasks]
        files += ["target/release/examples/" + name for name in tasks]
        launchers.update(TASKS)
        guide += "\n11 至 14 用同一份数据比较值守和调节。15 和 16 可逐步查看日志、展开选项并在模拟导出时返回。\n"
        guide += "17 和 18 可以跳过开屏，选择提醒位置，检查交接单并试发横幅。\n"
    files += ["target/site/" + prefix + name for prefix in pages for name in assets]
    for name in files:
        if not (ROOT / name).is_file():
            parser.error(f"缺少 {name}，请先按 README 分开构建终端示例，再执行 ./scripts/build-web.sh")
    if args.output.exists():
        parser.error(f"目录已存在，请指定新的输出目录 {args.output}")
    args.output.mkdir(parents=True)
    if notices.collect(args.output / "licenses", ROOT, [notices.host_target(), "wasm32-unknown-unknown"]):
        parser.error("请先检查输出目录中的许可清单，补齐后再打包")
    for name in files:
        destination = args.output / "app" / name
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(ROOT / name, destination)
        if not args.tasks and name == "target/site/gallery/index.html":
            # The small bundle intentionally omits the optional task examples.
            html = destination.read_text(encoding="utf-8")
            start, marker, rest = html.partition("<!-- tasks -->")
            if marker:
                destination.write_text(start + rest.split("<!-- /tasks -->", 1)[1], encoding="utf-8")
    for label, command in launchers.items():
        path = args.output / (label + (".command" if MAC else ".sh"))
        path.write_text('#!/bin/sh\nset -eu\ncd "$(dirname "$0")"\nexec ' + command + ' "$@"\n', encoding="utf-8")
        path.chmod(0o755)
    (args.output / "使用说明.txt").write_text(guide, encoding="utf-8")
    print(args.output)


if __name__ == "__main__":
    main()
