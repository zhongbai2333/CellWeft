#!/usr/bin/env python3
"""Collect attribution material for a *selected* Cargo runtime graph.

Only read packages Cargo resolved for this target. Do not download licenses
from HEAD at packaging time. Additional platform libraries and assets still
need a distribution review. A declaration alone cannot certify a binary.
"""
from collections import defaultdict
from pathlib import Path
import argparse
import json
import os
import re
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
EXTRA = ROOT / "scripts/licenses"
FONT_COPYRIGHT = {
    "Hack-Regular.txt": "Hack Regular",
    "emoji-icon-font-mit-license.txt": "Emoji Icon Font",
    "OFL.txt": "Noto Emoji Regular\nCopyright 2013 Google Inc. All Rights Reserved.",
    "UFL.txt": "Ubuntu Light\nCopyright 2011 Canonical Ltd. Licensed under the Ubuntu Font Licence 1.0",
}


def host_target():
    version = subprocess.check_output([os.getenv("RUSTC", "rustc"), "-vV"], text=True)
    return next(line.split()[1] for line in version.splitlines() if line.startswith("host: "))


def runtime(folder, target, cargo_flags):
    def cargo(*args):
        return subprocess.check_output(["cargo", *args], cwd=folder).decode("utf-8")

    metadata = json.loads(cargo("metadata", "--locked", "--format-version", "1",
                                "--filter-platform", target,
                                *[arg for arg in cargo_flags if not arg.startswith("--package=")]))
    deps = cargo("tree", "--locked", "--target", target, "--edges", "normal",
                 "--prefix", "none", "--format", "{p}", *cargo_flags)
    keys = {tuple(line.split()[:2]) for line in deps.splitlines()}
    for pkg in metadata["packages"]:
        if (pkg["name"], "v" + pkg["version"]) in keys and pkg["source"]:
            yield pkg


def attribution(package):
    base = Path(package["manifest_path"]).parent
    name = package["name"]
    license_id = package["license"] or ""
    files = sorted(p for p in base.iterdir() if p.is_file() and
                   re.match(r"(licen[cs]e|copying|copyright|notice|unlicense)([._-]|$)", p.name, re.I))
    # Some crates' archives omit licenses kept at the workspace root.
    if not files and "Apache-2.0" not in license_id:
        if name in {"objc2", "objc-sys", "block2", "dispatch", "block"} or name.startswith("objc2-"):
            files = [EXTRA / "objc2-MIT.txt"]
        elif name == "malloc_buf":
            files = [EXTRA / "malloc_buf-MIT.txt"]
        elif name == "clipboard-win":
            files = [EXTRA / "clipboard-win-BSL.txt"]
        elif name == "hexf-parse":
            files = [EXTRA / "CC0-1.0.txt"]
        elif name == "zbus_xml":
            files = [EXTRA / "zbus-MIT.txt"]
    for path in files:
        yield path.read_text(encoding="utf-8-sig").strip()
    if name == "epaint_default_fonts":
        for filename, label in FONT_COPYRIGHT.items():
            yield label + "\n\n" + (base / "fonts" / filename).read_text(encoding="utf8").strip()


def collect(out, folder, targets, flags=()):
    packages = {}
    for target in targets:
        for pkg in runtime(folder, target, flags):
            packages[pkg["id"]] = pkg
    attachments = defaultdict(list)
    index = ["CellWeft · Cargo runtime dependencies", ", ".join(targets), "",
             "The accompanying LICENSE and NOTICE apply to CellWeft.",
             "Dependencies retain their own licenses. The Apache-2.0 text is in LICENSE.",
             "The list includes alternative license texts where provided upstream.",
             "Review platform libraries, assets and any added dependencies separately.", ""]
    missing = []
    for identity, p in sorted(packages.items()):
        label = p["name"] + " " + p["version"]
        license_id = p["license"] or "unspecified"
        index.append(f"{label}  |  {license_id}  |  {p['repository'] or identity}")
        # Preserve the attribution published in Cargo metadata for packages
        # whose workspace-level boilerplate does not name every contributor.
        authors = [re.sub(r"\s*<[^>]*>", "", author).strip() for author in p["authors"]]
        if any(authors):
            index.append("  Authors: " + ", ".join(filter(bool, authors)))
        notices = list(attribution(p))
        if not notices and "Apache-2.0" not in license_id:
            missing.append(label)
        for body in notices:
            attachments[body].append(label)
    if not packages:
        sys.exit("No external dependencies found. Check the workspace and build flags.")
    if missing:
        index.extend(["", "Manual license text review required: " + ", ".join(missing)])
        print(index[-1], file=sys.stderr)
    for body, libraries in attachments.items():
        index.extend(["", "=" * 72, ", ".join(libraries), "", body])
    out.mkdir(parents=True, exist_ok=False)
    for name in ("LICENSE", "NOTICE"):
        shutil.copyfile(ROOT / name, out / name)
    (out / "THIRD-PARTY.txt").write_text("\n".join(index) + "\n", encoding="utf8")
    return missing


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new output directory")
    parser.add_argument("--project", type=Path, default=ROOT, help="directory containing Cargo.toml")
    parser.add_argument("--target", action="append", help="target triple, repeat for a combined distribution")
    parser.add_argument("--package")
    parser.add_argument("--features")
    parser.add_argument("--no-default-features", action="store_true")
    args = parser.parse_args()
    args_list = []
    if args.package:
        args_list.append("--package=" + args.package)
    if args.no_default_features:
        args_list.append("--no-default-features")
    if args.features:
        args_list.append("--features=" + args.features)
    if collect(args.output, args.project, args.target or [host_target()], args_list):
        raise SystemExit(1)
    print(args.output)
