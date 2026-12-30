//! [`Looks`]: how git is shown, and its JSON form.

use std::time::Duration;

use onyx_core::Within;

use crate::Columns;

/// How often servers are asked for news by themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fetching {
    /// Only when the user asks.
    #[default]
    Never,
    /// Every five minutes.
    Often,
    /// Every quarter of an hour.
    Sometimes,
    /// Every half hour.
    Rarely,
}

impl Fetching {
    /// The time between two times.
    #[must_use]
    pub const fn every(self) -> Option<Duration> {
        let minutes = match self {
            Self::Never => return None,
            Self::Often => 5,
            Self::Sometimes => 15,
            Self::Rarely => 30,
        };
        Some(Duration::from_secs(minutes * 60))
    }
}

onyx_fs::words!(Fetching {
    Fetching::Never => "never",
    Fetching::Often => "5 minutes",
    Fetching::Sometimes => "15 minutes",
    Fetching::Rarely => "30 minutes",
});

onyx_fs::words!(Columns {
    Columns::One => "one",
    Columns::Two => "two",
});

onyx_fs::stored! {
    /// The choices of the user about how git looks. They hold for all repositories.
    pub struct Looks in "git.json", "The settings of git" {
        /// How the lines of a diff are laid out.
        columns: Columns = Columns::One, "columns";
        /// How wide the list of changes or commits is in a tab, in pixels. Subjects can still
        /// be told apart, and the files need room as well.
        panel: Within<220, 640> = Within::nearest(320), "panel";
        /// Whether files in folders have marks that say what git knows of them.
        marks: bool = true, "marks";
        /// Tabs in a diff go on to the next multiple of this.
        tab: Within<1, 8> = Within::nearest(4), "tab";
        /// Whether long lines of a diff are broken.
        wraps: bool = false, "wrap";
        /// How often servers are asked for news by themselves.
        fetching: Fetching = Fetching::Never, "fetch";
        /// Whether the site of a repository is asked for the pictures of its people.
        profiles: bool = true, "profiles";
    }
}

impl Looks {
    /// Follows the pointer that drags the edge of the list.
    pub fn drag_panel(&mut self, width: f32) {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "less than nothing becomes nothing, and the limits come after"
        )]
        let width = width.round() as u32;
        self.panel = Within::nearest(width);
    }
}

#[cfg(test)]
mod tests {
    use onyx_fs::Stored as _;

    use super::*;

    #[test]
    fn choices_come_back_and_stay_within_limits() {
        for columns in [Columns::One, Columns::Two] {
            for (width, wanted) in [(-9.0, 220), (333.3, 333), (9000.0, 640)] {
                let mut looks = Looks {
                    columns,
                    ..Looks::default()
                };
                looks.drag_panel(width);
                assert_eq!(looks.panel.get(), wanted);
                assert_eq!(Looks::parse(&looks.to_text()), (looks, true));
            }
        }
        let (looks, understood) = Looks::parse(r#"{"version": 1, "columns": 3, "panel": 300}"#);
        assert_eq!((looks.columns, looks.panel.get()), (Columns::One, 300));
        assert!(!understood);
    }
}
