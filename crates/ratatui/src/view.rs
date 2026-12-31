mod fade;
mod multiline;
use crate::{Input, Key};
use cellweft_core::{
    Action, Control, DialogKind, Editor, Intent, Reject, Session, Signal, Theme,
    grid::{Arrow, FrameTime, Ink, Metrics, Scene, Surface},
};
use ratatui::{
    Frame,
    layout::{Alignment, Position, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Clear, Paragraph},
};
use unicode_width::UnicodeWidthStr;

#[derive(Clone, PartialEq, Eq)]
enum Target {
    Line { start: usize, end: usize },
    Send(Intent),
    Passive(Intent),
    Track(Box<cellweft_core::grid::Region>),
    Press(Key),
    Scroll(isize),
    Caret { id: Option<String>, line: Rect },
}

struct Hit {
    rect: Rect,
    target: Target,
}

struct Contact {
    x: u16,
    y: u16,
    moved: bool,
    current: (u16, u16),
    revision: u64,
    target: Option<Target>,
}

/// One map per viewport. Handlers must supply the generation captured for the
/// event. A new paint, a resize or an intervening model change expires it.
#[derive(Default)]
pub struct Grid {
    hits: Vec<Hit>,
    owner: Option<cellweft_core::SessionToken>,
    draft: Option<cellweft_core::SessionToken>,
    page: String,
    positions: std::collections::BTreeMap<String, (usize, usize, bool)>,
    generation: u64,
    revision: u64,
    offset: usize,
    manual: bool,
    page_step: usize,
    editor_width: u16,
    touch: bool,
    animated: bool,
    next_ms: Option<u32>,
    surface: Surface,
    fade: fade::Fade,
    entered: bool,
    text_offset: usize,
    text_max: usize,
    popup_scroll: bool,
    contact: Option<Contact>,
    hover: Option<Rect>,
}

impl Grid {
    /// Larger on-screen targets for terminals which forward pointer reports.
    pub fn touch() -> Self {
        Self {
            touch: true,
            ..Self::default()
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }
    /// Whether the last paint allocated visible space for moving artwork.
    pub fn animated(&self) -> bool {
        self.animated
    }
    pub fn next_ms(&self) -> Option<u32> {
        self.next_ms
    }
    fn scroll_text(&mut self, delta: isize) {
        self.text_offset = self
            .text_offset
            .saturating_add_signed(delta)
            .min(self.text_max);
    }
    /// The painted viewport owns directional focus and wrapped panel scrolling.
    /// Editors and value controls keep the shared input adapter's bindings.
    pub fn key(&mut self, s: &mut Session, input: &mut Input, key: Key) -> Result<Signal, Reject> {
        self.entered = true;
        self.contact = None;
        self.hover = None;
        input.bind(s)?;
        let step = self.page_step.max(1);
        if let Some(editor) = input.multiline_mut() {
            let delta = match key {
                Key::Up => -1,
                Key::Down => 1,
                Key::PageUp => -(step as isize),
                Key::PageDown => step as isize,
                _ => return input.key(s, key),
            };
            multiline::vertical(editor, self.editor_width.max(2), delta);
            return Ok(Signal::None);
        }
        if self.popup_scroll && s.dialog().is_some() && matches!(key, Key::PageUp | Key::PageDown) {
            self.scroll_text(if key == Key::PageUp {
                -(step as isize)
            } else {
                step as isize
            });
            return Ok(Signal::None);
        }
        if self.popup_scroll {
            self.popup_scroll = false;
        }
        if s.dialog().is_some_and(|d| {
            matches!(
                d.kind,
                DialogKind::Panel | DialogKind::Help | DialogKind::Records
            )
        }) || s.dialog().is_none() && s.form().current().is_none()
        {
            match key {
                Key::PageUp => self.scroll_text(-(step as isize)),
                Key::PageDown => self.scroll_text(step as isize),
                Key::Up => self.scroll_text(-1),
                Key::Down => self.scroll_text(1),
                Key::Move(cellweft_core::Motion::Start, _) => self.text_offset = 0,
                Key::Move(cellweft_core::Motion::End, _) => self.text_offset = self.text_max,
                _ => return input.key(s, key),
            }
            return Ok(Signal::None);
        }
        self.manual =
            s.dialog().is_none() && !input.in_text() && matches!(key, Key::PageUp | Key::PageDown);
        if self.manual {
            self.offset = if key == Key::PageUp {
                self.offset.saturating_sub(step)
            } else {
                self.offset.saturating_add(step)
            };
            return Ok(Signal::None);
        }
        if !input.in_text() && s.dialog().is_none() {
            let arrow = match key {
                Key::Up => Some(Arrow::Up),
                Key::Down => Some(Arrow::Down),
                Key::Move(cellweft_core::Motion::Left, _) => Some(Arrow::Left),
                Key::Move(cellweft_core::Motion::Right, _) => Some(Arrow::Right),
                _ => None,
            };
            if let Some(arrow) = arrow
                && self.surface.move_focus(s, arrow)?
            {
                return Ok(Signal::None);
            }
        }
        input.key(s, key)
    }
    /// Drop retained pixels as well as gestures when leaving this surface.
    pub fn suspend(&mut self) {
        self.entered = true;
        self.fade = fade::Fade::default();
        self.surface.invalidate();
        self.invalidate();
    }

    pub fn invalidate(&mut self) {
        self.contact = None;
        self.hover = None;
        self.manual = false;
        self.clear_map();
    }

    fn clear_map(&mut self) {
        self.animated = false;
        self.next_ms = None;
        self.generation = self.generation.wrapping_add(1);
        self.hits.clear();
    }

    fn at(&self, x: u16, y: u16) -> Option<&Target> {
        self.hits
            .iter()
            .rev()
            .find(|hit| hit.rect.contains(Position::new(x, y)))
            .map(|hit| &hit.target)
    }

    /// Repaint on region changes only, not for every mouse packet.
    pub fn hover(&mut self, x: u16, y: u16) -> bool {
        let next = self.feedback_rect(x, y);
        let changed = self.hover != next;
        self.hover = next;
        changed
    }

    fn feedback_rect(&self, x: u16, y: u16) -> Option<Rect> {
        let hit = self
            .hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(Position::new(x, y)))?;
        match hit.target {
            Target::Passive(_) | Target::Caret { .. } | Target::Line { .. } => None,
            _ => Some(hit.rect),
        }
    }

    fn feedback(&self, f: &mut Frame, [hover, pressed]: [u32; 2]) {
        if let Some(c) = &self.contact {
            let (x, y) = c.current;
            if c.moved || c.revision != self.revision || self.at(x, y) != c.target.as_ref() {
                return;
            }
            if let Some(mut r) = self.feedback_rect(x, y) {
                if matches!(c.target, Some(Target::Track(_))) {
                    r.x = x;
                    r.width = 1;
                }
                emphasize(f, r, pressed, Modifier::BOLD | Modifier::REVERSED);
            }
        } else if let Some(r) = self.hover {
            emphasize(f, r, hover, Modifier::UNDERLINED);
        }
    }

    /// A touch is provisional until release. Repaints may happen during the
    /// gesture. Only activate a target still under the finger on release.
    pub fn touch_start(&mut self, x: u16, y: u16) {
        self.entered = true;
        self.hover = None;
        self.contact = Some(Contact {
            x,
            y,
            moved: false,
            current: (x, y),
            revision: self.revision,
            target: self.at(x, y).cloned(),
        });
    }
    pub fn touch_move(&mut self, x: u16, y: u16) {
        if let Some(c) = &mut self.contact {
            c.current = (x, y);
            c.moved |= c.y.abs_diff(y) > 1
                || c.x.abs_diff(x) > 2 && !matches!(c.target, Some(Target::Track(_)));
        }
    }
    pub fn touch_end(
        &mut self,
        x: u16,
        y: u16,
        s: &mut Session,
        input: &mut Input,
    ) -> Result<Signal, Reject> {
        self.touch_move(x, y);
        let Some(c) = self.contact.take() else {
            return Ok(Signal::None);
        };
        if self.owner.as_ref() != Some(s.view_token()) || c.revision != s.revision() {
            return Err(Reject::Stale);
        }
        if c.moved {
            if self.touch && c.y.abs_diff(y) >= 2 && c.y.abs_diff(y) > c.x.abs_diff(x) / 2 {
                return self.key(s, input, if y < c.y { Key::Down } else { Key::Up });
            }
            return Ok(Signal::None);
        }
        if c.target.as_ref() != self.at(x, y) {
            return Ok(Signal::None);
        }
        self.click(self.generation, x, y, s, input)
    }
    fn bind(&mut self, rect: Rect, intent: Intent) {
        self.hits.push(Hit {
            rect,
            target: Target::Send(intent),
        });
    }
    pub fn click(
        &mut self,
        version: u64,
        x: u16,
        y: u16,
        s: &mut Session,
        input: &mut Input,
    ) -> Result<Signal, Reject> {
        if self.owner.as_ref() != Some(s.view_token())
            || version != self.generation
            || self.revision != s.revision()
        {
            return Err(Reject::Stale);
        }
        input.bind(s)?;
        self.entered = true;
        self.manual = false;
        let Some(hit) = self
            .hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(Position::new(x, y)))
        else {
            return Ok(Signal::None);
        };
        match &hit.target {
            Target::Line { start, end } => {
                if let Some(e) = input.multiline_mut() {
                    multiline::place(e, *start..*end, usize::from(x - hit.rect.x))?;
                }
                Ok(Signal::None)
            }
            Target::Send(intent) | Target::Passive(intent) => input.issue(s, intent.clone()),
            Target::Track(node) => {
                let intent = node
                    .at(node.rect.x + (x - hit.rect.x))
                    .ok_or(Reject::Unsupported)?;
                input.issue(s, intent)
            }
            Target::Press(key) => self.key(s, input, key.clone()),
            Target::Scroll(delta) => {
                self.scroll_text(*delta);
                Ok(Signal::None)
            }
            Target::Caret { id, line } => {
                if let Some(id) = id
                    && input.editing().map(|p| p.0) != Some(id)
                {
                    input.issue(s, Intent::on(id, Action::Activate))?;
                }
                // Padding and the label still belong to the full touch target.
                let col = x.saturating_sub(line.x).min(line.width);
                input.place_caret(line.width, col, false);
                Ok(Signal::None)
            }
        }
    }

    pub fn draw(&mut self, f: &mut Frame, s: &Session, input: &Input, phase: usize) {
        self.draw_inner(f, s, input, phase, None)
    }
    pub fn draw_at(&mut self, f: &mut Frame, s: &Session, input: &Input, time: FrameTime) {
        self.draw_inner(f, s, input, 0, Some(time))
    }
    fn draw_inner(
        &mut self,
        f: &mut Frame,
        s: &Session,
        input: &Input,
        phase: usize,
        time: Option<FrameTime>,
    ) {
        self.clear_map();
        if self.owner.as_ref() != Some(s.view_token()) {
            if self.draft.as_ref() != Some(s.token()) {
                self.draft = Some(s.token().clone());
                self.positions.clear();
            } else if self.page != s.page_id() {
                self.positions.insert(
                    self.page.clone(),
                    (self.offset, self.text_offset, self.manual),
                );
            }
            self.page = s.page_id().to_owned();
            (self.offset, self.text_offset, self.manual) =
                self.positions.get(&self.page).copied().unwrap_or_default();
            self.owner = Some(s.view_token().clone());
            self.hover = None;
            self.contact = None;
        }
        // draw() borrows Input immutably. Do not paint a previous document's
        // buffer while waiting for the next event to detach it.
        let empty;
        let input = if input.belongs_to(s) {
            input
        } else {
            empty = Input::default();
            &empty
        };
        if self.revision != s.revision() {
            self.hover = None;
        }
        self.revision = s.revision();
        let t = s.theme();
        let a = f.area();
        paint(f, a, t.foreground, t.background);
        if a.width < 24 || a.height < 6 {
            self.surface.invalidate();
            self.fade = fade::Fade::default();
            put(f, a, "Min 24 x 6", t.warning);
            return;
        }
        let view = a;
        if let Some((_, editor)) = input.editing().filter(|(_, e)| e.multiline()) {
            self.fade = fade::Fade::default();
            self.draw_multiline(f, s, editor, view);
            self.feedback(f, s.feedback_colors());
            return;
        }
        let metrics = if self.touch {
            Metrics::touch(view.width, view.height)
        } else {
            Metrics::pointer(view.width, view.height)
        };
        let mut surface = std::mem::take(&mut self.surface);
        surface.set_scroll_row(self.offset);
        let scene = if let Some(time) = time {
            surface.terminal_at(s, metrics, time)
        } else {
            surface.terminal(s, metrics, phase)
        };
        self.animated = scene.animated && !input.in_text();
        if self.animated {
            self.next_ms = scene.next_ms;
        }
        // Keep the cached scene intact. On Escape the next frame can paint
        // the committed value again without a layout change.
        let entry = if let Some((id, editor)) = input.editing() {
            scene
                .terminal_entry()
                .filter(|_| s.form().focus_id() == Some(id))
                .map(|area| (scene.focus.as_str(), Some(id), editor, area))
        } else {
            input.search().and_then(|editor| {
                scene
                    .region("search")
                    .map(|node| ("search", None, editor, node.rect))
            })
        };
        let reading = matches!(scene.scope, "help" | "panel")
            || scene.scope == "main" && s.form().current().is_none();
        let bottom = scene.rows - scene.end;
        let visible = usize::from(view.height)
            .saturating_sub(scene.start + bottom)
            .max(1);
        self.page_step = visible.saturating_sub(1).max(1);
        let long_popup = scene.scope == "popup" && scene.end - scene.start > visible;
        let offset = if reading || long_popup && self.popup_scroll {
            self.text_max = (scene.end - scene.start).saturating_sub(visible);
            self.text_offset = self.text_offset.min(self.text_max);
            self.text_offset
        } else if self.manual && scene.scope == "main" {
            self.offset = self
                .offset
                .min((scene.end - scene.start).saturating_sub(visible));
            self.offset
        } else {
            self.text_offset = 0;
            let focused = entry
                .filter(|(target, ..)| *target == scene.focus)
                .map(|(_, _, _, area)| area)
                .or_else(|| scene.region(&scene.focus).map(|r| r.rect));
            let line = focused.map_or(0, |r| r.y.saturating_sub(scene.start));
            let h = focused.map_or(1, |r| r.h);
            let old = if scene.scope == "main" {
                self.offset
            } else {
                0
            };
            let next = scroll(old, line + h - 1, scene.end - scene.start, visible).min(line);
            if scene.scope == "main" {
                self.offset = next;
            }
            next
        };
        self.popup_scroll = long_popup;
        if long_popup {
            self.text_offset = offset;
            self.text_max = (scene.end - scene.start).saturating_sub(visible);
        }
        let map = |line: usize| -> Option<u16> {
            let row = if line < scene.start {
                line
            } else if line >= scene.end {
                usize::from(view.height) - bottom + (line - scene.end)
            } else {
                let local = (line - scene.start).checked_sub(offset)?;
                if local >= visible {
                    return None;
                }
                scene.start + local
            };
            (row < usize::from(view.height)).then_some(view.y + row as u16)
        };
        for ink in scene.all_ink() {
            let r = ink.rect;
            // Omit only the committed text or wrapped placeholder. Fills,
            // markers, labels and both frame edges use the normal paint pass.
            if !ink.text.is_empty() && entry.is_some_and(|(_, _, _, area)| area.contains(r.x, r.y))
            {
                continue;
            }
            for line in r.y..r.end() {
                if !ink.text.is_empty() && line != r.y + (r.h - 1) / 2 {
                    continue;
                }
                let Some(y) = map(line) else { continue };
                let rect = Rect::new(view.x + r.x, y, r.w, 1);
                paint_ink(f, rect, ink, t);
            }
        }
        for node in &scene.nodes {
            let r = node.rect;
            // A page step can leave the top padding off screen while
            // the label is still visible. Clip the hit just like its ink.
            let first = if (scene.start..scene.end).contains(&r.y) {
                r.y.max(scene.start + offset)
            } else {
                r.y
            };
            if first >= r.end() {
                continue;
            }
            let Some(y) = map(first) else { continue };
            let height = (0..r.end() - first)
                .take_while(|dy| map(first + dy) == Some(y + *dy as u16))
                .count() as u16;
            let rect = Rect::new(view.x + r.x, y, r.w, height);
            if let Some((_, id, editor, area)) = entry.filter(|(target, ..)| *target == node.id) {
                let middle =
                    (area.y + (area.h - 1) / 2).clamp(first, first + usize::from(height) - 1);
                let mut line = Rect::new(view.x + area.x, y + (middle - first) as u16, area.w, 1);
                if node.role == "spinbutton"
                    && let Some(Control::Stepper { unit, .. }) =
                        s.form().current().map(|field| &field.control)
                {
                    line = number_line(f, line, editor, unit, t);
                }
                edit_line(f, line, editor, t);
                self.hits.push(Hit {
                    rect,
                    target: Target::Caret {
                        id: id.map(str::to_owned),
                        line,
                    },
                });
            } else if node.disabled {
                continue;
            } else if node.range.is_some() {
                // One stable capture target. The release column sets the value.
                self.hits.push(Hit {
                    rect,
                    target: Target::Track(Box::new(node.clone())),
                });
            } else if let Some(intent) = &node.intent {
                if node.actionable() {
                    self.bind(rect, intent.clone());
                } else {
                    self.hits.push(Hit {
                        rect,
                        target: Target::Passive(intent.clone()),
                    });
                }
            }
        }
        if (reading || long_popup) && self.text_max > 0 && scene.scope != "main" {
            let height = bottom as u16;
            let controls = Rect::new(view.x, view.bottom() - height, view.width, height);
            let left = Rect {
                width: 6,
                ..controls
            };
            let right = tail(controls, 6);
            for (rect, label, delta) in [(left, "  ↑ ", -1), (right, "  ↓ ", 1)] {
                soft_key(f, rect, label.trim(), scene.cues(), t, t.surface);
                self.hits.push(Hit {
                    rect,
                    target: Target::Scroll(delta),
                });
            }
        }
        if scene.scope == "main" && (self.touch || s.current_chrome().hints) {
            self.hints(f, s, input, scene, reading);
        }
        // Banners and transient feedback always belong to the live page.
        let sample = self
            .fade
            .paint(f.buffer_mut(), scene, time.filter(|_| !input.in_text()));
        if let Some(frame) = sample {
            self.animated = true;
            self.next_ms = Some(self.next_ms.unwrap_or(u32::MAX).min(frame.next_ms));
        }
        if let Some(flash) = scene.flash() {
            if flash.remaining_ms > 0 {
                self.next_ms = Some(self.next_ms.unwrap_or(u32::MAX).min(flash.remaining_ms));
            }
            let r = flash.rect;
            let last = view.height.saturating_sub(if self.touch {
                3
            } else if s.current_chrome().hints {
                2
            } else {
                1
            });
            let row = (r.y as u16).min(last);
            // A scroll or a live editor can have moved since the last layout.
            let y = (0..=last)
                .filter(|&y| {
                    let rect = Rect::new(view.x + r.x, view.y + y, r.w, 1);
                    !self.hits.iter().any(|hit| hit.rect.intersects(rect))
                })
                .min_by_key(|y| row.abs_diff(*y))
                .unwrap_or(row);
            for ink in &flash.ink {
                let rect = Rect::new(view.x + r.x + ink.rect.x, view.y + y, ink.rect.w, 1);
                paint_ink(f, rect, ink, t);
            }
        }
        if sample.is_some_and(|frame| frame.outgoing) {
            self.hits.clear();
            self.hover = None;
            self.contact = None;
        } else {
            self.feedback(f, scene.feedback);
        }
        // The target buffer, editor, hit map and accessibility tree already
        // belong to the live page. Only the terminal's outgoing pixels change.
        if !self.entered
            && !input.in_text()
            && let Some(cue) = scene.entrance()
            && let Some(frame) = time.and_then(|t| cue.sample(t.millis))
            && let Some(y) = if cue.label.is_some() {
                Some(view.y + cue.target.y as u16)
            } else {
                map(cue.target.y)
                    .filter(|y| map(cue.target.end() - 1) == Some(*y + (cue.target.h - 1) as u16))
            }
        {
            fade::entrance(f.buffer_mut(), scene, cue, frame, y);
            self.animated = true;
            self.next_ms = Some(self.next_ms.unwrap_or(u32::MAX).min(frame.next_ms));
        } else {
            self.entered = true;
        }
        self.surface = surface;
    }

    fn hints(&mut self, f: &mut Frame, s: &Session, input: &Input, scene: &Scene, reading: bool) {
        let t = s.theme();
        let view = f.area();
        // Even a deliberately narrow, centered page can fit four soft keys.
        let pad = scene
            .region("title")
            .map_or(0, |header| header.rect.x)
            .min((view.width - 24) / 2);
        let height = if self.touch { 2 } else { 1 };
        let line = Rect::new(
            view.x + pad,
            view.bottom() - height,
            view.width - 2 * pad,
            height,
        );
        if self.touch {
            self.touch_bar(f, line, s, input, scene);
        } else {
            let hints: &[&str] = if reading {
                &[
                    "↑↓ 滚动   PgUp / PgDn 翻页   / 命令   q 退出",
                    "↑↓ 滚动  / 命令  q 退出",
                ]
            } else if input.editing().is_some() {
                &[
                    "Enter 确认   Esc 取消   Ctrl+A 全选   Ctrl+Z 撤销",
                    "Enter 确认   Esc 取消",
                ]
            } else if s.uses_spatial_navigation() && s.dialog().is_none() {
                &[
                    "方向键 移动或调值  Tab 依次切换  Enter 操作  / 命令  F6 线性  q 退出",
                    "方向键 移动或调值  Tab 切换  Enter 操作",
                    "方向键 移动或调值",
                ]
            } else {
                &[
                    "↑↓ 选择  ←→ 调整  Enter 编辑  ^S 保存  ^Z 撤销  F6 线性  q 退出",
                    "↑↓ 选择  ←→ 调整  Enter 编辑  / 命令",
                    "/ 命令  ^S 保存  q 退出",
                ]
            };
            let hint = hints
                .iter()
                .copied()
                .find(|s| s.width() <= usize::from(line.width))
                .unwrap_or("");
            put(f, line, hint, t.muted);
        }
    }

    fn touch_bar(&mut self, f: &mut Frame, pad: Rect, s: &Session, input: &Input, scene: &Scene) {
        use cellweft_core::Motion;
        let t = s.theme();
        let capacity = usize::from(pad.width / 6);
        let buttons = if input.editing().is_some() {
            let mut keys = vec![("全选", Key::Ctrl('a'))];
            if capacity >= 5 {
                keys.extend([
                    ("←", Key::Move(Motion::Left, false)),
                    ("→", Key::Move(Motion::Right, false)),
                ]);
            }
            keys.extend([("取消", Key::Escape), ("确认", Key::Enter)]);
            keys
        } else {
            let mut keys = vec![("↑", Key::Up), ("↓", Key::Down)];
            if let Some(field) = s.form().current().filter(|f| !f.read_only) {
                if s.uses_spatial_navigation()
                    && capacity >= 6
                    && (matches!(field.control, Control::Button | Control::Text { .. })
                        || field.expanded().is_some())
                    && scene.has_horizontal_peer(&field.id)
                {
                    keys.extend([
                        ("←", Key::Move(Motion::Left, false)),
                        ("→", Key::Move(Motion::Right, false)),
                    ]);
                }
                match field.control {
                    Control::Stepper { .. } if capacity >= 6 => keys.extend([
                        ("−", Key::Char('-')),
                        ("编辑", Key::Enter),
                        ("+", Key::Char('+')),
                    ]),
                    Control::Switch { .. } => keys.push(("切换", Key::Enter)),
                    Control::Choice { .. } => keys.push(("选择", Key::Enter)),
                    Control::Text { .. } | Control::Stepper { .. } => {
                        keys.push(("编辑", Key::Enter))
                    }
                    Control::Button => keys.push(("执行", Key::Enter)),
                }
            }
            let chrome = s.current_chrome();
            if s.background_running() && chrome.task_bar {
                keys.push(("任务", Key::Char('j')));
            } else if s.can_go_back() && chrome.back {
                keys.push(("返回", Key::Escape));
            } else {
                keys.push((
                    if chrome.toolbar == cellweft_core::Toolbar::Full {
                        "查找"
                    } else {
                        "命令"
                    },
                    Key::Char('/'),
                ));
            }
            if keys.len() < capacity && chrome.toolbar != cellweft_core::Toolbar::Hidden {
                keys.push(("保存", Key::Ctrl('s')));
            }
            keys
        };
        debug_assert!(buttons.len() <= capacity);
        let n = buttons.len() as u16;
        for (i, (label, key)) in buttons.into_iter().enumerate() {
            let edge = |j: usize| (usize::from(pad.width) * j / usize::from(n)) as u16;
            let x = edge(i);
            let width = edge(i + 1) - x;
            let rect = Rect {
                x: pad.x + x,
                width,
                ..pad
            };
            let bg = if i % 2 == 0 { t.surface } else { t.background };
            soft_key(f, rect, label, scene.cues(), t, bg);
            self.hits.push(Hit {
                rect,
                target: Target::Press(key),
            });
        }
    }
}
fn emphasize(f: &mut Frame, rect: Rect, color: u32, modifier: Modifier) {
    let rect = rect.intersection(f.area());
    let buffer = f.buffer_mut();
    for y in rect.y..rect.bottom() {
        // Keep padding clear when underlining the caption.
        if modifier.contains(Modifier::UNDERLINED)
            && (rect.x..rect.right()).all(|x| buffer[(x, y)].symbol().trim().is_empty())
        {
            continue;
        }
        for x in rect.x..rect.right() {
            let cell = &mut buffer[(x, y)];
            if cell.bg != rgb(color) {
                cell.fg = rgb(color);
            }
            cell.modifier |= modifier;
        }
    }
}
fn soft_key(f: &mut Frame, rect: Rect, label: &str, cues: cellweft_core::Cues, t: &Theme, bg: u32) {
    // The second row is still a hit target on short touch terminals.
    let rect = row(rect, rect.height.saturating_sub(1) / 2);
    paint(f, rect, t.accent, bg);
    let [a, b] = cues.button;
    let caption = if usize::from(rect.width) >= label.width() + 4 {
        cues.caption(label, false)
    } else {
        format!("{a}{label}{b}")
    };
    let left = rect.width.saturating_sub(caption.width() as u16) / 2;
    strong(f, skip(rect, left), &caption, cues.action.color(*t));
}
fn scroll(old: usize, current: usize, len: usize, rows: usize) -> usize {
    old.min(current)
        .max((current + 1).saturating_sub(rows))
        .min(len.saturating_sub(rows))
}
fn row(a: Rect, i: u16) -> Rect {
    Rect::new(a.x, a.y + i, a.width, 1)
}
fn skip(a: Rect, n: u16) -> Rect {
    Rect::new(
        a.x + n.min(a.width),
        a.y,
        a.width.saturating_sub(n),
        a.height,
    )
}
fn tail(a: Rect, n: u16) -> Rect {
    skip(a, a.width.saturating_sub(n))
}
fn rgb(n: u32) -> Color {
    Color::Rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
fn paint_ink(f: &mut Frame, rect: Rect, ink: &Ink, theme: &Theme) {
    if ink.text.is_empty() {
        // A background fill must erase glyphs already painted on a lower plane.
        f.render_widget(Clear, rect);
        paint(f, rect, theme.foreground, ink.color);
    } else {
        let mut style = Style::default().fg(rgb(ink.color));
        if ink.bold {
            style = style.add_modifier(Modifier::BOLD);
        }
        f.buffer_mut()
            .set_stringn(rect.x, rect.y, &ink.text, rect.width.into(), style);
    }
}
fn paint(f: &mut Frame, a: Rect, fg: u32, bg: u32) {
    f.render_widget(
        Block::default().style(Style::default().fg(rgb(fg)).bg(rgb(bg))),
        a,
    );
}
fn put(f: &mut Frame, a: Rect, s: &str, color: u32) {
    f.render_widget(
        Paragraph::new(s)
            .alignment(Alignment::Left)
            .style(Style::default().fg(rgb(color))),
        a,
    );
}
fn strong(f: &mut Frame, a: Rect, s: &str, color: u32) {
    f.render_widget(
        Paragraph::new(s).style(Style::default().add_modifier(Modifier::BOLD).fg(rgb(color))),
        a,
    );
}
// Keep the unit outside the editable number when there is space for the
// caret. On narrow fields the number gets priority over a suffix.
fn number_line(f: &mut Frame, a: Rect, editor: &Editor, unit: &str, t: &Theme) -> Rect {
    let width = usize::from(a.width);
    let digits = editor.text().width();
    let suffix = unit.width();
    if suffix == 0 || digits + suffix >= width {
        return skip(a, u16::from(digits + 2 <= width));
    }
    let pad = ((width - digits - suffix - 1) / 2) as u16;
    let caption = tail(a, suffix as u16 + pad);
    strong(f, caption, unit, t.foreground);
    Rect::new(a.x + pad, a.y, caption.x - a.x - pad, 1)
}

fn edit_line(f: &mut Frame, a: Rect, editor: &Editor, t: &Theme) {
    let w = editor.window(a.width);
    put(f, a, w.before, t.foreground);
    let selected = skip(a, w.before.width() as u16);
    paint(
        f,
        Rect {
            width: w.selection.width() as u16,
            ..selected
        },
        t.background,
        t.positive,
    );
    put(f, selected, w.selection, t.background);
    put(
        f,
        skip(selected, w.selection.width() as u16),
        w.after,
        t.foreground,
    );
    f.set_cursor_position((a.x + w.cursor, a.y));
}
