use crate::{
    Motion, Reject, Session, Signal,
    grid::{Grid, Input, Key},
    linear,
    storage::Store,
};
use ratatui::crossterm::{
    event::{
        self, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
        EnableFocusChange, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
        KeyModifiers, MouseButton, MouseEventKind,
    },
    execute,
};
use std::{
    env,
    io::{self, IsTerminal},
    path::PathBuf,
    time::{Duration, Instant},
};

use cellweft_host::default_file;

fn dimensions(arg: Option<std::ffi::OsString>) -> io::Result<(u16, u16)> {
    let size = arg
        .as_deref()
        .and_then(|s| s.to_str())
        .and_then(|s| s.split_once(['x', 'X', '×']))
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
    size.filter(|&(w, h)| w >= 12 && h >= 6)
        .ok_or_else(|| io::Error::other("请指定列数和行数，例如 160x40，最小 12x6"))
}

pub fn run(mut s: Session) -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let mut text = false;
    let mut touch = env::var_os("TERMUX_VERSION").is_some();
    let mut memory = false;
    let mut snapshot = false;
    let mut inspect = None;
    let mut sample: Option<u64> = None;
    let mut path = None;
    let mut no_motion = env::var_os("SSH_CONNECTION").is_some() || env::var_os("SSH_TTY").is_some();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--linear" | "--accessible") => text = true,
            Some("--touch") => touch = true,
            Some("--no-touch") => touch = false,
            Some("--memory") => memory = true,
            Some("--no-motion") => no_motion = true,
            Some("--snapshot") => snapshot = true,
            Some("--at-ms") if sample.is_none() => {
                sample = Some(
                    args.next()
                        .and_then(|v| v.to_str()?.parse().ok())
                        .ok_or_else(|| io::Error::other("--at-ms 需要非负整数毫秒值"))?,
                );
            }
            Some("--render" | "--scene") => {
                if inspect.is_some() {
                    return Err(io::Error::other("一次只能选择一种布局输出"));
                }
                inspect = Some((arg == "--render", dimensions(args.next())?));
            }
            Some("--state") => {
                path = Some(PathBuf::from(
                    args.next()
                        .ok_or_else(|| io::Error::other("--state 需要路径"))?,
                ))
            }
            Some("--help" | "-h") => {
                println!(
                    "{} · {}\n--linear / --accessible  逐行读写\n--touch / --no-touch  触摸操作栏和滑动选项\n--no-motion  关闭动画\n--memory  不读写磁盘\n--state PATH  指定状态文件\n--snapshot  打印语义快照后退出\n--render 160x40  输出终端首帧\n--scene 160x40  输出窗口布局、绘制和交互区域 JSON\n--at-ms 350  配合 --render 或 --scene 查看指定毫秒时的动画\n方向键和 Tab 导航，PgUp / PgDn 滚动，回车编辑，/ 查找，F6 转线性模式，q 退出。",
                    s.title(),
                    s.brand_name()
                );
                return Ok(());
            }
            _ => return Err(io::Error::other("未知参数，请用 --help 查看用法")),
        }
    }
    if sample.is_some() && inspect.is_none() {
        return Err(io::Error::other("--at-ms 需要配合 --render 或 --scene"));
    }
    if path.is_some() && memory {
        return Err(io::Error::other("--memory 和 --state 互斥"));
    }
    let mut store = if memory {
        Store::default()
    } else {
        Store::open(
            match path {
                Some(p) => p,
                None => default_file(s.id())?,
            },
            &mut s,
        )
    };
    if let Some((render, (cols, rows))) = inspect {
        if snapshot {
            return Err(io::Error::other(
                "--snapshot 不能与 --scene 或 --render 一起使用",
            ));
        }
        let time = crate::surface::FrameTime::at(sample.unwrap_or(0)).reduced(no_motion);
        if render {
            print!("{}", crate::grid::preview_at(&s, cols, rows, touch, time)?);
        } else {
            use crate::surface::{Metrics, Surface};
            let metrics = if touch {
                Metrics::touch(cols, rows)
            } else {
                Metrics::pointer(cols, rows)
            };
            let mut surface = Surface::default();
            let scene = if sample.is_some() || no_motion {
                surface.render_at(
                    &s,
                    metrics,
                    crate::surface::FrameTime::at(0).reduced(no_motion),
                );
                surface.render_at(&s, metrics, time)
            } else {
                surface.render(&s, metrics, 0)
            };
            serde_json::to_writer(io::stdout().lock(), &scene.diagnostic())?;
            println!();
        }
        return Ok(());
    }
    if snapshot {
        serde_json::to_writer_pretty(io::stdout().lock(), &s.screen(0))?;
        println!();
        return Ok(());
    }
    drive(
        &mut s,
        &mut store,
        TerminalOptions {
            linear: text,
            touch,
            // NO_COLOR affects the live terminal, not explicit --at-ms samples.
            reduced_motion: no_motion || env::var_os("NO_COLOR").is_some(),
        },
        &mut |_| None,
    )
}

/// Host options for applications which already own their command-line parser.
#[derive(Clone, Copy, Debug, Default)]
pub struct TerminalOptions {
    /// Start in line-oriented mode, without opening the alternate screen.
    pub linear: bool,
    /// Enlarge targets and treat mouse reports as touch gestures.
    pub touch: bool,
    /// Avoid decorative animation, including over a remote connection.
    pub reduced_motion: bool,
}

/// Drive an existing session without parsing arguments or opening a state file.
///
/// `update` runs on the UI thread before drawing and after input. Drain available
/// application messages without blocking, call [Session::refresh_view] after
/// changing externally held labels, and return the next desired wakeup. Return
/// `None` when idle. A redraw can happen sooner on input or animation. Only new
/// notices and reading positions are announced by the linear host.
///
/// Like [crate::run], this owns the terminal until exit. F6 transfers the draft
/// to linear mode. Redirected input or output selects linear mode automatically.
/// Check your own interactive-only policy before calling this function.
///
/// ```no_run
/// use cellweft::{Field, Session, TerminalOptions, run_interactive};
/// let mut page = Session::new("prefs", "Settings", vec![
///     Field::switch("alerts", "Alerts", true),
/// ]).unwrap();
/// run_interactive(&mut page, TerminalOptions::default(), |_| None)?;
/// # Ok::<_, std::io::Error>(())
/// ```
pub fn run_interactive(
    session: &mut Session,
    options: TerminalOptions,
    mut update: impl FnMut(&mut Session) -> Option<Duration>,
) -> io::Result<()> {
    drive(session, &mut Store::default(), options, &mut update)
}

pub(crate) type UpdateHook<'a> = dyn FnMut(&mut Session) -> Option<Duration> + 'a;

pub(crate) fn poll_app(s: &mut Session, update: &mut UpdateHook<'_>) -> Option<Duration> {
    update(s).map(|delay| delay.max(Duration::from_millis(16)))
}

fn drive(
    s: &mut Session,
    store: &mut Store,
    options: TerminalOptions,
    update: &mut UpdateHook<'_>,
) -> io::Result<()> {
    if options.linear
        || !io::stdin().is_terminal()
        || !io::stdout().is_terminal()
        || terminal(s, store, options.reduced_motion, options.touch, update)?
    {
        linear::run(s, store, update)?;
    }
    Ok(())
}

struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = execute!(
            io::stdout(),
            DisableBracketedPaste,
            DisableFocusChange,
            DisableMouseCapture
        );
        let _ = ratatui::try_restore();
    }
}

#[derive(Default)]
struct Clipboard {
    #[cfg(feature = "clipboard")]
    inner: Option<arboard::Clipboard>,
}
#[cfg(feature = "clipboard")]
impl Clipboard {
    fn get(&mut self) -> Result<&mut arboard::Clipboard, arboard::Error> {
        if self.inner.is_none() {
            self.inner = Some(arboard::Clipboard::new()?);
        }
        Ok(self.inner.as_mut().unwrap())
    }
}
impl Clipboard {
    fn translate(&mut self, k: Key, input: &Input) -> Result<Key, &'static str> {
        if !input.in_text() {
            return Ok(k);
        }
        #[cfg(feature = "clipboard")]
        match k {
            Key::Ctrl('v') => {
                return self
                    .get()
                    .and_then(|b| b.get_text())
                    .map(Key::Paste)
                    .map_err(|_| "剪贴板不可用，请使用终端粘贴");
            }
            Key::Ctrl('c' | 'x') => {
                let text = input.selection().ok_or("请先选择文字")?;
                self.get()
                    .and_then(|b| b.set_text(text.to_owned()))
                    .map_err(|_| "无法写入剪贴板")?;
                if k == Key::Ctrl('x') {
                    return Ok(Key::Delete);
                }
            }
            _ => {}
        }
        #[cfg(not(feature = "clipboard"))]
        if matches!(k, Key::Ctrl('v' | 'c' | 'x')) {
            return Err("此构建未启用系统剪贴板，请使用终端粘贴");
        }
        Ok(k)
    }
}

fn key(event: KeyEvent, editing: bool) -> Option<Key> {
    // Preserve repeated characters in editors and navigation in lists.
    // A terminal may omit key kinds; guard when it supplies them.
    if event.kind == KeyEventKind::Repeat
        && (event.code == KeyCode::Esc
            || !editing && matches!(event.code, KeyCode::Char('x' | ' ' | ']') | KeyCode::Enter))
    {
        return None;
    }
    if event.kind == KeyEventKind::Release
        || event
            .modifiers
            .intersects(KeyModifiers::ALT | KeyModifiers::SUPER)
    {
        return None;
    }
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
    let shift = event.modifiers.contains(KeyModifiers::SHIFT);
    Some(match event.code {
        KeyCode::Char(c) if ctrl => Key::Ctrl(c.to_ascii_lowercase()),
        KeyCode::Char(c) => Key::Char(c),
        KeyCode::Down => Key::Down,
        KeyCode::Up => Key::Up,
        KeyCode::PageUp => Key::PageUp,
        KeyCode::PageDown => Key::PageDown,
        KeyCode::Tab if shift => Key::BackTab,
        KeyCode::Tab => Key::Tab,
        KeyCode::BackTab => Key::BackTab,
        KeyCode::Left => Key::Move(Motion::Left, shift),
        KeyCode::Right => Key::Move(Motion::Right, shift),
        KeyCode::Home => Key::Move(Motion::Start, shift),
        KeyCode::End => Key::Move(Motion::End, shift),
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Delete => Key::Delete,
        KeyCode::Enter if ctrl => Key::Confirm,
        KeyCode::Enter => Key::Enter,
        KeyCode::Esc => Key::Escape,
        KeyCode::F(1) => Key::F1,
        KeyCode::F(2) => Key::F2,
        _ => return None,
    })
}

// Mouse capture can send hundreds of motion reports per second. Keep them
// out of the paint loop without delaying active jobs or the next art frame.
fn next_event(grid: &mut Grid, touch: bool, wait: Option<Duration>) -> io::Result<Option<Event>> {
    let start = Instant::now();
    loop {
        if let Some(limit) = wait {
            let left = limit.saturating_sub(start.elapsed());
            if left.is_zero() || !event::poll(left)? {
                return Ok(None);
            }
        }
        let event = event::read()?;
        match event {
            Event::Mouse(m) => match m.kind {
                MouseEventKind::Moved if !touch && grid.hover(m.column, m.row) => {
                    return Ok(Some(event));
                }
                MouseEventKind::Up(MouseButton::Left) | MouseEventKind::Drag(MouseButton::Left) => {
                    return Ok(Some(event));
                }
                MouseEventKind::ScrollUp
                | MouseEventKind::ScrollDown
                | MouseEventKind::Down(MouseButton::Left) => return Ok(Some(event)),
                _ => {}
            },
            Event::Key(k) if k.kind == KeyEventKind::Release => {}
            Event::FocusLost => {
                grid.suspend();
                return Ok(Some(event));
            }
            _ => return Ok(Some(event)),
        }
    }
}

fn terminal(
    s: &mut Session,
    store: &mut Store,
    no_motion: bool,
    touch: bool,
    update: &mut UpdateHook<'_>,
) -> io::Result<bool> {
    let _restore = Restore;
    let mut term = ratatui::try_init()?;
    execute!(
        io::stdout(),
        EnableMouseCapture,
        EnableFocusChange,
        EnableBracketedPaste
    )?;
    let mut grid = if touch {
        Grid::touch()
    } else {
        Grid::default()
    };
    let mut input = Input::default();
    let mut clipboard = Clipboard::default();
    let epoch = Instant::now();
    let mut tick = Instant::now();
    loop {
        if let Some(ticket) = s.progress().map(|p| p.ticket)
            && tick.elapsed() >= Duration::from_millis(90)
        {
            let _ = s.advance(ticket);
            tick = Instant::now();
        }
        let view = s.view_token().clone();
        let app = poll_app(s, update);
        if s.view_token() != &view {
            input = Input::default();
            grid.invalidate();
        }
        let start = Instant::now();
        let time =
            crate::surface::FrameTime::at(epoch.elapsed().as_millis() as u64).reduced(no_motion);
        term.draw(|f| grid.draw_at(f, s, &input, time))?;
        // A 68 ms fade needs more than one intermediate color. Only wake
        // when a redraw is due, even for hosts capable of faster animation.
        let animation = grid
            .next_ms()
            .map(|ms| Duration::from_millis(u64::from(ms.max(17))).saturating_sub(start.elapsed()));
        let task = s
            .progress()
            .map(|_| Duration::from_millis(90).saturating_sub(tick.elapsed()));
        let wait = animation.into_iter().chain(task).chain(app).min();
        let Some(event) = next_event(&mut grid, touch, wait)? else {
            continue;
        };
        let result = match event {
            Event::Resize(..) => {
                grid.suspend();
                continue;
            }
            Event::Key(k) if k.kind == KeyEventKind::Press && k.code == KeyCode::F(6) => {
                if s.dialog().is_some() {
                    Err(Reject::Blocked)
                } else if let Err(e) = input.commit(s) {
                    Err(e)
                } else {
                    return Ok(true);
                }
            }
            Event::Key(k) => {
                let Some(key) = key(k, input.in_text()) else {
                    continue;
                };
                match clipboard.translate(key, &input) {
                    Ok(k) => grid.key(s, &mut input, k),
                    Err(e) => {
                        s.notify(e, true);
                        continue;
                    }
                }
            }
            Event::Paste(data) => input.key(s, Key::Paste(data)),
            Event::Mouse(m) => match m.kind {
                MouseEventKind::Up(MouseButton::Left) => {
                    grid.touch_end(m.column, m.row, s, &mut input)
                }
                MouseEventKind::ScrollUp => grid.key(s, &mut input, Key::Up),
                MouseEventKind::ScrollDown => grid.key(s, &mut input, Key::Down),
                MouseEventKind::Down(MouseButton::Left) => {
                    grid.touch_start(m.column, m.row);
                    continue;
                }
                MouseEventKind::Drag(MouseButton::Left) => {
                    grid.touch_move(m.column, m.row);
                    continue;
                }
                _ => continue,
            },
            _ => continue,
        };
        match result {
            Ok(Signal::None | Signal::BeginEdit) => {}
            Ok(signal) => {
                if store.handle(s, signal) {
                    return Ok(false);
                }
            }
            Err(e) => s.notify(e.message(), true),
        }
    }
}

#[cfg(test)]
mod repeat_guards {
    use super::*;

    #[test]
    fn a_repeated_cancel_is_inert_except_during_text_input() {
        let mut event = KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE);
        assert!(matches!(key(event, false), Some(Key::Char('x'))));
        event.kind = KeyEventKind::Repeat;
        assert!(key(event, false).is_none());
        assert!(matches!(key(event, true), Some(Key::Char('x'))));
        event.code = KeyCode::Down;
        assert!(matches!(key(event, false), Some(Key::Down)));
    }
}
