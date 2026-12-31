//! Tests of the ways to the insight of a repository: the menus, the keys and the sidebar.

use onyx_git_ui::InsightPage;
use onyx_settings::{General, Shelf, Tool};
use onyx_testkit::Repo;
use onyx_ui::change_settings;

use super::foot::has;
use super::geode::wait_for_tree;
use super::git::{click, wait_for_label, wait_until};
use super::history::right_click;
use super::transfers::press;
use super::*;
use crate::tab::TabView;

fn repo() -> Repo {
    let repo = Repo::new();
    repo.write("docs/a", "one\n");
    repo.commit("First");
    repo
}

/// The one in the current tab, once everything is counted.
#[track_caller]
fn insight(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Entity<InsightPage> {
    let current = |cx: &App| {
        let tab = shell.read(cx).files.read(cx).current(cx).read(cx);
        let TabView::Insight(page) = tab else {
            return None;
        };
        Some(page.clone())
    };
    let window = cx.windows()[0];
    wait_until("insight", cx, |cx| {
        let draw = |_, window: &mut Window, cx: &mut App| window.draw(cx).clear(cx);
        cx.update_window(window, draw).unwrap();
        current(cx).is_some_and(|page| page.read(cx).is_settled(cx))
    });
    cx.update(|cx| current(cx).unwrap())
}

#[gpui_kit::test]
async fn the_sidebar_leads_to_the_insight_of_a_repository(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, shell) = open(repo.path(), cx).await;
    click(window, "Git insight", cx);
    let page = insight(&shell, cx);
    cx.update(|cx| assert_eq!(page.read(cx).root(cx), Some(&repo.path())));
    wait_for_label(window, "1 commits", cx);
    cx.update(|cx| {
        change_settings::<General>(cx, |general| {
            let tools = general.onyx_tools.clone();
            general.onyx_tools = tools.with(Tool::GitInsight, Shelf::Menu, 0);
        });
    });
    assert!(!has(window, "Git insight", cx));
}

#[gpui_kit::test]
async fn a_folder_in_no_repository_offers_none(cx: &mut TestAppContext) {
    let tree = Tree::new(&["a = 1"]);
    let (window, shell) = open(tree.path(), cx).await;
    wait_for_status(&shell, "1 item", cx);
    assert!(!has(window, "Git insight", cx));
    // The keys work everywhere, and the tab says what is wrong.
    press(window, main_key!("alt-i"), cx);
    insight(&shell, cx);
    wait_for_label(window, "This is in no git repository.", cx);
}

#[gpui_kit::test]
async fn a_folder_in_a_repository_leads_to_all_of_it(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, shell) = open(repo.path(), cx).await;
    wait_for_status(&shell, "1 item, 1 hidden", cx);
    // The folder is chosen.
    press(window, "down", cx);
    press(window, main_key!("alt-i"), cx);
    let page = insight(&shell, cx);
    cx.update(|cx| assert_eq!(page.read(cx).folder(), &repo.path()));
    // The same again has no second tab.
    press(window, "ctrl-tab", cx);
    press(window, main_key!("alt-i"), cx);
    assert_eq!(insight(&shell, cx), page);
    assert_eq!(tabs(&shell, cx).0.len(), 2);
}

#[gpui_kit::test]
async fn in_geode_it_has_a_tab_as_well(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, shell) = open(repo.path(), cx).await;
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.enter_geode(&repo.path(), window, cx));
    })
    .unwrap();
    wait_for_tree(&shell, cx, |_| true);
    click(window, "Git insight", cx);
    let page = insight(&shell, cx);
    cx.update(|cx| {
        assert!(shell.read(cx).geode.is_some());
        assert_eq!(page.read(cx).root(cx), Some(&repo.path()));
    });
}

#[gpui_kit::test]
async fn the_menus_lead_to_it(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, shell) = open(repo.path(), cx).await;
    let is_about_all = |page: &Entity<InsightPage>, cx: &mut TestAppContext| {
        cx.update(|cx| assert_eq!(page.read(cx).root(cx), Some(&repo.path())));
    };
    // In a listing, on a file within the repository. It is the last command but one.
    wait_for_label(window, "Open Git view", cx);
    right_click(window, "docs", cx);
    press(window, "up up enter", cx);
    let page = insight(&shell, cx);
    is_about_all(&page, cx);
    // In the tree of Geode.
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.enter_geode(&repo.path(), window, cx));
    })
    .unwrap();
    wait_for_tree(&shell, cx, |tree| tree.is_settled() && tree.is_versioned());
    right_click(window, "docs", cx);
    press(window, "up up enter", cx);
    let page = insight(&shell, cx);
    is_about_all(&page, cx);
}
