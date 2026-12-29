# 覆盖层、开屏与横幅

要试手感，可以在[灯塔交接](../examples/catalog/src/layers.rs)跳过开屏，选择提醒位置，检查交接单，返回后再确认。连续按“试发提醒”，观察计数和焦点。

以下为同一页面在 390 × 760 触摸视口中的实际网页画面，已开启减少动态效果。

| 等待时可先进入 | 确认时只操作前景 | 完成后焦点回到原按钮 |
|---|---|---|
| ![灯塔字符画、加载说明和先进入按钮](images/layers-opening.png) | ![底部确认框列出观测记录，背景变暗](images/layers-popup.png) | ![左上角提示交接单已确认，检查交接单按钮保留焦点](images/layers-toast.png) |

## 快速体验

```sh
cargo run --locked -p cellweft-gallery --example layers -- --memory
cargo run --locked --manifest-path native/Cargo.toml -p cellweft-egui --example layers -- --memory
./scripts/build-web.sh
python3 scripts/preview.py --layers
```

Android 和 iOS 示例使用页面 ID `layers`，启动参数见[平台指南](PLATFORMS.md)。也可以生成自己的多端项目。模板会复制这页 Rust 源码，启用 `overlays` 与 `motion` 来演示[固定位置的菜单过渡](NAVIGATION.md#页面和菜单过渡)。

```sh
python3 scripts/new-app.py target/my-shift --id shift --template layers
cd target/my-shift
./cw terminal --memory
```

已有工程在 `cellweft` 或直接依赖的 `cellweft-core` 上加 `features = ["overlays"]`。它包含 `components`，开屏用内置字符帧，无需单独启用 `art`、`motion` 或安装播放器。`full` 已经包含这些接口。下列代码使用 `cellweft::prelude::*`，多端模板改用 `cellweft_core::prelude::*`。

## 什么时候使用

| 用户在做什么 | 推荐做法 | 返回时发生什么 |
|---|---|---|
| 编辑某项、选择格式、决定是否继续 | `OverlayStyle` 或 `Popup` | 恢复触发点和当前草稿 |
| 打开能独立浏览、检索或继续工作的内容 | [导航页面](NAVIGATION.md) | 返回上一个页面，按书签恢复 |
| 等待首批数据 | `Splash` 配合已有任务 | 用户可先进入，后台工作继续 |
| 收到无需操作的短消息 | `Toast` | 不改变当前输入和导航 |
| 遇到必须处理的错误 | 字段校验、正文或 `notify(message, true)` | 可重读完整原因并修复 |

三种临时界面都不进入书签、文档和撤销记录。对于删除、支付、覆盖等操作，先提供安全的返回选项，执行前重新核对对象的 ID、权限和当前状态。

## 给已有表单增加确认

```rust
use cellweft::prelude::*;

fn page() -> Session {
    Session::new("queue", "队列", vec![
        Field::choice("format", "格式", "txt", [("txt", "TXT"), ("epub", "EPUB")]),
        Field::button("review", "检查任务"),
    ]).unwrap()
    .overlays(OverlayStyle::default().width(44).dim(55))
    .on_button(|id, _| match id {
        "review" => Response::Popup(
            Popup::new("提交任务？")
                .body("可在任务列表中查看进度。")
                .action("继续编辑", Intent::Back)
                .command("确认提交", "commit")
                .selected(0),
        ),
        "commit" => Response::Toast(Toast::success("已确认").at(Dock::TopLeft)),
        _ => Response::Message("操作已失效".into()),
    })
}
```

`Session::overlays` 让现有选择器、短输入和短对话框自动采用覆盖层。显式调用 `session.open_popup(popup)` 或返回 `Response::Popup` 也能单独使用。标题和动作名必须有可读内容。`body` 接受换行，`hint` 为最近一个选项添加辅助说明。选项有提示时会在宽屏留出提示列。普通确认按钮跟随主题的 `button_align`。没有动作时补一个“确定”，已有返回选项且整组能放下时不重复画返回按钮。

- `action` 接受已有的 `Intent`。`command` 指定的字符串只交给 Rust 按钮处理器。客户端只能选择当前对话框的 `pick:N`，不会收到命令字符串。关闭后到达的旧点击被拒绝。
- 每次最多一个模态作用域。再次打开会返回 `Reject::Blocked`。需要后续步骤时，前一个选择完成后再返回下一步。Esc、系统返回或显式返回只关闭当前层。
- 单个弹窗可以通过 `Popup::style` 覆盖全局样式。默认内容宽 44 格，`padding` 控制边框内的水平留白，`border` 指定边框色调，`dim` 指定背景混色百分比。颜色随主题变化。
- `Placement::Auto` 在不超过 `compact_at` 列时采用底部面板，默认 54 列。宽屏选择菜单靠近触发字段，其他弹窗居中。也可指定 `Anchor`、`Center`、`Bottom` 或 `Page`。锚点两侧余量不足时居中。容纳不下说明、按钮或最小触摸目标时转为可滚动整页。长文预览、帮助、命令面板、多行编辑保留独立阅读空间。
- 只有前景控件进入语义树和命中测试。背景仍是可见的绘制数据，敏感内容必须在进入视图前脱敏。遮罩不能用作访问控制。

## 把开屏绑定到加载进度

```rust
fn start(s: &mut Session) {
    let opening = Splash::new("本地书架")
        .status("正在整理目录")
        .art(Art { frames: &["▏", "▏▏", "▏▏▏"] })
        .interval(140)
        .enter("先看书架");
    // 两批本地数据的最小示例。生产代码应读取实际进度。
    let mut first = true;
    let task = Background::new("读取目录", move || {
        if std::mem::take(&mut first) {
            Update::Progress(50)
        } else {
            Update::Done("目录就绪".into())
        }
    });
    s.startup(opening, task).unwrap();
}
```

`startup` 返回 [任务令牌](NAVIGATION.md)。任务成功、失败或取消时，只关闭与该任务绑定的开屏。用户先进入后，任务仍然运行，旧任务的完成不能关闭新打开的确认框。已有活动任务或对话框时返回 `Reject::Busy`。回调在界面线程执行，每次只做一小步，网络和大文件工作放在外部执行，回调只读取进度或结果。

应用如果已有加载流程，可在首次确实需要等待时调用 `show_splash`，用 `Splash::progress(65)` 提供测得的百分比。结果到达时调用 `finish_splash()`。自定义运行循环要独立唤醒以接收完成事件。用户跳过后 `splash_visible()` 为假，后续进度不要再次打开。缓存命中时直接进入主页。可以根据应用可用性设置最长展示时间，框架不会强制等待动画播完。

帧在同一块区域对齐，默认每 120 毫秒换一帧，然后停在最后一幅。`repeat(true)` 可循环，`tone` 调整字符画和进度条色调。未知进度显示往返指示条。有数值时按实测比例绘制。窄屏可用 `compact_art(Art { frames: &["▏", "▏▏"] })` 指定小一号的素材。优先保留标题、说明和跳过操作，空间仍不足或禁用字符画时让出装饰区。减少动态效果显示末帧，停止往返和帧调度，保留文字、进度与跳过操作。

## 横幅的时长与位置

```rust
fn saved(s: &mut Session) {
    s.toast(Toast::success("草稿已保存")
        .at(Dock::TopRight)
        .group("draft")
        .duration(2800));
}
```

`info`、`success`、`warning` 和 `error` 带符号与色调。`Toast::new` 可传入自己的色调和单格标记。默认在右上角显示 3 秒，最多 52 格。通过 `width` 调整最大宽度。`Dock` 支持顶部或底部的左、中、右六个位置。窄屏优先利用整行。位置是偏好，框架会尝试让开可点区域。

同一时刻只显示一个横幅。新消息取代旧消息，同一 `group` 的连续可见事件会计数并重新计时。重绘、旋转和缩放不会延长时间。`duration` 的单位是毫秒，范围 250 到 86,400,000。需要保留的连接提示用 `persistent()`，完成后调用 `clear_toast()` 或发布新消息。新状态也会覆盖横幅。进入弹窗时先让出前景，已有横幅计时继续，在弹窗期间新发的横幅等回到正文才开始显示。

`session.status()` 保留页面状态。`session.notice()` 给逐行客户端提供最近一次完整通知。按序号去重，避免轮询时重复朗读。横幅是视觉副本，没有动作，不会抢焦点。不要把必要操作、唯一的失败原因或私密数据放进短时消息。

## 自定义宿主

1. 每个窗口持有一个 `Surface`。将可见正文首行传给 `set_scroll_row`，使用单调的 `FrameTime` 调用 `render_at`。已有宿主已接入。未提供滚动位置时使用焦点估算背景。
2. 正常绘制 `Scene` 和动画层。弹窗背景已经裁剪并合成到字符指令中。`Scene.overlay` 存在时给出边界与实际位置。只用当前 `nodes` 创建可操作控件。整页回退也要按 `scope` 处理模态键盘、返回和焦点。
3. 最后绘制 `scene.flash()`。矩形使用视口坐标，其中的绘制指令使用相对于该矩形的局部坐标。跳过命中测试，完整文案从 `scene.notice` 朗读。页面状态的优先级取自 `scene.status_error`，以免成功提醒降低已有校验错误的优先级。新序号替换旧的计时器。`remaining_ms == 0` 表示常驻，否则到期移除或重绘。它与动画的 `next_ms` 独立，在减少动态效果下仍会到期。
4. 输入携带当前版本。动画和单独发布的横幅不会使原有点击失效。缓存或传输时额外比较通知序号和任务进度。不要把动画补丁当成完整语义树。

自动检查见[核心用例](../crates/core/tests/overlays.rs)、[终端与逐行用例](../crates/cellweft/tests/layers.rs)和[浏览器用例](../scripts/web/overlays.cjs)。实际读屏的操作顺序见[无障碍验收](ACCESSIBILITY.md)。
