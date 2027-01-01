//! Tests of the dialogs, from the question of a program to the answer.

use std::sync::Arc;
use std::time::{Duration, Instant};

use async_channel::Receiver;
use gpui_kit::prelude::*;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, App, Entity, Modifiers, TestAppContext, VisualTestContext, WindowOptions,
};
use onyx_browse::ViewSettings;
use onyx_core::{AbsPath, Device, DormantVolume, NonEmpty, Release, Volume};
use onyx_picker::{Asked, Chosen, Count, FileFilter, FilterRule, KnownTypes, Question, Wanted};
use onyx_places::{DriveError, DriveService, Passphrase, Pins};
use onyx_testkit::Tree;

use super::Beginning;
use super::window::PickerWindow;
use crate::keys;

mod beside;
mod peeking;
mod screenshots;

/// Not the drives of whoever runs the tests.
struct NoDrives;

impl DriveService for NoDrives {
    fn survey(&self, _: &mut [Volume]) -> Vec<DormantVolume> {
        Vec::new()
    }

    fn mount(&self, _: &Device) -> Result<AbsPath, DriveError> {
        Err(DriveError::NotAllowed)
    }

    fn unlock(&self, _: &Device, _: &Passphrase) -> Result<AbsPath, DriveError> {
        Err(DriveError::NotAllowed)
    }

    fn release(&self, _: &Release) -> Result<(), DriveError> {
        Err(DriveError::NotAllowed)
    }
}

fn beginning(folder: AbsPath) -> Beginning {
    Beginning {
        home: Some(folder.clone()),
        folder,
        view: ViewSettings::default(),
        pins: Pins::default(),
        drives: Arc::new(NoDrives),
        types: Arc::new(KnownTypes::read()),
    }
}

fn question(wanted: Wanted) -> Question {
    Question {
        wanted,
        title: None,
        accept: None,
        folder: None,
        filters: Vec::new(),
        filter: 0,
        choices: Vec::new(),
    }
}

/// Shows only files with this ending.
fn only(title: &str, pattern: &str) -> FileFilter {
    FileFilter {
        title: title.into(),
        rules: vec![FilterRule::Name(pattern.into())],
    }
}

/// A dialog, and the program that waits for it.
struct Dialog<'a> {
    window: AnyWindowHandle,
    picker: Entity<PickerWindow>,
    answered: Receiver<Chosen>,
    /// The program goes away when this does.
    program: Option<async_channel::Sender<()>>,
    cx: &'a mut TestAppContext,
}

impl<'a> Dialog<'a> {
    async fn open(question: Question, folder: AbsPath, cx: &'a mut TestAppContext) -> Self {
        cx.update(|cx| cx.set_reduce_motion(true));
        cx.executor().allow_parking();
        let (program, closed) = async_channel::bounded(1);
        let (asked, answered) = Asked::new(question, closed);
        let opening = cx.update(|cx: &mut App| {
            gpui_kit::init(cx);
            onyx_ui::init(cx);
            keys::init(cx);
            gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
                cx.new(|cx| PickerWindow::new(asked, beginning(folder), window, cx))
            })
        });
        let (window, picker) = opening.await.unwrap();
        Self {
            window,
            picker,
            answered,
            program: Some(program),
            cx,
        }
    }

    #[track_caller]
    fn wait(&mut self, what: &str, mut reached: impl FnMut(&mut Self) -> bool) {
        let start = Instant::now();
        loop {
            self.cx.run_until_parked();
            if reached(self) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "{what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn shows(&mut self, label: &str) -> bool {
        let found = self.cx.update_window(self.window, |_, window, cx| {
            window.draw(cx).clear(cx);
            !window.find_all_by_label(label).is_empty()
        });
        found.unwrap()
    }

    #[track_caller]
    fn wait_for(&mut self, label: &str) {
        self.wait(label, |dialog| dialog.shows(label));
    }

    #[track_caller]
    fn click(&mut self, label: &str) {
        self.wait_for(label);
        let mut mouse = VisualTestContext::from_window(self.window, self.cx);
        let place = mouse.update(|window, _| window.find_by_label(label).bounds().center());
        mouse.simulate_click(place, Modifiers::default());
        mouse.run_until_parked();
    }

    fn press(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(self.window, keys);
        self.cx.run_until_parked();
    }

    fn is_open(&mut self) -> bool {
        self.cx.update(|cx| !cx.windows().is_empty())
    }

    /// The answer. The window is gone then.
    #[track_caller]
    fn answer(&mut self) -> Option<Chosen> {
        self.wait("the dialog stays", |dialog| !dialog.is_open());
        self.answered.try_recv().ok()
    }
}

fn paths(tree: &Tree, names: &[&str]) -> NonEmpty<AbsPath> {
    let paths = names.iter().map(|it| AbsPath::parse(tree.at(it)).unwrap());
    NonEmpty::from_items(paths).unwrap()
}

#[gpui_kit::test]
async fn a_file_is_opened_on_the_way_through_a_folder(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a.txt = 1", "docs/b.png = 1", "x.txt = 1"]);
    let mut asked = question(Wanted::Files(Count::One));
    asked.filters = vec![only("Text", "*.txt"), only("Pictures", "*.png")];
    let mut dialog = Dialog::open(asked, tree.path(), cx).await;
    dialog.wait_for("x.txt");
    dialog.press("home enter");
    dialog.wait_for("a.txt");
    // It would not help the program.
    assert!(!dialog.shows("b.png"));
    dialog.press("home enter");
    let chosen = dialog.answer().unwrap();
    assert_eq!(chosen.paths, paths(&tree, &["docs/a.txt"]));
    assert_eq!(chosen.filter, Some(0));
}

#[gpui_kit::test]
async fn several_files_are_opened_with_the_button(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 1"]);
    let asked = question(Wanted::Files(Count::Many));
    let mut dialog = Dialog::open(asked, tree.path(), cx).await;
    dialog.wait_for("b");
    // Nothing is chosen, so the button has nothing to do.
    dialog.click("Open");
    assert!(dialog.is_open());
    dialog.press("home shift-down");
    dialog.click("Open");
    let chosen = dialog.answer().unwrap();
    assert_eq!(chosen.paths, paths(&tree, &["a", "b"]));
    assert_eq!(chosen.filter, None);
}

#[gpui_kit::test]
async fn the_folder_itself_is_chosen(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "x = 1"]);
    let asked = question(Wanted::Folders(Count::One));
    let mut dialog = Dialog::open(asked, tree.path(), cx).await;
    dialog.wait_for("docs");
    dialog.wait_for("Choose this folder");
    dialog.press("home");
    dialog.click("Choose “docs”");
    let chosen = dialog.answer().unwrap();
    assert_eq!(chosen.paths, paths(&tree, &["docs"]));
}

#[gpui_kit::test]
async fn a_file_is_replaced_only_when_the_user_says_so(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = old"]);
    let asked = question(Wanted::NewFile("a.txt".into()));
    let mut dialog = Dialog::open(asked, tree.path(), cx).await;
    dialog.wait_for("a.txt");
    // The name has the keys at once.
    dialog.press("enter");
    dialog.wait_for("“a.txt” is already here. Replace it?");
    // The same key again says nothing.
    dialog.press("enter");
    assert!(dialog.is_open());
    dialog.click("Keep it");
    dialog.press("b enter");
    let chosen = dialog.answer().unwrap();
    // Only the name was selected, not its ending.
    assert_eq!(chosen.paths, paths(&tree, &["b.txt"]));
    assert_eq!(std::fs::read(tree.at("a.txt")).unwrap(), b"old");
    assert!(!tree.at("b.txt").exists());
}

#[gpui_kit::test]
async fn replacing_answers_with_the_same_file(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.txt = old"]);
    let asked = question(Wanted::NewFile("a.txt".into()));
    let mut dialog = Dialog::open(asked, tree.path(), cx).await;
    dialog.click("Save");
    dialog.click("Replace");
    let chosen = dialog.answer().unwrap();
    assert_eq!(chosen.paths, paths(&tree, &["a.txt"]));
    // That is for the program to do.
    assert_eq!(std::fs::read(tree.at("a.txt")).unwrap(), b"old");
}

#[gpui_kit::test]
async fn a_file_is_saved_in_a_new_folder(cx: &mut TestAppContext) {
    let tree = Tree::new(&["x = 1"]);
    let asked = question(Wanted::NewFile("a.txt".into()));
    let mut dialog = Dialog::open(asked, tree.path(), cx).await;
    dialog.wait_for("x");
    dialog.click("New folder");
    dialog.press("x enter");
    // There is a file of this name.
    dialog.wait("the problem", |dialog| {
        let found = dialog.cx.update_window(dialog.window, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.try_find("picker-problem").is_some()
        });
        found.unwrap()
    });
    dialog.press("2 enter");
    dialog.wait("the folder", |_| tree.at("x2").is_dir());
    dialog.wait_for("Save");
    dialog.press("enter");
    let chosen = dialog.answer().unwrap();
    assert_eq!(chosen.paths, paths(&tree, &["x2/a.txt"]));
}

#[gpui_kit::test]
async fn escape_chooses_nothing(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    for wanted in [Wanted::Files(Count::One), Wanted::NewFile("b".into())] {
        let mut dialog = Dialog::open(question(wanted), tree.path(), cx).await;
        dialog.wait_for("a");
        dialog.press("escape");
        assert_eq!(dialog.answer(), None);
    }
}

#[gpui_kit::test]
async fn the_dialog_ends_with_its_program(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let asked = question(Wanted::Files(Count::One));
    let mut dialog = Dialog::open(asked, tree.path(), cx).await;
    dialog.wait_for("a");
    dialog.program = None;
    assert_eq!(dialog.answer(), None);
}
