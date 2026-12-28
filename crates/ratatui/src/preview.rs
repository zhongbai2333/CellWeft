use crate::{Grid, Input};
use cellweft_core::{Session, grid::FrameTime};
use ratatui::{Terminal, backend::TestBackend};
use std::io;
use unicode_width::UnicodeWidthStr;

/// Draw a real terminal frame into a plain string, without escape sequences
/// or a TTY. Wide graphemes own the following cell in the backend buffer.
pub fn preview(session: &Session, cols: u16, rows: u16, touch: bool) -> io::Result<String> {
    preview_at(session, cols, rows, touch, FrameTime::at(0))
}

/// Sample an animation at a reproducible offset from mounting the page.
/// Skips intervening frames and performs no waits.
pub fn preview_at(
    session: &Session,
    cols: u16,
    rows: u16,
    touch: bool,
    time: FrameTime,
) -> io::Result<String> {
    if cols < 24 || rows < 6 {
        return Err(io::Error::other("终端预览至少需要 24 × 6 格"));
    }
    // TestBackend and Terminal each allocate complete frame buffers. Bound
    // this optional diagnostic's allocation independently of live layout.
    if usize::from(cols) * usize::from(rows) > 1_048_576 {
        return Err(io::Error::other(
            "预览缓冲区超过 1,048,576 格，请用 --scene 查看布局",
        ));
    }
    let Ok(mut terminal) = Terminal::new(TestBackend::new(cols, rows));
    let mut grid = if touch {
        Grid::touch()
    } else {
        Grid::default()
    };
    let input = Input::default();
    if time.millis > 0 {
        let Ok(_) = terminal
            .draw(|f| grid.draw_at(f, session, &input, FrameTime::at(0).reduced(time.reduced)));
    }
    let Ok(_) = terminal.draw(|f| grid.draw_at(f, session, &input, time));
    let buffer = terminal.backend().buffer();
    let mut out = String::new();
    for y in 0..rows {
        let mut line = String::new();
        let mut x = 0;
        while x < cols {
            let symbol = buffer[(x, y)].symbol();
            line.push_str(symbol);
            x = x.saturating_add(symbol.width().max(1) as u16);
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    Ok(out)
}
