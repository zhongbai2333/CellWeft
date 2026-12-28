use super::{Cells, Painter, Scene, timing::Source};
use crate::animation::{Animation, Sample, Tween};
use std::collections::BTreeMap;

type Draw = Box<dyn Fn(&mut Painter<'_>, Sample, f32) -> Option<u32>>;
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
struct Key(usize, usize);
pub(super) struct Track {
    key: Key,
    start: u64,
    timing: Animation,
    draw: Draw,
    from: f32,
    value: f32,
    to: Option<f32>,
}
impl Track {
    fn attach(&mut self, old: &Self, now: u64) {
        if self.to != old.to {
            // Retarget from the last displayed sample, even during a delay.
            self.from = old.value;
            self.value = old.value;
            self.start = now;
        } else if self.timing == old.timing {
            self.start = old.start;
            self.from = old.from;
        }
    }
}

impl Painter<'_> {
    /// Add an independent paint pass. Its callback receives a bounded overlay
    /// with no input or state mutation capabilities. Keep registration order
    /// stable; a different timeline key restarts that channel.
    pub fn animate(
        &mut self,
        animation: Animation,
        paint: impl Fn(&mut Painter<'_>, Sample) + 'static,
    ) {
        self.animate_in(self.bounds(), animation, paint);
    }
    /// A tightly bounded overlay with its own local origin. Even the host
    /// canvas can stay small when a single icon blinks in a wide panel.
    pub fn animate_in(
        &mut self,
        rect: Cells,
        animation: Animation,
        paint: impl Fn(&mut Painter<'_>, Sample) + 'static,
    ) {
        self.track(
            rect,
            animation,
            None,
            0.,
            Box::new(move |p, s, _| {
                paint(p, s);
                s.next_ms
            }),
        );
    }
    /// Override the interval between visual updates (e.g. varying frame
    /// durations). Completion and reduced motion always stop the timer.
    pub fn schedule_in(
        &mut self,
        rect: Cells,
        animation: Animation,
        paint: impl Fn(&mut Painter<'_>, Sample) -> u32 + 'static,
    ) {
        self.track(
            rect,
            animation,
            None,
            0.,
            Box::new(move |p, s, _| {
                let next = paint(p, s);
                s.next_ms.map(|_| next.max(1))
            }),
        );
    }
    /// Interruptible interpolation from the previously displayed value.
    pub fn tween(
        &mut self,
        target: f32,
        tween: Tween,
        paint: impl Fn(&mut Painter<'_>, f32) + 'static,
    ) {
        let target = if target.is_finite() { target } else { 0. };
        self.track(
            self.bounds(),
            tween.animation,
            Some(target),
            tween.start.unwrap_or(target),
            Box::new(move |p, s, v| {
                paint(p, v);
                s.next_ms
            }),
        );
    }
    fn track(&mut self, rect: Cells, timing: Animation, to: Option<f32>, from: f32, draw: Draw) {
        // Drawing a frame cannot recursively schedule work.
        if self.index == usize::MAX {
            return;
        }
        let key = Key(self.index, self.channel);
        self.channel += 1;
        let Some(rect) = self.clip(rect) else { return };
        let start = if self.scene.clock.is_snapshot() {
            0
        } else {
            self.scene.clock.millis
        };
        self.scene.add_layer(
            rect,
            Source::Track(Track {
                key,
                start,
                timing,
                draw,
                from,
                value: from,
                to,
            }),
        );
    }
}
impl Scene {
    pub(super) fn attach_tracks(&mut self, previous: Option<&Scene>) {
        let Some(previous) = previous
            .filter(|p| !self.clock.is_snapshot() && !p.clock.reduced && !self.clock.reduced)
        else {
            return;
        };
        if self.layers.is_empty() {
            return;
        }
        let old: BTreeMap<_, _> = previous
            .layers
            .iter()
            .filter_map(|l| match &l.source {
                Source::Track(t) => Some((t.key, t)),
                _ => None,
            })
            .collect();
        for layer in &mut self.layers {
            if let Source::Track(t) = &mut layer.source
                && let Some(prev) = old.get(&t.key)
            {
                t.attach(prev, self.clock.millis);
            }
        }
    }
    pub(super) fn sample_track(&mut self, rect: Cells, t: &mut Track) -> Option<u64> {
        let elapsed = self.clock.millis.saturating_sub(t.start);
        let mut sample = t.timing.sample(elapsed, self.clock.reduced);
        if let Some(target) = t.to {
            if t.from == target || self.clock.is_snapshot() {
                sample.next_ms = None;
                t.value = target;
            } else {
                t.value = sample.between(t.from, target);
            }
        }
        let mut painter = Painter::overlay(self, rect);
        (t.draw)(&mut painter, sample, t.value).map(u64::from)
    }
}
