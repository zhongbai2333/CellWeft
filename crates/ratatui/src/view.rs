use crate::Input;
use cellweft_core::{
    Action, Control, Dialog, DialogKind, Editor, Field, Intent, Reject, Session, Signal, Theme,
};
use ratatui::{
    Frame,
    layout::{Alignment, Position, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

#[derive(Clone)]
enum Target {
    Send(Intent),
    Caret { id: Option<String> },
}

struct Hit {
    rect: Rect,
    target: Target,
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
}

impl Grid {
    /// An embedded surface leaves process and browser shortcuts to its parent.
    pub fn embedded() -> Self {
        Self {
            embedded: true,
            ..Self::default()
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn invalidate(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.hits.clear();
    }
    fn bind(&mut self, rect: Rect, intent: Intent) {
        self.hits.push(Hit {
            rect,
            target: Target::Send(intent),
        });
    }
    pub fn click(
        &self,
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
        self.invalidate();
        self.revision = s.revision();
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
        let state = if s.dirty() {
            "* 未保存"
        } else {
            "已保存"
        };
        if header.width >= 46 {
            let end = format!("{}  /  {}", t.name, state);
            let w = end.width() as u16;
            put(
                f,
                tail(header, w),
                &end,
                if s.dirty() { t.warning } else { t.muted },
            );
            header.width -= w + 1;
        }
        let title = if header.width >= 30 {
            format!("▚  CELLWEFT  /  {}", s.title())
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
        let footer = if main.height >= 10 { 3 } else { 2 };
        let mut contents = Rect::new(
            main.x,
            main.y + content_y,
            main.width,
            main.height - content_y - footer,
        );
        if main.width >= 87 && main.height >= 16 {
            let right = tail(contents, 31);
            contents.width -= 33;
            inspect(f, right, s, input, phase);
        }
        self.fields(f, contents, s, input);
        let status = row(main, main.height - 2);
        if footer == 3 {
            let bar = row(main, main.height - 3);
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
        } else if self.embedded {
            "↑↓ 选择   ←→ 调整   Enter 编辑   / 命令   Esc 返回表单"
        } else if main.width < 40 {
            "/ 命令  ^S 保存  q 退"
        } else if main.width < 65 {
            "↑↓ 选择  ←→ 调整  Enter 编辑  / 命令"
        } else {
            "↑↓ 选择   ←→ 调整   Enter 编辑   Ctrl+S 保存   Ctrl+Z 撤销   q 退出"
        };
        put(f, row(main, main.height - 1), hint, t.muted);
        if let Some(dialog) = s.dialog() {
            self.hits.clear();
            self.overlay(f, view, t, dialog, input);
        }
    }

    fn toolbar(&mut self, f: &mut Frame, mut bar: Rect, s: &Session) {
        let t = s.theme();
        for (label, intent) in [
            ("/ 查找", Intent::Palette),
            ("^S 保存", Intent::Save),
            ("^R 放弃", Intent::Discard),
            ("F2 主题", Intent::CycleTheme),
            ("? 帮助", Intent::Help),
            ("q 退出", Intent::Quit),
        ] {
            if self.embedded && matches!(intent, Intent::Quit) {
                continue;
            }
            let label = match intent {
                Intent::Discard if self.embedded => "放弃",
                Intent::Save if self.embedded => "保存",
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
        let stride = if a.height >= 14 && fields.len() <= usize::from(a.height / 2) {
            2
        } else {
            1
        };
        let rows = usize::from((a.height / stride).max(1));
        self.offset = scroll(self.offset, current.unwrap_or(0), fields.len(), rows);
        for (j, field) in fields.iter().skip(self.offset).take(rows).enumerate() {
            let i = j + self.offset;
            let active = current == Some(i);
            let line = row(a, j as u16 * stride);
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
            } else {
                match &field.control {
                    Control::Stepper { .. } => {
                        put(f, value, " − ", accent);
                        self.bind(
                            Rect { width: 3, ..value },
                            Intent::on(&field.id, Action::Decrease),
                        );
                        put(f, tail(value, 3), " + ", accent);
                        self.bind(tail(value, 3), Intent::on(&field.id, Action::Increase));
                        let inner = skip(value, 3);
                        put(
                            f,
                            Rect {
                                width: inner.width - 3,
                                ..inner
                            },
                            &field.control.formatted(),
                            accent,
                        );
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
                        if let Some((id, editor)) =
                            input.editing().filter(|(id, _)| *id == field.id)
                        {
                            edit_line(f, value, editor, t);
                            self.hits.push(Hit {
                                rect: value,
                                target: Target::Caret {
                                    id: Some(id.into()),
                                },
                            });
                        } else {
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
            if stride == 2 {
                let detail = skip(row(a, j as u16 * stride + 1), 3);
                if let Some(error) = s.errors().get(&field.id) {
                    put(f, detail, error, t.error)
                } else {
                    put(f, detail, &field.help, t.muted)
                }
            }
        }
    }

    fn overlay(&mut self, f: &mut Frame, a: Rect, t: &Theme, d: &Dialog, input: &Input) {
        let search = d.kind == DialogKind::Palette;
        let size = (d.items.len().min(9) as u16 + if search { 6 } else { 8 }).max(8);
        let area = center(a, 60, size);
        f.render_widget(Clear, area);
        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .style(Style::default().bg(rgb(t.surface)).fg(rgb(t.foreground)))
            .border_style(Style::default().fg(rgb(t.accent)))
            .title(format!(" {} ", d.title));
        let inner = block.inner(area);
        f.render_widget(block, area);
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
