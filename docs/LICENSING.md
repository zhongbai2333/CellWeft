# 许可、上游依赖与分发

CellWeft 自有源码和示例采用 [Apache License 2.0](../LICENSE)，署名见 [NOTICE](../NOTICE)。上游依赖、字体、构建工具和平台 SDK 分别遵循各自条款。本仓库发布源码，Cargo 包暂不上传 crates.io。既有应用可以按自己的许可证维护自有代码。

## 我准备发布什么

| 场景 | 需要处理的内容 |
|---|---|
| 在个人电脑上构建和试用 | 读取对应工具链及依赖条款。运行脚手架时会把框架的 LICENSE 和 NOTICE 放入新工程的 `third-party/CellWeft/`。 |
| 分发框架、源码副本或修改版 | 随附完整许可文本，保留相关声明和署名，在改过的上游文件中显著标明修改。复制 Android 工程时一并保留 Gradle 文件中的原始声明及包装器目录内的 NOTICE。 |
| 发布终端程序、桌面应用或网站 | 按实际的目标和功能收集许可文本。除 Rust 依赖外还要查字体、脚本、图标、平台库和任何外部资源。静态网站也会向浏览器提供 Wasm 和 JavaScript。 |
| 发布 APK、AAB、iOS 应用或 SDK | 检查最终安装包里的原生库、资源、SDK 条款和工具生成的代码。将可读的声明随应用提供。此仓库中的演示工程没有代替宿主应用完成商店分发审查。 |

具体要求以 [Apache-2.0 第 4 条](https://www.apache.org/licenses/LICENSE-2.0#redistribution) 和各上游原文为准。源码衍生作品要保留相关版权、专利、商标和署名声明。可在随附的 NOTICE、文档或合适的应用内署名页面提供适用的 NOTICE 信息。Apache-2.0 不要求整套应用改用同一许可证，也不授予一般性的商标使用权。计划把 Apache-2.0 与 GPL-2.0-only 的代码合并分发时，应先查阅 [Apache 与 GPL 的兼容说明](https://www.apache.org/licenses/GPL-compatibility.html)。

## 这次检查了哪些上游

`python3 scripts/license_check.py` 按三个锁文件、全部功能和各目标平台读取 Cargo 元数据。当前[基础工作区](DEPENDENCIES.md)有 127 个外部包版本，[原生工作区](NATIVE-DEPENDENCIES.md)有 403 个，[独立样板](../integration/downloader/shelf-check/Cargo.toml)有 433 个。相同来源、名称和版本按 Cargo 包标识去重后共 449 个。这个集合包含可选依赖、工具和特定平台的代码。单个程序的依赖通常少得多。

目前的元数据没有显示必须选用 GPL 或 LGPL 的 Rust 上游。检查脚本会标出未识别的完整许可表达式。判读方式见 [SPDX 规范](https://spdx.github.io/spdx-spec/v2.3.1/SPDX-license-expressions/)。

| 例子 | 如何理解 |
|---|---|
| `r-efi` | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` 允许选用其中一项。可选择 MIT 或 Apache-2.0。 |
| `dpi` | `Apache-2.0 AND MIT` 要同时满足两项。打包时收集 LICENSE 和 LICENSE-LIBM-MIT。 |
| `unicode-ident` | `(MIT OR Apache-2.0) AND Unicode-3.0` 还要保留 [Unicode 条款](https://www.unicode.org/license.txt)。 |
| `epaint_default_fonts` | Rust 代码可用 MIT 或 Apache-2.0。字体还有独立的授权和名称限制，见下文。 |
| `objc2` 系列 | 具体版本有不同的许可选项。[上游专门提到 Apple SDK 派生绑定的再分发问题](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md#apple-sdks)。本仓库引用 Cargo 依赖，未附带 Apple SDK 或这批绑定的源码副本。要转发 SDK、生成的绑定或发布 Apple 平台二进制时，请按实际内容核对 [Apple 开发者协议](https://developer.apple.com/support/terms/)。 |

## 字体和工具

- egui 桌面宿主使用 [epaint_default_fonts 0.31.1 的字体文件](https://docs.rs/crate/epaint_default_fonts/0.31.1/source/fonts/)。在 macOS arm64 离线检索样板中按字体原始字节核对，桌面版内含 Hack Regular、Emoji Icon Font、Noto Emoji Regular 和 Ubuntu Light，终端版没有这四个文件。前两者的上游说明含 MIT、Bitstream Vera 等条款，后两者分别适用 [SIL OFL 1.1](https://openfontlicense.org/open-font-license-official-text/) 和 [Ubuntu Font Licence 1.0](https://canonical.com/legal/font-licence)。随包保留字体声明和许可。改名、修改字形或单独出售字体前要另行查阅限制。
- 字形校准使用宿主可访问的字体。系统中文字体不随本仓库分发。自行加入字体时请独立核实嵌入、修改与再分发权限。
- [Android 清单](ANDROID-DEPENDENCIES.md)列出 75 个外部组件及其 Maven POM，含父 POM。Gradle 8.13 的 [wrapper JAR 官方校验值](https://services.gradle.org/distributions/gradle-8.13-wrapper.jar.sha256)由检查脚本核对。包装器含 META-INF/LICENSE，目录内保留 [Gradle 声明](../native/android/gradle/wrapper/NOTICE)。构建工具自身的完整依赖清单与应用运行时分开管理。
- [浏览器测试工具](../scripts/package-lock.json)中的 Playwright、Playwright Core 和 axe-core 只在测试中使用。axe-core 的 MPL-2.0 条款不会自动改写被测应用的许可。如果在产品中嵌入该工具，应按 [MPL 说明](https://www.mozilla.org/en-US/MPL/2.0/FAQ/) 处理相关源文件。
- 独立书目样板只使用虚构数据。CellWeft 不依赖真实下载器、其私有服务或其业务实现。嵌入框架的应用另审自己的依赖和内容。

## 生成和复核清单

在仓库根目录运行。第一次解析各平台依赖需要访问 Cargo 源。每个输出路径需指向尚不存在的目录。

```sh
python3 scripts/license_check.py
python3 scripts/dependencies.py --check
python3 scripts/dependencies.py --native --check
python3 scripts/notices.py target/terminal-licenses --package cellweft-studio
python3 scripts/notices.py target/site-licenses --target wasm32-unknown-unknown
python3 scripts/notices.py target/desktop-licenses --project native --package cellweft-egui
```

[收集脚本](../scripts/notices.py)按目标和构建参数交叉核对 `cargo metadata` 与 `cargo tree --edges normal`，从本地已解析的上游包中读取许可文件。可重复传入 `--target` 合并多个架构，使用 `--features` 和 `--no-default-features` 匹配实际构建。脚本按相同文本合并署名，保留上游提供的多项选择。可选 Apache-2.0 且缺少独立文本时，随附的 LICENSE 提供该许可全文。缺少其他必需文本会提示人工检查并以非零状态退出。

`scripts/package-demo.py` 把声明放入 `licenses/`。`scripts/package-desktop.py` 在签名前放入 macOS 应用的 `Contents/Resources/Licenses/`，其他桌面目标会在可执行文件旁生成 `<名称>-licenses/`。分发时保留整个目录。自行部署网站时，将准备好的清单放入站点并提供可访问的入口。

运行时清单是审查起点。构建脚本生成的代码、额外复制的库、项目内路径依赖、非 Cargo 组件和最终文件内容需要单独核对。更新依赖后请复查变化并重新生成，尤其注意上游文件中未反映在 SPDX 表达式里的附加说明。

### 补充文本的来源

部分 crate 只在上游工作区保留许可文本。`scripts/licenses/` 保存打包需要的副本，不会在打包过程中请求上游默认分支。

| 本地文件 | 来源 |
|---|---|
| [objc2-MIT.txt](../scripts/licenses/objc2-MIT.txt) | [Steven Sheldon 的 MIT 声明](https://github.com/madsmtm/objc2/blob/e282618be4c3a3b9542957e0c8540e9588472ce8/LICENSE.txt)，结合各版本的 Cargo 作者和上述 Apple SDK 说明核对 |
| [malloc_buf-MIT.txt](../scripts/licenses/malloc_buf-MIT.txt) | [malloc_buf](https://github.com/SSheldon/malloc_buf/blob/master/LICENSE) |
| [zbus-MIT.txt](../scripts/licenses/zbus-MIT.txt) | [zbus 工作区](https://github.com/dbus2/zbus/blob/25876f399b068749c337374505c35e92dc9e5872/LICENSE-MIT) |
| [clipboard-win-BSL.txt](../scripts/licenses/clipboard-win-BSL.txt) | [clipboard-win](https://github.com/DoumanAsh/clipboard-win/blob/f5c82a7986ab40b61fc11969cdc10a243e73c175/LICENSE) |
| [CC0-1.0.txt](../scripts/licenses/CC0-1.0.txt) | [SPDX 的 CC0-1.0 文本](https://github.com/spdx/license-list-data/blob/v3.26.0/text/CC0-1.0.txt)，用于 `hexf-parse` |
