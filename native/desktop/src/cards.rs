use super::style::{mark, rgb};
use cellweft_core::{
    Action, Control, Field, Intent, Layout, Node, Presentation, Screen, Value, layout::tracks,
};
use eframe::egui::{
    self, Align, Button, CentralPanel, Color32, Context, Frame, Margin, ProgressBar, RichText,
    ScrollArea, Slider, Stroke, TopBottomPanel, Ui, vec2,
};

struct Page<'a, 's> {
    data: &'a Screen<'s>,
    slider: &'a mut Option<(String, i32)>,
    reveal: Option<&'a str>,
    next: Option<Intent>,
}

pub(super) fn draw(
    ctx: &Context,
    data: &Screen<'_>,
    slider: &mut Option<(String, i32)>,
    reveal: Option<&str>,
    modal: bool,
) -> Option<Intent> {
    let mut page = Page {
        data,
        slider,
        reveal,
        next: None,
    };
    let bar = Frame::new()
        .fill(rgb(data.theme.background))
        .inner_margin(Margin::symmetric(20, 9));
    TopBottomPanel::top("cw-top")
        .min_height(64.)
        .frame(bar)
        .show(ctx, |ui| {
            if modal {
                ui.disable()
            }
            page.header(ui)
        });
    TopBottomPanel::bottom("cw-bottom")
        .min_height(110.)
        .frame(bar)
        .show(ctx, |ui| {
            if modal {
                ui.disable()
            }
            page.footer(ui)
        });
    CentralPanel::default()
        .frame(Frame::new().fill(rgb(data.theme.background)))
        .show(ctx, |ui| {
            if modal {
                ui.disable()
            }
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    Frame::new()
                        .inner_margin(Margin::symmetric(20, 9))
                        .show(ui, |ui| {
                            page.hero(ui);
                            ui.add_space(6.);
                            if let Some(root) = data.layout {
                                page.block(ui, root);
                            } else {
                                page.flat(ui);
                            }
                            ui.add_space(12.);
                        });
                });
        });
    page.next
}

impl Page<'_, '_> {
    fn header(&mut self, ui: &mut Ui) {
        let t = self.data.theme;
        let wide = ui.available_width() > 540.;
        ui.add_space(5.);
        ui.horizontal(|ui| {
            mark(ui, rgb(t.accent));
            if wide {
                ui.allocate_ui_with_layout(
                    vec2((ui.available_width() - 330.).max(80.), 24.),
                    egui::Layout::left_to_right(Align::Center),
                    |ui| {
                        let name = RichText::new(self.data.brand)
                            .monospace()
                            .strong()
                            .size(18.);
                        ui.add(egui::Label::new(name).truncate());
                    },
                );
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if ui.button("帮助").on_hover_text("F1").clicked() {
                    self.next = Some(Intent::Help);
                }
                if ui.button(t.name).on_hover_text("切换主题   F2").clicked() {
                    self.next = Some(Intent::CycleTheme);
                }
                if ui
                    .button(if wide {
                        "查找字段或命令    /"
                    } else {
                        "查找"
                    })
                    .clicked()
                {
                    self.next = Some(Intent::Palette);
                }
            });
        });
    }

    fn hero(&self, ui: &mut Ui) {
        let data = self.data;
        let art = ui.available_width() > 680. && !data.art.is_empty();
        ui.horizontal(|ui| {
            let width = ui.available_width() - if art { 230. } else { 0. };
            ui.allocate_ui_with_layout(
                vec2(width, 50.),
                egui::Layout::top_down(Align::Min),
                |ui| {
                    ui.heading(
                        RichText::new(data.title)
                            .color(rgb(data.theme.foreground))
                            .strong(),
                    );
                    if !data.subtitle.is_empty() {
                        ui.label(
                            RichText::new(data.subtitle)
                                .size(14.)
                                .color(rgb(data.theme.muted)),
                        );
                    }
                },
            );
            if art {
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(data.art)
                            .monospace()
                            .size(13.)
                            .color(rgb(data.theme.accent)),
                    );
                });
            }
        });
    }

    fn footer(&mut self, ui: &mut Ui) {
        let d = self.data;
        let t = d.theme;
        ui.add_space(4.);
        if let Some(task) = &d.task {
            ui.horizontal(|ui| {
                ui.add(
                    ProgressBar::new(task.percent as f32 / 100.)
                        .desired_width((ui.available_width() - 112.).max(120.))
                        .text(format!("{}   {}%", task.name, task.percent)),
                );
                if ui.button("取消任务").clicked() {
                    self.next = Some(Intent::CancelTask);
                }
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                let status = if d.notice.error {
                    t.error
                } else if d.dirty {
                    t.warning
                } else {
                    t.positive
                };
                if d.dirty {
                    ui.colored_label(rgb(t.warning), "● 未保存");
                }
                if !d.dirty || d.notice.text != "就绪" {
                    ui.label(RichText::new(&d.notice.text).size(14.).color(rgb(status)));
                }
                if d.can_retry && ui.button("重试").clicked() {
                    self.next = Some(Intent::Retry);
                }
            });
        }
        let wide = ui.available_width() > 500.;
        ui.horizontal(|ui| {
            for (text, enabled, intent) in [
                ("撤销", d.can_undo, Intent::Undo),
                ("重做", d.can_redo, Intent::Redo),
                (
                    if wide { "放弃修改" } else { "放弃" },
                    d.dirty,
                    Intent::Discard,
                ),
            ] {
                if ui.add_enabled(enabled, Button::new(text)).clicked() {
                    self.next = Some(intent);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                let save = ui.add(
                    Button::new(RichText::new("保存").strong().color(rgb(t.background)))
                        .min_size(vec2(if wide { 94. } else { 54. }, 34.))
                        .fill(rgb(t.accent))
                        .stroke(Stroke::NONE),
                );
                if save.clicked() {
                    self.next = Some(Intent::Save);
                }
                if let Some(label) = d.panel_title
                    && ui.button(if wide { label } else { "预览" }).clicked()
                {
                    self.next = Some(Intent::Panel);
                }
            });
        });
    }

    fn flat(&mut self, ui: &mut Ui) {
        let nodes = &self.data.form.nodes;
        let mut start = 0;
        while start < nodes.len() {
            let group = &nodes[start].field.group;
            let end = (start + 1..nodes.len())
                .find(|&n| nodes[n].field.group != *group)
                .unwrap_or(nodes.len());
            self.section(
                ui,
                if group.is_empty() { "设置" } else { group },
                |page, ui| {
                    for (i, node) in nodes[start..end].iter().enumerate() {
                        if i > 0 {
                            ui.separator();
                        }
                        page.field(ui, node);
                    }
                },
            );
            start = end;
        }
    }

    fn section(&mut self, ui: &mut Ui, title: &str, body: impl FnOnce(&mut Self, &mut Ui)) {
        let t = self.data.theme;
        let width = ui.available_width();
        Frame::new()
            .fill(rgb(t.surface))
            .corner_radius(11)
            .stroke(Stroke::new(1.0_f32, rgb(t.line).gamma_multiply(0.65)))
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width((width - 34.).max(1.));
                ui.label(
                    RichText::new(format!("//  {title}"))
                        .color(rgb(t.accent))
                        .strong()
                        .size(17.),
                );
                ui.add_space(1.);
                body(self, ui);
            });
    }

    fn block(&mut self, ui: &mut Ui, part: &Layout) {
        match part {
            Layout::Field { index } => self.field(ui, &self.data.form.nodes[*index]),
            Layout::Stack { children } => {
                for (i, child) in children.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(6.);
                    }
                    self.block(ui, child);
                }
            }
            Layout::Section { title, children } => self.section(ui, title, |page, ui| {
                for (i, child) in children.iter().enumerate() {
                    if i > 0 {
                        ui.separator();
                    }
                    page.block(ui, child);
                }
            }),
            Layout::Grid {
                columns,
                min_width,
                children,
            } => {
                let n = tracks(
                    ui.available_width() as usize,
                    14,
                    *min_width as usize * 10,
                    *columns,
                );
                for row in children.chunks(n) {
                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing.x = 14.;
                        ui.columns(n, |cols| {
                            for (col, child) in cols.iter_mut().zip(row) {
                                col.spacing_mut().item_spacing.x = 8.;
                                self.block(col, child);
                            }
                        });
                    });
                }
            }
        }
    }

    fn field(&mut self, ui: &mut Ui, node: &Node<'_>) {
        let f = node.field;
        let d = self.data;
        let t = d.theme;
        let modified = d.modified.contains(&f.id.as_str());
        let label = if modified {
            format!("{}  •", f.label)
        } else {
            f.label.clone()
        };
        let help = d
            .errors
            .get(&f.id)
            .map_or((&f.help, t.muted), |s| (s, t.error));
        let width = ui.available_width();
        let desired = match (&f.control, f.presentation) {
            (Control::Stepper { .. }, Some(Presentation::Slider)) => 216.,
            (Control::Choice { options, .. }, Some(Presentation::Segments)) => {
                (options.len() as f32 * 60.).min(230.)
            }
            (Control::Stepper { .. }, _) => 148.,
            (Control::Text { .. }, _) => (width * 0.4).clamp(158., 260.),
            (Control::Switch { .. }, _) => 74.,
            _ => 104.,
        };
        let stacked = width < desired + 143.;
        let caption = |ui: &mut Ui| {
            if !stacked && help.0.is_empty() {
                ui.add_space(10.);
            }
            let id = ui
                .label(RichText::new(&label).color(rgb(if modified {
                    t.accent
                } else {
                    t.foreground
                })))
                .id;
            if !help.0.is_empty() {
                ui.label(RichText::new(help.0).size(13.).color(rgb(help.1)));
            }
            id
        };
        let enabled = !(f.disabled
            || f.read_only
            || matches!(f.control, Control::Button) && d.task.is_some());
        let row = ui.push_id(&f.id, |ui| {
            if stacked {
                let id = caption(ui);
                ui.add_enabled_ui(enabled, |ui| self.input(ui, node, id));
            } else {
                ui.horizontal(|ui| {
                    let size = vec2(width - desired - 8., 42.);
                    let id = ui
                        .allocate_ui_with_layout(size, egui::Layout::top_down(Align::Min), |ui| {
                            ui.set_min_size(size);
                            caption(ui)
                        })
                        .inner;
                    ui.add_enabled_ui(enabled, |ui| self.input(ui, node, id));
                });
            }
        });
        if self.reveal == Some(&f.id) {
            row.response.scroll_to_me(Some(Align::Center));
        }
    }

    fn input(&mut self, ui: &mut Ui, node: &Node<'_>, label: egui::Id) {
        let f = node.field;
        let t = self.data.theme;
        let display = if node.display.is_empty() {
            "编辑"
        } else {
            &node.display
        };
        let accent = rgb(t.accent);
        let intent = |a| Some(Intent::on(&f.id, a));
        // A search result must be actionable with the next key press. Give
        // focus to the value control, not its container or a +/- neighbour.
        let reveal = self.reveal == Some(&f.id);
        let focus = |response: egui::Response| {
            if reveal && response.enabled() {
                response.request_focus();
            }
            response
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            match &f.control {
                Control::Switch { value } => {
                    let mut set = *value;
                    ui.spacing_mut().icon_width = 21.;
                    let button = focus(ui.checkbox(&mut set, display).labelled_by(label));
                    if button.changed() {
                        self.next = intent(Action::Toggle);
                    }
                }
                Control::Stepper {
                    value,
                    min,
                    max,
                    unit,
                } if f.presentation == Some(Presentation::Slider) && min < max => {
                    let mut temp = self
                        .slider
                        .as_ref()
                        .filter(|(id, _)| id == &f.id)
                        .map_or(*value, |(_, v)| *v);
                    ui.spacing_mut().slider_width = (ui.available_width() - 78.).clamp(80., 190.);
                    let slide = focus(
                        ui.add(
                            Slider::new(&mut temp, *min..=*max)
                                .show_value(false)
                                .trailing_fill(true),
                        )
                        .labelled_by(label),
                    );
                    if slide.dragged() {
                        *self.slider = Some((f.id.clone(), temp));
                    } else if slide.changed() || slide.drag_stopped() {
                        *self.slider = None;
                        self.next = intent(Action::Set(Value::Number(temp)));
                    }
                    if button(ui, &format!("{temp} {unit}"), accent, label).clicked() {
                        self.next = intent(Action::Activate);
                    }
                }
                Control::Stepper {
                    value, min, max, ..
                } => {
                    if adjust(ui, f, "−", *value > *min, label).clicked() {
                        self.next = intent(Action::Decrease);
                    }
                    if focus(button(ui, display, accent, label)).clicked() {
                        self.next = intent(Action::Activate);
                    }
                    if adjust(ui, f, "+", *value < *max, label).clicked() {
                        self.next = intent(Action::Increase);
                    }
                }
                Control::Choice { options, value }
                    if f.presentation == Some(Presentation::Segments)
                        && options.len() <= 4
                        && ui.available_width() >= options.len() as f32 * 54.
                        && options.iter().all(|o| o.label.chars().count() <= 3) =>
                {
                    for opt in options {
                        let active = opt.key == *value;
                        let color = if active {
                            rgb(t.background)
                        } else {
                            rgb(t.foreground)
                        };
                        let b =
                            Button::new(RichText::new(&opt.label).color(color)).selected(active);
                        let b = if active { b.fill(accent) } else { b };
                        let response = ui.add(b).labelled_by(label);
                        let response = if active { focus(response) } else { response };
                        if response.clicked() {
                            self.next = intent(Action::Set(Value::Text(opt.key.clone())));
                        }
                    }
                }
                _ => {
                    let text = match f.control {
                        Control::Choice { .. } => format!("{display}  ↓"),
                        Control::Text { .. } if !f.read_only => format!("{display}  ›"),
                        _ => display.to_owned(),
                    };
                    if focus(
                        ui.add(
                            Button::new(RichText::new(text).color(accent))
                                .min_size(vec2(ui.available_width().min(280.), 32.))
                                .truncate(),
                        )
                        .labelled_by(label)
                        .on_hover_text(display),
                    )
                    .clicked()
                    {
                        self.next = intent(Action::Activate);
                    }
                }
            }
        });
    }
}

fn button(ui: &mut Ui, text: &str, color: Color32, label: egui::Id) -> egui::Response {
    ui.add(
        Button::new(RichText::new(text).color(color))
            .min_size(vec2(72., 32.))
            .truncate(),
    )
    .labelled_by(label)
}

fn adjust(ui: &mut Ui, f: &Field, text: &str, enabled: bool, label: egui::Id) -> egui::Response {
    let r = ui
        .add_enabled(enabled, Button::new(text).min_size(vec2(33., 32.)))
        .labelled_by(label);
    #[cfg(test)]
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new(("adjust", &f.id, text)), r.rect));
    r.on_hover_text(format!("{text}  {}", f.label))
}
