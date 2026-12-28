//! Page-level decisions are independent of how the fields inside are grouped.
use crate::{Session, Style, grid::Metrics};
use serde::Serialize;

/// The default leaves all columns available and adds a context inspector
/// where space permits. Use fluid() to dedicate every content cell to blocks.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PageLayout {
    #[default]
    Auto,
    Fluid,
    Centered {
        max_width: u16,
    },
    Workspace(Workspace),
    Fullscreen,
}

/// Let the contents use the whole line between the page margins.
pub const fn fluid() -> PageLayout {
    PageLayout::Fluid
}

/// Apply a local width limit to one page, including its margins. The host
/// still receives the actual viewport, including the space on both sides.
pub const fn centered(max_width: u16) -> PageLayout {
    PageLayout::Centered { max_width }
}

/// Edge-to-edge layout with a compact header. Commands remain reachable.
pub const fn fullscreen() -> PageLayout {
    PageLayout::Fullscreen
}

/// Reserve the main area first, then a live panel, then section navigation.
/// Side panels only appear if they have content. All distances use cells.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Workspace {
    pub navigation: u16,
    /// None derives a useful minimum from the block tree and current gaps.
    pub main_min: Option<u16>,
    pub preview_min: u16,
    pub preview_percent: u16,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            navigation: 22,
            main_min: None,
            preview_min: 36,
            preview_percent: 40,
        }
    }
}

pub fn workspace() -> Workspace {
    Workspace::default()
}

impl Workspace {
    /// Zero removes the navigation rail. It has no effect on keyboard order.
    pub fn navigation(mut self, width: u16) -> Self {
        self.navigation = width;
        self
    }
    pub fn main_min(mut self, width: u16) -> Self {
        self.main_min = Some(width);
        self
    }
    /// The percentage is of the main + preview pair, after margins and gaps.
    /// Set the minimum to zero for an on-demand panel only.
    pub fn preview(mut self, min_width: u16, percent: u16) -> Self {
        self.preview_min = min_width;
        self.preview_percent = percent;
        self
    }
}

impl From<Workspace> for PageLayout {
    fn from(value: Workspace) -> Self {
        Self::Workspace(value)
    }
}

/// The resolved page design for one viewport. The callback starts from
/// fresh defaults on every frame, so rotating back always restores the
/// author's original policy and style.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PageSpec {
    pub layout: PageLayout,
    pub style: Style,
    /// Change emphasis per breakpoint without changing the page outline.
    pub hierarchy: crate::Hierarchy,
}

pub(crate) type Adapt = Box<dyn Fn(Metrics, &mut PageSpec)>;

impl Session {
    /// Optional override for application-specific breakpoints. This callback
    /// must be pure. Text scale is applied by the host before measuring and
    /// cannot be changed in response to the resulting measurement.
    pub fn responsive(mut self, adapt: impl Fn(Metrics, &mut PageSpec) + 'static) -> Self {
        self.adapt = Some(Box::new(adapt));
        self.layout_changed();
        self
    }

    pub fn resolve(&self, metrics: Metrics) -> PageSpec {
        let mut page = PageSpec {
            layout: self.current_placement(),
            style: *self.appearance(),
            hierarchy: self.hierarchy,
        };
        if let Some(adapt) = &self.adapt {
            adapt(metrics.normalized(), &mut page);
            page.style.text_scale = self.appearance().text_scale;
            page.style = page.style.normalized();
        }
        page
    }
    /// The layout policy lives outside the form. Replacing it leaves all data,
    /// focus, validation, dialogs and undo history intact.
    pub fn with_layout(mut self, policy: impl Into<PageLayout>) -> Self {
        self.page_layout = policy.into();
        self.layout_changed();
        self
    }
    pub fn page_layout(&self) -> PageLayout {
        self.page_layout
    }
}
