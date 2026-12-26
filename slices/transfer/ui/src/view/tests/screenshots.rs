//! Saves pictures of the cards; see `.agents/guides/testing.md`.

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::{px, size};
use onyx_core::{AbsPath, EntryName, NonEmpty};
use onyx_testkit::Tree;
use onyx_theme::{Appearance, Look};
use onyx_transfer::{Amount, Control, PrivateClipboard, Progress, Trash};
use onyx_ui::testing::save_screenshot_when;
use onyx_ui::{ActiveStrata as _, ToHsla as _};

use super::*;
use crate::notice::{Notice, Offer};

/// The cards on a plain background.
struct Page(Entity<TransferView>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.strata().palette();
        div()
            .size_full()
            .bg(palette.sheet.hsla())
            .text_color(palette.text.hsla())
            .child(self.0.clone())
    }
}

fn below(folder: &AbsPath, name: &str) -> AbsPath {
    folder.join(&EntryName::parse(name).unwrap())
}

/// What git says about a stash whose new files are there already.
fn much() -> String {
    let files = (1..40).map(|number| {
        format!("app/goodies/darkroom/part-{number}.tsx already exists, no checkout\n")
    });
    files.collect::<String>() + "error: could not restore untracked files from stash"
}

/// Two notices, and a job that is far from done.
fn fill(model: &mut TransferModel, folder: &AbsPath, cx: &mut Context<TransferModel>) {
    let trouble = Notice::trouble(
        "Not everything worked: moving 12 items to “Backup”",
        "“budget.ods”: permission was denied",
    );
    model.notify(trouble, cx);
    model.report("Could not put all changes back", much(), cx);
    let trash = Notice {
        title: "Moved “old notes.txt” to the trash".into(),
        lines: Vec::new(),
        trouble: false,
        offer: Some(Offer::Undo),
    };
    model.notify(trash, cx);

    // The job itself waits, and would say so.
    let request = Request::Copy {
        items: NonEmpty::one(below(folder, "holiday")),
        into: below(folder, "Camera"),
    };
    model.run(request, cx);
    let amount = |items, bytes| Amount { items, bytes };
    let job = &mut model.jobs[0];
    job.control.pause();
    job.control = Control::default();
    job.visible = true;
    job.progress = Some(Progress {
        done: amount(120, 3_400_000_000),
        total: amount(340, 8_100_000_000),
        counted: true,
        current: below(folder, "sunrise over the mountains.mkv"),
    });
}

#[test]
#[ignore = "writes files, and needs a graphics driver"]
fn save_screenshots_of_the_cards() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../.screenshots");
    for (name, appearance) in [
        ("cards-dark", Appearance::Dark),
        ("cards-light", Appearance::Light),
    ] {
        let tree = Tree::new(&["holiday = 1", "Camera/holiday = 2"]);
        let files = tree.path();
        let saved = save_screenshot_when(
            &PathBuf::from(folder).join(format!("{name}.png")),
            size(px(420.0), px(560.0)),
            Look::strata(appearance),
            |window, cx| {
                let trash = Trash::new(Some(below(&files, ".trash")));
                let model = cx.new(|cx| {
                    let clipboard = Arc::new(PrivateClipboard::default());
                    let mut model = TransferModel::new(clipboard, trash);
                    fill(&mut model, &files, cx);
                    model
                });
                Page(cx.new(|cx| TransferView::new(model, window, cx)))
            },
            |_, _| true,
        );
        saved.unwrap();
    }
}
