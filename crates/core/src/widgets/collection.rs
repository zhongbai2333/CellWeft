use crate::{
    Action, Align, Control, Field, Form, Item, Reject, Session, Value, component::*, grid::Cells,
    layout::Block,
};
use unicode_width::UnicodeWidthStr;

/// A row keeps its persistent key when reordered or relabelled.
pub struct Row {
    key: String,
    cells: Vec<String>,
}
impl Row {
    pub fn new(key: impl Into<String>, cells: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            key: key.into(),
            cells: cells.into_iter().map(Into::into).collect(),
        }
    }
}
/// A branch with no children is a leaf.
pub struct Branch {
    item: Item,
    children: Vec<Branch>,
}
impl Branch {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            item: Item::new(id, label),
            children: vec![],
        }
    }
    pub fn children(mut self, children: impl IntoIterator<Item = Self>) -> Self {
        self.children = children.into_iter().collect();
        self
    }
}
struct Outline {
    depth: usize,
    end: usize,
}
enum Data {
    List,
    Table {
        headers: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    Tree(Vec<Outline>),
    Virtual {
        len: usize,
        label: Box<dyn Fn(usize) -> String>,
    },
}
struct Rows {
    data: Data,
    limit: usize,
}
pub struct Collection {
    field: Field,
    rows: Rows,
}
impl Collection {
    fn new(field: Field, data: Data) -> Self {
        Self {
            field,
            rows: Rows { data, limit: 6 },
        }
    }
    /// Upper bound, independent of the number of records.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows.limit = rows.clamp(1, 256);
        self
    }
    /// Treat the current row as view state, independent of save and undo.
    pub fn transient(mut self) -> Self {
        self.field = self.field.transient();
        self
    }
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.field = self.field.help(help);
        self
    }
    pub fn read_only(mut self) -> Self {
        self.field = self.field.read_only();
        self
    }
    pub fn disabled(mut self) -> Self {
        self.field = self.field.disabled();
        self
    }
}
impl From<Collection> for Block {
    fn from(value: Collection) -> Self {
        control(value.field, value.rows)
    }
}

pub fn list(
    id: &str,
    label: &str,
    selected: &str,
    items: impl IntoIterator<Item = impl Into<Item>>,
) -> Collection {
    Collection::new(Field::searchable(id, label, selected, items), Data::List)
}
/// The page number presented to the user and stored in the document is one-based.
/// The provider receives a zero-based index and is never asked for off-window rows.
pub fn virtual_list(
    id: &str,
    label: &str,
    current: i32,
    len: usize,
    provider: impl Fn(usize) -> String + 'static,
) -> Collection {
    let max = i32::try_from(len).unwrap_or(0);
    Collection::new(
        Field::stepper(id, label, current, 1, max, ""),
        Data::Virtual {
            len,
            label: Box::new(provider),
        },
    )
}
/// Columns collapse from the right; narrow rows keep all cells in their
/// accessible label and in the searchable detail picker.
pub fn table(
    id: &str,
    label: &str,
    selected: &str,
    columns: impl IntoIterator<Item = impl Into<String>>,
    rows: impl IntoIterator<Item = Row>,
) -> Collection {
    let headers = columns.into_iter().map(Into::into).collect::<Vec<_>>();
    let mut items = Vec::new();
    let mut data = Vec::new();
    for row in rows {
        let text = headers
            .iter()
            .zip(&row.cells)
            .map(|(k, v)| format!("{k} {v}"))
            .collect::<Vec<_>>()
            .join("，");
        items.push(Item::new(row.key, text));
        data.push(row.cells);
    }
    Collection::new(
        Field::searchable(id, label, selected, items),
        Data::Table {
            headers,
            rows: data,
        },
    )
}
pub fn tree(
    id: &str,
    label: &str,
    selected: &str,
    roots: impl IntoIterator<Item = Branch>,
) -> Collection {
    let mut pending: Vec<_> = roots.into_iter().map(|b| (0, b)).collect();
    pending.reverse();
    let mut items = Vec::new();
    let mut nodes: Vec<Outline> = Vec::new();
    let mut parents = Vec::new();
    while let Some((depth, node)) = pending.pop() {
        while parents.len() > depth {
            let i: usize = parents.pop().unwrap();
            nodes[i].end = items.len();
        }
        parents.push(items.len());
        items.push(node.item);
        nodes.push(Outline { depth, end: 0 });
        pending.extend(node.children.into_iter().rev().map(|c| (depth + 1, c)));
    }
    for i in parents {
        nodes[i].end = items.len();
    }
    Collection::new(
        Field::searchable(id, label, selected, items),
        Data::Tree(nodes),
    )
}

/// Only trees need a visible index. A million-row virtual list allocates no
/// per-record values, regions or descriptions.
struct Window {
    selected: usize,
    count: usize,
    position: usize,
    first: usize,
    length: usize,
    indices: Option<Vec<usize>>,
}
impl Window {
    fn index(&self, pos: usize) -> usize {
        self.indices.as_ref().map_or(pos, |v| v[pos])
    }
    fn paged(&self) -> bool {
        self.length < self.count
    }
}

impl Rows {
    fn selected(f: &Field) -> usize {
        match &f.control {
            Control::Stepper { value, .. } => (*value - 1) as usize,
            Control::Choice { options, value } => {
                options.iter().position(|o| o.key == *value).unwrap()
            }
            _ => unreachable!(),
        }
    }
    fn label(&self, f: &Field, i: usize) -> String {
        match (&self.data, &f.control) {
            (Data::Virtual { label, .. }, _) => label(i).replace(char::is_control, " "),
            (_, Control::Choice { options, .. }) => options[i].label.clone(),
            _ => unreachable!(),
        }
    }
    fn pick(f: &Field, i: usize) -> Action {
        match &f.control {
            Control::Choice { options, .. } => Action::Set(Value::Text(options[i].key.clone())),
            _ => Action::Set(Value::Number((i + 1) as i32)),
        }
    }
    fn closed(state: &State, nodes: &[Outline], i: usize, selected: usize) -> bool {
        state.contains_key(&i.to_string()) && !(i < selected && selected < nodes[i].end)
    }
    fn window(&self, f: &Field, state: &State, limit: usize) -> Window {
        let selected = Self::selected(f);
        let indices = if let Data::Tree(nodes) = &self.data {
            let mut visible = Vec::new();
            let mut i = 0;
            while i < nodes.len() {
                visible.push(i);
                i = if Self::closed(state, nodes, i, selected) {
                    nodes[i].end
                } else {
                    i + 1
                };
            }
            Some(visible)
        } else {
            None
        };
        let count = if let Some(v) = &indices {
            v.len()
        } else if let Data::Virtual { len, .. } = &self.data {
            *len
        } else if let Control::Choice { options, .. } = &f.control {
            options.len()
        } else {
            0
        };
        let position = indices
            .as_ref()
            .map_or(selected, |v| v.binary_search(&selected).unwrap());
        let length = limit.min(count).max(1);
        let first = position / length * length;
        Window {
            selected,
            count,
            position,
            first,
            length,
            indices,
        }
    }
    fn viewport(&self, ctx: &Context<'_>) -> Window {
        let room = ctx
            .available_rows
            .saturating_sub(1 + usize::from(matches!(self.data, Data::Table { .. })));
        let limit = (room / ctx.row_height())
            .saturating_sub(1)
            .max(2)
            .min(self.limit);
        self.window(ctx.field.unwrap(), ctx.state, limit)
    }
}

impl Widget for Rows {
    fn validate(&self) -> Result<(), Reject> {
        if let Data::Table { headers, rows } = &self.data
            && (headers.is_empty()
                || headers
                    .iter()
                    .any(|s| s.trim().is_empty() || s.contains(char::is_control))
                || rows.iter().any(|row| row.len() != headers.len()))
        {
            return Err(Reject::InvalidOptions);
        }
        Ok(())
    }
    fn preferred_width(&self) -> u16 {
        if matches!(self.data, Data::Table { .. }) {
            44
        } else {
            24
        }
    }
    fn measure(&self, ctx: &Context<'_>) -> usize {
        let window = self.viewport(ctx);
        let header = 1 + usize::from(matches!(self.data, Data::Table { .. }));
        let f = ctx.field.unwrap();
        header
            + (window.length + usize::from(window.paged() && !f.disabled && !f.read_only))
                * ctx.row_height()
    }
    fn input(
        &self,
        _: &Form,
        f: &Field,
        action: Action,
        state: &mut State,
    ) -> Result<Action, Reject> {
        if let Data::Tree(nodes) = &self.data {
            let selected = Self::selected(f);
            let i = match &action {
                Action::Command(key) => key
                    .parse::<usize>()
                    .ok()
                    .filter(|i| *i < nodes.len())
                    .ok_or(Reject::Unsupported)?,
                Action::Activate => selected,
                Action::Increase | Action::Decrease => {
                    let w = self.window(f, state, self.limit);
                    let next = if action == Action::Increase {
                        (w.position + 1) % w.count
                    } else {
                        (w.position + w.count - 1) % w.count
                    };
                    return Ok(Self::pick(f, w.index(next)));
                }
                _ => return Ok(action),
            };
            if nodes[i].end > i + 1 {
                if Self::closed(state, nodes, i, selected) {
                    state.remove(&i.to_string());
                } else {
                    state.insert(i.to_string(), String::new());
                }
                return Ok(Self::pick(f, i));
            }
            if matches!(action, Action::Command(_)) {
                return Ok(Self::pick(f, i));
            }
        }
        Ok(action)
    }
    fn describe(&self, _: &Session, field: Option<&Field>, state: &State) -> String {
        let f = field.unwrap();
        let w = self.window(f, state, self.limit);
        let hint = match &self.data {
            Data::Tree(nodes) if nodes[w.selected].end > w.selected + 1 => {
                if Self::closed(state, nodes, w.selected, w.selected) {
                    "已折叠，确认展开"
                } else {
                    "已展开，确认折叠"
                }
            }
            Data::Virtual { .. } => "确认可输入行号",
            _ => "确认可搜索",
        };
        format!(
            "第 {} 项，共 {} 项，{}，{hint}",
            w.position + 1,
            w.count,
            self.label(f, w.selected)
        )
    }
    fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
        let f = ctx.field.unwrap();
        let win = self.viewport(ctx);
        let theme = p.theme();
        let h = ctx.row_height();
        let w = p.width();
        let cues = p.cues();
        let locked = f.read_only || f.disabled;
        let filled = ctx.focused && p.style().highlight == crate::Highlight::Fill;
        let current = if locked {
            theme.muted
        } else {
            p.color(cues.selected)
        };
        let count = format!("{} / {}", win.position + 1, win.count);
        let right = (count.width().min(usize::from(w / 2))) as u16;
        let mark = if ctx.focused {
            p.style().symbols.focus
        } else {
            ' '
        };
        let state = if f.disabled {
            "禁用 "
        } else if f.read_only {
            "只读 "
        } else {
            ""
        };
        let title = format!("{mark} {state}{}", f.label);
        p.write(
            Cells::new(0, 0, w - right, 1),
            &title,
            if ctx.focused {
                p.color(p.style().focus)
            } else {
                theme.muted
            },
            true,
            Align::Start,
        );
        p.write(
            Cells::new(w - right, 0, right, 1),
            &count,
            theme.muted,
            false,
            Align::End,
        );
        let mut y = 1;
        if let Data::Table { headers, .. } = &self.data {
            cells(p, Cells::new(2, y, w - 2, 1), headers, theme.muted, true);
            y += 1;
        }
        for pos in win.first..(win.first + win.length).min(win.count) {
            let i = win.index(pos);
            let active = i == win.selected;
            let rect = Cells::new(0, y, w, h);
            let mut label = self.label(f, i);
            let color = if filled && active {
                theme.background
            } else if active || f.disabled {
                current
            } else {
                theme.foreground
            };
            if active {
                p.fill(
                    rect,
                    if filled {
                        p.color(p.style().focus)
                    } else {
                        theme.surface
                    },
                );
            }
            if !locked || active {
                let glyph = if locked { '*' } else { cues.mark(active) };
                p.write(
                    rect,
                    &glyph.to_string(),
                    if active { color } else { p.color(cues.action) },
                    active,
                    Align::Start,
                );
            }
            let content = Cells::new(2, y, w - 2, h);
            let mut action = Self::pick(f, i);
            match &self.data {
                Data::Table { rows, .. } => cells(p, content, &rows[i], color, active),
                Data::Tree(nodes) => {
                    let depth = nodes[i].depth;
                    let state = if nodes[i].end == i + 1 {
                        "·"
                    } else {
                        action = Action::Command(i.to_string());
                        if Self::closed(ctx.state, nodes, i, win.selected) {
                            "+"
                        } else {
                            "-"
                        }
                    };
                    let indent = " ".repeat((depth * 2).min(usize::from(w / 3)));
                    p.write(
                        content,
                        &format!("{indent}{state} {label}"),
                        color,
                        active,
                        Align::Start,
                    );
                    let status = match state {
                        "+" => "，已折叠",
                        "-" => "，已展开",
                        _ => "",
                    };
                    label = format!("第 {} 层，{label}{status}", depth + 1);
                }
                _ => p.write(content, &label, color, active, Align::Start),
            }
            // An activated list item can also open the (searchable) picker.
            if active && !matches!(action, Action::Command(_)) {
                action = Action::Activate;
            }
            p.target(
                rect,
                Target::new(
                    match &f.control {
                        Control::Choice { options, .. } => format!("row-{}", options[i].key),
                        _ => format!("row{i}"),
                    },
                    format!(
                        "{}，{}，第 {} 项，共 {} 项",
                        f.label,
                        label,
                        pos + 1,
                        win.count
                    ),
                    action,
                )
                .selected(active)
                .current(active),
            );
            y += h;
        }
        if win.paged() && !locked {
            let y = p.height() - h;
            let prev = win.first.saturating_sub(win.length);
            let next = (win.first + win.length).min(win.count - 1);
            for (x, width, position, key, text, disabled) in [
                (0, w / 2, prev, "prev", "上页", win.first == 0),
                (
                    w / 2,
                    w - w / 2,
                    next,
                    "next",
                    "下页",
                    win.first + win.length >= win.count,
                ),
            ] {
                let rect = Cells::new(x, y, width, h);
                p.button(
                    rect,
                    text,
                    Target::new(
                        key,
                        format!("{}，{text}", f.label),
                        Self::pick(f, win.index(position)),
                    )
                    .disabled(disabled),
                );
            }
        }
    }
}
fn cells(p: &mut Painter<'_>, r: Cells, values: &[String], color: u32, bold: bool) {
    let count = values.len().min(usize::from(r.w / 10).max(1)) as u16;
    let rest = r.w / (count + 1);
    let mut x = r.x;
    for (i, text) in values.iter().take(count.into()).enumerate() {
        let w = if i == 0 {
            r.w - (count - 1) * rest
        } else {
            rest
        };
        p.write(
            Cells::new(x, r.y, w - 1, r.h),
            text,
            color,
            bold,
            Align::Start,
        );
        x += w;
    }
}
