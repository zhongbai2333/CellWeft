#!/usr/bin/env python3
"""Check the initial window layout of a local CellWeft project without a display."""
import argparse
import json
import re
import subprocess

DEFAULT_SIZES = ("24x6", "40x18", "80x24", "124x32", "160x40", "240x54", "384x60")
PANES = ("navigation", "main", "preview", "inspector")


def build(name, example=False):
    # Resolve the actual executable, including Cargo target-directory overrides.
    data = subprocess.check_output([
        "cargo", "build", "--quiet", "--locked", "--example" if example else "--bin", name,
        "--message-format=json-render-diagnostics",
    ])
    for item in map(json.loads, data.splitlines()):
        if (item["reason"] == "compiler-artifact" and item["target"]["name"] == name
                and item.get("executable")):
            return item["executable"]
    raise SystemExit(f"无法定位 {name} 的构建产物")


def validate(scene, size, touch):
    """Check document coordinates, then compare only simultaneously active rows."""
    cols, rows = scene["cols"], scene["rows"]
    view = scene["viewport"]
    expected = tuple(map(int, re.split("[xX×]", size)))
    if (view["cols"], view["rows"]) != expected:
        raise ValueError(f"请求 {size}，实际 {view['cols']}x{view['rows']}")
    if (view["min_w"], view["min_h"]) != ((6, 2) if touch else (1, 1)):
        raise ValueError("视口的输入方式与请求不一致")
    if cols != view["cols"] or not (0 <= scene["start"] <= scene["end"] <= rows):
        raise ValueError("视口或正文边界异常")
    footer = rows - scene["footer"]

    def bounds(rect, name):
        x, y, w, h = (rect[k] for k in ("x", "y", "w", "h"))
        if x < 0 or y < 0 or w <= 0 or h <= 0 or x + w > cols or y + h > rows:
            raise ValueError(f"{name} 越界，坐标 ({x}, {y})，大小 {w}×{h}")
        if y < footer < y + h:
            raise ValueError(f"{name} 跨过固定底栏")
        return x, y, w, h

    for i, run in enumerate(scene["ink"]):
        bounds(run, f"ink[{i}]")
    for i, layer in enumerate(scene.get("layers", [])):
        left, top, width, height = bounds(layer, f"layer[{i}]")
        for j, run in enumerate(layer["ink"]):
            name = f"layer[{i}].ink[{j}]"
            x, y, w, h = bounds(run, name)
            if x < left or y < top or x+w > left+width or y+h > top+height:
                raise ValueError(f"{name} 超出动画区域")
    # Check structural order before the geometry pass sorts by position.
    last = 0
    for node in scene["nodes"]:
        if node["role"] == "heading":
            level = node.get("level")
            # A custom section can own H1 on a headerless page. Require
            # exactly one root followed by correctly nested headings.
            if (type(level) is not int or level < 1 or level > 6 or level > last + 1
                    or (level == 1) != (last == 0) or not node["label"].strip()):
                raise ValueError(f"标题层级异常 {node['id']}，H{last} → H{level}")
            last = level
        elif "level" in node:
            raise ValueError(f"非标题节点 {node['id']} 携带标题级别")
    if not last:
        raise ValueError("缺少页面标题")
    ids = set()
    active = []
    count = 0
    for node in sorted(scene["nodes"], key=lambda n: n["y"]):
        name = node["id"]
        if name in ids:
            raise ValueError(f"{name} 重复")
        ids.add(name)
        x, y, w, h = bounds(node, name)
        if node["role"] in ("heading", "label", "read", "status"):
            continue
        if w < view["min_w"] or h < view["min_h"]:
            raise ValueError(f"{name} 的操作区域只有 {w}×{h} 格")
        active = [other for other in active if other[2] > y]
        for left, right, _, key in active:
            if x < right and x + w > left:
                raise ValueError(f"{name} 与 {key} 的操作区域重叠")
        active.append((x, x + w, y + h, name))
        count += 1
    return count


def describe(scene):
    """Summarize the initial document in the order a host receives it."""
    first = True
    focus = scene["focus"]
    for node in scene["nodes"]:
        role = node["role"]
        if role == "heading":
            label = "H" + str(node["level"])
        elif role == "read" and not node["id"].startswith("field:"):
            label = "读数"
        elif node["id"] == focus:
            label = "焦点"
        elif (first and scene["start"] <= node["y"] < scene["end"]
              and role not in ("label", "status", "read") and not node["disabled"]
              and not node["id"].startswith(("nav:", "preview:"))):
            label = "首操作"
        else:
            continue
        if label in ("首操作", "焦点"):
            first = False
        title = " ".join(node["label"].split())
        if len(title) > 50:
            title = title[:49] + "…"
        print(f"  {label:<4} ({node['x']},{node['y']})  {title}  [{node['id']}]")


def main():
    parser = argparse.ArgumentParser(description="检查多个尺寸的首屏布局，按字符格列出栏宽和文档高度")
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--bin", default="cellweft-studio", help="当前工程的终端程序名")
    source.add_argument("--example", help="检查 Cargo 示例，例如 monitor")
    parser.add_argument("--outline", action="store_true",
                        help="按实际文档顺序列出标题、只读内容、首个正文操作和焦点，坐标从零开始")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--touch", action="store_true", help="只检查触摸")
    mode.add_argument("--no-touch", action="store_true", help="只检查键盘和鼠标")
    parser.add_argument("sizes", metavar="列x行", nargs="*", help="例如 40x18 160x40")
    parser.add_argument("--at-ms", type=int, default=0, help="同时检查该时刻的动画图层")
    args = parser.parse_args()
    if args.at_ms < 0:
        parser.error("--at-ms 必须是非负毫秒值")
    try:
        exe = build(args.example or args.bin, args.example is not None)
    except subprocess.CalledProcessError as error:
        raise SystemExit(error.returncode) from error
    modes = [True] if args.touch else [False] if args.no_touch else [False, True]
    print("视口        输入    导航  主栏  预览  说明  文档行  控件")
    for size in args.sizes or DEFAULT_SIZES:
        for touch in modes:
            flag, label = ("--touch", "触摸") if touch else ("--no-touch", "键鼠")
            try:
                raw = subprocess.check_output([exe, "--memory", "--scene", size, flag, "--at-ms", str(args.at_ms)])
                scene = json.loads(raw)
                count = validate(scene, size, touch)
            except subprocess.CalledProcessError as error:
                raise SystemExit(error.returncode) from error
            except ValueError as error:
                raise SystemExit(f"{size} {label} 检查失败，{error}") from error
            panes = scene["panes"] or {}
            tracks = "  ".join(f"{(panes.get(p) or {}).get('w', '-'):>4}" for p in PANES)
            print(f"{size:<12}{label}    {tracks}  {scene['rows']:>6}  {count:>4}")
            if args.outline:
                describe(scene)


if __name__ == "__main__":
    main()
