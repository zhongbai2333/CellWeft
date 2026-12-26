//! A single application definition. All changes are in memory.
#![forbid(unsafe_code)]
use cellweft_core::{Action, Control, Field, Form};

fn settings() -> Form {
    Form::new(vec![
        Field {
            id: "indent",
            label: "首行缩进",
            control: Control::Stepper {
                value: 2,
                max: 4,
                unit: "em",
            },
        },
        Field {
            id: "bold",
            label: "标题加粗",
            control: Control::Switch(true),
        },
        Field {
            id: "toc",
            label: "正文目录",
            control: Control::Switch(true),
        },
    ])
    .expect("valid settings")
}
const TITLE: &str = "CellWeft / 样式";
const HELP: &str = "↑↓ 选择   ←→ 调整   空格 切换";

#[cfg(not(target_arch = "wasm32"))]
mod linear;

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::io::Result<()> {
    use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    let mut form = settings();
    if std::env::args().any(|arg| arg == "--linear") {
        return linear::run(&mut form, std::io::stdin().lock(), std::io::stdout().lock());
    }
    ratatui::run(|terminal| {
        loop {
            terminal.draw(|frame| {
                cellweft_ratatui::render(frame, &form, TITLE, &format!("{HELP}   q 退出"))
            })?;
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind == KeyEventKind::Release {
                continue;
            }
            let action = match key.code {
                KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Ok(());
                }
                KeyCode::Down | KeyCode::Tab => Action::Next,
                KeyCode::Up | KeyCode::BackTab => Action::Previous,
                KeyCode::Left => Action::Decrease,
                KeyCode::Right => Action::Increase,
                KeyCode::Char(' ') => Action::Toggle,
                _ => continue,
            };
            form.dispatch(action);
        }
    })
}

#[cfg(target_arch = "wasm32")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use ratzilla::{DomBackend, ratatui::Terminal};
    use std::{cell::RefCell, rc::Rc};
    use web_sys::{
        KeyboardEvent,
        wasm_bindgen::{JsCast, closure::Closure},
    };

    // The backend replaces its inner grid on resize. Keep the input target
    // outside that grid and force a repaint even if cell counts didn't change.
    let window = web_sys::window().ok_or("no window")?;
    let host = window
        .document()
        .and_then(|d| d.get_element_by_id("cellweft"))
        .ok_or("missing host")?;
    let mut terminal = Terminal::new(DomBackend::new_by_id("cellweft")?)?;
    let mut form = settings();
    let update = Rc::new(RefCell::new(
        move |action: Option<Action>| -> std::io::Result<()> {
            if let Some(action) = action {
                if !form.dispatch(action) {
                    return Ok(());
                }
            } else {
                terminal.clear()?;
            }
            terminal.draw(|frame| cellweft_ratatui::render(frame, &form, TITLE, HELP))?;
            Ok(())
        },
    ));
    update.borrow_mut()(None)?;
    let input = Rc::clone(&update);
    let keydown = Closure::<dyn FnMut(KeyboardEvent)>::new(move |key: KeyboardEvent| {
        if key.is_composing() || key.ctrl_key() || key.alt_key() || key.meta_key() {
            return;
        }
        let action = match key.key().as_str() {
            "ArrowDown" => Action::Next,
            "ArrowUp" => Action::Previous,
            "ArrowLeft" => Action::Decrease,
            "ArrowRight" => Action::Increase,
            " " => Action::Toggle,
            _ => return,
        };
        key.prevent_default();
        input.borrow_mut()(Some(action)).expect("render after input");
    });
    let resize = Closure::<dyn FnMut()>::new(move || {
        update.borrow_mut()(None).expect("render after resize");
    });
    // Single-page demo: both handlers live for the lifetime of the document.
    host.add_event_listener_with_callback("keydown", keydown.as_ref().unchecked_ref())
        .map_err(|_| "keyboard listener")?;
    keydown.forget();
    window
        .add_event_listener_with_callback("resize", resize.as_ref().unchecked_ref())
        .map_err(|_| "resize listener")?;
    resize.forget();
    Ok(())
}
