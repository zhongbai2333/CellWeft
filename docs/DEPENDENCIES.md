# 第三方依赖清单

本页由 `python3 scripts/dependencies.py` 读取工作区锁文件生成。使用 `--check` 检查漂移。
保留依赖作者填写的许可表达式。清单涵盖可选功能、各目标平台和开发工具，具体产物按构建目标裁剪。
CellWeft 自身的许可证待项目所有者决定。公开分发前还需要核对所选许可和随包声明。

## Rust 依赖（149 项）

| 包 | 版本 | 声明的许可 |
|---|---|---|
| [adler2](https://crates.io/crates/adler2/2.0.1) | 2.0.1 | `0BSD OR MIT OR Apache-2.0` |
| [allocator-api2](https://crates.io/crates/allocator-api2/0.2.22) | 0.2.22 | `MIT OR Apache-2.0` |
| [approx](https://crates.io/crates/approx/0.5.1) | 0.5.1 | `Apache-2.0` |
| [arboard](https://crates.io/crates/arboard/3.7.0) | 3.7.0 | `MIT OR Apache-2.0` |
| [autocfg](https://crates.io/crates/autocfg/1.5.2) | 1.5.2 | `Apache-2.0 OR MIT` |
| [beamterm-core](https://crates.io/crates/beamterm-core/1.0.0) | 1.0.0 | `MIT` |
| [beamterm-data](https://crates.io/crates/beamterm-data/1.0.0) | 1.0.0 | `MIT` |
| [beamterm-renderer](https://crates.io/crates/beamterm-renderer/1.0.0) | 1.0.0 | `MIT` |
| [beamterm-unicode](https://crates.io/crates/beamterm-unicode/1.0.0) | 1.0.0 | `MIT` |
| [bitflags](https://crates.io/crates/bitflags/2.13.2) | 2.13.2 | `MIT OR Apache-2.0` |
| [bitvec](https://crates.io/crates/bitvec/1.1.1) | 1.1.1 | `MIT` |
| [bumpalo](https://crates.io/crates/bumpalo/3.20.4) | 3.20.4 | `MIT OR Apache-2.0` |
| [by_address](https://crates.io/crates/by_address/1.2.1) | 1.2.1 | `MIT OR Apache-2.0` |
| [castaway](https://crates.io/crates/castaway/0.2.4) | 0.2.4 | `MIT` |
| [cfg-if](https://crates.io/crates/cfg-if/1.0.5) | 1.0.5 | `MIT OR Apache-2.0` |
| [clipboard-win](https://crates.io/crates/clipboard-win/5.5.1) | 5.5.1 | `BSL-1.0` |
| [compact_str](https://crates.io/crates/compact_str/0.9.1) | 0.9.1 | `MIT` |
| [console_error_panic_hook](https://crates.io/crates/console_error_panic_hook/0.1.7) | 0.1.7 | `Apache-2.0/MIT` |
| [convert_case](https://crates.io/crates/convert_case/0.10.0) | 0.10.0 | `MIT` |
| [critical-section](https://crates.io/crates/critical-section/1.2.0) | 1.2.0 | `MIT OR Apache-2.0` |
| [crossterm](https://crates.io/crates/crossterm/0.29.0) | 0.29.0 | `MIT` |
| [crossterm_winapi](https://crates.io/crates/crossterm_winapi/0.9.1) | 0.9.1 | `MIT` |
| [darling](https://crates.io/crates/darling/0.24.1) | 0.24.1 | `MIT` |
| [darling_core](https://crates.io/crates/darling_core/0.24.1) | 0.24.1 | `MIT` |
| [darling_macro](https://crates.io/crates/darling_macro/0.24.1) | 0.24.1 | `MIT` |
| [deranged](https://crates.io/crates/deranged/0.5.9) | 0.5.9 | `MIT OR Apache-2.0` |
| [derive_more](https://crates.io/crates/derive_more/2.1.1) | 2.1.1 | `MIT` |
| [derive_more-impl](https://crates.io/crates/derive_more-impl/2.1.1) | 2.1.1 | `MIT` |
| [dispatch2](https://crates.io/crates/dispatch2/0.3.1) | 0.3.1 | `Zlib OR Apache-2.0 OR MIT` |
| [document-features](https://crates.io/crates/document-features/0.2.12) | 0.2.12 | `MIT OR Apache-2.0` |
| [either](https://crates.io/crates/either/1.19.0) | 1.19.0 | `MIT OR Apache-2.0` |
| [equivalent](https://crates.io/crates/equivalent/1.0.3) | 1.0.3 | `Apache-2.0 OR MIT` |
| [errno](https://crates.io/crates/errno/0.3.15) | 0.3.15 | `MIT OR Apache-2.0` |
| [error-code](https://crates.io/crates/error-code/3.4.0) | 3.4.0 | `BSL-1.0` |
| [fastrand](https://crates.io/crates/fastrand/2.5.0) | 2.5.0 | `Apache-2.0 OR MIT` |
| [foldhash](https://crates.io/crates/foldhash/0.2.0) | 0.2.0 | `Zlib` |
| [funty](https://crates.io/crates/funty/2.0.0) | 2.0.0 | `MIT` |
| [futures-core](https://crates.io/crates/futures-core/0.3.34) | 0.3.34 | `MIT OR Apache-2.0` |
| [futures-task](https://crates.io/crates/futures-task/0.3.34) | 0.3.34 | `MIT OR Apache-2.0` |
| [futures-util](https://crates.io/crates/futures-util/0.3.34) | 0.3.34 | `MIT OR Apache-2.0` |
| [gethostname](https://crates.io/crates/gethostname/1.1.0) | 1.1.0 | `Apache-2.0` |
| [getrandom](https://crates.io/crates/getrandom/0.4.4) | 0.4.4 | `MIT OR Apache-2.0` |
| [glow](https://crates.io/crates/glow/0.17.0) | 0.17.0 | `MIT OR Apache-2.0 OR Zlib` |
| [hashbrown](https://crates.io/crates/hashbrown/0.16.1) | 0.16.1 | `MIT OR Apache-2.0` |
| [hashbrown](https://crates.io/crates/hashbrown/0.17.2) | 0.17.2 | `MIT OR Apache-2.0` |
| [heck](https://crates.io/crates/heck/0.5.0) | 0.5.0 | `MIT OR Apache-2.0` |
| [ident_case](https://crates.io/crates/ident_case/1.0.1) | 1.0.1 | `MIT/Apache-2.0` |
| [indoc](https://crates.io/crates/indoc/2.0.9) | 2.0.9 | `MIT OR Apache-2.0` |
| [instability](https://crates.io/crates/instability/0.3.14) | 0.3.14 | `MIT` |
| [itertools](https://crates.io/crates/itertools/0.14.0) | 0.14.0 | `MIT OR Apache-2.0` |
| [itoa](https://crates.io/crates/itoa/1.0.19) | 1.0.19 | `MIT OR Apache-2.0` |
| [js-sys](https://crates.io/crates/js-sys/0.3.108) | 0.3.108 | `MIT OR Apache-2.0` |
| [kasuari](https://crates.io/crates/kasuari/0.4.15) | 0.4.15 | `MIT OR Apache-2.0` |
| [libc](https://crates.io/crates/libc/0.2.192) | 0.2.192 | `MIT OR Apache-2.0` |
| [libm](https://crates.io/crates/libm/0.2.16) | 0.2.16 | `MIT` |
| [line-clipping](https://crates.io/crates/line-clipping/0.3.9) | 0.3.9 | `MIT OR Apache-2.0` |
| [linux-raw-sys](https://crates.io/crates/linux-raw-sys/0.12.1) | 0.12.1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` |
| [litrs](https://crates.io/crates/litrs/1.1.0) | 1.1.0 | `MIT OR Apache-2.0` |
| [lock_api](https://crates.io/crates/lock_api/0.4.14) | 0.4.14 | `MIT OR Apache-2.0` |
| [log](https://crates.io/crates/log/0.4.35) | 0.4.35 | `MIT OR Apache-2.0` |
| [lru](https://crates.io/crates/lru/0.16.4) | 0.16.4 | `MIT` |
| [lru](https://crates.io/crates/lru/0.18.5) | 0.18.5 | `MIT` |
| [memchr](https://crates.io/crates/memchr/2.8.4) | 2.8.4 | `Unlicense OR MIT` |
| [miniz_oxide](https://crates.io/crates/miniz_oxide/0.9.1) | 0.9.1 | `MIT OR Zlib OR Apache-2.0` |
| [mio](https://crates.io/crates/mio/1.2.6) | 1.2.6 | `MIT` |
| [num-conv](https://crates.io/crates/num-conv/0.2.2) | 0.2.2 | `MIT OR Apache-2.0` |
| [num-traits](https://crates.io/crates/num-traits/0.2.19) | 0.2.19 | `MIT OR Apache-2.0` |
| [num_threads](https://crates.io/crates/num_threads/0.1.8) | 0.1.8 | `MIT OR Apache-2.0` |
| [objc2](https://crates.io/crates/objc2/0.6.5) | 0.6.5 | `MIT` |
| [objc2-app-kit](https://crates.io/crates/objc2-app-kit/0.3.2) | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` |
| [objc2-core-foundation](https://crates.io/crates/objc2-core-foundation/0.3.2) | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` |
| [objc2-core-graphics](https://crates.io/crates/objc2-core-graphics/0.3.2) | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` |
| [objc2-encode](https://crates.io/crates/objc2-encode/4.1.0) | 4.1.0 | `MIT` |
| [objc2-foundation](https://crates.io/crates/objc2-foundation/0.3.2) | 0.3.2 | `MIT` |
| [objc2-io-surface](https://crates.io/crates/objc2-io-surface/0.3.2) | 0.3.2 | `Zlib OR Apache-2.0 OR MIT` |
| [once_cell](https://crates.io/crates/once_cell/1.21.4) | 1.21.4 | `MIT OR Apache-2.0` |
| [palette](https://crates.io/crates/palette/0.7.7) | 0.7.7 | `MIT OR Apache-2.0` |
| [palette_derive](https://crates.io/crates/palette_derive/0.7.7) | 0.7.7 | `MIT OR Apache-2.0` |
| [palette_math](https://crates.io/crates/palette_math/0.7.7) | 0.7.7 | `MIT OR Apache-2.0` |
| [parking_lot](https://crates.io/crates/parking_lot/0.12.5) | 0.12.5 | `MIT OR Apache-2.0` |
| [parking_lot_core](https://crates.io/crates/parking_lot_core/0.9.12) | 0.9.12 | `MIT OR Apache-2.0` |
| [percent-encoding](https://crates.io/crates/percent-encoding/2.3.2) | 2.3.2 | `MIT OR Apache-2.0` |
| [pin-project-lite](https://crates.io/crates/pin-project-lite/0.2.19) | 0.2.19 | `Apache-2.0 OR MIT` |
| [portable-atomic](https://crates.io/crates/portable-atomic/1.15.0) | 1.15.0 | `Apache-2.0 OR MIT` |
| [powerfmt](https://crates.io/crates/powerfmt/0.2.1) | 0.2.1 | `MIT OR Apache-2.0` |
| [proc-macro2](https://crates.io/crates/proc-macro2/1.0.111) | 1.0.111 | `MIT OR Apache-2.0` |
| [quote](https://crates.io/crates/quote/1.0.47) | 1.0.47 | `MIT OR Apache-2.0` |
| [r-efi](https://crates.io/crates/r-efi/7.2.0) | 7.2.0 | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` |
| [radium](https://crates.io/crates/radium/0.7.0) | 0.7.0 | `MIT` |
| [ratatui](https://crates.io/crates/ratatui/0.30.2) | 0.30.2 | `MIT` |
| [ratatui-core](https://crates.io/crates/ratatui-core/0.1.2) | 0.1.2 | `MIT` |
| [ratatui-crossterm](https://crates.io/crates/ratatui-crossterm/0.1.2) | 0.1.2 | `MIT` |
| [ratatui-widgets](https://crates.io/crates/ratatui-widgets/0.3.2) | 0.3.2 | `MIT` |
| [ratzilla](https://crates.io/crates/ratzilla/0.3.1) | 0.3.1 | `MIT OR Apache-2.0` |
| [redox_syscall](https://crates.io/crates/redox_syscall/0.5.18) | 0.5.18 | `MIT` |
| [rustc-hash](https://crates.io/crates/rustc-hash/2.1.5) | 2.1.5 | `Apache-2.0 OR MIT` |
| [rustc-std-workspace-core](https://crates.io/crates/rustc-std-workspace-core/1.0.1) | 1.0.1 | `MIT/Apache-2.0` |
| [rustc_version](https://crates.io/crates/rustc_version/0.4.1) | 0.4.1 | `MIT OR Apache-2.0` |
| [rustix](https://crates.io/crates/rustix/1.1.7) | 1.1.7 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` |
| [rustversion](https://crates.io/crates/rustversion/1.0.23) | 1.0.23 | `MIT OR Apache-2.0` |
| [ryu](https://crates.io/crates/ryu/1.0.23) | 1.0.23 | `Apache-2.0 OR BSL-1.0` |
| [scopeguard](https://crates.io/crates/scopeguard/1.2.0) | 1.2.0 | `MIT OR Apache-2.0` |
| [semver](https://crates.io/crates/semver/1.0.28) | 1.0.28 | `MIT OR Apache-2.0` |
| [serde](https://crates.io/crates/serde/1.0.230) | 1.0.230 | `MIT OR Apache-2.0` |
| [serde_core](https://crates.io/crates/serde_core/1.0.230) | 1.0.230 | `MIT OR Apache-2.0` |
| [serde_derive](https://crates.io/crates/serde_derive/1.0.230) | 1.0.230 | `MIT OR Apache-2.0` |
| [serde_json](https://crates.io/crates/serde_json/1.0.157) | 1.0.157 | `MIT OR Apache-2.0` |
| [signal-hook](https://crates.io/crates/signal-hook/0.3.18) | 0.3.18 | `Apache-2.0/MIT` |
| [signal-hook-mio](https://crates.io/crates/signal-hook-mio/0.2.5) | 0.2.5 | `MIT OR Apache-2.0` |
| [signal-hook-registry](https://crates.io/crates/signal-hook-registry/1.4.9) | 1.4.9 | `MIT OR Apache-2.0` |
| [slab](https://crates.io/crates/slab/0.4.12) | 0.4.12 | `MIT` |
| [slotmap](https://crates.io/crates/slotmap/1.1.1) | 1.1.1 | `Zlib` |
| [smallvec](https://crates.io/crates/smallvec/1.16.7) | 1.16.7 | `MIT OR Apache-2.0` |
| [static_assertions](https://crates.io/crates/static_assertions/1.1.0) | 1.1.0 | `MIT OR Apache-2.0` |
| [strsim](https://crates.io/crates/strsim/0.11.1) | 0.11.1 | `MIT` |
| [strum](https://crates.io/crates/strum/0.28.0) | 0.28.0 | `MIT` |
| [strum_macros](https://crates.io/crates/strum_macros/0.28.0) | 0.28.0 | `MIT` |
| [syn](https://crates.io/crates/syn/2.0.119) | 2.0.119 | `MIT OR Apache-2.0` |
| [syn](https://crates.io/crates/syn/3.0.10) | 3.0.10 | `MIT OR Apache-2.0` |
| [tap](https://crates.io/crates/tap/1.0.1) | 1.0.1 | `MIT` |
| [tempfile](https://crates.io/crates/tempfile/3.27.0) | 3.27.0 | `MIT OR Apache-2.0` |
| [thiserror](https://crates.io/crates/thiserror/2.0.24) | 2.0.24 | `MIT OR Apache-2.0` |
| [thiserror-impl](https://crates.io/crates/thiserror-impl/2.0.24) | 2.0.24 | `MIT OR Apache-2.0` |
| [time](https://crates.io/crates/time/0.3.55) | 0.3.55 | `MIT OR Apache-2.0` |
| [time-core](https://crates.io/crates/time-core/0.1.9) | 0.1.9 | `MIT OR Apache-2.0` |
| [tokio](https://crates.io/crates/tokio/1.55.0) | 1.55.0 | `MIT` |
| [unicode-ident](https://crates.io/crates/unicode-ident/1.0.27) | 1.0.27 | `(MIT OR Apache-2.0) AND Unicode-3.0` |
| [unicode-segmentation](https://crates.io/crates/unicode-segmentation/1.14.0) | 1.14.0 | `MIT OR Apache-2.0` |
| [unicode-truncate](https://crates.io/crates/unicode-truncate/2.0.1) | 2.0.1 | `MIT OR Apache-2.0` |
| [unicode-width](https://crates.io/crates/unicode-width/0.2.3) | 0.2.3 | `MIT OR Apache-2.0` |
| [version_check](https://crates.io/crates/version_check/0.9.5) | 0.9.5 | `MIT/Apache-2.0` |
| [wasi](https://crates.io/crates/wasi/0.11.1+wasi-snapshot-preview1) | 0.11.1+wasi-snapshot-preview1 | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` |
| [wasm-bindgen](https://crates.io/crates/wasm-bindgen/0.2.131) | 0.2.131 | `MIT OR Apache-2.0` |
| [wasm-bindgen-futures](https://crates.io/crates/wasm-bindgen-futures/0.4.81) | 0.4.81 | `MIT OR Apache-2.0` |
| [wasm-bindgen-macro](https://crates.io/crates/wasm-bindgen-macro/0.2.131) | 0.2.131 | `MIT OR Apache-2.0` |
| [wasm-bindgen-macro-support](https://crates.io/crates/wasm-bindgen-macro-support/0.2.131) | 0.2.131 | `MIT OR Apache-2.0` |
| [wasm-bindgen-shared](https://crates.io/crates/wasm-bindgen-shared/0.2.131) | 0.2.131 | `MIT OR Apache-2.0` |
| [web-sys](https://crates.io/crates/web-sys/0.3.108) | 0.3.108 | `MIT OR Apache-2.0` |
| [winapi](https://crates.io/crates/winapi/0.3.9) | 0.3.9 | `MIT/Apache-2.0` |
| [winapi-i686-pc-windows-gnu](https://crates.io/crates/winapi-i686-pc-windows-gnu/0.4.0) | 0.4.0 | `MIT/Apache-2.0` |
| [winapi-x86_64-pc-windows-gnu](https://crates.io/crates/winapi-x86_64-pc-windows-gnu/0.4.0) | 0.4.0 | `MIT/Apache-2.0` |
| [windows-link](https://crates.io/crates/windows-link/0.101.0) | 0.101.0 | `MIT OR Apache-2.0` |
| [windows-link](https://crates.io/crates/windows-link/0.2.1) | 0.2.1 | `MIT OR Apache-2.0` |
| [windows-sys](https://crates.io/crates/windows-sys/0.101.0) | 0.101.0 | `MIT OR Apache-2.0` |
| [windows-sys](https://crates.io/crates/windows-sys/0.61.2) | 0.61.2 | `MIT OR Apache-2.0` |
| [wyz](https://crates.io/crates/wyz/0.5.1) | 0.5.1 | `MIT` |
| [x11rb](https://crates.io/crates/x11rb/0.13.2) | 0.13.2 | `MIT OR Apache-2.0` |
| [x11rb-protocol](https://crates.io/crates/x11rb-protocol/0.13.2) | 0.13.2 | `MIT OR Apache-2.0` |
| [zmij](https://crates.io/crates/zmij/1.0.23) | 1.0.23 | `MIT` |

## 浏览器测试工具

下列依赖仅用于本地验收。静态站点只引入项目自己的页面资源与 wasm-bindgen 生成的绑定。

| 包 | 版本 | 声明的许可 |
|---|---|---|
| [axe-core](https://www.npmjs.com/package/axe-core/v/4.11.0) | 4.11.0 | `MPL-2.0` |
| [playwright](https://www.npmjs.com/package/playwright/v/1.66.1) | 1.66.1 | `Apache-2.0` |
| [playwright-core](https://www.npmjs.com/package/playwright-core/v/1.66.1) | 1.66.1 | `Apache-2.0` |
