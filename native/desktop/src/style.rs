use ab_glyph::{Font, FontRef};
use cellweft_core::Theme;
use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, IconData, Stroke, Visuals, vec2,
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
    let mut visual = if egui::Rgba::from(rgb(t.background)).intensity() < 0.5 {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visual.panel_fill = rgb(t.background);
    visual.extreme_bg_color = rgb(t.surface);
    visual.override_text_color = Some(rgb(t.foreground));
    visual.selection.bg_fill = rgb(t.accent).gamma_multiply(0.35);
    visual.selection.stroke = Stroke::new(1.5_f32, rgb(t.accent));
    ctx.style_mut(|s| {
        s.visuals = visual;
        s.animation_time = if motion { 0.1 } else { 0.0 };
        s.spacing.interact_size = vec2(10., 20.);
        s.spacing.item_spacing = vec2(0., 0.);
    });
}

const RIBBONS: [(u8, u8, u8, u8); 4] = [(0, 0, 10, 6), (11, 0, 5, 9), (0, 7, 5, 9), (6, 10, 10, 6)];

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
