//! Reads what needs no helper: the beginning of a text, what is in a folder, and else bytes.

use gpui_kit::{Context, Task};
use onyx_core::{AbsPath, Category};
use onyx_preview::{Control, Event, Glance, TableSource, glance};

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
            // Only the content has told, and something else has to read these.
            if let Ok(Event::Finished(found)) = &found {
                let is_read =
                    view.update(cx, |view: &mut Self, cx| view.read_found(found, &file, cx));
                if is_read.unwrap_or(true) {
                    return;
                }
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
                Ok(Event::Finished(
                    Glance::Picture
                    | Glance::Document
                    | Glance::Office(_)
                    | Glance::Table(_)
                    | Glance::Prose(_),
                ))
                | Err(_) => icon(None),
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

    /// Goes on with a file that needs more than a look. Says whether it is one.
    fn read_found(&mut self, found: &Glance, file: &AbsPath, cx: &mut Context<Self>) -> bool {
        let file = file.clone();
        let answer = match found {
            Glance::Table(TableSource::Book(pages)) | Glance::Prose(pages)
                if self.is_wanted_as_pages(&file) =>
            {
                return self.read_found(&Glance::Office(*pages), &file, cx);
            }
            Glance::Table(source) => Self::read_table(file, *source, cx),
            Glance::Prose(pages) => Self::read_prose(file, *pages, cx),
            Glance::Picture => self.read_picture(file, cx),
            Glance::Document => self.read_document(file, cx),
            Glance::Office(pages) if self.has_pages_of(&file, *pages, cx) => {
                self.read_document(file, cx)
            }
            Glance::Office(pages) => {
                self.show_office(file, *pages, cx);
                return true;
            }
            Glance::Text(_) | Glance::Folder(_) | Glance::Nothing => return false,
        };
        if let Some(coming) = &mut self.coming {
            coming.reading = Some(answer);
        }
        true
    }
}
