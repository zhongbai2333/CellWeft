#!/usr/bin/env python3
"""Inspect every APK ABI, including native libraries brought in by AndroidX."""
import argparse
import os
from pathlib import Path
import struct
from zipfile import ZipFile

MACHINES = {"arm64-v8a": 183, "x86_64": 62}
RUNTIME = "libcellweft_mobile.so"


def verify_library(abi, name, data):
    if data[:6] != b"\x7fELF\x02\x01" or struct.unpack_from("<H", data, 18)[0] != MACHINES[abi]:
        raise SystemExit(f"{name} does not match {abi}")
    start = struct.unpack_from("<Q", data, 32)[0]
    stride, count = struct.unpack_from("<HH", data, 54)
    loads = 0
    for index in range(count):
        entry = start + index * stride
        if struct.unpack_from("<I", data, entry)[0] == 1:  # PT_LOAD
            loads += 1
            alignment = struct.unpack_from("<Q", data, entry + 48)[0]
            if alignment < 16384:
                raise SystemExit(f"{name} segment alignment {alignment} is below 16 KiB")
    if loads == 0:
        raise SystemExit(f"{name} has no loadable segments")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("apk", type=Path)
    parser.add_argument("--abis", nargs="+", default=os.environ.get("CW_ANDROID_ABIS", "arm64-v8a x86_64").split())
    args = parser.parse_args()
    with ZipFile(args.apk) as apk:
        libs = [name for name in apk.namelist() if name.startswith("lib/") and name.endswith(".so")]
        abis = {name.split("/")[1] for name in libs}
        if not abis or abis != set(args.abis) or not abis.issubset(MACHINES):
            raise SystemExit(f"APK ABIs {sorted(abis)} differ from expected {args.abis}")
        for abi in sorted(abis):
            if libs.count(f"lib/{abi}/{RUNTIME}") != 1:
                raise SystemExit(f"Missing or duplicate runtime for {abi}")
        for name in libs:
            verify_library(name.split("/")[1], name, apk.read(name))
        print(f"verified {len(libs)} libraries, 16 KiB ELF alignment, {', '.join(sorted(abis))}")


if __name__ == "__main__":
    main()
