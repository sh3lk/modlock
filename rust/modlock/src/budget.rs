//! budget tracks the time the host gave the current frame, so long work can
//! yield before the server skips the mod's next frames.

use std::cell::Cell;
use std::time::{Duration, Instant};

thread_local! {
    /// DEADLINE is when the current frame's budget runs out, or None when the
    /// host gave the frame no budget.
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };

    /// RESUME is called at the end of each frame once a mod has started a task.
    static RESUME: Cell<Option<fn()>> = const { Cell::new(None) };
}

/// late reports whether the current frame has spent the time the host budgeted
/// for it. It returns false when the host gave the frame no budget.
pub fn late() -> bool {
    DEADLINE.with(|deadline| deadline.get().is_some_and(|limit| Instant::now() > limit))
}

/// begin_frame records the deadline of a frame whose budget is
/// budget_microseconds, or clears it when the host gave no budget.
pub(crate) fn begin_frame(budget_microseconds: u32) {
    let limit = (budget_microseconds != 0)
        .then(|| Instant::now() + Duration::from_micros(u64::from(budget_microseconds)));
    DEADLINE.with(|deadline| deadline.set(limit));
}

/// end_frame runs the end-of-frame task hook, if any mod code registered one.
pub(crate) fn end_frame() {
    if let Some(resume) = RESUME.with(Cell::get) {
        resume();
    }
}

/// on_end_frame registers hook to run at the end of every frame.
pub(crate) fn on_end_frame(hook: fn()) {
    RESUME.with(|resume| resume.set(Some(hook)));
}
