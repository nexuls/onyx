//! Repositories, and how changes are shown.

use gpui_kit::App;
use onyx_git::{Columns, Fetching, Looks};

use super::Section;
use crate::settings::SettingsView;
use crate::settings::asking::button;
use crate::settings::choices::{Choices, Shared, at, number_at};
use crate::settings::setting::Setting;

pub(super) fn sections(view: &SettingsView, cx: &App) -> Vec<Section> {
    let all = Choices::<Looks, _>::of(Shared, cx);
    let columns = [
        (Columns::One, "Below each other"),
        (Columns::Two, "Side by side"),
    ];
    let fetching = [
        (Fetching::Never, "Never"),
        (Fetching::Often, "5 minutes"),
        (Fetching::Sometimes, "15 minutes"),
        (Fetching::Rarely, "30 minutes"),
    ];
    let mut sections = vec![
        Section::new(
            "Folders",
            vec![
                all.switch("Mark what has changed", at!(marks))
                    .about("Letters and colours beside the names of files.")
                    .words("status listing"),
                all.one_of("Ask servers for news every", fetching, at!(fetching))
                    .about("Only repositories that are open. Nothing is merged.")
                    .words("fetch automatic remote"),
            ],
        ),
        Section::new(
            "People",
            vec![
                all.switch("Show pictures of authors", at!(profiles))
                    .about(
                        "Asks GitHub or GitLab, if the repository comes from there. They get \
                         the addresses that are written in its commits.",
                    )
                    .words("profile avatar insight internet privacy contributors"),
            ],
        ),
        Section::new(
            "Changes",
            vec![
                all.one_of("Old and new lines", columns, at!(columns))
                    .words("diff layout columns split unified"),
                all.steps(
                    "Width of a tab",
                    (1..=8).collect(),
                    |width: u32| width.to_string(),
                    number_at!(tab),
                )
                .words("diff indentation"),
                all.switch("Wrap long lines in changes", at!(wraps))
                    .words("diff"),
            ],
        ),
    ];
    let trusted = view.repositories.read(cx).known().trusted();
    let trusted = trusted.map(|root| {
        let (root, all) = (root.clone(), view.repositories.clone());
        Setting::new(root.as_path().display().to_string(), move || {
            button("Take back", move |_, cx| {
                all.update(cx, |all, cx| all.distrust(&root, cx));
            })
        })
    });
    let trusted: Vec<_> = trusted.collect();
    if !trusted.is_empty() {
        sections.push(
            Section::new("Trusted repositories", trusted)
                .about("Programs that these name may run. You allowed that when it was needed."),
        );
    }
    sections
}
