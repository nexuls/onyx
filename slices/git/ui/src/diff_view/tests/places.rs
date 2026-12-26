//! Tests of what stays where it is while files are staged.

use onyx_git::Area;

use super::*;

impl Setup {
    /// Stages this content of a file, which itself stays as it is.
    fn stage(&self, name: &str, content: &str) {
        let now = std::fs::read_to_string(self.repo.at(name)).unwrap();
        self.repo.write(name, content);
        self.repo.git(&["add", name]);
        self.repo.write(name, &now);
    }

    /// The first text below the heading at the top, and the file that it is in.
    fn at_the_top(&self, cx: &mut TestAppContext) -> (Area, String, String) {
        let heights = cx.update(|cx| Heights::new(cx));
        let top = -self.view.read_with(cx, |view, _| view.scroll.offset().y);
        self.page(cx, |page| {
            let sights = page.sights(top..top + heights.row, &heights);
            let part = &page.files[sights[0].file];
            let lines = part.lines().unwrap();
            let row = super::super::page::rows(top - sights[0].top, heights.row);
            let line = lines.rows[row..].iter().find_map(|row| match row {
                onyx_git::Row::Line(line) => Some(*line),
                onyx_git::Row::Hunk(_) | onyx_git::Row::Pair(_) => None,
            });
            let (area, path) = part.key();
            let text = lines.sheet.lines[line.unwrap()].text.to_string();
            (area, path.as_path().display().to_string(), text)
        })
    }
}

/// The new file, but with only its first change.
fn half() -> String {
    let (new, old) = (code("new"), code("old"));
    let (first, rest) = (new.lines().take(50), old.lines().skip(50));
    first.chain(rest).flat_map(|line| [line, "\n"]).collect()
}

#[gpui_kit::test]
async fn what_is_read_stays_while_other_parts_are_staged(cx: &mut TestAppContext) {
    let setup = Setup::new(cx).await;
    let heights = cx.update(|cx| Heights::new(cx));
    let (second, hunk) = setup.page(cx, |page| {
        let hunk = page.files[1].lines().unwrap().later_hunks().next();
        (page.top(1, &heights), hunk.unwrap())
    });
    setup.scroll_to(f32::from(second + heights.row * hunk), cx);
    let before = setup.at_the_top(cx);
    assert_eq!(before, (Area::Files, "b.rs".into(), "// 87".into()));
    setup.stage("b.rs", &half());
    setup.open(cx);
    // The staged part is a file of its own, above all others.
    assert_eq!(setup.page(cx, |page| page.files.len()), 4);
    assert_eq!(setup.at_the_top(cx), before);
    // Nothing is left of the file, so the next one takes its place.
    setup.repo.git(&["add", "b.rs"]);
    setup.open(cx);
    let (area, name, _) = setup.at_the_top(cx);
    assert_eq!((area, &*name), (Area::Files, "c.rs"));
}

#[gpui_kit::test]
async fn both_parts_of_a_file_are_known_apart(cx: &mut TestAppContext) {
    let setup = Setup::new(cx).await;
    setup.stage("a.rs", &half());
    setup.view.update(cx, |view, cx| view.toggle(0, cx));
    setup.open(cx);
    let folded = |cx: &TestAppContext| {
        setup.page(cx, |page| {
            let files = page.files.iter();
            files
                .map(|file| (file.area == Area::Staged, file.folded))
                .collect::<Vec<_>>()
        })
    };
    let wanted = [(true, false), (false, true), (false, false), (false, false)];
    assert_eq!(folded(cx), wanted);
    let sheets = |cx: &TestAppContext| setup.page(cx, Page::sheets);
    let before = sheets(cx);
    setup.open(cx);
    let both = before.iter().zip(sheets(cx));
    assert!(
        both.into_iter()
            .all(|(old, new)| Arc::ptr_eq(&old.1, &new.1))
    );
    // Staged as a whole, it is still the file that was folded.
    setup.repo.git(&["reset", "--quiet"]);
    setup.open(cx);
    setup.repo.git(&["add", "a.rs"]);
    setup.open(cx);
    assert_eq!(folded(cx), [(true, true), (false, false), (false, false)]);
}
