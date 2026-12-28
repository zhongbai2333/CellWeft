# 参与 CellWeft

欢迎用中文或英文提交问题和改动。请先说明最小复现步骤、期望行为和实际结果。截图与日志请去掉路径中的私人信息、访问令牌、书目和用户数据。

## 从哪里开始

- Rust 会话、布局与语义见 [crates/core](crates/core/src)。新增交互时先定义动作和读屏描述，保留键盘与线性入口。
- 终端适配见 [crates/ratatui](crates/ratatui/src)，命令行与 Web 入口见 [crates/cellweft](crates/cellweft/src)。网页绘制与可访问的 DOM 控件见 [web](web)。
- 原生宿主在独立的 [native](native) 工作区。只在对应目标编译 egui、Kotlin 或 SwiftUI。修改语义角色、输入、坐标或桥接协议时同步检查所有受影响的宿主。
- 多页流程可以在[离线样板](integration/downloader/README.md)复现。无需真实账号、下载器或网络服务。

## 提交前检查

先运行和改动直接相关的测试。基础检查使用稳定版 Rust、rustfmt、Clippy、Python 3 和 POSIX shell。资源紧张时可设置 `CARGO_BUILD_JOBS=1` 和 `RUST_TEST_THREADS=1`。

```sh
./scripts/check.sh
python3 scripts/check-docs.py
python3 scripts/license_check.py
python3 scripts/test-licenses.py
./scripts/check-native.sh
cargo test --locked --all-features --manifest-path integration/downloader/shelf-check/Cargo.toml
```

| 改动 | 建议补充的验证 |
|---|---|
| Web 绘制、触摸、输入法或语义 | 按[Web 构建步骤](README.md#从源码构建-web)准备 Wasm，执行 `npm ci --prefix scripts`，安装所需的 Playwright 浏览器，再执行 `./scripts/check.sh --browser chromium webkit` |
| Android 或 iOS | 按[平台文档](docs/PLATFORMS.md)配置 SDK，运行 `./scripts/check-native.sh android` 或 `./scripts/check-native.sh ios`。模拟器、真机和实际读屏结果分开记录 |
| 布局、控件或动画 | 覆盖窄屏、宽屏、触摸、键盘、中文混排、大字号和减少动态效果。确认控件禁用、校验失败、恢复焦点和取消都可用 |
| 依赖和资源 | 复核[许可与分发](docs/LICENSING.md)，更新对应锁文件和清单。使用 `python3 scripts/dependencies.py` 和 `python3 scripts/dependencies.py --native` 重新生成 Rust 表格 |

提交中写明涉及的宿主、复现命令、已运行的测试和无法验证的部分。请保留上游声明，避免提交开发者签名、密钥、SDK、设备标识和本机产物。

## Contributing in English

Include the affected host, terminal or device, input method, window size, steps to reproduce and the checks you ran. Please distinguish automated, simulated and physical-device coverage. The commands above run the core tests, local documentation checks, license inventory, native Rust tests and the offline integration sample. Contributions are covered by the project's [Apache-2.0 license](LICENSE) under its contribution terms.
