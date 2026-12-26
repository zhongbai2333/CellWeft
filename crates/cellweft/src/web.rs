//! Browser bridge. JavaScript owns native DOM input, composition and focus.
//! A single Session backs both the semantic form and the optional character view.
use crate::{
    Document, Intent, Motion, Reject, Session, Signal,
    grid::{Grid, Input, Key},
};
use ratzilla::{
    DomBackend,
    ratatui::{Terminal, TerminalOptions, Viewport, backend::Backend, layout::Rect},
};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;
use web_sys::Storage;

const MAX_BYTES: usize = 4 * 1024 * 1024;
struct Local {
    storage: Storage,
    key: String,
    expected: Option<String>,
}

impl Local {
    fn open(s: &mut Session) -> Result<Self, &'static str> {
        let storage = web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .ok_or("浏览器不允许访问本地存储")?;
        let key = format!("cellweft.{}.v1", s.id());
        let expected = storage.get_item(&key).map_err(|_| "本地存储读取失败")?;
        if let Some(raw) = &expected {
            if raw.len() > MAX_BYTES {
                return Err("本地文档过大，已保护原内容");
            }
            let doc = serde_json::from_str(raw).map_err(|_| "本地文档损坏，已保护原内容")?;
            s.load(doc).map_err(|_| "本地文档不兼容，已保护原内容")?;
        }
        Ok(Self {
            storage,
            key,
            expected,
        })
    }
    fn write(&mut self, doc: &Document) -> Result<(), &'static str> {
        let raw = serde_json::to_string(doc).map_err(|_| "文档无法编码")?;
        if raw.len() > MAX_BYTES {
            return Err("文档超过 4 MiB");
        }
        if self
            .storage
            .get_item(&self.key)
            .map_err(|_| "无法读取本地存储")?
            != self.expected
        {
            return Err("其他页面已修改本地文档，请保留草稿后重新载入");
        }
        self.storage
            .set_item(&self.key, &raw)
            .map_err(|_| "浏览器拒绝写入或本地空间不足")?;
        self.expected = Some(raw);
        Ok(())
    }
}

struct Client {
    s: Session,
    local: Result<Local, &'static str>,
    grid: Grid,
    input: Input,
    terminal: Option<Terminal<DomBackend>>,
}

thread_local! {
    static APP: RefCell<Option<Client>> = const { RefCell::new(None) };
}
pub fn install(mut s: Session) {
    let local = Local::open(&mut s);
    if let Err(message) = &local {
        s.notify(*message, true);
    }
    APP.with_borrow_mut(|app| {
        *app = Some(Client {
            s,
            local,
            grid: Grid::embedded(),
            input: Input::default(),
            terminal: None,
        })
    });
}

fn with<T>(f: impl FnOnce(&mut Client) -> T) -> T {
    APP.with_borrow_mut(|app| f(app.as_mut().expect("call cellweft::run from main")))
}

#[wasm_bindgen]
pub enum Effect {
    Updated,
    Edit,
    Rejected,
}

impl Client {
    fn resolve(&mut self, result: Result<Signal, Reject>) -> Effect {
        match result {
            Err(error) => {
                if error != Reject::Stale && self.s.notice().text != error.message() {
                    self.s.notify(error.message(), true);
                }
                return Effect::Rejected;
            }
            Ok(Signal::Store(doc)) => {
                let saved = self
                    .local
                    .as_mut()
                    .map_err(|e| *e)
                    .and_then(|local| local.write(&doc))
                    .and_then(|()| self.s.stored(doc).map_err(Reject::message));
                if let Err(error) = saved {
                    self.s.notify(format!("保存失败。{error}"), true);
                    return Effect::Rejected;
                }
            }
            Ok(Signal::BeginEdit | Signal::None) if self.input.editing().is_some() => {
                // DOM owns the uncommitted string, including pending IME candidates.
                self.input = Input::default();
                return Effect::Edit;
            }
            Ok(Signal::Exit) => return Effect::Rejected,
            _ => {}
        }
        Effect::Updated
    }
}

#[wasm_bindgen]
pub fn cw_state(phase: usize) -> String {
    with(|app| serde_json::to_string(&app.s.screen(phase)).expect("serializable screen"))
}

#[wasm_bindgen]
pub fn cw_send(request: &str) -> Effect {
    with(|app| {
        let Ok(intent) = serde_json::from_str::<Intent>(request) else {
            app.s.notify("无法识别该操作", true);
            return Effect::Rejected;
        };
        if matches!(intent, Intent::Quit) {
            return Effect::Rejected;
        }
        let result = app.input.issue(&mut app.s, intent);
        app.resolve(result)
    })
}

#[wasm_bindgen]
pub fn cw_step(ticket: u32) {
    with(|app| {
        if let Err(err) = app.s.advance(ticket)
            && err != Reject::Stale
        {
            let _ = app
                .s
                .report(ticket, crate::Update::Failed(err.message().into()));
        }
    });
}

#[wasm_bindgen]
pub fn cw_art(phase: usize) -> String {
    with(|app| app.s.art_frame(phase).to_owned())
}

#[wasm_bindgen]
pub fn cw_detach() {
    with(|app| {
        app.grid.invalidate();
        app.terminal = None;
    });
}

#[wasm_bindgen]
pub fn cw_paint(phase: usize) -> Result<u32, JsValue> {
    with(|app| {
        if app.terminal.is_none() {
            let mut backend = DomBackend::new_by_id("cells").map_err(|e| e.to_string())?;
            // DomBackend::size estimates the whole browser window. Its actual
            // cells are measured within this container. Pin the viewport to
            // that measurement and recreate on resize so the two never diverge.
            let size = backend
                .window_size()
                .map_err(|e| e.to_string())?
                .columns_rows;
            if size.width < 24 || size.height < 6 || size.area() > 32_000 {
                return Err(JsValue::from_str("窗口尺寸不适合字符视图"));
            }
            let viewport = Viewport::Fixed(Rect::new(0, 0, size.width, size.height));
            app.terminal = Some(
                Terminal::with_options(backend, TerminalOptions { viewport })
                    .map_err(|e| e.to_string())?,
            );
        }
        app.terminal
            .as_mut()
            .unwrap()
            .draw(|frame| app.grid.draw(frame, &app.s, &app.input, phase))
            .map_err(|e| e.to_string())?;
        Ok(app.grid.generation() as u32)
    })
}

#[wasm_bindgen]
pub fn cw_key(name: &str) -> Effect {
    let key = match name {
        "ArrowUp" => Key::Up,
        "ArrowDown" => Key::Down,
        "ArrowLeft" => Key::Move(Motion::Left, false),
        "ArrowRight" => Key::Move(Motion::Right, false),
        "Enter" => Key::Enter,
        "F2" => Key::F2,
        " " | "-" | "+" | "?" | "/" | "x" => Key::Char(name.chars().next().unwrap()),
        _ => return Effect::Rejected,
    };
    with(|app| {
        let result = app.input.key(&mut app.s, key);
        app.resolve(result)
    })
}

#[wasm_bindgen]
pub fn cw_click(version: u32, col: u16, row: u16) -> Effect {
    with(|app| {
        let result = app
            .grid
            .click(u64::from(version), col, row, &mut app.s, &mut app.input);
        app.resolve(result)
    })
}
