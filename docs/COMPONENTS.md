# 从现成控件到动态字符画

[潮汐观测站](../examples/catalog/src/gallery/mod.rs) 是一个可运行的例子。点灯塔暂停扫光，调亮度看数字和进度联动，到“站点”折叠分支或跳转到第一百万行，到“航记”试中文多行编辑，最后到“工坊”改分栏比例、暂停帆船和翻页。

![潮汐观测站的宽屏布局](images/m10-gallery-web.png)

[看桌面与触屏同步操作动图](images/gallery.gif) · [灯塔控件源码](../examples/catalog/src/gallery/sky.rs) · [站点与虚拟列表](images/gallery-web-stations.png) · [多行编辑与预览](images/gallery-web-log.png) · [字符画工坊](images/gallery-web-lab.png)

动作来自两个独立浏览器窗口。同一组操作分别在 1,040 × 880 的键鼠视口和 396 × 880 的触摸视口中执行。录制以 100 ms 为步长推进浏览器时钟。

```sh
cargo run --locked -p cellweft-gallery -- --memory
cargo run --locked -p cellweft-gallery -- --memory --render 140x42 --at-ms 720
cargo run --locked -p cellweft-gallery -- --memory --touch --scene 38x32 --at-ms 1300
python3 scripts/new-app.py ../beacon --id beacon --template gallery
cd ../beacon
./cw check-layout --at-ms 1000 32x24 80x24 200x52
./cw desktop --memory
```

生成器把页面、控件和文本素材放进新项目的 `src/gallery/`，保留对当前框架的路径依赖。页面入口是 `page()`，应用 ID 由 `--id` 指定，省略时默认 `reader`。想从简单表单开始，可以用 `python3 scripts/new-app.py ../notes --id notes --features widgets,art`。默认模板和旧的 `Art` 都不要求这些扩展。

## 按需选择

| Cargo 功能 | 写页面时能用到的东西 |
|---|---|
| `components` | `Widget`、`control`、`widget`、`drawing`、`Painter`、`Target`、条件布局和局部状态 |
| `widgets` | 导航、集合、图表、文本和状态控件，自带 `components` |
| `art` | `Canvas`、`BrailleCanvas`、字标、颜色、响应式插图和帧素材，自带 `components` |
| `motion` | 时钟采样、关键帧、补间、[页面淡入淡出](NAVIGATION.md#页面和菜单过渡)和局部刷新，自带 `components` |
| `overlays` | 选择菜单、确认框、[开屏和横幅](OVERLAYS.md)，自带 `components`，可独立播放开屏帧 |
| `full` | 上述全部功能，包括组合用法，如 `line_chart`、`spinner` 和会播放的插图 |

扩展开关在 `cellweft` 和 `cellweft-core` 上同名。共用多个宿主时，在直接依赖的 `cellweft-core` 上配置一次即可。只用终端与 Web 可以在 `cellweft` 上配置。`cellweft` 默认启用本机剪贴板。关闭它可以设置 `default-features = false`。每个扩展都沿用核心已有的运行时依赖。

下文每段 Rust 都可以作为独立二进制入口，用 `cellweft` 和 `full` 编译。在生成器的共享页面里改为 `use cellweft_core::prelude::*;`，让 `page()` 返回构造好的 `Session`，启动由各端入口负责。

## 交互标记

`Painter::button`、`Painter::entry` 接收局部格子、显示文字和带语义名称的 `Target`，登记成功后才画外观。`p.cues()`、`p.style()`、`p.disabled()` 可以用于更自由的自绘。选择状态用 `Target::selected`，需要聚焦和滚入视野的部件用 `current`。只在其余选项可用方向键到达时，用 `tab_stop` 给一组视图声明唯一的顺序停靠点。装饰性图形不登记热区。参见[完整的层级示例](INTERACTION.md)和[组合控件检查](../crates/core/tests/cues.rs)。

## 同一个数值的三种表达

这个例子需要 `art` 和 `widgets`，两者会启用 `components`。同一个值有可读的数字、随数值变化的说明和可操作的输入。`readout` 在放得下时用半格字符拼出数字，空间不足或关闭字符画时显示普通文字。两个只读块都不增加键盘停靠点。曲线在留出图例后，随剩余行数改变高度。

```rust
use cellweft::prelude::*;

fn power(s: &Session) -> i32 {
    s.form().number("lamp").unwrap_or(0)
}

fn main() {
    let status = flow(0, blocks![
        readout("光束强度", "%", power).digits(3).min_rows(32),
        live_text(|s| note(format!("照明半径 {} m", power(s) * 14))),
    ]);
    let tools = Field::slider("lamp", "强度", 76, 0, 100, "%");
    let history = section("上周记录", blocks![
        line_chart("每日均值", [40, 52, 68, 65, 52, 70, 73],
            ChartHeight::fit(3, 10).reserve(2), Tone::Muted),
        note("周一至周日，单位为百分比"),
    ]);
    let page = Composition::monitor(status, tools).after(history)
        .build("lamp", "灯塔值守").unwrap();
    cellweft::run(page).unwrap();
}
```

`Context::remaining_rows` 是到正文首屏底部的空间提示。组件在首屏以下时，这个值为零，仍应提供能滚动阅读的最小内容。`Context::available_rows` 是容器本身的高度预算。`Paragraph::height(width)` 和 `Painter::paragraph` 使用同一套换行和悬挂缩进规则。自绘时另外提供 `describe`，里面只写原文，不重复标记。更多写法见[构图手册](COMPOSITION.md)。

## 组合控件

`blocks![…]` 接受不同类型，逐项转换成 `Block`。控件用稳定 ID 关联状态，布局变化不改变 ID。面板内的字段也要在整页唯一。

```rust
use cellweft::prelude::*;

fn main() {
    let data = virtual_list("record", "观测记录", 1, 1_000_000, |i| {
        format!("第 {} 次观测", i + 1)
    }).rows(6).transient();
    let editor = stack(blocks![
        Field::multiline("notes", "正文", "海风\n  白帆", 500),
        accordion("details", "更多设置", false,
            Field::switch("stamp", "自动加时间", true)),
    ]);
    let page = tab_view("view", "视图", "write", [
        ("write", "写作", editor),
        ("read", "记录", data.into()),
    ]);
    cellweft::run(Session::page("logbook", "航记", page).unwrap()).unwrap();
}
```

| 场景 | 入口与约定 |
|---|---|
| 页签与分组 | `tab_view` 同时管理页签和面板。`accordion` 管理展开。`pagination` 管理页号。三者的导航状态默认不写入文档 |
| 要保存的选择 | `tabs`、`sidebar`、`breadcrumb`、`menu_bar`、`radio` 返回单选控件，可配 `when` 条件内容。`checklist` 的每一项是独立开关 |
| 大量数据 | `list`、`table` 和 `tree` 支持 `.rows(n)` 和 `.transient()`。`Row` 用键和单元格表示，`Branch::children` 组织子树。表格窄时保留文本路径。树分支可点按展开或折叠 |
| 按页生成 | `virtual_list` 的当前值和跳转行号从 1 开始，提供内容的回调从 0 开始。点当前行后可输入行号。回调会重复调用，应当快速、稳定且不阻塞 |
| 输入 | `Field::searchable` 提供候选过滤。`Field::multiline` 保留缩进、空行和换行。编辑期间的草稿由宿主维护，确认时作为一次修改进入历史 |
| 联动显示 | `caption`、`badge`、`tooltip`、`rich_text`、`markdown`、`code_block`。Markdown 只处理支持的行内标记和行前缀，不执行 HTML |
| 数据反馈 | `progress`、`progress_with`、`bar_chart`、`sparkline`。`line_chart` 还需 `art`，`spinner` 和 `animated_number` 还需 `motion` |
| 布局 | `split(a, b).ratio_from("ratio").minimums(28, 30)` 按数字字段调节两边占比，放不下时上下排列。参见[布局手册](LAYOUT.md) |

`s.form().flag("stamp")`、`.number("record")` 和 `.text("notes")` 返回 `Option`。需要纳入保存与撤销的数据放进字段。`.transient()` 适合当前行、页号等浏览状态，切换时不会显示“未保存”。校验失败或撤销跨面板时，框架可以切换临时页签、展开折叠组来显示目标，保留参与保存的条件值。

## 给现有字段换一套画法

`control(field, widget)` 让字段继续处理校验、操作、持久化和历史。只改外观时实现一个 `draw` 就够了。下例没有显式注册热区，系统自动把控件区域关联到开关。

```rust
use cellweft::prelude::*;

struct Star;
impl Widget for Star {
    fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
        let on = matches!(ctx.value(), Some(Value::Flag(true)));
        let text = if on { "[*] 已收藏" } else { "[ ] 收藏" };
        let color = if ctx.focused { Tone::Accent } else { Tone::Foreground };
        p.write(p.bounds(), text, p.color(color), on, Align::Start);
    }
}

fn main() {
    let star = control(Field::switch("star", "收藏", false), Star);
    cellweft::run(Session::page("shelf", "书架", star).unwrap()).unwrap();
}
```

写复合控件时，可以给一个字段注册多个动作。例子里的两个按钮都是针对同一个数字的操作。每个热区占用一整行触摸高度。用方向键、线性模式或点击都能改同一个值。

```rust
use cellweft::prelude::*;

struct Counter;
impl Widget for Counter {
    fn measure(&self, ctx: &Context<'_>) -> usize {
        2 * ctx.row_height()
    }
    fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
        let n = ctx.session.form().number("count").unwrap_or(0);
        for (i, key, label, action, disabled) in [
            (0, "less", "减少", Action::Decrease, n == 0),
            (1, "more", "增加", Action::Increase, n == 9),
        ] {
            let r = ctx.row(i);
            let color = if disabled { Tone::Muted } else { Tone::Accent };
            let text = format!("{label}  {n} 份");
            p.write(r, &text, p.color(color), ctx.focused, Align::Start);
            p.target(r, Target::new(key, format!("{label}份数"), action).disabled(disabled));
        }
    }
}

fn main() {
    let count = control(Field::stepper("count", "份数", 1, 0, 9, "份"), Counter);
    cellweft::run(Session::page("orders", "份数", count).unwrap()).unwrap();
}
```

- 一个绑定对应一个表单焦点。需要多个独立输入时，组合多个字段。只显示内容可以用 `widget`，简单闭包可以用 `drawing(行数, 替代文本, 绘制函数)`。
- `validate` 检查定义，`preferred_width` 提供理想宽度，`measure` 返回字符行数，`draw` 在局部坐标内画。`ctx.width` 为列数，`ctx.row(i)` 已考虑触摸最小高度。用 `describe` 给读屏和线性入口提供稳定描述。
- `Painter` 裁剪越界绘制，`target` 拒绝越界、重复、重叠或过小的操作区并返回 `false`。用 `Target::id_for("count", "more")` 得到可供测试使用的稳定 ID。提供带上下文的名称以及 `.selected`、`.current`、`.disabled`、`.help` 等状态。
- 自定义动作可用 `Action::Command` 交给 `Widget::input`，在这里将它映射为普通表单动作。`State` 是控件私有的临时键值表，失败时局部修改一起回滚，载入或放弃时重置。参考[原子性测试](../crates/core/tests/components.rs)和[集合控件](../crates/core/src/widgets/collection.rs)。

## 把字符画作为布局中的一块内容

单幅小图从 `ascii_art(include_str!("logo.txt")).alt("晴天")` 起步。想针对手机和桌面使用不同构图，可以给同一块内容提供多个版本。下面把自制画布、字标和一句短文本放在一起。

```rust
use cellweft::prelude::*;

fn main() {
    let mut sky = Canvas::new(48, 7);
    sky.overlay(2, 1, &banner("PORT").glyph('#').brush(Tone::Accent).canvas());
    sky.text(36, 1, "  /|\n /_|\n___|___\n\\_____/", Tone::Foreground);
    sky.line((0, 6), (47, 6), '~', Tone::Muted);
    sky.tint("|", Brush::new(Tone::Warning).bold());
    let title = artwork()
        .wide(sky)
        .medium(banner("PORT").canvas())
        .compact("~ PORT ~")
        .align(Align::Center)
        .alt("雾港");
    let page = stack(blocks![title, Field::switch("light", "航标灯", true)]);
    cellweft::run(Session::page("port", "雾港", page).unwrap()).unwrap();
}
```

- `.wide`、`.medium`、`.compact` 都是 `.variant` 的别名，可以提供更多版本。用当前容器的宽度和可用行数筛选，优先最宽、同宽时最高的版本。不会裁半张图或把每行分别居中。没有合适版本时显示 `alt`，`decorative()` 的装饰图则收起。
- `Canvas` 以格为单位，支持 `text`、`overlay`、`path`、`line`、`rect`、`crop`、`erase`、`shade` 和 `tint`。`Canvas::parse` 适合读文本素材。`Brush::new(Tone::Accent).bold().on(Tone::Muted)` 可以跟随主题，也能指定 `0xRRGGBBu32`。注意给硬编码颜色检查高对比主题。
- `banner` 用内置的 5 × 5 字形拼字，不能拼出的标题保留原文。`BrailleCanvas::new(30, 5)` 在 30 × 5 格内提供 60 × 20 个点，调用 `pixel`、`line`、`circle` 后用 `canvas(Tone::Accent)` 取出图。终端需要字体具备对应字形，数据内容应另给摘要。
- 绘制坐标以左上角为原点，中文和组合字符按显示宽度计算。字符画会随平台字体略有差异。用 `.alt` 写意义，不要让读屏逐个朗读符号。

### 导入带颜色的文本

已有 UTF-8 彩色素材可以用 `Canvas::from_ansi(include_str!("flag.ans"), Tone::Foreground)?` 读入，再交给 `ascii_art` 或 `sprite`。支持 SGR 的粗体、前景色和背景色，包括 16 色、256 色和 RGB。重置恢复指定画笔。无背景的空格保持透明，有背景的空格保留底色。颜色跨行延续，组合字形沿用首个字符的颜色。

导入器只接受换行与上述样式指令。清屏、光标移动、链接、响铃、未支持的样式及残缺转义会返回 `AnsiError::Unsupported { offset }`，位置从零按字节计算。单边超过 65,535 格时返回 `TooLarge`。旧式 DOS 编码的文件需先转换为 UTF-8。

## 两种动画写法

有现成帧时，`sprite` 会预留所有帧的最大宽和高。帧内容变长不会推动下面的按钮。`durations` 按帧覆盖默认毫秒数，未指定的帧使用 `interval`。有 `art` 就能取样或显示静态帧，启用 `motion` 后宿主才持续播放。

```rust
use cellweft::prelude::*;

fn main() {
    let boat = sprite(["\\___/    ", "  \\___/  ", "    \\___/"])
        .playback(Playback::PingPong)
        .interval(160)
        .durations([500, 160, 500])
        .play_when("play", Value::Flag(true));
    let body = stack(blocks![
        artwork().variant(boat).alt("小船").tint("_", Tone::Accent),
        Field::switch("play", "播放", true),
    ]);
    cellweft::run(Session::page("boat", "渡口", body).unwrap()).unwrap();
}
```

`Playback` 有 `Loop`、`Once`、`PingPong` 和 `Paused`。绑定条件关闭时停在首帧并撤掉定时器，重新开启时从头播放。需要从特定时刻采样时，调用 `frame_at(ms)`。

程序化绘制适合扫光、光标、图表和留白随宽度变化的场景。下例里的光点只占一行。调节功率后，数值控件从屏幕上的当前值补间到新的目标。

```rust
use cellweft::prelude::*;

fn main() {
    let sweep = drawing(1, "", |_, p| {
        let path = Keyframes::new(0.)
            .to(0.7, 1., Ease::InOut)
            .to(1., 0.6, Ease::Out);
        let timing = Animation::new(1400).repeat(Repeat::PingPong).fps(12);
        p.animate(timing, move |p, sample| {
            let last = p.width().saturating_sub(1);
            let x = (path.at(sample.progress) * f32::from(last)).round() as u16;
            p.text(x, 0, "*", Tone::Warning);
        });
    });
    let meter = progress_with("功率", |s| s.form().number("power").unwrap_or(0) as u8)
        .animate(Tween::new(360).ease(Ease::InOut));
    let message = transition(caption(Tone::Positive, |s| {
        format!("第 {} 页", s.form().number("page").unwrap_or(1))
    })).watch("page").enter(Effect::Typewriter).exit(Effect::Fade).duration(500);
    let content = stack(blocks![
        sweep, Field::slider("power", "功率", 50, 0, 100, "%"), meter,
        pagination("page", "页码", 1, 3), message,
    ]);
    cellweft::run(Session::page("light", "灯光", content).unwrap()).unwrap();
}
```

| 需求 | 选择 |
|---|---|
| 进场、翻页、切换文字 | `transition(content)`，配 `watch`、`enter`、`exit` 和 `duration`。有 `Fade`、`Reveal`、`Dissolve`、`Typewriter` 和 `Slide`。只动静态文字和装饰，移除的子树立即失去命中区 |
| 画任意一帧 | `p.animate` 覆盖当前区域，`p.animate_in(区域, …)` 指定局部区域。`Sample` 有进度、已过毫秒、循环轮次和完成状态，可用 `between` 和 `color` 对数值或颜色插值 |
| 控制时间 | `Animation::new(ms)` 可设 `delay`、`ease`、`fps`、`interval` 和 `repeat`。重复方式有 `Once`、`Times(n)`、`Loop` 和 `PingPong`。`schedule_in` 让回调决定下一帧的间隔 |
| 平滑追踪值 | `p.tween(target, Tween::new(ms), …)`，初次显示默认直接取目标值，可用 `from` 指定起点。运行中换目标从上一帧续接 |
| 重播和节能 | 同一控件内按注册顺序匹配轨道，保持顺序稳定。更换 `Animation::key` 可以重播。减少动态效果时，单次动画直接完成，循环取静止画面 |

## 接入自己的宿主

用 `cellweft_core::grid` 或 `cellweft::surface` 里的 `Surface::render_at`，传入持续递增的 `FrameTime::at(ms)`，系统要求减少动画时附加 `.reduced(true)`。保留同一个 `Surface`。旧的 `render` 和 `terminal` 仍可生成静态快照。

1. 首帧、窗口重排或操作后读取完整 `Scene`。先画 `ink`，再依次叠加 `layers`。没有单独图层的画布可以用 `all_ink()` 顺序合成。层内绘制坐标为整页坐标，局部画布需要减去层原点。
2. 有 `next_ms` 时按需唤醒，再用实际经过的时间取样。仅时钟变化且版本一致时读取 `damage()`，按层 ID 清空并重画列出的层。空的绘制列表也要擦除旧内容。版本变化或无法识别的层需要完整帧。
3. 动画回调只画图，不能注册输入区域或递归安排动画。纯动画帧不更新焦点、编辑器、任务、文档和读屏公告。宿主可降低刷新频率，实际帧速受设备、调度与前后台状态影响。
4. 用 `--at-ms` 复现指定画面，`--no-motion` 检查静止状态，`--linear` 检查文字交互。运行 `scripts/check-features.sh` 验证十种功能组合，`python3 scripts/measure-features.py --web` 测独立项目的开销。

[控件实现](../crates/core/src/widgets/) · [字符画](../crates/core/src/art/) · [动画时间轴](../crates/core/src/animation.rs) · [跨平台验证](VERIFICATION.md)
