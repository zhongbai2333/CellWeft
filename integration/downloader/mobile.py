"""Create disposable native hosts for the exact same offline shelf-check crate."""
import argparse
import json
import os
from pathlib import Path
import runpy
from shutil import copyfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ID = "shelfcheck"


def replace(path, before, after, *, count=1):
    text = path.read_text(encoding="utf-8")
    if text.count(before) != count:
        raise ValueError(f"Unexpected template in {path.name}")
    path.write_text(text.replace(before, after), encoding="utf-8")


def generate(dest):
    dest = dest.expanduser().absolute()
    if dest.is_symlink() or dest.exists():
        raise FileExistsError(f"已有目录，不覆盖 {dest}")
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest = dest.parent.resolve() / dest.name
    scaffold = runpy.run_path(str(HERE.parents[1] / "scripts" / "new-app.py"))
    with TemporaryDirectory(dir=dest.parent) as tmp:
        stage = Path(tmp) / "project"
        scaffold["generate"](stage, dest, ID, ["components"], "flow")
        # Use a path dependency. Editing the sample never requires copying
        # business logic, data, or a second version of the page tree.
        source = os.path.relpath(HERE / "shelf-check", dest).replace(os.sep, "/")
        with (stage / "Cargo.toml").open("a", encoding="utf-8") as out:
            out.write("\nshelf-check = { default-features = false, path = " +
                      json.dumps(source, ensure_ascii=False) + " }\n")
        (stage / "src/lib.rs").write_text('''pub use shelf_check::application as page;

#[cfg(feature = "mobile")]
fn application(id: &str) -> Option<cellweft_core::Session> {
    (id == "shelfcheck").then(page)
}

#[cfg(feature = "mobile")]
cellweft_bridge::export!(application);
''', encoding="utf-8")
        android = stage / "native/android/app/src/main"
        replace(android / "java/dev/cellweft/appshelfcheck/MainActivity.kt",
                "CellWeftScreen(page, onExit", "CellWeftScreen(page, persistent = false, onExit")
        replace(android / "AndroidManifest.xml", 'android:label="shelfcheck"', 'android:label="书目检索"')
        ios = stage / "native/ios"
        replace(ios / "CellWeftDemo.xcodeproj/project.pbxproj",
                "INFOPLIST_KEY_CFBundleDisplayName = shelfcheck;",
                'INFOPLIST_KEY_CFBundleDisplayName = "书目检索";', count=2)
        replace(ios / "Demo/CellWeftDemo.swift", 'page: "shelfcheck"', 'page: "shelfcheck", storage: .memory')
        tests = HERE / "mobile-tests"
        copyfile(tests / "ShelfCheckUITests.swift", ios / "UITests/CellWeftUITests.swift")
        app = stage / "native/android/app"
        build = (HERE.parents[1] / "native/android/app/build.gradle").read_text(encoding="utf-8")
        (app / "build.gradle").write_text(build.replace("dev.cellweft.demo", "dev.cellweft.appshelfcheck"),
                                          encoding="utf-8")
        package = app / "src/androidTest/java/dev/cellweft/appshelfcheck"
        package.mkdir(parents=True)
        copyfile(tests / "ShelfCheckTest.kt", package / "ShelfCheckTest.kt")
        (stage / "README.md").write_text(
            "# 书目检索 · 离线移动样板\n\n"
            "原生壳共用 shelf-check 的 application()。只含虚构书，不联网，不产生书籍文件。\n\n"
            "在本目录运行 `./cw android` 或 `./cw ios`。首次构建生成 Cargo.lock。"
            "保留与 CellWeft 源码的相对位置，修改页面请编辑原样板。\n", encoding="utf-8")
        stage.rename(dest)
    return dest


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    print(generate(parser.parse_args().directory))
