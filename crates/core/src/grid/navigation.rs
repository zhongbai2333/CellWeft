//! Page and popup transitions are paint instructions. They never retain a
//! previous document, modify hit regions or require a server-side timer.
use super::{Cells, Scene, easing};
use serde::Serialize;

#[cfg(feature = "motion")]
use crate::Session;

/// Opt-in navigation timings in milliseconds. A zero duration disables that
/// transition. Sessions without a policy keep the original instant behaviour.
#[cfg(feature = "motion")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transitions {
    pub page_ms: u32,
    pub open_ms: u32,
    pub close_ms: u32,
}

#[cfg(feature = "motion")]
impl Default for Transitions {
    fn default() -> Self {
        Self {
            page_ms: 272,
            open_ms: 140,
            close_ms: 85,
        }
    }
}

#[cfg(feature = "motion")]
impl Transitions {
    /// Fade the old and new page for half the duration each.
    pub fn page(mut self, millis: u32) -> Self {
        self.page_ms = millis;
        self
    }

    /// Keep the active popup in place and animate only its presentation.
    pub fn popup(mut self, open_ms: u32, close_ms: u32) -> Self {
        self.open_ms = open_ms;
        self.close_ms = close_ms;
        self
    }
}

#[cfg(feature = "motion")]
impl Session {
    pub fn transitions(mut self, settings: Transitions) -> Self {
        let enabled = settings.page_ms != 0
            || cfg!(feature = "overlays") && (settings.open_ms != 0 || settings.close_ms != 0);
        self.transitions = enabled.then(|| (settings, self.token().clone()));
        self.refresh_view();
        self
    }

    /// Explicitly continue a view when reconstructing a dynamic form in the
    /// same tab. Does not inherit actions, credentials, edits or input tokens.
    pub fn continue_transitions_from(&mut self, previous: &Session) {
        if self.id() == previous.id()
            && let Some((_, group)) = &mut self.transitions
            && let Some((_, old)) = &previous.transitions
        {
            *group = old.clone();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    Page,
    Open,
    Close,
}

/// A single edge, identified by the destination scene version. Present it
/// once. Keep previous pixels in the local host, outside the web protocol.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct TransitionCue {
    pub kind: TransitionKind,
    pub duration_ms: u32,
    pub offset_ms: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel: Option<Cells>,
    pub from_version: u64,
    #[serde(skip)]
    start: u64,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct TransitionSample {
    /// Eased progress, with a page change at the halfway point.
    pub progress: f32,
    pub outgoing: bool,
    /// Fraction of the way toward the background, independent of theme.
    pub shade: f32,
    #[serde(skip)]
    pub next_ms: u32,
}

impl TransitionCue {
    fn elapsed(&self, now: u64) -> u64 {
        now.saturating_sub(self.start)
            .saturating_add(self.offset_ms.into())
    }

    /// Sample with the same monotonic epoch used to render the scene.
    pub fn sample(&self, now: u64) -> Option<TransitionSample> {
        let elapsed = self.elapsed(now);
        if elapsed >= self.duration_ms.into() {
            return None;
        }
        let t = elapsed as f32 / self.duration_ms as f32;
        let outgoing = self.kind == TransitionKind::Page && t < 0.5;
        let (progress, shade) = match self.kind {
            TransitionKind::Page => {
                // Use the same distance from either end, even on rapid Back.
                // Keeping this in integer milliseconds avoids a flash caused
                // by rounding the reverse sample to a different color.
                let edge = elapsed.min(u64::from(self.duration_ms) - elapsed);
                let dim = easing::accelerate(2. * edge as f32 / self.duration_ms as f32);
                (
                    if outgoing { dim * 0.5 } else { 1. - dim * 0.5 },
                    0.90 * dim,
                )
            }
            TransitionKind::Open => (easing::decelerate(t), 0.),
            TransitionKind::Close => (easing::accelerate(t), 0.),
        };
        let left = self.duration_ms - elapsed as u32;
        Some(TransitionSample {
            progress,
            outgoing,
            shade,
            next_ms: left.min(easing::FRAME_MS - elapsed as u32 % easing::FRAME_MS),
        })
    }
}

impl Scene {
    pub fn transition(&self) -> Option<TransitionCue> {
        #[cfg(feature = "motion")]
        {
            self.transition
        }
        #[cfg(not(feature = "motion"))]
        {
            None
        }
    }

    /// Retain only the main page or an in-place popup, never an editor or
    /// startup screen. Hosts must discard their pixels on account changes.
    pub fn transition_source(&self) -> bool {
        #[cfg(feature = "motion")]
        {
            self.transition_group.is_some()
                && !self.clock.is_snapshot()
                && !self.clock.reduced
                && (self.scope == "main" || self.transition_panel().is_some())
        }
        #[cfg(not(feature = "motion"))]
        {
            false
        }
    }

    #[cfg(feature = "motion")]
    fn transition_panel(&self) -> Option<Cells> {
        #[cfg(feature = "overlays")]
        if self.scope != "edit" {
            return self.overlay.as_ref().map(|overlay| overlay.rect);
        }
        None
    }

    #[cfg(feature = "motion")]
    pub(super) fn cue(&mut self, old: &Scene, timings: Transitions) {
        if !self.transition_source()
            || !old.transition_source()
            || self.transition_group != old.transition_group
            || self.metrics != old.metrics
            || self.terminal_host != old.terminal_host
            || self.theme != old.theme
            || self.clock.millis < old.clock.millis
        {
            return;
        }
        let (kind, duration_ms, panel) = match (old.scope, self.scope) {
            ("main", "main") if old.page != self.page => {
                (TransitionKind::Page, timings.page_ms, None)
            }
            ("main", _) if self.page == old.page && self.transition_panel().is_some() => (
                TransitionKind::Open,
                timings.open_ms,
                self.transition_panel(),
            ),
            (_, "main") if self.page == old.page && old.transition_panel().is_some() => (
                TransitionKind::Close,
                timings.close_ms,
                old.transition_panel(),
            ),
            _ => return,
        };
        if duration_ms == 0 {
            return;
        }
        let now = self.clock.millis;
        let mut offset_ms = 0;
        if let Some(prior) = old.transition
            && match (kind, prior.kind) {
                (TransitionKind::Page, TransitionKind::Page) => {
                    old.transition_origin.as_deref() == Some(self.page.as_str())
                }
                (TransitionKind::Open, TransitionKind::Close)
                | (TransitionKind::Close, TransitionKind::Open) => panel == prior.panel,
                _ => false,
            }
        {
            let remaining = u64::from(prior.duration_ms).saturating_sub(prior.elapsed(now));
            offset_ms = (remaining * u64::from(duration_ms) / u64::from(prior.duration_ms)) as u32;
        }
        self.transition_origin = (kind == TransitionKind::Page).then(|| old.page.clone());
        self.transition = Some(TransitionCue {
            kind,
            duration_ms,
            offset_ms,
            panel,
            from_version: old.version,
            start: now,
        });
    }
}

/// Native window paint only. The old viewport has no regions, focus or
/// actions. It is never part of serialized Scene or web animation patches.
#[derive(Debug, Serialize)]
pub struct WindowFade {
    pub ink: Vec<super::Ink>,
    pub panel: Option<Cells>,
    pub frame: TransitionSample,
}

impl Scene {
    pub fn window_fade(&self) -> Option<&WindowFade> {
        #[cfg(feature = "motion")]
        {
            self.window_fade.as_ref()
        }
        #[cfg(not(feature = "motion"))]
        {
            None
        }
    }

    #[cfg(feature = "motion")]
    pub(super) fn capture_window(&mut self, old: &Scene, scroll: Option<usize>) {
        let Some(cue) = self.transition else {
            return;
        };
        let Some(frame) = cue.sample(self.clock.millis) else {
            return;
        };
        let position = if old.scope == "main" { scroll } else { None };
        let view = super::window::Window::new(old, position, None);
        let rows = usize::from(old.metrics.rows);
        let ink = if frame.outgoing || cue.panel.is_some() {
            old.all_ink()
                .filter_map(|run| view.project(run, rows))
                .filter(|run| {
                    !cue.panel.is_some_and(|p| {
                        let r = run.rect;
                        p.x <= r.x && p.y <= r.y && p.right() >= r.right() && p.end() >= r.end()
                    })
                })
                .collect()
        } else {
            Vec::new()
        };
        self.window_fade = Some(WindowFade {
            ink,
            panel: cue.panel,
            frame,
        });
        self.schedule_fade();
    }

    #[cfg(feature = "motion")]
    pub(super) fn schedule_fade(&mut self) {
        let Some(cue) = self.transition else {
            return;
        };
        let Some(frame) = cue.sample(self.clock.millis) else {
            self.transition = None;
            self.transition_origin = None;
            self.window_fade = None;
            return;
        };
        if let Some(window) = &mut self.window_fade {
            if !frame.outgoing && window.panel.is_none() {
                window.ink.clear();
            }
            window.frame = frame;
            self.next_ms = Some(self.next_ms.unwrap_or(u32::MAX).min(frame.next_ms));
            self.animated = true;
        }
    }
}
