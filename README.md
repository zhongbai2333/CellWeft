# CellWeft

用一份 Rust 页面定义驱动终端、浏览器、桌面和手机。字段、布局、校验、撤销、任务和主题写一次。桌面用 egui，Android 用 Kotlin 与 Jetpack Compose，iOS 用 SwiftUI。三个 GUI 均在本机进程中运行，无需 WebView 或 Chromium。

**本地开发试用版** · Rust 1.90+ · 三个离线示例 · 无需业务服务器

[写第一个应用](docs/GUIDE.md) · [构建各平台与体积实测](docs/PLATFORMS.md) · [架构](docs/ARCHITECTURE.md) · [验证记录](docs/VERIFICATION.md) · [无障碍](docs/ACCESSIBILITY.md) · [路线图](docs/ROADMAP.md)

![排版工作台在 egui 中的双栏布局](docs/images/studio-egui.png)

| Android · Compose | iOS · SwiftUI | 手机浏览器 |
|:---:|:---:|:---:|
| ![Android 模拟器](docs/images/studio-android.png) | ![iPhone 模拟器](docs/images/studio-ios.png) | ![浏览器触摸表单](docs/images/studio-touch.png) |

[浏览器宽屏布局](docs/images/studio-web.png) · [同一页的字符视图](docs/images/studio-grid.png) · [手机字符视图与触控栏](docs/images/mobile-tui.png)

[iPad 竖屏双栏](docs/images/studio-ipad.png) · [Linux 虚拟机](docs/images/studio-linux.png) · [Windows 程序在 Wine 中运行](docs/images/studio-wine.png)

## 先试一分钟

在仓库根目录选择一条命令。加 `--memory` 只保存到当前会话。

```sh
cargo run --locked --manifest-path native/Cargo.toml -p cellweft-egui --example studio -- --memory
cargo run --locked -p cellweft-studio -- --memory
cargo run --locked -p cellweft-studio -- --accessible --memory
```

把正文字号调到 30 px 试着保存。标题为 26 px 时，页面会提示需要增大标题。将标题改到 36 px，查看预览，再保存。缩窄窗口或转动手机时，正文和标题会在左右并排与上下排列之间切换。字段 ID、编辑历史和已提交的值保持不变。

- **桌面**　点击数字可精确输入。Ctrl/⌘+K 查找，Ctrl/⌘+S 保存，Ctrl/⌘+Z 撤销，F1 帮助，F2 换主题。启动参数 `--app settings` 或 `--app profile` 可切换示例。在 macOS 可用 `./scripts/package-macos.sh` 生成双击打开的应用。
- **Android**　准备 JDK、SDK 与 NDK 后执行 `./scripts/build-android.sh :app:assemblePreview`。本地签名的预览包位于 `native/android/app/build/outputs/apk/preview/app-preview.apk`。
- **iOS**　在安装 Xcode 的 Mac 上运行 `./scripts/build-ios.sh`，打开 [CellWeftDemo.xcodeproj](native/ios/CellWeftDemo.xcodeproj)，选择模拟器运行。真机需要自行配置签名。具体工具链见[平台说明](docs/PLATFORMS.md)。
- **终端**　↑ ↓ 或 Tab 导航，← → 调整，回车操作，`/` 查找，`v` 预览，Ctrl+S 保存，`q` 退出。F6 携带当前值转入线性模式。需要至少 24 列、6 行。触屏终端可加 `--touch`，要求终端模拟器转发指针报告。
- **线性模式**　`--accessible` 与 `--linear` 等效。标准输入或输出被重定向时自动启用。输入 `?` 查看帮助，空行重读，`list` 列出项目，`go indent` 定位，`set 3` 修改，`view` 预览，`back` 返回，`save` 保存，`q` 退出。输出只追加文字。
- **浏览器**　默认使用语义表单。点“字符视图”切到与终端相同的字符绘制，Esc 返回。两个视图共用当前会话和编辑草稿。手机支持触控按钮、软键盘和双指缩放。

## 写自己的页面

```sh
python3 scripts/new-app.py ../MyReader --id reader
cd ../MyReader
./cw desktop
```

编辑新项目的 `src/lib.rs`。一个可重复使用的分组就是一个返回 `Block` 的函数。

```rust
use cellweft_core::prelude::*;

fn paragraph() -> Block {
    section("正文", [
        Field::slider("size", "正文字号", 18, 12, 32, "px"),
        Field::stepper("indent", "首行缩进", 2, 0, 4, "em"),
    ])
}

pub fn page() -> Session {
    Session::page("reader", "排版", columns([
        paragraph(),
        section("标题", [Field::switch("bold", "加粗", true)]),
    ])).expect("valid page").brand("书房")
}
```

替换页面时保留文件末尾的移动端工厂。`./cw terminal`、`./cw web`、`./cw desktop`、`./cw android`、`./cw ios` 使用同一页面。`./cw package` 将当前平台的桌面应用放到项目的 `dist`。生成的工程通过相对路径依赖这个仓库。详见[接入教程](docs/GUIDE.md)。

三个示例的业务代码都在 [examples/catalog](examples/catalog/src)。[排版工作台](examples/catalog/src/studio.rs)演示响应式分栏、跨字段校验和版式检查。[阅读样式](examples/catalog/src/settings.rs)演示原有扁平表单。[个人资料](examples/catalog/src/profile.rs)用 `guest` 触发检查失败，改为 `meadow_2` 可重试。预览为纯文本示意，未实现 EPUB 导出，未接入下载器。

## 从源码构建 Web

首次需要匹配版本的 Rust 标准库和 wasm-bindgen CLI。以下示例使用 rustup 与 POSIX shell。

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
./scripts/build-web.sh
python3 scripts/preview.py --studio
```

`target/site` 可作为静态目录部署，网页运行无需 Node.js。预览仅监听本机，Ctrl+C 停止。可以加 `--grid`、`--profile`、`--no-open` 或 `--port 0`。默认端口下可打开[排版工作台](http://127.0.0.1:8080/studio/)、[字符视图](http://127.0.0.1:8080/studio/?view=grid)、[阅读样式](http://127.0.0.1:8080/)与[个人资料](http://127.0.0.1:8080/profile/)。

macOS 和 Linux 构建完 Web 后，还可以运行 `cargo build --locked --release --workspace` 和 `python3 scripts/package-demo.py`。`dist/` 下会生成终端和 Web 试用目录，含三个程序和八个启动脚本。macOS 可双击 `.command` 文件。

## 数据与验证

终端和 egui 默认共用 `XDG_CONFIG_HOME`、`APPDATA` 或 `~/.config` 下的 `cellweft/<应用ID>.json`，支持 `--state PATH`。浏览器使用当前来源的 localStorage。手机各自写入应用私有目录。各设备之间不自动同步。存储为本地明文，勿使用真实凭证。遇到损坏或外部修改时保留原内容。

```sh
./scripts/check.sh
./scripts/check.sh --browser chromium webkit
./scripts/check-gui.sh
./scripts/check-gui.sh android
./scripts/check-gui.sh ios
```

终端和 Web 的构建不依赖图形工作区。移动验证需要平台 SDK。详情见[复现步骤](docs/VERIFICATION.md)。真实读屏和手机输入法仍需人工验收。

项目名和 API 尚未冻结，各包使用 `publish = false`。许可证及对外发布由项目所有者决定。[基础依赖清单](docs/DEPENDENCIES.md) · [GUI 依赖清单](docs/GUI-DEPENDENCIES.md)
