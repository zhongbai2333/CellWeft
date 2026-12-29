//! Short UI transitions. Keep these functions in sync with web/grid.js.
//! The clock stays linear so reversing direction can mirror elapsed time.

pub(super) const FRAME_MS: u32 = 17;

pub(super) fn accelerate(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x
}

pub(super) fn decelerate(t: f32) -> f32 {
    1. - accelerate(1. - t)
}

/// Start at rest, reach peak speed one third of the way through and
/// arrive with zero velocity and acceleration. No overshoot on a cell grid.
pub(super) fn settle(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    let remaining = 1. - x;
    (1. - remaining * remaining * remaining * (1. + 3. * x)).max(0.)
}
