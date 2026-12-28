//! Deterministic animation. All clocks are supplied by the host.
//! A Sample describes paint only: the semantic value is already the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ease {
    #[default]
    Linear,
    In,
    Out,
    InOut,
    Smooth,
    Steps(u16),
}
impl Ease {
    pub fn apply(self, x: f32) -> f32 {
        let x = x.clamp(0., 1.);
        match self {
            Self::Linear => x,
            Self::In => x * x * x,
            Self::Out => 1. - (1. - x).powi(3),
            Self::InOut if x < 0.5 => 4. * x * x * x,
            Self::InOut => 1. - (-2. * x + 2.).powi(3) / 2.,
            Self::Smooth => x * x * (3. - 2. * x),
            Self::Steps(n) => {
                let n = f32::from(n.max(1));
                (x * n).floor() / n
            }
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Once,
    Loop,
    PingPong,
    Times(u32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub elapsed_ms: u64,
    pub progress: f32,
    pub iteration: u64,
    pub reduced: bool,
    pub finished: bool,
    pub next_ms: Option<u32>,
}
impl Sample {
    /// Interpolate a pair of values, e.g. character offsets, opacity or numbers.
    pub fn between(&self, from: f32, to: f32) -> f32 {
        from * (1. - self.progress) + to * self.progress
    }
    pub fn color(&self, from: u32, to: u32) -> u32 {
        mix(from, to, self.progress)
    }
}
/// Interpolate sRGB channels individually, never carry across channel boundaries.
pub fn mix(from: u32, to: u32, progress: f32) -> u32 {
    let t = progress.clamp(0., 1.);
    let mut color = 0;
    for shift in [0, 8, 16] {
        let a = ((from >> shift) & 255) as f32;
        let b = ((to >> shift) & 255) as f32;
        color |= ((a + (b - a) * t).round() as u32) << shift;
    }
    color
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Animation {
    duration: u32,
    delay: u32,
    interval: u32,
    easing: Ease,
    repeat: Repeat,
    pub(crate) token: u64,
}
impl Animation {
    /// Duration of one pass in milliseconds. A zero-duration effect settles immediately.
    pub const fn new(duration_ms: u32) -> Self {
        Self {
            duration: duration_ms,
            delay: 0,
            interval: 34,
            easing: Ease::Linear,
            repeat: Repeat::Once,
            token: 0,
        }
    }
    pub fn ease(mut self, easing: Ease) -> Self {
        self.easing = easing;
        self
    }
    pub fn repeat(mut self, repeat: Repeat) -> Self {
        self.repeat = repeat;
        self
    }
    pub fn delay(mut self, millis: u32) -> Self {
        self.delay = millis;
        self
    }
    /// Change the key to restart an effect without replacing the component.
    pub fn key(mut self, token: u64) -> Self {
        self.token = token;
        self
    }
    pub fn interval(mut self, millis: u32) -> Self {
        self.interval = millis.max(16);
        self
    }
    pub fn fps(self, fps: u16) -> Self {
        self.interval(1000 / u32::from(fps.clamp(1, 60)))
    }
    pub fn sample(&self, elapsed: u64, reduced: bool) -> Sample {
        let duration = u64::from(self.duration);
        let delay = u64::from(self.delay);
        let repeat = self.repeat;
        let once = matches!(repeat, Repeat::Once | Repeat::Times(_));
        let settled = || Sample {
            elapsed_ms: duration,
            progress: if once { 1. } else { 0. },
            iteration: 0,
            reduced,
            finished: true,
            next_ms: None,
        };
        if reduced || duration == 0 || repeat == Repeat::Times(0) {
            return settled();
        }
        if elapsed < delay {
            return Sample {
                elapsed_ms: 0,
                progress: 0.,
                iteration: 0,
                reduced,
                finished: false,
                next_ms: Some((delay - elapsed) as u32),
            };
        }
        let elapsed = elapsed - delay;
        let count = match repeat {
            Repeat::Times(n) => u64::from(n),
            Repeat::Once => 1,
            _ => 0,
        };
        let iteration = elapsed / duration;
        if once && iteration >= count {
            return Sample {
                elapsed_ms: duration * count,
                iteration: count.saturating_sub(1),
                ..settled()
            };
        }
        let pos = elapsed % duration;
        let interval = u64::from(self.interval);
        let delay = (duration - pos).min(interval - pos % interval);
        let mut progress = pos as f32 / duration as f32;
        if repeat == Repeat::PingPong && iteration % 2 == 1 {
            progress = 1. - progress;
        }
        Sample {
            elapsed_ms: elapsed,
            progress: self.easing.apply(progress),
            iteration,
            reduced,
            finished: false,
            next_ms: Some(delay as u32),
        }
    }
}

/// One-shot transitions between successive values. By default the first value
/// is shown immediately. Call from() to also animate the first appearance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tween {
    pub(crate) animation: Animation,
    pub(crate) start: Option<f32>,
}
impl Tween {
    pub fn new(duration_ms: u32) -> Self {
        Self {
            animation: Animation::new(duration_ms).ease(Ease::Out),
            start: None,
        }
    }
    pub fn from(mut self, value: f32) -> Self {
        self.start = value.is_finite().then_some(value);
        self
    }
    pub fn ease(mut self, ease: Ease) -> Self {
        self.animation = self.animation.ease(ease);
        self
    }
    pub fn delay(mut self, delay_ms: u32) -> Self {
        self.animation = self.animation.delay(delay_ms);
        self
    }
    pub fn fps(mut self, fps: u16) -> Self {
        self.animation = self.animation.fps(fps);
        self
    }
}

/// A piecewise scalar curve over normalized progress. Easing is local to
/// the segment ending at each stop. Values need not be monotonic.
///
///     use cellweft_core::prelude::*;
///     let bounce = Keyframes::new(0.).to(0.6, 12., Ease::Out).to(1., 9., Ease::In);
///     assert_eq!(bounce.at(0.6), 12.);
///     assert_eq!(bounce.at(1.), 9.);
#[derive(Clone, Debug)]
pub struct Keyframes(Vec<(f32, f32, Ease)>);
impl Keyframes {
    pub fn new(initial: f32) -> Self {
        Self(vec![(
            0.,
            if initial.is_finite() { initial } else { 0. },
            Ease::Linear,
        )])
    }

    /// Stops are sorted. A duplicate position replaces its previous value.
    /// Out-of-range positions are clamped; non-finite stops are ignored.
    pub fn to(mut self, position: f32, value: f32, ease: Ease) -> Self {
        if position.is_finite() && value.is_finite() {
            let position = position.clamp(0., 1.);
            let i = self.0.partition_point(|s| s.0 < position);
            let stop = (position, value, ease);
            if self.0.get(i).is_some_and(|s| s.0 == position) {
                self.0[i] = stop;
            } else {
                self.0.insert(i, stop);
            }
        }
        self
    }
    pub fn at(&self, progress: f32) -> f32 {
        let i = self.0.partition_point(|s| s.0 <= progress);
        if i == 0 {
            return self.0[0].1;
        }
        let (start, from, _) = self.0[i - 1];
        let Some(&(end, to, ease)) = self.0.get(i) else {
            return from;
        };
        let t = ease.apply((progress - start) / (end - start));
        from * (1. - t) + to * t
    }
}
