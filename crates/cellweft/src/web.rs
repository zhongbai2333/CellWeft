//! WASM owns layout, hit targets, commands and durable state. The browser owns
//! scrolling, native keyboard composition and the accessibility tree.
use cellweft_core::{
    Document, Reject, Session, Signal,
    grid::{Event, Metrics, Surface},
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
            s.load_initial(doc)
                .map_err(|_| "本地文档不兼容，已保护原内容")?;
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
    surface: Surface,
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
            surface: Surface::default(),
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
            Ok(Signal::BeginEdit) => return Effect::Edit,
            Ok(Signal::Exit) => return Effect::Rejected,
            Ok(Signal::None) => {}
        }
        Effect::Updated
    }
}
#[wasm_bindgen]
pub fn cw_state(phase: usize) -> String {
    with(|app| serde_json::to_string(&app.s.screen(phase)).expect("serializable screen"))
}

#[wasm_bindgen]
pub fn cw_frame(cols: u16, rows: u16, min_w: u16, min_h: u16, phase: usize) -> String {
    with(|app| {
        let scene = app.surface.render(
            &app.s,
            Metrics {
                cols,
                rows,
                min_w,
                min_h,
            },
            phase,
        );
        serde_json::to_string(scene).expect("serializable grid")
    })
}

#[wasm_bindgen]
pub fn cw_frame_at(
    cols: u16,
    rows: u16,
    min_w: u16,
    min_h: u16,
    now_ms: f64,
    reduced: bool,
    scroll: Option<u32>,
) -> String {
    with(|app| {
        if let Some(row) = scroll {
            app.surface.set_scroll_row(row as usize);
        }
        let time = cellweft_core::grid::FrameTime::at(now_ms as u64).reduced(reduced);
        let scene = app.surface.render_at(
            &app.s,
            Metrics {
                cols,
                rows,
                min_w,
                min_h,
            },
            time,
        );
        serde_json::to_string(scene).expect("serializable grid")
    })
}
#[wasm_bindgen]
pub fn cw_animate(version: f64, now_ms: f64) -> String {
    with(|app| {
        let Some(metrics) = app.surface.scene().map(|s| s.viewport()) else {
            return "null".into();
        };
        let time = cellweft_core::grid::FrameTime::at(now_ms as u64);
        let patch = app.surface.animate(&app.s, version as u64, metrics, time);
        serde_json::to_string(&patch).expect("serializable damage")
    })
}
#[wasm_bindgen]
pub fn cw_event(request: &str) -> Effect {
    with(|app| {
        let Ok(event) = serde_json::from_str::<Event>(request) else {
            return Effect::Rejected;
        };
        if event.id == "key:quit" {
            return Effect::Rejected;
        }
        let result = app.surface.dispatch(&mut app.s, event);
        app.resolve(result)
    })
}

#[wasm_bindgen]
pub fn cw_step(ticket: u32) {
    with(|app| {
        let _ = app.s.advance(ticket);
    });
}
