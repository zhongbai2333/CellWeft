//! Project scrollable document ink into a bounded viewport for static backdrops.
use super::{Cells, Ink, Scene};

/// TTYs pin both bands; other hosts scroll the top and only pin a footer.
pub(super) struct Window {
    start: usize,
    end: usize,
    offset: usize,
    bottom: usize,
}
impl Window {
    pub(super) fn new(page: &Scene, position: Option<usize>, focus: Option<Cells>) -> Self {
        let rows = usize::from(page.metrics.rows);
        let (start, end) = if page.terminal_host {
            (page.start, page.end)
        } else {
            (0, page.rows - page.footer)
        };
        let bottom = rows.saturating_sub(page.rows - end);
        let room = bottom.saturating_sub(start);
        let mut offset = position
            .unwrap_or_default()
            .min((end - start).saturating_sub(room));
        if let Some(r) = focus.filter(|r| r.y >= start && r.y < end && room > 0) {
            let first = r.y - start;
            if position.is_none() && first >= room {
                offset = first
                    .saturating_sub(room / 2)
                    .min((end - start).saturating_sub(room));
            }
            offset = offset
                .min(first)
                .max((r.end() - start).saturating_sub(room).min(first));
        }
        Self {
            start,
            end,
            offset,
            bottom,
        }
    }
    pub(super) fn line(&self, y: usize) -> Option<usize> {
        if y < self.start {
            Some(y)
        } else if y >= self.end {
            Some(self.bottom + (y - self.end))
        } else {
            y.checked_sub(self.offset)
                .filter(|&at| at >= self.start && at < self.bottom)
        }
    }
    pub(super) fn project(&self, run: &Ink, rows: usize) -> Option<Ink> {
        let mut r = run.rect;
        if run.text.is_empty() {
            let first = (r.y..r.end()).find_map(|row| self.line(row));
            let last = (r.y..r.end()).rev().find_map(|row| self.line(row));
            let (Some(top), Some(bottom)) = (first, last) else {
                return None;
            };
            r.y = top;
            r.h = bottom.saturating_sub(top) + 1;
        } else {
            let line = self.line(r.y + (r.h - 1) / 2)?;
            // A host may center text inside a multi-row touch target.
            // Preserve that baseline when it isn't clipped by the viewport.
            if let Some(top) = self.line(r.y)
                && top + r.h <= rows
            {
                r.y = top;
            } else {
                r.y = line;
                r.h = 1;
            }
        }
        if r.end() > rows {
            return None;
        }
        let mut ink = run.clone();
        ink.rect = r;
        Some(ink)
    }
}
