//! First presentation of a live page. No route, dialog, timer or input target.
use super::{Cells, Scene, easing};
use serde::Serialize;

/// A host animates the marked cells in its existing viewport. If the layout
/// has no visible mark, a short brand label fades away as the page appears.
#[derive(Debug, Serialize)]
pub struct EntranceCue {
    pub duration_ms: u32,
    pub target: Cells,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip)]
    start: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct EntranceSample {
    /// Distance travelled from viewport center to the wordmark.
    pub travel: f32,
    /// Opacity of the wordmark itself. A temporary label also fades away
    /// before the controls take its place.
    pub label_opacity: f32,
    /// Opacity of the rest of the live page.
    pub reveal: f32,
    pub next_ms: u32,
}

impl EntranceCue {
    pub fn sample(&self, now: u64) -> Option<EntranceSample> {
        let elapsed = now.saturating_sub(self.start);
        if elapsed >= u64::from(self.duration_ms) {
            return None;
        }
        let t = elapsed as f32 / self.duration_ms as f32;
        // 1/4 for the mark, 5/12 for its movement, 1/3 for the controls.
        // The mark is fully opaque before leaving the center.
        let light = (4. * t).min(1.);
        let opacity = light * light * (3. - 2. * light);
        let temporary = self.label.is_some();
        Some(EntranceSample {
            travel: easing::settle((12. * t - 3.) / 5.),
            label_opacity: if temporary {
                opacity * (1. - easing::accelerate(6. * t - 3.))
            } else {
                opacity
            },
            reveal: easing::decelerate(3. * t - 2.),
            next_ms: (self.duration_ms - elapsed as u32).min(easing::FRAME_MS),
        })
    }
}

impl Scene {
    pub fn entrance(&self) -> Option<&EntranceCue> {
        #[cfg(feature = "motion")]
        {
            self.entrance.as_ref()
        }
        #[cfg(not(feature = "motion"))]
        {
            None
        }
    }

    #[cfg(feature = "motion")]
    pub(super) fn present_entrance(
        &mut self,
        s: &crate::Session,
        first: bool,
        previous: Option<&Scene>,
    ) {
        use unicode_width::UnicodeWidthStr;
        if s.entrance_ms == 0
            || self.clock.is_snapshot()
            || self.clock.reduced
            || !s.preferences().art
            || self.scope != "main"
            || self.page_depth != 0
            || self.status_error
            || self.task.is_some()
        {
            return;
        }
        let start = if first {
            self.clock.millis
        } else if self.terminal_host
            && let Some(old) = previous
            && let Some(cue) = old.entrance()
            && old.terminal_host
            && old.metrics == self.metrics
            && old.theme == self.theme
            && old.wordmark == self.wordmark
            && old.page == self.page
            && old.focus == self.focus
            && cue.sample(self.clock.millis).is_some()
        {
            // An external refresh, such as a cache becoming ready, keeps the
            // original deadline. The browser has its own local clock.
            cue.start
        } else {
            return;
        };
        let rows = usize::from(self.metrics.rows);
        let (target, label) = if let Some(mark) = self.wordmark {
            if mark.end() > rows || mark.y > (rows - mark.h) / 2 {
                return;
            }
            (mark, None)
        } else {
            let text = s.brand_name().trim().to_ascii_uppercase();
            let width = text.width();
            if width == 0 || width > usize::from(self.cols) || text.contains(char::is_control) {
                return;
            }
            (
                Cells::new((self.cols - width as u16) / 2, rows / 4, width as u16, 1),
                Some(text),
            )
        };
        self.entrance = Some(EntranceCue {
            duration_ms: s.entrance_ms,
            target,
            label,
            start,
        });
    }
}

#[cfg(feature = "motion")]
impl crate::Session {
    /// On a new terminal or browser surface, fade in the wordmark at the
    /// center, move it into place, then reveal the page. Zero disables it.
    /// The real page owns focus from the first frame.
    pub fn entrance(mut self, duration_ms: u32) -> Self {
        self.entrance_ms = duration_ms;
        self
    }
}
