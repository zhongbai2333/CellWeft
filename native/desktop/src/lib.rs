//! egui is a window, input and accessibility adapter for the shared character
//! document. Application code never needs an egui version of a field.
#![forbid(unsafe_code)]
mod paint;
mod style;
#[cfg(test)]
mod tests;
#[cfg(test)]
use cellweft_core::grid::Metrics;

use cellweft_core::{
    Intent, Session,
    grid::{Event, Scene},
};
pub use cellweft_host::default_file;
use cellweft_host::{Effect, Host};
pub use eframe::egui;
use egui::{Context, Key, Modifiers, ViewportCommand};
use std::{path::PathBuf, time::Duration};
pub use style::install_system_font;

/// Window-local state. Only the draft and IME live outside the Rust model.
pub struct Desktop {
    host: Host,
    input: paint::Local,
    theme: Option<(usize, bool)>,
    scheduled: Option<(u32, f64)>,
    exit: bool,
    touch: Option<bool>,
    reduced_motion: bool,
}

impl Desktop {
    pub fn new(session: Session, file: Option<PathBuf>) -> Self {
        Self {
            host: Host::open(session, file),
            input: paint::Local::default(),
            theme: None,
            scheduled: None,
            exit: false,
            touch: None,
            reduced_motion: false,
        }
    }
    pub fn session(&self) -> &Session {
        self.host.session()
    }

    /// Apply a temporary host preference, e.g. a system accessibility setting.
    /// It never changes the save file. Pass false to follow the page again.
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    /// Override automatic pointer detection, including for touch kiosks.
    pub fn with_touch(mut self, touch: bool) -> Self {
        self.touch = Some(touch);
        self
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
        ctx.request_repaint_after(Duration::from_secs_f64((next - now).max(0.)));
    }

    /// Paint the current session. A true return asks the owner to close this window.
    pub fn show(&mut self, ctx: &Context) -> bool {
        let now = ctx.input(|i| i.time);
        self.tick(ctx, now);
        let prefs = self.session().preferences();
        let motion = prefs.motion && !self.reduced_motion;
        let theme = (prefs.theme, motion);
        if self.theme != Some(theme) {
            style::apply(ctx, self.session().theme(), motion);
            self.theme = Some(theme);
        }
        let touch = self
            .touch
            .unwrap_or_else(|| ctx.input(|i| i.has_touch_screen()));
        let unit = paint::GridUnit::new(self.session().appearance().text_scale, touch);
        let metrics = unit.metrics(ctx.screen_rect(), touch);
        let time =
            cellweft_core::grid::FrameTime::at((now * 1000.) as u64).reduced(self.reduced_motion);
        let view = self.session().view_token().clone();
        if self.input.scope == "main" {
            self.host.set_scroll_row(self.input.scroll_row);
        }
        let scene = self.host.window_at(metrics, time);
        let expiry = scene.flash().map(|f| f.remaining_ms).filter(|ms| *ms > 0);
        if let Some(delay) = scene.next_ms.into_iter().chain(expiry).min()
            && !ctx.input(|i| i.viewport().minimized.unwrap_or(false))
        {
            ctx.request_repaint_after(Duration::from_millis(delay.into()));
        }
        let (scope, version) = (scene.scope, scene.version);
        let presented_job = scene.task.as_ref().map(|job| job.ticket);
        let (mut commands, activation_first) = shortcuts(ctx, scene, &mut self.input);
        let response = paint::draw(ctx, scene, &mut self.input, unit);
        if let Some(action) = response {
            if activation_first {
                commands.insert(0, action);
            } else if commands.is_empty() || action.id == "key:enter" {
                commands.push(action);
            }
        }
        // TextEdit can deliver the final characters together with Enter. Apply
        // that filter before moving or accepting a result from the same frame.
        if scope == "palette"
            && !self.input.composing
            && commands
                .first()
                .is_some_and(|e| matches!(e.id.as_str(), "key:up" | "key:down" | "key:enter"))
            && scene
                .region("search")
                .is_some_and(|n| n.value != self.input.draft)
        {
            let mut filter = Event::new(version, "search");
            filter.text = Some(self.input.draft.clone());
            commands.insert(0, filter);
        }
        for (index, mut event) in commands.into_iter().enumerate() {
            if index != 0 {
                // Repeated navigation has no coordinates. Rebind each key to
                // the new selection, never to a dialog the user hasn't seen.
                if self.session().view_token() != &view {
                    break;
                }
                let next = self.host.window_at(metrics, time);
                if next.scope != scope
                    || matches!(event.id.as_str(), "stop" | "key:stop")
                        && next.task.as_ref().map(|job| job.ticket) != presented_job
                {
                    break;
                }
                event.version = next.version;
            }
            if scope == "edit" {
                event.text = Some(self.input.draft.clone());
            }
            let reveal = matches!(event.id.as_str(), "back" | "key:back")
                || event.id.starts_with("nav:")
                || matches!(
                    event.id.as_str(),
                    "key:up"
                        | "key:down"
                        | "key:left"
                        | "key:right"
                        | "key:decrease"
                        | "key:increase"
                        | "key:undo"
                        | "key:redo"
                        | "undo"
                        | "redo"
                );
            let prior_notice = self.session().status().serial;
            let result = self.host.event(event);
            self.exit |= result == Effect::Exit;
            self.input.reveal |= reveal
                || (prior_notice != self.session().status().serial
                    && self.session().status().error
                    && !self.session().errors().is_empty())
                || result == Effect::Rejected;
            ctx.request_repaint();
            if self.exit || result == Effect::Rejected {
                break;
            }
        }
        self.exit
    }
}

fn shortcuts(ctx: &Context, scene: &Scene, local: &mut paint::Local) -> (Vec<Event>, bool) {
    ctx.input_mut(|i| {
        let mut composition = local.composing;
        for e in &i.events {
            if let egui::Event::Ime(ime) = e {
                local.composing = matches!(ime,egui::ImeEvent::Preedit(s) if !s.is_empty());
                composition |= local.composing || matches!(ime, egui::ImeEvent::Commit(_));
            }
        }
        let mut commands = Vec::new();
        let mut activation_first = false;
        // consume_key removes every occurrence of a key, including repeats,
        // and loses the ordering of different keys in the same window frame.
        i.events.retain(|event| {
            // A click or Enter before Ctrl+S must take effect before saving.
            // A later click must never be rebound to a different grid.
            if matches!(
                event,
                egui::Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    ..
                } | egui::Event::Key {
                    key: Key::Enter | Key::Space,
                    pressed: true,
                    ..
                }
            ) {
                activation_first = commands.is_empty();
            }
            let egui::Event::Key {
                key,
                modifiers,
                pressed: true,
                repeat,
                ..
            } = event
            else {
                return true;
            };
            if composition {
                // The key that selects an IME candidate must not also submit
                // the surrounding editor or move focus to another field.
                return !matches!(key, Key::Enter | Key::Escape);
            }
            if matches!(key, Key::Enter | Key::Space)
                && modifiers.matches_logically(Modifiers::NONE)
                && !matches!(scene.scope, "edit" | "palette")
            {
                // Do not let a held key activate an action revealed underneath
                // it. On a route change egui still has the previous widget's
                // focus until this pass finishes. Use the model's selection.
                if *repeat
                    && (scene.scope != "main"
                        || scene
                            .region(&scene.focus)
                            .is_some_and(|n| n.role == "button"))
                {
                    return false;
                }
                if local.reveal || local.scope != scene.scope || local.page != scene.page {
                    let target = if scene.scope == "main"
                        && !scene.focus.starts_with("field:")
                        && scene
                            .region(&scene.focus)
                            .is_some_and(|n| n.intent.is_some() && !n.disabled)
                    {
                        &scene.focus
                    } else {
                        "key:enter"
                    };
                    commands.push(Event::new(scene.version, target));
                    return false;
                }
            }
            if let Some(id) = shortcut(scene, *key, *modifiers) {
                if *repeat && matches!(id, "key:stop" | "key:back" | "key:forward") {
                    return false;
                }
                commands.push(Event::new(scene.version, id));
                return false;
            }
            true
        });
        (commands, activation_first)
    })
}

fn shortcut(scene: &Scene, key: Key, mods: Modifiers) -> Option<&'static str> {
    let scope = scene.scope;
    if mods.matches_logically(Modifiers::ALT) {
        return match key {
            Key::ArrowLeft if scope != "main" || scene.can_back => Some("key:back"),
            Key::ArrowRight if scope == "main" && scene.can_forward => Some("key:forward"),
            _ => None,
        };
    }
    if (scope != "main" || scene.can_back)
        && key == Key::Escape
        && mods.matches_logically(Modifiers::NONE)
    {
        return Some("key:back");
    }
    if mods.matches_logically(Modifiers::COMMAND) {
        return match (scope, key) {
            ("main" | "edit", Key::S) => Some("key:save"),
            ("edit", Key::Enter) => Some("key:enter"),
            ("main", Key::Z) if mods.shift => Some("key:redo"),
            ("main", Key::Z) => Some("key:undo"),
            ("main", Key::Y) => Some("key:redo"),
            ("main", Key::K) => Some("key:find"),
            ("main", Key::R) => Some("key:discard"),
            _ => None,
        };
    }
    if !mods.matches_logically(Modifiers::NONE) || matches!(scope, "edit" | "panel" | "help") {
        return None;
    }
    match key {
        Key::ArrowDown => Some("key:down"),
        Key::ArrowUp => Some("key:up"),
        _ if scope != "main" => None,
        Key::Slash if mods.shift => Some("key:help"),
        Key::Slash => Some("key:find"),
        Key::F1 => Some("key:help"),
        Key::F2 => Some("key:theme"),
        Key::V => Some("key:preview"),
        Key::X if scene.task.is_some() => Some("key:stop"),
        Key::J if scene.can_manage_tasks => Some("key:tasks"),
        Key::ArrowLeft => Some("key:left"),
        Key::ArrowRight => Some("key:right"),
        Key::Minus => Some("key:decrease"),
        Key::Plus => Some("key:increase"),
        _ => None,
    }
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if !self.exit && ctx.input(|i| i.viewport().close_requested()) {
            if self.input.scope == "edit" || self.session().dialog().is_some() {
                self.input.reveal = true;
            } else {
                self.exit = self.host.send(Intent::Quit) == Effect::Exit;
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
    Desktop::new(session, file).launch(app_id)
}

impl Desktop {
    /// Open this configured host as a standalone window.
    pub fn launch(self, app_id: &str) -> eframe::Result {
        let session = self.session();
        let title = format!("{} · {}", session.title(), session.brand_name());
        let size = match session.page_layout() {
            cellweft_core::PageLayout::Workspace(_) => [1368., 840.],
            cellweft_core::PageLayout::Centered { max_width } => [
                (f32::from(max_width)
                    * paint::GridUnit::new(session.appearance().text_scale, false).cell)
                    .clamp(380., 1080.),
                780.,
            ],
            _ => [1080., 780.],
        };
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_app_id(app_id)
                .with_inner_size(size)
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
                Ok(Box::new(self))
            }),
        )
    }
}
