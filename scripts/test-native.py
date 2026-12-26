#!/usr/bin/env python3
"""End-to-end checks. Use --bin-dir to test a release or a custom target dir."""

import argparse
import json
import os
import re
from pathlib import Path
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
EXPECTED = json.loads((ROOT / "tests/reading.json").read_text(encoding="utf-8"))


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def linear(binary, args, lines):
    proc = subprocess.run(
        [binary, *map(str, args)], input="\n".join(lines) + "\n",
        capture_output=True, check=True, timeout=12, encoding="utf-8"
    )
    assert "\x1b" not in proc.stdout, proc.stdout
    return proc.stdout


def transcript(settings, profile, directory):
    f = directory / "线性测试" / "阅读.json"
    out = linear(settings, ["--state", f], [
        "n", "t", "p", "+", "go font", "run", "3",
        "go size", "+", "go name", "set", "save", "set " + EXPECTED["fields"]["name"],
        "save", "go proof", "run", "status", "cancel", "q"
    ])
    for msg in ["线性模式", "请填写方案名称", "已保存", "任务已取消", "已退出"]:
        assert msg in out, (msg, out)
    assert read(f) == EXPECTED
    snapshot = json.loads(linear(settings, ["--snapshot", "--state", f], []))
    assert snapshot["form"]["nodes"][3]["display"] == "楷体"
    assert not snapshot["dirty"]
    out = linear(settings, ["--accessible", "--state", f], [
        "/标题", "run", "t", "discard", "1", "q", "2"
    ])
    assert "继续编辑" in out and "已退出" in out
    assert read(f) == EXPECTED
    out = linear(profile, ["--state", f], ["set 名字", "n", "set abcd", "save", "q", "2"])
    assert "保护原文件" in out and "保存失败" in out
    assert read(f) == EXPECTED
    p = directory / "profile.json"
    out = linear(profile, ["--linear", "--state", p], [
        "save", "set 星河", "n", "set user_1", "go source", "set 网络",
        "go sync", "save", "q"
    ])
    assert "不能为空" in out and "只读" in out and "禁用" in out
    assert read(p)["fields"]["name"] == "星河"
    assert read(p)["fields"]["source"] == "本地"
    print("passed pipe fallback, validation, command palette, read-only fields, cancel, save, conflict")


def progress_while_reading(profile):
    # Feed commands more often than the worker tick. A scheduler which resets
    # its entire timeout on every input would never finish this task.
    with tempfile.TemporaryFile() as log, subprocess.Popen(
        [profile, "--memory", "--linear"], stdin=subprocess.PIPE, stdout=log,
        encoding="utf-8",
    ) as proc:
        try:
            proc.stdin.write("set 云\ngo alias\nset guest\nsave\ngo check\nrun\n")
            deadline = time.monotonic() + 2.1
            while time.monotonic() < deadline:
                proc.stdin.write("status\n")
                proc.stdin.flush()
                time.sleep(.035)
            proc.communicate("q\n", timeout=5)
            assert proc.returncode == 0
        finally:
            if proc.poll() is None:
                proc.kill()
        log.seek(0)
        text = log.read().decode("utf-8")
        assert "guest 是保留名称" in text and "已退出" in text and "\x1b" not in text, text
    print("passed linear progress under continuous status requests")


def wait_until(condition, detail, seconds=5):
    deadline = time.monotonic() + seconds
    while not condition():
        if time.monotonic() >= deadline:
            raise AssertionError(detail())
        time.sleep(0.02)


def terminal(binary, path, interact, touch=False):
    import errno
    import fcntl
    import select
    import struct
    import termios
    import signal

    master, slave = os.openpty()
    output = bytearray()

    def resize(width, height):
        size = struct.pack("HHHH", height, width, 0, 0)
        fcntl.ioctl(master, termios.TIOCSWINSZ, size)

    resize(80, 24)

    def tty():
        os.setsid()
        fcntl.ioctl(0, termios.TIOCSCTTY, 0)

    # Keep the session leader alive for stty. macOS revokes the slave as soon
    # as its controlling process exits, so checking from the parent races exit.
    supervise = """
    before=$(stty -g) || exit 90
    "$@" || exit $?
    after=$(stty -g) || exit 91
    test "$before" = "$after" || exit 92
    """
    proc = subprocess.Popen(
        ["/bin/sh", "-c", supervise, "cw-test", binary, "--state", path, "--no-motion",
         "--touch" if touch else "--no-touch"],
        stdin=slave, stdout=slave,
        stderr=slave, preexec_fn=tty, env={**os.environ, "TERM": "xterm-256color"}
    )

    def drain():
        while select.select([master], [], [], 0.025)[0]:
            try:
                part = os.read(master, 65536)
            except OSError as exc:
                if exc.errno == errno.EIO:
                    return
                raise
            if not part:
                break
            output.extend(part)

    def diagnostic():
        return f"process={proc.poll()} tail={output[-520:]!r}"

    def expect(token):
        as_text = isinstance(token, str)
        if as_text:
            token = token.encode("utf-8")

        def found():
            drain()
            # Ratatui may reposition the cursor between double-width glyphs.
            text = re.sub(rb"\x1b\[[0-?]*[ -/]*[@-~]", b"", output) if as_text else output
            return token in text

        wait_until(found, diagnostic)

    def send(data):
        assert proc.poll() is None, diagnostic()
        os.write(master, data.encode("utf-8"))
        drain()

    try:
        expect(b"\x1b[?1049h")
        expect(b"\x1b[?2004h")
        interact(send, resize, expect)
        wait_until(lambda: (drain(), proc.poll() is not None)[1], diagnostic)
        assert proc.wait() == 0, diagnostic()
        for token in [b"\x1b[?1049l", b"\x1b[?2004l", b"\x1b[?1000l", b"\x1b[?25h"]:
            assert token in output, token
    finally:
        if proc.poll() is None:
            os.killpg(proc.pid, signal.SIGKILL)
            proc.wait()
        os.close(master)
        os.close(slave)


def interactive(settings, directory):
    f = directory / "pty.json"
    down = "\x1b[B"
    right = "\x1b[C"

    def edit(send, resize, expect):
        send(right)
        send(down)
        send(" ")
        for w, h in [(40, 12), (21, 5), (120, 40), (80, 24)]:
            resize(w, h)
            if w < 24:
                expect("Min")
            time.sleep(.04)
        send(down)
        send(down)
        send("\r")
        send(down)
        send(down)
        send("\r")
        send(down)
        send(right)
        send(down)
        send("\r")
        send("\x01")
        send("\x1b[200~" + EXPECTED["fields"]["name"] + "\x1b[201~")
        send("\r")
        send("\x13")
        wait_until(f.exists, lambda: "Ctrl+S did not create " + str(f))
        send("q")

    terminal(settings, f, edit)
    assert read(f) == EXPECTED, read(f)
    print("passed PTY keyboard, selection, bracketed paste, resize and restoration")

    def transfer(send, resize, expect):
        send(right)
        send("\x1b[17~")
        expect("线性模式")
        send("status\n")
        expect("尚未保存")
        send("save\n")
        send("q\n")

    terminal(settings, f, transfer)
    assert read(f)["fields"]["indent"] == 4
    print("passed F6 live transfer to transcript with unsaved changes")

    def mouse(send, resize, expect):
        # xterm SGR coordinates are 1-based. The first row's + is at (76, 8).
        send("\x1b[<0;76;8M")
        send("\x1b[<0;76;8m")
        send("\x13")
        send("q")

    mousefile = directory / "click.json"
    terminal(settings, mousefile, mouse)
    assert read(mousefile)["fields"]["indent"] == 3, read(mousefile)
    print("passed PTY mouse and state persistence")

    def touch(send, resize, expect):
        # Start on +, drag upward. The gesture should move focus to bold
        # without incrementing indent. Tap the bottom switch and save keys.
        send("\x1b[<0;76;8M")
        send("\x1b[<32;76;5M")
        send("\x1b[<0;76;5m")
        for x in [40, 70]:
            send(f"\x1b[<0;{x};23M")
            send(f"\x1b[<0;{x};23m")
        send("q")

    touchfile = directory / "touch.json"
    terminal(settings, touchfile, touch, touch=True)
    touched = read(touchfile)["fields"]
    assert touched["indent"] == 2 and not touched["bold"], touched
    print("passed PTY touch gestures, soft control keys and slide-off protection")


def composed(studio, directory):
    linear_file = directory / "studio-linear.json"
    out = linear(studio, ["--accessible", "--state", linear_file], [
        "list", "set 19", "go align", "+", "view", "back", "save", "q"
    ])
    for label in ["正文段落", "章节标题", "方案管理", "样式预览", "已保存"]:
        assert label in out, (label, out)
    assert read(linear_file)["fields"]["align"] == "right"
    snap = json.loads(linear(studio, ["--snapshot", "--state", linear_file], []))
    assert snap["layout"]["children"][0]["columns"] == 2
    assert snap["form"]["nodes"][0]["presentation"] == "slider"
    assert snap["form"]["nodes"][4]["presentation"] == "segments"
    print("passed linear group descriptions, slider and segmented choice")
    if os.name != "posix":
        return

    pty_file = directory / "studio-terminal.json"

    def layout(send, resize, expect):
        expect("正文段落")
        expect("章节标题")
        send("\x1b[C")
        for _ in range(4):
            send("\x1b[B")
        resize(34, 13)
        time.sleep(.08)
        send("\x1b[C")
        resize(106, 28)
        time.sleep(.08)
        send("\x13")
        wait_until(pty_file.exists, lambda: "studio did not save")
        send("q")

    terminal(studio, pty_file, layout)
    assert read(pty_file) == read(linear_file), read(pty_file)
    print("passed PTY layout reflow and parity with linear output")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin-dir", type=Path, default=Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "debug")
    args = parser.parse_args()
    suffix = ".exe" if os.name == "nt" else ""
    settings, profile = [args.bin_dir / ("cellweft-" + name + suffix) for name in ("settings", "profile")]
    with tempfile.TemporaryDirectory(prefix="cellweft-") as directory:
        transcript(settings, profile, Path(directory))
        progress_while_reading(profile)
        composed(args.bin_dir / ("cellweft-studio" + suffix), Path(directory))
        if os.name == "posix":
            interactive(settings, Path(directory))


if __name__ == "__main__":
    main()
