//! Counts the frames a window paints and what a frame takes on the processor.

use gpui::{IntoElement, Styled as _, canvas};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

#[derive(Default)]
struct Count {
    since: Option<Instant>,
    /// When every frame was painted.
    frames: Vec<Instant>,
}

#[derive(Clone, Default)]
pub struct Counter(Rc<RefCell<Count>>);

impl Counter {
    pub fn start(&self) {
        *self.0.borrow_mut() = Count { since: Some(Instant::now()), frames: Vec::new() };
    }

    pub fn result(&self) -> String {
        let count = self.0.borrow();
        let Some(since) = count.since else { return String::new() };
        let mut gaps: Vec<f64> =
            count.frames.windows(2).map(|pair| (pair[1] - pair[0]).as_secs_f64() * 1000.0).collect();
        gaps.sort_by(f64::total_cmp);
        let at = |part: f64| gaps.get(((gaps.len().max(1) - 1) as f64 * part) as usize).copied().unwrap_or(0.0);
        format!(
            "{:.1} frames per second, {:.2} ms apart (median), {:.2} ms (99%), {:.2} ms (longest)",
            count.frames.len() as f64 / since.elapsed().as_secs_f64(),
            at(0.5),
            at(0.99),
            at(1.0)
        )
    }

    /// Draws nothing. It has to be in the window for its frames to be counted.
    pub fn element(&self) -> impl IntoElement + use<> {
        let count = self.0.clone();
        canvas(
            |_, _, _| {},
            move |_, (), _, _| {
                let mut count = count.borrow_mut();
                if count.since.is_some() {
                    count.frames.push(Instant::now());
                }
            },
        )
        .absolute()
    }
}
