use crate::{
    Motion, Reject, Session, Signal,
    grid::{Grid, Input, Key},
    linear,
    storage::Store,
};
use ratatui::crossterm::{
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture,
        Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind,
    },
    execute,
};
use std::{
    env,
    io::{self, IsTerminal},
    path::PathBuf,
    time::{Duration, Instant},
};

fn default_file(id: &str) -> io::Result<PathBuf> {
    let dir = env::var_os("XDG_CONFIG_HOME")
        .filter(|p| !p.is_empty())
        .or_else(|| env::var_os("APPDATA").filter(|p| !p.is_empty()))
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("HOME")
                .filter(|p| !p.is_empty())
                .map(|p| PathBuf::from(p).join(".config"))
        })
        .ok_or_else(|| io::Error::other("找不到配置目录，请指定 --state 路径或 --memory"))?;
    Ok(dir.join("cellweft").join(format!("{id}.json")))
}

pub fn run(mut s: Session) -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let mut text = false;
    let mut touch = env::var_os("TERMUX_VERSION").is_some();
    let mut memory = false;
    let mut snapshot = false;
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
            Some("--state") => {
                path = Some(PathBuf::from(
                    args.next()
                        .ok_or_else(|| io::Error::other("--state 需要路径"))?,
                ))
            }
            Some("--help" | "-h") => {
                println!(
                    "{} · CellWeft\n--linear / --accessible  逐行读写\n--touch / --no-touch  触摸操作栏和滑动选项\n--no-motion  关闭动画\n--memory  不读写磁盘\n--state PATH  指定状态文件\n--snapshot  打印语义快照后退出\n方向键和 Tab 导航，回车编辑，/ 查找，F6 转线性模式，q 退出。",
                    s.title()
                );
                return Ok(());
            }
            _ => return Err(io::Error::other("未知参数，请用 --help 查看用法")),
        }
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
    if snapshot {
        serde_json::to_writer_pretty(io::stdout().lock(), &s.screen(0))?;
        println!();
        return Ok(());
    }
    if text
        || !io::stdin().is_terminal()
        || !io::stdout().is_terminal()
        || terminal(&mut s, &mut store, no_motion, touch)?
    {
        linear::run(&mut s, &mut store)?;
    }
    Ok(())
}

struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), DisableBracketedPaste, DisableMouseCapture);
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

fn key(event: KeyEvent) -> Option<Key> {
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
        KeyCode::Tab if shift => Key::BackTab,
        KeyCode::Tab => Key::Tab,
        KeyCode::BackTab => Key::BackTab,
        KeyCode::Left => Key::Move(Motion::Left, shift),
        KeyCode::Right => Key::Move(Motion::Right, shift),
        KeyCode::Home => Key::Move(Motion::Start, shift),
        KeyCode::End => Key::Move(Motion::End, shift),
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Delete => Key::Delete,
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
                MouseEventKind::Down(MouseButton::Left) if touch => {
                    grid.touch_start(m.column, m.row);
                }
                MouseEventKind::Drag(MouseButton::Left) if touch => {
                    grid.touch_move(m.column, m.row);
                }
                MouseEventKind::Up(MouseButton::Left) if touch => return Ok(Some(event)),
                MouseEventKind::ScrollUp
                | MouseEventKind::ScrollDown
                | MouseEventKind::Down(MouseButton::Left) => return Ok(Some(event)),
                _ => {}
            },
            Event::Key(k) if k.kind == KeyEventKind::Release => {}
            Event::FocusLost => {
                grid.invalidate();
                return Ok(Some(event));
            }
            _ => return Ok(Some(event)),
        }
    }
}

fn terminal(s: &mut Session, store: &mut Store, no_motion: bool, touch: bool) -> io::Result<bool> {
    let _restore = Restore;
    let mut term = ratatui::try_init()?;
    execute!(io::stdout(), EnableMouseCapture, EnableBracketedPaste)?;
    let mut grid = if touch {
        Grid::touch()
    } else {
        Grid::default()
    };
    let mut input = Input::default();
    let mut clipboard = Clipboard::default();
    let mut phase: usize = 0;
    let mut animation = Instant::now();
    let mut tick = Instant::now();
    loop {
        let animate = !no_motion
            && s.preferences().motion
            && s.preferences().art
            && s.dialog().is_none()
            && !input.in_text()
            && term.size()?.width >= 93
            && term.size()?.height >= 24
            && s.animated();
        if animate && animation.elapsed() >= Duration::from_millis(1000) {
            phase = phase.wrapping_add(1);
            animation = Instant::now();
        }
        if let Some(ticket) = s.progress().map(|p| p.ticket)
            && tick.elapsed() >= Duration::from_millis(90)
        {
            let _ = s.advance(ticket);
            tick = Instant::now();
        }
        term.draw(|f| grid.draw(f, s, &input, if animate { phase } else { 0 }))?;
        let wait = if s.progress().is_some() {
            Some(Duration::from_millis(90).saturating_sub(tick.elapsed()))
        } else if animate {
            Some(Duration::from_secs(1).saturating_sub(animation.elapsed()))
        } else {
            None
        };
        let Some(event) = next_event(&mut grid, touch, wait)? else {
            continue;
        };
        let result = match event {
            Event::Resize(..) => {
                grid.invalidate();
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
                let Some(key) = key(k) else { continue };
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
                MouseEventKind::Up(MouseButton::Left) if touch => {
                    grid.touch_end(m.column, m.row, s, &mut input)
                }
                MouseEventKind::ScrollUp => grid.key(s, &mut input, Key::Up),
                MouseEventKind::ScrollDown => grid.key(s, &mut input, Key::Down),
                MouseEventKind::Down(MouseButton::Left) => {
                    grid.click(grid.generation(), m.column, m.row, s, &mut input)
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
