# CellWeft

一个独立的 Rust UI 框架实验。目标是让应用只定义一次控件、动作和焦点规则，在本地终端和浏览器使用同一套字符界面，同时保留线性文本操作途径。

**当前阶段 M0 · 可运行的概念验证。** 设置示例只有三项，数值只在本次运行中保留。没有网络服务、下载器依赖或真实 EPUB 导出。线性模式尚未经过读屏用户验收。

[项目规划](docs/ROADMAP.md) · [架构与取舍](docs/ARCHITECTURE.md) · [验证记录与复现](docs/VERIFICATION.md)

## 直接试用

在仓库根目录使用 Rust 2024 工具链。已验证的本地版本为 Rust 1.98.0。

```sh
cargo run --locked -p cellweft-settings
```

用 ↑ ↓ 移动焦点，← → 调整数值或关闭、开启开关，空格切换开关。原生终端也支持 Tab、Shift+Tab，按 q 或 Esc 退出。极小窗口需放大到至少 24 列、6 行。

```sh
cargo run --locked -p cellweft-settings -- --linear
```

线性模式使用标准输入输出，每次输入后回车。输入 n 或 p 切换项目，+ 或 - 调整，t 切换开关，空行重读，q 退出。无需备用屏幕或鼠标。

### Web 示例

安装与 Cargo.lock 一致的 wasm-bindgen CLI 及 WASM 标准库。以下以 rustup 和 POSIX shell 为例，安装工具只需做一次。

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
./scripts/build-web.sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory target/site
```

访问 [本地预览](http://127.0.0.1:8080/)，按 Tab 或点击字符区域使其获得焦点，再使用方向键和空格。已构建的 target/site 可以单独提供静态服务。当前网页验证键盘和缩放，未实现触屏操作。

## 仓库边界

| 路径 | 当前责任 |
|---|---|
| [crates/core](crates/core/src/lib.rs) | 零依赖表单模型、稳定控件 ID、焦点、动作、数值范围和开关 |
| [crates/ratatui](crates/ratatui/src/lib.rs) | 原生与 Web 共用的字符布局、焦点标记、小窗口滚动 |
| [examples/settings](examples/settings/src/main.rs) | 唯一的示例表单定义及 Crossterm、Ratzilla 两个入口 |
| [linear.rs](examples/settings/src/linear.rs) | 线性文本适配实验，与界面共用状态和操作 |
| [scripts](scripts) | 原生检查、Web 打包和浏览器冒烟测试 |

执行 `./scripts/check.sh` 运行格式、测试和 Clippy 检查。已安装 WASM 目标时可以加 `--web`。运行浏览器检查见[验证说明](docs/VERIFICATION.md)。

仓库工作名暂定 CellWeft。当前各包均禁用发布。项目名称、许可证和首个公开版本将在对外发布前单独确定。
