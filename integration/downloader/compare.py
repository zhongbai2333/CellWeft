"""Run the adapter checks on temporary HEAD archives. Never start the downloader."""
import argparse
import io
import json
import os
import re
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FEATURE = "preview-ui"


def snapshot(repo, out):
    def git(*args):
        return subprocess.check_output(["git", "-C", repo, *args])

    commit = git("rev-parse", "HEAD").decode().strip()
    print(out.name, commit, flush=True)
    with zipfile.ZipFile(io.BytesIO(git("archive", "--format=zip", commit))) as files:
        files.extractall(out)


def check_field_list(app):
    """Catch drift before relying on the field-by-field migration table."""
    model = (app / "src/ui/tui/config_model.rs").read_text(encoding="utf8")
    fields = model.split("enum ConfigField {", 1)[1].split("}", 1)[0]
    keys = re.findall(r"^    (\w+),", fields, re.MULTILINE)
    checklist = (HERE / "MIGRATION.md").read_text(encoding="utf8")
    errors = [key for key in keys if checklist.count(f"`{key}`") != 1]
    if errors or len(keys) != 43:
        raise ValueError(f"Review ConfigField coverage ({len(keys)} items): {errors}")
    print(f"checked {len(keys)} configuration field names against MIGRATION.md", flush=True)


def patch_copy(app):
    manifest = app / "Cargo.toml"
    text = manifest.read_text(encoding="utf8")
    if re.search(r"(?m)^cellweft\s*=", text):
        raise ValueError("Use the pre-integration downloader snapshot described in MIGRATION.md.")
    if "[workspace]" in text or FEATURE in text:
        raise ValueError("Unexpected workspace or existing preview feature. Review the probe.")
    if text.count("[features]") != 1 or text.count("[dependencies]") != 1:
        raise ValueError("Unexpected downloader manifest")
    options = {"cellweft": ROOT / "crates/cellweft", "shelf-check": HERE / "shelf-check"}
    declarations = []
    for name, folder in options.items():
        path = json.dumps(folder.as_posix(), ensure_ascii=False)
        declarations.append(
            f"{name} = {{ path = {path}, optional = true, default-features = false }}"
        )
    text = text.replace("[features]", '[features]\npreview-ui = ["dep:cellweft", "dep:shelf-check"]')
    text = text.replace("[dependencies]", "[dependencies]\n" + "\n".join(declarations))
    manifest.write_text(text + "\n[workspace]\n", encoding="utf8")
    with (app / "src/ui/tui/mod.rs").open("a", encoding="utf8") as f:
        f.write("\n" + (HERE / "probe.rs").read_text(encoding="utf8"))


def compare(downloader, api):
    with TemporaryDirectory(prefix="cw-compare-") as tmp:
        folder = Path(tmp).resolve()
        app = folder / "Tomato-Novel-Downloader"
        env = os.environ.copy()
        target = Path(env.get("CARGO_TARGET_DIR", folder / "target")).resolve()
        for repo in (downloader, api):
            if any(p.is_relative_to(repo.resolve()) for p in (target, folder)):
                raise ValueError("Keep the build cache and temp folder outside both checkouts")
        env["CARGO_TARGET_DIR"] = str(target)
        snapshot(downloader, app)
        snapshot(api, folder / "Tomato-Novel-Official-API")
        check_field_list(app)
        patch_copy(app)

        def cargo(*args):
            try:
                return subprocess.check_output(["cargo", *args], cwd=app, env=env, text=True)
            except subprocess.CalledProcessError as error:
                # Preserve the failed test name and its diagnostic output.
                if error.output:
                    print(error.output, flush=True)
                raise

        listing = ("tree", "--prefix", "none", "-e", "normal", "--no-dedupe")
        # The new optional dependencies require a new lock only in this copy.
        if any(line.startswith(("cellweft", "shelf-check")) for line in cargo(*listing).splitlines()):
            raise ValueError("Optional UI leaked into the normal build")
        for line in sorted(set(cargo(*listing, "--locked", "--features", FEATURE).splitlines())):
            if line.startswith(("ratatui ", "crossterm ", "cellweft ", "shelf-check ")):
                print(line.split(" (")[0], flush=True)
        cargo("check", "--locked")
        for features in ("", "no-official-api", "official-api,tts-native,clipboard"):
            flags = ["--features", FEATURE]
            if features:
                flags = ["--no-default-features", "--features", features + "," + FEATURE]
            print("Checking", features or "default", flush=True)
            cargo("check", "--locked", *flags)
            results = cargo(
                "test", "--locked", *flags, "--", "cellweft_probe::",
                "ui::web::router::tests::", "--nocapture",
            )
            print(results, flush=True)
            for message in (
                "matched 1008 chapter cases",
                "matched 28 literal ID cases",
                "verified search, explicit selection, return and direct ID",
                "root_and_subpath_serve_assets_apis_and_downloads ... ok",
                "subpath_login_cookies_authorize_only_protected_routes ... ok",
            ):
                if message not in results:
                    raise ValueError("Missing check: " + message)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("downloader", type=Path)
    parser.add_argument("--api", type=Path)
    args = parser.parse_args()
    src = args.downloader.resolve()
    compare(src, args.api or src.parent / "Tomato-Novel-Official-API")
