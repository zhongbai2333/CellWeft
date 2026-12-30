# 布局与样式

写一个页面时，先按阅读顺序组织内容，再决定宽屏多出来的空间给谁。字段 ID、值、校验和撤销只在 `Session` 中保存一次。终端、Web、egui、Compose 和 SwiftUI 都使用 Rust 算好的字符坐标。手机切到横屏或电脑拖动窗口时，无需另建一棵控件树。

[页面构图与文字层级](COMPOSITION.md) · [生成工程](GUIDE.md) · [工作台源码](../examples/catalog/src/studio.rs) · [终端实录](TERMINAL.md) · [渲染协议](ARCHITECTURE.md)

## 在编辑器右边放一份实时预览

下面两个 Rust 示例都能独立替换模板中从 `use` 到 `page()` 的部分。示例使用 `--id folio`，其他项目应同步修改页面 ID。保留文件末尾的移动端工厂。

```rust
use cellweft_core::prelude::*;

pub fn page() -> Session {
    let body = section("正文", [
        Field::stepper("indent", "首行缩进", 2, 0, 6, "字"),
        Field::switch("wrap", "自动换行", true),
    ]);
    let heading = section("标题", [
        Field::text("title", "章名", "海边来信", 32),
        Field::switch("bold", "加粗", true)
            .switch_style(SwitchStyle::labels("[粗体]", "[常规]")),
    ]);

    Session::page("folio", "排版", grid(2, 36, [body, heading]))
        .expect("valid page")
        .with_layout(workspace().navigation(22).preview(38, 42))
        .style(Style::default().gap(3, 1).switches(SwitchStyle::Track))
        .rich_panel("样张", |v| {
            let Value::Text(title) = &v["title"] else { unreachable!() };
            let Value::Number(n) = v["indent"] else { unreachable!() };
            let title = paragraph(title).align(Align::Center);
            let wrap = if v["wrap"] == Value::Flag(true) { "自动换行" } else { "手动换行" };
            [
                if v["bold"] == Value::Flag(true) { title.bold() } else { title },
                paragraph(""),
                paragraph(format!("{}潮水退了，沙滩上留下了一枚贝壳。", "　".repeat(n as usize)))
                    .measure(52),
                paragraph(wrap).tone(Tone::Muted),
            ]
        })
}
```

`.panel("标题", |values| String)` 可以直接返回一段文字。需要逐段设置字重、颜色、对齐和行长时，用 `.rich_panel`。两者各自只注册一份内容，展开按钮、窄屏弹窗、逐行模式复用同一份结果。标题、缩进与换行可在字符预览中呈现。指定 EPUB 字体和字号时需要由应用显示相应参数或接入独立的排版引擎。

预览函数应当快速且只依赖字段值。第一次需要预览时才生成内容，改值、撤销、重做、放弃和重新载入会清除缓存。调整窗口只重新换行。未确认的输入法文字保留在宿主，提交后更新预览。

### 不写断点时会得到什么

以这段代码、40 行高、默认鼠标输入为例。主栏内两列需要 `36 + 3 + 36 = 75` 格，宽窗口左右各留 3 格。优先满足主栏，再放预览，最后加入分组导航。

| 视口列数 | 布局 |
|---|---|
| 80 及以下 | 正文和标题上下排列，预览用命令打开 |
| 81 至 121 | 正文和标题并排 |
| 122 至 146 | 编辑区右侧出现样张。预览最少 38 格 |
| 147 起 | 左侧增加 22 格分组导航。预览期望占编辑与样张可用宽度的 42%，主栏最小宽度优先 |

这些数字属于上面的示例。实际[排版工作台](../examples/catalog/src/studio.rs)导航宽 24 格，部分尺寸会调整间距。变更字号或旋转设备后，比较的是**当前可用列数**。视口不足 16 行或扣除工具栏等只剩不到 6 行时，侧栏收起。只有一组可用字段时省略导航。未注册预览时不为它占位。长页中的栏跟随文档滚动，内容过长可点“展开”阅读全文。

![排版工作台的导航、编辑区和样张](images/studio-web.png)

## 选择页面策略

`Session::new` 创建的简单字段列表和 `Session::page` 创建的布局树都支持 `.with_layout(...)`。已有的 `session.layout()` 仍然读取内容树，`session.page_layout()` 读取基础策略。

| 策略 | 适合的内容 | 行为 |
|---|---|---|
| `PageLayout::Auto` | 普通表单 | 默认使用可用宽度，空间足够时显示当前字段说明 |
| `fluid()` | 仪表盘、列表 | 内容独占页边距内的空间 |
| `centered(88)` | 短表单、阅读页 | 当前页面最多 88 格，包含页边距。窄屏自动收缩 |
| `workspace()` | 编辑、预览、设置 | 支持主栏、样张、分组跳转，按需要折叠 |
| `fullscreen()` | 监视器、小窗口 | 默认零外边距，精简页头，保留标题和操作命令 |

`workspace().navigation(0)` 关闭导航，`.preview(0, 0)` 仅保留按需打开。默认的主栏宽度由内容决定。网格优先保留前两列，分栏使用两边的最小宽度，外框计入边线与内边距。希望更早显示样张时，用 `.main_min(48)` 允许编辑区先折叠。想优先保留三列时，可将三列与两个间距之和作为 `main_min`。

## 组合布局并换一种风格

```rust
use cellweft_core::prelude::*;

const INK: &[Theme] = &[
    Theme { name: "青竹", accent: 0x98e1bc, ..THEMES[0] },
    THEMES[2],
    THEMES[3],
];

pub fn page() -> Session {
    let tags = dashboard(18, [
        Field::switch("notes", "批注", true),
        Field::switch("index", "索引", true),
        Field::switch("cover", "封面", false),
    ]);
    let info = stack([
        Block::from(paragraph("本地书架").bold().tone(Tone::Positive)),
        paragraph("只保存到本机。").measure(30).into(),
        Field::button("check", "检查").tone(Tone::Warning).into(),
    ]);
    let tree = split(frame(tags), frame(info).padding(2, 1))
        .ratio(2, 1).minimums(42, 26);
    Session::page("folio", "内容选项", tree)
        .expect("valid page")
        .with_layout(fluid())
        .themes(INK)
        .style(Style::default()
            .border(Border::Rounded)
            .highlight(Highlight::Marker)
            .heading(Tone::Positive)
            .gap(3, 1))
        .responsive(|view, page| {
            if view.cols < 48 {
                page.style.margin = Some(0);
                page.style.border = Border::None;
            }
            if view.rows >= 36 && !view.touch_mode() {
                page.style.density = Density::Comfortable;
            }
        })
}
```

上面的代码演示圆角边框和非等宽分栏。在[个人资料页](../examples/catalog/src/profile.rs)里，短表改用 `Composition::form`，维持一列，方便在标签、输入和帮助之间往返。

![居中的个人资料表单，按填写顺序纵向排列](images/m10-profile-web.png)

| 积木 | 约定 |
|---|---|
| `stack(items)`、`section("标题", items)` | 上下排列。最近的分组标题给未指定 `group` 的字段提供默认组名 |
| `columns(items)` | 最多每项一列，每列期望至少 34 格 |
| `grid(3, 28, items)`、`dashboard(28, items)` | 前者最多三列，后者尽量多列。宽度不足时按行折叠，多出的整格由前几列分配 |
| `split(a, b).ratio(2, 1).minimums(42, 26)` | 扣除间距后按权重分配，在两侧最小值内调整。容纳不下时按声明顺序堆叠 |
| `frame(child).border(Border::Double).padding(2, 1)` | 局部边框和左右、上下内边距。窄屏先缩减水平内边距，再隐藏放不下的边线 |
| `paragraph("正文").measure(60).align(Align::End)` | 在分配区域内居中放置至多 60 格的文字列，列内右对齐。支持 `Start`、`Center`、`End`。空段落留一行 |

同一数组混排不同类型时，首项用 `Block::from(...)`，其余项用 `.into()`。分栏权重必须为正数。多列的最小宽度不得低于 12 格，单列可适应当前容器。当触摸要求更大时，容器还会为两个最小按钮预留宽度。重复字段 ID 或无效布局在建页时返回 `PageError`。

## 带交互的布局

启用 `widgets` 后，`split(a, b).ratio_from("ratio").minimums(28, 30)` 可绑定上方已声明的数值字段。输入由表单维护，两边放不下时仍会换行。启用 `components` 后，`when(id, value, content)` 按前面已经声明的字段值控制内容，隐藏后移出常规导航，保留它绑定的值。`tab_view` 和 `accordion` 组合了这一机制。自绘控件按 `Context::width` 和 `Context::available_rows` 决定画法。详见[控件与字符画](COMPONENTS.md)。

## 页面间距和对齐

在设计一组页面时，先画出正文、字段名和值三条对齐线。把留白用在分组上。书名和作者可以相邻，简介和操作隔一行。普通、聚焦、等待和错误状态应复用同一组列。横屏可以增加内容宽度，键盘弹出时优先滚动到当前控件。

```rust
use cellweft_core::prelude::*;

pub fn page() -> Session {
    let style = Style::default()
        .margins(2, 1)
        .gap(2, 1)
        .control_padding(2)
        .value_width(20)
        .dialog_width(68);
    let options = stack(blocks![
        lead("导出选项").marker(""),
        note("只改变当前书目的设置").indent(0),
        Field::stepper("start", "起始章", 1, 1, 64, ""),
        Field::stepper("end", "结束章", 64, 1, 64, ""),
    ]);
    Session::page("edition", "章节范围", options)
        .unwrap()
        .with_layout(centered(68))
        .style(style)
}
```

| 选择 | 影响范围 |
|---|---|
| `margins(2, 1)` | 左右各两列，上下各一行。弹窗沿用当前页面可用宽度和外边距，`dialog_width` 可再收窄。`centered(68)` 的 68 列包括左右外边距，常规正文宽度为 64 列 |
| `margin(2)` | 只指定左右。未指定时根据可用列数分级，满屏模式默认无外边距。极窄时先缩小外边距，尽量留出 14 列和两个触摸目标。短视口压缩上下留白 |
| `gap(2, 1)` | 栏间两列，同行级内容间一行。`flow(0, …)` 把相关文字放在一起。单行字段错误可以占用原有的一个空行，多行提示继续把内容向下排，避免遮挡 |
| `control_padding(2)` | 通栏按钮和输入提示左右对称预留两列，焦点符号占用这段空间。字段名和错误正文共用起点。控件较窄时先收紧到一列。整行触摸范围保持不变 |
| `button_align(Align::Center)` | 操作按钮、主按钮和导航按钮的文字默认按字符格居中。多行逐行计算，焦点符号不挤占正文。输入框、展开项和表单字段名仍从左侧开始 |
| `.compact_height()` | 单个字段省去宽松模式的额外留白，仍为换行和触摸留足空间。可以用 `button("book", "海上旧书店").button_align(Align::Start).compact_height()` 排列搜索结果 |
| `value_width(20)` | 为标签右侧的值指定目标宽度。分段选项用完这一列的宽度。步进器按取值上下限预留数字和单位，数字变化时不移动加减按钮 |
| `frame(content).padding(2, 1)` | 只调整容器内部。嵌套时边框和内边距会累加。若只想区分字重或颜色，可以用 `lead(name).marker("")`、`note(meta).indent(0)` 和普通段落共用左边缘 |

格宽和行高不同，距离按列和行指定。宿主把剩余的不足一格的像素用于居中，并保留安全区域。两侧遇到奇数剩余列时允许相差一列。`Style::button_align` 可设为 `Align::Start`、`Align::Center` 或 `Align::End`，单个按钮上的设置优先。[带方向标记的按钮](NAVIGATION.md#用按钮提示操作结果)默认将名称靠左，导航箭头和菜单标记固定在右端。

使用完整结构体字面量时，`Style` 需补上 `button_align`，`FieldStyle` 需补上 `button_align` 和 `compact_height`。启用 `components` 时，`FieldStyle` 还需指定 `button_cue: None`。也可以用 `..Default::default()` 继承默认值。

终端只能在整行上绘制文字。宽松模式下，单行表单控件上下各留一行，文字和编辑光标都在中间。能按像素居中的宿主保留两行高度。多行标题先按可用列宽换行。触摸模式下，若固定行数使上下无法平分，终端会少画最后一行底色，整块区域仍能点击。自绘区域的 `Painter::fill` 保留开发者给定的矩形。

复查间距时可以按下面的顺序定位问题。

1. **看外框。** 在同一视口比较主按钮、折叠标题和弹窗的左右边缘。若边缘一致，只有文字参差，先检查标题标记、注释缩进和全角标点占用的字符格。
2. **看同一组控件。** 改变数字位数、焦点、禁用状态和校验结果。相邻控件的触摸区域应保持对齐。正文、组内标签和值可以有不同起点，让同一层级复用同一条线。
3. **看变化发生在哪。** 对比 `Scene::region(id)` 的文档坐标。若文档位置不变，整个页面一起移动，先检查滚动和输入法避让。若单个控件跳动，检查是否重复加入提示行，或按当前数字宽度重新分配了整列。给读屏器保留完整的名称和错误原因。

[样板详情页](../integration/downloader/images/detail.png) · [展开后](../integration/downloader/images/options.png) · [报错后](../integration/downloader/images/invalid.png) · [间距回归测试](../integration/downloader/shelf-check/src/tests.rs) · [跨尺寸遍历](../integration/downloader/shelf-check/tests/reflow.rs)

## 调整样式

| 范围 | API 与效果 |
|---|---|
| 全局主题 | `.themes(&'static [Theme])` 提供 sRGB 色板。`Tone` 引用语义颜色，随主题切换。保留高对比方案，检查文字与两种底色的对比度 |
| 操作与层级 | `.toolbar(Toolbar::Compact)` 收起低频全局命令。`.cues()`、`.field_cues()` 和 `.pointer_feedback()` 分别设置全局标记、局部标记和指针反馈配色。看[同一份数据的两种任务布局](INTERACTION.md) |
| 页面 | `Style::default()` 支持 `.gap(列, 行)`、`.margin(列)`、`.margins(列, 行)`、`.control_padding(列)`、`.button_align(...)`、`.value_width(列)`、`.dialog_width(列)`、`.density(...)`、`.text_scale(百分比)`。所有成员也可用结构更新语法配置 |
| 密度 | `Auto` 在普通指针下按实际分栏、折行、段落和间距测量说明能否放下。触摸默认保留说明。`Compact` 隐去行内帮助。`Comfortable` 默认给单行表单控件预留两行，字符终端预留三行。错误提示和语义帮助不因紧凑模式丢失 |
| 字符和边线 | `.symbols(Symbols::ascii())` 或修改 `Symbols` 中的应用标记、标题前缀、焦点、修改状态、增减和滑杆等字符。单格标记若是双宽字或控制字符，回退到默认字符。`Border` 可选 `None`、`Single`、`Rounded`、`Double`、`Ascii` |
| 焦点与开关 | `.focus(Tone::Positive)` 控制焦点色，`Highlight::Fill` 填充背景，`Marker` 使用标记和前景色。`SwitchStyle` 支持 `Check`、`OnOff`、`Track` 和 `labels("开", "关")` |
| 单个字段 | `.tone(...)`、`.button_align(...)`、`.compact_height()`、`.switch_style(...)` 或 `.style(FieldStyle { bold: true, ..Default::default() })`。只改变表现，原有角色、布尔值、键盘动作和文档不变 |
| 动态调整 | `.responsive(\|view, page\| ...)` 每帧从基础样式开始，允许按列数、行数和输入方式覆盖布局和样式。回调应无副作用。`session.resolve(metrics)` 可读取结果 |

`text_scale` 以宿主当前字体为基准，范围 75% 至 200%。宿主先选择字号再测量格宽，响应回调中的字号写入会被忽略，以免列数反复跳变。物理终端字体由终端程序管理。缩小间距或选择紧凑模式不会降低宿主提供的触摸下限。自定义字体可能采用不同的字符宽度表，请用中英文、组合字和表情一起测试。

## 中英文和数字混排

例如 `TIDELINE / 值守概览` 和 `照明半径 1064 m`。一个字符格能确定位置和宽度，但拉丁字母和汉字可能取自两款字体。即使各自的行框正好居中，可见笔画仍会一高一低。

Web、egui、Android 和 iOS 默认在绘制时校准。写页面仍然传普通字符串，不需要手工切分、插入空格或给每个平台设偏移。开发者可以在 Web 上指定 `#app { font-family: "你的等宽字体", monospace; }`，桌面启动时可以设置 `CELLWEFT_FONT` 为中文字体路径。换字体、调字号后建议同时看标题、数值、标点和大字模式。

- 宿主取大写字母和数字 `H08` 的可见中心作为参照，再量中文样本。相差多少就沿纵向平移中文，最多移动当前中文字号的四分之一。没有有效的测量结果时保留原位置。桌面根据格宽缩小时，测量和实际绘制采用同一套缩放逻辑。
- 同款字形用同一个校正量。句号、逗号和全角字符随中文一起移动，保留“一”和“。”在字面里的自然高低。英文小写的下伸部、数字、框线、字符画和带 emoji 显示选择符的序列保留原位置。调整只影响文字绘制，格宽、行高、点击区域、焦点顺序、朗读内容和编辑器光标均沿用原来的规则。
- 真实终端接收字符和样式，像素位置由终端模拟器管理。终端里仍有偏差时，可以配对更合适的等宽字体和中文回退字体。逐行模式保持原文。

### 自定义绘制宿主

把样本的可见中心换算到同一个格子中心坐标系，向下为正。以“英文中心减去中文中心”作为中文偏移。对同一套字体、字号、字重和像素密度复用测量结果，避免在每个字形上单独取中心。文字与字符画若共用绘制通道，先分离几何图元和文字。

| 宿主 | 计算方式 |
|---|---|
| [Web](../web/grid.js) | 使用 Canvas 的 [TextMetrics 可见边界](https://html.spec.whatwg.org/multipage/canvas.html#dom-textmetrics-actualboundingboxascent) 测量 `H08` 和 `国中`。缓存常规与粗体的结果，字体加载完成时重新测量并重画，不中断按压 |
| [egui](../native/desktop/src/paint.rs) | 取 [Galley 的网格边界](https://docs.rs/epaint/0.31.1/epaint/text/struct.Galley.html#structfield.mesh_bounds)，对「中正典黑」分别取中心再平均。考虑每行英文原点的像素取整。不同颜色和层共享本帧的样本，模拟加粗只加水平笔画 |
| [Android](../native/android/cellweft/src/main/java/dev/cellweft/ui/GridFont.kt) | 用 [Paint.getTextBounds](https://developer.android.com/reference/android/graphics/Paint#getTextBounds%28java.lang.String,%20int,%20int,%20android.graphics.Rect%29) 测量常规和模拟粗体的 `H08` 与 `国中`。各绘制层用独立的画笔，避免水平压缩影响测量 |
| [iOS 和 iPadOS](../native/ios/Sources/CellWeft/GridBaselines.swift) | 用 Core Text 的[字形轮廓](https://developer.apple.com/documentation/coretext/ctlineboundsoptions/useglyphpathbounds) 量 `H08` 与 `国中`，再结合 SwiftUI 的实际行高和首条基线，转换纵轴方向并按屏幕像素取整 |

参看[跨端实测](VERIFICATION.md#混排基线实测)和[打包体积](PLATFORMS.md#混排校准的体积变化)。

## 让标题和间距适应容器

`Composition` 可以作为整页入口，调用 `.into_block()` 后也可以放入任意容器。`flow(0, …)` 将帮助文字贴近控件，`Section::gap` 只控制直接子项的间距。嵌套的 `section` 按结构决定标题级别。用 `Session::hierarchy` 指定标题外观，`.responsive` 可以按视口改 `page.hierarchy`，`Section::style` 只覆盖当前标题。手动构造 `PageSpec` 时应提供 `hierarchy`，对 `Layout` 只读部分字段的匹配建议使用 `..`。案例和默认最小宽度见[构图手册](COMPOSITION.md)。

## 开发时如何验证

在生成项目中运行 `./cw check-layout`，一次构建后检查七种尺寸的键鼠和触摸布局。传入一组尺寸可以只看关心的临界点，例如 `./cw check-layout 80x40 81x40 121x40 122x40`。加 `--touch` 或 `--no-touch` 只检查一种输入。在框架根目录运行 `python3 scripts/check-layout.py --bin cellweft-studio` 可检查工作台。

以下是排版工作台的部分输出。栏宽和高度以格计，短横线表示该栏当前收起。控件数包含当前页的命令和单独可操作的增减按钮。文档行数大于视口行数表示需要滚动。

```text
视口        输入    导航  主栏  预览  说明  文档行  控件
40x18       触摸       -    38     -     -      35    23
124x32      键鼠       -    75    40     -      30    28
160x40      键鼠      24    75    49     -      33    31
384x60      键鼠      24   199   143     -      33    31
```

[检查脚本](../scripts/check-layout.py)验证初始窗口文档的绘制与语义边界、重复 ID、按钮与输入控件的尺寸和重叠。出现问题会输出对应尺寸、输入方式与错误，返回非零状态，适合接入 CI。实际字体、键盘遮挡和动态交互还需在宿主中复查。

需要看具体内容时，在生成项目中执行以下命令。前两条输出 Ratatui 首帧，后两条输出适合自动断言的窗口布局。它们默认只使用内存。

```sh
./cw render 160x40
./cw render 40x28 --touch
./cw scene 192x48
./cw scene 40x32 --touch
```

在框架仓库里可以直接运行 `cargo run -q --locked -p cellweft-studio -- --memory --scene 192x48`。`--snapshot` 读取语义和基础配置。`--scene` 包括生效的 `style`、`viewport`、`page_layout`、`panes`、`ink` 和 `nodes`。其中 `viewport.rows` 是可见高度，`rows` 是文档高度。`--render` 需要至少 24 × 6 格，首帧缓冲区最多 1,048,576 格。此保护只用于文本预览命令。终端和窗口宿主各有自己的工具栏与滚动方式。

建议测试刚好可容纳某个分栏的宽度，以及前后各一格。拖动中、编辑中、弹窗中分别改变尺寸，核对值、焦点和撤销。测试时可以断言 `scene.panes.unwrap().preview.is_some()`，或用 `scene.region("inc:size")` 检查触摸热区。见[布局回归](../crates/core/tests/responsive.rs)与[浏览器用例](../scripts/web/responsive.cjs)。

## 从早期版本迁移

- `Session::new`、`Session::page`、原有表单构造器、`columns`、`grid` 和 `.panel` 继续可用。旧版全局 118 列限制已移除。想保留旧页面宽度可显式指定 `.with_layout(centered(118))`。
- 存储文档仍是 schema 1。布局、样式与预览缓存不加入用户存档。应用继续使用原字段 ID 和类型时可读取原值。
- 直接写 `Field`、`Screen`、`Scene`、`Ink` 的结构体字面量或穷举匹配 `Layout` 时要适配新增字段和分支。优先使用构造器，遍历树可用 `children()` 或 `visit()`。宿主读取 JSON 时应允许新增成员。
- 自建渲染器可以绘制 `ink.text`。图形宿主还可读取可选的 `strokes`，按矩形十二等分坐标连接边框。请成套更新 Rust、Wasm、JS 和移动桥接产物。
