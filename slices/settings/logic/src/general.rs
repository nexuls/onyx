//! [`General`]: how Onyx starts, writes and moves, and its JSON form.

use onyx_core::{AbsPath, Clock, DateStyle, Units, Wording};

use crate::Toolbar;

/// What is open after the start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Start {
    /// The tabs of the last time.
    #[default]
    LastSession,
    /// The home folder.
    Home,
    /// Another one, see [`General::start_folder`].
    Folder,
}

onyx_fs::words!(Start {
    Start::LastSession => "last session",
    Start::Home => "home",
    Start::Folder => "folder",
});

/// What a new tab shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NewTab {
    /// The folder of the tab in front.
    #[default]
    SameFolder,
    /// The home folder.
    Home,
    /// Another one, see [`General::new_tab_folder`].
    Folder,
}

onyx_fs::words!(NewTab {
    NewTab::SameFolder => "same folder",
    NewTab::Home => "home",
    NewTab::Folder => "folder",
});

/// Whether things slide and fade.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Motion {
    /// As the desktop says.
    #[default]
    System,
    /// Always.
    On,
    /// Never.
    Off,
}

onyx_fs::words!(Motion {
    Motion::System => "system",
    Motion::On => "on",
    Motion::Off => "off",
});

onyx_fs::stored! {
    /// The choices of the user about Onyx as a whole.
    pub struct General in "general.json", "The general settings" {
        /// What is open after the start.
        start: Start = Start::LastSession, "start";
        /// The folder for [`Start::Folder`]. Home without one.
        start_folder: Option<AbsPath> = None, "start folder";
        /// What a new tab shows.
        new_tab: NewTab = NewTab::SameFolder, "new tab";
        /// The folder for [`NewTab::Folder`]. Home without one.
        new_tab_folder: Option<AbsPath> = None, "new tab folder";
        /// How dates are written.
        dates: DateStyle = DateStyle::InWords, "dates";
        /// How times are written.
        clock: Clock = Clock::Whole, "clock";
        /// How sizes are written.
        units: Units = Units::Decimal, "units";
        /// Whether things slide and fade.
        motion: Motion = Motion::System, "motion";
        /// Whether the mouse wheel moves smoothly.
        smooth_wheel: bool = true, "smooth scrolling";
        /// Whether more is written to the log.
        detailed_log: bool = false, "detailed log";
        /// Whether panes have a line at the bottom.
        status_bars: bool = true, "status bars";
        /// Whether the sidebar tells at the bottom what is running.
        foot_activity: bool = true, "sidebar activity";
        /// Whether it tells there how much room is left.
        foot_space: bool = true, "sidebar free space";
        /// The buttons there while all files are browsed.
        onyx_tools: Toolbar = Toolbar::of_onyx(), "sidebar buttons in Onyx";
        /// Whether Geode has the same.
        same_tools: bool = true, "same sidebar buttons in Geode";
        /// The buttons there in Geode, if it has its own.
        geode_tools: Toolbar = Toolbar::of_geode(), "sidebar buttons in Geode";
    }
}

impl General {
    /// The buttons that Geode shows.
    #[must_use]
    pub const fn tools_in_geode(&self) -> &Toolbar {
        if self.same_tools {
            &self.onyx_tools
        } else {
            &self.geode_tools
        }
    }

    /// How dates, times and sizes are written.
    #[must_use]
    pub const fn wording(&self) -> Wording {
        Wording {
            dates: self.dates,
            clock: self.clock,
            units: self.units,
        }
    }

    /// The folder to start in. `None` goes on with the last session.
    #[must_use]
    pub fn start_in<'a>(&'a self, home: &'a AbsPath) -> Option<&'a AbsPath> {
        match self.start {
            Start::LastSession => None,
            Start::Home => Some(home),
            Start::Folder => Some(self.start_folder.as_ref().unwrap_or(home)),
        }
    }

    /// The folder for a new tab. `None` takes that of the tab in front.
    #[must_use]
    pub fn new_tab_in<'a>(&'a self, home: Option<&'a AbsPath>) -> Option<&'a AbsPath> {
        match self.new_tab {
            NewTab::SameFolder => None,
            NewTab::Home => home,
            NewTab::Folder => self.new_tab_folder.as_ref().or(home),
        }
    }
}

#[cfg(test)]
mod tests {
    use onyx_fs::Stored as _;

    use super::*;

    #[test]
    fn a_folder_that_was_never_chosen_is_home() {
        let home = AbsPath::parse(std::env::temp_dir()).unwrap();
        let mut general = General::default();
        assert_eq!(general.start_in(&home), None);
        assert_eq!(general.new_tab_in(Some(&home)), None);
        (general.start, general.new_tab) = (Start::Folder, NewTab::Folder);
        assert_eq!(general.start_in(&home), Some(&home));
        assert_eq!(general.new_tab_in(Some(&home)), Some(&home));
        assert_eq!(General::parse(&general.to_text()), (general, true));
    }
}
