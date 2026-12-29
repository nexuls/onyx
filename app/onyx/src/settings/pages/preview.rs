//! The preview beside the files, small pictures, and documents.

use gpui_kit::App;
use onyx_editor::{MarkdownSide, WebPictures};
use onyx_preview::{Reach, Settings};

use super::Section;
use crate::settings::SettingsView;
use crate::settings::asking::button;
use crate::settings::choices::{Choices, Field, Shared, at, number_at};
use crate::settings::inputs::field;
use crate::settings::setting::Setting;
use crate::settings::signals;

pub(super) fn sections(view: &SettingsView, cx: &App) -> Vec<Section> {
    let all = Choices::<Settings, _>::of(Shared, cx);
    let texts = Choices::<onyx_editor::Settings, _>::of(Shared, cx);
    let thumbnails = [
        (Some(Reach::LocalDrives), "On this computer"),
        (Some(Reach::Everywhere), "Everywhere"),
        (None, "Never"),
    ];
    let sides = [
        (MarkdownSide::Page, "Page"),
        (MarkdownSide::Source, "Source"),
    ];
    let pictures = [
        (WebPictures::Ask, "Ask"),
        (WebPictures::Always, "Always"),
        (WebPictures::Never, "Never"),
    ];
    let panel = Field {
        get: |preview: &Settings| preview.panel.is_open(),
        set: |preview, open| {
            if open {
                preview.panel.open();
            } else {
                preview.panel.close();
            }
        },
    };
    let this = view.this.clone();
    vec![
        Section::new(
            "Beside the files",
            vec![
                all.switch("Show a preview beside the files", panel)
                    .words("panel pane"),
                all.switch("Open it when something is chosen", at!(comes_by_itself))
                    .about("Otherwise it opens only by hand.")
                    .words("automatic selection"),
            ],
        ),
        Section::new(
            "Small pictures",
            vec![
                all.one_of("Pictures instead of icons", thumbnails, at!(thumbnails))
                    .words("thumbnails"),
                all.steps(
                    "Largest file with a picture",
                    vec![1, 4, 16, 64, 128, 256, 512, 1024, 2048, 4096],
                    megabytes,
                    number_at!(largest),
                )
                .words("thumbnails limit size"),
            ],
        ),
        Section::new(
            "Documents and pages",
            vec![
                texts
                    .one_of("Open Markdown as", sides, at!(markdown))
                    .words("rendered text"),
                texts
                    .one_of(
                        "Pictures from the web in Markdown",
                        pictures,
                        at!(web_pictures),
                    )
                    .about("The server learns that somebody reads the page.")
                    .words("remote images privacy"),
                all.steps(
                    "Room for converted documents",
                    vec![0, 64, 128, 256, 512, 1024, 2048, 4096, 8192],
                    megabytes,
                    number_at!(documents),
                )
                .about("Office documents take long to convert, so their pages are kept.")
                .words("cache disk office"),
                Setting::new("Converted documents", move || {
                    button("Clear", move |_, cx| {
                        let _ = this.update(cx, SettingsView::clear_documents);
                    })
                })
                .words("cache delete empty"),
            ],
        ),
        remote_control(view, cx),
        signals::section(view, cx),
    ]
}

fn remote_control(view: &SettingsView, cx: &App) -> Section {
    let guests = Choices::<onyx_guests::Settings, _>::of(Shared, cx);
    let meeting = view.inputs.meeting.clone();
    let host = view.inputs.host.clone();
    Section::new(
        "Remote control of presentations",
        vec![
            guests
                .custom("Your name", at!(name), move |_, _| {
                    field(&host, "Your name")
                })
                .about("Your guests see it in the list of those who take part.")
                .words("share guests host speaker"),
            guests
                .custom("Meeting point", at!(meeting), move |_, _| {
                    field(&meeting, "Meeting point")
                })
                .about(
                    "Guests find you there, and get their page from it. Empty for the usual one.",
                )
                .words("share guests server address cloudflare link code"),
            guests
                .switch("Connect directly to guests", at!(is_direct))
                .about(
                    "Faster, but the guests you admit learn your IP address, and so does a \
                     speaker whose presentation you join.",
                )
                .words("share guests peer privacy network"),
            guests
                .switch("Guests see my notes", at!(shows_notes))
                .words("share speaker"),
        ],
    )
}

fn megabytes(count: u32) -> String {
    if count >= 1024 {
        format!("{} GB", count / 1024)
    } else {
        format!("{count} MB")
    }
}
