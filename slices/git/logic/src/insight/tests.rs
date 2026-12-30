//! Reads small repositories, and counts what was put into them.

use onyx_testkit::Repo;
use proptest::prelude::*;

use super::gathering::gather;
use super::record::Records;
use super::*;
use crate::{Git, Read, Repository};

fn repository(repo: &Repo) -> Repository {
    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let around = Repository::around(&repo.path(), &git, &onyx_jobs::Control::default());
    around.unwrap().unwrap()
}

fn tip(repo: &Repo) -> CommitId {
    CommitId::parse(repo.git(&["rev-parse", "HEAD"]).trim_ascii()).unwrap()
}

fn read(repo: &Repo) -> Insight {
    let control = onyx_jobs::Control::default();
    gather(&repository(repo), tip(repo), &control, &mut |_| ()).unwrap()
}

/// Commits everything as somebody, on a day in January 2026 at an hour.
fn commit(repo: &Repo, name: &str, day: u8, hour: u8, message: &str) {
    let email = format!("{}@example.invalid", name.to_lowercase());
    repo.git(&["add", "--all"]);
    let author = format!("--author={name} <{email}>");
    let date = format!("--date=2026-01-{day:02}T{hour:02}:00:00+0530");
    repo.git(&[
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        message,
        &author,
        &date,
    ]);
}

/// January 1, 2026.
const NEW_YEAR: Day = Day(20_454);

fn small() -> Repo {
    let repo = Repo::new();
    repo.write("main.rs", "one\ntwo\nthree\nfour\n");
    repo.write("Cargo.lock", "a\nb\nc\n");
    repo.write("picture", "\0\0");
    commit(&repo, "Ada", 1, 9, "First");
    repo.rename("main.rs", "sums.rs");
    commit(&repo, "Ada", 2, 9, "Rename it");
    repo.write("sums.rs", "one\n2\nthree\nfour\n");
    repo.write("read.md", "words\n");
    commit(&repo, "Grace", 3, 23, "Change it (#7)");
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.write("gone.py", "x\n");
    commit(&repo, "Linus", 5, 9, "Something");
    repo.git(&["checkout", "-q", "main"]);
    repo.git(&[
        "merge",
        "-q",
        "--no-ff",
        "-m",
        "Merge pull request #8 from x",
        "side",
    ]);
    repo.remove("gone.py");
    commit(&repo, "Ada", 6, 9, "Remove it");
    repo
}

#[test]
fn everything_is_counted_once() {
    let repo = small();
    let insight = read(&repo);
    assert_eq!(insight.tip(), &tip(&repo));
    let report = insight.report(Scope::default(), NEW_YEAR.plus(9));
    let totals = Totals {
        commits: 5,
        merges: 1,
        lines: Lines {
            added: 7,
            removed: 2,
        },
        files: 4,
        days: 5,
        streak: 3,
    };
    assert_eq!(report.totals, totals);
    assert_eq!(report.timeline.buckets.len(), 10);
    assert_eq!(report.timeline.days(0), (NEW_YEAR, NEW_YEAR));
    // The clock of the author, not that of Greenwich.
    assert_eq!(report.hours[5][23], 1);
    assert_eq!(report.half(), 1);
    let spoken = insight.languages().iter();
    let spoken: Vec<_> = spoken
        .map(|one| (one.language.name, one.files, one.lines))
        .collect();
    assert_eq!(spoken, [("Rust", 1, 4), ("Markdown", 1, 1)]);
}

#[test]
fn a_file_keeps_its_commits_when_it_gets_another_name() {
    let report = read(&small()).report(Scope::default(), NEW_YEAR.plus(9));
    let first = &report.hotspots[0];
    assert_eq!(
        (first.path.display(), first.commits, first.people),
        ("sums.rs".into(), 3, 2)
    );
    // What is gone cannot be opened.
    assert!(
        report
            .hotspots
            .iter()
            .all(|file| file.path.display() != "gone.py")
    );
}

#[test]
fn pull_requests_belong_to_who_wrote_them() {
    let insight = read(&small());
    let report = insight.report(Scope::default(), NEW_YEAR.plus(9));
    let mut requests: Vec<_> = report
        .contributions
        .iter()
        .map(|one| {
            (
                &*insight.people()[one.person].name,
                one.commits,
                one.pull_requests,
            )
        })
        .collect();
    requests.sort_unstable();
    assert_eq!(requests, [("Ada", 3, 0), ("Grace", 1, 1), ("Linus", 1, 1)]);
}

#[test]
fn a_scope_leaves_out_the_rest() {
    let insight = read(&small());
    let ada = insight.people().iter().position(|one| &*one.name == "Ada");
    let scope = Scope {
        since: Some(NEW_YEAR.plus(1)),
        person: ada,
    };
    let report = insight.report(scope, NEW_YEAR.plus(9));
    assert_eq!(report.totals.commits, 2);
    assert_eq!(report.contributions.len(), 1);
    assert_eq!(report.timeline.buckets.len(), 9);
    assert_eq!(report.busiest(), Some((1, 9)));
    let nothing = insight.report(
        Scope {
            since: Some(NEW_YEAR.plus(20)),
            person: None,
        },
        NEW_YEAR.plus(25),
    );
    assert_eq!((nothing.totals, nothing.half()), (Totals::default(), 0));
    assert_eq!(nothing.busiest(), None);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]
    #[test]
    fn pieces_may_end_anywhere(cuts in prop::collection::vec(1_usize..200, 1..40)) {
        static ANSWER: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(|| {
            let repo = small();
            let read = Read::Numbers(tip(&repo));
            repository(&repo).read(&read, &onyx_jobs::Control::default()).unwrap()
        });
        let mut whole = Records::default();
        whole.push(&ANSWER).unwrap();
        let mut records = Records::default();
        let mut rest = &ANSWER[..];
        for cut in cuts.iter().cycle() {
            if rest.is_empty() {
                break;
            }
            let (piece, after) = rest.split_at((*cut).min(rest.len()));
            records.push(piece).unwrap();
            rest = after;
        }
        let shown = |records: Records| {
            let records = records.finish().unwrap();
            format!("{:?}{:?}{:?}", records.entries, records.touches, records.files)
        };
        prop_assert_eq!(shown(records), shown(whole));
    }
}
