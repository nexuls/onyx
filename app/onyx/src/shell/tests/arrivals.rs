//! Tests of what other programs want to have shown.

use onyx_core::Destination;
use onyx_platform::together::Arrival;

use super::*;

fn arrive(
    places: Vec<Destination>,
    (window, shell): (AnyWindowHandle, &Entity<Shell>),
    cx: &mut TestAppContext,
) {
    let arrival = Arrival {
        places,
        token: None,
    };
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.arrive(arrival, window, cx));
    })
    .unwrap();
}

#[gpui_kit::test]
async fn a_folder_gets_a_tab_and_a_file_is_chosen(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "docs/b = 22", "x = 1"]);
    let path = |name| AbsPath::parse(tree.at(name)).unwrap();
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);

    arrive(
        vec![Destination::Inside(path("docs"))],
        (window, &shell),
        cx,
    );
    wait_for_status(&shell, "2 items", cx);
    assert_eq!(tabs(&shell, cx).1, 1);

    // The tab is there already, so no other one is needed.
    arrive(
        vec![Destination::Beside(path("docs/b"))],
        (window, &shell),
        cx,
    );
    wait_for_status(&shell, "1 item selected, 2 bytes", cx);
    assert_eq!(tabs(&shell, cx).0.len(), 2);

    // A file is never opened, only shown where it lies.
    arrive(vec![Destination::Inside(path("x"))], (window, &shell), cx);
    wait_for_status(&shell, "1 item selected, 1 byte", cx);
    assert_eq!(tabs(&shell, cx).0.len(), 3);

    // Without a folder, everything stays as it is.
    arrive(Vec::new(), (window, &shell), cx);
    assert_eq!(tabs(&shell, cx).0.len(), 3);
}

#[gpui_kit::test]
async fn folders_come_to_the_explorer_also_from_geode(cx: &mut TestAppContext) {
    let tree = Tree::new(&["docs/", "docs/a = 1", "x = 1"]);
    let docs = AbsPath::parse(tree.at("docs")).unwrap();
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "2 items", cx);
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.enter_geode(&tree.path(), window, cx);
            shell.open_settings(None, window, cx);
        });
    })
    .unwrap();
    arrive(vec![Destination::Inside(docs)], (window, &shell), cx);
    wait_for_status(&shell, "1 item", cx);
    cx.update(|cx| {
        let shell = shell.read(cx);
        assert!(shell.geode.is_none() && !shell.has_dialog());
    });
}
