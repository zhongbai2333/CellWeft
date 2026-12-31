use super::{Action, Control, Intent, Reject, Scene, Session, Surface};
use crate::grid::Cells;

/// Physical direction in the currently displayed character grid.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arrow {
    Left,
    Right,
    Up,
    Down,
}

fn horizontal_gap(from: Cells, to: Cells) -> Option<(Arrow, u16)> {
    if to.y >= from.end() || from.y >= to.end() {
        None
    } else if to.x >= from.right() {
        Some((Arrow::Right, to.x - from.right()))
    } else if from.x >= to.right() {
        Some((Arrow::Left, from.x - to.right()))
    } else {
        None
    }
}

impl Scene {
    /// Whether a field shares its row with another enabled focus target.
    /// Useful for showing directional hints only where they can be used.
    pub fn has_horizontal_peer(&self, field: &str) -> bool {
        let Some((_, from)) = self.stops().find(|(id, _)| *id == field) else {
            return false;
        };
        self.stops()
            .any(|(_, to)| horizontal_gap(from, to).is_some())
    }

    // The painter emits a field's regions together. Treat a slider, its
    // numeric entry and +/- buttons (or the parts of a widget) as one stop.
    // Use the actual intent, never a split of a user-defined region name.
    fn stops(&self) -> impl Iterator<Item = (&str, Cells)> {
        let rail = self.panes.and_then(|panes| panes.navigation);
        let mut parts = self
            .nodes
            .iter()
            .filter_map(move |node| {
                // Group shortcuts point to the first field in each section.
                // Use the field's position in the form, never its shortcut.
                if rail.is_some_and(|area| area.contains(node.rect.x, node.rect.y)) {
                    return None;
                }
                let Intent::Field { id: Some(id), .. } = node.intent.as_ref()? else {
                    return None;
                };
                (!node.disabled && node.rect.w > 0 && node.rect.h > 0)
                    .then_some((id.as_str(), node.rect))
            })
            .peekable();
        std::iter::from_fn(move || {
            let (id, mut rect) = parts.next()?;
            while let Some((_, next)) = parts.next_if(|(name, _)| *name == id) {
                let right = rect.right().max(next.right());
                let end = rect.end().max(next.end());
                rect.x = rect.x.min(next.x);
                rect.y = rect.y.min(next.y);
                rect.w = right - rect.x;
                rect.h = end - rect.y;
            }
            Some((id, rect))
        })
    }
}

impl Surface {
    /// Try to handle a directional key before the host's ordinary field
    /// bindings. True also means a quiet stop at an edge. Editors own their
    /// caret keys and should only call this outside an active text edit.
    pub fn move_focus(&mut self, s: &mut Session, arrow: Arrow) -> Result<bool, Reject> {
        if !s.uses_spatial_navigation() {
            return Ok(false);
        }
        let horizontal = matches!(arrow, Arrow::Left | Arrow::Right);
        if s.dialog().is_some() || self.editing.is_some() {
            // Dialog choices are a vertical list with their own traversal.
            return Ok(horizontal);
        }
        let Some(field) = s.form().current() else {
            return Ok(true);
        };
        let disclosure = field.expanded().is_some();
        if horizontal
            && !field.read_only
            && !disclosure
            && !matches!(field.control, Control::Button | Control::Text { .. })
        {
            // An adjustable control keeps its arrows even at a value limit.
            return Ok(false);
        }
        let scene = self.current.as_ref().ok_or(Reject::Stale)?;
        if scene.revision != s.revision()
            || &scene.identity != s.view_token()
            || scene.scope != "main"
        {
            return Err(Reject::Stale);
        }
        let Some((_, from)) = scene.stops().find(|(id, _)| *id == field.id) else {
            return Ok(true);
        };
        let column = self.column.map_or(from.x, |(x, _)| x);
        let mut beside = false;
        let next = scene
            .stops()
            .filter_map(|(id, to)| {
                // Cross only a shared row or column. Avoid diagonal jumps to
                // an unrelated group when the last row has one fewer button.
                let score = if horizontal {
                    let (direction, gap) = horizontal_gap(from, to)?;
                    beside = true;
                    if direction != arrow {
                        return None;
                    }
                    (usize::from(gap), to.y.abs_diff(from.y))
                } else {
                    if to.x >= from.right() || from.x >= to.right() {
                        return None;
                    }
                    let gap = match arrow {
                        Arrow::Up => from.y.checked_sub(to.end())?,
                        Arrow::Down => to.y.checked_sub(from.end())?,
                        _ => unreachable!(),
                    };
                    let nearest = column.clamp(to.x, to.right() - 1);
                    (gap, usize::from(nearest.abs_diff(column)))
                };
                Some((score, id, to))
            })
            .min_by_key(|(score, ..)| *score);
        let standalone = horizontal && disclosure && !beside && !field.read_only;
        if let Some((_, id, to)) = next {
            s.send(Intent::on(id, Action::Focus))?;
            // Preserve the starting column across a full-width intervening
            // row, so a return trip reaches the original button.
            self.column = (!horizontal).then(|| (column.clamp(to.x, to.right() - 1), s.revision()));
        }
        // A standalone disclosure still expands to the right and collapses
        // to the left. In a row of disclosures both arrows stay navigational.
        Ok(!standalone)
    }
}
