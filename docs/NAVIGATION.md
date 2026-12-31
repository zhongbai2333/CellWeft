# 页面导航、状态恢复与后台任务

用户想找一本书时，首页只需要接收书名或书号。命中多本时再让用户选书，命中一本时直接核对详情。修改章节和格式通常比下载全书少用，可以收在详情页里。启动工作后，用户可以返回检索，进度留在页脚。这是[独立样板](../integration/downloader/README.md)的选择。持续监看的仪表盘仍然可以用单页、多栏和常驻控件。

## 从一份能运行的代码开始

在仓库根目录运行下列命令，目录名可以更换。`flow` 模板启用 `motion`，它已包含 `components`。如果只需要导航，去掉 `.transitions(...)` 并将功能改为 `components` 即可。

```sh
python3 scripts/new-app.py target/my-journal --id journal --template flow
cd target/my-journal
./cw terminal --memory
```

打开“查看昨夜记录”，按需展开“导出选项”，启动模拟导出后返回日志。任务栏显示进度，结束后才出现“导出记录”。同一工程也能执行 `./cw desktop`、`./cw web`、`./cw android` 和 `./cw ios`。环境配置见[各平台构建](PLATFORMS.md)。模板会将[页面源码](../examples/catalog/src/flow.rs)复制到项目中，后续可以独立编辑。

下面的完整示例可以放在生成工程的 `examples/lookup.rs`，执行 `cargo run --example lookup -- --memory`。确认输入会打开核对页。只有在核对页按下生成按钮才会启动任务。

```rust
use cellweft_core::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = Page::new("home", "查询", stack(blocks![
        prompt("query", "输入书名", "", 64).transient(),
        primary("find", "查找"),
        show_if(|s| s.has_task_center() && s.progress().is_none(),
            command("history", "最近记录", Intent::Tasks)),
    ])).return_focus("query");

    let detail = Page::new("review", "核对", stack(blocks![
        live_primary("run", |s| format!("生成《{}》", s.form().text("query").unwrap())),
        disclosure("advanced", "生成选项",
            Field::switch("cover", "附带封面", true)),
        command("home-link", "继续查找", Intent::Home),
    ])).focus("run").layout(centered(60));

    let app = Session::pages("lookup", [home, detail])?
        .directional_buttons()
        .transitions(Transitions::default())
        .chrome(Chrome::minimal())
        .submit_with("query", "find")?
        .task_limits(4, 8)
        .try_on_form_button(|id, form| {
            let book = form.text("query").unwrap().trim().to_owned();
            if book.is_empty() {
                return Ok(Response::invalid("query", "请先输入书名"));
            }
            if id == "find" {
                return Ok(Response::push("review"));
            }
            let cover = form.flag("cover") == Some(true);
            let mut percent = 0;
            let title = format!("《{book}》{}", if cover { "含封面" } else { "" });
            Ok(Response::Background(Background::new(title, move || {
                percent += 2;
                if percent == 100 {
                    Update::Done("已完成模拟生成".into())
                } else {
                    Update::Progress(percent)
                }
            }).key(book)))
        });
    cellweft::run(app)
}
```

## 页面和返回

`Session::pages` 把第一个 `Page` 作为首页。页面 ID 唯一，所有页面的字段 ID 也要全局唯一。初始化会检查静态链接、目标焦点和重复标识。`Session::page` 与 `Session::new` 仍适合没有导航栈的界面。

| 用户意图 | 写法 | 如何返回 |
|---|---|---|
| 打开子页 | `link("open", "详情", "detail")` 或 `Intent::push("detail")` | 回到来源页和原控件 |
| 先检查数据再进入 | 按钮回调返回 `Response::push("detail")` 或 `Err(说明)` | 检查失败留在原处 |
| 略过中间步骤 | `Intent::replace("detail")` 或 `Response::replace("detail")` | 原栈顶不留在路径中 |
| 回到起点 | `Intent::Home` | 保留草稿，清掉前进分支 |
| 后退或前进 | `Intent::Back` 或 `Intent::Forward` | 前进只恢复曾经到达的页面，不再执行提交动作 |

每个已注册页面只保留一份状态。再次进入路径中的上级页面会退回该位置。使用 `session.page_id()`、`session.path()`、`session.can_go_back()`、`session.can_go_forward()` 查询当前位置。新的跳转、编辑业务字段或恢复书签会清除前进记录。

后退先取消当前输入或退出最上层对话框。在页面内，若焦点位于已展开的分组标题或内容上，会先收起最内层分组。再后退才离开页面。焦点移到无关控件后，返回不会逐个关闭远处的折叠组。首页后退不会触发提交或退出。终端另有 `q`，有脏数据或任务时需要确认。Android 在没有可返回内容时请求退出，有未保存修改或未完成任务时先确认。桌面关闭窗口也会检查。网页尝试在有草稿、正在编辑或任务进行中时提示离开，是否显示由浏览器决定。

`Page::focus` 指定首次进入时的首选控件。默认返回时恢复离开前的字段，`Page::return_focus` 可以固定返回目标，例如回到检索框。若原目标已不可见，退到可用控件。每个宿主根据自己的视口滚动到目标，窗口变宽、字号改变后不要求像素位置完全相同。

页面之间可以共享 [外边距、内边距和留白规则](LAYOUT.md#页面间距和对齐)。根据内容空间选择分栏，尽量不要在高度刚好跨过软键盘的临界值时突然更改整页的行距。

## 页面和菜单过渡

已有页面默认直接切换。启用 `motion` 后，在会话构造链上加 `.transitions(Transitions::default())` 即可。需要弹窗时还要启用 `overlays`，按[覆盖层指南](OVERLAYS.md)选择摆放和尺寸。两个功能都不增加第三方运行时依赖。

| 场景 | 默认表现 |
| --- | --- |
| 进入、替换或返回到另一个页面 | 前 136 毫秒让旧页向主题背景色淡出，在对比度最低处换字，再用 136 毫秒显示新页。字符坐标始终固定。 |
| 打开菜单 | 内容和按钮立即就位，背景在 140 毫秒内变暗。窄屏贴底，宽屏仍用锚点或居中位置。 |
| 关闭菜单 | 立即还原焦点，背景在 85 毫秒内恢复。 |
| 输入、局部展开、搜索筛选、任务进度、同页重建 | 保持当前页面，不触发整页过渡。编辑器、开屏和整页回退的对话框直接显示。 |

旧页加速淡出，新页减速淡入。菜单打开时先快后慢，关闭时先慢后快。反向切页或快速开关同一位置的菜单时，背景亮度沿原曲线连续变化。

用 `Transitions::default().page(220).popup(120, 80)` 自定义毫秒数。某一项设为 `0` 就会跳过该过渡。例如 [layers](../examples/catalog/src/layers.rs) 只展示菜单过渡。动画期间仍可立即返回。旧页还可见时不能点穿到新按钮。屏幕阅读器只收到当前内容和焦点，逐行模式、静态快照和减少动态效果模式直接呈现结果。终端可加 `--no-motion` 对照运行，SSH 和 `NO_COLOR` 环境也会关闭过渡。

### 首页字标入场

启用 `motion` 后，终端和 Web 可以选择 `session.entrance(408)`。参数是总毫秒数，默认为 `0`。前四分之一时间，字标在视口中央从主题背景色淡入。完全显现后才开始移动，在移动阶段的前三分之一加速，随后减速停稳。最后三分之一时间，其他内容先快后慢地淡入。总时长 408 毫秒时，三段分别持续 102、170 和 136 毫秒。切页和弹窗的时长由 `transitions` 单独控制。

终端里，仅由空格和 `█▀▄` 组成的字标可按半行移动。其他字符按整行移动，避免截断字形。浏览器直接平移字标画布。两端都在原位置绘制最终页面。

默认以页头中的品牌文字为落点。自绘首页可以在静态 `Widget::draw` 中调用 `p.wordmark(0, "A B C")`，按字符宽度居中绘制一行或多行字标，参数 `0` 是组件内的起始行。请为它预留完整空间，放在首屏上半部。没有可见字标时，短品牌名会在其他内容出现前淡出。

每个 `Surface` 只在首次呈现主页面时尝试一次。返回、重绘和后台刷新都不会重播。首页始终持有真实焦点和点击区域，按键或触摸可立即操作。减少动态效果、关闭装饰、已有错误或正在显示任务进度时会跳过入场。逐行模式、`Surface::render` 静态快照和 `window_at` 宿主直接显示页面。需要等待资源或让用户重试时，使用[开屏与覆盖层](OVERLAYS.md)。

可以用 `--render 80x24 --at-ms 51` 检查半亮的字标，换成 `187`、`340`、`408` 依次检查上移、控件淡入和最终布局。省略时间的 `--render` 显示第一帧，此时只有背景色。附加 `--no-motion` 可以直接检查静止画面。

自建 Web 宿主沿用下方的 `capture` 调用顺序。首帧的 `Scene::entrance()` 描述字标位置和时长，浏览器在本地绘制，服务端无需为此轮询。终端用 `Grid::draw_at` 和 `Grid::next_ms` 驱动。两者均不复制输入控件或无障碍节点。

可用 `transitions(terminal, reflow)` 注册视口变化回调。尺寸、缩放或像素密度真的改变时，先结束动画再调用 `reflow`。浏览器在首次绘制后可能补发相同尺寸的通知，无需再单独监听这两个视口的 `resize`。若另用 `ResizeObserver` 监测字号，请先比较 `metrics(app)` 与上次布局的值，避免首次通知打断入场。

### 重建动态页面

列表结构改变时，如果需要用新 `Session` 替换旧会话，在新会话加载配置和恢复书签之后调用 `next.continue_transitions_from(&previous)`。这只在应用标识一致时延续视觉关联，旧事件仍会失效。切换用户、重新登录、换标签或加载其他文档时应创建独立会话。

### 自建宿主的绘制顺序

每个窗口或标签使用独立的 `Surface`，用单调时钟调用 `render_at`。只在版本改变且 `cue.from_version` 匹配上一帧时播放一次 `Scene::transition()`。在 `cue.sample(now_ms)` 返回 `None` 时停止。窗口尺寸改变、系统关闭动画或文档被替换时丢弃旧画面。浏览器的 `transitions(terminal)` 在替换画布前调用 `capture(before, scene, dimensions)`，绘制新页并恢复滚动后执行其返回的函数。它不需要额外的网络请求。

本地窗口可以改用 `Surface::window_at`，从 `Scene::window_fade()` 取得裁剪后的可见字符。按 `next_ms` 调用 `animate`，只需更新 `Damage.fade`，字段消失时移除绘制层。原生桥把临时字符放在本地回复的 `fade` 字段里。普通 `Scene` 序列化只携带过渡参数，不携带上一页的字符。验证见[终端](../crates/cellweft/tests/fades.rs)、[Web](../scripts/web/navigation.cjs)、[桌面](../native/desktop/src/tests.rs)和[移动端](../native/mobile/tests/roundtrip.rs)用例。

## 用按钮提示操作结果

上面的 `directional_buttons()` 需要 `components`。启用后，主操作保留实色底和居中文字，页头返回键显示 `← 返回`，`link` 和绑定到页面的 `command` 在右端显示 `→`。折叠组用左侧的 `▸` 和 `▾` 表示状态。普通操作继续使用原来的边框。省略这一行即可沿用默认外观。

应用在回调里决定去哪里时，可以对单个按钮调用 `.button_cue(...)`。标记提示按下后的结果，应用仍然要绑定相应动作。

| 用途 | 写法 |
| --- | --- |
| 进入下一页 | `button("files", "文件与记录").button_cue(ButtonCue::Navigate)` |
| 显示当前值，打开选项菜单 | `button("theme", "外观 · 夜间").button_cue(ButtonCue::MenuValue)` |
| 给常用入口配一个字符 | `bind_command(button("prefs", "设置").button_cue(ButtonCue::Icon('⚙')), Intent::push("settings"))` |
| 让主操作保留边框 | `primary("apply", "应用").button_cue(ButtonCue::Framed)` |

`NavigateValue` 和 `MenuValue` 只拆分第一个 ` · `，两侧各有一个空格。右侧的值使用次要文字色，空间不足时移到名称下方。标题本身可能含有间隔号时，使用 `Navigate` 或 `Menu` 就能保留完整标题。`Back`、`Plain` 分别用于返回和无框文字。禁用时保留原来的不可用标记。

只改文字可以用 `live_label`，要同步改变图标则用 `live_action`，让回调一次返回 `(String, ButtonCue)`。两者都保留原来的字段 ID 和焦点。图标、箭头和折叠标记由网格绘制，读屏和逐行模式仍能取得完整名称与当前值。点击图标或按钮留白都激活同一控件。

用 `Menu` 或 `MenuValue` 标记打开选择对话框的按钮。网格会给它设置 `Region::opens_dialog`，浏览器会向读屏软件提供 `aria-haspopup="dialog"`。原地展开的内容用 `disclosure`，它会自动维护 `aria-expanded`。启用 `components` 并手写 `Region` 结构体字面量时，普通区域填写 `opens_dialog: false`。

图标按字符格宽度和名称一起对齐。放不下时优先保留文字。使用 `Symbols::ascii()` 时，方向键改用 `<`、`>` 和 `v`，非 ASCII 装饰图标省略。可在[按钮测试](../crates/core/tests/button_cues.rs)中查看跨宽度、触摸和对比色检查。

## 用方向键在相邻控件之间移动

将 `.spatial_navigation()` 接在 `Session::page(...)?` 或 `Session::pages(...)?` 后面即可。这个选项与按钮样式相互独立，默认保留原有的顺序导航。使用 `Surface` 的宿主和终端 `Grid` 根据自己最后绘制的字符格定位，同一页面可以在两个窗口中排成不同的列数。

```rust
use cellweft_core::{Field, Session, layout::grid};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let page = Session::page("books", "书目", grid(2, 16, [
        Field::button("shelf", "书架"), Field::button("settings", "设置"),
        Field::button("files", "文件"), Field::button("more", "更多"),
    ]))?.spatial_navigation();
    cellweft::run(page)
}
```

- 宽屏从“书架”按 → 到“设置”，再按 ↓ 到“更多”。窗口收成一列后，按 ↓ 从“书架”到“设置”。到达边缘后焦点停在原处。隐藏和禁用的目标不参与定位。
- 上下移动经过一个占满整行的按钮时，会记住进入前所在的列。Tab 和 Shift+Tab 仍按表单顺序遍历，逐行读屏命令也保留原来的顺序。
- 输入时左右键移动光标。数值、滑轨、开关和选项保留左右调值。同一字段的多个热区只算一个控件。
- 并排的折叠标题用左右键切换，回车或空格展开。单独一行的折叠标题还可以右键展开、左键收起。弹窗打开时方向键留在弹窗内。

自建终端宿主要把按键交给 `Grid::key`，单独的 `Input::key` 没有布局信息。基于 `Surface` 的宿主传递当前版本的 `key:left`、`key:right`、`key:up`、`key:down`。加减键使用 `key:increase`、`key:decrease`。完整示例见[方向键测试](../crates/core/tests/spatial.rs)。

## 按需出现的内容

- `disclosure` 自动提供展开状态、可点击标题和键盘入口。收起时保留子字段值，标题本身不参与保存和撤销。常用设置应直接露出。
- `show_if` 根据已确认的表单、当前页或任务状态显示内容。`live_label`、`live_button`、`live_primary` 保留字段 ID，动态更新可读名称。条件和标签函数只读取状态。非活动页不会执行这些回调，收起组内的隐藏字段也不会刷新标签。外部缓存变化后调用 `refresh_view()`，无需重建会话。
- 未显示的字段不进入当前页的移动顺序、命令面板、热区或读屏树。隐藏不会删除持久值，也不替代业务校验或权限控制。
- 保存报错与撤销会尝试打开目标页和折叠组。`when` 依赖的字段若标了 `.transient()`，框架可以调整它来显示目标，例如切换临时页签。若条件取决于用户的查询或筛选，且必须保留原值，用 `show_if` 表达。框架不会改写持久字段或绕过 `show_if`。
- 回调返回 `Response::invalid("from", "起始章不能大于结束章")` 会打开目标页和折叠组、聚焦并标记该字段。若业务条件仍隐藏目标，只显示说明。下一次修改数据会清除本次提交错误，避免用户修正结束章后仍看到过时的起始章错误。
- `prompt` 适合一行主输入。`submit_with` 只在明确确认该输入时调用同页按钮。普通 `Action::Set`、改焦点和恢复草稿不会触发提交。窄屏会折行显示完整提示，填写长链接后仍保留相同的控件高度。空间允许时编辑器原位展开，其他场合使用独立编辑层。
- `Chrome::default()` 保留完整工具栏。`Chrome::minimal()` 保留页头、返回、错误和任务栏，关闭普通状态、工具栏、元数据与提示。`Chrome::bare()` 允许完全接管。用 `Page::chrome` 覆盖单页，`Page::layout` 覆盖布局。关掉页头时可用 `section(...).as_title()` 提供一级标题。自绘页面需要为返回、错误和任务操作提供同等可见且可读的入口。

精简界面在出错字段旁显示提示。窗口宿主把这行提示作为可读的错误区域，页面底部不会重复同一句话。若错误没有对应的可见字段，仍显示独立提示。终端有裁切范围，会保留固定提示行。

## 保存与恢复

| 状态 | 生命周期 |
|---|---|
| 已确认的表单和各页焦点、展开状态 | 同一会话内跨页保留 |
| 未确认的输入法缓冲、滚动位置 | 由宿主管理。取消输入不修改表单，跨进程不保证恢复 |
| `Document` | 现有保存协议。仅含持久字段、偏好、应用标识和版本 |
| `Bookmark` | 可选的路径、各页焦点 ID 和已展开的分组 ID。由应用选择保存位置与时机 |
| 任务、记录、临时查询、选择、前进分支 | 不写进上述两份数据。重新载入文档会清理会话临时状态 |

调用 `session.bookmark()` 取得可序列化的书签。重新打开时，先恢复文档与必要的业务上下文，再调用 `session.restore_bookmark(&state)`，或者把 `Intent::resume(state)` 交给 `Host::send`。在弹窗中恢复会被拒绝。应用、版本、路径、字段归属或折叠 ID 错误时不会部分修改页面。可以丢弃失效书签，回到首页。

书签只记录标识。避免用姓名、令牌、查询文本作标识。若详情依赖临时查询或缓存，恢复前由应用验证资源仍然存在，否则回到可重新检索的页面。样板使用四本固定书来验证不同草稿互不影响。真实书库宜复用详情页，按书号在业务层保存草稿，避免为每本书注册一个常驻页面。

## 后台工作

`Response::task` 适合和当前可保存草稿绑定的计算。编辑持久字段会使原结果失效。`Response::background` 或 `Response::Background(Background::new(...))` 创建独立计划。点击时复制输入，后续跳页、编辑或撤销不改变该计划。

1. `task_limits(未完成上限, 最近记录数)` 默认分别为 8 和 8。上限包括执行中任务，范围为 1 到 256，记录可设为 0 到 256。`Background::key` 拒绝相同键重复排队。容量已满、键重复或与草稿任务冲突时返回 `Reject::Busy`。
2. 每次只推进队首，等待项的闭包不会提前执行。每步只做短计算或非阻塞轮询，返回单调的 `Update::Progress`、`Done` 或 `Failed`。耗时工作交给应用工作线程或已有异步运行时。可以在第一次推进时启动工作，取消时通过 `on_cancel` 通知工作线程。
3. `session.tasks()` 先给出运行项，再给出等待项。`queued()` 仅统计等待项，`pending(key)` 查询未完成项。`task_records()` 最新在前。`Intent::Tasks`、`Intent::InspectTask { ticket }`、`Intent::TaskHistory` 和 `Intent::Cancel { ticket }` 可以接入自定义命令。选中任务先看详情，默认操作保留任务。取消一项不影响其他项。确认退出或放弃时，界面会说明正在运行和等待的任务数。若队列在确认期间变化，焦点回到安全选项。
4. 自建宿主可用 `session.enqueue(plan)` 或 `host.enqueue(plan)` 获得 `TaskToken`。等待项可以取消，只有运行项可以上报。跨会话用令牌，更新缓存前验证 `token.is_current(session)`，再调用 `token.report` 或 `host.report`。接受的计划在取消、重载或会话销毁时至多调用一次取消回调。正常完成和明确失败不调用取消回调。
5. 后台进度不会覆盖正在纠正的表单错误。失败原因保留在有界记录里。独立计划不会拿当前输入自动重试旧工作，业务需要重试时应保留原计划，重新确认后再提交。敏感任务可关闭记录，并避免将秘密写进任务名、错误消息和日志。

这里的“后台”指会话仍运行时可以离开当前页面。系统挂起应用、浏览器冻结标签、进程终止后的续传或系统通知，需要业务端持久任务服务。框架不会替应用申请系统权限或自动重启外部工作。

## 宿主约定

终端用 `Esc`、`]`、`j`、`x` 返回、前进、管理任务、取消运行项。浏览器、桌面及报告重复键类型的终端会拦截持续按下的取消键。传统终端可能将按住按键报告为多次独立按下，管理队列时可按 `j` 查看并明确选择某一项。线性模式支持 `back`、`forward`、`tasks`、`history`、`cancel 编号`。桌面支持键盘与鼠标。手机使用可见的返回控件、原生系统返回或无障碍退出手势。见[人工验收](ACCESSIBILITY.md)。

独立 Web 页可在 `<body data-navigation="history">` 上启用前进与后退，打包时也可以设置 `CELLWEFT_WEB_NAVIGATION=history`。浏览器记录只存当前文档标识和深度。只有已进入子页时才接管本页历史，在首页仍可离开网站。刷新不会恢复业务数据。内嵌页面和已有路由的宿主可以保持默认，使用自己的返回入口。

自建渲染器读取 `Scene.page`、`page_depth`、`can_back`、`can_forward`、`queued`、`can_manage_tasks` 和节点的 `expanded`。切换页面要取消旧的指针手势、清理已失效的编辑器，再将焦点送到当前场景指定的目标。任务进度单独播报，不要每帧抢焦点。迁移旧宿主时，也要更新对 `Intent`、`Response`、`DialogKind`、`Toolbar` 的穷举匹配。
