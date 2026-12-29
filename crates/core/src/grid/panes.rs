//! Page geometry and auxiliary content. The block tree is only laid out in
//! the main pane. Side panes link to existing field IDs and the same panel.
use super::{Cells, Metrics, Region, Scene, wrap};
use crate::{Action, Control, Field, Intent, PageLayout, Session};
use serde::Serialize;
use std::collections::HashSet;

/// Paint bounds in document cells. Missing panes have no focusable targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Panes {
    pub main: Cells,
    pub navigation: Option<Cells>,
    pub preview: Option<Cells>,
    pub inspector: Option<Cells>,
}

impl Metrics {
    pub(super) fn page_area(self, policy: PageLayout, style: crate::Style) -> Cells {
        let floor = (2 * self.min_w).max(12);
        let width = match policy {
            PageLayout::Centered { max_width } => max_width.clamp(floor, self.cols),
            _ => self.cols,
        };
        let auto = match width {
            _ if policy == PageLayout::Fullscreen => 0,
            64.. => 3,
            48.. => 2,
            24.. => 1,
            _ => 0,
        };
        // Yield margins before wrapping a seven-character CJK heading
        // or dropping below two touch targets on magnified displays.
        let pad = style
            .margin
            .unwrap_or(auto)
            .min(width.saturating_sub(floor.max(14)) / 2);
        Cells::new(
            (self.cols - width) / 2 + pad,
            0,
            width - 2 * pad,
            self.rows.into(),
        )
    }
}

impl Panes {
    fn resolve(s: &Session, doc: &Scene, area: Cells, has_groups: bool) -> Self {
        let m = doc.metrics;
        let mut panes = Self {
            main: area,
            navigation: None,
            preview: None,
            inspector: None,
        };
        if m.rows < 16 || area.h < 6 {
            return panes;
        }
        let gap = doc.style.column_gap;
        let w = u32::from(area.w);
        let fits = |main: u16, side: u16, extra: u32| {
            u32::from(main) + u32::from(side) + u32::from(gap) + extra <= w
        };
        match doc.page_layout {
            PageLayout::Auto => {
                let min = s
                    .layout()
                    .map_or(54, |l| l.preferred_width(&doc.style).max(70));
                if fits(min, 31, 0) && s.form().current().is_some() {
                    let width = (area.w / 4).clamp(31, 46).min(area.w - min - gap);
                    panes.inspector = Some(area.tail(width));
                    panes.main.w -= width + gap;
                }
            }
            PageLayout::Workspace(config) => {
                let main = config
                    .main_min
                    .unwrap_or_else(|| {
                        s.layout()
                            .map_or(54, |layout| layout.preferred_width(&doc.style).max(48))
                    })
                    .max(2 * m.min_w)
                    .max(12);
                let preview = config.preview_min.max(24);
                let navigation = config.navigation.max(12);
                let live = config.preview_min != 0 && s.panel_title().is_some();
                if live && !fits(main, preview, 0) {
                    return panes;
                }
                let reserved = if live {
                    u32::from(preview) + u32::from(gap)
                } else {
                    0
                };
                if has_groups && config.navigation != 0 && fits(main, navigation, reserved) {
                    panes.navigation = Some(area.sub(0, navigation));
                    panes.main = area.skip(navigation + gap);
                }
                if live {
                    let pair = panes.main.w - gap;
                    let requested =
                        u32::from(pair) * u32::from(config.preview_percent.min(100)) / 100;
                    let width = (requested as u16).clamp(preview, pair - main);
                    panes.preview = Some(panes.main.tail(width));
                    panes.main.w = pair - width;
                }
            }
            _ => {}
        }
        panes
    }
}

impl Scene {
    pub(super) fn compose(&mut self, s: &Session, area: Cells, phase: usize) -> usize {
        let mut groups = Vec::new();
        if matches!(self.page_layout, PageLayout::Workspace(_)) {
            let mut seen = HashSet::new();
            for field in s.form().fields() {
                if s.form().visible(&field.id)
                    && !field.disabled
                    && !field.group.is_empty()
                    && seen.insert(&field.group)
                {
                    groups.push(field);
                }
            }
        }
        let mut panes = Panes::resolve(s, self, area, groups.len() > 1);
        let mut end = area.y;
        if let Some(nav) = &mut panes.navigation {
            nav.h = self.navigation(s, &groups, *nav, phase);
            end = end.max(nav.end());
        }
        panes.main.h = self.fields(s, panes.main) - area.y;
        end = end.max(panes.main.end());
        if let Some(preview) = &mut panes.preview {
            preview.h = self.preview(s, *preview, phase, panes.navigation.is_none());
            end = end.max(preview.end());
        }
        if let Some(info) = &mut panes.inspector {
            info.h = self.inspector(s, *info, phase);
            end = end.max(info.end());
        }
        self.panes = Some(panes);
        end
    }

    fn navigation(&mut self, s: &Session, groups: &[&Field], area: Cells, phase: usize) -> usize {
        let t = self.theme;
        let line = area.line(0);
        let heading = crate::layout::paragraph("分组").style(self.hierarchy.at(&self.style, 2));
        let mut y = area.y + self.heading("navigation", line, &heading, 2);
        let h = usize::from(self.metrics.min_h);
        for (i, field) in groups.iter().enumerate() {
            let rect = Cells { y, h, ..area };
            let active = s.form().current().is_some_and(|f| f.group == field.group);
            let marker = self.cues.mark(active);
            let label = format!("{marker} {:02}  {}", i + 1, field.group);
            if active {
                self.fill_control(rect, 1, t.surface);
            }
            let tone = if active {
                self.cues.selected
            } else {
                self.cues.action
            };
            self.write(rect, &label, tone.color(t), active, crate::Align::Start);
            let mut link = Region::command(
                format!("nav:{}", field.id),
                rect,
                format!("前往{}", field.group),
                Intent::on(&field.id, Action::Focus),
            );
            if active {
                link.value = "当前分组".into();
            }
            self.nodes.push(link);
            y = rect.end();
        }
        if area.w >= 18 && y + 6 <= area.end() {
            let card = Cells {
                y: y + 1,
                h: area.end() - y - 1,
                ..area
            };
            y = card.y + self.inspector(s, card, phase);
        }
        y - area.y
    }

    fn preview(&mut self, s: &Session, area: Cells, phase: usize, art: bool) -> usize {
        let t = self.theme;
        let title = s.panel_title().expect("a live pane always has a panel");
        let open = Cells {
            h: self.metrics.min_h.into(),
            ..area.tail(self.metrics.min_w.max(8))
        };
        let label = Cells {
            h: open.h,
            ..area.sub(0, area.w - open.w - 1)
        };
        let heading = crate::layout::paragraph(title).style(self.hierarchy.at(&self.style, 2));
        let height = self.heading("preview:title", label, &heading, 2);
        self.button(open, "preview:open", "展开", "展开预览", Intent::Panel);
        let text = s.panel_body().unwrap_or_default();
        let width = area.w - 4;

        let budget = area.h.saturating_sub(height + 2).max(3);
        let lines = super::prose::Lines::new(text, width, budget);
        let count = lines.height();
        let card = Cells {
            y: area.y + height,
            h: count + 2,
            ..area
        };
        self.fill(card, t.surface);
        let inner = Cells::new(area.x + 2, card.y + 1, width, count);
        self.prose("preview:body", inner, &lines);
        let mut end = card.end();
        if art && end + 2 < area.end() {
            let slot = Cells {
                y: end + 1,
                h: area.end() - end - 1,
                ..area
            };
            let n = self.art(s, slot, phase);
            if n > 0 {
                end = slot.y + n;
            }
        }
        end - area.y
    }

    fn inspector(&mut self, s: &Session, area: Cells, phase: usize) -> usize {
        let Some(field) = s.form().current() else {
            return 0;
        };
        let t = self.theme;
        let width = area.w - 4;
        let error = s.errors().get(&field.id);
        let help = error.unwrap_or(&field.help);
        let lines = wrap(help, width.into());
        let count = if help.is_empty() {
            0
        } else {
            lines.len().min(3)
        };
        let label = match &field.control {
            Control::Stepper { min, max, unit, .. } => format!("{min} – {max} {unit}"),
            Control::Text { limit, .. } => format!("上限 {limit} 个字符"),
            Control::Choice { options, .. } => format!("{} 个候选项", options.len()),
            Control::Switch { .. } => "切换开关".to_owned(),
            Control::Button => "执行操作".to_owned(),
        };
        let card = Cells {
            h: 5 + count + usize::from(count > 0),
            ..area
        };
        self.fill(card, t.surface);
        let inner = Cells::new(area.x + 2, area.y + 1, width, card.h - 2);
        self.put(
            inner.line(0),
            if field.group.is_empty() {
                "属性"
            } else {
                &field.group
            },
            t.positive,
        );
        self.strong(inner.line(1), &field.label, t.accent);
        self.put(inner.line(2), &label, t.foreground);
        for (i, line) in lines.iter().take(count).enumerate() {
            self.put(
                inner.line(4 + i),
                line,
                if error.is_some() { t.error } else { t.muted },
            );
        }
        let slot = Cells {
            y: card.end() + 1,
            h: area.h.saturating_sub(card.h + 1),
            ..area
        };
        let n = self.art(s, slot, phase);
        if n == 0 { card.h } else { card.h + 1 + n }
    }

    fn art(&mut self, s: &Session, area: Cells, phase: usize) -> usize {
        if !s.preferences().art || area.h == 0 {
            return 0;
        }
        let (width, count) = s.art_extent;
        if count == 0 || count > area.h || width > usize::from(area.w) {
            return 0;
        }
        if s.animated() && s.preferences().motion && !self.clock.is_snapshot() {
            let x = (area.w - width as u16) / 2;
            self.legacy(Cells::new(area.x + x, area.y, width as u16, count), s.art);
            return count;
        }
        let animate = s.animated() && s.preferences().motion;
        self.animated |= animate;
        let frame = s.art_frame(if animate { phase } else { 0 });
        for (i, line) in frame.lines().enumerate() {
            // Preserve the common origin of every line and frame.
            let x = (area.w - width as u16) / 2;
            self.strong(area.line(i).skip(x), line, self.theme.accent);
        }
        count
    }
}
