# 用 CellWeft 写一份应用

## 从多平台模板开始

有前后步骤的应用，可以从 `python3 scripts/new-app.py target/journal --id journal --template flow` 开始。它演示了返回原控件、展开导出选项、离开页面后查看进度和取消。详见[页面导航、状态恢复与后台任务](NAVIGATION.md)。需要开屏、菜单与确认时可选 [`--template layers`](OVERLAYS.md)。下面使用轻量设置页。

在 CellWeft 根目录执行下列命令。需要 Python 3、Rust 和 POSIX shell。各端的额外工具只在编译对应目标时需要，见[构建说明](PLATFORMS.md)。

```sh
python3 scripts/new-app.py ../Folio --id folio
cd ../Folio
./cw terminal --snapshot --memory
./cw check-layout --outline
./cw render 160x40
./cw scene 40x32 --touch
./cw desktop
```

默认工程保留基础表单。`--features widgets,art` 开启指定扩展。`--template gallery` 生成可编辑的潮汐观测站工程，页面与文本素材在 `src/gallery/`。写一个自定义控件、做字符画或安排动画可从[带完整代码的手册](COMPONENTS.md)开始。`./cw scene 120x40 --at-ms 800` 与 `./cw render 120x40 --at-ms 800` 可以查看指定时间的画面。

生成器不会覆盖已有目录。应用标识为小写字母开头的 1 到 32 个小写字母或数字。它也用作可执行文件名，请避开 Cargo 的构建目录名和 Windows 的保留文件名。新项目是单独的 Cargo 工作区。第一次运行会生成自己的 `Cargo.lock`，建议连同源码一起提交。

| 改动 | 位置 |
|---|---|
| 字段、布局、名称、主题、校验、任务 | `src/lib.rs` 的 `page()` |
| 终端、线性、Web 的入口 | `src/terminal.rs` |
| 桌面启动、存储和窗口 | `src/desktop.rs` |
| Android 应用名、包名、签名和资源 | `native/android/app` |
| iOS 标识、签名、资源和入口 | `native/ios/CellWeftDemo.xcodeproj` 和 `native/ios/Demo` |

将以下代码替换到生成的 `src/lib.rs` 开头，保留末尾的 `application` 和 `export!`。品牌可单独配置。页面 ID 要与注册名一致，这里都用 `folio`。

```rust
use cellweft_core::prelude::*;

fn typography() -> Block {
    section("段落", [
        Field::slider("size", "字号", 18, 12, 32, "px"),
        Field::stepper("indent", "首行缩进", 2, 0, 4, "em"),
    ])
}

pub fn page() -> Session {
    let heading = section("标题", [
        Field::switch("bold", "加粗", true),
        Field::segmented("align", "对齐", "center", [
            ("start", "居左"), ("center", "居中"), ("end", "居右"),
        ]),
    ]);
    let name = Field::text("name", "方案名称", "晚风", 32);
    let layout = stack([
        columns([typography(), heading]),
        section("文件", [name]),
    ]);
    Session::page("folio", "阅读样式", layout)
        .expect("valid layout")
        .brand("书房")
        .with_layout(workspace().navigation(22).preview(36, 40))
        .style(Style::default().switches(SwitchStyle::OnOff))
        .panel("方案预览", |v| match &v["name"] {
            Value::Text(name) => format!("当前方案　{name}"),
            _ => unreachable!(),
        })
        .validate_with(|values| {
            let mut errors = Errors::new();
            if matches!(&values["name"], Value::Text(s) if s.trim().is_empty()) {
                errors.insert("name".into(), "请填写名称".into());
            }
            errors
        })
}
```

首次试验用 `./cw terminal --memory`，或在保存过旧模板时使用新路径 `./cw terminal --state demo.json`。改掉已保存的字段键后，旧文档需要迁移。没有匹配的迁移规则时框架会保护旧文件。

### 布局如何组合

用 `./cw render 160x40` 看宽屏首帧，再用 `./cw scene 40x32 --touch` 检查小屏下生效的样式和按钮热区。已有表单只加 `.with_layout(workspace())` 和 `.panel(...)` 就能显示宽屏预览。参见[布局与样式](LAYOUT.md)中的完整示例、宽度计算和迁移提示。

| 调用 | 含义 |
|---|---|
| `section("标题", fields)` | 显示标题。没有显式组名的字段继承最近的标题 |
| `stack(items)` | 按声明顺序上下排列 |
| `columns(items)` | 每项一列，单列最小宽度 34 个逻辑字符格，放不下就折行 |
| `grid(3, 28, items)` | 最多三列，每列至少 28 格。只剩一列时适应当前宽度 |
| `dashboard(28, items)` | 在当前容器里尽量多排几列 |
| `split(a, b).ratio(2, 1).minimums(40, 24)` | 非等宽分栏，放不下时上下排列 |
| `frame(child).border(Border::Rounded)` | 包裹分组、段落或字段，内边距随可用空间缩小 |
| `paragraph("说明").measure(60)` | 会换行的只读文字，内容也出现在逐行入口 |
| `Session::page(id, title, block)` | 校验并编译布局。失败时 `PageError` 带分组、位置和字段路径 |

容器可以接收字段或子布局，混排时用 `stack([typography(), name.into()])`。复用同一个分组多次时，为每个字段生成独立 ID。布局嵌套最多 24 层，不接受空组、空标题、零列或小于 12 格的最小列宽。调整窗口只重排，焦点和历史依然按原始字段顺序维护。线性模式按声明顺序读取分组、段落和字段，不要求理解二维布局。

### 用其他平台运行

```sh
./cw terminal --accessible --memory
./cw desktop --memory
./cw package
./cw web
python3 scripts/preview.py
./cw android :app:assemblePreview
./cw ios
```

桌面用 `--memory` 试改数据，或用 `--state FILE` 保存到指定文件。打包后会在项目的 `dist` 中得到 `folio.app`、`folio.exe` 或 `folio`，取决于当前平台。已有同名产物时可以用 `./cw package dist/v2` 选择新目录。通用 Mac 包和 Windows 无 shell 环境的用法见[平台说明](PLATFORMS.md#桌面)。

停止 Web 预览用 Ctrl+C。桌面依赖 egui，手机只编译桥接库和当前页面。`./cw android` 将 Rust 运行库写入本项目的 `native/android/Generated`，并引用框架仓库的 Compose 模块。`./cw ios` 会更新本项目的 `native/ios/GeneratedKit`，再用 Xcode 运行应用。修改页面后重新执行对应命令。不要在生成的目录中手改框架。

模板的 `cw` 用相对路径引用框架，移动文件夹时保持相对位置。只要增删已有控件、换分组或加校验，平台目录不必改。新增交互时，先在 Rust 里定义动作和字符排版。复用已有语义角色的交互可以沿用各宿主的点击、键盘和读屏实现。添加新角色需要补齐宿主语义映射和线性描述。

## 在现有项目里接入终端与 Web

如果只需要 Rust 库，在消费应用的目录里运行 `cargo add` 即可。建议选定一个已审查的提交并保留 `Cargo.lock`。下例从本地克隆读取提交号，Cargo 仍从公开仓库获取源码。

```sh
REV=$(git -C ../CellWeft rev-parse HEAD)
cargo add cellweft --git https://github.com/zhongbai2333/CellWeft --rev "$REV"
```

通过 Git 依赖使用库不需要复制演示项目。要运行脚手架和原生构建脚本，仍请克隆仓库。下面是本地联调时的替代配置。

假设你的 Rust 二进制项目 `my-form` 和 `CellWeft` 位于同一父目录。使用 Rust 2024，工具链至少 1.90。加入路径依赖后，终端、线性模式和浏览器共用同一个 `main.rs`。

```toml
[dependencies]
cellweft = { path = "../CellWeft/crates/cellweft" }
```

只做自己的宿主时，可直接依赖 `../CellWeft/crates/core` 中的 `cellweft-core`。若使用默认终端宿主但无需系统剪贴板，把 `default-features = false` 加进 `cellweft` 的依赖选项，终端原生粘贴仍可用。

已有程序自己解析参数时，调用 `cellweft::run_interactive(&mut session, options, update)`。`TerminalOptions` 分别控制 `linear`、`touch` 和 `reduced_motion`。它不会读取进程参数或打开状态文件。常规保存仅记录会话内的值，应用配置仍由业务代码写入。

`update` 在界面线程上接收 `&mut Session`。可用 `try_recv` 读取后台消息，更新动态标签的数据后调用 `refresh_view()`，有结果时用 `notify` 播报一次。工作未结束时返回 `Some(Duration::from_millis(150))`，空闲返回 `None`。不要在这个回调里阻塞等待。普通页面可直接传 `|_| None`。输入输出重定向会进入线性模式，应用若只允许交互操作，应在进入宿主前自行检查终端。参见[可运行示例与宿主实现](../crates/cellweft/src/native.rs)。

如果应用自己管理后台工作，在 `update` 中调用 `session.set_exit_warning(Some("退出将停止正在写入的任务。"))`，完成后传 `None`。此时普通退出会先弹出确认，默认继续使用。警告变化时选择会复位。警告只保留在当前会话，不影响撤销、放弃修改或存档。宿主仍负责在退出时收尾，进程被强制终止时无法保证弹出确认。

需要把字符界面嵌入现有 HTTP 服务时，可以让服务端持有 `Session` 和 `cellweft::surface::Surface`，由 `cellweft::web_assets::GRID_JS` 与 `STYLES_CSS` 提供匹配版本的绘制工具和样式。`web/grid.js` 暴露测量、绘制、分区和语义控件对齐函数，完整的浏览器事件处理可参考 [web/host.js](../web/host.js)。服务端负责鉴权、会话隔离、事件校验和并发控制。网页不能把表单的可见性当成授权边界。静态 Web 示例无需搭建此服务。

## 完整的最小应用

以下代码保存为 `src/main.rs`。修改“行宽”时，三种入口会遵守同一组范围。清空“名称”再保存，光标会回到出错的字段。

```rust
use cellweft::{Errors, Field, Response, Session, Value};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ui = Session::new("my-form", "显示偏好", vec![
        Field::text("name", "名称", "夜读", 20)
            .group("方案").help("给这份偏好起个名字。"),
        Field::stepper("width", "行宽", 36, 16, 80, "字"),
        Field::choice("align", "对齐", "left", [
            ("left", "左对齐"), ("center", "居中"),
        ]),
        Field::switch("wrap", "自动换行", true),
        Field::button("show", "显示当前名称"),
    ])?
    .validate_with(|values| {
        let mut errors = Errors::new();
        if matches!(&values["name"], Value::Text(t) if t.trim().is_empty()) {
            errors.insert("name".into(), "请填写名称".into());
        }
        errors
    })
    .on_button(|_, values| match &values["name"] {
        Value::Text(t) if !t.trim().is_empty() => Response::Message(format!("当前方案为{t}")),
        _ => Response::Message("尚未填写名称".into()),
    })
    .panel("行宽预览", |values| match values["width"] {
        Value::Number(n) => format!("每行最多 {n} 字"),
        _ => String::new(),
    });
    cellweft::run(ui)
}
```

```sh
cargo run -- --memory
printf 'go width\nset 42\nview\nback\nsave\nq\n' | cargo run -q -- --linear --memory
cargo run -- --snapshot --memory
```

`--memory` 适合调试。移除它后，点保存或输入 `save` 才会写入本机。用 `--state PATH` 可以选择路径。`--snapshot` 输出当前语义快照，包含字段内容，避免把真实个人资料贴进公开问题。

## 打包同一份应用到浏览器

在应用目录运行。安装与应用自身 `Cargo.lock` 中的 `wasm-bindgen` **完全匹配**的 CLI，工具版本以 [Web 构建说明](../README.md#从源码构建-web) 为例。下方 `my-form` 使用二进制目标的实际名称。

```sh
rustup target add wasm32-unknown-unknown
CARGO_PROFILE_RELEASE_STRIP=none cargo build --locked --release --target wasm32-unknown-unknown
../CellWeft/scripts/bundle-web.sh \
  target/wasm32-unknown-unknown/release/my-form.wasm target/site Cargo.lock
python3 -m http.server 8080 --bind 127.0.0.1 --directory target/site
```

`bundle-web.sh` 只需要 Wasm、输出目录和锁文件。使用独立的生成目录，脚本会更新同名文件。它将生成绑定、宿主 JS、CSS 和 HTML，独立应用没有示例导航链接。访问[字符界面](http://127.0.0.1:8080/)。不要用 `file://` 打开。移动浏览器使用同一套页面，默认预览仅接受本机访问。

## 页面重点、操作与状态

默认模板从 `Composition::workbench` 起步，并显式保留完整工具栏。短表可以用 `Composition::form`。读数先行、操作先行和索引详情分别用 `monitor`、`editor` 和 `browse`。用 `lead` 概括结论，`note` 标记次要说明，嵌套 `section` 自动形成标题层级。查看[两段可直接替换的示例](COMPOSITION.md)，用 `./cw check-layout --outline` 比对窄屏和宽屏的文档顺序。

先把需要同时理解的内容放进同一组。窄屏按源顺序展开，方向键从第一个可操作字段开始。值守页可以先排只读读数，调节页可以先排滑轨和反馈。`.toolbar(Toolbar::Compact)` 精简常驻命令。按钮、输入框、可选项与进度条可用 `.cues(...)` 调整全页标记，或用 `.field_cues("power", ...)` 单独调整。它们不会改动数据键名和存档。

[运行两个任务对照页，查看完整代码与验证步骤](INTERACTION.md)

## 字段契约

| API | 值 | 常用行为 |
|---|---|---|
| `Field::switch` | `Value::Flag` | 开关、确定开启或关闭 |
| `Field::stepper` | `Value::Number(i32)` | 闭区间，步长 1，支持输入完整整数 |
| `Field::slider` | `Value::Number(i32)` | 空间充足时增加滑杆，保留数字输入和加减按钮 |
| `Field::choice` | `Value::Text` 中的选项键 | 左右循环或打开字符选项列表 |
| `Field::segmented` | `Value::Text` 中的选项键 | 短选项可并排点选，空间不足时可打开选项列表 |
| `Field::text` | `Value::Text` | 单行，按扩展字素簇计长度，另有 64 KiB 上限 |
| `Field::multiline` | `Value::Text` | 保留空行和缩进，确认后可撤销整次修改 |
| `Field::searchable` | `Value::Text` 中的选项键 | 可筛选的选项列表 |
| `Field::button` | 不产生持久化值 | 以字段 ID 调用应用注册的处理器 |

- 应用 ID 用 ASCII 字母、数字、下划线或连字符。字段 ID 和选项键必须非空、唯一且不含控制字符或首尾空白。将它们视为持久化接口。修改中文标签或字段顺序不改变已有配置的键。
- `.group(...)` 和 `.help(...)` 提供上下文。`.read_only()` 可聚焦、不可改。`.disabled()` 跳过导航，拒绝写入。控件创建时检查定义和值域。应用校验在保存和载入时运行，建议保持纯函数，错误表以可聚焦的字段 ID 为键。
- 启用 `components` 后，`.transient()` 可用于浏览状态。按需使用 `tab_view`、`accordion` 和 `pagination`，切换面板不必保存。字段 ID 需在隐藏面板间也保持唯一。
- 每个会话当前使用一份有序的字段表，分组是字段信息。新增常规字段只改应用。底层 `Form::replace` 等可以单独用于动态列表，Web 宿主按稳定 ID 更新语义节点。运行中改变字段结构还需要协调草稿、历史与存储。
- `.themes(...)` 接收静态颜色表，`.artwork(...)` 接收静态字符画帧。纯装饰不承载操作说明，主题序号已进入保存文件。`.panel(...)` 用当前草稿生成只读文本，支持长文换行与滚动。实际示例见[阅读样式](../examples/catalog/src/settings.rs)和[个人资料](../examples/catalog/src/profile.rs)。

## 用同一个页面验证不同屏幕

业务代码里只定义一次 `page()`。下面这个例子可另存为消费项目的 `examples/widths.rs`。运行 `cargo run --example widths -- --memory --snapshot` 时会先检查窄屏按钮，再输出页面快照。

```rust
use cellweft_core::{grid::{Metrics, Surface}, prelude::*};

fn main() {
    let page = Session::page("reader", "阅读", section("文字", [
        Field::slider("size", "正文字号", 18, 12, 32, "px"),
        Field::switch("bold", "标题加粗", true),
    ])).unwrap();

    let mut view = Surface::default();
    let small = view.render(&page, Metrics::touch(34, 18), 0);
    let plus = small.region("inc:size").unwrap();
    assert!(plus.rect.w >= 6 && plus.rect.h >= 2);
    assert!(small.region("range:size").is_none());
    let wide = view.render(&page, Metrics::pointer(96, 32), 0);
    assert!(wide.region("range:size").is_some());
    cellweft::run(page).unwrap();
}
```

`Metrics::touch` 的默认单位是 6 列 × 2 行。自建宿主应按实际字体和设备密度向上取整，显式填写 `min_w` 和 `min_h`。`Scene` 的 `ink` 提供字符和底色，`nodes` 提供焦点、热区与无障碍信息。`rows - footer` 之前的内容可滚动，尾部按 `footer` 行预留空间。收到输入后用 `Event::new(scene.version, id)` 交给 `Surface::dispatch`，然后按返回的信号处理副作用并重新绘制。输入法的组字、选区和未确认文本留在宿主。

## 宿主与任务

使用 `cellweft::run` 会自动接入当前宿主。若接入自己的运行时，保持以下顺序。

1. 用 `Session::screen(0)` 读取只读快照。`Screen` 和 `Node` 借用原会话。按 ID 记录用户动作，结束借用后调用 `session.send(Intent::on("width", Action::Increase))`。
2. 处理 `Result<Signal, Reject>`。`None` 表示无需外部副作用，仍要刷新快照。`BeginEdit` 请求宿主开始编辑。`Exit` 允许退出。错误保留有效数据，读取 `notice` 和 `errors` 呈现原因。不要把每个 `Ok` 都当成保存成功。
3. 仅当收到 `Store(doc)` 才进入写入流程。先调用 `check_document`，写入成功后用同一份 `doc` 调用 `stored`。失败用 `notify(message, true)` 报告并保留脏状态。异步写入需在宿主串行化，避免旧回执覆盖新基线。
4. `Response::task` 创建跟随草稿的任务。需要确认后独立执行、允许继续编辑时使用 `Response::background` 或 `Background::new`。两种方式都按节拍推进，默认只推进一个运行项。每次调用闭包只做少量工作并返回 `Update::Progress(0..=100)`、`Done` 或 `Failed`。默认宿主按节拍调用 `advance(ticket)`，单次耗时会阻塞界面，网络或重 CPU 操作应另起工作线程或使用外部异步运行时。
5. 只在单个会话里使用 `report(ticket, update)`。共享队列使用 `session.task_token()`。让工作线程随结果带回原令牌，UI 线程先用 `token.is_current(&session)` 确认仍有效，再写入结果缓存并调用 `token.report(&mut session, update)`。持有 `cellweft_host::Host` 时用 `host.session()` 读取会话，`host.report(&token, update)` 提交。重试生成新令牌，取消或重载使旧令牌失效。编辑持久字段只会取消与草稿绑定的任务。实际停止工作线程仍由应用完成。
6. 查询、筛选与选中行可以声明为 `.transient()`。它们不参与保存、撤销或取消任务。`on_form_button` 和 `form_panel` 能读这些字段。需要先检查输入时，使用 `try_on_form_button`，返回 `Err(说明文字)` 会产生错误提示且不创建任务。点击时复制任务计划，避免检索条件变化后写错对象。对于读取整个表单并启动草稿任务的回调，临时字段一旦改变，运行中的任务仍可完成，旧请求的重试入口则失效。需要重新提交时请让用户确认当前选择。只读取持久字段的 `on_button` 保留原有重试行为。
7. 外部数据变化后用 `session.refresh_view()` 或 `host.refresh_view()` 刷新预览和布局。普通按钮回覆和任务结束已经触发刷新。成功载入文档会恢复临时字段初值。切换用户或数据源时，应用还应隔离自己持有的缓存。

每个任务选定一个进度来源。内置宿主会按节拍调用任务闭包，闭包可通过 `try_recv()` 读取该任务的独立通道。通道暂时为空就返回最近的百分比，断开且没有终态时报告失败。如果使用自建事件循环向 `Host::report` 投递更新，先在启动按钮处理完成后取令牌，并停止对该任务调用 `tick` 或 `advance`。两种方式同时推进一个任务会造成进度回退，框架会把回退视为无效更新。

可运行的[独立样板](../integration/downloader/README.md)和[工作线程测试](../crates/host/tests/worker.rs)分别展示表单取值、进度、取消、迟到消息和预览更新。

其余约定见[架构说明](ARCHITECTURE.md)。当前公共 API 仍可调整，已有消费者建议固定到具体提交，并保留自己的锁文件。
