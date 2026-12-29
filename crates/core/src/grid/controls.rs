use super::{Cells, Region, Scene};
use crate::{
    Action, Align, Control, Density, Field, Highlight, Intent, Layout, Presentation, Session,
    Value, layout::tracks,
};
use unicode_width::UnicodeWidthStr;

/// A measurement walks the same tracks as painting, without emitting ink
/// or controls. Stop at the first overflow, even for very long forms.
#[derive(Clone, Copy)]
enum Pass {
    Measure(usize),
    Compact,
    Details,
}

impl Pass {
    fn measures(self) -> bool {
        matches!(self, Self::Measure(_))
    }

    fn overflow(self, y: usize) -> bool {
        matches!(self, Self::Measure(bottom) if y > bottom)
    }
}

// Compact prompts often list accepted inputs. Prefer intact terms across
// lines if this costs no extra rows. Keep the original accessible name.
#[cfg(feature = "components")]
fn prompt_lines(label: &str, width: usize) -> Vec<&str> {
    let fallback = super::wrap(label, width);
    if fallback.len() < 2 || !label.contains('、') {
        return fallback;
    }
    let mut lines = Vec::new();
    let (mut start, mut end, mut cells) = (0, 0, 0);
    for part in label.split_inclusive('、') {
        let size = part.width();
        if size > width {
            return fallback;
        }
        if cells + size > width {
            lines.push(&label[start..end]);
            start = end;
            cells = 0;
        }
        cells += size;
        end += part.len();
    }
    lines.push(&label[start..]);
    if lines.len() <= fallback.len() {
        lines
    } else {
        fallback
    }
}

impl Scene {
    pub(super) fn fields(&mut self, s: &Session, area: Cells) -> usize {
        if s.layout().is_none() && s.form().fields().is_empty() {
            self.put(area.line(0), "暂无设置", self.theme.muted);
            return area.y + 1;
        }
        let pass = match self.style.density {
            Density::Compact => Pass::Compact,
            Density::Comfortable => Pass::Details,
            Density::Auto if self.metrics.touch_mode() => Pass::Details,
            Density::Auto => {
                let bottom = area.end();
                if self.arrange(s, area, Pass::Measure(bottom)) <= bottom {
                    Pass::Details
                } else {
                    Pass::Compact
                }
            }
        };
        self.arrange(s, area, pass)
    }

    fn arrange(&mut self, s: &Session, area: Cells, pass: Pass) -> usize {
        self.feedback_end = None;
        if let Some(layout) = s.layout() {
            return if layout.visible(s.form()) {
                self.place(s, layout, area, pass)
            } else {
                area.y
            };
        }
        let mut y = area.y;
        for i in 0..s.form().fields().len() {
            if i > 0 {
                y += self.row_gap(area, y, None);
            }
            y = self.field(s, i, Cells { y, ..area }, pass);
            if pass.overflow(y) {
                break;
            }
        }
        y
    }

    fn row_gap(&self, area: Cells, end: usize, local: Option<u16>) -> usize {
        let gap = usize::from(
            local
                .unwrap_or(self.style.row_gap)
                .min(self.metrics.rows / 4),
        );
        // An inline error may occupy one reserved blank row. It cannot
        // eat a neighbour's space or overlap a border or another column.
        let used = self
            .feedback_end
            .is_some_and(|(x, y)| end == y && (area.x..area.right()).contains(&x));
        gap.saturating_sub(usize::from(used))
    }

    fn place(&mut self, s: &Session, layout: &Layout, area: Cells, pass: Pass) -> usize {
        let mut y = area.y;
        let gap = self.style.column_gap;
        let floor = (self.metrics.min_w * 2).max(12);
        match layout {
            #[cfg(feature = "motion")]
            Layout::Transition {
                index,
                effects,
                child,
            } => {
                let before = (self.ink.len(), self.nodes.len(), self.layers.len());
                let end = self.place(s, child, area, pass);
                if !pass.measures()
                    && end > y
                    && !self.clock.is_snapshot()
                    && !self.clock.reduced
                    && s.preferences().motion
                    && effects.duration_ms != 0
                {
                    self.start_transition(s, *index, effects, Cells { h: end - y, ..area }, before);
                }
                end
            }
            #[cfg(feature = "components")]
            Layout::When { child, .. } | Layout::Show { child, .. } => {
                if layout.visible(s.form()) {
                    self.place(s, child, area, pass)
                } else {
                    y
                }
            }
            #[cfg(feature = "components")]
            Layout::Widget { index, .. } => self.paint_component(s, *index, area, pass.measures()),
            Layout::Frame {
                border,
                padding,
                tone,
                child,
            } => {
                let room = (area.w - floor) / 2;
                let edges = border
                    .unwrap_or(self.style.border)
                    .edges()
                    .filter(|_| room > 0);
                let edge = u16::from(edges.is_some());
                let x = edge + padding[0].min(room - edge);
                let inset = usize::from(edge) + usize::from(padding[1].min(self.metrics.rows / 4));
                let inside = Cells::new(
                    area.x + x,
                    y + inset,
                    area.w - 2 * x,
                    area.h.saturating_sub(2 * inset),
                );
                let end = self.place(s, child, inside, pass) + inset;
                if !pass.measures()
                    && let Some([tl, bar, tr, vertical, bl, br]) = edges
                {
                    let color = tone.map_or(self.theme.line, |t| t.color(self.theme));
                    let rule = bar.to_string().repeat(usize::from(area.w - 2));
                    self.put(area.line(0), &format!("{tl}{rule}{tr}"), color);
                    let vertical = vertical.to_string();
                    for row in 1..end - y - 1 {
                        self.put(area.line(row).sub(0, 1), &vertical, color);
                        self.put(area.line(row).tail(1), &vertical, color);
                    }
                    self.put(area.line(end - y - 1), &format!("{bl}{rule}{br}"), color);
                }
                end
            }
            Layout::Paragraph { index, paragraph } => {
                if pass.measures() {
                    return y + paragraph.height(area.w);
                }
                let lines =
                    super::prose::Lines::new(std::slice::from_ref(paragraph), area.w, usize::MAX);
                self.prose(&format!("text:{index}"), area, &lines)
            }
            Layout::Field { index } => self.field(s, *index, area, pass),
            Layout::Split {
                #[cfg(feature = "widgets")]
                ratio_key,
                weights,
                minima,
                children,
            } => {
                if !children[0].visible(s.form()) {
                    return self.place(s, &children[1], area, pass);
                }
                if !children[1].visible(s.form()) {
                    return self.place(s, &children[0], area, pass);
                }
                let [left, right] = minima.map(|n| n.max(floor));
                if u32::from(left) + u32::from(right) + u32::from(gap) > u32::from(area.w) {
                    let end = self.place(s, &children[0], area, pass);
                    let y = end + self.row_gap(area, end, None);
                    return self.place(s, &children[1], Cells { y, ..area }, pass);
                }
                let pair = area.w - gap;
                let [a, b] = weights.map(u32::from);
                #[cfg(feature = "widgets")]
                let [a, b] = if let Some(Control::Stepper { value, .. }) = ratio_key
                    .as_deref()
                    .and_then(|id| s.form().get(id))
                    .map(|f| &f.control)
                {
                    [*value as u32, 100 - *value as u32]
                } else {
                    [a, b]
                };
                let width = ((u32::from(pair) * a / (a + b)) as u16).clamp(left, pair - right);
                let end = self.place(s, &children[0], area.sub(0, width), pass);
                end.max(self.place(s, &children[1], area.skip(width + gap), pass))
            }
            Layout::Grid {
                columns,
                min_width,
                children,
            } => {
                let min = (*min_width).max(floor);
                let mut visible = children.iter().filter(|child| child.visible(s.form()));
                let count = tracks(
                    area.w.into(),
                    gap.into(),
                    min.into(),
                    (*columns).min(visible.clone().count()),
                );
                let total = usize::from(area.w) - (count - 1) * usize::from(gap);
                let width = total / count;
                let spare = total % count;
                while let Some(first) = visible.next() {
                    if y > area.y {
                        y += self.row_gap(area, y, None);
                    }
                    let mut end = y;
                    for (i, child) in std::iter::once(first)
                        .chain(visible.by_ref().take(count - 1))
                        .enumerate()
                    {
                        // Assign indivisible cells from the leading edge. The
                        // last column ends flush, even on a 65535-cell surface.
                        let x = i * (width + usize::from(gap)) + i.min(spare);
                        let w = width + usize::from(i < spare);
                        let cell = Cells::new(area.x + x as u16, y, w as u16, area.h);
                        end = end.max(self.place(s, child, cell, pass));
                    }
                    y = end;
                    if pass.overflow(y) {
                        break;
                    }
                }
                y
            }
            Layout::Section { children, gap, .. } | Layout::Stack { children, gap } => {
                if let Layout::Section {
                    title,
                    index,
                    level,
                    style,
                    ..
                } = layout
                {
                    let style = style.unwrap_or_else(|| self.hierarchy.at(&self.style, *level));
                    let heading = crate::layout::paragraph(title).style(style);
                    y += if pass.measures() {
                        heading.height(area.w)
                    } else {
                        self.heading(format!("section:{index}"), area.line(0), &heading, *level)
                    };
                }

                let start = y;
                for child in children {
                    if !child.visible(s.form()) {
                        continue;
                    }
                    let next = y + if y > start {
                        self.row_gap(area, y, *gap)
                    } else {
                        0
                    };
                    let end = self.place(s, child, Cells { y: next, ..area }, pass);
                    if end > next {
                        y = end;
                    }
                    if pass.overflow(y) {
                        break;
                    }
                }
                y
            }
        }
    }

    #[cfg(feature = "components")]
    fn control_hint(&mut self, s: &Session, rect: Cells, lines: &[&str], error: Option<&str>) {
        let color = if error.is_some() {
            self.theme.error
        } else {
            self.theme.muted
        };
        let area = Cells {
            y: rect.end(),
            h: lines.len(),
            ..rect
        }
        .skip(self.control_inset(rect.w) + 2);
        for (offset, text) in lines.iter().enumerate() {
            self.put(area.line(offset), text, color);
        }
        if let Some(message) = error {
            self.inline_status(s, area, message);
        }
    }

    // A minimal page can use the actual line below the field as its
    // accessible alert. TTYs need a pinned copy if the field is clipped.
    fn inline_status(&mut self, s: &Session, area: Cells, error: &str) {
        let chrome = s.current_chrome();
        if !self.terminal_host
            && !chrome.status
            && chrome.errors
            && area.h != 0
            && self.notice.error
            && self.notice.text == error
            && self.region("status").is_none()
        {
            self.nodes
                .push(Region::new("status", area, "status", error));
        }
    }

    fn field(&mut self, s: &Session, i: usize, area: Cells, pass: Pass) -> usize {
        let end = self.draw_field(s, i, area, pass);
        if self.notice.error && s.errors().get(&s.form().fields()[i].id) == Some(&self.notice.text)
        {
            self.feedback_end = Some((area.x, end));
        }
        end
    }

    fn draw_field(&mut self, s: &Session, i: usize, area: Cells, pass: Pass) -> usize {
        let field = &s.form().fields()[i];
        let theme = self.theme;
        let selected = s.form().focus_index() == Some(i);
        let error = s.errors().get(&field.id);
        let visible = field.control.formatted();
        let cues = s.cues_for(&field.id, self.cues);
        let touch = self.metrics.touch_mode();
        // Pixel hosts can center ink on a half-row. A terminal needs an
        // extra row only when a single line would have asymmetric padding.
        // Keep touch minima independent of this style preference.
        let roomy = self.style.density == Density::Comfortable && !field.style.compact_height;
        let rows_for = |lines: usize| {
            let preferred = if roomy && lines == 1 {
                2 + usize::from(self.terminal_host)
            } else {
                lines
            };
            preferred.max(usize::from(self.metrics.min_h))
        };
        let h = rows_for(1);
        let button = self.metrics.min_w.max(3);
        let disabled = field.disabled
            || (s.button_blocked(&field.id) && matches!(field.control, Control::Button));
        let locked = disabled || field.read_only;
        #[cfg(feature = "components")]
        if field.presentation == Some(Presentation::Prompt) && !locked {
            // Reserve space for the full hint at large text sizes. Base
            // height on the label, never on pasted URLs or private values.
            let inset = self.control_inset(area.w);
            let inner = area.w - 2 * inset;
            let pad = if field.label.width() + 4 <= usize::from(inner) {
                2
            } else {
                1
            };
            let width = inner - pad * 2;
            let label = prompt_lines(&field.label, width.max(2).into());
            let rect = Cells {
                h: rows_for(label.len()),
                ..area
            };
            let hints = error
                .or_else(|| {
                    (!field.help.is_empty() && matches!(pass, Pass::Details | Pass::Measure(_)))
                        .then_some(&field.help)
                })
                .map(|text| super::wrap(text, usize::from(area.w - inset - 2)))
                .unwrap_or_default();
            if !pass.measures() {
                let ink = if error.is_some() {
                    theme.error
                } else if selected {
                    self.style.focus.color(theme)
                } else {
                    theme.muted
                };
                self.fill_control(
                    rect,
                    if visible.is_empty() { label.len() } else { 1 },
                    theme.surface,
                );
                if selected {
                    self.strong(rect.sub(0, 1), &self.style.symbols.focus.to_string(), ink)
                }
                let inside = rect.sub(inset, inner);
                let [left, right] = cues.editor;
                self.strong(inside.sub(0, 1), &left.to_string(), ink);
                self.strong(inside.tail(1), &right.to_string(), ink);
                let text = inside.skip(pad).sub(0, width);
                if self.terminal_host && selected {
                    self.terminal_entry = Some(text);
                }
                if visible.is_empty() {
                    for (line, part) in label.iter().enumerate() {
                        let band = if label.len() == 1 {
                            text
                        } else {
                            text.line(line + (rect.h - label.len()) / 2)
                        };
                        self.put(band, part, theme.muted)
                    }
                } else {
                    self.put(
                        text,
                        &visible,
                        field
                            .style
                            .tone
                            .unwrap_or(crate::Tone::Foreground)
                            .color(theme),
                    )
                }
                let mut node = Region::new(
                    format!("field:{}", field.id),
                    rect,
                    field.control.role(),
                    &field.label,
                );
                node.value = visible;
                node.intent = Some(Intent::on(&field.id, Action::Activate));
                node.invalid = error.is_some();
                node.help = error.unwrap_or(&field.help).clone();
                self.nodes.push(node);
                self.control_hint(s, rect, &hints, error.map(String::as_str));
            }
            return rect.end() + hints.len();
        }
        #[cfg(feature = "components")]
        if matches!(
            field.presentation,
            Some(Presentation::Command | Presentation::Primary | Presentation::Disclosure)
        ) {
            let primary = field.presentation == Some(Presentation::Primary);
            let expanded = match field.control {
                Control::Switch { value } => Some(value),
                _ => None,
            };
            let label = match expanded {
                Some(true) => format!("▾ {}", field.label),
                Some(false) => format!("▸ {}", field.label),
                None => field.label.clone(),
            };
            let inset = self.control_inset(area.w);
            let width = area.w - 2 * inset - 4;
            let lines = super::wrap(&label, width.into());
            let rows = rows_for(lines.len());
            let rect = Cells { h: rows, ..area };
            let show_help =
                !field.help.is_empty() && matches!(pass, Pass::Details | Pass::Measure(_));
            let help = error.or_else(|| show_help.then_some(&field.help));
            let hints = help
                .map(|t| super::wrap(t, usize::from(area.w - inset - 2)))
                .unwrap_or_default();
            if !pass.measures() {
                let color = if locked {
                    theme.muted
                } else if primary {
                    field.style.tone.unwrap_or(crate::Tone::Accent).color(theme)
                } else if selected {
                    self.style.focus.color(theme)
                } else {
                    field.style.tone.unwrap_or(cues.action).color(theme)
                };
                let filled =
                    !locked && (primary || selected && self.style.highlight == Highlight::Fill);
                let ink = if filled { theme.background } else { color };
                self.fill_control(
                    rect,
                    lines.len(),
                    if filled { color } else { theme.surface },
                );
                if selected {
                    self.strong(rect.sub(0, 1), &self.style.symbols.focus.to_string(), ink);
                }
                let span = rect.sub(inset, rect.w - 2 * inset);
                let [left, right] = if locked { cues.disabled } else { cues.button };
                let align = field.style.button_align.unwrap_or(if expanded.is_some() {
                    Align::Start
                } else {
                    self.style.button_align
                });
                if primary && align == Align::Center && lines.len() == 1 {
                    let text = format!("{left} {label} {right}");
                    self.center(span, &text, ink);
                } else {
                    self.strong(span.sub(0, 1), &left.to_string(), ink);
                    self.strong(span.tail(1), &right.to_string(), ink);
                    for (line, text) in lines.iter().enumerate() {
                        // Use the same vertical extent for a one-line label
                        // and its edges. Each host centers ink inside the run.
                        let band = if lines.len() == 1 {
                            rect
                        } else {
                            rect.line(line + (rows - lines.len()) / 2)
                        };
                        self.write(
                            band.sub(inset + 2, width),
                            text,
                            ink,
                            primary || selected || field.style.bold,
                            align,
                        );
                    }
                }
                let mut node = Region::command(
                    format!("field:{}", field.id),
                    rect,
                    &field.label,
                    Intent::on(&field.id, Action::Activate),
                );
                node.expanded = expanded;
                node.disabled = locked;
                node.invalid = error.is_some();
                node.help = error.unwrap_or(&field.help).clone();
                self.nodes.push(node);
                self.control_hint(s, rect, &hints, error.map(String::as_str));
            }
            return rect.end() + hints.len();
        }
        let inset = self.control_inset(area.w);
        let label_start = inset + 2;
        let key_width =
            (field.label.width() + usize::from(label_start + 1)).max(self.metrics.min_w.into());
        let is_number = matches!(field.control, Control::Stepper { .. }) && !locked;
        // Reserve the widest endpoint, not just today's digit count. A tap
        // across 9 -> 10 must not move the next button under the pointer.
        let digits = if let Control::Stepper { min, max, unit, .. } = &field.control {
            min.to_string().len().max(max.to_string().len())
                + unit.width()
                + usize::from(!unit.is_empty())
        } else {
            0
        };
        // The unit separator may yield before a whole label or a touch
        // target. Keep both the required width and the preferred width
        // independent of the current value.
        let separator = matches!(&field.control, Control::Stepper { unit, .. } if !unit.is_empty());
        let need = if is_number {
            let tight = digits - usize::from(separator);
            button * 2 + self.metrics.min_w.max(tight.min(12) as u16 + 2).max(5)
        } else {
            self.metrics.min_w.max(8)
        };
        let stack = area.w < label_start + 1 + need
            || (touch || area.w < 24) && key_width + usize::from(need) > usize::from(area.w);
        let split = is_number && area.w < need;
        let label_rows = if stack {
            super::wrap(&field.label, usize::from(area.w - label_start)).len()
        } else {
            0
        };
        let body = Cells::new(area.x, area.y + label_rows, area.w, h);
        let mut end = body.end();
        if split {
            end += h;
        }
        let help = !field.help.is_empty() || !touch && self.style.row_gap == 0;
        if pass.measures() {
            debug_assert!(!touch);
            return end
                + error.map_or_else(
                    || usize::from(help),
                    |e| {
                        super::wrap(
                            &format!("{} {e}", self.style.symbols.invalid),
                            usize::from(area.w - inset),
                        )
                        .len()
                    },
                );
        }
        let id = format!("field:{}", field.id);
        let filled = selected && self.style.highlight == Highlight::Fill;
        let accent = self.style.focus.color(theme);
        let bg = if filled { accent } else { theme.background };
        let fg = if filled {
            theme.background
        } else if disabled {
            theme.muted
        } else if selected {
            accent
        } else {
            field
                .style
                .tone
                .map_or(theme.foreground, |tone| tone.color(theme))
        };
        let symbols = self.style.symbols;
        let action = field.style.tone.unwrap_or(cues.action).color(theme);
        let indicator = if error.is_some() {
            symbols.invalid
        } else if s.modified(&field.id) {
            symbols.modified
        } else {
            ' '
        };
        let segments = match &field.control {
            Control::Choice { options, .. }
                if field.presentation == Some(Presentation::Segments) && !locked =>
            {
                options
                    .iter()
                    .map(|o| (o.label.width() + 2).max(self.metrics.min_w.into()))
                    .sum::<usize>()
            }
            _ => 0,
        };
        if filled {
            self.fill_control(
                Cells {
                    h: end - area.y,
                    ..area
                },
                label_rows + if split { h + 1 } else { 1 },
                bg,
            );
        }
        let label_row = if stack { area.line(0) } else { body };
        if selected {
            self.strong(label_row.sub(0, 1), &symbols.focus.to_string(), fg);
        }
        if indicator != ' ' {
            self.strong(
                label_row.sub(inset, 1),
                &indicator.to_string(),
                if filled {
                    fg
                } else if error.is_some() {
                    theme.error
                } else {
                    theme.warning
                },
            );
        }
        let value = if stack {
            self.paragraph(
                area.x + label_start,
                area.y,
                area.w - label_start,
                &field.label,
                fg,
            );
            body
        } else {
            let label_room = key_width
                .min(usize::from(area.w.saturating_sub(need)))
                .max(usize::from(label_start + 1)) as u16;
            // Fit a complete segmented control or slider if it fits beside
            // the label. Avoid switching to a menu at the half-way mark.
            let free = area.w - label_room;
            let natural = if segments > 0 && segments <= usize::from(free) {
                // Give neighboring option marks a gutter when it fits.
                let count = match &field.control {
                    Control::Choice { options, .. } => options.len(),
                    _ => 0,
                };
                (segments + count * 2).min(usize::from(free)) as u16
            } else if (!touch || self.cols >= 70)
                && is_number
                && field.presentation == Some(Presentation::Slider)
            {
                let track = self.metrics.min_w.max(5);
                let number = (digits.min(12) as u16 + 4).max(self.metrics.min_w);
                button * 2 + track + number
            } else if is_number {
                button * 2 + digits.min(12) as u16 + 2
            } else {
                visible.width().min(usize::from(free)) as u16
            };
            let w = self
                .style
                .value_width
                .unwrap_or_else(|| (area.w / 2).min(34).max(natural))
                .max(need)
                .min(free);
            let label = body.sub(label_start, area.w - w - label_start);
            // A segmented field also opens a picker from its label.
            let menu = segments != 0 && segments <= usize::from(w);
            let label_width = if menu {
                label.w.saturating_sub(1)
            } else {
                label.w
            };
            self.write(
                label.sub(0, label_width),
                &field.label,
                fg,
                field.style.bold,
                Align::Start,
            );
            if menu {
                self.strong(
                    label.sub(
                        (field.label.width() + 1).min(usize::from(label.w - 1)) as u16,
                        1,
                    ),
                    &symbols.dropdown.to_string(),
                    if filled { fg } else { action },
                );
            }
            body.tail(w)
        };
        let mut primary = Region::new(id, body, field.control.role(), &field.label);
        primary.value = visible.clone();
        primary.disabled = disabled;
        primary.invalid = error.is_some();
        primary.help = error.unwrap_or(&field.help).clone();
        primary.intent = Some(Intent::on(&field.id, Action::Activate));
        if locked {
            let lock = if disabled { "禁用" } else { "只读" };
            self.put(value, &format!("{lock} {visible}"), fg);
            primary.role = "read";
            primary.value = format!("{lock}，{visible}");
            primary.intent = (!disabled).then(|| Intent::on(&field.id, Action::Focus));
            self.nodes.push(primary);
        } else {
            match &field.control {
                Control::Stepper {
                    value: current,
                    min,
                    max,
                    unit,
                } => {
                    // Let ordinary steppers use a symmetric key on either
                    // side. Preserve the editor and any slider track first.
                    let button = if field.presentation == Some(Presentation::Slider) {
                        button
                    } else {
                        let middle = need - 2 * button;
                        button.max((value.w.saturating_sub(middle) / 2).min(7))
                    };
                    let (minus, center, plus) = if split {
                        let row = Cells {
                            y: body.end(),
                            ..body
                        };
                        (row.sub(0, row.w / 2), value, row.skip(row.w / 2))
                    } else {
                        (
                            value.sub(0, button),
                            value.sub(button, value.w - 2 * button),
                            value.tail(button),
                        )
                    };
                    if value.x > body.x {
                        let left = body.sub(0, value.x - body.x);
                        self.nodes.push(
                            Region::command(
                                format!("label:{}", field.id),
                                left,
                                &field.label,
                                Intent::on(&field.id, Action::Focus),
                            )
                            .label_only(),
                        );
                    }
                    self.adjust(minus, field, false, *current <= *min, cues);
                    let track_min = self.metrics.min_w.max(5);
                    let editor = digits.min(100) as u16 + 2;
                    let wants_track = field.presentation == Some(Presentation::Slider)
                        && (!touch || self.cols >= 70)
                        && max > min;
                    // A 36-column touch panel can fit a 6-cell track, a
                    // 6-cell |18px| editor and two 6-cell buttons. Sacrifice
                    // the unit separator before dropping a usable track.
                    let compact = separator
                        && (center.w < editor
                            || (wants_track
                                && center.w + 1 == track_min + editor
                                && editor > self.metrics.min_w));
                    let room = center
                        .w
                        .saturating_sub((editor - u16::from(compact)).max(self.metrics.min_w));
                    if wants_track && room >= track_min {
                        let track = center.sub(0, room);
                        let span = i64::from(*max) - i64::from(*min);
                        let mark =
                            (i64::from(*current) - i64::from(*min)) * i64::from(room - 1) / span;
                        let rail = format!(
                            "{}{}{}",
                            symbols.filled.to_string().repeat(mark as usize),
                            symbols.thumb,
                            symbols
                                .rail
                                .to_string()
                                .repeat(usize::from(room) - mark as usize - 1)
                        );
                        self.put(track, &rail, if filled { fg } else { action });
                        let mut slider = Region::command(
                            format!("range:{}", field.id),
                            track,
                            &field.label,
                            Intent::on(&field.id, Action::Set(Value::Number(*current))),
                        );
                        slider.role = "slider";
                        slider.range = Some([*min, *current, *max]);
                        slider.value = visible.clone();
                        slider.help = primary.help.clone();
                        self.nodes.push(slider);
                        primary.rect = center.skip(room);
                    } else {
                        primary.rect = center;
                    }
                    self.fill_control(primary.rect, 1, theme.surface);
                    let tight;
                    let caption = if compact {
                        tight = format!("{current}{unit}");
                        &tight
                    } else {
                        &visible
                    };
                    let entry = self.framed(
                        primary.rect,
                        caption,
                        cues.editor,
                        if error.is_some() {
                            theme.error
                        } else {
                            field
                                .style
                                .tone
                                .map_or(theme.foreground, |t| t.color(theme))
                        },
                        true,
                    );
                    if self.terminal_host && selected {
                        self.terminal_entry = Some(entry);
                    }
                    self.nodes.push(primary);
                    self.adjust(plus, field, true, *current >= *max, cues);
                }
                Control::Choice {
                    options,
                    value: current,
                } if segments > 0 && segments <= usize::from(value.w) => {
                    if body.x < value.x {
                        primary.rect = body.sub(0, value.x - body.x);
                        self.nodes.push(primary);
                    }
                    let mut rest = value;
                    let spare = usize::from(value.w) - segments;
                    for (n, opt) in options.iter().enumerate() {
                        let active = opt.key == *current;
                        let w = (opt.label.width() + 2).max(self.metrics.min_w.into()) as u16;
                        let extra = spare / options.len() + usize::from(n < spare % options.len());
                        let part = rest.sub(0, w + extra as u16);
                        let display = format!("{} {}", cues.mark(active), opt.label);
                        let color = if active {
                            field.style.tone.unwrap_or(cues.selected).color(theme)
                        } else {
                            action
                        };
                        self.fill_control(
                            part,
                            1,
                            if active {
                                theme.surface
                            } else {
                                theme.background
                            },
                        );
                        self.write(
                            part,
                            &display,
                            color,
                            active || field.style.bold,
                            Align::Center,
                        );
                        let mut entry = Region::command(
                            format!("option:{}:{n}", field.id),
                            part,
                            format!("{}，{}", field.label, opt.label),
                            Intent::on(&field.id, Action::Set(Value::Text(opt.key.clone()))),
                        );
                        entry.role = "option";
                        entry.checked = Some(active);
                        entry.help = error.unwrap_or(&field.help).clone();
                        if active && selected && body.x == value.x {
                            self.focus = entry.id.clone();
                        }
                        self.nodes.push(entry);
                        rest = rest.skip(part.w);
                    }
                }
                _ => {
                    let display = match &field.control {
                        Control::Choice { .. } => format!("{} {visible}", symbols.dropdown),
                        Control::Switch { value } => {
                            primary.checked = Some(*value);
                            primary.intent = Some(Intent::on(&field.id, Action::Toggle));
                            field
                                .style
                                .switch
                                .unwrap_or(self.style.switches)
                                .display(*value, &visible)
                        }
                        Control::Button => symbols.action.into(),
                        Control::Text { .. } if visible.is_empty() => "…".to_string(),
                        _ => visible,
                    };
                    let ink = if error.is_some() { theme.error } else { action };
                    match &field.control {
                        Control::Text { .. } => {
                            self.fill_control(value, 1, theme.surface);
                            let entry = self.framed(value, &display, cues.editor, ink, false);
                            if self.terminal_host && selected {
                                self.terminal_entry = Some(entry);
                            }
                        }
                        Control::Button if symbols.action == crate::Symbols::default().action => {
                            self.keycap(value, "执行", cues, false, ink);
                        }
                        Control::Switch { .. } => {
                            // The checked mark and its label form one toggle.
                            // A second, low-contrast track behind just the
                            // state looks like a separate switch on touch hosts.
                            let color = if filled { fg } else { ink };
                            self.write(value, &display, color, field.style.bold, Align::Start);
                        }
                        _ => {
                            self.fill_control(value, 1, theme.surface);
                            self.write(value, &display, ink, field.style.bold, Align::Start);
                        }
                    }
                    if stack {
                        primary.rect = Cells {
                            h: label_rows + h,
                            ..area
                        };
                    }
                    self.nodes.push(primary);
                }
            }
        }
        if let Some(error) = error {
            let text = format!("{} {error}", symbols.invalid);
            let rows = self.paragraph(area.x + inset, end, area.w - inset, &text, theme.error);
            self.inline_status(
                s,
                Cells {
                    y: end,
                    h: rows,
                    ..area
                }
                .skip(inset),
                error,
            );
            end += rows;
        } else if matches!(pass, Pass::Details) && help {
            if touch {
                end += self.paragraph(
                    area.x + label_start,
                    end,
                    area.w - label_start,
                    &field.help,
                    theme.muted,
                );
            } else {
                self.put(
                    Cells::new(area.x + label_start, end, area.w - label_start, 1),
                    &field.help,
                    theme.muted,
                );
                end += 1;
            }
        }
        end
    }

    fn adjust(&mut self, rect: Cells, field: &Field, add: bool, disabled: bool, cues: crate::Cues) {
        let (id, icon, verb, action) = if add {
            ("inc", self.style.symbols.increase, "增加", Action::Increase)
        } else {
            ("dec", self.style.symbols.decrease, "减少", Action::Decrease)
        };
        self.keycap(
            rect,
            &icon.to_string(),
            cues,
            disabled,
            field.style.tone.unwrap_or(cues.action).color(self.theme),
        );
        let mut r = Region::command(
            format!("{id}:{}", field.id),
            rect,
            format!("{verb}{}", field.label),
            Intent::on(&field.id, action),
        );
        r.disabled = disabled;
        r.value = field.control.formatted();
        self.nodes.push(r);
    }
}

impl Region {
    fn label_only(mut self) -> Self {
        self.role = "label";
        self
    }
}
