# 一种字号，怎样排出主次

先写下用户打开这一页最想做的事。值班时想知道灯是否正常，调整灯光时想知道改动的效果。两页都以光束强度为第一个可调控件，但适合占据第一屏的位置不同。[对照源码](../examples/catalog/src/tasks.rs)共用字段、公式、数据和颜色。

| 值守概览 | 调节灯光 |
|---|---|
| ![值守，先读扫光状态和强度，再找到调节工具](images/m10-monitor-touch.png) | ![调节，先操作强度，紧接着看半径和负载](images/m10-adjust-touch.png) |

[宽屏值守](images/m10-monitor-web.png) · [宽屏调节](images/m10-adjust-web.png) · [系统强制色](images/m10-monitor-mono.png) · [窄屏大字](images/m10-monitor-large.png) · [纯文本终端](TERMINAL.md)

### 在其他设备上比较

| 运行环境 | 值守概览 | 调节灯光 |
|---|---|---|
| 桌面窗口 | [macOS](images/m10-monitor-egui.png) · [Linux 窄窗口](images/m10-monitor-linux-narrow.png) · [Wine 窄窗口](images/m10-monitor-win-narrow.png) | [macOS](images/m10-adjust-egui.png) · [Linux 窄窗口](images/m10-adjust-linux-narrow.png) · [Wine 窄窗口](images/m10-adjust-win-narrow.png) |
| Android 模拟器 | [常规](images/m10-monitor-android.png) · [两倍字号](images/m10-monitor-android-large.png) | [常规](images/m10-adjust-android.png) · [两倍字号](images/m10-adjust-android-large.png) |
| Apple 模拟器 | [iPhone](images/m10-monitor-iphone.png) · [辅助功能字号](images/m10-monitor-iphone-large.png) · [iPad](images/m10-monitor-ipad.png) | [iPhone](images/m10-adjust-iphone.png) · [辅助功能字号](images/m10-adjust-iphone-large.png) · [iPad](images/m10-adjust-ipad.png) |

两组桌面窄窗口是在宽窗口把光束强度调到 77% 并保存，随后缩到 490 × 640 的画面。和宽屏相比，读数与工具从两栏变成了上下两块。

对比 [393 × 852 的网页](images/m10-monitor-touch.png)与 [iPhone 窗口](images/m10-monitor-iphone.png)。两者都能放下百分比，但只有前者在这次测试中有足够行数绘制大数字。可以把辅助信息和图形移到下方，通过滚动查看。改变系统字号时保留用户选择的字号，重新计算布局。[各平台启动参数](PLATFORMS.md#在同一宿主比较两种构图)

## 先选阅读顺序，再分配空间

在轻量模板中，用下面的代码替换 `src/lib.rs` 里的导入和 `page()`，保留末尾的移动端入口。这里用一条摘要代替真实数据源。`lead` 给结论加粗、留出标记列，`note` 把来源缩进。两行紧挨着，和其他内容之间仍有空行。键盘从开关开始，读屏按文档顺序能先读摘要。

```rust
use cellweft_core::prelude::*;

pub fn page() -> Session {
    let result = flow(0, [
        lead("风力减弱，渡船已复航"),
        note("北堤站　更新于 14:20"),
    ]);
    let tools = section("到港提醒", [
        Field::switch("notify", "启用提醒", true),
        Field::stepper("minutes", "提前", 10, 0, 60, "分钟"),
    ]);
    Composition::monitor(result, tools)
        .minimums(28, 32)
        .after(note("临时停航时仍会提醒。"))
        .build("folio", "渡口")
        .expect("unique field ids")
}
```

`Composition` 生成普通的布局块，默认用精简工具栏，并降低全局命令的颜色权重。每个页面只有自己的表单、焦点、校验和撤销历史。已有的 `Session::page`、`Session::new` 和自绘组件仍可单独使用。

| 页面要解决的问题 | 入口 | 默认空间分配 |
|---|---|---|
| 先读状态，再使用工具 | `Composition::monitor(reading, tools)` | 3∶2，最少 40 和 36 格，栏距 4 |
| 先改值，同时看结果 | `Composition::editor(controls, result)` | 3∶2，最少 44 和 32 格，栏距 3 |
| 浏览索引，查阅详情 | `Composition::browse(index, detail)` | 1∶2，最少 24 和 40 格，栏距 3 |
| 填一张短表 | `Composition::form(fields)` | 这张表居中，最多 80 格 |
| 编辑、切换分组、预览 | `Composition::workbench(main)` | 使用 `workspace()`。通过 `.panel` 或 `.rich_panel` 提供预览，窄屏可用预览命令打开 |
| 从现有布局开始 | `Composition::custom(body)` | 流式填满，块的组织由作者决定 |

- 双栏使用**当前容器扣除边距和边框后的宽度**。放不下两侧最小宽度和栏距时，第二块排到第一块下方。宽屏按比例分配，优先满足两侧最小宽度。旋转或调大字体不会调换两块的阅读和操作顺序。
- 先在双栏上调用 `.ratio`、`.minimums`。接着可用 `.before`、`.after` 添加通栏内容，或用 `.map_body` 包一层框。它们把内容组合成一个普通块，此后双栏参数已经确定。
- `.into_block()` 只取内容，便于放进页签、网格、条件区或另一套预设。外层决定页面间距、工具栏和颜色。例如[站点页](../examples/catalog/src/gallery/mod.rs)把树放在前面，选中站点的说明紧接其后。
- `.build(id, title)` 应用预设，返回可继续配置的 `Session`。`.with_layout(fluid())` 可以解除单张表的宽度上限，`.toolbar(Toolbar::Full)` 可以显示更多命令。`.style(...)` 替换整份样式，只想改一个值时可用 `.responsive` 修改已解析的预设。
- 程序不会根据亮色、字段位置或控件类型推断页面的业务重点。需要强调异常时，直接写明异常和处理办法，并保留相应的操作入口。

## 同字号下的文字层次

传统字符终端通常由用户统一设置字体与字号。部分终端有单独的文字尺寸扩展，例如 [kitty 的文字尺寸协议](https://sw.kovidgoyal.net/kitty/text-sizing-protocol/)。CellWeft 以可移植的字符格为基准。浏览器缩放、系统大字和应用整体字号会改变可用行列，随后重新排版。

| 用途 | 写法 | 无颜色时的线索 |
|---|---|---|
| 页面名和章节 | `.build` 的标题、`section` 或 `Section::new` | 位置、独立行、标题标记、分隔线和嵌套缩进 |
| 结论、关键读数 | `lead("…")` | 首行标记、加粗、后续行与正文对齐 |
| 正文 | `paragraph("…")` | 语义分段，`.measure(64)` 可只给段落限制行宽 |
| 补充说明 | `note("…")` | 缩进，配合 `flow(0, …)` 靠近所说明的对象 |
| 局部强调 | `.marker("!")`、`.bold()`、`.indent(2)`、`.rule(true)`、`.tone(...)` | 标记和缩进保留。左对齐的末行有余地时才延伸分隔线 |

`.measure` 限制整段的宽度，包含缩进和标记，并在分配到的区域内居中。`.align` 控制每行文字的对齐。窄屏会压缩缩进，必要时移除装饰，避免挤占正文。换行按字素簇和显示宽度计算，保留显式换行。`.height(width)` 可以提前测量排版后的行数。

用 `Hierarchy` 设置全页标题、命令、二级和更深标题的样式。`.responsive` 每次从这套默认值出发，只修改当前视口。`Section::style` 的局部覆盖优先级最高，且只影响自己的标题。`Section::gap` 调整直接子项之间的距离。以下例子在小屏去掉大节的前缀，保留标题下的内容和嵌套关系。

```rust
use cellweft_core::prelude::*;

pub fn page() -> Session {
    let signal = section("信号", blocks![
        Field::switch("power", "通电", true),
        Section::new("定时", [
            Field::stepper("hour", "启动时间", 18, 0, 23, "时"),
        ]).style(TextStyle { marker: "·", ..TextStyle::note() }),
    ]);
    let detail = flow(0, [
        lead("日落后自动开启").marker("|"),
        note("断电期间保留设置。").measure(42),
    ]);
    Composition::editor(signal, detail)
        .ratio(4, 3)
        .minimums(30, 24)
        .map_body(|body| frame(body).padding(1, 0).into())
        .build("folio", "灯塔").unwrap()
        .hierarchy(Hierarchy {
            section: Some(TextStyle {
                marker: "##",
                bold: true,
                ..TextStyle::default()
            }),
            ..Hierarchy::quiet()
        })
        .responsive(|view, page| {
            if view.cols < 42 {
                page.style.row_gap = 0;
                page.hierarchy.section = Some(TextStyle {
                    bold: true,
                    rule: true,
                    ..TextStyle::default()
                });
            }
        })
}
```

已有主题可以从 `TextStyle::heading(&page.style, 2)` 取得该级别的默认样式，再改其中几个属性。要让页面的符号和颜色自动随主题变化，保留 `Hierarchy` 中相应的 `None`。标题、键盘焦点、已选项各自有独立的语义和标记，标题符号无需再写进标题内容。

## 动态读数与图表

静态段落、分组、文字样式和六种布局入口都在基础库中。可选功能沿用已有开关，按需编译。

- 开启 `components` 后可用 `live_text(|s| …)` 返回随会话变化的段落。回调只读取会话，因为测量、绘制、生成无障碍描述时都可能调用它。自绘控件可调用 `Painter::paragraph`，并通过自己的 `describe` 提供原文。
- 开启 `art` 后，`readout("光束强度", "%", power)` 用三行半格字符画整数，加上标签共四行。`power` 是一个接收 `&Session`、返回 `i32` 的函数。`.digits(3)` 为最多三位预留宽度，负号占一位。`.min_rows(32)` 设置视口高度门槛。窄屏、短页、位数超出或关闭字符画时自动回到文字。单位和完整数值都保留，读屏只收到一条读数。
- `widgets` 的柱状图、`widgets + art` 的折线图仍接受固定高度。传入 `ChartHeight::fit(4, 14).reserve(3)` 时，图形占 4 到 14 行，另有一行标签，并尽量给图例预留三行。`Context::remaining_rows` 表示从组件顶端到首屏正文底部的行数，屏外为零。它只用于选择显示密度，滚动不会反复改变图高。`available_rows` 仍是容器的高度预算。

完整的可运行示例见[动态文字与读数](COMPONENTS.md#同一个数值的三种表达)。[交互设计](INTERACTION.md)介绍如何让按钮、只读值和可调节值各自有清楚的外形。

## 检查读屏顺序与窄屏效果

```sh
# 在框架仓库
python3 scripts/check-layout.py --example monitor --outline --touch 36x28 200x52
cargo run --locked -p cellweft-gallery --example monitor -- --memory --render 80x24
cargo run --locked -p cellweft-gallery --example adjust -- --memory --linear

# 在生成的项目
./cw check-layout --outline 32x22 80x24 160x40 260x52
```

`--outline` 逐屏列出标题、读数、首个正文操作和焦点的坐标。标题级别按结构计算，页面或当前对话框为 H1，嵌套章节从 H2 到 H6，更深分组保持 H6。隐藏整组时移除它的标题和空白，显示后使用原来的标识。检查器还会检查标题跳级、空标题、节点越界、可操作区域重叠和触摸尺寸。

1. 在无颜色的 `--render` 中找到主信息、首个可操作控件和补充说明。把宽度缩小到两栏合并的前后各一格，再检查一次。
2. 用 `--linear` 输入 `list`，听或读标题和正文。标题只出现一次，装饰、软换行和字符画不应读成一串符号。
3. 在窗口中调大系统字号、旋转、切换页签、打开再关闭编辑器。检查焦点回到原位置，输入值和撤销历史保留，正文可以滚到末尾。
4. 读屏实际体验要用对应系统验证。Android 标题标记与其他宿主的数字级别有差别，见[各端语义与人工验收](ACCESSIBILITY.md)。

## 从旧页面迁移

可以逐段替换。保留表单键、文档 ID 和处理函数，先用 `flow` 贴近说明和控件，再用双栏预设替换原来的 `split`。手写的 `Session::page` 继续使用原有全局工具栏策略。自定义宿主若逐字段匹配 `Layout::Section`、`Layout::Stack` 等公开枚举，请给无需读取的字段加 `..`。手动构造 `PageSpec`、组件 `Context` 或 `Region` 的代码需补上新字段。旧的字段值文档无需因页面构图而迁移。
