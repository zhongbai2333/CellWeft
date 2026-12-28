#!/usr/bin/env python3
"""Review the three locked Rust graphs, browser tooling and the Gradle wrapper.

The allowlist is for changes to metadata. It does not infer redistribution
rights or treat every entry in a lockfile as shipped code.
"""
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
MANIFESTS = (ROOT, ROOT / "native", ROOT / "integration/downloader/shelf-check")
WRAPPER_HASH = "81a82aaea5abcc8ff68b3dfcb58b3c3c429378efd98e7433460610fecd7ae45f"

# Match the complete reviewed expressions. A familiar word in a new AND/OR
# expression is not enough to pass. Legacy "MIT/Apache-2.0" is an alternative.
SINGLE = {"Apache-2.0", "MIT", "BSL-1.0", "CC0-1.0", "ISC", "Unicode-3.0", "Zlib"}
OPTIONS = {
    "MIT OR Apache-2.0", "Apache-2.0 OR MIT", "MIT/Apache-2.0", "MIT / Apache-2.0",
    "Apache-2.0/MIT", "Zlib OR Apache-2.0 OR MIT", "MIT OR Apache-2.0 OR Zlib",
    "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT", "Unlicense OR MIT",
    "MIT OR Zlib OR Apache-2.0", "BSD-3-Clause OR Apache-2.0",
    "BSD-3-Clause OR MIT OR Apache-2.0", "Unlicense/MIT", "BSD-2-Clause OR Apache-2.0 OR MIT",
    "MIT OR Apache-2.0 OR LGPL-2.1-or-later", "Apache-2.0 OR BSL-1.0",
    "0BSD OR MIT OR Apache-2.0",
}
COMBINED = {
    "unicode-ident": "(MIT OR Apache-2.0) AND Unicode-3.0",
    "dpi": "Apache-2.0 AND MIT",
    "epaint_default_fonts": "(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0",
}


def packages(folder):
    data = subprocess.check_output(
        ["cargo", "metadata", "--locked", "--all-features", "--format-version", "1"],
        cwd=folder,
    )
    return json.loads(data)["packages"]


def inspect():
    issues = []
    registry = {}
    for workspace in MANIFESTS:
        packages_here = packages(workspace)
        count = 0
        for package in packages_here:
            name = package["name"]
            license_id = package["license"]
            identity = name + " " + package["version"]
            if package["source"] is None:
                if license_id != "Apache-2.0" or package["publish"] != []:
                    issues.append(f"Review project metadata for {identity}")
                continue
            count += 1
            registry[package["id"]] = package
            if license_id and (license_id in SINGLE or license_id in OPTIONS
                               or COMBINED.get(name) == license_id):
                continue
            issues.append(f"Review {identity} ({license_id})")
        print(f"{workspace.relative_to(ROOT)}: {count} external packages")
    print(f"Rust union: {len(registry)} external package versions")
    print(dict(sorted(Counter(p['license'] or 'unknown' for p in registry.values()).items())))
    tests = json.loads((ROOT / "scripts/package-lock.json").read_text(encoding="utf-8"))
    for location, dep in tests["packages"].items():
        if not location:
            continue
        if not dep.get("dev") or dep.get("license") not in {"Apache-2.0", "MPL-2.0"}:
            issues.append(f"Review npm dependency {location}")
    wrapper = ROOT / "native/android/gradle/wrapper"
    digest = hashlib.sha256((wrapper / "gradle-wrapper.jar").read_bytes()).hexdigest()
    if digest != WRAPPER_HASH or not (wrapper / "NOTICE").is_file():
        issues.append("Recheck Gradle Wrapper binary and notices")
    return sorted(set(issues))


if __name__ == "__main__":
    issues = inspect()
    if issues:
        sys.exit("\n".join(issues))
    print("Known declarations. Check the selected target, bundled files and notices before shipping.")
