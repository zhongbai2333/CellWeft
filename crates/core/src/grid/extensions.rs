use super::{Cells, Region, Scene};
use crate::{
    Action, Align, Control, Field, Intent, Session, Theme, Tone,
    component::{Context, Target},
};
use unicode_width::UnicodeWidthStr;

/// A bounded painter with local (column, row) coordinates. Drawing operations
/// clip to the component. Targets are accepted whole or refused, never clipped.
pub struct Painter<'a> {
    pub(super) scene: &'a mut Scene,
    pub(super) rect: Cells,
    #[cfg(feature = "motion")]
    pub(super) index: usize,
    #[cfg(feature = "motion")]
    pub(super) channel: usize,
    field: Option<&'a Field>,
    cues: crate::Cues,
    first: usize,
    focused: bool,
    // Resolve the current part after *all* targets have been registered.
    focus_ink: Option<(usize, std::ops::Range<usize>)>,
    disabled: bool,
    error: Option<&'a String>,
}

impl<'a> Painter<'a> {
    #[cfg(feature = "motion")]
    pub(super) fn overlay(scene: &'a mut Scene, rect: Cells) -> Self {
        Self {
            cues: scene.cues,
            scene,
            rect,
            index: usize::MAX,
            channel: 0,
            field: None,
            first: 0,
            focused: false,
            focus_ink: None,
            disabled: true,
            error: None,
        }
    }
    pub fn width(&self) -> u16 {
        self.rect.w
    }
    pub fn height(&self) -> usize {
        self.rect.h
    }
    pub fn bounds(&self) -> Cells {
        Cells::new(0, 0, self.width(), self.height())
    }
    pub fn theme(&self) -> Theme {
        self.scene.theme
    }
    /// The current field override, or the page defaults on a display layer.
    pub fn cues(&self) -> crate::Cues {
        self.cues
    }
    /// Resolved responsive style, including focus and ASCII overrides.
    pub fn style(&self) -> &crate::Style {
        &self.scene.style
    }
    /// The bound component's effective disabled state also covers a running task.
    pub fn disabled(&self) -> bool {
        self.disabled
    }
    pub fn color(&self, tone: Tone) -> u32 {
        tone.color(self.theme())
    }

    pub(super) fn clip(&self, r: Cells) -> Option<Cells> {
        let w = r.w.min(self.width().saturating_sub(r.x));
        let h = r.h.min(self.height().saturating_sub(r.y));
        if w == 0 || h == 0 {
            return None;
        }
        Some(Cells::new(self.rect.x + r.x, self.rect.y + r.y, w, h))
    }
    /// Fill cells with an sRGB 0xRRGGBB color.
    pub fn fill(&mut self, rect: Cells, color: u32) {
        if let Some(r) = self.clip(rect) {
            self.scene.fill(r, color & 0xffffff);
        }
    }
    pub fn text(&mut self, x: u16, y: usize, text: &str, tone: Tone) {
        self.write(
            Cells::new(x, y, self.width(), 1),
            text,
            self.color(tone),
            false,
            Align::Start,
        )
    }
    /// Draw a single line in a local rectangle. Wide graphemes are indivisible.
    pub fn write(&mut self, rect: Cells, text: &str, color: u32, bold: bool, align: Align) {
        if let Some(r) = self.clip(rect) {
            let text = text.split(['\n', '\r']).next().unwrap_or_default();
            self.scene.write(r, text, color & 0xffffff, bold, align);
        }
    }
    /// Draw a centered, static wordmark. On the first frame of a session
    /// with an entrance, these cells are also the destination of the mark.
    #[cfg(feature = "motion")]
    pub fn wordmark(&mut self, y: usize, text: &str) {
        let h = text.lines().count().min(self.height().saturating_sub(y));
        let width = text.lines().map(str::width).max().unwrap_or_default();
        if h == 0 || width == 0 {
            return;
        }
        let row = Cells::new(0, y, self.width(), h);
        for (i, line) in text.lines().take(h).enumerate() {
            self.write(row.line(i), line, self.theme().accent, true, Align::Center);
        }
        if width <= usize::from(row.w) && h == text.lines().count() && self.field.is_none() {
            let rect = row.sub((row.w - width as u16) / 2, width as u16);
            self.scene.wordmark = self.clip(rect);
        }
    }
    /// Bind and paint an ordinary action in a single step. A rejected
    /// target paints nothing. The visual caption and accessible label are
    /// independent, so a compact sign can still have a precise spoken name.
    pub fn button(&mut self, rect: Cells, text: &str, target: Target) -> bool {
        self.affordance(rect, text, target, false)
    }
    /// Like button, but mark the part as opening direct entry.
    pub fn entry(&mut self, rect: Cells, text: &str, target: Target) -> bool {
        self.affordance(rect, text, target, true)
    }
    fn affordance(&mut self, rect: Cells, text: &str, target: Target, entry: bool) -> bool {
        if !self.target(rect, target) {
            return false;
        }
        let node = self.scene.nodes.last().unwrap();
        let disabled = node.disabled;
        let mut span = node.rect;
        let focus = !disabled && self.focused && node.id == self.scene.focus;
        let t = self.theme();
        let fg = if disabled {
            t.muted
        } else if entry {
            t.foreground
        } else {
            self.color(self.cues.action)
        };
        let start = self.scene.ink.len();
        self.scene.fill_control(span, 1, t.surface);
        // Reserve the marker symmetrically so focus cannot shift the label.
        // In tighter frames finish_focus can replace the opening bracket.
        if focus && text.width() + 4 <= usize::from(span.w) {
            span = span.sub(1, span.w - 2);
        }
        let edges = if disabled {
            self.cues.disabled
        } else if entry {
            self.cues.editor
        } else {
            self.cues.button
        };
        let caption = self.scene.framed(span, text, edges, fg, true);
        if focus {
            if self.scene.terminal_host {
                self.scene.terminal_entry = entry.then_some(caption);
            }
            self.focus_ink = Some((self.scene.nodes.len() - 1, start..self.scene.ink.len()));
        }
        true
    }

    fn finish_focus(&mut self) {
        let Some((index, runs)) = self.focus_ink.take() else {
            return;
        };
        let node = &self.scene.nodes[index];
        if self.scene.focus != node.id {
            return;
        }
        let rect = node.rect;
        let style = *self.style();
        let color = self.color(style.focus);
        let filled = style.highlight == crate::Highlight::Fill;
        let fg = if filled {
            self.theme().background
        } else {
            color
        };
        let ink = &mut self.scene.ink[runs];
        if filled {
            ink[0].color = color;
        }
        for run in &mut ink[1..] {
            run.color = fg;
        }
        // At the minimum width prefer the complete command name. The focus
        // marker can occupy the opening bracket, never a label grapheme.
        let mark = style.symbols.focus.to_string();
        if let Some(first) = ink.get_mut(1)
            && first.rect.x == rect.x
        {
            if rect.w >= 3 && first.rect.w == 1 {
                first.text = mark;
                first.strokes = super::lines::strokes(&first.text);
            }
        } else {
            self.scene.strong(rect.sub(0, 1), &mark, fg);
        }
    }
    /// Bind an accessible button, option or switch to this component's field.
    /// Duplicate, overlapping, undersized and out-of-bounds targets return false.
    pub fn target(&mut self, rect: Cells, target: Target) -> bool {
        let Some(f) = self.field else { return false };
        let Some(r) = self.clip(rect) else {
            return false;
        };
        let m = self.scene.metrics;
        if f.read_only
            || rect.w != r.w
            || rect.h != r.h
            || r.w < m.min_w
            || r.h < usize::from(m.min_h)
            || !crate::valid_id(&target.key)
            || target.label.trim().is_empty()
            || target.label.contains(char::is_control)
            || matches!(target.action, Action::Next | Action::Previous)
        {
            return false;
        }
        let id = Target::id_for(&f.id, &target.key);
        if self.scene.nodes[self.first..].iter().any(|n| {
            let a = n.rect;
            n.id == id || (a.x < r.right() && r.x < a.right() && a.y < r.end() && r.y < a.end())
        }) {
            return false;
        }
        let mut node = Region::command(id, r, target.label, Intent::on(&f.id, target.action));
        if let Some(checked) = target.checked {
            node.role = if matches!(f.control, Control::Switch { .. }) {
                "switch"
            } else {
                "option"
            };
            node.checked = Some(checked);
        }
        node.disabled = self.disabled || target.disabled;
        node.tab_stop = target.tab_stop;
        node.invalid = self.error.is_some();
        node.help = self
            .error
            .cloned()
            .or(target.help)
            .unwrap_or_else(|| f.help.clone())
            .replace(char::is_control, " ");
        if self.focused
            && !node.disabled
            && (target.current || self.scene.nodes[self.first..].iter().all(|n| n.disabled))
        {
            self.scene.focus = node.id.clone();
        }
        self.scene.nodes.push(node);
        true
    }
}

impl Scene {
    pub(super) fn paint_component(
        &mut self,
        s: &Session,
        index: usize,
        area: Cells,
        measure: bool,
    ) -> usize {
        let mounted = &s.components.items[index];
        let field = mounted.field(s);
        let focused = field.is_some_and(|f| s.form().focus_id() == Some(f.id.as_str()));
        let ctx = Context {
            session: s,
            field,
            state: &mounted.state,
            focused,
            width: area.w,
            available_rows: area.h,
            remaining_rows: self.body_bottom.saturating_sub(area.y).min(area.h),
            metrics: self.metrics,
        };
        let min = if field.is_some() { ctx.row_height() } else { 0 };
        let height = mounted.widget.measure(&ctx).clamp(min, u16::MAX.into());
        if height == 0 {
            return area.y;
        }
        let rect = Cells { h: height, ..area };
        let error = field.and_then(|f| s.errors().get(&f.id));
        if measure {
            return rect.end() + error.map_or(0, |e| super::wrap(e, area.w.into()).len());
        }
        let disabled = field.is_some_and(|f| {
            f.disabled || (s.button_blocked(&f.id) && matches!(f.control, Control::Button))
        });
        let first = self.nodes.len();
        let mut painter = Painter {
            #[cfg(feature = "motion")]
            channel: 0,
            cues: field.map_or(self.cues, |f| s.cues_for(&f.id, self.cues)),
            scene: self,
            rect,
            #[cfg(feature = "motion")]
            index,
            field,
            first,
            focused,
            focus_ink: None,
            disabled,
            error,
        };
        mounted.widget.draw(&ctx, &mut painter);
        painter.finish_focus();
        if self.nodes.len() == first {
            let value = mounted.description(s);
            if let Some(f) = field {
                let role = if f.read_only {
                    "read"
                } else {
                    f.control.role()
                };
                let mut node = Region::new(format!("field:{}", f.id), rect, role, &f.label);
                node.value = value;
                node.invalid = error.is_some();
                node.help = error.unwrap_or(&f.help).clone();
                node.disabled = disabled;
                if let Control::Switch { value } = f.control {
                    node.checked = Some(value);
                }
                if !disabled {
                    node.intent = Some(Intent::on(
                        &f.id,
                        if f.read_only {
                            Action::Focus
                        } else {
                            Action::Activate
                        },
                    ));
                }
                self.nodes.push(node);
            } else if !value.trim().is_empty() {
                self.nodes.push(Region::new(
                    format!("component:{index}"),
                    rect,
                    "read",
                    value,
                ));
            }
        }
        rect.end()
            + error.map_or(0, |e| {
                self.paragraph(rect.x, rect.end(), rect.w, e, self.theme.error)
            })
    }
}
