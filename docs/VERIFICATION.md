# 多平台开发版验证记录

本轮在 Apple Silicon Mac 上构建。主工具链为 Rust 1.98.0、Xcode 27.2、JDK 21、Android SDK 36 和 NDK r26b，另用 Rust 1.90.0 复核声明的最低版本。下面将实际窗口、虚拟机、模拟器、兼容层和编译检查分开记录。

## 本轮结果

| 环境 | 验证方式与结论 |
|---|---|
| 基础 Rust 工作区 | 36 项测试通过，含文档示例。通过 rustfmt、Clippy 拒绝警告、无默认功能检查、rustdoc 拒绝警告与 Wasm 构建检查 |
| GUI Rust 工作区 | 6 项 egui 测试与 4 项 C 接口测试通过。通过 rustfmt、所有功能的 Clippy 和 rustdoc。包含真正的 egui 帧、指针与键盘事件 |
| 最低 Rust 1.90.0 | 两个工作区合计 46 项测试通过。Wasm 基础工作区、iOS 和 Android ARM64 的移动运行库目标检查通过 |
| macOS 终端 | 调试、release 和打包后执行 8 组进程测试，覆盖管道、伪终端、粘贴、鼠标、触摸、窗口缩放、保存冲突、终端恢复、F6 与线性模式 |
| 浏览器 | Chromium 158.0.8127.37 和 Playwright WebKit 27.2 各 9 组场景通过，所审计页面无 axe-core 4.11.0 违规项 |
| macOS 桌面 | 实际运行 egui + OpenGL 并检查中文截图。通用 .app 含 ARM64 和 x86_64，通过签名校验，用系统工作区启动 ARM64 应用、检查就绪并正常退出 |
| Linux 桌面 | x86_64 GNU 应用在无网络的 QEMU TCG 虚拟机中运行。Alpine 6.18.60 内核、Debian 用户空间、Xvfb 和 Mesa 软件渲染。检查了中文窗口、鼠标点按、F2 换色和 Ctrl+S 写入，缩进为 3，主题为 1。Zig 交叉链接器提示忽略旧的链接优化参数，链接成功 |
| Windows 桌面 | MSVC x86_64 目标检查通过。使用 LLVM-MinGW 交叉链接 GNU 目标的 PE。Wine 10 的隔离 X11 环境能启动、显示中文、换色和保存。读回文档的缩进为 3，主题为 1。未做原生 Windows 验收 |
| Android 原生 | Kotlin Compose 应用和 AAR 构建成功。两个模块 Lint Debug 均无问题。Android 15 / API 35 的 ARM64 模拟器上执行 6 项 Compose 测试。另安装双架构优化预览 APK，将缩进从 2 em 调到 3 em，保存、强制结束、冷启动后仍为 3 em。校验了 APK 签名、ZIP 和 ELF 段对齐及 ABI 完整性，演示和独立工程的已安装 APK 与交付文件逐字节一致 |
| iOS 原生 | iPhone 16 Pro 和 11 英寸 iPad Air M4 模拟器，系统 27.2，各通过 6 项 XCUITest。另用独立测试宿主指向交付的 release 应用，确认两个模拟器中的可执行文件与试用包逐字节一致。Swift 包链接本地 XCFramework，模拟器双架构和设备 ARM64 的 release 版本均已构建。设备版未签名 |
| 独立工程 | `new-app.py` 创建 `folio`。通过终端快照、macOS egui 运行、Chromium 修改保存和切换字符视图、仅 ARM64 的 Android 预览包启动、独立 Xcode 工程一项 UI 测试。iPhone 模拟器启动了预编译的独立应用，核对了二进制。Linux 虚拟机和 Wine 均启动了独立应用并保存带有 `folio` 标识和新主题的文档 |
| 开发者流程 | 拒绝覆盖已有目录、同名桌面应用和非法标识。含中文、空格及符号链接的路径可生成和构建。自动编译运行 README 和教程的 Rust 片段，检查终端、桌面、手机各自的依赖树。打包命令生成了两个具有各自标识的通用 Mac 应用，均能启动并正常退出 |
| 本机试用目录 | 从其他工作目录调用全部 8 个启动器。终端启动器读取快照，Web 启动器在临时回环端口由 Chromium 验证页面和启动视图，结束后关闭进程 |
| 干净源码 | 将 `git archive` 解压到带中文和空格的目录，重新生成 Rust 桥接库。基础及 Web、GUI、Android 离线构建检查和 iOS 模拟器及设备构建检查均通过。使用本机已安装的工具链及依赖缓存 |

[平台说明](PLATFORMS.md)给出构建方法、实际包体和 5、100、1,000 个字段的独立测量。自动化不覆盖真实读屏、实际安装后磁盘大小或商店审核。

## 重点回归

- [reading.json](../tests/reading.json) 固定缩进、标题、目录、字体键、字号、含组合字符和家庭 emoji 的名字以及主题偏好。终端、线性、Web 两种视图、桌面动作和移动 C 接口对照同一文档。移动端还会关闭句柄并重开保存目录。
- [布局测试](../crates/core/tests/layout.rs) 检查分组继承、重复 ID 定位、布局错误、折行阈值、展示方式切换后的文档兼容。字符布局另测极小窗口、点按、滚动、弹窗遮挡和过期布局。
- [egui 测试](../native/desktop/src/tests.rs) 检查指针、方向键、命令查找后继续编辑、宽窄切换、中文草稿、保存、历史、任务、关闭窗口和四套主题。最小桌面窗口 380 × 390。
- [桥接测试](../native/mobile/tests/roundtrip.rs) 检查非法请求、错误版本、未知页面、线程归属、独立会话、句柄回收、过期任务、校验和确认弹窗范围。
- [Android 测试](../native/android/app/src/androidTest/java/dev/cellweft/demo/CellWeftTest.kt) 覆盖选择项、分段按钮、开关、数字输入、滑块、校验、搜索、组合字符、只读、取消、再次启动任务、主题、放弃修改和两个编辑器的持久化冲突。另检查 320 dp、1.6 倍字体、横屏、旋转保留修改、保存并重启。预览包没有 INTERNET 权限。
- [iOS 测试](../native/ios/UITests/CellWeftUITests.swift) 覆盖旋转后真正切成两列、历史、编辑、选择、预览、放弃修改、滑块、错误提示、查找、分段按钮、任务、只读和模拟器独立目录的重启恢复。旋转后等底栏就位再点按，滚动后确认按钮完整露出，检查“放弃修改”的触摸范围至少为 44 × 44 点。另检查了标准超大、无障碍中号和最大动态字体。
- [Web 测试](../scripts/test-web.cjs) 包含 `settings`、`profile`、`grid`、`input`、`persistence`、`touch`、`staleJob`、`draft` 和 `studio`。覆盖 280 至 1440 CSS 像素，主触控按钮至少 44 × 44，跨标签冲突、无效草稿、输入法合成保护、横竖屏与重排后保留文本选区。模拟输入不能替代真人中文选词。

## 复现 Rust 和网页检查

需要 Rust、rustfmt、Clippy、Python 3 和 POSIX shell。默认检查无需移动端 SDK。GUI 检查另需桌面构建依赖和独立消费方的 Cargo 缓存或网络。

```sh
./scripts/check.sh
./scripts/check-gui.sh
cargo build --locked --release --workspace
python3 scripts/test-native.py --bin-dir target/release
```

Web 使用[首页的工具链](../README.md#从源码构建-web)。测试在本机临时端口提供站点，拦截外站请求。`CHROME_BIN` 可指向本机 Chrome。

```sh
./scripts/check.sh --web
npm ci --prefix scripts --ignore-scripts --no-audit --no-fund
(cd scripts && npx playwright install chromium webkit)
./scripts/check.sh --browser chromium webkit
CW_CASE=studio node scripts/test-web.cjs chromium
```

预先安装目标标准库后可以交叉检查。无参数的基础脚本会检查更多终端目标。`--gui` 选择独立 GUI 工作区，手机检查会编译包含应用工厂的运行库。

```sh
./scripts/check-targets.sh x86_64-pc-windows-msvc x86_64-unknown-linux-gnu
./scripts/check-targets.sh --gui
python3 scripts/dependencies.py --check
python3 scripts/dependencies.py --gui --check
```

## 复现移动端检查

按[平台说明](PLATFORMS.md)准备目标工具链。Android 构建命令包含 Lint、测试 APK、R8 release 和带调试签名的 preview。检查脚本确认每个声明的 ABI 都有相应运行库，所有 ELF load 段对齐至少为 16 KiB。执行设备测试时请选专用模拟器或测试机，Gradle 会安装测试应用。

```sh
./scripts/check-gui.sh android
(cd native/android && ./gradlew :app:connectedDebugAndroidTest)
```

iOS 无参数时编译模拟器与设备的未签名 release。传入模拟器 UDID 执行 XCUITest。测试使用内存或测试专属的临时目录。

```sh
./scripts/check-gui.sh ios
xcrun simctl list devices available
./scripts/check-gui.sh ios "$SIMULATOR_UDID"
```

## 验收范围

- 先前版本曾在 iOS 模拟器上通过 Safari 的软键盘、取消编辑、搜索、横竖屏及底部输入框可见性测试，也曾运行 Linux musl 终端测试。这些属于旧版记录，本轮浏览器矩阵为 Chromium 和 WebKit，iOS 新测试针对 SwiftUI 应用。
- 尚未验收真实 Windows、Intel Mac、Wayland 桌面、Android x86_64 设备、实体 iPhone 或 iPad、Android 真机、Termux、SSH、Firefox、系统中文输入法选词及完整读屏流程。NVDA、VoiceOver、Orca、TalkBack 见[人工验收表](ACCESSIBILITY.md)。
- 尚未做签名分发、商店上架、下载器接入、真实业务数据迁移或大型动态列表的性能承诺。测试与构建不应包含真实业务凭证。
