//! [`FolderSize`]: the size of folders, which grows while it is added up.

use gpui_kit::{Context, Task};
use onyx_core::{AbsPath, NonEmpty};
use onyx_properties::{Control, Event, Measured, measure};

/// Ends its job when the dialog closes.
pub(super) struct FolderSize {
    pub(super) measured: Measured,
    pub(super) done: bool,
    control: Control,
    _follow: Task<()>,
}

impl FolderSize {
    pub(super) fn new(items: NonEmpty<AbsPath>, cx: &mut Context<Self>) -> Self {
        let job = measure(items);
        let (progress, events) = (job.progress, job.events);
        let follow = cx.spawn(async move |size, cx| {
            // Ends when the job does.
            while let Ok(measured) = progress.recv().await {
                let told = size.update(cx, |size, cx| {
                    size.measured = measured;
                    cx.notify();
                });
                if told.is_err() {
                    return;
                }
            }
            if let Ok(Event::Finished(Some(measured))) = events.recv().await {
                let _ = size.update(cx, |size, cx| {
                    (size.measured, size.done) = (measured, true);
                    cx.notify();
                });
            }
        });
        Self {
            measured: Measured::default(),
            done: false,
            control: job.control,
            _follow: follow,
        }
    }
}

impl Drop for FolderSize {
    fn drop(&mut self) {
        self.control.cancel();
    }
}
