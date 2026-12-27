//! Writes places in a film as people read them: `3:52`, or `1:03:52`.

use std::time::Duration;

/// `long` adds hours also where there are none, so that nothing moves in a long film.
pub(crate) fn clock(place: Duration, long: bool) -> String {
    let seconds = place.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if long || hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// Whether it lasts so long that hours are needed.
pub(crate) const fn is_long(duration: Duration) -> bool {
    duration.as_secs() >= 3600
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_come_only_where_there_are_some() {
        let write = |seconds, long| clock(Duration::from_secs(seconds), long);
        assert_eq!(write(0, false), "0:00");
        assert_eq!(write(232, false), "3:52");
        assert_eq!(write(232, true), "0:03:52");
        assert_eq!(write(3832, false), "1:03:52");
    }
}
