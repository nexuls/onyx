//! [`Session`]: the panes, tabs and window size that the next start brings back.
//!
//! The file is a tree, as the panes are. Whatever in it makes no sense is left
//! out, and its neighbour gets the space, so one bad line does not close the
//! other tabs.

use onyx_fs::Stored;
use serde_json::{Value, json};

use crate::{Axis, Geodes, Layout, Pane, PaneId, Share, TabContent, Tabs, Workspace};

/// The version this build writes. Raise it when the meaning of a key changes.
const VERSION: u64 = 1;

/// How a window was left.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    /// What its tabs show. Nothing before the first start.
    pub tabs: Option<Workspace<TabContent>>,
    /// The folders that were opened in Geode.
    pub geodes: Geodes,
    /// Its size, if one is known.
    pub window: Option<WindowSize>,
}

/// The size of a window in pixels. Its place is left out, because many systems
/// decide that themselves and tell nobody.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowSize {
    width: f32,
    height: f32,
    /// Whether it fills the screen. The size is then the one to go back to.
    pub maximized: bool,
}

impl WindowSize {
    /// Smaller windows cannot be used.
    pub const LEAST: (f32, f32) = (480.0, 320.0);
    /// Larger than any screen.
    const MOST: f32 = 16_000.0;

    /// The nearest size that makes sense.
    #[must_use]
    pub const fn new(width: f32, height: f32, maximized: bool) -> Self {
        Self {
            // Fractions of a pixel mean nothing, and are ugly to read.
            width: width.round().clamp(Self::LEAST.0, Self::MOST),
            height: height.round().clamp(Self::LEAST.1, Self::MOST),
            maximized,
        }
    }

    /// Width and height.
    #[must_use]
    pub const fn size(self) -> (f32, f32) {
        (self.width, self.height)
    }
}

impl Stored for Session {
    const FILE_NAME: &'static str = "session.json";
    const TITLE: &'static str = "The open tabs";

    fn parse(text: &str) -> (Self, bool) {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        let mut understood = json["version"] == VERSION;
        let tabs = json.get("panes");
        let tabs = tabs.and_then(|panes| read(panes, &mut understood));
        let window = json.get("window");
        let window = window.and_then(|window| read_window(window, &mut understood));
        let geodes = Geodes::from_json(&json["geode"], &json["geodes"], &mut understood);
        let session = Self {
            tabs,
            geodes,
            window,
        };
        (session, understood)
    }

    fn to_text(&self) -> String {
        let mut json = json!({ "version": VERSION });
        if let Some(tabs) = &self.tabs {
            json["panes"] = write(tabs);
        }
        if let Some(window) = self.window {
            json["window"] = json!({
                "width": window.width,
                "height": window.height,
                "maximized": window.maximized,
            });
        }
        self.geodes.write_to(&mut json);
        format!("{json:#}\n")
    }
}

/// The panes and their tabs, for the file.
pub(crate) fn write(workspace: &Workspace<TabContent>) -> Value {
    let focused = workspace.focused().id();
    let pane = |id| {
        // Every pane of the layout exists.
        let tabs = workspace.pane(id).map(|pane| &pane.tabs);
        let (contents, current) = tabs.map_or_default(lasting);
        json!({
            "tabs": contents,
            "current": current,
            "focused": id == focused,
        })
    };
    workspace
        .layout()
        .fold(&pane, &|axis, share, first, second| {
            json!({
                "split": word(axis),
                "share": f64::from((share.get() * 1000.0).round()) / 1000.0,
                "first": first,
                "second": second,
            })
        })
}

/// What comes back of some tabs, and which of it is in front.
fn lasting(tabs: &Tabs<TabContent>) -> (Vec<Value>, usize) {
    let all: Vec<_> = tabs.iter().collect();
    let last = |tabs: &[&TabContent]| tabs.iter().filter(|it| it.lasts()).count();
    let count = last(&all);
    if count == 0 {
        // The folder that they were opened from. A pane cannot be empty.
        return (all.iter().take(1).map(|it| it.to_json()).collect(), 0);
    }
    let current = last(&all[..tabs.position()]).min(count - 1);
    let lasting = all.into_iter().filter(|it| it.lasts());
    (lasting.map(TabContent::to_json).collect(), current)
}

const fn word(axis: Axis) -> &'static str {
    match axis {
        Axis::Horizontal => "horizontal",
        Axis::Vertical => "vertical",
    }
}

/// Reads what [`write`] wrote. Sets `understood` to `false` if something in it made
/// no sense.
pub(crate) fn read(panes: &Value, understood: &mut bool) -> Option<Workspace<TabContent>> {
    let mut reader = Reader {
        panes: Vec::new(),
        focused: 0,
        understood: true,
    };
    let layout = reader.layout(panes);
    *understood &= reader.understood;
    reader.finish(layout?)
}

fn read_window(json: &Value, understood: &mut bool) -> Option<WindowSize> {
    #[allow(clippy::cast_possible_truncation, reason = "pixels need no more")]
    let side = |key: &str| Some(json[key].as_f64()? as f32);
    let window = side("width").zip(side("height")).map(|(width, height)| {
        let maximized = json["maximized"] == true;
        WindowSize::new(width, height, maximized)
    });
    *understood &= window.is_some();
    window
}

/// Builds the panes while it walks through the tree of the file.
struct Reader {
    panes: Vec<Pane<TabContent>>,
    /// The position of the pane with the focus.
    focused: usize,
    understood: bool,
}

impl Reader {
    fn layout(&mut self, json: &Value) -> Option<Layout> {
        let Some(split) = json.get("split") else {
            return self.pane(json);
        };
        let axis = [Axis::Horizontal, Axis::Vertical].into_iter();
        let axis = axis.into_iter().find(|axis| *split == word(*axis));
        let share = json["share"].as_f64();
        self.understood &= axis.is_some() && share.is_some();
        #[allow(clippy::cast_possible_truncation, reason = "a share needs no more")]
        let share = share.map_or(Share::HALF, |share| Share::new(share as f32));
        let first = self.layout(&json["first"]);
        let second = self.layout(&json["second"]);
        match (first, second) {
            (Some(first), Some(second)) => {
                let axis = axis.unwrap_or(Axis::Horizontal);
                Some(Layout::join(axis, share, first, second))
            }
            (Some(only), None) | (None, Some(only)) => Some(only),
            (None, None) => None,
        }
    }

    fn pane(&mut self, json: &Value) -> Option<Layout> {
        let listed = json["tabs"].as_array().into_iter().flatten();
        let mut tabs: Option<Tabs<TabContent>> = None;
        for tab in listed {
            let Some(content) = TabContent::from_json(tab) else {
                self.understood = false;
                continue;
            };
            match &mut tabs {
                Some(tabs) => tabs.open(content),
                None => tabs = Some(Tabs::new(content)),
            }
        }
        let Some(mut tabs) = tabs else {
            self.understood = false;
            return None;
        };
        let current = json["current"].as_u64();
        if let Some(current) = current.and_then(|current| usize::try_from(current).ok()) {
            tabs.select(current);
        }
        tabs.forget_order();
        if json["focused"] == true {
            self.focused = self.panes.len();
        }
        let id = PaneId(self.panes.len() as u64);
        self.panes.push(Pane::new(id, tabs));
        Some(Layout::new(id))
    }

    fn finish(self, layout: Layout) -> Option<Workspace<TabContent>> {
        let next = self.panes.len() as u64;
        let mut panes = self.panes.into_iter();
        let mut found = Tabs::new(panes.next()?);
        for pane in panes {
            found.open(pane);
        }
        found.select(self.focused);
        Some(Workspace::assemble(found, layout, next))
    }
}

#[cfg(test)]
mod tests;
