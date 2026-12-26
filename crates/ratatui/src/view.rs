use crate::{
    Input, Key,
    plan::{Content, Plan},
};
use cellweft_core::{
    Action, Control, Dialog, DialogKind, Editor, Field, Intent, Presentation, Reject, Session,
    Signal, Theme, Value,
};
use ratatui::{
    Frame,
    layout::{Alignment, Position, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, PartialEq, Eq)]
enum Target {
    Send(Intent),
    Press(Key),
    Scroll(isize),
    Caret { id: Option<String> },
}

struct Hit {
    rect: Rect,
    target: Target,
}

struct Contact {
    x: u16,
    y: u16,
    moved: bool,
    target: Option<Target>,
}

/// One map per viewport. Handlers must supply the generation captured for the
/// event. A new paint, a resize or an intervening model change expires it.
#[derive(Default)]
pub struct Grid {
    hits: Vec<Hit>,
    generation: u64,
    revision: u64,
    offset: usize,
    embedded: bool,
    touch: bool,
    touch_hints: bool,
    text_offset: usize,
    text_max: usize,
    contact: Option<Contact>,
}

impl Grid {
    /// Larger on-screen targets for terminals which forward pointer reports.
    pub fn touch() -> Self {
        Self {
            touch: true,
            ..Self::default()
        }
    }

    /// An embedded surface leaves process and browser shortcuts to its parent.
    pub fn embedded() -> Self {
        Self {
            embedded: true,
            ..Self::default()
        }
    }

    /// The outer host may provide touch buttons of its own.
    pub fn set_touch_hints(&mut self, enabled: bool) {
        self.touch_hints = enabled;
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }
    fn scroll_text(&mut self, delta: isize) {
        self.text_offset = self
            .text_offset
            .saturating_add_signed(delta)
            .min(self.text_max);
    }
    /// Directional navigation through wrapped read-only panels is local to
    /// a particular viewport. Other keys go straight to the shared adapter.
    pub fn key(&mut self, s: &mut Session, input: &mut Input, key: Key) -> Result<Signal, Reject> {
        if s.dialog()
            .is_some_and(|d| matches!(d.kind, DialogKind::Panel | DialogKind::Help))
        {
            match key {
                Key::Up => self.scroll_text(-1),
                Key::Down => self.scroll_text(1),
                Key::Move(cellweft_core::Motion::Start, _) => self.text_offset = 0,
                Key::Move(cellweft_core::Motion::End, _) => self.text_offset = self.text_max,
                _ => return input.key(s, key),
            }
            return Ok(Signal::None);
        }
        input.key(s, key)
    }
    pub fn invalidate(&mut self) {
        self.contact = None;
        self.clear_map();
    }

    fn clear_map(&mut self) {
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

    /// A touch is provisional until release. Repaints may happen during the
    /// gesture. Only activate a target still under the finger on release.
    pub fn touch_start(&mut self, x: u16, y: u16) {
        self.contact = Some(Contact {
            x,
            y,
            moved: false,
            target: self.at(x, y).cloned(),
        });
    }
    pub fn touch_move(&mut self, x: u16, y: u16) {
        if let Some(c) = &mut self.contact {
            c.moved |= c.y.abs_diff(y) > 1 || c.x.abs_diff(x) > 2;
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
        if c.moved {
            if c.y.abs_diff(y) >= 2 && c.y.abs_diff(y) > c.x.abs_diff(x) / 2 {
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
        if version != self.generation || self.revision != s.revision() {
            return Err(Reject::Stale);
        }
        let Some(hit) = self
            .hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(Position::new(x, y)))
        else {
            return Ok(Signal::None);
        };
        match &hit.target {
            Target::Send(intent) => input.issue(s, intent.clone()),
            Target::Press(key) => input.key(s, key.clone()),
            Target::Scroll(delta) => {
                self.scroll_text(*delta);
                Ok(Signal::None)
            }
            Target::Caret { id } => {
                if let Some(id) = id
                    && input.editing().map(|p| p.0) != Some(id)
                {
                    input.issue(s, Intent::on(id, Action::Activate))?;
                }
                input.place_caret(hit.rect.width, x - hit.rect.x, false);
                Ok(Signal::None)
            }
        }
    }

    pub fn draw(&mut self, f: &mut Frame, s: &Session, input: &Input, phase: usize) {
        self.clear_map();
        self.revision = s.revision();
        if !s
            .dialog()
            .is_some_and(|d| matches!(d.kind, DialogKind::Panel | DialogKind::Help))
        {
            self.text_offset = 0;
        }
        let t = s.theme();
        let a = f.area();
        paint(f, a, t.foreground, t.background);
        if a.width < 24 || a.height < 6 {
            put(f, a, "Min 24 x 6", t.warning);
            return;
        }
        let view = center(a, a.width.min(118), a.height.min(34));
        let pad = if view.width >= 64 { 3 } else { 1 };
        let main = Rect::new(view.x + pad, view.y, view.width - 2 * pad, view.height);
        let roomy = main.height >= 16;
        let top = if roomy { 2 } else { 0 };
        let mut header = row(main, top);
        if self.touch {
            let exit = tail(header, 6);
            put(f, exit, " 退出", t.warning);
            self.bind(exit, Intent::Quit);
            header.width -= 7;
        }
        let state = if s.dirty() {
            "* 未保存"
        } else {
            "无修改"
        };
        let show_state = header.width >= 46;
        if show_state {
            let end = format!("{}  /  {}", t.name, state);
            let w = end.width().min(usize::from(header.width / 2)) as u16;
            put(
                f,
                tail(header, w),
                &end,
                if s.dirty() { t.warning } else { t.muted },
            );
            header.width -= w + 1;
        }
        let title =
            if header.width >= 30 && s.brand_name().width() + 14 <= usize::from(header.width) {
                let mark = if !show_state && s.dirty() { " *" } else { "" };
                format!(
                    "▚  {}  /  {}{mark}",
                    s.brand_name().to_ascii_uppercase(),
                    s.title()
                )
            } else {
                format!("{} {}", s.title(), if s.dirty() { "*" } else { "" })
            };
        strong(f, header, &title, t.accent);
        if roomy {
            put(f, row(main, top + 1), s.subtitle_text(), t.muted);
        }
        let toolbar = top + if roomy { 3 } else { 1 };
        if main.height >= 9 {
            self.toolbar(f, row(main, toolbar), s);
        }
        let content_y = if main.height < 9 {
            1
        } else {
            toolbar + if roomy { 2 } else { 1 }
        };
        let pad_height = if self.touch && main.height >= 8 { 2 } else { 1 };
        let footer = pad_height + if main.height >= 10 { 2 } else { 1 };
        let mut contents = Rect::new(
            main.x,
            main.y + content_y,
            main.width,
            main.height - content_y - footer,
        );
        let inspector_width = if s.layout().is_some() { 103 } else { 87 };
        if main.width >= inspector_width && main.height >= 16 {
            let right = tail(contents, 31);
            contents.width -= 33;
            inspect(f, right, s, input, phase);
        }
        self.fields(f, contents, s, input);
        let status = row(main, main.height - pad_height - 1);
        if main.height >= 10 {
            let bar = row(main, main.height - footer);
            put(f, bar, &"─".repeat(bar.width as usize), t.line);
        }
        if let Some(job) = s.progress() {
            let cancel = tail(status, 8);
            put(
                f,
                Rect {
                    width: status.width - 9,
                    ..status
                },
                &format!("{}  {}%", job.name, job.percent),
                t.positive,
            );
            put(f, cancel, "x 取消", t.warning);
            self.bind(cancel, Intent::CancelTask);
        } else {
            let n = s.notice();
            let index = s.form().focus_index().map_or(0, |i| i + 1);
            let count = format!("{index}/{}", s.form().fields().len());
            let width = count.len() as u16;
            let msg = Rect {
                width: status.width.saturating_sub(width + 2),
                ..status
            };
            put(f, msg, &n.text, if n.error { t.error } else { t.positive });
            put(f, tail(status, width), &count, t.muted);
        }
        let hint = if input.editing().is_some() {
            "Enter 确认   Esc 取消   Ctrl+A 全选   Ctrl+Z 撤销"
        } else if self.touch_hints && main.width < 30 {
            "点按下方按钮操作"
        } else if self.touch_hints {
            "点按选项，或用下方按钮操作"
        } else if self.embedded && main.width < 56 {
            "↑↓ 选择  ←→ 调整  / 命令"
        } else if self.embedded {
            "↑↓ 选择   ←→ 调整   Enter 编辑   / 命令   Esc 返回表单"
        } else if main.width < 40 {
            "/ 命令  ^S 保存  q 退"
        } else if main.width < 65 {
            "↑↓ 选择  ←→ 调整  Enter 编辑  / 命令"
        } else {
            "↑↓ 选择  ←→ 调整  Enter 编辑  ^S 保存  ^Z 撤销  F6 线性  q 退出"
        };
        let pad = Rect {
            height: pad_height,
            ..row(main, main.height - pad_height)
        };
        if self.touch {
            self.touch_bar(f, pad, s, input);
        } else {
            put(f, pad, hint, t.muted);
        }
        if let Some(dialog) = s.dialog() {
            self.hits.clear();
            self.overlay(f, view, t, dialog, input);
        }
    }

    fn touch_bar(&mut self, f: &mut Frame, pad: Rect, s: &Session, input: &Input) {
        use cellweft_core::Motion;
        let t = s.theme();
        let buttons = if input.editing().is_some() {
            vec![
                ("全选", Key::Ctrl('a')),
                ("←", Key::Move(Motion::Left, false)),
                ("→", Key::Move(Motion::Right, false)),
                ("取消", Key::Escape),
                ("确认", Key::Enter),
            ]
        } else {
            let mut keys = vec![("↑", Key::Up), ("↓", Key::Down)];
            if let Some(field) = s.form().current().filter(|f| !f.read_only) {
                match field.control {
                    Control::Stepper { .. } => keys.extend([
                        ("−", Key::Char('-')),
                        ("编辑", Key::Enter),
                        ("+", Key::Char('+')),
                    ]),
                    Control::Switch { .. } => keys.push(("切换", Key::Enter)),
                    Control::Choice { .. } => keys.push(("选择", Key::Enter)),
                    Control::Text { .. } => keys.push(("编辑", Key::Enter)),
                    Control::Button => keys.push(("执行", Key::Enter)),
                }
            }
            keys.push(("查找", Key::Char('/')));
            if pad.width >= 35 {
                keys.push(("保存", Key::Ctrl('s')));
            }
            keys
        };
        let n = buttons.len() as u16;
        for (i, (label, key)) in buttons.into_iter().enumerate() {
            let x = pad.width * i as u16 / n;
            let width = pad.width * (i + 1) as u16 / n - x;
            let rect = Rect {
                x: pad.x + x,
                width,
                ..pad
            };
            let bg = if i % 2 == 0 { t.surface } else { t.background };
            paint(f, rect, t.accent, bg);
            let left = width.saturating_sub(label.width() as u16) / 2;
            strong(f, skip(rect, left), label, t.accent);
            self.hits.push(Hit {
                rect,
                target: Target::Press(key),
            });
        }
    }

    fn toolbar(&mut self, f: &mut Frame, mut bar: Rect, s: &Session) {
        let t = s.theme();
        for (label, intent) in [
            ("/ 查找", Intent::Palette),
            ("^S 保存", Intent::Save),
            ("^R 放弃", Intent::Discard),
            ("F2 主题", Intent::CycleTheme),
            ("v 预览", Intent::Panel),
            ("? 帮助", Intent::Help),
            ("q 退出", Intent::Quit),
        ] {
            if matches!(intent, Intent::Panel) && s.panel_title().is_none() {
                continue;
            }
            if (self.embedded || self.touch) && matches!(intent, Intent::Quit) {
                continue;
            }
            let label = match intent {
                Intent::Discard if self.embedded || self.touch => "放弃",
                Intent::Save if self.embedded || self.touch => "保存",
                Intent::Palette if self.touch_hints || self.touch => "查找",
                Intent::CycleTheme if self.touch_hints || self.touch => "主题",
                Intent::Panel if self.touch_hints || self.touch => "预览",
                Intent::Help if self.touch_hints || self.touch => "帮助",
                _ => label,
            };
            let width = label.width() as u16 + 2;
            if bar.width < width {
                break;
            }
            let area = Rect { width, ..bar };
            paint(f, area, t.accent, t.surface);
            put(f, skip(area, 1), label, t.accent);
            self.bind(area, intent);
            bar = skip(bar, width + 1);
        }
    }

    fn fields(&mut self, f: &mut Frame, a: Rect, s: &Session, input: &Input) {
        let t = s.theme();
        let fields = s.form().fields();
        let current = s.form().focus_index();
        if fields.is_empty() {
            put(f, a, "暂无设置", t.muted);
            return;
        }
        if let Some(layout) = s.layout() {
            let plan = Plan::new(layout, a.width, a.height, self.touch);
            let focus = plan.focus(current);
            let visible = usize::from(a.height);
            self.offset =
                scroll(self.offset, focus + plan.stride - 1, plan.height, visible).min(focus);
            for item in plan.lines {
                if item.row < self.offset || item.row >= self.offset + visible {
                    continue;
                }
                let y = (item.row - self.offset) as u16;
                let line = Rect::new(a.x + item.left, a.y + y, item.width, 1);
                match item.content {
                    Content::Heading(title) => strong(f, line, &format!("// {title}"), t.accent),
                    Content::Field(index) => {
                        let height = (plan.stride as u16).min(a.height - y);
                        self.field(f, Rect { height, ..line }, s, input, index)
                    }
                }
            }
            return;
        }
        let stride = if (self.touch && a.height >= 6)
            || (a.height >= 14 && fields.len() <= usize::from(a.height / 2))
        {
            2
        } else {
            1
        };
        let rows = usize::from((a.height / stride).max(1));
        self.offset = scroll(self.offset, current.unwrap_or(0), fields.len(), rows);
        for (j, i) in (self.offset..fields.len()).take(rows).enumerate() {
            let line = row(a, j as u16 * stride);
            self.field(
                f,
                Rect {
                    height: stride,
                    ..line
                },
                s,
                input,
                i,
            );
        }
    }

    fn field(&mut self, f: &mut Frame, a: Rect, s: &Session, input: &Input, i: usize) {
        let field = &s.form().fields()[i];
        let t = s.theme();
        let active = s.form().focus_index() == Some(i);
        let line = row(a, 0);
        let accent = if field.disabled {
            t.muted
        } else if active {
            t.background
        } else {
            t.foreground
        };
        let bg = if active { t.accent } else { t.surface };
        paint(f, line, accent, bg);
        let marker = if s.errors().contains_key(&field.id) {
            "!"
        } else if s.modified(&field.id) {
            "*"
        } else {
            " "
        };
        let prefix = format!("{}{marker} ", if active { ">" } else { " " });
        put(f, line, &prefix, accent);
        let value_w = (a.width / 2).clamp(11, 34);
        let label = skip(
            Rect {
                width: line.width - value_w,
                ..line
            },
            3,
        );
        put(f, label, &field.label, accent);
        let mut value = tail(line, value_w);
        let target = Intent::on(&field.id, Action::Focus);
        self.bind(line, target);
        if field.disabled || field.read_only {
            let lock = if field.disabled { "禁用" } else { "只读" };
            put(
                f,
                value,
                &format!("{lock} {}", field.control.formatted()),
                accent,
            );
        } else if let Some((id, editor)) = input.editing().filter(|(id, _)| *id == field.id) {
            value.width -= 1;
            edit_line(f, value, editor, t);
            self.hits.push(Hit {
                rect: value,
                target: Target::Caret {
                    id: Some(id.into()),
                },
            });
        } else {
            match &field.control {
                Control::Stepper {
                    value: current,
                    min,
                    max,
                    ..
                } => {
                    put(f, value, " − ", accent);
                    self.bind(
                        Rect { width: 3, ..value },
                        Intent::on(&field.id, Action::Decrease),
                    );
                    put(f, tail(value, 3), " + ", accent);
                    self.bind(tail(value, 3), Intent::on(&field.id, Action::Increase));
                    let inner = skip(value, 3);
                    let text = field.control.formatted();
                    let inner = Rect {
                        width: inner.width - 3,
                        ..inner
                    };
                    self.bind(inner, Intent::on(&field.id, Action::Activate));
                    let room = inner.width.saturating_sub(text.width() as u16 + 1);
                    if field.presentation == Some(Presentation::Slider) && room >= 5 && max > min {
                        let span = i64::from(*max) - i64::from(*min);
                        let mark =
                            (i64::from(*current) - i64::from(*min)) * i64::from(room - 1) / span;
                        for x in 0..room {
                            let cell = Rect {
                                width: 1,
                                ..skip(inner, x)
                            };
                            let pos = i64::from(x);
                            let symbol = if pos == mark {
                                "●"
                            } else if pos < mark {
                                "━"
                            } else {
                                "─"
                            };
                            put(f, cell, symbol, accent);
                            let n = i64::from(*min)
                                + (pos * span + i64::from(room - 1) / 2) / i64::from(room - 1);
                            self.bind(
                                cell,
                                Intent::on(&field.id, Action::Set(Value::Number(n as i32))),
                            );
                        }
                        put(f, skip(inner, room + 1), &text, accent);
                    } else {
                        let pad = inner.width.saturating_sub(text.width() as u16) / 2;
                        put(f, skip(inner, pad), &text, accent);
                    }
                }
                Control::Choice {
                    options,
                    value: current,
                } if field.presentation == Some(Presentation::Segments)
                    && options.iter().map(|o| o.label.width() + 2).sum::<usize>()
                        <= usize::from(value.width) =>
                {
                    self.bind(
                        line,
                        Intent::Select {
                            id: field.id.clone(),
                        },
                    );
                    for opt in options {
                        let label = if opt.key == *current {
                            format!("[{}]", opt.label)
                        } else {
                            format!(" {} ", opt.label)
                        };
                        let width = label.width() as u16;
                        let part = Rect { width, ..value };
                        put(f, part, &label, accent);
                        self.bind(
                            part,
                            Intent::on(&field.id, Action::Set(Value::Text(opt.key.clone()))),
                        );
                        value = skip(value, width);
                    }
                }
                Control::Choice { .. } => {
                    put(
                        f,
                        value,
                        &format!("▾ {}", field.control.formatted()),
                        accent,
                    );
                    self.bind(
                        line,
                        Intent::Select {
                            id: field.id.clone(),
                        },
                    );
                }
                Control::Text { value: content, .. } => {
                    value.width -= 1;
                    put(
                        f,
                        value,
                        if content.is_empty() { "…" } else { content },
                        accent,
                    );
                    self.hits.push(Hit {
                        rect: value,
                        target: Target::Caret {
                            id: Some(field.id.clone()),
                        },
                    });
                }
                Control::Switch { value: checked } => {
                    put(
                        f,
                        value,
                        if *checked { "[x] 开启" } else { "[ ] 关闭" },
                        accent,
                    );
                    self.bind(line, Intent::on(&field.id, Action::Toggle));
                }
                Control::Button => {
                    put(f, value, "[ 执行 ]", accent);
                    self.bind(line, Intent::on(&field.id, Action::Activate));
                }
            }
        }
        if a.height == 2 {
            let detail = skip(row(a, 1), 3);
            self.bind(detail, Intent::on(&field.id, Action::Focus));
            if let Some(error) = s.errors().get(&field.id) {
                put(f, detail, error, t.error);
            } else {
                put(f, detail, &field.help, t.muted);
            }
        }
    }

    fn overlay(&mut self, f: &mut Frame, a: Rect, t: &Theme, d: &Dialog, input: &Input) {
        let search = d.kind == DialogKind::Palette;
        let reading = matches!(d.kind, DialogKind::Panel | DialogKind::Help);
        let size = if reading {
            16
        } else {
            (d.items.len().min(9) as u16 + if search { 6 } else { 8 }).max(8)
        };
        let area = center(a, 60, size);
        f.render_widget(Clear, area);
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .style(Style::default().bg(rgb(t.surface)).fg(rgb(t.foreground)))
            .border_style(Style::default().fg(rgb(t.accent)))
            .title(format!(" {} ", d.title));
        let inner = block.inner(area);
        f.render_widget(block, area);
        if reading {
            let body = if d.kind == DialogKind::Help && !self.embedded {
                format!("{}\nF6 切到线性模式，q 请求退出。按 ↑↓ 滚动本页。", d.body)
            } else {
                d.body.clone()
            };
            let lines = wrap(&body, usize::from(inner.width));
            let rows = usize::from(inner.height - 1);
            self.text_max = lines.len().saturating_sub(rows);
            self.text_offset = self.text_offset.min(self.text_max);
            for (i, text) in lines.iter().skip(self.text_offset).take(rows).enumerate() {
                put(f, row(inner, i as u16), text, t.foreground);
            }
            let controls = row(inner, inner.height - 1);
            put(f, controls, "Esc 返回", t.positive);
            self.bind(
                Rect {
                    width: 9,
                    ..controls
                },
                Intent::Back,
            );
            if self.text_max > 0 {
                for (column, label, delta) in [(10, " ↑ ", -1), (14, " ↓ ", 1)] {
                    let rect = Rect {
                        width: 3,
                        ..skip(controls, column)
                    };
                    put(f, rect, label, t.accent);
                    self.hits.push(Hit {
                        rect,
                        target: Target::Scroll(delta),
                    });
                }
                put(
                    f,
                    skip(controls, 18),
                    &format!("{}/{}", self.text_offset + 1, self.text_max + 1),
                    t.muted,
                );
            }
            return;
        }
        let mut start = 0;
        if search {
            put(f, row(inner, 0), "/ ", t.accent);
            let query = skip(row(inner, 0), 2);
            if let Some(editor) = input.search() {
                edit_line(f, query, editor, t);
                self.hits.push(Hit {
                    rect: query,
                    target: Target::Caret { id: None },
                });
            } else {
                put(f, query, &d.query, t.foreground)
            }
            start = 1;
        } else if !d.body.is_empty() {
            let h = inner.height.saturating_sub(3).min(3);
            f.render_widget(
                Paragraph::new(d.body.as_str())
                    .wrap(Wrap { trim: false })
                    .style(Style::default().fg(rgb(t.muted))),
                Rect { height: h, ..inner },
            );
            start = h;
        }
        let n = usize::from(inner.height.saturating_sub(start + 1).max(1));
        let offset = scroll(0, d.index, d.items.len(), n);
        if d.items.is_empty() {
            put(f, row(inner, start), "无匹配项", t.muted)
        }
        for (j, item) in d.items.iter().skip(offset).take(n).enumerate() {
            let selected = offset + j == d.index;
            let line = row(inner, start + j as u16);
            let color = if selected { t.background } else { t.foreground };
            if selected {
                paint(f, line, color, t.accent);
            }
            let hint = if inner.width >= 42 { 16 } else { 0 };
            let mark = if selected { "> " } else { "  " };
            put(
                f,
                Rect {
                    width: line.width - hint,
                    ..line
                },
                &format!("{mark}{}", item.label),
                color,
            );
            if hint > 0 {
                put(
                    f,
                    tail(line, hint),
                    &item.hint,
                    if selected { color } else { t.muted },
                );
            }
            self.bind(line, Intent::Pick { index: offset + j });
        }
        let close = row(inner, inner.height - 1);
        put(f, close, "Esc 返回    Enter 确认", t.positive);
        self.bind(Rect { width: 9, ..close }, Intent::Back);
        self.bind(skip(close, 10), Action::Activate.into());
    }
}

// Keep leading indentation, empty lines and complete graphemes. The same
// width model drives the input caret, rendering and scroll limits.
fn wrap(text: &str, width: usize) -> Vec<&str> {
    let mut result = Vec::new();
    for line in text.split('\n') {
        let (mut start, mut used) = (0, 0);
        for (i, g) in line.grapheme_indices(true) {
            if used + g.width() > width && i > start {
                result.push(&line[start..i]);
                start = i;
                used = 0;
            }
            used += g.width();
        }
        result.push(&line[start..]);
    }
    result
}

fn inspect(f: &mut Frame, a: Rect, s: &Session, input: &Input, phase: usize) {
    let t = s.theme();
    paint(f, a, t.foreground, t.surface);
    let inner = Rect {
        x: a.x + 2,
        y: a.y + 1,
        width: a.width - 4,
        height: a.height - 1,
    };
    if let Some(Field {
        label,
        control,
        group,
        help,
        id,
        ..
    }) = s.form().current()
    {
        put(
            f,
            row(inner, 0),
            if group.is_empty() { "属性" } else { group },
            t.positive,
        );
        strong(f, row(inner, 1), label, t.accent);
        let error = s.errors().get(id);
        let info = error.map_or(help, |e| e);
        let style = Style::default().fg(rgb(if error.is_some() { t.error } else { t.muted }));
        let body = Rect {
            height: inner.height.saturating_sub(3).min(3),
            ..row(inner, 3)
        };
        f.render_widget(
            Paragraph::new(info.as_str())
                .wrap(Wrap { trim: false })
                .style(style),
            body,
        );
        if inner.height > 7 {
            let label = match control {
                Control::Stepper { min, max, unit, .. } => format!("范围  {min} – {max} {unit}"),
                Control::Text { limit, .. } => format!("上限  {limit} 个字符"),
                Control::Choice { options, .. } => format!("{} 个候选项", options.len()),
                Control::Switch { .. } => "按空格切换".into(),
                Control::Button => "按回车执行".into(),
            };
            put(f, row(inner, 6), &label, t.foreground);
        }
    }
    if s.preferences().art && inner.height >= 13 && s.dialog().is_none() && !input.in_text() {
        let art = s.art_frame(phase);
        let count = art.lines().count().min(5) as u16;
        for (i, line) in art.lines().take(5).enumerate() {
            let w = inner.width;
            let x = (w.saturating_sub(line.width() as u16)) / 2;
            put(
                f,
                skip(row(inner, inner.height - count - 1 + i as u16), x),
                line,
                t.accent,
            );
        }
    }
}

fn scroll(old: usize, current: usize, len: usize, rows: usize) -> usize {
    old.min(current)
        .max((current + 1).saturating_sub(rows))
        .min(len.saturating_sub(rows))
}
fn center(a: Rect, w: u16, h: u16) -> Rect {
    let (w, h) = (w.min(a.width), h.min(a.height));
    Rect::new(a.x + (a.width - w) / 2, a.y + (a.height - h) / 2, w, h)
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
fn edit_line(f: &mut Frame, a: Rect, editor: &Editor, t: &Theme) {
    paint(f, a, t.foreground, t.background);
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
