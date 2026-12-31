//! Transactional form session shared by the keyboard, DOM, and transcript hosts.
use crate::{
    Action, Art, Change, Control, Dialog, DialogKind, Entry, Field, Form, Job, Preferences,
    Progress, Reject, Response, Snapshot, THEMES, Theme, Ticket, Update, Value, Values,
    dialog::Decision,
};
use serde::{Deserialize, Serialize};
#[cfg(feature = "components")]
mod navigation;
#[cfg(feature = "components")]
pub use navigation::Bookmark;
#[cfg(feature = "overlays")]
mod presentation;
mod tasks;
use std::collections::{BTreeMap, VecDeque};

/// A user request. Only these public intents can cross the browser boundary.
/// In particular a client cannot bypass a discard dialog with a "confirmed" flag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Intent {
    Field {
        id: Option<String>,
        action: Action,
    },
    Save,
    Discard,
    Quit,
    Back,
    Forward,
    #[cfg(feature = "components")]
    Navigate {
        page: String,
        replace: bool,
    },
    #[cfg(feature = "components")]
    Home,
    #[cfg(feature = "components")]
    Resume(Box<Bookmark>),
    Tasks,
    TaskHistory,
    InspectTask {
        ticket: Ticket,
    },
    Cancel {
        ticket: Ticket,
    },
    Help,
    Panel,
    Palette,
    Filter {
        query: String,
    },
    Pick {
        index: usize,
    },
    Select {
        id: String,
    },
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

type RenderPanel = Box<dyn Fn(&Form) -> Vec<crate::Paragraph>>;
struct Panel {
    title: String,
    render: RenderPanel,
    navigation: bool,
    draft: std::cell::OnceCell<Vec<crate::Paragraph>>,
}

/// All serialized properties are read-only observations. Recreate this view
/// after dispatch, never use it to write state back wholesale.
#[derive(Serialize)]
pub struct Screen<'a> {
    pub id: &'a str,
    pub brand: &'a str,
    pub title: &'a str,
    pub page: &'a str,
    pub can_back: bool,
    pub can_forward: bool,
    pub page_depth: usize,
    pub subtitle: &'a str,
    pub panel_title: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<&'a crate::Layout>,
    pub page_layout: crate::layout::PageLayout,
    pub style: crate::Style,
    pub hierarchy: crate::Hierarchy,
    pub form: Snapshot<'a>,
    pub dirty: bool,
    pub modified: Vec<&'a str>,
    pub errors: &'a Errors,
    pub notice: &'a Notice,
    pub dialog: Option<&'a Dialog>,
    pub task: Option<&'a Progress>,
    pub queued: usize,
    pub can_manage_tasks: bool,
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

/// Commands with permanent space above the page. Other commands remain
/// accessible from the palette, even with a touch-only keyboard.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Toolbar {
    /// Show as many commands as fit.
    #[default]
    Full,
    /// Keep Commands, Save, optional Preview and terminal Quit.
    Compact,
    /// Do not reserve a command bar. Does not remove keyboard shortcuts.
    Hidden,
}

/// Presentation is independent of the navigation stack. Hiding a band
/// does not revoke commands or remove notices from the accessibility model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Chrome {
    pub header: bool,
    pub metadata: bool,
    pub toolbar: Toolbar,
    pub status: bool,
    /// Keep errors visible even with the ordinary status line hidden.
    pub errors: bool,
    pub hints: bool,
    pub back: bool,
    pub task_bar: bool,
}
impl Default for Chrome {
    fn default() -> Self {
        Self {
            header: true,
            metadata: true,
            toolbar: Toolbar::Full,
            status: true,
            errors: true,
            hints: true,
            back: true,
            task_bar: true,
        }
    }
}
impl Chrome {
    pub const fn minimal() -> Self {
        Self {
            header: true,
            metadata: false,
            toolbar: Toolbar::Hidden,
            status: false,
            errors: true,
            hints: false,
            back: true,
            task_bar: true,
        }
    }
    /// Supply your own visible navigation, validation and task controls.
    pub const fn bare() -> Self {
        Self {
            header: false,
            back: false,
            errors: false,
            task_bar: false,
            ..Self::minimal()
        }
    }
}

/// Opaque identity of a live draft. Unlike the application ID and revision,
/// this cannot collide with a different session or a reloaded document.
/// Host adapters keep a clone while holding edits or pointer gestures.
#[derive(Clone, Debug)]
pub struct SessionToken(std::sync::Arc<()>);

impl SessionToken {
    fn new() -> Self {
        Self(std::sync::Arc::new(()))
    }
}
impl PartialEq for SessionToken {
    fn eq(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for SessionToken {}

enum CommandHandler {
    Stored(crate::job::Handler),
    WithForm(crate::job::FormHandler),
}

pub struct Session {
    #[cfg(feature = "motion")]
    pub(crate) entrance_ms: u32,
    #[cfg(feature = "motion")]
    pub(crate) transitions: Option<(crate::grid::Transitions, SessionToken)>,
    #[cfg(feature = "overlays")]
    pub(crate) overlay_style: Option<crate::OverlayStyle>,
    #[cfg(feature = "overlays")]
    pub(crate) toast: Option<(crate::Toast, Notice)>,
    chrome: Chrome,
    spatial_navigation: bool,
    view_identity: SessionToken,
    #[cfg(feature = "components")]
    pub(crate) navigation: navigation::Navigation,
    pub(crate) hierarchy: crate::Hierarchy,
    identity: SessionToken,
    #[cfg(feature = "components")]
    pub(crate) components: crate::component::Registry,
    id: String,
    brand: String,
    title: String,
    subtitle: String,
    panel: Option<Panel>,
    form: Form,
    pub(crate) layout: Option<crate::Layout>,
    pub(crate) page_layout: crate::layout::PageLayout,
    pub(crate) adapt: Option<crate::layout::Adapt>,
    style: crate::Style,
    cues: Option<crate::Cues>,
    field_cues: std::collections::BTreeMap<String, crate::Cues>,
    pointer: [crate::Tone; 2],
    validator: Validator,
    handler: CommandHandler,
    prefs: Preferences,
    themes: &'static [Theme],
    pub(crate) art: Art,
    pub(crate) art_extent: (usize, usize),
    defaults: Vec<Option<Value>>,
    baseline: Document,
    errors: Errors,
    undo: VecDeque<Edit>,
    redo: Vec<Edit>,
    dialog: Option<Dialog>,
    exit_warning: Option<String>,
    job: Option<Job>,
    queue: VecDeque<Job>,
    records: VecDeque<crate::TaskRecord>,
    task_limit: usize,
    record_limit: usize,
    retry: Option<String>,
    serial: Ticket,
    notice: Notice,
    pub(crate) task_notice: bool,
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
        let defaults = form
            .fields()
            .iter()
            .map(|field| field.control.value())
            .collect();
        let prefs = Preferences::default();
        let baseline = Document {
            schema: 1,
            application: id.into(),
            fields: form.values(),
            preferences: prefs.clone(),
        };
        Ok(Self {
            identity: SessionToken(std::sync::Arc::new(())),
            #[cfg(feature = "overlays")]
            overlay_style: None,
            #[cfg(feature = "motion")]
            transitions: None,
            #[cfg(feature = "motion")]
            entrance_ms: 0,
            #[cfg(feature = "overlays")]
            toast: None,
            #[cfg(feature = "components")]
            components: Default::default(),
            id: id.into(),
            chrome: Chrome::default(),
            spatial_navigation: false,
            view_identity: SessionToken::new(),
            #[cfg(feature = "components")]
            navigation: navigation::Navigation::default(),
            hierarchy: crate::Hierarchy::default(),
            brand: "CellWeft".into(),
            title: title.into(),
            subtitle: String::new(),
            panel: None,
            form,
            layout: None,
            page_layout: crate::layout::PageLayout::default(),
            adapt: None,
            style: crate::Style::default(),
            cues: None,
            field_cues: Default::default(),
            pointer: [crate::Tone::Accent, crate::Tone::Warning],
            validator: Box::new(|_| Errors::new()),
            handler: CommandHandler::Stored(Box::new(|id, _| {
                Response::Message(format!("已执行 {id}"))
            })),
            prefs,
            themes: THEMES,
            art: Art { frames: &[] },
            art_extent: (0, 0),
            defaults,
            baseline,
            errors: Errors::new(),
            undo: VecDeque::new(),
            redo: Vec::new(),
            dialog: None,
            exit_warning: None,
            job: None,
            queue: VecDeque::new(),
            records: VecDeque::new(),
            task_limit: 8,
            record_limit: 8,
            retry: None,
            serial: 0,
            task_notice: false,
            notice: Notice {
                serial: 0,
                error: false,
                text: "就绪".into(),
            },
            revision: 0,
        })
    }
    pub fn style(mut self, style: crate::Style) -> Self {
        self.style = style.normalized();
        self.layout_changed();
        self
    }
    /// Set global command density independently of field styling and focus.
    pub fn toolbar(mut self, toolbar: Toolbar) -> Self {
        self.chrome.toolbar = toolbar;
        self.layout_changed();
        self
    }
    /// Move between fields using their on-screen positions. Tab, Shift+Tab
    /// and linear readers retain the form's logical order. No layout-specific
    /// key bindings are needed when a row wraps into several rows.
    pub fn spatial_navigation(mut self) -> Self {
        self.spatial_navigation = true;
        self.layout_changed();
        self
    }
    pub fn uses_spatial_navigation(&self) -> bool {
        self.spatial_navigation
    }
    /// Override the default action, input, option and progress markers.
    /// When omitted, an ASCII track in the resolved style selects ASCII cues.
    pub fn cues(mut self, cues: crate::Cues) -> Self {
        self.cues = Some(cues.normalized());
        self.layout_changed();
        self
    }
    /// A complete override for one built-in field or bound component.
    pub fn field_cues(mut self, id: impl Into<String>, cues: crate::Cues) -> Self {
        self.field_cues.insert(id.into(), cues.normalized());
        self.layout_changed();
        self
    }
    pub(crate) fn resolved_cues(&self, symbols: crate::Symbols) -> crate::Cues {
        self.cues.unwrap_or_else(|| crate::Cues::automatic(symbols))
    }
    pub(crate) fn cues_for(&self, id: &str, default: crate::Cues) -> crate::Cues {
        self.field_cues.get(id).copied().unwrap_or(default)
    }
    /// Transient host feedback never mutates the document or adds an
    /// animation timer. Hover and press also differ in shape.
    pub fn pointer_feedback(mut self, hover: crate::Tone, pressed: crate::Tone) -> Self {
        self.pointer = [hover, pressed];
        self.layout_changed();
        self
    }
    pub fn feedback_colors(&self) -> [u32; 2] {
        self.pointer.map(|tone| tone.color(*self.theme()))
    }
    pub fn control_cues(&self, metrics: crate::grid::Metrics) -> crate::Cues {
        self.resolved_cues(self.resolve(metrics).style.symbols)
    }
    pub(crate) fn layout_changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
    pub fn appearance(&self) -> &crate::Style {
        &self.style
    }
    /// Short application name shared by all graphical headers. This is
    /// independent of the stable application id used for local storage.
    pub fn brand(mut self, brand: impl Into<String>) -> Self {
        let brand = brand.into().replace(char::is_control, " ");
        if !brand.trim().is_empty() {
            self.brand = brand.trim().to_owned();
            self.layout_changed();
        }
        self
    }

    pub fn brand_name(&self) -> &str {
        &self.brand
    }
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = subtitle.into().replace(char::is_control, " ");
        self.layout_changed();
        self
    }
    /// Register a read-only text panel. The callback runs on demand on a
    /// snapshot of the current draft. It must be fast and side-effect free.
    pub fn panel(self, title: &str, render: impl Fn(&Values) -> String + 'static) -> Self {
        self.rich_panel(title, move |v| [crate::layout::paragraph(render(v))])
    }
    /// Use the same paragraphs for the live workspace pane, the expanded
    /// dialog and the linear reader. The callback receives the current draft.
    pub fn rich_panel<I: IntoIterator<Item = crate::Paragraph>>(
        self,
        title: &str,
        render: impl Fn(&Values) -> I + 'static,
    ) -> Self {
        self.attach_panel(title, false, move |form| render(&form.values()))
    }
    /// Like [Self::rich_panel], with read access to transient fields such as
    /// the search query. Keep the callback pure. Use [Self::refresh_view] if
    /// external data changes independently of the form.
    pub fn form_panel<I: IntoIterator<Item = crate::Paragraph>>(
        self,
        title: &str,
        render: impl Fn(&Form) -> I + 'static,
    ) -> Self {
        self.attach_panel(title, true, render)
    }
    fn attach_panel<I: IntoIterator<Item = crate::Paragraph>>(
        mut self,
        title: &str,
        navigation: bool,
        render: impl Fn(&Form) -> I + 'static,
    ) -> Self {
        let title = title.replace(char::is_control, " ");
        self.panel = Some(Panel {
            title: if title.trim().is_empty() {
                "预览".into()
            } else {
                title
            },
            render: Box::new(move |v| render(v).into_iter().collect()),
            navigation,
            draft: std::cell::OnceCell::new(),
        });
        self.layout_changed();
        self
    }
    pub fn panel_title(&self) -> Option<&str> {
        self.panel.as_ref().map(|p| p.title.as_str())
    }
    pub(crate) fn panel_body(&self) -> Option<&[crate::Paragraph]> {
        let panel = self.panel.as_ref()?;
        Some(panel.draft.get_or_init(|| (panel.render)(&self.form)))
    }
    fn invalidate_panel(&mut self) {
        if let Some(panel) = &mut self.panel {
            panel.draft.take();
        }
    }
    fn navigation_changed(&mut self) {
        if self.panel.as_ref().is_some_and(|panel| panel.navigation) {
            self.invalidate_panel();
        }
    }
    fn panel_dialog(&self) -> Option<Dialog> {
        let panel = self.panel.as_ref()?;
        let paragraphs = self.panel_body()?.to_vec();
        let body = paragraphs
            .iter()
            .map(crate::Paragraph::text)
            .collect::<Vec<_>>()
            .join("\n");
        let mut dialog = Dialog::new(
            DialogKind::Panel,
            &panel.title,
            body,
            vec![Entry::new("返回", "Esc", Intent::Back)],
        );
        dialog.paragraphs = paragraphs;
        Some(dialog)
    }
    /// Refresh projections of external data, including an expanded preview.
    /// Does not edit fields, change focus, clear history or cancel work.
    /// Buttons and completed tasks already do this. Call after updating a
    /// local cache from a subscription, then render the next frame.
    pub fn refresh_view(&mut self) {
        #[cfg(feature = "components")]
        self.refresh_visibility();
        self.invalidate_panel();
        match self.dialog.as_ref().map(|d| d.kind) {
            Some(DialogKind::Panel) => self.dialog = self.panel_dialog(),
            Some(DialogKind::Tasks) => self.open_tasks(),
            Some(DialogKind::Task) => self.refresh_task_detail(),
            Some(DialogKind::Records) => self.open_records(),
            Some(kind @ (DialogKind::Quit | DialogKind::Discard)) => {
                let next = self.exit_confirmation(kind == DialogKind::Quit);
                if self
                    .dialog
                    .as_ref()
                    .is_some_and(|old| old.body != next.body || old.title != next.title)
                {
                    // The consequences changed. Return to the safe choice.
                    self.dialog = Some(next);
                }
            }
            _ => {}
        }
        self.layout_changed();
    }
    pub fn validate_with(mut self, f: impl Fn(&Values) -> Errors + 'static) -> Self {
        self.validator = Box::new(f);
        self
    }
    pub fn on_button(mut self, f: impl Fn(&str, &Values) -> Response + 'static) -> Self {
        self.handler = CommandHandler::Stored(Box::new(f));
        self
    }
    /// Borrow the current form, including transient search and selection
    /// fields. Copy only what the operation needs. The regular `on_button`
    /// callback and saved document still contain persistent fields only.
    /// Changing a transient field leaves work running but removes its retry
    /// action. Starting again with a different selection must be explicit.
    pub fn on_form_button(self, f: impl Fn(&str, &Form) -> Response + 'static) -> Self {
        self.try_on_form_button(move |id, form| Ok(f(id, form)))
    }
    /// Validate a command before starting work. An error becomes a spoken
    /// error notice, without creating a task, retry or save request.
    /// The same retry rules as [Self::on_form_button] apply.
    pub fn try_on_form_button(
        mut self,
        f: impl Fn(&str, &Form) -> Result<Response, String> + 'static,
    ) -> Self {
        self.handler = CommandHandler::WithForm(Box::new(f));
        self
    }
    pub fn artwork(mut self, art: Art) -> Self {
        // A motion-only tick must never move a hit target. Compute the union
        // once so the cost of each paint is independent of the frame count.
        use unicode_width::UnicodeWidthStr;
        self.art_extent = art.frames.iter().fold((0, 0), |(w, h), frame| {
            let width = frame.lines().map(UnicodeWidthStr::width).max().unwrap_or(0);
            (w.max(width), h.max(frame.lines().count()))
        });
        self.art = art;
        self.layout_changed();
        self
    }
    pub fn themes(mut self, themes: &'static [Theme]) -> Self {
        if !themes.is_empty() {
            self.themes = themes;
            self.prefs.theme = 0;
            self.baseline.preferences.theme = 0;
            self.layout_changed();
        }
        self
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn chrome(mut self, chrome: Chrome) -> Self {
        self.chrome = chrome;
        self.layout_changed();
        self
    }
    pub fn current_chrome(&self) -> Chrome {
        #[cfg(feature = "components")]
        if let Some(value) = self.navigation.active().and_then(|p| p.chrome) {
            return value;
        }
        self.chrome
    }
    pub fn current_placement(&self) -> crate::PageLayout {
        #[cfg(feature = "components")]
        if let Some(value) = self.page_placement() {
            return value;
        }
        self.page_layout
    }
    pub fn page_id(&self) -> &str {
        #[cfg(feature = "components")]
        if let Some(page) = self.navigation.active() {
            return &page.id;
        }
        self.id()
    }
    /// Number of parent pages, excluding editors, disclosures and dialogs.
    pub fn page_depth(&self) -> usize {
        #[cfg(feature = "components")]
        {
            self.path().count().saturating_sub(1)
        }
        #[cfg(not(feature = "components"))]
        {
            0
        }
    }
    pub fn can_go_forward(&self) -> bool {
        #[cfg(feature = "components")]
        {
            self.dialog.is_none() && !self.navigation.forward.is_empty()
        }
        #[cfg(not(feature = "components"))]
        {
            false
        }
    }
    pub fn can_go_back(&self) -> bool {
        self.dialog.is_some() || self.page_has_back()
    }
    pub(crate) fn page_has_back(&self) -> bool {
        #[cfg(feature = "components")]
        {
            self.path().nth(1).is_some() || self.disclosure_parent().is_some()
        }
        #[cfg(not(feature = "components"))]
        {
            false
        }
    }
    pub fn title(&self) -> &str {
        #[cfg(feature = "components")]
        if let Some(page) = self.navigation.active() {
            return &page.title;
        }
        &self.title
    }
    pub fn form(&self) -> &Form {
        &self.form
    }
    pub fn notice(&self) -> &Notice {
        #[cfg(feature = "overlays")]
        if let Some((_, notice)) = &self.toast {
            return notice;
        }
        &self.notice
    }
    /// The persistent status underneath a transient announcement.
    pub fn status(&self) -> &Notice {
        &self.notice
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
    pub fn can_retry(&self) -> bool {
        self.retry.is_some()
    }
    pub fn dialog(&self) -> Option<&Dialog> {
        self.dialog.as_ref()
    }
    /// Stable during edits, resizes and animation. Successful loads and
    /// confirmed discards invalidate all outstanding editor buffers.
    /// A page switch also invalidates any old editor or pending gesture.
    pub fn view_token(&self) -> &SessionToken {
        &self.view_identity
    }
    /// Stable across page switches. Used only for tasks and draft ownership.
    pub fn token(&self) -> &SessionToken {
        &self.identity
    }
    /// Revision for queued input. Progress-only ticks leave it unchanged,
    /// even when they also announce a milestone. Compare [Self::progress]
    /// and the notice serial separately when caching a rendered view.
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
    /// Prefer this over a bare numeric ticket for a shared worker inbox.
    pub fn task_token(&self) -> Option<crate::TaskToken> {
        Some(crate::TaskToken {
            owner: self.identity.clone(),
            ticket: self.progress()?.ticket,
        })
    }
    pub fn modified(&self, id: &str) -> bool {
        self.form.get(id).is_some_and(|f| {
            !f.is_transient() && f.control.value().as_ref() != self.baseline.fields.get(id)
        })
    }
    pub fn dirty(&self) -> bool {
        self.prefs != self.baseline.preferences
            || self.form.fields().iter().any(|f| self.modified(&f.id))
    }
    pub fn screen(&self, frame: usize) -> Screen<'_> {
        Screen {
            id: &self.id,
            brand: &self.brand,
            title: self.title(),
            page: self.page_id(),
            can_back: self.can_go_back(),
            can_forward: self.can_go_forward(),
            page_depth: self.page_depth(),
            subtitle: &self.subtitle,
            panel_title: self.panel_title(),
            layout: self.layout(),
            page_layout: self.current_placement(),
            style: self.style,
            hierarchy: self.hierarchy,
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
            notice: self.notice(),
            dialog: self.dialog(),
            task: self.progress(),
            queued: self.queued(),
            can_manage_tasks: self.has_task_center(),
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

    /// Initial storage restore for a host that constructs a fresh session first.
    /// Keep only an explicitly installed opening screen and its bound job.
    /// A later explicit `load` still invalidates all transient work.
    pub fn load_initial(&mut self, doc: Document) -> Result<(), Reject> {
        #[cfg(feature = "overlays")]
        if self.splash_visible() {
            let dialog = self.dialog.take();
            let owner = self.identity.clone();
            let job = self.job.take();
            let result = self.load(doc);
            if result.is_err()
                || job
                    .as_ref()
                    .is_some_and(|j| Some(j.info.ticket) == dialog.as_ref().and_then(|d| d.ticket))
            {
                self.identity = owner;
                self.job = job;
            }
            self.dialog = dialog;
            return result;
        }
        self.load(doc)
    }

    /// Import into a clone first, so a corrupt or incompatible document cannot
    /// partially update an existing draft. Transient selections and fields
    /// added later start at their original defaults on every successful load.
    pub fn load(&mut self, doc: Document) -> Result<(), Reject> {
        if doc.schema != 1
            || doc.application != self.id
            || doc.preferences.theme >= self.themes.len()
        {
            return Err(Reject::InvalidField);
        }
        let mut next = self.form.clone();
        next.restore_defaults(&self.defaults)?;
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
        self.identity = SessionToken::new();
        #[cfg(feature = "motion")]
        if let Some((_, group)) = &mut self.transitions {
            *group = self.identity.clone();
        }
        self.view_identity = SessionToken::new();
        self.job = None;
        self.queue.clear();
        self.records.clear();
        #[cfg(feature = "components")]
        self.components.reset();
        self.invalidate_panel();
        self.errors.clear();
        self.undo.clear();
        self.redo.clear();
        self.dialog = None;
        self.retry = None;
        #[cfg(feature = "components")]
        self.reset_navigation();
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
        self.set_notice(text, error);
        self.layout_changed();
    }
    fn set_notice(&mut self, text: impl Into<String>, error: bool) {
        let serial = self.notice().serial.wrapping_add(1);
        #[cfg(feature = "overlays")]
        {
            self.toast = None;
        }
        self.task_notice = false;
        self.notice = Notice {
            serial,
            error,
            text: text.into().replace(char::is_control, " "),
        };
    }

    /// Confirm a typed value. Explicit submission may invoke the page's
    /// submit button. Ordinary focus changes use Action::Set instead.
    pub fn submit(&mut self, id: &str, value: Value) -> Result<Signal, Reject> {
        let result = self.send(Intent::on(id, Action::Set(value)))?;
        #[cfg(feature = "components")]
        if let Some(button) = self.submit_target(id) {
            return self.send(Intent::on(button, Action::Activate));
        }
        Ok(result)
    }
    pub fn send(&mut self, intent: impl Into<Intent>) -> Result<Signal, Reject> {
        let focus = self.form.focus_index();
        let result = self.route(intent.into());
        if self.form.focus_index() != focus {
            self.navigation_changed();
        }
        if let Err(error) = result {
            self.notify(error.message(), true)
        }
        self.revision = self.revision.wrapping_add(1);
        result
    }

    fn route(&mut self, intent: Intent) -> Result<Signal, Reject> {
        use Intent::*;
        if let Some(dialog) = self.dialog.as_mut() {
            let from_tasks = dialog.from_tasks;
            let kind = dialog.kind;
            let chosen = match intent {
                Back => {
                    if from_tasks && self.job.is_some() {
                        self.open_tasks()
                    } else {
                        self.dialog = None;
                    }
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
            if matches!(next, Decision::Send(Back)) {
                if from_tasks && self.job.is_some() {
                    self.open_tasks()
                } else {
                    self.dialog = None;
                }
                return Ok(Signal::None);
            }
            self.dialog = None;
            return match next {
                #[cfg(feature = "overlays")]
                Decision::Command(name) => self.invoke(name, false),
                Decision::Send(TaskHistory) if kind == DialogKind::Tasks => {
                    self.open_records();
                    if let Some(panel) = self.dialog.as_mut() {
                        panel.from_tasks = true;
                    }
                    Ok(Signal::None)
                }
                Decision::Send(InspectTask { ticket }) if kind == DialogKind::Tasks => {
                    self.open_task(ticket, true)?;
                    Ok(Signal::None)
                }
                Decision::Send(Cancel { ticket }) if kind == DialogKind::Task => {
                    self.cancel_task(ticket)?;
                    if from_tasks {
                        self.open_tasks();
                    }
                    Ok(Signal::None)
                }
                Decision::Send(intent) => self.route(intent),
                Decision::Quit => {
                    self.job = None;
                    self.queue.clear();
                    Ok(Signal::Exit)
                }
                Decision::Discard => {
                    let mut restored = self.form.clone();
                    restored.restore_defaults(&self.defaults)?;
                    restored.merge(&self.baseline.fields)?;
                    self.form = restored;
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
                self.dialog = Some(self.panel_dialog().ok_or(Reject::Unsupported)?);
            }
            Select { id } => self.open_choice(&id)?,
            Help => {
                self.dialog = Some(Dialog::new(
                    DialogKind::Help,
                    "操作帮助",
                    "按 / 查找字段或命令。方向键移动和调整，空格切换，回车编辑或确认，Esc 返回。\nCtrl+S 保存，Ctrl+Z 撤销，Ctrl+Y 重做。编辑时 Ctrl+A 全选，Shift 加方向键选择文字。\nF2 切换主题。按 ] 前进，j 打开任务与记录，x 取消运行中的任务。支持重试时可在命令面板中重试。",
                    vec![Entry::new("返回", "Esc", Back)],
                ))
            }
            Forward => {
                #[cfg(feature = "components")]
                self.go_forward();
            }
            Back => {
                #[cfg(feature = "components")]
                self.go_back()?;
            }
            #[cfg(feature = "components")]
            Navigate { page, replace } => self.navigate(&page, replace)?,
            #[cfg(feature = "components")]
            Home => self.go_home()?,
            #[cfg(feature = "components")]
            Resume(bookmark) => self.restore_bookmark(&bookmark)?,
            Discard | Quit => {
                let quit = matches!(intent, Quit);
                if !self.dirty() && self.job.is_none() && !(quit && self.exit_warning.is_some()) {
                    if quit {
                        return Ok(Signal::Exit);
                    }
                    self.notify("没有未保存的修改", false);
                } else {
                    self.dialog = Some(self.exit_confirmation(quit));
                }
            }
            Save => {
                #[cfg(feature = "components")]
                self.clear_action_error();
                let doc = self.document();
                self.errors = (self.validator)(&doc.fields);
                for value in self.errors.values_mut() {
                    *value = value.replace(char::is_control, " ");
                }
                if self.errors.is_empty() {
                    return Ok(Signal::Store(doc));
                }
                #[cfg(feature = "components")]
                if !self.form.fields().iter().any(|f| {
                    self.errors.contains_key(&f.id) && !f.disabled && self.form.visible(&f.id)
                }) {
                    for id in self.errors.keys().cloned().collect::<Vec<_>>() {
                        if self.form.get(&id).is_some_and(|f| !f.disabled) && self.reveal(&id) {
                            self.navigation_changed();
                            break;
                        }
                    }
                }
                if let Some(f) = self.form.fields().iter().find(|f| {
                    self.errors.contains_key(&f.id) && !f.disabled && self.form.visible(&f.id)
                }) {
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
                let ticket = self.progress().ok_or(Reject::Missing)?.ticket;
                self.cancel_task(ticket)?;
            }
            Cancel { ticket } => self.cancel_task(ticket)?,
            Tasks => self.open_tasks(),
            InspectTask { ticket } => self.open_task(ticket, false)?,
            TaskHistory => self.open_records(),
            Pick { .. } | Filter { .. } => return Err(Reject::Stale),
        }
        Ok(Signal::None)
    }
    fn field(&mut self, id: Option<&str>, action: Action) -> Result<Signal, Reject> {
        if let Some(id) = id
            && self.form.get(id).is_some()
            && !self.form.visible(id)
        {
            return Err(Reject::Blocked);
        }
        #[cfg(feature = "components")]
        if !matches!(
            action,
            Action::Next | Action::Previous | Action::Focus | Action::Set(_)
        ) && let Some(target) = id.or(self.form.focus_id())
            && let Some((index, mut local)) = self.components.binding(target, &self.form)
        {
            let field = self.form.get(target).ok_or(Reject::Missing)?;
            if field.disabled {
                return Err(Reject::Disabled);
            }
            if field.read_only {
                return Err(Reject::ReadOnly);
            }
            let mapped = self.components.items[index]
                .widget
                .input(&self.form, field, action, &mut local)?;
            let result = self.field_action(id, mapped)?;
            self.components.items[index].state = local;
            return Ok(result);
        }
        self.field_action(id, action)
    }
    fn field_action(&mut self, id: Option<&str>, action: Action) -> Result<Signal, Reject> {
        let target = id.or(self.form.focus_id()).ok_or(Reject::NoFocus)?;
        let Some(f) = self.form.get(target) else {
            return Err(Reject::Missing);
        };
        if matches!(f.control, Control::Choice { .. }) && action == Action::Activate {
            let id = f.id.clone();
            self.open_choice(&id)?;
            return Ok(Signal::None);
        }
        if matches!(f.control, Control::Button)
            && action == Action::Activate
            && self.button_blocked(&f.id)
        {
            return Err(Reject::Busy);
        }
        let before = f.control.value();
        let change = self.form.send(id, action)?;
        let field = self.form.current().ok_or(Reject::NoFocus)?;
        match change {
            #[cfg(feature = "components")]
            Change::Changed if field.is_transient() => {
                if field.expanded().is_none() {
                    self.clear_action_error();
                    self.navigation.forward.clear();
                }
                // The form callback may have used this selection. Invalidate
                // retries both before and after failure, never the active job.
                if matches!(self.handler, CommandHandler::WithForm(_)) {
                    self.retry = None;
                    if let Some(job) = &mut self.job {
                        job.retry_source = None;
                    }
                }
                self.refresh_visibility();
                self.navigation_changed();
                if self.notice.error {
                    self.notify("正在修改", false);
                }
            }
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
                self.draft_changed();
            }
            Change::Edit => return Ok(Signal::BeginEdit),
            Change::Invoked => {
                let id = field.id.clone();
                #[cfg(feature = "components")]
                if let Some(command) = self.components.commands.get(&id).cloned() {
                    return self.route(command);
                }
                return self.invoke(id, true);
            }
            _ => {}
        }
        Ok(Signal::None)
    }
    fn invoke(&mut self, id: String, retryable: bool) -> Result<Signal, Reject> {
        #[cfg(feature = "components")]
        self.clear_action_error();
        let result = match &self.handler {
            CommandHandler::Stored(f) => Ok(f(&id, &self.form.values())),
            CommandHandler::WithForm(f) => f(&id, &self.form),
        };
        self.refresh_view();
        self.retry = None;
        match result {
            #[cfg(feature = "overlays")]
            Ok(Response::Popup(popup)) => self.open_popup(popup)?,
            #[cfg(feature = "overlays")]
            Ok(Response::Toast(toast)) => self.toast(toast),
            Err(text) => self.notify(text, true),
            Ok(Response::Message(text)) => self.notify(text, false),
            #[cfg(feature = "components")]
            Ok(Response::Invalid { id, message }) => self.invalid_action(id, message)?,
            #[cfg(feature = "components")]
            Ok(Response::Navigate { page, replace }) => self.navigate(&page, replace)?,
            Ok(Response::Background(task)) => {
                self.enqueue(task)?;
            }
            Ok(Response::Task { name, work }) => {
                if self.job.is_some() {
                    return Err(Reject::Busy);
                }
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
                    retry_source: retryable.then_some(id),
                    background: false,
                    cancel: None,
                    key: None,
                });
            }
        }
        Ok(Signal::None)
    }
    fn history(&mut self, forward: bool) -> Result<(), Reject> {
        let item = if forward {
            self.redo.last()
        } else {
            self.undo.back()
        };
        let Some(item) = item.cloned() else {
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
        #[cfg(feature = "components")]
        self.reveal(&item.id);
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
        self.draft_changed();
        Ok(())
    }

    // Only draft-bound work becomes obsolete on an edit, undo or redo.
    // Independent plans keep the values captured on submission.
    fn draft_changed(&mut self) {
        #[cfg(feature = "components")]
        {
            self.clear_action_error();
            self.navigation.forward.clear();
        }
        #[cfg(feature = "components")]
        self.refresh_visibility();
        self.invalidate_panel();
        if self.job.as_ref().is_some_and(|j| !j.background)
            && let Some(job) = self.job.take()
        {
            self.retry = job.retry_source.clone();
            let text = if self.retry.is_some() {
                "输入已变化，旧任务已取消，可按新内容重试"
            } else {
                "输入已变化，旧任务已取消"
            };
            self.notify(text, false);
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
                    // A timer must not dismiss a field error, or mask a
                    // failure just as the next waiting plan starts.
                    if !job.background || !self.notice.error {
                        self.set_notice(format!("进度 {value}%"), false);
                    }
                }
                self.update_task_summary();
            }
            Update::Failed(text) => {
                self.retry = job.retry_source.take();
                self.finish_task(crate::Outcome::Failed, text);
            }
            Update::Done(text) => self.finish_task(crate::Outcome::Completed, text),
        }
        Ok(())
    }
    fn open_choice(&mut self, id: &str) -> Result<(), Reject> {
        let field = self.form.get(id).ok_or(Reject::Missing)?;
        if !self.form.visible(id) {
            return Err(Reject::Blocked);
        }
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
                let mut item = Entry::new(
                    &o.label,
                    if o.key == *value { "当前" } else { "" },
                    Intent::on(id, Action::Set(Value::Text(o.key.clone()))),
                );
                item.checked = Some(o.key == *value);
                item
            })
            .collect();
        let kind = if field.presentation == Some(crate::Presentation::Search) {
            DialogKind::Palette
        } else {
            DialogKind::Choose
        };
        let mut dialog = Dialog::new(kind, &field.label, &field.help, entries);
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
            .filter(|f| !f.disabled && self.form.visible(&f.id))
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
        if let Some(job) = self.progress() {
            items.push(Entry::new(
                "取消任务",
                "cancel",
                Intent::Cancel { ticket: job.ticket },
            ));
        }
        if self.has_task_center() {
            items.push(Entry::new("任务与记录", "tasks", Intent::Tasks));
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
