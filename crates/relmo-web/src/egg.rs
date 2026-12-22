//! A surprise for people who cannot decide, taken over from ELMO.

use dioxus::prelude::*;

use crate::browser;

/// How often the mouse has to enter or leave.
const PASSES: u32 = 30;
/// Milliseconds after which the counting starts again.
const PATIENCE: f64 = 1000.0;

#[derive(Clone, Copy, PartialEq)]
pub struct Egg {
    passes: Signal<u32>,
    last: Signal<f64>,
}

pub fn use_egg() -> Egg {
    Egg {
        passes: use_signal(|| 0),
        last: use_signal(|| 0.0),
    }
}

impl Egg {
    pub fn pass(mut self) {
        let now = browser::now();
        let is_quick = now - *self.last.peek() < PATIENCE;
        let passes = if is_quick { *self.passes.peek() + 1 } else { 1 };
        self.last.set(now);
        self.passes.set(passes % PASSES);
        if passes == PASSES {
            let _ = browser::window().open_with_url_and_target_and_features(
                "help/egg.html",
                "Egg",
                "width=650,height=450",
            );
        }
    }
}
