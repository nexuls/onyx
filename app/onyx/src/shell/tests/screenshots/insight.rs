//! Pictures of the insight of a repository. Its people exist nowhere, so they have letters.

use std::time::{SystemTime, UNIX_EPOCH};

use onyx_git_ui::InsightPart;
use onyx_testkit::Repo;

use super::*;
use crate::tab::TabView;

const PEOPLE: [&str; 9] = [
    "Ada Lovelace",
    "Grace Hopper",
    "Ada Lovelace",
    "Linus T.",
    "Ada Lovelace",
    "Margaret Hamilton",
    "Grace Hopper",
    "Ada Lovelace",
    "dependabot[bot]",
];
const FILES: [&str; 7] = [
    "src/main.rs",
    "src/sums/add.rs",
    "web/page.ts",
    "README.md",
    "scripts/build.py",
    "web/look.css",
    "settings.json",
];

/// A year of work, with quiet weeks and busy ones.
fn repo() -> Repo {
    let repo = Repo::new();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let now = i64::try_from(now).unwrap();
    let mut texts = [0_usize; FILES.len()];
    for count in 0..150_usize {
        // Neither regular nor different each time.
        let mixed = (count + 1).wrapping_mul(0x9E37_79B9) % 1_000_003;
        let file = [0, 0, 1, 1, 2, 2, 3, 4, 5, 6][mixed % 10];
        texts[file] = match count % 4 {
            3 => texts[file] / 2,
            _ => texts[file] + 1 + mixed % 23,
        };
        let lines: Vec<_> = (0..texts[file]).map(|line| format!("{line}\n")).collect();
        repo.write(FILES[file], &lines.concat());
        repo.git(&["add", "--all"]);
        let person = PEOPLE[mixed % PEOPLE.len()];
        let email = person.to_lowercase().replace([' ', '[', ']'], "");
        let author = format!("--author={person} <{email}@example.invalid>");
        let days = i64::try_from((150 - count) * (150 - count) / 60 + mixed % 5).unwrap();
        let date = now - days * 24 * 3600 + i64::try_from(mixed % 9).unwrap() * 3600;
        let date = format!("--date={date} +0100");
        let subject = format!("Work on {} (#{count})", FILES[file]);
        repo.git(&[
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            &subject,
            &author,
            &date,
        ]);
    }
    repo
}

fn is_ready(shell: &Shell, cx: &App) -> bool {
    let tab = shell.files.read(cx).current(cx).read(cx);
    matches!(tab, TabView::Insight(page) if page.read(cx).is_settled(cx))
}

fn save(name: &str, look: Appearance, part: InsightPart, width: f32, in_geode: bool) {
    let repo = repo();
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        let root = repo.path();
        if in_geode {
            shell.enter_geode(&root, window, cx);
        }
        shell.with_files(window, cx, |files, window, cx| {
            files.show_insight(root, window, cx);
        });
        if let TabView::Insight(page) = shell.files.read(cx).current(cx).read(cx) {
            let page = page.clone();
            page.update(cx, |page, cx| page.show(part, cx));
        }
    };
    let size = size(px(width), px(860.0));
    save_when(name, size, look, &repo.path(), prepare, is_ready, |_, _| {});
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_an_insight() {
    use InsightPart::{Activity, Contributors, Languages, Overview};
    for (name, part) in [
        ("overview", Overview),
        ("contributors", Contributors),
        ("languages", Languages),
        ("activity", Activity),
    ] {
        let name = format!("git-insight-{name}-dark");
        save(&name, Appearance::Dark, part, 1200.0, false);
    }
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_light_screenshots_of_an_insight() {
    let light = Appearance::Light;
    save(
        "git-insight-overview-light",
        light,
        InsightPart::Overview,
        1200.0,
        false,
    );
    save(
        "git-insight-contributors-light",
        light,
        InsightPart::Contributors,
        1200.0,
        false,
    );
    save(
        "git-insight-languages-light",
        light,
        InsightPart::Languages,
        1200.0,
        false,
    );
    save(
        "git-insight-geode-light",
        light,
        InsightPart::Activity,
        900.0,
        true,
    );
}
