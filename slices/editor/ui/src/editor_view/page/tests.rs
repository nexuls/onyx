//! Tests of Markdown pages: how they turn and scroll, what stands out in them, and that
//! nothing is read from the web unasked.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::base::ScrollbarHandle as _;
use gpui_kit::{
    AppContext as _, Focusable as _, Half as _, ListState, ScrollDelta, ScrollEvent, Task,
    TestAppContext, VisualTestContext, point, px,
};
use onyx_editor::PictureSource;
use onyx_theme::{Appearance, Look};
use onyx_ui::main_key;
use onyx_ui::tokens::space;

use super::super::tests::{Setup, text};

const PAGE: &str = "# Stones\n\n- [ ] wash\n- [ ] sort\n";

#[gpui_kit::test]
async fn markdown_is_a_page_until_its_source_is_wanted(cx: &mut TestAppContext) {
    let setup = Setup::new("a.md", PAGE, cx).await;
    cx.update(|cx| assert!(setup.view.read(cx).is_page()));
    // Nothing is typed into a page.
    setup.keys(cx, "x");
    setup.keys(cx, main_key!("shift-v"));
    cx.update(|cx| {
        let view = setup.view.read(cx);
        assert!(!view.is_page());
        assert_eq!(text(view, cx), PAGE);
    });
    setup.keys(cx, "x");
    setup.keys(cx, main_key!("shift-v"));
    cx.update(|cx| {
        let view = setup.view.read(cx);
        assert!(view.is_page() && view.is_unsaved(cx));
        assert_eq!(text(view, cx), format!("x{PAGE}"));
    });
    setup.keys(cx, main_key!("s"));
    setup.wait(cx, "the file", |view, cx| !view.is_unsaved(cx));
    assert_eq!(setup.read("a.md"), format!("x{PAGE}"));
}

#[gpui_kit::test]
async fn other_texts_have_no_page(cx: &mut TestAppContext) {
    let setup = Setup::new("a.txt", PAGE, cx).await;
    setup.keys(cx, main_key!("shift-v"));
    cx.update(|cx| assert!(!setup.view.read(cx).is_page()));
}

#[gpui_kit::test]
async fn pictures_from_the_web_wait_for_a_click_in_each_file(cx: &mut TestAppContext) {
    let content = "![one](one.png)\n\n![web](https://example.org/a.png)\n";
    let web = PictureSource::Web("https://example.org/a.png".into());
    for name in ["a.md", "b.md"] {
        let setup = Setup::new(name, content, cx).await;
        let asked = noting(&setup, cx);
        draw(&setup, cx);
        assert!(
            matches!(asked.borrow()[..], [PictureSource::File(_)]),
            "{name} asked for {:?}",
            asked.borrow()
        );
        setup.click("Load images", cx);
        draw(&setup, cx);
        assert!(asked.borrow().contains(&web), "{:?}", asked.borrow());
        assert_eq!(asked.borrow().len(), 2, "each is read once");
    }
}

#[gpui_kit::test]
async fn a_picture_follows_the_theme(cx: &mut TestAppContext) {
    // As on GitHub, where the address of the image is for those who know no `picture`.
    let content = "<p align=\"center\">\n  <picture>\n    \
        <source media=\"(prefers-color-scheme: dark)\" srcset=\"on-dark.svg\">\n    \
        <source media=\"(prefers-color-scheme: light)\" srcset=\"https://example.org/a.svg\">\n    \
        <img src=\"plain.svg\" width=\"320\">\n  </picture>\n</p>\n";
    let setup = Setup::new("a.md", content, cx).await;
    let asked = noting(&setup, cx);
    let look = |appearance| Look::strata(appearance);
    cx.update(|cx| onyx_ui::set_look(look(Appearance::Dark), cx));
    draw(&setup, cx);
    let names = || {
        let asked = asked.borrow();
        let names = asked.iter().map(|source| match source {
            PictureSource::File(path) => path.as_path().file_name().unwrap().to_owned(),
            PictureSource::Web(_) | PictureSource::Within(_) => panic!("{source:?} was read"),
        });
        names.collect::<Vec<_>>()
    };
    assert_eq!(names(), ["on-dark.svg"]);

    // The one for light themes is in the web, so it waits for a click like any other.
    cx.update(|cx| onyx_ui::set_look(look(Appearance::Light), cx));
    draw(&setup, cx);
    assert_eq!(names(), ["on-dark.svg"]);
    setup.click("Load images", cx);
    draw(&setup, cx);
    let web = PictureSource::Web("https://example.org/a.svg".into());
    assert_eq!(asked.borrow().last(), Some(&web));
}

#[gpui_kit::test]
async fn only_pictures_from_the_web_are_offered(cx: &mut TestAppContext) {
    for (content, is_offered) in [
        ("![a](a.png) [b](https://example.org)", false),
        ("`![a](https://example.org/a.png)`", false),
        ("- > ![a](https://example.org/a.png)", true),
        ("![a][b]\n\n[b]: https://example.org/a.png", true),
        ("<img src=\"https://example.org/a.png\">", true),
        (
            "a <picture><source media=\"(prefers-color-scheme: dark)\" \
                srcset=\"https://example.org/a.png\"><img src=\"a.png\"></picture>",
            true,
        ),
    ] {
        let setup = Setup::new("a.md", content, cx).await;
        noting(&setup, cx);
        draw(&setup, cx);
        cx.update(|cx| {
            let page = setup.view.read(cx).page.as_ref().unwrap();
            assert_eq!(page.has_web_pictures, is_offered, "{content}");
        });
    }
}

#[gpui_kit::test]
async fn a_page_scrolls_from_its_sides_and_beyond_its_end(cx: &mut TestAppContext) {
    let content = "stone\n\n".repeat(200);
    let setup = Setup::new("a.md", &content, cx).await;
    draw(&setup, cx);
    let area = list(&setup, cx).viewport_bounds();
    let side = point(area.left() - px(4.0), area.center().y);
    let mut window = VisualTestContext::from_window(setup.window, cx);
    window.simulate_event(ScrollEvent {
        position: side,
        delta: ScrollDelta::Pixels(point(px(0.0), px(-100.0))),
        ..ScrollEvent::default()
    });
    draw(&setup, cx);
    assert_eq!(list(&setup, cx).offset().y, px(-100.0));

    setup.keys(cx, "end");
    draw(&setup, cx);
    let list = list(&setup, cx);
    let end = list.bounds_for_item(list.item_count() - 1).unwrap();
    assert_eq!(
        end.size.height,
        (area.size.height + space::SMALL).half().floor()
    );
}

#[gpui_kit::test]
async fn words_in_italics_are_found_wherever_they_are(cx: &mut TestAppContext) {
    let setup = Setup::new("a.md", "a *b* **c**\n\n- > _d_ `*e*`\n", cx).await;
    draw(&setup, cx);
    cx.update(|cx| {
        let page = setup.view.read(cx).page.as_ref().unwrap();
        assert_eq!(page.italics.0, [2..5, 17..20]);
        assert!(page.italics.1.is_some(), "they have a colour");
    });
}

fn list(setup: &Setup, cx: &mut TestAppContext) -> ListState {
    cx.update(|cx| {
        let page = setup.view.read(cx).page.as_ref().unwrap();
        page.view.read(cx).list_state().clone()
    })
}

fn draw(setup: &Setup, cx: &mut TestAppContext) {
    for _ in 0..3 {
        let drawn = cx.update_window(setup.window, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        drawn.unwrap();
        cx.run_until_parked();
    }
}

/// Lets a page ask for pictures, and notes which.
fn noting(setup: &Setup, cx: &mut TestAppContext) -> Rc<RefCell<Vec<PictureSource>>> {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let noted = Rc::clone(&asked);
    cx.update(|cx| {
        setup.view.update(cx, |view, cx| {
            view.set_pictures(Some(Rc::new(move |source, _| {
                noted.borrow_mut().push(source);
                Task::ready(None)
            })));
            cx.notify();
        });
    });
    asked
}

#[gpui_kit::test]
async fn a_page_has_the_keys_of_its_view(cx: &mut TestAppContext) {
    let setup = Setup::new("a.md", PAGE, cx).await;
    cx.update_window(setup.window, |_, window, cx| {
        assert!(setup.view.read(cx).focus_handle(cx).is_focused(window));
    })
    .unwrap();
}
