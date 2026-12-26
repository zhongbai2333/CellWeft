//! Transactional form session shared by the keyboard, DOM, and transcript hosts.
use crate::{
    Action, Art, Change, Control, Dialog, DialogKind, Entry, Field, Form, Handler, Job,
    Preferences, Progress, Reject, Response, Snapshot, THEMES, Theme, Ticket, Update, Value,
    Values, dialog::Decision,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// A user request. Only these public intents can cross the browser boundary.
/// In particular a client cannot bypass a discard dialog with a "confirmed" flag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Intent {
    Field { id: Option<String>, action: Action },
    Save,
    Discard,
    Quit,
    Back,
    Help,
    Panel,
    Palette,
    Filter { query: String },
    Pick { index: usize },
    Select { id: String },
    Undo,
    Redo,
    CycleTheme,
    Motion,
    Art,
    CancelTask,
    Retry,
}

impl From<Action> for Intent {
    fn from(action: Action) -> Self {
        Self::Field { id: None, action }
    }
}
impl Intent {
    pub fn on(id: impl Into<String>, action: Action) -> Self {
        Self::Field {
            id: Some(id.into()),
            action,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Signal {
    None,
    BeginEdit,
    Exit,
    Store(Document),
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub schema: u16,
    pub application: String,
    pub fields: Values,
    pub preferences: Preferences,
}

#[derive(Clone, Debug, Serialize)]
pub struct Notice {
    pub serial: u32,
    pub error: bool,
    pub text: String,
}

pub type Errors = BTreeMap<String, String>;
type Validator = Box<dyn Fn(&Values) -> Errors>;

struct Panel {
    title: String,
    render: Box<dyn Fn(&Values) -> String>,
}

/// All serialized properties are read-only observations. Recreate this view
/// after dispatch, never use it to write state back wholesale.
#[derive(Serialize)]
pub struct Screen<'a> {
    pub id: &'a str,
    pub brand: &'a str,
    pub title: &'a str,
    pub subtitle: &'a str,
    pub panel_title: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<&'a crate::Layout>,
    pub form: Snapshot<'a>,
    pub dirty: bool,
    pub modified: Vec<&'a str>,
    pub errors: &'a Errors,
    pub notice: &'a Notice,
    pub dialog: Option<&'a Dialog>,
    pub task: Option<&'a Progress>,
    pub theme: &'a Theme,
    pub preferences: &'a Preferences,
    pub can_undo: bool,
    pub can_redo: bool,
    pub can_retry: bool,
    pub art: &'static str,
}

#[derive(Clone)]
struct Edit {
    id: String,
    before: Value,
    after: Value,
}

pub struct Session {
    id: String,
    brand: String,
    title: String,
    subtitle: String,
    panel: Option<Panel>,
    form: Form,
    pub(crate) layout: Option<crate::Layout>,
    validator: Validator,
    handler: Handler,
    prefs: Preferences,
    themes: &'static [Theme],
    art: Art,
    defaults: Values,
    baseline: Document,
    errors: Errors,
    undo: VecDeque<Edit>,
    redo: Vec<Edit>,
    dialog: Option<Dialog>,
    job: Option<Job>,
    retry: Option<String>,
    serial: Ticket,
    notice: Notice,
    revision: u64,
}

impl Session {
    pub fn new(id: &str, title: &str, fields: Vec<Field>) -> Result<Self, Reject> {
        if id.is_empty()
            || !id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
            || title.trim().is_empty()
            || title.contains(char::is_control)
        {
            return Err(Reject::InvalidField);
        }
        let form = Form::new(fields)?;
        let prefs = Preferences::default();
        let baseline = Document {
            schema: 1,
            application: id.into(),
            fields: form.values(),
            preferences: prefs.clone(),
        };
        Ok(Self {
            id: id.into(),
            brand: "CellWeft".into(),
            title: title.into(),
            subtitle: String::new(),
            panel: None,
            form,
            layout: None,
            validator: Box::new(|_| Errors::new()),
            handler: Box::new(|id, _| Response::Message(format!("已执行 {id}"))),
            prefs,
            themes: THEMES,
            art: Art { frames: &[] },
            defaults: baseline.fields.clone(),
            baseline,
            errors: Errors::new(),
            undo: VecDeque::new(),
            redo: Vec::new(),
            dialog: None,
            job: None,
            retry: None,
            serial: 0,
            notice: Notice {
                serial: 0,
                error: false,
                text: "就绪".into(),
            },
            revision: 0,
        })
    }
    /// Short application name shared by all graphical headers. This is
    /// independent of the stable application id used for local storage.
    pub fn brand(mut self, brand: impl Into<String>) -> Self {
        let brand = brand.into().replace(char::is_control, " ");
        if !brand.trim().is_empty() {
            self.brand = brand.trim().to_owned();
        }
        self
    }

    pub fn brand_name(&self) -> &str {
        &self.brand
    }
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = subtitle.into().replace(char::is_control, " ");
        self
    }
    /// Register a read-only text panel. The callback runs on demand on a
    /// snapshot of the current draft. It must be fast and side-effect free.
    pub fn panel(mut self, title: &str, render: impl Fn(&Values) -> String + 'static) -> Self {
        let title = title.replace(char::is_control, " ");
        self.panel = Some(Panel {
            title: if title.trim().is_empty() {
                "预览".into()
            } else {
                title
            },
            render: Box::new(render),
        });
        self
    }
    pub fn panel_title(&self) -> Option<&str> {
        self.panel.as_ref().map(|p| p.title.as_str())
    }
    pub fn validate_with(mut self, f: impl Fn(&Values) -> Errors + 'static) -> Self {
        self.validator = Box::new(f);
        self
    }
    pub fn on_button(mut self, f: impl Fn(&str, &Values) -> Response + 'static) -> Self {
        self.handler = Box::new(f);
        self
    }
    pub fn artwork(mut self, art: Art) -> Self {
        self.art = art;
        self
    }
    pub fn themes(mut self, themes: &'static [Theme]) -> Self {
        if !themes.is_empty() {
            self.themes = themes;
            self.prefs.theme = 0;
            self.baseline.preferences.theme = 0;
        }
        self
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn title(&self) -> &str {
        &self.title
    }
    pub fn form(&self) -> &Form {
        &self.form
    }
    pub fn notice(&self) -> &Notice {
        &self.notice
    }
    pub fn dialog(&self) -> Option<&Dialog> {
        self.dialog.as_ref()
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn theme(&self) -> &Theme {
        &self.themes[self.prefs.theme]
    }
    pub fn animated(&self) -> bool {
        self.art.frames.len() > 1
    }
    pub fn subtitle_text(&self) -> &str {
        &self.subtitle
    }
    pub fn art_frame(&self, index: usize) -> &str {
        self.art.frame(index)
    }
    pub fn preferences(&self) -> &Preferences {
        &self.prefs
    }
    pub fn errors(&self) -> &Errors {
        &self.errors
    }
    pub fn progress(&self) -> Option<&Progress> {
        self.job.as_ref().map(|t| &t.info)
    }
    pub fn modified(&self, id: &str) -> bool {
        self.form.get(id).and_then(|f| f.control.value()).as_ref() != self.baseline.fields.get(id)
    }
    pub fn dirty(&self) -> bool {
        self.prefs != self.baseline.preferences
            || self.form.fields().iter().any(|f| self.modified(&f.id))
    }
    pub fn screen(&self, frame: usize) -> Screen<'_> {
        Screen {
            id: &self.id,
            brand: &self.brand,
            title: &self.title,
            subtitle: &self.subtitle,
            panel_title: self.panel_title(),
            layout: self.layout(),
            form: self.form.snapshot(),
            dirty: self.dirty(),
            errors: &self.errors,
            modified: self
                .form
                .fields()
                .iter()
                .filter(|f| self.modified(&f.id))
                .map(|f| f.id.as_str())
                .collect(),
            notice: &self.notice,
            dialog: self.dialog(),
            task: self.progress(),
            theme: self.theme(),
            preferences: &self.prefs,
            can_undo: !self.undo.is_empty(),
            can_redo: !self.redo.is_empty(),
            can_retry: self.retry.is_some(),
            art: if self.prefs.art {
                self.art.frame(if self.prefs.motion { frame } else { 0 })
            } else {
                ""
            },
        }
    }
    pub fn document(&self) -> Document {
        Document {
            schema: 1,
            application: self.id.clone(),
            fields: self.form.values(),
            preferences: self.prefs.clone(),
        }
    }

    /// Import into a clone first, so a corrupt or incompatible document cannot
    /// partially update an existing draft. Fields added later keep their defaults.
    pub fn load(&mut self, doc: Document) -> Result<(), Reject> {
        if doc.schema != 1
            || doc.application != self.id
            || doc.preferences.theme >= self.themes.len()
        {
            return Err(Reject::InvalidField);
        }
        let mut next = self.form.clone();
        next.merge(&self.defaults)?;
        next.merge(&doc.fields)?;
        if !(self.validator)(&next.values()).is_empty() {
            return Err(Reject::InvalidField);
        }
        self.form = next;
        self.prefs = doc.preferences;
        self.baseline = self.document();
        self.clear_transient();
        self.notify("已载入本地设置", false);
        Ok(())
    }
    fn clear_transient(&mut self) {
        self.errors.clear();
        self.undo.clear();
        self.redo.clear();
        self.dialog = None;
        self.job = None;
        self.retry = None;
    }

    /// Check a complete outgoing document before any storage side effects.
    pub fn check_document(&self, doc: &Document) -> Result<(), Reject> {
        if doc.application != self.id
            || doc.schema != 1
            || doc.preferences.theme >= self.themes.len()
        {
            return Err(Reject::InvalidField);
        }
        let mut check = self.form.clone();
        check.merge(&doc.fields)?;
        if check.values() != doc.fields || !(self.validator)(&doc.fields).is_empty() {
            return Err(Reject::InvalidField);
        }
        Ok(())
    }

    /// Only the storage host can acknowledge success. A later edit remains dirty.
    pub fn stored(&mut self, doc: Document) -> Result<(), Reject> {
        self.check_document(&doc)?;
        self.baseline = doc;
        self.notify(
            if self.dirty() {
                "已保存，仍有新修改"
            } else {
                "已保存"
            },
            false,
        );
        Ok(())
    }
    pub fn notify(&mut self, text: impl Into<String>, error: bool) {
        self.notice = Notice {
            serial: self.notice.serial.wrapping_add(1),
            error,
            text: text.into().replace(char::is_control, " "),
        };
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn send(&mut self, intent: impl Into<Intent>) -> Result<Signal, Reject> {
        let result = self.route(intent.into());
        if let Err(error) = result {
            self.notify(error.message(), true)
        }
        self.revision = self.revision.wrapping_add(1);
        result
    }

    fn route(&mut self, intent: Intent) -> Result<Signal, Reject> {
        use Intent::*;
        if let Some(dialog) = self.dialog.as_mut() {
            let chosen = match intent {
                Back => {
                    self.dialog = None;
                    return Ok(Signal::None);
                }
                Filter { query } => {
                    dialog.filter(query)?;
                    return Ok(Signal::None);
                }
                Pick { index } => index,
                Field {
                    id: None,
                    action: Action::Activate,
                } => dialog.index,
                Field { id: None, action } => {
                    dialog.navigate(action)?;
                    return Ok(Signal::None);
                }
                _ => return Err(Reject::Blocked),
            };
            let next = dialog
                .items
                .get(chosen)
                .ok_or(Reject::NoFocus)?
                .decision
                .clone();
            self.dialog = None;
            return match next {
                Decision::Send(intent) => self.route(intent),
                Decision::Quit => {
                    self.job = None;
                    Ok(Signal::Exit)
                }
                Decision::Discard => {
                    self.form.merge(&self.baseline.fields)?;
                    self.prefs = self.baseline.preferences.clone();
                    self.clear_transient();
                    self.notify("已恢复上次保存的内容", false);
                    Ok(Signal::None)
                }
            };
        }
        match intent {
            Field { id, action } => return self.field(id.as_deref(), action),
            Palette => self.open_palette(),
            Panel => {
                let panel = self.panel.as_ref().ok_or(Reject::Unsupported)?;
                let body = (panel.render)(&self.form.values())
                    .replace(|c: char| c != '\n' && c.is_control(), " ");
                self.dialog = Some(Dialog::new(
                    DialogKind::Panel,
                    &panel.title,
                    body,
                    vec![Entry::new("返回", "Esc", Back)],
                ));
            }
            Select { id } => self.open_choice(&id)?,
            Help => {
                self.dialog = Some(Dialog::new(
                    DialogKind::Help,
                    "操作帮助",
                    "按 / 查找字段或命令。方向键移动和调整，空格切换，回车编辑或确认，Esc 返回。\nCtrl+S 保存，Ctrl+Z 撤销，Ctrl+Y 重做。编辑时 Ctrl+A 全选，Shift 加方向键选择文字。\nF2 切换主题。任务运行时按 x 取消，失败后在命令面板中重试。",
                    vec![Entry::new("返回", "Esc", Back)],
                ))
            }
            Back => {}
            Discard | Quit => {
                let quit = matches!(intent, Quit);
                if !self.dirty() && self.job.is_none() {
                    if quit {
                        return Ok(Signal::Exit);
                    }
                    self.notify("没有未保存的修改", false);
                } else {
                    let title = if quit {
                        "放弃修改并退出？"
                    } else {
                        "放弃本次修改？"
                    };
                    let body = if self.job.is_some() {
                        "将取消正在运行的任务，并恢复上次保存的内容。"
                    } else {
                        "将恢复上次保存的设置，此操作无法撤销。"
                    };
                    self.dialog = Some(Dialog::new(
                        if quit {
                            DialogKind::Quit
                        } else {
                            DialogKind::Discard
                        },
                        title,
                        body,
                        vec![
                            Entry::new("继续编辑", "Esc", Back),
                            Entry::confirmation(quit),
                        ],
                    ));
                }
            }
            Save => {
                let doc = self.document();
                self.errors = (self.validator)(&doc.fields);
                for value in self.errors.values_mut() {
                    *value = value.replace(char::is_control, " ");
                }
                if self.errors.is_empty() {
                    return Ok(Signal::Store(doc));
                }
                if let Some(f) = self
                    .form
                    .fields()
                    .iter()
                    .find(|f| self.errors.contains_key(&f.id) && !f.disabled)
                {
                    let id = f.id.clone();
                    self.form.send(Some(&id), Action::Focus)?;
                    self.notify(
                        format!(
                            "{}，{}",
                            self.form.current().unwrap().label,
                            self.errors[&id]
                        ),
                        true,
                    );
                } else {
                    self.notify(
                        self.errors.values().next().cloned().unwrap_or_default(),
                        true,
                    );
                }
            }
            Undo | Redo => self.history(matches!(intent, Redo))?,
            CycleTheme => {
                self.prefs.theme = (self.prefs.theme + 1) % self.themes.len();
                self.notify(format!("主题 · {}", self.theme().name), false);
            }
            Motion => {
                self.prefs.motion = !self.prefs.motion;
                self.notify(
                    if self.prefs.motion {
                        "已允许动态效果"
                    } else {
                        "已减少动态效果"
                    },
                    false,
                );
            }
            Art => {
                self.prefs.art = !self.prefs.art;
                self.notify(
                    if self.prefs.art {
                        "已显示字符画"
                    } else {
                        "已隐藏字符画"
                    },
                    false,
                );
            }
            Retry => {
                let id = self.retry.clone().ok_or(Reject::Missing)?;
                return self.field(Some(&id), Action::Activate);
            }
            CancelTask => {
                self.job.take().ok_or(Reject::Missing)?;
                self.notify("任务已取消", false);
            }
            Pick { .. } | Filter { .. } => return Err(Reject::Stale),
        }
        Ok(Signal::None)
    }
    fn field(&mut self, id: Option<&str>, action: Action) -> Result<Signal, Reject> {
        let target = id.or(self.form.focus_id()).ok_or(Reject::NoFocus)?;
        let Some(f) = self.form.get(target) else {
            return Err(Reject::Missing);
        };
        if matches!(f.control, Control::Choice { .. }) && action == Action::Activate {
            let id = f.id.clone();
            self.open_choice(&id)?;
            return Ok(Signal::None);
        }
        if matches!(f.control, Control::Button) && action == Action::Activate && self.job.is_some()
        {
            return Err(Reject::Busy);
        }
        let before = f.control.value();
        let change = self.form.send(id, action)?;
        let field = self.form.current().ok_or(Reject::NoFocus)?;
        match change {
            Change::Changed => {
                self.errors.remove(&field.id);
                self.redo.clear();
                if self.undo.len() >= 64 {
                    self.undo.pop_front();
                }
                self.undo.push_back(Edit {
                    id: field.id.clone(),
                    before: before.unwrap(),
                    after: field.control.value().unwrap(),
                });
                if self.notice.error {
                    self.notify("正在修改", false);
                }
                self.invalidate_task();
            }
            Change::Edit => return Ok(Signal::BeginEdit),
            Change::Invoked => {
                let id = field.id.clone();
                let result = (self.handler)(&id, &self.form.values());
                self.retry = None;
                match result {
                    Response::Message(text) => self.notify(text, false),
                    Response::Task { name, work } => {
                        let name = name.replace(char::is_control, " ");
                        self.serial = self.serial.checked_add(1).ok_or(Reject::Limit)?;
                        self.notify(format!("已开始 · {name}"), false);
                        self.job = Some(Job {
                            info: Progress {
                                ticket: self.serial,
                                name,
                                percent: 0,
                            },
                            work,
                            announced: 0,
                            source: id,
                        });
                    }
                }
            }
            _ => {}
        }
        Ok(Signal::None)
    }
    fn history(&mut self, forward: bool) -> Result<(), Reject> {
        let item = if forward {
            self.redo.last()
        } else {
            self.undo.back()
        };
        let Some(item) = item else {
            self.notify(
                if forward {
                    "没有可重做的修改"
                } else {
                    "没有可撤销的修改"
                },
                false,
            );
            return Ok(());
        };
        let value = if forward { &item.after } else { &item.before };
        self.form.send(Some(&item.id), Action::Set(value.clone()))?;
        self.errors.remove(&item.id);
        if forward {
            self.undo.push_back(self.redo.pop().unwrap());
            self.notify("已重做", false)
        } else {
            self.redo.push(self.undo.pop_back().unwrap());
            self.notify("已撤销", false)
        }
        self.invalidate_task();
        Ok(())
    }

    // Work always receives a value snapshot. A later edit, undo or redo
    // makes the result obsolete, but the source can be run with new values.
    fn invalidate_task(&mut self) {
        if let Some(job) = self.job.take() {
            self.retry = Some(job.source);
            self.notify("输入已变化，旧任务已取消，可按新内容重试", false);
        }
    }
    pub fn advance(&mut self, ticket: Ticket) -> Result<(), Reject> {
        let job = self
            .job
            .as_mut()
            .filter(|job| job.info.ticket == ticket)
            .ok_or(Reject::Stale)?;
        let update = (job.work)();
        if let Err(error) = self.report(ticket, update) {
            // A broken producer must not leave any of the hosts spinning.
            self.report(ticket, Update::Failed(error.message().into()))?;
        }
        Ok(())
    }
    /// Late updates are silently discarded, including after cancellation.
    pub fn report(&mut self, ticket: Ticket, update: Update) -> Result<(), Reject> {
        let job = self
            .job
            .as_mut()
            .filter(|j| j.info.ticket == ticket)
            .ok_or(Reject::Stale)?;
        match update {
            Update::Progress(value) => {
                if value < job.info.percent || value > 100 {
                    return Err(Reject::Limit);
                }
                job.info.percent = value;
                let bucket = value / 25;
                if bucket > job.announced {
                    job.announced = bucket;
                    self.notify(format!("进度 {value}%"), false);
                }
            }
            Update::Failed(text) => {
                self.retry = Some(job.source.clone());
                self.job = None;
                self.notify(text, true);
            }
            Update::Done(text) => {
                self.job = None;
                self.notify(text, false);
            }
        }
        Ok(())
    }
    fn open_choice(&mut self, id: &str) -> Result<(), Reject> {
        let field = self.form.get(id).ok_or(Reject::Missing)?;
        if field.disabled {
            return Err(Reject::Disabled);
        }
        if field.read_only {
            return Err(Reject::ReadOnly);
        }
        let Control::Choice { options, value } = &field.control else {
            return Err(Reject::Unsupported);
        };
        let entries = options
            .iter()
            .map(|o| {
                Entry::new(
                    &o.label,
                    if o.key == *value { "当前" } else { "" },
                    Intent::on(id, Action::Set(Value::Text(o.key.clone()))),
                )
            })
            .collect();
        let mut dialog = Dialog::new(DialogKind::Choose, &field.label, &field.help, entries);
        dialog.index = options.iter().position(|o| o.key == *value).unwrap_or(0);
        self.form.send(Some(id), Action::Focus)?;
        self.dialog = Some(dialog);
        Ok(())
    }
    fn open_palette(&mut self) {
        let mut items: Vec<_> = self
            .form
            .fields()
            .iter()
            .filter(|f| !f.disabled)
            .map(|f| {
                Entry::new(
                    &f.label,
                    format!("{} · {}", f.group, f.id),
                    Intent::on(&f.id, Action::Focus),
                )
            })
            .collect();
        items.extend([
            Entry::new("保存修改", "save", Intent::Save),
            Entry::new("放弃修改", "discard", Intent::Discard),
            Entry::new("撤销", "undo", Intent::Undo),
            Entry::new("重做", "redo", Intent::Redo),
            Entry::new("切换主题", self.theme().name, Intent::CycleTheme),
            Entry::new(
                "动态效果",
                if self.prefs.motion { "开" } else { "关" },
                Intent::Motion,
            ),
            Entry::new(
                "显示字符画",
                if self.prefs.art { "开" } else { "关" },
                Intent::Art,
            ),
            Entry::new("操作帮助", "help", Intent::Help),
        ]);
        if let Some(title) = self.panel_title() {
            items.push(Entry::new(title, "view", Intent::Panel));
        }
        if self.job.is_some() {
            items.push(Entry::new("取消任务", "cancel", Intent::CancelTask));
        }
        if self.retry.is_some() {
            items.push(Entry::new("重试任务", "retry", Intent::Retry));
        }
        self.dialog = Some(Dialog::new(
            DialogKind::Palette,
            "查找设置与命令",
            "",
            items,
        ));
    }
}
