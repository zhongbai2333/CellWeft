use crate::{Edit, style::rgb};
use cellweft_core::{Action, Dialog, DialogKind, Intent, Theme};
use eframe::egui::{
    self, Align, Id, Key, Modal, RichText, ScrollArea, TextEdit,
    text::{CCursor, CCursorRange},
};

pub(super) enum Answer {
    None,
    Cancel,
    Apply,
}

pub(super) fn editor(ctx: &egui::Context, edit: &mut Edit, theme: &Theme) -> Answer {
    let mut answer = Answer::None;
    let modal = Modal::new(Id::new("cw-editor")).show(ctx, |ui| {
        ui.set_width((ctx.screen_rect().width() - 64.).clamp(200., 440.));
        let label = ui.heading(&edit.title);
        let mut output = TextEdit::singleline(&mut edit.text)
            .desired_width(f32::INFINITY)
            .id(Id::new("cw-input"))
            .show(ui);
        if std::mem::take(&mut edit.focus) {
            output.response.request_focus();
            output.state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(0),
                CCursor::new(edit.text.chars().count()),
            )));
            output.state.store(ctx, output.response.id);
        }
        if output.response.changed() {
            edit.error = None;
        }
        if output.response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            answer = Answer::Apply;
        }
        output.response.labelled_by(label.id);
        match &edit.error {
            Some(reason) => ui.colored_label(rgb(theme.error), reason),
            None => ui.colored_label(rgb(theme.muted), &edit.hint),
        };
        ui.horizontal(|ui| {
            if ui.button("取消").clicked() {
                answer = Answer::Cancel;
            }
            if ui
                .button(RichText::new("应用").color(rgb(theme.accent)))
                .clicked()
            {
                answer = Answer::Apply;
            }
        });
    });
    if modal.should_close() {
        Answer::Cancel
    } else {
        answer
    }
}

pub(super) fn dialog(ctx: &egui::Context, d: &Dialog, t: &Theme, focus: bool) -> Option<Intent> {
    let palette = d.kind == DialogKind::Palette;
    let choose = d.kind == DialogKind::Choose;
    let mut next = None;
    let modal = Modal::new(Id::new("cw-dialog")).show(ctx, |ui| {
        let rect = ctx.screen_rect();
        ui.set_width((rect.width() - 64.).clamp(200., 510.));
        ui.heading(&d.title);
        if palette {
            let mut text = d.query.clone();
            let input = ui.add(
                TextEdit::singleline(&mut text)
                    .desired_width(f32::INFINITY)
                    .hint_text("查找字段或命令"),
            );
            if focus {
                input.request_focus();
            }
            if input.changed() {
                next = Some(Intent::Filter { query: text });
            }
            if input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !d.items.is_empty()
            {
                next = Some(Intent::Pick { index: d.index });
            }
        }
        if palette || choose {
            for (k, action) in [
                (Key::ArrowDown, Action::Next),
                (Key::ArrowUp, Action::Previous),
            ] {
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k)) {
                    next = Some(action.into());
                }
            }
            if choose
                && ui.input(|i| i.key_pressed(Key::Enter))
                && !ui.memory(|m| m.focused().is_some())
            {
                next = Some(Intent::Pick { index: d.index });
            }
        }
        let selected = Id::new(("cw-selected", &d.title));
        let changed = ui.data_mut(|data| {
            let previous = data.get_temp::<usize>(selected);
            data.insert_temp(selected, d.index);
            previous != Some(d.index)
        });
        ScrollArea::vertical()
            .id_salt(("cw-items", &d.title))
            .max_height((rect.height() - 200.).max(95.))
            .show(ui, |ui| {
                if d.kind == DialogKind::Help {
                    ui.label(
                        "Tab 切换焦点，空格或回车操作按钮，方向键调整滑块。单击数值可精确输入。",
                    );
                    ui.label("/ 或 Ctrl/⌘ + K 查找命令，F2 切换主题，Esc 关闭弹窗。");
                    ui.label("Ctrl/⌘ + S 保存，Ctrl/⌘ + Z 撤销，Ctrl/⌘ + Shift + Z 重做。");
                } else if !d.body.is_empty() {
                    ui.label(&d.body);
                }
                if d.items.is_empty() {
                    ui.weak("无匹配结果");
                }
                for (index, item) in d.items.iter().enumerate() {
                    let active = (palette || choose) && index == d.index;
                    let destructive =
                        index == 1 && matches!(d.kind, DialogKind::Quit | DialogKind::Discard);
                    let color = if destructive {
                        t.error
                    } else if active {
                        t.accent
                    } else {
                        t.foreground
                    };
                    let label = if palette {
                        format!("{}     {}", item.label, item.hint)
                    } else {
                        item.label.clone()
                    };
                    let response = ui.add_sized(
                        [ui.available_width(), 33.],
                        egui::Button::new(RichText::new(label).color(rgb(color))).selected(active),
                    );
                    if active && (focus || changed) {
                        response.scroll_to_me(Some(Align::Center));
                    }
                    if response.clicked() {
                        next = Some(Intent::Pick { index });
                    }
                }
            });
        if (palette || choose) && ui.button("返回").clicked() {
            next = Some(Intent::Back);
        }
    });
    if modal.should_close() {
        Some(Intent::Back)
    } else {
        next
    }
}
