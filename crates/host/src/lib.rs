//! Shared local storage and GUI dispatch, independent of any window or terminal.
#![forbid(unsafe_code)]
#![cfg(not(target_arch = "wasm32"))]

pub mod storage;
use cellweft_core::{Intent, Session, Signal, Ticket};
use serde::Serialize;
use std::{env, io, path::PathBuf};
use storage::Store;

/// Only temporary edit buffers and focus live outside the Rust session.
pub struct Host {
    session: Session,
    store: Store,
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
        Self { session, store }
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn send(&mut self, intent: impl Into<Intent>) -> Effect {
        match self.session.send(intent) {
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
