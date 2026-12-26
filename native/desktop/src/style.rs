use ab_glyph::{Font, FontRef};
use cellweft_core::Theme;
use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, IconData, Stroke, TextStyle,
    Visuals, pos2, vec2,
};
use std::{env, fs, path::PathBuf};

/// System fonts stay outside the bundle. Applications can install their own
/// FontDefinitions instead. Reject corrupt fonts before handing them to egui.
pub fn install_system_font(ctx: &egui::Context) -> Option<PathBuf> {
    let paths = [
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/System/Library/Fonts/STHeiti Light.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJKsc-Regular.otf",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/simhei.ttf",
    ];
    let custom = env::var_os("CELLWEFT_FONT").map(PathBuf::from);
    let windows = env::var_os("SystemRoot").map(|p| PathBuf::from(p).join("Fonts/msyh.ttc"));
    for path in custom
        .into_iter()
        .chain(windows)
        .chain(paths.map(PathBuf::from))
    {
        let Ok(bytes) = fs::read(&path) else { continue };
        let Ok(font) = FontRef::try_from_slice(&bytes) else {
            continue;
        };
        if font.glyph_id('排').0 == 0 {
            continue;
        }
        let mut fonts = FontDefinitions::default();
        fonts
            .font_data
            .insert("cw-cjk".to_owned(), FontData::from_owned(bytes).into());
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push("cw-cjk".to_owned());
        }
        ctx.set_fonts(fonts);
        return Some(path);
    }
    None
}

pub(crate) fn rgb(value: u32) -> Color32 {
    let [_, r, g, b] = value.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

pub(crate) fn apply(ctx: &egui::Context, t: &Theme, motion: bool) {
    let dark = egui::Rgba::from(rgb(t.background)).intensity() < 0.5;
    let mut visual = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let fg = rgb(t.foreground);
    let accent = rgb(t.accent);
    visual.panel_fill = rgb(t.background);
    visual.window_fill = rgb(t.surface);
    visual.faint_bg_color = rgb(t.surface);
    visual.extreme_bg_color = rgb(t.background);
    visual.selection.bg_fill = accent.gamma_multiply(0.28);
    visual.selection.stroke = Stroke::new(1.5_f32, accent);
    visual.hyperlink_color = accent;
    visual.warn_fg_color = rgb(t.warning);
    visual.error_fg_color = rgb(t.error);
    visual.window_stroke = Stroke::new(1.0_f32, rgb(t.line));
    for (widget, active) in [
        (&mut visual.widgets.inactive, false),
        (&mut visual.widgets.noninteractive, false),
        (&mut visual.widgets.hovered, true),
        (&mut visual.widgets.active, true),
        (&mut visual.widgets.open, true),
    ] {
        widget.bg_fill = if active {
            accent.gamma_multiply(0.22)
        } else {
            rgb(t.background)
        };
        widget.weak_bg_fill = widget.bg_fill;
        widget.bg_stroke = Stroke::new(
            1.0_f32,
            if active {
                accent
            } else {
                rgb(t.line).gamma_multiply(0.65)
            },
        );
        widget.fg_stroke = Stroke::new(1.4_f32, if active { accent } else { fg });
        widget.corner_radius = 6.into();
    }
    ctx.style_mut(|s| {
        s.visuals = visual;
        s.animation_time = if motion { 0.12 } else { 0.0 };
        s.spacing.item_spacing = vec2(8., 7.);
        s.spacing.button_padding = vec2(11., 6.);
        s.spacing.interact_size = vec2(32., 32.);
        for (style, size) in [
            (TextStyle::Body, 16.),
            (TextStyle::Button, 15.),
            (TextStyle::Small, 13.),
            (TextStyle::Heading, 26.),
        ] {
            s.text_styles.insert(style, FontId::proportional(size));
        }
        s.text_styles
            .insert(TextStyle::Monospace, FontId::monospace(14.));
    });
}

const RIBBONS: [(u8, u8, u8, u8); 4] = [(0, 0, 10, 6), (11, 0, 5, 9), (0, 7, 5, 9), (6, 10, 10, 6)];

pub(crate) fn mark(ui: &mut egui::Ui, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(24., 24.), egui::Sense::hover());
    for (x, y, w, h) in RIBBONS {
        let (l, t) = (r.left() + 1.5 * x as f32, r.top() + 1.5 * y as f32);
        ui.painter().rect_filled(
            egui::Rect::from_min_size(pos2(l, t), vec2(1.5 * w as f32, 1.5 * h as f32)),
            0,
            color,
        );
    }
}

pub(crate) fn icon() -> IconData {
    let mut rgba = Vec::with_capacity(128 * 128 * 4);
    for r in 0..128u8 {
        for c in 0..128u8 {
            let on = RIBBONS.iter().any(|&(x, y, w, h)| {
                (16 + 6 * x..16 + 6 * (x + w)).contains(&c)
                    && (16 + 6 * y..16 + 6 * (y + h)).contains(&r)
            });
            rgba.extend_from_slice(if on {
                &[255, 149, 111, 255]
            } else {
                &[17, 22, 25, 255]
            });
        }
    }
    IconData {
        rgba,
        width: 128,
        height: 128,
    }
}
