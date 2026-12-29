//! Fixed-cell affordances. Geometry belongs to the region, never to the
//! number of bytes in a localized label or its decorative punctuation.
use super::{Cells, Region, Scene};
use crate::Cues;
use unicode_width::UnicodeWidthStr;

impl Region {
    /// Excludes informational landmarks, focus-only labels, locked values
    /// and exhausted step buttons. Native editors handle their own feedback.
    pub fn actionable(&self) -> bool {
        !self.disabled
            && !matches!(
                self.role,
                "heading" | "read" | "label" | "status" | "input" | "number" | "textarea"
            )
    }
}

impl Scene {
    /// Fixed touch bands may still have one spare row on a TTY. Keep the
    /// complete target, but end the visible face at the matching bottom
    /// inset. This agrees with the terminal's rounded-down text midpoint.
    pub(super) fn fill_control(&mut self, mut rect: Cells, lines: usize, color: u32) {
        if self.terminal_host && rect.h.saturating_sub(lines) % 2 == 1 {
            rect.h -= 1;
        }
        self.fill(rect, color);
    }

    /// Inset the ink, not the target. Reserve the same focus strip on
    /// both sides before wrapping so a focus change cannot move a label.
    pub(super) fn control_inset(&self, width: u16) -> u16 {
        self.style
            .control_padding
            .max(1)
            .min((width.saturating_sub(12) / 2).max(1))
    }

    /// Keep both edges even if the inner text needs ellipsizing. Numeric
    /// values prefer a snug frame; text entries use the entire available line.
    /// Return the caption area so inline editing uses the same layout.
    pub(super) fn framed(
        &mut self,
        r: Cells,
        text: &str,
        edges: [char; 2],
        color: u32,
        snug: bool,
    ) -> Cells {
        if r.w < 3 {
            self.center(r, text, color);
            return r;
        }
        let width = if snug {
            (text.width() + 4).min(r.w.into()) as u16
        } else {
            r.w
        };
        let span = r.sub((r.w - width) / 2, width);
        let [l, r] = edges;
        let left = span.sub(0, 1);
        let right = span.tail(1);
        if l != ' ' {
            self.strong(left, &l.to_string(), color);
        }
        if r != ' ' {
            self.strong(right, &r.to_string(), color);
        }
        let center = span.sub(1, width - 2);
        if snug {
            self.center(center, text, color);
            center
        } else {
            let inset = u16::from(width >= 7 && text.width() + 4 <= usize::from(width));
            let caption = center.skip(inset);
            self.put(caption, text, color);
            caption
        }
    }

    pub(super) fn keycap(&mut self, r: Cells, label: &str, cues: Cues, disabled: bool, color: u32) {
        let (edges, color) = if disabled {
            (cues.disabled, self.theme.muted)
        } else {
            (cues.button, color)
        };
        self.fill_control(r, 1, self.theme.surface);
        self.framed(r, label, edges, color, true);
    }
}
