//! In-process bindings for SwiftUI and Compose. A handle is local to the
//! calling thread. Borrowed snapshots and Rust closures never cross the ABI.
#![deny(unsafe_op_in_unsafe_fn)]
use cellweft_core::{
    Intent, Session, Ticket,
    grid::{Event, FrameTime, Metrics, Scene},
};
use cellweft_host::{Effect, Host};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::HashMap,
    ffi::{CStr, CString, c_char},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

pub const API: u16 = 1;
pub type Factory = fn(&str) -> Option<Session>;

#[derive(Deserialize)]
struct Request {
    api: u16,
    #[serde(flatten)]
    operation: Operation,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Operation {
    Open {
        app: String,
        directory: Option<PathBuf>,
    },
    Read {
        handle: u64,
    },
    Frame {
        handle: u64,
        metrics: Metrics,
        #[serde(default)]
        phase: usize,
        now_ms: Option<u64>,
        scroll_row: Option<usize>,
        #[serde(default)]
        reduced: bool,
        event: Option<Event>,
        ticket: Option<Ticket>,
    },
    Animate {
        handle: u64,
        metrics: Metrics,
        version: u64,
        now_ms: u64,
    },
    Send {
        handle: u64,
        intent: Intent,
    },
    Tick {
        handle: u64,
        ticket: Ticket,
    },
    Close {
        handle: u64,
    },
}

#[derive(Serialize)]
struct Reply<'a> {
    api: u16,
    handle: u64,
    effect: Effect,
    screen: cellweft_core::Screen<'a>,
}

#[derive(Serialize)]
struct Painted<'a> {
    api: u16,
    handle: u64,
    effect: Effect,
    scene: &'a Scene,
    #[serde(skip_serializing_if = "Option::is_none")]
    fade: Option<&'a cellweft_core::grid::WindowFade>,
}

static NEXT: AtomicU64 = AtomicU64::new(1);

// Identifiers must remain positive on hosts with signed 64-bit integers.
// No session state is shared across threads, only the counter is global.
fn allocate_handle(next: &AtomicU64) -> Result<u64, &'static str> {
    let mut id = next.load(Ordering::Relaxed);
    while id < i64::MAX as u64 {
        match next.compare_exchange_weak(id, id + 1, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(previous) => return Ok(previous),
            Err(current) => id = current,
        }
    }
    Err("会话数量超出限制")
}

#[test]
fn exhausted_handles_never_wrap_or_reuse_an_identifier() {
    let last = i64::MAX as u64 - 1;
    let next = AtomicU64::new(last);
    assert_eq!(allocate_handle(&next), Ok(last));
    assert!(allocate_handle(&next).is_err());
    assert!(allocate_handle(&next).is_err());
    assert_eq!(next.load(Ordering::Relaxed), last + 1);
}

thread_local! {
    static SESSIONS: RefCell<HashMap<u64,Host>> = RefCell::new(HashMap::new());
}

fn run(text: &str, factory: Factory) -> Result<String, &'static str> {
    if text.len() > 1024 * 1024 {
        return Err("请求内容过长");
    }
    let request: Request = serde_json::from_str(text).map_err(|_| "无法识别请求")?;
    if request.api != API {
        return Err("请使用匹配版本的 CellWeft 组件和运行库");
    }
    SESSIONS.with(|sessions| {
        let mut sessions = sessions
            .try_borrow_mut()
            .map_err(|_| "请等待本次操作完成")?;
        let missing = "会话已关闭或不在原始界面线程";
        let (handle, effect) = match request.operation {
            Operation::Open { app, directory } => {
                let session = factory(&app).ok_or("未注册该页面")?;
                let path = match directory {
                    None => None,
                    Some(home) if home.is_absolute() => {
                        Some(home.join(format!("{}.json", session.id())))
                    }
                    Some(_) => return Err("存储目录需要绝对路径"),
                };
                let handle = allocate_handle(&NEXT)?;
                sessions.insert(handle, Host::open(session, path));
                (handle, Effect::Updated)
            }
            Operation::Read { handle } => (handle, Effect::Updated),
            Operation::Animate {
                handle,
                metrics,
                version,
                now_ms,
            } => {
                let host = sessions.get_mut(&handle).ok_or(missing)?;
                let damage = host.animate(version, metrics, FrameTime::at(now_ms));
                #[derive(Serialize)]
                struct Changes<'a> {
                    api: u16,
                    handle: u64,
                    damage: Option<cellweft_core::grid::Damage<'a>>,
                }
                return serde_json::to_string(&Changes {
                    api: API,
                    handle,
                    damage,
                })
                .map_err(|_| "动画数据无法编码");
            }
            Operation::Frame {
                handle,
                metrics,
                phase,
                now_ms,
                scroll_row,
                reduced,
                event,
                ticket,
            } => {
                let host = sessions.get_mut(&handle).ok_or(missing)?;
                if let Some(row) = scroll_row {
                    host.set_scroll_row(row);
                }
                let effect = match (event, ticket) {
                    (Some(input), None) => host.event_at(metrics, input),
                    (None, Some(ticket)) => host.tick(ticket),
                    (None, None) => Effect::Updated,
                    _ => return Err("不能在同一帧同时提交输入和任务"),
                };
                let scene = match now_ms {
                    Some(ms) => host.window_at(metrics, FrameTime::at(ms).reduced(reduced)),
                    None => host.render(metrics, phase),
                };
                return serde_json::to_string(&Painted {
                    api: API,
                    handle,
                    effect,
                    scene,
                    fade: scene.window_fade(),
                })
                .map_err(|_| "无法生成字符界面");
            }
            Operation::Send { handle, intent } => (
                handle,
                sessions.get_mut(&handle).ok_or(missing)?.send(intent),
            ),
            Operation::Tick { handle, ticket } => (
                handle,
                sessions.get_mut(&handle).ok_or(missing)?.tick(ticket),
            ),
            Operation::Close { handle } => {
                sessions.remove(&handle).ok_or(missing)?;
                return Ok(
                    serde_json::json!({"api":API,"handle":handle,"effect":"closed"}).to_string(),
                );
            }
        };
        let ui = sessions.get(&handle).ok_or(missing)?.session();
        serde_json::to_string(&Reply {
            api: API,
            handle,
            effect,
            screen: ui.screen(0),
        })
        .map_err(|_| "无法生成界面快照")
    })
}

fn error(reason: &str) -> String {
    serde_json::json!({"api":API,"error":reason}).to_string()
}

/// The request originates inside the app, never expose this interface over a network.
/// Applications own the choice of the private storage directory in 'open'.
pub fn exchange(text: &str, factory: Factory) -> String {
    std::panic::catch_unwind(|| run(text, factory))
        .unwrap_or(Err("页面处理失败"))
        .unwrap_or_else(error)
}

/// # Safety
/// Input must be null or a valid null-terminated string for the duration of the call.
/// Return the resulting owned string exactly once to free_reply.
#[doc(hidden)]
pub unsafe fn c_exchange(input: *const c_char, factory: Factory) -> *mut c_char {
    let result = if input.is_null() {
        error("请求为空")
    } else {
        // SAFETY: the app's withCString scope covers this synchronous call.
        match unsafe { CStr::from_ptr(input) }.to_str() {
            Ok(s) => exchange(s, factory),
            Err(_) => error("请求需要 UTF-8 文本"),
        }
    };
    CString::new(result).map_or(std::ptr::null_mut(), CString::into_raw)
}

/// # Safety
/// The pointer must be null or an unchanged, not-yet-freed reply from c_exchange.
#[doc(hidden)]
pub unsafe fn free_reply(output: *mut c_char) {
    if !output.is_null() {
        // SAFETY: this is the allocation returned by CString::into_raw above.
        drop(unsafe { CString::from_raw(output) });
    }
}

#[cfg(target_os = "android")]
#[doc(hidden)]
pub use jni;

#[cfg(target_os = "android")]
#[doc(hidden)]
pub fn android_exchange(
    mut env: jni::JNIEnv<'_>,
    input: jni::objects::JString<'_>,
    factory: Factory,
) -> jni::sys::jstring {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // Converting a Java String through UTF-16 preserves non-BMP graphemes.
        let request: String = match env.get_string(&input) {
            Ok(s) => s.into(),
            Err(_) => return std::ptr::null_mut(),
        };
        env.new_string(exchange(&request, factory))
            .map_or(std::ptr::null_mut(), |s| s.into_raw())
    }));
    result.unwrap_or(std::ptr::null_mut())
}

/// Expose one application factory to each supported mobile ABI.
#[macro_export]
macro_rules! export {
    ($factory:path) => {
        /// # Safety
        /// Pass a valid, null-terminated input pointer. Release the returned string once.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn cellweft_exchange(
            input: *const std::ffi::c_char,
        ) -> *mut std::ffi::c_char {
            // SAFETY: input lifetime is part of the exported function contract.
            unsafe { $crate::c_exchange(input, $factory) }
        }
        /// # Safety
        /// Pass only a live reply returned by cellweft_exchange, or null.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn cellweft_free(output: *mut std::ffi::c_char) {
            // SAFETY: caller owns the string and transfers it back exactly once.
            unsafe { $crate::free_reply(output) }
        }
        #[cfg(target_os = "android")]
        #[unsafe(no_mangle)]
        pub extern "system" fn Java_dev_cellweft_ui_NativeBridge_exchange(
            env: $crate::jni::JNIEnv<'_>,
            _this: $crate::jni::objects::JObject<'_>,
            input: $crate::jni::objects::JString<'_>,
        ) -> $crate::jni::sys::jstring {
            $crate::android_exchange(env, input, $factory)
        }
    };
}
