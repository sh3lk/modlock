//! tasks spreads long work across frames against the host's frame budget. A
//! task starts at the end of the next frame, runs until the frame's budget
//! runs out or it waits for the next frame, and yields so gameplay events
//! between frames run without delay.

use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use crate::budget;

/// Start constructs a task's future when the task begins on its first frame.
type Start = Box<dyn FnOnce(Task) -> Pin<Box<dyn Future<Output = ()>>>>;

/// Step is a task waiting to start or resume on the next frame.
enum Step {
    Start(Start),
    Running(Pin<Box<dyn Future<Output = ()>>>),
}

/// Entry holds one unfinished task in the waiting queue.
struct Entry {
    task: Task,
    step: Step,
}

thread_local! {
    /// WAITING holds tasks queued to start or resume at the end of the next
    /// frame, in FIFO order.
    static WAITING: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) };
}

/// Task is a handle to a paced task started with [`task`].
#[derive(Clone)]
pub struct Task {
    finished: Rc<Cell<bool>>,
    cancelled: Rc<Cell<bool>>,
}

impl Task {
    /// finished reports whether the task has completed or was cancelled and
    /// unwound.
    pub fn finished(&self) -> bool {
        self.finished.get()
    }

    /// cancel asks the task to stop. It takes effect before the task starts or
    /// at its next [`pace`](Self::pace) or [`frame`](Self::frame), dropping the
    /// task's future so its values unwind.
    pub fn cancel(&self) {
        self.cancelled.set(true);
    }

    /// pace returns immediately while the current frame still has budget, and
    /// waits for the next frame once the frame is late or the task was
    /// cancelled.
    pub fn pace(&self) -> Pace {
        Pace {
            cancelled: self.cancelled.clone(),
            yielded: false,
        }
    }

    /// frame waits for the next frame even when the current frame still has
    /// budget.
    pub fn frame(&self) -> Frame {
        Frame { yielded: false }
    }
}

/// Pace is the future returned by [`Task::pace`].
pub struct Pace {
    cancelled: Rc<Cell<bool>>,
    yielded: bool,
}

impl Future for Pace {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
        if self.yielded {
            return Poll::Ready(());
        }
        if self.cancelled.get() || budget::late() {
            self.yielded = true;
            return Poll::Pending;
        }
        Poll::Ready(())
    }
}

/// Frame is the future returned by [`Task::frame`].
pub struct Frame {
    yielded: bool,
}

impl Future for Frame {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<()> {
        if self.yielded {
            return Poll::Ready(());
        }
        self.yielded = true;
        Poll::Pending
    }
}

/// task starts an async computation that paces itself against the frame
/// budget. The closure runs on the next frame, after the frame handlers; if
/// cancelled before then, it never runs.
pub fn task<F>(run: impl FnOnce(Task) -> F + 'static) -> Task
where
    F: Future<Output = ()> + 'static,
{
    budget::on_end_frame(resume_tasks);
    let handle = Task {
        finished: Rc::new(Cell::new(false)),
        cancelled: Rc::new(Cell::new(false)),
    };
    let entry = Entry {
        task: handle.clone(),
        step: Step::Start(Box::new(move |t| Box::pin(run(t)))),
    };
    WAITING.with(|waiting| waiting.borrow_mut().push(entry));
    handle
}

/// resume_tasks resumes every task waiting for this frame, in FIFO order. Each
/// active task runs at least one step before checking the budget so a costly
/// task cannot starve those queued behind it.
fn resume_tasks() {
    let batch = WAITING.with(|waiting| std::mem::take(&mut *waiting.borrow_mut()));
    if batch.is_empty() {
        return;
    }
    let mut cx = Context::from_waker(Waker::noop());
    for entry in batch {
        if entry.task.cancelled.get() {
            // Dropping entry.step runs the future's destructors without
            // stepping it further.
            drop(entry.step);
            entry.task.finished.set(true);
            continue;
        }
        let mut future = match entry.step {
            Step::Start(start) => start(entry.task.clone()),
            Step::Running(future) => future,
        };
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(()) => {
                drop(future);
                entry.task.finished.set(true);
            }
            Poll::Pending => {
                if entry.task.cancelled.get() {
                    drop(future);
                    entry.task.finished.set(true);
                } else {
                    WAITING.with(|waiting| {
                        waiting.borrow_mut().push(Entry {
                            task: entry.task,
                            step: Step::Running(future),
                        });
                    });
                }
            }
        }
    }
}
