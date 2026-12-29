# CellWeft

[English](README.en.md) · [上手指南](docs/GUIDE.md) · [示例与截图](docs/EXAMPLES.md) · [平台支持](docs/PLATFORMS.md) · [Apache-2.0](LICENSE)

**用 Rust 写一份 TUI，让它在终端、浏览器、桌面和手机上都能操作。** CellWeft 用字符格描述文字、边框、控件和点击区域。页面会随可用空间重排，键盘、触摸和读屏共享一份状态。

![排版工作台在 egui 中的分组导航、双栏编辑与实时样张](docs/images/m10-studio-egui.png)

| Android · Compose | iOS · SwiftUI | 手机浏览器 |
|:---:|:---:|:---:|
| ![Android 模拟器](docs/images/m10-studio-android.png) | ![iPhone 模拟器](docs/images/m10-studio-iphone.png) | ![手机网页的字符界面](docs/images/m10-studio-touch.png) |

[终端实测](docs/TERMINAL.md) · [宽屏浏览器](docs/images/m10-studio-web.png) · [Android 大字号](docs/images/m10-studio-android-large.png) · [iPad](docs/images/m10-studio-ipad.png) · [可交互的字符画](docs/images/gallery.gif)

## 先试一分钟

使用近期稳定版 Rust，工作区声明的最低版本为 1.90。源码预览版的 API 仍在迭代，尚未发布至 crates.io。

```sh
git clone https://github.com/zhongbai2333/CellWeft.git
cd CellWeft
cargo run --locked -p cellweft-studio -- --memory
```

按 ↑ ↓ 移动，← → 调整，回车编辑，`v` 预览，Ctrl+S 保存，`q` 退出。按 F6 可以带着当前草稿切到只追加文本的线性模式。`--memory` 让本次试用只在内存中保留数据。

| 想看什么 | 在仓库根目录运行 |
|---|---|
| 从一开始就使用线性模式 | `cargo run --locked -p cellweft-studio -- --accessible --memory` |
| 字符画、表格和动画 | `cargo run --locked -p cellweft-gallery -- --memory` |
| 可跳过的开屏、确认框和横幅 | `cargo run --locked -p cellweft-gallery --example layers -- --memory` |
| [页面淡入淡出](docs/NAVIGATION.md#页面和菜单过渡)、后台任务和取消 | `cargo run --locked -p cellweft-gallery --example flow -- --memory` |
| egui 桌面窗口 | `cargo run --locked --manifest-path native/Cargo.toml -p cellweft-egui --example studio -- --memory` |

## 写自己的页面

```sh
python3 scripts/new-app.py ../MyReader --id reader
cd ../MyReader
./cw check-layout --outline
./cw render 160x40
./cw scene 40x32 --touch
./cw desktop
```

`check-layout --outline` 按文档顺序列出标题、读数、首个正文操作和焦点。`check-layout` 会列出从窄屏到超宽屏的布局，检查控件越界、重叠和触摸尺寸。`render` 输出无颜色的终端首帧，`scene` 输出当前视口的样式、分栏、热区与语义 JSON。编辑新项目的 `src/lib.rs`。一个可重复使用的分组就是一个返回 `Block` 的函数。

```rust
use cellweft_core::prelude::*;

fn body() -> Block {
    section("正文", [
        Field::slider("size", "正文字号", 18, 12, 32, "px"),
        Field::stepper("indent", "首行缩进", 2, 0, 4, "em"),
    ])
}

pub fn page() -> Session {
    Composition::workbench(columns([
        body(),
        section("标题", [Field::switch("bold", "加粗", true)]),
    ]))
        .build("reader", "排版").expect("valid page")
        .brand("书房")
        .style(Style::default().gap(3, 1).switches(SwitchStyle::Track))
        .panel("样式预览", |v| {
            let Value::Number(size) = v["size"] else { unreachable!() };
            let Value::Number(indent) = v["indent"] else { unreachable!() };
            let title = if v["bold"] == Value::Flag(true) { "粗体" } else { "常规" };
            format!("正文 {size} px · 标题 {title}\n\n{}灯塔亮了。", "　".repeat(indent as usize))
        })
}
```

替换页面时保留文件末尾的移动端工厂。`./cw terminal`、`./cw web`、`./cw desktop`、`./cw android`、`./cw ios` 使用同一页面。`./cw package` 将当前平台的桌面应用放到项目的 `dist`。生成的工程通过相对路径依赖这个仓库。详见[接入教程](docs/GUIDE.md)。

## 同一份页面怎样适应不同设备

- **终端和线性模式** 用 Ratatui 绘制，线性模式逐行接收命令并在末尾追加输出。实际字形及终端鼠标事件由模拟器决定。参见[终端](docs/TERMINAL.md)和[无障碍](docs/ACCESSIBILITY.md)。
- **浏览器** 使用 Wasm、分块绘制和可访问的 DOM 控件。支持缩放、触摸、键盘和输入法，静态部署无需业务服务器。
- **桌面和手机** egui、Kotlin Compose 和 SwiftUI 承载相同的字符布局，无需 WebView。编译手机应用需要对应的 SDK。见[构建与体积实测](docs/PLATFORMS.md)。
- **排版** 宽屏可以并排放置分组、编辑区和预览。窄屏会收起次要区域，保留焦点、编辑值和返回位置。图形宿主会[校准中英文和数字的视觉中心](docs/LAYOUT.md#中英文和数字混排)，无需附带中文字库。

## 从源码构建 Web

首次需要匹配版本的 Rust 标准库和 wasm-bindgen CLI。以下示例使用 rustup 与 POSIX shell。

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
./scripts/build-web.sh
python3 scripts/preview.py --studio
```

`target/site` 可作为静态目录部署，网页运行无需 Node.js。预览仅监听本机，Ctrl+C 停止。可加 `--gallery`、`--monitor`、`--adjust`、`--flow`、`--layers`、`--profile`、`--no-open` 或 `--port 0`。默认端口下可打开[潮汐观测站](http://127.0.0.1:8080/gallery/)、[排版工作台](http://127.0.0.1:8080/studio/)、[阅读样式](http://127.0.0.1:8080/)和[个人资料](http://127.0.0.1:8080/profile/)。旧 `--grid` 参数和 `?view=grid` 链接仍可使用。

[完整的打包步骤](docs/EXAMPLES.md#打包终端和-web-示例) · [已有 Rust 项目接入](docs/GUIDE.md#在现有项目里接入终端与-web)

## 从哪里继续

| 目标 | 入口 |
|---|---|
| 定义页面和视觉层级 | [布局与样式](docs/LAYOUT.md) · [构图预设](docs/COMPOSITION.md) · [控件辨识](docs/INTERACTION.md) |
| 编写新的交互 | [控件、字符画与动画](docs/COMPONENTS.md) · [导航、恢复与任务](docs/NAVIGATION.md) · [覆盖层、开屏与横幅](docs/OVERLAYS.md) |
| 试用一套多页流程 | [离线书目样板](integration/downloader/README.md) · [迁移清单](integration/downloader/MIGRATION.md) |
| 参与开发 | [贡献说明](CONTRIBUTING.md) · [架构](docs/ARCHITECTURE.md) · [路线图](docs/ROADMAP.md) · [验证记录](docs/VERIFICATION.md) |

## 数据与验证

终端和 egui 默认共用 `XDG_CONFIG_HOME`、`APPDATA` 或 `~/.config` 下的 `cellweft/<应用ID>.json`，支持 `--state PATH`。浏览器使用当前来源的 localStorage。手机各自写入应用私有目录。各设备之间不自动同步。存储为本地明文，勿使用真实凭证。遇到损坏或外部修改时保留原内容。

自动测试覆盖键盘、触摸、布局和可访问性树。真实手机输入法、读屏语音、终端字体及部分平台的交互仍需人工验收。验证范围见[记录](docs/VERIFICATION.md)。

## 许可证

CellWeft 自有代码采用 [Apache-2.0](LICENSE)。准备分发应用时，见 [NOTICE](NOTICE) 和[上游依赖、字体与分发清单](docs/LICENSING.md)。
