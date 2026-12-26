//! Adds up the size of folders beside the dialog (BRW-13).

use std::convert::Infallible;

use onyx_core::{AbsPath, NonEmpty};
use onyx_fs::Measured;
use onyx_jobs::Job;

/// Tells the sum so far, and all of it at the end. `None` if it was cancelled.
pub type MeasureJob = Job<Measured, Infallible, Infallible, Option<Measured>>;

/// Begins to add up. Cancel the job when nobody looks at it any more.
#[must_use]
pub fn measure(items: NonEmpty<AbsPath>) -> MeasureJob {
    Job::start("onyx-measure", move |worker| {
        onyx_fs::measure(items.iter(), |sum| {
            worker.report(*sum);
            worker.go_on()
        })
    })
}
