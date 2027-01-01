//! [`Toolbar`]: which buttons stand at the bottom of the sidebar, and in which order.
//!
//! There are three shelves: the bar, the menu at its end, and one for what is not shown.
//! Every [`Tool`] is on exactly one of them, once. So nothing can get lost, and a tool that a
//! new version brings is where it usually is, also for those who have arranged theirs before.

use onyx_fs::{Field, Json};

/// Makes the list of tools, so that none is forgotten in one of its forms.
macro_rules! tools {
    ($($(#[$about:meta])* $tool:ident => $word:literal,)+) => {
        /// Something that a button in the sidebar does.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Tool {
            $($(#[$about])* $tool,)+
        }

        impl Tool {
            /// All of them, in the order in which a menu shows them.
            pub const ALL: &[Self] = &[$(Self::$tool,)+];
        }

        onyx_fs::words!(Tool { $(Tool::$tool => $word,)+ });
    };
}

tools! {
    /// Opens a shell in a tab, or in another app if the user wants that.
    Terminal => "terminal",
    /// Opens the terminal of the system.
    OtherTerminal => "other terminal",
    /// Opens a tab for the web.
    Browser => "browser",
    /// Opens the presentation of somebody else.
    JoinPresentation => "join presentation",
    /// Shows what takes the room on the drives.
    DiskUsage => "disk usage",
    /// Shows changes, branches and commits.
    GitView => "git view",
    /// Shows who works on what, and when.
    GitInsight => "git insight",
    /// Shows the commits about what is chosen.
    GitHistory => "git history",
    /// Makes a folder.
    NewFolder => "new folder",
    /// Makes an empty file.
    NewFile => "new file",
    /// Takes the last change of files back.
    Undo => "undo",
    /// Does it again.
    Redo => "redo",
    /// Shows what was thrown away.
    Trash => "trash",
    /// Opens a tab.
    NewTab => "new tab",
    /// Opens the tab again that was closed last.
    ReopenTab => "reopen tab",
    /// Puts a pane beside the current one.
    SplitRight => "split right",
    /// Puts a pane below the current one.
    SplitDown => "split down",
    /// Shows or hides the preview beside the files.
    Preview => "preview",
    /// Goes from light to dark, or back.
    Brightness => "brightness",
    /// Leads to the themes.
    Themes => "themes",
    /// Leads to the list of keys.
    Shortcuts => "shortcuts",
}

/// Where a tool can be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shelf {
    /// A button of its own, as long as there is room.
    Bar,
    /// Always in the menu.
    Menu,
    /// Not shown.
    Hidden,
}

impl Tool {
    /// Where it is unless somebody says something else. What is about the files in one folder
    /// has its place there already, in the menu of the folder and above the files.
    const fn usual(self) -> Shelf {
        match self {
            // It is how people find it. It came after many had arranged their own.
            Self::DiskUsage => Shelf::Bar,
            Self::NewFolder | Self::NewFile | Self::GitHistory | Self::Preview => Shelf::Hidden,
            Self::Terminal
            | Self::OtherTerminal
            | Self::Browser
            | Self::JoinPresentation
            | Self::GitView
            | Self::GitInsight
            | Self::Undo
            | Self::Redo
            | Self::Trash
            | Self::NewTab
            | Self::ReopenTab
            | Self::SplitRight
            | Self::SplitDown
            | Self::Brightness
            | Self::Themes
            | Self::Shortcuts => Shelf::Menu,
        }
    }
}

/// The tools on all shelves, in their order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toolbar {
    bar: Vec<Tool>,
    menu: Vec<Tool>,
    hidden: Vec<Tool>,
}

impl Toolbar {
    /// Puts each tool where it is named first. Those that are not named come last where they
    /// usually are.
    #[must_use]
    pub fn arranged(bar: &[Tool], menu: &[Tool]) -> Self {
        Self::sorted(bar, menu, &[])
    }

    fn sorted(bar: &[Tool], menu: &[Tool], hidden: &[Tool]) -> Self {
        let mut all = Self {
            bar: Vec::new(),
            menu: Vec::new(),
            hidden: Vec::new(),
        };
        let bar = bar.iter().map(|tool| (Shelf::Bar, tool));
        let menu = menu.iter().map(|tool| (Shelf::Menu, tool));
        let hidden = hidden.iter().map(|tool| (Shelf::Hidden, tool));
        let others = Tool::ALL.iter().map(|tool| (tool.usual(), tool));
        for (shelf, tool) in bar.chain(menu).chain(hidden).chain(others) {
            if ![&all.bar, &all.menu, &all.hidden]
                .into_iter()
                .any(|on| on.contains(tool))
            {
                all.shelf_mut(shelf).push(*tool);
            }
        }
        all
    }

    /// The usual one while all files are browsed. No more than have room in the usual width.
    #[must_use]
    pub fn of_onyx() -> Self {
        let bar = [
            Tool::Terminal,
            Tool::Browser,
            Tool::JoinPresentation,
            Tool::DiskUsage,
            Tool::GitInsight,
        ];
        Self::arranged(&bar, &[])
    }

    /// The usual one in Geode, which has no places and so no
    /// other way to the trash.
    #[must_use]
    pub fn of_geode() -> Self {
        let bar = [
            Tool::Terminal,
            Tool::Browser,
            Tool::JoinPresentation,
            Tool::Trash,
            Tool::GitInsight,
        ];
        // There is no room for a sixth.
        Self::arranged(&bar, &[Tool::DiskUsage])
    }

    /// What is on a shelf.
    #[must_use]
    pub fn on(&self, which: Shelf) -> &[Tool] {
        match which {
            Shelf::Bar => &self.bar,
            Shelf::Menu => &self.menu,
            Shelf::Hidden => &self.hidden,
        }
    }

    const fn shelf_mut(&mut self, which: Shelf) -> &mut Vec<Tool> {
        match which {
            Shelf::Bar => &mut self.bar,
            Shelf::Menu => &mut self.menu,
            Shelf::Hidden => &mut self.hidden,
        }
    }

    /// Moves a tool, so that it is the one at `position` there, or the last one if there
    /// are not so many.
    #[must_use]
    pub fn with(mut self, tool: Tool, which: Shelf, position: usize) -> Self {
        for shelf in [&mut self.bar, &mut self.menu, &mut self.hidden] {
            shelf.retain(|other| *other != tool);
        }
        let tools = self.shelf_mut(which);
        tools.insert(position.min(tools.len()), tool);
        self
    }
}

/// What a newer version has written and this one does not know is left out.
impl Field for Toolbar {
    fn read(json: &Json) -> Option<Self> {
        let shelf = |name: &str| {
            let tools = json.get(name)?.as_array()?;
            Some(tools.iter().filter_map(Tool::read).collect::<Vec<_>>())
        };
        // The first files had no shelf for hidden ones.
        let hidden = shelf("hidden").unwrap_or_default();
        Some(Self::sorted(&shelf("bar")?, &shelf("menu")?, &hidden))
    }

    fn write(&self) -> Json {
        let shelves = [
            ("bar", &self.bar),
            ("menu", &self.menu),
            ("hidden", &self.hidden),
        ];
        let shelves = shelves.map(|(name, tools)| (name.to_owned(), tools.write()));
        Json::Object(shelves.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[track_caller]
    fn has_all(toolbar: &Toolbar) {
        let mut all = [Shelf::Bar, Shelf::Menu, Shelf::Hidden]
            .map(|shelf| toolbar.on(shelf))
            .concat();
        all.sort_by_key(|tool| Tool::ALL.iter().position(|other| other == tool));
        assert_eq!(all, Tool::ALL);
    }

    #[test]
    fn every_tool_is_there_once() {
        has_all(&Toolbar::of_onyx());
        has_all(&Toolbar::of_geode());
        let twice = Toolbar::arranged(&[Tool::Undo, Tool::Undo], &[Tool::Redo, Tool::Undo]);
        has_all(&twice);
        assert_eq!(twice.on(Shelf::Bar), [Tool::Undo, Tool::DiskUsage]);
        assert_eq!(twice.on(Shelf::Menu)[0], Tool::Redo);
    }

    #[test]
    fn tools_move_within_a_shelf_and_between_them() {
        let bar = |toolbar: &Toolbar| toolbar.on(Shelf::Bar).to_vec();
        let start = Toolbar::arranged(&[Tool::Undo, Tool::Redo, Tool::Trash], &[Tool::DiskUsage]);
        let later = start.clone().with(Tool::Undo, Shelf::Bar, 1);
        assert_eq!(bar(&later), [Tool::Redo, Tool::Undo, Tool::Trash]);
        let last = later.with(Tool::Redo, Shelf::Bar, 99);
        assert_eq!(bar(&last), [Tool::Undo, Tool::Trash, Tool::Redo]);
        let gone = last.with(Tool::Trash, Shelf::Menu, 0);
        assert_eq!(bar(&gone), [Tool::Undo, Tool::Redo]);
        assert_eq!(gone.on(Shelf::Menu)[0], Tool::Trash);
        let gone = gone.with(Tool::Trash, Shelf::Hidden, 0);
        assert_eq!(gone.on(Shelf::Hidden)[0], Tool::Trash);
        assert!(!gone.on(Shelf::Menu).contains(&Tool::Trash));
        has_all(&gone);
    }

    #[test]
    fn files_of_other_versions_are_understood() {
        let toolbar = Toolbar::of_geode().with(Tool::Themes, Shelf::Hidden, 0);
        assert_eq!(Toolbar::read(&toolbar.write()), Some(toolbar));
        let newer = json!({ "bar": ["coffee", "undo"], "menu": [] });
        let read = Toolbar::read(&newer).unwrap();
        assert_eq!(read.on(Shelf::Bar), [Tool::Undo, Tool::DiskUsage]);
        assert_eq!(read.on(Shelf::Hidden), Toolbar::of_onyx().on(Shelf::Hidden));
        has_all(&read);
        assert_eq!(Toolbar::read(&json!(["undo"])), None);
    }
}
