//! Reads what needs no helper: the beginning of a text, what is in a folder, and else bytes.

use gpui_kit::{Context, Task};
use onyx_core::{AbsPath, Category};
use onyx_preview::{Control, Event, Glance, glance};

use super::{GlanceView, Shown, icon};

impl GlanceView {
    pub(super) fn read_beginning(
        path: AbsPath,
        category: Category,
        cx: &Context<Self>,
    ) -> (Control, Task<()>) {
        let icon = icon(&path, category);
        let file = path.clone();
        let job = glance(path, category);
        let events = job.events;
        let answer = cx.spawn(async move |view, cx| {
            let found = events.recv().await;
            // Only the content has told, and a helper has to read these.
            if let Ok(Event::Finished(found @ (Glance::Picture | Glance::Document))) = &found {
                let is_picture = *found == Glance::Picture;
                let _ = view.update(cx, |view: &mut Self, cx| {
                    let answer = if is_picture {
                        view.read_picture(file, cx)
                    } else {
                        view.read_document(file, cx)
                    };
                    if let Some(coming) = &mut view.coming {
                        coming.reading = Some(answer);
                    }
                });
                return;
            }
            let is_strange = category == Category::Other;
            if is_strange && matches!(found, Ok(Event::Finished(Glance::Nothing))) {
                // Nobody knows more about it, so this is the best that there is.
                let _ = view.update(cx, |view: &mut Self, cx| {
                    view.coming = None;
                    let is_there = matches!(&view.shown, Shown::Bytes(bytes)
                        if *bytes.read(cx).path() == file);
                    if !is_there {
                        view.show_bytes(file, cx);
                    }
                });
                return;
            }
            let shown = match found {
                Ok(Event::Finished(Glance::Text(beginning))) => Shown::Text(beginning.text.into()),
                Ok(Event::Finished(Glance::Folder(summary))) => Shown::Folder(summary),
                Ok(Event::Finished(Glance::Picture | Glance::Document)) | Err(_) => icon(None),
                Ok(Event::Finished(Glance::Nothing)) => {
                    let mut shown = icon(Some("Files of this type have no preview.".into()));
                    if let Shown::Icon { bytes, .. } = &mut shown
                        && category != Category::Folder
                    {
                        *bytes = Some(file);
                    }
                    shown
                }
                Ok(Event::Asked(question)) => match question.about {},
            };
            let _ = view.update(cx, |view: &mut Self, cx| view.settle(shown, cx));
        });
        (job.control, answer)
    }
}
