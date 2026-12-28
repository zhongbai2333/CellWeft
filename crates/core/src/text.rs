//! Grapheme-aware single-line and multi-line editing. Byte indices never leave the editor
//! except as valid slice boundaries. Columns are measured in terminal cells.
use crate::{MAX_TEXT_BYTES, Reject};
use std::{collections::VecDeque, ops::Range};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Line {
    value: String,
    cursor: usize,
    anchor: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Start,
    End,
}

#[derive(Debug, Clone)]
pub struct Editor {
    line: Line,
    undo: VecDeque<Line>,
    redo: Vec<Line>,
    limit: usize,
    multiline: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TextWindow<'a> {
    pub before: &'a str,
    pub selection: &'a str,
    pub after: &'a str,
    pub cursor: u16,
    pub start: usize,
}

impl Editor {
    pub fn new(value: &str, limit: usize) -> Result<Self, Reject> {
        Self::with_lines(value, limit, false)
    }
    pub fn with_lines(value: &str, limit: usize, multiline: bool) -> Result<Self, Reject> {
        validate_input(value, limit, multiline)?;
        Ok(Self {
            line: Line {
                value: value.to_owned(),
                cursor: value.len(),
                anchor: value.len(),
            },
            limit,
            multiline,
            undo: VecDeque::new(),
            redo: Vec::new(),
        })
    }
    pub fn multiline(&self) -> bool {
        self.multiline
    }
    pub fn cursor(&self) -> usize {
        self.line.cursor
    }
    /// Move to a UTF-8 byte offset on a visible grapheme boundary.
    pub fn place(&mut self, pos: usize, extend: bool) {
        let pos = if pos >= self.text().len() {
            self.text().len()
        } else {
            self.text()
                .grapheme_indices(true)
                .map(|(i, _)| i)
                .take_while(|i| *i <= pos)
                .last()
                .unwrap_or_default()
        };
        self.line.cursor = pos;
        if !extend {
            self.line.anchor = pos;
        }
    }
    pub fn text(&self) -> &str {
        &self.line.value
    }
    pub fn selection(&self) -> Range<usize> {
        let a = self.line.anchor;
        let c = self.line.cursor;
        a.min(c)..a.max(c)
    }
    pub fn selected(&self) -> &str {
        &self.text()[self.selection()]
    }
    pub fn select_all(&mut self) {
        self.line.anchor = 0;
        self.line.cursor = self.text().len();
    }

    pub fn move_cursor(&mut self, dir: Motion, extend: bool) {
        let pos = self.line.cursor;
        let sel = self.selection();
        self.line.cursor = match dir {
            Motion::Start => 0,
            Motion::End => self.text().len(),
            Motion::Left if !extend && !sel.is_empty() => sel.start,
            Motion::Right if !extend && !sel.is_empty() => sel.end,
            Motion::Left => self.text()[..pos]
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i),
            Motion::Right => {
                pos + self.text()[pos..]
                    .graphemes(true)
                    .next()
                    .map_or(0, str::len)
            }
        };
        if !extend {
            self.line.anchor = self.line.cursor;
        }
    }

    pub fn move_to_column(&mut self, width: u16, column: u16, extend: bool) {
        let start = self.window(width).start;
        let mut end = start;
        let mut offset = 0;
        for g in self.text()[start..].graphemes(true) {
            offset += g.width();
            if offset > usize::from(column) {
                break;
            }
            end += g.len();
        }
        self.line.cursor = end;
        if !extend {
            self.line.anchor = end;
        }
    }

    /// Replacing a selection is atomic, including when pasted content is too long.
    pub fn insert(&mut self, text: &str) -> Result<(), Reject> {
        let range = self.selection();
        if text.len() > MAX_TEXT_BYTES
            || self.text().len() - range.len() + text.len() > MAX_TEXT_BYTES
        {
            return Err(Reject::TooLong);
        }
        let end = range.start + text.len();
        let mut value = self.text().to_owned();
        value.replace_range(range, text);
        validate_input(&value, self.limit, self.multiline)?;
        // Joining two clusters can consume the old cursor (e.g. paste a ZWJ).
        let cursor = value
            .grapheme_indices(true)
            .find(|(i, _)| *i >= end)
            .map_or(value.len(), |(i, _)| i);
        let new = Line {
            cursor,
            anchor: cursor,
            value,
        };
        if self.line.value != new.value {
            if self.undo.len() >= 64 {
                self.undo.pop_front();
            }
            self.undo.push_back(self.line.clone());
            self.redo.clear();
        }
        self.line = new;
        Ok(())
    }

    pub fn delete(&mut self, backward: bool) {
        let old = self.line.clone();
        if self.selection().is_empty() {
            self.move_cursor(
                if backward {
                    Motion::Left
                } else {
                    Motion::Right
                },
                true,
            );
        }
        if !self.selection().is_empty()
            && self.insert("").is_ok()
            && let Some(prev) = self.undo.back_mut()
        {
            *prev = old;
        }
    }
    pub fn undo(&mut self) {
        if let Some(old) = self.undo.pop_back() {
            self.redo.push(std::mem::replace(&mut self.line, old));
        }
    }
    pub fn redo(&mut self) {
        if let Some(new) = self.redo.pop() {
            self.undo.push_back(std::mem::replace(&mut self.line, new));
        }
    }

    pub fn window(&self, width: u16) -> TextWindow<'_> {
        let text = self.text();
        let mut start = self.line.cursor;
        let mut used = 0usize;
        // Keep the caret itself visible, even at the end of a long line.
        for (i, g) in text[..start].grapheme_indices(true).rev() {
            if used + g.width() >= usize::from(width) {
                break;
            }
            used += g.width();
            start = i;
        }
        let mut end = self.line.cursor;
        let cursor = used as u16;
        for g in text[end..].graphemes(true) {
            used += g.width();
            if used > usize::from(width) {
                break;
            }
            end += g.len();
        }
        let sel = self.selection();
        let left = sel.start.clamp(start, end);
        let right = sel.end.clamp(start, end);
        TextWindow {
            before: &text[start..left],
            selection: &text[left..right],
            after: &text[right..end],
            cursor,
            start,
        }
    }
}

pub(crate) fn validate(value: &str, limit: usize) -> Result<(), Reject> {
    validate_input(value, limit, false)
}
pub(crate) fn validate_input(value: &str, limit: usize, multiline: bool) -> Result<(), Reject> {
    if value.contains(|c: char| c.is_control() && !(multiline && c == '\n')) {
        return Err(Reject::SingleLine);
    }
    if value.len() > MAX_TEXT_BYTES || value.graphemes(true).count() > limit {
        return Err(Reject::TooLong);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn deletion_and_undo_respect_extended_clusters() {
        let mut e = Editor::new("海，e\u{301}👩‍👩‍👧‍👦🇨🇳", 5).unwrap();
        e.move_cursor(Motion::Left, false);
        e.delete(true);
        assert_eq!(e.text(), "海，e\u{301}🇨🇳");
        e.delete(true);
        assert_eq!(e.text(), "海，🇨🇳");
        e.undo();
        e.undo();
        assert_eq!(e.text(), "海，e\u{301}👩‍👩‍👧‍👦🇨🇳");
        e.redo();
        e.delete(false);
        assert_eq!(e.text(), "海，e\u{301}");
    }
    #[test]
    fn selection_and_rejected_paste_are_atomic() {
        let mut e = Editor::new("甲乙", 2).unwrap();
        e.move_cursor(Motion::Left, true);
        assert_eq!(e.selected(), "乙");
        assert_eq!(e.insert("丙\n丁"), Err(Reject::SingleLine));
        assert_eq!(e.insert("太长"), Err(Reject::TooLong));
        assert_eq!(e.selected(), "乙");
        e.insert("丙").unwrap();
        assert_eq!(e.text(), "甲丙");
        e.select_all();
        e.insert("张三").unwrap();
        e.undo();
        assert_eq!(e.selected(), "甲丙");
    }
    #[test]
    fn joined_cluster_and_widths() {
        let mut e = Editor::new("👩👧", 5).unwrap();
        e.move_cursor(Motion::Left, false);
        e.insert("\u{200d}").unwrap();
        e.delete(true);
        assert_eq!(e.text(), "");
        let mut e = Editor::new("A中文🙂", 10).unwrap();
        let w = e.window(5);
        assert_eq!((w.before, w.cursor), ("文🙂", 4));
        e.move_to_column(10, 3, false);
        e.insert("!").unwrap();
        assert_eq!(e.text(), "A中!文🙂");
        for n in 0..10 {
            let w = e.window(n);
            assert!(w.cursor < n.max(1));
            assert!(w.before.width() + w.selection.width() + w.after.width() <= usize::from(n));
        }
    }
}
