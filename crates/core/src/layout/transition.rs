use super::{Block, Part};
use serde::Serialize;

/// Effects act only on ink. Focus rings and live controls stay visible and
/// stationary throughout a transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    Fade,
    Reveal,
    Dissolve,
    Typewriter,
    Slide,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Effects {
    pub enter: Effect,
    pub exit: Option<Effect>,
    pub duration_ms: u32,
    pub watch: Option<String>,
}
#[derive(Debug, Clone)]
pub struct Transition {
    pub(super) effects: Effects,
    pub(super) child: Block,
}
/// Animate decoration and static text inside an arbitrary layout subtree.
/// Use watch() to run an outgoing and incoming effect on a value change.
/// A removed subtree is dropped immediately; no ghost targets are retained.
pub fn transition(child: impl Into<Block>) -> Transition {
    Transition {
        effects: Effects {
            enter: Effect::Fade,
            exit: None,
            duration_ms: 240,
            watch: None,
        },
        child: child.into(),
    }
}
impl Transition {
    pub fn enter(mut self, effect: Effect) -> Self {
        self.effects.enter = effect;
        self
    }
    pub fn exit(mut self, effect: Effect) -> Self {
        self.effects.exit = Some(effect);
        self
    }
    pub fn duration(mut self, millis: u32) -> Self {
        self.effects.duration_ms = millis;
        self
    }
    pub fn watch(mut self, field: &str) -> Self {
        self.effects.watch = Some(field.into());
        self
    }
}
impl From<Transition> for Block {
    fn from(t: Transition) -> Self {
        Self(Part::Transition(Box::new(t)))
    }
}
