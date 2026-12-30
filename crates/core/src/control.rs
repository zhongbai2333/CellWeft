use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Keys and labels are deliberately separate: changing language or order
/// must not change a saved choice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    pub key: String,
    pub label: String,
}

impl Item {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
        }
    }
}

impl<K: Into<String>, L: Into<String>> From<(K, L)> for Item {
    fn from((key, label): (K, L)) -> Self {
        Self::new(key, label)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Flag(bool),
    Number(i32),
    Text(String),
}

pub type Values = BTreeMap<String, Value>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Control {
    Switch {
        value: bool,
    },
    Stepper {
        value: i32,
        min: i32,
        max: i32,
        unit: String,
    },
    Choice {
        value: String,
        options: Vec<Item>,
    },
    Text {
        value: String,
        limit: usize,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        multiline: bool,
    },
    Button,
}

/// Optional presentation hints. They never change the persisted value type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Presentation {
    #[cfg(feature = "components")]
    Disclosure,
    #[cfg(feature = "components")]
    Command,
    #[cfg(feature = "components")]
    Primary,
    #[cfg(feature = "components")]
    Prompt,
    Search,
    Slider,
    Segments,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Field {
    pub id: String,
    pub label: String,
    pub group: String,
    pub help: String,
    pub disabled: bool,
    pub read_only: bool,
    #[cfg(feature = "components")]
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub transient: bool,
    pub control: Control,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub presentation: Option<Presentation>,
    #[serde(skip_serializing_if = "crate::FieldStyle::is_default")]
    pub style: crate::FieldStyle,
}

/// A field starts enabled. Disabled fields cannot receive focus, but read-only
/// values still participate in keyboard navigation and can be inspected.
impl Field {
    pub fn new(id: impl Into<String>, label: impl Into<String>, control: Control) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            control,
            presentation: None,
            style: crate::FieldStyle::default(),
            group: String::new(),
            help: String::new(),
            disabled: false,
            read_only: false,
            #[cfg(feature = "components")]
            transient: false,
        }
    }
    pub fn switch(id: &str, label: &str, value: bool) -> Self {
        Self::new(id, label, Control::Switch { value })
    }
    /// A draggable range, falling back to direct integer entry in narrow views.
    pub fn slider(id: &str, label: &str, value: i32, min: i32, max: i32, unit: &str) -> Self {
        let mut f = Self::stepper(id, label, value, min, max, unit);
        f.presentation = Some(Presentation::Slider);
        f
    }
    /// A short, visible list of mutually exclusive choices.
    pub fn segmented(
        id: &str,
        label: &str,
        value: &str,
        options: impl IntoIterator<Item = impl Into<Item>>,
    ) -> Self {
        let mut f = Self::choice(id, label, value, options);
        f.presentation = Some(Presentation::Segments);
        f
    }
    /// A single choice with a filterable, keyboard-accessible picker.
    pub fn searchable(
        id: &str,
        label: &str,
        value: &str,
        options: impl IntoIterator<Item = impl Into<Item>>,
    ) -> Self {
        let mut field = Self::choice(id, label, value, options);
        field.presentation = Some(Presentation::Search);
        field
    }
    pub fn stepper(id: &str, label: &str, value: i32, min: i32, max: i32, unit: &str) -> Self {
        Self::new(
            id,
            label,
            Control::Stepper {
                value,
                min,
                max,
                unit: unit.into(),
            },
        )
    }
    pub fn choice(
        id: &str,
        label: &str,
        value: &str,
        options: impl IntoIterator<Item = impl Into<Item>>,
    ) -> Self {
        Self::new(
            id,
            label,
            Control::Choice {
                value: value.into(),
                options: options.into_iter().map(Into::into).collect(),
            },
        )
    }
    pub fn text(id: &str, label: &str, value: &str, limit: usize) -> Self {
        Self::new(
            id,
            label,
            Control::Text {
                value: value.into(),
                limit,
                multiline: false,
            },
        )
    }
    /// LF-separated text. Values and undo history retain line breaks on every host.
    pub fn multiline(id: &str, label: &str, value: &str, limit: usize) -> Self {
        Self::new(
            id,
            label,
            Control::Text {
                value: value.replace("\r\n", "\n"),
                limit,
                multiline: true,
            },
        )
    }
    pub fn button(id: &str, label: &str) -> Self {
        Self::new(id, label, Control::Button)
    }
    pub fn help(mut self, help: impl Into<String>) -> Self {
        self.help = help.into();
        self
    }
    pub fn style(mut self, style: crate::FieldStyle) -> Self {
        self.style = style;
        self
    }
    pub fn tone(mut self, tone: crate::Tone) -> Self {
        self.style.tone = Some(tone);
        self
    }
    /// Override the page's button alignment, e.g. `Align::Start` for
    /// full-width actions used as list rows.
    pub fn button_align(mut self, align: crate::Align) -> Self {
        self.style.button_align = Some(align);
        self
    }
    /// Override a button's visual cue without changing its label or binding.
    /// A plain [Field::button] adopts the full-row command presentation.
    #[cfg(feature = "components")]
    pub fn button_cue(mut self, cue: crate::ButtonCue) -> Self {
        if self.presentation.is_none() && matches!(self.control, Control::Button) {
            self.presentation = Some(Presentation::Command);
        }
        self.style.button_cue = Some(cue);
        self
    }
    /// Omit extra vertical padding, e.g. for repeated search results.
    /// Wrapped text, inline help and the host's touch minima still fit.
    pub fn compact_height(mut self) -> Self {
        self.style.compact_height = true;
        self
    }
    pub fn switch_style(mut self, style: crate::SwitchStyle) -> Self {
        self.style.switch = Some(style);
        self
    }
    pub fn group(mut self, group: impl Into<String>) -> Self {
        self.group = group.into();
        self
    }
    pub fn disabled(mut self) -> Self {
        self.disabled = true;
        self
    }
    /// Keep a navigation value in the current view only. Navigation never
    /// dirties a document, invalidates an undo/redo step or cancels a task.
    #[cfg(feature = "components")]
    pub fn transient(mut self) -> Self {
        self.transient = true;
        self
    }
    pub fn is_transient(&self) -> bool {
        #[cfg(feature = "components")]
        {
            self.transient
        }
        #[cfg(not(feature = "components"))]
        {
            false
        }
    }
    pub fn read_only(mut self) -> Self {
        self.read_only = true;
        self
    }

    pub(crate) fn validate(&self) -> Result<(), Reject> {
        match (&self.control, self.presentation) {
            #[cfg(feature = "components")]
            (Control::Button, Some(Presentation::Command | Presentation::Primary)) => {}
            #[cfg(feature = "components")]
            (
                Control::Text {
                    multiline: false, ..
                },
                Some(Presentation::Prompt),
            ) => {}
            #[cfg(feature = "components")]
            (Control::Switch { .. }, Some(Presentation::Disclosure)) if self.transient => {}
            (_, None)
            | (Control::Choice { .. }, Some(Presentation::Segments | Presentation::Search)) => {}
            (Control::Stepper { min, max, .. }, Some(Presentation::Slider)) if min < max => {}
            _ => return Err(Reject::InvalidField),
        }
        if !valid_id(&self.id)
            || !valid_label(&self.label)
            || self.help.contains(char::is_control)
            || self.group.contains(char::is_control)
        {
            return Err(Reject::InvalidField);
        }
        match &self.control {
            Control::Choice { options, .. } => {
                let mut keys = HashSet::new();
                if options.is_empty()
                    || options.iter().any(|o| {
                        !valid_id(&o.key) || !valid_label(&o.label) || !keys.insert(&o.key)
                    })
                {
                    return Err(Reject::InvalidOptions);
                }
            }
            Control::Stepper { unit, .. } if unit.contains(char::is_control) => {
                return Err(Reject::InvalidField);
            }
            _ => {}
        }
        if let Some(value) = self.control.value() {
            self.control.validate_value(&value)?;
        }
        Ok(())
    }
    pub fn expanded(&self) -> Option<bool> {
        #[cfg(feature = "components")]
        if self.presentation == Some(Presentation::Disclosure)
            && let Control::Switch { value } = self.control
        {
            return Some(value);
        }
        None
    }
    pub fn actions(&self) -> Vec<Operation> {
        use Operation::*;
        if self.disabled {
            return Vec::new();
        }
        let mut ops = vec![Focus];
        if self.read_only {
            return ops;
        }
        match &self.control {
            Control::Button => ops.push(Activate),
            Control::Text { .. } => ops.extend([Set, Activate]),
            Control::Switch { value } => ops.extend([
                Set,
                Toggle,
                Activate,
                if *value { Decrease } else { Increase },
            ]),
            Control::Choice { options, .. } => {
                ops.extend([Set, Activate]);
                if options.len() > 1 {
                    ops.extend([Decrease, Increase]);
                }
            }
            Control::Stepper {
                value, min, max, ..
            } => {
                ops.extend([Set, Activate]);
                if value > min {
                    ops.push(Decrease)
                }
                if value < max {
                    ops.push(Increase)
                }
            }
        }
        ops
    }
}

pub fn valid_id(id: &str) -> bool {
    !id.trim().is_empty() && id.trim() == id && !id.contains(char::is_control)
}
fn valid_label(label: &str) -> bool {
    !label.trim().is_empty() && !label.contains(char::is_control)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Focus,
    Activate,
    Increase,
    Decrease,
    Toggle,
    Set,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Action {
    /// A private sub-action bound to a widget. Never treated as a saved value.
    #[cfg(feature = "components")]
    Command(String),
    Next,
    Previous,
    Focus,
    Activate,
    Increase,
    Decrease,
    Toggle,
    Set(Value),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Unchanged,
    Focused,
    Changed,
    Invoked,
    Edit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reject {
    InvalidField,
    DuplicateId,
    Missing,
    Disabled,
    ReadOnly,
    Unsupported,
    WrongType,
    Integer,
    Limit,
    InvalidOptions,
    InvalidOption,
    TooLong,
    SingleLine,
    NoFocus,
    Stale,
    Blocked,
    Busy,
}
impl Reject {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidField => "控件名称或标识无效",
            Self::DuplicateId => "标识重复",
            Self::Missing => "找不到控件",
            Self::Disabled => "此项已禁用",
            Self::ReadOnly => "此项只读",
            Self::Unsupported => "此项不支持该操作",
            Self::Integer => "请输入有效整数",
            Self::WrongType => "数值类型不匹配",
            Self::Limit => "已达到边界或超出范围",
            Self::InvalidOptions => "选项标识重复或列表为空",
            Self::InvalidOption => "没有此选项",
            Self::TooLong => "内容超过长度限制",
            Self::SingleLine => "仅允许单行文本，不能含控制字符",
            Self::NoFocus => "没有可操作项",
            Self::Stale => "界面已变化，请重新选择",
            Self::Blocked => "请先处理当前对话框",
            Self::Busy => "正在处理，请稍候",
        }
    }
}

impl std::fmt::Display for Reject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message())
    }
}
impl std::error::Error for Reject {}

impl Control {
    pub fn value(&self) -> Option<Value> {
        match self {
            Self::Switch { value } => Some(Value::Flag(*value)),
            Self::Stepper { value, .. } => Some(Value::Number(*value)),
            Self::Text { value, .. } | Self::Choice { value, .. } => {
                Some(Value::Text(value.clone()))
            }
            Self::Button => None,
        }
    }
    pub fn display(&self) -> &str {
        match self {
            Self::Switch { value: true } => "开启",
            Self::Switch { value: false } => "关闭",
            Self::Text { value, .. } => value,
            Self::Choice { value, options } => options
                .iter()
                .find(|o| o.key == *value)
                .map_or("", |o| &o.label),
            Self::Button => "执行",
            Self::Stepper { .. } => "",
        }
    }
    pub fn formatted(&self) -> String {
        match self {
            Self::Text {
                value,
                multiline: true,
                ..
            } => value.replace('\n', " ↵ "),
            Self::Stepper { value, unit, .. } => format!("{value} {unit}").trim_end().into(),
            _ => self.display().to_owned(),
        }
    }
    pub fn role(&self) -> &'static str {
        match self {
            Self::Switch { .. } => "switch",
            Self::Stepper { .. } => "spinbutton",
            Self::Text { .. } => "textbox",
            Self::Choice { .. } => "combobox",
            Self::Button => "button",
        }
    }
    pub fn validate_value(&self, val: &Value) -> Result<(), Reject> {
        match (self, val) {
            (Self::Switch { .. }, Value::Flag(_)) => Ok(()),
            (Self::Stepper { min, max, .. }, Value::Number(n)) => {
                if (*min..=*max).contains(n) {
                    Ok(())
                } else {
                    Err(Reject::Limit)
                }
            }
            (Self::Choice { options, .. }, Value::Text(v)) => {
                if options.iter().any(|o| o.key == *v) {
                    Ok(())
                } else {
                    Err(Reject::InvalidOption)
                }
            }
            (
                Self::Text {
                    limit, multiline, ..
                },
                Value::Text(v),
            ) => crate::text::validate_input(v, *limit, *multiline),
            (Self::Button, _) => Err(Reject::Unsupported),
            _ => Err(Reject::WrongType),
        }
    }

    pub(crate) fn apply(&mut self, action: Action) -> Result<Change, Reject> {
        use Action::*;
        let val = match (&*self, action) {
            (_, Set(val)) => val,
            (Self::Switch { value }, Toggle | Activate) => Value::Flag(!*value),
            (Self::Switch { .. }, Increase) => Value::Flag(true),
            (Self::Switch { .. }, Decrease) => Value::Flag(false),
            (Self::Stepper { value, .. }, Increase) => {
                Value::Number(value.checked_add(1).ok_or(Reject::Limit)?)
            }
            (Self::Stepper { value, .. }, Decrease) => {
                Value::Number(value.checked_sub(1).ok_or(Reject::Limit)?)
            }
            (Self::Choice { value, options }, action @ (Increase | Decrease | Activate)) => {
                let pos = options
                    .iter()
                    .position(|o| o.key == *value)
                    .ok_or(Reject::InvalidOption)?;
                let next = if action == Decrease {
                    pos.checked_sub(1).unwrap_or(options.len() - 1)
                } else {
                    (pos + 1) % options.len()
                };
                Value::Text(options[next].key.clone())
            }
            (Self::Button, Activate) => return Ok(Change::Invoked),
            (Self::Text { .. } | Self::Stepper { .. }, Activate) => return Ok(Change::Edit),
            _ => return Err(Reject::Unsupported),
        };
        self.validate_value(&val)?;
        if self.value().as_ref() == Some(&val) {
            return Ok(Change::Unchanged);
        }
        match (self, val) {
            (Self::Switch { value }, Value::Flag(v)) => *value = v,
            (Self::Stepper { value, .. }, Value::Number(v)) => *value = v,
            (Self::Choice { value, .. } | Self::Text { value, .. }, Value::Text(v)) => *value = v,
            _ => return Err(Reject::WrongType),
        }
        Ok(Change::Changed)
    }
}

/// An upper byte limit also bounds pathological combining-character sequences.
pub const MAX_TEXT_BYTES: usize = 64 * 1024;
