use super::*;
use crate::{OverlayStyle, Popup, Splash, Toast};

fn title(value: &str) -> Result<(), Reject> {
    if value.trim().is_empty() || value.contains(char::is_control) {
        return Err(Reject::InvalidField);
    }
    Ok(())
}

impl Session {
    /// Opt existing choices, short editors and dialogs into adaptive overlays.
    pub fn overlays(mut self, style: OverlayStyle) -> Self {
        self.overlay_style = Some(style);
        self
    }

    /// The focus, draft, undo log and page history remain owned by the page.
    /// A second modal cannot replace a decision that is still pending.
    pub fn open_popup(&mut self, mut popup: Popup) -> Result<(), Reject> {
        if self.dialog.is_some() {
            return Err(Reject::Blocked);
        }
        title(&popup.title)?;
        if popup.body.contains(|c: char| c.is_control() && c != '\n') {
            return Err(Reject::InvalidField);
        }
        if popup.items.is_empty() {
            popup = popup.action("确定", Intent::Back);
        }
        if popup.selected >= popup.items.len() {
            return Err(Reject::NoFocus);
        }
        for item in &popup.items {
            title(&item.label)?;
            if item.hint.contains(char::is_control) {
                return Err(Reject::InvalidField);
            }
            if let Decision::Command(id) = &item.decision {
                title(id)?;
            }
        }
        let mut dialog = Dialog::new(DialogKind::Popup, popup.title, popup.body, popup.items);
        dialog.index = popup.selected;
        dialog.overlay = Some(popup.style.or(self.overlay_style).unwrap_or_default());
        self.dialog = Some(dialog);
        self.layout_changed();
        Ok(())
    }

    /// Display an application-controlled opening screen until ready or skipped.
    /// Calling this again updates its content without stacking another view.
    pub fn show_splash(&mut self, mut splash: Splash) -> Result<(), Reject> {
        if self.dialog.is_some() && !self.splash_visible() {
            return Err(Reject::Blocked);
        }
        title(&splash.title)?;
        title(&splash.enter)?;
        splash.status = splash.status.replace(char::is_control, " ");
        let mut dialog = Dialog::new(
            DialogKind::Splash,
            &splash.title,
            &splash.status,
            vec![Entry::new(&splash.enter, "Esc", Intent::Back)],
        );
        dialog.ticket = self.dialog.as_ref().and_then(|d| d.ticket);
        dialog.splash = Some(splash);
        self.dialog = Some(dialog);
        self.layout_changed();
        Ok(())
    }

    /// Bind the opening screen to a cooperative non-blocking startup job.
    /// All hosts already wake for jobs. Skipping leaves the job running.
    pub fn startup(
        &mut self,
        splash: Splash,
        work: crate::Background,
    ) -> Result<crate::TaskToken, Reject> {
        if self.job.is_some() || self.dialog.is_some() {
            return Err(Reject::Busy);
        }
        self.show_splash(splash)?;
        match self.enqueue(work) {
            Ok(token) => {
                if let Some(d) = &mut self.dialog {
                    d.ticket = Some(token.ticket());
                }
                Ok(token)
            }
            Err(e) => {
                self.finish_splash();
                Err(e)
            }
        }
    }
    pub fn splash_visible(&self) -> bool {
        self.dialog
            .as_ref()
            .is_some_and(|d| d.kind == DialogKind::Splash)
    }
    /// A late completion must never dismiss an unrelated active modal.
    pub fn finish_splash(&mut self) {
        if self.splash_visible() {
            self.dialog = None;
            self.layout_changed();
        }
    }
    /// Publish through the normal accessible notice channel. Keep field
    /// validation errors and details that require action on the page.
    pub fn toast(&mut self, mut toast: Toast) {
        let text = std::mem::take(&mut toast.text).replace(char::is_control, " ");
        if text.trim().is_empty() {
            self.clear_toast();
            return;
        }
        let announcement = Notice {
            serial: self.notice().serial.wrapping_add(1),
            text,
            error: toast.tone == crate::Tone::Error,
        };
        self.toast = Some((toast, announcement));
    }
    pub fn clear_toast(&mut self) {
        if let Some((_, last)) = self.toast.take() {
            self.notice.serial = last.serial.wrapping_add(1);
        }
    }
}
