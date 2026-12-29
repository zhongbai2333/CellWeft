use super::{Cells, Ink, Scene, easing, timing::Source};
use crate::{
    Session, Value,
    animation::{Animation, Ease, mix},
    layout::{Effect, Effects},
};
use std::rc::Rc;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

struct Content {
    rect: Cells,
    runs: Vec<Ink>,
}
pub(super) struct Transition {
    index: usize,
    effects: Effects,
    value: Option<Value>,
    start: u64,
    protected: Vec<Cells>,
    current: Rc<Content>,
    previous: Option<Rc<Content>>,
}
fn overlap(a: Cells, b: Cells) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.end() && b.y < a.end()
}
impl Scene {
    pub(super) fn start_transition(
        &mut self,
        s: &Session,
        index: usize,
        effects: &Effects,
        rect: Cells,
        before: (usize, usize, usize),
    ) {
        let (ink, nodes, layers) = before;
        let protected: Vec<_> = self.nodes[nodes..]
            .iter()
            .filter(|n| n.intent.is_some() || n.disabled)
            .map(|n| n.rect)
            .chain(self.layers[layers..].iter().map(|l| l.rect))
            .collect();
        let mut runs = Vec::new();
        for glyph in self.ink.split_off(ink) {
            if protected.iter().any(|a| overlap(glyph.rect, *a)) {
                self.ink.push(glyph);
            } else {
                runs.push(glyph);
            }
        }
        if runs.is_empty() {
            return;
        }
        let value = effects
            .watch
            .as_deref()
            .and_then(|id| s.form().get(id))
            .and_then(|f| f.control.value());
        self.add_layer(
            rect,
            Source::Transition(Transition {
                index,
                effects: effects.clone(),
                value,
                start: self.clock.millis,
                protected,
                current: Rc::new(Content { rect, runs }),
                previous: None,
            }),
        );
    }
    pub(super) fn attach_transitions(&mut self, old: Option<&Scene>) {
        let Some(old) = old else {
            return;
        };
        for layer in &mut self.layers {
            let Source::Transition(t) = &mut layer.source else {
                continue;
            };
            let Some(prev) = old.layers.iter().find_map(|l| match &l.source {
                Source::Transition(other) if other.index == t.index => Some(other),
                _ => None,
            }) else {
                continue;
            };
            if t.value == prev.value {
                t.start = prev.start;
                t.previous = prev.previous.clone();
            } else if t.effects.exit.is_some() {
                t.previous = Some(prev.current.clone());
            }
        }
    }
    pub(super) fn sample_transition(&mut self, rect: Cells, t: &mut Transition) -> Option<u64> {
        let mut clock = Animation::new(t.effects.duration_ms);
        let continuous = |effect| matches!(effect, Effect::Fade | Effect::Slide);
        if continuous(t.effects.enter)
            || t.previous.is_some() && t.effects.exit.is_some_and(continuous)
        {
            clock = clock.interval(easing::FRAME_MS);
        }
        let sample = clock.sample(
            self.clock.millis.saturating_sub(t.start),
            self.clock.reduced,
        );
        if sample.finished {
            self.ink.extend(t.current.runs.iter().cloned());
            t.previous = None;
            return None;
        }
        if let (Some(previous), Some(exit)) = (&t.previous, t.effects.exit) {
            self.effect(rect, previous, &t.protected, exit, 1. - sample.progress);
        }
        self.effect(
            rect,
            &t.current,
            &t.protected,
            t.effects.enter,
            sample.progress,
        );
        sample.next_ms.map(u64::from)
    }
    fn effect(
        &mut self,
        rect: Cells,
        content: &Content,
        protected: &[Cells],
        effect: Effect,
        progress: f32,
    ) {
        if progress <= 0. {
            return;
        }
        let progress = match effect {
            Effect::Fade => easing::decelerate(progress),
            Effect::Slide => easing::settle(progress),
            _ => Ease::Smooth.apply(progress),
        };
        let slide = if effect == Effect::Slide {
            ((1. - progress) * f32::from(rect.w.min(12))).round() as u16
        } else {
            0
        };
        let mut budget = if effect == Effect::Typewriter {
            (content
                .runs
                .iter()
                .filter(|r| !r.text.is_empty())
                .map(|g| usize::from(g.rect.w))
                .sum::<usize>() as f32
                * progress)
                .ceil() as usize
        } else {
            usize::MAX
        };
        for run in &content.runs {
            let r = run.rect;
            let left = r.x - content.rect.x;
            let Some(offset) = left.checked_add(slide).filter(|x| *x < rect.w) else {
                continue;
            };
            let top = r.y - content.rect.y;
            if top >= rect.h {
                continue;
            }
            let cells = Cells::new(
                rect.x + offset,
                rect.y + top,
                r.w.min(rect.w - offset),
                r.h.min(rect.h - top),
            );
            if protected.iter().any(|a| overlap(*a, cells)) {
                continue;
            }
            let color = if effect == Effect::Fade {
                mix(self.theme.background, run.color, progress)
            } else {
                run.color
            };
            if run.text.is_empty() {
                let width = if matches!(effect, Effect::Reveal | Effect::Dissolve) {
                    ((rect.w as f32 * progress) as u16)
                        .saturating_sub(offset)
                        .min(cells.w)
                } else {
                    cells.w
                };
                self.fill(Cells { w: width, ..cells }, color);
                continue;
            }
            if matches!(effect, Effect::Fade | Effect::Slide) && r.w == cells.w {
                self.ink.push(Ink {
                    rect: cells,
                    color,
                    ..run.clone()
                });
                continue;
            }
            let mut x = 0u16;
            for glyph in run.text.graphemes(true) {
                let w = glyph.width() as u16;
                if w > cells.w - x {
                    break;
                }
                let index = u32::from(left + x) ^ (top as u32).wrapping_mul(31_337);
                let draw = match effect {
                    Effect::Typewriter => {
                        let show = budget >= w.into();
                        budget = budget.saturating_sub(w.into());
                        show
                    }
                    Effect::Dissolve => {
                        ((index.wrapping_mul(2_654_435_761) >> 16) as f32) < progress * 65536.
                    }
                    Effect::Reveal => f32::from(offset + x) < progress * f32::from(rect.w),
                    _ => true,
                };
                if draw {
                    self.write(cells.sub(x, w), glyph, color, run.bold, crate::Align::Start);
                }
                x += w;
            }
        }
    }
}
