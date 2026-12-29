# 示例与截图

[返回首页](../README.md) · [接入教程](GUIDE.md) · [原生平台](PLATFORMS.md)

以下命令在仓库根目录执行。工作台与书目样板均可离线运行。

四个示例的业务代码都在 [examples/catalog](../examples/catalog/src)。[潮汐观测站](../examples/catalog/src/gallery/mod.rs)演示自绘控件、集合和动画。[排版工作台](../examples/catalog/src/studio.rs)演示自适应工作台、实时样张与跨字段校验。[阅读样式](../examples/catalog/src/settings.rs)演示如何给已有字段列表增加预览。[个人资料](../examples/catalog/src/profile.rs)演示局部限宽的单栏表单、帮助与校验。用 `guest` 触发检查失败，改为 `meadow_2` 可重试。预览是字符排版示意，未实现 EPUB 导出，未接入下载器。

[终端画面与输入方式](TERMINAL.md) · [浏览器宽屏](images/m10-studio-web.png) · [Android 系统大字号](images/m10-studio-android-large.png) · [iPhone 辅助功能字号](images/m10-studio-iphone-large.png)

[Android 宽屏](images/m10-studio-android-tablet.png) · [iPad 竖屏](images/m10-studio-ipad.png) · [Linux 虚拟机](images/m10-gallery-linux.png) · [Windows 程序在 Wine 中运行](images/m10-gallery-win.png)

## 一次只处理当前步骤

输入书名，匹配多本时选书，匹配一本时直接看详情。全书导出只需按主按钮，需要指定章节或格式时再展开选项。启动任务后可返回继续找书。以下是[离线接入样板](../integration/downloader/README.md)在同一手机视口的三个状态。

| 首页 | 核对详情 | 按需展开 |
|:---:|:---:|:---:|
| ![查找书目](../integration/downloader/images/touch.png) | ![确认全书](../integration/downloader/images/detail.png) | ![调整章节和格式](../integration/downloader/images/options.png) |

在框架中运行 `cargo run -p cellweft-gallery --example flow -- --memory` 体验日志导出。要生成自己的多页应用，用 `python3 scripts/new-app.py target/journal --id journal --template flow`。导航、恢复、按需显示和任务队列可以独立组合，单页项目也可以继续使用现有 API。

## 灯塔交接

用 `--example layers` 或在构建 Web 后运行 `python3 scripts/preview.py --layers`。先跳过开屏，调整提醒位置，打开交接单，按 Esc 返回。再次打开并确认，观察横幅与焦点。连按“试发提醒”只保留一条带计数的提示。详见[示例和独立模板](OVERLAYS.md)。

## 同一座灯塔，两种使用方式

| 值守时先读状态 | 调节时先操作 |
|:---:|:---:|
| ![值守概览，先读当前灯光强度](images/m10-monitor-touch.png) | ![调节灯光，先改数值再看联动结果](images/m10-adjust-touch.png) |

同一字号下，用位置、空行、缩进、字重和标题标记区分信息。空间足够时，关键数字还能用字符格拼成大字。窄屏会自动恢复成完整文字，读屏始终得到一条带单位的读数。[值守宽屏](images/m10-monitor-web.png) · [调节宽屏](images/m10-adjust-web.png) · [强制色](images/m10-monitor-mono.png) · [六种构图和可编译示例](COMPOSITION.md)

[值守概览](images/m10-monitor-touch.png)把扫光状态和读数放在前面，[调节灯光](images/m10-adjust-touch.png)把强度和调节结果放在一起。两者使用[相同的字段和公式](../examples/catalog/src/tasks.rs)。终端执行 `cargo run --locked -p cellweft-gallery --example adjust -- --memory`，也可以把 `adjust` 换成 `monitor`。参见[设计依据、控件样式和实测路径](INTERACTION.md)。

## 试试可交互的字符画

![潮汐观测站，灯塔、曲线和浮标表格](images/m10-gallery-web.png)

[潮汐观测站](../examples/catalog/src/gallery/mod.rs)里的灯塔本身就是一个开关。点它或将焦点移到灯塔后按回车控制扫光，调节强度观察进度和读数，切换页签编辑航记。小屏会换用精简构图。空间不足或关闭字符画时，保留文字开关。

[M6 至 M8 的 13 秒动图](images/gallery.gif) · [桌面窗口](images/m10-gallery-egui.png) · [系统大字下的 Android](images/m10-gallery-android-large.png) · [辅助功能字号下的 iPhone](images/m10-gallery-iphone-large.png) · [Android 平板](images/m10-gallery-android-tablet.png)

```sh
cargo run --locked -p cellweft-gallery -- --memory
cargo run --locked --manifest-path native/Cargo.toml -p cellweft-egui --example gallery -- --memory
python3 scripts/new-app.py ../beacon --id beacon --template gallery
```

自定义控件、集合、画布与时间轴可以分别启用。现有项目不需要打开新功能。[开发手册和可编译示例](COMPONENTS.md) · [手机 Web](images/m10-gallery-touch.png) · [Android](images/m10-gallery-android.png) · [iPhone](images/m10-gallery-iphone.png) · [iPad](images/m10-gallery-ipad.png)

## 同一页如何适应不同设备

- **布局**　按窗口实际可用列数排版。宽屏可以同时容纳分组导航、编辑区和实时预览。缩窄时先收起导航，再把预览放进弹窗，最后将各组上下排列。喜欢短行可以只给当前页设置 `centered(88)`。
- **样式**　用 `Style` 调整密度、间距、边框、焦点和字符标记。用 `Hierarchy` 定义章节层级的外观。可覆盖单个字段、单个标题或通过 `responsive` 为整页指定断点。用 `Theme` 提供语义色板。实际字形由设备提供。
- **触摸**　点击数值可精确输入。窄屏显示加减按钮，空间够大才显示滑杆。触屏网页、Android 和 iOS 的操作区域按至少 48 CSS 像素、48 dp 和 48 pt 规划。常用命令放在顶栏，其余操作可从“查找”进入。长页可固定状态和取消任务入口。
- **无障碍**　字符下面有带名称、值、动作和状态的语义控件。屏幕阅读器可以跳过边框与装饰。终端另有只追加文本的逐行入口，和字符视图共用同一会话。

## 先试一分钟

在仓库根目录选择一条命令。加 `--memory` 只保存到当前会话。

```sh
cargo run --locked --manifest-path native/Cargo.toml -p cellweft-egui --example studio -- --memory
cargo run --locked -p cellweft-studio -- --memory
cargo run --locked -p cellweft-studio -- --accessible --memory
cargo run -q --locked -p cellweft-studio -- --memory --render 160x40
```

在排版工作台中把正文字号调到 30 px 试着保存。标题为 26 px 时，页面会提示需要增大标题。将标题改到 36 px，查看预览，再保存。缩窄窗口或转动手机时，正文和标题会在左右并排与上下排列之间切换。字段 ID、编辑历史和已提交的值保持不变。

- **桌面**　点击数字可精确输入。Ctrl/⌘+K 查找，Ctrl/⌘+S 保存，Ctrl/⌘+Z 撤销，F1 帮助，F2 换主题。启动参数 `--app settings`、`--app profile` 或 `--app gallery` 可切换示例。在 macOS 可用 `./scripts/package-macos.sh` 生成双击打开的应用。
- **Android**　准备 JDK、SDK 与 NDK 后执行 `./scripts/build-android.sh :app:assemblePreview`。本地签名的预览包位于 `native/android/app/build/outputs/apk/preview/app-preview.apk`。
- **iOS**　在安装 Xcode 的 Mac 上运行 `./scripts/build-ios.sh`，打开 [CellWeftDemo.xcodeproj](../native/ios/CellWeftDemo.xcodeproj)，选择模拟器运行。真机需要自行配置签名。具体工具链见[平台说明](PLATFORMS.md)。
- **终端**　↑ ↓ 或 Tab 导航，← → 调整，回车操作，`/` 查找，`v` 预览，Ctrl+S 保存，`q` 退出。F6 携带当前值转入线性模式。需要至少 24 列、6 行。触屏终端可加 `--touch`，要求终端模拟器转发指针报告。
- **线性模式**　`--accessible` 与 `--linear` 等效。标准输入或输出被重定向时自动启用。输入 `?` 查看帮助，空行重读，`list` 列出项目，`go indent` 定位，`set 3` 修改，`view` 预览，`back` 返回，`save` 保存，`q` 退出。输出只追加文字。
- **浏览器**　直接打开字符界面。可按 Tab 浏览控件，按 `/` 查找，Esc 返回。移动浏览器保留页面滚动、缩放、文本选择与系统输入法。

## 打包终端和 Web 示例

请先按[源码构建步骤](../README.md#从源码构建-web)生成站点。

macOS 和 Linux 构建完 Web 后，可分两次编译，避免示例之间合并可选功能。`dist/` 下会生成四个终端程序、网页和十个启动脚本。macOS 可双击 `.command` 文件。

```sh
cargo build --locked --release -p cellweft-settings -p cellweft-profile -p cellweft-studio
cargo build --locked --release -p cellweft-gallery
python3 scripts/package-demo.py
```

如需附带两种任务布局和日志导出流程，再执行这两行。使用独立的输出目录可保留前面的试用包。

```sh
cargo build --locked --release -p cellweft-gallery --example monitor --example adjust --example flow --example layers
python3 scripts/package-demo.py --tasks dist/CellWeft-Tasks
```
