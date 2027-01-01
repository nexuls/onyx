//! [`UsageView`]: the page with the drives, and the result of analysing one.

use std::sync::Arc;
use std::time::{Instant, SystemTime};

use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, ScrollHandle,
    ScrollStrategy, SharedString, Subscription, UniformListScrollHandle, Window, px,
};
use onyx_core::{AbsPath, Volume};
use onyx_ui::tokens::Vein;
use onyx_usage::{NodeId, NodeKind, Outline, UsageTree};

use crate::chart_view::{ChartView, Form};
use crate::words;

mod analysing;
mod list;
mod overview;
mod render;
mod results;
mod target;
mod way;
mod working;

use analysing::Working;
use target::Target;

/// What the user wants. The app does it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UsageEvent {
    /// Go to this folder.
    FolderWanted(AbsPath),
    /// Show this file in its folder.
    FileWanted(AbsPath),
    /// The page is about something else now.
    TitleChanged,
}

/// What an analysis found.
struct Analysed {
    target: Target,
    tree: Arc<UsageTree>,
    at: SystemTime,
    outline: Outline,
    chart: Entity<ChartView>,
    scroll: UniformListScrollHandle,
    _chosen: Subscription,
}

impl Analysed {
    /// What a part is called. The folder that was analysed has the name from the overview.
    fn name(&self, node: NodeId) -> SharedString {
        if node == UsageTree::ROOT {
            self.target.name.clone()
        } else {
            words::name(self.tree.node(node))
        }
    }
}

enum Page {
    Overview,
    Working(Working),
    Shown(Box<Analysed>),
    Failed { target: Target, why: SharedString },
}

/// See the module's description.
pub struct UsageView {
    home: Option<AbsPath>,
    /// Those that are mounted, with the colours that they have elsewhere.
    drives: Vec<(Volume, Vein)>,
    page: Page,
    /// The last result, while the list of drives is shown. It took a while to get.
    kept: Option<Box<Analysed>>,
    form: Form,
    /// When a click last went into a folder.
    entered: Option<Instant>,
    /// The line of the overview that the keys are on.
    cursor: usize,
    focus: FocusHandle,
    overview_scroll: ScrollHandle,
    /// How much room there is, from the last time this was drawn.
    width: Pixels,
}

impl EventEmitter<UsageEvent> for UsageView {}

impl Focusable for UsageView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl UsageView {
    /// Starts with the list of drives.
    #[must_use]
    pub fn new(home: Option<AbsPath>, cx: &mut Context<Self>) -> Self {
        Self {
            home,
            drives: Vec::new(),
            page: Page::Overview,
            kept: None,
            form: Form::default(),
            entered: None,
            cursor: 0,
            focus: cx.focus_handle().tab_stop(true),
            overview_scroll: ScrollHandle::new(),
            width: px(0.0),
        }
    }

    /// Says which drives are mounted. Call it again when that changes.
    pub fn set_drives(&mut self, drives: Vec<(Volume, Vein)>, cx: &mut Context<Self>) {
        if self.drives != drives {
            self.drives = drives;
            cx.notify();
        }
    }

    /// What the page is about.
    #[must_use]
    pub fn title(&self) -> SharedString {
        match &self.page {
            Page::Overview => "Disk usage".into(),
            Page::Working(Working { target, .. }) | Page::Failed { target, .. } => target.title(),
            Page::Shown(result) => result.target.title(),
        }
    }

    /// Whether nothing is being analysed.
    #[must_use]
    pub const fn is_settled(&self) -> bool {
        !matches!(self.page, Page::Working(_))
    }

    /// Analyses a folder, without asking which.
    pub fn analyse(&mut self, folder: &AbsPath, cx: &mut Context<Self>) {
        let mut targets = self.targets().into_iter();
        let target = targets.find(|it| it.folder == *folder);
        self.start(target.unwrap_or_else(|| Target::folder(folder)), cx);
    }

    /// Shows boxes in boxes in place of the rings.
    pub fn show_tiles(&mut self, cx: &mut Context<Self>) {
        self.set_form(Form::Tiles, cx);
    }

    /// Shows what is known of a target, or finds it out.
    fn choose(&mut self, target: Target, cx: &mut Context<Self>) {
        let is_known = |it: &mut Box<Analysed>| it.target.folder == target.folder;
        if let Some(result) = self.kept.take_if(is_known) {
            self.turn_to(Page::Shown(result), cx);
        } else {
            self.start(target, cx);
        }
    }

    fn turn_to(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        cx.emit(UsageEvent::TitleChanged);
        cx.notify();
    }

    /// To the folder around this one, and from the last one back to the drives. An analysis
    /// that runs ends.
    fn back(&mut self, cx: &mut Context<Self>) {
        self.entered = None;
        let mut is_inside = false;
        self.change(cx, |outline, tree| is_inside = outline.up(tree));
        if is_inside {
            return;
        }
        match std::mem::replace(&mut self.page, Page::Overview) {
            Page::Shown(result) => self.kept = Some(result),
            Page::Working(_) | Page::Failed { .. } => {}
            Page::Overview => return,
        }
        self.turn_to(Page::Overview, cx);
    }

    /// Reads everything once more.
    fn again(&mut self, cx: &mut Context<Self>) {
        let target = match &self.page {
            Page::Shown(result) => result.target.clone(),
            Page::Failed { target, .. } => target.clone(),
            Page::Working(_) | Page::Overview => return,
        };
        self.start(target, cx);
    }

    fn set_form(&mut self, form: Form, cx: &mut Context<Self>) {
        self.form = form;
        if let Page::Shown(result) = &self.page {
            result
                .chart
                .update(cx, |chart, cx| chart.set_form(form, cx));
        }
        if let Some(result) = &self.kept {
            result
                .chart
                .update(cx, |chart, cx| chart.set_form(form, cx));
        }
        cx.notify();
    }

    /// Changes what is shown of the result. The chart follows.
    fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Outline, &UsageTree)) {
        let Page::Shown(result) = &mut self.page else {
            return;
        };
        change(&mut result.outline, &result.tree);
        let (top, chosen) = (result.outline.top(), result.outline.chosen());
        let row = result.outline.chosen_row();
        result.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        result
            .chart
            .update(cx, |chart, cx| chart.show(top, chosen, cx));
        cx.notify();
    }

    /// Moves by some rows, in whatever list is shown.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        if matches!(self.page, Page::Overview) {
            let last = self.targets().len().saturating_sub(1);
            self.cursor = self.cursor.saturating_add_signed(by).min(last);
            cx.notify();
        } else {
            self.change(cx, |outline, _| outline.step(by));
        }
    }

    /// Goes to what is chosen.
    fn open(&mut self, cx: &mut Context<Self>) {
        match &self.page {
            Page::Overview => {
                if let Some(target) = self.targets().into_iter().nth(self.cursor) {
                    self.choose(target, cx);
                }
            }
            Page::Shown(result) => {
                let chosen = result.outline.chosen();
                self.change(cx, |outline, tree| outline.visit(tree, chosen));
                self.show_file(chosen, cx);
            }
            Page::Working(_) | Page::Failed { .. } => {}
        }
    }

    /// Leaves the page for what is chosen, also for a folder.
    fn show_place(&self, cx: &mut Context<Self>) {
        if let Page::Shown(result) = &self.page {
            cx.emit(wanted(&result.tree, result.outline.chosen()));
        }
    }

    fn take_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
    }
}

/// How a part of the tree is looked at.
fn wanted(tree: &UsageTree, node: NodeId) -> UsageEvent {
    let path = tree.path(node);
    match tree.node(node).kind {
        NodeKind::Folder(_) | NodeKind::Rest { .. } => UsageEvent::FolderWanted(path),
        NodeKind::File => UsageEvent::FileWanted(path),
    }
}

#[cfg(test)]
mod tests;
