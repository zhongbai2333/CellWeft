//! Shared local storage and character UI dispatch, independent of any window or terminal.
#![forbid(unsafe_code)]
#![cfg(not(target_arch = "wasm32"))]

pub mod storage;
use cellweft_core::{
    Intent, Reject, Session, Signal, TaskToken, Ticket, Update,
    grid::{Event, Metrics, Scene, Surface},
};
use serde::Serialize;
use std::{env, io, path::PathBuf};
use storage::Store;

/// Only temporary edit buffers and focus live outside the Rust session.
pub struct Host {
    session: Session,
    store: Store,
    surface: Surface,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Updated,
    Edit,
    Rejected,
    Exit,
}

impl Host {
    /// Supply an application-specific file or None for a volatile session.
    pub fn open(mut session: Session, path: Option<PathBuf>) -> Self {
        let store = path.map_or_else(Store::default, |p| Store::open(p, &mut session));
        Self {
            session,
            store,
            surface: Surface::default(),
        }
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn send(&mut self, intent: impl Into<Intent>) -> Effect {
        let result = self.session.send(intent);
        self.resolve(result)
    }

    pub fn set_scroll_row(&mut self, row: usize) {
        self.surface.set_scroll_row(row);
    }
    pub fn render(&mut self, metrics: Metrics, phase: usize) -> &Scene {
        self.surface.render(&self.session, metrics, phase)
    }

    /// Timed hosts retain the scene and only sample layers whose deadlines elapsed.
    pub fn render_at(&mut self, metrics: Metrics, time: cellweft_core::grid::FrameTime) -> &Scene {
        self.surface.render_at(&self.session, metrics, time)
    }
    /// Local window presentation. Alpha and viewport clipping are sampled by
    /// the same monotonic clock on desktop and both mobile platforms.
    pub fn window_at(&mut self, metrics: Metrics, time: cellweft_core::grid::FrameTime) -> &Scene {
        self.surface.window_at(&self.session, metrics, time)
    }
    pub fn animate(
        &mut self,
        version: u64,
        metrics: Metrics,
        time: cellweft_core::grid::FrameTime,
    ) -> Option<cellweft_core::grid::Damage<'_>> {
        self.surface.animate(&self.session, version, metrics, time)
    }
    pub fn event(&mut self, event: Event) -> Effect {
        let result = self.surface.dispatch(&mut self.session, event);
        self.resolve(result)
    }

    /// Some hosts batch layout changes and input in a single transport call.
    /// Never apply a gesture to a different grid than the one it was taken on.
    pub fn event_at(&mut self, metrics: Metrics, event: Event) -> Effect {
        if self
            .surface
            .scene()
            .is_none_or(|scene| !scene.matches_viewport(metrics))
        {
            return Effect::Rejected;
        }
        self.event(event)
    }

    fn resolve(&mut self, result: Result<Signal, Reject>) -> Effect {
        match result {
            Err(_) => Effect::Rejected,
            Ok(Signal::BeginEdit) => Effect::Edit,
            Ok(Signal::Exit) => Effect::Exit,
            Ok(signal @ Signal::Store(_)) => {
                self.store.handle(&mut self.session, signal);
                if self.session.notice().error {
                    Effect::Rejected
                } else {
                    Effect::Updated
                }
            }
            Ok(Signal::None) => Effect::Updated,
        }
    }

    /// Invalidate derived views after an external data change.
    pub fn refresh_view(&mut self) {
        self.session.refresh_view();
    }

    /// Enqueue a captured plan without exposing a mutable session. Only
    /// the active token can report, but queued tokens can be cancelled.
    pub fn enqueue(&mut self, plan: cellweft_core::Background) -> Result<TaskToken, Reject> {
        self.session.enqueue(plan)
    }

    pub fn cancel(&mut self, token: &TaskToken) -> Result<(), Reject> {
        self.session.cancel(token)
    }

    /// Route an external worker's result without exposing the mutable
    /// session or bypassing the storage and input guards.
    pub fn report(&mut self, token: &TaskToken, update: Update) -> Effect {
        match token.report(&mut self.session, update) {
            Ok(()) => Effect::Updated,
            Err(_) => Effect::Rejected,
        }
    }

    pub fn tick(&mut self, ticket: Ticket) -> Effect {
        match self.session.advance(ticket) {
            Ok(()) => Effect::Updated,
            Err(_) => Effect::Rejected,
        }
    }
}
pub fn default_file(id: &str) -> io::Result<PathBuf> {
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
