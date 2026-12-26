//! Native egui host. Sessions and storage are identical to the mobile hosts.
//! Use [run] for a window, or keep a [Desktop] and call [Desktop::show] in
//! an existing eframe application.
#![forbid(unsafe_code)]
mod cards;
mod dialogs;
mod style;
#[cfg(test)]
mod tests;

use cellweft_core::{Action, Control, DialogKind, Intent, Session, Value};
pub use cellweft_host::default_file;
use cellweft_host::{Effect, Host};
pub use eframe::egui;
use egui::{Context, Key, Modifiers, ViewportCommand};
use std::{path::PathBuf, time::Duration};
pub use style::install_system_font;

struct Edit {
    id: String,
    title: String,
    text: String,
    hint: String,
    numeric: bool,
    error: Option<String>,
    focus: bool,
}

impl Edit {
    fn current(session: &Session) -> Option<Self> {
        let field = session.form().current()?;
        let (text, hint, numeric) = match &field.control {
            Control::Stepper {
                value,
                min,
                max,
                unit,
            } => (value.to_string(), format!("{min} – {max} {unit}"), true),
            Control::Text { value, limit } => {
                (value.clone(), format!("最多 {limit} 个字符"), false)
            }
            _ => return None,
        };
        Some(Self {
            id: field.id.clone(),
            title: field.label.clone(),
            text,
            hint,
            numeric,
            error: None,
            focus: true,
        })
    }
}

/// Ephemeral input belongs to this adapter. Persisted values and business
/// rules only exist once, in Host. No event loop thread is needed for timers.
pub struct Desktop {
    host: Host,
    edit: Option<Edit>,
    slider: Option<(String, i32)>,
    theme: Option<(usize, bool)>,
    scheduled: Option<(u32, f64)>,
    focus_palette: bool,
    reveal: Option<String>,
    exit: bool,
}

impl Desktop {
    pub fn new(session: Session, file: Option<PathBuf>) -> Self {
        Self {
            host: Host::open(session, file),
            edit: None,
            slider: None,
            theme: None,
            scheduled: None,
            focus_palette: false,
            reveal: None,
            exit: false,
        }
    }

    pub fn session(&self) -> &Session {
        self.host.session()
    }

    fn send(&mut self, intent: Intent) {
        let palette = self
            .session()
            .dialog()
            .is_some_and(|d| d.kind == DialogKind::Palette);
        let save = matches!(intent, Intent::Save);
        let jump = matches!(intent, Intent::Undo | Intent::Redo)
            || matches!(intent, Intent::Pick { .. }) && palette;
        match self.host.send(intent) {
            Effect::Edit => self.edit = Edit::current(self.host.session()),
            Effect::Exit => self.exit = true,
            _ => {}
        }
        self.focus_palette = !palette
            && self
                .session()
                .dialog()
                .is_some_and(|d| d.kind == DialogKind::Palette);
        if (jump || save && !self.session().errors().is_empty())
            && self.session().dialog().is_none()
        {
            self.reveal = self.session().form().focus_id().map(str::to_owned);
        }
    }

    fn submit(&mut self) {
        let Some(edit) = self.edit.as_mut() else {
            return;
        };
        let value = if edit.numeric {
            match edit.text.trim().parse() {
                Ok(n) => Value::Number(n),
                Err(_) => {
                    edit.error = Some("请输入整数".to_owned());
                    edit.focus = true;
                    return;
                }
            }
        } else {
            Value::Text(edit.text.clone())
        };
        if self.host.send(Intent::on(&edit.id, Action::Set(value))) == Effect::Rejected {
            edit.error = Some(self.host.session().notice().text.clone());
            edit.focus = true;
        } else {
            self.edit = None;
        }
    }

    fn tick(&mut self, ctx: &Context, now: f64) {
        let Some(ticket) = self.session().progress().map(|p| p.ticket) else {
            self.scheduled = None;
            return;
        };
        let deadline = match self.scheduled {
            Some((current, deadline)) if ticket == current => deadline,
            _ => now + 0.09,
        };
        let next = if now >= deadline {
            self.host.tick(ticket);
            now + 0.09
        } else {
            deadline
        };
        self.scheduled = Some((ticket, next));
        ctx.request_repaint_after(Duration::from_secs_f64((next - now).max(0.0)));
    }

    /// Paint one frame. Returns true once a close request has been confirmed.
    /// An embedding application remains in control of its viewport lifetime.
    pub fn show(&mut self, ctx: &Context) -> bool {
        let now = ctx.input(|i| i.time);
        self.tick(ctx, now);
        let p = self.host.session().preferences();
        let theme = (p.theme, p.motion);
        if self.theme != Some(theme) {
            style::apply(ctx, self.session().theme(), p.motion);
            self.theme = Some(theme);
        }
        let modal = self.edit.is_some() || self.session().dialog().is_some();
        let command = if !modal { shortcut(ctx) } else { None };
        let frame = if self.session().animated() && p.motion && p.art {
            ctx.request_repaint_after(Duration::from_millis(450));
            (now * 2.) as usize
        } else {
            0
        };
        let screen = self.host.session().screen(frame);
        let clicked = cards::draw(
            ctx,
            &screen,
            &mut self.slider,
            self.reveal.take().as_deref(),
            modal,
        );
        if let Some(edit) = self.edit.as_mut() {
            match dialogs::editor(ctx, edit, screen.theme) {
                dialogs::Answer::Apply => self.submit(),
                dialogs::Answer::Cancel => self.edit = None,
                dialogs::Answer::None => return self.exit,
            }
        } else if let Some(dialog) = screen.dialog {
            let focus = std::mem::take(&mut self.focus_palette);
            if let Some(intent) = dialogs::dialog(ctx, dialog, screen.theme, focus) {
                self.send(intent);
            } else {
                return self.exit;
            }
        } else if let Some(intent) = command.or(clicked) {
            self.send(intent);
        } else {
            return self.exit;
        }
        ctx.request_repaint();
        self.exit
    }
}

fn shortcut(ctx: &Context) -> Option<Intent> {
    ctx.input_mut(|i| {
        let mut redo = Modifiers::COMMAND;
        redo.shift = true;
        for (mods, key, action) in [
            (redo, Key::Z, Intent::Redo),
            (Modifiers::COMMAND, Key::S, Intent::Save),
            (Modifiers::COMMAND, Key::Z, Intent::Undo),
            (Modifiers::COMMAND, Key::Y, Intent::Redo),
            (Modifiers::COMMAND, Key::K, Intent::Palette),
            (Modifiers::NONE, Key::Slash, Intent::Palette),
            (Modifiers::NONE, Key::F1, Intent::Help),
            (Modifiers::NONE, Key::F2, Intent::CycleTheme),
        ] {
            if i.consume_key(mods, key) {
                return Some(action);
            }
        }
        None
    })
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if !self.exit && ctx.input(|i| i.viewport().close_requested()) {
            if self.edit.is_none() && self.session().dialog().is_none() {
                self.send(Intent::Quit);
            }
            if !self.exit {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }
        if self.show(ctx) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
}

/// Run a standalone native window. Pass None for a volatile session.
pub fn run(session: Session, file: Option<PathBuf>) -> eframe::Result {
    run_with_app_id(session, file, "dev.cellweft.desktop")
}

/// Run a packaged application with its own stable desktop identity.
/// Use the same identifier as the application bundle and Wayland desktop file.
pub fn run_with_app_id(session: Session, file: Option<PathBuf>, app_id: &str) -> eframe::Result {
    let title = format!("{} · {}", session.title(), session.brand_name());
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id(app_id)
            .with_inner_size([980., 750.])
            .with_min_inner_size([380., 390.])
            .with_icon(style::icon()),
        ..Default::default()
    };
    eframe::run_native(
        &title,
        options,
        Box::new(move |cc| {
            if install_system_font(&cc.egui_ctx).is_none() {
                eprintln!(
                    "CellWeft: set CELLWEFT_FONT to a local Chinese .ttf, .otf or .ttc file."
                );
            }
            Ok(Box::new(Desktop::new(session, file)))
        }),
    )
}
