//! Measure and paint the same caption without adding chrome to accessible text.
use super::{Cells, Scene, wrap};
use crate::{Align, ButtonCue, Cues, Field, Highlight, Intent, Presentation, Session, Tone};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

impl Session {
    pub(super) fn button_cue(&self, field: &Field) -> ButtonCue {
        if let Some(cue) = field.style.button_cue {
            // Disclosure state owns the leading marker. Never reserve a
            // trailing marker or split its label, even with a shared style.
            if field.presentation == Some(Presentation::Disclosure) && cue != ButtonCue::Framed {
                return ButtonCue::Plain;
            }
            return cue;
        }
        if !self.components.directional_buttons {
            return ButtonCue::Framed;
        }
        match field.presentation {
            Some(Presentation::Primary | Presentation::Disclosure) => ButtonCue::Plain,
            _ => match self.components.commands.get(&field.id) {
                Some(Intent::Back) => ButtonCue::Back,
                Some(Intent::Navigate { .. } | Intent::Home | Intent::Forward) => {
                    ButtonCue::Navigate
                }
                _ => ButtonCue::Framed,
            },
        }
    }
}

/// The frame and the icon share the same reserved focus gutter. A summary
/// may need extra lines, but never steals cells from an otherwise fitting name.
pub(super) struct Caption<'a> {
    field: &'a Field,
    cue: ButtonCue,
    disclosure: bool,
    lines: Vec<&'a str>,
    summary: Vec<&'a str>,
    stacked: bool,
    leading: Option<(char, u16)>,
    trailing: Option<char>,
    inset: u16,
}

impl<'a> Caption<'a> {
    pub(super) fn measure(
        scene: &Scene,
        width: u16,
        field: &'a Field,
        cue: ButtonCue,
        expanded: Option<bool>,
        label: &'a str,
    ) -> Self {
        let inset = scene.control_inset(width);
        let inner = width - inset * 2;
        let ascii = scene.style.symbols.ascii_markers();
        let (name, value) = match cue {
            ButtonCue::MenuValue | ButtonCue::NavigateValue => label
                .split_once(" · ")
                .filter(|(name, value)| !name.is_empty() && !value.is_empty()),
            _ => None,
        }
        .unwrap_or((label, ""));
        let down = scene.style.symbols.dropdown;
        let trailing = match cue {
            ButtonCue::Menu | ButtonCue::MenuValue => Some(down),
            ButtonCue::Navigate | ButtonCue::NavigateValue => Some(if ascii { '>' } else { '→' }),
            _ => None,
        };
        let leading = match (expanded, cue) {
            (_, ButtonCue::Framed) => None,
            (Some(true), _) => Some(down),
            (Some(false), _) => Some(if ascii { '>' } else { '▸' }),
            (_, ButtonCue::Back) => Some(if ascii { '<' } else { '←' }),
            (_, ButtonCue::Icon(ch)) if !ascii || ch.is_ascii() => Some(ch),
            _ => None,
        }
        .and_then(|ch| {
            let w = ch.width()?;
            if !(1..=2).contains(&w) || ch.is_whitespace() || ch.is_control() {
                return None;
            }
            // A shortcut's optional ornament should never add a line.
            if matches!(cue, ButtonCue::Icon(_)) && name.width() + w + 1 > usize::from(inner) {
                return None;
            }
            Some((ch, w as u16))
        });
        let reserve = if cue == ButtonCue::Framed {
            4
        } else if let Some((_, w)) = leading {
            w + 1
        } else {
            2 * u16::from(trailing.is_some())
        };
        let room = usize::from(inner.saturating_sub(reserve));
        let lines = wrap(name, room);
        let summary = if value.is_empty() {
            Vec::new()
        } else {
            wrap(value, room)
        };
        let stacked = !summary.is_empty() && name.width() + value.width() + 2 > room;
        Self {
            field,
            cue,
            disclosure: expanded.is_some(),
            lines,
            summary,
            stacked,
            leading,
            trailing,
            inset,
        }
    }

    pub(super) fn height(&self) -> usize {
        self.lines.len() + if self.stacked { self.summary.len() } else { 0 }
    }

    pub(super) fn paint(
        &self,
        scene: &mut Scene,
        rect: Cells,
        selected: bool,
        locked: bool,
        cues: Cues,
    ) {
        let theme = scene.theme;
        let style = self.field.style;
        let primary = self.field.presentation == Some(Presentation::Primary);
        let filled = !locked && (primary || selected && scene.style.highlight == Highlight::Fill);
        let accent = if locked {
            theme.muted
        } else if selected && !primary {
            scene.style.focus.color(theme)
        } else {
            style
                .tone
                .unwrap_or(if primary { Tone::Accent } else { cues.action })
                .color(theme)
        };
        let marker = if filled { theme.background } else { accent };
        let text = if filled || selected || matches!(self.cue, ButtonCue::Back | ButtonCue::Framed)
        {
            marker
        } else {
            style.tone.unwrap_or(Tone::Foreground).color(theme)
        };
        let bg = if filled {
            accent
        } else if self.disclosure && self.cue != ButtonCue::Framed {
            // Channel-wise midpoint. A quieter surface for inline expansion.
            (theme.background & theme.surface)
                + (((theme.background ^ theme.surface) & 0xfefefe) >> 1)
        } else {
            theme.surface
        };
        let height = self.height();
        scene.fill_control(rect, height, bg);
        if selected {
            scene.strong(
                rect.sub(0, 1),
                &scene.style.symbols.focus.to_string(),
                marker,
            );
        }
        let mut span = rect.sub(self.inset, rect.w - self.inset * 2);
        let align = style
            .button_align
            .unwrap_or(if self.trailing.is_some() || self.disclosure {
                Align::Start
            } else {
                scene.style.button_align
            });
        let bold = primary || selected || style.bold;
        if self.cue == ButtonCue::Framed {
            let [left, right] = if locked { cues.disabled } else { cues.button };
            if primary && align == Align::Center && self.lines.len() == 1 {
                scene.center(span, &format!("{left} {} {right}", self.lines[0]), text);
                return;
            }
            scene.strong(span.sub(0, 1), &left.to_string(), marker);
            scene.strong(span.tail(1), &right.to_string(), marker);
            span = span.sub(2, span.w - 4);
        } else if let Some(ch) = self.trailing {
            scene.strong(span.tail(1), &ch.to_string(), marker);
            span.w -= 2;
        }
        let band = |i| {
            if height == 1 {
                span
            } else {
                span.line(i + (rect.h - height) / 2)
            }
        };
        for (i, line) in self.lines.iter().enumerate() {
            let mut row = band(i);
            let mut position = align;
            if let Some((ch, w)) = self.leading {
                let free =
                    usize::from(row.w).saturating_sub(line.width() + usize::from(w) + 1) as u16;
                row = row.skip(match align {
                    Align::Start => 0,
                    Align::Center => free / 2,
                    Align::End => free,
                });
                if i == 0 {
                    scene.strong(row.sub(0, w), &ch.to_string(), marker);
                }
                row = row.skip(w + 1);
                position = Align::Start;
            } else if !self.stacked
                && let Some(value) = self.summary.first()
            {
                row.w -= value.width() as u16 + 2;
            }
            scene.write(row, line, text, bold, position);
        }
        for (i, line) in self.summary.iter().enumerate() {
            let row = if self.stacked {
                self.lines.len() + i
            } else {
                0
            };
            scene.write(
                band(row),
                line,
                if filled { text } else { theme.muted },
                false,
                Align::End,
            );
        }
    }
}
