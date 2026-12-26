# 开发试用版验证记录

本次验证在 Apple Silicon macOS 27.4 上执行。使用 Rust 1.98.0、Ratatui 0.30.2、Crossterm 0.29.0、Ratzilla 0.3.1、wasm-bindgen 0.2.131，另用 Rust 1.90.0 复核最低声明版本。额外工具链、模拟器和构建实验均隔离在本次验证环境。

## 结论与证据

| 环境 | 做了什么 | 结论 |
|---|---|---|
| 本机 Rust | `cargo test --locked --workspace`，包含 1 个文档测试 | 30 个通过。另通过格式、Clippy 拒绝警告、无默认功能构建检查与 rustdoc 警告检查 |
| Rust 1.90.0 | 本机工作区测试、Wasm 工作区 `cargo check` | 30 个测试通过，目标检查通过 |
| macOS 进程 | 调试与 release 的两个示例。管道、伪终端、保存重载、冲突、鼠标、触控、F6、退出恢复终端 | 通过，覆盖 6 组宿主检查 |
| Linux x86-64 | musl 静态构建，QEMU TCG 离线启动 Alpine 内核 6.18.60-0-virt，执行编译出的测试程序及两个示例的线性模式 | 29 个非文档测试通过，中文和 emoji 保存、重载通过。未验证 Linux 图形终端的实际渲染 |
| Linux GNU | x86-64 和 ARM64 的工作区含测试目标 | `cargo check` 通过 |
| Windows | MSVC x86-64 目标检查，LLVM-MinGW 下 x86-64 与 ARM64 的 gnullvm 目标链接两个示例 | 4 个 PE 可执行文件链接成功。该交叉构建引用 `libunwind.dll`，未做分发包与 Windows 实机运行 |
| 浏览器 | Chromium 158.0.8127.37 与 Playwright WebKit 27.2，Playwright 1.66.1 和 axe-core 4.11.0 | 每个引擎各通过 8 组场景。所审计的页面状态无 axe 违规项 |
| iOS Safari | Xcode 27.2，iPhone 16 Pro 模拟器，iOS 27.2，XCUITest 操作 Safari | 通过点按、数字键盘、取消编辑、上滑、搜索、确认弹窗、横竖屏和底部输入框可见性检查 |
| iOS / Android Rust | `aarch64-apple-ios`、`aarch64-apple-ios-sim`、`aarch64-linux-android` | 仅 `cellweft-core` 目标检查通过，未构建原生 App |
| 独立应用 | 将[教程示例](GUIDE.md)放到工作区外的独立 Cargo 包，路径依赖当前框架，构建并打包 | 线性设置行宽为 42，Chromium 与 WebKit 验证错误定位、按钮、面板、窄屏字符视图与保存 |
| 体积 | 独立项目分别构建空程序、纯核心与 JSON、带或不带系统剪贴板的宿主及 5、100、1,000 项表单 | [测量方法和完整结果](PLATFORMS.md) |
| 本机试用目录 | macOS ARM64 上用 [package-demo.py](../scripts/package-demo.py) 组装后，在其他工作目录调用六个启动脚本，再运行完整的原生进程测试 | 通过。网页入口关闭自动打开选项，由 Chromium 访问本机临时端口，修改并保存后切到第二个示例 |

这些结果描述当次运行。Git 仓库只保留测试源码、说明与代表性截图。本地 `target/verification` 中的临时证据和 `target/site` 中的静态产物可随 Cargo 构建目录一起清除。

## 重点回归

- **共享夹具。** [reading.json](../tests/reading.json)规定最终缩进、标题开关、目录、字体键、文字大小、含组合字符和家庭 emoji 的名称，以及主题偏好。终端、线性、Web 表单与 Web 字符视图分别操作并对照保存结果。
- **状态与输入。** 测试整数越界、重复标识、错误类型、禁用和只读、动态焦点回退、命令过滤、取消和重试、迟到任务、非法进度、历史和存储。使用 1,500 步可复现动作序列检查状态约束。
- **字符布局。** Ratatui TestBackend 覆盖 9 种宽度和 11 种高度的组合，含 1 × 1、24 × 6、40 × 12、80 × 24、120 × 40。检查长列表滚动、布局过期、弹窗遮挡、换行阅读与滑出按钮后松手。
- **终端进程。** 发送实际按键序列、括号粘贴、SGR 鼠标和触摸报告，检查备用屏幕、光标、鼠标、粘贴与 `stty` 恢复。线性模式只追加文本。持续发送 `status` 不阻塞任务。普通终端粘贴已覆盖，系统剪贴板的桌面权限和各发行版集成另测。
- **Web。** 场景为 `settings`、`profile`、`grid`、`input`、`persistence`、`touch`、`staleJob`、`draft`。检查四种主题、读屏树中唯一的表单控件、键盘导航、查找、选择范围、跨标签冲突、损坏与禁用存储、直接进入字符视图、无效草稿和转回表单。
- **触摸和软键盘。** 手机和平板的 11 步尺寸序列涵盖 320 × 568 到 1024 × 768，含横屏与回到竖屏。另测 280 至 1440 CSS 像素宽度。断言示例中可见的主要 HTML 控件达到 44 × 44，短单位不拆行，页面无横向溢出。Chromium 注入触摸拖动与合成输入，WebKit 使用合成事件覆盖输入法保护。Safari 模拟器使用系统软键盘，稳定后文本框底边位于 352 pt，键盘上沿位于 590 pt。这里的键盘检查未覆盖真人中文候选词选择。

## 复现默认检查

已安装原生 Rust、rustfmt、Clippy、Python 3、POSIX shell 时，从仓库根目录执行。

```sh
./scripts/check.sh
cargo build --locked --release --workspace
python3 scripts/test-native.py --bin-dir target/release
```

Windows 上也可以直接运行 Cargo 和 Python 命令。Python 脚本在 POSIX 上另外执行伪终端测试。`cargo test` 不需要浏览器或网络服务。

Web 工具链按[项目首页](../README.md#从源码构建-web)准备。CLI 版本必须匹配锁文件。Web 检查会排除 Crossterm、tempfile 和 arboard 等原生运行依赖。浏览器测试在本机临时端口提供静态站点，完成后关闭，测试时拦截外站请求。

```sh
./scripts/check.sh --web
npm ci --prefix scripts --ignore-scripts --no-audit --no-fund
(cd scripts && npx playwright install chromium webkit)
./scripts/check.sh --browser chromium webkit
```

`CHROME_BIN` 可以指向已安装的 Chrome。已有 `target/site` 时可单独执行 `node scripts/test-web.cjs chromium webkit`。例如只测触摸可运行 `CW_CASE=touch node scripts/test-web.cjs chromium`。每次修改 Web 或 Rust 源码后先重新打包，避免测试旧产物。

## 目标矩阵与测量

先安装所需目标的标准库，再指定检查项。无参数会依次检查[脚本](../scripts/check-targets.sh)中列出的全部目标。交叉检查不等于链接成功，链接也不等于完成了目标机器上的交互验证。

```sh
./scripts/check-targets.sh x86_64-pc-windows-msvc x86_64-unknown-linux-gnu
./scripts/check-targets.sh aarch64-apple-ios aarch64-apple-ios-sim aarch64-linux-android
cargo fetch --locked
python3 scripts/measure.py --web --out target/verification/size.json
python3 scripts/dependencies.py --check
```

需要复核 Windows 链接时，准备 LLVM-MinGW 和对应的 gnullvm 目标。分别设置 Cargo 链接器为 `x86_64-w64-mingw32-clang` 和 `aarch64-w64-mingw32-clang`。Linux 可在目标系统上执行工作区测试和示例。本次的 QEMU、Windows 交叉链接和 Safari XCUITest 属于额外环境验证，默认脚本不会配置这些设备或工具链。

## 仍待验证

- Firefox 的本机 Playwright 构建无法正常启动，出现配置目录与进程权限错误。未运行页面测试。
- Windows 实际终端、SSH、Termux 真机、Android 浏览器、实体 iPhone、真实中文输入法选词和不同显示比例下的字体回退。
- NVDA、VoiceOver、Orca、TalkBack 的读屏体验，见[人工验收表](ACCESSIBILITY.md)。自动化审计与实际读屏须分别记录。
- 超长表单的持续交互性能、启动内存、桌面 GUI 或原生手机包、真实业务接入与旧数据迁移。
