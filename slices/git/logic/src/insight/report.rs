//! [`Report`]: what is on a page about an insight, for some time and for one person or all.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};

use super::{Bucket, Day, Insight, Language, Lines, Timeline};
use crate::RepoPath;

/// More files are not told.
const HOTSPOTS: usize = 50;

/// What is counted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scope {
    /// The first day. `None` begins with the first commit.
    pub since: Option<Day>,
    /// Only what this one did, by the place among the [people](Insight::people).
    pub person: Option<usize>,
}

/// The large numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// Without merges, which are no work of their own.
    pub commits: usize,
    /// Commits that brought branches together.
    pub merges: usize,
    /// What the commits changed.
    pub lines: Lines,
    /// How many files they changed.
    pub files: usize,
    /// On how many days there was a commit.
    pub days: usize,
    /// The most days in a row with one.
    pub streak: usize,
}

/// What one person did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contribution {
    /// The place among the [people](Insight::people).
    pub person: usize,
    /// Without merges.
    pub commits: usize,
    /// What they changed.
    pub lines: Lines,
    /// How many pull requests of theirs were merged, as far as subjects say so.
    pub pull_requests: usize,
    /// The first and the last day with a commit.
    pub time: (Day, Day),
    /// Commits in each part of the timeline.
    pub pulse: Vec<u32>,
}

impl Contribution {
    fn none(person: usize, day: Day, parts: usize) -> Self {
        Self {
            person,
            commits: 0,
            lines: Lines::default(),
            pull_requests: 0,
            time: (day, day),
            pulse: vec![0; parts],
        }
    }
}

/// A file that is changed often.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hotspot {
    /// Where it is now.
    pub path: RepoPath,
    /// How many commits changed it.
    pub commits: usize,
    /// How many people did.
    pub people: usize,
    /// What they changed.
    pub lines: Lines,
}

/// A language that was worked in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Worked {
    /// Which one.
    pub language: Language,
    /// What changed in its files.
    pub lines: Lines,
    /// Who changed something, with the number of new lines. The most first.
    pub people: Vec<(usize, u64)>,
}

/// An insight in numbers.
#[derive(Clone, Debug)]
pub struct Report {
    /// What is counted.
    pub scope: Scope,
    /// The large numbers.
    pub totals: Totals,
    /// When it happened. It is the same for each person, so that they can be compared.
    pub timeline: Timeline,
    /// Who has a commit in it, the most commits first.
    pub contributions: Vec<Contribution>,
    /// Commits by weekday, beginning with Monday, and by hour.
    pub hours: [[u32; 24]; 7],
    /// Commits on each day that has one.
    pub days: BTreeMap<Day, u32>,
    /// The files that are there and were changed most often.
    pub hotspots: Vec<Hotspot>,
    /// The one with most changed lines first.
    pub languages: Vec<Worked>,
}

#[derive(Default)]
struct Changes {
    commits: usize,
    people: HashSet<usize>,
    lines: Lines,
}

impl Report {
    pub(super) fn new(insight: &Insight, scope: Scope, today: Day) -> Self {
        let first = insight.entries.iter().map(|entry| entry.day);
        // Day 0 is where broken clocks are.
        let first = first.filter(|day| day.0 > 0).min().unwrap_or(today);
        let timeline = Timeline::between(scope.since.unwrap_or(first), today);
        let mut report = Self {
            scope,
            totals: Totals::default(),
            hours: [[0; 24]; 7],
            days: BTreeMap::new(),
            contributions: Vec::new(),
            hotspots: Vec::new(),
            languages: Vec::new(),
            timeline,
        };
        let mut people = HashMap::new();
        let mut files: HashMap<usize, Changes> = HashMap::new();
        let mut languages: HashMap<Language, (Lines, HashMap<usize, u64>)> = HashMap::new();
        let is_wanted = |person| scope.person.is_none_or(|wanted| wanted == person);
        let since = scope.since.unwrap_or(Day(i32::MIN));
        for entry in insight.entries.iter().filter(|entry| entry.day >= since) {
            let person = entry.person;
            let bucket = report.timeline.place(entry.day);
            let count = report.timeline.buckets.len();
            let nothing = |person| Contribution::none(person, entry.day, count);
            if let Some(author) = entry.pull_request.filter(|author| is_wanted(*author)) {
                let author = people.entry(author).or_insert_with(|| nothing(author));
                author.pull_requests += 1;
            }
            if !is_wanted(person) {
                continue;
            }
            let contribution = people.entry(person).or_insert_with(|| nothing(person));
            let (from, to) = contribution.time;
            contribution.time = (from.min(entry.day), to.max(entry.day));
            if entry.is_merge {
                report.totals.merges += 1;
                continue;
            }
            contribution.commits += 1;
            contribution.pulse[bucket] += 1;
            for touch in &insight.touches[entry.touches.clone()] {
                contribution.lines += touch.lines;
                report.timeline.buckets[bucket].lines += touch.lines;
                report.totals.lines += touch.lines;
                let changes = files.entry(touch.file).or_default();
                changes.commits += 1;
                changes.people.insert(person);
                changes.lines += touch.lines;
                let language = insight.files[touch.file].language;
                let (lines, writers) = languages.entry(language).or_default();
                *lines += touch.lines;
                *writers.entry(person).or_default() += touch.lines.added;
            }
            report.totals.commits += 1;
            report.timeline.buckets[bucket].commits += 1;
            report.hours[entry.day.weekday()][usize::from(entry.hour)] += 1;
            *report.days.entry(entry.day).or_default() += 1;
        }
        report.totals.files = files.len();
        report.totals.days = report.days.len();
        report.totals.streak = streak(report.days.keys());
        report.contributions = people.into_values().collect();
        report
            .contributions
            .sort_by_key(|one| (Reverse((one.commits, one.lines.added)), one.person));
        report.hotspots = hotspots(insight, files);
        report.languages = worked(languages);
        report
    }

    /// The fewest people who together made half of the commits.
    #[must_use]
    pub fn half(&self) -> usize {
        let mut left = self.totals.commits.div_ceil(2);
        let commits = self.contributions.iter().map(|one| one.commits);
        commits
            .take_while(|commits| {
                let is_needed = left > 0;
                left = left.saturating_sub(*commits);
                is_needed
            })
            .count()
    }

    /// The hour of the week with most commits: its weekday and the hour.
    #[must_use]
    pub fn busiest(&self) -> Option<(usize, usize)> {
        let all = (0..7).flat_map(|day| (0..24).map(move |hour| (day, hour)));
        let busiest =
            all.max_by_key(|(day, hour)| (self.hours[*day][*hour], Reverse((*day, *hour))));
        busiest.filter(|(day, hour)| self.hours[*day][*hour] > 0)
    }

    /// The part of the timeline that is drawn highest, by commits.
    #[must_use]
    pub fn peak(&self) -> Option<&Bucket> {
        self.timeline.buckets.iter().max_by_key(|one| one.commits)
    }
}

fn streak<'a>(days: impl Iterator<Item = &'a Day>) -> usize {
    let (mut longest, mut current, mut last) = (0, 0, None);
    for day in days {
        current = if last == Some(day.plus(-1)) {
            current + 1
        } else {
            1
        };
        longest = longest.max(current);
        last = Some(*day);
    }
    longest
}

fn hotspots(insight: &Insight, files: HashMap<usize, Changes>) -> Vec<Hotspot> {
    let mut files: Vec<_> = files
        .into_iter()
        .filter(|(file, _)| insight.files[*file].is_there)
        .collect();
    files.sort_by_key(|(file, changes)| {
        let lines = changes.lines.added + changes.lines.removed;
        (Reverse((changes.commits, lines)), *file)
    });
    files.truncate(HOTSPOTS);
    let files = files.into_iter().map(|(file, changes)| Hotspot {
        path: insight.files[file].path.clone(),
        commits: changes.commits,
        people: changes.people.len(),
        lines: changes.lines,
    });
    files.collect()
}

fn worked(languages: HashMap<Language, (Lines, HashMap<usize, u64>)>) -> Vec<Worked> {
    let languages = languages.into_iter().map(|(language, (lines, people))| {
        let mut people: Vec<_> = people.into_iter().collect();
        people.sort_by_key(|(person, lines)| (Reverse(*lines), *person));
        Worked {
            language,
            lines,
            people,
        }
    });
    let mut languages: Vec<_> = languages.collect();
    languages.sort_by_key(|one| {
        let is_other = one.language == Language::OTHER;
        (
            is_other,
            Reverse(one.lines.added + one.lines.removed),
            one.language.name,
        )
    });
    languages
}
