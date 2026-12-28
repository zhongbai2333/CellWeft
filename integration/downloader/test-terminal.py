"""Exercise the packaged terminal executable with a real PTY and a pipe."""
import argparse
import json
from pathlib import Path
import runpy
import subprocess
from tempfile import TemporaryDirectory
import time

ROOT = Path(__file__).resolve().parents[2]
terminal = runpy.run_path(str(ROOT / "scripts/test-native.py"))["terminal"]
validate = runpy.run_path(str(ROOT / "scripts/check-layout.py"))["validate"]


def interact(send, resize, expect):
    expect("番茄小说下载器")
    down, up, enter = "\x1b[B", "\x1b[A", "\r"
    resize(106, 32)
    send(enter)
    send("\x1b[200~海\x1b[201~")
    send(enter)
    resize(100, 31)
    expect("找到 2 本")
    send(down)
    send(enter)
    expect("下载全书")
    send(down)
    send(enter)
    expect("起始章")
    send(down)
    send(enter)
    send("\x01" + "5")
    send(enter)
    send(down)
    send(enter)
    send("\x01" + "5")
    send(enter)
    send(down)
    send("\x1b[C")
    send("\x1b")
    time.sleep(.06)
    resize(104, 31)
    expect("下载第 5 章")
    send(up)
    send(enter)
    expect("正在模拟下载")
    send("j")
    expect("任务管理")
    send(enter)
    resize(103, 30)
    expect("任务详情")
    send("\x1b")
    time.sleep(.06)
    send("\x1b")
    time.sleep(.06)
    send("x")
    expect("已取消")
    resize(39, 22)
    time.sleep(.05)
    resize(106, 32)
    send(enter)
    expect("再找一本")
    send(enter)
    expect("71003")
    # Progress must continue away from the page where it was started.
    time.sleep(.8)
    expect("模拟完成")
    send("j")
    expect("最近任务记录")
    expect("已完成")
    send("\x1b")
    time.sleep(.08)
    send("\x13")
    time.sleep(.12)
    send("q")


def check(binary):
    for size in ("14x13", "20x15", "32x20", "40x18", "80x24", "163x44"):
        for touch in (False, True):
            raw = subprocess.check_output([binary, "--memory", "--scene", size,
                                           "--touch" if touch else "--no-touch"], timeout=10)
            scene = json.loads(raw)
            assert validate(scene, size, touch) == 2
            headings = [n for n in scene["nodes"] if n["role"] == "heading"]
            assert [(n["level"], n["label"]) for n in headings] == [(1, "番茄小说下载器")]
    print("passed custom page title, geometry and two visible actions across 12 viewports")
    with TemporaryDirectory() as tmp:
        state = Path(tmp) / "draft.json"
        terminal(binary, state, interact)
        saved = state.read_text(encoding="utf-8")
        assert json.loads(saved)["fields"] == {}
        for token in ("海", "71003", "5-5", "TXT"):
            assert token not in saved
        print("passed keyboard, paste, resize, cancel, completion, private fields and terminal restoration")
    commands = [
        "set 海", "n", "run", "n", "run", "list",
        "go from-71003", "set 0", "set 7", "go to-71003", "set 2",
        "back", "go start-71003", "run", "set 5", "go to-71003", "set 5",
        "go format-71003", "+", "back", "go start-71003", "run",
        "run", "set 71004", "run", "status", "cancel 2", "tasks",
        "1", "back", "back", "cancel", "history", "back", "q",
    ]
    transcript = subprocess.check_output(
        [binary, "--memory", "--linear"], input="\n".join(commands) + "\n", encoding="utf-8", timeout=10
    )
    assert "\x1b" not in transcript
    assert transcript.count("起始章不能大于结束章") == 1, transcript
    assert "起始章，7，范围 1 到 64。起始章不能大于结束章" in transcript, transcript
    assert "再找一本，按钮" in transcript, transcript
    for part in ("海上旧书店。第 1 项", "范围", "已收起", "已展开", "已取消排队", "任务已取消",
                 "排队中，编号 2", "任务详情", "月亮邮局", "第 5 章 · TXT", "已退出"):
        assert part in transcript, transcript
    print("passed linear lookup, range, format, task list, targeted cancellation and readback")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    check(parser.parse_args().binary.resolve())
