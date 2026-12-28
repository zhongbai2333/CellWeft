use crate::{
    Action, Align, Control, Field, Item, Session, Value,
    component::*,
    grid::Cells,
    layout::{Block, section, stack, when},
};
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Copy)]
enum Style {
    Tabs,
    Radio,
    Trail,
    Side,
    Menu,
}
struct Selector(Style);
impl Selector {
    fn items(&self, ctx: &Context<'_>, mut each: impl FnMut(&Item, Cells, bool)) -> usize {
        let f = ctx.field.unwrap();
        let Control::Choice { value, options } = &f.control else {
            unreachable!()
        };
        let (mut x, mut y) = (0, 0);
        let vertical = matches!(self.0, Style::Radio | Style::Side);
        for item in options {
            let size = (item.label.width()
                + if matches!(self.0, Style::Menu | Style::Trail) {
                    6
                } else {
                    4
                })
            .clamp(ctx.metrics.min_w.into(), ctx.width.into()) as u16;
            let w = if vertical { ctx.width } else { size };
            if x > ctx.width - w {
                y += ctx.row_height();
                x = 0;
            }
            each(
                item,
                Cells::new(x, y, w, ctx.row_height()),
                item.key == *value,
            );
            x += w;
        }
        y + ctx.row_height()
    }
}
impl Widget for Selector {
    fn measure(&self, ctx: &Context<'_>) -> usize {
        self.items(ctx, |_, _, _| {})
    }
    fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
        let t = p.theme();
        let f = ctx.field.unwrap();
        self.items(ctx, |item, r, active| {
            let cues = p.cues();
            let style = *p.style();
            let focus = active && ctx.focused;
            let filled = focus && style.highlight == crate::Highlight::Fill;
            let fg = if filled {
                t.background
            } else if active {
                p.color(cues.selected)
            } else {
                p.color(cues.action)
            };
            p.fill(
                r,
                if filled {
                    p.color(style.focus)
                } else if active {
                    t.surface
                } else {
                    t.background
                },
            );
            let label = &item.label;
            let pointer = if focus { style.symbols.focus } else { ' ' };
            let mark = cues.mark(active);
            let (name, align) = match self.0 {
                Style::Radio | Style::Side => (format!("{pointer}{mark} {label}"), Align::Start),
                Style::Trail => (format!("{pointer}{mark} {label} /"), Align::Start),
                Style::Menu => (
                    format!("{pointer}{mark} {label} {}", style.symbols.dropdown),
                    Align::Center,
                ),
                Style::Tabs => (format!("{pointer}{mark} {label}"), Align::Center),
            };
            p.write(r, &name, fg, active, align);
            let target = Target::new(
                &item.key,
                format!("{}，{label}", f.label),
                Action::Set(Value::Text(item.key.clone())),
            )
            .selected(active)
            .current(active);
            p.target(
                r,
                if matches!(self.0, Style::Tabs) {
                    target.tab_stop(active)
                } else {
                    target
                },
            );
        });
    }
}
macro_rules! selector {
    ($name:ident, $style:ident, $description:literal) => {
        #[doc=$description]
        pub fn $name(
            id: &str,
            label: &str,
            selected: &str,
            items: impl IntoIterator<Item = impl Into<Item>>,
        ) -> Block {
            control(
                Field::choice(id, label, selected, items),
                Selector(Style::$style),
            )
        }
    };
}
selector!(tabs, Tabs, "Wrapping tab strip with a persistent key.");
selector!(sidebar, Side, "Vertical navigation rail.");
selector!(
    radio,
    Radio,
    "Exclusive selection with a visible checked mark."
);
selector!(breadcrumb, Trail, "Wrapping trail of selectable locations.");
selector!(
    menu_bar,
    Menu,
    "Horizontal menu selector. Pair with conditional content."
);

/// A tab strip plus mutually exclusive panels. Switching tabs is navigation.
/// For a saved selection use tabs() with when() instead.
pub fn tab_view<K: Into<String>, L: Into<String>, B: Into<Block>>(
    id: &str,
    label: &str,
    selected: &str,
    pages: impl IntoIterator<Item = (K, L, B)>,
) -> Block {
    let mut options = Vec::new();
    let mut content = Vec::new();
    for (key, name, page) in pages {
        let item = Item::new(key, name);
        content.push(when(id, Value::Text(item.key.clone()), page));
        options.push(item);
    }
    content.insert(
        0,
        control(
            Field::choice(id, label, selected, options).transient(),
            Selector(Style::Tabs),
        ),
    );
    stack(content)
}
/// Independent boolean keys make adding, removing and migrating choices explicit.
pub fn checklist<K: Into<String>, L: Into<String>>(
    title: &str,
    items: impl IntoIterator<Item = (K, L, bool)>,
) -> Block {
    section(
        title,
        items
            .into_iter()
            .map(|(id, name, value)| Field::switch(&id.into(), &name.into(), value)),
    )
}
pub fn accordion(id: &str, label: &str, expanded: bool, content: impl Into<Block>) -> Block {
    stack([
        control(Field::switch(id, label, expanded).transient(), Disclosure),
        when(id, Value::Flag(true), content),
    ])
}
struct Disclosure;
impl Widget for Disclosure {
    fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
        let open = ctx.value() == Some(Value::Flag(true));
        let arrow = if open { "[-]" } else { "[+]" };
        let mark = if ctx.focused {
            p.style().symbols.focus
        } else {
            ' '
        };
        let label = format!("{mark}{arrow} {}", ctx.field.unwrap().label);
        let t = p.theme();
        p.fill(p.bounds(), t.surface);
        p.write(
            p.bounds(),
            &label,
            p.color(if ctx.focused {
                p.style().focus
            } else {
                p.cues().action
            }),
            true,
            Align::Start,
        );
    }
    fn describe(&self, _: &Session, field: Option<&Field>, _: &State) -> String {
        if matches!(field.unwrap().control, Control::Switch { value: true }) {
            "已展开"
        } else {
            "已折叠"
        }
        .into()
    }
}
/// One-based page selector with previous, direct-entry and next actions.
pub fn pagination(id: &str, label: &str, current: i32, pages: i32) -> Block {
    control(
        Field::stepper(id, label, current, 1, pages, "页").transient(),
        Pager,
    )
}
struct Pager;
impl Widget for Pager {
    fn measure(&self, ctx: &Context<'_>) -> usize {
        ctx.row_height()
            * if ctx.width < 3 * ctx.metrics.min_w.max(6) {
                2
            } else {
                1
            }
    }
    fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
        let f = ctx.field.unwrap();
        let Control::Stepper { value, max, .. } = f.control else {
            unreachable!()
        };
        let (w, h) = (p.width(), ctx.row_height());
        let split = p.height() > h;
        let side = if split {
            w / 2
        } else {
            (w / 4).clamp(ctx.metrics.min_w.max(6), 12)
        };
        let center = if split {
            Cells::new(0, 0, w, h)
        } else {
            Cells::new(side, 0, w - side * 2, h)
        };
        let y = if split { h } else { 0 };
        let short = format!("{value}/{max}");
        let page = if short.len() + 5 <= usize::from(center.w) {
            format!("{value} / {max}")
        } else if short.len() + 3 <= usize::from(center.w) {
            short
        } else {
            value.to_string()
        };
        p.entry(
            center,
            &page,
            Target::new(
                "page",
                format!("{}，第 {value} 页，共 {max} 页，跳转", f.label),
                Action::Activate,
            )
            .current(true),
        );
        for (key, r, text, action, disabled) in [
            (
                "prev",
                Cells::new(0, y, side, h),
                "上页",
                Action::Decrease,
                value == 1,
            ),
            (
                "next",
                Cells::new(w - side, y, side, h),
                "下页",
                Action::Increase,
                value == max,
            ),
        ] {
            p.button(
                r,
                text,
                Target::new(key, format!("{}，{text}", f.label), action).disabled(disabled),
            );
        }
    }
    fn describe(&self, _: &Session, field: Option<&Field>, _: &State) -> String {
        let Control::Stepper { value, max, .. } = field.unwrap().control else {
            unreachable!()
        };
        format!("第 {value} 页，共 {max} 页")
    }
}
