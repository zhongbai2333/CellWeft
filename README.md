# CellWeft

用一份 Rust 定义驱动终端 TUI、浏览器和线性文本界面。应用只写字段、校验、按钮和预览。键盘、鼠标、触摸和逐行命令共享相同的状态与动作。

**本地试用版** · Rust 1.90+ · 两个离线示例 · 无需业务服务器

[接入教程](docs/GUIDE.md) · [架构说明](docs/ARCHITECTURE.md) · [桌面、手机与体积评估](docs/PLATFORMS.md) · [验证结果](docs/VERIFICATION.md) · [无障碍验收](docs/ACCESSIBILITY.md) · [路线图](docs/ROADMAP.md)

![阅读样式，浏览器语义表单](docs/images/desktop-form.png)

[同一份设置的字符视图](docs/images/desktop-tui.png) · [手机表单](docs/images/mobile-form.png) · [手机字符视图与触控栏](docs/images/mobile-tui.png)

## 先试一分钟

在仓库根目录运行。`--memory` 只保存到当前会话，退出后不保留。

```sh
cargo run --locked -p cellweft-settings -- --memory
```

按右键把首行缩进调到 3，再按 `v` 看纯文本预览。按 Esc 返回，输入 `/方案名称` 并回车定位，再按回车编辑。按 Ctrl+S 保存，按 `q` 退出。终端至少需要 24 列、6 行，建议 80 × 24 或更大。

| 目的 | 命令 |
|---|---|
| 大触控栏、点按与滑动 | `cargo run --locked -p cellweft-settings -- --memory --touch` |
| 线性模式与读屏操作 | `cargo run --locked -p cellweft-settings -- --memory --accessible` |
| 体验校验、取消、失败和重试 | `cargo run --locked -p cellweft-profile -- --memory` |
| 查看当前语义快照 | `cargo run --locked -p cellweft-settings -- --memory --snapshot` |
| 已构建网页，直接预览 | `python3 scripts/preview.py` |
| 直接打开浏览器字符视图 | `python3 scripts/preview.py --grid` |

个人资料示例中，填写显示名称与用户名 `guest`，执行“检查用户名”。待检查失败后换成 `meadow_2` 重试。它只使用内置保留名称表。阅读样式示例可调整缩进、字体、标题和目录，预览为纯文本示意。两者均无业务网络请求。

## 三种入口

**终端。** ↑ ↓ 或 Tab 和 Shift+Tab 导航，← → 调整，空格或回车操作。`/` 查找字段与命令，`?` 帮助，F2 切换主题，`x` 取消任务。Ctrl+Z 和 Ctrl+Y 撤销与重做，Ctrl+R 放弃修改，F6 携带当前值转入线性模式。编辑中的 Esc 只取消本次输入。`--no-motion` 关闭动画。支持鼠标报告的终端可用 `--touch`，检测到 Termux 环境时自动开启，可用 `--no-touch` 关闭。

**线性文本。** `--linear` 与 `--accessible` 等效。标准输入或输出重定向时自动使用逐行模式。输入 `?` 查看帮助，空行重读，`list` 列出项目，`go indent` 定位，`set 3` 修改，`view` 预览，`back` 返回，`save` 保存，`q` 退出。输出只追加文字，没有光标重绘。

**浏览器。** 默认是带标签、帮助、错误和状态通知的 HTML 控件。点“字符视图”切到终端同款绘制，Esc 返回表单。两个视图保留同一份草稿和焦点。手机提供加减键、数字键盘和字符模式操作栏。滑动只移动焦点，保留页面滚动和双指缩放。可直接访问 [阅读样式](http://127.0.0.1:8080/)、[字符视图](http://127.0.0.1:8080/?view=grid) 或 [个人资料](http://127.0.0.1:8080/profile/)，需先启动本机预览。

## 从源码构建 Web

首次需要匹配版本的 Rust 标准库和 wasm-bindgen CLI。以下示例使用 rustup 与 POSIX shell。

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
./scripts/build-web.sh
python3 scripts/preview.py
```

`target/site` 可以直接部署为静态目录。预览脚本只监听本机回环地址，Ctrl+C 停止。另有 `--no-open`、`--profile` 和 `--port 0`。运行网页本身不需要 Node.js。自有项目如何打包见[接入教程](docs/GUIDE.md)。

## 组装本机试用目录

macOS 和 Linux 在完成 Web 构建后，还可把两个终端程序、静态网页和六个启动脚本放在一起。组装后试用无需再安装 Rust、Wasm 工具链或 Node.js。Web 入口仍需 Python 3 和浏览器。

```sh
cargo build --locked --release --workspace
python3 scripts/package-demo.py
```

生成目录在 `dist/` 下，macOS 可双击 `.command` 文件。网页两个入口选其一即可，打开后从右上角切换视图。终端示例默认走内存模式。再次组装可给脚本传一个新目录。此目录仅供本机试用。

## 保存与测试

省略 `--memory` 后，默认在 `XDG_CONFIG_HOME`、`APPDATA` 或 `~/.config` 下保存 `cellweft/<应用ID>.json`，也可用 `--state PATH` 指定。浏览器使用当前来源的 localStorage。两边互不自动同步。存储是本地明文，示例请用测试数据。加载失败或检测到外部修改时保留原内容。

```sh
./scripts/check.sh
./scripts/check.sh --web
./scripts/check.sh --browser chromium webkit
```

[复现说明](docs/VERIFICATION.md)包含环境准备、跨目标检查、浏览器依赖与体积测量。读屏需要人工验收。桌面 GUI 和原生手机端仍在可行性评估阶段。项目独立于下载器，未接入任何下游应用。

工作名 CellWeft。各包使用 `publish = false`，API 未冻结。对外发布与项目许可证尚未确定。[第三方依赖清单](docs/DEPENDENCIES.md)
