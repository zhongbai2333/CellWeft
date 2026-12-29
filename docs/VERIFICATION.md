# 验证记录

## 覆盖层、开屏与横幅

2026 年 12 月 29 日，以[灯塔交接](OVERLAYS.md)和小型表单核对各端的同一组行为。基础 Rust 工作区启用全部功能时通过 188 项。体积对照见[平台测量](PLATFORMS.md#覆盖层开屏与横幅的体积变化)。

- [核心](../crates/core/tests/overlays.rs)覆盖窄屏停靠、锚点、滚动背景、整页回退、按钮命令、过期点击、任务取消、跳过开屏、静态末帧、横幅计时和分组。同一条提醒打开弹窗前后使用相同的事件序号，弹窗里收到的新提醒回到主页面才显示。
- [终端与逐行模式](../crates/cellweft/tests/layers.rs)检查 24 列 6 行的小窗口、翻页、减少动态效果、横幅到期、遮罩点击和完整文本。基础脚本还检查了 11 组终端、管道和逐行操作，10 种核心功能组合的普通依赖树相同。
- Chromium 158、WebKit 27.2 和 Firefox 162 各通过 29 组[浏览器场景](../scripts/test-web.cjs)。[覆盖层测试](../scripts/web/overlays.cjs)检查键盘循环、返回触发点、手机触摸、屏幕缩放、读屏区域写入、横幅到期与浏览历史。Chromium 另测强制颜色。用 axe 4.11 检查开屏、弹窗和提醒。自动检查只能覆盖一部分无障碍问题。
- 原生 Rust 工作区 41 项通过。egui 使用 AccessKit 树检查前景按钮、原校验错误与新横幅的优先级。Android API 35 ARM64 模拟器通过 22 项，iPhone 17e 模拟器通过 20 项。手机检查包括 48 dp 或 48 pt 目标尺寸及返回原表单。Android 的 arm64-v8a 和 x86_64 打包产物通过 16 KiB 对齐检查。
- 两组 [check-targets.sh](../scripts/check-targets.sh) 共 16 个编译检查，含 Windows、Linux、macOS、WebAssembly、Android 和 iOS。Windows 和 Linux 本次仅做交叉编译检查。没有使用实体手机或让用户试用读屏软件，人工步骤见[无障碍验收](ACCESSIBILITY.md#开屏选择和提醒)。

Android 复测中，软键盘改变布局时，测试线程与界面线程同时读取 Compose 语义树，导致一次命令搜索失败。测试辅助函数现在在界面线程内一次完成焦点检查和 `SetText` 操作。原用例连续单跑 3 次和整套 22 项均通过。此调整只影响测试。

## 多页交互与离线检索

[交互指南](NAVIGATION.md)从两页日志开始，[离线检索](../integration/downloader/README.md)演示多个来源页、按书独立草稿、排队和定向取消。测试分为三层。

1. [导航](../crates/core/tests/navigation.rs)和[后台任务](../crates/core/tests/background.rs)检查恢复书签、返回顺序、失效输入、取消与退出确认。重点是旧的输入事件不能跨页生效，同一会话的已确认任务应能跨页完成。
2. [宿主网页](../scripts/web/navigation.cjs)测试前进后退、浏览器历史边界和触摸。Android、SwiftUI、egui 和终端使用同一份交互状态。人工读屏路径见[无障碍验收](ACCESSIBILITY.md)。
3. [检索样板验收记录](../integration/downloader/REVIEW.md)分别列出框架与样板的执行结果、移动端设备范围和未接入的业务。其[网页](../integration/downloader/test-web.cjs)、[终端](../integration/downloader/test-terminal.py)、[桌面](../integration/downloader/shelf-check/tests/desktop.rs)和[原生手机](../integration/downloader/mobile-tests/)检查都直接使用独立样板。

## 下游接入前审查

[本轮检查记录](../integration/downloader/REVIEW.md)覆盖独立依赖、跨会话输入、任务回传、预览刷新、终端、浏览器和移动宿主。另有[独立书目样板](../integration/downloader/README.md)和[分阶段迁移清单](../integration/downloader/MIGRATION.md)。样板使用虚构书目。下载器的实际业务尚未接入。

## 混排基线实测

2026 年 12 月 28 日，在 M10 的同一页、同一视口比较修改前后的实际截图。见[实现与定制](LAYOUT.md#中英文和数字混排)和[分平台体积](PLATFORMS.md#混排校准的体积变化)。

![macOS 的值守概览截图放大对比。中文标题由偏上 2.5 像素变为偏下 0.5 像素，中文读数由偏上 3 像素变为对齐。](images/baseline-egui.png)

对「值守概览」与 `TIDELINE`、「照明半径」与 `1064` 分开取样。在原图的固定矩形内找绿色分量至少 95 的最上和最下两行，以两者的中点作为可见中心。表中为中文中心减去参照中心，单位是原图像素，负数偏上，正数偏下。这个阈值只用于这套深色样张的验收，运行时通过宿主字体接口测量。

| 组合 | 标题，前 → 后 | 读数，前 → 后 |
|---|---:|---:|
| macOS，Hiragino Sans GB | −2.5 → +0.5 | −3 → 0 |
| macOS，STHeiti Light | +1 → +1 | +0.5 → +0.5 |
| macOS，Noto Sans CJK 和 Noto Serif CJK | +2.5 → +0.5 | +2 → 0 |
| Linux 虚拟机、Windows 程序在 Wine 中运行，各含宽窄两种窗口，Noto Sans CJK | +2.5 → +0.5 | +2 → 0 |
| Chromium，桌面和触摸 | 0 → 0 | 0 → 0 |
| Chromium，触摸 200% | 无英文标题 | 0 → 0 |
| iPhone 16 模拟器，标准文字 | 0 → 0 | +0.5 → +0.5 |
| iPhone 16 模拟器，辅助功能特大文字 | 无英文标题 | +2 → 0 |
| iPad Pro 模拟器，标准文字 | 0 → 0 | −0.5 → −0.5 |
| iPad Pro 模拟器，辅助功能特大文字 | +0.5 → −0.5 | +1.5 → +0.5 |
| Android 模拟器，手机 | −1 → −1 | −1 → 0 |
| Android 模拟器，手机 200% | −1.5 → −0.5 | −1.5 → +0.5 |
| Android 模拟器，平板 | 0 → 0 | −0.5 → −0.5 |

18 组画面共有 34 处可比样本，英文和数字的上下界均未改变。其中 19 处绝对偏差减小，15 处持平。最大值从 3 降到 1 像素。原图像素随设备密度变化，结果仅代表这些字体、字号和样本。未测原生 Windows 桌面、真实移动设备或每种语言的回退字体。

### 自动回归

- Rust 1.98.0 通过基础工作区 119 项、原生工作区 36 项，以及 11 组终端和逐行检查。另用 `CELLWEFT_FONT` 指定 Hiragino Sans GB、两款 STHeiti、Noto Sans CJK 与 Noto Serif CJK 各自的常规和粗体。运行 `cargo test --manifest-path native/Cargo.toml --locked -p cellweft-egui mixed_scripts`，在 1、1.25、2 倍像素密度与 75%、100%、125%、150%、200% 五档字号下检查标题和数字。共 105 组通过，误差上限为 1.25 个 egui 逻辑点。没有中文字体的环境会跳过此用例，另测缺字时的回退。
- Chromium、WebKit、Firefox 各通过 26 组场景。[浏览器混排测试](../scripts/web/baseline.cjs)检查实际像素、粗细字重、密度、缓存、无效测量和字体加载期间的按压与焦点。
- Android API 35 模拟器通过 18 项，iPhone 16、iPad Pro 11 英寸模拟器各通过 17 项，包含真实组件截图取样。Android 另查 16 个视图里 168 个完全可见的可用目标，均至少 48 dp，4 个在滚动边缘截断的目标在另一位置复查。控件可访问性测试不等同于真人使用读屏器验收。
- 多端构建和模拟器并行时，Android 切换 200% 字号后，一次启动发生应用无响应，记录显示主线程在 `HardwareRenderer.setStopped` 等待。另有一次系统启动器无响应。分开复查标准手机、双倍字号和平板，共 20 次冷启动均正常。未确定首次异常的根因。

## 2026 年 12 月 28 日　M10 页面构图和文字层级

[同一组数据的两个页面](COMPOSITION.md) · [实际键盘路径和操作位置](INTERACTION.md#可观察的差异) · [文字首帧](TERMINAL.md) · [同口径体积](PLATFORMS.md#产物体积)

以雾角灯塔为例，值守概览先读扫光状态、76% 和两项读数，调节灯光先操作强度。两页的第一个可调字段都是 `power`。393 × 852 触摸网页里，加号上缘分别在第 528 和 168 CSS 像素。按一次加号后，两页都得到 77%、1078 m 和 73%，撤销恢复原值。这里检查位置、顺序与结果。哪种页面更符合某个人的习惯，仍需结合任务观察。

| 检查范围 | 结果 |
|---|---|
| Rust | 1.98.0 与最低版本 1.90.0 各过基础工作区 119 项、原生工作区 32 项，含文档测试。另过格式、Clippy、文档、依赖清单、9 组功能组合、独立模板及手册代码。两个工作区各检查 8 个目标，跨目标编译与实际运行分别统计 |
| 构图与大纲 | [核心测试](../crates/core/tests/composition.rs)覆盖分栏临界点、嵌套标题、隐藏空组、局部覆盖、中英文换行、读数降级、图例预留和弹窗。6 页分别用 `--outline` 检查 20 个视口和输入组合，共 120 个。另有[两个任务页 752 种组合及观测站四个页签](../examples/catalog/tests/gallery.rs)和[352 种实际终端首帧](../examples/gallery/tests/viewport.rs) |
| 终端与线性 | macOS 调试、发布和通用程序各过 11 组输入与输出测试。检查窗口变化、键盘、指针、保存、滑出取消和 F6。值守页 `list` 按二级、三级、二级读出后续章节，装饰符号和数字图形不参与朗读 |
| Web | Chromium 158、WebKit 27.2、Firefox 162 各过 25 个场景，包含 axe 4.11、200% 根字号、强制色、减少动效、触摸与键盘。[构图测试](../scripts/web/composition.cjs)覆盖语义标题、缩放、列表详情、编辑后返回与短屏命中。8 个页面或页签各留 6 档截图。另用 Chromium 的无障碍树复核 3 页的宽屏和触摸布局、反馈、撤销、编辑与焦点 |
| macOS | Apple Silicon 上实开 [值守](images/m10-monitor-egui.png)、[调节](images/m10-adjust-egui.png)、[工作台](images/m10-studio-egui.png)和[观测站](images/m10-gallery-egui.png)。通用应用和 6 份通用终端程序检查 ARM64、x86_64 与本地签名。ARM64 原生和 Rosetta 下各运行六个终端程序，24 份场景、字符与线性输出一致。AccessKit 的嵌套标题有数字级别，标题不占键盘停靠点 |
| Linux 和 Windows 程序 | Debian 13 x86_64 虚拟机用 Xvfb 和软件绘制运行 [Linux 程序](images/m10-gallery-linux.png)与 [Wine 下的 Windows 程序](images/m10-gallery-win.png)。每端运行观测站、值守和调节，检查操作、保存、视图切换和 1080 × 780 到 490 × 640 的窗口缩放。两个任务页分别核对 39 × 26 触摸首帧、同尺寸场景、160 × 40 首帧和线性记录，统一换行后共 16 份输出与 macOS 一致。Wine 初始化有缺少 32 位辅助程序的提示，64 位应用可以运行 |
| Android | API 35 模拟器 17 项测试通过，应用和库通过 lint。预览 APK 含 arm64-v8a、x86_64，四个 ELF 库均通过 16 KiB 对齐检查。5 页各取手机、两倍字号和平板尺寸，另查 1 个滚动位置，共 168 个完整可见的可用点击区域，逐项达到 48 dp。个人资料的“语言”在大字首屏底部只露出一部分，滚动后量取全尺寸并测试点选 |
| iOS 和 iPadOS | iOS 27.2 模拟器上 iPhone 16 和 11 英寸 iPad Pro M5 各过 16 项 XCUITest，含系统无障碍审计、标题、按住、滑出、数值输入、旋转、任务页和大字。两台各取 5 页的常规与辅助功能字号，共 20 幅。构建了模拟器及未签名设备应用 |

另外检查解压出的六份终端程序。取 12 至 512 列之间的 136 个列宽、6 至 94 行之间的 21 种可用行数，选取 932 组宽高，覆盖首屏、分页与分栏的临界点。在每一组中逐页验证键鼠和触摸两种模式，共 11,184 次场景检查。按各场景分别计数，174,772 个操作区域均通过边界、重叠与最小尺寸检查。值守和调节页还检查大纲内容、读数、控件焦点与扫光状态的先后顺序。

### 这轮检查改变了什么

- [320 × 625 的观测站](images/m10-gallery-tiny.png)原先因边框、间距和页签换行把加号挤到状态栏附近。短屏按可用行列缩减装饰，保留灯塔和调节控件。32 至 96 列、23 至 35 行的 845 个触摸配置都检查首个开关、减号、数值和加号与固定栏的关系。
- 在 egui 窗口按住一秒再松开，原来的点击判定会过滤慢速操作。现在对普通按钮记录按下时的可见区域与对象，在同一位置松开才操作一次。[回归测试](../native/desktop/src/tests.rs)也覆盖滑出后返回、窗口失焦、滚动、触摸取消与重排。文本编辑和滑杆使用自己的交互方式。
- 在 Wine 中仅缩小 X11 的外层窗口会裁掉画面，应用实际仍在原宽度下绘制。复测用 Win32 调整窗口并读回客户区，观测站、[值守](images/m10-monitor-win-narrow.png)和[调节](images/m10-adjust-win-narrow.png)均为 490 × 640。两页各点一次窄窗口里的加号，均从 77% 调到 78%，检查保存值。此项验证覆盖 Windows 程序在 Wine 下的实际操作。
- 级别来自文档结构。Web 和 SwiftUI 可表达完整标题级别，Android Compose 的系统节点只标记标题。字符图形和装饰不进入读屏描述。短终端的固定页名仍只有一行，完整名称可通过语义和线性模式读取。

### 复查入口

```sh
scripts/check.sh --browser chromium webkit firefox
scripts/check-native.sh
scripts/check-targets.sh
scripts/check-targets.sh --native
python3 scripts/check-layout.py --example monitor --outline --touch 39x26 160x40
python3 scripts/check-layout.py --example adjust --outline --touch 39x26 160x40
```

需要预先安装相应浏览器、工具链和目标。移动端另见[构建与运行](PLATFORMS.md)。这些检查不包含原生 Windows、移动真机、真人读屏、注视轨迹或任务效率。辅助技术的手工检查见[验收清单](ACCESSIBILITY.md#一轮人工验收)。以下章节保留早期版本的实测口径。

## 2026 年 12 月 28 日　M9 交互辨识和页面重点

先看[设计调研和页面对照](INTERACTION.md)、[短终端的实际画面](TERMINAL.md)和[同口径的体积与刷新数据](PLATFORMS.md#产物体积)。值守与调节两个任务页发布为独立的终端、线性和 Web 入口。桌面和移动窗口继续用原来的四个示例验证相同控件。

| 检查范围 | 结果 |
|---|---|
| 两个 Rust 工作区 | Rust 1.98.0 和 1.90.0 分别运行全功能测试，基础 106 项、原生 28 项均通过，含文档测试。另过格式、Clippy、文档、运行时依赖清单、9 组可选功能和独立模板。两工作区分别检查 8 个目标，编译检查不计作运行 |
| 布局 | [两种页面定义](../examples/catalog/tests/gallery.rs)在 94 个列宽、两种输入和两种宿主的 752 个组合上检查区域、顺序和焦点。同一工作区另有四页签的 1,440 个组合。除了场景层，[终端首屏](../examples/gallery/tests/viewport.rs)按 16 个宽度、11 个高度、键鼠与触摸共 352 种组合检查实际字符，均能看见状态、读数、当前项和加减键。四个目录示例另以 24 × 6 到 500 × 82 的九种尺寸检查两种输入 |
| 终端与线性 | macOS 调试、发布和通用二进制各过 11 组测试，覆盖伪终端输入、窗口变化、保存、数值编辑、滑出取消和 F6。值守页开场先读灯塔状态，调节页开场先读强度。执行 `list`、增加、重新读取、撤销后核对输出 |
| Web | Chromium 158、WebKit 27.2、Firefox 162 各过 21 个场景，包含 axe 4.11、焦点、键盘、触摸、强制颜色、动效、滚动与大字。三个页面各取五种首屏做对照。额外检查 Chromium 桌面与触摸两档无障碍树，核对名称、状态、增量反馈、撤销、数值编辑和焦点返回 |
| macOS | [egui 窗口](images/m9-gallery-egui.png)和[排版工作台](images/m9-studio-egui.png)均有实机截图。通用应用和六个通用终端程序检查 ARM64、x86_64 及本地签名。测试机为 Apple Silicon |
| Linux 与 Windows | Debian 13 x86_64 虚拟机中运行 [Linux 窗口](images/m9-gallery-linux.png)和 [Wine 下的 Windows 程序](images/m9-gallery-win.png)。检查点击、保存、视图切换，窗口从 1080 × 780 缩至 490 × 640。两任务页的 39 × 26 触摸字符、布局 JSON、线性操作记录均与 Mac 一致，比较前只统一换行。64 位 Wine 初始化记录了缺少 SysWOW64 辅助程序的警告，64 位测试完成。原生 Windows 和实际硬件仍待复核 |
| Android | API 35 专用模拟器 14 项测试全过。双 ABI 预览 APK、调试、release 和 AAR 构建通过，应用与库的 lint 无报告项，预览包的四个 ELF 均通过 16 KiB 对齐检查。下表取自预览包，不与调试测试重复计数 |
| iOS 和 iPadOS | iOS 27.2 模拟器的 iPhone 16 与 11 英寸 iPad Pro M5 各 14 项 XCUITest 通过，包括系统无障碍审计、按住、滑出取消、数值调整、旋转、大字、暂停灯光和编辑。编译了模拟器与未签名的设备应用。[手机](images/m9-gallery-iphone.png) · [辅助功能大字](images/m9-gallery-iphone-large.png) · [平板](images/m9-gallery-ipad.png) |
| 打包 | 常规包保留四个 Web 页面和十个入口。带 `--tasks` 的本地试用包有六个独立页面和十四个入口，逐一启动。每个 Web 入口用空闲本地端口检查 HTML、CSS、JS、Wasm 和 gzip 字节数 |

### 触摸目标

下表统计 Android 预览版首屏的 UI Automator 树中全部 `clickable=true` 节点。最小宽度和最小高度分别计算，单位是设备像素。按测试密度换算，六个首屏共 105 个点击目标均达到本项目的 48 dp。窄屏以滚动和切换面板保持可操作。模拟器改变尺寸和密度并不等同于真实平板。

| 视口 | 观测站数量 | 最小宽 × 最小高 | 排版工作台数量 | 最小宽 × 最小高 | 48 dp |
|---|---:|---:|---:|---:|---:|
| [1080 × 2400，420 dpi](images/m9-gallery-android.png) | 16 | 144 × 126 | 23 | 144 × 126 | 126 |
| [同一手机，系统字体 2 倍](images/m9-gallery-android-large.png) | 11 | 126 × 126 | 10 | 126 × 126 | 126 |
| [1900 × 2300，260 dpi](images/m9-gallery-android-tablet.png) | 19 | 90 × 78 | 26 | 90 × 78 | 78 |

### 复查中发现的问题

- **首屏遗漏。** 值守页原本先画完整历史。39 × 26 触摸终端会自动滚到第一个表单项，导致最重要的状态滑出视口。将曲线放在读数和操作之后，短视口收紧间距。小于 18 行仍可能需要 PageUp 查看前文。
- **开关对比度。** iPad 第一次审计有两个开关报对比不足。移除开关下多余的填充，保留勾选符号、文字状态与原有点击范围。两台模拟器重新运行完整套件，审计未跳过报告项。
- **操作反馈。** 修复了 SwiftUI 松手时手势状态过早清除的问题。Web 中选择器和已选选项增加不同的动作说明。成功步进时保留按钮焦点，单独更新状态消息。
- **适用范围。** 这些结果只覆盖所列场景。未测真人首次注视、任务完成时间、真机输入法、原生 Windows 与实际读屏体验。不能由此判定符合整套 WCAG 标准。

以下章节保留布局与控件扩展阶段的原始记录和历史画面。上方终端说明及平台体积表指向当前版本。

## 2026 年 12 月 28 日　控件、字符画与动效

在 Apple Silicon Mac 上检查 M6 至 M8。工具链为 Rust 1.98.0、Xcode 27.2、JDK 21、Android SDK 36 和 NDK r26b。所有示例使用本地数据。下文保留上一轮布局实测，两个日期的测试数量分别统计。

[潮汐观测站](../examples/catalog/src/gallery/mod.rs) · [13 秒并排动图](images/gallery.gif) · [终端快照](TERMINAL.md) · [体积和局部刷新实测](PLATFORMS.md#产物体积)

| 范围 | 本轮结果 |
|---|---|
| Rust | 基础工作区 90 项、原生工作区 27 项，Rust 1.98.0 和 1.90.0 各通过一轮。含文档测试。另过格式检查、Clippy、文档与依赖清单检查 |
| 功能隔离 | 基础、四个单项、三个两两组合及完整集共 9 种。核心最小集和完整集的运行时依赖一致。另对基础和原生各跑 8 个目标检查，编译覆盖和运行验证分开记录 |
| 布局 | [画廊测试](../examples/catalog/tests/gallery.rs)的四个页签遍历 1,440 种组合，包含 12 到 95 列内适合指定热区的宽度，以及 117、118、119、150、200、280、500 列。检查焦点存在、ID 唯一、热区大小、重叠、图层和笔画边界。另测 110 × 54 触摸视口的灯塔与水面 |
| 终端 | 调试与发布版各通过 11 组[逐行和伪终端测试](../scripts/test-native.py)。包括计时截图、减少动态效果、百万行跳转、多行编辑、调整窗口、保存、单击、滑出与 F6 切换 |
| Web | Chromium 158、WebKit 27.2、Firefox 162 各通过 17 个场景，包含 axe 4.11 检查。画廊验证 Canvas 像素变化、减少动态效果、焦点和静态层不动、直达第 1,000,000 行、编辑器选区、触摸切换和保存重开 |
| macOS | [egui 窗口](images/gallery-egui.png)在 ARM64 上运行，窗口交互和 AccessKit 在自动测试中验证。通用窗口应用及四个通用终端程序通过本地签名检查。Rosetta 下运行 x86_64 入口，四个终端程序在两种架构的 130 × 41、794 ms 画面逐字一致 |
| Linux 和 Windows | Debian 13 x86_64 虚拟机中使用 Xvfb 和软件渲染。分别运行 [Linux 窗口](images/gallery-linux.png) 与 [Wine 下的 Windows 窗口](images/gallery-wine.png)，键盘暂停扫光、保存、切换至[站点](images/gallery-wine-stations.png)、返回和[缩窄](images/gallery-wine-narrow.png)。两份存档均含 `sweep = false`。两个平台的终端程序都运行了定时渲染、触摸场景和逐行保存 |
| Android | API 35 ARM64 模拟器 13 项 Compose 测试通过，另独立运行像素测试并检查完成状态。构建双 ABI 的 AAR、调试包、release 和 R8 预览包，运行应用和组件的 lint，验证四个动态库至少 16 KiB ELF 对齐。`zipalign -P 16` 和 APK 签名校验也通过。通过 ADB 直接启动 instrumentation |
| iOS 与 iPadOS | iOS 27.2 的 iPhone 16、11 英寸 iPad Pro M5 模拟器各过 13 项 XCUITest。包括系统无障碍审计、扫光像素播放与暂停、编辑、历史和旋转。另构建 ARM64 设备及 ARM64、x86_64 模拟器 release 应用 |
| 独立工程 | [脚手架回归](../scripts/test-scaffold.py)验证基础模板、`widgets,art` 和画廊模板，覆盖中文及带空格的路径、符号链接、宿主依赖隔离和手册六段 Rust 示例。另生成 `beacon`，验证macOS 桌面签名与打包、终端存储、网页编辑和重载、Android 预览包及 iPhone 模拟器上的本地保存和重启 |

Linux 成品用 glibc 2.31 的开发库链接，引用的最高 glibc 符号版本为 2.30。在 Debian 13 客体中额外用 2.31 加载器和库执行终端渲染、触摸场景、逐行保存及窗口入口的 `--help`。两个 libc 环境的字符画面和场景 JSON 完全相同。带图形的窗口交互使用客体默认系统库。Wine 创建前缀时报缺少 32 位 `syswow64/rundll32.exe`，64 位窗口和终端程序完成了上述检查。

### 手机操作与动画

在模拟器中安装优化过的 Android APK，点击灯塔、保存、强制停止并重开，确认选择保留且能进入站点。下表只统计主页中系统界面树当前暴露、名称非空且可点击的节点。各次测量来自同一个预览包。

| 视口 | 可点击节点 | 最小宽 × 最小高（物理像素） | 48 dp 折算 |
|---|---:|---:|---:|
| [1,080 × 2,400，420 dpi](images/gallery-android.png) | 16 | 144 × 126 | 126 |
| [同一手机，1.65 倍字体](images/gallery-android-large.png) | 8 | 222 × 194 | 126 |
| [1,560 × 2,240，240 dpi](images/gallery-android-tablet.png) | 19 | 84 × 72 | 72 |

[iPhone](images/gallery-iphone.png)与 [iPad](images/gallery-ipad.png)还留存了[手机辅助字号](images/gallery-iphone-large.png)和[平板辅助字号](images/gallery-ipad-large.png)。[Android](../native/android/app/src/androidTest/java/dev/cellweft/demo/CellWeftTest.kt) 和 [iOS](../native/ios/UITests/CellWeftUITests.swift) 测试比较画面中的灯塔区域，确认播放时发生变化、暂停后保持静止。[网页测试](../scripts/web/gallery.cjs)还观察 DOM，纯绘制帧不会替换当前焦点、静态画布或读屏通知。

### 扩展协议

- [控件](../crates/core/tests/components.rs)涵盖局部状态出错回滚、条件显示、瞬时页签、虚拟列表取数、集合键、分栏和键盘行为。
- [字符画](../crates/core/tests/art.rs)覆盖宽字符、透明叠加、点阵、响应式画幅、颜色和 ANSI 非绘制指令拒绝。
- [动画](../crates/core/tests/motion.rs)覆盖到期层、版本失配、目标中途改变、静止海报、过渡、关键帧和变帧时长。画廊两个页签、三种输入尺寸各推进 180 次。局部更新的 JSON 合计为同时刻整页的 1.15% 至 4.35%。
- 以上未代替真实读屏、真机输入法或长期负载验收。Windows 测试使用 Wine，Intel 指令通过 Rosetta 运行。

## 2026 年 12 月 27 日　布局与样式

2026 年 12 月 27 日，在 Apple Silicon Mac 上验证。使用 Rust 1.98.0、Xcode 27.2（27B5038j）、JDK 21、Android SDK 36 和 NDK r26b。另用 Rust 1.90.0 运行两个工作区的测试。示例均使用本地测试数据。

### 实际宽度

同一台机器、同一套 Playwright Chromium、默认文字大小，以重构前后的排版工作台首帧为样本。下表测量的是浏览器里 `#terminal` 的字符列数，包含页面自己留的内边距。本轮每格 9 CSS 像素。缩放、设备安全区、滚动条、字体设置都会影响可用列数。

| 视口尺寸 | 原列数 | 新列数 | 新版表现 |
|---|---:|---:|---|
| 390 × 844，触摸 | 43 | 43 | [单栏](images/studio-touch.png)，预览按需打开 |
| 900 × 720 | 100 | 100 | 正文与标题并排 |
| 1,194 × 834，触摸 | 118 | 132 | 编辑与实时样张并排 |
| 1,440 × 900 | 118 | 160 | [分组、编辑与样张](images/studio-web.png) |
| 1,920 × 1,080 | 118 | 213 | 字符区域宽 1,917 像素 |
| 2,560 × 1,440 | 118 | 284 | 字符区域宽 2,556 像素 |
| 3,440 × 1,440 | 118 | 382 | 字符区域宽 3,438 像素，多块画布 |

宽屏的空间分配由页面策略决定。工具栏、说明和表单按内容决定高度，短页面下方仍会留空。[布局说明](LAYOUT.md)列出了保留局部宽度上限的方法，以及如何调整分栏比例、最小宽度和文字行长。

### 验证结果

| 范围 | 实际验证 |
|---|---|
| 基础 Rust 工作区 | 60 项通过，含文档测试。通过 rustfmt、Clippy 拒绝警告、无默认功能检查、rustdoc 拒绝警告和 Wasm 构建检查 |
| 原生宿主 Rust 工作区 | 15 项 egui 测试和 7 项移动 C 接口测试通过。通过 rustfmt、全功能 Clippy、rustdoc 和依赖清单一致性检查 |
| 最低版本与目标 | Rust 1.90.0 在本机重复运行两个工作区共 82 项测试，全部通过。Rust 1.98.0 通过基础和原生工作区各 8 组目标编译检查 |
| macOS 终端 | 调试、release 和打包后各通过 9 组管道与伪终端测试。[五种终端尺寸](TERMINAL.md)均来自 Ratatui 实际首帧 |
| 浏览器 | Playwright Chromium 161.0.8219.4、WebKit 27.2 和 Firefox 162.0.1 各 15 组通过。审计的页面与状态在 axe-core 4.11.0 下未报告违规项 |
| macOS 桌面 | 实际运行 [egui 窗口](images/studio-egui.png)。通用应用包含 ARM64 与 x86_64。本地签名校验通过，Apple Silicon 上通过系统工作区启动、检测到窗口并正常退出 |
| Linux 桌面 | 断网 QEMU 虚拟机，Debian 13、Linux 6.12.117、Xvfb 与 Mesa 软件渲染。运行 x86_64 GNU 发行程序，从 [1,368 × 840](images/studio-linux.png) 缩至 482 × 598，折为单栏 |
| Windows 桌面 | MSVC x86_64 目标编译检查通过。用 Wine 10 运行另行交叉链接的 [GNU x86_64 程序](images/studio-wine.png)，通过 Win32 窗口事件将客户区从 1,368 × 840 缩到 474 × 564，折为单栏 |
| Android | API 35 ARM64 模拟器通过 10 项 Compose 测试，另验证优化过的预览包。构建 debug、release、preview 和 AAR。应用与界面库 Lint Debug 均无问题。双 ABI 预览 APK 的 4 个 ELF 库加载段均按至少 16 KiB 对齐 |
| iOS 与 iPadOS | iPhone 16 Pro、13 英寸 iPad Pro M5 模拟器（27.2）各通过 10 项 XCUITest，含系统无障碍审计。另复查 iPad 横屏按钮边界。构建 ARM64 设备与双架构模拟器的 release 应用，安装模拟器包检查[手机](images/studio-ios.png)和[平板](images/studio-ipad.png) |
| 独立工程 | 生成 `folio`，检查终端、布局 JSON、macOS 打包和窗口启动。网页在窄屏触摸修改、宽屏预览、保存、重载后缩回窄屏。ARM64 Android 预览包和 iPad 模拟器应用均完成修改、保存和重启后预览，缩放为 101%，手动换行。Android 另核对靠右选中状态 |

Linux 和 Wine 的键盘序列为 ↓、→、F2、Ctrl+S。两份保存文件均读回 `indent = 3`、`theme = 1`。交叉链接器报告忽略旧的优化参数或 `auto-image-base`。Wine 在首次配置时报告缺少 32 位 `rundll32.exe`，上述验证使用 64 位程序。Windows 系统验收待做。

[平台说明](PLATFORMS.md)列出实际包体和独立应用从 5 到 1,000 个字段的体积差异。

### 模拟器上的一次启动超时

在两台 iOS 模拟器和编译任务并行运行时，Android 模拟器中的预览包出现一次无响应。系统报告焦点事件等待 5,303 ms。采样时主线程位于 `HardwareRenderer.setStopped`，渲染线程位于 `FrameCommitWrapper::onFrameCommit`。这个采样无法单独确定根因。停止并行负载后，使用同一 APK 和模拟器单独完成 8 次进程冷启动。3 次测试在软键盘打开时旋转，另 5 次检查改值和预览。没有新增无响应记录。仍需在真机和有负载的设备上复查。

### 重点回归

- [布局](../crates/core/tests/responsive.rs)与[共享场景](../crates/core/tests/grid.rs)检查字素、格线、尺寸极值、自动密度、布局切换、热区不重叠、编辑草稿、焦点、预览缓存和过期手势。字符画切换帧时目标不移动。另对三个示例的主页、帮助和预览抽查 69,012 个窗口和终端场景，检查坐标、操作区域、重复 ID 和固定底栏。
- [模板测试](../scripts/test-scaffold.py)编译并执行 README、接入教程和布局文档中的 Rust 示例。第一个工作台示例覆盖 80/81、121/122、146/147 列，逐一验证双列、预览、导航的进入时机。
- [终端进程](../scripts/test-native.py)覆盖方向键、选择、粘贴、鼠标、触控、保存冲突、任务、F6、逐行文本、窗口改变和终端恢复。[最小触摸终端](../crates/ratatui/tests/interaction.rs)验证 24 × 6 格下底部软键、弹窗返回、滚动、任务取消与退出的第二行点击。连续发出状态请求时等待实际任务结果，避免用固定用时判断是否完成。
- [桌面](../native/desktop/src/tests.rs)检查同帧多次按键、保存顺序、输入法提交、触摸和滚轮、AccessKit 的角色、标签与模态隔离。宽屏最右侧的操作使用同一套命中坐标。
- [网页](../scripts/test-web.cjs)覆盖动态字号、横竖切换、最小目标、保持选区、软键盘占用高度、失效任务、跨标签保存冲突和不可用存储。浏览器组字使用合成事件。三款引擎检查强制颜色的[浅色](images/studio-contrast-light.png)和[深色](images/studio-contrast-dark.png)模式。新增[三个场景](../scripts/web/responsive.cjs)检查分组跳转和预览焦点、超宽画布拼接、[圆角边框](images/profile-web.png)与页级字号。
- [Android](../native/android/app/src/androidTest/java/dev/cellweft/demo/CellWeftTest.kt)检查大字、滑杆、拖动、滑出、窄屏编辑、存储冲突和预览切换。在预览 APK 上读取系统界面树。1,080 × 2,400、420 dpi 下 23 个可点击区域的最小宽和高为 144、126 像素。[2,560 × 1,600、240 dpi](images/studio-android-wide.png) 下 29 个区域的最小宽和高为 84、72 像素。字号改到 19 后展开预览并缩回手机，未保存值保留。另检查 [1.65 倍字号](images/studio-android-large.png)和[键盘](images/studio-keyboard.png)。输入草稿后转到[横屏](images/studio-rotation.png)再转回，草稿保留且可以取消。
- [iOS](../native/ios/UITests/CellWeftUITests.swift)检查历史、任务、查找、校验、选择、放弃、重启、滑杆和[辅助功能大字号](images/studio-ios-large.png)。关键目标按 48 pt 检查。[iPad 横屏](images/studio-ipad-wide.png)检查实时样张和展开按钮的右边界、可点击性及修改后的内容。`performAccessibilityAudit()` 覆盖主页、选择、编辑和宽屏工作台。
- [移动桥接](../native/mobile/tests/roundtrip.rs)检查多会话、错误线程、无效输入、存储重开、回执过期、尺寸切换和任务刷新期间的触摸。多个宿主用 [reading.json](../tests/reading.json) 比对同一保存文档。

## 在仓库根目录复现

准备 Rust、rustfmt、Clippy、Python 3 和 POSIX shell。窗口相关检查需要对应桌面构建依赖。移动端另需[平台 SDK](PLATFORMS.md)。

```sh
./scripts/check.sh
./scripts/check-native.sh
python3 scripts/check-layout.py --bin cellweft-studio
python3 scripts/check-layout.py --bin cellweft-gallery --at-ms 750
cargo build --locked --release -p cellweft-settings -p cellweft-profile -p cellweft-studio
cargo build --locked --release -p cellweft-gallery
python3 scripts/test-native.py --bin-dir target/release
```

按[主页的 Web 构建步骤](../README.md#从源码构建-web)安装匹配版本的 wasm-bindgen。网页测试使用临时本地服务，并拦截向外站发出的请求。`CHROME_BIN` 可以指定本地 Chrome。

```sh
npm ci --prefix scripts --ignore-scripts --no-audit --no-fund
(cd scripts && npx playwright install chromium webkit firefox)
./scripts/check.sh --browser chromium webkit firefox
```

本轮 Firefox 首次启动未找到配置目录，创建独立的测试用户目录并使用短临时路径后成功。三个引擎也可以分开运行。构建后的单场景复现示例如下。

```sh
CW_CASE=gallery node scripts/test-web.cjs chromium
CW_CASE=galleryTouch node scripts/test-web.cjs webkit
```

目标检查只检查编译，需预先安装相应 Rust 标准库。基础工作区覆盖 Windows MSVC、Linux GNU 双架构、Linux musl、Wasm 以及手机核心。原生工作区检查桌面应用和移动运行库。兼容入口 `check-gui.sh` 与 `--gui` 仍转到原生宿主检查。

```sh
./scripts/check-targets.sh
./scripts/check-targets.sh --native
python3 scripts/dependencies.py --check
python3 scripts/dependencies.py --native --check
```

### Android

下列命令将调试和测试 APK 装到 `ANDROID_SERIAL` 指定的专用测试设备。若已有本地依赖缓存，可在构建命令末尾加 `--offline`。

```sh
./scripts/check-native.sh android
adb -s "$ANDROID_SERIAL" install -r -t native/android/app/build/outputs/apk/debug/app-debug.apk
adb -s "$ANDROID_SERIAL" install -r -t native/android/app/build/outputs/apk/androidTest/debug/app-debug-androidTest.apk
adb -s "$ANDROID_SERIAL" shell am wait-for-broadcast-idle
adb -s "$ANDROID_SERIAL" shell getprop sys.boot_completed
adb -s "$ANDROID_SERIAL" shell logcat -b events -v epoch -d -s configuration_changed:I | tail -1
```

刚启动的 API 35 模拟器可能在显示桌面后继续更新系统资源，触发 Activity 重建。确认广播队列已空、开机标志为 `1`，间隔 4 秒再执行一次上面的最后一行。末条配置事件不变后运行测试。这里的 4 秒是本轮模拟器的观察窗口，应用本身没有启动延迟。

```sh
adb -s "$ANDROID_SERIAL" shell am instrument -w -r dev.cellweft.demo.test/androidx.test.runner.AndroidJUnitRunner
```

以运行器输出的 `OK (19 tests)` 和完整用例列表为准。单看 adb 退出码可能漏掉断言失败。调试包独有的[测试宿主](../native/android/app/src/debug/java/dev/cellweft/demo/TestHostActivity.kt)会在 Activity 重建后重新挂载测试内容。[重建用例](../native/android/app/src/androidTest/java/dev/cellweft/demo/CellWeftTest.kt)在编辑过程中主动重建页面，随后检查草稿和保存结果。预览包、发布包均不包含该宿主。

### iOS 与 iPadOS

无参数构建设备与模拟器两个 release 版本。传入测试模拟器 UDID 执行 XCUITest，测试使用内存或测试专属的临时目录。

```sh
./scripts/check-native.sh ios
xcrun simctl list devices available
./scripts/check-native.sh ios "$SIMULATOR_UDID"
```

## 还需要的验收

- 实体手机和平板的触摸、输入法候选选择、动态字号、读屏手势与实际朗读顺序。NVDA、VoiceOver、Orca、TalkBack 逐项记录在[人工验收表](ACCESSIBILITY.md)。自动化语义和系统审计无法验证真实朗读体验。
- Windows 原生系统、Intel Mac、Wayland、Android x86_64 设备、真实 Safari / Chrome 移动端、SSH 与不同终端模拟器。
- 正式签名、公证、商店发布、实际安装占用和业务规模下的内存与延迟。下载器正式接入和旧入口切换仍待另行验收。
