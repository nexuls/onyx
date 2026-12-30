//! [`Charts`]: the charts of the page, and what they show of a report.

use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, SharedString, px};
use jiff::civil::Date;
use onyx_git::{Day, Report};

use super::{Data, InsightPage, words};
use crate::chart::{Bar, Bars, Cell, Grid, Room};

/// So many weeks are in a calendar, if there is room for them.
const WEEKS: i32 = 53;

/// Each is a view of its own, so the pointer on one draws no other.
pub(super) struct Charts {
    pub(super) commits: Entity<Bars>,
    pub(super) lines: Entity<Bars>,
    pub(super) days: Entity<Grid>,
    pub(super) hours: Entity<Grid>,
    /// The same of one person.
    pub(super) own_commits: Entity<Bars>,
    pub(super) own_days: Entity<Grid>,
}

impl Charts {
    pub(super) fn new(cx: &mut Context<InsightPage>) -> Self {
        let rows = |places: &[usize]| {
            let name = |place: &usize| (*place, words::WEEKDAYS[*place].into());
            places.iter().map(name).collect::<Vec<_>>()
        };
        let mut days = || {
            let names = rows(&[0, 2, 4]);
            cx.new(|_| Grid::new("Days", Room::Square, 7).with_rows(names))
        };
        let (all_days, own_days) = (days(), days());
        let names = rows(&[0, 1, 2, 3, 4, 5, 6]);
        let hours = Grid::new("Hours of the week", Room::UpTo(px(28.0)), 7).with_rows(names);
        Self {
            commits: cx.new(|_| Bars::new("Commits", px(120.0))),
            lines: cx.new(|_| Bars::new("Lines added and removed", px(140.0))),
            days: all_days,
            hours: cx.new(|_| hours),
            own_commits: cx.new(|_| Bars::new("Commits", px(72.0))),
            own_days,
        }
    }

    pub(super) fn show(&self, data: &Data, cx: &mut Context<InsightPage>) {
        let report = &*data.report;
        show_commits(&self.commits, report, cx);
        show_lines(&self.lines, report, cx);
        show_days(&self.days, report, cx);
        show_hours(&self.hours, report, cx);
        if let Some(own) = &data.person {
            show_commits(&self.own_commits, own, cx);
            show_days(&self.own_days, own, cx);
        }
    }
}

fn ends(report: &Report) -> [SharedString; 2] {
    let last = report.timeline.buckets.len().saturating_sub(1);
    let (first, last) = (report.timeline.days(0).0, report.timeline.days(last).1);
    [words::day(first).into(), words::day(last).into()]
}

fn show_commits(chart: &Entity<Bars>, report: &Report, cx: &mut Context<InsightPage>) {
    let timeline = &report.timeline;
    let bars = timeline.buckets.iter().enumerate().map(|(place, bucket)| {
        let commits = words::count(bucket.commits as usize, "commit");
        Bar {
            up: bucket.commits.into(),
            down: 0,
            words: format!("{commits}, {}", words::part(timeline, place)).into(),
        }
    });
    let bars = bars.collect();
    let most = report.peak().map_or(0, |bucket| bucket.commits);
    let (first, last) = timeline.days(0);
    let length = match last.0 - first.0 + 1 {
        1 => "a day".to_owned(),
        7 => "a week".to_owned(),
        28 => "four weeks".to_owned(),
        91 => "a quarter".to_owned(),
        364 => "a year".to_owned(),
        days => format!("{} weeks", days / 7),
    };
    let most = words::number(most.into());
    let summary = format!("At most {most} in {length}").into();
    chart.update(cx, |chart, cx| chart.show(bars, summary, ends(report), cx));
}

fn show_lines(chart: &Entity<Bars>, report: &Report, cx: &mut Context<InsightPage>) {
    let timeline = &report.timeline;
    let bars = timeline.buckets.iter().enumerate().map(|(place, bucket)| {
        let lines = words::lines(bucket.lines);
        Bar {
            up: bucket.lines.added,
            down: bucket.lines.removed,
            words: format!("{lines}, {}", words::part(timeline, place)).into(),
        }
    });
    let bars = bars.collect();
    let summary = words::lines(report.totals.lines).into();
    chart.update(cx, |chart, cx| chart.show(bars, summary, ends(report), cx));
}

/// The last year by weeks, or if that was empty, the year up to the last commit. Days before
/// the time that is chosen have no cell.
fn show_days(chart: &Entity<Grid>, report: &Report, cx: &mut Context<InsightPage>) {
    let last = report.timeline.buckets.len().saturating_sub(1);
    let (begin, end) = (report.timeline.days(0).0, report.timeline.days(last).1);
    let mut first = first_week(end);
    let mut end = end;
    let latest = report.days.keys().next_back();
    if let Some(latest) = latest.filter(|latest| **latest < first) {
        (first, end) = (first_week(*latest), *latest);
    }
    let begin = report.scope.since.unwrap_or(begin).max(first);
    let mut columns = Vec::new();
    let mut cells = Vec::new();
    let mut month = None;
    let skipped = (begin.0 - first.0).div_euclid(7);
    for week in skipped..WEEKS {
        let start = first.plus(7 * week);
        let date = words::date(start);
        let this = date.map(Date::month);
        if this != month {
            month = this;
            let name = date.map(|date| date.strftime("%b").to_string());
            columns.extend(name.map(|name| (cells.len() / 7, name.into())));
        }
        let days = (0..7).map(|day| start.plus(day));
        cells.extend(days.map(|day| (begin <= day && day <= end).then(|| cell(report, day))));
    }
    let commits: u32 = report.days.range(begin..=end).map(|(_, count)| count).sum();
    let active = report.days.range(begin..=end).count();
    let (commits, active) = (
        words::count(commits as usize, "commit"),
        words::count(active, "day"),
    );
    let (begin, end) = (words::day(begin), words::day(end));
    let summary = format!("{commits} on {active} from {begin} to {end}");
    chart.update(cx, |chart, cx| {
        chart.show(cells, summary.into(), columns, cx);
    });
}

/// The Monday where a calendar begins that ends with this day.
fn first_week(end: Day) -> Day {
    let monday = end.plus(-i32::try_from(end.weekday()).unwrap_or_default());
    monday.plus(-7 * (WEEKS - 1))
}

fn cell(report: &Report, day: Day) -> Cell {
    let count = report.days.get(&day).copied().unwrap_or_default();
    let commits = words::count(count as usize, "commit");
    let weekday = words::WEEKDAYS[day.weekday()];
    Cell {
        count,
        words: format!("{commits}, {weekday} {}", words::day(day)).into(),
    }
}

fn show_hours(chart: &Entity<Grid>, report: &Report, cx: &mut Context<InsightPage>) {
    let cells = (0..24).flat_map(|hour| (0..7).map(move |weekday| (weekday, hour)));
    let cells = cells.map(|(weekday, hour)| {
        let count = report.hours[weekday][hour];
        let commits = words::count(count as usize, "commit");
        Some(Cell {
            count,
            words: format!("{commits}, {}", words::hour(weekday, hour)).into(),
        })
    });
    let cells = cells.collect();
    let busiest = report.busiest().map_or_else(
        || "No commits".into(),
        |(weekday, hour)| format!("Most on {}", words::hour(weekday, hour)),
    );
    chart.update(cx, |chart, cx| {
        chart.show(cells, busiest.into(), words::hours(), cx);
    });
}
