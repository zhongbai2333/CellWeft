# CellWeft

[中文](README.md) · [Examples](docs/EXAMPLES.md) · [Platform notes](docs/PLATFORMS.md) · [Apache-2.0](LICENSE)

**Write a character-based UI in Rust and use it in a terminal, browser, desktop window or mobile app.** One session owns the form, navigation, focus and validation. The layout adapts to the space available and describes the cells, touch targets and semantic controls together.

![The typography workbench on desktop](docs/images/m10-studio-egui.png)

| Android · Compose | iOS · SwiftUI | Mobile Web |
|:---:|:---:|:---:|
| ![Android emulator](docs/images/m10-studio-android.png) | ![iOS simulator](docs/images/m10-studio-iphone.png) | ![Touch browser](docs/images/m10-studio-touch.png) |

## Try it

Use a current stable Rust toolchain. The workspace declares Rust 1.90 as its minimum. This is a source preview. APIs may change and the crates have not been published to crates.io. The demos and most of the guides are in Chinese.

```sh
git clone https://github.com/zhongbai2333/CellWeft.git
cd CellWeft
cargo run --locked -p cellweft-studio -- --memory
```

Move with ↑ ↓, adjust with ← →, edit with Enter, preview with `v` and quit with `q`. F6 transfers the current draft to the line-oriented interface. Use `--accessible --memory` to start there directly. The `--memory` flag keeps the demo state off disk.

| Demo | Command from the repository root |
|---|---|
| Interactive character art and animation | `cargo run --locked -p cellweft-gallery -- --memory` |
| Skippable startup, adaptive dialogs and banners | `cargo run --locked -p cellweft-gallery --example layers -- --memory` |
| [Page fades](docs/NAVIGATION.md#页面和菜单过渡), navigation and background work | `cargo run --locked -p cellweft-gallery --example flow -- --memory` |
| Native egui window | `cargo run --locked --manifest-path native/Cargo.toml -p cellweft-egui --example studio -- --memory` |

## Write a page

The generator uses Python 3 and a POSIX shell. It creates an independent workspace with relative paths to this checkout. Keep the two directories next to each other.

```sh
python3 scripts/new-app.py ../Folio --id folio
cd ../Folio
./cw render 96x30
./cw check-layout --outline
./cw terminal --memory
```

Replace the `page` function in `src/lib.rs`. Keep the mobile factory at the end of the file.

```rust
use cellweft_core::prelude::*;

pub fn page() -> Session {
    Session::new("folio", "Reading preferences", vec![
        Field::stepper("width", "Line width", 48, 24, 96, "ch"),
        Field::switch("wrap", "Wrap long lines", true),
    ]).expect("valid page")
}
```

Run `./cw desktop` for a desktop window or `./cw scene 40x32 --touch` to inspect a touch layout. The native mobile hosts use Kotlin Compose and SwiftUI with a local Rust library. Each requires its own platform SDK. No embedded browser is required.

Applications with their own argument parser can embed the native terminal with `cellweft::run_interactive` and `TerminalOptions`. The nonblocking update callback returns an optional delay until its next wakeup. This entry point keeps form storage in memory and does not consume process arguments. For work managed outside the session, use `session.set_exit_warning(Some("An export is running."))` to confirm normal quits and pass `None` when the work ends. The host owns worker shutdown.

## Build the static Web demo

Run these commands from the CellWeft repository with rustup installed. Match the wasm-bindgen CLI to the version in Cargo.lock.

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.131 --locked
./scripts/build-web.sh
python3 scripts/preview.py --studio
```

The preview binds to loopback. Stop it with Ctrl+C. You can also serve `target/site` as static files. Review the files, licenses and notices before public deployment.

## Design and limitations

- Ratatui renders the terminal grid. The emulator controls actual font shapes, physical cell sizes and mouse reporting. The line-oriented mode works without cursor positioning.
- Graphical hosts measure mixed Latin, CJK and numeric text. They use system fonts for Chinese. Glyph coverage depends on the host.
- The browser paints cells and exposes semantic controls to assistive technology. Check actual screen readers, mobile keyboards and touch behavior on your target devices.
- State is local to each host and may be stored as plain text. Avoid storing credentials in demo forms.

[Getting started](docs/GUIDE.md) · [Layout](docs/LAYOUT.md) · [Custom widgets and motion](docs/COMPONENTS.md) · [Navigation](docs/NAVIGATION.md) · [Overlays, splash screens and banners](docs/OVERLAYS.md) · [Accessibility](docs/ACCESSIBILITY.md) · [Architecture](docs/ARCHITECTURE.md) · [Contributing](CONTRIBUTING.md)

## License

CellWeft is licensed under [Apache-2.0](LICENSE). Dependencies and bundled assets keep their own terms. See [NOTICE](NOTICE) and the [distribution guide](docs/LICENSING.md) for font licenses, platform-specific details and attribution tooling.
