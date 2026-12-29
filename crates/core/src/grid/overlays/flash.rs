use super::super::{Cells, Flash, Scene};
use crate::{Dock, Session};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Host time, never wall time. Redraws, resizes and reduced motion do not renew
/// an event. Only an actual new notification can increment a group count.
#[derive(Default)]
pub(in crate::grid) struct FlashClock {
    owner: Option<crate::SessionToken>,
    // (last presented event, page status it covered)
    seen: Option<(u32, u32)>,
    serial: u32,
    expires: Option<u64>,
    key: Option<String>,
    count: u32,
}
impl FlashClock {
    fn remaining(&self, now: u64) -> Option<u32> {
        match self.expires {
            None => Some(0),
            Some(end) if end <= now => None,
            Some(end) => Some((end - now).min(u64::from(u32::MAX)) as u32),
        }
    }
    pub(in crate::grid) fn expire(&self, doc: &mut Scene, s: &Session, now: u64) {
        if let Some(f) = doc.flash.as_mut() {
            if let Some(delay) = self.remaining(now) {
                f.remaining_ms = delay
            } else {
                doc.flash = None;
                doc.notice.clone_from(s.status());
                doc.notice.serial = s.notice().serial;
            }
        }
    }
    pub(in crate::grid) fn present(
        &mut self,
        doc: &mut Scene,
        s: &Session,
        now: u64,
        scroll: Option<usize>,
    ) {
        if self.owner.as_ref() != Some(s.token()) {
            self.owner = Some(s.token().clone());
            self.seen = None;
            self.key = None;
        }
        let Some((toast, notice)) = s.toast.as_ref() else {
            self.seen = None;
            self.key = None;
            return;
        };
        if doc.scope != "main" {
            // Hiding a banner must not re-announce the older page status.
            // New events remain deferred until the page is visible again.
            if let Some((serial, status)) = self.seen
                && status == doc.status_serial
            {
                doc.notice.serial = serial;
            }
            return;
        }
        // Expiring a visual should neither repeat its announcement nor leave
        // its error flag on an unrelated future field. Keep the event serial.
        doc.notice.serial = notice.serial;
        let current = (notice.serial, doc.status_serial);
        if self.seen != Some(current) {
            self.count =
                if self.key.is_some() && self.key == toast.key && self.remaining(now).is_some() {
                    self.count.saturating_add(1)
                } else {
                    1
                };
            self.serial = self.serial.wrapping_add(1);
            self.seen = Some(current);
            self.key.clone_from(&toast.key);
            self.expires =
                (toast.duration != 0).then(|| now.saturating_add(u64::from(toast.duration)));
        }
        let Some(remaining_ms) = self.remaining(now) else {
            return;
        };
        doc.notice.clone_from(notice);
        let mut text = doc.notice.text.clone();
        if self.count > 1 {
            text = format!("×{}  {text}", self.count);
        }
        let m = doc.metrics;
        let rows = usize::from(m.rows);
        let side = u16::from(m.cols >= 32);
        let maximum = m.cols - 2 * side;
        let w = if m.cols < 48 {
            maximum
        } else {
            (text.width().saturating_add(6)).clamp(10, usize::from(maximum.min(toast.width))) as u16
        };
        let x = match toast.dock {
            Dock::TopLeft | Dock::BottomLeft => side,
            Dock::TopRight | Dock::BottomRight => m.cols - w - side,
            _ => (m.cols - w) / 2,
        };
        let bottom = matches!(
            toast.dock,
            Dock::Bottom | Dock::BottomLeft | Dock::BottomRight
        );
        let edge = usize::from(rows >= 14);
        let base = if bottom { rows - 1 } else { 0 };
        let shift = if bottom { base - edge } else { edge };
        // Prefer an unused row. Never reserve space or add a pointer target.
        let window = super::Window::new(doc, scroll, None);
        let overlaps = |r: Cells, row| {
            x < r.right()
                && r.x < x + w
                && (r.y..r.end()).any(|line| window.line(line) == Some(row))
        };
        let clear = |row| {
            !doc.nodes
                .iter()
                .any(|n| n.intent.is_some() && overlaps(n.rect, row))
        };
        // In a narrow form the first inset often contains the page title.
        // Try the edge itself before covering any label or part of a logo.
        let y = [shift, base]
            .into_iter()
            .find(|&row| {
                clear(row)
                    && !doc
                        .all_ink()
                        .any(|i| !i.text.is_empty() && overlaps(i.rect, row))
            })
            .or_else(|| {
                [shift, base, rows - 1 - base, rows - 1 - shift]
                    .into_iter()
                    .find(|&row| clear(row))
            })
            .unwrap_or_else(|| {
                if doc
                    .region(&doc.focus)
                    .is_some_and(|n| overlaps(n.rect, shift))
                {
                    rows - 1 - shift
                } else {
                    shift
                }
            });
        let rect = Cells::new(x, y, w, 1);
        let bounds = Cells::new(0, 0, w, 1);
        let before = doc.ink.len();
        let tone = toast.tone.color(doc.theme);
        let mark = if toast.mark.width() == Some(1) && !toast.mark.is_control() {
            toast.mark
        } else {
            '!'
        };
        doc.fill(bounds, doc.theme.surface);
        doc.fill(bounds.sub(0, 1), tone);
        doc.strong(bounds.sub(2, 1), &mark.to_string(), tone);
        doc.put(bounds.sub(4, w - 5), &text, doc.theme.foreground);
        doc.flash = Some(Flash {
            serial: self.serial,
            remaining_ms,
            rect,
            ink: doc.ink.split_off(before),
        });
    }
}
