//! The terminal's editor is local: resizing and moving the caret never commit a draft.
use super::*;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

fn rows(e: &Editor, width: u16) -> (Vec<Range<usize>>, usize) {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut col = 0;
    for (i, g) in e.text().grapheme_indices(true) {
        if g == "\n" {
            lines.push(start..i);
            start = i + 1;
            col = 0;
        } else {
            let advance = g.width();
            if col + advance > usize::from(width) && i > start {
                lines.push(start..i);
                start = i;
                col = 0;
            }
            col += advance;
        }
    }
    lines.push(start..e.text().len());
    let active = lines
        .partition_point(|r| r.start <= e.cursor())
        .saturating_sub(1);
    (lines, active)
}

pub(super) fn place(e: &mut Editor, line: Range<usize>, col: usize) -> Result<(), Reject> {
    let text = e.text().get(line.clone()).ok_or(Reject::Stale)?;
    let mut used = 0;
    let mut position = line.start;
    let soft = e.text()[line.end..]
        .chars()
        .next()
        .is_some_and(|c| c != '\n');
    for g in text.graphemes(true) {
        used += g.width();
        if used > col || soft && position + g.len() == line.end {
            break;
        }
        position += g.len();
    }
    e.place(position, false);
    Ok(())
}
pub(super) fn vertical(e: &mut Editor, width: u16, delta: isize) {
    let (lines, active) = rows(e, width);
    let col = e.text()[lines[active].start..e.cursor()].width();
    let next = active.saturating_add_signed(delta).min(lines.len() - 1);
    if next != active {
        let _ = place(e, lines[next].clone(), col);
    }
}

impl Grid {
    pub(super) fn draw_multiline(&mut self, f: &mut Frame, s: &Session, e: &Editor, a: Rect) {
        let t = s.theme();
        let title = s.form().current().map_or("编辑", |f| &f.label);
        strong(f, row(a, 0), title, t.accent);
        let buttons = if self.touch { 2 } else { 1 };
        let visible = a.height - buttons - 2;
        self.page_step = usize::from(visible.saturating_sub(1)).max(1);
        self.editor_width = a.width - 3;
        let (lines, active) = rows(e, self.editor_width);
        let first = active
            .saturating_sub(usize::from(visible) / 2)
            .min(lines.len().saturating_sub(visible.into()));
        let selection = e.selection();
        for (i, line) in lines.iter().enumerate().skip(first).take(visible.into()) {
            let rect = row(a, (i - first) as u16 + 1);
            paint(f, rect, t.foreground, t.surface);
            let text = skip(rect, 1);
            put(f, text, &e.text()[line.clone()], t.foreground);
            let left = selection.start.clamp(line.start, line.end);
            let right = selection.end.clamp(line.start, line.end);
            if right > left {
                let mut r = skip(text, e.text()[line.start..left].width() as u16);
                let part = &e.text()[left..right];
                r.width = part.width().min(usize::from(r.width)) as u16;
                paint(f, r, t.background, t.positive);
                put(f, r, part, t.background);
            }
            if i == active {
                let col = e.text()[line.start..e.cursor()].width() as u16;
                f.set_cursor_position((text.x + col, text.y));
            }
            self.hits.push(Hit {
                rect: text,
                target: Target::Line {
                    start: line.start,
                    end: line.end,
                },
            });
        }
        let status = row(a, visible + 1);
        if s.notice().error {
            put(f, status, &s.notice().text, t.error);
        } else {
            put(
                f,
                status,
                &format!("行 {} / {}", active + 1, lines.len()),
                t.muted,
            );
        }
        let y = a.bottom() - buttons;
        if self.touch {
            let mut x = a.x;
            for (i, (label, key)) in [
                ("全选", Key::Ctrl('a')),
                ("换行", Key::Enter),
                ("取消", Key::Escape),
                ("确认", Key::Confirm),
            ]
            .into_iter()
            .enumerate()
            {
                let end = a.x + (u32::from(a.width) * (i + 1) as u32 / 4) as u16;
                let rect = Rect::new(x, y, end - x, buttons);
                paint(
                    f,
                    rect,
                    t.accent,
                    if i % 2 == 0 { t.background } else { t.surface },
                );
                let cues = s.control_cues(Metrics::touch(a.width, a.height));
                soft_key(f, rect, label, cues, t);
                self.hits.push(Hit {
                    rect,
                    target: Target::Press(key),
                });
                x = end;
            }
        } else {
            put(
                f,
                row(a, a.height - 1),
                if a.width < 40 {
                    "^D 确认  Esc 取消"
                } else {
                    "Enter 换行  ^D 确认  Esc 取消  ^S 保存"
                },
                t.muted,
            );
        }
    }
}
