use super::super::{Cells, Region, Scene, timing::Source, wrap};
use crate::{Art, Dialog, Intent, Session, Splash};
use unicode_width::UnicodeWidthStr;

pub(in crate::grid) struct Opening {
    start: u64,
    frames: Art,
    height: usize,
    width: u16,
    interval: u64,
    color: u32,
    repeat: bool,
    indicator: bool,
    progress: Option<u8>,
}
impl Scene {
    pub(in crate::grid) fn opening(
        &mut self,
        s: &Session,
        d: &Dialog,
        config: &Splash,
        previous: Option<&Scene>,
    ) {
        self.scope = "splash";
        self.title.clone_from(&d.title);
        self.focus = "back".into();
        self.can_forward = false;
        let rows = usize::from(self.metrics.rows);
        let h = usize::from(self.metrics.min_h);
        let w = self.cols.saturating_sub(2).max(self.metrics.min_w).min(72);
        let left = (self.cols - w) / 2;
        let progress = config.progress.or_else(|| {
            s.progress()
                .filter(|p| Some(p.ticket) == d.ticket && p.percent != 0)
                .map(|p| p.percent)
        });
        let status = progress.map_or_else(|| d.body.clone(), |p| format!("{}  {p}%", d.body));
        // Reserve text and a real skip target first. Extra type size or a
        // landscape keyboard may leave room for only these three elements.
        let titles = wrap(&d.title, w.into());
        let lines = wrap(&status, w.into());
        let title_h = titles.len().clamp(1, (rows - h - 1).min(3));
        let status_h = lines.len().clamp(1, rows - h - title_h);
        let rest = rows - h - title_h - status_h;
        let gap = usize::from(rows >= 12 && rest >= 3);
        let indicator = usize::from(rest > 0);
        let (frames, width, height) =
            [config.art, config.compact_art]
                .into_iter()
                .filter(|_| s.preferences().art)
                .find_map(|art| {
                    let height = art.frames.iter().map(|f| f.lines().count()).max()?;
                    let width = art
                        .frames
                        .iter()
                        .flat_map(|f| f.lines())
                        .map(str::width)
                        .max()?;
                    (height + 1 + indicator + gap * 2 <= rest && width <= usize::from(w))
                        .then_some((art, width as u16, height))
                })
                .unwrap_or((Art { frames: &[] }, 0, 0));
        let text_gap = usize::from(height > 0);
        let top = (rest - height - text_gap - indicator - gap * 2) / 2;
        let title = Cells::new(left, top + height + text_gap, w, title_h);
        let row = Cells::new(left, title.end() + gap, w, status_h);
        for (rect, parts, color, bold) in [
            (title, &titles, self.theme.foreground, true),
            (row, &lines, self.theme.muted, false),
        ] {
            for (i, line) in parts.iter().take(rect.h).enumerate() {
                let extra;
                let text = if i + 1 == rect.h && parts.len() > rect.h {
                    extra = format!("{}{}", line, parts[i + 1]);
                    extra.as_str()
                } else {
                    line
                };
                self.write(rect.line(i), text, color, bold, crate::Align::Center);
            }
        }
        self.nodes
            .push(Region::heading("title", title, &d.title, 1));
        // Numeric changes are readable on demand. Milestones are already
        // announced by the job, so they should not be a second live region.
        self.nodes.push(Region::new(
            "loading",
            row,
            if progress.is_some() { "read" } else { "status" },
            status,
        ));
        let button = w.min((config.enter.width().min(64) as u16 + 8).max(22));
        let action = Cells::new(
            (self.cols - button) / 2,
            row.end() + indicator + gap,
            button,
            h,
        );
        self.button(action, "back", &config.enter, &config.enter, Intent::Back);
        self.rows = rows.max(action.end());
        self.end = self.rows;
        let start = previous
            .filter(|p| p.scope == "splash")
            .and_then(|p| {
                p.layers.iter().find_map(|l| match &l.source {
                    Source::Opening(a) => Some(a.start),
                    _ => None,
                })
            })
            .unwrap_or(if self.clock.is_snapshot() {
                0
            } else {
                self.clock.millis
            });
        if height > 0 || indicator != 0 {
            self.add_layer(
                Cells::new(left, top, w, row.end() + indicator - top),
                Source::Opening(Opening {
                    start,
                    frames,
                    height,
                    width,
                    interval: u64::from(config.interval_ms),
                    color: config.tone.color(self.theme),
                    repeat: config.repeat,
                    indicator: indicator != 0,
                    progress,
                }),
            );
        }
    }
    pub(in crate::grid) fn sample_opening(&mut self, r: Cells, animation: &Opening) -> Option<u64> {
        let a = animation;
        let elapsed = self.clock.millis.saturating_sub(a.start);
        let step = elapsed / a.interval;
        let last = a.frames.frames.len().saturating_sub(1);
        let mut moving = false;
        if a.height != 0 {
            let index = if self.clock.reduced {
                last
            } else if a.repeat {
                (step % (last + 1) as u64) as usize
            } else {
                step.min(last as u64) as usize
            };
            moving = last > 0 && (a.repeat || index < last);
            for (y, line) in a.frames.frame(index).lines().take(a.height).enumerate() {
                let block = r.line(y).sub((r.w - a.width) / 2, a.width);
                self.strong(block, line, a.color);
            }
        }
        if a.indicator {
            let w = r.w.min(32);
            let bar = r.line(r.h - 1).sub((r.w - w) / 2, w);
            let (x, n) = if let Some(percent) = a.progress {
                (0, (u32::from(w) * u32::from(percent) / 100) as u16)
            } else if self.clock.reduced {
                (0, 0)
            } else {
                moving = true;
                let n = (w / 5).max(1);
                let edge = u64::from(w - n);
                let x = (step % (2 * edge)).abs_diff(edge);
                ((edge - x) as u16, n)
            };
            if a.progress.is_some() || !self.clock.reduced {
                self.fill(bar, self.theme.surface);
                self.fill(bar.sub(x, n), a.color);
            }
        }
        (moving && !self.clock.reduced).then_some(a.interval - elapsed % a.interval)
    }
}
