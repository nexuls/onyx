//! Tests of the dialog with simulated keys and clicks, on real files.

use std::time::{Duration, Instant};

use gpui_kit::test::TestQueryExt as _;
use gpui_kit::{AnyWindowHandle, Modifiers, TestAppContext, VisualTestContext, WindowOptions};
#[cfg(unix)]
use onyx_core::{PermissionBit, Permissions, Right, Who};
use onyx_properties::NoApps;
use onyx_testkit::Tree;

use super::*;

mod beside;

type Events = async_channel::Receiver<PropertiesEvent>;

struct Open {
    window: AnyWindowHandle,
    view: Entity<PropertiesView>,
    events: Events,
}

type Create = fn(
    NonEmpty<AbsPath>,
    Page,
    Arc<dyn AppService>,
    &mut Window,
    &mut Context<PropertiesView>,
) -> PropertiesView;

async fn open(tree: &Tree, names: &[&str], page: Page, cx: &mut TestAppContext) -> Open {
    open_as(PropertiesView::new, tree, names, page, cx).await
}

async fn open_as(
    create: Create,
    tree: &Tree,
    names: &[&str],
    page: Page,
    cx: &mut TestAppContext,
) -> Open {
    // The files are read by a thread.
    cx.executor().allow_parking();
    let items = names
        .iter()
        .map(|name| AbsPath::parse(tree.at(name)).unwrap());
    let items = NonEmpty::from_items(items).unwrap();
    let opening = cx.update(|cx| {
        gpui_kit::init(cx);
        onyx_ui::init(cx);
        crate::init(&["FileList"], cx);
        gpui_kit::open_window(WindowOptions::default(), cx, move |window, cx| {
            let view = cx.new(|cx| create(items, page, Arc::new(NoApps), window, cx));
            view.update(cx, |view, cx| view.focus(window, cx));
            view
        })
    });
    let (window, view) = opening.await.unwrap();
    let (sender, events) = async_channel::unbounded();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &PropertiesEvent, _| {
            sender.try_send(event.clone()).unwrap();
        })
        .detach();
    });
    let open = Open {
        window,
        view,
        events,
    };
    open.wait(PropertiesView::is_ready, cx);
    open
}

impl Open {
    #[track_caller]
    fn wait(&self, ready: impl Fn(&PropertiesView, &App) -> bool, cx: &mut TestAppContext) {
        let start = Instant::now();
        while !cx.update(|cx| ready(self.view.read(cx), cx)) {
            cx.run_until_parked();
            assert!(start.elapsed() < Duration::from_secs(10), "no answer");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn click(&self, label: &str, cx: &mut TestAppContext) {
        let mut mouse = VisualTestContext::from_window(self.window, cx);
        let place = mouse.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.find_by_label(label).bounds().center()
        });
        mouse.simulate_click(place, Modifiers::default());
        mouse.run_until_parked();
    }

    fn shows(&self, label: &str, cx: &mut TestAppContext) -> bool {
        cx.update_window(self.window, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.try_find_by_label(label).is_some()
        })
        .unwrap()
    }

    /// The change that was asked for, if there was one.
    #[cfg(unix)]
    fn wanted(&self) -> Option<AccessEdit> {
        match self.events.try_recv().ok()? {
            PropertiesEvent::AccessWanted { edit, .. } => Some(edit),
            PropertiesEvent::AppWanted(_) | PropertiesEvent::Closed => None,
        }
    }
}

#[cfg(unix)]
const OTHERS_READ: PermissionBit = PermissionBit::Allow(Who::Others, Right::Read);

#[gpui_kit::test]
async fn escape_closes(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let open = open(&tree, &["a"], Page::General, cx).await;
    cx.simulate_keystrokes(open.window, "escape");
    assert_eq!(open.events.try_recv(), Ok(PropertiesEvent::Closed));
}

#[gpui_kit::test]
async fn folders_are_added_up(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a/b = 123", "a/c/d = 12"]);
    let open = open(&tree, &["a"], Page::General, cx).await;
    open.wait(
        |view, cx| view.size.as_ref().is_some_and(|size| size.read(cx).done),
        cx,
    );
    let sum = cx.update(|cx| open.view.read(cx).size.as_ref().unwrap().read(cx).measured);
    assert_eq!((sum.files, sum.folders, sum.size.bytes()), (2, 1, 5));
}

#[gpui_kit::test]
async fn what_is_gone_is_said(cx: &mut TestAppContext) {
    let tree = Tree::new(&[]);
    let open = open(&tree, &["a"], Page::General, cx).await;
    let reason = cx.update(|cx| match &open.view.read(cx).state {
        State::Unknown(reason) => reason.clone(),
        State::Asked | State::There(_) => SharedString::default(),
    });
    assert_eq!(reason, "Nothing can be shown: it is no longer there.");
}

#[cfg(unix)]
#[gpui_kit::test]
async fn a_switch_is_applied_with_the_button(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1", "b = 1"]);
    tree.chmod("a", 0o644);
    tree.chmod("b", 0o600);
    let open = open(&tree, &["a", "b"], Page::Permissions, cx).await;
    // They differ, so there is no number.
    let number = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let view = open.view.read(cx);
            view.numbers.field(Target::Files).read(cx).value()
        })
    };
    assert_eq!(number(cx), "");
    open.click("Files: Everyone else can read", cx);
    assert!(open.events.is_empty(), "nothing happens before Apply");
    open.click("Files: Group can read", cx);
    assert_eq!(number(cx), "644");
    open.click("OK", cx);
    let edit = open.wanted().unwrap();
    assert_eq!(edit.chosen.files.wanted(OTHERS_READ), Some(true));
    assert_eq!(edit.inside, None);
    assert_eq!(open.events.try_recv(), Ok(PropertiesEvent::Closed));
}

#[cfg(unix)]
#[gpui_kit::test]
async fn cancel_changes_nothing(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let open = open(&tree, &["a"], Page::Permissions, cx).await;
    open.click("Files: Everyone else can change", cx);
    // The change is applied from every page, so the warning is on every page.
    open.click("General", cx);
    assert!(cx.update(|cx| !open.view.read(cx).draft.warnings().is_empty()));
    open.click("Cancel", cx);
    assert_eq!(open.events.try_recv(), Ok(PropertiesEvent::Closed));
    assert!(open.events.is_empty());
}

#[cfg(unix)]
#[gpui_kit::test]
async fn a_number_moves_the_switches(cx: &mut TestAppContext) {
    let tree = Tree::new(&["folder/a = 1"]);
    tree.chmod("folder", 0o755);
    let open = open(&tree, &["folder"], Page::Permissions, cx).await;
    open.click("Change what is inside as well", cx);
    cx.update_window(open.window, |_, window, cx| {
        let field = open.view.read(cx).numbers.field(Target::FilesInside);
        field
            .clone()
            .update(cx, |field, cx| field.focus(window, cx));
    })
    .unwrap();
    cx.simulate_input(open.window, "64");
    let edit = |cx: &mut TestAppContext| cx.update(|cx| open.view.read(cx).draft.edit());
    assert_eq!(edit(cx), None, "it is not a whole number yet");
    cx.simulate_keystrokes(open.window, "enter");
    open.click("OK", cx);
    assert!(open.events.is_empty(), "nobody knows what 64 means");
    cx.update_window(open.window, |_, window, cx| {
        let field = open.view.read(cx).numbers.field(Target::FilesInside);
        let field = field.clone();
        field.update(cx, |field, cx| field.focus(window, cx));
    })
    .unwrap();
    cx.simulate_input(open.window, "0");
    cx.simulate_keystrokes(open.window, "enter");
    let edit = open.wanted().unwrap();
    let (before, after) = (Permissions::from_mode(0o777), Permissions::from_mode(0o640));
    assert_eq!(edit.inside.unwrap().files.apply(before), after);
    assert!(edit.inside.unwrap().folders.is_nothing() && edit.chosen.is_nothing());
}

#[cfg(unix)]
#[gpui_kit::test]
async fn unapplied_changes_survive_other_jobs(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    tree.chmod("a", 0o600);
    let open = open(&tree, &["a"], Page::Permissions, cx).await;
    open.click("Files: Everyone else can read", cx);
    cx.update_window(open.window, |_, window, cx| {
        open.view.update(cx, |view, cx| view.refresh(window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert!(cx.update(|cx| open.view.read(cx).draft.edit().is_some()));
}

#[gpui_kit::test]
async fn a_checksum_is_compared(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = abc"]);
    let open = open(&tree, &["a"], Page::General, cx).await;
    assert!(cx.update(|cx| open.view.read(cx).checksums.is_none()));
    open.click("Checksums", cx);
    let done = |view: &PropertiesView, cx: &App| {
        let checksums = view.checksums.as_ref();
        checksums.is_some_and(|checksums| checksums.read(cx).is_done())
    };
    open.wait(done, cx);
    let write = |text: &'static str, cx: &mut TestAppContext| {
        cx.update_window(open.window, |_, window, cx| {
            let checksums = open.view.read(cx).checksums.clone().unwrap();
            let field = checksums.read(cx).field().clone();
            field.update(cx, |field, cx| field.set_value(text, window, cx));
            checksums.update(cx, |_, cx| cx.notify());
        })
        .unwrap();
    };
    write("MD5: 900150983CD24FB0D6963F7D28E17F72", cx);
    assert!(open.shows("The MD5 is the same.", cx));
    write("900150983cd24fb0d6963f7d28e17f73", cx);
    assert!(open.shows("It is different. The file is another one, or damaged.", cx));
}

#[gpui_kit::test]
async fn a_file_tells_about_its_content(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.rs = fn main", "folder/"]);
    let open_file = open(&tree, &["a.rs"], Page::General, cx).await;
    assert!(cx.update(|cx| open_file.view.read(cx).details.is_none()));
    open_file.click("Details", cx);
    let done = |view: &PropertiesView, cx: &App| view.details.is_some() && view.is_ready(cx);
    open_file.wait(done, cx);

    // A folder has no content that could speak, and many files have no page for it.
    let folder = open(&tree, &["folder"], Page::Details, cx).await;
    assert!(cx.update(|cx| folder.view.read(cx).details.is_none()));
    let both = open(&tree, &["a.rs", "folder"], Page::General, cx).await;
    assert!(!both.shows("Details", cx));
}
