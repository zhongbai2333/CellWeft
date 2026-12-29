//! Only viewport pixels are retained. Keep the undimmed destination so a
//! reversal never blends an already shaded frame or resurrects its hit map.
use super::{FrameTime, Scene, rgb};
use cellweft_core::grid::{EntranceCue, EntranceSample, TransitionKind, TransitionSample};
use ratatui::{
    buffer::Buffer,
    style::{Color, Modifier, Style},
};

#[derive(Default)]
pub(super) struct Fade {
    target: Option<(u64, Buffer)>,
    from: Option<Buffer>,
}

impl Fade {
    pub(super) fn paint(
        &mut self,
        buf: &mut Buffer,
        scene: &Scene,
        time: Option<FrameTime>,
    ) -> Option<TransitionSample> {
        let Some(time) = time.filter(|_| scene.transition_source() && buf.area.width > 0) else {
            *self = Self::default();
            return None;
        };
        let cue = scene.transition();
        if self
            .target
            .as_ref()
            .is_none_or(|(version, old)| *version != scene.version || old.area != buf.area)
        {
            self.from = self
                .target
                .take()
                .filter(|(version, old)| {
                    old.area == buf.area && cue.is_some_and(|c| c.from_version == *version)
                })
                .map(|(_, pixels)| pixels);
            self.target = Some((scene.version, buf.clone()));
        } else if let Some((_, pixels)) = &mut self.target
            && pixels.content != buf.content
        {
            // Scrolling and live widgets can update the viewport without
            // changing its version. A pure fade needs no additional copy.
            pixels.content.clone_from(&buf.content);
        }
        let Some((cue, frame)) = cue.and_then(|c| c.sample(time.millis).map(|frame| (c, frame)))
        else {
            self.from = None;
            return None;
        };
        let old = self.from.as_ref()?;
        let bg = rgb(scene.theme.background);
        let w = usize::from(buf.area.width);
        if cue.kind == TransitionKind::Page {
            for (row, prior) in buf
                .content
                .chunks_exact_mut(w)
                .zip(old.content.chunks_exact(w))
            {
                // Change the glyphs of an entire row at minimum contrast. In
                // particular never split a wide glyph across two pages.
                if row == prior {
                    continue;
                }
                if frame.outgoing {
                    row.clone_from_slice(prior);
                }
                for cell in row {
                    if cell.symbol() != " " {
                        cell.fg = mix(cell.fg, bg, frame.shade);
                    }
                    cell.bg = mix(cell.bg, bg, frame.shade);
                }
            }
        } else if let Some(rect) = cue.panel {
            let p = frame.progress;
            for (j, (cell, prior)) in buf.content.iter_mut().zip(&old.content).enumerate() {
                let x = (j % w) as u16;
                let y = j / w;
                if x < rect.x || x >= rect.right() || y < rect.y || y >= rect.end() {
                    if prior.symbol() == cell.symbol() {
                        if cell.symbol() != " " {
                            cell.fg = mix(prior.fg, cell.fg, p);
                        }
                        cell.bg = mix(prior.bg, cell.bg, p);
                    }
                } else if cue.kind == TransitionKind::Open {
                    let border =
                        x == rect.x || x + 1 == rect.right() || y == rect.y || y + 1 == rect.end();
                    if border {
                        let u = (x - rect.x) as f32 / rect.w.saturating_sub(1).max(1) as f32;
                        let v = (y - rect.y) as f32 / rect.h.saturating_sub(1).max(1) as f32;
                        let v = if w <= 54 { 1. - v } else { v };
                        let wave = v * 0.54 + ((2. * u - 1.).abs() * 4.).round() * 0.115;
                        cell.fg = mix(
                            rgb(scene.theme.line),
                            cell.fg,
                            ((p - wave * 0.70) / 0.30).clamp(0., 1.),
                        );
                    } else {
                        cell.bg = mix(cell.bg, rgb(scene.theme.line), 0.29 * (1. - p));
                    }
                } else if cell.bg == bg && cell.symbol() != " " {
                    cell.fg = mix(cell.fg, bg, 0.26 * (1. - p));
                }
            }
        }
        Some(frame)
    }
}

/// Take the mark from this frame, without keeping another viewport or
/// introducing a second layout. Even the first key acts on the live page.
pub(super) fn entrance(
    buf: &mut Buffer,
    scene: &Scene,
    cue: &EntranceCue,
    frame: EntranceSample,
    y: u16,
) {
    let view = buf.area;
    let mark = cue.target;
    let (w, h) = (mark.w, mark.h as u16);
    let x = view.x + mark.x;
    let bg = rgb(scene.theme.background);
    if frame.reveal > 0. {
        for row in view.y..view.bottom() {
            for col in view.x..view.right() {
                if cue.label.is_none() && (y..y + h).contains(&row) && (x..x + w).contains(&col) {
                    continue;
                }
                let cell = &mut buf[(col, row)];
                cell.fg = mix(bg, cell.fg, frame.reveal);
                cell.bg = mix(bg, cell.bg, frame.reveal);
            }
        }
        return;
    }
    let travel = |start: u16, end: u16| {
        f32::from(start) + (f32::from(end) - f32::from(start)) * frame.travel
    };
    let left = travel(view.x + (view.width - w) / 2, x).round() as u16;
    let top = travel(view.y + (view.height - h) / 2, y);
    let mut pixels = Vec::new();
    if cue.label.is_none() && frame.label_opacity > 0. {
        pixels.reserve(usize::from(w) * usize::from(h));
        for row in y..y + h {
            let i = buf.index_of(x, row);
            pixels.extend_from_slice(&buf.content[i..i + usize::from(w)]);
        }
    }
    for cell in &mut buf.content {
        cell.reset();
        cell.bg = bg;
    }
    if frame.label_opacity <= 0. {
        return;
    }
    let row = top.round() as u16;
    if let Some(label) = &cue.label {
        let style = Style::default()
            .fg(mix(bg, rgb(scene.theme.accent), frame.label_opacity))
            .add_modifier(Modifier::BOLD);
        buf.set_stringn(left, row, label, w.into(), style);
    } else {
        if frame.label_opacity < 1. {
            for cell in &mut pixels {
                cell.fg = mix(bg, cell.fg, frame.label_opacity);
                cell.bg = mix(bg, cell.bg, frame.label_opacity);
            }
        }
        // A block-art mark can move half a row without blurring its edges.
        // Keep text, including wide glyphs, on whole rows.
        if (2. * top).round() as u32 % 2 == 1
            && pixels
                .iter()
                .all(|c| matches!(c.symbol(), " " | "█" | "▀" | "▄"))
        {
            half_row(buf, &pixels, left, top.floor() as u16, w, h);
            return;
        }
        for (j, line) in pixels.chunks_exact(usize::from(w)).enumerate() {
            let i = buf.index_of(left, row + j as u16);
            buf.content[i..i + line.len()].clone_from_slice(line);
        }
    }
}

// Reassemble adjacent half-blocks at an offset of half a cell. Only the
// decorated pixels move. All hit targets stay on their original rows.
fn half_row(buf: &mut Buffer, pixels: &[ratatui::buffer::Cell], x: u16, y: u16, w: u16, h: u16) {
    for row in 0..=h {
        for col in 0..w {
            let i = usize::from(row) * usize::from(w) + usize::from(col);
            let upper = i
                .checked_sub(usize::from(w))
                .map(|j| &pixels[j])
                .filter(|c| matches!(c.symbol(), "█" | "▄"));
            let lower = pixels.get(i).filter(|c| matches!(c.symbol(), "█" | "▀"));
            let (source, symbol) = match (upper, lower) {
                (Some(c), Some(_)) => (c, "█"),
                (Some(c), None) => (c, "▀"),
                (None, Some(c)) => (c, "▄"),
                _ => continue,
            };
            let cell = &mut buf[(x + col, y + row)];
            cell.clone_from(source);
            cell.set_symbol(symbol);
        }
    }
}

fn mix(c: Color, toward: Color, t: f32) -> Color {
    if let (Color::Rgb(a, b, c), Color::Rgb(x, y, z)) = (c, toward) {
        let ch =
            |base: u8, goal: u8| (f32::from(base) * (1. - t) + f32::from(goal) * t).round() as u8;
        Color::Rgb(ch(a, x), ch(b, y), ch(c, z))
    } else {
        c
    }
}
