use crate::style::rgb;
use cellweft_core::grid::{Cells, Event, Ink, Region, Scene};
use eframe::egui::{
    self, Context, FontId, Id, Key, Pos2, Rect, Sense, Stroke, StrokeKind, TextEdit, UiBuilder,
    WidgetInfo, WidgetType,
    accesskit::{self, Role},
    pos2,
    text::{CCursor, CCursorRange},
    vec2,
};

#[derive(Clone, Copy)]
pub(super) struct GridUnit {
    pub cell: f32,
    pub line: f32,
    scale: f32,
}

impl GridUnit {
    fn font(self, ascii: bool) -> FontId {
        FontId::monospace((if ascii { 15. } else { 16. }) * self.scale)
    }

    pub fn new(percent: u16, touch: bool) -> Self {
        let scale = f32::from(percent) / 100.;
        let natural = (24. * scale).ceil().max(24.);
        let line = if touch && natural >= 40. {
            natural.max(48.)
        } else {
            natural
        };
        Self {
            cell: (8.8 * scale).ceil().max(8.),
            line,
            scale,
        }
    }
    pub fn metrics(self, area: Rect, touch: bool) -> cellweft_core::grid::Metrics {
        let target = if touch { 48. } else { 1. };
        cellweft_core::grid::Metrics {
            cols: (area.width() / self.cell) as u16,
            rows: (area.height() / self.line) as u16,
            min_w: (target / self.cell).ceil() as u16,
            min_h: (target / self.line).ceil() as u16,
        }
    }
}

#[derive(Default)]
pub(super) struct Local {
    pub draft: String,
    pub composing: bool,
    pub reveal: bool,
    pub scope: &'static str,
    pub page: String,
    pub scroll_row: usize,
    press: Option<(u64, Pos2)>,
    // egui stops reporting clicks after its long-press timeout. Remember
    // which visible button actually captured the primary press instead of
    // changing the global gesture settings for editors and other widgets.
    held: Option<(Id, Rect)>,
    cancelled: bool,
    pending_tab: bool,
    #[cfg(test)]
    pub boxes: std::collections::HashMap<String, Rect>,
}

fn bounds(unit: GridUnit, origin: Pos2, c: Cells) -> Rect {
    Rect::from_min_size(
        origin + vec2(f32::from(c.x) * unit.cell, c.y as f32 * unit.line),
        vec2(f32::from(c.w) * unit.cell, c.h as f32 * unit.line),
    )
}

// Most CJK fonts omit Unicode Braille. Position every dot in the same
// two-by-four grid used by the Rust canvas, independently of font fallback.
fn cell_graphic(p: &egui::Painter, rect: Rect, color: egui::Color32, text: &str) -> bool {
    if text.starts_with(['■', '▪']) {
        let filled = text.starts_with('■');
        let count = text.len() / '■'.len_utf8();
        let cell = rect.width() / count as f32;
        let w = cell * if filled { 0.76 } else { 0.42 };
        let h = if filled {
            (rect.height() * 0.55).min(cell * 1.4)
        } else {
            w
        };
        for i in 0..count {
            let center = pos2(rect.left() + cell * (i as f32 + 0.5), rect.center().y);
            p.rect_filled(Rect::from_center_size(center, vec2(w, h)), 0., color);
        }
        return true;
    }
    if text.len() != 3 {
        return false;
    }
    match text.chars().next().unwrap() {
        '◉' | '○' => {
            let cw = rect.width();
            p.circle_stroke(
                rect.center(),
                cw * 0.41,
                Stroke::new((cw * 0.12).max(1.), color),
            );
            if text == "◉" {
                p.circle_filled(rect.center(), cw * 0.21, color);
            }
        }
        '◆' => {
            let center = rect.center();
            let d = rect.width();
            p.add(egui::Shape::convex_polygon(
                vec![
                    center - vec2(0., d * 0.7),
                    center + vec2(d * 0.5, 0.),
                    center + vec2(0., d * 0.7),
                    center - vec2(d * 0.5, 0.),
                ],
                color,
                Stroke::NONE,
            ));
        }
        ch @ '\u{2800}'..='\u{28ff}' => {
            let mask = ch as u32 & 255;
            let step = rect.size() / vec2(2., 4.);
            let radius = step.x.min(step.y) * 0.29;
            for (x, column) in [[1, 2, 4, 64], [8, 16, 32, 128]].into_iter().enumerate() {
                for (y, bit) in column.into_iter().enumerate() {
                    if mask & bit != 0 {
                        let center = rect.min + vec2(x as f32 + 0.5, y as f32 + 0.5) * step;
                        p.circle_filled(center, radius, color);
                    }
                }
            }
        }
        '▀' => {
            let mut fill = rect;
            fill.max.y = rect.center().y;
            p.rect_filled(fill, 0., color);
        }
        '▐' => {
            let mut fill = rect;
            fill.min.x = rect.center().x;
            p.rect_filled(fill, 0., color);
        }
        ch @ '▁'..='█' => {
            let height = (ch as u32 - 0x2580) as f32 / 8.;
            let mut fill = rect;
            fill.min.y = rect.bottom() - rect.height() * height;
            p.rect_filled(fill, 0., color);
        }
        ch @ '▉'..='▏' => {
            let mut fill = rect;
            fill.max.x = rect.left() + rect.width() * (0x2590 - ch as u32) as f32 / 8.;
            p.rect_filled(fill, 0., color);
        }
        _ => return false,
    }
    true
}

// Chinese punctuation follows its font, never its own (often very low) ink.
fn han_text(text: &str) -> bool {
    matches!(
        text.chars().next().map(u32::from),
        Some(
            0x2e80..=0x2fdf
            | 0x3000..=0x303f
            | 0x31c0..=0x31ef
            | 0x3400..=0x4dbf
            | 0x4e00..=0x9fff
            | 0xf900..=0xfaff
            | 0xfe10..=0xfe19
            | 0xfe30..=0xfe6f
            | 0xff01..=0xff60
            | 0x20000..=0x2fa1f
            | 0x30000..=0x3347f,
        )
    ) && !text.contains('\u{fe0f}')
}

// Probes must use the same width fit as the real run. At fractional display
// scales even a sub-point difference can move a baseline by a whole pixel.
fn fitted_text(
    p: &egui::Painter,
    text: &str,
    font: FontId,
    color: egui::Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let size = font.size;
    let g = p.layout_no_wrap(text.to_owned(), font, color);
    if g.size().x > width + 0.5 {
        let smaller = size * width / g.size().x;
        p.layout_no_wrap(text.to_owned(), FontId::monospace(smaller), color)
    } else {
        g
    }
}

#[derive(Default)]
struct OpticalBaseline {
    latin_half_height: f32,
    delta: f32,
    limit: f32,
    snap: Option<f32>,
}

impl OpticalBaseline {
    fn measure(p: &egui::Painter, unit: GridUnit) -> Self {
        let sample = |s: &str, cells: f32| {
            let font = unit.font(s.is_ascii());
            if !p.fonts(|f| f.has_glyphs(&font, s)) {
                return None;
            }
            let g = fitted_text(p, s, font, egui::Color32::WHITE, cells * unit.cell);
            let ink = g.mesh_bounds;
            let half = g.size().y * 0.5;
            (half.is_finite() && ink.is_finite() && ink.is_positive())
                .then(|| (ink.center().y - half, half))
        };
        let Some((latin, latin_half_height)) = sample("H08", 3.) else {
            return Self::default();
        };
        // A vertical stroke, horizontal base, splayed strokes and dots
        // sample different extents, especially in CJK serif faces.
        let mut han = 0.;
        for glyph in ["中", "正", "典", "黑"] {
            let Some((center, _)) = sample(glyph, 2.) else {
                return Self::default();
            };
            han += center;
        }
        Self {
            latin_half_height,
            delta: latin - han * 0.25,
            limit: unit.font(false).size * 0.25,
            snap: p
                .ctx()
                .tessellation_options(|t| t.round_text_to_pixels)
                .then_some(p.pixels_per_point()),
        }
    }

    fn shift(&self, mid_y: f32) -> f32 {
        // Match the pixel origin egui will actually use for the reference
        // run, including on half-pixel rows at fractional display scales.
        let top = mid_y - self.latin_half_height;
        let correction = self.snap.map_or(0., |d| (top * d).round() / d - top);
        (self.delta + correction).clamp(-self.limit, self.limit)
    }
}

fn glyphs<'a>(
    ui: &egui::Ui,
    unit: GridUnit,
    origin: Pos2,
    runs: impl Iterator<Item = &'a Ink>,
    rows: &std::ops::Range<usize>,
    baseline: &mut Option<OpticalBaseline>,
) {
    let p = ui.painter();
    for ink in runs {
        if !rows.contains(&ink.rect.y) {
            continue;
        }
        let rect = bounds(unit, origin, ink.rect);
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let color = rgb(ink.color);
        if !ink.strokes.is_empty() {
            let point = |x, y| rect.min + rect.size() * vec2(f32::from(x), f32::from(y)) / 12.;
            let weight = if ink.text.starts_with('━') { 2. } else { 1. };
            for &[x, y, end_x, end_y] in ink.strokes {
                p.line_segment(
                    [point(x, y), point(end_x, end_y)],
                    Stroke::new(unit.scale.max(1.) * weight, color),
                );
            }
            continue;
        }
        if cell_graphic(p, rect, color, &ink.text) {
            continue;
        }
        match ink.text.as_str() {
            "" => {
                p.rect_filled(rect, 0., color);
            }
            "●" => {
                p.circle_filled(rect.center(), 3.7 * unit.scale, color);
            }
            "▚" => {
                for (x, y) in [(-2., -4.), (2., 4.)] {
                    p.rect_filled(
                        Rect::from_center_size(
                            rect.center() + vec2(x, y) * unit.scale,
                            vec2(4., 8.) * unit.scale,
                        ),
                        0.,
                        color,
                    );
                }
            }
            _ => {
                let font = unit.font(ink.text.is_ascii());
                let g = fitted_text(p, &ink.text, font, color, rect.width());
                let mut pos = rect.center() - g.size() * 0.5;
                if han_text(&ink.text) {
                    pos.y += baseline
                        .get_or_insert_with(|| OpticalBaseline::measure(p, unit))
                        .shift(rect.center().y);
                }
                if ink.bold {
                    p.galley(pos + vec2(0.5, 0.), g.clone(), color);
                }
                p.galley(pos, g, color);
            }
        }
    }
}

// A painted glyph is never an accessibility node. Only named logical
// controls and landmarks are exported. egui's text input supplies its own tree.
fn semantics(r: &egui::Response, n: &Region, scene: &Scene) {
    let role = match n.role {
        "switch" => Role::Switch,
        "option" => Role::RadioButton,
        "slider" => Role::Slider,
        "heading" => Role::Heading,
        "read" => Role::Label,
        "status" if n.id == "progress" => Role::ProgressIndicator,
        "status" if scene.status_error => Role::Alert,
        "status" => Role::Status,
        _ => Role::Button,
    };
    r.widget_info(|| {
        WidgetInfo::labeled(
            if matches!(n.role, "read" | "heading" | "status") {
                WidgetType::Label
            } else {
                WidgetType::Button
            },
            !n.disabled,
            &n.label,
        )
    });
    r.ctx.accesskit_node_builder(r.id, |node| {
        node.set_role(role);
        if let Some(level) = n.level {
            node.set_level(level.into());
        }
        node.set_label(n.label.as_str());
        if !n.value.is_empty() {
            node.set_value(n.value.as_str());
        }
        if !n.help.is_empty() {
            node.set_description(n.help.as_str());
        }
        if n.disabled {
            node.set_disabled();
        }
        if n.id == "progress" {
            if let Some(task) = &scene.task {
                node.set_min_numeric_value(0.);
                node.set_max_numeric_value(100.);
                node.set_numeric_value(task.percent.into());
            }
        } else if n.role == "status" {
            node.set_live(if scene.status_error {
                accesskit::Live::Assertive
            } else {
                accesskit::Live::Polite
            });
        }
        if n.invalid {
            node.set_invalid(accesskit::Invalid::True);
        }
        if let Some(expanded) = n.expanded {
            node.set_expanded(expanded);
        }
        if let Some(checked) = n.checked {
            node.set_toggled(if checked {
                accesskit::Toggled::True
            } else {
                accesskit::Toggled::False
            });
        }
        if let Some([min, current, max]) = n.range {
            node.set_min_numeric_value(min.into());
            node.set_max_numeric_value(max.into());
            node.set_numeric_value(current.into());
            node.set_numeric_value_step(1.);
            node.add_action(accesskit::Action::Increment);
            node.add_action(accesskit::Action::Decrement);
        }
    });
}

fn editor(
    ui: &mut egui::Ui,
    unit: GridUnit,
    n: &Region,
    r: Rect,
    local: &mut Local,
    entering: bool,
    scene: &Scene,
) -> Option<Event> {
    let id = Id::new(("cw", scene.scope, &n.id));
    if entering {
        local.draft.clone_from(&n.value);
    }
    let multi = n.role == "textarea";
    let enter = !multi && ui.input(|i| i.key_pressed(Key::Enter));
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(r)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.set_clip_rect(ui.clip_rect().intersect(r));
    let builder = if multi {
        TextEdit::multiline(&mut local.draft).desired_rows(n.rect.h)
    } else {
        TextEdit::singleline(&mut local.draft)
    };
    let builder = builder
        .id(id)
        .font(FontId::monospace(16. * unit.scale))
        .desired_width(r.width())
        .margin(egui::Margin::symmetric(3, 0))
        .frame(false);
    let mut edit = if multi {
        egui::ScrollArea::vertical()
            .id_salt(id.with("scroll"))
            .auto_shrink([false; 2])
            .max_height(r.height())
            .show(&mut child, |ui| builder.show(ui))
            .inner
    } else {
        builder.show(&mut child)
    };
    if entering || local.reveal {
        edit.response.request_focus();
        if entering && scene.scope == "edit" {
            edit.state.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(0),
                CCursor::new(local.draft.chars().count()),
            )));
            edit.state.store(ui.ctx(), id);
        }
    }
    ui.ctx().accesskit_node_builder(id, |node| {
        node.set_label(n.label.as_str());
        node.set_description(n.help.as_str());
        if n.invalid {
            node.set_invalid(accesskit::Invalid::True);
        }
    });
    ui.painter().line_segment(
        [r.left_bottom(), r.right_bottom()],
        Stroke::new(1_f32, rgb(scene.theme.accent)),
    );
    if enter && !local.composing && (edit.response.has_focus() || edit.response.lost_focus()) {
        return Some(Event::new(scene.version, "key:enter"));
    }
    if scene.scope == "palette" && edit.response.changed() && !local.composing {
        let mut e = Event::new(scene.version, "search");
        e.text = Some(local.draft.clone());
        return Some(e);
    }
    None
}

// A temporary painter only. Widgets and AccessKit always represent the
// destination, while the popup cutout remains at its final cell bounds.
fn paint_fade(
    ui: &mut egui::Ui,
    unit: GridUnit,
    scene: &Scene,
    origin: Pos2,
    baseline: &mut Option<OpticalBaseline>,
) {
    let Some(fade) = scene.window_fade() else {
        return;
    };
    let area = ui.max_rect().intersect(ui.clip_rect());
    let bg = rgb(scene.theme.background);
    let rows = 0..usize::from(scene.viewport().rows);
    if let Some(panel) = fade.panel {
        let r = bounds(unit, origin, panel);
        let mut ink = ui.new_child(UiBuilder::new().max_rect(area));
        ink.set_opacity(1. - fade.frame.progress);
        for clip in [
            Rect::from_min_max(area.min, pos2(area.right(), r.top())),
            Rect::from_min_max(pos2(area.left(), r.bottom()), area.max),
            Rect::from_min_max(pos2(area.left(), r.top()), r.left_bottom()),
            Rect::from_min_max(r.right_top(), pos2(area.right(), r.bottom())),
        ] {
            let clip = clip.intersect(area);
            if !clip.is_positive() {
                continue;
            }
            ink.set_clip_rect(clip);
            ink.painter().rect_filled(clip, 0., bg);
            glyphs(&ink, unit, origin, fade.ink.iter(), &rows, baseline);
        }
    } else {
        if fade.frame.outgoing {
            ui.painter().rect_filled(area, 0., bg);
            glyphs(ui, unit, origin, fade.ink.iter(), &rows, baseline);
        }
        ui.painter()
            .rect_filled(area, 0., bg.gamma_multiply(fade.frame.shade));
    }
}

pub(super) fn draw(
    ctx: &Context,
    scene: &Scene,
    local: &mut Local,
    unit: GridUnit,
) -> Option<Event> {
    let entering = scene.scope != local.scope || scene.page != local.page;
    let returning = entering && !local.scope.is_empty() && scene.scope == "main";
    if entering {
        local.scope = scene.scope;
        local.page.clone_from(&scene.page);
        local.composing = false;
        local.draft.clear();
        local.press = None;
        local.held = None;
    }
    #[cfg(test)]
    local.boxes.clear();
    let mut event = None;
    let mut focus = None;
    let mut handled = false;
    // egui gives the *previous* widget focus on its next pass. Bind the
    // associated field on that pass too, unless a new pointer gesture or
    // a different scope has taken over.
    let tab = ctx.input(|i| i.key_pressed(Key::Tab));
    let navigating = !entering
        && (tab || local.pending_tab)
        && !ctx.input(|i| i.pointer.any_pressed() || i.pointer.any_down());
    local.pending_tab = tab;
    // A quick press and release may be batched into the same input frame.
    // press_origin() is already cleared by then. Retain the original point
    // from the event stream, including any detour before the release.
    let (primary_down, primary_up) = ctx.input(|input| {
        for e in &input.events {
            match e {
                egui::Event::PointerButton {
                    button: egui::PointerButton::Primary,
                    pos,
                    pressed: true,
                    ..
                } => {
                    local.press = Some((scene.version, *pos));
                    local.held = None;
                    local.cancelled = false;
                }
                egui::Event::PointerMoved(pos)
                | egui::Event::PointerButton {
                    pos,
                    pressed: false,
                    ..
                } => {
                    if let Some((_, start)) = local.press {
                        local.cancelled |= pos.distance(start) > 9.
                            || local.held.is_some_and(|(_, rect)| !rect.contains(*pos));
                        let delta = *pos - start;
                        if delta.y.abs() > 9. && delta.y.abs() > delta.x.abs() {
                            // A vertical swipe returning over a range cannot
                            // become a horizontal adjustment on release.
                            local.press = None;
                        }
                    }
                }
                // A touch release can include PointerGone in the same frame.
                // Leaving the window while still holding cancels the gesture.
                egui::Event::PointerGone if !input.pointer.primary_released() => {
                    local.press = None;
                    local.cancelled = true;
                }
                egui::Event::Touch {
                    phase: egui::TouchPhase::Cancel,
                    ..
                }
                | egui::Event::WindowFocused(false)
                | egui::Event::MouseWheel { .. } => {
                    local.press = None;
                    local.cancelled = true;
                }
                _ => {}
            }
        }
        local.cancelled |= local
            .press
            .is_some_and(|(version, _)| version != scene.version);
        (
            input.pointer.primary_pressed(),
            input.pointer.primary_released(),
        )
    });
    if scene.window_fade().is_some_and(|fade| fade.frame.outgoing) {
        local.press = None;
        local.held = None;
        local.cancelled = true;
    }
    let return_pressed = ctx.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space));
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(rgb(scene.theme.background)))
        .show(ctx, |ui| {
            // Share one profile across all bands and layers. egui caches the
            // layouts and invalidates them on font or device-scale changes.
            let mut baseline = None;
            let mut band = |ui: &mut egui::Ui, rows: std::ops::Range<usize>| {
                let size = vec2(
                    f32::from(scene.cols) * unit.cell,
                    rows.len() as f32 * unit.line,
                );
                let margin = ((ui.available_width() - size.x) * 0.5).max(0.);
                let origin = ui.cursor().min + vec2(margin, -(rows.start as f32) * unit.line);
                ui.set_min_height(size.y);
                glyphs(ui, unit, origin, scene.all_ink(), &rows, &mut baseline);
                for node in &scene.nodes {
                    if !rows.contains(&node.rect.y) {
                        continue;
                    }
                    let r = bounds(unit, origin, node.rect);
                    let id = Id::new(("cw", scene.scope, &node.id));
                    #[cfg(test)]
                    local.boxes.insert(node.id.clone(), r);
                    if matches!(node.role, "input" | "number" | "textarea") {
                        handled |= ctx.memory(|m| m.has_focus(id));
                        if let Some(next) = editor(ui, unit, node, r, local, entering, scene) {
                            event = Some(next)
                        }
                        continue;
                    }
                    let static_node = matches!(node.role, "status" | "read" | "heading");
                    let sense = if static_node || node.disabled {
                        Sense::hover()
                    } else if node.role == "label" || node.tab_stop == Some(false) {
                        // Clickable and accessible, but only the active tab
                        // participates in sequential keyboard navigation.
                        Sense::CLICK
                    } else if node.range.is_some() {
                        Sense::click_and_drag()
                    } else {
                        Sense::click()
                    };
                    let response = ui.interact(r, id, sense);
                    if node.role != "label" {
                        semantics(&response, node, scene);
                    }
                    if node.disabled || static_node {
                        continue;
                    }
                    if scene.focus == node.id
                        && (local.reveal
                            || returning
                            || entering && !matches!(scene.scope, "main" | "palette"))
                    {
                        if scene.scope != "palette" {
                            response.request_focus();
                        }
                        if !matches!(scene.scope, "panel" | "help") {
                            response.scroll_to_me(None);
                        }
                    }
                    if response.gained_focus()
                        && !entering
                        && matches!(
                            node.id.split_once(':'),
                            Some(("field" | "option" | "range" | "inc" | "dec" | "widget", _))
                        )
                        && scene.scope == "main"
                        && navigating
                    {
                        let mut request = Event::new(scene.version, "key:focus");
                        request.text = Some(node.id.clone());
                        focus = Some(request);
                    }
                    let target = (id, response.interact_rect);
                    if node.actionable() {
                        if primary_down
                            && node.range.is_none()
                            && response.is_pointer_button_down_on()
                            && local
                                .press
                                .is_some_and(|(_, pos)| response.interact_rect.contains(pos))
                        {
                            local.held = Some(target);
                        }
                        let [hover, pressed] = scene.feedback.map(rgb);
                        let down = response.is_pointer_button_down_on()
                            && local.press.is_some_and(|(v, origin)| {
                                v == scene.version && r.contains(origin)
                            })
                            && (node.range.is_some()
                                || !local.cancelled && response.contains_pointer());
                        let painter = ui.painter();
                        if response.has_focus() {
                            painter.rect_stroke(
                                r.shrink(0.5),
                                0.,
                                Stroke::new(1.5_f32, rgb(scene.theme.foreground)),
                                StrokeKind::Inside,
                            );
                        }
                        if response.hovered() || down {
                            let cursor = match node.role {
                                "slider" => egui::CursorIcon::ResizeHorizontal,
                                "spinbutton" | "textbox" => egui::CursorIcon::Text,
                                _ => egui::CursorIcon::PointingHand,
                            };
                            ctx.set_cursor_icon(cursor);
                            let tint = if down { pressed } else { hover };
                            painter.rect_filled(
                                r,
                                0.,
                                tint.gamma_multiply(if down { 0.17 } else { 0.10 }),
                            );
                            let line = Rect::from_min_max(
                                pos2(r.left(), r.bottom() - if down { 4. } else { 2. }),
                                r.max,
                            );
                            painter.rect_filled(line, 0., tint);
                            if down {
                                painter.rect_stroke(
                                    r,
                                    0.,
                                    Stroke::new(2_f32, tint),
                                    StrokeKind::Inside,
                                );
                            }
                        }
                    }
                    handled |= response.has_focus();
                    let mut next = Event::new(scene.version, &node.id);
                    if let Some([lo, current, hi]) = node.range {
                        let delta = ui.input(|i| {
                            use accesskit::Action;
                            i32::from(i.has_accesskit_action_request(id, Action::Increment))
                                - i32::from(i.has_accesskit_action_request(id, Action::Decrement))
                        });
                        if delta != 0 {
                            next.number = Some(current.saturating_add(delta).clamp(lo, hi));
                        }
                        if (response.clicked() || response.dragged() || response.drag_stopped())
                            && let Some(p) = response.interact_pointer_pos()
                            && local.press.is_some_and(|(version, start)| {
                                version == scene.version && r.contains(start)
                            })
                        {
                            let fraction = f64::from(
                                ((p.x - r.left() - unit.cell * 0.5)
                                    / (r.width() - unit.cell).max(1.))
                                .clamp(0., 1.),
                            );
                            let value = (f64::from(lo) + fraction * (f64::from(hi) - f64::from(lo)))
                                .round() as i32;
                            if response.dragged() {
                                let offset = r.left()
                                    + unit.cell * 0.5
                                    + (r.width() - unit.cell) * fraction as f32;
                                ui.painter().line_segment(
                                    [pos2(offset, r.top()), pos2(offset, r.bottom())],
                                    Stroke::new(2_f32, rgb(scene.theme.foreground)),
                                );
                            } else if r.expand(8.).contains(p) {
                                next.number = Some(value);
                            }
                        }
                        if next.number.is_some() {
                            event = Some(next)
                        }
                    } else {
                        let indirect = response.clicked()
                            && !response.clicked_by(egui::PointerButton::Primary);
                        let held_release =
                            primary_up && local.held == Some(target) && response.contains_pointer();
                        if indirect
                            || ((held_release || response.clicked())
                                && !local.cancelled
                                && local.press.is_some_and(|(version, start)| {
                                    version == scene.version && r.contains(start)
                                }))
                        {
                            event = Some(next);
                        }
                    }
                }
            };
            let end = scene.rows - scene.footer;
            let mut body = ui.max_rect();
            body.max.y -= scene.footer as f32 * unit.line;
            let scroll = ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
                ui.set_clip_rect(body.intersect(ui.clip_rect()));
                let scroller = egui::ScrollArea::vertical()
                    .id_salt(("cw-scroll", scene.scope, &scene.page))
                    .auto_shrink([false, false])
                    .show(ui, |ui| band(ui, 0..end));
                (scroller.state.offset.y / unit.line).round() as usize
            });
            if scene.footer != 0 {
                let mut footer = ui.max_rect();
                footer.min.y = body.max.y;
                ui.scope_builder(UiBuilder::new().max_rect(footer), |ui| {
                    ui.set_clip_rect(footer.intersect(ui.clip_rect()));
                    band(ui, end..scene.rows);
                });
            }
            if scene.scope == "main" {
                local.scroll_row = scroll.inner;
            }
            let margin = ((body.width() - f32::from(scene.cols) * unit.cell) * 0.5).max(0.);
            let origin = body.min + vec2(margin, 0.);
            paint_fade(ui, unit, scene, origin, &mut baseline);
            if let Some(flash) = scene.flash() {
                let rect = bounds(unit, origin, flash.rect);
                glyphs(
                    ui,
                    unit,
                    rect.min,
                    flash.ink.iter(),
                    &(0..flash.rect.h),
                    &mut baseline,
                );
                // A live status has no hit box or tab stop. Its accessible
                // text stays complete even when the visual row is clipped.
                ctx.accesskit_node_builder(Id::new("cw-flash"), |node| {
                    let urgent = scene.notice.error;
                    node.set_role(if urgent { Role::Alert } else { Role::Status });
                    node.set_live(if urgent {
                        accesskit::Live::Assertive
                    } else {
                        accesskit::Live::Polite
                    });
                    node.set_label(scene.notice.text.as_str());
                });
            }
        });
    if ctx.input(|i| i.pointer.any_released()) {
        local.press = None;
        local.held = None;
    }
    local.reveal = false;
    if !handled && return_pressed && !local.composing && scene.scope == "main" && event.is_none() {
        event = Some(Event::new(scene.version, "key:enter"));
    }
    event.or(focus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_whole_han_clusters_and_punctuation_only() {
        for s in ["值", "中\u{e0100}", "𠀀", "。", "，", "（", "１"] {
            assert!(han_text(s), "{s}");
        }
        for s in [
            "",
            "H08",
            "g",
            "e\u{301}",
            "%",
            "█",
            "⠿",
            "─",
            "〰️",
            "🌊",
            "👩‍💻",
        ] {
            assert!(!han_text(s), "{s}");
        }
    }

    #[test]
    fn a_fractional_latin_origin_is_snapped_once_and_the_result_is_bounded() {
        let mut baseline = OpticalBaseline {
            latin_half_height: 8.5,
            delta: -1.5,
            limit: 4.,
            snap: Some(2.),
        };
        assert_eq!(baseline.shift(20.25), -1.25);
        assert_eq!(baseline.shift(20.5), -1.5);
        baseline.snap = None;
        assert_eq!(baseline.shift(20.25), -1.5);
        baseline.delta = 12.;
        assert_eq!(baseline.shift(20.25), 4.);
        baseline.delta = -10.;
        assert_eq!(baseline.shift(20.25), -4.);
    }

    #[test]
    fn missing_han_font_keeps_the_original_origin() {
        let ctx = Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            let p = ctx.debug_painter();
            let unit = GridUnit::new(130, false);
            assert!(!p.fonts(|f| f.has_glyphs(&unit.font(false), "中正典黑")));
            assert_eq!(OpticalBaseline::measure(&p, unit).shift(26.5), 0.);
        });
    }
}
