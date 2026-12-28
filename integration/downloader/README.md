# 书目检索 · 独立接入样板

终端、逐行模式、浏览器、egui、Android 和 iOS 共用一份 Rust 页面。四本书均为虚构，任务只模拟进度。页面不连接在线服务，不创建电子书，也不读取或修改下载器配置。它用来验证交互路径和宿主接入。

[页面源码](shelf-check/src/lib.rs) · [框架接口](../../docs/NAVIGATION.md) · [迁移清单](MIGRATION.md) · [验收记录](REVIEW.md) · [自动化用例](shelf-check/src/tests.rs)

![宽屏首页只有检索输入和主操作](images/web.png)

| 查找 | 选择一本 | 确认下载 |
|:---:|:---:|:---:|
| ![首页](images/touch.png) | ![两条结果](images/results.png) | ![默认全书](images/detail.png) |

| 展开选项 | 任务管理 | 结束后的记录 |
|:---:|:---:|:---:|
| ![起止章与格式](images/options.png) | ![一个运行项和一个等待项](images/tasks.png) | ![完成和取消记录](images/history.png) |

[macOS 桌面窗口](images/egui.png) · [错误后展开并定位起始章](images/invalid.png) · [320 像素宽、200% 字号](images/large-type.png) · [页面间距设置](../../docs/LAYOUT.md#页面间距和对齐)

原生模拟器截图有 [Android 双倍字号](images/android-large.png)、[iPhone 辅助功能大字号](images/iphone-large.png) 和 [iPad 常规字号](images/ipad.png)。它们和网页使用同一份页面代码。

## 如何安排留白

详情页用一条左边线放书名、作者和简介。起止章和格式属于可展开的选项，标签共用第二条对齐线，值和加减按钮落在固定的数值列。书名和作者之间不空行，简介、主操作、选项组之间各空一行。同一行放不下时，字段名和值会改为上下排布。极窄时自动收紧两侧留白。

把“起始章”改成 7，把“结束章”改成 2。比较[正常状态](images/options.png)与[提交后](images/invalid.png)，提示占用起始章下方的空行。纠正后，手指仍落在原来的按钮位置。多行错误需要更多空间时，后续控件会顺延。[样板测试](shelf-check/src/tests.rs)在触屏和指针模式下逐一比较操作区域。

[样板源码](shelf-check/src/lib.rs)在 `application()` 里统一指定 `margins(2, 1)`、`gap(2, 1)`、`control_padding(2)` 和 `value_width(20)`。这些数值用字符格计量。`centered(68)` 只限制检索样板的内容宽度，其他应用可以铺满窗口或按空间分栏。

## 试用一遍

1. 输入「海」后确认，两条结果都可以选择。打开《海上旧书店》，返回时仍停在这本书上。再次返回可以修改关键词。
2. 输入 `71003`、`顾池` 或 `https://example.invalid/page/71003`。只有一本命中时直接进入详情。查看详情不会启动任务。空输入有可纠正的提示，空结果提供“换个关键词”。
3. 默认选择全书和 EPUB。展开“调整范围与格式”，把起始章设为 7，结束章设为 2，收起后试着提交。界面会展开分组并定位起始章。两项都改成 5，再选 TXT，主按钮显示“下载第 5 章 · TXT”。退出并重新打开这本书，草稿仍然保留。
4. 确认后点“再找一本”，输入 `71004`，再次确认。第一项尚在运行时第二项会排队。打开页脚任务管理，选择等待中的书，核对名称后再取消。页脚“取消”只停止运行项。每本书同时最多一个未结束的计划。
5. 最近 8 项包含完成、失败和取消。没有任务或记录时，首页没有队列面板。任务完成不会切换页面，也不会覆盖尚未确认的输入。停留在表单错误上时，打开任务记录可查看后台结果。

`Session::pages` 用一个首页、一个结果页和四个固定详情页展示独立草稿。检索词、选择、范围、格式和记录只存在于当前会话。网页刷新或关闭后不会继续这些工作。终端建议使用 `--memory`，独立桌面和手机样板使用内存。网页宿主仍可保存显示偏好。请用样例输入。

## 从源码运行

在本目录操作，使用 Rust 1.90 或更高版本。`shelf-check` 有独立的 Cargo 工作区和锁文件，保留它与框架 `crates/`、`native/` 的相对位置。首次构建需要本机有依赖缓存或能访问 Cargo 源。

```sh
cd shelf-check
cargo run --locked -- --memory
cargo run --locked -- --memory --linear
cargo run --locked -- --memory --touch
cargo run --locked -- --memory --render 80x24
cargo run --locked --no-default-features --features desktop --bin shelf-check-desktop
```

终端用方向键、Tab 和回车操作，`Esc` 逐层返回，`]` 前进，`j` 管理任务，`x` 取消当前任务，`/` 打开命令面板，`F6` 切到逐行，`q` 退出。以下操作逐行输入，可复现单章导出。

```text
set 海
n
run
n
run
go from-71003
set 5
go to-71003
set 5
go format-71003
+
back
go start-71003
run
status
```

逐行模式可用 `list` 重听当前内容，`tasks` 检查队列，`cancel 编号` 定向取消，`history` 查看记录，`back` 返回，`forward` 前进。

## 生成可以直接打开的网页

从 CellWeft 根目录执行。先按[构建说明](../../docs/GUIDE.md#打包同一份应用到浏览器)准备 `wasm32-unknown-unknown` 和样板锁文件对应的 `wasm-bindgen` 命令。下面把生成的绑定、Wasm、样式和脚本一起放进单个 HTML，双击即可使用。

```sh
lab=integration/downloader/shelf-check
export CARGO_TARGET_DIR="$PWD/target/shelf-check"
CARGO_PROFILE_RELEASE_STRIP=none cargo build --manifest-path "$lab/Cargo.toml" --release --locked --target wasm32-unknown-unknown
CELLWEFT_WEB_NAVIGATION=history scripts/bundle-web.sh "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/shelf-check.wasm" "$CARGO_TARGET_DIR/site" "$lab/Cargo.lock"
python3 integration/downloader/standalone.py "$CARGO_TARGET_DIR/site" "$CARGO_TARGET_DIR/index.html"
```

若浏览器禁用本地文件的存储或 WebAssembly，运行 `python3 -m http.server 8080 --bind 127.0.0.1 --directory "$CARGO_TARGET_DIR/site"`，用本机浏览器访问 `http://127.0.0.1:8080/`。

## 生成独立的手机工程

从 CellWeft 根目录执行，目标目录需要尚不存在。生成器复用脚手架和 [shelf-check](shelf-check/Cargo.toml)，页面逻辑保持单份。构建工具与模拟器要求见[平台手册](../../docs/PLATFORMS.md)。

```sh
python3 integration/downloader/mobile.py target/shelf-mobile
cd target/shelf-mobile
./cw android :app:assembleDebug :app:assembleDebugAndroidTest :app:assemblePreview --max-workers=1
./cw ios
```

按当前平台选择构建命令。Android 项目位于 `native/android`，用 Android Studio 运行 `app` 模块。iOS 用 Xcode 打开 `native/ios/CellWeftDemo.xcodeproj`，选择模拟器运行或测试。两端都包含[交互测试](mobile-tests/)。Android 预览采用本地调试签名，iOS 模拟器应用只能在模拟器运行。这个工程不包含下载器的移动客户端或真实下载能力。

## 开发者检查

仍在框架根目录执行。终端自动化使用类 Unix 伪终端。[尺寸遍历](shelf-check/tests/reflow.rs)在单进程里检查 34,080 个场景，不启动桌面窗口和模拟器。网页自动化依赖 `scripts/` 的 Playwright、axe-core 和相应浏览器。可以单独指定一个浏览器名。

```sh
lab=integration/downloader/shelf-check
export CARGO_TARGET_DIR="$PWD/target/shelf-check"
cargo test --locked --manifest-path "$lab/Cargo.toml"
cargo test --locked --manifest-path "$lab/Cargo.toml" --no-default-features --features desktop
cargo build --locked --manifest-path "$lab/Cargo.toml" --release
python3 integration/downloader/test-terminal.py "$CARGO_TARGET_DIR/release/shelf-check"
node integration/downloader/test-web.cjs "$CARGO_TARGET_DIR/index.html" chromium webkit firefox
```

[compare.py](compare.py) 是面向迁移前版本的可选对照，仅适用于[基准提交](MIGRATION.md)及相同结构的项目。需要自行具备两个下游仓库的访问与使用权限。编译样板、使用框架和运行公共 CI 都无需这些仓库。它读取下载器和 Official API 的已提交 HEAD，不读取未提交修改。两份源码先导出到临时目录，再在那里加入可选依赖和[测试模块](probe.rs)。同时检查配置字段覆盖和原有 Web 路由测试。后者使用回环地址和临时文件。整个过程不启动下载器主程序、预热服务或请求真实内容。复核时使用可信的本地仓库，保持临时目录与编译缓存位于两个下游仓库之外。

```sh
python3 integration/downloader/compare.py ../Tomato-Novel-Downloader
```

真实接入时复用业务层的解析、配置、任务和历史。样板中的 [rules.rs](shelf-check/src/rules.rs) 只为离线演示保留直接书号和可对照的范围规则。链接不跟随跳转，只接受能匹配本地数据的 ASCII 数字。
