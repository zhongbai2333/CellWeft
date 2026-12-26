# 构建桌面、Android 和 iOS

从 [多平台模板](GUIDE.md) 开始最快。以下命令在 **CellWeft 仓库根目录** 执行，构建自带的三个离线示例。自有项目请在应用根目录使用 `./cw`。

| 目标 | UI 工具包 | 示例项目 | 需要的运行环境 |
|---|---|---|---|
| macOS、Windows、Linux | egui + eframe | [desktop](../native/desktop) | 桌面窗口、OpenGL、中文系统字体 |
| Android 8.0 及以上 | Kotlin + Jetpack Compose | [android](../native/android) | Android 系统，默认 ARM64 或 x86_64 |
| iOS 16 及以上 | SwiftUI | [CellWeftDemo](../native/ios/CellWeftDemo.xcodeproj) | iPhone 或 iPad，模拟器支持 Apple Silicon 和 Intel |
| 终端、逐行文本、浏览器 | Ratatui、Crossterm、HTML、Ratzilla | [studio](../examples/studio) | [基础构建说明](../README.md) |

桌面使用本机窗口，按钮、文本框和其他控件由 egui 绘制。Android 和 iOS 分别使用平台 UI 工具包，输入法、滚动、无障碍语义和布局由宿主接管。三个 GUI 都直接调用 Rust，运行时没有内嵌浏览器、网页服务器或远程终端。手机上的 Web 表单和字符视图仍然可以单独使用。

基础工作区与 `native/Cargo.toml` 各自锁版本。只编译终端或 Web 时不会构建 egui、JNI、Gradle 或 Xcode。Rust 使用 2024 版，最低 1.90，本轮在 1.90.0 与 1.98.0 上运行了两个工作区的测试。脚本使用 POSIX shell。Android 脚本支持 macOS 或 Linux 上的 NDK 路径，iOS 构建需要 macOS 和 Xcode。

## 桌面

```sh
cargo run --manifest-path native/Cargo.toml --locked -p cellweft-egui --example studio -- --memory
cargo build --manifest-path native/Cargo.toml --locked -p cellweft-egui --release --example studio
```

默认生成 `native/target/release/examples/studio`，Windows 后缀为 `.exe`。参数 `--app studio|settings|profile` 选择页面，`--state FILE` 可指定文件。终端与桌面同一应用默认共享本机配置，`--memory` 用于临时试验。两个独立窗口不会实时同步，检测到文件已变动时拒绝覆盖。

- **macOS**　安装 Xcode 命令行工具。`./scripts/package-macos.sh` 生成本机架构的 `dist/CellWeft.app`。需要通用包时先安装两个 Rust 目标，再运行下面的命令。脚本会生成图标和 Info.plist，完成本地 ad hoc 签名校验。它会拒绝覆盖已有应用。产物未经 Developer ID 签名或公证。
- **Windows**　可用 MSVC Rust 工具链与 Visual Studio C++ 构建工具运行 Cargo 命令。示例在 release 模式隐藏控制台。运行时优先找系统微软雅黑和黑体。
- **Linux**　窗口支持 X11 与 Wayland。需要系统图形库、xkbcommon、适合当前环境的 GL 驱动及中文字体。Debian 系可安装 `fonts-noto-cjk` 或 `fonts-wqy-microhei`。无显示的纯 SSH 场景用终端或线性模式。

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./scripts/package-macos.sh --universal dist/universal
```

在框架根目录运行 `python3 scripts/package-desktop.py` 可打包当前平台的演示。独立应用在自己的目录运行 `./cw package`。有两个 Apple 目标时可用 `./cw package --universal`。Mac 图标取自应用工程的 `native/ios/Demo/Assets.xcassets/AppIcon.appiconset/CellWeft.png`。若使用 Windows PowerShell 并将应用与框架放在同一父目录，可在应用目录运行 `py -3 ..\CellWeft\scripts\package-desktop.py --project .`。其他目录结构相应调整脚本路径。打包脚本支持 `--target`，跨平台构建还需要自行配置目标标准库、链接器和系统依赖。Linux 和 Windows 分别输出可执行文件，系统图形驱动和字体需在目标机上提供。

遇到方框字时，可设置 `CELLWEFT_FONT` 指向含中文字形的本地 TTF、OTF 或 TTC。系统字体不随包分发。已有 eframe 窗口可保留一个 `cellweft_egui::Desktop::new(session, file)`，创建时调用一次 `cellweft_egui::install_system_font(ctx)`。在更新回调中调用 `desktop.show(ctx)`，收到 `true` 时由宿主关闭窗口。当前适配器会使用顶栏、中央区域、底栏和全局主题。简单独立窗口可直接用 `cellweft_egui::run(session, file)`。生成器会使用 `run_with_app_id` 将窗口的应用标识与打包标识对齐，方便 Wayland 将不同应用分组。

参考 [egui 0.31.1](https://docs.rs/egui/0.31.1/egui/) 和 [eframe 0.31.1](https://docs.rs/eframe/0.31.1/eframe/)。

## Android

准备 JDK 17 或 21、Android SDK Platform 36、Build Tools、NDK，设置 `JAVA_HOME`、`ANDROID_HOME` 和 `ANDROID_NDK_HOME`。本轮使用 JDK 21、NDK r26b、Gradle 8.13、AGP 8.13.2、Kotlin 2.2.10、Compose UI 1.7.6、Material 3 1.3.1。最低 API 26，编译和目标 API 36。首次构建需要下载 Gradle 和 Maven 依赖，准备好缓存后可加 `--offline`。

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

同一 ViewModelStoreOwner 内，同页需要独立编辑器时传不同 `instance`。默认文件在 `filesDir/cellweft`。传入 `storageDirectory` 区分账号，或用 `persistent = false` 禁用磁盘存储。返回键先关闭弹窗，未保存的页面退出前要求确认。ViewModel 保留旋转前的会话，进程被回收后只恢复已保存文档。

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

## 产物体积

本轮实测，Rust 1.98.0，release，thin LTO。应用目录按所有文件实际字节数相加。Android 的 APK 是可安装压缩包，iOS 的 .app 是未压缩目录。它们不能直接推断商店下载或安装占用。预览应用自带三份示例页面，终端和 Web 取排版工作台单页。

| 产物 | 字节 | 说明 |
|---|---:|---|
| macOS 终端 ARM64 | 1,142,768 | 包含线性模式和剪贴板 |
| Web 两种视图 | 745,317 | 9 个文件，各自 gzip 后合计 250,329 |
| macOS egui ARM64 | 6,953,024 | 单架构可执行文件 |
| macOS egui 通用 .app | 14,164,542 | Intel 和 ARM64，含图标及本地签名 |
| Linux egui x86_64 | 12,014,320 | GNU，动态加载图形库 |
| Windows egui x86_64 | 7,591,936 | GNU 目标的 PE 文件 |
| Android 预览 APK | 3,648,478 | R8、资源缩减、ARM64 和 x86_64，约 3.48 MiB |
| Android 组件 AAR | 1,119,824 | 含两份 Rust 动态库，AndroidX 依赖另计 |
| iOS 设备 .app | 2,352,620 | ARM64，未签名，约 2.24 MiB |
| iOS 模拟器 .app | 4,683,186 | ARM64 和 Intel，约 4.47 MiB |

### 多放几百个控件会怎样

[measure.py](../scripts/measure.py) 使用工作区外的同一个应用。基础五项覆盖全部值类型，额外项是各有独立 ID 和标题的开关。macOS ARM64 产物去除符号，未嵌入中文字体。与上面的三示例应用编译内容和符号设置不同。

| 字段数 | 终端含剪贴板 | egui | Wasm | 网页总字节 | 网页各文件 gzip 合计 |
|---:|---:|---:|---:|---:|---:|
| 5 | 1,092,560 | 5,720,992 | 617,063 | 707,987 | 240,364 |
| 100 | 1,092,608 | 5,737,536 | 621,057 | 711,981 | 241,678 |
| 1,000 | 1,158,656 | 5,770,560 | 656,130 | 747,054 | 251,613 |

5 到 1,000 项，egui 增加 49,568 字节，约 48.4 KiB。终端增加 64.5 KiB，gzip 网页合计增加 11.0 KiB。空程序为 339,376 字节，5 项核心与 JSON 为 626,944 字节，关闭剪贴板的终端为 1,090,144 字节。大量复用原有控件时，新增数据的占比很小。引入新的图形后端、字体、图片或业务逻辑需要单独测量。

这一组实验测量文件，不测启动内存或千项表单输入延迟。当前移动端每次提交会序列化一份完整快照。大型动态列表、连续高频事件和昂贵任务应针对实际业务另测。

```sh
cargo fetch --locked
cargo fetch --locked --manifest-path native/Cargo.toml
python3 scripts/measure.py --desktop --web --out target/verification/size-gui.json
```

测量脚本使用本地 Cargo 缓存。可省略 `--desktop` 或 `--web`。工具链、目标、锁文件与链接器改变都可能影响结果。
