//! A complete custom switch. There is no platform-specific code here.
use cellweft_core::prelude::*;

pub(super) fn beacon() -> Block {
    control(
        Field::switch("sweep", "灯塔扫光", true).help("点按图画或按回车切换，关闭后保留常亮灯光。"),
        Beacon {
            tall: Canvas::parse(include_str!("headland.txt"), Tone::Foreground),
            large: Canvas::parse(include_str!("beacon.txt"), Tone::Foreground),
            small: Canvas::parse(include_str!("small.txt"), Tone::Foreground),
            boat: Canvas::parse(include_str!("boat.txt"), Tone::Muted),
        },
    )
}
struct Beacon {
    tall: Canvas,
    large: Canvas,
    small: Canvas,
    boat: Canvas,
}
impl Beacon {
    fn tower(&self, ctx: &Context<'_>) -> Option<(&Canvas, i32, i32, usize)> {
        if !ctx.session.preferences().art || ctx.width < 21 || ctx.metrics.rows < 13 {
            None
        } else if ctx.width >= 44 && ctx.metrics.cols >= 78 && ctx.metrics.rows >= 48 {
            Some((&self.tall, 10, 4, 2))
        } else if ctx.width >= 50 && ctx.metrics.rows >= 28 {
            Some((&self.large, 7, 3, 0))
        } else {
            Some((&self.small, 4, 2, 0))
        }
    }
}
impl Widget for Beacon {
    fn measure(&self, ctx: &Context<'_>) -> usize {
        ctx.row_height()
            + self
                .tower(ctx)
                .map_or(0, |(c, _, _, sea)| usize::from(c.height()) + 1 + sea)
    }
    fn describe(&self, s: &Session, _: Option<&Field>, _: &State) -> String {
        if s.form().flag("sweep") == Some(true) {
            "开启"
        } else {
            "关闭"
        }
        .into()
    }
    fn draw(&self, ctx: &Context<'_>, p: &mut Painter<'_>) {
        let on = ctx.value() == Some(Value::Flag(true));
        let footer = Cells::new(
            0,
            p.height() - ctx.row_height(),
            p.width(),
            ctx.row_height(),
        );
        let theme = p.theme();
        let hint = if on { "暂停扫光" } else { "恢复扫光" };
        let focus = if ctx.focused {
            p.style().symbols.focus
        } else {
            ' '
        };
        let label = if ctx.width >= 30 {
            "01  /  雾角灯塔  "
        } else {
            ""
        };
        let action = if ctx.width >= 14 {
            p.cues().caption(hint, false)
        } else {
            let [a, b] = p.cues().button;
            format!("{a}{hint}{b}")
        };
        let footer_text = format!("{focus}{label}{action}");
        p.fill(
            footer,
            if ctx.focused {
                theme.accent
            } else {
                theme.surface
            },
        );
        p.write(
            footer,
            &footer_text,
            if ctx.focused {
                theme.background
            } else {
                theme.foreground
            },
            true,
            Align::Center,
        );

        let Some((tower, lamp_x, lamp_y, sea)) = self.tower(ctx) else {
            return;
        };
        let w = i32::from(ctx.width);
        let h = i32::from(tower.height());
        let x = (w * 3 / 4).min(w - i32::from(tower.width()) + lamp_x - 1);
        let tint = match ctx.session.form().text("tint") {
            Some("jade") => Tone::Positive,
            Some("ice") => Tone::Accent,
            _ => Tone::Warning,
        };
        // Keep the coastline, sailboat, stars and tower on the static surface.
        let mut sky = Canvas::new(ctx.width, tower.height() + 1);
        for i in 0..w / 6 {
            let (col, row) = ((i * 37 + 5) % w, (i * i + 3 * i + 1) % (h - 1));
            if (col - x).abs() > lamp_x + 1 {
                sky.text(col, row, if i % 5 == 0 { "+" } else { "." }, Tone::Muted);
            }
        }
        if h < 9 && w >= 32 {
            sky.text(w / 6, h - 2, "  /|", Tone::Muted)
                .text(w / 6, h - 1, r" \__/", Tone::Muted);
        } else if h >= 9 {
            sky.overlay(w / 5, h - 4, &self.boat);
        }
        if w >= 48 && h >= 9 {
            sky.text(w / 10, 0, " .-.\n(   )\n '-'", Tone::Warning);
        }
        for i in (0..w).step_by(7) {
            sky.text(
                i,
                h,
                if i % 2 == 0 { "~~  ~" } else { "  ~~" },
                Tone::Accent,
            );
            if (i - w / 4).abs() > 6 && (i - x).abs() > 10 {
                sky.text(i, h - 1, "__..", Tone::Muted);
            }
        }
        sky.overlay(x - lamp_x, 0, tower)
            .tint("/", Tone::Positive)
            .tint(":", Tone::Accent)
            .tint("=", Tone::Accent)
            .tint("*", Brush::new(tint).bold());
        sky.paint(p, 0, 0);
        if sea > 0 {
            let area = Cells::new(0, h as usize + 1, ctx.width, sea);
            // A second, slower clock gives the reflection its own rhythm.
            // It is local to the water. The tower and controls remain static.
            if on {
                p.animate_in(
                    area,
                    Animation::new(2400).interval(400).repeat(Repeat::PingPong),
                    move |p, t| {
                        let offset = (t.progress * 5.).round() as u16;
                        for i in (offset..p.width().saturating_sub(2)).step_by(12) {
                            p.text(i, 0, "~~", Tone::Muted);
                            p.text(i.saturating_add(4), 1, "~", Tone::Accent);
                        }
                        p.text(x as u16 - 3 + offset / 2, 0, "-=-", tint);
                        p.text(x as u16 - offset / 3, 1, "·", tint);
                    },
                );
            } else {
                p.text(x as u16 - 1, area.y, "··", tint);
            }
        }

        // An independently timed rectangle extends from the left edge to the lamp.
        let strength = ctx.session.form().number("power").unwrap_or(70);
        let extent = (x - 3).max(1) as u16;
        let top = lamp_y as usize - 1;
        let draw = move |p: &mut Painter<'_>, amount: f32| {
            let len = (f32::from(extent) * amount * strength as f32 / 100.).round() as u16;
            if len == 0 {
                return;
            }
            let start = extent - len;
            let line = format!(
                "{}{}",
                "·".repeat(usize::from(len / 3)),
                "─".repeat(usize::from(len - len / 3))
            );
            p.text(start, 1, &line, tint);
            for i in (0..len / 2).step_by(3) {
                p.text(start + i, 0, ".", tint);
                p.text(start + i, 2, "'", tint);
            }
        };
        if on {
            let beam = Keyframes::new(0.9)
                .to(0.48, 0.05, Ease::InOut)
                .to(0.96, 1., Ease::InOut)
                .to(1., 0.9, Ease::In);
            p.animate_in(
                Cells::new(0, top, extent, 3),
                Animation::new(4200).interval(120).repeat(Repeat::Loop),
                move |p, t| draw(p, beam.at(t.progress)),
            );
        } else {
            p.text(extent.saturating_sub(3), lamp_y as usize, "···", tint);
        }
    }
}
