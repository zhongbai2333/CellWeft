use super::{Cells, Region, Scene, wrap};
use crate::{Align, Paragraph, TextStyle};
use unicode_width::UnicodeWidthStr;

struct Run<'a> {
    text: &'a str,
    style: TextStyle,
    first: bool,
    last: bool,
}

/// Keep soft wrapping and display-only decoration out of accessible text.
pub(super) struct Lines<'a> {
    runs: Vec<Run<'a>>,
    truncated: bool,
    label: String,
}

impl<'a> Lines<'a> {
    pub(super) fn new(text: &'a [Paragraph], width: u16, limit: usize) -> Self {
        let mut runs = Vec::new();
        let mut label = String::new();
        for (n, p) in text.iter().enumerate() {
            if n != 0 {
                label.push('\n');
            }
            let (_, _, measure) = p.style.column(width);
            let mut first = true;
            for (i, para) in p.text().split('\n').enumerate() {
                if i != 0 {
                    label.push('\n');
                }
                for line in wrap(para, usize::from(measure)) {
                    if runs.len() == limit {
                        return Self {
                            runs,
                            truncated: true,
                            label,
                        };
                    }
                    label.push_str(line);
                    runs.push(Run {
                        text: line,
                        style: p.style,
                        first,
                        last: false,
                    });
                    first = false;
                }
            }
            if let Some(last) = runs.last_mut() {
                last.last = true;
            }
        }
        Self {
            runs,
            truncated: false,
            label,
        }
    }
    pub(super) fn height(&self) -> usize {
        self.runs.len()
    }
}

impl Scene {
    /// Use one heading node for all wrapped lines. Only a fixed TTY title
    /// is height-limited. In that case prioritize its text over decoration.
    pub(super) fn heading(
        &mut self,
        id: impl Into<String>,
        area: Cells,
        title: &Paragraph,
        level: u8,
    ) -> usize {
        let fixed = level == 1 && self.terminal_host;
        let lines = Lines::new(
            std::slice::from_ref(title),
            area.w,
            if fixed { 1 } else { usize::MAX },
        );
        if fixed && lines.truncated {
            self.strong(area, title.text(), title.style.tone.color(self.theme));
        } else {
            self.paint_lines(area, &lines);
        }
        let h = lines.height().max(area.h);
        self.nodes.push(Region::heading(
            id,
            Cells { h, ..area },
            title.text(),
            level,
        ));
        h
    }

    pub(super) fn paint_lines(&mut self, area: Cells, lines: &Lines<'_>) {
        for (i, run) in lines.runs.iter().enumerate() {
            let p = run.style;
            let (x, prefix, width) = p.column(area.w);
            let color = p.tone.color(self.theme);
            let line = area.line(i);
            if run.first && prefix != 0 && !run.text.is_empty() {
                self.write(line.sub(x, prefix - 1), p.marker, color, p.bold, false);
            }
            let mut row = line.sub(x + prefix, width);
            let text = run.text;
            if i + 1 == lines.height() && lines.truncated {
                self.put(row, &format!("{text}…"), self.theme.muted);
            } else {
                if p.alignment == Align::End {
                    row = row.tail(text.width().min(usize::from(row.w)) as u16);
                }
                self.write(row, text, color, p.bold, p.alignment == Align::Center);
                if run.last
                    && p.rule
                    && p.alignment == Align::Start
                    && text.width() + 4 < usize::from(width)
                {
                    self.rule(row.skip(text.width() as u16 + 1));
                }
            }
        }
    }

    pub(super) fn prose(&mut self, id: &str, area: Cells, lines: &Lines<'_>) -> usize {
        self.paint_lines(area, lines);
        if !lines.label.trim().is_empty() {
            let mut region = Region::new(
                id,
                Cells {
                    h: lines.height(),
                    ..area
                },
                "read",
                &lines.label,
            );
            if lines.truncated {
                region.help = "展开预览可阅读全部内容".into();
            }
            self.nodes.push(region);
        }
        area.y + lines.height()
    }
}

#[cfg(feature = "components")]
impl super::Painter<'_> {
    /// Paint the paragraph within this component. The widget's description
    /// supplies its accessible text, avoiding a duplicate accessibility node.
    pub fn paragraph(&mut self, p: &Paragraph) {
        let lines = Lines::new(std::slice::from_ref(p), self.width(), self.height());
        self.scene.paint_lines(self.rect, &lines);
    }
}
