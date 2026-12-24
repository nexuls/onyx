//! Numbers and dates in words: how far a job is, and what is known of a file.

use std::time::{Duration, SystemTime};

use jiff::ZonedDateTime;
use jiff::tz::TimeZone;
use onyx_core::ByteSize;
use onyx_transfer::{Pace, Progress, Side};

/// How far a job is: "3.0 MB of 12.0 MB, 1.0 MB each second, 9 seconds left".
pub(crate) fn progress(progress: Option<&Progress>, pace: &Pace) -> String {
    let Some(progress) = progress.filter(|progress| progress.counted) else {
        return match progress {
            Some(progress) => format!("Looking at {} items", progress.total.items),
            None => "Starting".into(),
        };
    };
    let (done, total) = (progress.done, progress.total);
    if total.bytes == 0 {
        return format!("{} of {} items", done.items, total.items);
    }
    let size = |bytes| ByteSize::new(bytes).to_string();
    // A file may have grown since it was counted.
    let mut words = format!(
        "{} of {}",
        size(done.bytes.min(total.bytes)),
        size(total.bytes)
    );
    if let Some(speed) = pace.speed() {
        words = format!("{words}, {} each second", size(speed));
    }
    if let Some(left) = pace.time_for(total.bytes.saturating_sub(done.bytes)) {
        words = format!("{words}, {} left", rough(left));
    }
    words
}

/// A length of time, as exact as a guess can be.
fn rough(time: Duration) -> String {
    let seconds = time.as_secs().max(1);
    let (count, unit) = match seconds {
        0..60 => (seconds, "second"),
        60..5400 => (seconds.div_ceil(60), "minute"),
        _ => (seconds.div_ceil(3600), "hour"),
    };
    let ending = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{ending}")
}

/// What helps to tell two files with the same name apart.
pub(crate) fn side(side: &Side) -> String {
    let what = if side.folder {
        "Folder".to_owned()
    } else {
        ByteSize::new(side.size).to_string()
    };
    match side.modified.and_then(date) {
        Some(date) => format!("{what}, changed {date}"),
        None => what,
    }
}

fn date(time: SystemTime) -> Option<String> {
    // Broken clocks and disks can hold dates that no calendar reaches.
    let time = ZonedDateTime::try_from(time).ok()?;
    let time = time.with_time_zone(TimeZone::system());
    Some(time.strftime("%-d %b %Y, %H:%M:%S").to_string())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use onyx_core::AbsPath;
    use onyx_transfer::Amount;

    use super::*;

    #[test]
    fn a_job_says_how_far_it_is() {
        let amount = |items, bytes| Amount { items, bytes };
        let mut now = Progress {
            done: amount(0, 0),
            total: amount(7, 0),
            counted: false,
            current: AbsPath::parse(std::env::temp_dir()).unwrap(),
        };
        let mut pace = Pace::default();
        assert_eq!(progress(None, &pace), "Starting");
        assert_eq!(progress(Some(&now), &pace), "Looking at 7 items");
        now.counted = true;
        now.done.items = 2;
        assert_eq!(progress(Some(&now), &pace), "2 of 7 items");
        now.total.bytes = 12_000;
        now.done.bytes = 3_000;
        let start = Instant::now();
        pace.note(start, 0);
        pace.note(start + Duration::from_secs(3), 3_000);
        assert_eq!(
            progress(Some(&now), &pace),
            "3.0 KB of 12.0 KB, 1.0 KB each second, 9 seconds left"
        );
    }

    #[test]
    fn long_times_are_not_exact() {
        let rough = |seconds| rough(Duration::from_secs(seconds));
        assert_eq!(rough(0), "1 second");
        assert_eq!(rough(60), "1 minute");
        assert_eq!(rough(61), "2 minutes");
        assert_eq!(rough(7200), "2 hours");
    }
}
