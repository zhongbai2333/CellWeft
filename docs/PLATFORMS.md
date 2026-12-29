# 构建桌面、Android 和 iOS

从 [多平台模板](GUIDE.md) 开始最快。以下命令在 **CellWeft 仓库根目录** 执行，构建四个离线示例、两个任务对照页、多页流程与开屏交互示例。自有项目请在应用根目录使用 `./cw`。

| 目标 | UI 工具包 | 示例项目 | 需要的运行环境 |
|---|---|---|---|
| macOS、Windows、Linux | egui + eframe | [desktop](../native/desktop) | 桌面窗口、OpenGL、中文系统字体 |
| Android 8.0 及以上 | Kotlin + Jetpack Compose | [android](../native/android) | Android 系统，默认 ARM64 或 x86_64 |
| iOS 16 及以上 | SwiftUI | [CellWeftDemo](../native/ios/CellWeftDemo.xcodeproj) | iPhone 或 iPad，模拟器支持 Apple Silicon 和 Intel |
| 终端、逐行文本、浏览器 | Ratatui、Crossterm、Wasm 与 DOM | [studio](../examples/studio) | [基础构建说明](../README.md) |

各端由同一份 Rust 字符布局驱动。终端使用 Ratatui，网页通过 Wasm 取得布局并绘制 Canvas，文本输入和语义控件由 DOM 提供。桌面、Android 和 iOS 直接调用本地 Rust，使用 egui、Compose 和 SwiftUI 处理字符绘制、滚动、输入法与辅助功能，无需内嵌浏览器或远程终端。

基础工作区与 `native/Cargo.toml` 各自锁版本。只编译终端或 Web 时不会构建 egui、JNI、Gradle 或 Xcode。Rust 使用 2024 版，最低 1.90，本轮在 1.90.0 与 1.98.0 上运行了两个工作区的测试。脚本使用 POSIX shell。Android 脚本支持 macOS 或 Linux 上的 NDK 路径，iOS 构建需要 macOS 和 Xcode。

演示应用的手机入口默认显示“潮汐观测站”。Android 通过 Intent 的 `page` 字符串选择示例，iOS 用启动参数 `--page studio` 切换到排版工作台。独立工程只链接自己的页面。桌面可选择 `--example gallery`，也可在原入口传 `--app gallery`。终端直接运行 `cargo run --locked -p cellweft-gallery -- --memory`，浏览器构建后用 `python3 scripts/preview.py --gallery`。

### 多页导航与任务管理

将下方命令中的 `monitor` 换为 `layers` 可以体验[灯塔交接](OVERLAYS.md)，支持 `--example layers` 和 `--demo layers`。换为 `flow`，即可在各端体验同一份日志导出流程。桌面还可以直接使用 `--example flow`，或用 `python3 scripts/package-desktop.py --demo flow` 打包。示例只在会话内模拟进度。离线书目样板有[单独的移动工程生成命令](../integration/downloader/README.md#生成独立的手机工程)。

### 在同一宿主比较两种构图

用 `monitor` 打开值守概览，换成 `adjust` 打开调节灯光。两者有各自的会话和存储。下面命令里的应用需先构建，Android 的 preview 版和 iOS 示例需先安装到目标设备。多设备环境请指定模拟器 UDID 或 adb 序列号。

```sh
cargo run --locked -p cellweft-gallery --example monitor -- --memory
cargo run --locked --manifest-path native/Cargo.toml -p cellweft-egui --example gallery -- --app monitor --memory
python3 scripts/preview.py --monitor
adb shell am start -S -n dev.cellweft.demo.preview/dev.cellweft.demo.MainActivity --es page monitor
xcrun simctl launch --terminate-running-process booted dev.cellweft.demo --memory --page monitor
```

在浏览器的完整展示页也可通过页尾切换。每个 Web 示例独立打包。终端可加 `--linear` 读出分组，或加 `--render 80x24` 查看不含颜色的首帧。

## 桌面

```sh
cargo run --manifest-path native/Cargo.toml --locked -p cellweft-egui --example studio -- --memory
cargo build --manifest-path native/Cargo.toml --locked -p cellweft-egui --release --example studio
```

默认生成 `native/target/release/examples/studio`，Windows 后缀为 `.exe`。参数 `--app studio|settings|profile|gallery|monitor|adjust|flow|layers` 选择页面，`--state FILE` 可指定文件。加 `--no-motion` 可以直接以静止画面启动。终端与桌面同一应用默认共享本机配置，`--memory` 用于临时试验。两个独立窗口不会实时同步，检测到文件已变动时拒绝覆盖。

- **macOS**　安装 Xcode 命令行工具。`./scripts/package-macos.sh` 生成本机架构的 `dist/CellWeft.app`。需要通用包时先安装两个 Rust 目标，再运行下面的命令。脚本会生成图标和 Info.plist，完成本地 ad hoc 签名校验。它会拒绝覆盖已有应用。产物未经 Developer ID 签名或公证。
- **Windows**　可用 MSVC Rust 工具链与 Visual Studio C++ 构建工具运行 Cargo 命令。示例在 release 模式隐藏控制台。运行时优先找系统微软雅黑和黑体。
- **Linux**　窗口支持 X11 与 Wayland。需要系统图形库、xkbcommon、适合当前环境的 GL 驱动及中文字体。Debian 系可安装 `fonts-noto-cjk` 或 `fonts-wqy-microhei`。无显示的纯 SSH 场景用终端或线性模式。

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./scripts/package-macos.sh --demo gallery --universal dist/universal
```

在框架根目录运行 `python3 scripts/package-desktop.py --demo gallery` 可打包当前平台的潮汐观测站。省略 `--demo` 时默认启动排版工作台。打包时对最终的可执行文件去符号。设置 `CARGO_PROFILE_RELEASE_STRIP` 可自行选择。独立应用在自己的目录运行 `./cw package`。有两个 Apple 目标时可用 `./cw package --universal`。Mac 图标取自应用工程的 `native/ios/Demo/Assets.xcassets/AppIcon.appiconset/CellWeft.png`。若使用 Windows PowerShell 并将应用与框架放在同一父目录，可在应用目录运行 `py -3 ..\CellWeft\scripts\package-desktop.py --project .`。其他目录结构相应调整脚本路径。打包脚本支持 `--target`，跨平台构建还需要自行配置目标标准库、链接器和系统依赖。Linux 和 Windows 分别输出可执行文件，系统图形驱动和字体需在目标机上提供。

遇到方框字时，可设置 `CELLWEFT_FONT` 指向含中文字形的本地 TTF、OTF 或 TTC。系统字体不随包分发。已有 eframe 窗口可保留一个 `cellweft_egui::Desktop::new(session, file)`，创建时调用一次 `cellweft_egui::install_system_font(ctx)`。在更新回调中调用 `desktop.show(ctx)`，收到 `true` 时由宿主关闭窗口。宿主默认检测触摸设备。用 `desktop.with_touch(true)` 可强制放大热区。当前适配器使用整窗绘制和全局主题。简单独立窗口可直接用 `cellweft_egui::run(session, file)`。独立窗口可用 `Desktop::new(session, file)` 配置后调用 `launch(app_id)`，保留 `run_with_app_id` 快捷入口。生成器将窗口标识与打包标识对齐，方便 Wayland 分组。桌面示例和独立工程支持 `--no-motion`。嵌入现有窗口时可用 `desktop.set_reduced_motion(true)` 临时跟随宿主偏好，不写入用户文档。桌面没有内置所有操作系统的动态效果检测。

参考 [egui 0.31.1](https://docs.rs/egui/0.31.1/egui/) 和 [eframe 0.31.1](https://docs.rs/eframe/0.31.1/eframe/)。

## Android

准备 JDK 17 或 21、Android SDK Platform 36、Build Tools、NDK，设置 `JAVA_HOME`、`ANDROID_HOME` 和 `ANDROID_NDK_HOME`。本轮使用 JDK 21、NDK r26b、Gradle 8.13、AGP 8.13.2、Kotlin 2.2.10、Compose UI 1.7.6。最低 API 26，编译和目标 API 36。首次构建需要下载 Gradle 和 Maven 依赖，准备好缓存后可加 `--offline`。

```sh
rustup target add aarch64-linux-android x86_64-linux-android
./scripts/build-android.sh :app:assemblePreview
python3 scripts/verify-apk.py native/android/app/build/outputs/apk/preview/app-preview.apk
```

| 产物 | 相对于 `native/android/` 的路径 |
|---|---|
| 调试应用 | `app/build/outputs/apk/debug/app-debug.apk` |
| 优化过的本地预览包 | `app/build/outputs/apk/preview/app-preview.apk` |
| 可嵌入的界面库 | `cellweft/build/outputs/aar/cellweft-release.aar` |
| 每个 ABI 的 Rust 库 | `Generated/jniLibs/<ABI>/libcellweft_mobile.so` |

`preview` 复用 R8 缩减设置，使用本机调试签名，包名增加 `.preview`。它能和普通调试应用共存。`release` 保持未签名，发布签名由应用自行管理。框架没有网络权限需求。真机试用时可用 `adb -s 设备序列号 install -r 文件名.apk`。

在 Android Studio 打开 `native/android` 前，先运行 `./scripts/build-android.sh --libs-only`。仅构建 ARM64 时可用下列命令。再次构建会替换本工程的生成目录，未选中的 ABI 不会残留。Gradle 根据实际 Rust 库过滤 AndroidX 附带的架构。

```sh
CW_ANDROID_ABIS=arm64-v8a ./scripts/build-android.sh :app:assemblePreview
python3 scripts/verify-apk.py native/android/app/build/outputs/apk/preview/app-preview.apk --abis arm64-v8a
```

[应用入口](../native/android/app/src/main/java/dev/cellweft/demo/MainActivity.kt)使用 `setContent` 挂载 [CellWeftScreen](../native/android/cellweft/src/main/java/dev/cellweft/ui/CellWeftScreen.kt)。示例可通过 Intent 的字符串参数 `page` 选择 `studio`、`settings` 或 `profile`。

```kotlin
setContent {
    CellWeftScreen(
        page = "studio",
        onExit = { finish() },
        persistent = true
    )
}
```

同一 ViewModelStoreOwner 内，同页需要独立编辑器时传不同 `instance`。默认文件在 `filesDir/cellweft`。传入 `storageDirectory` 区分账号，或用 `persistent = false` 禁用磁盘存储。返回键可关闭当前对话框，未保存的页面退出前要求确认。ViewModel 保留旋转前的会话，进程被回收后只恢复已保存文档。

优先使用模板生成的 Gradle 工程。单独引入本地 AAR 时，宿主还需要声明 [模块依赖](../native/android/cellweft/build.gradle) 中的 Compose、Activity 和 Lifecycle 组件，应用 ABI 也要与库匹配。AAR 内已含相应 Rust 工厂，不能只改 Kotlin 的页面 ID 来加入新的 Rust 页面。

参考 [Jetpack Compose](https://developer.android.com/compose)、[JNI 指南](https://developer.android.com/training/articles/perf-jni) 和 [16 KiB 页大小](https://developer.android.com/guide/practices/page-sizes)。

## iOS 和 iPadOS

使用带 iOS 平台和模拟器运行时的 Xcode。Swift 包 tools-version 为 5.9，应用部署目标为 iOS 16，UI 测试目标为 iOS 17。首次打开工程之前先构建本地二进制依赖。

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
./scripts/build-ios.sh
open native/ios/CellWeftDemo.xcodeproj
```

选择 `CellWeftDemo` 方案和模拟器，按 ⌘R。`--page profile` 可切换示例，`--memory` 仅保留当前会话。真机需要在 Xcode 中填写团队和唯一 Bundle ID，配置开发签名。模拟器应用无法安装到实体手机。

脚本为 ARM64 设备和 ARM64、x86_64 模拟器分别编译静态库，仅合并两个模拟器架构。`xcodebuild -create-xcframework` 输出 `native/ios/Generated/CellWeftBridge.xcframework`，由 [Package.swift](../native/ios/Package.swift) 引入。已有应用可把 `native/ios` 加为本地 Swift 包，链接 `CellWeft` 产品。

```swift
import SwiftUI
import CellWeft

struct SettingsPage: View {
    var body: some View {
        CellWeftView(page: "studio", storage: .local)
    }
}
```

[CellWeftView](../native/ios/Sources/CellWeft/CellWeftView.swift) 的 `.local` 使用应用沙盒中 Application Support 下的 CellWeft 目录。`.memory` 和 `.directory(url)` 支持临时会话和独立工作区。实例更换页面或存储标识会创建新会话。宿主应用管理导航离开、后台与退出，系统终止进程前不保证弹出确认框。需要恢复的内容应明确保存。

参考 [SwiftUI](https://developer.apple.com/documentation/swiftui) 和 [Apple XCFramework 构建说明](https://developer.apple.com/documentation/xcode/creating-a-multi-platform-binary-framework-bundle)。

## 覆盖层、开屏与横幅的体积变化

用 Rust 1.98.0 分别构建 `85f20c0` 和加入[临时界面](OVERLAYS.md)后的同名应用。macOS 为 Apple Silicon 发布版。网页列把每个示例独立打包，分别对 HTML、JS、CSS 和 WebAssembly 做 gzip 9 级压缩后求和。两版使用相同工具链和资源清单。

| 应用与交付物 | 原字节数 | 新字节数 | 增量（字节） |
|---|---:|---:|---:|
| 设置页，终端，未开启 `overlays` | 1,243,088 | 1,243,104 | 16 |
| 设置页，网页 gzip | 204,097 | 205,371 | 1,274 |
| 组件示例，终端，开启 `full` | 1,546,944 | 1,580,192 | 33,248 |
| 组件示例，网页 gzip | 296,436 | 308,120 | 11,684 |

设置页也使用共享的网页宿主。以上数据包括宿主改动，不含额外的灯塔交接示例。新功能未引入第三方依赖、字体或动画资源包。若只需要弹窗与横幅，启用 `overlays` 即可。

另在 `6567c14` 用 `python3 scripts/measure-features.py --web` 构建 10 组独立消费者。保留同样的五个字段和自定义收藏开关，从 `components` 加入带确认框的按钮、加载任务、开屏和成功横幅后，终端从 1,341,504 变为 1,374,864 字节，增加 33,360 字节。整页 gzip 从 233,472 变为 245,680 字节，增加 12,208 字节。此处包含示例自己的事件处理代码。

复测时分别执行 `cargo build --release --locked -p cellweft-settings` 和 `cargo build --release --locked -p cellweft-gallery`，两者都设 `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1`。网页还需设置 `CARGO_PROFILE_RELEASE_STRIP=none`、添加 `--target wasm32-unknown-unknown`，再用 [bundle-web.sh](../scripts/bundle-web.sh) 打包。不要在同一条构建命令中同时选择两个示例，否则 Cargo 会合并功能开关。

## 交互系统的体积变化

**同一应用，只换框架。** 固定 [个人资料](../examples/profile/) 的源码、锁文件、目标和构建参数，对照本轮开始前和加入多页交互与间距调整后的构建。两次使用 Rust 1.98.0、thin LTO、单个代码生成单元和 wasm-bindgen 0.2.131。普通运行依赖清单、7 个字段的标识、标签和值逐一相同。两次 `--memory --render 80x24` 的终端输出逐字节相同。网页统计六个静态文件，gzip 级别为 9。应用仍用单页 API，增量包含它实际链接的共用代码。

| 项目 | 之前（字节） | 之后（字节） | 变化 |
|---|---:|---:|---:|
| macOS arm64 终端 | 1,226,064 | 1,259,536 | +33,472（+2.7%） |
| Wasm | 476,976 | 501,843 | +24,867（+5.2%） |
| 静态网页合计，含 Wasm | 526,044 | 555,264 | +29,220（+5.6%） |
| 各文件 gzip 后合计 | 198,488 | 210,922 | +12,434（+6.3%） |

**样板整包对照。** 左列是上次归档的单页书目样板，右列是本次 [独立多页样板](../integration/downloader/README.md)。两版应用自身的文字、页面、任务与校验逻辑也不同。macOS 可执行文件取 Apple Silicon 本机临时签名后大小，不含图标。这个比较只能说明两份样板的交付体积。

| 项目 | 之前（字节） | 之后（字节） | 变化 |
|---|---:|---:|---:|
| 终端可执行文件 | 1,415,680 | 1,383,792 | -31,888（-2.3%） |
| egui 可执行文件 | 5,669,024 | 5,291,536 | -377,488（-6.7%） |
| 单文件 HTML，含 Wasm | 835,773 | 994,412 | +158,639（+19.0%） |
| 单文件 HTML 的 gzip 体积 | 306,208 | 354,876 | +48,668（+15.9%） |

新版网页内嵌的 Wasm 为 699,317 字节。独立 Android 预览 APK 为 4,788,695 字节，含 arm64-v8a 和 x86_64。Apple arm64 模拟器应用各文件合计 2,509,800 字节，压缩包 834,198 字节。两者分别包含各自的原生宿主。没有测量真机分发包，也没有把下载器和实际业务依赖纳入样板。平台和测试范围见[验收记录](../integration/downloader/REVIEW.md)。

## 混排校准的体积变化

2026 年 12 月 28 日，以同日的 M10 开发包为对照。下表为发布文件字节数，目录取所有普通文件之和。未新增运行依赖、字库、Rust 功能开关或移动端数据字段。和原来一样，桌面可以用 `CELLWEFT_FONT` 选择中文字体。详见[混排校准原理](LAYOUT.md#中英文和数字混排)及[实测](VERIFICATION.md#混排基线实测)。

| 产物 | M10 | 校准后 | 增量 |
|---|---:|---:|---:|
| macOS egui ARM64 可执行文件 | 6,102,656 | 6,119,120 | +16,464 |
| macOS egui 通用 .app | 12,518,878 | 12,551,726 | +32,848 |
| Linux x86_64 egui | 12,346,616 | 12,354,808 | +8,192 |
| Windows x86_64 egui | 6,174,208 | 6,181,376 | +7,168 |
| 值守概览 Web，逐文件 gzip | 242,590 | 243,309 | +719 |
| Android 双 ABI 预览 APK | 5,271,283 | 5,271,283 | 0 |
| Android 发布 AAR | 1,760,046 | 1,763,328 | +3,282 |
| iOS ARM64 未签名 .app | 2,685,556 | 2,722,196 | +36,640 |
| iOS 模拟器通用 .app | 5,362,834 | 5,432,514 | +69,680 |
| Swift 源码包及原有桥接库 | 28,771,734 | 28,775,129 | +3,395 |

六个 Web 入口各加载一份 `grid.js` 和 `host.js`，两份脚本合计增加 1,704 字节，逐文件 gzip 增加 739 字节。计入重建的 Wasm 后，各入口 gzip 差值为 +709 至 +794 字节。Android 的原生库哈希不变，DEX 解压后增加 1,004 字节，压缩后增加 589 字节，打包后 APK 总长恰好没有变化。终端和逐行模式直接复用 M10 程序。这些结果不含截图和离线对照页。

## 产物体积

2026 年 12 月 28 日的 M10 开发包，在 Apple Silicon 上用 Rust 1.98.0、release 和 thin LTO 构建。下列数字以字节为单位。桌面和移动试用包包含四个示例及两个任务页，终端和网页按应用构建。网页每项计六个文件，gzip 为逐文件九级压缩后的总和。目录按普通文件求和。APK 已压缩，iOS 的 `.app` 未压缩。用户设备的安装占用、峰值内存和商店下载量另测。

| 每次打开的示例 | 终端 ARM64 | macOS 通用终端 | Web 原始 | Web gzip |
|---|---:|---:|---:|---:|
| 阅读样式 | 1,341,696 | 2,726,688 | 556,475 | 199,463 |
| 个人资料 | 1,375,072 | 2,776,224 | 578,158 | 205,167 |
| 排版工作台 | 1,375,168 | 2,792,704 | 589,754 | 209,872 |
| 潮汐观测站 | 1,677,904 | 3,404,976 | 841,791 | 284,633 |
| 值守概览 | 1,492,944 | 3,024,496 | 694,483 | 242,590 |
| 调节灯光 | 1,476,400 | 3,008,048 | 690,692 | 242,533 |

值守和调节的代码编译成独立程序，其他页面不会加载这两份 Wasm。下表以 M9 本地产物为基准。M10 桌面和移动试用包增加值守、调节两个任务入口，表中包含这些示例的代码。要比较框架本身的变化，可看下方同一五字段应用的结果。签名和打包也会影响差值。

| 产物 | M9 字节 | M10 字节 | 变化 KiB |
|---|---:|---:|---:|
| macOS egui ARM64 可执行文件 | 6,053,104 | 6,102,656 | +48.4 |
| macOS egui 通用 .app | 12,420,174 | 12,518,878 | +96.4 |
| Linux x86_64 egui | 12,296,056 | 12,346,616 | +49.4 |
| Linux x86_64 观测站终端 | 2,009,304 | 2,026,000 | +16.3 |
| Windows x86_64 egui | 6,123,008 | 6,174,208 | +50.0 |
| Windows x86_64 观测站终端 | 1,728,512 | 1,741,824 | +13.0 |
| Android 预览 APK，双 ABI | 5,140,867 | 5,271,283 | +127.4 |
| Android AAR，另计 AndroidX | 1,718,247 | 1,760,046 | +40.8 |
| iOS 设备 .app，未签名 | 2,595,468 | 2,685,556 | +88.0 |
| iOS 模拟器 .app，双架构 | 5,223,010 | 5,362,834 | +136.5 |

完整观测站的 Web gzip 从 281,577 变为 284,633 字节，差值为 +3.0 KiB。一个具体应用只链接自己的页面。开发用的 Swift 包、两份对照页及其他平台的程序无需随应用一起发布。

### 按需开启扩展的成本

[measure-features.py](../scripts/measure-features.py) 用独立的五字段应用比较九种组合。前两种只需基础库，第三种启用 `art`。关闭剪贴板，链接时去除符号。表中每个终端程序都实际启动并读取了页面快照，网页通过同一打包流程生成。增量均相对第一行。

| 使用方式 | 终端字节 | 终端增加 KiB | 网页 gzip 字节 | 网页增加 KiB |
|---|---:|---:|---:|---:|
| 只用基础字段 | 1,322,896 | 0.0 | 196,036 | 0.0 |
| 构图、分组、引言和注释 | 1,322,880 | 0.0 | 196,961 | 0.9 |
| 相同构图，改用 `readout` 动态大数字 | 1,373,120 | 49.0 | 210,867 | 14.5 |
| `components` 自绘开关 | 1,356,432 | 32.8 | 207,911 | 11.6 |
| `widgets` 页签、进度和表格 | 1,406,688 | 81.8 | 220,195 | 23.6 |
| `art` 字标、帆船和配色 | 1,406,800 | 81.9 | 220,375 | 23.8 |
| `motion` 自绘往返动画 | 1,390,608 | 66.1 | 217,637 | 21.1 |
| 打开 `full`，仍只用基础字段 | 1,373,936 | 49.8 | 215,455 | 19.0 |
| 同时使用上面四组功能 | 1,491,264 | 164.4 | 244,295 | 47.1 |

与 M9 的同一份基础应用比较，M10 的终端程序差值为 +16.1 KiB，网页 gzip 差值为 +3.2 KiB。基础构图和文字层级无需启用可选功能。

在 M10 内切换到构图预设并加上静态说明，终端文件相差 -16 字节，网页 gzip 相差 +925 字节。把引言改成动态大数字，同一构图的终端再增加 49.1 KiB，网页 gzip 再增加 13.6 KiB。小于一个链接页的变化不宜用来预测其他应用。

`cellweft-core` 的最小和完整功能集有相同的运行时依赖。未调用扩展也可能留下布局分支、枚举和宿主代码，默认关闭可选扩展能控制这部分成本。不同功能共享实现，增量不能相加。这些数字对应表中的具体用法，应用自行引入的字库、动画帧或外部依赖另计。

### 多放几百个控件会怎样

[measure.py](../scripts/measure.py) 使用另一份独立工程，五项覆盖基础值类型，新增项各有独立 ID 和标题。此处使用基础表单入口，终端启用剪贴板，未启用四组扩展。单架构运行，使用系统字体。

| 字段数 | 终端字节 | egui 字节 | Wasm 字节 | 网页总字节 | 网页 gzip 字节 |
|---:|---:|---:|---:|---:|---:|
| 5 | 1,291,920 | 5,635,616 | 476,334 | 523,113 | 189,980 |
| 100 | 1,308,464 | 5,652,176 | 480,328 | 527,107 | 191,197 |
| 1,000 | 1,358,000 | 5,701,712 | 515,401 | 562,180 | 200,753 |

从 5 项增加到 1,000 项，终端增加约 64.5 KiB，egui 增加约 64.5 KiB，网页 gzip 增加约 10.5 KiB。链接器会按页对齐，文件大小可能呈阶梯状。文件大小不能推算输入延迟或峰值内存。数据量很大时，优先试 `virtual_list` 按页取数，避免一次构建整页可交互字段。

### 动画每次刷新多少数据

[frame-cost](../examples/gallery/examples/frame-cost.rs) 以界面给出的下一次唤醒时间推进模拟时钟。每种场景采样 180 次，用相同时间点的整页 JSON 和局部更新 JSON 比较。计数不含初次布局。每次检查交互节点存储位置与版本保持不变，最后切换到减少动态效果并断言不再请求刷新。

| 页签 | 视口 | 整页累计字节 | 局部累计字节 | 局部占比 | 单次局部峰值字节 |
|---|---|---:|---:|---:|---:|
| 观测 | 38 × 32 触摸 | 5,122,218 | 107,238 | 2.09% | 966 |
| 观测 | 148 × 44 键鼠 | 7,396,943 | 230,243 | 3.11% | 2,206 |
| 观测 | 240 × 64 键鼠 | 9,598,922 | 385,777 | 4.02% | 5,291 |
| 工坊 | 38 × 32 触摸 | 3,712,591 | 49,159 | 1.32% | 715 |
| 工坊 | 148 × 44 键鼠 | 4,572,610 | 49,234 | 1.08% | 720 |
| 工坊 | 240 × 64 键鼠 | 4,738,663 | 49,363 | 1.04% | 731 |

这项实验衡量序列化数据量。Web、Kotlin 和 Swift 宿主可读取局部更新，终端和 egui 可直接使用 Rust 场景。用户输入、布局改变或版本失配仍走完整更新。实际绘制耗时、帧率、耗电和内存还取决于平台。

```sh
cargo fetch --locked
cargo fetch --locked --manifest-path native/Cargo.toml
python3 scripts/measure.py --desktop --web --out target/size-layout.json
python3 scripts/measure-features.py --web --out target/size-features.json
cargo run --locked --release -p cellweft-gallery --example frame-cost
```

测量脚本使用本地 Cargo 缓存。可省略 `--desktop` 或 `--web`。版本、链接器和目标平台都会影响结果。构建多个示例时参照[分开编译步骤](../README.md#从源码构建-web)，避免 Cargo 合并其他示例的可选功能。
