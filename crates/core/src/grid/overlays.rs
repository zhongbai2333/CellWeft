//! Flatten a frozen, inert page and one active modal to a bounded display
//! list. No host can click, tab to, or announce a control behind the modal.
mod flash;
mod opening;
use super::{Cells, Scene};
use crate::{Border, Control, DialogKind, OverlayStyle, Placement, Session};
pub(super) use flash::FlashClock;
pub(super) use opening::Opening;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct OverlayFrame {
    #[serde(flatten)]
    pub rect: Cells,
    pub placement: Placement,
    #[serde(skip)]
    scroll: Option<usize>,
}

fn shade(color: u32, base: u32, dim: u8) -> u32 {
    let d = u32::from(dim.min(100));
    let channel = |shift: u32| {
        ((((color >> shift) & 255) * (100 - d) + ((base >> shift) & 255) * d) / 100) << shift
    };
    channel(16) | channel(8) | channel(0)
}

/// TTYs pin both bands; other hosts scroll the top and only pin a footer.
struct Window {
    start: usize,
    end: usize,
    offset: usize,
    bottom: usize,
}
impl Window {
    fn new(page: &Scene, position: Option<usize>, focus: Option<Cells>) -> Self {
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
    fn line(&self, y: usize) -> Option<usize> {
        if y < self.start {
            Some(y)
        } else if y >= self.end {
            Some(self.bottom + (y - self.end))
        } else {
            y.checked_sub(self.offset)
                .filter(|&at| at >= self.start && at < self.bottom)
        }
    }
}
impl Scene {
    pub(super) fn panel_style(&self, s: &Session, editing: bool) -> Option<OverlayStyle> {
        let style = if let Some(d) = s.dialog() {
            if matches!(
                d.kind,
                DialogKind::Panel | DialogKind::Records | DialogKind::Help | DialogKind::Palette
            ) {
                return None;
            }
            d.overlay.or(s.overlay_style)?
        } else if editing {
            let f = s.form().current()?;
            if matches!(
                f.control,
                Control::Text {
                    multiline: true,
                    ..
                }
            ) || f.presentation == Some(crate::Presentation::Prompt)
            {
                return None;
            }
            s.overlay_style?
        } else {
            return None;
        };
        (style.placement != Placement::Page
            && self.metrics.rows >= 7
            && self.cols >= (self.metrics.min_w * 2).max(12) + 4)
            .then_some(style)
    }
    pub(super) fn panel_width(&self, style: OverlayStyle, choice: bool) -> u16 {
        let minimum = (2 * self.metrics.min_w).max(12);
        let width = self.cols.saturating_sub(2 * (style.padding.min(6) + 1));
        let desired = if self.cols <= style.compact_at {
            width
        } else if choice && style.placement == Placement::Auto {
            style.width.min(36)
        } else {
            style.width
        };
        desired.min(width).max(minimum)
    }

    pub(super) fn float(
        &mut self,
        s: &Session,
        style: OverlayStyle,
        previous: Option<&Scene>,
        scroll: Option<usize>,
    ) -> bool {
        let Some(title) = self.region("title") else {
            return false;
        };
        let inner = title.rect;
        let inset = style.padding.min(6) + 1;
        let Some(w) = inner.w.checked_add(2 * inset) else {
            return false;
        };
        let h = self.rows + 2;
        let rows = usize::from(self.metrics.rows);
        if w > self.cols || h > rows || inner.y != 0 || !self.layers.is_empty() {
            return false;
        }
        if self
            .ink
            .iter()
            .map(|i| i.rect)
            .chain(self.nodes.iter().map(|n| n.rect))
            .any(|r| r.x < inner.x || r.right() > inner.right())
        {
            return false;
        }
        let generated;
        let page = if let Some(p) = previous.filter(|p| {
            p.scope == "main"
                && p.page == self.page
                && p.metrics == self.metrics
                && p.terminal_host == self.terminal_host
                && p.theme.name == self.theme.name
        }) {
            p
        } else {
            let mut p = Self::blank(s, self.metrics, self.clock, self.terminal_host, false);
            p.page(s, self.clock.phase(), self.terminal_host);
            p.margins(self.terminal_host);
            p.prepare(None, false);
            generated = p;
            &generated
        };
        let scroll = previous
            .and_then(|p| p.overlay.as_ref())
            .map_or(scroll, |o| o.scroll);
        let anchor = s
            .form()
            .focus_id()
            .and_then(|id| page.region(&format!("field:{id}")))
            .map(|f| f.rect);
        let window = Window::new(page, scroll, anchor);
        let mut x = (self.cols - w) / 2;
        let mut y = (rows - h) / 2;
        let mut placement = match style.placement {
            Placement::Auto if self.cols <= style.compact_at => Placement::Bottom,
            Placement::Auto if self.scope == "choose" => Placement::Anchor,
            Placement::Auto => Placement::Center,
            p => p,
        };
        if placement == Placement::Bottom {
            y = rows - h
        }
        if placement == Placement::Anchor {
            placement = Placement::Center;
            if let Some(r) = anchor
                && let Some(line) = window.line(r.y)
            {
                let below = line + r.h;
                let at = if below + h <= rows {
                    Some(below)
                } else {
                    line.checked_sub(h)
                };
                if let Some(at) = at {
                    placement = Placement::Anchor;
                    x = r.right().saturating_sub(w).min(self.cols - w);
                    y = at;
                }
            }
        }
        let panel = Cells::new(x, y, w, h);
        let mut foreground = std::mem::take(&mut self.ink);
        for run in page.all_ink() {
            let mut r = run.rect;
            if run.text.is_empty() {
                let first = (r.y..r.end()).find_map(|row| window.line(row));
                let last = (r.y..r.end()).rev().find_map(|row| window.line(row));
                let (Some(top), Some(bottom)) = (first, last) else {
                    continue;
                };
                r.y = top;
                r.h = bottom.saturating_sub(top) + 1;
            } else {
                let Some(line) = window.line(r.y + (r.h - 1) / 2) else {
                    continue;
                };
                // A host may center text inside a multi-row touch target.
                // Preserve that baseline when it isn't clipped by the viewport.
                if let Some(top) = window.line(r.y)
                    && top + r.h <= rows
                {
                    r.y = top;
                } else {
                    r.y = line;
                    r.h = 1;
                }
            }
            if r.end() > rows
                || (r.x >= x && r.right() <= panel.right() && r.y >= y && r.end() <= panel.end())
            {
                continue;
            }
            let mut ink = run.clone();
            ink.rect = r;
            ink.color = shade(ink.color, self.theme.background, style.dim);
            self.ink.push(ink);
        }
        self.fill(panel, self.theme.background);
        let border = self
            .style
            .border
            .edges()
            .or_else(|| Border::Single.edges())
            .unwrap();
        let [tl, rule, tr, bar, bl, br] = border;
        let color = style.border.color(self.theme);
        let top = rule.to_string().repeat(usize::from(w) - 2);
        self.put(panel.line(0), &format!("{tl}{top}{tr}"), color);
        self.put(panel.line(h - 1), &format!("{bl}{top}{br}"), color);
        for n in 1..h - 1 {
            self.put(panel.line(n).sub(0, 1), &bar.to_string(), color);
            self.put(panel.line(n).tail(1), &bar.to_string(), color);
        }
        for r in foreground
            .iter_mut()
            .map(|run| &mut run.rect)
            .chain(self.nodes.iter_mut().map(|n| &mut n.rect))
        {
            r.x = r.x - inner.x + x + inset;
            r.y += y + 1;
        }
        self.ink.extend(foreground);
        self.start = 0;
        self.end = rows;
        self.rows = rows;
        self.overlay = Some(OverlayFrame {
            rect: panel,
            placement,
            scroll,
        });
        true
    }
}
