# 用 CellWeft 写一份应用

## 从多平台模板开始

在 CellWeft 根目录执行下列命令。需要 Python 3、Rust 和 POSIX shell。各端的额外工具只在编译对应目标时需要，见[构建说明](PLATFORMS.md)。

```sh
python3 scripts/new-app.py ../Folio --id folio
cd ../Folio
./cw terminal --snapshot --memory
./cw desktop
```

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

| 调用 | 含义 |
|---|---|
| `section("标题", fields)` | 显示标题。没有显式组名的字段继承最近的标题 |
| `stack(items)` | 按声明顺序上下排列 |
| `columns(items)` | 每项一列，单列最小宽度 34 个逻辑字符格，放不下就折行 |
| `grid(3, 28, items)` | 最多三列，每列至少 28 格。只剩一列时适应当前宽度 |
| `Session::page(id, title, block)` | 校验并编译布局。失败时 `PageError` 带分组、位置和字段路径 |

容器可以接收字段或子布局，混排时用 `stack([typography(), name.into()])`。复用同一个分组多次时，为每个字段生成独立 ID。布局嵌套最多 24 层，不接受空组、空标题、零列或小于 22 格的列宽。调整窗口只重排，焦点和历史依然按原始字段顺序维护。线性模式只读分组和字段，不要求理解二维布局。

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

模板的 `cw` 用相对路径引用框架，移动文件夹时保持相对位置。只要增删已有控件、换分组或加校验，平台目录不必改。全新的交互类型需要为终端、Web、egui、Compose、SwiftUI 和线性描述补齐相应行为。

## 在现有项目里接入终端与 Web

假设你的 Rust 二进制项目 `my-form` 和 `CellWeft` 位于同一父目录。使用 Rust 2024，工具链至少 1.90。加入路径依赖后，终端、线性模式和浏览器共用同一个 `main.rs`。

```toml
[dependencies]
cellweft = { path = "../CellWeft/crates/cellweft" }
```

只做自己的宿主时，可直接依赖 `../CellWeft/crates/core` 中的 `cellweft-core`。若使用默认终端宿主但无需系统剪贴板，把 `default-features = false` 加进 `cellweft` 的依赖选项，终端原生粘贴仍可用。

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

`bundle-web.sh` 只需要 Wasm、输出目录和锁文件。使用独立的生成目录，脚本会更新同名文件。它将生成绑定、宿主 JS、CSS 和 HTML，独立应用没有示例导航链接。访问 [表单](http://127.0.0.1:8080/) 或 [字符视图](http://127.0.0.1:8080/?view=grid)。不要用 `file://` 打开。移动浏览器用同一套页面，默认预览仅接受本机访问。

## 字段契约

| API | 值 | 常用行为 |
|---|---|---|
| `Field::switch` | `Value::Flag` | 开关、确定开启或关闭 |
| `Field::stepper` | `Value::Number(i32)` | 闭区间，步长 1，支持输入完整整数 |
| `Field::slider` | `Value::Number(i32)` | 在可用时显示滑块，可精确输入。范围过大时手机会回退为步进器 |
| `Field::choice` | `Value::Text` 中的选项键 | 左右循环、弹出选项或原生选择器 |
| `Field::segmented` | `Value::Text` 中的选项键 | 短选项可并排点选，空间不足时按宿主选择折行或弹出选项 |
| `Field::text` | `Value::Text` | 单行，按扩展字素簇计长度，另有 64 KiB 上限 |
| `Field::button` | 不产生持久化值 | 以字段 ID 调用应用注册的处理器 |

- 应用 ID 用 ASCII 字母、数字、下划线或连字符。字段 ID 和选项键必须非空、唯一且不含控制字符或首尾空白。将它们视为持久化接口。修改中文标签或字段顺序不改变已有配置的键。
- `.group(...)` 和 `.help(...)` 提供上下文。`.read_only()` 可聚焦、不可改。`.disabled()` 跳过导航，拒绝写入。控件创建时检查定义和值域。应用校验在保存和载入时运行，建议保持纯函数，错误表以可聚焦的字段 ID 为键。
- 每个会话当前使用一份有序的字段表，分组是字段信息。新增常规字段只改应用。底层 `Form::replace` 等可以单独用于动态列表，默认 Web 宿主目前在启动时创建固定的表单节点。应用运行中改变字段结构需要额外协调草稿、历史、存储和 DOM。
- `.themes(...)` 接收静态颜色表，`.artwork(...)` 接收静态字符画帧。纯装饰不承载操作说明，主题序号已进入保存文件。`.panel(...)` 用当前草稿生成只读文本，支持长文换行与滚动。实际示例见[阅读样式](../examples/catalog/src/settings.rs)和[个人资料](../examples/catalog/src/profile.rs)。

## 宿主与任务

使用 `cellweft::run` 会自动接入当前宿主。若接入自己的运行时，保持以下顺序。

1. 用 `Session::screen(0)` 读取只读快照。`Screen` 和 `Node` 借用原会话。按 ID 记录用户动作，结束借用后调用 `session.send(Intent::on("width", Action::Increase))`。
2. 处理 `Result<Signal, Reject>`。`None` 表示无需外部副作用，仍要刷新快照。`BeginEdit` 请求宿主开始编辑。`Exit` 允许退出。错误保留有效数据，读取 `notice` 和 `errors` 呈现原因。不要把每个 `Ok` 都当成保存成功。
3. 仅当收到 `Store(doc)` 才进入写入流程。先调用 `check_document`，写入成功后用同一份 `doc` 调用 `stored`。失败用 `notify(message, true)` 报告并保留脏状态。异步写入需在宿主串行化，避免旧回执覆盖新基线。
4. `Response::task` 创建合作式任务。每次调用闭包只做少量工作并返回 `Update::Progress(0..=100)`、`Done` 或 `Failed`。默认宿主按节拍调用 `advance(ticket)`，单次耗时会阻塞界面，网络或重 CPU 操作应另起工作线程或使用外部异步运行时。
5. 自建宿主可从工作队列接收消息，在持有会话的线程上调用 `report(ticket, update)`。重试获得新票号。取消、编辑字段和撤销会使旧票号失效。核心能丢弃迟到消息，外部资源的实际取消仍由宿主完成。

其余约定见[架构说明](ARCHITECTURE.md)。当前公共 API 仍可调整，已有消费者建议固定到具体提交，并保留自己的锁文件。
