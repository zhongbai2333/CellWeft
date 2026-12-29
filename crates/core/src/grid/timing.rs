//! Time comes from the host's monotonic clock. A tick never runs layout,
//! application callbacks, accessibility reconciliation or event routing.
use super::{Cells, Ink, Metrics, Scene};
use crate::{Art, Session};
use serde::Serialize;
use std::fmt;

const LEGACY_MS: u64 = 500;

/// Monotonic time since a host-specific epoch. No wall clock or threads.
#[derive(Clone, Copy, Debug)]
pub struct FrameTime {
    pub millis: u64,
    pub reduced: bool,
    snapshot: bool,
}
impl FrameTime {
    pub fn at(millis: u64) -> Self {
        Self {
            millis,
            reduced: false,
            snapshot: false,
        }
    }
    pub fn reduced(mut self, reduced: bool) -> Self {
        self.reduced = reduced;
        self
    }
    pub(super) fn snapshot(phase: usize) -> Self {
        Self {
            millis: (phase as u64).saturating_mul(LEGACY_MS),
            reduced: false,
            snapshot: true,
        }
    }
    pub(super) fn phase(self) -> usize {
        (self.millis / LEGACY_MS) as usize
    }
    pub(super) fn is_snapshot(self) -> bool {
        self.snapshot
    }
}

pub(super) enum Source {
    #[cfg(feature = "overlays")]
    Opening(super::overlays::Opening),
    Legacy(Art),
    #[cfg(feature = "motion")]
    Track(super::animation::Track),
    #[cfg(feature = "motion")]
    Transition(super::transitions::Transition),
}

/// One independent overlay, in absolute document cells, never a hit target.
#[derive(Serialize)]
pub struct Layer {
    pub id: usize,
    #[serde(flatten)]
    pub rect: Cells,
    pub ink: Vec<Ink>,
    #[serde(skip)]
    pub(super) source: Source,
    #[serde(skip)]
    due: Option<u64>,
    #[serde(skip)]
    changed: bool,
}
impl fmt::Debug for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Layer")
            .field("id", &self.id)
            .field("rect", &self.rect)
            .field("ink", &self.ink)
            .finish()
    }
}

/// The only data needed on a visual refresh. An empty ink array erases
/// the previous contents of that layer. A full scene replaces all layers.
#[derive(Serialize)]
pub struct Damage<'a> {
    pub version: u64,
    pub next_ms: Option<u32>,
    pub layers: Vec<&'a Layer>,
    #[cfg(feature = "motion")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fade: Option<super::TransitionSample>,
}

impl Scene {
    pub fn all_ink(&self) -> impl Iterator<Item = &Ink> {
        self.ink
            .iter()
            .chain(self.layers.iter().flat_map(|l| &l.ink))
    }
    pub fn damage(&self) -> Damage<'_> {
        Damage {
            version: self.version,
            next_ms: self.next_ms,
            layers: self.layers.iter().filter(|l| l.changed).collect(),
            #[cfg(feature = "motion")]
            fade: self.window_fade.as_ref().map(|w| w.frame),
        }
    }
    pub(super) fn add_layer(&mut self, rect: Cells, source: Source) {
        if rect.w == 0 || rect.h == 0 {
            return;
        }
        self.layers.push(Layer {
            id: self.layers.len(),
            rect,
            ink: vec![],
            source,
            due: Some(0),
            changed: false,
        });
    }
    pub(super) fn legacy(&mut self, rect: Cells, art: Art) {
        self.add_layer(rect, Source::Legacy(art))
    }
    pub(super) fn reusable(
        &self,
        s: &Session,
        m: Metrics,
        time: FrameTime,
        tty: bool,
        editing: bool,
    ) -> bool {
        #[cfg(feature = "overlays")]
        let same_notice = if self.scope == "main" {
            self.notice.serial == s.notice().serial
        } else {
            self.status_serial == s.status().serial
        };
        #[cfg(not(feature = "overlays"))]
        let same_notice = self.notice.serial == s.notice().serial;
        !self.clock.snapshot
            && same_notice
            && self.terminal_host == tty
            && (self.scope == "edit") == editing
            && &self.identity == s.view_token()
            && self.revision == s.revision()
            && self.matches_viewport(m)
            && self.clock.reduced == (time.reduced || !s.preferences().motion)
            && self.task.as_ref().map(|j| (j.ticket, j.percent))
                == s.progress().map(|j| (j.ticket, j.percent))
    }
    pub(super) fn prepare(&mut self, previous: Option<&Scene>, motion: bool) {
        self.clock.reduced |= !motion;
        let _ = previous;
        #[cfg(feature = "motion")]
        {
            self.attach_tracks(previous);
            self.attach_transitions(previous);
        }
        let old_animation = self.animated;
        self.advance(self.clock);
        if self.clock.snapshot {
            // Preserve the original single-display-list API and diagnostic JSON.
            for mut layer in self.layers.drain(..) {
                self.ink.append(&mut layer.ink);
            }
            self.animated |= old_animation;
            if old_animation {
                self.next_ms = Some(self.next_ms.unwrap_or(500).min(500));
            }
        }
    }

    pub(super) fn advance(&mut self, time: FrameTime) {
        let now = time.millis.max(self.clock.millis);
        self.clock.millis = now;
        #[cfg(feature = "motion")]
        if self
            .entrance()
            .is_some_and(|cue| !self.terminal_host || cue.sample(now).is_none())
        {
            self.entrance = None;
        }
        let mut layers = std::mem::take(&mut self.layers);
        let mut deadline = None;
        for layer in &mut layers {
            layer.changed = layer.due.is_some_and(|at| at <= now);
            if layer.changed {
                std::mem::swap(&mut self.ink, &mut layer.ink);
                self.ink.clear();
                let rect = layer.rect;
                let delay = match &mut layer.source {
                    #[cfg(feature = "overlays")]
                    Source::Opening(opening) => self.sample_opening(rect, opening),
                    Source::Legacy(art) => {
                        let phase = if self.clock.reduced {
                            0
                        } else {
                            self.clock.phase()
                        };
                        for (i, line) in art.frame(phase).lines().enumerate() {
                            self.strong(rect.line(i), line, self.theme.accent);
                        }
                        (!self.clock.reduced).then_some(LEGACY_MS - now % LEGACY_MS)
                    }
                    #[cfg(feature = "motion")]
                    Source::Track(track) => self.sample_track(rect, track),
                    #[cfg(feature = "motion")]
                    Source::Transition(track) => self.sample_transition(rect, track),
                };
                std::mem::swap(&mut self.ink, &mut layer.ink);
                layer.due = delay.and_then(|d| now.checked_add(d.max(1)));
            }
            if let Some(at) = layer.due {
                deadline = Some(deadline.map_or(at, |old: u64| old.min(at)));
            }
        }
        self.layers = layers;
        self.next_ms = deadline.map(|at| (at - now).min(u64::from(u32::MAX)) as u32);
        self.animated = self.next_ms.is_some();
        #[cfg(feature = "motion")]
        self.schedule_fade();
    }
}
