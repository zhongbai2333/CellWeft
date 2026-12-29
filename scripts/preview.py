#!/usr/bin/env python3
"""Serve the built examples on loopback without a background daemon."""
import argparse
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import sys
import webbrowser


def main():
    parser = argparse.ArgumentParser(description="预览 CellWeft 的本地 Web 示例")
    parser.add_argument("--grid", action="store_true", help="兼容旧启动命令，默认即为字符视图")
    pages = parser.add_mutually_exclusive_group()
    pages.add_argument("--profile", action="store_true", help="打开个人资料示例")
    pages.add_argument("--gallery", action="store_true", help="打开潮汐观测站")
    pages.add_argument("--studio", action="store_true", help="打开排版工作台")
    pages.add_argument("--monitor", action="store_true", help="对照示例 · 值守概览")
    pages.add_argument("--adjust", action="store_true", help="对照示例 · 调节灯光")
    pages.add_argument("--flow", action="store_true", help="多页示例 · 日志导出")
    pages.add_argument("--layers", action="store_true", help="开屏、覆盖层与横幅 · 灯塔交接")
    parser.add_argument("--no-open", action="store_true", help="只打印网址")
    parser.add_argument("--port", type=int, default=8080, help="本地端口，默认 8080，0 表示自动选择")
    args = parser.parse_args()
    if not 0 <= args.port <= 65535:
        parser.error("端口需要在 0 到 65535 之间")
    root = Path(__file__).resolve().parents[1] / "target/site"
    path = next((f"/{page}/" for page in ("gallery", "profile", "studio", "monitor", "adjust", "flow", "layers")
                 if getattr(args, page)), "/")
    if not (root / path.strip("/") / "cellweft_bg.wasm").is_file():
        sys.exit("请先在项目根目录执行 ./scripts/build-web.sh 生成 Web 示例。")
    handler = partial(SimpleHTTPRequestHandler, directory=str(root))
    try:
        server = ThreadingHTTPServer(("127.0.0.1", args.port), handler)
    except OSError as error:
        sys.exit(f"无法启动预览服务（{error}）。可使用 --port 0 选择空闲端口。")
    with server:
        home = f"http://127.0.0.1:{server.server_port}"
        start = home + path + ("?view=grid" if args.grid else "")
        print(f"CellWeft  {start}\n按 Ctrl+C 结束本地预览。", flush=True)
        if not args.no_open:
            webbrowser.open(start)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            print("\n已停止预览。")


if __name__ == "__main__":
    main()
