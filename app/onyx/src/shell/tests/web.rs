//! Tests of browser tabs among the others. No engine runs here; those have tests of their own
//! in `onyx-platform`.

use gpui_kit::{Modifiers, MouseButton, VisualTestContext};
use onyx_geode_ui::TreeView;
use onyx_ui::change_settings;
use onyx_web::{Available, Choice, LinksOpen, PagesOpen, Settings};
use onyx_web_ui::{Fetching, WebEvent, WebModel, WebView};

use super::editing::wait_for_text;
use super::geode::wait_for_tree;
use super::git::{click, wait_for_label, wait_until};
use super::transfers::press;
use super::*;

fn choose(cx: &mut TestAppContext, change: impl FnOnce(&mut Settings)) {
    cx.update(|cx| change_settings(cx, change));
}

/// Presses the right mouse button on a file.
fn open_menu(window: AnyWindowHandle, name: &str, cx: &mut TestAppContext) {
    let mut screen = VisualTestContext::from_window(window, cx);
    let row = screen.update(|window, _| window.find_by_label(name).bounds().center());
    screen.simulate_mouse_down(row, MouseButton::Right, Modifiers::default());
    screen.simulate_mouse_up(row, MouseButton::Right, Modifiers::default());
    screen.run_until_parked();
}

fn current(shell: &Entity<Shell>, cx: &mut TestAppContext) -> TabContent {
    cx.update(|cx| {
        let files = shell.read(cx).files.read(cx);
        files.current(cx).read(cx).content(cx)
    })
}

fn page(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Entity<WebView> {
    cx.update(|cx| {
        let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
        tab.web().unwrap().clone()
    })
}

#[gpui_kit::test]
async fn a_page_opens_as_text_and_a_button_leads_to_its_looks(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.html = <p>hello"]);
    let file = AbsPath::parse(tree.at("a.html")).unwrap();
    let (window, shell) = open(tree.path(), cx).await;
    // The usual one only on Linux.
    choose(cx, |it| it.engine = Choice::WebKit);
    wait_for_status(&shell, "1 item", cx);
    press(window, "down", cx);
    press(window, "enter", cx);
    wait_for_text(&shell, false, cx);
    click(window, "View as a page", cx);
    assert_eq!(current(&shell, cx), TabContent::Page(file.clone()));
    wait_for_label(window, "WebKit is not installed", cx);
    click(window, "Edit the source", cx);
    assert_eq!(current(&shell, cx), TabContent::File(file));
    // Each of them has one tab.
    click(window, "View as a page", cx);
    assert_eq!(tabs(&shell, cx).0.len(), 3);
}

#[gpui_kit::test]
async fn the_menu_offers_the_other_way_to_open_a_page(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.html = <p>hello", "b.css = p {}"]);
    let path = |name| AbsPath::parse(tree.at(name)).unwrap();
    let (window, shell) = open(tree.path(), cx).await;
    choose(cx, |it| it.engine = Choice::WebKit);
    wait_for_status(&shell, "2 items", cx);
    // A style sheet is no page.
    open_menu(window, "b.css", cx);
    wait_for_label(window, "Edit as text", cx);
    let mut screen = VisualTestContext::from_window(window, cx);
    let page = screen.update(|window, _| window.try_find_by_label("View as a page").is_some());
    assert!(!page);
    press(window, "escape", cx);
    open_menu(window, "a.html", cx);
    click(window, "View as a page", cx);
    assert_eq!(current(&shell, cx), TabContent::Page(path("a.html")));
}

#[gpui_kit::test]
async fn the_menu_of_the_tree_offers_it_too(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.html = <p>hello"]);
    let (window, shell) = open(tree.path(), cx).await;
    choose(cx, |it| it.engine = Choice::WebKit);
    wait_for_status(&shell, "1 item", cx);
    press(window, main_key!("shift-g"), cx);
    wait_for_tree(&shell, cx, TreeView::is_settled);
    open_menu(window, "a.html", cx);
    click(window, "View as a page", cx);
    let page = TabContent::Page(AbsPath::parse(tree.at("a.html")).unwrap());
    assert_eq!(current(&shell, cx), page);
}

#[gpui_kit::test]
async fn a_page_opens_as_such_if_the_user_wants_that(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.html = <p>hello", "b.css = p {}"]);
    let path = |name| AbsPath::parse(tree.at(name)).unwrap();
    let (window, shell) = open(tree.path(), cx).await;
    choose(cx, |it| {
        (it.pages, it.engine) = (PagesOpen::Browser, Choice::WebKit);
    });
    for (name, wanted) in [
        ("a.html", TabContent::Page(path("a.html"))),
        ("b.css", TabContent::File(path("b.css"))),
    ] {
        cx.update_window(window, |_, window, cx| {
            let files = shell.read(cx).files.clone();
            files.update(cx, |files, cx| files.open_file(path(name), window, cx));
        })
        .unwrap();
        wait_until(name, cx, |cx| {
            let files = shell.read(cx).files.read(cx);
            files.current(cx).read(cx).content(cx) == wanted
        });
    }
}

#[gpui_kit::test]
async fn a_browser_tab_begins_with_its_address(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    choose(cx, |it| it.engine = Choice::WebKit);
    press(window, main_key!("alt-b"), cx);
    wait_for_label(window, "New browser tab", cx);
    cx.simulate_input(window, "example.com/a");
    press(window, "enter", cx);
    let website = TabContent::Website {
        address: "https://example.com/a".into(),
        folder: tree.path(),
    };
    assert_eq!(current(&shell, cx), website);
    assert_eq!(tabs(&shell, cx).0[1], "example.com");

    // The page opens another one behind itself, and cannot close the only tab later.
    let view = page(&shell, cx);
    let tell = |event: WebEvent, cx: &mut TestAppContext| {
        cx.update_window(window, |_, _, cx| view.update(cx, |_, cx| cx.emit(event)))
            .unwrap();
        cx.run_until_parked();
    };
    let other = onyx_web::Address::parse_exact("https://example.org").unwrap();
    tell(WebEvent::TabWanted(other), cx);
    assert_eq!(current(&shell, cx), website);
    assert_eq!(tabs(&shell, cx).0.len(), 3);
    tell(WebEvent::Done, cx);
    assert_eq!(tabs(&shell, cx).0.len(), 2);
}

#[gpui_kit::test]
async fn the_browser_of_the_user_takes_everything_if_they_want(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    choose(cx, |it| it.engine = Choice::UsersBrowser);
    press(window, main_key!("alt-b"), cx);
    assert_eq!(cx.opened_url().as_deref(), Some("https://duckduckgo.com/"));
    choose(cx, |it| it.start_page = "example.com".into());
    press(window, main_key!("alt-b"), cx);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com"));
    assert_eq!(tabs(&shell, cx).0.len(), 1);
}

#[gpui_kit::test]
async fn links_in_texts_lead_where_the_settings_say(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a.md = # A"]);
    let (window, shell) = open(tree.path(), cx).await;
    let follow = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, window, cx| {
            let files = shell.read(cx).files.clone();
            files.update(cx, |files, cx| {
                files.follow_address("https://example.com", window, cx);
            });
        })
        .unwrap();
    };
    choose(cx, |it| it.engine = Choice::WebKit);
    follow(cx);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com"));
    assert_eq!(tabs(&shell, cx).0.len(), 1);
    choose(cx, |it| it.links = LinksOpen::Onyx);
    follow(cx);
    assert_eq!(tabs(&shell, cx).0.len(), 2);
}

#[gpui_kit::test]
async fn the_settings_offer_the_engines_that_are_there(cx: &mut TestAppContext) {
    use super::settings::{click, shows};
    let tree = Tree::new(&["a = 1"]);
    let (window, _) = open(tree.path(), cx).await;
    choose(cx, |it| it.engine = Choice::WebKit);
    press(window, main_key!(","), cx);
    click(window, "Browser", cx);
    let pretend = |here: Available, cx: &mut TestAppContext| {
        cx.update(|cx| {
            let model = WebModel::shared(cx);
            model.update(cx, |model, cx| model.pretend(here, Fetching::Nothing, cx));
        });
    };
    let engine = |cx: &mut TestAppContext| {
        cx.update(|cx| onyx_ui::ActiveSettings::settings::<Settings>(&*cx).engine)
    };
    pretend(
        Available {
            webkit: true,
            can_download: true,
            ..Available::default()
        },
        cx,
    );
    assert!(shows(window, "Download", cx));
    assert!(!shows(window, "Use Google Chrome", cx));
    pretend(
        Available {
            webkit: true,
            browsers: vec![onyx_platform::browsing::Browser::Chrome],
            can_download: true,
            ..Available::default()
        },
        cx,
    );
    assert!(!shows(window, "Download", cx));
    click(window, "Use Google Chrome", cx);
    assert_eq!(engine(cx), Choice::Chrome);
    click(window, "Use My default browser", cx);
    assert_eq!(engine(cx), Choice::UsersBrowser);
    // Other systems do not have it, and show it only as long as it is chosen.
    if cfg!(target_os = "linux") {
        click(window, "Use WebKit", cx);
        assert_eq!(engine(cx), Choice::WebKit);
    } else {
        assert!(!shows(window, "Use WebKit", cx));
    }

    // Data of websites goes only after a second press.
    click(window, "Delete…", cx);
    assert!(shows(window, "Yes, delete all of it", cx));
    click(window, "Yes, delete all of it", cx);
    assert!(shows(window, "Delete…", cx));
}
