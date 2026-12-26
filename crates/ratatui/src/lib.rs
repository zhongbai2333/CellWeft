//! One character-grid renderer for the native and WASM hosts.
#![forbid(unsafe_code)]
use cellweft_core::{Control, Form};
use ratatui::{
    Frame,
    layout::{Constraint, Flex, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, List, ListItem, ListState, Paragraph},
};

/// Focus and values are read exclusively from the model. A new view may be
/// constructed on every frame, including after resizing the host.
pub fn render(frame: &mut Frame, form: &Form, title: &str, help: &str) {
    let area = frame.area();
    if area.width < 24 || area.height < 6 {
        frame.render_widget(Paragraph::new("Min. 24 x 6"), area);
        return;
    }
    let height = form.fields().len().min(12) as u16 + 5;
    let [band] = Layout::vertical([Constraint::Length(height)])
        .flex(Flex::Center)
        .areas(area);
    let [panel] = Layout::horizontal([Constraint::Length(64)])
        .flex(Flex::Center)
        .areas(band);
    let accent = Color::Rgb(248, 145, 108);
    let bg = Color::Rgb(23, 30, 34);
    let foreground = Color::Rgb(226, 231, 224);
    let block = Block::bordered()
        .title(format!(" {title} "))
        .style(Style::default().fg(foreground).bg(bg))
        .border_style(Style::default().fg(accent));
    let [body, hint] =
        Layout::vertical([Constraint::Min(1), Constraint::Length(2)]).areas(block.inner(panel));
    frame.render_widget(block, panel);
    let items = form.fields().iter().enumerate().map(|(i, f)| {
        let mark = if i == form.focus() { "> " } else { "  " };
        let value = match f.control {
            Control::Switch(true) => "[x]".to_owned(),
            Control::Switch(false) => "[ ]".to_owned(),
            Control::Stepper { value, unit, .. } => format!("{value} {unit}"),
        };
        ListItem::new(Line::from(vec![
            Span::raw(mark),
            Span::raw(f.label),
            Span::raw("  "),
            Span::raw(value),
        ]))
    });
    let list = List::new(items).highlight_style(
        Style::default()
            .fg(bg)
            .bg(accent)
            .add_modifier(Modifier::BOLD),
    );
    let mut view = ListState::default().with_selected(Some(form.focus()));
    // Start at the first visible row when there is not enough space.
    *view.offset_mut() = (form.focus() + 1).saturating_sub(usize::from(body.height));
    frame.render_stateful_widget(list, body, &mut view);
    let hint_text = if hint.width < 48 {
        "↑↓ 选择  ←→ 调整"
    } else {
        help
    };
    frame.render_widget(
        Paragraph::new(hint_text)
            .style(Style::default().fg(Color::Rgb(146, 211, 181)))
            .centered(),
        hint,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use cellweft_core::{Action, Field};
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn tiny_and_scrolled_views_preserve_focus() {
        let mut form = Form::new(
            (0..3)
                .map(|i| Field {
                    id: ["a", "b", "c"][i],
                    label: ["首行", "字重", "目录"][i],
                    control: Control::Switch(false),
                })
                .collect(),
        )
        .unwrap();
        form.dispatch(Action::Previous);
        for (w, h) in [(1, 1), (24, 6), (40, 10), (80, 24), (140, 45)] {
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            terminal.draw(|f| render(f, &form, "Test", "")).unwrap();
            let cells = &terminal.backend().buffer().content;
            if w >= 24 {
                let text: String = cells.iter().map(|c| c.symbol()).collect();
                assert!(text.contains("> 目") && text.contains("录"));
            }
            assert_eq!(form.current().id, "c");
        }
    }
}
