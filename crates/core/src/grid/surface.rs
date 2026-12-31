//! Shared event routing for scrollable TUI hosts. Only an identifier from the
//! currently presented layout, or a known keyboard command, is accepted.
use super::{FrameTime, Metrics, Scene};
use crate::{Action, Control, Intent, Reject, Session, Signal, Value};
use serde::Deserialize;
mod focus;
pub use focus::Arrow;

#[derive(Debug, Clone, Deserialize)]
pub struct Event {
    pub version: u64,
    pub id: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub number: Option<i32>,
}
impl Event {
    pub fn new(version: u64, id: impl Into<String>) -> Self {
        Self {
            version,
            id: id.into(),
            text: None,
            number: None,
        }
    }
}

#[derive(PartialEq)]
enum Presentation {
    Document,
    Terminal,
    Window,
}

/// A viewport is private to one host. Native IME composition and selection
/// never round trip through the model, only confirmed input does.
#[derive(Default)]
pub struct Surface {
    scroll: Option<usize>,
    // Preferred column and the revision reached by the last vertical move.
    column: Option<(u16, u64)>,
    #[cfg(feature = "overlays")]
    flash: super::overlays::FlashClock,
    current: Option<Scene>,
    // Invalidation can drop the scene during IME input. Keep the owner until
    // the next render so a resize preserves the editor, a new document does not.
    owner: Option<crate::SessionToken>,
    editing: Option<String>,
    opener: Option<String>,
    version: u64,
}
impl Surface {
    /// First visible body row, in cells, captured before opening a modal.
    /// A host without a scroll offset can omit this and follow form focus.
    pub fn set_scroll_row(&mut self, row: usize) {
        self.scroll = Some(row);
    }
    pub fn render(&mut self, s: &Session, metrics: Metrics, phase: usize) -> &Scene {
        self.show(
            s,
            metrics,
            FrameTime::snapshot(phase),
            Presentation::Document,
        )
    }
    /// Retain a complete scrollable document across animation ticks.
    pub fn render_at(&mut self, s: &Session, metrics: Metrics, time: FrameTime) -> &Scene {
        self.show(s, metrics, time, Presentation::Document)
    }
    /// Local windows share a bounded outgoing display list and a paint clock.
    /// Remote hosts should use render_at and retain their own pixels instead.
    pub fn window_at(&mut self, s: &Session, metrics: Metrics, time: FrameTime) -> &Scene {
        self.show(s, metrics, time, Presentation::Window)
    }
    /// As render_at, with terminal-only toolbars.
    pub fn terminal_at(&mut self, s: &Session, metrics: Metrics, time: FrameTime) -> &Scene {
        self.show(s, metrics, time, Presentation::Terminal)
    }
    /// The snapshot equivalent of terminal_at, retaining the same key map.
    pub fn terminal(&mut self, s: &Session, metrics: Metrics, phase: usize) -> &Scene {
        self.terminal_at(s, metrics, FrameTime::snapshot(phase))
    }
    /// Explicitly invalidate external presentation data without changing the draft.
    pub fn invalidate(&mut self) {
        self.current = None;
        self.column = None;
    }
    fn show(
        &mut self,
        s: &Session,
        metrics: Metrics,
        time: FrameTime,
        presentation: Presentation,
    ) -> &Scene {
        let tty = presentation == Presentation::Terminal;
        let window = presentation == Presentation::Window;
        if let Some((_, revision)) = self.column
            && (revision != s.revision()
                || self.current.as_ref().is_none_or(|old| {
                    old.metrics != metrics.normalized() || &old.identity != s.view_token()
                }))
        {
            self.column = None;
        }
        #[cfg(feature = "motion")]
        let mut outgoing = None;
        if self.owner.as_ref() != Some(s.view_token()) {
            self.owner = Some(s.view_token().clone());
            #[cfg(feature = "motion")]
            {
                outgoing = self.current.take();
            }
            #[cfg(not(feature = "motion"))]
            {
                self.current = None;
            }
            self.editing = None;
            self.opener = None;
        }
        if self.editing.as_deref() != s.form().focus_id() || s.dialog().is_some() {
            self.editing = None;
        }
        let editing = self.editing.is_some();
        if !time.is_snapshot()
            && self.current.as_ref().is_some_and(|old| {
                (old.transition().is_none() || window == old.window_fade().is_some())
                    && old.reusable(s, metrics, time, tty, editing)
            })
        {
            let doc = self.current.as_mut().unwrap();
            doc.advance(time);
            #[cfg(feature = "overlays")]
            self.flash.expire(doc, s, time.millis);
            return doc;
        }
        let previous = self.current.as_ref().filter(|old| !old.clock.is_snapshot());
        let mut doc = Scene::build(s, metrics, time, tty, editing, previous, self.scroll);
        // A new owner, navigation or invalidation never restarts an entrance.
        // A terminal can repaint a live page while it is still arriving.
        #[cfg(feature = "motion")]
        if !window {
            doc.present_entrance(s, self.version == 0, previous);
        }
        #[cfg(feature = "overlays")]
        self.flash.present(&mut doc, s, time.millis, self.scroll);
        // Dismissing a toolbar dialog returns to its trigger. Following a
        // search result deliberately moves focus to the chosen field instead.
        if doc.scope == "main"
            && let Some(id) = self.opener.take()
        {
            if doc.region(&id).is_some_and(|n| !n.disabled) {
                doc.focus = id;
            } else if id == "preview:open" && doc.region("preview").is_some() {
                doc.focus = "preview".into();
            }
        }
        if self.current.as_ref().is_none_or(|old| {
            // Never mask a new draft or explicit refresh with a simultaneous
            // progress tick. Live widgets may also rebind a target on a tick.
            old.revision != doc.revision
                || old.metrics != doc.metrics
                || old.scope != doc.scope
                || old.terminal_host != tty
                || old.nodes.len() != doc.nodes.len()
                || old.nodes.iter().zip(&doc.nodes).any(|(a, b)| {
                    if a.intent.is_some() || b.intent.is_some() {
                        a != b
                    } else {
                        a.id != b.id || a.rect != b.rect || a.role != b.role
                    }
                })
        }) {
            self.version = self.version.wrapping_add(1);
        }
        #[cfg(feature = "motion")]
        if let Some(source) = outgoing.as_ref().or(previous)
            && let Some(settings) = &s.transitions
        {
            doc.cue(source, settings.0);
            if window {
                doc.capture_window(source, self.scroll);
            }
        }
        doc.version = self.version;
        self.current.insert(doc)
    }

    /// A patch must refer to exactly the scene presented by this host.
    /// Missing or stale snapshots require a full render instead.
    pub fn animate(
        &mut self,
        s: &Session,
        version: u64,
        metrics: Metrics,
        time: FrameTime,
    ) -> Option<super::Damage<'_>> {
        let scene = self.current.as_mut()?;
        if scene.version != version
            || !scene.reusable(s, metrics, time, false, self.editing.is_some())
        {
            return None;
        }
        scene.advance(time);
        Some(scene.damage())
    }
    pub fn scene(&self) -> Option<&Scene> {
        self.current.as_ref()
    }

    /// Ignore stale gestures, even when their coordinates would hit a new
    /// button. Animation-only redraws keep their version.
    pub fn dispatch(&mut self, s: &mut Session, e: Event) -> Result<Signal, Reject> {
        let scope = self.current.as_ref().map(|doc| doc.scope);
        let trigger = matches!(
            e.id.as_str(),
            "find" | "preview" | "preview:open" | "help" | "discard" | "tasks"
        )
        .then(|| e.id.clone());
        let dismissal = matches!(e.id.as_str(), "back" | "key:back" | "cancel")
            || (scope == Some("discard") && e.id == "pick:0");
        let result = self.route(s, e);
        if result.is_ok() {
            if scope == Some("main") && s.dialog().is_some() {
                self.opener = trigger;
            } else if !dismissal && s.dialog().is_none() {
                self.opener = None;
            }
        }
        if let Err(error) = &result
            && *error != Reject::Stale
            && s.notice().text != error.message()
        {
            s.notify(error.message(), true);
        }
        result
    }
    fn route(&mut self, s: &mut Session, e: Event) -> Result<Signal, Reject> {
        let scene = self.current.as_ref().ok_or(Reject::Stale)?;
        if &scene.identity != s.view_token()
            || scene.version != e.version
            || scene.revision != s.revision()
        {
            return Err(Reject::Stale);
        }
        if let Some(id) = self.editing.as_deref() {
            if matches!(e.id.as_str(), "cancel" | "key:back") {
                self.editing = None;
                s.notify("已取消本次输入", false);
                return Ok(Signal::None);
            }
            if !matches!(e.id.as_str(), "commit" | "key:enter" | "key:save") {
                return Err(Reject::Blocked);
            }
            let text = e.text.ok_or(Reject::Unsupported)?;
            let value = match &s.form().get(id).ok_or(Reject::Missing)?.control {
                Control::Stepper { .. } => {
                    Value::Number(text.trim().parse().map_err(|_| Reject::Integer)?)
                }
                Control::Text { .. } => Value::Text(text),
                _ => return Err(Reject::Unsupported),
            };
            if e.id == "key:save" {
                s.send(Intent::on(id, Action::Set(value)))?;
                self.editing = None;
                return s.send(Intent::Save);
            }
            let result = s.submit(id, value)?;
            self.editing = None;
            return Ok(result);
        }
        let intent = match e.id.as_str() {
            "key:focus" => {
                let id = e.text.as_deref().ok_or(Reject::Missing)?;
                let node = scene.region(id).ok_or(Reject::Stale)?;
                let Some(Intent::Field {
                    id: Some(target), ..
                }) = &node.intent
                else {
                    return Err(Reject::Unsupported);
                };
                Intent::on(target, Action::Focus)
            }
            "key:up" | "key:down" | "key:left" | "key:right" => {
                let (arrow, fallback) = match e.id.as_str() {
                    "key:up" => (Arrow::Up, Action::Previous),
                    "key:down" => (Arrow::Down, Action::Next),
                    "key:left" => (Arrow::Left, Action::Decrease),
                    _ => (Arrow::Right, Action::Increase),
                };
                if self.move_focus(s, arrow)? {
                    return Ok(Signal::None);
                }
                fallback.into()
            }
            "key:decrease" => Action::Decrease.into(),
            "key:increase" => Action::Increase.into(),
            "key:enter" => Action::Activate.into(),
            "key:back" => Intent::Back,
            "key:forward" => Intent::Forward,
            "key:tasks" => Intent::Tasks,
            "key:quit" => Intent::Quit,
            "key:theme" => Intent::CycleTheme,
            "key:find" => Intent::Palette,
            "key:help" => Intent::Help,
            "key:preview" => Intent::Panel,
            "key:discard" => Intent::Discard,
            "key:undo" => Intent::Undo,
            "key:redo" => Intent::Redo,
            "key:save" => Intent::Save,
            "key:stop" => Intent::CancelTask,
            "search" if scene.scope == "palette" => Intent::Filter {
                query: e.text.ok_or(Reject::Unsupported)?,
            },
            id => {
                let r = scene.region(id).ok_or(Reject::Stale)?;
                if r.disabled {
                    return Err(Reject::Disabled);
                }
                let mut intent = r.intent.clone().ok_or(Reject::Unsupported)?;
                if let Some([lo, _, hi]) = r.range
                    && let Intent::Field { action, .. } = &mut intent
                {
                    let value = e.number.ok_or(Reject::Integer)?;
                    if !(lo..=hi).contains(&value) {
                        return Err(Reject::Limit);
                    }
                    *action = Action::Set(Value::Number(value));
                }
                intent
            }
        };
        let result = s.send(intent)?;
        if result == Signal::BeginEdit {
            self.editing = s.form().focus_id().map(str::to_owned);
        }
        Ok(result)
    }
}
