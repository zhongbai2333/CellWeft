# M0 验证记录

本次使用 Apple Silicon macOS、Rust 1.98.0、Ratatui 0.30.2、Crossterm 0.29、Ratzilla 0.3.1 和 wasm-bindgen 0.2.131。原生使用 Homebrew 的 Rust。WASM 使用项目临时目录中同版本的官方 Rust 编译器、宿主标准库、目标标准库和链接器，没有改动系统工具链。临时构建依赖可以删除。

## 已执行

| 检查 | 结果 |
|---|---|
| 原生工作区 | 格式检查、Clippy 拒绝警告、5 个单元测试通过 |
| 核心 | 验证重复 ID、空名称、越界初值、数值上下界、焦点回绕、开关独立性 |
| 字符绘制 | TestBackend 覆盖 1×1、24×6、40×10、80×24、140×45，检查极小尺寸和焦点滚动 |
| 原生交互 | 80×24 伪终端输入右、下、空格、q。值改为 3，焦点到标题并关闭开关，退出恢复备用屏幕与光标 |
| 线性模式 | 输入 +、n、t、q，得到同一结果。测试检查转录不含 ESC，q 之后的输入不会生效 |
| Web 构建 | WASM 工作区检查和发布优化构建通过，脚本生成可独立托管的静态页面 |
| 浏览器 | 本机无头 Chrome，Playwright Core 1.56.1。宽度 920 → 375 → 376 → 920，检查缩进和加粗状态、缩放后继续移动焦点、无页面异常 |

### 已修复的跨端差异

最初将键盘监听直接绑在 Ratzilla 内层网格，缩放后保留了数据显示，但继续按键失效。当前示例把事件绑在不被销毁的父容器，尺寸变化时强制重绘，并在最后一次缩放后再次按方向键。375 到 376 像素专门覆盖窗口宽度改变而字符列数可能不变的情况。

## 复现方式

安装依赖见 [README](../README.md)。本机标准的原生检查为 `./scripts/check.sh`，配齐 WASM 后使用 `./scripts/check.sh --web`。同一台机器存在多个 Rust 发行版时，WASM 的 rustc 和标准库要来自匹配的发行版。

```sh
printf '+\nn\nt\nq\n' | cargo run --locked -q -p cellweft-settings -- --linear
./scripts/build-web.sh
python3 -m http.server 8080 --bind 127.0.0.1 --directory target/site
```

在第二个终端执行以下命令。脚本只访问上述本地服务。其他平台可将 CHROME_BIN 指向本机 Chrome 可执行文件。

```sh
npm install --prefix "$PWD/target/browser-test" --no-audit --no-fund --ignore-scripts playwright-core@1.56.1
NODE_PATH="$PWD/target/browser-test/node_modules" \
CHROME_BIN="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
node scripts/test-web.cjs
```

## 尚未覆盖

- 终端读屏用户、NVDA、VoiceOver、Orca 和浏览器辅助技术。当前线性输出只验证了文字和动作一致性。
- 真实 Windows、Linux、SSH、手机软键盘、中文输入法组合文本、触屏、Safari 和 Firefox。
- 生产环境下的长列表性能、字体回退、屏幕缩放倍率、下载器接口和已有用户配置迁移。

本记录只证明示例可行，不代表上述场景已经接受测试。下游原有读屏入口应保留至替代流程通过实际验收。
