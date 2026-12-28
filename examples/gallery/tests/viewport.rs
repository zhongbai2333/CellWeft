#![cfg(not(target_arch = "wasm32"))]

use cellweft::grid::preview;

#[test]
fn monitoring_opens_with_live_readings_and_a_visible_control() {
    let watch = cellweft_catalog::monitor();
    // Check the terminal viewport itself. A complete scene can have every
    // item in the right order while auto-scroll hides the first reading.
    for cols in [
        24, 28, 30, 31, 32, 36, 39, 40, 42, 48, 60, 80, 90, 94, 118, 160,
    ] {
        for rows in [18, 19, 22, 23, 24, 25, 26, 27, 28, 32, 40] {
            for touch in [true, false] {
                let screen = preview(&watch, cols, rows, touch).unwrap();
                let compact = screen.replace(' ', "");
                for text in [
                    "雾角灯塔",
                    "正在扫光",
                    "1064m",
                    "72%",
                    ">光束强度",
                    "[−]",
                    "│76%│",
                    "[+]",
                ] {
                    assert!(
                        compact.contains(text),
                        "missing {text}, {cols}x{rows} touch={touch}\n{screen}"
                    );
                }
            }
        }
    }
}
