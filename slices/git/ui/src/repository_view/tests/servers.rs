//! Tests of the buttons for the server above the changes and the history. The server is a
//! folder.

use super::*;
use crate::server_buttons::distance;

#[gpui_kit::test]
async fn commits_go_to_the_server_and_come_from_there(cx: &mut TestAppContext) {
    let server = Repo::new();
    server.git(&["init", "--quiet", "--bare", "--initial-branch=main", "bare"]);
    let place = server.at("bare");
    let place = place.to_str().unwrap();
    let repo = repo();
    repo.git(&["remote", "add", "origin", place]);
    repo.git(&["push", "--quiet", "--set-upstream", "origin", "main"]);
    repo.commit("Second");
    let shown = open(repo, Part::Changes, cx).await;
    let count = |place: &str| {
        let count = shown.repo.git(&["rev-list", "--count", place]);
        String::from_utf8(count).unwrap().trim().to_owned()
    };
    shown.click_for_server("Push", cx);
    shown.wait("the second commit there", cx, |_, _| {
        count("origin/main") == "2"
    });

    let other = Repo::new();
    other.git(&["pull", "--quiet", place, "main"]);
    other.commit("Third");
    other.git(&["push", "--quiet", place, "main"]);
    // They are above the history as well.
    let view = shown.view.clone();
    view.update(cx, |view, cx| view.show(Part::History, cx));
    shown.wait_for("Fetch", cx);
    shown.click_for_server("Fetch", cx);
    let behind = |cx: &App| {
        let Whereabouts::In(model) = view.read(cx).model.read(cx).whereabouts() else {
            return 0;
        };
        let model = model.read(cx);
        let distance = model.state().and_then(|state| distance(state));
        distance.map_or(0, |distance| distance.behind)
    };
    shown.wait("a commit to pull", cx, |_, cx| behind(cx) == 1);
    shown.click_for_server("Pull", cx);
    shown.wait("the third commit here", cx, |_, _| count("main") == "3");
}
